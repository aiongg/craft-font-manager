//! What the details pane's preview tabs share for the family they show: the style chosen, the
//! variation coordinates, the enabled OpenType features and the tester's text. It lives in the
//! session, is not saved, and starts over when the pane shows another family.

use std::collections::BTreeMap;

use craft_font_library::{FaceId, FamilyKey};

/// A four-byte OpenType tag, such as an axis (`wght`) or a feature (`liga`).
pub type Tag = [u8; 4];

/// The preview choices for one family.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    /// The family the choices are for.
    family: Option<FamilyKey>,
    /// The style shown; none until the user picks one, which shows the family's sample face.
    pub face: Option<FaceId>,
    /// The variation coordinate of each axis the user moved.
    pub coords: BTreeMap<Tag, f32>,
    /// The features turned on, each with its value (1 for on).
    pub features: BTreeMap<Tag, u32>,
    /// The tester's text; none shows the family's sample text.
    pub tester_text: Option<String>,
}

impl Preview {
    /// Makes the state the family's: it is reset when `family` is not the one it was for.
    pub fn of(&mut self, family: &FamilyKey) -> &mut Preview {
        if self.family.as_ref() != Some(family) {
            *self = Preview { family: Some(family.clone()), ..Preview::default() };
        }
        self
    }
}
