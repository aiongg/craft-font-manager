//! The suite's appearance: the theme, mode, contrast and sizes the user chose in any Craft app
//! (`selection.json` of the suite folder), followed while the app runs. The app writes it only
//! through the Appearance page of the settings; fields nobody chose show the app's defaults.

use std::sync::Arc;

use craft::egui::Context;
use craft::theme::{AppDefaults, AppSizes, ComponentSet, Mode, ModeChoice, Selection, Size, ThemeId, ThemePair, resolve_selection};
use craft::theme_store::{SelectionChange, StoreOptions, SuiteClient, SuiteDir, SuiteView, SuiteWatch};
use craft::ui::runtime::env::{RootEnv, system_appearance};

/// The suite's selection as the root values the runtime reads.
pub struct SuiteLook {
    client: SuiteClient,
    defaults: AppDefaults,
    /// What `root` was built for: the selection and the generation of the OS's appearance.
    built_for: Option<(Selection, u64)>,
    root: RootEnv,
}

impl SuiteLook {
    /// Follows the suite folder on a worker thread, which repaints `ctx` when the selection changes.
    pub fn open(ctx: &Context) -> Self {
        let wake = ctx.clone();
        let options = StoreOptions::new(format!("craft-font-manager {}", env!("CARGO_PKG_VERSION")));
        let watch = SuiteWatch::open(&SuiteDir::resolve(false), options, move || wake.request_repaint());
        let defaults = AppDefaults {
            theme: ThemePair::same(ThemeId::suite_default()),
            mode: ModeChoice::System,
            size: Size::Comfortable,
            sizes: AppSizes::default(),
            set: ComponentSet::default(),
        };
        SuiteLook { client: SuiteClient::new(watch), defaults, built_for: None, root: RootEnv::new() }
    }

    /// A suite kept in memory, for tests.
    #[cfg(test)]
    pub fn memory() -> Self {
        let defaults = AppDefaults {
            theme: ThemePair::same(ThemeId::suite_default()),
            mode: ModeChoice::System,
            size: Size::Comfortable,
            sizes: AppSizes::default(),
            set: ComponentSet::default(),
        };
        SuiteLook { client: SuiteClient::new(SuiteWatch::memory()), defaults, built_for: None, root: RootEnv::new() }
    }

    /// The suite as the Appearance page reads it, with the changes on their way applied. A size
    /// set nobody chose shows as the app's own, which the window uses, rather than the page's
    /// fallback.
    pub fn view(&self) -> SuiteView {
        let mut view = self.client.view();
        view.shown.size = view.shown.size.or(Some(self.defaults.size));
        view
    }

    /// Sends the user's change to the suite; it shows in the window once the suite accepts it.
    pub fn change(&mut self, change: SelectionChange) {
        self.client.change(change);
    }

    /// This frame's root values, built again only when the selection or the OS's appearance moved.
    pub fn root(&mut self, ctx: &Context) -> &RootEnv {
        let changed = self.client.sync();
        let system = system_appearance(ctx);
        let stale = self.built_for.as_ref().is_none_or(|(_, generation)| *generation != system.generation);
        if changed || stale {
            let selection = self.client.shown().with_defaults(&self.defaults);
            if self.built_for.as_ref().is_none_or(|built| built != &(selection.clone(), system.generation)) {
                // The pair's slot for the mode shown; `System` with no answer from the OS is light, as in `RootEnv`.
                let shown = resolve_selection(&selection, system.appearance, Mode::Light, &self.defaults, None, &mut |id| self.client.theme(id));
                let mut root = if shown.theme.is_builtin() {
                    RootEnv::new().theme(shown.theme)
                } else {
                    match self.client.theme(&shown.theme) {
                        Some(def) => RootEnv::new().library_theme(Arc::new(def)),
                        None => RootEnv::new(),
                    }
                };
                root = root.mode(selection.mode).contrast(selection.contrast).density(selection.size).set(selection.set);
                root.text_size = selection.text_size;
                root.motion = selection.motion;
                self.root = root;
                self.built_for = Some((selection, system.generation));
            }
        }
        &self.root
    }
}
