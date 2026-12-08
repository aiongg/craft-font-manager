//! The window's body: the library's notices over the picked view, which is the library's
//! families or the Fonts panel, all under a veil that takes folders dropped on the window.

use std::borrow::Cow;
use std::sync::Arc;

use craft::behavior::{DisplayOrder, ItemSource};
use craft::egui::Ui;
use craft::font_manager::Tab;
use craft::theme::variant::Tone;
use craft::ui::contract::{Show as _, ShowCollection as _};
use craft::ui::list::{List, ListRow};
use craft::ui::notices::{Notice, NoticeAction, NoticeLayout};
use craft::ui::popover::DropVeil;
use craft::ui::runtime::env::Env;
use craft_font_library::FamilyKey;

use super::{Action, Library, Place, Problem, Source, Why};
use crate::fonts::FontsView;
use crate::words::LibraryWords;

/// Fills the body with the library's notices and the place the sidebar picked.
pub fn show(ui: &mut Ui, library: &mut Library, fonts: &mut FontsView) {
    let words = Env::of(ui).words::<LibraryWords>().clone();
    DropVeil::new(words.drop_folders.clone()).show_with_files(ui, |ui, dropped| {
        if let Some(dropped) = dropped {
            let paths: Vec<_> = dropped.files.iter().filter_map(|file| file.path.clone()).collect();
            if !paths.is_empty() {
                library.ask(Action::AddFolders(paths));
            }
        }
        notices(ui, library, &words);
        match library.place.clone() {
            Place::Source(source) => {
                fonts.set_tab(match source {
                    Source::Catalogue => Tab::Catalogue,
                    Source::Installed => Tab::Installed,
                });
                fonts.show(ui);
            }
            Place::Library(_) if library.marks().data().folders.is_empty() => {
                let out = Notice::new(Tone::Neutral, words.empty_text.clone())
                    .layout(NoticeLayout::Centred)
                    .title(words.empty_title.clone())
                    .action(NoticeAction::new(words.add_folder.clone()))
                    .show(ui);
                if out.action.is_some() {
                    library.ask(Action::PickFolder);
                }
            }
            Place::Library(_) => families(ui, library, &words),
        }
    });
}

/// The notices over the view: reading progress, folders that can't be reached, user data that
/// did not load cleanly, and the last problem.
fn notices(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let env = Env::of(ui);
    if let Some(progress) = library.status().progress {
        let (done, total) = (env.format().integer(progress.done as u64), env.format().integer(progress.total as u64));
        Notice::new(Tone::Info, words.reading.fill(&[("done", &done), ("total", &total)])).layout(NoticeLayout::Bar).show(ui);
    }
    let unavailable = &library.status().unavailable;
    if !unavailable.is_empty() {
        let count = unavailable.len() as u64;
        let lines: Vec<String> = unavailable.iter().map(|path| path.display().to_string()).collect();
        Notice::new(Tone::Warn, words.unavailable_notice.text(count, &env.format().integer(count))).layout(NoticeLayout::Bar).lines(lines).show(ui);
    }
    if library.marks().read_only().is_some() {
        let out = Notice::new(Tone::Warn, words.read_only_text.clone())
            .layout(NoticeLayout::Bar)
            .title(words.read_only_title.clone())
            .action(NoticeAction::new(words.restore_backup.clone()))
            .action(NoticeAction::new(words.start_over.clone()))
            .show(ui);
        match out.action {
            Some(0) => library.ask(Action::RestoreBackup),
            Some(1) => library.ask(Action::StartOver),
            _ => {}
        }
    }
    if let Some(problem) = library.problem() {
        let why = |why: &Why| match why {
            Why::ReadOnly => words.why_read_only.as_str().to_owned(),
            Why::NoBackup => words.why_no_backup.as_str().to_owned(),
            Why::BackupUnusable => words.why_backup_unusable.as_str().to_owned(),
            Why::Other(text) => text.clone(),
        };
        let message = match problem {
            Problem::NotFolders => words.not_folders.as_str().to_owned(),
            Problem::Change(e) => words.change_failed.fill(&[("error", &why(e))]).to_string(),
            Problem::Recovery(e) => words.recovery_failed.fill(&[("error", &why(e))]).to_string(),
        };
        if Notice::new(Tone::Bad, message).layout(NoticeLayout::Bar).dismiss().show(ui).dismissed {
            library.ask(Action::Dismiss);
        }
    }
}

/// One family of the list: its key, name and number of styles.
struct FamilyRow {
    key: FamilyKey,
    name: Arc<str>,
    styles: u64,
}

struct Families(Vec<FamilyRow>);

impl DisplayOrder<FamilyKey> for Families {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> FamilyKey {
        self.0.get(at).map_or_else(|| FamilyKey(Arc::from("")), |row| row.key.clone())
    }

    fn index_of(&self, key: &FamilyKey) -> Option<usize> {
        self.0.iter().position(|row| row.key == *key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0.get(at).map(|row| Cow::Borrowed(&*row.name))
    }
}

impl ItemSource<FamilyKey> for Families {}

/// The families of the picked view, by name.
fn families(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let results = library.results();
    let snapshot = Arc::clone(library.snapshot());
    let rows = Families(
        results
            .families(&snapshot)
            .map(|family| FamilyRow {
                key: family.key.clone(),
                name: Arc::clone(&family.name),
                styles: u64::from(family.faces.end - family.faces.start),
            })
            .collect(),
    );
    let env = Env::of(ui);
    let format = env.format();
    List::new(words.families.clone()).empty(words.no_families.clone()).type_ahead(true).show_items(ui, &rows, &mut |_, item| {
        let Some(row) = rows.0.get(item.at) else { return ListRow::new(words.no_families.clone()) };
        ListRow::new(row.name.to_string()).trailing(words.styles.text(row.styles, &format.integer(row.styles)))
    });
}
