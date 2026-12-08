//! The app: the services it installs (the Host, settings, the suite's appearance) and the window's shell over its views.

use std::sync::Arc;
use std::time::Instant;

use craft::egui::{Context, Ui};
use craft::font_manager::{FontsPanelWords, install_interface_fonts};
use craft::host::ThreadJobs;
use craft::i18n::Direction;
use craft::prelude::{AppInfo, Host};
use craft::settings::{SaveStatus, SharedSettings};
use craft::ui::fonts::EmbeddedFace;
use craft::ui::runtime::env::{Env, WindowKey};
use craft::ui::runtime::frame::FrameInput;
use craft::ui::shell::AppShell;
use craft::ui::shell::app::ShellApp;
use craft::ui::shell::embed::CloseDecision;

use crate::fonts::FontsView;
use crate::look::SuiteLook;
use crate::prefs::{self, Prefs};
use crate::words;

/// craft-fonts' interface faces (build.rs); empty unless built with `CRAFT_FONTS_DIR`.
static CRAFT_FONTS: &[EmbeddedFace] = include!(concat!(env!("OUT_DIR"), "/craft_fonts.rs"));

/// What the window shows. The shell hands it to each region it lays out.
pub struct Views {
    fonts: FontsView,
}

/// The app `run` drives.
pub struct FontManager {
    ctx: Context,
    host: Arc<Host>,
    settings: SharedSettings<Prefs>,
    look: SuiteLook,
    direction: Direction,
    views: Views,
}

impl FontManager {
    /// Builds the app on `ctx`, where the runtime is installed already.
    pub fn new(ctx: &Context) -> Self {
        let settings = prefs::open();
        let i18n = Arc::new(words::catalogs());
        let app = AppInfo { id: prefs::SETTINGS_ID, name: crate::NAME, version: env!("CARGO_PKG_VERSION") };
        // The language is the system's, among the ones the catalogs offer.
        let host = Host::builder(app).i18n(Arc::clone(&i18n)).settings(Arc::new(settings.clone())).jobs(Arc::new(ThreadJobs)).build();
        let language = host.language_code().to_owned();
        let direction = if i18n.rtl(host.lang()) { Direction::Rtl } else { Direction::Ltr };
        install_interface_fonts(ctx, &language, CRAFT_FONTS);
        FontManager {
            ctx: ctx.clone(),
            host: Arc::new(host),
            settings,
            look: SuiteLook::open(ctx),
            direction,
            views: Views { fonts: FontsView::new(ctx, &language) },
        }
    }
}

impl ShellApp for FontManager {
    fn frame_input(&mut self) -> FrameInput {
        let root = self.look.root(&self.ctx).clone().direction(self.direction);
        FrameInput::new(root).host(Arc::clone(&self.host))
    }

    fn tick(&mut self, now: Instant) -> Option<Instant> {
        let tick = self.settings.lock().tick(now);
        if let SaveStatus::Failed(e) = &tick.status {
            log::warn!("settings not saved: {e}");
        }
        tick.next_deadline
    }

    fn close_requested(&mut self) -> CloseDecision {
        if let Err(e) = self.settings.lock().flush() {
            log::warn!("settings not saved: {e}");
        }
        CloseDecision::Close
    }

    fn ui(&mut self, ui: &mut Ui) {
        let fonts = Env::of(ui).words::<FontsPanelWords>().panel.clone();
        AppShell::new(WindowKey::main()).body_label(fonts).body(|ui, _, views: &mut Views| views.fonts.show(ui)).show(ui, &mut self.views);
    }
}
