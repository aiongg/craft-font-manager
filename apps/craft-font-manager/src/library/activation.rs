//! Font activation in the window: the activation worker over the library's snapshots, each
//! family's activation summary for the views and the badges, and the changes the activation
//! commands ask for.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::font_catalog::{Catalog, FontEnv};
use craft::font_store::OsFontFolder;
use craft::settings::paths;
use craft::ui::contract::{Politeness, announce};
use craft::ui::runtime::env::Label;
use craft_font_activation::conflicts::{Places, system_catalog};
use craft_font_activation::{ActivationService, ActivationState, Blocked, Config, Disabled, FaceState, OsFonts, ReadOnly, Refused, Request};
use craft_font_library::{ActivationIndex, FaceActivity, FaceId, FamilyKey, Snapshot, Status, View};

use super::Library;
use crate::prefs::{self, DataPlace};
use crate::words::LibraryWords;

/// What the worker needs from the app, before it starts.
pub struct Setup {
    os: Box<dyn OsFonts>,
    dir: PathBuf,
    catalog: Catalog,
    places: Places,
    link_dir: Option<PathBuf>,
    scratch: Option<Scratch>,
}

impl Setup {
    /// The backend of this system with its ledger in the app's data folder; the `Disabled`
    /// backend when the settings keep nothing (`place` is `Nowhere`) or there is no data folder.
    pub fn for_app(place: &DataPlace) -> Setup {
        let dir = match place {
            DataPlace::Nowhere => None,
            DataPlace::At { .. } => paths::data_dir(prefs::SETTINGS_ID).map(|dir| dir.join(craft_font_activation::FOLDER)),
        };
        let env = FontEnv::from_process();
        let Some(dir) = dir else { return Setup::disabled(&env) };
        let store = OsFontFolder::for_env(&env).ok().map(|folder| folder.dir().to_path_buf());
        let places = Places::for_env(&env, store);
        let (os, link_dir) = system_backend();
        Setup { os, dir, catalog: system_catalog(), places, link_dir, scratch: None }
    }

    /// Activation that changes nothing, with its ledger in a scratch folder that goes when the
    /// worker does.
    fn disabled(env: &FontEnv) -> Setup {
        let scratch = Scratch(std::env::temp_dir().join(format!("craft-font-manager-activation-{}", std::process::id())));
        Setup {
            os: Box::new(Disabled),
            dir: scratch.0.clone(),
            catalog: Catalog::of_files(Vec::new()),
            places: Places::for_env(env, None),
            link_dir: None,
            scratch: Some(scratch),
        }
    }

    /// The backend `os` with its ledger in `dir`, and no installed fonts to conflict with.
    #[cfg(test)]
    pub fn with(os: Box<dyn OsFonts>, dir: PathBuf) -> Setup {
        Setup::with_installed(os, dir, Vec::new())
    }

    /// Like [`Setup::with`], with the font files `installed` on the system.
    #[cfg(test)]
    pub fn with_installed(os: Box<dyn OsFonts>, dir: PathBuf, installed: Vec<PathBuf>) -> Setup {
        let env = FontEnv::from_process();
        Setup { os, dir, catalog: Catalog::of_files(installed), places: Places::for_env(&env, None), link_dir: None, scratch: None }
    }
}

/// This system's backend, and its folder of links in the user's fonts where it has one.
#[cfg(target_os = "macos")]
fn system_backend() -> (Box<dyn OsFonts>, Option<PathBuf>) {
    (Box::new(craft_font_activation::backend::MacOs::new()), None)
}

/// This system's backend, and its folder of links in the user's fonts where it has one.
#[cfg(windows)]
fn system_backend() -> (Box<dyn OsFonts>, Option<PathBuf>) {
    (Box::new(craft_font_activation::backend::Windows::new()), None)
}

/// This system's backend, and its folder of links in the user's fonts where it has one.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
fn system_backend() -> (Box<dyn OsFonts>, Option<PathBuf>) {
    let linux = craft_font_activation::backend::Linux::from_process();
    let link_dir = linux.folder().map(Path::to_path_buf);
    (Box::new(linux), link_dir)
}

/// A system without a backend: activation says it is unsupported.
#[cfg(not(any(target_os = "macos", windows, all(unix, not(any(target_os = "ios", target_os = "android"))))))]
fn system_backend() -> (Box<dyn OsFonts>, Option<PathBuf>) {
    (Box::new(Disabled), None)
}

/// A folder of the worker's own, removed when dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The faces of the last request, until none of them waits.
struct Batch {
    activate: bool,
    faces: Vec<FaceId>,
}

/// The result of a finished request, for the live region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// It activated; else it deactivated.
    pub activate: bool,
    /// The faces that ended where the request asked.
    pub done: usize,
    /// The faces that did not.
    pub skipped: usize,
}

/// The activation worker and what the window reads of it.
pub struct Activation {
    service: ActivationService,
    state: Arc<ActivationState>,
    /// The snapshot generation and unavailable folders the worker last heard of.
    sent: (u64, Vec<PathBuf>),
    index: Arc<ActivationIndex>,
    /// The state and snapshot generations the index was made from.
    index_key: (u64, u64),
    batch: Option<Batch>,
    outcome: Option<Outcome>,
    // Dropped after the service, whose worker holds the folder.
    _scratch: Option<Scratch>,
}

impl Activation {
    /// Starts the worker of `setup` over `snapshot`; it calls `wake` when it publishes a state.
    pub fn start(setup: Setup, snapshot: Arc<Snapshot>, wake: craft_font_library::Wake) -> Activation {
        let Setup { os, dir, catalog, places, link_dir, scratch } = setup;
        let generation = snapshot.generation;
        let service = ActivationService::start(Config { dir, os, catalog, places, link_dir, snapshot }, wake);
        Activation {
            state: service.state(),
            service,
            sent: (generation, Vec::new()),
            index: Arc::new(ActivationIndex::default()),
            index_key: (u64::MAX, u64::MAX),
            batch: None,
            outcome: None,
            _scratch: scratch,
        }
    }

    /// Tells the worker about a new library snapshot `library`, reads its newest state, and makes
    /// the index of `shown` again when either changed. Returns whether the index changed.
    pub fn sync(&mut self, library: &Arc<Snapshot>, status: &Status, shown: &Snapshot) -> bool {
        if self.sent.0 != library.generation || self.sent.1 != status.unavailable {
            self.sent = (library.generation, status.unavailable.clone());
            self.service.send(Request::LibraryChanged(Arc::clone(library), status.clone()));
        }
        self.state = self.service.state();
        self.settle_batch();
        let key = (self.state.generation, shown.generation);
        if key == self.index_key {
            return false;
        }
        self.index_key = key;
        let state = &self.state;
        self.index = Arc::new(ActivationIndex::build(shown, |face| activity(state.face(face))));
        true
    }

    fn settle_batch(&mut self) {
        let Some(batch) = &self.batch else { return };
        if batch.faces.iter().any(|&face| *self.state.face(face) == FaceState::Pending) {
            return;
        }
        let reached = |state: &FaceState| match batch.activate {
            true => matches!(state, FaceState::Active | FaceState::Implied),
            false => matches!(state, FaceState::Inactive | FaceState::Implied),
        };
        let done = batch.faces.iter().filter(|&&face| reached(self.state.face(face))).count();
        self.outcome = Some(Outcome { activate: batch.activate, done, skipped: batch.faces.len() - done });
        self.batch = None;
    }

    /// The summary of every family of the shown snapshot.
    pub fn index(&self) -> &Arc<ActivationIndex> {
        &self.index
    }

    /// The state as last read.
    pub fn state(&self) -> &ActivationState {
        &self.state
    }

    /// The state as last read, to keep.
    pub fn state_arc(&self) -> Arc<ActivationState> {
        Arc::clone(&self.state)
    }

    /// Why activation can't be changed now, in the words of `words`; `None` while it can.
    pub fn refused(&self, words: &LibraryWords) -> Option<Label> {
        let label = match self.state.refused.as_ref()? {
            Refused::ReadOnly(ReadOnly::OtherInstance) => words.activation_elsewhere.clone(),
            Refused::ReadOnly(why) => Label::from(words.activation_read_only.fill(&[("reason", &why.to_string())]).to_string()),
            Refused::Unsupported(why) => Label::from(words.activation_unsupported.fill(&[("reason", why)]).to_string()),
        };
        Some(label)
    }

    /// Asks the worker to activate `faces`, or to deactivate them.
    fn change(&mut self, activate: bool, faces: Vec<FaceId>) {
        if faces.is_empty() {
            return;
        }
        self.batch = Some(Batch { activate, faces: faces.clone() });
        self.service.send(if activate { Request::Activate(faces) } else { Request::Deactivate(faces) });
        self.state = self.service.state();
    }

    /// Asks the worker to deactivate every face.
    fn deactivate_all(&mut self) {
        let faces: Vec<FaceId> =
            self.state.faces().filter(|(_, state)| !matches!(state, FaceState::Installed | FaceState::Implied)).map(|(id, _)| id).collect();
        self.batch = (!faces.is_empty()).then_some(Batch { activate: false, faces });
        self.service.send(Request::DeactivateAll);
        self.state = self.service.state();
    }

    /// Sends `request` to the worker as it is: the answers to a decision and the commands that
    /// need no bookkeeping here.
    pub fn request(&mut self, request: Request) {
        self.service.send(request);
        self.state = self.service.state();
    }

    /// What the app does as it quits; see [`ActivationService::quit`].
    pub fn quit(&self, deactivate_all: bool) -> bool {
        self.service.quit(deactivate_all)
    }

    /// The result of the last request once it finished, once.
    pub fn take_outcome(&mut self) -> Option<Outcome> {
        self.outcome.take()
    }

    /// Waits until the worker handled every request, at most `timeout`.
    #[cfg(test)]
    pub fn wait_idle(&self, timeout: std::time::Duration) -> bool {
        self.service.wait_idle(timeout)
    }
}

/// Where `state` stands for views, smart filters and badges.
pub fn activity(state: &FaceState) -> FaceActivity {
    match state {
        FaceState::Inactive => FaceActivity::Inactive,
        FaceState::Pending => FaceActivity::Pending,
        FaceState::Active => FaceActivity::Active,
        FaceState::Implied => FaceActivity::Implied,
        FaceState::Installed => FaceActivity::Installed,
        FaceState::Waiting(_) => FaceActivity::Waiting,
        FaceState::Blocked(Blocked::Conflict(_)) => FaceActivity::Conflict,
        FaceState::Blocked(Blocked::Damaged(_)) => FaceActivity::Damaged,
        FaceState::Failed(_) => FaceActivity::Failed,
        FaceState::Unsupported(_) => FaceActivity::Unsupported,
    }
}

/// What an activation command acts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// These families.
    Families(Vec<FamilyKey>),
    /// These faces.
    Faces(Vec<FaceId>),
    /// The faces a sidebar view holds now.
    View(View),
}

/// What an activation command does to its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Activate,
    Deactivate,
    /// Deactivate when every face that can be is active or wanted, else activate.
    Toggle,
}

impl Library {
    /// The faces `target` stands for now. A collection, a tag or the favourites gives the faces
    /// it holds, a folder the faces with a copy in it, any other view all faces of its families.
    pub(crate) fn target_faces(&mut self, target: &Target) -> Vec<FaceId> {
        let snapshot = Arc::clone(&self.snapshot);
        let present = |faces: &[FaceId]| faces.iter().copied().filter(|&face| snapshot.face(face).is_some()).collect();
        let data = self.marks.data();
        match target {
            Target::Families(keys) => super::view::faces_of(&snapshot, keys),
            Target::Faces(faces) => present(faces),
            Target::View(View::Collection(id)) => data.collections.iter().find(|c| c.id == *id).map_or_else(Vec::new, |c| present(&c.members)),
            Target::View(View::Tag(id)) => data.tags.iter().find(|t| t.id == *id).map_or_else(Vec::new, |t| present(&t.members)),
            Target::View(View::Favourites) => present(&data.favourites),
            Target::View(View::Folder(path)) => faces_in(&snapshot, path),
            Target::View(view) => {
                let results = self.query.view(&snapshot, &self.marks, view);
                let keys: Vec<FamilyKey> = results.keys(&snapshot).cloned().collect();
                super::view::faces_of(&snapshot, &keys)
            }
        }
    }

    /// Carries out `change` on the faces of `target` that activation can change.
    pub(crate) fn change_activation(&mut self, target: &Target, change: Change) {
        if self.activation.state().refused.is_some() {
            return;
        }
        let state = Arc::clone(&self.activation.state);
        let faces: Vec<FaceId> = self
            .target_faces(target)
            .into_iter()
            .filter(|&face| !matches!(state.face(face), FaceState::Installed | FaceState::Unsupported(_)))
            .collect();
        let activate = match change {
            Change::Activate => true,
            Change::Deactivate => false,
            Change::Toggle => !faces.iter().all(|&face| {
                matches!(
                    state.face(face),
                    FaceState::Active
                        | FaceState::Implied
                        | FaceState::Pending
                        | FaceState::Waiting(_)
                        | FaceState::Blocked(_)
                        | FaceState::Failed(_)
                )
            }),
        };
        self.activation.change(activate, faces);
    }

    /// Deactivates every face.
    pub(crate) fn deactivate_all(&mut self) {
        if self.activation.state().refused.is_none() {
            self.activation.deactivate_all();
        }
    }

    /// Announces the result of the last activation request once it finished.
    pub fn announce_activation(&mut self, ctx: &craft::egui::Context, words: &LibraryWords, format: &craft::i18n::Format) {
        super::activation_ui::announce_changes(self, ctx, words, format);
        let Some(outcome) = self.activation.take_outcome() else { return };
        let done = outcome.done as u64;
        let template = if outcome.activate { &words.fonts_activated } else { &words.fonts_deactivated };
        let mut text = template.text(done, &format.integer(done)).to_string();
        if outcome.skipped > 0 {
            let skipped = outcome.skipped as u64;
            text.push_str(words.outcome_join.as_str());
            text.push_str(&words.fonts_skipped.text(skipped, &format.integer(skipped)));
        }
        announce(ctx, text, Politeness::Polite);
    }
}

/// The faces of `snapshot` with a copy in the folder `path` or below it.
fn faces_in(snapshot: &Snapshot, path: &Path) -> Vec<FaceId> {
    snapshot
        .faces
        .iter()
        .filter(|face| snapshot.copies(face).iter().any(|copy| snapshot.files.get(copy.file as usize).is_some_and(|f| f.key.path.starts_with(path))))
        .map(|face| face.id)
        .collect()
}
