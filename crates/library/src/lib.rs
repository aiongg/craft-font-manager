#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

//! The user's font library: the folders it watches, scanning them, font identity, the user's own
//! data about fonts, and queries over all of it. This crate has no UI.

pub mod activity;
pub mod cache;
pub mod check;
pub mod face;
pub mod facts;
pub mod id;
pub mod scan;
pub mod service;
pub mod snapshot;
pub mod traits;
pub mod watch;

pub mod marks;
pub mod query;

pub use activity::{ActivationIndex, FaceActivity, FamilyActivity};
pub use check::{Check, Issue, check};
pub use face::{FaceCopy, FaceFlags, FaceRecord, FamilyKey, Origin, Origins, ScannedFace};
pub use facts::{ColourFacts, FaceFacts, Feature, Heights};
pub use id::{FaceId, FileKey, Stamp};
pub use marks::{MarkId, MarksError, MarksIndex, MarksStore};
pub use query::{
    ACTIVATION, Counts, FacetCounts, Group, GroupKey, Grouping, Problem, QueryEngine, RECENT_DAYS, Request, Results, SidebarItem, Sort, View, Warning,
};
pub use scan::{FileEntry, Found, analyze_file, read_file, scan, walk};
pub use service::{LibraryService, Options, Progress, Status, Wake};
pub use snapshot::{ClassHints, Family, Installed, Replaced, Snapshot};
pub use traits::{Category, Class, Traits, analyze, family_category, family_primary_script, family_tags, tag_names};
pub use watch::WatchMode;
