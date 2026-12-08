//! The settings file: `config.toml` in the folder craft-settings picks for the app. Library
//! features keep their own sections in it through the Host (the Fonts panel's is `fonts_panel`).

use craft::settings::{Location, Settings, SettingsStore, SharedSettings};
use serde::{Deserialize, Serialize};

/// The settings folder's name, and the app's id in the Host.
pub const SETTINGS_ID: &str = "craft-font-manager";

/// The app's own settings, beside the library sections.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {}

impl Settings for Prefs {
    const APP_ID: &'static str = SETTINGS_ID;
    const SCHEMA_VERSION: u32 = 1;
}

/// Opens the user's settings. Problems are logged; the store falls back to defaults, section by
/// section, and never fails.
pub fn open() -> SharedSettings<Prefs> {
    let (store, report) = SettingsStore::<Prefs>::open(Location::Auto);
    if report.has_problems() {
        log::warn!("settings: {report:?}");
    }
    SharedSettings::new(store)
}
