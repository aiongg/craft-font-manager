//! The app: the services it installs (the Host, settings, the suite's appearance) and the window's shell over its views.

use std::sync::Arc;
use std::time::Instant;

use craft::dialogs::service::{FilePanels, FileService};
use craft::egui::{Context, Ui};
use craft::font_manager::{FontsPanelWords, install_interface_fonts};
use craft::host::{ThreadJobs, Wake};
use craft::i18n::Direction;
use craft::prelude::{AppInfo, Host};
use craft::settings::{SaveStatus, SharedSettings};
use craft::ui::fonts::EmbeddedFace;
use craft::ui::runtime::env::{Env, WindowKey};
use craft::ui::runtime::frame::FrameInput;
use craft::ui::runtime::words::CommonWords;
use craft::ui::shell::app::ShellApp;
use craft::ui::shell::embed::CloseDecision;
use craft::ui::shell::{AppShell, Slot, SlotSize, WindowDialogs};

use crate::fonts::FontsView;
use crate::library::{self, Library};
use crate::look::SuiteLook;
use crate::prefs::{self, Prefs};
use crate::words::{self, LibraryWords};

/// craft-fonts' interface faces (build.rs); empty unless built with `CRAFT_FONTS_DIR`.
static CRAFT_FONTS: &[EmbeddedFace] = include!(concat!(env!("OUT_DIR"), "/craft_fonts.rs"));

/// What the window shows. The shell hands it to each region it lays out.
pub struct Views {
    fonts: FontsView,
    library: Library,
}

/// The app `run` drives.
pub struct FontManager {
    ctx: Context,
    host: Arc<Host>,
    settings: SharedSettings<Prefs>,
    look: SuiteLook,
    direction: Direction,
    /// The native folder picker, which runs on the main thread.
    panels: FilePanels,
    views: Views,
}

impl FontManager {
    /// Builds the app on `ctx`, where the runtime is installed already.
    pub fn new(ctx: &Context) -> Self {
        let settings = prefs::open();
        let i18n = Arc::new(words::catalogs());
        let app = AppInfo { id: prefs::SETTINGS_ID, name: crate::NAME, version: env!("CARGO_PKG_VERSION") };
        // The language is the system's, among the ones the catalogs offer.
        let wake = ctx.clone();
        let (files, panels) = FileService::new(Wake::new(move || wake.request_repaint()));
        let host =
            Host::builder(app).i18n(Arc::clone(&i18n)).settings(Arc::new(settings.clone())).jobs(Arc::new(ThreadJobs)).files(Arc::new(files)).build();
        let language = host.language_code().to_owned();
        let direction = if i18n.rtl(host.lang()) { Direction::Rtl } else { Direction::Ltr };
        install_interface_fonts(ctx, &language, CRAFT_FONTS);
        FontManager {
            ctx: ctx.clone(),
            host: Arc::new(host),
            settings,
            look: SuiteLook::open(ctx),
            direction,
            panels,
            views: Views { fonts: FontsView::new(ctx, &language), library: Library::new(ctx, &language) },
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
        let library = self.views.library.tick(now);
        match (tick.next_deadline, library) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn close_requested(&mut self) -> CloseDecision {
        if let Err(e) = self.settings.lock().flush() {
            log::warn!("settings not saved: {e}");
        }
        self.views.library.flush();
        CloseDecision::Close
    }

    fn ui(&mut self, ui: &mut Ui) {
        let env = Env::of(ui);
        let fonts = env.words::<FontsPanelWords>().panel.clone();
        let words = env.words::<LibraryWords>().clone();
        let cancel = env.words::<CommonWords>().cancel.clone();
        let focused = ui.ctx().input(|input| input.focused);
        let shown = self.settings.lock().get().library_view.clone();
        self.views.library.view = shown.clone();
        self.views.library.sync(focused);
        let sidebar = Slot::new("library").size(SlotSize::Content).label(words.sidebar.clone());
        AppShell::new(WindowKey::main())
            .start(
                sidebar,
                |views: &Views| Some(views.library.sidebar_version()),
                |ui, _, views: &mut Views| library::sidebar::show(ui, &mut views.library),
            )
            .body_label(fonts)
            .body(|ui, _, views: &mut Views| library::view::show(ui, &mut views.library, &mut views.fonts))
            .show(ui, &mut self.views);
        if self.views.library.view != shown {
            let view = self.views.library.view.clone();
            self.settings.lock().update(|prefs| prefs.library_view = view);
        }
        let library = &mut self.views.library;
        let (host, panels) = (&self.host, &mut self.panels);
        WindowDialogs::of(ui.ctx(), &WindowKey::main()).with(|dialogs| {
            library.act(host, dialogs, &words, &cancel);
            // ShellApp gives no window handle, so the panels show free-standing.
            panels.pump_with(dialogs, None::<&eframe::Frame>);
        });
    }
}
