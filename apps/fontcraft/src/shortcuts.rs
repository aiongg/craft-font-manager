//! Help › Keyboard Shortcuts: every command with its keys, read from the window's keymap and
//! grouped by the menu that lists it, in a read-only list with a search field.

use craft::egui::Context;
use craft::keymap::{CommandDef, CommandRef, Keymap};
use craft::menu::shortcuts::{HostedShortcuts, Options};
use craft::ui::dialog::DialogHost;
use craft::ui::runtime::commands;

use crate::words::LibraryWords;

/// Opens the list over the keys of `ctx`'s window, unless it is open already.
pub fn open(ctx: &Context, dialogs: &mut DialogHost, words: &LibraryWords) {
    let Some(keymap) = commands::keymap(ctx) else { return };
    let keymap = with_paths(&keymap, &crate::menus::paths(ctx, words));
    let options = Options::default().with(|options| {
        options.editable = false;
        options.summary = false;
        options.visible = Some(listed);
    });
    let _ = dialogs.open_unless_open(HostedShortcuts::new(keymap).options(options));
}

/// Forgets the list's answer once it closes.
pub fn take(dialogs: &mut DialogHost) {
    let _ = dialogs.take::<HostedShortcuts>();
}

/// The commands the list shows: the menus' and the library's own. The framework's component keys
/// (a list's, a text field's) are left out.
fn listed(def: &CommandDef) -> bool {
    !def.paths.is_empty() || def.command.id.starts_with("library.")
}

/// `keymap` with each command of the menus under its menu, in the menus' order, so the list
/// groups and orders them as the menus do.
fn with_paths(keymap: &Keymap, paths: &[(CommandRef, Vec<String>)]) -> Keymap {
    let mut catalog: Vec<(usize, CommandDef)> = keymap
        .catalog()
        .iter()
        .cloned()
        .map(|mut def| match paths.iter().position(|(command, _)| *command == def.command) {
            Some(at) => {
                def.paths = vec![paths[at].1.clone()];
                (at, def)
            }
            None => (usize::MAX, def),
        })
        .collect();
    catalog.sort_by_key(|(at, _)| *at);
    let catalog = catalog.into_iter().map(|(_, def)| def).collect();
    let mut shown = Keymap::new(catalog, keymap.scopes().clone(), keymap.platform())
        .with_typing_rule(keymap.typing_rule())
        .with_delete_keys(keymap.delete_keys())
        .with_overrides(keymap.overrides().clone());
    shown.set_holds(keymap.holds());
    shown
}
