//! The top bar: the library's search field and the sort and filter popover.

use craft::behavior::IconId;
use craft::egui::{Id, Ui};
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{Bind, Gap, Props as _, RowAlign, Show as _, ShowContainer as _};
use craft::ui::layout_components::Stack;
use craft::ui::popover::Popover;
use craft::ui::runtime::env::Env;
use craft::ui::text::TextField;

use super::smart_ui::Ask;
use super::{Action, Library, Place};
use crate::prefs::{GroupBy, LibraryView, SortBy};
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
    let mut ask = None;
    Bar::new(words.top_bar.clone(), BarKind::Tool).tab_stops().gap(Gap::Item).align(RowAlign::Center).show(ui, |ui, _| {
        TextField::search(words.search.clone(), Bind::bound(&mut library.search))
            .placeholder(words.search_hint.clone())
            .id(search_id())
            .enabled(in_library)
            .show(ui);
        let filter =
            IconButton::new(IconId::new("funnel")).label(words.sort_filter.clone()).selected(changed(&library.view)).enabled(in_library).show(ui);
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
}

/// Whether the popover's settings differ from their defaults, which the filter button shows.
fn changed(view: &LibraryView) -> bool {
    let default = LibraryView::default();
    (view.sort, view.group, view.show_non_text, view.script_covers) != (default.sort, default.group, default.show_non_text, default.script_covers)
}

/// The popover the filter button opens: the sort, the grouping, whether symbol, maths and emoji
/// fonts show, whether the script filter keeps every family that covers the script, then Save
/// Search as Smart Filter.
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
            RadioGroup::new(words.group_by.clone(), Bind::bound(&mut view.group)).show(ui, |ui, _| {
                Radio::new(GroupBy::None).label(words.group_none.clone()).show(ui);
                Radio::new(GroupBy::Category).label(words.group_category.clone()).show(ui);
                Radio::new(GroupBy::Script).label(words.group_script.clone()).show(ui);
            });
            Checkbox::new(Bind::bound(&mut view.show_non_text)).label(words.show_non_text.clone()).show(ui);
            Checkbox::new(Bind::bound(&mut view.script_covers)).label(words.script_covers.clone()).show(ui);
            let save = Button::new(words.smart_save_search.clone()).enabled(reason.is_none());
            let save = if let Some(reason) = &reason { save.tooltip(reason.clone()) } else { save };
            if save.show(ui).clicked() {
                ask = Some(Action::Smart(Ask::FromSearch(search.clone())));
            }
        });
    });
    ask
}
