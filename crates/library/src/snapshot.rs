//! The library at one moment: every face once, with all its copies, grouped in families.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::font_catalog::is_private_family;
use serde::{Deserialize, Serialize};

use crate::coverage::Coverage;
use crate::face::{FaceCopy, FaceFlags, FaceRecord, FamilyKey, Origin, Origins, ScannedFace, fold};
use crate::id::FaceId;
use crate::scan::FileEntry;
use crate::traits::{Category, Look, Traits, family_category, family_look, family_primary_script, family_tags};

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
    /// Its kind ([`family_category`], or a [`ClassHints`] entry).
    pub category: Category,
    /// The script it is mainly for, one `SCRIPT_*` bit ([`family_primary_script`], or a
    /// [`ClassHints`] entry); 0 when unknown.
    pub primary_script: u128,
    /// The own-character sample of its first face that has one ([`Traits::own_sample`]); empty when none.
    pub own_sample: Arc<str>,
    /// How it looks ([`family_look`]); `None` when no face of it was analyzed.
    pub look: Option<Look>,
    /// Where the copies of its faces are.
    pub origins: Origins,
}

impl Family {
    /// Some face has a copy in one of the library's folders.
    pub fn in_library(&self) -> bool {
        self.origins.in_library()
    }

    /// Where it is installed from when none of its faces is in the library; `None` when one is.
    pub fn installed_origin(&self) -> Option<Origin> {
        self.origins.label()
    }
}

/// What the app knows of families from elsewhere (a font catalogue), by family: a category and a
/// main script (one `SCRIPT_*` bit, 0 when unknown). Each known value replaces what the faces'
/// data say ([`Snapshot::apply_hints`]).
pub type ClassHints = HashMap<FamilyKey, (Option<Category>, u128)>;

/// The installed font files a snapshot reads besides the library's folders, each with where it
/// came from.
pub type Installed = HashMap<PathBuf, Origin>;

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
    /// The installed files it was built with; those of [`Snapshot::files`] not in a root are
    /// installed fonts, not the library's.
    pub installed: Arc<Installed>,
    /// The scanned files, by path.
    pub files: Vec<Arc<FileEntry>>,
    /// Every face once, grouped by family ([`Family::faces`]).
    pub faces: Vec<FaceRecord>,
    /// Every copy of every face ([`FaceRecord::copies_start`]).
    pub copies: Vec<FaceCopy>,
    /// The families by key.
    pub families: Vec<Family>,
    by_id: HashMap<FaceId, u32>,
    /// Where each of `files` is.
    file_origins: Vec<Origins>,
}

impl Snapshot {
    /// The library of `files` found in `roots`, with the installed fonts among them: a file in
    /// `installed` and not in a root. A face's preferred copy is in the library when it has one
    /// there: in the first of `roots` that holds one, then at the shortest path. Installed faces
    /// with no copy in the library are left out when their family is a private system one
    /// ([`is_private_family`]).
    pub fn build(generation: u64, roots: &[PathBuf], installed: Arc<Installed>, files: impl IntoIterator<Item = Arc<FileEntry>>) -> Snapshot {
        let mut files: Vec<Arc<FileEntry>> = files.into_iter().collect();
        files.sort_by(|a, b| a.key.path.cmp(&b.key.path));
        let root_of = |path: &Path| roots.iter().position(|r| path.starts_with(r)).unwrap_or(roots.len());
        let file_origins: Vec<Origins> = files
            .iter()
            .map(|f| {
                let path = &f.key.path;
                let origin = if root_of(path) < roots.len() { None } else { installed.get(path).copied() };
                Origins::of(origin)
            })
            .collect();
        let origin_of = |c: &FaceCopy| file_origins.get(c.file as usize).copied().unwrap_or_default();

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
            origins: Origins,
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
                    (!origin_of(c).in_library(), root_of(path), path.as_os_str().len(), path.to_path_buf(), c.face)
                });
                let origins = copies.iter().fold(Origins::default(), |o, c| o.union(origin_of(c)));
                let face = scanned(copies.first()?)?.1;
                if !origins.in_library() && is_private_family(&face.family) {
                    return None;
                }
                let traits = copies.iter().find_map(|c| scanned(c)?.1.traits.clone());
                Some(Draft { id, copies, origins, face, traits, family: fold(&face.family) })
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
        let mut snapshot = Snapshot { generation, roots: roots.to_vec(), installed, ..Snapshot::default() };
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
                    category: Category::Other,
                    primary_script: 0,
                    own_sample: intern(""),
                    look: None,
                    origins: Origins::default(),
                });
            }
            let family = u32::try_from(snapshot.families.len() - 1).unwrap_or(u32::MAX);
            if let Some(f) = snapshot.families.last_mut() {
                f.faces.end = at + 1;
                f.origins = f.origins.union(draft.origins);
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
                origins: draft.origins,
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
            family.category = family_category(&traits);
            family.primary_script = family_primary_script(&traits);
            family.look = family_look(&traits);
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
        snapshot.file_origins = file_origins;
        snapshot
    }

    /// Gives the families `hints` names (by folded name, wherever their faces are) the category
    /// and main script it holds for them. A slab serif stays a slab serif where the hint says
    /// serif: catalogues file slab serifs as serifs.
    pub fn apply_hints(&mut self, hints: &ClassHints) {
        if hints.is_empty() {
            return;
        }
        for family in &mut self.families {
            let Some(&(category, script)) = hints.get(&family.key) else { continue };
            if let Some(category) = category
                && !(category == Category::Serif && family.category == Category::Slab)
            {
                family.category = category;
            }
            if script != 0 {
                family.primary_script = script;
            }
        }
    }

    /// The library alone, as generation `generation`: the files in the library's folders, without
    /// the installed fonts. Each face keeps its [`FaceRecord::added_day`].
    pub fn library_only(&self, generation: u64) -> Snapshot {
        let files = self.files.iter().zip(&self.file_origins).filter(|(_, o)| o.in_library()).map(|(f, _)| Arc::clone(f));
        let mut library = Snapshot::build(generation, &self.roots, Arc::default(), files);
        for face in &mut library.faces {
            face.added_day = self.face(face.id).map_or(0, |f| f.added_day);
        }
        library
    }

    /// Where the file at `file` in [`Snapshot::files`] is: installed from an [`Origin`], or in the
    /// library (`None`).
    pub fn file_origin(&self, file: u32) -> Option<Origin> {
        match self.file_origins.get(file as usize).copied().unwrap_or_default() {
            o if o.contains(Origins::STORE) => Some(Origin::Store),
            o if o.contains(Origins::SYSTEM) => Some(Origin::System),
            _ => None,
        }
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

    /// The face a family's sample is drawn in: the upright one nearest the regular weight and
    /// width.
    pub fn sample_face(&self, family: &Family) -> Option<&FaceRecord> {
        const REGULAR: (i32, i32) = (400, 1000);
        self.faces_of(family).iter().min_by_key(|face| {
            let italic = face.flags.contains(FaceFlags::ITALIC);
            (italic, (i32::from(face.weight) - REGULAR.0).abs(), (i32::from(face.width) - REGULAR.1).abs())
        })
    }

    /// The characters the face a family's sample is drawn in maps; `None` until it is analyzed,
    /// when it can't be, or when it maps nothing.
    pub fn sample_coverage(&self, family: &Family) -> Option<&Coverage> {
        let (_, scanned) = self.preferred(self.sample_face(family)?)?;
        scanned.traits.as_ref().map(|traits| &traits.coverage).filter(|coverage| !coverage.is_empty())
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
