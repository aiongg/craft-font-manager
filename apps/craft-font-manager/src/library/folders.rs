//! The folder tree the sidebar shows under Folders: each library folder with the folders below it
//! that hold fonts, from the files of a snapshot.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use craft_font_library::Snapshot;

/// One folder of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderNode {
    /// The folder.
    pub path: PathBuf,
    /// Levels below its library folder: 0 for the library folder itself.
    pub depth: usize,
    /// The families with a face in this folder or below it.
    pub families: u32,
    /// Folders below it hold fonts.
    pub has_children: bool,
}

/// What one folder has counted so far.
#[derive(Default)]
struct Tally {
    families: u32,
    /// The last family counted, plus one, so a family with several faces there counts once.
    last: u32,
}

impl Tally {
    fn count(&mut self, family: u32) {
        if self.last != family + 1 {
            self.last = family + 1;
            self.families += 1;
        }
    }
}

/// Each of `roots` in order, followed by the folders below it that hold fonts (directly or
/// further down), depth first and by name. A folder under two roots appears under both.
pub fn folder_tree(roots: &[PathBuf], snapshot: &Snapshot) -> Vec<FolderNode> {
    let mut nodes = Vec::new();
    for root in roots {
        // Paths relative to the root, so their order is the tree's: a folder before what is in it.
        let mut below: BTreeMap<PathBuf, Tally> = BTreeMap::new();
        let mut own = Tally::default();
        // Faces are grouped by family, so one family's faces come together.
        for face in &snapshot.faces {
            for copy in snapshot.copies(face) {
                let Some(file) = snapshot.files.get(copy.file as usize) else { continue };
                let Ok(relative) = file.key.path.strip_prefix(root) else { continue };
                own.count(face.family);
                let mut dir = relative.parent();
                while let Some(at) = dir.filter(|at| !at.as_os_str().is_empty()) {
                    below.entry(at.to_path_buf()).or_default().count(face.family);
                    dir = at.parent();
                }
            }
        }
        nodes.push(FolderNode { path: root.clone(), depth: 0, families: own.families, has_children: !below.is_empty() });
        let start = nodes.len();
        for (relative, tally) in below {
            nodes.push(FolderNode { path: root.join(&relative), depth: depth_of(&relative), families: tally.families, has_children: false });
        }
        for at in start..nodes.len() {
            let deeper = nodes.get(at + 1).is_some_and(|next| next.depth > nodes[at].depth);
            nodes[at].has_children = deeper;
        }
    }
    nodes
}

fn depth_of(relative: &Path) -> usize {
    relative.components().count()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use craft_font_library::{Snapshot, read_file};

    use super::folder_tree;

    /// Writes each font of `files` at its path under `root` and builds the library of them.
    fn library(root: &Path, files: &[(&str, &[u8])]) -> Snapshot {
        let entries: Vec<_> = files
            .iter()
            .map(|(path, bytes)| {
                let at = root.join(path);
                std::fs::create_dir_all(at.parent().expect("a parent")).expect("a folder");
                std::fs::write(&at, bytes).expect("a written font");
                Arc::new(read_file(&at).expect("a font"))
            })
            .collect();
        Snapshot::build(1, &[root.to_path_buf()], Arc::default(), entries)
    }

    #[test]
    fn folders_count_each_family_once_and_nest_under_their_root() {
        let root = std::env::temp_dir().join(format!("cfm-folder-tree-{}", std::process::id()));
        let (hack, ubuntu) = (epaint_default_fonts::HACK_REGULAR, epaint_default_fonts::UBUNTU_LIGHT);
        let snapshot =
            library(&root, &[("a/one/Hack.ttf", hack), ("a/one/deep/Hack copy.ttf", hack), ("a/two/Ubuntu.ttf", ubuntu), ("Top.ttf", hack)]);
        let tree = folder_tree(std::slice::from_ref(&root), &snapshot);
        std::fs::remove_dir_all(&root).ok();

        let at = |p: &str| tree.iter().position(|n| n.path == root.join(p)).expect(p);
        let top: PathBuf = tree[0].path.clone();
        assert_eq!(top, root);
        assert!(tree[0].has_children);
        // Every folder comes after the folder it is in, one level deeper.
        assert!(at("a") < at("a/one") && at("a/one") < at("a/one/deep"));
        assert!(tree[at("a/one/deep")].depth > tree[at("a/one")].depth);
        assert!(!tree[at("a/one/deep")].has_children);
        // Hack counts once in `a/one` although two copies are under it; `a` has both families.
        assert_eq!(tree[at("a/one")].families, 1);
        assert!(tree[at("a")].families > tree[at("a/one")].families);
        assert_eq!(tree[0].families, tree[at("a")].families);
    }
}
