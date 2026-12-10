//! The filter column beside the families: its title with Clear, then the Source, Status,
//! Category, Language and Properties sections, each choice with how many families ticking it
//! would show. It sits where the Fonts panel's filter column sits beside its cards, or over the
//! families' start when the window has no room for it beside them.

use std::path::PathBuf;

use craft::behavior::{ColumnWidth, Flow};
use craft::egui::{Rect, Ui};
use craft::i18n::{Direction, Format};
use craft::ui::buttons::Link;
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{Bind, Entry, Gap, Pad, PaneEdge, Props as _, Scroll, ShellPane, Show as _, ShowContainer as _, clicked};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::pickers::Select;
use craft::ui::runtime::env::{Env, Label};
use craft::ui::sections::{HeaderStrength, Section};
use craft::ui::shell::ShellRegion;
use craft::ui::style::TypeRole;
use craft_font_library::traits::script_codes;
use craft_font_library::{Category, FacetCounts, Property, Source, Standing};

use super::Library;
use crate::prefs::{self, Filters, LibraryView, ShowFonts};
use crate::words::LibraryWords;

/// The Category rows in order, each with the categories ticking it asks for.
const CATEGORY_ROWS: [&[Category]; 7] = [
    &[Category::Sans],
    &[Category::Serif],
    &[Category::Slab],
    &[Category::Mono],
    &[Category::ScriptHandwriting],
    &[Category::Display],
    &[Category::Symbols, Category::Maths, Category::Emoji],
];

/// The filters of `view`, to tell when they change.
pub(super) fn of(view: &LibraryView) -> Filters {
    view.filters.clone()
}

/// The column and the families beside it in a middle `room` wide: the column as wide as the
/// sidebar starts, narrower in a middle too narrow for samples beside it.
pub(super) fn columns(ui: &Ui, room: f32) -> Vec<ColumnWidth> {
    let column = Env::of(ui).tokens.size.dock.column;
    vec![ColumnWidth::Fixed(width(column, room)), ColumnWidth::fill(1.0)]
}

/// The column's width in a middle `room` wide under the dock column width `column`.
pub(super) fn width(column: f32, room: f32) -> f32 {
    if room < column * 2.5 { column * 0.6 } else { column * 0.7 }
}

/// Shows the column over the start of the families in `rect`, for want of room beside them; it
/// takes the presses on its surface.
pub(super) fn show_over(ui: &mut Ui, rect: Rect, library: &mut Library, words: &LibraryWords) {
    let env = Env::of(ui);
    let (over, _) = Flow::new(rect, env.direction == Direction::Rtl).take_start(width(env.tokens.size.dock.column, rect.width()).min(rect.width()));
    let pane = ShellPane::new("filters").edge(PaneEdge::Start).extent(over.width()).at(over);
    ShellRegion::chrome(pane).senses_surface().label(words.filters.clone()).show(ui, |ui, _| show(ui, library, words));
}

/// Shows the column, which scrolls when it is taller than the room.
pub(super) fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    let env = Env::of(ui);
    let format = env.format();
    let counts = library.facet_counts().clone();
    let sources = sources(library, words);
    let languages = language_entries(&library.view.filters, &counts, format, words);
    let filters = &mut library.view.filters;
    let mut clear = false;
    Stack::new().fill().pad(Pad::Regular).scroll(Scroll::vertical()).label(words.filters.clone()).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            Text::new(words.filters.clone()).role(TypeRole::BodyStrong).show(ui);
            clear = clicked(&Link::new(words.clear_all_filters.clone()).enabled(filters.narrows()).show(ui));
        });

        Section::fixed(words.source_filter.clone()).strength(HeaderStrength::Overline).id_salt("source").show(ui, |ui, _| {
            rows_of(ui, |ui| {
                for (source, name) in &sources {
                    check_row(ui, format, name, counts.source(source), &mut filters.sources, &[prefs::source_id(source)]);
                }
            });
        });

        let rows = [
            (ShowFonts::All, words.status_any.clone(), counts.standing(Standing::Any)),
            (ShowFonts::Active, words.badge_active.clone(), counts.standing(Standing::Active)),
            (ShowFonts::Inactive, words.badge_inactive.clone(), counts.standing(Standing::Inactive)),
        ];
        Section::fixed(words.status_filter.clone()).strength(HeaderStrength::Overline).id_salt("status").show(ui, |ui, _| {
            radio_column(ui, words.status_filter.clone(), format, &mut filters.status, &rows);
            // Installed system fonts are in neither group, so the counts add up only with them.
            if counts.standing(Standing::Any) > counts.standing(Standing::Active) + counts.standing(Standing::Inactive) {
                Text::new(words.status_rest.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            }
        });

        Section::fixed(words.category_filter.clone()).strength(HeaderStrength::Overline).id_salt("category").show(ui, |ui, _| {
            rows_of(ui, |ui| {
                for row in CATEGORY_ROWS {
                    let ids: Vec<String> = row.iter().map(|c| c.id().to_owned()).collect();
                    let count = row.iter().map(|c| counts.category(*c)).sum();
                    check_row(ui, format, category_row_name(row, words), count, &mut filters.categories, &ids);
                }
            });
        });

        Section::fixed(words.language_filter.clone()).strength(HeaderStrength::Overline).id_salt("language").show(ui, |ui, _| {
            Select::new(words.language_filter.clone(), Bind::bound(&mut filters.language), &languages).show(ui);
            Checkbox::new(Bind::bound(&mut filters.every_char)).label(words.every_char.clone()).show(ui);
        });

        Section::fixed(words.properties_filter.clone()).strength(HeaderStrength::Overline).id_salt("properties").show(ui, |ui, _| {
            rows_of(ui, |ui| {
                for property in Property::ALL {
                    check_row(ui, format, property_name(property, words), counts.property(property), &mut filters.properties, &[property]);
                }
            });
        });
    });
    if clear {
        library.clear_filters();
    }
}

/// One choice that narrows the families, which its chip above the list takes out.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Choice {
    /// A ticked source, by its id.
    Source(String),
    /// The status other than Any.
    Status,
    /// A ticked Category row.
    Categories(&'static [Category]),
    /// The chosen language.
    Language,
    /// Only fonts with every character of the sample text.
    EveryChar,
    /// A ticked property.
    Property(Property),
}

impl Choice {
    /// Takes the choice out of `filters`, leaving the others.
    pub(super) fn remove(&self, filters: &mut Filters) {
        match self {
            Choice::Source(id) => filters.sources.retain(|each| each != id),
            Choice::Status => filters.status = ShowFonts::All,
            Choice::Categories(row) => filters.categories.retain(|id| !row.iter().any(|c| c.id() == id)),
            Choice::Language => filters.language.clear(),
            Choice::EveryChar => filters.every_char = false,
            Choice::Property(property) => filters.properties.retain(|each| each != property),
        }
    }
}

/// The choices that narrow the families, each with its name, in the column's order.
pub(super) fn chosen(library: &Library, words: &LibraryWords) -> Vec<(Choice, Label)> {
    let filters = &library.view.filters;
    let known = sources(library, words);
    let mut chosen: Vec<(Choice, Label)> = Vec::new();
    for (source, name) in &known {
        let id = prefs::source_id(source);
        if filters.sources.contains(&id) {
            chosen.push((Choice::Source(id), name.clone()));
        }
    }
    // A ticked folder the library no longer lists still narrows, so it gets a chip by its path.
    for id in filters.sources.iter().filter(|id| !known.iter().any(|(source, _)| prefs::source_id(source) == **id)) {
        chosen.push((Choice::Source(id.clone()), Label::from(id.clone())));
    }
    match filters.status {
        ShowFonts::All => {}
        ShowFonts::Active => chosen.push((Choice::Status, words.badge_active.clone())),
        ShowFonts::Inactive => chosen.push((Choice::Status, words.badge_inactive.clone())),
    }
    let categories = filters.categories();
    for row in CATEGORY_ROWS.into_iter().filter(|row| row.iter().any(|c| categories.contains(c))) {
        chosen.push((Choice::Categories(row), category_row_name(row, words).clone()));
    }
    let language = filters.language.trim();
    if !language.is_empty() {
        let name = canonical_script(language).map_or_else(|| Label::from(language.to_owned()), |code| words.script_name(code));
        chosen.push((Choice::Language, name));
    }
    if filters.every_char {
        chosen.push((Choice::EveryChar, words.every_char.clone()));
    }
    for property in Property::ALL.into_iter().filter(|p| filters.properties.contains(p)) {
        chosen.push((Choice::Property(property), property_name(property, words).clone()));
    }
    chosen
}

/// Every source the Source section lists with its name: the system's fonts, the downloaded
/// ones, then each library folder by its label.
fn sources(library: &Library, words: &LibraryWords) -> Vec<(Source, Label)> {
    let roots: Vec<PathBuf> = library.marks().data().folders.iter().map(|f| f.path.clone()).collect();
    let labels = library.sources.folder_labels(&roots, words);
    let mut sources = vec![(Source::System, words.source_system.clone()), (Source::Store, words.source_store.clone())];
    sources.extend(roots.into_iter().zip(labels).map(|(path, label)| (Source::Folder(path), Label::from(label))));
    sources
}

fn category_row_name<'w>(row: &[Category], words: &'w LibraryWords) -> &'w Label {
    match row {
        [one] => words.category_name(*one),
        _ => &words.category_non_text,
    }
}

fn property_name(property: Property, words: &LibraryWords) -> &Label {
    match property {
        Property::Variable => &words.property_variable,
        Property::Monospaced => &words.property_monospaced,
        Property::Italics => &words.property_italics,
    }
}

/// The script code the library knows for `code` (any case), when it names one.
fn canonical_script(code: &str) -> Option<&'static str> {
    let code = code.trim();
    script_codes().map(|(name, _)| name).find(|name| !code.is_empty() && name.eq_ignore_ascii_case(code))
}

/// The Language select's entries: any language, then each writing system some family covers,
/// by name with the number of families choosing it would show, and the chosen one even when it
/// would show none. Symbols, maths and emoji are categories, not writing systems.
fn language_entries(filters: &Filters, counts: &FacetCounts, format: &Format, words: &LibraryWords) -> Vec<Entry<String>> {
    let option = |value: &str, name: &Label, count: u32| {
        Entry::new(value.to_owned(), words.script_option.fill(&[("name", name.as_str()), ("count", &format.integer(u64::from(count)))]))
    };
    let mut entries = vec![option("", &words.any_language, counts.any_script)];
    for (code, _) in script_codes().filter(|(code, _)| !code.starts_with('Z')) {
        let count = counts.script(code);
        if count == 0 && !code.eq_ignore_ascii_case(filters.language.trim()) {
            continue;
        }
        entries.push(option(code, &words.script_name(code), count));
    }
    entries
}

/// A section's rows, each a control high with no gap between them, as a list's rows stand.
fn rows_of(ui: &mut Ui, mut body: impl FnMut(&mut Ui)) {
    Stack::new().gap(Gap::None).show(ui, |ui, _| body(ui));
}

/// Shows a row's named control in the room its count leaves, so a long name is cut there (whole in
/// the control's tooltip) and never reaches the count.
fn named_in_room(ui: &mut Ui, control: impl FnOnce(&mut Ui)) {
    let line = Env::of(ui).tokens.typography.get(TypeRole::Caption).line_height;
    let room = (ui.available_width() - line * COUNT_ROOM).max(0.0);
    ui.allocate_ui(craft::egui::vec2(room, 0.0), |ui| {
        ui.set_min_width(room);
        control(ui);
    });
}

/// The room a count takes at a row's end, in lines of caption text.
const COUNT_ROOM: f32 = 2.5;

/// A check box named `name` that is on while `ticked` holds any of `choice`; ticking it puts
/// them all in, unticking takes them all out. `count` stands at the row's end and in the box's
/// description, and a choice that would show nothing greys out unless it is on.
fn check_row<T: Clone + PartialEq>(ui: &mut Ui, format: &Format, name: &Label, count: u32, ticked: &mut Vec<T>, choice: &[T]) {
    let was = choice.iter().any(|each| ticked.contains(each));
    let mut on = was;
    let shown = format.integer(u64::from(count));
    Row::new().fill_width().gap(Gap::None).show(ui, |ui, _| {
        named_in_room(ui, |ui| {
            Checkbox::new(Bind::bound(&mut on))
                .label(name.clone())
                .description(shown.clone())
                .tooltip(name.clone())
                .enabled(was || count > 0)
                .show(ui);
        });
        Text::new(shown.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
    });
    if on && !was {
        ticked.extend(choice.iter().cloned());
    } else if !on && was {
        ticked.retain(|each| !choice.contains(each));
    }
}

/// A radio group named `label` of `rows`, each a value, its name and how many families it would
/// show, the number at the row's end and in the radio's description.
fn radio_column<T: Clone + PartialEq + Send + Sync + 'static>(ui: &mut Ui, label: Label, format: &Format, current: &mut T, rows: &[(T, Label, u32)]) {
    RadioGroup::new(label, Bind::bound(current)).show(ui, |ui, _| {
        Stack::new().gap(Gap::None).show(ui, |ui, _| {
            for (value, name, count) in rows {
                let count = format.integer(u64::from(*count));
                Row::new().fill_width().gap(Gap::None).show(ui, |ui, _| {
                    named_in_room(ui, |ui| {
                        Radio::new(value.clone()).label(name.clone()).description(count.clone()).show(ui);
                    });
                    Text::new(count.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                });
            }
        });
    });
}
