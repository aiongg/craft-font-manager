//! The marks index: per-face bits and per-entry member sets, rebuilt when the revision changes.

use std::collections::{HashMap, HashSet};

use super::data::LibraryData;
use super::ids::MarkId;
use crate::FaceId;

/// Bit 0 of a face's marks.
pub const FAVOURITE_BIT: u64 = 1;

/// The most collections and tags that get a bit; later ones are found through `members`.
pub const BITS: usize = 63;

/// Which faces are favourites and which collections and tags hold them.
#[derive(Debug, Default)]
pub struct MarksIndex {
    revision: u64,
    bits: HashMap<FaceId, u64>,
    bit_of: HashMap<MarkId, u32>,
    members: HashMap<MarkId, HashSet<FaceId>>,
    favourites: HashSet<FaceId>,
}

impl MarksIndex {
    pub(super) fn build(data: &LibraryData, revision: u64) -> Self {
        let mut index = Self { revision, ..Self::default() };
        for face in &data.favourites {
            index.favourites.insert(*face);
            *index.bits.entry(*face).or_default() |= FAVOURITE_BIT;
        }
        let groups = data.collections.iter().map(|c| (c.id, &c.members)).chain(data.tags.iter().map(|t| (t.id, &t.members)));
        for (n, (id, members)) in groups.enumerate() {
            let bit = (n < BITS).then(|| n as u32 + 1);
            if let Some(bit) = bit {
                index.bit_of.insert(id, bit);
            }
            let set = index.members.entry(id).or_default();
            for face in members {
                set.insert(*face);
                if let Some(bit) = bit {
                    *index.bits.entry(*face).or_default() |= 1 << bit;
                }
            }
        }
        index
    }

    /// The store revision this index was built from.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_favourite(&self, face: FaceId) -> bool {
        self.favourites.contains(&face)
    }

    /// Bit 0 is the favourite mark; bits 1 to 63 are the first 63 collections, then tags, in
    /// list order. Zero when the face has no marks.
    pub fn marks_of(&self, face: FaceId) -> u64 {
        self.bits.get(&face).copied().unwrap_or(0)
    }

    /// The bit of a collection or tag in `marks_of`, if it has one.
    pub fn bit_of(&self, id: MarkId) -> Option<u32> {
        self.bit_of.get(&id).copied()
    }

    /// The faces in a collection or tag; `None` for an unknown id.
    pub fn members(&self, id: MarkId) -> Option<&HashSet<FaceId>> {
        self.members.get(&id)
    }

    pub fn favourites(&self) -> &HashSet<FaceId> {
        &self.favourites
    }
}
