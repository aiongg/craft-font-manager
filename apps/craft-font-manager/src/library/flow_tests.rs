//! The library in a headless window: a folder of two fonts, a new collection, one family added to
//! it the way the family menu adds it, and the collection's view.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use craft::behavior::{DisplayOrder as _, Selection};
use craft::egui::{Key, Modifiers};
use craft::host::{AppInfo, Host};
use craft::ui::runtime::commands::FireSource;
use craft::ui::runtime::env::{Env, WindowKey};
use craft::ui::runtime::words::CommonWords;
use craft::ui::shell::{AppShell, Slot, SlotSize, WindowDialogs};
use craft::ui::testing::{Fixture, Room};
use craft_font_library::{MarksStore, View};
use epaint_default_fonts::{HACK_REGULAR, UBUNTU_LIGHT};

use super::commands::LibraryCommand;
use super::marks_ui::{Edit, Mark, Request};
use super::{Action, Library, Place, sidebar, view};
use crate::words::LibraryWords;

/// How long the library service may take to read the folder.
const READ_WAIT: Duration = Duration::from_secs(20);

/// A folder of its own under the system's temporary folder, removed when dropped.
struct TempFolder(PathBuf);

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type Shared = Rc<RefCell<Option<Library>>>;

/// The window the app shows over `library`: the sidebar beside the families, and the dialogs.
fn window(library: Shared, host: Arc<Host>) -> impl FnMut(&mut craft::egui::Ui) + 'static {
    move |ui| {
        let mut held = library.borrow_mut();
        let Some(library) = held.as_mut() else { return };
        library.sync(true);
        let env = Env::of(ui);
        let words = env.words::<LibraryWords>().clone();
        let cancel = env.words::<CommonWords>().cancel.clone();
        let body_words = words.clone();
        AppShell::new(WindowKey::main())
            .start(
                Slot::new("library").size(SlotSize::Content),
                |library: &Library| Some(library.sidebar_version()),
                |ui, _, library: &mut Library| sidebar::show(ui, library),
            )
            .body(move |ui, _, library: &mut Library| view::families(ui, library, &body_words))
            .show(ui, library);
        WindowDialogs::of(ui.ctx(), &WindowKey::main()).with(|dialogs| library.act(&host, dialogs, &words, &cancel, env.format()));
    }
}

/// Whether `name` is on screen: a control's accessible name, or painted text.
fn on_screen(fx: &Fixture, name: &str) -> bool {
    fx.by_label(name).is_some() || fx.texts().iter().any(|painted| painted.text == name)
}

/// The painted texts, for a failure's message.
fn seen(fx: &Fixture) -> Vec<String> {
    fx.texts().iter().map(|painted| painted.text.clone()).collect()
}

fn names(library: &mut Library) -> Vec<String> {
    let families = library.families();
    (0..families.len()).filter_map(|at| families.family(at).map(|f| f.name.to_string())).collect()
}

#[test]
fn a_family_added_to_a_new_collection_is_all_its_view_lists() {
    let folder = TempFolder(std::env::temp_dir().join(format!("craft-font-manager-flow-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&folder.0);
    std::fs::create_dir_all(&folder.0).expect("the folder is made");
    std::fs::write(folder.0.join("Hack-Regular.ttf"), HACK_REGULAR).expect("a font is written");
    std::fs::write(folder.0.join("Ubuntu-Light.ttf"), UBUNTU_LIGHT).expect("a font is written");
    let mut marks = MarksStore::in_memory();
    marks.add_folder(&folder.0).expect("the folder is added");

    let host = Arc::new(Host::builder(AppInfo { id: "flow-test", name: "Flow test", version: "0" }).build());
    let shared: Shared = Rc::new(RefCell::new(None));
    let mut fx = Fixture::new(window(Rc::clone(&shared), Arc::clone(&host)));
    fx.in_room(Room::Window).host(Arc::clone(&host));
    *shared.borrow_mut() = Some(Library::with_marks(fx.ctx(), "en", marks, None));

    // The library lists both families once the service has read the folder.
    let started = Instant::now();
    loop {
        fx.settle();
        if shared.borrow().as_ref().is_some_and(|library| library.snapshot.families.len() == 2) || started.elapsed() > READ_WAIT {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    fx.settle();
    let mut listed = names(shared.borrow_mut().as_mut().expect("the library is open"));
    listed.sort();
    assert_eq!(listed, ["Hack", "Ubuntu"]);
    assert!(on_screen(&fx, "Hack") && on_screen(&fx, "Ubuntu"), "both families are on screen: {:?}", seen(&fx));

    // New Collection, then the family menu's Add to Collection for Hack.
    shared.borrow_mut().as_mut().expect("open").run(fx.ctx(), LibraryCommand::NewCollection, FireSource::Menu);
    fx.settle();
    fx.key(Key::Escape, Modifiers::NONE).settle();
    {
        let mut held = shared.borrow_mut();
        let library = held.as_mut().expect("open");
        let collection = library.marks.data().collections.first().map(|c| c.id).expect("the collection is made");
        let hack = library.snapshot.families.iter().find(|f| &*f.name == "Hack").map(|f| f.key.clone()).expect("Hack is listed");
        let faces = view::faces_of(&library.snapshot, &[hack]);
        library.ask(Action::Marks(Request::Edit(Edit::Add(Mark::Collection(collection), faces))));
    }
    fx.settle();

    // A family that the next view won't list is selected.
    {
        let mut held = shared.borrow_mut();
        let library = held.as_mut().expect("open");
        let ubuntu = library.snapshot.families.iter().find(|f| &*f.name == "Ubuntu").map(|f| f.key.clone()).expect("Ubuntu is listed");
        library.selection = Selection::single(ubuntu);
    }
    fx.settle();

    // Picking the collection in the sidebar lists Hack alone.
    let name = shared.borrow().as_ref().and_then(|l| l.marks.data().collections.first().map(|c| c.name.clone())).expect("named");
    let row = fx.by_label(&name).expect("the collection is in the sidebar");
    fx.click(&row).settle();
    let mut held = shared.borrow_mut();
    let library = held.as_mut().expect("open");
    assert!(matches!(library.place, Place::Library(View::Collection(_))), "the collection is shown: {:?}", library.place);
    assert_eq!(names(library), ["Hack"]);
    assert!(library.selection.items.is_empty(), "the selection holds only shown families: {:?}", library.selection.items);
    assert_eq!(library.shown, (1, 0));
    drop(held);
    fx.settle();
    assert!(on_screen(&fx, "Hack") && !on_screen(&fx, "Ubuntu"), "only the collection's family is on screen: {:?}", seen(&fx));
}
