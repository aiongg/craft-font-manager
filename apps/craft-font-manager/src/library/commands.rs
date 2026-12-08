//! The library's commands: what the keys, the buttons, the menus and the tiles' hover actions
//! run, and the state each shows. They are app commands: the window hands them to
//! [`Library::run`] after the pass that fired them.

use craft::egui::Context;
use craft::font_manager::FontsCommand;
use craft::ui::contract::{CommandSet, Tracked};
use craft::ui::runtime::commands::{CommandState, CommandStates, FireSource, fire};
use craft::ui::runtime::env::Label;
use craft::ui::runtime::focus::{self, FocusTarget};

use super::activation::{Change, Target};
use craft_font_activation::Request as ActivationRequest;

use super::marks_ui::{self, Request};
use super::smart_ui::Ask;
use super::{Action, Library, Place};
use crate::prefs::SAMPLE_SIZE;
use crate::words::LibraryWords;

/// The library's commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "library")]
pub enum LibraryCommand {
    /// Move the keyboard focus to the search field of the view shown.
    #[command(label = "Find", icon = "search", default = "Cmd+F")]
    Find,
    /// Mark the selected families as favourites, or unmark them when all are.
    #[command(label = "Toggle Favourite", icon = "star")]
    ToggleFavourite,
    /// Ask for a folder to add to the library.
    #[command(label = "Add Folder…", icon = "new_folder")]
    AddFolder,
    /// Make a collection and start naming it.
    #[command(label = "New Collection", icon = "plus")]
    NewCollection,
    /// Make a tag and start naming it.
    #[command(label = "New Tag", icon = "plus")]
    NewTag,
    /// Open the smart filter editor on a new filter.
    #[command(label = "New Smart Filter…", icon = "funnel")]
    NewSmartFilter,
    /// Activate the selected families, or the sidebar item a context menu was opened on.
    #[command(label = "Activate", icon = "success", default = "Cmd+Shift+A")]
    Activate,
    /// Deactivate the selected families, or the sidebar item a context menu was opened on.
    #[command(label = "Deactivate", icon = "circle", default = "Cmd+Shift+D")]
    Deactivate,
    /// Deactivate the selected families when all their faces are active, else activate them.
    #[command(label = "Toggle Active", icon = "success")]
    ToggleActive,
    /// Show the styles of the selected family, or of the family a context menu was opened on.
    #[command(label = "Show Styles", icon = "list")]
    ShowStyles,
    /// Close the styles list and show the families again.
    #[command(label = "Back to Families", icon = "chevron_left", default = "Escape")]
    CloseStyles,
    /// Deactivate every font the app activated.
    #[command(label = "Deactivate All Now", icon = "circle")]
    DeactivateAll,
    /// Stop wanting the active fonts whose files are gone from the library.
    #[command(label = "Forget Missing", icon = "close")]
    ForgetMissing,
    /// Try the active fonts the system refused again.
    #[command(label = "Retry", icon = "refresh")]
    RetryActivation,
    /// Put the activation record's backup in place of one that can't be used.
    #[command(label = "Restore Backup", icon = "undo")]
    RestoreActivationBackup,
    /// Open the settings.
    #[command(label = "Settings…", icon = "settings", default = "Cmd+,")]
    Settings,
    /// Show the sidebar beside the families, or hide it.
    #[command(label = "Show Sidebar", icon = "panel_left", default = "Cmd+Alt+S")]
    ToggleSidebar,
    /// Show the details pane of the selected family again after it was closed.
    #[command(label = "Show Details", icon = "info", default = "Cmd+I")]
    ShowDetails,
    /// Close the details pane; the family stays selected.
    #[command(label = "Close Details", icon = "close")]
    CloseDetails,
    /// Set the sample size and the sample text back to their defaults.
    #[command(label = "Reset Preview", icon = "reset")]
    ResetPreview,
}

/// What the command states were made from, so they change only when it does.
#[derive(Clone, Debug, PartialEq, Eq)]
struct StatesKey {
    writable: bool,
    in_library: bool,
    selected: bool,
    styles_open: bool,
    sidebar_shown: bool,
    details_shown: bool,
    /// The sample size and text are their defaults.
    preview_default: bool,
    /// Why activation can't be changed.
    refused: Option<String>,
}

/// The command states the window hands the runtime each frame.
#[derive(Default)]
pub struct Commands {
    key: Option<StatesKey>,
    states: Tracked<CommandStates>,
}

impl Commands {
    /// The states for the runtime's frame input.
    pub fn states(&self) -> &Tracked<CommandStates> {
        &self.states
    }

    /// Brings the states up to date with `library`, in the words of `words`.
    pub fn update(&mut self, library: &Library, words: &LibraryWords) {
        let key = StatesKey {
            writable: library.marks().read_only().is_none(),
            in_library: matches!(library.place, Place::Library(_)),
            selected: !library.selection.items.is_empty(),
            styles_open: library.styles.open.is_some(),
            sidebar_shown: library.sidebar_shown(),
            details_shown: library.details_family().is_some(),
            preview_default: library.view.size == SAMPLE_SIZE && library.view.sample.is_empty(),
            refused: library.activation.refused(words).map(|why| why.as_str().to_owned()),
        };
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key.clone());
        let writable = |hint: &Label| {
            let state = CommandState::new().enabled(key.writable);
            if key.writable { state } else { state.hint(hint.as_str()) }
        };
        self.states.edit(|states| {
            states.set(LibraryCommand::ToggleFavourite, writable(&words.marks_read_only).enabled(key.writable && key.in_library && key.selected));
            states.set(LibraryCommand::AddFolder, writable(&words.marks_read_only));
            states.set(LibraryCommand::NewCollection, writable(&words.marks_read_only));
            states.set(LibraryCommand::NewTag, writable(&words.marks_read_only));
            states.set(LibraryCommand::NewSmartFilter, writable(&words.smart_read_only));
            states.set(LibraryCommand::CloseStyles, CommandState::new().enabled(key.styles_open));
            states.set(LibraryCommand::ShowStyles, CommandState::new().enabled(key.in_library));
            states.set(LibraryCommand::ToggleSidebar, CommandState::new().checked(key.sidebar_shown));
            states.set(LibraryCommand::ShowDetails, CommandState::new().enabled(key.in_library && key.selected && !key.details_shown));
            states.set(LibraryCommand::CloseDetails, CommandState::new().enabled(key.details_shown));
            states.set(LibraryCommand::ResetPreview, CommandState::new().enabled(key.in_library && !key.preview_default));
            // A context menu gives these a target of its own, so they don't wait for a selection.
            let activation = match &key.refused {
                Some(why) => CommandState::new().enabled(false).hint(why.as_str()),
                None => CommandState::new(),
            };
            for command in [LibraryCommand::Activate, LibraryCommand::Deactivate, LibraryCommand::ToggleActive, LibraryCommand::DeactivateAll] {
                states.set(command, activation.clone());
            }
        });
    }
}

impl Library {
    /// Carries out `command`, fired from `source`; `ctx` is the window's.
    pub fn run(&mut self, ctx: &Context, command: LibraryCommand, source: FireSource) {
        match command {
            LibraryCommand::Find => match self.place {
                // The Fonts panel focuses its own search field.
                Place::Source(_) => {
                    fire(ctx, FontsCommand::Find, source);
                }
                Place::Library(_) => {
                    focus::request(ctx, FocusTarget::Id(super::topbar::search_id()));
                }
            },
            LibraryCommand::ToggleFavourite => {
                let faces = super::view::faces_of(&self.snapshot, &self.selection.items);
                if !faces.is_empty() {
                    let edit = marks_ui::favourite_edit(&self.marks, faces);
                    self.ask(Action::Marks(Request::Edit(edit)));
                }
            }
            LibraryCommand::AddFolder => self.ask(Action::PickFolder),
            LibraryCommand::NewCollection => self.ask(Action::Marks(Request::Create { collection: true, faces: Vec::new() })),
            LibraryCommand::NewTag => self.ask(Action::Marks(Request::Create { collection: false, faces: Vec::new() })),
            LibraryCommand::NewSmartFilter => self.ask(Action::Smart(Ask::New)),
            LibraryCommand::Activate | LibraryCommand::Deactivate | LibraryCommand::ToggleActive => {
                let change = match command {
                    LibraryCommand::Activate => Change::Activate,
                    LibraryCommand::Deactivate => Change::Deactivate,
                    _ => Change::Toggle,
                };
                let menu = if source == FireSource::Menu { self.menu_target.take() } else { None };
                let target = menu.unwrap_or_else(|| Target::Families(self.selection.items.clone()));
                self.change_activation(&target, change);
            }
            LibraryCommand::ShowStyles => self.open_styles_for_command(source == FireSource::Menu),
            LibraryCommand::CloseStyles => self.close_styles(),
            LibraryCommand::DeactivateAll => self.deactivate_all(),
            LibraryCommand::ForgetMissing => self.activation.request(ActivationRequest::ForgetMissing),
            LibraryCommand::RetryActivation => self.activation.request(ActivationRequest::RetryActivation),
            LibraryCommand::RestoreActivationBackup => self.activation.request(ActivationRequest::RestoreBackup),
            LibraryCommand::Settings => self.activation_ui.settings.open = true,
            LibraryCommand::ToggleSidebar => {
                self.settings.lock().update(|prefs| prefs.sidebar.shown = !prefs.sidebar.shown);
            }
            LibraryCommand::ShowDetails => self.details.closed_on = None,
            LibraryCommand::CloseDetails => self.details.closed_on = self.selection_lead(),
            LibraryCommand::ResetPreview => {
                self.view.size = SAMPLE_SIZE;
                self.view.sample.clear();
                self.save_view();
            }
        }
    }
}
