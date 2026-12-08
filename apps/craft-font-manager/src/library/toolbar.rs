//! The toolbar over the families: the layout, the sample colours and alignment, the sample size
//! and its reset. With two or more families selected, the selection bar sits under it.

use craft::behavior::IconId;
use craft::egui::Ui;
use craft::ui::bars::{Bar, BarKind, StatusMessage};
use craft::ui::buttons::{Button, IconButton, ToggleButton};
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Gap, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::form::{SliderField, SliderFieldLayout};
use craft::ui::layout::fits_one_line;
use craft::ui::menu::Menu;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::{Env, UnitKind};

use super::commands::LibraryCommand;
use super::marks_ui::{self, Request};
use super::view::{SIZES, faces_of};
use super::{Action, Library};
use crate::prefs::{Layout, LibraryView, SampleAlign};
use crate::words::LibraryWords;

/// Shows the toolbar over the families, and the selection bar under it.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let view = &mut library.view;
    Bar::new(words.toolbar.clone(), BarKind::Tool).tab_stops().gap(Gap::Item).show(ui, |ui, cx| {
        // The slider gives way first: the bar keeps one line, without the slider when it doesn't fit.
        let fits = fits_one_line(ui, cx.id.with("toolbar_fit"), |ui| {
            let mut probe = view.clone();
            let mut size = f64::from(probe.size);
            controls(ui, words, &mut probe, Some(&mut size));
        });
        let mut size = f64::from(view.size);
        controls(ui, words, view, fits.then_some(&mut size));
        if fits && size != f64::from(view.size) {
            view.size = size as f32;
        }
    });
    selection_bar(ui, library, words);
}

fn controls(ui: &mut Ui, words: &LibraryWords, view: &mut LibraryView, size: Option<&mut f64>) {
    let layouts = [
        Entry::new(Layout::List, words.layout_list.clone()).icon(IconId::new("list")),
        Entry::new(Layout::Tiles, words.layout_tiles.clone()).icon(IconId::new("grid")),
    ];
    let aligns = [
        Entry::new(SampleAlign::Start, words.align_start.clone()).icon(IconId::new("align_edge_left")),
        Entry::new(SampleAlign::Centre, words.align_centre.clone()).icon(IconId::new("align_edge_hcenter")),
        Entry::new(SampleAlign::End, words.align_end.clone()).icon(IconId::new("align_edge_right")),
    ];
    Segmented::new(words.layout.clone(), Bind::bound(&mut view.layout), &layouts).show(ui);
    ToggleButton::new(words.swap_colours.clone(), Bind::bound(&mut view.inverted)).icon(IconId::new("swap_horizontal")).icon_only().show(ui);
    Select::new(words.align.clone(), Bind::bound(&mut view.align), &aligns).show(ui);
    if let Some(size) = size {
        SliderField::new(words.size.clone(), Bind::bound(size), SIZES).unit_kind(UnitKind::Points).layout(SliderFieldLayout::Inline).show(ui);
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
