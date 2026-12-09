//! The details pane beside the families: the family the selection leads with, its name in its own
//! face, what its files say about it, its activation switch, its collections and tags, and the
//! Styles and Info tabs.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::behavior::{ColumnWidth, IconId, Mixed, Selection, SelectionChange, keyed};
use craft::egui::{Context, Ui};
use craft::font_store::{Caller, FontStore, InstalledFamily};
use craft::i18n::{DateStyle, DateTime, TimeZone};
use craft::theme::variant::{Emphasis, Tone, Variant};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::choice::Switch;
use craft::ui::contract::{Bind, CollectionEvent, Gap, Props as _, Show as _, ShowCollection as _, ShowContainer as _, Trigger};
use craft::ui::display::{Picture, PictureSize, Shade, Text};
use craft::ui::layout_components::{Grid, Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::menu::Menu;
use craft::ui::primitives::{IconSpec, TextRun};
use craft::ui::runtime::commands::FireSource;
use craft::ui::runtime::env::{Env, Label};
use craft::ui::runtime::focus::{self, FocusRequest, FocusTarget};
use craft::ui::sections::{Panel, Section};
use craft::ui::style::{DataColor, TypeRole};
use craft::ui::tabs::{Tab, TabKind, TabStrip};
use craft::ui::text::SelectableText;
use craft_font_library::traits::script_codes;
use craft_font_library::{Check, FaceFlags, FaceRecord, Family, FamilyActivity, FamilyKey, Origin, Snapshot, View};

use super::activation::{Change, Target};
use super::commands::LibraryCommand;
use super::faces::{Sample, Shown, paint_name, sample_face};
use super::facts_cache::Facts;
use super::marks_ui::{self, Edit, Request};
use super::preview::Preview;
use super::{Action, Library, Place, sidebar, styles, tabs};
use crate::prefs::DetailsTab;
use crate::words::LibraryWords;

/// What the details pane keeps between frames.
#[derive(Debug, Default)]
pub struct State {
    /// The family the user closed the pane on; selecting another one shows it again.
    pub(crate) closed_on: Option<FamilyKey>,
    /// Show Details asked for the keys: the activation line takes the focus when the pane shows.
    pub(crate) focus: bool,
    /// The style, coordinates, features and text the preview tabs share.
    pub(crate) preview: Preview,
}

/// A fact's caption beside its value.
const FACT_COLUMNS: [ColumnWidth; 2] = [ColumnWidth::Content, ColumnWidth::fill(1.0)];
/// The header's name beside its close button.
const HEADER_COLUMNS: [ColumnWidth; 2] = [ColumnWidth::fill(1.0), ColumnWidth::Content];
/// The activation switch and its words, then the family menu and the favourite star.
const ACTIVATION_COLUMNS: [ColumnWidth; 3] = [ColumnWidth::fill(1.0), ColumnWidth::Content, ColumnWidth::Content];
/// The name's band, as a multiple of the page title's size.
const NAME_BAND: f32 = 1.6;

impl Library {
    /// Shows the details pane again; from a family menu, of the family it was opened on.
    pub(crate) fn show_details(&mut self, from_menu: bool) {
        let menu = if from_menu { self.menu_target.take() } else { None };
        if let Some(Target::Families(keys)) = menu
            && let Some(key) = keys.into_iter().next()
        {
            if !self.selection.contains(&key) {
                self.selection = Selection::single(key.clone());
            }
            self.selection.lead = Some(key);
        }
        self.details.closed_on = None;
        self.details.focus = true;
    }

    /// Close Details: its key in the details pane takes the keys back to the list's lead and
    /// leaves the pane open; anywhere else, and from the pane's close button, it closes the pane.
    pub(crate) fn close_details(&mut self, ctx: &Context, source: FireSource) {
        let in_pane = source == FireSource::Key && focus::focus_in_scope(ctx, super::layout::details_pane_id()) == Some(true);
        let list = match self.place {
            Place::Library(_) => Some(super::view::families_id()),
            Place::Compare => Some(super::compare::members_id()),
            Place::Catalogue => None,
        };
        if in_pane
            && let Some(list) = list
            && focus::request(ctx, FocusTarget::Id(list))
        {
            return;
        }
        self.details.closed_on = self.shown_lead();
    }
}

/// Fills the details pane for the family it shows.
pub fn show(ui: &mut Ui, library: &mut Library) {
    let words = Env::of(ui).words::<LibraryWords>().clone();
    let Some(key) = library.details_family() else { return };
    let snapshot = Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(&key) else { return };
    let remembered = library.settings.lock().get().details.tab;
    let tabs = tabs_for(&snapshot, family, &words);
    // A remembered tab the family lacks shows Styles without forgetting the choice.
    let mut tab = if tabs.iter().any(|entry| entry.tab == remembered) { remembered } else { DetailsTab::Styles };
    let mut picked_tab = None;
    let mut preview = std::mem::take(&mut library.details.preview);
    preview.of(&key);
    let collection = library.collections.of(&snapshot, family);
    Panel::new(words.details.clone()).show(ui, |ui, _| {
        header(ui, library, &snapshot, family, collection.as_deref(), &words);
        Section::new(words.details_about.clone()).initially_open(true).show(ui, |ui, _| about(ui, library, &snapshot, family, &words));
        activation_line(ui, library, &snapshot, family, &words);
        marks(ui, library, &snapshot, family, &words);
        let source = keyed(&tabs[..], |entry: &TabEntry| entry.tab).with_text(|entry| Cow::Borrowed(entry.label.as_str()));
        let strip = TabStrip::new(words.details_tabs.clone()).kind(TabKind::Ribbon).shown(tab).show_items(ui, &source, &mut |key, _| {
            Tab::new(tabs.iter().find(|entry| entry.tab == *key).map_or_else(Label::default, |entry| entry.label.clone()))
        });
        for event in strip.response.events {
            if let CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } = event
                && let Some(key) = keys.last()
            {
                picked_tab = Some(*key);
            }
        }
        if let Some(picked) = strip.picked {
            picked_tab = Some(picked);
        }
        if let Some(picked) = picked_tab {
            tab = picked;
        }
        match tab {
            DetailsTab::Styles => styles::show(ui, library, &words, &key),
            DetailsTab::Info => info(ui, &snapshot, family, &words),
            DetailsTab::Glyphs => bounded(ui, |ui| tabs::glyphs::show(ui, library, &words, &key, &mut preview)),
            DetailsTab::Waterfall => tabs::waterfall::show(ui, library, &words, &key, &mut preview),
            DetailsTab::Tester => bounded(ui, |ui| tabs::tester::show(ui, library, &words, &key, &mut preview)),
            DetailsTab::Variable => tabs::variable::show(ui, library, &words, &key, &mut preview),
        }
    });
    library.details.preview = preview;
    if let Some(picked) = picked_tab {
        let mut settings = library.settings.lock();
        if settings.get().details.tab != picked {
            settings.update(|prefs| prefs.details.tab = picked);
        }
    }
}

/// A tab of the pane.
struct TabEntry {
    tab: DetailsTab,
    label: Label,
}

/// The tabs the pane has for `family`, in order. A preview tab whose module isn't ready for the
/// family is absent.
fn tabs_for(snapshot: &Snapshot, family: &Family, words: &LibraryWords) -> Vec<TabEntry> {
    let entry = |tab, label: &Label| TabEntry { tab, label: label.clone() };
    let candidates = [
        (DetailsTab::Styles, true, &words.details_styles_tab),
        (DetailsTab::Glyphs, tabs::glyphs::ready(snapshot, family), &words.details_glyphs_tab),
        (DetailsTab::Waterfall, tabs::waterfall::ready(snapshot, family), &words.details_waterfall_tab),
        (DetailsTab::Tester, tabs::tester::ready(snapshot, family), &words.details_tester_tab),
        (DetailsTab::Variable, tabs::variable::ready(snapshot, family) && has_variable_face(snapshot, family), &words.details_variable_tab),
        (DetailsTab::Info, true, &words.details_info_tab),
    ];
    candidates.into_iter().filter(|(_, ready, _)| *ready).map(|(tab, _, label)| entry(tab, label)).collect()
}

/// Whether some face of `family` is a variable font.
fn has_variable_face(snapshot: &Snapshot, family: &Family) -> bool {
    snapshot.faces_of(family).iter().any(|face| face.flags.contains(FaceFlags::VARIABLE))
}

/// The least share of the pane's visible height a bounded tab body fills under the header; with
/// less room it takes the whole visible height and the pane scrolls the header away.
const BOUNDED_SHARE: f32 = 0.5;

/// Fills the rest of the pane's visible height under the tab strip. The pane's body scrolls and
/// so offers unbounded height; a grid or an editor needs a fixed room, which also keeps it from
/// handing its scrolling to the pane. The height comes from where the body starts in the pane's
/// content, so it stays the same while the pane scrolls.
fn bounded(ui: &mut Ui, mut body: impl FnMut(&mut Ui)) {
    let visible = ui.clip_rect().height();
    let room = visible - (ui.cursor().top() - ui.min_rect().top());
    let height = if room >= visible * BOUNDED_SHARE { room } else { visible };
    Stack::new().fill_width().room_height(height).show(ui, |ui, _| body(ui));
}

/// The family's name in its own face at the page title's size, the close button, and under them
/// how many styles it has and where they are.
fn header(ui: &mut Ui, library: &Library, snapshot: &Snapshot, family: &Family, collection: Option<&str>, words: &LibraryWords) {
    let env = Env::of(ui);
    let title = env.tokens.typography.get(TypeRole::PageTitle);
    let band = title.size * NAME_BAND;
    let aspect = (ui.available_width() / band).max(1.0);
    let face = sample_face(snapshot, family);
    let loader = library.faces.clone();
    let name: &str = &family.name;
    let points = title.size;
    Grid::new(&HEADER_COLUMNS).fill_width().gap(Gap::Item).show(ui, |ui, _| {
        Picture::painter(name.to_owned(), ThumbAspect::from_ratio(aspect), |cx, rect| {
            match face.map(|face| loader.shown(cx, snapshot, face)) {
                Some(Shown::Ready(font)) => paint_name(cx, rect, Sample::new(name, &font, points, DataColor::new(cx.ink()))),
                Some(Shown::Loading) => {}
                // A face that can't be drawn shows the name in the interface's face.
                _ => cx.with_draw(|draw| {
                    draw.text(rect, &TextRun::new(name).role(TypeRole::PageTitle).elide());
                }),
            }
        })
        .extent(PictureSize::Fill)
        .show(ui);
        IconButton::command(IconId::new("close"), LibraryCommand::CloseDetails).show(ui);
    });
    let count = u64::from(family.faces.end - family.faces.start);
    let mut subtitle = words.styles.text(count, &env.format().integer(count)).to_string();
    if let Some(place) = collection.map(str::to_owned).or_else(|| place_of(library, snapshot, family, words)) {
        subtitle = format!("{subtitle}{}{place}", words.detail_join.as_str());
    }
    Text::new(subtitle).shade(Shade::Muted).show(ui);
}

/// The collections web downloads came from: the font store's record of the families it
/// installed, read again when the family asked about changed, and each collection's display name.
pub struct Collections {
    /// The display name of each source ID.
    pub names: Arc<HashMap<String, String>>,
    store_dir: Option<PathBuf>,
    /// The last answer, and what it was for: the names, the family and its files. A store that
    /// installs or removes a family changes its files, so later snapshots reuse the answer.
    last: Option<Answered>,
}

/// An answer of [`Collections::of`] and what it was for.
struct Answered {
    names: Arc<HashMap<String, String>>,
    family: FamilyKey,
    paths: Vec<PathBuf>,
    answer: Option<String>,
}

impl Collections {
    /// The collections of the font store in `store_dir`, with no names until
    /// [`Library::set_collections`] gives them.
    pub fn new(store_dir: Option<PathBuf>) -> Collections {
        Collections { names: Arc::default(), store_dir, last: None }
    }

    /// The display name of the collection a web download `family` came from; `None` for other
    /// families and while the store or the names don't say.
    pub fn of(&mut self, snapshot: &Snapshot, family: &Family) -> Option<String> {
        if family.installed_origin() != Some(Origin::Store) || self.names.is_empty() {
            return None;
        }
        let paths: Vec<&Path> = snapshot
            .faces_of(family)
            .iter()
            .flat_map(|face| snapshot.copies(face))
            .filter_map(|copy| snapshot.files.get(copy.file as usize))
            .map(|file| file.key.path.as_path())
            .collect();
        if let Some(last) = &self.last
            && Arc::ptr_eq(&last.names, &self.names)
            && last.family == family.key
            && last.paths.iter().map(PathBuf::as_path).eq(paths.iter().copied())
        {
            return last.answer.clone();
        }
        let dir = self.store_dir.as_deref()?;
        let installed = FontStore::new(dir.to_path_buf(), Caller::User).installed();
        let answer = source_of(&installed, dir, &family.name, &paths).and_then(|source| self.names.get(source)).cloned();
        let paths = paths.into_iter().map(Path::to_path_buf).collect();
        self.last = Some(Answered { names: Arc::clone(&self.names), family: family.key.clone(), paths, answer: answer.clone() });
        answer
    }
}

/// The source ID of the store family among `installed` that holds one of `paths`, else of the one
/// named `name` (the store's copy in the system's font folder is outside `dir`).
fn source_of<'a>(installed: &'a [InstalledFamily], dir: &Path, name: &str, paths: &[&Path]) -> Option<&'a str> {
    let lower = name.to_lowercase();
    let by_path = installed.iter().find(|f| paths.iter().any(|path| path.starts_with(dir.join(&f.dir))));
    by_path.or_else(|| installed.iter().find(|f| f.family.to_lowercase() == lower)).map(|f| f.source.as_str())
}

/// Where the family's files are: the library folder of its first face's preferred copy,
/// "Installed" for a library family the system has installed too, or where a family with no face
/// in the library is installed from.
fn place_of(library: &Library, snapshot: &Snapshot, family: &Family, words: &LibraryWords) -> Option<String> {
    if let Some(origin) = family.installed_origin() {
        return Some(super::cards::source_label(origin, words).as_str().to_owned());
    }
    let activity = library.activation.index().of(snapshot, &family.key);
    if activity.installed > 0 && activity.installed >= activity.faces {
        return Some(words.badge_installed.as_str().to_owned());
    }
    let face = sample_face(snapshot, family)?;
    let (file, _) = snapshot.preferred(face)?;
    let folders = &library.marks().data().folders;
    let root = folders.iter().filter(|folder| file.key.path.starts_with(&folder.path)).max_by_key(|folder| folder.path.as_os_str().len())?;
    Some(sidebar::folder_name(&root.path))
}

/// The family's facts: format, designer, foundry, version, scripts, when it was added and how it
/// looks. Facts with no value are left out.
fn about(ui: &mut Ui, library: &Library, snapshot: &Snapshot, family: &Family, words: &LibraryWords) {
    let faces = snapshot.faces_of(family);
    let scanned = sample_face(snapshot, family).and_then(|face| snapshot.preferred(face)).map(|(_, scanned)| scanned);
    let looks: Vec<&str> = (0..u32::BITS)
        .map(|bit| 1u32 << bit)
        .filter(|bit| family.auto_tags & bit != 0)
        .filter_map(|bit| super::view::tag_word(bit, words))
        .map(Label::as_str)
        .collect();
    let facts = [
        (&words.fact_format, formats(snapshot, faces)),
        (&words.fact_designer, scanned.and_then(|face| face.designer.clone())),
        (&words.fact_foundry, scanned.and_then(|face| face.manufacturer.clone())),
        (&words.fact_version, scanned.and_then(|face| face.version.clone())),
        (&words.fact_scripts, scripts(family.scripts, words)),
        (&words.fact_colour, colour(ui, library, snapshot, family, words)),
        (&words.fact_added, added(ui, faces)),
        (&words.fact_looks, (!looks.is_empty()).then(|| looks.join(words.outcome_join.as_str()))),
    ];
    fact_grid(ui, &facts);
}

/// Each fact with a value as a muted caption beside its value, which can be selected and copied.
fn fact_grid(ui: &mut Ui, facts: &[(&Label, Option<String>)]) {
    Grid::new(&FACT_COLUMNS).fill_width().gap(Gap::Item).show(ui, |ui, _| {
        for (caption, value) in facts {
            let Some(value) = value.as_deref().filter(|value| !value.trim().is_empty()) else { continue };
            Text::new((*caption).clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            SelectableText::new((*caption).clone(), value).show(ui);
        }
    });
}

/// The file formats of the faces' preferred copies, from their file names: "TTF", "OTF, TTC".
fn formats(snapshot: &Snapshot, faces: &[FaceRecord]) -> Option<String> {
    let formats: BTreeSet<String> = faces.iter().filter_map(|face| format_of(snapshot, face)).collect();
    (!formats.is_empty()).then(|| formats.into_iter().collect::<Vec<_>>().join(", "))
}

/// The file format of `face`'s preferred copy, from its file name.
fn format_of(snapshot: &Snapshot, face: &FaceRecord) -> Option<String> {
    let (file, _) = snapshot.preferred(face)?;
    Some(file.key.path.extension()?.to_str()?.to_ascii_uppercase())
}

/// The colour tables of the family's sample face: "COLR v1 · 3 palettes", "Bitmap (sbix)". `None`
/// for a face without colour tables or while its facts load.
fn colour(ui: &Ui, library: &Library, snapshot: &Snapshot, family: &Family, words: &LibraryWords) -> Option<String> {
    let face = sample_face(snapshot, family)?;
    let Facts::Ready(facts) = library.facts.get(snapshot, face) else { return None };
    let colour = facts.colour;
    let env = Env::of(ui);
    let format = env.format();
    let mut parts = Vec::new();
    if let Some(version) = colour.colr {
        parts.push(words.colour_colr.fill(&[("version", &format.integer(u64::from(version)))]).to_string());
        if colour.palettes > 0 {
            let n = u64::from(colour.palettes);
            parts.push(words.colour_palettes.text(n, &format.integer(n)).to_string());
        }
    }
    if colour.sbix {
        parts.push(words.colour_sbix.as_str().to_owned());
    }
    if colour.cbdt {
        parts.push(words.colour_cbdt.as_str().to_owned());
    }
    if colour.svg {
        parts.push(words.colour_svg.as_str().to_owned());
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The names of the scripts in `scripts`.
fn scripts(scripts: u128, words: &LibraryWords) -> Option<String> {
    let names: Vec<String> =
        script_codes().filter(|(_, bit)| scripts & bit != 0).map(|(code, _)| words.script_name(code).as_str().to_owned()).collect();
    (!names.is_empty()).then(|| names.join(words.outcome_join.as_str()))
}

/// The day the library first saw the first of `faces`, in the user's date format.
fn added(ui: &Ui, faces: &[FaceRecord]) -> Option<String> {
    let day = faces.iter().map(|face| face.added_day).filter(|&day| day > 0).min()?;
    let at = DateTime::from_unix(i64::from(day) * 86_400, TimeZone::Utc);
    Some(Env::of(ui).dates().format(at, DateStyle::DATE))
}

/// The activation switch with the words for where the family's activation stands, then the
/// family menu and the favourite star.
fn activation_line(ui: &mut Ui, library: &mut Library, snapshot: &Snapshot, family: &Family, words: &LibraryWords) {
    let env = Env::of(ui);
    let format = env.format();
    let activity = library.activation.index().of(snapshot, &family.key);
    let state = activation_words(&activity, words, format);
    let refused = library.activation.refused(words);
    let faces = super::view::faces_of(snapshot, std::slice::from_ref(&family.key));
    let favourite = marks_ui::favourite_edit(library.marks(), faces);
    let is_favourite = matches!(favourite, Edit::Remove(..));
    let writable = library.marks().read_only().is_none();
    let name = &[("family", &*family.name)];
    let mut change = None;
    let mut star = false;
    let mut menu_opener = None;
    // The switch takes the keys Show Details sends; a family without one gives them to its menu.
    let mut focus = std::mem::take(&mut library.details.focus);
    Grid::new(&ACTIVATION_COLUMNS).fill_width().gap(Gap::Item).show(ui, |ui, _| {
        if activity.activatable() == 0 {
            Text::new(state.clone()).show(ui);
        } else {
            let on = activity.on();
            let value = if on >= activity.activatable() {
                Mixed::Same(true)
            } else if on > 0 || activity.pending > 0 || activity.needs_attention() {
                Mixed::Mixed
            } else {
                Mixed::Same(false)
            };
            let switch = Switch::new(Bind::given(value)).label(state.clone());
            let switch = match &refused {
                Some(why) => switch.enabled(false).tooltip(why.clone()),
                None => switch,
            };
            let switch = if focus { switch.request_focus(FocusRequest::Take) } else { switch };
            focus = false;
            change = switch.show(ui).value().copied();
        }
        let more = IconButton::new(IconId::new("more")).label(words.family_menu.clone());
        let more = if focus { more.request_focus(FocusRequest::Take) } else { more };
        menu_opener = Some(more.show(ui));
        let (icon, label) =
            if is_favourite { ("star_filled", words.unfavourite_family.fill(name)) } else { ("star", words.favourite_family.fill(name)) };
        let button = IconButton::new(IconId::new(icon)).label(label).selected(is_favourite).enabled(writable);
        let button = if writable { button } else { button.tooltip(words.marks_read_only.clone()) };
        star = button.show(ui).clicked();
    });
    if let Some(opener) = menu_opener {
        let menu = Menu::new(words.family_menu.clone()).opened_by(&opener, Trigger::Click);
        marks_ui::family_menu_over(ui, library, snapshot, menu, family.key.clone(), vec![family.key.clone()], words);
    }
    if let Some(on) = change {
        let change = if on { Change::Activate } else { Change::Deactivate };
        library.change_activation(&Target::Families(vec![family.key.clone()]), change);
    }
    if star {
        library.ask(Action::Marks(Request::Edit(favourite)));
    }
}

/// Where the family's activation stands, in words.
fn activation_words(activity: &FamilyActivity, words: &LibraryWords, format: &craft::i18n::Format) -> String {
    let (on, total) = (activity.on(), activity.activatable());
    if total == 0 {
        return if activity.installed > 0 { words.details_system.as_str().to_owned() } else { words.details_not_active.as_str().to_owned() };
    }
    if activity.pending > 0 {
        return words.badge_pending.as_str().to_owned();
    }
    if activity.needs_attention() {
        let n = u64::from(activity.troubled());
        return words.details_waiting.text(n, &format.integer(n)).to_string();
    }
    if on >= total {
        return words.details_all_active.as_str().to_owned();
    }
    if on > 0 {
        let counts = [("on", format.integer(on)), ("total", format.integer(total))];
        let counts: Vec<(&str, &str)> = counts.iter().map(|(k, v)| (*k, v.as_str())).collect();
        return words.badge_partly.fill(&counts).to_string();
    }
    words.details_not_active.as_str().to_owned()
}

/// The collections (each with its colour) and the tags that hold some face of the family, as
/// chips; a click opens that collection or tag.
fn marks(ui: &mut Ui, library: &mut Library, snapshot: &Snapshot, family: &Family, words: &LibraryWords) {
    let faces = super::view::faces_of(snapshot, std::slice::from_ref(&family.key));
    let holds = |members: &[craft_font_library::FaceId]| members.iter().any(|member| faces.contains(member));
    let data = library.marks().data();
    let collections: Vec<_> = data.collections.iter().filter(|c| holds(&c.members)).map(|c| (c.id, c.name.clone(), c.colour)).collect();
    let tags: Vec<_> = data.tags.iter().filter(|t| holds(&t.members)).map(|t| (t.id, t.name.clone())).collect();
    if collections.is_empty() && tags.is_empty() {
        return;
    }
    let colours = marks_ui::palette(ui.ctx());
    let mut open = None;
    Row::new().wrap(true).gap(Gap::Inline).label(words.details_marks.clone()).show(ui, |ui, _| {
        for (id, name, colour) in &collections {
            let mut chip = Button::new(name.clone()).variant(Variant::look(Emphasis::Soft, Tone::Neutral));
            if let Some((_, swatch)) = colours.get(usize::from(*colour) % colours.len().max(1)) {
                chip = chip.icon(IconSpec::svg(IconId::new("circle_filled")).color(*swatch));
            }
            if chip.show(ui).clicked() {
                open = Some(View::Collection(*id));
            }
        }
        for (id, name) in &tags {
            if Button::new(name.clone()).variant(Variant::SECONDARY).show(ui).clicked() {
                open = Some(View::Tag(*id));
            }
        }
    });
    if let Some(view) = open {
        library.place = Place::Library(view);
    }
}

/// The Info tab: the family's facts, then each face's: its style, PostScript name, version, file,
/// file size, format, copies and what the integrity check found.
fn info(ui: &mut Ui, snapshot: &Snapshot, family: &Family, words: &LibraryWords) {
    let env = Env::of(ui);
    let units = env.units();
    let format = env.format();
    let faces = snapshot.faces_of(family);
    let scanned = sample_face(snapshot, family).and_then(|face| snapshot.preferred(face)).map(|(_, scanned)| scanned);
    let family_facts = [
        (&words.fact_designer, scanned.and_then(|face| face.designer.clone())),
        (&words.fact_foundry, scanned.and_then(|face| face.manufacturer.clone())),
        (&words.fact_scripts, scripts(family.scripts, words)),
        (&words.fact_added, added(ui, faces)),
    ];
    Section::new(words.details_family.clone()).initially_open(true).show(ui, |ui, _| fact_grid(ui, &family_facts));
    for face in faces {
        let Some((file, scanned)) = snapshot.preferred(face) else { continue };
        let copies = snapshot.copies(face).len() as u64;
        let findings = match &file.check {
            Some(Check::Ok) => Some(words.fact_no_findings.as_str().to_owned()),
            Some(Check::Warn(issues) | Check::Damaged(issues)) => {
                Some(issues.iter().map(|issue| styles::issue_text(issue, words)).collect::<Vec<_>>().join(words.outcome_join.as_str()))
            }
            None => None,
        };
        let facts = [
            (&words.fact_postscript, scanned.postscript_name.clone()),
            (&words.fact_version, scanned.version.clone()),
            (&words.fact_file, Some(file.key.path.display().to_string())),
            (&words.fact_size, Some(units.file_size(file.key.stamp.len))),
            (&words.fact_format, format_of(snapshot, face)),
            (&words.fact_copies, (copies > 1).then(|| format.integer(copies))),
            (&words.fact_checks, findings),
        ];
        Section::new(face.style.to_string()).initially_open(true).id_salt(face.id.0).show(ui, |ui, _| fact_grid(ui, &facts));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(family: &str, source: &str, dir: &str) -> InstalledFamily {
        InstalledFamily {
            family: family.to_owned(),
            source: source.to_owned(),
            dir: dir.to_owned(),
            license: "OFL".to_owned(),
            license_file: None,
            files: Vec::new(),
            available_to_all: None,
        }
    }

    #[test]
    fn a_web_download_s_collection_follows_its_folder_in_the_store_before_its_name() {
        let store = Path::new("/fonts/store");
        let families = [installed("Inter", "google/fonts", "google-fonts/inter"), installed("Inter", "notofonts", "noto/inter")];
        let in_noto = store.join("noto/inter/Inter.ttf");
        assert_eq!(source_of(&families, store, "Inter", &[in_noto.as_path()]), Some("notofonts"));
        // The store's copy in the system's font folder is found by its name.
        let copy = Path::new("/home/fonts/Craft-Inter.ttf");
        assert_eq!(source_of(&families, store, "inter", &[copy]), Some("google/fonts"));
        assert_eq!(source_of(&families, store, "Other", &[copy]), None);
    }
}
