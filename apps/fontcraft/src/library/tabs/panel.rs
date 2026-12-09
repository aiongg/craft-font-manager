//! What the Features and Variable tabs share: one layout at every width (the sample on top, a list
//! or the axes with the details beside them when there is room, the CSS at the end), the raised
//! cards, the sample card's controls, samples as tall as their text, the pair of samples side by
//! side, and the CSS bar.

use std::ops::RangeInclusive;

use craft::behavior::{ColumnWidth, Value};
use craft::egui::{Color32, Pos2, Rect, Sense, Ui, pos2, vec2};
use craft::theme::Variant;
use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Gap, Pad, Props as _, Scroll, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Picture, PictureSize, Shade, Text};
use craft::ui::layout_components::{Grid, Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::primitives::ContentPainterCx;
use craft::ui::runtime::env::{Env, Label, UnitKind};
use craft::ui::style::{DataColor, SurfaceKind, TypeRole};
use craft::ui::text::NumberField;
use craft::ui::value_drag::Slider;
use craft_font_library::FaceId;

use crate::library::faces::{Sample, Shown, lay_out_block, paint_wrapped_sample};
use crate::library::features_ui::SampleFaces;
use crate::library::preview::Tag;
use crate::prefs::SampleAlign;
use crate::words::LibraryWords;

/// The narrowest tab that shows the details beside the list or the axes.
const TWO_COLUMNS: f32 = 620.0;
/// The main column's share of a two-column tab.
const MAIN_SHARE: f32 = 0.38;
/// The least and greatest width of the main column.
const MAIN_WIDTH: RangeInclusive<f32> = 240.0..=380.0;
/// The sizes the large sample can be drawn at, in points.
pub const SIZES: RangeInclusive<f64> = 12.0..=120.0;
/// A sample line's height, as a multiple of its type size.
const LINE: f32 = 1.3;
/// The size of the paired samples, as a share of the large sample's.
const SMALL_SHARE: f32 = 0.5;
/// The least size of the paired samples, in points.
const SMALL_LEAST: f32 = 14.0;
/// The least width of a sample for its height, which keeps a picture from collapsing.
const LEAST_ASPECT: f32 = 0.05;
/// The two halves of a pair.
const HALVES: [ColumnWidth; 2] = [ColumnWidth::fill(1.0), ColumnWidth::fill(1.0)];

/// Whether the tab has room for its two columns.
pub fn two_columns(ui: &Ui) -> bool {
    ui.available_width() >= TWO_COLUMNS
}

/// The one layout of a tab, top to bottom at every width: `top` across the tab, `main` in a raised
/// card, and `bottom` across the tab. With room for two columns, `side` sits beside `main` and the
/// two fill the room between `top` and `bottom`, each scrolling on its own; `main` is given
/// [`Sizing::Fill`]. Without, `side` follows `main` and the whole tab scrolls; `main` is given
/// [`Sizing::FillWidth`]. Every part works on `state`.
pub fn tab<S>(
    ui: &mut Ui,
    state: &mut S,
    mut top: impl FnMut(&mut Ui, &mut S),
    mut main: impl FnMut(&mut Ui, &mut S, Sizing),
    mut side: impl FnMut(&mut Ui, &mut S),
    mut bottom: impl FnMut(&mut Ui, &mut S),
) {
    if !two_columns(ui) {
        Stack::new().fill().gap(Gap::Item).scroll(Scroll::vertical()).show(ui, |ui, _| {
            top(ui, state);
            card(ui, |ui| main(ui, state, Sizing::FillWidth));
            side(ui, state);
            bottom(ui, state);
        });
        return;
    }
    let gap = Env::of(ui).tokens.space.gap.item;
    top(ui, state);
    ui.add_space(gap);
    // The bottom's height as it was last drawn, so the columns leave it room.
    let bottom_id = ui.scope_id().with("tab-bottom-height");
    let bottom_height: f32 = ui.data(|data| data.get_temp(bottom_id)).unwrap_or(0.0);
    let width = ui.available_width();
    let height = (ui.available_height() - bottom_height - gap).max(0.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let main_width = (width * MAIN_SHARE).clamp(*MAIN_WIDTH.start(), *MAIN_WIDTH.end());
    let main_rect = Rect::from_min_size(rect.min, vec2(main_width, rect.height()));
    let side_rect = Rect::from_min_max(pos2(main_rect.right() + gap, rect.top()), rect.max);
    Stack::new()
        .sizing(Sizing::Fill)
        .surface(SurfaceKind::Raised)
        .pad(Pad::Regular)
        .gap(Gap::Item)
        .show_at(ui, main_rect, |ui, _| main(ui, state, Sizing::Fill));
    Stack::new().sizing(Sizing::Fill).gap(Gap::Item).scroll(Scroll::vertical()).show_at(ui, side_rect, |ui, _| side(ui, state));
    ui.add_space(gap);
    let before = ui.cursor().top();
    bottom(ui, state);
    let drawn = ui.cursor().top() - before;
    if (drawn - bottom_height).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(bottom_id, drawn));
        ui.ctx().request_repaint();
    }
}

/// A card: a raised surface around `body`.
pub fn card(ui: &mut Ui, mut body: impl FnMut(&mut Ui)) {
    Stack::new().fill_width().surface(SurfaceKind::Raised).pad(Pad::Regular).gap(Gap::Item).show(ui, |ui, _| body(ui));
}

/// The sample card's controls on one wrapping row: the text the samples show, a choice of `sources`
/// bound to `source`; `extra`, such as a style picker; and the size of the large sample, a slider
/// and its number field bound to `size`, which is kept within [`SIZES`].
pub fn controls<T: Value>(ui: &mut Ui, words: &LibraryWords, sources: &[Entry<T>], source: &mut T, size: &mut f32, extra: &mut impl FnMut(&mut Ui)) {
    let mut points = f64::from(*size).clamp(*SIZES.start(), *SIZES.end());
    Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
        Segmented::new(words.features_sample.clone(), Bind::bound(&mut *source), sources).show(ui);
        extra(ui);
        // A slider and its number, side by side as in the Test tab.
        Slider::new(Bind::bound(&mut points), SIZES).label(words.size.clone()).show(ui);
        let mut typed = Some(points);
        NumberField::new(words.size.clone(), Bind::bound(&mut typed)).range(SIZES).unit_kind(UnitKind::Points).show(ui);
        points = typed.unwrap_or(points);
    });
    *size = points as f32;
}

/// The size of the paired samples for a large sample at `points`.
pub fn small(points: f32) -> f32 {
    (points * SMALL_SHARE).max(SMALL_LEAST)
}

/// What the samples are drawn in: a face of the library and the text.
pub struct Drawn<'a> {
    pub faces: SampleFaces<'a>,
    pub face: FaceId,
    pub text: &'a str,
}

/// What a sample applies over the face's defaults: OpenType features and variation coordinates.
#[derive(Clone, Copy, Default)]
pub struct Look<'a> {
    pub features: &'a [(Tag, u32)],
    pub coords: &'a [(Tag, f32)],
}

/// The text at `points` with `look`, wrapped to the room's width, as tall as its lines.
pub fn sample(ui: &mut Ui, drawn: &Drawn<'_>, look: Look<'_>, points: f32) {
    let width = ui.available_width();
    let height = wrapped_height(ui, drawn, look, points, width);
    let (faces, face, text) = (&drawn.faces, drawn.face, drawn.text);
    Picture::painter(text.to_owned(), ThumbAspect::from_ratio((width / height).max(LEAST_ASPECT)), |cx, rect| {
        let Some(record) = faces.snapshot.face(face) else { return };
        let Shown::Ready(font) = faces.loader.shown(cx, faces.snapshot, record) else { return };
        let style = cx.style_cx();
        let ink = DataColor::new(style.color(style.tokens.color.text.normal).egui());
        paint_wrapped_sample(cx, rect, with(Sample::new(text, &font, points, ink), look), SampleAlign::Start);
    })
    .extent(PictureSize::Fill)
    .show(ui);
}

/// Two samples of the text side by side at `points`, each under its caption: the first muted, the
/// second in the accent, for a before and after.
pub fn pair(ui: &mut Ui, drawn: &Drawn<'_>, points: f32, [(before, first), (after, second)]: [(String, Look<'_>); 2]) {
    Grid::new(&HALVES).gap(Gap::Item).show(ui, |ui, _| {
        Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
            Text::new(before.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            sample(ui, drawn, first, points);
        });
        Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
            Text::new(after.clone()).role(TypeRole::Caption).tone(Tone::Accent).show(ui);
            sample(ui, drawn, second, points);
        });
    });
}

/// `sample` with the features and coordinates of `look`.
fn with<'a>(sample: Sample<'a>, look: Look<'a>) -> Sample<'a> {
    Sample { features: look.features, coords: look.coords, ..sample }
}

/// The height of the text at `points` with `look` wrapped to `width`: one line until the face is
/// loaded.
fn wrapped_height(ui: &Ui, drawn: &Drawn<'_>, look: Look<'_>, points: f32, width: f32) -> f32 {
    let line = points * LINE;
    let Some(record) = drawn.faces.snapshot.face(drawn.face) else { return line };
    let env = Env::of(ui);
    let painter = ContentPainterCx::new(ui.painter().clone(), &env, env.ink);
    let Shown::Ready(font) = drawn.faces.loader.shown(&painter, drawn.faces.snapshot, record) else { return line };
    let measured = with(Sample::new(drawn.text, &font, points, DataColor::new(Color32::WHITE)), look);
    let room = Rect::from_min_size(Pos2::ZERO, vec2(width, f32::INFINITY));
    // A point of slack, so the last line is not dropped for a rounding of the picture's height.
    lay_out_block(&painter, room, measured, SampleAlign::Start).galley.size().y.max(line) + 1.0
}

/// What was pressed in the CSS bar.
#[derive(Clone, Copy, Default)]
pub struct CssPress {
    pub reset: bool,
    pub copy: bool,
}

/// The CSS bar named `label`: the declaration, Reset to defaults (enabled while `differs`) and
/// Copy CSS.
pub fn css_bar(ui: &mut Ui, words: &LibraryWords, label: Label, declaration: &str, differs: bool) -> CssPress {
    let mut press = CssPress::default();
    Stack::new().fill_width().surface(SurfaceKind::Sunken).pad(Pad::Regular).label(label).show(ui, |ui, _| {
        Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
            Text::new(declaration.to_owned()).role(TypeRole::Mono).show(ui);
            press.reset = Button::new(words.features_reset_defaults.clone()).variant(Variant::SECONDARY).enabled(differs).show(ui).clicked();
            press.copy = Button::new(words.features_copy_css.clone()).variant(Variant::PRIMARY).show(ui).clicked();
        });
    });
    press
}
