//! The library's index cache: what the last scans read, so a start shows the library at once and
//! reads again only the files whose [`crate::Stamp`] changed.
//!
//! The file is a 20-byte header (magic, format version, xxh3-64 of the body, all little-endian)
//! and a postcard body. A file that fails any check is not used.

use std::collections::HashMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use xxhash_rust::xxh3::xxh3_64;

use crate::face::Origin;
use crate::id::{FaceId, path_bytes};
use crate::scan::FileEntry;
use crate::snapshot::Replaced;

/// The cache file's name, in the app's cache folder.
pub const FILE_NAME: &str = "library-index.v1.bin";

const MAGIC: &[u8; 8] = b"CFLIBIDX";
const VERSION: u32 = 10;
const HEADER: usize = 20;

/// What the cache holds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Index {
    /// Every file as it was last read, each with the stamp it had then: the library's and the
    /// installed ones.
    pub files: Vec<FileEntry>,
    /// The installed font files as the app last listed them.
    pub installed: Vec<InstalledFile>,
    /// The day the library first saw each face, in days since 1970-01-01.
    pub first_seen: HashMap<FaceId, u32>,
    /// The last face seen at each place, kept after its file goes or stops reading as a font, so
    /// a face that changed while the app was closed, or through a delete and copy, is still
    /// found replaced.
    pub placed: Vec<PlacedFace>,
    /// Replacements the app has not yet confirmed applied to its marks and saved.
    pub replaced: Vec<Replaced>,
}

/// The face last seen at one place: a file, a face index in it and a PostScript name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedFace {
    #[serde(with = "path_bytes")]
    pub path: PathBuf,
    pub index: u32,
    pub postscript_name: Option<String>,
    pub id: FaceId,
}

/// An installed font file and where it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledFile {
    #[serde(with = "path_bytes")]
    pub path: PathBuf,
    pub origin: Origin,
}

/// Why a cache file can't be used.
#[derive(Debug)]
pub enum CacheError {
    /// There is no cache file.
    Missing,
    /// It can't be read.
    Io(io::Error),
    /// It is not a cache of this format: another file, another version, or cut short.
    Header,
    /// Its body doesn't match its checksum.
    Checksum,
    /// Its body can't be decoded.
    Decode(postcard::Error),
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CacheError::Missing => f.write_str("no cache file"),
            CacheError::Io(e) => write!(f, "can't read the cache: {e}"),
            CacheError::Header => f.write_str("not a library index of this version"),
            CacheError::Checksum => f.write_str("the cache's checksum doesn't match"),
            CacheError::Decode(e) => write!(f, "can't decode the cache: {e}"),
        }
    }
}

impl std::error::Error for CacheError {}

/// The index in the cache file at `path`.
pub fn read(path: &Path) -> Result<Index, CacheError> {
    let bytes = std::fs::read(path).map_err(|e| if e.kind() == io::ErrorKind::NotFound { CacheError::Missing } else { CacheError::Io(e) })?;
    let (header, body) = bytes.split_at_checked(HEADER).ok_or(CacheError::Header)?;
    let field = |at: usize| header.get(at..at + 4).and_then(|b| <[u8; 4]>::try_from(b).ok());
    if header.get(..8) != Some(MAGIC.as_slice()) || field(8).map(u32::from_le_bytes) != Some(VERSION) {
        return Err(CacheError::Header);
    }
    let sum = header.get(12..20).and_then(|b| <[u8; 8]>::try_from(b).ok()).map(u64::from_le_bytes);
    if sum != Some(xxh3_64(body)) {
        return Err(CacheError::Checksum);
    }
    postcard::from_bytes(body).map_err(CacheError::Decode)
}

/// Writes `index` to the cache file at `path`, replacing it whole or not at all.
pub fn write(path: &Path, index: &Index) -> io::Result<()> {
    let files: Vec<&FileEntry> = index.files.iter().collect();
    write_parts(
        path,
        &IndexRef { files: &files, installed: &index.installed, first_seen: &index.first_seen, placed: &index.placed, replaced: &index.replaced },
    )
}

/// [`Index`] as borrowed parts: the same encoding, without copying the entries.
#[derive(Serialize)]
pub(crate) struct IndexRef<'a> {
    pub(crate) files: &'a [&'a FileEntry],
    pub(crate) installed: &'a [InstalledFile],
    pub(crate) first_seen: &'a HashMap<FaceId, u32>,
    pub(crate) placed: &'a [PlacedFace],
    pub(crate) replaced: &'a [Replaced],
}

/// Writes an [`Index`] given as parts.
pub(crate) fn write_parts(path: &Path, index: &IndexRef<'_>) -> io::Result<()> {
    let body = postcard::to_stdvec(index).map_err(io::Error::other)?;
    let mut bytes = Vec::with_capacity(HEADER + body.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&VERSION.to_le_bytes());
    bytes.extend_from_slice(&xxh3_64(&body).to_le_bytes());
    bytes.extend_from_slice(&body);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    craft::atomic::atomic_write(path, &bytes)
}

/// The cache at `path` for a start; `None` when there is none or it can't be used. A file that
/// can't be used is logged and removed.
pub(crate) fn load(path: &Path) -> Option<Index> {
    match read(path) {
        Ok(index) => Some(index),
        Err(CacheError::Missing) => None,
        Err(e) => {
            log::warn!("{}: {e}; reading every font again", path.display());
            if let Err(e) = std::fs::remove_file(path) {
                log::warn!("{}: can't remove it: {e}", path.display());
            }
            None
        }
    }
}
