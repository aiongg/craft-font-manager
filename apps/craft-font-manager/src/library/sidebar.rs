//! The sidebar: one tree of the library's views, the user's collections, smart filters and tags,
//! the library folders with the folders below them, and the sources the Fonts panel shows; and
//! the split that shows it beside the window's body at the width the user drags it to.

use std::borrow::Cow;
use std::path::Path;

use craft::behavior::dock::SplitSize;
use craft::behavior::{Axis, DisplayOrder, EditEvent, ItemSource, Selection, SelectionChange};
use craft::egui::{Ui, vec2};
use craft::i18n::Format;
use craft::settings::SharedSettings;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::Button;
use craft::ui::contract::{
    Bind, CollectionEvent, Gap, PaneEdge, Props as _, ShellPane, Show as _, ShowCollection as _, ShowContainer as _, SizeLimits, Sizing,
};
use craft::ui::dialog::{DialogHost, PromptAnswer, PromptChoice, StandardPrompt};
use craft::ui::display::Divider;
use craft::ui::docking::SplitArea;
use craft::ui::docking::SplitFramesCx as _;
use craft::ui::docking::tree::FrameRules;
use craft::ui::layout_components::Stack;
use craft::ui::list::{List, ListRow, OpenSet, RowInk};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::env::{Env, Label};
use craft::ui::shell::ShellRegion;
use craft::ui::style::SurfaceKind;
use craft_font_library::{Counts, MarkId, View};

use super::activation::Target;
use super::commands::LibraryCommand;
use super::smart_ui::Ask;
use super::{Action, Library, Place, Source, marks_ui};
use crate::prefs::Prefs;
use crate::words::LibraryWords;

/// A section of the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Head {
    Library,
    Collections,
    SmartFilters,
    Tags,
    Folders,
    Sources,
}

/// A row of the sidebar, by what it stands for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    /// A section's title.
    Head(Head),
    /// A view of the library.
    View(View),
    /// A source the Fonts panel shows.
    Source(Source),
}

/// What the sidebar keeps between frames.
pub struct SidebarState {
    /// The open groups; sections start open, folders closed.
    open: OpenSet<Row>,
}

impl SidebarState {
    pub fn new() -> Self {
        let mut open = OpenSet::new();
        for head in [Head::Library, Head::Collections, Head::SmartFilters, Head::Tags, Head::Folders, Head::Sources] {
            open.set(&Row::Head(head), true);
        }
        SidebarState { open }
    }

    /// Opens the section `head`, so a row new in it shows.
    pub(super) fn reveal(&mut self, head: Head) {
        self.open.set(&Row::Head(head), true);
    }
}

/// One row as the list shows it.
struct Entry {
    key: Row,
    label: Label,
    depth: usize,
    /// Rows below it, in the tree.
    group: bool,
    count: Option<u32>,
    /// A library folder that can't be reached.
    unavailable: bool,
}

/// The rows the tree shows: each one whose groups above it are all open.
struct Shown<'a>(Vec<&'a Entry>);

impl DisplayOrder<Row> for Shown<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> Row {
        self.0.get(at).map_or(Row::Head(Head::Library), |e| e.key.clone())
    }

    fn index_of(&self, key: &Row) -> Option<usize> {
        self.0.iter().position(|e| e.key == *key)
    }

    fn depth(&self, at: usize) -> usize {
        self.0.get(at).map_or(0, |e| e.depth)
    }

    fn has_children(&self, at: usize) -> bool {
        self.0.get(at).is_some_and(|e| e.group)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0.get(at).map(|e| Cow::Borrowed(e.label.as_str()))
    }
}

impl ItemSource<Row> for Shown<'_> {}

/// The row of `place`.
fn row_of(place: &Place) -> Row {
    match place {
        Place::Library(view) => Row::View(view.clone()),
        Place::Source(source) => Row::Source(*source),
    }
}

/// The last path component of `path`, or the whole path for a root of the file system.
pub(super) fn folder_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// Every row of the sidebar, open or not, in order.
fn entries(library: &Library, counts: &Counts, words: &LibraryWords) -> Vec<Entry> {
    let mut rows = Vec::new();
    let head = |rows: &mut Vec<Entry>, head: Head, label: &Label, children: bool| {
        rows.push(Entry { key: Row::Head(head), label: label.clone(), depth: 0, group: children, count: None, unavailable: false });
    };
    let view = |view: View, label: Label, depth: usize| Entry {
        count: counts.of(&view),
        key: Row::View(view),
        label,
        depth,
        group: false,
        unavailable: false,
    };

    head(&mut rows, Head::Library, &words.library, true);
    rows.push(view(View::All, words.all_fonts.clone(), 1));
    rows.push(view(View::Recent, words.recent.clone(), 1));
    rows.push(view(View::Favourites, words.favourites.clone(), 1));
    rows.push(view(View::Active, words.active_view.clone(), 1));
    rows.push(view(View::Inactive, words.inactive_view.clone(), 1));
    rows.push(view(View::NeedsAttention, words.attention_view.clone(), 1));

    let data = library.marks().data();
    head(&mut rows, Head::Collections, &words.collections, !data.collections.is_empty());
    for c in &data.collections {
        rows.push(view(View::Collection(c.id), Label::from(c.name.clone()), 1));
    }
    head(&mut rows, Head::SmartFilters, &words.smart_filters, !data.smart_filters.is_empty());
    for f in &data.smart_filters {
        rows.push(view(View::SmartFilter(f.id), Label::from(f.name.clone()), 1));
    }
    head(&mut rows, Head::Tags, &words.tags, !data.tags.is_empty());
    for t in &data.tags {
        rows.push(view(View::Tag(t.id), Label::from(t.name.clone()), 1));
    }

    let tree = library.folder_tree();
    head(&mut rows, Head::Folders, &words.folders, !tree.is_empty());
    let unavailable = &library.status().unavailable;
    for node in tree {
        let mut entry = view(View::Folder(node.path.clone()), Label::from(folder_name(&node.path)), node.depth + 1);
        entry.group = node.has_children;
        if node.depth > 0 {
            entry.count = Some(node.families);
        }
        entry.unavailable = node.depth == 0 && unavailable.contains(&node.path);
        rows.push(entry);
    }

    head(&mut rows, Head::Sources, &words.sources, true);
    for (source, label) in [(Source::Catalogue, &words.catalogue), (Source::Installed, &words.installed)] {
        rows.push(Entry { key: Row::Source(source), label: label.clone(), depth: 1, group: false, count: None, unavailable: false });
    }
    rows
}

/// The rows whose groups above them are all open.
fn shown<'a>(rows: &'a [Entry], open: &OpenSet<Row>) -> Vec<&'a Entry> {
    let mut shown = Vec::new();
    let mut closed_at: Option<usize> = None;
    for entry in rows {
        if closed_at.is_some_and(|depth| entry.depth > depth) {
            continue;
        }
        closed_at = (entry.group && !open.is_open(&entry.key)).then_some(entry.depth);
        shown.push(entry);
    }
    shown
}

/// The library folder at `path`, when it is one.
fn root_id(library: &Library, path: &Path) -> Option<MarkId> {
    library.marks().data().folders.iter().find(|f| f.path == path).map(|f| f.id)
}

/// The two bodies of the window's split.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Side {
    Sidebar,
    Body,
}

/// The sidebar's width limits under the theme's dock column width `column`: the width it starts
/// at, the least and the most.
fn widths(column: f32) -> (f32, f32, f32) {
    (column, column / 2.0, column * 2.0)
}

/// The sidebar beside `body`, at the width the user gave it in `settings`. A drag of the divider
/// or its arrow keys save the new width there; a double click on it sets the default back. The
/// body keeps at least a dock column's width.
pub fn beside<S>(
    ui: &mut Ui,
    settings: &SharedSettings<Prefs>,
    state: &mut S,
    mut sidebar: impl FnMut(&mut Ui, &mut S),
    mut body: impl FnMut(&mut Ui, &mut S),
) {
    let env = Env::of(ui);
    let words = env.words::<LibraryWords>().clone();
    let (start, least, most) = widths(env.tokens.size.dock.column);
    let width = settings.lock().get().sidebar.width.unwrap_or(start).clamp(least, most);
    let limits = move |side: &Side| match side {
        Side::Sidebar => SizeLimits::new(vec2(least, 0.0), vec2(most, SizeLimits::BOUND)),
        Side::Body => SizeLimits::at_least(vec2(start, 0.0)),
    };
    let stripless = |_: &Side| true;
    let rules = FrameRules::new(&limits).stripless(&stripless);
    let area = SplitArea::pair(
        words.library.clone(),
        Axis::X,
        (Side::Sidebar, Side::Body),
        SplitSize::FixedFirst(width),
        rules,
        u128::from(start.to_bits()),
    )
    .divider_label(words.resize_sidebar.clone())
    .show(ui, |ui, cx| {
        for (side, rect) in cx.group_frames::<Side>() {
            match side {
                // The sidebar's pane looks as an edge slot of the shell does, with the divider as its rule.
                Side::Sidebar => {
                    let pane = ShellPane::new("library").edge(PaneEdge::Start).extent(rect.width()).at(rect);
                    ShellRegion::pane(pane).surface(SurfaceKind::Chrome).label(words.sidebar.clone()).show(ui, |ui, _| sidebar(ui, state));
                }
                Side::Body => {
                    Stack::new().sizing(Sizing::Fill).show_at(ui, rect, |ui, _| body(ui, state));
                }
            }
        }
    });
    let mut saved = None;
    for event in area.output.pair_size() {
        if let Some(SplitSize::FixedFirst(width)) = event.value() {
            saved = Some(Some(width.clamp(least, most)));
        }
    }
    if area.output.reset.is_some() {
        saved = Some(None);
    }
    if let Some(width) = saved {
        settings.lock().update(|prefs| prefs.sidebar.width = width);
    }
}

/// Fills the sidebar: the tree, then Add Folder under it.
pub fn show(ui: &mut Ui, library: &mut Library) {
    let words = Env::of(ui).words::<LibraryWords>().clone();
    let counts = library.query_counts();
    let env = Env::of(ui);
    let format = env.format();
    let rows = entries(library, &counts, &words);
    let groups: Vec<Row> = rows.iter().filter(|e| e.group).map(|e| e.key.clone()).collect();
    let shown_rows = Shown(shown(&rows, &library.sidebar.open));
    let mut selection = Selection::single(row_of(&library.place));
    Stack::new().sizing(Sizing::Fill).label(words.sidebar.clone()).show(ui, |ui, _| {
        marks_ui::start_rename(ui.ctx(), library);
        let colours = marks_ui::palette(ui.ctx());
        let writable = library.marks().read_only().is_none();
        let out = List::new(words.places.clone())
            .id(marks_ui::sidebar_list())
            .tree(true)
            .rename(true)
            .can_rename(|key: &Row| writable && matches!(key, Row::View(View::Collection(_) | View::Tag(_))))
            .takes_drop(marks_ui::drop_kind(writable))
            .selection(Bind::bound(&mut selection))
            .show_items(ui, &shown_rows, &mut |key, item| {
                let Some(entry) = shown_rows.0.get(item.at) else { return ListRow::new(Label::Empty) };
                let mut row = ListRow::new(entry.label.clone()).depth(entry.depth);
                if entry.group {
                    row = row.group(library.sidebar.open.is_open(key));
                }
                if matches!(key, Row::Head(_)) {
                    row = row.strong(true);
                }
                if let Row::View(View::Collection(id)) = key
                    && let Some(c) = library.marks().data().collections.iter().find(|c| c.id == *id)
                {
                    let at = usize::from(c.colour) % colours.len().max(1);
                    if let Some((chip, _)) = colours.get(at) {
                        row = row.label_chip(*chip, words.colour_n.fill(&[("n", &format.integer(at as u64 + 1))]));
                    }
                }
                if entry.unavailable {
                    row = row.ink(RowInk::Muted).trailing(words.unavailable.clone());
                } else if let Some(count) = entry.count {
                    row = row.trailing(format.integer(count as u64));
                }
                row
            });
        for event in &out.events {
            match event {
                CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } => {
                    if let Some(place) = keys.last().and_then(place_of) {
                        library.place = place;
                    }
                }
                CollectionEvent::Rename(EditEvent::Commit { after, .. }) => {
                    if let Some(mark) = marks_ui::mark_of(&after.key) {
                        library.ask(Action::Marks(marks_ui::Request::Rename(mark, after.name.clone())));
                    }
                }
                CollectionEvent::Dropped { at, payload, .. } => {
                    if let Some(action) = marks_ui::dropped(at, payload) {
                        library.ask(action);
                    }
                }
                CollectionEvent::Open(change) => {
                    library.sidebar.open.apply(&change.key, change.open, change.all, &groups);
                }
                _ => {}
            }
        }
        let read_only = library.marks().read_only().is_some();
        match out.menu.as_ref().map(|request| &request.key) {
            Some(Row::View(View::Folder(path))) => {
                let target = Target::View(View::Folder(path.clone()));
                let root = root_id(library, path);
                Menu::context(words.folder_menu.clone(), &out.response).show(ui, |ui, _| {
                    if activation_items(ui) {
                        library.menu_target = Some(target.clone());
                    }
                    if let Some(id) = root {
                        Divider::horizontal().show(ui);
                        let item = MenuItem::new(words.remove_folder.clone()).enabled(!read_only);
                        let item = if read_only { item.tooltip(words.marks_read_only.clone()) } else { item };
                        if item.show(ui).ran {
                            library.ask(Action::AskRemove(id));
                        }
                    }
                });
            }
            Some(Row::View(View::SmartFilter(id))) => {
                let id = *id;
                Menu::context(words.smart_menu.clone(), &out.response).show(ui, |ui, _| {
                    if activation_items(ui) {
                        library.menu_target = Some(Target::View(View::SmartFilter(id)));
                    }
                    Divider::horizontal().show(ui);
                    for (label, ask) in [
                        (&words.smart_edit, Ask::Edit(id)),
                        (&words.smart_duplicate, Ask::Duplicate(id)),
                        (&words.smart_delete_menu, Ask::Delete(id)),
                    ] {
                        let item = MenuItem::new(label.clone()).enabled(!read_only);
                        let item = if read_only { item.tooltip(words.smart_read_only.clone()) } else { item };
                        if item.show(ui).ran {
                            library.ask(Action::Smart(ask));
                        }
                    }
                });
            }
            Some(Row::Head(Head::SmartFilters)) => {
                Menu::context(words.smart_menu.clone(), &out.response).show(ui, |ui, _| {
                    MenuItem::command(LibraryCommand::NewSmartFilter).show(ui);
                });
            }
            _ => {}
        }
        marks_ui::sidebar_menu(ui, library, &words, out.menu.as_ref(), &out.response);
        Bar::new(words.sidebar_actions.clone(), BarKind::Tool).tab_stops().gap(Gap::Item).wrap().show(ui, |ui, _| {
            Button::command(LibraryCommand::AddFolder).show(ui);
            Button::command(LibraryCommand::NewSmartFilter).show(ui);
        });
    });
}

/// The Activate and Deactivate rows of a context menu; returns whether one ran, so the caller
/// sets the command's target.
pub(super) fn activation_items(ui: &mut Ui) -> bool {
    let mut ran = false;
    for command in [LibraryCommand::Activate, LibraryCommand::Deactivate] {
        ran |= MenuItem::command(command).show(ui).ran;
    }
    ran
}

/// The place a picked row shows; a section's title shows none.
fn place_of(row: &Row) -> Option<Place> {
    match row {
        Row::Head(_) => None,
        Row::View(view) => Some(Place::Library(view.clone())),
        Row::Source(source) => Some(Place::Source(*source)),
    }
}

/// The tag of the Remove Folder prompt: the folder it asks about.
struct RemoveFolder(MarkId);

/// Asks whether to remove library folder `id`.
pub(super) fn ask_remove(library: &Library, dialogs: &mut DialogHost, words: &LibraryWords, cancel: &Label, format: &Format, id: MarkId) {
    let Some(path) = library.marks().data().folders.iter().find(|f| f.id == id).map(|f| f.path.clone()) else { return };
    let question = words.remove_question.fill(&[("folder", &path.display().to_string())]);
    let mut prompt = StandardPrompt::custom(question).paragraph(words.remove_note.clone());
    let active = library.activation.state().wanted_in(&path).len() as u64;
    if active > 0 {
        prompt = prompt.paragraph(words.act_remove_deactivates.text(active, &format.integer(active)));
    }
    dialogs.open(prompt.button(PromptChoice::Proceed, words.remove.clone()).button(PromptChoice::Cancel, cancel.clone()).tag(RemoveFolder(id)));
}

/// Removes the folder the Remove Folder prompt asked about, once the user confirmed it.
pub(super) fn take_remove_answer(library: &mut Library, answer: &mut PromptAnswer) {
    if answer.choice == PromptChoice::Proceed {
        if let Some(RemoveFolder(id)) = answer.take_tag::<RemoveFolder>() {
            library.remove_folder(id);
        } else {
            marks_ui::confirmed(library, answer);
        }
    }
}
