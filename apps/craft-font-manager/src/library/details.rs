//! The details pane beside the families: the selected family's name and a close button.

use craft::behavior::IconId;
use craft::egui::Ui;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Show as _, ShowContainer as _};
use craft::ui::display::Text;
use craft::ui::runtime::env::Env;
use craft::ui::style::TypeRole;
use craft_font_library::FamilyKey;

use super::Library;
use super::commands::LibraryCommand;
use crate::words::LibraryWords;

/// What the details pane keeps between frames.
#[derive(Debug, Default)]
pub struct State {
    /// The family the user closed the pane on; selecting another one shows it again.
    pub(crate) closed_on: Option<FamilyKey>,
}

/// Fills the details pane for the family it shows.
pub fn show(ui: &mut Ui, library: &mut Library) {
    let words = Env::of(ui).words::<LibraryWords>().clone();
    let key = library.details_family();
    let name = key.and_then(|key| library.snapshot.family(&key).map(|family| family.name.to_string())).unwrap_or_default();
    Bar::new(words.details.clone(), BarKind::Tool)
        .trailing(|ui, _| {
            IconButton::command(IconId::new("close"), LibraryCommand::CloseDetails).show(ui);
        })
        .show(ui, |ui, _| {
            Text::new(name.clone()).role(TypeRole::BodyStrong).show(ui);
        });
}
