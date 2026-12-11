//! The Settings window: Appearance over the suite's look, Library over the library's folders and
//! what it reads, Activation over the app's own settings, Online over the suite's font store,
//! which every Craft app shares, and Start-up.

use std::path::PathBuf;
use std::sync::Arc;

use craft::egui::{Ui, vec2};
use craft::font_manager::store::{Installer, PREVIEW_SERVICE_ENV, PreviewServiceSource, StoreError};
use craft::settings::SharedSettings;
use craft::theme::Mode;
use craft::theme::Variant;
use craft::theme::variant::Tone;
use craft::theme_store::SelectionChange;
use craft::theme_store::ui::AppearancePage;
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Entry, FieldLayout, Gap, Props as _, SaveKey, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, Help};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::notices::{Notice, NoticeLayout};
use craft::ui::patterns::preferences::{
    GroupSpec, PageSpec, PrefValue, PreferencesDraft, PreferencesLayout, PreferencesMode, PreferencesModel, PreferencesState, PreferencesWindow,
    RowKind, RowSpec,
};
use craft::ui::runtime::env::{Env, Label, UnitKind, system_appearance};
use craft::ui::sections::Section;
use craft::ui::text::TextField;

use craft_font_library::MarkId;

use crate::library::{Action, Library};
use crate::look::SuiteLook;
use crate::prefs::{Layout, Prefs, SAMPLE_SIZES as SIZES, SampleAlign, ScrollSpeed};
use crate::startup::StartupPage;
use crate::words::LibraryWords;

/// The size the window opens at until the user resizes it: its short pages need less than the
/// pattern's default.
const SIZE: (f32, f32) = (820.0, 600.0);

/// The preview server field's width in characters: a server's web address with room to spare.
const ADDRESS_CHARS: u16 = 40;

/// The suite's font store as the Online page reads and changes it.
pub trait OnlineStore {
    /// The store.
    fn installer(&self) -> &dyn Installer;

    /// Turns downloads on or off, as the user's own action.
    fn allow_downloads(&mut self, allowed: bool) -> Result<(), StoreError> {
        self.installer().allow_downloads(allowed)
    }

    /// The preview service or the previews setting changed.
    fn preview_settings_changed(&mut self) {}
}

impl OnlineStore for Arc<dyn Installer> {
    fn installer(&self) -> &dyn Installer {
        self.as_ref()
    }
}

/// The settings window: whether it is open, and what it keeps between passes.
#[derive(Default)]
pub struct SettingsWindow {
    pub open: bool,
    state: PreferencesState,
    online: Online,
    startup: StartupPage,
}

/// What the Online page keeps between passes.
#[derive(Default)]
struct Online {
    /// The store's settings, read when the window opens and after each change.
    read: Option<StoreRead>,
    /// The preview server field's text.
    typed: String,
    /// Why the store refused the typed server.
    error: Option<String>,
    /// Why the store refused the last change of a checkbox.
    failure: Option<String>,
    /// The Advanced section is open.
    advanced: bool,
}

/// The font store's settings as the page last read them.
struct StoreRead {
    downloads: bool,
    previews: bool,
    source: PreviewServiceSource,
    /// The preview server in effect.
    service: Option<String>,
    /// The environment variable's value, when it is set.
    env: Option<String>,
}

impl StoreRead {
    fn of(store: &dyn Installer) -> StoreRead {
        StoreRead {
            downloads: store.downloads_allowed(),
            previews: store.previews_enabled(),
            source: store.preview_service_source(),
            service: store.preview_service(),
            env: std::env::var(PREVIEW_SERVICE_ENV).ok().filter(|value| !value.trim().is_empty()),
        }
    }

    /// The server the user saved, or the environment's; none while the default or none is in effect.
    fn typed(&self) -> Option<&str> {
        match self.source {
            PreviewServiceSource::Env | PreviewServiceSource::Saved => self.service.as_deref(),
            PreviewServiceSource::Default | PreviewServiceSource::None => None,
        }
    }

    /// The environment names the server, and the setting can't change it. A value the store can't
    /// use counts: it leaves no server at all.
    fn env_sets_it(&self) -> bool {
        self.env.is_some()
    }

    /// Whether the server field needs the user's eye: the environment sets it, or no server is in
    /// effect.
    fn needs_attention(&self) -> bool {
        self.env_sets_it() || self.source == PreviewServiceSource::None
    }
}

impl Online {
    /// Reads the store again; the server field shows what it holds.
    fn read(&mut self, store: &dyn Installer) {
        let read = StoreRead::of(store);
        self.typed = read.typed().unwrap_or_default().to_owned();
        self.advanced |= read.needs_attention();
        self.read = Some(read);
    }

    /// Saves the typed server in the store; empty clears it. The store checks the address.
    fn apply_server(&mut self, store: &mut dyn OnlineStore, words: &LibraryWords) {
        let Some(read) = &self.read else { return };
        let text = self.typed.trim();
        let url = (!text.is_empty()).then_some(text);
        if url.map(|url| url.trim_end_matches('/')) == read.typed() {
            return;
        }
        match store.installer().set_preview_service(url) {
            Ok(()) => {
                store.preview_settings_changed();
                self.error = None;
                self.read(store.installer());
            }
            Err(e) => self.error = Some(words.online_server_refused.fill(&[("error", &e.0)]).as_str().to_owned()),
        }
    }
}

/// What the Library page shows, read as the window shows.
struct LibraryPage {
    /// The library folders in the user's order.
    folders: Vec<(MarkId, PathBuf)>,
    standard: Option<PathBuf>,
    show_hidden: bool,
    show_system: bool,
    show_non_text: bool,
    group_families: bool,
    /// The font list's view, as its own buttons last left it.
    layout: Layout,
    align: SampleAlign,
    size: f32,
    scroll_speed: ScrollSpeed,
    mark_missing: bool,
    /// The user data is read-only, so folders can't be added or removed.
    read_only: bool,
}

impl LibraryPage {
    fn of(library: &Library, settings: &SharedSettings<Prefs>) -> LibraryPage {
        let folders = library.marks().data().folders.iter().map(|f| (f.id, f.path.clone())).collect();
        let saved = settings.lock().get().library.clone();
        LibraryPage {
            folders,
            standard: saved.standard_folder,
            show_hidden: saved.show_hidden,
            show_system: saved.show_system,
            show_non_text: library.view.show_non_text,
            group_families: saved.group_families,
            layout: library.view.layout,
            align: library.view.align,
            size: library.view.size,
            scroll_speed: library.view.scroll_speed,
            mark_missing: library.view.mark_missing,
            read_only: library.marks().read_only().is_some(),
        }
    }
}

/// A change the Library page asks of the library, carried out after the window shows.
enum LibraryAsk {
    AddFolder,
    Remove(MarkId),
    ChooseStandard,
    ClearStandard,
    ShowHidden(bool),
    ShowSystem(bool),
    ShowNonText(bool),
    GroupFamilies(bool),
    Layout(Layout),
    Align(SampleAlign),
    Size(f32),
    ScrollSpeed(ScrollSpeed),
    MarkMissing(bool),
}

impl LibraryAsk {
    fn carry_out(self, library: &mut Library) {
        match self {
            LibraryAsk::AddFolder => library.ask(Action::PickFolder),
            LibraryAsk::Remove(id) => library.ask(Action::AskRemove(id)),
            LibraryAsk::ChooseStandard => library.ask(Action::PickStandardFolder),
            LibraryAsk::ClearStandard => library.set_standard_folder(None),
            LibraryAsk::ShowHidden(on) => library.set_show_hidden(on),
            LibraryAsk::ShowSystem(on) => library.set_show_system(on),
            LibraryAsk::ShowNonText(on) => library.view.show_non_text = on,
            LibraryAsk::GroupFamilies(on) => library.set_group_families(on),
            LibraryAsk::Layout(layout) => library.view.layout = layout,
            LibraryAsk::Align(align) => library.view.align = align,
            LibraryAsk::Size(size) => library.view.size = size,
            LibraryAsk::ScrollSpeed(speed) => library.view.scroll_speed = speed,
            LibraryAsk::MarkMissing(on) => library.view.mark_missing = on,
        }
    }
}

/// The settings pages over the suite's look, the app's settings and the font store.
struct Pages<'a> {
    look: &'a mut SuiteLook,
    words: &'a LibraryWords,
    settings: &'a SharedSettings<Prefs>,
    quit: bool,
    /// Activation can't be changed now.
    refused: bool,
    online: &'a mut Online,
    store: &'a mut dyn OnlineStore,
    /// Deactivate All Now was pressed.
    deactivate: bool,
    library: LibraryPage,
    asks: Vec<LibraryAsk>,
    startup: &'a mut StartupPage,
}

/// The font list's alignments by their settings ids, in the alignment menu's order.
const ALIGNS: [(&str, SampleAlign); 6] = [
    ("start", SampleAlign::Start),
    ("centre", SampleAlign::Centre),
    ("end", SampleAlign::End),
    ("justify-start", SampleAlign::JustifyStart),
    ("justify-centre", SampleAlign::JustifyCentre),
    ("justify-end", SampleAlign::JustifyEnd),
];

/// The font list's scroll speeds by their settings ids.
const SPEEDS: [(&str, ScrollSpeed); 3] = [("slow", ScrollSpeed::Slow), ("normal", ScrollSpeed::Normal), ("fast", ScrollSpeed::Fast)];

/// The id of the entry of `options` whose value is `value`, else the first.
fn id_of<T: PartialEq + Copy>(options: &[(&'static str, T)], value: T) -> &'static str {
    options.iter().find(|(_, have)| *have == value).map_or(options[0].0, |(id, _)| id)
}

/// The value of the entry of `options` with `id`.
fn value_of<T: Copy>(options: &[(&'static str, T)], id: &str) -> Option<T> {
    options.iter().find(|(have, _)| *have == id).map(|(_, value)| *value)
}

impl Pages<'_> {
    /// The Font list page: the font list's view, alignment, preview size and scroll speed, which its
    /// own buttons change too, then whether styles group into families, whether missing letters are
    /// marked, and which of the computer's fonts show.
    fn font_list_page(&self) -> PageSpec<'_> {
        let (words, list) = (self.words, &self.library);
        let layouts = vec![Entry::new("list", words.layout_list.clone()), Entry::new("tiles", words.layout_tiles.clone())];
        let aligns = [
            &words.align_start,
            &words.align_centre,
            &words.align_end,
            &words.align_justify_start,
            &words.align_justify_centre,
            &words.align_justify_end,
        ];
        let aligns = ALIGNS.iter().zip(aligns).map(|((id, _), word)| Entry::new(*id, word.clone())).collect();
        let speeds = [&words.scroll_slow, &words.scroll_normal, &words.scroll_fast];
        let speeds = SPEEDS.iter().zip(speeds).map(|((id, _), word)| Entry::new(*id, word.clone())).collect();
        let layout = if list.layout == Layout::Tiles { "tiles" } else { "list" };
        PageSpec::new(
            "font_list",
            words.font_list_page.as_str(),
            vec![
                RowSpec::new("font_list.layout", words.font_list_view.as_str(), RowKind::choice(layout, layouts))
                    .pills(true)
                    .keywords("list tiles grid"),
            ],
        )
        .group(GroupSpec::new(
            Some(words.font_list_alignment.as_str()),
            vec![
                RowSpec::new("font_list.align", words.font_list_alignment.as_str(), RowKind::choice(id_of(&ALIGNS, list.align), aligns))
                    .pills(false)
                    .keywords("left centre center right justify"),
            ],
        ))
        .group(GroupSpec::new(
            Some(words.font_list_size.as_str()),
            vec![
                RowSpec::new(
                    "font_list.size",
                    words.font_list_size.as_str(),
                    RowKind::float(f64::from(list.size), SIZES, 1).counting(UnitKind::Points),
                )
                .help(words.font_list_defaults_help.as_str())
                .keywords("sample size zoom"),
            ],
        ))
        .group(GroupSpec::new(
            Some(words.font_list_scrolling.as_str()),
            vec![
                RowSpec::new("font_list.scroll", words.font_list_scroll_speed.as_str(), RowKind::choice(id_of(&SPEEDS, list.scroll_speed), speeds))
                    .pills(true)
                    .keywords("wheel mouse"),
            ],
        ))
        .group(GroupSpec::new(
            Some(words.font_list_families.as_str()),
            vec![
                RowSpec::new("library.group", words.library_group_families.as_str(), RowKind::Bool(list.group_families))
                    .help(words.library_group_families_help.as_str())
                    .keywords("styles families"),
            ],
        ))
        .group(GroupSpec::new(
            Some(words.font_list_missing.as_str()),
            vec![
                RowSpec::new("font_list.missing", words.mark_missing.as_str(), RowKind::Bool(list.mark_missing))
                    .help(words.mark_missing_help.as_str())
                    .keywords("missing characters box coverage"),
            ],
        ))
        .group(GroupSpec::new(
            Some(words.font_list_system.as_str()),
            vec![
                RowSpec::new("library.system", words.library_show_system.as_str(), RowKind::Bool(list.show_system))
                    .help(words.library_show_system_help.as_str())
                    .keywords("system installed"),
                RowSpec::new("library.hidden", words.hide_hidden_fonts.as_str(), RowKind::Bool(!list.show_hidden))
                    .help(words.hide_hidden_fonts_help.as_str())
                    .keywords("dot hidden"),
            ],
        ))
        .resettable(false)
    }

    /// Takes a change of the Font list page's view, alignment, size or scroll speed; false for any
    /// other row.
    fn set_font_list(&mut self, key: &str, value: &PrefValue) -> bool {
        let list = &mut self.library;
        let ask = match (key, value) {
            ("font_list.layout", PrefValue::Choice(id)) => {
                list.layout = if id == "tiles" { Layout::Tiles } else { Layout::List };
                LibraryAsk::Layout(list.layout)
            }
            ("font_list.align", PrefValue::Choice(id)) => {
                let Some(align) = value_of(&ALIGNS, id) else { return true };
                list.align = align;
                LibraryAsk::Align(align)
            }
            ("font_list.scroll", PrefValue::Choice(id)) => {
                let Some(speed) = value_of(&SPEEDS, id) else { return true };
                list.scroll_speed = speed;
                LibraryAsk::ScrollSpeed(speed)
            }
            ("font_list.size", PrefValue::Float(size)) => {
                if !size.is_finite() {
                    return true;
                }
                list.size = size.clamp(*SIZES.start(), *SIZES.end()) as f32;
                LibraryAsk::Size(list.size)
            }
            _ => return false,
        };
        self.asks.push(ask);
        true
    }
}

impl PreferencesModel for Pages<'_> {
    fn pages(&self) -> Vec<PageSpec<'_>> {
        let words = self.words;
        let appearance = vec![
            RowSpec::new("appearance.page", words.appearance_page.as_str(), RowKind::CustomRows)
                .keywords("theme mode light dark system size compact comfortable contrast motion"),
        ];
        let library = vec![
            RowSpec::new("library.folders", words.folders.as_str(), RowKind::CustomRows).keywords("add remove folder"),
            RowSpec::new("library.standard", words.standard_folder.as_str(), RowKind::CustomRows).keywords("import copy folder"),
            RowSpec::new("library.non_text", words.library_show_non_text.as_str(), RowKind::Bool(self.library.show_non_text))
                .help(words.library_show_non_text_help.as_str()),
        ];
        let font_list = self.font_list_page();
        let activation = vec![
            RowSpec::new("activation.about", words.act_page.as_str(), RowKind::CustomRows),
            RowSpec::new("activation.quit", words.act_quit.as_str(), RowKind::Bool(self.quit)),
            RowSpec::new("activation.deactivate_all", words.act_deactivate_now.as_str(), RowKind::CustomRows).enabled(!self.refused),
        ];
        let (downloads, previews) = self.online.read.as_ref().map_or((false, true), |read| (read.downloads, read.previews));
        let online = vec![
            RowSpec::new("online.failed", words.online_failed.as_str(), RowKind::CustomRows).visible(self.online.failure.is_some()),
            RowSpec::new("online.downloads", words.online_downloads.as_str(), RowKind::Bool(downloads)).help(words.online_downloads_help.as_str()),
            RowSpec::new("online.previews", words.online_previews.as_str(), RowKind::Bool(previews)).help(words.online_previews_help.as_str()),
        ];
        let advanced = vec![RowSpec::new("online.server", words.online_server.as_str(), RowKind::CustomRows).keywords("advanced address url mirror")];
        vec![
            PageSpec::new("appearance", words.appearance_page.as_str(), appearance).resettable(false),
            font_list,
            PageSpec::new("library", words.library.as_str(), library).resettable(false),
            PageSpec::new("activation", words.act_page.as_str(), activation).resettable(false),
            PageSpec::new("online", words.online.as_str(), online).group(GroupSpec::new(None, advanced)).resettable(false),
            self.startup.page(words),
        ]
    }

    fn set(&mut self, key: &str, value: PrefValue) {
        if self.startup.set(key, &value) {
            return;
        }
        if self.set_font_list(key, &value) {
            return;
        }
        let PrefValue::Bool(on) = value else { return };
        let result = match key {
            "font_list.missing" => {
                self.library.mark_missing = on;
                self.asks.push(LibraryAsk::MarkMissing(on));
                return;
            }
            "activation.quit" => {
                self.quit = on;
                self.settings.lock().update(|prefs| prefs.activation.deactivate_on_quit = on);
                return;
            }
            // The row reads "Don't show hidden fonts": ticked hides them.
            "library.hidden" => {
                self.library.show_hidden = !on;
                self.asks.push(LibraryAsk::ShowHidden(!on));
                return;
            }
            "library.system" => {
                self.library.show_system = on;
                self.asks.push(LibraryAsk::ShowSystem(on));
                return;
            }
            "library.non_text" => {
                self.library.show_non_text = on;
                self.asks.push(LibraryAsk::ShowNonText(on));
                return;
            }
            "library.group" => {
                self.library.group_families = on;
                self.asks.push(LibraryAsk::GroupFamilies(on));
                return;
            }
            "online.downloads" => self.store.allow_downloads(on),
            "online.previews" => self.store.installer().set_previews_enabled(on).inspect(|()| self.store.preview_settings_changed()),
            _ => return,
        };
        self.online.failure = result.err().map(|e| e.0);
        self.online.read(self.store.installer());
    }

    fn custom_row(&mut self, ui: &mut Ui, key: &str) -> bool {
        if self.startup.custom_row(ui, key, self.words) {
            return false;
        }
        match key {
            "appearance.page" => {
                let view = self.look.view();
                let system_dark = system_appearance(ui.ctx()).appearance.mode == Some(Mode::Dark);
                let mut change = SelectionChange::default();
                AppearancePage::new(&view, Bind::bound(&mut change)).can_favorite(false).text_size(false).system_dark(system_dark).show(ui);
                if !change.is_empty() {
                    self.look.change(change);
                }
            }
            "activation.about" => {
                let about = if cfg!(target_os = "macos") { &self.words.act_about_mac } else { &self.words.act_about_other };
                Text::new(about.clone()).show(ui);
            }
            "activation.deactivate_all" => {
                // Its state is `refused` alone, not the main window's command state, which a
                // window over the main one does not receive.
                self.deactivate |= Button::new(self.words.act_deactivate_now.clone()).enabled(!self.refused).show(ui).clicked();
            }
            "online.failed" => {
                if let Some(error) = &self.online.failure {
                    Notice::new(Tone::Bad, self.words.online_failed.fill(&[("error", error)])).layout(NoticeLayout::Inline).show(ui);
                }
            }
            "online.server" => self.server(ui),
            "library.folders" => self.folders(ui),
            "library.standard" => self.standard(ui),
            _ => {}
        }
        false
    }

    fn custom_page(&mut self, _: &mut Ui, _: &str) -> bool {
        false
    }

    fn reset_page(&mut self, _: &str) {}
}

impl Pages<'_> {
    /// The library folders, each with its Remove button, and Add Folder under them.
    fn folders(&mut self, ui: &mut Ui) {
        let words = self.words;
        let page = &self.library;
        let asks = &mut self.asks;
        let read_only = |button| writable(button, page.read_only, words);
        Field::new(words.folders.clone()).id_salt("library.folders").help(Help::Text(words.library_folders_help.clone())).show(ui, |ui, _| {
            Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
                if page.folders.is_empty() {
                    Text::new(words.library_no_folders.clone()).shade(Shade::Muted).show(ui);
                }
                for (id, path) in &page.folders {
                    let shown = path.display().to_string();
                    Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
                        Text::new(Label::from(shown.clone())).show(ui);
                        // Its name says which folder it removes; it paints the plain verb.
                        let name = words.library_remove_named.fill(&[("folder", &shown)]);
                        if read_only(Button::new(name).painted(words.remove.clone()).variant(Variant::SECONDARY)).show(ui).clicked() {
                            asks.push(LibraryAsk::Remove(*id));
                        }
                    });
                }
                if read_only(Button::new(words.add_folder.clone())).show(ui).clicked() {
                    asks.push(LibraryAsk::AddFolder);
                }
            });
        });
    }

    /// The standard folder, or none, with Choose and Clear.
    fn standard(&mut self, ui: &mut Ui) {
        let words = self.words;
        let standard = self.library.standard.clone();
        let asks = &mut self.asks;
        let help = Help::Text(words.standard_folder_help.clone());
        Field::new(words.standard_folder.clone()).id_salt("library.standard").help(help).show(ui, |ui, _| {
            Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
                match &standard {
                    Some(path) => Text::new(Label::from(path.display().to_string())).show(ui),
                    None => Text::new(words.standard_folder_none.clone()).shade(Shade::Muted).show(ui),
                };
                if Button::new(words.standard_folder_choose.clone()).variant(Variant::SECONDARY).show(ui).clicked() {
                    asks.push(LibraryAsk::ChooseStandard);
                }
                if Button::new(words.standard_folder_clear.clone()).variant(Variant::SECONDARY).enabled(standard.is_some()).show(ui).clicked() {
                    asks.push(LibraryAsk::ClearStandard);
                }
            });
        });
    }

    /// The Advanced section: the preview server field, and why it can't be used or changed.
    fn server(&mut self, ui: &mut Ui) {
        let words = self.words;
        let online = &mut *self.online;
        let store = &mut *self.store;
        let Some(read) = &online.read else { return };
        let from_env = read.env_sets_it();
        let unusable_env = read.env.clone().filter(|_| read.source != PreviewServiceSource::Env);
        let no_server = read.source == PreviewServiceSource::None && !from_env;
        // While the default is in effect the help line names its address; the field stays empty.
        let help = match (read.source, &read.service) {
            (PreviewServiceSource::Default, Some(address)) => Label::from(words.online_server_help_default.fill(&[("address", address.as_str())])),
            _ => words.online_server_help.clone(),
        };
        let mut open = online.advanced;
        let mut landed = false;
        Section::new(words.online_advanced.clone()).open(Bind::bound(&mut open)).show(ui, |ui, _| {
            let before = online.typed.clone();
            let help = Help::Text(help.clone());
            // Its label sits above it: a label beside it would join the page's label column only
            // while the section is open, and move the checkboxes above with it.
            let field = Field::new(words.online_server.clone()).id_salt("online.server").layout(FieldLayout::Above);
            field.enabled(!from_env).help(help).show(ui, |ui, _| {
                landed = TextField::new(words.online_server.clone(), Bind::bound(&mut online.typed))
                    .width_chars(ADDRESS_CHARS)
                    .show(ui)
                    .events
                    .landed()
                    .is_some();
            });
            if online.typed != before {
                online.error = None;
            }
            if let Some(error) = &online.error {
                Notice::new(Tone::Bad, error.clone()).layout(NoticeLayout::Inline).show(ui);
            } else if let Some(address) = &unusable_env {
                let text = words.online_server_env_unusable.fill(&[("name", PREVIEW_SERVICE_ENV), ("address", address.trim())]);
                Notice::new(Tone::Warn, text).layout(NoticeLayout::Inline).show(ui);
            } else if from_env {
                Notice::new(Tone::Info, words.online_server_env.fill(&[("name", PREVIEW_SERVICE_ENV)])).layout(NoticeLayout::Inline).show(ui);
            } else if no_server {
                Notice::new(Tone::Warn, words.online_server_none.clone()).layout(NoticeLayout::Inline).show(ui);
            }
        });
        online.advanced = open;
        if landed && !from_env {
            online.apply_server(store, words);
        }
    }
}

/// `button` off, saying why, while the user data is read-only.
fn writable<'b>(button: Button<'b>, read_only: bool, words: &LibraryWords) -> Button<'b> {
    if read_only { button.enabled(false).tooltip(words.marks_read_only.clone()) } else { button }
}

impl PreferencesDraft for Pages<'_> {
    fn differs(&self) -> bool {
        false
    }

    fn apply(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn cancel(&mut self) {}
}

/// Shows the settings window while it is open, over the app's `settings`, the suite's `look` and
/// the font `store`.
pub fn show(ui: &mut Ui, library: &mut Library, settings: &SharedSettings<Prefs>, look: &mut SuiteLook, store: &mut dyn OnlineStore) {
    let window = &mut library.activation_ui.settings;
    if !window.open {
        return;
    }
    if window.online.read.is_none() {
        window.online.read(store.installer());
    }
    window.startup.read();
    let words = Env::of(ui).words::<LibraryWords>().clone();
    let quit = settings.lock().get().activation.deactivate_on_quit;
    let refused = library.activation.state().refused.is_some();
    let page = LibraryPage::of(library, settings);
    let window = &mut library.activation_ui.settings;
    let mut pages = Pages {
        look,
        words: &words,
        settings,
        quit,
        refused,
        online: &mut window.online,
        store,
        deactivate: false,
        library: page,
        asks: Vec::new(),
        startup: &mut window.startup,
    };
    let shown = PreferencesWindow::new(Bind::bound(&mut window.state))
        .title(words.act_settings_title.clone())
        .mode(PreferencesMode::Live)
        .layout(PreferencesLayout::Paged)
        .size(vec2(SIZE.0, SIZE.1))
        .remember(SaveKey::new("fontcraft.settings"))
        .automation_key("settings")
        .show(ui, &mut pages);
    let (deactivate, asks) = (pages.deactivate, pages.asks);
    if deactivate {
        library.deactivate_all();
    }
    for ask in asks {
        ask.carry_out(library);
    }
    let window = &mut library.activation_ui.settings;
    if shown.closed.is_some() {
        window.open = false;
        // The next opening reads the store again: another app may change it meanwhile.
        window.online = Online::default();
        window.startup = StartupPage::default();
    }
}
