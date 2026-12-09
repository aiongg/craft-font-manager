//! The details pane's Features tab. A compact list of the shown style's OpenType features, grouped,
//! each a checkbox: a click on a row selects the feature, a click on its box ticks it. Beside the
//! list, for the selected feature: what it does and what it is for; a large sample with every
//! ticked feature, and under it the sample without and with the selected one; and the CSS for the
//! ticks. The ticks are the preview state's, so the other preview tabs show them. A pane too
//! narrow for two columns stacks the sample, the CSS, the about card and the list.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use craft::behavior::{ColumnKey, ColumnWidth, DisplayOrder, EditEvent, ItemSource, Selection};
use craft::egui::{Id, Rect, Sense, Ui, pos2, vec2};
use craft::theme::Variant;
use craft::theme::variant::{Emphasis, Tone};
use craft::ui::buttons::Button;
use craft::ui::choice::Segmented;
use craft::ui::contract::{
    Bind, CollectionEvent, ColumnSpec, Entry, Gap, Pad, Props as _, Scroll, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
    SpaceAction, ToggleColumn,
};
use craft::ui::display::{Badge, BadgeShape, Picture, PictureSize, Shade, Text};
use craft::ui::layout_components::{Grid, Row, Stack};
use craft::ui::list::{List, ListRow, ThumbAspect, ToggleCell, ToggleState};
use craft::ui::runtime::env::{Env, Label, UnitKind};
use craft::ui::style::{DataColor, Span, SurfaceKind, TypeRole};
use craft::ui::text::NumberField;
use craft::ui::value_drag::Slider;
use craft_font_library::{FaceId, FaceRecord, Family, FamilyKey, Snapshot};

use crate::library::faces::{Sample, Shown, paint_wrapped_sample, sample_face};
use crate::library::facts_cache::Facts;
use crate::library::feature_about;
use crate::library::features_ui::{self, Entry as Feature, Group, SampleFaces};
use crate::library::preview::{Preview, Tag};
use crate::library::{Action, Library};
use crate::prefs::{FeatureSample, FeaturesPrefs, SampleAlign};
use crate::words::LibraryWords;

/// Whether the tab is in the pane for `family`: the family's sample face has features to turn on.
/// A tab that isn't ready is absent, not disabled.
pub fn ready(library: &Library, snapshot: &Snapshot, family: &Family) -> bool {
    let Some(face) = sample_face(snapshot, family) else { return false };
    match library.facts.get(snapshot, face) {
        Facts::Ready(facts) => !features_ui::entries(face.id, &facts).is_empty(),
        _ => false,
    }
}

/// The narrowest tab that shows the list beside the cards.
const TWO_COLUMNS: f32 = 620.0;
/// The list column's share of a two-column tab.
const LIST_SHARE: f32 = 0.38;
/// The least and greatest width of the list column.
const LIST_WIDTH: std::ops::RangeInclusive<f32> = 240.0..=380.0;
/// The sizes the large sample can be drawn at, in points.
const SIZES: std::ops::RangeInclusive<f64> = 12.0..=120.0;
/// A sample line's height, as a multiple of its type size.
const LINE: f32 = 1.3;
/// The lines a sample's room holds.
const SAMPLE_LINES: f32 = 2.0;
/// The size of the Without and With samples, as a share of the large sample's.
const COMPARE_SHARE: f32 = 0.5;
/// The least size of the Without and With samples, in points.
const COMPARE_LEAST: f32 = 14.0;
/// The tag before each row's name measures this wide: four monospaced characters.
const TAG_WIDEST: &str = "wwww";
/// The list's columns: the checkbox and the feature.
const CHECK: ColumnKey = ColumnKey::new("check");
const NAME: ColumnKey = ColumnKey::new("name");
/// The two halves of the Without and With comparison.
const HALVES: [ColumnWidth; 2] = [ColumnWidth::fill(1.0), ColumnWidth::fill(1.0)];

/// The selected feature and what its cards are drawn with.
struct Selected<'a> {
    words: &'a LibraryWords,
    faces: SampleFaces<'a>,
    face: FaceId,
    feature: Option<&'a Feature>,
    /// The text of the samples.
    text: String,
}

/// Fills the tab's body for the family `key`. The details pane gives the tab a fixed room, so in
/// two columns the list and the cards scroll on their own.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    let faces: Vec<&FaceRecord> = snapshot.faces_of(family).iter().collect();
    let Some(default) = sample_face(&snapshot, family) else { return };
    let face = super::shown_face(&faces, default, preview);
    // The list is the shown style's.
    preview.face.get_or_insert(face.id);
    let facts = match library.facts.get(&snapshot, face) {
        Facts::Ready(facts) => Some(facts),
        _ => None,
    };
    let list = facts.as_ref().map(|facts| features_ui::entries(face.id, facts)).unwrap_or_default();
    // The selection lasts while the pane shows the family.
    let selected_id = Id::unique("library-features-selection");
    let remembered = ui.data(|data| data.get_temp::<(FamilyKey, Tag)>(selected_id)).filter(|(family, _)| family == key).map(|(_, tag)| tag);
    let mut selected = remembered.filter(|tag| list.iter().any(|entry| entry.tag == *tag)).or_else(|| list.first().map(|entry| entry.tag));

    let saved = library.settings.lock().get().features.clone();
    let mut prefs = saved.clone();
    let typed = library.view.sample.clone();
    let feature = selected.and_then(|tag| list.iter().find(|entry| entry.tag == tag));
    let feature_text = feature.and_then(|entry| entry.sample.as_ref()).map(|(text, _)| text.clone()).unwrap_or_default();
    let text = match prefs.sample {
        FeatureSample::Text if !typed.trim().is_empty() => typed,
        _ => feature_text,
    };
    let shown = Selected { words, faces: SampleFaces { snapshot: &snapshot, loader: &library.faces }, face: face.id, feature, text };
    let count = words.features_count.text(list.len() as u64, &Env::of(ui).format().integer(list.len() as u64));
    let title = Label::from(craft::i18n::WordTemplate::new(count).fill(&[("family", &family.name)]));
    let mut copy = None;
    let mut picked = preview.face;

    let mut cards = |ui: &mut Ui, features: &mut BTreeMap<Tag, u32>, narrow: bool| {
        let mut sample = |ui: &mut Ui, features: &BTreeMap<Tag, u32>| {
            sample_card(ui, &shown, &mut prefs, features, |ui| {
                let mut choice = Preview::default();
                choice.face = picked;
                picked = Some(super::style_select(ui, words.waterfall_style.clone(), &faces, default, &mut choice).id);
            });
        };
        if narrow {
            sample(ui, features);
            copy = css_bar(ui, words, features).or(copy.take());
            about_card(ui, &shown);
        } else {
            about_card(ui, &shown);
            sample(ui, features);
            copy = css_bar(ui, words, features).or(copy.take());
        }
    };

    let width = ui.available_width();
    if width >= TWO_COLUMNS {
        let (rect, _) = ui.allocate_exact_size(vec2(width, ui.available_height()), Sense::hover());
        let gap = Env::of(ui).tokens.space.gap.item;
        let list_width = (width * LIST_SHARE).clamp(*LIST_WIDTH.start(), *LIST_WIDTH.end());
        let left = Rect::from_min_size(rect.min, vec2(list_width, rect.height()));
        let rest = Rect::from_min_max(pos2(left.right() + gap, rect.top()), rect.max);
        Stack::new().sizing(Sizing::Fill).surface(SurfaceKind::Raised).pad(Pad::Regular).gap(Gap::Item).show_at(ui, left, |ui, _| {
            list_card(ui, words, &title, &list, &mut preview.features, &mut selected, Sizing::Fill);
        });
        Stack::new()
            .sizing(Sizing::Fill)
            .gap(Gap::Item)
            .scroll(Scroll::vertical())
            .show_at(ui, rest, |ui, _| cards(ui, &mut preview.features, false));
    } else {
        Stack::new().fill().gap(Gap::Item).scroll(Scroll::vertical()).show(ui, |ui, _| {
            cards(ui, &mut preview.features, true);
            card(ui, |ui| list_card(ui, words, &title, &list, &mut preview.features, &mut selected, Sizing::FillWidth));
        });
    }

    if let Some(tag) = selected {
        ui.data_mut(|data| data.insert_temp(selected_id, (key.clone(), tag)));
    }
    preview.face = picked;
    prefs.size = prefs.size.clamp(*SIZES.start() as f32, *SIZES.end() as f32);
    if prefs != saved {
        library.settings.lock().update(|all| all.features = prefs.clone());
    }
    if let Some(css) = copy {
        library.ask(Action::CopyText(css));
    }
}

/// A card: a raised surface around `body`.
fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    let mut body = Some(body);
    Stack::new().fill_width().surface(SurfaceKind::Raised).pad(Pad::Regular).gap(Gap::Item).show(ui, |ui, _| {
        if let Some(body) = body.take() {
            body(ui);
        }
    });
}

/// The rows of the feature list: a title row over each group, then its features.
struct Rows<'a> {
    list: &'a [Feature],
    rows: Vec<RowOf>,
    features: &'a BTreeMap<Tag, u32>,
    words: &'a LibraryWords,
}

/// A row of the feature list: a group's title, or the feature at an index of the list.
#[derive(Clone, Copy)]
enum RowOf {
    Head(Group),
    Feature(usize),
}

/// The key of a row of the feature list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Head(Group),
    Feature(Tag),
}

impl<'a> Rows<'a> {
    fn new(list: &'a [Feature], features: &'a BTreeMap<Tag, u32>, words: &'a LibraryWords) -> Self {
        let mut rows = Vec::new();
        let mut group = None;
        for (at, entry) in list.iter().enumerate() {
            if group != Some(entry.group) {
                rows.push(RowOf::Head(entry.group));
                group = Some(entry.group);
            }
            rows.push(RowOf::Feature(at));
        }
        Rows { list, rows, features, words }
    }

    fn feature(&self, at: usize) -> Option<&'a Feature> {
        match self.rows.get(at)? {
            RowOf::Feature(index) => self.list.get(*index),
            RowOf::Head(_) => None,
        }
    }
}

impl DisplayOrder<Key> for Rows<'_> {
    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, at: usize) -> Key {
        match self.rows.get(at) {
            Some(RowOf::Feature(index)) => self.list.get(*index).map_or(Key::Head(Group::Other), |entry| Key::Feature(entry.tag)),
            Some(RowOf::Head(group)) => Key::Head(*group),
            None => Key::Head(Group::Other),
        }
    }

    fn is_section(&self, at: usize) -> bool {
        matches!(self.rows.get(at), Some(RowOf::Head(_)))
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.feature(at).map(|entry| Cow::Owned(features_ui::name_of(self.words, entry).as_str().to_owned()))
    }
}

impl ItemSource<Key> for Rows<'_> {
    fn toggled(&self, at: usize, column: &ColumnKey) -> bool {
        *column == CHECK && self.feature(at).is_some_and(|entry| features_ui::is_on(self.features, entry.tag))
    }
}

/// The list's card: how many features the style has, what features are, and the list, its ticks
/// written into `features` and its selection into `selected`.
fn list_card(
    ui: &mut Ui,
    words: &LibraryWords,
    title: &Label,
    list: &[Feature],
    features: &mut BTreeMap<Tag, u32>,
    selected: &mut Option<Tag>,
    sizing: Sizing,
) {
    Text::new(title.clone()).role(TypeRole::Heading).show(ui);
    Text::new(words.features_help.clone()).shade(Shade::Muted).show(ui);
    let mut selection = selected.map_or_else(Selection::default, |tag| Selection::single(Key::Feature(tag)));
    let columns = vec![
        ColumnSpec::toggle(CHECK, words.features_on_column.clone(), ToggleColumn::default()),
        ColumnSpec::new(NAME, title.clone(), ColumnWidth::fill(1.0)),
    ];
    let mut toggled = Vec::new();
    {
        let rows = Rows::new(list, features, words);
        let out = List::<Key>::new(title.clone())
            .id(Id::unique("library-features-list"))
            .sizing(sizing)
            .header(false)
            .columns(columns)
            .select(SelectMode::Single)
            .space(SpaceAction::ToggleCell)
            .selection(Bind::bound(&mut selection))
            .show_items(ui, &rows, &mut |_, item| {
                let Some(entry) = rows.feature(item.at) else {
                    return match rows.rows.get(item.at) {
                        Some(RowOf::Head(group)) => ListRow::new(features_ui::group_title(words, *group)).caption_head(),
                        _ => ListRow::new(Label::Empty),
                    };
                };
                let on = features_ui::is_on(rows.features, entry.tag);
                let mut row = ListRow::new(features_ui::name_of(words, entry))
                    .cells(item.cells())
                    .state(item.row.clone())
                    .toggle(ToggleCell::check(CHECK, ToggleState::of(on), words.feature_tick.clone()))
                    .lead_text(features_ui::tag_text(entry.tag), TAG_WIDEST)
                    .lead_role(TypeRole::Mono);
                if features_ui::on_by_default(entry.tag) {
                    row = row.detail(words.features_on_by_default.clone());
                }
                row
            });
        for event in out.events {
            if let CollectionEvent::Toggle(EditEvent::Set { after, .. } | EditEvent::Commit { after, .. }) = event
                && let Key::Feature(tag) = after.key
            {
                toggled.push((tag, after.on));
            }
        }
    }
    for (tag, on) in toggled {
        features_ui::set(features, tag, on);
    }
    if let Some(Key::Feature(tag)) = selection.items.last() {
        *selected = Some(*tag);
    }
}

/// The about card: the selected feature's tag, name and whether it is on by default, what it does
/// and what it is for.
fn about_card(ui: &mut Ui, shown: &Selected<'_>) {
    let Some(entry) = shown.feature else { return };
    let words = shown.words;
    let (does, for_what) = feature_about::about(words, entry.tag);
    card(ui, |ui| {
        Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
            Badge::new(features_ui::tag_text(entry.tag)).shape(BadgeShape::Tag).variant(Variant::look(Emphasis::Soft, Tone::Accent)).show(ui);
            Text::new(features_ui::name_of(words, entry)).role(TypeRole::Heading).show(ui);
            if features_ui::on_by_default(entry.tag) {
                Badge::new(words.features_on_by_default.clone()).variant(Variant::SECONDARY).show(ui);
            }
        });
        Text::new(does).show(ui);
        Text::styled(vec![Span::new(words.features_use_for.as_str().to_owned()).strong(), Span::new(format!(" {}", for_what.as_str()))]).show(ui);
    });
}

/// The sample card: the sample's choices, the large sample with every feature of `features`, and
/// the sample without and with the selected feature. `style` draws the style picker.
fn sample_card(ui: &mut Ui, shown: &Selected<'_>, prefs: &mut FeaturesPrefs, features: &BTreeMap<Tag, u32>, style: impl FnOnce(&mut Ui)) {
    let words = shown.words;
    card(ui, |ui| {
        let mut size = f64::from(prefs.size);
        let mut style = Some(style);
        Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
            let sources = [
                Entry::new(FeatureSample::Feature, words.features_feature_sample.clone()),
                Entry::new(FeatureSample::Text, words.features_your_text.clone()),
            ];
            Segmented::new(words.features_sample.clone(), Bind::bound(&mut prefs.sample), &sources).show(ui);
            if let Some(style) = style.take() {
                style(ui);
            }
            // A slider and its number, side by side as in the Test tab.
            Slider::new(Bind::bound(&mut size), SIZES).label(words.size.clone()).show(ui);
            let mut typed = Some(size);
            NumberField::new(words.size.clone(), Bind::bound(&mut typed)).range(SIZES).unit_kind(UnitKind::Points).show(ui);
            size = typed.unwrap_or(size);
        });
        prefs.size = size as f32;
        if shown.text.is_empty() {
            return;
        }
        let all: Vec<(Tag, u32)> = features.iter().map(|(&tag, &value)| (tag, value)).collect();
        sample_picture(ui, shown, &all, prefs.size);
        let Some(entry) = shown.feature else { return };
        let tag = features_ui::tag_text(entry.tag);
        let small = (prefs.size * COMPARE_SHARE).max(COMPARE_LEAST);
        // The selected feature off and on, the other ticks as they are.
        let turned = |on: bool| -> Vec<(Tag, u32)> {
            let mut changed = features.clone();
            changed.insert(entry.tag, u32::from(on));
            changed.into_iter().collect()
        };
        let (without, with) = (turned(false), turned(true));
        Grid::new(&HALVES).gap(Gap::Item).show(ui, |ui, _| {
            Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
                Text::new(words.features_without.fill(&[("tag", &tag)]).to_string()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                sample_picture(ui, shown, &without, small);
            });
            Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
                Text::new(words.features_with.fill(&[("tag", &tag)]).to_string()).role(TypeRole::Caption).tone(Tone::Accent).show(ui);
                sample_picture(ui, shown, &with, small);
            });
        });
    });
}

/// The samples' text in the shown face at `points` with `features`, wrapped to the room's width.
fn sample_picture(ui: &mut Ui, shown: &Selected<'_>, features: &[(Tag, u32)], points: f32) {
    let aspect = (ui.available_width() / (points * LINE * SAMPLE_LINES)).max(1.0);
    let (faces, face, text) = (&shown.faces, shown.face, shown.text.as_str());
    Picture::painter(text.to_owned(), ThumbAspect::from_ratio(aspect), |cx, rect| {
        let Some(record) = faces.snapshot.face(face) else { return };
        let Shown::Ready(font) = faces.loader.shown(cx, faces.snapshot, record) else { return };
        let style = cx.style_cx();
        let ink = DataColor::new(style.color(style.tokens.color.text.normal).egui());
        paint_wrapped_sample(cx, rect, Sample { features, ..Sample::new(text, &font, points, ink) }, SampleAlign::Start);
    })
    .extent(PictureSize::Fill)
    .show(ui);
}

/// The CSS bar: the `font-feature-settings` declaration of `features`, Reset to defaults and Copy
/// CSS. Returns the declaration when Copy CSS was pressed.
fn css_bar(ui: &mut Ui, words: &LibraryWords, features: &mut BTreeMap<Tag, u32>) -> Option<String> {
    let declaration = format!("font-feature-settings: {};", features_ui::css(features));
    let (mut copy, mut reset) = (false, false);
    Stack::new().fill_width().surface(SurfaceKind::Sunken).pad(Pad::Regular).label(words.features_css.clone()).show(ui, |ui, _| {
        Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
            Text::new(declaration.clone()).role(TypeRole::Mono).show(ui);
            reset = Button::new(words.features_reset_defaults.clone()).variant(Variant::SECONDARY).enabled(!features.is_empty()).show(ui).clicked();
            copy = Button::new(words.features_copy_css.clone()).variant(Variant::PRIMARY).show(ui).clicked();
        });
    });
    if reset {
        features.clear();
    }
    copy.then_some(declaration)
}
