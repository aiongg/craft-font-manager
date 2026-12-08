//! Linux and the BSDs: each font file is a symbolic link in a folder of ours under the user's
//! font folder. fontconfig reads that folder recursively and rescans it when its modification
//! time changes, so nothing else is needed to make the fonts visible.

use std::path::{Component, Path, PathBuf};

use craft::font_catalog::{FontEnv, fontconfig_dirs};

use crate::backend::{Artifact, FileJob, OsError, OsFonts};

/// The folder of our links, under the user's `fonts` folder.
const FOLDER: &str = "craft-font-manager";
/// Longest file name part of a link name; link names must stay below the 255-byte limit.
const MAX_NAME: usize = 200;

/// The backend that links font files into the user's font folder.
#[derive(Clone, Debug)]
pub struct Linux {
    env: FontEnv,
    folder: Option<PathBuf>,
}

impl Linux {
    /// The backend for the environment of this process.
    pub fn from_process() -> Self {
        Self::new(FontEnv::from_process())
    }

    /// The backend for `env`: its link folder is `$XDG_DATA_HOME/fonts/craft-font-manager`, with
    /// `~/.local/share` when `XDG_DATA_HOME` is unset or relative.
    pub fn new(env: FontEnv) -> Self {
        let data = env.xdg_data_home.clone().filter(|p| p.is_absolute()).or_else(|| env.home.as_ref().map(|h| h.join(".local/share")));
        let folder = data.map(|d| d.join("fonts").join(FOLDER));
        Self { env, folder }
    }

    /// The folder the links go in, if the environment names a home.
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    fn folder_or_err(&self) -> Result<&Path, OsError> {
        self.folder().ok_or_else(|| OsError::Unsupported("no home folder or XDG_DATA_HOME to put fonts in".into()))
    }

    /// The links of ours whose target no longer exists, for reconcile to unregister.
    pub fn dangling(&self) -> Vec<Artifact> {
        let Some(folder) = self.folder() else { return Vec::new() };
        let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
        let mut found: Vec<Artifact> = entries
            .flatten()
            .filter_map(|e| {
                let link = e.path();
                let target = std::fs::read_link(&link).ok()?;
                let resolved = link.parent().map_or_else(|| target.clone(), |p| p.join(&target));
                (std::fs::metadata(&resolved).is_err()).then_some(Artifact::Link { link, target })
            })
            .collect();
        found.sort();
        found
    }

    /// Removes the dangling links of ours, through the checks [`OsFonts::unregister`] makes.
    pub fn remove_dangling(&self) -> Vec<(Artifact, Result<(), OsError>)> {
        let found = self.dangling();
        let results = self.unregister(&found);
        found.into_iter().zip(results).collect()
    }

    /// Whether `link` is a link of ours: directly in our folder, with neither the folder nor the
    /// link itself a symbolic link to somewhere else.
    fn is_ours(&self, link: &Path) -> bool {
        let Some(folder) = self.folder() else { return false };
        link.parent() == Some(folder) && link.file_name().is_some() && !is_symlink(folder) && is_symlink(link)
    }

    fn register_one(&self, job: &FileJob) -> Result<Artifact, OsError> {
        let artifact = self.artifact(job)?;
        let Artifact::Link { link, target } = &artifact else { return Err(OsError::Failed("not a link".into())) };
        let folder = self.folder_or_err()?;
        if is_symlink(folder) {
            return Err(OsError::Failed(format!("{} is a symbolic link", folder.display())));
        }
        std::fs::create_dir_all(folder).map_err(|e| OsError::Failed(format!("{}: {e}", folder.display())))?;
        match std::os::unix::fs::symlink(target, link) {
            Ok(()) => Ok(artifact),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if points_at(link, target) {
                    Ok(artifact)
                } else {
                    Err(OsError::Conflict(Some(link.clone())))
                }
            }
            Err(e) => Err(OsError::Failed(format!("{}: {e}", link.display()))),
        }
    }

    fn unregister_one(&self, artifact: &Artifact) -> Result<(), OsError> {
        let Artifact::Link { link, target } = artifact else {
            return Err(OsError::Failed("not a link artifact".into()));
        };
        if !self.is_ours(link) || !points_at(link, target) {
            return Ok(());
        }
        match std::fs::remove_file(link) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(OsError::Failed(format!("{}: {e}", link.display()))),
        }
    }
}

fn is_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

fn points_at(link: &Path, target: &Path) -> bool {
    std::fs::read_link(link).is_ok_and(|t| t == target)
}

/// `name` with everything but ASCII letters, digits, `.`, `-` and `_` replaced by `_`, shortened
/// to [`MAX_NAME`] bytes; never empty or starting with a dot.
fn sanitize(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect();
    s.truncate(MAX_NAME);
    if s.is_empty() || s.starts_with('.') {
        s.insert(0, '_');
    }
    s
}

impl OsFonts for Linux {
    fn artifact(&self, job: &FileJob) -> Result<Artifact, OsError> {
        let folder = self.folder_or_err()?;
        let name = job.path.file_name().ok_or_else(|| OsError::Failed(format!("{} has no file name", job.path.display())))?.to_string_lossy();
        let hash: String = job.sha256.chars().take(16).collect::<String>().to_ascii_lowercase();
        if hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(OsError::Failed("the file's sha256 is not hex".into()));
        }
        Ok(Artifact::Link { link: folder.join(format!("{hash}-{}", sanitize(&name))), target: job.path.clone() })
    }

    fn register(&self, jobs: &[FileJob]) -> Vec<Result<Artifact, OsError>> {
        jobs.iter().map(|j| self.register_one(j)).collect()
    }

    fn unregister(&self, artifacts: &[Artifact]) -> Vec<Result<(), OsError>> {
        artifacts.iter().map(|a| self.unregister_one(a)).collect()
    }

    fn is_registered(&self, artifact: &Artifact) -> bool {
        matches!(artifact, Artifact::Link { link, target } if is_symlink(link) && points_at(link, target))
    }

    fn refresh(&self) {}

    fn check_supported(&self) -> Result<(), String> {
        let folder = self.folder_or_err().map_err(|e| e.to_string())?;
        let dirs = fontconfig_dirs(&self.env);
        // `fontconfig_dirs` places absolute folders under the environment's root.
        let rooted: PathBuf = self.env.root.join(folder.components().filter(|c| matches!(c, Component::Normal(_))).collect::<PathBuf>());
        let read = rooted.ancestors().filter(|a| a.components().any(|c| matches!(c, Component::Normal(_)))).any(|a| dirs.iter().any(|d| d == a));
        if read { Ok(()) } else { Err(format!("fontconfig does not read {}; add it as a <dir> to your fontconfig configuration", folder.display())) }
    }

    fn prune(&self) -> Vec<(Artifact, Result<(), OsError>)> {
        self.remove_dangling()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use craft::font_catalog::{Catalog, Os};
    use epaint_default_fonts::HACK_REGULAR;

    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Temp {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let dir =
                std::env::temp_dir().join(format!("craft-font-activation-linux-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn env(root: &Path, conf: Option<&str>) -> FontEnv {
        let fontconfig_file = conf.map(|c| {
            let f = root.join("fonts.conf");
            std::fs::write(&f, c).unwrap();
            f
        });
        FontEnv { os: Os::Unix, root: root.to_path_buf(), xdg_data_home: Some(root.join("data")), fontconfig_file, ..FontEnv::default() }
    }

    fn job(root: &Path, name: &str) -> FileJob {
        let path = root.join(name);
        std::fs::write(&path, HACK_REGULAR).unwrap();
        FileJob { path, sha256: "0123456789abcdef0123".into(), full_names: vec!["Hack".into()] }
    }

    fn link_of(a: &Artifact) -> PathBuf {
        match a {
            Artifact::Link { link, .. } => link.clone(),
            other => panic!("not a link: {other:?}"),
        }
    }

    #[test]
    fn artifact_is_deterministic_and_named_by_hash_and_sanitized_file_name() {
        let t = Temp::new();
        let b = Linux::new(env(&t.0, None));
        let j = job(&t.0, "Hack Regular?.ttf");
        let a = b.artifact(&j).unwrap();
        assert_eq!(a, b.artifact(&j).unwrap());
        assert_eq!(link_of(&a), t.0.join("data/fonts/craft-font-manager/0123456789abcdef-Hack_Regular_.ttf"));
    }

    #[test]
    fn register_links_and_is_idempotent() {
        let t = Temp::new();
        let b = Linux::new(env(&t.0, None));
        let j = job(&t.0, "Hack.ttf");
        let a = b.register(std::slice::from_ref(&j)).remove(0).unwrap();
        assert_eq!(std::fs::read_link(link_of(&a)).unwrap(), j.path);
        assert!(b.is_registered(&a));
        assert_eq!(b.register(std::slice::from_ref(&j)).remove(0).unwrap(), a);
        assert_eq!(std::fs::read_dir(b.folder().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn register_never_overwrites_anything_else() {
        let t = Temp::new();
        let b = Linux::new(env(&t.0, None));
        let j = job(&t.0, "Hack.ttf");
        let link = link_of(&b.artifact(&j).unwrap());
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::fs::write(&link, b"mine").unwrap();
        assert_eq!(b.register(std::slice::from_ref(&j)).remove(0), Err(OsError::Conflict(Some(link.clone()))));
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(t.0.join("other"), &link).unwrap();
        assert_eq!(b.register(std::slice::from_ref(&j)).remove(0), Err(OsError::Conflict(Some(link.clone()))));
        assert_eq!(std::fs::read_link(&link).unwrap(), t.0.join("other"));
    }

    #[test]
    fn unregister_removes_only_its_own_links() {
        let t = Temp::new();
        let b = Linux::new(env(&t.0, None));
        let j = job(&t.0, "Hack.ttf");
        let a = b.register(std::slice::from_ref(&j)).remove(0).unwrap();
        let link = link_of(&a);

        // A link pointing elsewhere is left alone.
        let elsewhere = Artifact::Link { link: link.clone(), target: t.0.join("other.ttf") };
        assert_eq!(b.unregister(&[elsewhere]), vec![Ok(())]);
        assert!(b.is_registered(&a));

        assert_eq!(b.unregister(std::slice::from_ref(&a)), vec![Ok(())]);
        assert!(!is_symlink(&link) && !link.exists());
        // Already gone.
        assert_eq!(b.unregister(&[a]), vec![Ok(())]);

        // A regular file in its place is left alone.
        std::fs::write(&link, b"mine").unwrap();
        let a = Artifact::Link { link: link.clone(), target: j.path };
        assert_eq!(b.unregister(&[a]), vec![Ok(())]);
        assert_eq!(std::fs::read(&link).unwrap(), b"mine");
    }

    #[test]
    fn unregister_does_not_follow_a_linked_folder() {
        let t = Temp::new();
        let b = Linux::new(env(&t.0, None));
        let j = job(&t.0, "Hack.ttf");
        let real = t.0.join("real");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::create_dir_all(b.folder().unwrap().parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&real, b.folder().unwrap()).unwrap();
        let a = b.artifact(&j).unwrap();
        let inner = real.join(link_of(&a).file_name().unwrap());
        std::os::unix::fs::symlink(&j.path, &inner).unwrap();
        assert!(matches!(b.register(std::slice::from_ref(&j)).remove(0), Err(OsError::Failed(_))));
        assert_eq!(b.unregister(&[a]), vec![Ok(())]);
        assert!(is_symlink(&inner));
    }

    #[test]
    fn dangling_links_are_listed_and_removed() {
        let t = Temp::new();
        let b = Linux::new(env(&t.0, None));
        let gone = job(&t.0, "Gone.ttf");
        let kept = job(&t.0, "Kept.ttf");
        let ga = b.register(std::slice::from_ref(&gone)).remove(0).unwrap();
        let ka = b.register(std::slice::from_ref(&kept)).remove(0).unwrap();
        std::fs::remove_file(&gone.path).unwrap();
        assert_eq!(b.dangling(), vec![ga.clone()]);
        assert_eq!(b.remove_dangling(), vec![(ga.clone(), Ok(()))]);
        assert!(!is_symlink(&link_of(&ga)));
        assert!(b.is_registered(&ka));
        assert!(b.dangling().is_empty());
    }

    #[test]
    fn check_supported_needs_the_folder_in_the_fontconfig_dirs() {
        let t = Temp::new();
        let listed = format!("<fontconfig><dir>{}</dir></fontconfig>", t.0.join("data/fonts").display());
        assert_eq!(Linux::new(env(&t.0, Some(&listed))).check_supported(), Ok(()));
        let other = format!("<fontconfig><dir>{}</dir></fontconfig>", t.0.join("elsewhere").display());
        assert!(Linux::new(env(&t.0, Some(&other))).check_supported().is_err());
        let none = FontEnv { os: Os::Unix, root: t.0.clone(), ..FontEnv::default() };
        assert!(Linux::new(none).check_supported().is_err());
    }

    #[test]
    fn a_scan_sees_the_font_after_register_and_not_after_unregister() {
        let t = Temp::new();
        let listed = format!("<fontconfig><dir>{}</dir></fontconfig>", t.0.join("data/fonts").display());
        let env = env(&t.0, Some(&listed));
        let b = Linux::new(env.clone());
        b.check_supported().unwrap();
        let outside = t.0.join("library");
        std::fs::create_dir_all(&outside).unwrap();
        let j = job(&outside, "Hack-Regular.ttf");
        let catalog = Arc::new(Catalog::new(env).with_font_service(false).with_registry(false));
        let has_hack = |c: &Catalog| {
            c.rescan();
            c.faces().iter().any(|f| f.family.contains("Hack"))
        };
        assert!(!has_hack(&catalog));
        let a = b.register(std::slice::from_ref(&j)).remove(0).unwrap();
        assert!(has_hack(&catalog));
        b.unregister(&[a]);
        assert!(!has_hack(&catalog));
    }
}
