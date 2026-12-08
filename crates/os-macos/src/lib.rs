#![cfg(target_os = "macos")]

//! The CoreText calls the font activation needs on macOS: registering and unregistering font
//! files for the user's session. This is the only crate of the workspace that may use `unsafe`.
//! The crate is empty on other systems.
