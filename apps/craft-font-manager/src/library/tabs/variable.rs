//! The details pane's Variable tab: the axes of a variable style as sliders, its named instances,
//! and a sample drawn with the coordinates. The coordinates live in the preview state, so the
//! other preview tabs show the same in-between style.

use craft::egui::Ui;
use craft::font_manager::axes::{AxisSliders, AxisValues, FontAxis, OpticalSize};
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _};
use craft::ui::display::{Picture, PictureSize};
use craft::ui::display::{Shade, Text};
use craft::ui::list::ThumbAspect;
use craft::ui::pickers::Select;
use craft::ui::style::DataColor;
use craft_font_library::{FaceFlags, FaceRecord, Family, FamilyKey, Snapshot};

use crate::library::faces::{Sample, Shown, paint_wrapped_sample};
use crate::library::facts_cache::Facts;
use crate::library::features_ui;
use crate::library::preview::{Preview, Tag};
use crate::library::{Library, samples};
use crate::prefs::SampleAlign;
use crate::words::LibraryWords;

/// The size of the sample, in points: text drawn only to look at.
const SAMPLE_POINTS: f32 = 36.0;
/// The height of the sample's band, in points.
const SAMPLE_HEIGHT: f32 = 168.0;

/// Whether the tab is in the pane for `family`. A tab that isn't ready is absent, not disabled.
pub fn ready(snapshot: &Snapshot, family: &Family) -> bool {
    variable_faces(snapshot, family).next().is_some()
}

/// The variable faces of `family`.
fn variable_faces<'a>(snapshot: &'a Snapshot, family: &Family) -> impl Iterator<Item = &'a FaceRecord> {
    snapshot.faces_of(family).iter().filter(|face| face.flags.contains(FaceFlags::VARIABLE))
}

/// Takes the values the sliders edited as the preview's coordinates.
fn store(preview: &mut Preview, values: AxisValues) {
    preview.coords = values.into_iter().collect();
}

/// The coordinates of `preview` as the sliders hold them.
fn held(preview: &Preview) -> AxisValues {
    preview.coords.iter().map(|(&tag, &value)| (tag, value)).collect()
}

/// Fills the tab's body for the family `key`.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = std::sync::Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    let faces: Vec<&FaceRecord> = variable_faces(&snapshot, family).collect();
    let at = preview.face.and_then(|id| faces.iter().position(|face| face.id == id)).unwrap_or(0);
    let Some(&face) = faces.get(at) else { return };
    {
        if faces.len() > 1 {
            let mut picked = at;
            let entries: Vec<Entry<usize>> = faces.iter().enumerate().map(|(i, face)| Entry::new(i, face.style.to_string())).collect();
            Select::new(words.variable_style.clone(), Bind::bound(&mut picked), &entries).show(ui);
            if picked != at
                && let Some(chosen) = faces.get(picked)
            {
                preview.face = Some(chosen.id);
            }
        }
        // The popover lists the features of the style this tab shows.
        preview.face.get_or_insert(face.id);
        features_ui::button(ui, library, words, key, preview);
        match library.facts.get(&snapshot, face) {
            Facts::Loading => {
                Text::new(words.variable_loading.clone()).shade(Shade::Muted).show(ui);
            }
            Facts::Unavailable => {
                Text::new(words.variable_unavailable.clone()).shade(Shade::Muted).show(ui);
            }
            Facts::Ready(facts) => {
                axes(ui, words, face, &facts.axes, &facts.instances, preview);
                sample(ui, library, words, &snapshot, family, face, preview);
            }
        }
    }
}

/// The instance list, the sliders and Reset.
fn axes(
    ui: &mut Ui,
    words: &LibraryWords,
    face: &FaceRecord,
    axes: &[FontAxis],
    instances: &[craft::font_manager::axes::NamedInstance],
    preview: &mut Preview,
) {
    let mut values = held(preview);
    let output = AxisSliders::new(words.variable_axes.clone(), axes, Bind::bound(&mut values))
        .instances(instances)
        .weight(f32::from(face.weight))
        .italic(face.flags.contains(FaceFlags::ITALIC))
        .optical_size(OpticalSize::Slider)
        .edit_target(face.id.0)
        .show(ui);
    let _ = output;
    if values != held(preview) {
        store(preview, values);
    }
    let clear = Button::new(words.variable_reset.clone()).enabled(!preview.coords.is_empty()).show(ui);
    if clear.clicked() {
        preview.coords.clear();
    }
}

/// The family's sample in the face with the preview's coordinates.
fn sample(ui: &mut Ui, library: &Library, words: &LibraryWords, snapshot: &Snapshot, family: &Family, face: &FaceRecord, preview: &Preview) {
    let scripts = snapshot.faces_of(family).iter().fold(0, |all, face| all | face.scripts);
    let text = preview
        .tester_text
        .clone()
        .unwrap_or_else(|| samples::for_family(&library.view.sample, scripts, &family.own_sample, samples::Pick::of(&library.view)).to_owned());
    let coords: Vec<(Tag, f32)> = preview.coords.iter().map(|(&tag, &value)| (tag, value)).collect();
    let features: Vec<(Tag, u32)> = preview.features.iter().map(|(&tag, &value)| (tag, value)).collect();
    let loader = library.faces.clone();
    let aspect = (ui.available_width() / SAMPLE_HEIGHT).max(1.0);
    Picture::painter(words.variable_sample.clone(), ThumbAspect::from_ratio(aspect), |cx, rect| {
        if let Shown::Ready(font) = loader.shown(cx, snapshot, face) {
            let sample = Sample { features: &features, coords: &coords, ..Sample::new(&text, &font, SAMPLE_POINTS, DataColor::new(cx.ink())) };
            paint_wrapped_sample(cx, rect, sample, SampleAlign::Start);
        }
    })
    .extent(PictureSize::Fill)
    .show(ui);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_pick_sets_every_axis() {
        let mut preview = Preview::default();
        preview.coords.insert(*b"wght", 300.0);
        // What the sliders hand back when a named instance is picked: every axis.
        store(&mut preview, vec![(*b"wght", 700.0), (*b"wdth", 75.0), (*b"opsz", 14.0)]);
        assert_eq!(preview.coords.get(b"wght"), Some(&700.0));
        assert_eq!(preview.coords.get(b"wdth"), Some(&75.0));
        assert_eq!(preview.coords.get(b"opsz"), Some(&14.0));
    }
}
