//! The activation lock: one process at a time changes activation, so two windows never undo each
//! other's work.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

/// The lock file's name in the activation folder.
pub const LOCK: &str = "lock";

/// Whether this process may change activation.
#[derive(Debug)]
pub enum ActivationLock {
    /// This process holds the lock until it exits (or the value is dropped).
    Held(File),
    /// The file system has no locks: treated as held.
    Unsupported,
    /// Another process holds it.
    Elsewhere,
    /// The lock file can't be opened (the reason).
    Failed(String),
}

impl ActivationLock {
    /// Takes the lock in the activation folder `dir`, without waiting.
    pub fn acquire(dir: &Path) -> ActivationLock {
        let file = match OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join(LOCK)) {
            Ok(file) => file,
            Err(e) => return ActivationLock::Failed(e.to_string()),
        };
        match file.try_lock() {
            Ok(()) => ActivationLock::Held(file),
            Err(TryLockError::WouldBlock) => ActivationLock::Elsewhere,
            Err(TryLockError::Error(e)) if e.kind() == io::ErrorKind::Unsupported => {
                log::warn!("the activation folder's file system has no locks; another window could change activation too");
                ActivationLock::Unsupported
            }
            Err(TryLockError::Error(e)) => ActivationLock::Failed(e.to_string()),
        }
    }

    /// Whether this process may change activation.
    pub fn held(&self) -> bool {
        matches!(self, ActivationLock::Held(_) | ActivationLock::Unsupported)
    }
}
