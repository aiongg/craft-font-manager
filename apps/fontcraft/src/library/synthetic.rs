//! A debug build's stand-in for a large library, for checking how the views scale: with
//! `FONTCRAFT_SYNTHETIC_FACES=<n>` the library's faces are repeated, under new ids and
//! numbered family names, until it holds about `n` faces. The copies point at the real files, so
//! their samples load.

use std::sync::Arc;

use craft_font_library::{FaceId, FileEntry, Snapshot};

/// The environment variable that asks for the stand-in.
const VARIABLE: &str = "FONTCRAFT_SYNTHETIC_FACES";

/// An odd constant that spreads the round number over every bit of a copy's id.
const MIX: u128 = 0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835;

/// The widened library, for the snapshot generation it was built from.
pub struct Synthetic {
    /// The number of faces asked for.
    wanted: Option<usize>,
    built: Option<(u64, Arc<Snapshot>)>,
}

impl Synthetic {
    /// The stand-in the environment asks for, if any.
    pub fn from_env() -> Self {
        Synthetic { wanted: std::env::var(VARIABLE).ok().and_then(|n| n.parse().ok()), built: None }
    }

    /// `snapshot` widened to the asked number of faces, or `snapshot` itself when none is asked
    /// for or it has no faces. Built once per generation.
    pub fn widen(&mut self, snapshot: &Arc<Snapshot>) -> Arc<Snapshot> {
        let Some(wanted) = self.wanted else { return Arc::clone(snapshot) };
        if snapshot.faces.is_empty() {
            return Arc::clone(snapshot);
        }
        if let Some((generation, built)) = &self.built
            && *generation == snapshot.generation
        {
            return Arc::clone(built);
        }
        let mut files: Vec<Arc<FileEntry>> = snapshot.files.clone();
        let per_round = snapshot.faces.len().max(1);
        for round in 1..=wanted.div_ceil(per_round) {
            for file in &snapshot.files {
                let mut copy = FileEntry::clone(file);
                for face in &mut copy.faces {
                    face.id = FaceId(face.id.0 ^ (round as u128).wrapping_mul(MIX));
                    face.family = format!("{} {round}", face.family);
                }
                files.push(Arc::new(copy));
            }
        }
        let built = Arc::new(Snapshot::build_with(
            snapshot.generation,
            &snapshot.roots,
            Arc::clone(&snapshot.installed),
            files,
            Arc::clone(&snapshot.choices),
            snapshot.grouping,
        ));
        self.built = Some((snapshot.generation, Arc::clone(&built)));
        built
    }
}
