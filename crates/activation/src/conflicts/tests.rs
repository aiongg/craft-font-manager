//! The fixtures are the Hack and Ubuntu faces egui ships (`epaint_default_fonts`: Hack under the
//! MIT and Bitstream Vera licences, Ubuntu under the Ubuntu Font Licence), and variants of Hack
//! edited in the test.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use craft::font_catalog::{Catalog, Os};
use craft_font_library::{FileEntry, read_file};
use epaint_default_fonts::{HACK_REGULAR, UBUNTU_LIGHT};

use super::*;
use crate::ledger::Ledger;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("craft-activation-conflicts-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn write(&self, path: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(b[at..at + 4].try_into().unwrap())
}

/// `font` with `change` applied to its `tag` table and the table's checksum updated, as a font
/// editor saves it: a different face with the same names.
fn edit(font: &[u8], tag: &[u8; 4], change: impl FnOnce(&mut [u8])) -> Vec<u8> {
    let mut font = font.to_vec();
    let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
    let record = (0..tables).map(|i| 12 + 16 * i).find(|&r| &font[r..r + 4] == tag).unwrap();
    let (offset, len) = (be32(&font, record + 8) as usize, be32(&font, record + 12) as usize);
    change(&mut font[offset..offset + len]);
    let mut data = font[offset..offset + len].to_vec();
    data.resize(len.next_multiple_of(4), 0);
    let sum = data.chunks(4).fold(0u32, |sum, w| sum.wrapping_add(be32(w, 0)));
    font[record + 4..record + 8].copy_from_slice(&sum.to_be_bytes());
    font
}

fn edited(font: &[u8]) -> Vec<u8> {
    edit(font, b"glyf", |glyf| glyf[glyf.len() / 2] ^= 1)
}

/// `font` with a `head.fontRevision` one higher.
fn newer(font: &[u8]) -> Vec<u8> {
    edit(font, b"head", |head| {
        let revision = be32(head, 4).wrapping_add(0x1_0000);
        head[4..8].copy_from_slice(&revision.to_be_bytes());
    })
}

fn unix() -> Places {
    Places { os: Os::Unix, shipped: Vec::new(), store: None }
}

fn index(places: Places, installed: Vec<PathBuf>) -> InstalledIndex {
    let mut index = InstalledIndex::new(places);
    index.refresh(&Catalog::of_files(installed));
    index
}

fn entry(path: &Path) -> FileEntry {
    read_file(path).unwrap()
}

fn conflicts(found: &Conflicts) -> Vec<&Conflict> {
    found.faces.iter().map(|f| &f.conflict).collect()
}

#[test]
fn an_identical_installed_face_is_installed() {
    let tmp = TempDir::new();
    let installed = tmp.write("system/Hack-Regular.ttf", HACK_REGULAR);
    let mine = tmp.write("library/Hack-Regular.ttf", HACK_REGULAR);
    let mut index = index(unix(), vec![installed.clone(), tmp.write("system/Ubuntu-Light.ttf", UBUNTU_LIGHT)]);

    let found = classify([&entry(&mine)], &mut index, &Ledger::default(), None);
    match conflicts(&found).as_slice() {
        [Conflict::Installed(face)] => assert_eq!(face.path, installed),
        other => panic!("{other:?}"),
    }
    assert!(found.faces[0].conflict.question().is_none());
}

#[test]
fn a_different_installed_face_with_the_name_asks_skip_first_until_activated_anyway() {
    let tmp = TempDir::new();
    let installed = tmp.write("system/Hack-Regular.ttf", &edited(HACK_REGULAR));
    let mine = entry(&tmp.write("library/Hack-Regular.ttf", HACK_REGULAR));
    let mut index = index(unix(), vec![installed.clone()]);
    let mut ledger = Ledger::default();

    let found = classify([&mine], &mut index, &ledger, None);
    let [Finding { conflict: conflict @ Conflict::WithInstalled { others, .. }, .. }] = found.faces.as_slice() else { panic!("{found:?}") };
    assert_eq!(conflict.question(), Some(Answer::Skip));
    assert_eq!(others[0].origin, Origin::User);

    ledger.choices.push(choice(mine.faces[0].id, &others[0]).unwrap());
    let found = classify([&mine], &mut index, &ledger, None);
    assert!(matches!(conflicts(&found).as_slice(), [Conflict::WithInstalled { remembered: true, .. }]), "{found:?}");
    assert!(found.faces[0].conflict.question().is_none());

    // A new version of the installed file asks again.
    std::fs::write(&installed, edit(HACK_REGULAR, b"glyf", |glyf| glyf[glyf.len() / 3] ^= 1)).unwrap();
    let found = classify([&mine], &mut index, &ledger, None);
    assert_eq!(found.faces[0].conflict.question(), Some(Answer::Skip));
}

#[test]
fn a_face_the_system_ships_blocks_without_a_question() {
    let tmp = TempDir::new();
    let installed = tmp.write("system/Hack-Regular.ttf", &edited(HACK_REGULAR));
    let mine = entry(&tmp.write("library/Hack-Regular.ttf", HACK_REGULAR));
    let places = Places { shipped: vec![tmp.0.join("system")], ..unix() };
    let mut index = index(places, vec![installed]);

    let found = classify([&mine], &mut index, &Ledger::default(), None);
    assert!(matches!(conflicts(&found).as_slice(), [Conflict::OsShipped(face)] if face.origin == Origin::OsShipped), "{found:?}");
    assert!(found.faces[0].conflict.question().is_none());
}

#[cfg(unix)]
#[test]
fn our_registered_files_are_never_installed_conflicts() {
    use craft_font_library::Stamp;

    use crate::backend::Artifact;
    use crate::ledger::{FileState, LedgerFile};

    let tmp = TempDir::new();
    let ours = tmp.write("other-library/Hack-Regular.ttf", &edited(HACK_REGULAR));
    let in_link_dir = tmp.write("links/Hack-Regular.ttf", &edited(HACK_REGULAR));
    let hard_link = tmp.0.join("system/Hack-Regular.ttf");
    std::fs::create_dir_all(hard_link.parent().unwrap()).unwrap();
    std::fs::hard_link(&ours, &hard_link).unwrap();
    let mine = entry(&tmp.write("library/Hack-Regular.ttf", HACK_REGULAR));
    let theirs = entry(&ours);
    let mut ledger = Ledger::default();
    ledger.files.push(LedgerFile {
        path: ours.clone(),
        sha256: crate::journal::sha256_file(&ours).unwrap(),
        stamp: Stamp::at(&ours).unwrap(),
        faces: theirs.faces.iter().map(|f| f.id).collect(),
        postscript: theirs.faces.iter().map(|f| f.postscript_name.clone().unwrap_or_default()).collect(),
        state: FileState::Active,
        artifact: Artifact::Link { link: tmp.0.join("links/x.ttf"), target: ours.clone() },
        extra: serde_json::Map::new(),
    });
    let mut index = index(unix(), vec![ours.clone(), hard_link, in_link_dir]);

    let found = classify([&mine], &mut index, &ledger, Some(&tmp.0.join("links")));
    match conflicts(&found).as_slice() {
        [conflict @ Conflict::WithActive(active)] => {
            assert_eq!(active[0].path, ours);
            assert_eq!(active[0].face, Some(theirs.faces[0].id));
            assert_eq!(conflict.question(), Some(Answer::KeepActive));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn faces_of_one_batch_with_one_name_clash_and_the_newer_revision_comes_first() {
    let tmp = TempDir::new();
    let older = tmp.write("a/Hack-Regular.ttf", HACK_REGULAR);
    let newer = tmp.write("b/Hack-Regular.ttf", &newer(HACK_REGULAR));
    // The older revision was modified later: the revision decides first.
    let file = std::fs::File::options().write(true).open(&newer).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
    let mut index = index(unix(), Vec::new());

    let found = classify([&entry(&older), &entry(&newer)], &mut index, &Ledger::default(), None);
    assert!(found.faces.is_empty(), "{found:?}");
    let [clash] = found.clashes.as_slice() else { panic!("{found:?}") };
    let order: Vec<&Path> = clash.faces.iter().map(|f| f.path.as_path()).collect();
    assert_eq!(order, [newer.as_path(), older.as_path()]);
}

#[test]
fn origin_follows_the_system_folders() {
    let mac = Places {
        os: Os::MacOs,
        shipped: vec!["/System/Library/Fonts".into(), "/System/Library/AssetsV2".into()],
        store: Some("/Users/u/Library/Fonts".into()),
    };
    let cases = [
        ("/System/Library/Fonts/Helvetica.ttc", Origin::OsShipped),
        ("/System/Library/AssetsV2/com_apple_MobileAsset_Font7/a/b.ttc", Origin::OsShipped),
        ("/Library/Fonts/Arial Unicode.ttf", Origin::User),
        ("/Users/u/Library/Fonts/Craft-Roboto-Roboto.ttf", Origin::FontStore),
        ("/Users/u/Library/Fonts/Hack-Regular.ttf", Origin::User),
        ("/System/Library/FontsExtra/a.ttf", Origin::User),
    ];
    for (path, origin) in cases {
        assert_eq!(mac.origin(Path::new(path)), origin, "{path}");
    }

    let windows = Places {
        os: Os::Windows,
        shipped: vec![r"C:\Windows\Fonts".into()],
        store: Some(r"C:\Users\u\AppData\Local\Microsoft\Windows\Fonts\Craft".into()),
    };
    let cases = [
        (r"C:\WINDOWS\FONTS\arial.ttf", Origin::OsShipped),
        (r"\\?\C:\Windows\Fonts\arial.ttf", Origin::OsShipped),
        (r"C:\Windows\FontsOld\arial.ttf", Origin::User),
        (r"C:\Users\u\AppData\Local\Microsoft\Windows\Fonts\Craft\Roboto\Roboto.ttf", Origin::FontStore),
        (r"C:\Users\u\AppData\Local\Microsoft\Windows\Fonts\Hack-Regular.ttf", Origin::User),
    ];
    for (path, origin) in cases {
        assert_eq!(windows.origin(Path::new(path)), origin, "{path}");
    }

    let linux = Places { os: Os::Unix, shipped: Vec::new(), store: Some("/home/u/.local/share/fonts/Craft".into()) };
    assert_eq!(linux.origin(Path::new("/home/u/.local/share/fonts/Craft/Roboto/Roboto.ttf")), Origin::FontStore);
    assert_eq!(linux.origin(Path::new("/home/u/.local/share/fonts/Hack-Regular.ttf")), Origin::User);
    assert_eq!(linux.origin(Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")), Origin::User);

    let mut env = FontEnv::from_process();
    env.os = Os::Unix;
    env.root = "/r".into();
    let linux = Places::for_env(&env, Some("/home/u/.local/share/fonts/Craft".into()));
    let cases = [
        ("/r/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", Origin::OsShipped),
        ("/r/usr/X11R6/lib/X11/fonts/TTF/a.ttf", Origin::OsShipped),
        ("/r/usr/local/share/fonts/a.ttf", Origin::User),
        ("/r/usr/share/fontsextra/a.ttf", Origin::User),
        ("/home/u/.local/share/fonts/a.ttf", Origin::User),
        ("/home/u/.fonts/a.ttf", Origin::User),
        ("/home/u/.local/share/fonts/Craft/Roboto/Roboto.ttf", Origin::FontStore),
    ];
    for (path, origin) in cases {
        assert_eq!(linux.origin(Path::new(path)), origin, "{path}");
    }
}
