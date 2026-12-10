//! Showing a font file in the system's file manager with the file selected.

use std::path::Path;
use std::process::Command;

/// Shows a file in the system's file manager. The library holds one so tests can stand in for the
/// real file manager.
pub trait Revealer: Send + Sync {
    /// Opens the file manager on the folder of `path` with the file selected.
    fn reveal(&self, path: &Path);
}

/// The system's file manager.
pub struct SystemRevealer;

impl Revealer for SystemRevealer {
    fn reveal(&self, path: &Path) {
        reveal_with_system(path);
    }
}

#[cfg(target_os = "macos")]
fn reveal_with_system(path: &Path) {
    let _ = Command::new("/usr/bin/open").arg("-R").arg(path).spawn();
}

#[cfg(windows)]
fn reveal_with_system(path: &Path) {
    use std::os::windows::process::CommandExt;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let explorer = Path::new(&root).join("explorer.exe");
    // Explorer reads the whole `/select,"path"` as one argument and wants backslashes.
    let path = path.to_string_lossy().replace('/', "\\");
    let _ = Command::new(explorer).raw_arg(format!("/select,\"{path}\"")).spawn();
}

#[cfg(all(unix, not(target_os = "macos")))]
fn reveal_with_system(path: &Path) {
    use std::process::Stdio;
    // The freedesktop file manager interface selects the file in Files, Dolphin, Nemo, Thunar
    // and others.
    let shown = Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply",
            "--dest=org.freedesktop.FileManager1",
            "--type=method_call",
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1.ShowItems",
        ])
        .arg(format!("array:string:{}", file_uri(path)))
        .arg("string:")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !shown && let Some(folder) = path.parent() {
        let _ = Command::new("xdg-open").arg(folder).spawn();
    }
}

/// `path` as a `file://` URI, with the bytes outside the unreserved set percent-encoded.
#[cfg(all(unix, not(target_os = "macos")))]
fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

#[cfg(all(test, unix, not(target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_spaces_and_non_ascii_letters_becomes_a_valid_uri() {
        assert_eq!(file_uri(Path::new("/fonts/My Font/é.ttf")), "file:///fonts/My%20Font/%C3%A9.ttf");
    }
}
