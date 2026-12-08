//! Font identity: a face's [`FaceId`] by content and a font file's [`FileKey`] by place and stamp.

use std::fmt;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use craft::platform::watch::FileStamp;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use skrifa::raw::{FontData, FontRead, TableDirectory};
use xxhash_rust::xxh3::{Xxh3, xxh3_64, xxh3_128};

/// One font face, by its content: the same face in two folders, or renamed, has one id; a face
/// whose tables change gets a new one. User data (collections, tags, favourites) refers to faces
/// only by this id. Stored as 32 lowercase hex digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FaceId(pub u128);

impl fmt::Display for FaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

impl fmt::Debug for FaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FaceId({self})")
    }
}

/// The text isn't 32 hex digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadFaceId;

impl fmt::Display for BadFaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a face id is 32 hex digits")
    }
}

impl std::error::Error for BadFaceId {}

impl FromStr for FaceId {
    type Err = BadFaceId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.len() != 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(BadFaceId);
        }
        u128::from_str_radix(s, 16).map(FaceId).map_err(|_| BadFaceId)
    }
}

impl Serialize for FaceId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for FaceId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// A font file as a scan saw it: a different stamp at the same path means the file has to be read
/// again.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FileKey {
    /// Where the file is.
    pub path: PathBuf,
    /// Its length, modification time and identity when it was read.
    pub stamp: FileStamp,
}

impl FileKey {
    /// The key of the regular file at `path` now; `None` when it is missing or not a file.
    pub fn at(path: &Path) -> Option<FileKey> {
        FileStamp::at(path).map(|stamp| FileKey { path: path.to_path_buf(), stamp })
    }
}

/// The largest `name` table read.
const MAX_NAME: u32 = 1 << 20;

/// Reads parts of a font: a file on disk, or a font in memory.
pub(crate) trait ReadAt {
    fn read_at(&mut self, offset: u64, len: usize) -> Option<Vec<u8>>;
}

impl ReadAt for std::fs::File {
    fn read_at(&mut self, offset: u64, len: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0; len];
        self.seek(SeekFrom::Start(offset)).ok()?;
        self.read_exact(&mut buf).ok()?;
        Some(buf)
    }
}

impl ReadAt for &[u8] {
    fn read_at(&mut self, offset: u64, len: usize) -> Option<Vec<u8>> {
        let start = usize::try_from(offset).ok()?;
        self.get(start..start.checked_add(len)?).map(<[u8]>::to_vec)
    }
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).and_then(|s| s.try_into().ok()).map(u32::from_be_bytes)
}

/// What a face's id is made from, read from its font: the table directory, `head`'s checksum
/// adjustment when the directory has no checksums, and the `name` table (which also gives the
/// face's metadata).
pub(crate) struct Sfnt {
    /// Tag, checksum and length of each table, in tag order.
    records: Vec<([u8; 4], u32, u32)>,
    /// `head.checkSumAdjustment`, read only when every checksum is zero.
    adjustment: Option<u32>,
    name: Option<Vec<u8>>,
    /// A hash of the whole font, for a font with no file of its own (a suitcase's `sfnt` resource).
    content: Option<u128>,
}

impl Sfnt {
    /// Face `index` of the font file or collection `font` reads.
    pub(crate) fn read(font: &mut impl ReadAt, index: u32) -> Option<Sfnt> {
        let header = font.read_at(0, 12)?;
        let start = if header.starts_with(b"ttcf") {
            if index >= be32(&header, 8)? {
                return None;
            }
            be32(&font.read_at(12 + 4 * u64::from(index), 4)?, 0)?
        } else if index == 0 {
            0
        } else {
            return None;
        };
        let tables = usize::from(u16::from_be_bytes(font.read_at(start.into(), 12)?.get(4..6)?.try_into().ok()?));
        let dir = font.read_at(start.into(), 12 + 16 * tables)?;
        let dir = TableDirectory::read(FontData::new(&dir)).ok()?;
        let mut records: Vec<_> = dir.table_records().iter().map(|r| (r.tag().to_be_bytes(), r.checksum(), r.length(), r.offset())).collect();
        records.sort_by_key(|r| r.0);
        let find = |tag: &[u8; 4]| records.iter().find(|r| &r.0 == tag);
        let name = find(b"name").filter(|r| r.2 <= MAX_NAME).and_then(|r| font.read_at(r.3.into(), r.2 as usize));
        let adjustment = if records.iter().all(|r| r.1 == 0) {
            find(b"head").and_then(|r| font.read_at(u64::from(r.3) + 8, 4)).and_then(|b| be32(&b, 0))
        } else {
            None
        };
        Some(Sfnt { records: records.into_iter().map(|(tag, sum, len, _)| (tag, sum, len)).collect(), adjustment, name, content: None })
    }

    /// The single font `bytes`, identified by its whole content.
    pub(crate) fn of_bytes(bytes: &[u8]) -> Option<Sfnt> {
        let mut sfnt = Sfnt::read(&mut &*bytes, 0)?;
        sfnt.content = Some(xxh3_128(bytes));
        Some(sfnt)
    }

    /// The `name` table's bytes, when the font has one of a readable size.
    pub(crate) fn name_table(&self) -> Option<&[u8]> {
        self.name.as_deref()
    }

    /// The id of the face, or of its named instance at `variations`, called `postscript`.
    pub(crate) fn face_id(&self, variations: &[([u8; 4], f32)], postscript: Option<&str>) -> FaceId {
        let mut h = Xxh3::new();
        if let Some(content) = self.content {
            h.update(&content.to_be_bytes());
        } else {
            for (tag, sum, len) in &self.records {
                h.update(tag);
                h.update(&sum.to_be_bytes());
                h.update(&len.to_be_bytes());
            }
            // Some tools write no checksums: tell their fonts apart by what does change with an edit.
            if self.records.iter().all(|r| r.1 == 0) {
                h.update(&self.adjustment.unwrap_or(0).to_be_bytes());
                h.update(&xxh3_64(self.name.as_deref().unwrap_or_default()).to_be_bytes());
            }
        }
        h.update(&(variations.len() as u64).to_be_bytes());
        for (tag, value) in variations {
            h.update(tag);
            h.update(&value.to_bits().to_be_bytes());
        }
        match postscript {
            Some(name) => {
                h.update(&[1]);
                h.update(name.as_bytes());
            }
            None => h.update(&[0]),
        }
        FaceId(h.digest128())
    }
}
