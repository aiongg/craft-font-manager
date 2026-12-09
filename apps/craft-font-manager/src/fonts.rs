//! The font browser: craft-libs' Fonts panel over the installed fonts and the suite's font store.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use craft::egui::{Context, Ui};
use craft::font_manager::craft_font_catalog::Watch;
use craft::font_manager::store::{Installer, NoStore, SuiteStore};
use craft::font_manager::{Catalog, FontsPanel, FontsPanelView, Options, Tab};

/// How often the catalog looks for fonts another Craft app installed or removed.
const CATALOG_WATCH: Duration = Duration::from_secs(2);

/// The Fonts panel and what it reads.
pub struct FontsView {
    panel: FontsPanel,
    /// The display name of each source of the panel's index, by its ID.
    collections: Arc<HashMap<String, String>>,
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
        let collections =
            index.as_ref().map_or_else(|_| HashMap::new(), |index| index.sources().iter().map(|s| (s.id.clone(), s.name.clone())).collect());
        let mut panel = FontsPanel::new(Options::new(Arc::clone(&catalog), installer, index));
        panel.use_default_filters(language);
        let wake = ctx.clone();
        let watch = catalog.watch(CATALOG_WATCH, move |_| wake.request_repaint());
        FontsView { panel, collections: Arc::new(collections), _watch: watch }
    }

    /// The display name of each collection fonts are downloaded from ("Google Fonts", "Noto"), by
    /// the source ID the font store records.
    pub fn collections(&self) -> Arc<HashMap<String, String>> {
        Arc::clone(&self.collections)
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
