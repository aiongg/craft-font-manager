//! The settings file: `config.toml` in the folder craft-settings picks for the app. Library
//! features keep their own sections in it through the Host (the Fonts panel's is `fonts_panel`).

use std::path::PathBuf;

use craft::settings::paths::{self, Portable, Probe, Rule};
use craft::settings::{Location, Settings, SettingsStore, SharedSettings};
use craft_font_library::Sort;
use serde::{Deserialize, Serialize};

/// The settings folder's name, and the app's id in the Host.
pub const SETTINGS_ID: &str = "craft-font-manager";

/// The size a library view's samples start at, in points.
pub(crate) const SAMPLE_SIZE: f32 = 32.0;

/// The app's own settings, beside the library sections.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// How the library's families show.
    pub library_view: LibraryView,
    /// What the app does with active fonts.
    pub activation: ActivationPrefs,
    /// The library sidebar's width.
    pub sidebar: SidebarPrefs,
}

/// The library sidebar: `[sidebar]`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarPrefs {
    /// The width the user dragged the sidebar to, in points; none is the theme's dock column width.
    pub width: Option<f32>,
}

/// What the app does with active fonts: `[activation]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActivationPrefs {
    /// Deactivate every font when the app quits.
    pub deactivate_on_quit: bool,
}

/// How the library's families show: `[library_view]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryView {
    /// A list of families or a grid of tiles.
    pub layout: Layout,
    /// The sample text; empty shows each family's own sample for the scripts it covers.
    pub sample: String,
    /// The sample size in points.
    pub size: f32,
    /// The order of the families.
    pub sort: SortBy,
}

impl Default for LibraryView {
    fn default() -> Self {
        LibraryView { layout: Layout::default(), sample: String::new(), size: SAMPLE_SIZE, sort: SortBy::default() }
    }
}

/// How the library view lays out its families.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// One family per row.
    #[default]
    List,
    /// Families as tiles.
    Tiles,
}

/// The order of the library's families, as `config.toml` spells it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SortBy {
    /// By family name.
    #[default]
    Name,
    /// The newest first.
    RecentlyAdded,
    /// The most styles first.
    Styles,
}

impl From<SortBy> for Sort {
    fn from(sort: SortBy) -> Sort {
        match sort {
            SortBy::Name => Sort::Name,
            SortBy::RecentlyAdded => Sort::RecentlyAdded,
            SortBy::Styles => Sort::Styles,
        }
    }
}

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

/// Where the app keeps what is not a setting (the library's own data, the index cache), as the
/// settings' location rules decide it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataPlace {
    /// Nothing is read or written: the settings are isolated or in memory.
    Nowhere,
    /// The library's data in this folder, the index cache in this file (or none).
    At { library: PathBuf, cache: Option<PathBuf> },
}

/// The library's data folder and index cache. A settings folder the user chose (the environment
/// variable, a portable marker) holds the library's data too, so a portable or test profile
/// keeps its own folders; otherwise it is the platform's data folder. The index cache is in the
/// platform's cache folder. Isolated settings keep nothing.
pub fn data_place() -> DataPlace {
    let resolved = paths::resolve(SETTINGS_ID, &Portable::DEFAULT, &Location::Auto, &Probe::default());
    let cache = paths::cache_dir(SETTINGS_ID).map(|dir| dir.join("library-index.v1.bin"));
    match (resolved.rule, resolved.dir) {
        (Rule::Isolated(_) | Rule::Memory, _) => DataPlace::Nowhere,
        (Rule::Override | Rule::EnvVar(_) | Rule::Portable, Some(dir)) => DataPlace::At { library: dir.join("library"), cache },
        _ => match paths::data_dir(SETTINGS_ID) {
            Some(dir) => DataPlace::At { library: dir.join("library"), cache },
            None => DataPlace::Nowhere,
        },
    }
}
