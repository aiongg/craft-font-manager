//! The details pane's Waterfall tab: the sample at each size of a ladder, one line per size.

use craft::egui::Ui;
use craft::ui::contract::{Gap, Show as _, ShowContainer as _};
use craft::ui::display::{Picture, PictureSize, Shade, Text};
use craft::ui::layout::GridFit;
use craft::ui::layout_components::{Grid, Row};
use craft::ui::list::ThumbAspect;
use craft::ui::primitives::{FaceRun, PaintShape};
use craft::ui::style::{DataColor, Span, TypeRole, UiTokens};
use craft_font_library::{FaceRecord, Family, FamilyKey, Snapshot};

use crate::library::Library;
use crate::library::faces::{Sample, Shown, paint_exact, sample_face};
use crate::library::facts_cache::Facts;
use crate::library::features_ui;
use crate::library::preview::Preview;
use crate::library::samples;
use crate::prefs::SampleAlign;
use crate::words::LibraryWords;

/// The sizes of the ladder, in points. Sizes over the display's largest drawable size are left out.
const SIZES: [f32; 18] = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 21.0, 24.0, 28.0, 32.0, 36.0, 48.0, 60.0, 72.0, 96.0, 120.0];
/// A line's band, as a multiple of its size: room for the line gap of most faces.
const LINE_HEIGHT: f32 = 1.4;
/// The size caption's column and the sample's.
const COLUMNS: [craft::behavior::ColumnWidth; 2] = [craft::behavior::ColumnWidth::Content, craft::behavior::ColumnWidth::fill(1.0).giving_way()];

/// Whether the tab is in the pane for `family`. A tab that isn't ready is absent, not disabled.
pub fn ready(snapshot: &Snapshot, family: &Family) -> bool {
    sample_face(snapshot, family).is_some()
}

/// Fills the tab's body for the family `key`.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = std::sync::Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    let faces: Vec<&FaceRecord> = snapshot.faces_of(family).iter().collect();
    let Some(default) = sample_face(&snapshot, family) else { return };
    let mut face = default;
    Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
        face = super::style_select(ui, words.waterfall_style.clone(), &faces, default, preview);
        features_ui::button(ui, library, words, key, preview);
    });

    let view = &library.view;
    let (inverted, text) = (view.inverted, samples::for_family(&view.sample, family.scripts, &family.own_sample, samples::Pick::of(view)));
    // A feature turned on shows in the ladder even where the text has none of its characters.
    let text = match library.facts.get(&snapshot, face) {
        Facts::Ready(facts) => features_ui::with_samples(text, &preview.features, &facts),
        _ => text.to_owned(),
    };
    let text = text.as_str();
    let loader = library.faces.clone();
    let features: Vec<_> = preview.features.iter().map(|(tag, value)| (*tag, *value)).collect();
    let coords: Vec<_> = preview.coords.iter().map(|(tag, value)| (*tag, *value)).collect();
    let largest = FaceRun::largest_size(ui.ctx());
    let width = ui.available_width();
    Grid::new(&COLUMNS).fill_width().fit(GridFit::Fixed).gap(Gap::Item).show(ui, |ui, _| {
        for size in SIZES.into_iter().filter(|size| *size <= largest) {
            let label = format!("{size}");
            Text::styled(vec![Span::new(label.clone()).tabular()]).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            let name = words.waterfall_line.fill(&[("size", &label), ("text", text)]).to_string();
            let aspect = (width / (size * LINE_HEIGHT)).max(1.0);
            Picture::painter(name, ThumbAspect::from_ratio(aspect), |cx, rect| {
                let style = cx.style_cx();
                let tokens = style.tokens;
                let ink = if inverted {
                    cx.with_draw(|draw| {
                        draw.fill(&PaintShape::Rect(rect, UiTokens::corner(tokens.shape.radius.sm)), style.color(tokens.color.surface.inverse))
                    });
                    style.color(tokens.color.text.on_inverse)
                } else {
                    style.color(tokens.color.text.normal)
                };
                if let Shown::Ready(font) = loader.shown(cx, &snapshot, face) {
                    let sample = Sample { features: &features, coords: &coords, ..Sample::new(text, &font, size, DataColor::new(ink.egui())) };
                    paint_exact(cx, rect, sample, SampleAlign::Start);
                }
            })
            .extent(PictureSize::Fill)
            .show(ui);
        }
    });
}
