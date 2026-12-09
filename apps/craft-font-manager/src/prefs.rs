//! The settings file: `config.toml` in the folder craft-settings picks for the app. Library
//! features keep their own sections in it through the Host (the Fonts panel's is `fonts_panel`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use craft::settings::paths::{self, Portable, Probe, Rule};
use craft::settings::{Location, Settings, SettingsStore, SharedSettings};
use craft_font_library::{Category, Sort, Standing};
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
    /// Whether the library sidebar shows, and its width.
    pub sidebar: SidebarPrefs,
    /// The details pane's width and tab.
    pub details: DetailsPrefs,
    /// The Tester tab's text, size and alignment.
    pub tester: TesterPrefs,
    /// The families being compared.
    pub compare: ComparePrefs,
    /// The names the user gave library folders.
    pub folders: FolderPrefs,
}

/// The library folders: `[folders]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderPrefs {
    /// The name each renamed folder shows instead of its own, by the folder's path.
    pub names: BTreeMap<PathBuf, String>,
}

/// The library sidebar: `[sidebar]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarPrefs {
    /// Whether the sidebar shows beside the families.
    pub shown: bool,
    /// The width the user dragged the sidebar to, in points; none is the theme's dock column width.
    pub width: Option<f32>,
}

impl Default for SidebarPrefs {
    fn default() -> Self {
        SidebarPrefs { shown: true, width: None }
    }
}

/// The details pane beside the families: `[details]`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetailsPrefs {
    /// The width the user dragged the pane to, in points; none is the pane's default width.
    pub width: Option<f32>,
    /// The tab the pane shows, kept across families.
    pub tab: DetailsTab,
}

/// The tabs of the details pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DetailsTab {
    /// The family's faces.
    #[default]
    Styles,
    /// What the files say about the family and its faces.
    Info,
    /// The face's glyphs.
    Glyphs,
    /// The text at a ladder of sizes.
    Waterfall,
    /// Text typed to try the face.
    Tester,
    /// The face's OpenType features.
    Features,
    /// A variable family's axes.
    Variable,
}

/// The details pane's Tester tab: `[tester]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TesterPrefs {
    /// The text the user typed; none shows each family's sample sentence.
    pub text: Option<String>,
    /// The size the text is drawn at, in points.
    pub size: f32,
    /// Where the text's lines sit across the tab, in reading order.
    pub align: SampleAlign,
}

impl Default for TesterPrefs {
    fn default() -> Self {
        TesterPrefs { text: None, size: SAMPLE_SIZE, align: SampleAlign::default() }
    }
}

/// The comparison: `[compare]`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ComparePrefs {
    /// The families compared, in the sheet's order.
    pub members: Vec<CompareMember>,
    /// How the sheet lays out its members.
    pub layout: CompareLayout,
    /// Whether baseline, x-height and cap-height lines are drawn across each member.
    pub guides: bool,
}

/// A family in the comparison: `[[compare.members]]`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompareMember {
    /// The family's key, its folded name.
    pub family: String,
    /// The style shown; none shows the family's sample face.
    pub style: Option<String>,
    /// The variation coordinates the user set, by axis tag.
    pub coords: BTreeMap<String, f32>,
}

/// How the comparison sheet lays out its members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CompareLayout {
    /// One member per full-width band, the text on one line at the exact size.
    #[default]
    Rows,
    /// Members side by side, the text wrapped as a paragraph; further rows when the pane is narrow.
    Columns,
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
    /// Samples draw in the background colour on a band of the text colour.
    pub inverted: bool,
    /// Where samples sit across their row or tile.
    pub align: SampleAlign,
    /// Families that cover a right-to-left script show that script's sentence, set from the right.
    pub rtl: bool,
    /// An ISO 15924 script code: only families mainly for it show (or every family that covers
    /// it, with `script_covers`), each in that script's sentence. Empty shows every family.
    pub script: String,
    /// The script filter keeps every family that covers the script, not only those mainly for it.
    pub script_covers: bool,
    /// A category id ([`Category::id`]): only families of that category show. Empty shows every
    /// category.
    pub category: String,
    /// Symbol, maths and emoji families show in All Fonts, the installed fonts and Recently Added.
    pub show_non_text: bool,
    /// Only families of this standing in activation show.
    pub show: ShowFonts,
    /// The filter column shows beside the families.
    pub filter_column: bool,
}

impl LibraryView {
    /// The category filter, when its id names one.
    pub fn category(&self) -> Option<Category> {
        Category::from_id(&self.category)
    }

    /// Whether the script, category or standing filter narrows the families.
    pub fn filtered(&self) -> bool {
        !self.script.trim().is_empty() || self.category().is_some() || self.show != ShowFonts::All
    }
}

impl Default for LibraryView {
    fn default() -> Self {
        LibraryView {
            layout: Layout::default(),
            sample: String::new(),
            size: SAMPLE_SIZE,
            sort: SortBy::default(),
            inverted: false,
            align: SampleAlign::default(),
            rtl: false,
            script: String::new(),
            script_covers: false,
            category: String::new(),
            show_non_text: false,
            show: ShowFonts::default(),
            filter_column: true,
        }
    }
}

/// Where a sample sits across its row or tile, in reading order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SampleAlign {
    /// At the reading start.
    #[default]
    Start,
    /// Centred.
    Centre,
    /// At the reading end.
    End,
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

/// Which of the library's families show by where they stand in activation, as `config.toml`
/// spells it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShowFonts {
    /// Every family.
    #[default]
    All,
    /// Families with an active face.
    Active,
    /// Families with no active face that are not wholly installed.
    Inactive,
    /// Families installed on the computer.
    Installed,
}

impl From<ShowFonts> for Standing {
    fn from(show: ShowFonts) -> Standing {
        match show {
            ShowFonts::All => Standing::Any,
            ShowFonts::Active => Standing::Active,
            ShowFonts::Inactive => Standing::Inactive,
            ShowFonts::Installed => Standing::Installed,
        }
    }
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
