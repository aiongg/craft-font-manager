//! The activation worker with the fake backend. The fonts are the Hack and Ubuntu faces egui ships
//! (`epaint_default_fonts`: Hack under the MIT and Bitstream Vera licences, Ubuntu under the Ubuntu
//! Font Licence), and a variant of Hack edited in the test.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use craft::font_catalog::{Catalog, Os};
use craft_font_activation::conflicts::{Answer, Places};
use craft_font_activation::fake::Call;
use craft_font_activation::ledger::LEDGER;
use craft_font_activation::{ActivationService, Answers, Artifact, Blocked, Config, FaceState, Fake, Refused, Request, Resolution};
use craft_font_library::{Check, FaceId, FileEntry, Issue, Snapshot, read_file};
use epaint_default_fonts::{HACK_REGULAR, UBUNTU_LIGHT};

use crate::temp_dir;

const WAIT: Duration = Duration::from_secs(20);

/// A library folder and an installed-fonts folder under one temporary root.
struct Setup {
    root: PathBuf,
    library: PathBuf,
    installed: Vec<PathBuf>,
}

impl Setup {
    fn new(name: &str) -> Setup {
        let root = temp_dir(name);
        let library = root.join("library");
        std::fs::create_dir_all(&library).unwrap();
        Setup { root, library, installed: Vec::new() }
    }

    fn font(&self, name: &str, bytes: &[u8]) -> FileEntry {
        let path = self.library.join(name);
        std::fs::write(&path, bytes).unwrap();
        read_file(&path).unwrap()
    }

    fn install(&mut self, name: &str, bytes: &[u8]) {
        let path = self.root.join("system").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        self.installed.push(path);
    }

    fn start(&self, files: Vec<FileEntry>, os: &Arc<Fake>) -> ActivationService {
        let snapshot = Snapshot::build(1, std::slice::from_ref(&self.library), files.into_iter().map(Arc::new));
        let config = Config {
            dir: self.root.join("activation"),
            os: Box::new(Arc::clone(os)),
            catalog: Catalog::of_files(self.installed.clone()),
            places: Places { os: Os::Unix, shipped: Vec::new(), store: None },
            link_dir: None,
            snapshot: Arc::new(snapshot),
        };
        ActivationService::start(config, Arc::new(|| {}))
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn run(service: &ActivationService, request: Request) {
    service.send(request);
    assert!(service.wait_idle(WAIT), "the worker did not finish");
}

fn session(path: &Path) -> Artifact {
    Artifact::Session { url: path.to_path_buf() }
}

fn registrations(os: &Fake) -> usize {
    os.calls().iter().filter(|c| matches!(c, Call::Register(_))).count()
}

/// `font` with one byte of its `glyf` table changed and the table's checksum updated, as a font
/// editor saves it: a different face with the same names.
fn edited(font: &[u8]) -> Vec<u8> {
    let be32 = |b: &[u8], at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap());
    let mut font = font.to_vec();
    let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
    let record = (0..tables).map(|i| 12 + 16 * i).find(|&r| &font[r..r + 4] == b"glyf").unwrap();
    let (offset, len) = (be32(&font, record + 8) as usize, be32(&font, record + 12) as usize);
    font[offset + len / 2] ^= 1;
    let mut table = font[offset..offset + len].to_vec();
    table.resize(len.next_multiple_of(4), 0);
    let sum = table.chunks(4).fold(0u32, |sum, w| sum.wrapping_add(be32(w, 0)));
    font[record + 4..record + 8].copy_from_slice(&sum.to_be_bytes());
    font
}

/// One file with two faces, as a collection has: it stays registered while either is wanted.
#[test]
fn a_shared_file_stays_registered_until_its_last_wanted_face_goes() {
    let setup = Setup::new("svc-shared");
    let mut entry = setup.font("Pair.ttc", HACK_REGULAR);
    let mut second = entry.faces[0].clone();
    second.id = FaceId(u128::MAX - 1);
    second.index = 1;
    second.postscript_name = Some("Hack-Second".into());
    entry.faces.push(second);
    entry.check = Some(Check::Ok);
    let (a, b, path) = (entry.faces[0].id, entry.faces[1].id, entry.key.path.clone());
    let os = Arc::new(Fake::default());
    let service = setup.start(vec![entry], &os);

    run(&service, Request::Activate(vec![a]));
    let state = service.state();
    assert_eq!((state.face(a), state.face(b)), (&FaceState::Active, &FaceState::Implied));
    assert!(os.registered().contains(&session(&path)));

    run(&service, Request::Activate(vec![b]));
    assert_eq!(service.state().face(b), &FaceState::Active);
    assert_eq!(registrations(&os), 1, "the file was registered once");

    run(&service, Request::Deactivate(vec![a]));
    let state = service.state();
    assert_eq!((state.face(a), state.face(b)), (&FaceState::Implied, &FaceState::Active));
    assert!(os.registered().contains(&session(&path)));

    run(&service, Request::Deactivate(vec![b]));
    let state = service.state();
    assert_eq!((state.face(a), state.face(b)), (&FaceState::Inactive, &FaceState::Inactive));
    assert!(os.registered().is_empty());
}

#[test]
fn quick_toggles_end_in_the_last_state() {
    let setup = Setup::new("svc-toggle");
    let entry = setup.font("Hack-Regular.ttf", HACK_REGULAR);
    let (face, path) = (entry.faces[0].id, entry.key.path.clone());
    let os = Arc::new(Fake::default());
    let service = setup.start(vec![entry], &os);

    for request in [Request::Activate(vec![face]), Request::Deactivate(vec![face])].into_iter().cycle().take(7) {
        service.send(request);
    }
    assert!(service.wait_idle(WAIT));
    assert_eq!(service.state().face(face), &FaceState::Active);
    assert_eq!(os.registered(), [session(&path)].into());

    for request in [Request::Deactivate(vec![face]), Request::Activate(vec![face])].into_iter().cycle().take(7) {
        service.send(request);
    }
    assert!(service.wait_idle(WAIT));
    assert_eq!(service.state().face(face), &FaceState::Inactive);
    assert!(os.registered().is_empty());
}

/// A file whose face has the name of a different installed face waits for the user while a clean
/// file of the same request is activated; skipping leaves it inactive, and "activate anyway"
/// registers it and is not asked again.
#[test]
fn a_conflicting_file_waits_for_the_user_and_a_clean_one_goes_ahead() {
    let mut setup = Setup::new("svc-decision");
    setup.install("Hack-Regular.ttf", &edited(HACK_REGULAR));
    let hack = setup.font("Hack-Regular.ttf", HACK_REGULAR);
    let ubuntu = setup.font("Ubuntu-Light.ttf", UBUNTU_LIGHT);
    let (h, u, hack_path) = (hack.faces[0].id, ubuntu.faces[0].id, hack.key.path.clone());
    let os = Arc::new(Fake::default());
    let service = setup.start(vec![hack, ubuntu.clone()], &os);

    run(&service, Request::Activate(vec![h, u]));
    let state = service.state();
    assert_eq!(state.face(u), &FaceState::Active);
    assert_eq!(state.face(h), &FaceState::Pending);
    let decision = state.decision.clone().expect("a decision");
    let [finding] = decision.conflicts.faces.as_slice() else { panic!("{decision:?}") };
    assert_eq!((finding.path.as_path(), finding.conflict.question()), (hack_path.as_path(), Some(Answer::Skip)));
    assert_eq!(os.registered(), [session(&ubuntu.key.path)].into());

    // No answer: the default, skip.
    run(&service, Request::Resolve(Answers { decision: decision.id, answers: Vec::new() }));
    let state = service.state();
    assert!(state.decision.is_none());
    assert_eq!(state.face(h), &FaceState::Inactive);
    assert!(!os.registered().contains(&session(&hack_path)));

    run(&service, Request::Activate(vec![h]));
    let decision = service.state().decision.clone().expect("asked again");
    let answer = Resolution::Finding { path: hack_path.clone(), face: h, answer: Answer::ActivateAnyway };
    run(&service, Request::Resolve(Answers { decision: decision.id, answers: vec![answer] }));
    assert_eq!(service.state().face(h), &FaceState::Active);
    assert!(os.registered().contains(&session(&hack_path)));

    run(&service, Request::Deactivate(vec![h]));
    run(&service, Request::Activate(vec![h]));
    let state = service.state();
    assert!(state.decision.is_none(), "the choice is remembered: {:?}", state.decision);
    assert_eq!(state.face(h), &FaceState::Active);
}

#[test]
fn a_damaged_file_is_blocked_and_never_registered() {
    let setup = Setup::new("svc-damaged");
    let mut entry = setup.font("Hack-Regular.ttf", HACK_REGULAR);
    entry.check = Some(Check::Damaged(vec![Issue::BadMagic]));
    let face = entry.faces[0].id;
    let os = Arc::new(Fake::default());
    let service = setup.start(vec![entry], &os);

    run(&service, Request::Activate(vec![face]));
    assert!(matches!(service.state().face(face), FaceState::Blocked(Blocked::Damaged(_))), "{:?}", service.state().face(face));
    assert_eq!(registrations(&os), 0);
}

#[test]
fn a_read_only_journal_refuses_requests_without_calling_the_system() {
    let setup = Setup::new("svc-read-only");
    let entry = setup.font("Hack-Regular.ttf", HACK_REGULAR);
    let face = entry.faces[0].id;
    let data = setup.root.join("activation");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join(LEDGER), b"{\"version\": 1, \"files\": [").unwrap();
    let os = Arc::new(Fake::default());
    let service = setup.start(vec![entry], &os);

    for request in [Request::Activate(vec![face]), Request::Reconcile, Request::DeactivateAll] {
        run(&service, request);
    }
    let state = service.state();
    assert!(matches!(state.refused, Some(Refused::ReadOnly(_))), "{:?}", state.refused);
    assert_eq!(state.face(face), &FaceState::Inactive);
    assert_eq!(os.calls(), Vec::new());
    drop(service);
    assert_eq!(std::fs::read(data.join(LEDGER)).unwrap(), b"{\"version\": 1, \"files\": [");
}
