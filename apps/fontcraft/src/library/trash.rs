//! Moving library fonts to the system's Trash or Recycle Bin, where the user can put them back.
//! Nothing is deleted for good: a file the system can't recycle stays where it is and is
//! reported. Active fonts are deactivated first, so the system lets go of their files and the
//! activation ledger forgets them.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use craft::i18n::Format;
use craft::ui::contract::{Politeness, announce};
use craft::ui::dialog::{DialogHost, PromptAnswer, PromptChoice, StandardPrompt};
use craft::ui::runtime::env::Label;
use craft_font_activation::FaceState;
use craft_font_library::{FaceId, FamilyKey, Snapshot};

use super::Library;
use super::activation::{Change, Target};
use crate::words::LibraryWords;

/// Moves files to the system's trash. The library holds one so tests can stand in for the real
/// trash.
pub trait Trasher: Send + Sync {
    /// Moves the file at `path` to the trash; the system's message when it stays where it is.
    fn trash(&self, path: &Path) -> Result<(), String>;
}

/// The system's Trash or Recycle Bin.
pub struct SystemTrash;

impl Trasher for SystemTrash {
    fn trash(&self, path: &Path) -> Result<(), String> {
        system_context().delete(path).map_err(|e| e.to_string())
    }
}

/// On macOS the file manager's own call moves the file: the other route runs a script host.
#[cfg(target_os = "macos")]
fn system_context() -> trash::TrashContext {
    use trash::macos::{DeleteMethod, TrashContextExtMacos as _};
    let mut context = trash::TrashContext::new();
    context.set_delete_method(DeleteMethod::NsFileManager);
    context
}

#[cfg(not(target_os = "macos"))]
fn system_context() -> trash::TrashContext {
    trash::TrashContext::new()
}

/// What a Move to Trash moves: each library file of the families with the faces in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    files: Vec<(PathBuf, Vec<FaceId>)>,
}

impl Plan {
    fn faces(&self) -> impl Iterator<Item = FaceId> + '_ {
        self.files.iter().flat_map(|(_, faces)| faces.iter().copied())
    }
}

/// The tag of the Move to Trash prompt.
struct TrashFiles(Plan);

/// What a move to the trash has to report: each file with the reason it stayed.
type Stayed = Vec<(PathBuf, String)>;

/// The files on their way to the trash.
pub(super) struct State {
    trasher: Arc<dyn Trasher>,
    /// Files whose fonts are being deactivated before they move.
    waiting: Option<Plan>,
    /// The move under way, and the files that stayed before it started.
    moving: Option<(Receiver<(usize, Stayed)>, Stayed)>,
}

impl State {
    pub(super) fn new(trasher: Arc<dyn Trasher>) -> State {
        State { trasher, waiting: None, moving: None }
    }
}

impl Library {
    /// Moves files to the trash with `trasher` in place of the system's.
    #[cfg(test)]
    pub(crate) fn set_trasher(&mut self, trasher: Arc<dyn Trasher>) {
        self.trash.trasher = trasher;
    }
}

/// Holds the families `keys` lose, from `snapshot`: their files in the library's folders, how
/// many families have one, whether they have installed copies that stay, and whether the files
/// hold fonts of other families.
fn plan(snapshot: &Snapshot, keys: &[FamilyKey]) -> (Plan, u64, bool, bool) {
    let mut files: BTreeSet<u32> = BTreeSet::new();
    let (mut families, mut installed) = (0, false);
    for family in keys.iter().filter_map(|key| snapshot.family(key)) {
        let mut any = false;
        for face in snapshot.faces_of(family) {
            for copy in snapshot.copies(face) {
                if snapshot.file_origin(copy.file).is_none() {
                    files.insert(copy.file);
                    any = true;
                } else {
                    installed = true;
                }
            }
        }
        families += u64::from(any);
    }
    let keys: HashSet<&FamilyKey> = keys.iter().collect();
    let mut others = false;
    let files = files
        .into_iter()
        .filter_map(|file| snapshot.files.get(file as usize))
        .map(|entry| {
            let faces: Vec<FaceId> = entry.faces.iter().map(|face| face.id).collect();
            let outside =
                |id: &FaceId| snapshot.face(*id).and_then(|face| snapshot.family_of(face)).is_some_and(|family| !keys.contains(&family.key));
            others |= faces.iter().any(outside);
            (entry.key.path.clone(), faces)
        })
        .collect();
    (Plan { files }, families, installed, others)
}

/// Whether a face in `state` is wanted, so it is deactivated before its file moves.
fn wanted(state: &FaceState) -> bool {
    matches!(state, FaceState::Active | FaceState::Pending | FaceState::Waiting(_) | FaceState::Blocked(_) | FaceState::Failed(_))
}

/// The wording of `other` on macOS and Linux, of `windows` on Windows, which calls its trash the
/// Recycle Bin.
fn per_os<'a, T>(other: &'a T, windows: &'a T) -> &'a T {
    if cfg!(windows) { windows } else { other }
}

/// Asks whether to move the files of the families `keys` to the trash. Says why instead when
/// none of them can move, or when active fonts among them can't be deactivated now.
pub(super) fn ask(library: &mut Library, dialogs: &mut DialogHost, words: &LibraryWords, cancel: &Label, format: &Format, keys: &[FamilyKey]) {
    let snapshot = Arc::clone(&library.snapshot);
    let (plan, families, installed, others) = plan(&snapshot, keys);
    let title = per_os(&words.trash_title, &words.trash_title_windows).clone();
    if plan.files.is_empty() {
        dialogs.open(StandardPrompt::custom(words.trash_unmovable.clone()).title(title));
        return;
    }
    let state = library.activation.state_arc();
    let active = plan.faces().filter(|&face| wanted(state.face(face))).count() as u64;
    if active > 0
        && let Some(why) = library.activation.refused(words)
    {
        dialogs.open(StandardPrompt::custom(Label::from(words.trash_refused.fill(&[("reason", why.as_str())]).to_string())).title(title));
        return;
    }
    let what = match keys.iter().filter_map(|key| snapshot.family(key)).find(|family| family.in_library()) {
        Some(family) if families == 1 => family.name.to_string(),
        _ => words.trash_families.text(families, &format.integer(families)).to_string(),
    };
    let count = plan.files.len() as u64;
    let files = words.trash_files.text(count, &format.integer(count)).to_string();
    let question = per_os(&words.trash_question, &words.trash_question_windows).fill(&[("what", what.as_str()), ("files", files.as_str())]);
    let mut prompt = StandardPrompt::custom(Label::from(question.to_string())).title(title.clone());
    if others {
        prompt = prompt.paragraph(words.trash_note.clone());
    }
    if active > 0 {
        prompt = prompt.paragraph(words.trash_deactivates.text(active, &format.integer(active)));
    }
    if installed {
        prompt = prompt.paragraph(words.trash_installed_stay.clone());
    }
    // Cancel is the default button, so the move is not the highlighted one.
    dialogs.open(
        prompt
            .button(PromptChoice::Proceed, title)
            .button(PromptChoice::Cancel, cancel.clone())
            .default_choice(PromptChoice::Cancel)
            .tag(TrashFiles(plan)),
    );
}

/// Starts the move the Move to Trash prompt asked about, once the user confirmed it: the wanted
/// fonts in its files are deactivated, and [`pump`] moves the files once they are.
pub(super) fn take_answer(library: &mut Library, answer: &mut PromptAnswer) {
    if answer.choice != PromptChoice::Proceed {
        return;
    }
    let Some(TrashFiles(plan)) = answer.take_tag::<TrashFiles>() else { return };
    let state = library.activation.state_arc();
    let faces: Vec<FaceId> = plan.faces().filter(|&face| wanted(state.face(face))).collect();
    if !faces.is_empty() {
        library.change_activation(&Target::Faces(faces), Change::Deactivate);
    }
    library.trash.waiting = Some(plan);
}

/// Moves the waiting files once none of their fonts is waiting for the activation worker, off the
/// window's thread, and reports the move once it is done: a polite announcement of the files
/// moved, and a prompt listing each file that stayed and why.
pub(super) fn pump(library: &mut Library, dialogs: &mut DialogHost, words: &LibraryWords, format: &Format) {
    if let Some(plan) = library.trash.waiting.take() {
        let state = library.activation.state_arc();
        if plan.faces().any(|face| *state.face(face) == FaceState::Pending) {
            library.trash.waiting = Some(plan);
        } else {
            start(library, plan, &state, words);
        }
    }
    let Some((receiver, _)) = &library.trash.moving else { return };
    let (moved, mut stayed) = match receiver.try_recv() {
        Err(TryRecvError::Empty) => return,
        Ok(done) => done,
        Err(TryRecvError::Disconnected) => (0, Vec::new()),
    };
    if let Some((_, before)) = library.trash.moving.take() {
        stayed.splice(0..0, before);
    }
    if moved > 0 {
        let done = per_os(&words.trash_done, &words.trash_done_windows).text(moved as u64, &format.integer(moved as u64));
        announce(&library.repaint, done.to_string(), Politeness::Polite);
    }
    if !stayed.is_empty() {
        let count = stayed.len() as u64;
        let lines = stayed.iter().map(|(path, why)| {
            Label::from(words.trash_failed_file.fill(&[("file", path.display().to_string().as_str()), ("reason", why.as_str())]).to_string())
        });
        let prompt = StandardPrompt::custom(words.trash_failed.text(count, &format.integer(count))).title(words.trash_failed_title.clone());
        dialogs.open(prompt.lines(lines.collect::<Vec<_>>()));
    }
}

/// Moves the files of `plan` whose fonts the system no longer holds, as `state` says, on a thread
/// of its own; the files with a font still active stay.
fn start(library: &mut Library, plan: Plan, state: &craft_font_activation::ActivationState, words: &LibraryWords) {
    let held = |faces: &[FaceId]| faces.iter().any(|&face| matches!(state.face(face), FaceState::Active | FaceState::Implied));
    let (busy, free): (Vec<_>, Vec<_>) = plan.files.into_iter().partition(|(_, faces)| held(faces));
    let still_active = words.trash_still_active.as_str().to_owned();
    let stayed: Stayed = busy.into_iter().map(|(path, _)| (path, still_active.clone())).collect();
    let (send, receive) = mpsc::channel();
    let trasher = Arc::clone(&library.trash.trasher);
    let wake = library.repaint.clone();
    let paths: Vec<PathBuf> = free.into_iter().map(|(path, _)| path).collect();
    let (on_thread, thread_send) = (paths.clone(), send.clone());
    let spawned = std::thread::Builder::new().name("font-trash".into()).spawn(move || {
        let _ = thread_send.send(move_all(trasher.as_ref(), on_thread));
        wake.request_repaint();
    });
    if let Err(e) = spawned {
        log::warn!("moving fonts to the trash on the window's thread: {e}");
        let _ = send.send(move_all(library.trash.trasher.as_ref(), paths));
    }
    library.trash.moving = Some((receive, stayed));
}

/// Moves each of `paths` to the trash with `trasher`: how many moved, and each that stayed with
/// the reason.
fn move_all(trasher: &dyn Trasher, paths: Vec<PathBuf>) -> (usize, Stayed) {
    let mut moved = 0;
    let mut stayed = Vec::new();
    for path in paths {
        match trasher.trash(&path) {
            Ok(()) => moved += 1,
            Err(why) => stayed.push((path, why)),
        }
    }
    (moved, stayed)
}
