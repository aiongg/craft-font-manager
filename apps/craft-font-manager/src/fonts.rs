//! The font browser: craft-libs' Fonts panel over the installed fonts and the suite's font store.

use std::sync::Arc;
use std::time::Duration;

use craft::egui::{Context, Ui};
use craft::font_manager::craft_font_catalog::Watch;
use craft::font_manager::store::{Installer, NoStore, SuiteStore};
use craft::font_manager::{Catalog, FontsPanel, FontsPanelView, Options, Tab};
use craft::font_store::{Family as IndexFamily, Index};
use craft_font_library::traits::script_codes;
use craft_font_library::{Category, ClassHints, FamilyKey};

use crate::library::sources::Collection;

/// How often the catalog looks for fonts another Craft app installed or removed.
const CATALOG_WATCH: Duration = Duration::from_secs(2);

/// The Fonts panel and what it reads.
pub struct FontsView {
    panel: FontsPanel,
    /// The sources of the panel's index, in its order.
    collections: Arc<[Collection]>,
    /// The categories and main scripts the index gives its families.
    hints: Arc<ClassHints>,
    /// Repaints the window when the installed fonts change while it is idle.
    _watch: Watch,
}

impl FontsView {
    /// The panel over the process's font catalog and the user's font store, with the catalogue
    /// filtered to the interface language `language`. Nothing is downloaded until the user allows
    /// it in the panel; previews use the service craft-font-store finds configured (its
    /// environment variable or the user's setting), and none without one.
    pub fn new(ctx: &Context, language: &str) -> Self {
        let catalog = Arc::clone(Catalog::global());
        catalog.scan_in_background();
        let installer: Arc<dyn Installer> = match SuiteStore::for_user(Arc::clone(&catalog)) {
            Some(store) => Arc::new(store),
            None => {
                log::warn!("no folder for the suite's font store: fonts can't be installed");
                Arc::new(NoStore)
            }
        };
        let index = installer.indexes().map_err(|e| e.to_string());
        let collections: Arc<[Collection]> = index.as_ref().map_or_else(
            |_| Arc::from(Vec::new()),
            |index| index.sources().iter().map(|s| Collection { id: s.id.clone(), name: s.name.clone(), families: s.families }).collect(),
        );
        let hints = Arc::new(index.as_ref().map_or_else(|_| ClassHints::new(), class_hints));
        let mut panel = FontsPanel::new(Options::new(Arc::clone(&catalog), installer, index));
        panel.use_default_filters(language);
        let wake = ctx.clone();
        let watch = catalog.watch(CATALOG_WATCH, move |_| wake.request_repaint());
        FontsView { panel, collections, hints, _watch: watch }
    }

    /// The collections fonts are downloaded from ("Google Fonts", "Noto"), in the index's order.
    pub fn collections(&self) -> Arc<[Collection]> {
        Arc::clone(&self.collections)
    }

    /// The categories and main scripts the index gives its families, for the library.
    pub fn class_hints(&self) -> Arc<ClassHints> {
        Arc::clone(&self.hints)
    }

    /// Shows `tab` of the panel.
    pub fn set_tab(&mut self, tab: Tab) {
        if self.panel.tab() != tab {
            self.panel.set_tab(tab);
        }
    }

    /// Fills `ui` with the panel.
    pub fn show(&mut self, ui: &mut Ui) {
        FontsPanelView::new(&mut self.panel).show(ui);
    }
}

/// The category and main script of each family `index` lists, by family name; a name in two
/// sources takes the first one's.
fn class_hints(index: &Index) -> ClassHints {
    let mut hints = ClassHints::new();
    for family in index.families() {
        let hint = (category_of(family), main_script_of(family.sample_script.as_deref()));
        if hint != (None, 0) {
            hints.entry(FamilyKey::of(&family.family)).or_insert(hint);
        }
    }
    hints
}

/// The category of an index family: symbols, maths or emoji when those are all the scripts it
/// lists, otherwise its first category.
fn category_of(family: &IndexFamily) -> Option<Category> {
    let has = |code: &str| family.scripts.iter().any(|have| have == code);
    if !family.scripts.is_empty() && family.scripts.iter().all(|code| matches!(code.as_str(), "Zsye" | "Zmth" | "Zsym")) {
        return Some(if has("Zsye") {
            Category::Emoji
        } else if has("Zmth") {
            Category::Maths
        } else {
            Category::Symbols
        });
    }
    match family.categories.first()?.as_str() {
        "SANS_SERIF" => Some(Category::Sans),
        "SERIF" => Some(Category::Serif),
        "DISPLAY" => Some(Category::Display),
        "HANDWRITING" => Some(Category::ScriptHandwriting),
        "MONOSPACE" => Some(Category::Mono),
        _ => None,
    }
}

/// The main-script bit of an index family's sample script; the library tells Japanese by
/// Hiragana, Chinese by Han and Korean by Hangul. 0 when there is none or the library doesn't
/// know it.
fn main_script_of(code: Option<&str>) -> u128 {
    let code = match code {
        Some("Jpan" | "Hrkt") => "Hira",
        Some("Hans" | "Hant") => "Hani",
        Some("Kore") => "Hang",
        Some(code) => code,
        None => return 0,
    };
    script_codes().find(|(have, _)| have.eq_ignore_ascii_case(code)).map_or(0, |(_, bit)| bit)
}
