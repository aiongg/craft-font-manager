//! The top bar: the app menu at the reading start, the library's search field with the sort and
//! filter popover in the middle, and the help menu at the reading end.

use craft::behavior::IconId;
use craft::egui::{Id, Ui};
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::choice::{Radio, RadioGroup};
use craft::ui::contract::{Bind, Gap, Props as _, RowAlign, Show as _, ShowContainer as _, Trigger};
use craft::ui::display::Divider;
use craft::ui::layout_components::Stack;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::popover::Popover;
use craft::ui::runtime::env::Env;
use craft::ui::text::TextField;

use super::commands::LibraryCommand;
use super::smart_ui::Ask;
use super::{Action, Library, Place};
use crate::prefs::SortBy;
use crate::words::LibraryWords;

/// What the top bar keeps between frames.
#[derive(Debug, Default)]
pub struct State {
    /// The sort and filter popover is open.
    filter_open: bool,
}

/// The id of the library's search field, which Find focuses.
pub(super) fn search_id() -> Id {
    Id::unique("library-search")
}

/// Shows the top bar.
pub fn show(ui: &mut Ui, library: &mut Library) {
    let words = Env::of(ui).words::<LibraryWords>().clone();
    let in_library = matches!(library.place, Place::Library(_));
    let (mut ask, mut about) = (None, false);
    Bar::new(words.top_bar.clone(), BarKind::Tool)
        .tab_stops()
        .gap(Gap::Item)
        .align(RowAlign::Center)
        .leading(|ui, _| {
            let opener = IconButton::new(IconId::new("menu")).label(words.app_menu.clone()).show(ui);
            Menu::new(words.app_menu.clone()).opened_by(&opener, Trigger::Click).show(ui, |ui, _| {
                for command in [LibraryCommand::AddFolder, LibraryCommand::NewCollection, LibraryCommand::NewTag, LibraryCommand::NewSmartFilter] {
                    MenuItem::command(command).show(ui);
                }
                Divider::horizontal().show(ui);
                MenuItem::command(LibraryCommand::DeactivateAll).show(ui);
                Divider::horizontal().show(ui);
                MenuItem::command(LibraryCommand::Settings).show(ui);
            });
        })
        .trailing(|ui, _| {
            let opener = IconButton::new(IconId::new("info")).label(words.help.clone()).show(ui);
            Menu::new(words.help.clone()).opened_by(&opener, Trigger::Click).show(ui, |ui, _| {
                about |= MenuItem::new(words.about.clone()).show(ui).ran;
            });
        })
        .show(ui, |ui, _| {
            TextField::search(words.search.clone(), Bind::bound(&mut library.search))
                .placeholder(words.search_hint.clone())
                .id(search_id())
                .enabled(in_library)
                .show(ui);
            let filter = IconButton::new(IconId::new("funnel"))
                .label(words.sort_filter.clone())
                .selected(library.view.sort != SortBy::default())
                .enabled(in_library)
                .show(ui);
            if filter.clicked() {
                library.topbar.filter_open = !library.topbar.filter_open;
            }
            if let Some(action) = filter_popover(ui, library, &words, &filter) {
                ask = Some(action);
            }
        });
    if let Some(action) = ask {
        library.ask(action);
    }
    if about {
        library.ask(Action::About);
    }
}

/// The popover the filter button opens: the sort, then Save Search as Smart Filter.
fn filter_popover(ui: &mut Ui, library: &mut Library, words: &LibraryWords, opener: &craft::egui::Response) -> Option<Action> {
    let reason = if library.marks().read_only().is_some() {
        Some(words.smart_read_only.clone())
    } else if library.search.trim().is_empty() {
        Some(words.smart_search_needed.clone())
    } else {
        None
    };
    let mut ask = None;
    let (view, search) = (&mut library.view, &library.search);
    Popover::new(words.sort_filter.clone(), Bind::bound(&mut library.topbar.filter_open)).opened_by(opener).show(ui, |ui, _| {
        Stack::new().gap(Gap::Item).show(ui, |ui, _| {
            RadioGroup::new(words.sort.clone(), Bind::bound(&mut view.sort)).show(ui, |ui, _| {
                Radio::new(SortBy::Name).label(words.sort_name.clone()).show(ui);
                Radio::new(SortBy::RecentlyAdded).label(words.sort_recent.clone()).show(ui);
                Radio::new(SortBy::Styles).label(words.sort_styles.clone()).show(ui);
            });
            let save = Button::new(words.smart_save_search.clone()).enabled(reason.is_none());
            let save = if let Some(reason) = &reason { save.tooltip(reason.clone()) } else { save };
            if save.show(ui).clicked() {
                ask = Some(Action::Smart(Ask::FromSearch(search.clone())));
            }
        });
    });
    ask
}
