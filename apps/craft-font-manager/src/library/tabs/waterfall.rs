//! The details pane's Waterfall tab.

use craft::egui::Ui;
use craft_font_library::{Family, FamilyKey, Snapshot};

use crate::library::Library;
use crate::library::preview::Preview;
use crate::words::LibraryWords;

/// Whether the tab is in the pane for `family`. A tab that isn't ready is absent, not disabled.
pub fn ready(_snapshot: &Snapshot, _family: &Family) -> bool {
    false
}

/// Fills the tab's body for the family `key`.
pub fn show(_ui: &mut Ui, _library: &mut Library, _words: &LibraryWords, _key: &FamilyKey, _preview: &mut Preview) {}
