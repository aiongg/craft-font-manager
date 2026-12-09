//! The toolbar over the families: the layout, compare mode, the sample colours and alignment, the
//! sample size and its reset. With two or more families selected, the selection bar sits under it.

use craft::behavior::IconId;
use craft::egui::Ui;
use craft::ui::bars::{Bar, BarKind, StatusMessage};
use craft::ui::buttons::{Button, IconButton, ToggleButton};
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Gap, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::layout_components::Row;
use craft::ui::menu::Menu;
use craft::ui::pickers::{Select, SelectLook};
use craft::ui::runtime::env::{Env, Label, UnitKind};
use craft::ui::text::NumberField;
use craft::ui::value_drag::Slider;
use craft_font_library::Category;
use craft_font_library::traits::script_codes;

use super::commands::LibraryCommand;
use super::marks_ui::{self, Request};
use super::view::{SIZES, faces_of};
use super::{Action, Library};
use crate::prefs::{Layout, LibraryView, SampleAlign};
use crate::words::LibraryWords;

/// Shows the toolbar over the families, and the selection bar under it.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let (scripts, categories) = filter_entries(library, words);
    let view = &mut library.view;
    Bar::new(words.toolbar.clone(), BarKind::Tool).tab_stops().gap(Gap::Item).show(ui, |ui, _| {
        let layouts = [
            Entry::new(Layout::List, words.layout_list.clone()).icon(IconId::new("list")),
            Entry::new(Layout::Tiles, words.layout_tiles.clone()).icon(IconId::new("grid")),
        ];
        Segmented::new(words.layout.clone(), Bind::bound(&mut view.layout), &layouts).show(ui);
        ToggleButton::command(LibraryCommand::Compare).icon(IconId::new("font_similar")).show(ui);
        sample_controls(ui, words, view, Some((&scripts, &categories)));
    });
    selection_bar(ui, library, words);
}

/// The entries of the script and category selects.
pub(super) type Filters<'a> = (&'a [Entry<String>], &'a [Entry<String>]);

/// The controls of the samples' colours, alignment, direction and size, which the comparison
/// shares, and the script and category filters for a library view when their entries are given in
/// `filters`. On a bar too short for them the size's slider leaves first, whole, then the filters;
/// the size's field and Reset stay, and the bar keeps one line.
pub(super) fn sample_controls(ui: &mut Ui, words: &LibraryWords, view: &mut LibraryView, filters: Option<Filters<'_>>) {
    // The closed select shows the alignment's icon alone; the list and the accessible value name it.
    let aligns = [
        Entry::new(SampleAlign::Start, words.align_start.clone()).icon(IconId::new("align_edge_left")).closed_label(Label::Empty),
        Entry::new(SampleAlign::Centre, words.align_centre.clone()).icon(IconId::new("align_edge_hcenter")).closed_label(Label::Empty),
        Entry::new(SampleAlign::End, words.align_end.clone()).icon(IconId::new("align_edge_right")).closed_label(Label::Empty),
    ];
    ToggleButton::new(words.swap_colours.clone(), Bind::bound(&mut view.inverted)).icon(IconId::new("swap_horizontal")).icon_only().show(ui);
    Select::new(words.align.clone(), Bind::bound(&mut view.align), &aligns).look(SelectLook::Fitted).show(ui);
    ToggleButton::new(words.rtl.clone(), Bind::bound(&mut view.rtl)).show(ui);
    if let Some((scripts, categories)) = filters {
        Row::new().fit_rank(1).show(ui, |ui, _| {
            Select::new(words.script_filter.clone(), Bind::bound(&mut view.script), scripts).look(SelectLook::Fitted).show(ui);
            Select::new(words.category_filter.clone(), Bind::bound(&mut view.category), categories).look(SelectLook::Fitted).show(ui);
        });
    }
    let mut size = f64::from(view.size);
    Row::new().fit_rank(0).show(ui, |ui, _| {
        Slider::new(Bind::bound(&mut size), SIZES).label(words.size.clone()).show(ui);
    });
    let mut value = Some(size);
    NumberField::new(words.size.clone(), Bind::bound(&mut value)).range(SIZES).unit_kind(UnitKind::Points).show(ui);
    if let Some(value) = value {
        size = value;
    }
    if size != f64::from(view.size) {
        view.size = size as f32;
    }
    IconButton::command(IconId::new("reset"), LibraryCommand::ResetPreview).show(ui);
}

/// The entries of the script and category selects: all scripts or categories, then each one by
/// name with the number of families choosing it would show, and the chosen one even when it
/// would show none. Scripts are main scripts unless the filter keeps every family that covers one.
fn filter_entries(library: &mut Library, words: &LibraryWords) -> (Vec<Entry<String>>, Vec<Entry<String>>) {
    if library.view.category().is_none() {
        library.view.category.clear();
    }
    let (script, category, covers) = (library.view.script.clone(), library.view.category(), library.view.script_covers);
    let counts = library.facet_counts();
    let option = |value: &str, name: &Label, count: u32| {
        Entry::new(value.to_owned(), words.script_option.fill(&[("name", name.as_str()), ("count", &count.to_string())]))
    };
    let mut scripts = vec![option("", &words.all_scripts, counts.any_script)];
    for (code, _) in script_codes() {
        let count = counts.script(code);
        if count == 0 && !code.eq_ignore_ascii_case(&script) {
            continue;
        }
        let name = if covers { words.script_name(code) } else { words.main_script_name(code) };
        scripts.push(option(code, &name, count));
    }
    let mut categories = vec![option("", &words.all_categories, counts.any_category)];
    for each in Category::ALL {
        let count = counts.category(each);
        if count == 0 && category != Some(each) {
            continue;
        }
        categories.push(option(each.id(), words.category_name(each), count));
    }
    (scripts, categories)
}

/// The bar of what the selection can do, shown while two or more families are selected.
fn selection_bar(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let count = library.selection.items.len();
    if count < 2 {
        return;
    }
    let env = Env::of(ui);
    let format = env.format();
    let n = count as u64;
    let shown = format.integer(n);
    let text = words.selected_families.text(n, &shown).to_string();
    let families = library.families();
    let faces = faces_of(families.snapshot(), &library.selection.items);
    let off = library.marks.read_only().is_some();
    let (collections, tags) = marks_ui::mark_names(library);
    let mut asks: Vec<Request> = Vec::new();
    let mut clear = false;
    Bar::new(words.selection_bar.clone(), BarKind::Tool).tab_stops().gap(Gap::Item).show(ui, |ui, _| {
        StatusMessage::new(text.clone()).show(ui);
        Button::command(LibraryCommand::Activate).show(ui);
        Button::command(LibraryCommand::Deactivate).show(ui);
        let menus =
            [(&words.add_to_collection, &collections, true, &words.new_collection_dots), (&words.add_to_tag, &tags, false, &words.new_tag_dots)];
        for (label, marks, collection, new) in menus {
            let opener = Button::new(label.clone()).trailing_icon(IconId::new("chevron_down")).enabled(!off).show(ui);
            Menu::new(label.clone()).opened_by(&opener.response, Trigger::Click).show(ui, |ui, _| {
                marks_ui::add_rows(ui, marks, collection, new, &faces, &mut asks);
            });
        }
        clear = Button::new(words.clear_selection.clone()).show(ui).clicked();
    });
    for ask in asks {
        library.ask(Action::Marks(ask));
    }
    if clear {
        library.selection = Default::default();
    }
}
