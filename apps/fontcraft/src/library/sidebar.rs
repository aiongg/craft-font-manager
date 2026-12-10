//! The sidebar: one tree of the library's views, the user's collections, smart filters and tags,
//! the library folders with the folders below them, and the online collections of the catalogue
//! the Fonts panel shows.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use craft::behavior::{CancelReason, DisplayOrder, EditEvent, IconId, ItemSource, Selection, SelectionChange};
use craft::egui::Ui;
use craft::i18n::Format;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::Button;
use craft::ui::contract::{
    Bind, CollectionEvent, DropKind, DropPlace, Gap, OsFiles, Props as _, Show as _, ShowCollection as _, ShowContainer as _, Sizing, TooltipSpec,
    Trigger, request_rename,
};
use craft::ui::dialog::{DialogHost, PromptAnswer, PromptChoice, StandardPrompt};
use craft::ui::display::Divider;
use craft::ui::layout_components::Stack;
use craft::ui::list::{List, ListRow, OpenSet, RowEvent, RowInk, TrailingFace, TrailingPart};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::IconSpec;
use craft::ui::runtime::commands::FireSource;
use craft::ui::runtime::env::{Env, Label};
use craft::ui::style::TypeRole;
use craft_font_library::{Counts, MarkId, View};

use super::activation::Target;
use super::commands::LibraryCommand;
use super::smart_ui::Ask;
use super::{Action, Library, Place, marks_ui};
use crate::words::LibraryWords;

/// The Activate part at the end of a group row.
const ACTIVATE: TrailingPart = TrailingPart::new(0);

/// A section of the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Head {
    Collections,
    SmartFilters,
    Tags,
    Folders,
    Online,
}

/// A row of the sidebar, by what it stands for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    /// A section's title.
    Head(Head),
    /// The hint that stands in an empty section; it stands for no place.
    Hint(Head),
    /// A view of the library.
    View(View),
    /// The Fonts panel's catalogue, by the collection the row stands for; `None` for the one row
    /// that stands for the whole catalogue when the index names no collections.
    Catalogue(Option<String>),
    /// The comparison.
    Compare,
}

/// What the sidebar keeps between frames.
pub struct SidebarState {
    /// The open groups; sections start open, folders closed.
    open: OpenSet<Row>,
}

impl SidebarState {
    pub fn new() -> Self {
        let mut open = OpenSet::new();
        for head in [Head::Collections, Head::SmartFilters, Head::Tags, Head::Folders, Head::Online] {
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
    /// The number `count` is out of: a collection's families.
    total: Option<u32>,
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
        self.0.get(at).map_or(Row::Head(Head::Online), |e| e.key.clone())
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

    /// A hint can't take the lead, so keyboard navigation passes it by.
    fn enabled(&self, at: usize) -> bool {
        self.0.get(at).is_none_or(|e| !matches!(e.key, Row::Hint(_)))
    }

    /// Type-ahead skips hints.
    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0.get(at).filter(|e| !matches!(e.key, Row::Hint(_))).map(|e| Cow::Borrowed(e.label.as_str()))
    }
}

impl ItemSource<Row> for Shown<'_> {}

/// The row of `place`.
fn row_of(place: &Place) -> Row {
    match place {
        Place::Library(view) => Row::View(view.clone()),
        Place::Catalogue { source } => Row::Catalogue(source.clone()),
        Place::Compare => Row::Compare,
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
        rows.push(Entry { key: Row::Head(head), label: label.clone(), depth: 0, group: children, count: None, total: None, unavailable: false });
    };
    let view = |view: View, label: Label, depth: usize| Entry {
        count: counts.of(&view),
        key: Row::View(view),
        label,
        depth,
        group: false,
        total: None,
        unavailable: false,
    };

    for (view_, label) in [(View::All, &words.all_fonts), (View::Recent, &words.recent), (View::Favourites, &words.favourites)] {
        rows.push(view(view_, label.clone(), 0));
    }
    // The comparison's place shows while it has members.
    let compared = library.compare.members().len();
    if compared > 0 {
        let count = Some(compared as u32);
        rows.push(Entry { key: Row::Compare, label: words.comparison.clone(), depth: 0, group: false, count, total: None, unavailable: false });
    }
    // Needs Attention is a to-do list, so it shows only while a family has a problem.
    if counts.attention > 0 {
        rows.push(view(View::NeedsAttention, words.attention_view.clone(), 0));
    }

    // An empty section stays open and shows one hint row in place of its items.
    let hint = |rows: &mut Vec<Entry>, section: Head, label: &Label| {
        rows.push(Entry { key: Row::Hint(section), label: label.clone(), depth: 1, group: false, count: None, total: None, unavailable: false });
    };

    let data = library.marks().data();
    head(&mut rows, Head::Collections, &words.collections, true);
    for c in &data.collections {
        rows.push(view(View::Collection(c.id), Label::from(c.name.clone()), 1));
    }
    if data.collections.is_empty() {
        hint(&mut rows, Head::Collections, &words.hint_collections);
    }
    head(&mut rows, Head::SmartFilters, &words.smart_filters, true);
    for f in &data.smart_filters {
        rows.push(view(View::SmartFilter(f.id), Label::from(f.name.clone()), 1));
    }
    if data.smart_filters.is_empty() {
        hint(&mut rows, Head::SmartFilters, &words.hint_smart_filters);
    }
    head(&mut rows, Head::Tags, &words.tags, true);
    for t in &data.tags {
        rows.push(view(View::Tag(t.id), Label::from(t.name.clone()), 1));
    }
    if data.tags.is_empty() {
        hint(&mut rows, Head::Tags, &words.hint_tags);
    }

    let tree = library.folder_tree();
    head(&mut rows, Head::Folders, &words.folders, true);
    let unavailable = &library.status().unavailable;
    // A library folder shows by its label, a folder in it by its own name.
    let roots: Vec<PathBuf> = tree.iter().filter(|node| node.depth == 0).map(|node| node.path.clone()).collect();
    let mut labels = library.sources.folder_labels(&roots, words).into_iter();
    for node in tree {
        let label = if node.depth == 0 { labels.next() } else { None };
        let label = label.unwrap_or_else(|| folder_name(&node.path));
        let mut entry = view(View::Folder(node.path.clone()), Label::from(label), node.depth + 1);
        entry.group = node.has_children;
        if node.depth > 0 {
            entry.count = Some(node.families);
        }
        entry.unavailable = node.depth == 0 && unavailable.contains(&node.path);
        rows.push(entry);
    }
    if tree.is_empty() {
        hint(&mut rows, Head::Folders, &words.hint_folders);
    }

    head(&mut rows, Head::Online, &words.online, true);
    let sources = &library.sources;
    // A collection counts the families downloaded from it. The Fonts panel's source counts take
    // any installed family of the same name, a system copy too, so they are not used here.
    for (at, collection) in sources.collections().iter().enumerate() {
        let key = Row::Catalogue(Some(collection.id.clone()));
        let (count, total) = (Some(sources.installed_from(at)), Some(u32::try_from(collection.families).unwrap_or(u32::MAX)));
        rows.push(Entry { key, label: Label::from(collection.name.clone()), depth: 1, group: false, count, total, unavailable: false });
    }
    if sources.collections().is_empty() {
        let key = Row::Catalogue(None);
        rows.push(Entry { key, label: words.catalogue.clone(), depth: 1, group: false, count: None, total: None, unavailable: false });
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

/// Fills the sidebar: the tree, then the Add menu under it.
pub fn show(ui: &mut Ui, library: &mut Library) {
    let words = Env::of(ui).words::<LibraryWords>().clone();
    library.refresh_sources(&words);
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
        // A library folder's name is the app's setting, so it can be renamed while the user data
        // is read only.
        let roots: Vec<&Path> = library.folder_tree().iter().filter(|node| node.depth == 0).map(|node| node.path.as_path()).collect();
        let standard = library.standard_folder();
        let out = List::new(words.places.clone())
            .id(marks_ui::sidebar_list())
            .tree(true)
            .rename(true)
            .can_rename(|key: &Row| match key {
                Row::View(View::Collection(_) | View::Tag(_)) => writable,
                Row::View(View::Folder(path)) => roots.contains(&path.as_path()),
                _ => false,
            })
            .takes_drop(marks_ui::drop_kind(writable))
            // Files from the file manager dropped on a collection or tag are imported into it.
            .takes_drop(DropKind::new::<OsFiles>(DropPlace::Onto, move |_, at| {
                writable && at.key().is_some_and(|row| marks_ui::mark_of(row).is_some())
            }))
            .selection(Bind::bound(&mut selection))
            .show_items(ui, &shown_rows, &mut |key, item| {
                let Some(entry) = shown_rows.0.get(item.at) else { return ListRow::new(Label::Empty) };
                // One muted line, cut where the sidebar is narrow: a row's label doesn't wrap, and
                // wrapped lines under an empty label leave a blank line above the hint.
                if matches!(key, Row::Hint(_)) {
                    return ListRow::new(entry.label.clone()).depth(entry.depth).ink(RowInk::Muted);
                }
                let mut row = ListRow::new(entry.label.clone()).depth(entry.depth);
                if entry.group {
                    row = row.group(library.sidebar.open.is_open(key));
                }
                if matches!(key, Row::Head(_)) {
                    row = row.role(TypeRole::SectionCaption);
                }
                if let Row::View(View::Collection(_) | View::Tag(_) | View::Folder(_) | View::SmartFilter(_)) = key {
                    // First, so it takes the end column and the count stands before it.
                    row = row.trailing_part_revealed(
                        ACTIVATE,
                        TrailingFace::Strong(words.style_activate.clone()),
                        words.activate_family.fill(&[("family", entry.label.as_str())]),
                    );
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
                } else if let (Some(count), Some(total)) = (entry.count, entry.total) {
                    let numbers = [("installed", format.integer(count)), ("total", format.integer(total))];
                    let numbers: Vec<(&str, &str)> = numbers.iter().map(|(name, n)| (*name, n.as_str())).collect();
                    row = row.trailing_named(words.collection_count.fill(&numbers), words.collection_count_name.fill(&numbers));
                } else if let Some(count) = entry.count {
                    row = row.trailing(format.integer(count as u64));
                }
                if let Row::View(View::Folder(path)) = key
                    && standard.as_ref() == Some(path)
                {
                    row = row.trailing_icon(IconSpec::from(IconId::new("star_filled")), words.standard_folder_mark.clone());
                }
                row
            });
        for event in &out.events {
            match event {
                CollectionEvent::Item(Row::View(view), RowEvent::Trailing { part, .. }) if *part == ACTIVATE => {
                    library.menu_target = Some(Target::View(view.clone()));
                    library.run(ui.ctx(), LibraryCommand::ToggleActive, FireSource::Menu);
                }
                CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } => {
                    if let Some(place) = keys.last().and_then(place_of) {
                        library.place = place;
                    }
                }
                CollectionEvent::Rename(EditEvent::Cancel { reason, .. }) => {
                    marks_ui::rename_cancelled(library, *reason == CancelReason::Escape);
                }
                CollectionEvent::Rename(EditEvent::Commit { after, .. }) => {
                    marks_ui::named(library);
                    if let Row::View(View::Folder(path)) = &after.key {
                        library.rename_folder(path, &after.name);
                    } else if let Some(mark) = marks_ui::mark_of(&after.key) {
                        library.ask(Action::Marks(marks_ui::Request::Rename(mark, after.name.clone())));
                    }
                }
                CollectionEvent::Dropped { at, payload, .. } => {
                    if let Some(files) = payload.get::<OsFiles>() {
                        let paths = files.files.iter().filter_map(|file| file.path.clone()).collect();
                        let mark = at.key().and_then(marks_ui::mark_of);
                        library.ask(Action::Import { paths, mark });
                    } else if let Some(action) = marks_ui::dropped(at, payload) {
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
                let standard = library.standard_folder().as_ref() == Some(path);
                Menu::context(words.folder_menu.clone(), &out.response).show(ui, |ui, _| {
                    activation_items(ui, library, &words, target.clone());
                    Divider::horizontal().show(ui);
                    let label = if standard { &words.stop_using_as_standard } else { &words.use_as_standard };
                    if MenuItem::new(label.clone()).show(ui).ran {
                        library.set_standard_folder((!standard).then(|| path.clone()));
                    }
                    if let Some(id) = root {
                        if MenuItem::new(words.rename.clone()).show(ui).ran {
                            request_rename(ui.ctx(), marks_ui::sidebar_list(), &Row::View(View::Folder(path.clone())));
                        }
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
                    activation_items(ui, library, &words, Target::View(View::SmartFilter(id)));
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
            Some(Row::Compare) => {
                Menu::context(words.comparison.clone(), &out.response).show(ui, |ui, _| {
                    MenuItem::command(LibraryCommand::ClearComparison).show(ui);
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
            let opener = Button::new(words.add.clone()).show(ui);
            Menu::new(words.add.clone()).opened_by(&opener.response, Trigger::Click).show(ui, |ui, _| {
                for command in [LibraryCommand::AddFolder, LibraryCommand::NewCollection, LibraryCommand::NewTag, LibraryCommand::NewSmartFilter] {
                    MenuItem::command(command).show(ui);
                }
            });
        });
    });
}

/// The Activate and Deactivate rows of a context menu over `target`, which run their command on
/// it. They act on the menu's own target rather than the selection the commands' keys act on, so
/// what `target` holds enables them: they are off while activation is refused, and for a target
/// of installed fonts alone.
pub(super) fn activation_items(ui: &mut Ui, library: &mut Library, words: &LibraryWords, target: Target) {
    activation_items_offering(ui, library, words, target, (true, true));
}

/// [`activation_items`] with the Activate row only when `offer.0` and the Deactivate row only
/// when `offer.1`.
pub(super) fn activation_items_offering(ui: &mut Ui, library: &mut Library, words: &LibraryWords, target: Target, offer: (bool, bool)) {
    let why = library.activation.refused(words).or_else(|| library.installed_only(&target).then(|| words.installed_always.clone()));
    let rows = [
        (offer.0, LibraryCommand::Activate, &words.style_activate, "success"),
        (offer.1, LibraryCommand::Deactivate, &words.style_deactivate, "circle"),
    ];
    for (shown, command, label, icon) in rows {
        if !shown {
            continue;
        }
        let item = MenuItem::new(label.clone()).icon(IconSpec::from(IconId::new(icon)));
        let item = match &why {
            Some(why) => item.enabled(false).tooltip(TooltipSpec::new(why.clone()).disabled_text(why.clone())),
            None => item,
        };
        if item.show(ui).ran {
            library.menu_target = Some(target.clone());
            library.run(ui.ctx(), command, FireSource::Menu);
        }
    }
}

/// The place a picked row shows; a section's title shows none.
fn place_of(row: &Row) -> Option<Place> {
    match row {
        Row::Head(_) | Row::Hint(_) => None,
        Row::View(view) => Some(Place::Library(view.clone())),
        Row::Catalogue(source) => Some(Place::Catalogue { source: source.clone() }),
        Row::Compare => Some(Place::Compare),
    }
}

/// The tag of the Remove Folder prompt: the folder it asks about.
struct RemoveFolder(MarkId);

/// Asks whether to remove library folder `id`.
pub(super) fn ask_remove(library: &Library, dialogs: &mut DialogHost, words: &LibraryWords, cancel: &Label, format: &Format, id: MarkId) {
    let Some(path) = library.marks().data().folders.iter().find(|f| f.id == id).map(|f| f.path.clone()) else { return };
    // The folder's own name: the full path is long and the sidebar row shows the same name.
    let name = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
    let question = words.remove_question.fill(&[("folder", &name)]);
    let mut prompt = StandardPrompt::custom(question).title(words.remove_folder_title.clone()).paragraph(words.remove_note.clone());
    let active = library.activation.state().wanted_in(&path).len() as u64;
    if active > 0 {
        prompt = prompt.paragraph(words.act_remove_deactivates.text(active, &format.integer(active)));
    }
    // Cancel is the default button, so Remove is not the highlighted one.
    dialogs.open(
        prompt
            .button(PromptChoice::Proceed, words.remove.clone())
            .button(PromptChoice::Cancel, cancel.clone())
            .default_choice(PromptChoice::Cancel)
            .tag(RemoveFolder(id)),
    );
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use craft_font_activation::Fake;

    use super::super::flow_tests::{open_library, temp_folder};
    use super::super::sources::Collection;
    use super::*;

    #[test]
    fn an_empty_section_shows_one_hint_row_that_stands_for_no_place() {
        let (fonts, ledger) = (temp_folder("sidebar-hint"), temp_folder("sidebar-hint-ledger"));
        let (_fx, shared) = open_library(&fonts, &ledger, &Arc::new(Fake::default()));
        let mut held = shared.borrow_mut();
        let library = held.as_mut().expect("the library is open");
        let words = LibraryWords::default();
        let rows = entries(library, &Counts::default(), &words);
        let mut open = OpenSet::new();
        open.set(&Row::Head(Head::Collections), true);
        let shown = shown(&rows, &open);
        let hints: Vec<&Row> = shown.iter().map(|e| &e.key).filter(|k| matches!(k, Row::Hint(Head::Collections))).collect();
        assert_eq!(hints.len(), 1);
        assert_eq!(place_of(hints[0]), None);
        assert!(shown.iter().any(|e| e.key == Row::View(View::All) && e.depth == 0));
    }

    #[test]
    fn online_lists_each_collection_of_the_index_with_its_total_after_the_folders() {
        let (fonts, ledger) = (temp_folder("sidebar-online"), temp_folder("sidebar-online-ledger"));
        let (_fx, shared) = open_library(&fonts, &ledger, &Arc::new(Fake::default()));
        let mut held = shared.borrow_mut();
        let library = held.as_mut().expect("the library is open");
        let collection = |id: &str, name: &str, families| Collection { id: id.to_owned(), name: name.to_owned(), families };
        library.set_collections(Arc::from(vec![collection("google/fonts", "Google Fonts", 1500), collection("notofonts", "Noto", 200)]));
        let words = LibraryWords::default();
        library.refresh_sources(&words);
        let rows = entries(library, &Counts::default(), &words);
        let at = rows.iter().position(|e| e.key == Row::Head(Head::Online)).expect("the online section");
        let folders = rows.iter().position(|e| e.key == Row::Head(Head::Folders)).expect("the folders section");
        assert!(folders < at, "Online comes after Folders");
        let online: Vec<&Row> = rows[at + 1..].iter().map(|e| &e.key).collect();
        assert_eq!(online, [&Row::Catalogue(Some("google/fonts".to_owned())), &Row::Catalogue(Some("notofonts".to_owned()))]);
        let google = &rows[at + 1];
        assert!(google.total > google.count, "a collection counts its installed families out of its total");
        assert_eq!(place_of(&google.key), Some(Place::Catalogue { source: Some("google/fonts".to_owned()) }));
    }

    #[test]
    fn needs_attention_shows_only_when_a_family_has_a_problem_and_active_views_are_gone() {
        let (fonts, ledger) = (temp_folder("sidebar-attention"), temp_folder("sidebar-attention-ledger"));
        let (_fx, shared) = open_library(&fonts, &ledger, &Arc::new(Fake::default()));
        let mut held = shared.borrow_mut();
        let library = held.as_mut().expect("the library is open");
        let words = LibraryWords::default();
        let has = |rows: &[Entry], view: View| rows.iter().any(|e| e.key == Row::View(view.clone()));
        let rows = entries(library, &Counts::default(), &words);
        assert!(!has(&rows, View::NeedsAttention));
        let rows = entries(library, &Counts { attention: 2, ..Counts::default() }, &words);
        assert!(has(&rows, View::NeedsAttention));
        assert!(!has(&rows, View::Active) && !has(&rows, View::Inactive));
    }
}
