//! The toolbar over the families: the layout, the sample colours and alignment, the sample size
//! and its reset. With two or more families selected, the selection bar sits under it.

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

use super::commands::LibraryCommand;
use super::marks_ui::{self, Request};
use super::view::{SIZES, faces_of};
use super::{Action, Library};
use crate::prefs::{Layout, LibraryView, SampleAlign};
use crate::words::LibraryWords;

/// Shows the toolbar over the families, and the selection bar under it.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let view = &mut library.view;
    Bar::new(words.toolbar.clone(), BarKind::Tool).tab_stops().gap(Gap::Item).show(ui, |ui, _| {
        let mut size = f64::from(view.size);
        controls(ui, words, view, &mut size);
        if size != f64::from(view.size) {
            view.size = size as f32;
        }
    });
    selection_bar(ui, library, words);
}

/// The bar's controls. On a bar too short for them the size's slider leaves first, whole; its
/// field and Reset stay, and the bar keeps one line.
fn controls(ui: &mut Ui, words: &LibraryWords, view: &mut LibraryView, size: &mut f64) {
    let layouts = [
        Entry::new(Layout::List, words.layout_list.clone()).icon(IconId::new("list")),
        Entry::new(Layout::Tiles, words.layout_tiles.clone()).icon(IconId::new("grid")),
    ];
    // The closed select shows the alignment's icon alone; the list and the accessible value name it.
    let aligns = [
        Entry::new(SampleAlign::Start, words.align_start.clone()).icon(IconId::new("align_edge_left")).closed_label(Label::Empty),
        Entry::new(SampleAlign::Centre, words.align_centre.clone()).icon(IconId::new("align_edge_hcenter")).closed_label(Label::Empty),
        Entry::new(SampleAlign::End, words.align_end.clone()).icon(IconId::new("align_edge_right")).closed_label(Label::Empty),
    ];
    Segmented::new(words.layout.clone(), Bind::bound(&mut view.layout), &layouts).show(ui);
    ToggleButton::new(words.swap_colours.clone(), Bind::bound(&mut view.inverted)).icon(IconId::new("swap_horizontal")).icon_only().show(ui);
    Select::new(words.align.clone(), Bind::bound(&mut view.align), &aligns).look(SelectLook::Fitted).show(ui);
    Row::new().fit_rank(0).show(ui, |ui, _| {
        Slider::new(Bind::bound(size), SIZES).label(words.size.clone()).show(ui);
    });
    let mut value = Some(*size);
    NumberField::new(words.size.clone(), Bind::bound(&mut value)).range(SIZES).unit_kind(UnitKind::Points).show(ui);
    if let Some(value) = value {
        *size = value;
    }
    IconButton::command(IconId::new("reset"), LibraryCommand::ResetPreview).show(ui);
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
