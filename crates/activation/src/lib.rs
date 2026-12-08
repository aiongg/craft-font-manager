#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

//! Font activation: making fonts of the user's library available to every app of the user, and
//! undoing it. This crate holds the ledger of what is activated, the operating-system backends
//! and the recovery that settles the ledger and the system after a crash. It has no UI.
