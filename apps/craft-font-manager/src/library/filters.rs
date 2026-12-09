//! The filter column beside the families: the category, script and standing filters, each choice
//! with how many families it would show, and Clear filters while one is on. It sits where the
//! Fonts panel's filter column sits beside its cards.

use craft::behavior::ColumnWidth;
use craft::egui::Ui;
use craft::i18n::Format;
use craft::ui::buttons::Link;
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{Bind, Entry, Gap, Props as _, Scroll, Show as _, ShowContainer as _, clicked};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::pickers::Select;
use craft::ui::runtime::env::{Env, Label};
use craft::ui::sections::Section;
use craft::ui::style::TypeRole;
use craft_font_library::traits::script_codes;
use craft_font_library::{Category, FacetCounts, Standing};

use super::{Library, Place};
use crate::prefs::{LibraryView, ShowFonts};
use crate::words::LibraryWords;

/// The settings that decide which families the filters keep: the script, the category, the
/// standing, script covering and hiding.
pub(crate) type Filters = (String, String, ShowFonts, bool, bool);

/// The filters of `view`.
pub(super) fn of(view: &LibraryView) -> Filters {
    (view.script.clone(), view.category.clone(), view.show, view.script_covers, view.show_non_text)
}

/// The column and the families beside it in a middle `room` wide: the column as wide as the
/// sidebar starts, narrower in a middle too narrow for samples beside it.
pub(super) fn columns(ui: &Ui, room: f32) -> Vec<ColumnWidth> {
    let column = Env::of(ui).tokens.size.dock.column;
    let width = if room < column * 2.5 { column * 0.6 } else { column * 0.7 };
    vec![ColumnWidth::Fixed(width), ColumnWidth::fill(1.0)]
}

/// Shows the column, which scrolls when it is taller than the room.
pub(super) fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let env = Env::of(ui);
    let format = env.format();
    let counts = library.facet_counts().clone();
    let scripts = script_entries(&library.view, &counts, words);
    // Hiding applies to the views that hold every family; the user's own views show what they hold.
    let can_hide = matches!(&library.place, Place::Library(view) if view.can_hide_non_text());
    let view = &mut library.view;
    let mut category = view.category();
    let mut clear = false;
    Stack::new().fill().scroll(Scroll::vertical()).label(words.filters.clone()).show(ui, |ui, _| {
        let mut rows = vec![(None, words.all_categories.clone(), counts.any_category)];
        rows.extend(Category::ALL.into_iter().map(|each| (Some(each), words.category_name(each).clone(), counts.category(each))));
        Section::fixed(words.category_filter.clone()).id_salt("category").show(ui, |ui, _| {
            rows_of(ui, |ui| {
                radio_column(ui, words.category_filter.clone(), format, &mut category, &rows);
                Checkbox::new(Bind::bound(&mut view.show_non_text)).label(words.show_non_text.clone()).enabled(can_hide).show(ui);
            });
        });

        Section::fixed(words.script_filter.clone()).id_salt("script").show(ui, |ui, _| {
            rows_of(ui, |ui| {
                Select::new(words.script_filter.clone(), Bind::bound(&mut view.script), &scripts).show(ui);
                Checkbox::new(Bind::bound(&mut view.script_covers)).label(words.script_covers.clone()).show(ui);
            });
        });

        let rows = [
            (ShowFonts::All, words.show_all.clone(), counts.standing(Standing::Any)),
            (ShowFonts::Active, words.badge_active.clone(), counts.standing(Standing::Active)),
            (ShowFonts::Inactive, words.badge_inactive.clone(), counts.standing(Standing::Inactive)),
            (ShowFonts::Installed, words.badge_installed.clone(), counts.standing(Standing::Installed)),
        ];
        Section::fixed(words.show_section.clone()).id_salt("show").show(ui, |ui, _| {
            radio_column(ui, words.show_section.clone(), format, &mut view.show, &rows);
        });

        if (view.filtered() || category.is_some()) && clicked(&Link::new(words.clear_filters_link.clone()).show(ui)) {
            clear = true;
        }
    });
    if category != view.category() {
        view.category = category.map_or_else(String::new, |each| each.id().to_owned());
    }
    if clear {
        library.clear_filters();
    }
}

/// The script select's entries: all scripts, then each script some family has by name with the
/// number of families choosing it would show, and the chosen one even when it would show none.
/// Scripts are main scripts unless the filter keeps every family that covers one.
fn script_entries(view: &LibraryView, counts: &FacetCounts, words: &LibraryWords) -> Vec<Entry<String>> {
    let option = |value: &str, name: &Label, count: u32| {
        Entry::new(value.to_owned(), words.script_option.fill(&[("name", name.as_str()), ("count", &count.to_string())]))
    };
    let mut scripts = vec![option("", &words.all_scripts, counts.any_script)];
    for (code, _) in script_codes() {
        let count = counts.script(code);
        if count == 0 && !code.eq_ignore_ascii_case(&view.script) {
            continue;
        }
        let name = if view.script_covers { words.script_name(code) } else { words.main_script_name(code) };
        scripts.push(option(code, &name, count));
    }
    scripts
}

/// A section's rows, each a control high with no gap between them, as a list's rows stand.
fn rows_of(ui: &mut Ui, mut body: impl FnMut(&mut Ui)) {
    Stack::new().gap(Gap::None).show(ui, |ui, _| body(ui));
}

/// A radio group named `label` of `rows`, each a value, its name and how many families it would
/// show, the number beside the name and in the radio's description.
fn radio_column<T: Clone + PartialEq + Send + Sync + 'static>(ui: &mut Ui, label: Label, format: &Format, current: &mut T, rows: &[(T, Label, u32)]) {
    RadioGroup::new(label, Bind::bound(current)).show(ui, |ui, _| {
        Stack::new().gap(Gap::None).show(ui, |ui, _| {
            for (value, name, count) in rows {
                let count = format.integer(u64::from(*count));
                Row::new().show(ui, |ui, _| {
                    Radio::new(value.clone()).label(name.clone()).description(count.clone()).show(ui);
                    Text::new(count.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                });
            }
        });
    });
}
