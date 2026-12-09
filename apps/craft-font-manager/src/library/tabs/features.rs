//! The details pane's Features tab: the OpenType features of the shown style, grouped, each a
//! checkbox with a sample of what it changes. The choices are the preview state's, so the other
//! preview tabs' samples show them.

use craft::egui::Ui;
use craft::ui::contract::{Gap, ShowContainer as _};
use craft::ui::layout_components::{Row, Stack};
use craft_font_library::{FaceRecord, Family, FamilyKey, Snapshot};

use crate::library::Library;
use crate::library::faces::sample_face;
use crate::library::facts_cache::Facts;
use crate::library::features_ui::{self, SampleFaces};
use crate::library::preview::Preview;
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

/// Fills the tab's body for the family `key`.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = std::sync::Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    let faces: Vec<&FaceRecord> = snapshot.faces_of(family).iter().collect();
    let Some(default) = sample_face(&snapshot, family) else { return };
    Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
        let face = super::style_select(ui, words.waterfall_style.clone(), &faces, default, preview);
        // The list is the shown style's.
        preview.face.get_or_insert(face.id);
    });
    let list = features_ui::face_entries(library, key, preview);
    let sample_faces = SampleFaces { snapshot: &snapshot, loader: &library.faces };
    Stack::new().gap(Gap::Item).show(ui, |ui, _| features_ui::tab_body(ui, words, &list, &mut preview.features, &sample_faces));
}
