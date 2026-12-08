//! The window's body: the library's notices over the picked view, which is the library's
//! families or the Fonts panel, all under a veil that takes folders dropped on the window.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

use craft::behavior::{DisplayOrder, IconId, ItemSource};
use craft::egui::{Id, Rect, Ui};
use craft::font_manager::Tab;
use craft::i18n::Format;
use craft::theme::variant::Tone;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{Button, Link};
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, CollectionEvent, Entry, Gap, ListDrag, Props as _, Show as _, ShowCollection as _, ShowContainer as _};
use craft::ui::form::{SliderField, SliderFieldLayout};
use craft::ui::layout_components::Row;
use craft::ui::list::ThumbAspect;
use craft::ui::notices::{Notice, NoticeAction, NoticeLayout};
use craft::ui::pickers::{ComboBox, Select};
use craft::ui::popover::DropVeil;
use craft::ui::primitives::{ContentPainterCx, TextRun};
use craft::ui::runtime::env::{Env, Label, UnitKind};
use craft::ui::style::{DataColor, TypeRole};
use craft::ui::text::TextField;
use craft::ui::tile_grid::{
    BadgeKind, BadgeLook, BadgeSlot, CaptionPlace, CardText, ColumnRule, GridZoom, Tile, TileBadge, TileGrid, TilePartEvent, TileZoom,
};
use craft_font_library::traits::{
    TAG_BIG_X_HEIGHT, TAG_BLACKLETTER, TAG_CONDENSED, TAG_DECORATIVE, TAG_HANDWRITTEN, TAG_HEAVY, TAG_HIGH_CONTRAST, TAG_ITALIC, TAG_LIGHT, TAG_MONO,
    TAG_MONOLINE, TAG_SANS, TAG_SCRIPT, TAG_SERIF, TAG_SLAB, TAG_SMALL_X_HEIGHT, TAG_VARIABLE, TAG_WIDE,
};
use craft_font_library::{ActivationIndex, FaceId, FaceRecord, Family, FamilyActivity, FamilyKey, Results, SidebarItem, Snapshot, View};

use super::activation::{Change, Target};
use super::commands::LibraryCommand;
use super::faces::{FaceLoader, Sample, Shown, paint_sample, paint_short_sample, sample_face};
use super::marks_ui::{self, FamilyMarks, Request};
use super::smart_ui::Ask;
use super::{Action, DraggedFaces, Library, Place, Problem, Source, Why, samples, sidebar};
use crate::fonts::FontsView;
use crate::prefs::{Layout, LibraryView, SAMPLE_SIZE, SortBy};
use crate::words::LibraryWords;

/// Fills the body with the library's notices and the place the sidebar picked.
pub fn show(ui: &mut Ui, library: &mut Library, fonts: &mut FontsView) {
    let words = Env::of(ui).words::<LibraryWords>().clone();
    DropVeil::new(words.drop_folders.clone()).show_with_files(ui, |ui, dropped| {
        if let Some(dropped) = dropped {
            let paths: Vec<_> = dropped.files.iter().filter_map(|file| file.path.clone()).collect();
            if !paths.is_empty() {
                library.ask(Action::AddFolders(paths));
            }
        }
        notices(ui, library, &words);
        match library.place.clone() {
            Place::Source(source) => {
                fonts.set_tab(match source {
                    Source::Catalogue => Tab::Catalogue,
                    Source::Installed => Tab::Installed,
                });
                fonts.show(ui);
            }
            Place::Library(_) if library.marks().data().folders.is_empty() => {
                Notice::new(Tone::Neutral, words.empty_text.clone())
                    .layout(NoticeLayout::Centred)
                    .title(words.empty_title.clone())
                    .action(NoticeAction::command(LibraryCommand::AddFolder))
                    .show(ui);
            }
            Place::Library(_) => families(ui, library, &words),
        }
    });
}

/// The notices over the view: reading progress, folders that can't be reached, user data that
/// did not load cleanly, and the last problem.
pub(super) fn notices(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let env = Env::of(ui);
    if let Some(progress) = library.status().progress {
        let (done, total) = (env.format().integer(progress.done as u64), env.format().integer(progress.total as u64));
        Notice::new(Tone::Info, words.reading.fill(&[("done", &done), ("total", &total)])).layout(NoticeLayout::Bar).show(ui);
    }
    let unavailable = &library.status().unavailable;
    if !unavailable.is_empty() {
        let count = unavailable.len() as u64;
        let lines: Vec<String> = unavailable.iter().map(|path| path.display().to_string()).collect();
        Notice::new(Tone::Warn, words.unavailable_notice.text(count, &env.format().integer(count))).layout(NoticeLayout::Bar).lines(lines).show(ui);
    }
    super::activation_ui::notices(ui, library, words);
    if library.marks().read_only().is_some() {
        let out = Notice::new(Tone::Warn, words.read_only_text.clone())
            .layout(NoticeLayout::Bar)
            .title(words.read_only_title.clone())
            .action(NoticeAction::new(words.restore_backup.clone()))
            .action(NoticeAction::new(words.start_over.clone()))
            .show(ui);
        match out.action {
            Some(0) => library.ask(Action::RestoreBackup),
            Some(1) => library.ask(Action::StartOver),
            _ => {}
        }
    }
    if let Some(problem) = library.problem() {
        let why = |why: &Why| match why {
            Why::ReadOnly => words.why_read_only.as_str().to_owned(),
            Why::NoBackup => words.why_no_backup.as_str().to_owned(),
            Why::BackupUnusable => words.why_backup_unusable.as_str().to_owned(),
            Why::Other(text) => text.clone(),
        };
        let message = match problem {
            Problem::NotFolders => words.not_folders.as_str().to_owned(),
            Problem::Change(e) => words.change_failed.fill(&[("error", &why(e))]).to_string(),
            Problem::Recovery(e) => words.recovery_failed.fill(&[("error", &why(e))]).to_string(),
        };
        if Notice::new(Tone::Bad, message).layout(NoticeLayout::Bar).dismiss().show(ui).dismissed {
            library.ask(Action::Dismiss);
        }
    }
}

/// The sample sizes the size slider offers, in points.
const SIZES: RangeInclusive<f64> = 12.0..=120.0;
/// How far a zoom key changes the sample size, in points.
const SIZE_STEP: f64 = 4.0;
/// The grid's zoom: the sample size as a factor of the default size, so the zoom keys and the
/// size slider change one value, and tiles grow with their samples.
const ZOOM: TileZoom = TileZoom::bounded(*SIZES.start() / SAMPLE_SIZE as f64, *SIZES.end() / SAMPLE_SIZE as f64, SIZE_STEP / SAMPLE_SIZE as f64, 1.0);
/// A list row's sample band, as a multiple of the sample size.
const LIST_BAND: f32 = 1.6;
/// A tile's sample picture, its width over its height.
const TILE_ASPECT: f32 = 1.5;
/// The most automatic tags a list row's caption names.
const LIST_TAGS: usize = 3;
/// The most automatic tags a tile's narrower caption names.
const TILE_TAGS: usize = 1;
/// The most sidebar entries a search names over the families.
const MOST_MATCHES: usize = 6;

/// The id of the library's search field, which Find focuses.
pub(super) fn search_id() -> Id {
    Id::unique("library-search")
}

/// The families the body shows, in order, and where each key is.
#[derive(Clone)]
pub(crate) struct Families {
    snapshot: Arc<Snapshot>,
    results: Results,
    positions: Arc<HashMap<FamilyKey, usize>>,
}

impl Families {
    /// The families of `results` in `snapshot`.
    pub(crate) fn new(snapshot: Arc<Snapshot>, results: Results) -> Self {
        let positions = results.keys(&snapshot).cloned().enumerate().map(|(at, key)| (key, at)).collect();
        Families { snapshot, results, positions: Arc::new(positions) }
    }

    /// Whether these are the families of `results`: the query engine hands out its last answer
    /// again while nothing changed.
    pub(crate) fn holds(&self, results: &Results) -> bool {
        self.results.generation() == results.generation() && std::ptr::eq(self.results.indices(), results.indices())
    }

    /// What identifies these families among others: the query's generation and answer.
    pub(super) fn identity(&self) -> (u64, usize) {
        (self.results.generation(), self.results.indices().as_ptr() as usize)
    }

    pub(super) fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = &FamilyKey> {
        self.results.keys(&self.snapshot)
    }

    pub(super) fn family(&self, at: usize) -> Option<&Family> {
        self.results.indices().get(at).and_then(|&i| self.snapshot.families.get(i as usize))
    }
}

impl DisplayOrder<FamilyKey> for Families {
    fn len(&self) -> usize {
        self.results.len()
    }

    fn key(&self, at: usize) -> FamilyKey {
        self.family(at).map_or_else(|| FamilyKey(Arc::from("")), |family| family.key.clone())
    }

    fn index_of(&self, key: &FamilyKey) -> Option<usize> {
        self.positions.get(key).copied()
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.family(at).map(|family| Cow::Borrowed(&*family.name))
    }
}

impl ItemSource<FamilyKey> for Families {}

/// The toolbar over the families: search, order, sample text, size and layout.
fn toolbar(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let sorts = [
        Entry::new(SortBy::Name, words.sort_name.clone()),
        Entry::new(SortBy::RecentlyAdded, words.sort_recent.clone()),
        Entry::new(SortBy::Styles, words.sort_styles.clone()),
    ];
    let presets = [
        Entry::new(samples::PANGRAM.to_owned(), words.sentence.clone()),
        Entry::new(samples::ALPHABET.to_owned(), words.alphabet.clone()),
        Entry::new(samples::NUMERALS.to_owned(), words.numerals.clone()),
    ];
    let layouts = [
        Entry::new(Layout::List, words.layout_list.clone()).icon(IconId::new("list")),
        Entry::new(Layout::Tiles, words.layout_tiles.clone()).icon(IconId::new("grid")),
    ];
    let read_only = library.marks().read_only().is_some();
    let mut ask = None;
    let (view, search) = (&mut library.view, &mut library.search);
    Bar::new(words.toolbar.clone(), BarKind::Tool).tab_stops().gap(Gap::Item).show(ui, |ui, _| {
        TextField::search(words.search.clone(), Bind::bound(search)).placeholder(words.search_hint.clone()).id(search_id()).show(ui);
        Select::new(words.sort.clone(), Bind::bound(&mut view.sort), &sorts).show(ui);
        ComboBox::new(words.sample.clone(), Bind::bound(&mut view.sample), &presets).placeholder(words.sample_own.clone()).show(ui);
        let mut size = f64::from(view.size);
        SliderField::new(words.size.clone(), Bind::bound(&mut size), SIZES).unit_kind(UnitKind::Points).layout(SliderFieldLayout::Inline).show(ui);
        if size != f64::from(view.size) {
            view.size = size as f32;
        }
        Segmented::new(words.layout.clone(), Bind::bound(&mut view.layout), &layouts).show(ui);
        let reason = if read_only {
            Some(words.smart_read_only.clone())
        } else if search.trim().is_empty() {
            Some(words.smart_search_needed.clone())
        } else {
            None
        };
        let save = Button::new(words.smart_save_search.clone()).enabled(reason.is_none());
        let save = if let Some(reason) = reason { save.tooltip(reason) } else { save };
        if save.show(ui).clicked() {
            ask = Some(Action::Smart(Ask::FromSearch(search.clone())));
        }
    });
    if let Some(action) = ask {
        library.ask(action);
    }
}

/// The toolbar over the families of the picked view, as a list or as tiles.
pub(super) fn families(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    if super::styles::show(ui, library, words) {
        return;
    }
    toolbar(ui, library, words);
    sidebar_matches(ui, library, words);
    let size = library.view.size;
    library.view.size = if size.is_finite() { size.clamp(*SIZES.start() as f32, *SIZES.end() as f32) } else { SAMPLE_SIZE };
    let families = library.families();
    let snapshot = Arc::clone(&families.snapshot);
    let view = library.view.clone();
    let loader = library.faces.clone();
    let env = Env::of(ui);
    let format = env.format();
    let before = f64::from(view.size / SAMPLE_SIZE);
    let mut factor = before;
    let dragged = Arc::clone(&snapshot);
    let grid = TileGrid::new(words.families.clone())
        .empty(words.no_families.clone())
        .type_ahead(true)
        .selection(Bind::bound(&mut library.selection))
        .zoom(GridZoom::Bound(Bind::bound(&mut factor), ZOOM))
        .drag_payload(move |drag: &ListDrag<FamilyKey>| Some(DraggedFaces(faces_of(&dragged, &drag.keys))));
    let (grid, aspect, tags) = match view.layout {
        Layout::Tiles => (grid.card().card_text(CardText::Library).detail_line().aspect(TILE_ASPECT), TILE_ASPECT, TILE_TAGS),
        Layout::List => {
            // One column as wide as the body, each row's picture the sample's band high.
            let aspect = (ui.available_width() / (view.size * LIST_BAND)).max(1.0);
            (grid.column_rule(ColumnRule::Exactly(1)).caption(CaptionPlace::BelowInline).aspect(aspect), aspect, LIST_TAGS)
        }
    };
    let shown = match &library.place {
        Place::Library(shown) => shown.clone(),
        Place::Source(_) => craft_font_library::View::All,
    };
    let in_tag = matches!(shown, craft_font_library::View::Tag(_));
    let marks = FamilyMarks::cached(&mut library.marks_cache, &mut library.marks, &shown, &families);
    let activation = Arc::clone(library.activation.index());
    let card =
        Card { snapshot: &snapshot, view: &view, loader: &loader, words, format, aspect, tags, marks: &marks, in_tag, activation: &activation };
    let out = grid.show_items(ui, &families, &mut |_, item| match families.family(item.at) {
        Some(family) => card.tile(family),
        None => Tile::new(Label::Empty),
    });
    let counts = (families.len(), library.selection.items.len());
    if library.shown != counts {
        // The status bar read the old counts before this pass changed them.
        library.shown = counts;
        ui.ctx().request_repaint();
    }
    if factor != before {
        library.view.size = (factor as f32 * SAMPLE_SIZE).clamp(*SIZES.start() as f32, *SIZES.end() as f32);
    }
    for event in &out.response.events {
        if let CollectionEvent::Activate(key) = event {
            library.show_styles(key.clone());
        }
        // A tile's actions act on the selection when the tile is in it, as the family menu does.
        if let CollectionEvent::Item(key, TilePartEvent::Action(action)) = event {
            let keys = if library.selection.contains(key) { library.selection.items.clone() } else { vec![key.clone()] };
            if *action == FAVOURITE_ACTION {
                let faces = faces_of(&snapshot, &keys);
                let edit = marks_ui::favourite_edit(&library.marks, faces);
                library.ask(Action::Marks(Request::Edit(edit)));
            } else {
                library.change_activation(&Target::Families(keys), Change::Toggle);
            }
        }
    }
    marks_ui::family_menu(ui, library, &snapshot, out.response.menu.as_ref(), &out.response.response, words);
}

/// The collections, tags, smart filters and folders whose names hold the search, as links that
/// open them over the families. Opening one clears the search.
fn sidebar_matches(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    if library.search.trim().is_empty() {
        return;
    }
    let items = library.query.sidebar_matches(&library.marks, &library.search).to_vec();
    let data = library.marks.data();
    let named = |template: &craft::ui::runtime::env::WordTemplate, name: &str| template.fill(&[("name", name)]);
    let links: Vec<(String, View)> = items
        .iter()
        .filter_map(|item| match item {
            SidebarItem::Collection(id) => {
                data.collections.iter().find(|c| c.id == *id).map(|c| (named(&words.match_collection, &c.name), View::Collection(*id)))
            }
            SidebarItem::Tag(id) => data.tags.iter().find(|t| t.id == *id).map(|t| (named(&words.match_tag, &t.name), View::Tag(*id))),
            SidebarItem::SmartFilter(id) => {
                data.smart_filters.iter().find(|f| f.id == *id).map(|f| (named(&words.match_smart_filter, &f.name), View::SmartFilter(*id)))
            }
            SidebarItem::Folder(id) => data
                .folders
                .iter()
                .find(|f| f.id == *id)
                .map(|f| (named(&words.match_folder, &sidebar::folder_name(&f.path)), View::Folder(f.path.clone()))),
        })
        .take(MOST_MATCHES)
        .collect();
    if links.is_empty() {
        return;
    }
    let mut picked = None;
    Row::new().label(words.sidebar_matches.clone()).gap(Gap::Item).show(ui, |ui, _| {
        for (label, view) in &links {
            if Link::new(label.clone()).show(ui).clicked() {
                picked = Some(view.clone());
            }
        }
    });
    if let Some(view) = picked {
        library.place = Place::Library(view);
        library.search.clear();
    }
}

/// Every face of the families `keys`, in order.
pub(super) fn faces_of(snapshot: &Snapshot, keys: &[FamilyKey]) -> Vec<FaceId> {
    keys.iter().filter_map(|key| snapshot.family(key)).flat_map(|family| snapshot.faces_of(family).iter().map(|face| face.id)).collect()
}

/// The index of a tile's favourite action; its activation action comes after it.
const FAVOURITE_ACTION: usize = 0;

/// What every family's tile reads.
struct Card<'a> {
    snapshot: &'a Snapshot,
    view: &'a LibraryView,
    loader: &'a FaceLoader,
    words: &'a LibraryWords,
    format: &'a Format,
    /// The picture's width over its height.
    aspect: f32,
    /// The most automatic tags the caption names.
    tags: usize,
    /// The marks of the shown families.
    marks: &'a FamilyMarks,
    /// The shown view is a tag.
    in_tag: bool,
    /// Each family's activation.
    activation: &'a ActivationIndex,
}

impl<'a> Card<'a> {
    /// The tile of `family`: its sample in its own face, and its name over its number of styles,
    /// file format and first automatic tags, with its activation badge in the picture's start-top
    /// corner.
    fn tile(&self, family: &'a Family) -> Tile<'a> {
        let words = self.words;
        let face = sample_face(self.snapshot, family);
        let styles = u64::from(family.faces.end - family.faces.start);
        let mut detail = vec![words.styles.text(styles, &self.format.integer(styles)).to_string()];
        detail.extend(face.and_then(|face| file_format(self.snapshot, face)));
        detail.extend(tag_words(family.auto_tags, words).take(self.tags).map(|word| word.as_str().to_owned()));
        if self.marks.is_partial(&family.key) {
            let partly = if self.in_tag { &words.partly_tag } else { &words.partly_collection };
            detail.push(partly.as_str().to_owned());
        }
        // A tile shows a few letters whole; a list row has room for the line.
        let tiles = self.view.layout == Layout::Tiles;
        let text =
            if tiles { samples::short_for_family(&self.view.sample, family.scripts) } else { samples::for_family(&self.view.sample, family.scripts) };
        let paint = if tiles { paint_short_sample } else { paint_sample };
        let (snapshot, loader, points) = (self.snapshot, self.loader, self.view.size);
        let mut tile = Tile::new(family.name.to_string()).detail(detail.join(words.detail_join.as_str()));
        let name = &[("family", &*family.name)];
        if self.marks.is_favourite(&family.key) {
            let badge =
                TileBadge::new(BadgeSlot::EndTop, BadgeKind::Glyph(IconId::new("star_filled")), Tone::Neutral, Some(words.favourite_mark.clone()));
            tile = tile.badge(badge).action_named(IconId::new("star_filled"), LibraryCommand::ToggleFavourite, words.unfavourite_family.fill(name));
        } else {
            tile = tile.action_named(IconId::new("star"), LibraryCommand::ToggleFavourite, words.favourite_family.fill(name));
        }
        let activity = self.activation.of(self.snapshot, &family.key);
        if let Some(badge) = activation_badge(&activity, words, self.format) {
            tile = tile.badge(badge);
        }
        if activity.activatable() > 0 {
            let label = if activity.all_wanted() { &words.deactivate_family } else { &words.activate_family };
            tile = tile.action_named(IconId::new("success"), LibraryCommand::ToggleActive, label.fill(name));
        }
        tile.badge_look(BadgeLook::Plate).thumb(ThumbAspect::from_ratio(self.aspect), move |cx, rect| {
            let shown = face.map_or(Shown::Unavailable, |face| loader.shown(cx, snapshot, face));
            match shown {
                Shown::Ready(font) => paint(cx, rect, Sample { text, font: &font, points, color: DataColor::new(cx.ink()) }),
                // The sample shows once the face lands; the registry wakes the window.
                Shown::Loading => {}
                Shown::TooLarge => stand_in(cx, rect, &family.name, &words.too_large),
                Shown::Unavailable => stand_in(cx, rect, &family.name, &words.unreadable),
            }
        })
    }
}

/// The badge of a family's activation: a filled glyph when every face that can be is active, the
/// count of active faces when some are, "Installed" for a family installed on the system, and
/// none otherwise. A wanted face that isn't active turns it to the warning tone, with a glyph
/// and a name that say so.
fn activation_badge(activity: &FamilyActivity, words: &LibraryWords, format: &Format) -> Option<TileBadge> {
    let (on, total) = (activity.on(), activity.activatable());
    let counts = [("on", format.integer(on)), ("total", format.integer(total))];
    let counts: Vec<(&str, &str)> = counts.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let partly = words.badge_partly.fill(&counts).to_string();
    let (kind, tip) = if activity.pending > 0 {
        (BadgeKind::Glyph(IconId::new("clock")), words.badge_pending.clone())
    } else if total > 0 && on >= total {
        (BadgeKind::Glyph(IconId::new("check")), words.badge_active.clone())
    } else if on > 0 {
        (BadgeKind::Text(Label::from(words.badge_count.fill(&counts).to_string())), Label::from(partly.clone()))
    } else if activity.installed > 0 && !activity.needs_attention() {
        (BadgeKind::Text(words.badge_installed.clone()), words.badge_installed_tip.clone())
    } else if activity.needs_attention() {
        (BadgeKind::Glyph(IconId::new("warning")), words.badge_attention.clone())
    } else {
        return None;
    };
    if !activity.needs_attention() {
        let tone = if matches!(kind, BadgeKind::Glyph(_)) && on > 0 { Tone::Good } else { Tone::Neutral };
        return Some(TileBadge::new(BadgeSlot::StartTop, kind, tone, Some(tip)));
    }
    let kind = if matches!(kind, BadgeKind::Text(_)) { kind } else { BadgeKind::Glyph(IconId::new("warning")) };
    let tip = if on > 0 {
        format!("{}{}{}", words.badge_attention.as_str(), words.outcome_join.as_str(), partly)
    } else {
        words.badge_attention.as_str().to_owned()
    };
    Some(TileBadge::new(BadgeSlot::StartTop, kind, Tone::Warn, Some(Label::from(tip))))
}

/// The family name in the interface's face over a muted `note`, for a family whose own face
/// isn't drawn.
fn stand_in(cx: &ContentPainterCx<'_>, rect: Rect, name: &str, note: &Label) {
    let style = cx.style_cx();
    let muted = style.color(style.tokens.color.text.muted);
    let (name_band, note_band) = rect.split_top_bottom_at_fraction(0.5);
    cx.with_draw(|draw| {
        draw.text(name_band, &TextRun::new(name).role(TypeRole::BodyStrong).elide());
        draw.text(note_band, &TextRun::new(note.as_str()).role(TypeRole::Caption).color(muted).elide());
    });
}

/// The file format of `face`'s preferred copy, from its file name: "TTF", "OTC".
fn file_format(snapshot: &Snapshot, face: &FaceRecord) -> Option<String> {
    let (file, _) = snapshot.preferred(face)?;
    Some(file.key.path.extension()?.to_str()?.to_ascii_uppercase())
}

/// The name of the automatic tag `bit`.
pub(super) fn tag_word(bit: u32, words: &LibraryWords) -> Option<&Label> {
    tag_table(words).into_iter().find(|(have, _)| *have == bit).map(|(_, word)| word)
}

fn tag_table(words: &LibraryWords) -> [(u32, &Label); 18] {
    [
        (TAG_SERIF, &words.tag_serif),
        (TAG_SLAB, &words.tag_slab),
        (TAG_SANS, &words.tag_sans),
        (TAG_SCRIPT, &words.tag_script),
        (TAG_MONO, &words.tag_mono),
        (TAG_HANDWRITTEN, &words.tag_handwritten),
        (TAG_BLACKLETTER, &words.tag_blackletter),
        (TAG_DECORATIVE, &words.tag_decorative),
        (TAG_VARIABLE, &words.tag_variable),
        (TAG_ITALIC, &words.tag_italic),
        (TAG_LIGHT, &words.tag_light),
        (TAG_HEAVY, &words.tag_heavy),
        (TAG_CONDENSED, &words.tag_condensed),
        (TAG_WIDE, &words.tag_wide),
        (TAG_HIGH_CONTRAST, &words.tag_high_contrast),
        (TAG_MONOLINE, &words.tag_monoline),
        (TAG_BIG_X_HEIGHT, &words.tag_big_x_height),
        (TAG_SMALL_X_HEIGHT, &words.tag_small_x_height),
    ]
}

/// The names of the automatic tags in `tags`, the classes first.
fn tag_words(tags: u32, words: &LibraryWords) -> impl Iterator<Item = &Label> {
    tag_table(words).into_iter().filter(move |(bit, _)| tags & bit != 0).map(|(_, word)| word)
}
