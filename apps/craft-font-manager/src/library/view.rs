//! The window's body: the library's notices over the picked view, which is the library's
//! families or the Fonts panel, all under a veil that takes folders dropped on the window.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;
use std::sync::Arc;

use craft::behavior::{DisplayOrder, ItemSource};
use craft::egui::{Id, Ui};
use craft::font_manager::Tab;
use craft::i18n::Format;
use craft::theme::variant::Tone;
use craft::ui::buttons::Link;
use craft::ui::contract::{
    Bind, CollectionEvent, Gap, ListDrag, Politeness, Props as _, Show as _, ShowCollection as _, ShowContainer as _, SpaceAction, announce,
};
use craft::ui::layout_components::Row;
use craft::ui::notices::{Notice, NoticeAction, NoticeLayout};
use craft::ui::popover::DropVeil;
use craft::ui::runtime::commands::{FireSource, fire};
use craft::ui::runtime::env::{Env, Label};
use craft::ui::runtime::focus::{self, FocusTarget};
use craft::ui::style::StyleCx;
use craft::ui::tile_grid::{CaptionPlace, CardText, ColumnRule, GridEvent, GridZoom, Tile, TileGrid, TileGroup, TilePartEvent, TileZoom};
use craft_font_library::traits::{
    TAG_BIG_X_HEIGHT, TAG_BLACKLETTER, TAG_COLOUR, TAG_CONDENSED, TAG_DECORATIVE, TAG_HANDWRITTEN, TAG_HEAVY, TAG_HIGH_CONTRAST, TAG_ITALIC,
    TAG_LIGHT, TAG_MONO, TAG_MONOLINE, TAG_SANS, TAG_SCRIPT, TAG_SERIF, TAG_SLAB, TAG_SMALL_X_HEIGHT, TAG_VARIABLE, TAG_WIDE,
};
use craft_font_library::{FaceId, Family, FamilyKey, Group, GroupKey, MarkId, Results, SidebarItem, Snapshot, View};

use super::activation::{Change, Target};
use super::cards::{Card, Shape};
use super::commands::LibraryCommand;
use super::marks_ui::{self, FamilyMarks, Request};
use super::{Action, DraggedFaces, Library, Place, Problem, Why, sidebar};
use crate::fonts::FontsView;
use crate::prefs::{Layout, SAMPLE_SIZE};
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
        fonts.follow(&library.place);
        match library.place.clone() {
            Place::Catalogue { .. } => {
                fonts.set_tab(Tab::Catalogue);
                fonts.show(ui);
            }
            Place::Library(view) if library_only(&view) && library.marks().data().folders.is_empty() => {
                let notice = Notice::new(Tone::Neutral, words.empty_text.clone())
                    .layout(NoticeLayout::Centred)
                    .title(words.empty_title.clone())
                    .action(NoticeAction::command(LibraryCommand::AddFolder));
                centred(ui, notice);
            }
            Place::Library(_) => families(ui, library, &words),
            Place::Compare => super::compare::show(ui, library, &words),
        }
    });
}

/// The notices over the view: folders that can't be reached, user data that did not load
/// cleanly, and the last problem.
pub(super) fn notices(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let env = Env::of(ui);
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
            Problem::ComparisonFull => super::compare::full_text(words, env.format()),
        };
        if Notice::new(Tone::Bad, message).layout(NoticeLayout::Bar).dismiss().show(ui).dismissed {
            library.ask(Action::Dismiss);
        }
    }
}

/// The sample sizes the size slider offers, in points.
pub(super) const SIZES: RangeInclusive<f64> = 12.0..=120.0;
/// How far a zoom key or Zoom In and Zoom Out change the sample size, in points.
pub(super) const SIZE_STEP: f64 = 4.0;
/// The grid's zoom: the sample size as a factor of the default size, so the zoom keys and the
/// size slider change one value, and tiles grow with their samples.
const ZOOM: TileZoom = TileZoom::bounded(*SIZES.start() / SAMPLE_SIZE as f64, *SIZES.end() / SAMPLE_SIZE as f64, SIZE_STEP / SAMPLE_SIZE as f64, 1.0);
/// The most sidebar entries a search names over the families.
const MOST_MATCHES: usize = 6;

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

    /// The runs of families under one header, when the families are grouped.
    pub(super) fn groups(&self) -> &[Group] {
        self.results.groups()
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

/// The id of the families' grid. It is fixed, so the grid keeps the keyboard focus when the details
/// pane opens or closes beside it and changes where the grid sits in the window.
pub(super) fn families_id() -> Id {
    Id::unique("library-families")
}

/// The toolbar over the families of the picked view, as a list or as tiles.
pub(super) fn families(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    super::toolbar::show(ui, library, words);
    sidebar_matches(ui, library, words);
    let size = library.view.size;
    library.view.size = if size.is_finite() { size.clamp(*SIZES.start() as f32, *SIZES.end() as f32) } else { SAMPLE_SIZE };
    filter_notice(ui, library, words);
    let families = library.families();
    let hidden = library.facet_counts().hidden as usize;
    if library.hidden != hidden {
        library.hidden = hidden;
        ui.ctx().request_repaint();
    }
    announce_count(ui, library, words, families.len());
    library.refresh_sources(words);
    let snapshot = Arc::clone(&families.snapshot);
    let view = library.view.clone();
    let loader = library.faces.clone();
    let env = Env::of(ui);
    let format = env.format();
    let before = f64::from(view.size / SAMPLE_SIZE);
    let mut factor = before;
    let shown = match &library.place {
        Place::Library(shown) => shown.clone(),
        Place::Catalogue { .. } | Place::Compare => View::All,
    };
    if families.is_empty() {
        if library.shown != (0, 0) {
            library.shown = (0, 0);
            ui.ctx().request_repaint();
        }
        empty(ui, &shown, !library.search.trim().is_empty(), words);
        return;
    }
    let comparing = library.comparing();
    let compared: Vec<FamilyKey> = if comparing { library.compare.members().iter().map(|m| m.family.clone()).collect() } else { Vec::new() };
    let dragged = Arc::clone(&snapshot);
    let shape = Shape::of(&StyleCx::of_env(ui.ctx(), &env), view.layout, ui.available_width(), view.size);
    let grid = TileGrid::new(words.families.clone())
        .id(families_id())
        .type_ahead(true)
        .selection(Bind::bound(&mut library.selection))
        .zoom(GridZoom::Bound(Bind::bound(&mut factor), ZOOM))
        .drag_payload(move |drag: &ListDrag<FamilyKey>| Some(DraggedFaces(faces_of(&dragged, &drag.keys))))
        .column_rule(ColumnRule::Exactly(shape.columns))
        .caption(CaptionPlace::None)
        .aspect(shape.aspect);
    // While comparing, Space adds the lead to the comparison or takes it out.
    let grid = if comparing { grid.space(SpaceAction::Preview) } else { grid };
    let grid = match view.layout {
        Layout::Tiles => grid.card().card_text(CardText::Library),
        Layout::List => grid,
    };
    let groups = tile_groups(&families, &library.closed_groups, words, format);
    let grid = if groups.is_empty() { grid } else { grid.groups(&groups).collapsible() };
    let in_tag = matches!(shown, View::Tag(_));
    let marks = FamilyMarks::cached(&mut library.marks_cache, &mut library.marks, &shown, &families);
    let activation = Arc::clone(library.activation.index());
    let user_tags: Vec<(MarkId, String)> = library.marks.data().tags.iter().map(|tag| (tag.id, tag.name.clone())).collect();
    let index = library.marks.index();
    let card = Card {
        snapshot: &snapshot,
        view: &view,
        loader: &loader,
        words,
        format,
        shape,
        marks: &marks,
        in_tag,
        activation: &activation,
        user_tags: &user_tags,
        index,
        sources: &library.sources,
        compared: &compared,
    };
    // By key: with group headers the item's position counts the header rows too.
    let out = grid.show_items(ui, &families, &mut |key, _| match families.index_of(key).and_then(|at| families.family(at)) {
        Some(family) => card.tile(family),
        None => Tile::new(Label::Empty),
    });
    for event in &out.events {
        if let GridEvent::GroupOpen { group, open } = event
            && let Some(run) = families.groups().get(*group)
        {
            if *open {
                library.closed_groups.remove(&run.key);
            } else {
                library.closed_groups.insert(run.key);
            }
        }
    }
    let counts = (families.len(), library.selection.items.len());
    if library.shown != counts {
        // The sample bar read the old counts before this pass changed them.
        library.shown = counts;
        ui.ctx().request_repaint();
    }
    if factor != before {
        library.view.size = (factor as f32 * SAMPLE_SIZE).clamp(*SIZES.start() as f32, *SIZES.end() as f32);
    }
    // The grid activates on a double click's second press, before egui counts the double click on
    // its release, so the click count comes from the grid: 0 for Enter.
    let double_click = out.response.activation_clicks >= 2;
    super::compare::follow_families(ui.ctx(), library, &out.response.events);
    for event in &out.response.events {
        // A double click toggles the family's activation, and leaves the comparison as it was
        // before; Enter takes the keys to its details, or to the comparison while comparing.
        if let CollectionEvent::Activate(key) = event {
            if double_click {
                library.undo_click(key);
                library.change_activation(&Target::Families(vec![key.clone()]), Change::Toggle);
            } else if comparing {
                focus::request(ui.ctx(), FocusTarget::Id(super::compare::members_id()));
            } else {
                fire(ui.ctx(), LibraryCommand::ShowDetails, FireSource::Key);
            }
        }
        // A tile's one action, the star, acts on the selection when the tile is in it, as the family
        // menu does. The tile grid stacks actions down from the corner over the sample, so
        // activation stays with a double click, the details pane, the menu and the keys.
        if let CollectionEvent::Item(key, TilePartEvent::Action(_)) = event {
            let keys = if library.selection.contains(key) { library.selection.items.clone() } else { vec![key.clone()] };
            let faces = faces_of(&snapshot, &keys);
            let edit = marks_ui::favourite_edit(&library.marks, faces);
            library.ask(Action::Marks(Request::Edit(edit)));
        }
    }
    marks_ui::family_menu(ui, library, &snapshot, out.response.menu.as_ref(), &out.response.response, words);
}

/// The headers over the runs of grouped families: each names its category or main script and
/// how many families it holds, and is keyed by a family key no family has.
fn tile_groups(families: &Families, closed: &HashSet<GroupKey>, words: &LibraryWords, format: &Format) -> Vec<TileGroup<FamilyKey>> {
    families
        .groups()
        .iter()
        .map(|run| {
            let (id, title) = match run.key {
                GroupKey::Category(category) => (category.id(), words.category_name(category).clone()),
                GroupKey::Script(code) => (code, words.main_script_name(code)),
            };
            let kind = if matches!(run.key, GroupKey::Category(_)) { "category" } else { "script" };
            let key = FamilyKey(Arc::from(format!("\u{1}group:{kind}:{id}")));
            let n = run.count as u64;
            TileGroup::new(key, run.start, run.count, title.as_str())
                .detail(words.shown_families.text(n, &format.integer(n)).to_string())
                .open(!closed.contains(&run.key))
        })
        .collect()
}

/// Says how many families show when the script, category, covering or hiding filters change.
fn announce_count(ui: &Ui, library: &mut Library, words: &LibraryWords, shown: usize) {
    let view = &library.view;
    let filters = (view.script.clone(), view.category.clone(), view.script_covers, view.show_non_text);
    if library.announced.as_ref() == Some(&filters) {
        return;
    }
    if library.announced.is_some() {
        let n = shown as u64;
        announce(ui.ctx(), words.shown_now.text(n, &Env::of(ui).format().integer(n)).to_string(), Politeness::Polite);
    }
    library.announced = Some(filters);
}

/// The notice that says the script or category filter is on, with a way to clear them.
fn filter_notice(ui: &mut Ui, library: &Library, words: &LibraryWords) {
    if !library.view.filtered() {
        return;
    }
    let view = &library.view;
    let script = Some(view.script.trim()).filter(|code| !code.is_empty()).map(|code| {
        let canonical = craft_font_library::traits::script_codes().map(|(name, _)| name).find(|name| name.eq_ignore_ascii_case(code)).unwrap_or(code);
        if view.script_covers { words.script_name(canonical) } else { words.main_script_name(canonical) }
    });
    let category = view.category().map(|category| words.category_name(category).clone());
    let names: Vec<&str> = script.iter().chain(category.iter()).map(Label::as_str).collect();
    Notice::new(Tone::Info, words.filter_notice.fill(&[("filters", &names.join(words.detail_join.as_str()))]))
        .layout(NoticeLayout::Bar)
        .action(NoticeAction::command(LibraryCommand::ClearFilters))
        .show(ui);
}

/// Whether `view` lists only families with a face in the library's folders, so it stays empty
/// until there is a folder.
fn library_only(view: &View) -> bool {
    matches!(view, View::Folders | View::Folder(_) | View::Active | View::Inactive | View::NeedsAttention)
}

/// The notice in place of the families when the view `shown` lists none: what the view would
/// hold and how to fill it. `searching` says a search left nothing.
fn empty(ui: &mut Ui, shown: &View, searching: bool, words: &LibraryWords) {
    let (title, text) = match shown {
        _ if searching => (Some(&words.empty_search_title), &words.empty_search_text),
        View::Collection(_) => (Some(&words.empty_collection_title), &words.empty_mark_text),
        View::Tag(_) => (Some(&words.empty_tag_title), &words.empty_mark_text),
        View::SmartFilter(_) => (Some(&words.empty_filter_title), &words.empty_filter_text),
        View::Favourites => (Some(&words.empty_favourites_title), &words.empty_favourites_text),
        View::Active => (Some(&words.empty_active_title), &words.empty_active_text),
        View::Installed(_) => (Some(&words.empty_installed_title), &words.empty_installed_text),
        _ => (None, &words.no_families),
    };
    let mut notice = Notice::new(Tone::Neutral, text.clone()).layout(NoticeLayout::Centred);
    if let Some(title) = title {
        notice = notice.title(title.clone());
    }
    centred(ui, notice);
}

/// Shows a centred notice in the middle of the room left in the pane. A centred notice stands at
/// the top of its room and takes its natural height, so the height it had last pass sets the
/// offset.
fn centred(ui: &mut Ui, notice: Notice<'_>) {
    let room = ui.available_rect_before_wrap();
    let key = ui.scope_id().with("centred notice");
    let known: f32 = ui.data(|data| data.get_temp(key)).unwrap_or(0.0);
    let top = room.top() + ((room.height() - known) / 2.0).max(0.0);
    let at = craft::egui::Rect::from_min_max(craft::egui::pos2(room.left(), top), room.max);
    let height = ui.scope_builder(craft::egui::UiBuilder::new().max_rect(at), |ui| notice.show(ui).response.rect.height()).inner;
    if (height - known).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(key, height));
        ui.ctx().request_repaint();
    }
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

/// The name of the automatic tag `bit`.
pub(super) fn tag_word(bit: u32, words: &LibraryWords) -> Option<&Label> {
    tag_table(words).into_iter().find(|(have, _)| *have == bit).map(|(_, word)| word)
}

fn tag_table(words: &LibraryWords) -> [(u32, &Label); 19] {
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
        (TAG_COLOUR, &words.tag_colour),
    ]
}

/// The names of the automatic tags in `tags`, the classes first.
pub(super) fn tag_words(tags: u32, words: &LibraryWords) -> impl Iterator<Item = &Label> {
    tag_table(words).into_iter().filter(move |(bit, _)| tags & bit != 0).map(|(_, word)| word)
}
