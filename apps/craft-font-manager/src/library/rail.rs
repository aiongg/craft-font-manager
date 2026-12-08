//! The icon rail at the window's reading start: Show Sidebar, Add Folder and Settings, one
//! roving group of buttons that fire their commands.

use std::num::NonZeroU8;

use craft::behavior::IconId;
use craft::egui::Ui;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{IconButton, ToggleButton};
use craft::ui::contract::{Props as _, Show as _, ShowContainer as _};
use craft::ui::runtime::env::Env;

use super::Library;
use super::commands::LibraryCommand;
use crate::words::LibraryWords;

/// The rail's buttons, one to a row.
const BUTTONS: NonZeroU8 = match NonZeroU8::new(3) {
    Some(rows) => rows,
    None => NonZeroU8::MIN,
};

/// The version of what the rail shows beside its commands' states.
pub fn version(library: &Library) -> u64 {
    u64::from(library.activation_ui.settings.open)
}

/// Shows the rail; Settings shows as pressed while the settings window is open.
pub fn show(ui: &mut Ui, library: &Library) {
    let words = Env::of(ui).words::<LibraryWords>().clone();
    let settings_open = library.activation_ui.settings.open;
    Bar::new(words.rail.clone(), BarKind::Tool).rows(BUTTONS).show(ui, |ui, _| {
        ToggleButton::command(LibraryCommand::ToggleSidebar).icon(IconId::new("panel_left")).icon_only().show(ui);
        IconButton::command(IconId::new("new_folder"), LibraryCommand::AddFolder).show(ui);
        IconButton::command(IconId::new("settings"), LibraryCommand::Settings).selected(settings_open).show(ui);
    });
}
