#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

//! The user's font library: the folders it watches, scanning them, font identity, the user's own
//! data about fonts, and queries over all of it. This crate has no UI.

pub mod id;

pub use id::FaceId;

pub mod marks;

pub use marks::{MarkId, MarksError, MarksIndex, MarksStore};
