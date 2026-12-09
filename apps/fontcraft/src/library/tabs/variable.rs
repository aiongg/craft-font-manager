//! The details pane's Variable tab: a sample at the axis values on top; the axes of a variable style
//! as sliders under its named instances; the sample at the defaults and at the values side by side,
//! beside the axes when there is room; and the CSS for the values at the end. The values live in
//! the preview state, so the other preview tabs show the same in-between style.

use std::collections::BTreeMap;
use std::sync::Arc;

use craft::egui::Ui;
use craft::font_manager::axes::{AxisSliders, AxisValues, FontAxis, NamedInstance, OpticalSize};
use craft::ui::contract::{Bind, Entry, Gap, Props as _, Scroll, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::Stack;
use craft::ui::runtime::env::{Env, Label};
use craft::ui::style::TypeRole;
use craft_font_library::{FaceFlags, FaceRecord, Family, FamilyKey, Snapshot};

use super::panel::{self, Drawn, Look};
use crate::library::faces::sample_face;
use crate::library::facts_cache::Facts;
use crate::library::features_ui::SampleFaces;
use crate::library::preview::{Preview, Tag};
use crate::library::{Action, Library, samples};
use crate::prefs::{VariablePrefs, VariableSample};
use crate::words::LibraryWords;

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

/// Whether the sliders show `axis`: not hidden, with a range to slide over.
fn listed(axis: &FontAxis) -> bool {
    !axis.hidden && axis.min.is_finite() && axis.max.is_finite() && axis.min < axis.max
}

/// The axes whose value in `coords` differs from their default, in the font's order, each with
/// that value.
fn changed(axes: &[FontAxis], coords: &BTreeMap<Tag, f32>) -> Vec<(Tag, f32)> {
    axes.iter()
        .filter_map(|axis| coords.get(&axis.tag).map(|&value| (axis, value)))
        .filter(|(axis, value)| (value - axis.default).abs() >= 0.005)
        .map(|(axis, value)| (axis.tag, value))
        .collect()
}

/// The `font-variation-settings` value of `changed`: `normal` when no axis differs from its
/// default.
fn css(changed: &[(Tag, f32)]) -> String {
    let set: Vec<String> =
        changed.iter().map(|&(tag, value)| format!("\"{}\" {}", String::from_utf8_lossy(&tag), (value * 100.0).round() / 100.0)).collect();
    if set.is_empty() { "normal".to_owned() } else { set.join(", ") }
}

/// What the tab's cards draw with.
struct Shown<'a> {
    words: &'a LibraryWords,
    drawn: Drawn<'a>,
    axes: &'a [FontAxis],
    /// The OpenType features the preview has on, which every sample applies.
    features: Vec<(Tag, u32)>,
}

/// Fills the tab's body for the family `key`. The details pane gives the tab a fixed room, so in
/// two columns the axes and the samples beside them scroll on their own.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    let faces: Vec<&FaceRecord> = variable_faces(&snapshot, family).collect();
    // The family's sample face when it is variable, as the other preview tabs start with it.
    let variable_sample = sample_face(&snapshot, family).filter(|face| face.flags.contains(FaceFlags::VARIABLE));
    let Some(default) = variable_sample.or_else(|| faces.first().copied()) else { return };
    let face = super::shown_face(&faces, default, preview);
    // The applied line names the features of the style this tab shows.
    preview.face.get_or_insert(face.id);
    let facts = match library.facts.get(&snapshot, face) {
        Facts::Loading => {
            Text::new(words.variable_loading.clone()).shade(Shade::Muted).show(ui);
            return;
        }
        Facts::Unavailable => {
            Text::new(words.variable_unavailable.clone()).shade(Shade::Muted).show(ui);
            return;
        }
        Facts::Ready(facts) => facts,
    };

    let saved = library.settings.lock().get().variable.clone();
    let mut prefs = saved.clone();
    let scripts = snapshot.faces_of(family).iter().fold(0, |all, face| all | face.scripts);
    let typed = match prefs.sample {
        VariableSample::Sample => "",
        VariableSample::Text => library.view.sample.as_str(),
    };
    let text = samples::for_family(typed, scripts, &family.own_sample, samples::Pick::of(&library.view)).to_owned();
    let shown = Shown {
        words,
        drawn: Drawn { faces: SampleFaces { snapshot: &snapshot, loader: &library.faces }, face: face.id, text: &text },
        axes: &facts.axes,
        features: preview.features.iter().map(|(&tag, &value)| (tag, value)).collect(),
    };
    let count = facts.axes.iter().filter(|axis| listed(axis)).count() as u64;
    let title = words.variable_count.text(count, &Env::of(ui).format().integer(count));
    let title = Label::from(craft::i18n::WordTemplate::new(title).fill(&[("family", &family.name)]));
    let mut copy = None;
    // A family with several variable files (such as upright and italic), each with its own axes,
    // picks the file beside the sample's choices.
    let mut picked = preview.face;
    let mut style = |ui: &mut Ui| {
        if faces.len() > 1 {
            let mut choice = Preview::default();
            choice.face = picked;
            picked = Some(super::style_select(ui, words.variable_style.clone(), &faces, default, &mut choice).id);
        }
    };
    panel::tab(
        ui,
        &mut (&mut *preview, &mut prefs),
        |ui, (preview, prefs)| sample_card(ui, &shown, prefs, &preview.coords, &mut style),
        |ui, (preview, _), sizing| {
            // In two columns the axes scroll on their own; a narrow tab scrolls as a whole.
            let stack = Stack::new().sizing(sizing).gap(Gap::Item);
            let stack = if sizing == Sizing::Fill { stack.scroll(Scroll::vertical()) } else { stack };
            stack.show(ui, |ui, _| {
                Text::new(title.clone()).role(TypeRole::Heading).show(ui);
                sliders(ui, words, face, &facts.axes, &facts.instances, preview);
            });
        },
        |ui, (preview, prefs)| panel::card(ui, |ui| default_and_current(ui, &shown, &preview.coords, panel::small(prefs.size))),
        |ui, (preview, _)| copy = css_bar(ui, &shown, &mut preview.coords),
    );

    preview.face = picked;
    if prefs != saved {
        library.settings.lock().update(|all| all.variable = prefs.clone());
    }
    if let Some(css) = copy {
        library.ask(Action::CopyText(css));
    }
}

/// The instance picker and a slider with its number field for each listed axis, editing the
/// preview's coordinates.
fn sliders(ui: &mut Ui, words: &LibraryWords, face: &FaceRecord, axes: &[FontAxis], instances: &[NamedInstance], preview: &mut Preview) {
    let mut values = held(preview);
    AxisSliders::new(words.variable_axes.clone(), axes, Bind::bound(&mut values))
        .instances(instances)
        .optical_size(OpticalSize::Slider)
        .edit_target(face.id.0)
        .show(ui);
    if values != held(preview) {
        store(preview, values);
    }
}

/// The sample card: the sample's choices, and the sample at the values of `coords`, as tall as
/// its text. `style` draws the file picker.
fn sample_card(ui: &mut Ui, shown: &Shown<'_>, prefs: &mut VariablePrefs, coords: &BTreeMap<Tag, f32>, style: &mut impl FnMut(&mut Ui)) {
    let words = shown.words;
    panel::card(ui, |ui| {
        let sources = [
            Entry::new(VariableSample::Sample, words.variable_sample_text.clone()),
            Entry::new(VariableSample::Text, words.features_your_text.clone()),
        ];
        panel::controls(ui, words, &sources, &mut prefs.sample, &mut prefs.size, style);
        let current: Vec<(Tag, f32)> = coords.iter().map(|(&tag, &value)| (tag, value)).collect();
        panel::sample(ui, &shown.drawn, Look { features: &shown.features, coords: &current }, prefs.size);
    });
}

/// The sample at `points` at the axes' defaults and at the values of `coords`, side by side.
fn default_and_current(ui: &mut Ui, shown: &Shown<'_>, coords: &BTreeMap<Tag, f32>, points: f32) {
    let defaults: Vec<(Tag, f32)> = shown.axes.iter().map(|axis| (axis.tag, axis.default)).collect();
    let current: Vec<(Tag, f32)> = coords.iter().map(|(&tag, &value)| (tag, value)).collect();
    let words = shown.words;
    panel::pair(
        ui,
        &shown.drawn,
        points,
        [
            (words.variable_default.as_str().to_owned(), Look { features: &shown.features, coords: &defaults }),
            (words.variable_current.as_str().to_owned(), Look { features: &shown.features, coords: &current }),
        ],
    );
}

/// The CSS bar for the values of `coords`. Returns the declaration when Copy CSS was pressed.
fn css_bar(ui: &mut Ui, shown: &Shown<'_>, coords: &mut BTreeMap<Tag, f32>) -> Option<String> {
    let changed = changed(shown.axes, coords);
    let declaration = format!("font-variation-settings: {};", css(&changed));
    let press = panel::css_bar(ui, shown.words, shown.words.variable_css.clone(), &declaration, !changed.is_empty());
    if press.reset {
        coords.clear();
    }
    press.copy.then_some(declaration)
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
