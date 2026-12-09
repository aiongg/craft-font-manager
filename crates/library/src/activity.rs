//! What the query engine and the window know of font activation: each family's faces counted by
//! where they stand. The activation engine owns the states; this crate only reads a summary of
//! them, so it doesn't depend on the engine.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::face::FamilyKey;
use crate::id::FaceId;
use crate::snapshot::Snapshot;

/// The last revision given to an index in this process.
static REVISION: AtomicU64 = AtomicU64::new(0);

/// Where one face stands, as far as views, smart filters and badges tell apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FaceActivity {
    /// Not wanted, not registered.
    #[default]
    Inactive,
    /// A change of it waits in the engine.
    Pending,
    /// Wanted and registered.
    Active,
    /// Registered because another face of its file is wanted.
    Implied,
    /// The same face is installed in the system.
    Installed,
    /// Wanted, and its file can't be reached.
    Waiting,
    /// Held back: a face of its file would shadow a font of the system.
    Conflict,
    /// Held back: its file is damaged.
    Damaged,
    /// The system refused it.
    Failed,
    /// This system can't register its file.
    Unsupported,
}

/// A family's faces, counted by where they stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FamilyActivity {
    /// Every face of the family.
    pub faces: u32,
    /// [`FaceActivity::Active`].
    pub active: u32,
    /// [`FaceActivity::Implied`].
    pub implied: u32,
    /// [`FaceActivity::Pending`].
    pub pending: u32,
    /// [`FaceActivity::Installed`].
    pub installed: u32,
    /// [`FaceActivity::Waiting`].
    pub waiting: u32,
    /// [`FaceActivity::Conflict`].
    pub conflict: u32,
    /// [`FaceActivity::Damaged`].
    pub damaged: u32,
    /// [`FaceActivity::Failed`].
    pub failed: u32,
    /// [`FaceActivity::Unsupported`].
    pub unsupported: u32,
}

impl FamilyActivity {
    fn add(&mut self, face: FaceActivity) {
        self.faces += 1;
        let count = match face {
            FaceActivity::Inactive => return,
            FaceActivity::Pending => &mut self.pending,
            FaceActivity::Active => &mut self.active,
            FaceActivity::Implied => &mut self.implied,
            FaceActivity::Installed => &mut self.installed,
            FaceActivity::Waiting => &mut self.waiting,
            FaceActivity::Conflict => &mut self.conflict,
            FaceActivity::Damaged => &mut self.damaged,
            FaceActivity::Failed => &mut self.failed,
            FaceActivity::Unsupported => &mut self.unsupported,
        };
        *count += 1;
    }

    /// The faces registered: active or implied.
    pub fn on(&self) -> u32 {
        self.active + self.implied
    }

    /// The faces activation can change: not installed, and in a file this system can register.
    pub fn activatable(&self) -> u32 {
        self.faces.saturating_sub(self.installed + self.unsupported)
    }

    /// The wanted faces that are not registered: waiting, held back or refused.
    pub fn troubled(&self) -> u32 {
        self.waiting + self.conflict + self.damaged + self.failed
    }

    /// Some face is registered.
    pub fn is_active(&self) -> bool {
        self.on() > 0
    }

    /// Some face is registered and some face that could be is not.
    pub fn is_partly_active(&self) -> bool {
        self.is_active() && self.on() < self.activatable()
    }

    /// No face is registered, and not every face is installed.
    pub fn is_inactive(&self) -> bool {
        !self.is_active() && self.installed < self.faces
    }

    /// Some wanted face is waiting, held back or refused.
    pub fn needs_attention(&self) -> bool {
        self.troubled() > 0
    }

    /// Every face activation can change is registered or wanted, so a toggle deactivates.
    pub fn all_wanted(&self) -> bool {
        let activatable = self.activatable();
        activatable > 0 && self.on() + self.pending + self.troubled() >= activatable
    }
}

/// The [`FamilyActivity`] of every family of one snapshot, under a revision that changes with
/// each index made.
#[derive(Clone, Debug, Default)]
pub struct ActivationIndex {
    revision: u64,
    generation: u64,
    families: Vec<FamilyActivity>,
}

impl ActivationIndex {
    /// The index of `snapshot`, with each face's state from `state`. A face with no copy in the
    /// library is [`FaceActivity::Installed`]: activation never changes it.
    pub fn build(snapshot: &Snapshot, state: impl Fn(FaceId) -> FaceActivity) -> ActivationIndex {
        let families = snapshot
            .families
            .iter()
            .map(|family| {
                let mut counts = FamilyActivity::default();
                for face in snapshot.faces_of(family) {
                    counts.add(if face.in_library() { state(face.id) } else { FaceActivity::Installed });
                }
                counts
            })
            .collect();
        ActivationIndex { revision: REVISION.fetch_add(1, Ordering::Relaxed) + 1, generation: snapshot.generation, families }
    }

    /// Changes with each index made; 0 for the empty one.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The generation of the snapshot it was made from.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The family at `index` in [`Snapshot::families`] of `snapshot`; when the index belongs to
    /// another generation, its library faces are inactive and the others installed.
    pub fn family(&self, snapshot: &Snapshot, index: u32) -> FamilyActivity {
        if snapshot.generation != self.generation {
            let mut counts = FamilyActivity::default();
            for face in snapshot.families.get(index as usize).map(|f| snapshot.faces_of(f)).unwrap_or_default() {
                counts.add(if face.in_library() { FaceActivity::Inactive } else { FaceActivity::Installed });
            }
            return counts;
        }
        self.families.get(index as usize).copied().unwrap_or_default()
    }

    /// The family `key` of `snapshot`.
    pub fn of(&self, snapshot: &Snapshot, key: &FamilyKey) -> FamilyActivity {
        let index = snapshot.families.binary_search_by(|f| f.key.cmp(key)).ok();
        index.map_or_else(FamilyActivity::default, |i| self.family(snapshot, i as u32))
    }
}
