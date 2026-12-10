//! The bars of the library: the view bar over the families (the filter column's switch, the
//! layout and compare mode), with a chip for each filter set and Clear All under it while a
//! filter is set, and the selection bar under those while two or more families are selected; the
//! sample bar across the bottom of the window (the sample text, its presets, the sample size, and
//! the samples' alignment and colours); and the status bar under it. The bars over the families
//! and the sample bar are compact, their controls at the small size, so the families get the room.

use craft::behavior::{Flow, IconId};
use craft::egui::Ui;
use craft::i18n::{Direction, Format};
use craft::theme::Variant;
use craft::theme::variant::{Emphasis, Tone};
use craft::ui::bars::{Bar, BarKind, StatusMessage, StatusProgress};
use craft::ui::buttons::{Button, IconButton, Link, ToggleButton};
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Gap, Props as _, Show as _, ShowContainer as _, Sizing, Trigger, clicked};
use craft::ui::display::{Badge, Divider};
use craft::ui::layout_components::Row;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::pickers::{Select, SelectLook};
use craft::ui::runtime::env::{Env, Label, UnitKind};
use craft::ui::runtime::focus::{self, FocusRequest, FocusTarget};
use craft::ui::text::{ChipWords, NumberField, TextField};
use craft::ui::value_drag::Slider;
use craft_font_library::Grouping;

use super::commands::LibraryCommand;
use super::marks_ui::{self, Request};
use super::samples::RightToLeft;
use super::view::{SIZES, faces_of, families_id};
use super::{Action, Library, Place, samples};
use crate::prefs::{Layout, LibraryView, SampleAlign};
use crate::words::LibraryWords;

/// Shows the view bar over the families, the filter chips and the selection bar under it.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let view = &mut library.view;
    Bar::new(words.toolbar.clone(), BarKind::Tool).compact().tab_stops().gap(Gap::Item).show(ui, |ui, _| {
        ToggleButton::command(LibraryCommand::ToggleFilters).icon(IconId::new("funnel")).icon_only().show(ui);
        let layouts = [
            Entry::new(Layout::List, words.layout_list.clone()).icon(IconId::new("list")),
            Entry::new(Layout::Tiles, words.layout_tiles.clone()).icon(IconId::new("grid")),
        ];
        Segmented::new(words.layout.clone(), Bind::bound(&mut view.layout), &layouts).show(ui);
        ToggleButton::command(LibraryCommand::Compare).icon(IconId::new("font_similar")).show(ui);
    });
    filter_chips(ui, library, words);
    selection_bar(ui, library, words);
}

/// The chips of the filters set, one per choice, each a soft accent badge whose end holds the
/// button that takes its choice out, then Clear All; nothing while no filter is set. Focus moves
/// from a chip's button that goes to the next one, or to Clear All after the last, and to the
/// families when the row goes.
fn filter_chips(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    if !library.view.filtered() {
        return;
    }
    let chosen = super::filters::chosen(library, words);
    let chip_words = Env::of(ui).words::<ChipWords>().clone();
    let rtl = Env::of(ui).direction == Direction::Rtl;
    let mut removed = None;
    let mut clear = false;
    Bar::new(words.filter_chips.clone(), BarKind::Tool).compact().tab_stops().gap(Gap::Item).show(ui, |ui, _| {
        for (at, (choice, name)) in chosen.iter().enumerate() {
            let pill = Badge::new(name.clone()).variant(Variant::look(Emphasis::Soft, Tone::Accent)).end_mark().show(ui).rect;
            // The badge keeps a square as high as itself at its end for the remove button.
            let (mark, _) = Flow::new(pill, rtl).take_end(pill.height());
            let remove = IconButton::new(IconId::new("close"))
                .label(chip_words.remove.fill(&[("name", name.as_str())]))
                .id_salt(("filter-chip", format!("{choice:?}")));
            let remove = if removed.is_some_and(|gone| gone + 1 == at) { remove.request_focus(FocusRequest::Take) } else { remove };
            if remove.show_at(ui, mark).clicked() {
                removed = Some(at);
            }
        }
        let all = Link::new(words.clear_all.clone());
        let all = if removed.is_some_and(|gone| gone + 1 == chosen.len()) { all.request_focus(FocusRequest::Take) } else { all };
        clear = clicked(&all.show(ui));
    });
    if let Some(at) = removed {
        chosen[at].0.remove(&mut library.view.filters);
    }
    if clear {
        library.clear_filters();
    }
    if !library.view.filtered() {
        focus::request(ui.ctx(), FocusTarget::Id(families_id()));
    }
}

/// The sample bar across the bottom of the window: the sample text every family shows, the
/// Samples menu of preset texts, the sample size and its reset, then the samples' alignment and
/// colours. On a bar too short for them the size's slider leaves first, whole; the rest keeps one
/// line.
pub fn sample_bar(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let mut picked = None;
    let view = &mut library.view;
    Bar::new(words.sample_bar.clone(), BarKind::Tool).compact().tab_stops().gap(Gap::Item).show(ui, |ui, _| {
        TextField::new(words.sample.clone(), Bind::bound(&mut view.sample))
            .placeholder(words.type_to_preview.clone())
            .sizing(Sizing::FillWidth)
            .show(ui);
        picked = samples_menu(ui, words);
        size_controls(ui, words, view);
        sample_controls(ui, words, view);
    });
    if let Some(text) = picked {
        library.view.sample = text;
    }
}

/// The status bar along the bottom of the window: how many families show, hide and are selected,
/// or how far the library has read its folders. Only the library's own places have counts.
pub fn status_bar(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let progress = library.status().progress;
    let env = Env::of(ui);
    let format = env.format();
    let exporting = super::export::progress(library, words, format);
    let busy = progress.is_some() || exporting.is_some();
    let (text, fraction) = match (exporting, progress) {
        (Some(export), _) => export,
        (None, Some(p)) => {
            let (done, total) = (format.integer(p.done as u64), format.integer(p.total as u64));
            let text = words.reading.fill(&[("done", &done), ("total", &total)]).to_string();
            (text, (p.total > 0).then(|| p.done as f32 / p.total as f32))
        }
        (None, None) => (counts(library, words, format), None),
    };
    Bar::new(words.status_bar.clone(), BarKind::Status).show(ui, |ui, _| {
        if busy {
            StatusProgress::new(text.clone(), fraction).show(ui);
        } else {
            StatusMessage::new(text.clone()).show(ui);
        }
    });
}

/// How many families show of the place's, how many the view hides and how many are selected:
/// "8 of 412 families · 2 selected".
fn counts(library: &mut Library, words: &LibraryWords, format: &Format) -> String {
    let (shown, selected) = (library.shown.0 as u64, library.shown.1 as u64);
    let total = match &library.place {
        Place::Library(view) => library.query.counts(&library.snapshot, &library.marks).of(view).map(u64::from),
        Place::Catalogue { .. } | Place::Compare => None,
    };
    let styles = library.snapshot.grouping == Grouping::Styles && !matches!(library.place, Place::Catalogue { .. });
    let entries = if styles { &words.shown_styles } else { &words.shown_families };
    let mut text = match total {
        Some(total) if total > shown => {
            let families = entries.text(total, &format.integer(total));
            words.shown_of.fill(&[("shown", &format.integer(shown)), ("families", &families)]).to_string()
        }
        _ => entries.text(shown, &format.integer(shown)).to_string(),
    };
    let hidden = library.hidden as u64;
    if hidden > 0 {
        text.push_str(words.detail_join.as_str());
        text.push_str(&words.hidden_families.text(hidden, &format.integer(hidden)));
    }
    if selected > 0 {
        text.push_str(words.detail_join.as_str());
        text.push_str(&words.selected_families.text(selected, &format.integer(selected)));
    }
    text
}

/// The Samples button and its menu of preset texts; returns the text picked this pass, empty for
/// each family's own sample.
fn samples_menu(ui: &mut Ui, words: &LibraryWords) -> Option<String> {
    let mut picked = None;
    let opener = Button::new(words.samples.clone()).trailing_icon(IconId::new("chevron_down")).show(ui);
    Menu::new(words.samples.clone()).opened_by(&opener.response, Trigger::Click).show(ui, |ui, _| {
        // A sentence is its own name: it is the sample, not words of the interface.
        for text in samples::SENTENCES {
            if MenuItem::new(Label::from(text)).show(ui).ran {
                picked = Some(text.to_owned());
            }
        }
        Divider::horizontal().show(ui);
        let sets =
            [(samples::UPPER_CASE, &words.upper_case), (samples::LOWER_CASE, &words.lower_case), (samples::NUMERALS, &words.numerals_punctuation)];
        for (text, label) in sets {
            if MenuItem::new(label.clone()).show(ui).ran {
                picked = Some(text.to_owned());
            }
        }
        Divider::horizontal().show(ui);
        Menu::submenu_row(ui, words.right_to_left.clone(), |ui, _| {
            for preset in RightToLeft::ALL {
                if MenuItem::new(words.right_to_left_name(preset)).show(ui).ran {
                    picked = Some(preset.text().to_owned());
                }
            }
        });
        Menu::submenu_row(ui, words.by_script.clone(), |ui, _| {
            for code in samples::SCRIPTS {
                if MenuItem::new(words.script_name(code)).show(ui).ran {
                    picked = samples::for_script(code).map(str::to_owned);
                }
            }
        });
        Divider::horizontal().show(ui);
        if MenuItem::new(words.sample_own.clone()).show(ui).ran {
            picked = Some(String::new());
        }
    });
    picked
}

/// The sample size as a slider and a number field, and Reset Preview.
fn size_controls(ui: &mut Ui, words: &LibraryWords, view: &mut LibraryView) {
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

/// The samples' alignment and colours.
fn sample_controls(ui: &mut Ui, words: &LibraryWords, view: &mut LibraryView) {
    align_select(ui, words, &mut view.align);
    ToggleButton::new(words.swap_colours.clone(), Bind::bound(&mut view.inverted)).icon(IconId::new("swap_horizontal")).icon_only().show(ui);
}

/// The alignment select of the sample bar and the Test tab. The closed select shows the
/// alignment's icon alone; the list and the accessible value name it. Start and End draw the lines
/// at the reading start and end of the window's direction.
pub fn align_select(ui: &mut Ui, words: &LibraryWords, align: &mut SampleAlign) {
    let (start, end) = if Env::of(ui).direction == Direction::Rtl { ("align_right", "align_left") } else { ("align_left", "align_right") };
    let entry = |value, label: &Label, icon| Entry::new(value, label.clone()).icon(IconId::new(icon)).closed_label(Label::Empty);
    let aligns = [
        entry(SampleAlign::Start, &words.align_start, start),
        entry(SampleAlign::Centre, &words.align_centre, "align_center"),
        entry(SampleAlign::End, &words.align_end, end),
        entry(SampleAlign::JustifyStart, &words.align_justify_start, "align_justify"),
        entry(SampleAlign::JustifyCentre, &words.align_justify_centre, "align_justify"),
        entry(SampleAlign::JustifyEnd, &words.align_justify_end, "align_justify"),
    ];
    Select::new(words.align.clone(), Bind::bound(align), &aligns).look(SelectLook::Fitted).show(ui);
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
