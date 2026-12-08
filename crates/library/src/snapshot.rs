//! The library at one moment: every face once, with all its copies, grouped in families.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::face::{FaceCopy, FaceFlags, FaceRecord, FamilyKey, ScannedFace, fold};
use crate::id::FaceId;
use crate::scan::FileEntry;
use crate::traits::{Traits, family_tags};

/// The faces whose family names fold to one [`FamilyKey`].
#[derive(Clone, Debug)]
pub struct Family {
    /// The folded name.
    pub key: FamilyKey,
    /// The name to show, from its first face.
    pub name: Arc<str>,
    /// Its faces in [`Snapshot::faces`], by weight, width, slant and style.
    pub faces: Range<u32>,
    /// It holds more than one version of a face ([`FaceFlags::VERSIONS`]).
    pub versions: bool,
    /// The automatic tags of its analyzed faces ([`family_tags`]).
    pub auto_tags: u32,
    /// The scripts any of its analyzed faces covers.
    pub scripts: u128,
    /// The own-character sample of its first face that has one ([`Traits::own_sample`]); empty when none.
    pub own_sample: Arc<str>,
}

/// A face whose file changed under it: the same path, index and PostScript name now has a new id.
/// The user's marks on `old` move to `new`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct Replaced {
    /// The id the face had.
    pub old: FaceId,
    /// The id it has now.
    pub new: FaceId,
}

/// The library at one moment, built from scratch from the scanned files. Plain data: share it as
/// an `Arc` and build a new one on every change.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// Counts up with each snapshot a library publishes.
    pub generation: u64,
    /// The library's folders in the user's order, which decides each face's preferred copy.
    pub roots: Vec<PathBuf>,
    /// The scanned files, by path.
    pub files: Vec<Arc<FileEntry>>,
    /// Every face once, grouped by family ([`Family::faces`]).
    pub faces: Vec<FaceRecord>,
    /// Every copy of every face ([`FaceRecord::copies_start`]).
    pub copies: Vec<FaceCopy>,
    /// The families by key.
    pub families: Vec<Family>,
    by_id: HashMap<FaceId, u32>,
}

impl Snapshot {
    /// The library of `files` found in `roots`. A face's preferred copy is in the first of `roots`
    /// that holds one, then at the shortest path.
    pub fn build(generation: u64, roots: &[PathBuf], files: impl IntoIterator<Item = Arc<FileEntry>>) -> Snapshot {
        let mut files: Vec<Arc<FileEntry>> = files.into_iter().collect();
        files.sort_by(|a, b| a.key.path.cmp(&b.key.path));
        let root_of = |path: &Path| roots.iter().position(|r| path.starts_with(r)).unwrap_or(roots.len());

        let mut groups: HashMap<FaceId, Vec<FaceCopy>> = HashMap::new();
        for (file, entry) in (0u32..).zip(&files) {
            for (face, scanned) in (0u32..).zip(&entry.faces) {
                groups.entry(scanned.id).or_default().push(FaceCopy { file, face });
            }
        }
        let scanned = |c: &FaceCopy| -> Option<(&FileEntry, &ScannedFace)> {
            let entry = files.get(c.file as usize)?;
            Some((&**entry, entry.faces.get(c.face as usize)?))
        };

        // Each face with its copies, preferred first, and what sorts it into its family.
        struct Draft<'a> {
            id: FaceId,
            copies: Vec<FaceCopy>,
            face: &'a ScannedFace,
            /// The traits of the first copy that has them.
            traits: Option<Traits>,
            family: String,
        }
        let mut drafts: Vec<Draft<'_>> = groups
            .into_iter()
            .filter_map(|(id, mut copies)| {
                copies.sort_by_cached_key(|c| {
                    let path = files.get(c.file as usize).map(|f| f.key.path.as_path()).unwrap_or(Path::new(""));
                    (root_of(path), path.as_os_str().len(), path.to_path_buf(), c.face)
                });
                let face = scanned(copies.first()?)?.1;
                let traits = copies.iter().find_map(|c| scanned(c)?.1.traits.clone());
                Some(Draft { id, copies, face, traits, family: fold(&face.family) })
            })
            .collect();
        drafts.sort_by(|a, b| {
            let italic = |d: &Draft<'_>| d.face.flags.contains(FaceFlags::ITALIC);
            a.family
                .cmp(&b.family)
                .then(a.face.weight.total_cmp(&b.face.weight))
                .then(a.face.width.total_cmp(&b.face.width))
                .then(italic(a).cmp(&italic(b)))
                .then(a.face.style.cmp(&b.face.style))
                .then(a.id.cmp(&b.id))
        });

        let mut strings: HashSet<Arc<str>> = HashSet::new();
        let mut intern = |s: &str| -> Arc<str> {
            if let Some(held) = strings.get(s) {
                return Arc::clone(held);
            }
            let held: Arc<str> = s.into();
            strings.insert(Arc::clone(&held));
            held
        };
        let mut snapshot = Snapshot { generation, roots: roots.to_vec(), ..Snapshot::default() };
        for draft in &drafts {
            let at = u32::try_from(snapshot.faces.len()).unwrap_or(u32::MAX);
            if snapshot.families.last().is_none_or(|f| *f.key.0 != *draft.family) {
                let key = FamilyKey(intern(&draft.family));
                snapshot.families.push(Family {
                    key,
                    name: intern(&draft.face.family),
                    faces: at..at,
                    versions: false,
                    auto_tags: 0,
                    scripts: 0,
                    own_sample: intern(""),
                });
            }
            let family = u32::try_from(snapshot.families.len() - 1).unwrap_or(u32::MAX);
            if let Some(f) = snapshot.families.last_mut() {
                f.faces.end = at + 1;
            }
            snapshot.by_id.insert(draft.id, at);
            snapshot.faces.push(FaceRecord {
                id: draft.id,
                scripts: draft.traits.as_ref().map_or(0, |t| t.scripts),
                style: intern(&draft.face.style),
                family,
                copies_start: u32::try_from(snapshot.copies.len()).unwrap_or(u32::MAX),
                copies_len: u32::try_from(draft.copies.len()).unwrap_or(u32::MAX),
                auto_tags: draft.traits.as_ref().map_or(0, |t| t.auto_tags),
                added_day: 0,
                weight: draft.face.weight.round().clamp(1.0, 1000.0) as u16,
                width: (draft.face.width * 10.0).round().clamp(0.0, f32::from(u16::MAX)) as u16,
                flags: draft.face.flags,
            });
            snapshot.copies.extend_from_slice(&draft.copies);
        }

        // Two faces of a family that a document would name alike are versions of one face.
        for family in &mut snapshot.families {
            let mut names: HashMap<String, u32> = HashMap::new();
            let members = drafts.get(family.faces.start as usize..family.faces.end as usize).unwrap_or_default();
            let traits: Vec<Traits> = members.iter().filter_map(|d| d.traits.clone()).collect();
            family.auto_tags = family_tags(&traits);
            family.scripts = traits.iter().fold(0, |scripts, t| scripts | t.scripts);
            if let Some(sample) = traits.iter().map(|t| &t.own_sample).find(|s| !s.is_empty()) {
                family.own_sample = Arc::from(sample.as_str());
            }
            for (at, draft) in family.faces.clone().zip(members) {
                let name = draft.face.postscript_name.as_deref().map_or_else(|| format!(" {}", fold(&draft.face.style)), fold);
                if let Some(&other) = names.get(&name) {
                    for i in [other, at] {
                        if let Some(face) = snapshot.faces.get_mut(i as usize) {
                            face.flags = face.flags.with(FaceFlags::VERSIONS, true);
                        }
                    }
                    family.versions = true;
                } else {
                    names.insert(name, at);
                }
            }
        }
        snapshot.files = files;
        snapshot
    }

    /// The face with id `id`.
    pub fn face(&self, id: FaceId) -> Option<&FaceRecord> {
        self.by_id.get(&id).and_then(|&i| self.faces.get(i as usize))
    }

    /// The family with key `key`.
    pub fn family(&self, key: &FamilyKey) -> Option<&Family> {
        self.families.binary_search_by(|f| f.key.cmp(key)).ok().and_then(|i| self.families.get(i))
    }

    /// The family `face` belongs to.
    pub fn family_of(&self, face: &FaceRecord) -> Option<&Family> {
        self.families.get(face.family as usize)
    }

    /// The faces of `family`.
    pub fn faces_of(&self, family: &Family) -> &[FaceRecord] {
        self.faces.get(family.faces.start as usize..family.faces.end as usize).unwrap_or_default()
    }

    /// Every copy of `face`, the preferred one first.
    pub fn copies(&self, face: &FaceRecord) -> &[FaceCopy] {
        let start = face.copies_start as usize;
        self.copies.get(start..start + face.copies_len as usize).unwrap_or_default()
    }

    /// The file and the face as scanned that `copy` points at.
    pub fn scanned(&self, copy: FaceCopy) -> Option<(&FileEntry, &ScannedFace)> {
        let entry = self.files.get(copy.file as usize)?;
        Some((entry, entry.faces.get(copy.face as usize)?))
    }

    /// `face`'s preferred copy: the one to show and load.
    pub fn preferred(&self, face: &FaceRecord) -> Option<(&FileEntry, &ScannedFace)> {
        self.scanned(*self.copies(face).first()?)
    }

    /// The faces that changed in place since `before`: same path, index and PostScript name, a new
    /// id, and the old id gone from the library (while another copy holds it, marks stay on it).
    pub fn replaced_since(&self, before: &Snapshot) -> Vec<Replaced> {
        let old: HashMap<(&Path, u32, Option<&str>), FaceId> =
            before.files.iter().flat_map(|e| e.faces.iter().map(|f| ((e.key.path.as_path(), f.index, f.postscript_name.as_deref()), f.id))).collect();
        let mut out: Vec<Replaced> = self
            .files
            .iter()
            .flat_map(|e| e.faces.iter().map(move |f| (e.key.path.as_path(), f)))
            .filter_map(|(path, f)| {
                let &old = old.get(&(path, f.index, f.postscript_name.as_deref()))?;
                (old != f.id && !self.by_id.contains_key(&old)).then_some(Replaced { old, new: f.id })
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }
}
