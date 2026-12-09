//! The details pane's Features tab: a live sample of the text with every feature ticked, and under
//! it the OpenType features of the shown style, grouped, each a checkbox with a sample of what it
//! changes. The choices are the preview state's, so the other preview tabs' samples show them. The
//! style, the sample's choices and the live sample stay in view while the features scroll.

use std::sync::Arc;

use craft::egui::Ui;
use craft::ui::choice::{Checkbox, Segmented};
use craft::ui::contract::{Bind, Entry, Gap, Props as _, Scroll, Show as _, ShowContainer as _};
use craft::ui::layout_components::{Row, Stack};
use craft_font_library::{FaceRecord, Family, FamilyKey, Snapshot};

use crate::library::Library;
use crate::library::faces::sample_face;
use crate::library::facts_cache::Facts;
use crate::library::features_ui::{self, SampleFaces};
use crate::library::preview::Preview;
use crate::prefs::FeatureSample;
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

/// The least share of the pane's visible height the tab fills under the pane's header; with less
/// room it takes the whole visible height and the pane scrolls the header away.
const ROOM_SHARE: f32 = 0.5;

/// Fills the tab's body for the family `key`. The pane's body scrolls and so offers unbounded
/// height; the tab takes the rest of the pane's visible height, so its list scrolls on its own
/// under the live sample.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let visible = ui.clip_rect().height();
    let room = visible - (ui.cursor().top() - ui.min_rect().top());
    let height = if room >= visible * ROOM_SHARE { room } else { visible };
    Stack::new().fill_width().room_height(height).show(ui, |ui, _| body(ui, library, words, key, preview));
}

fn body(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    let faces: Vec<&FaceRecord> = snapshot.faces_of(family).iter().collect();
    let Some(default) = sample_face(&snapshot, family) else { return };
    let saved = library.settings.lock().get().features.clone();
    let mut prefs = saved.clone();
    let mut face = default;
    Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
        face = super::style_select(ui, words.waterfall_style.clone(), &faces, default, preview);
        // The list is the shown style's.
        preview.face.get_or_insert(face.id);
        let sources =
            [Entry::new(FeatureSample::Text, words.features_your_text.clone()), Entry::new(FeatureSample::Examples, words.features_examples.clone())];
        Segmented::new(words.features_sample.clone(), Bind::bound(&mut prefs.sample), &sources).show(ui);
        Checkbox::new(Bind::bound(&mut prefs.show_default)).label(words.features_show_default.clone()).show(ui);
    });
    if prefs != saved {
        library.settings.lock().update(|all| all.features = prefs.clone());
    }

    let facts = match library.facts.get(&snapshot, face) {
        Facts::Ready(facts) => Some(facts),
        _ => None,
    };
    let list = facts.as_ref().map(|facts| features_ui::entries(face.id, facts)).unwrap_or_default();
    let always = facts.as_ref().map(|facts| features_ui::always_on(face.id, facts)).unwrap_or_default();
    // Typed text shows each ticked feature it has characters for; the font's examples of the
    // others follow it.
    let typed = &library.view.sample;
    let text = match (prefs.sample, &facts) {
        (FeatureSample::Text, Some(facts)) if !typed.is_empty() => features_ui::with_samples(typed, &preview.features, facts),
        (FeatureSample::Text, None) if !typed.is_empty() => typed.clone(),
        _ => features_ui::examples(&list, &preview.features),
    };
    let sample_faces = SampleFaces { snapshot: &snapshot, loader: &library.faces };
    if !text.is_empty() {
        features_ui::live_sample(ui, &text, face.id, &preview.features, prefs.show_default, &sample_faces);
    }
    Stack::new()
        .fill()
        .gap(Gap::Item)
        .scroll(Scroll::vertical())
        .show(ui, |ui, _| features_ui::tab_body(ui, words, &list, &always, &mut preview.features, &sample_faces));
}
