#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
// No console window behind the app in Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Craft Font Manager: the fonts the Craft App Suite's apps can use, and the font collections to
//! add to the suite's font store.

mod app;
mod fonts;
mod library;
mod look;
mod menus;
mod prefs;
mod words;

use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use craft::behavior::placement::Defaults;
use craft::ui::shell::app::{AppSpec, run};
use craft::window::restore::Store;

/// The Wayland app id and the name eframe keeps the app under.
const APP_ID: &str = "ai.storyteller.craft-font-manager";
/// The product name, in the window title.
const NAME: &str = "Craft Font Manager";

fn main() -> ExitCode {
    // The launcher reads the installed version from this line.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("craft-font-manager {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    env_logger::init();
    if std::env::args().nth(1).as_deref() == Some("--deactivate-all") {
        return deactivate_all();
    }
    let placement = Arc::new(Mutex::new(Store::open(prefs::SETTINGS_ID)));
    let spec = AppSpec::new(APP_ID, NAME, Defaults::new([1180.0, 760.0], [720.0, 480.0])).placement(placement);
    match run(spec, app::FontManager::new) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("craft-font-manager: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `--deactivate-all`: deactivates every font the app activated, without a window, for
/// uninstallers. Fails while the app runs.
fn deactivate_all() -> ExitCode {
    let data = match prefs::data_place() {
        prefs::DataPlace::Nowhere => None,
        prefs::DataPlace::At { .. } => craft::settings::paths::data_dir(prefs::SETTINGS_ID),
    };
    let Some(dir) = data.map(|d| d.join(craft_font_activation::FOLDER)).filter(|d| d.is_dir()) else {
        println!("craft-font-manager: no fonts are active");
        return ExitCode::SUCCESS;
    };
    match craft_font_activation::deactivate_everything(dir, &*craft_font_activation::for_this_system()) {
        Ok(files) => {
            println!("craft-font-manager: deactivated every font ({files} files)");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("craft-font-manager: fonts could not be deactivated: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    /// Two egui revisions in one build give two incompatible `Ui` types, and `[patch]` applies only
    /// at the workspace root, so the patches here must follow craft-libs' pins.
    #[test]
    fn egui_and_winit_come_from_the_forks_craft_libs_pins() {
        if let Err(e) = craft::egui_fork::check_lockfile(include_str!("../../../Cargo.lock")) {
            panic!("Cargo.lock: {e}");
        }
    }
}
