//! The toolbar over the families: the sample size and the layout.

use craft::behavior::IconId;
use craft::egui::Ui;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Gap, Show as _, ShowContainer as _};
use craft::ui::form::{SliderField, SliderFieldLayout};
use craft::ui::runtime::env::UnitKind;

use super::Library;
use super::view::SIZES;
use crate::prefs::Layout;
use crate::words::LibraryWords;

/// Shows the toolbar over the families.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let layouts = [
        Entry::new(Layout::List, words.layout_list.clone()).icon(IconId::new("list")),
        Entry::new(Layout::Tiles, words.layout_tiles.clone()).icon(IconId::new("grid")),
    ];
    let view = &mut library.view;
    Bar::new(words.toolbar.clone(), BarKind::Tool).tab_stops().gap(Gap::Item).show(ui, |ui, _| {
        let mut size = f64::from(view.size);
        SliderField::new(words.size.clone(), Bind::bound(&mut size), SIZES).unit_kind(UnitKind::Points).layout(SliderFieldLayout::Inline).show(ui);
        if size != f64::from(view.size) {
            view.size = size as f32;
        }
        Segmented::new(words.layout.clone(), Bind::bound(&mut view.layout), &layouts).show(ui);
    });
}
