//! The user's data about fonts, as stored in `config.toml`.

use std::path::PathBuf;

use craft::settings::{MergeRule, Settings};
use serde::{Deserialize, Serialize};

use super::ids::MarkId;
use crate::FaceId;

/// The settings folder name of the library data, beside the app's own.
pub const LIBRARY_ID: &str = "craft-font-manager-library";

/// Unix seconds.
pub type Time = u64;

/// A folder the library scans. The list's order is the user's preference order for choosing
/// which copy of a duplicated face is preferred.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderEntry {
    pub id: MarkId,
    pub path: PathBuf,
    pub added: Time,
}

impl Default for FolderEntry {
    fn default() -> Self {
        Self { id: MarkId(0), path: PathBuf::new(), added: 0 }
    }
}

/// A named group of faces with a colour from the theme's palette.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Collection {
    pub id: MarkId,
    pub name: String,
    /// An index into the theme's palette, so every theme picks its own colour.
    pub colour: u8,
    pub members: Vec<FaceId>,
    pub created: Time,
    pub modified: Time,
}

impl Default for Collection {
    fn default() -> Self {
        Self { id: MarkId(0), name: String::new(), colour: 0, members: Vec::new(), created: 0, modified: 0 }
    }
}

/// A named label on faces.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tag {
    pub id: MarkId,
    pub name: String,
    pub members: Vec<FaceId>,
    pub created: Time,
    pub modified: Time,
}

impl Default for Tag {
    fn default() -> Self {
        Self { id: MarkId(0), name: String::new(), members: Vec::new(), created: 0, modified: 0 }
    }
}

/// What a smart-filter rule looks at. A name this build doesn't know reads as `Unknown`, which
/// matches nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Field {
    Name,
    Designer,
    Foundry,
    Class,
    AutoTag,
    Tag,
    Collection,
    Folder,
    Script,
    Format,
    Variable,
    Favourite,
    Styles,
    Added,
    #[default]
    #[serde(other)]
    Unknown,
}

/// How a rule compares. `Before` and `After` apply to `Added` and to `Styles` counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Op {
    #[default]
    Is,
    IsNot,
    Contains,
    NotContains,
    Before,
    After,
    #[serde(other)]
    Unknown,
}

/// One condition of a smart filter. `value` is text; the query engine reads it by field.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub field: Field,
    pub op: Op,
    pub value: String,
}

/// A saved query: faces matching all rules, or any rule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartFilter {
    pub id: MarkId,
    pub name: String,
    /// True: every rule must match. False: one is enough.
    pub all: bool,
    pub rules: Vec<Rule>,
}

impl Default for SmartFilter {
    fn default() -> Self {
        Self { id: MarkId(0), name: String::new(), all: true, rules: Vec::new() }
    }
}

/// Everything the user keeps about their library. Faces appear only as [`FaceId`]s.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryData {
    pub folders: Vec<FolderEntry>,
    pub collections: Vec<Collection>,
    pub tags: Vec<Tag>,
    pub favourites: Vec<FaceId>,
    pub smart_filters: Vec<SmartFilter>,
}

impl Settings for LibraryData {
    const APP_ID: &'static str = LIBRARY_ID;
    const SCHEMA_VERSION: u32 = 1;

    fn merge_rule(path: &[&str]) -> MergeRule {
        match path {
            ["folders" | "collections" | "tags" | "smart_filters"] => {
                MergeRule::Entries { key: |v| v.as_inline_table()?.get("id")?.as_str().map(str::to_owned) }
            }
            ["favourites"] => MergeRule::Entries { key: |v| v.as_str().map(str::to_owned) },
            _ => MergeRule::ByKey,
        }
    }
}
