//! Importing fonts: font files dropped on the window or picked with Import Fonts… are copied into
//! the standard folder, where the library's folder watcher finds them. Folders dropped on the
//! window are added to the library where they are. Fonts the library already has are asked about
//! once for the whole batch: keep both, use the one in the library, replace it, or skip them.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use craft::behavior::Selection;
use craft::egui::{Context, Ui};
use craft::host::Host;
use craft::i18n::Format;
use craft::theme::variant::Tone;
use craft::ui::choice::{Radio, RadioGroup};
use craft::ui::contract::{Bind, Gap, Politeness, Props as _, Scroll, Show as _, ShowContainer as _, announce};
use craft::ui::dialog::{Dialog, DialogHost, DialogId, DialogResult, DialogStack, PromptChoice, StackDialog, StandardPrompt, dialog_id};
use craft::ui::display::Text;
use craft::ui::layout_components::Stack;
use craft::ui::notices::{Notice, NoticeLayout};
use craft::ui::runtime::env::{Env, Label};
use craft::ui::runtime::words::CommonWords;
use craft::ui::sections::{DialogRole, FooterButton};
use craft_font_library::{FaceId, FamilyKey, ScannedFace, Snapshot, View, has_font_extension, read_file};

use super::marks_ui::{Edit, Mark, Request};
use super::{Action, Library, Place};
use crate::words::LibraryWords;

/// The key of the dialog that asks about fonts already in the library.
const DIALOG_KEY: &str = "import-clashes";
/// The ending of a copy being written; the library's walk skips such files.
const STAGING: &str = ".craft_tmp";
/// The highest number a kept copy's name gets before the copy gives up.
const MOST_NUMBERS: u32 = 999;

/// The imports under way and the note of the last one.
#[derive(Default)]
pub struct State {
    /// Batches waiting their turn, oldest first.
    queued: VecDeque<Batch>,
    /// The batch waiting for a standard folder to be chosen.
    waiting: Option<Batch>,
    /// The prompt that asks for a standard folder.
    prompt: Option<DialogId>,
    /// The check or the copy running in the background.
    running: Option<Receiver<Done>>,
    /// The checked batch whose fonts already in the library the dialog asks about.
    asking: Option<Plan>,
    /// What the last import did, until the user dismisses it.
    note: Option<Note>,
}

impl State {
    /// Whether nothing is under way or waiting for an answer.
    fn idle(&self) -> bool {
        self.waiting.is_none() && self.prompt.is_none() && self.running.is_none() && self.asking.is_none()
    }
}

/// Font files to import together, and the collection or tag they go in.
#[derive(Clone, Debug)]
struct Batch {
    files: Vec<PathBuf>,
    mark: Option<Mark>,
    /// Dropped files that are no fonts, for the note.
    ignored: usize,
}

/// A font file being imported, and the ids of its faces.
#[derive(Clone, Debug)]
struct Incoming {
    src: PathBuf,
    faces: Vec<FaceId>,
}

/// A font file being imported that the library already has.
#[derive(Clone, Debug)]
struct Clash {
    incoming: Incoming,
    /// The file already there: a copy of the same font, or a file of the same name in the
    /// standard folder.
    existing: PathBuf,
    /// The faces of `existing` that match.
    existing_faces: Vec<FaceId>,
}

/// A batch after its files were read.
#[derive(Clone, Debug)]
struct Plan {
    folder: PathBuf,
    mark: Option<Mark>,
    fresh: Vec<Incoming>,
    clashes: Vec<Clash>,
    unreadable: usize,
    ignored: usize,
}

impl Plan {
    /// Replace is offered only when every font already there is in the standard folder: the
    /// import never writes over a file elsewhere.
    fn can_replace(&self) -> bool {
        self.clashes.iter().all(|clash| clash.existing.starts_with(&self.folder))
    }
}

/// What to do with the fonts the library already has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// Copy the new one too, with a number after its name.
    KeepBoth,
    /// Copy nothing and select the font in the library.
    #[default]
    UseExisting,
    /// Write the new one over the file in the standard folder.
    Replace,
    /// Copy nothing.
    Skip,
}

/// What the background work hands back.
enum Done {
    Checked(Plan),
    Copied(Report),
}

/// What an import did.
#[derive(Debug, Default)]
struct Report {
    folder: PathBuf,
    mark: Option<Mark>,
    copied: usize,
    skipped: usize,
    existing: usize,
    unreadable: usize,
    ignored: usize,
    /// Each file that couldn't be copied, with the system's message.
    failed: Vec<(PathBuf, String)>,
    /// A file was written over in place, which a folder's time may not show.
    replaced: bool,
    /// The faces imported or used from the library, for the collection or tag.
    faces: Vec<FaceId>,
    /// The faces already in the library that the user chose to use, to select.
    select: Vec<FaceId>,
}

/// The note of the last import.
struct Note {
    tone: Tone,
    text: String,
    lines: Vec<String>,
}

/// Takes in `paths` dropped on the window or picked: folders are added to the library, font files
/// queued for import into the standard folder and, with `mark`, into that collection or tag;
/// other files are left out, and the note says so.
pub(super) fn begin(library: &mut Library, words: &LibraryWords, format: &Format, paths: Vec<PathBuf>, mark: Option<Mark>) {
    let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) = paths.into_iter().partition(|path| path.is_dir());
    if !folders.is_empty() {
        library.add_folders(folders);
    }
    let (fonts, others): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|path| has_font_extension(path));
    if fonts.is_empty() {
        if !others.is_empty() {
            let report = Report { ignored: others.len(), ..Report::default() };
            say(library, words, format, &report);
        }
        return;
    }
    library.import.queued.push_back(Batch { files: fonts, mark, ignored: others.len() });
}

/// Once a pass, before the window's other prompts are read: takes the answers to the import's
/// prompt and dialog, the background work's results, and starts the next batch when nothing is
/// under way.
pub(super) fn pump(library: &mut Library, host: &Host, dialogs: &mut DialogHost, words: &LibraryWords, cancel: &Label, format: &Format) {
    if let Some(id) = library.import.prompt
        && let Some(result) = dialogs.take_by_id::<StandardPrompt>(id)
    {
        library.import.prompt = None;
        match result {
            DialogResult::Ok(answer) if answer.choice == PromptChoice::Proceed => library.ask(Action::PickStandardFolder),
            _ => library.import.waiting = None,
        }
    }
    if let Some(running) = &library.import.running {
        match running.try_recv() {
            Ok(Done::Checked(plan)) => {
                library.import.running = None;
                if plan.clashes.is_empty() {
                    copy(library, host, plan, Choice::Skip);
                } else {
                    dialogs.open(ClashDialog::new(&plan, words, format));
                    library.import.asking = Some(plan);
                }
            }
            Ok(Done::Copied(report)) => {
                library.import.running = None;
                finish(library, words, format, report);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => library.import.running = None,
        }
    }
    if library.import.asking.is_some()
        && let Some(result) = dialogs.take::<ClashDialog>()
        && let Some(plan) = library.import.asking.take()
        && let DialogResult::Ok(choice) = result
    {
        copy(library, host, plan, choice);
    }
    if library.import.idle()
        && let Some(batch) = library.import.queued.pop_front()
    {
        match library.standard_folder() {
            Some(folder) => check(library, host, batch, folder),
            None => {
                let prompt = StandardPrompt::custom(words.import_folder_question.clone())
                    .title(words.import_folder_title.clone())
                    .paragraph(words.import_folder_note.clone())
                    .button(PromptChoice::Proceed, words.import_choose_folder.clone())
                    .button(PromptChoice::Cancel, cancel.clone());
                library.import.prompt = Some(dialogs.open(prompt));
                library.import.waiting = Some(batch);
            }
        }
    }
}

/// After the folder picker for the standard folder answered: the batch that waited for it goes
/// first when a folder was chosen, and is dropped when none was.
pub(super) fn folder_chosen(library: &mut Library) {
    if let Some(batch) = library.import.waiting.take()
        && library.standard_folder().is_some()
    {
        library.import.queued.push_front(batch);
    }
}

/// Reads the batch's files off the UI thread and finds the fonts the library already has.
fn check(library: &mut Library, host: &Host, batch: Batch, folder: PathBuf) {
    let snapshot = Arc::clone(&library.snapshot);
    let (send, receive) = channel();
    let wake = library.repaint.clone();
    host.jobs().spawn(
        "font-import",
        Box::new(move || {
            let _ = send.send(Done::Checked(plan(&snapshot, batch, folder)));
            wake.request_repaint();
        }),
    );
    library.import.running = Some(receive);
}

/// Copies the plan's files off the UI thread, doing `choice` with those the library has.
fn copy(library: &mut Library, host: &Host, plan: Plan, choice: Choice) {
    let (send, receive) = channel();
    let wake = library.repaint.clone();
    host.jobs().spawn(
        "font-import",
        Box::new(move || {
            let _ = send.send(Done::Copied(carry_out(plan, choice)));
            wake.request_repaint();
        }),
    );
    library.import.running = Some(receive);
}

/// The batch's files read and sorted: new to the library, already in it, or unreadable.
fn plan(snapshot: &Snapshot, batch: Batch, folder: PathBuf) -> Plan {
    let mut plan = Plan { folder, mark: batch.mark, fresh: Vec::new(), clashes: Vec::new(), unreadable: 0, ignored: batch.ignored };
    for src in batch.files {
        let Some(entry) = read_file(&src).filter(|entry| !entry.faces.is_empty()) else {
            plan.unreadable += 1;
            continue;
        };
        let incoming = Incoming { faces: entry.faces.iter().map(|face| face.id).collect(), src };
        let target = incoming.src.file_name().map(|name| plan.folder.join(name));
        match existing(snapshot, &entry.faces, &plan.folder, target.as_deref()) {
            Some((existing, existing_faces)) => plan.clashes.push(Clash { incoming, existing, existing_faces }),
            None => plan.fresh.push(incoming),
        }
    }
    plan
}

/// The file the library already has of `faces`, and its matching faces: a copy of the same face
/// (the library's identity by content), a face of the same PostScript name and version, or the
/// file `target` of the same name in the standard folder. A copy in `folder` comes first.
fn existing(snapshot: &Snapshot, faces: &[ScannedFace], folder: &Path, target: Option<&Path>) -> Option<(PathBuf, Vec<FaceId>)> {
    let mut found: Vec<(&Path, FaceId)> = Vec::new();
    for face in faces {
        if let Some(record) = snapshot.face(face.id) {
            found.extend(
                snapshot.copies(record).iter().filter_map(|&copy| snapshot.scanned(copy)).map(|(file, _)| (file.key.path.as_path(), face.id)),
            );
        } else if let (Some(name), Some(version)) = (&face.postscript_name, &face.version) {
            for file in &snapshot.files {
                let same = |other: &&ScannedFace| other.postscript_name.as_ref() == Some(name) && other.version.as_ref() == Some(version);
                found.extend(file.faces.iter().filter(same).map(|other| (file.key.path.as_path(), other.id)));
            }
        }
    }
    let path = match found.iter().find(|(path, _)| path.starts_with(folder)).or(found.first()) {
        Some((path, _)) => path.to_path_buf(),
        None => {
            let target = target.filter(|target| target.exists())?;
            let faces = snapshot.files.iter().find(|file| file.key.path == target).map(|file| file.faces.iter().map(|face| face.id).collect());
            return Some((target.to_path_buf(), faces.unwrap_or_default()));
        }
    };
    let mut ids: Vec<FaceId> = found.iter().filter(|(at, _)| *at == path).map(|(_, id)| *id).collect();
    ids.dedup();
    Some((path, ids))
}

/// Copies the new files into the plan's folder and does `choice` with the clashes.
fn carry_out(plan: Plan, choice: Choice) -> Report {
    let mut report = Report { folder: plan.folder.clone(), mark: plan.mark, unreadable: plan.unreadable, ignored: plan.ignored, ..Report::default() };
    let can_replace = plan.can_replace();
    let folder = &plan.folder;
    let keep = |report: &mut Report, incoming: Incoming| match free_name(folder, &incoming.src)
        .ok_or_else(no_free_name)
        .and_then(|target| copy_file(&incoming.src, &target))
    {
        Ok(()) => {
            report.copied += 1;
            report.faces.extend(incoming.faces);
        }
        Err(e) => report.failed.push((incoming.src, e.to_string())),
    };
    for incoming in plan.fresh {
        keep(&mut report, incoming);
    }
    for clash in plan.clashes {
        match choice {
            Choice::Skip => report.skipped += 1,
            Choice::KeepBoth => keep(&mut report, clash.incoming),
            Choice::UseExisting => use_existing(&mut report, clash),
            Choice::Replace if !can_replace || same_file(&clash.incoming.src, &clash.existing) => use_existing(&mut report, clash),
            Choice::Replace => match copy_file(&clash.incoming.src, &clash.existing) {
                Ok(()) => {
                    report.copied += 1;
                    report.replaced = true;
                    report.faces.extend(clash.incoming.faces);
                }
                Err(e) => report.failed.push((clash.incoming.src, e.to_string())),
            },
        }
    }
    report
}

fn use_existing(report: &mut Report, clash: Clash) {
    report.existing += 1;
    report.faces.extend(&clash.existing_faces);
    report.select.extend(clash.existing_faces);
}

fn no_free_name() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::AlreadyExists, "no free file name")
}

/// Whether `a` and `b` are the same file.
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Where a copy of `src` goes in `folder`: its own name, else the name with " 2", " 3" and so on
/// after its stem.
fn free_name(folder: &Path, src: &Path) -> Option<PathBuf> {
    let name = src.file_name()?;
    let plain = folder.join(name);
    if !plain.exists() {
        return Some(plain);
    }
    let stem = Path::new(name).file_stem()?.to_string_lossy();
    let extension = Path::new(name).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..=MOST_NUMBERS).map(|n| folder.join(format!("{stem} {n}{extension}"))).find(|path| !path.exists())
}

/// Copies `src` to `target` through a staging file beside it, so the library never reads half a
/// font; a file at `target` is replaced.
fn copy_file(src: &Path, target: &Path) -> std::io::Result<()> {
    let mut staging = target.as_os_str().to_owned();
    staging.push(STAGING);
    let staging = PathBuf::from(staging);
    let result = std::fs::copy(src, &staging).and_then(|_| std::fs::rename(&staging, target));
    if result.is_err() {
        let _ = std::fs::remove_file(&staging);
    }
    result
}

/// Takes in the result of a copy: the collection or tag gets the fonts, the fonts the user chose
/// to use from the library are selected, and the note says what happened.
fn finish(library: &mut Library, words: &LibraryWords, format: &Format, report: Report) {
    if report.replaced {
        library.service.rescan();
    }
    if let Some(mark) = report.mark
        && !report.faces.is_empty()
    {
        library.ask(Action::Marks(Request::Edit(Edit::Add(mark, report.faces.clone()))));
    }
    let mut keys: Vec<FamilyKey> = Vec::new();
    for id in &report.select {
        if let Some(family) = library.snapshot.face(*id).and_then(|face| library.snapshot.family_of(face))
            && !keys.contains(&family.key)
        {
            keys.push(family.key.clone());
        }
    }
    if let Some(lead) = keys.first().cloned() {
        if !matches!(library.place, Place::Library(_)) {
            library.place = Place::Library(View::All);
        }
        library.selection = Selection::new(keys, Some(lead.clone()), Some(lead));
    }
    say(library, words, format, &report);
}

/// Sets the note of `report` and reads it out.
fn say(library: &mut Library, words: &LibraryWords, format: &Format, report: &Report) {
    let count = |n: usize| (n as u64, format.integer(n as u64));
    let mut lines = Vec::new();
    for (n, word) in [
        (report.skipped, &words.import_skipped),
        (report.existing, &words.import_existing),
        (report.unreadable, &words.import_unreadable),
        (report.ignored, &words.import_ignored),
    ] {
        if n > 0 {
            let (n, shown) = count(n);
            lines.push(word.text(n, &shown));
        }
    }
    for (file, error) in &report.failed {
        let name = file.file_name().map_or_else(|| file.display().to_string(), |name| name.to_string_lossy().into_owned());
        lines.push(words.import_failed.fill(&[("file", &name), ("error", error)]).to_string());
    }
    let (tone, text) = if report.copied > 0 {
        let (n, shown) = count(report.copied);
        let folder = report.folder.file_name().map_or_else(|| report.folder.display().to_string(), |name| name.to_string_lossy().into_owned());
        let tone = if report.failed.is_empty() { Tone::Good } else { Tone::Warn };
        (tone, craft::i18n::fmt(&words.import_done.text(n, &shown), &[("folder", &folder)]))
    } else if report.existing > 0 || report.skipped > 0 || (report.failed.is_empty() && report.unreadable == 0 && report.ignored > 0) {
        // Nothing went wrong: the first line says what happened instead.
        (Tone::Info, lines.remove(0))
    } else {
        (Tone::Warn, words.import_none.as_str().to_owned())
    };
    let spoken = std::iter::once(text.as_str()).chain(lines.iter().map(String::as_str)).collect::<Vec<_>>().join(" ");
    announce(&library.repaint, spoken, Politeness::Polite);
    library.import.note = Some(Note { tone, text, lines });
    library.repaint.request_repaint();
}

/// The note of the last import over the view, until dismissed.
pub(super) fn notice(ui: &mut Ui, library: &mut Library) {
    let Some(note) = &library.import.note else { return };
    let out = Notice::new(note.tone, note.text.clone()).layout(NoticeLayout::Bar).lines(note.lines.clone()).dismiss().show(ui);
    if out.dismissed {
        library.import.note = None;
    }
}

/// The dialog that asks once for the whole batch what to do with the fonts the library already
/// has.
pub struct ClashDialog {
    text: String,
    lines: Vec<String>,
    replace: bool,
    choice: Choice,
    open: bool,
}

impl ClashDialog {
    fn new(plan: &Plan, words: &LibraryWords, format: &Format) -> ClashDialog {
        let n = plan.clashes.len() as u64;
        let lines = plan
            .clashes
            .iter()
            .map(|clash| {
                let file = clash
                    .incoming
                    .src
                    .file_name()
                    .map_or_else(|| clash.incoming.src.display().to_string(), |name| name.to_string_lossy().into_owned());
                words.import_clash_line.fill(&[("file", &file), ("existing", &clash.existing.display().to_string())]).to_string()
            })
            .collect();
        ClashDialog {
            text: words.import_clash_text.text(n, &format.integer(n)),
            lines,
            replace: plan.can_replace(),
            choice: Choice::default(),
            open: true,
        }
    }

    fn body(&mut self, ui: &mut Ui, words: &LibraryWords) {
        Stack::new().fill().scroll(Scroll::vertical()).show(ui, |ui, _| {
            Text::new(self.text.clone()).show(ui);
            for line in &self.lines {
                Text::new(line.clone()).show(ui);
            }
            RadioGroup::new(words.import_clash_choice.clone(), Bind::bound(&mut self.choice)).show(ui, |ui, _| {
                Stack::new().gap(Gap::None).show(ui, |ui, _| {
                    Radio::new(Choice::KeepBoth).label(words.import_keep_both.clone()).show(ui);
                    Radio::new(Choice::UseExisting).label(words.import_use_existing.clone()).show(ui);
                    if self.replace {
                        Radio::new(Choice::Replace).label(words.import_replace.clone()).show(ui);
                    }
                    Radio::new(Choice::Skip).label(words.import_skip.clone()).show(ui);
                });
            });
        });
    }
}

impl StackDialog for ClashDialog {
    type Result = Choice;

    fn id(&self) -> DialogId {
        dialog_id(DIALOG_KEY)
    }

    fn key(&self) -> Option<&str> {
        Some(DIALOG_KEY)
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<Choice>> {
        let env = Env::of(ui);
        let words = env.words::<LibraryWords>().clone();
        let cancel = env.words::<CommonWords>().cancel.clone();
        let mut open = self.open;
        let shown = Dialog::new(words.import_clash_title.clone())
            .opened(Bind::bound(&mut open))
            .resizable(true)
            .buttons([FooterButton::new(words.import_go.clone(), DialogRole::Accept), FooterButton::new(cancel, DialogRole::Cancel)])
            .show(ui, |ui, _| self.body(ui, &words));
        self.open = open;
        shown.output.closed.map(|_| match shown.output.picked {
            Some(0) => DialogResult::Ok(self.choice),
            _ => DialogResult::Cancel,
        })
    }

    fn confirm(&mut self, _: &Context) -> Option<Choice> {
        Some(self.choice)
    }
}
