//! The running library: its index cache and its folder watch.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use craft_font_library::{LibraryService, Options, Snapshot, Wake, WatchMode, cache};
use epaint_default_fonts::{HACK_REGULAR, UBUNTU_LIGHT};

use crate::TempDir;

/// A library over `roots` that polls its folders often, with its wakes on the returned channel.
fn start(roots: Vec<PathBuf>, cache: Option<&Path>) -> (LibraryService, Receiver<()>) {
    let (send, wakes) = mpsc::channel();
    let wake: Wake = Arc::new(move || {
        let _ = send.send(());
    });
    let options =
        Options { cache: cache.map(Path::to_path_buf), watch: WatchMode::Poll, poll_every: Duration::from_millis(50), ..Options::default() };
    (LibraryService::start(roots, options, wake), wakes)
}

/// The first published snapshot that `done` accepts, waiting at most 20 s.
fn wait_for(library: &LibraryService, wakes: &Receiver<()>, done: impl Fn(&Snapshot) -> bool) -> Arc<Snapshot> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let snapshot = library.snapshot();
        if done(&snapshot) {
            return snapshot;
        }
        let left = deadline.checked_duration_since(Instant::now()).expect("timed out waiting for the library");
        if let Err(RecvTimeoutError::Disconnected) = wakes.recv_timeout(left) {
            panic!("the library's worker stopped");
        }
    }
}

fn has_hack(snapshot: &Snapshot) -> bool {
    snapshot.families.iter().any(|f| f.name.contains("Hack"))
}

#[test]
fn an_unusable_cache_is_read_again_and_written_anew() {
    let tmp = TempDir::new();
    tmp.write("fonts/Hack-Regular.ttf", HACK_REGULAR);
    let roots = vec![tmp.0.join("fonts")];
    let path = tmp.0.join("cache").join(cache::FILE_NAME);
    let run = || {
        let (library, wakes) = start(roots.clone(), Some(&path));
        wait_for(&library, &wakes, has_hack);
    };
    run();
    let good = std::fs::read(&path).expect("shutdown writes the cache");

    let mut corrupt = good.clone();
    *corrupt.last_mut().unwrap() ^= 0xff;
    let truncated = good[..good.len() / 2].to_vec();
    for bad in [corrupt, truncated] {
        std::fs::write(&path, &bad).unwrap();
        assert!(cache::read(&path).is_err());
        run();
        let index = cache::read(&path).expect("the cache is written again");
        assert!(index.files.iter().any(|f| !f.faces.is_empty()), "the fonts were read again");
    }
}

#[test]
fn a_font_copied_into_a_watched_folder_appears() {
    let tmp = TempDir::new();
    tmp.write("fonts/Ubuntu-Light.ttf", UBUNTU_LIGHT);
    let (library, wakes) = start(vec![tmp.0.join("fonts")], None);
    let first = wait_for(&library, &wakes, |s| !s.faces.is_empty());
    assert!(!has_hack(&first));

    tmp.write("fonts/more/Hack-Regular.ttf", HACK_REGULAR);
    let later = wait_for(&library, &wakes, has_hack);
    assert!(later.generation > first.generation);
}
