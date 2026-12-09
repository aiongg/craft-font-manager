//! The details pane's Styles tab: the faces of the pane's family, each with its sample, the words
//! for where its activation stands, what the integrity check found, and a toggle.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use craft::behavior::{DisplayOrder, IconId, ItemSource, Selection};
use craft::egui::{Id, Ui};
use craft::theme::variant::Tone;
use craft::ui::contract::{CollectionEvent, Props as _, Show as _, ShowCollection as _, Sizing, SpaceAction};
use craft::ui::list::{List, ListRow, RowEvent, ThumbAspect, ThumbSize, TrailingFace, TrailingPart};
use craft::ui::notices::{Notice, NoticeLayout};
use craft::ui::style::DataColor;
use craft_font_activation::{ActivationState, Blocked, FaceState, Waiting};
use craft_font_library::{Check, FaceId, FaceRecord, FamilyKey, Issue, Snapshot};

use super::Library;
use super::activation::{Change, Target};
use super::faces::{Sample, Shown, paint_line};
use super::samples;
use crate::prefs::{DetailsTab, SampleAlign};
use crate::words::LibraryWords;

/// What the Styles tab keeps between frames: the selected faces, of the family it showed last.
#[derive(Default)]
pub struct State {
    family: Option<FamilyKey>,
    selection: Selection<FaceId>,
}

/// The narrowest sample band of a row, as its width over its height.
const SAMPLE_ASPECT: f32 = 2.0;
/// The share of the row's width its sample band takes.
const SAMPLE_SHARE: f32 = 0.7;
/// The part number of a row's toggle.
const TOGGLE: TrailingPart = TrailingPart::new(0);
/// The part number of a damaged row's link to the Info tab.
const DETAILS: TrailingPart = TrailingPart::new(1);
/// The width of the details pane at its usual size: the samples are the list size up to here and
/// grow with the width beyond it.
const PANE_WIDTH: f32 = 420.0;
/// The most a sample grows over the list size, reached at twice the pane's usual width.
const GROWTH_CAP: f32 = 2.0;

fn list_id() -> Id {
    Id::unique("library-styles")
}

/// The faces of one family, in order.
struct Rows(Vec<FaceId>);

impl DisplayOrder<FaceId> for Rows {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> FaceId {
        self.0.get(at).copied().unwrap_or(FaceId(0))
    }

    fn index_of(&self, key: &FaceId) -> Option<usize> {
        self.0.iter().position(|id| id == key)
    }

    fn text(&self, _at: usize) -> Option<Cow<'_, str>> {
        None
    }
}

impl ItemSource<FaceId> for Rows {}

/// Shows the faces of the family `key` as a list as tall as its rows.
pub(super) fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey) {
    let snapshot = Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    if library.styles.family.as_ref() != Some(key) {
        library.styles = State { family: Some(key.clone()), selection: Selection::default() };
    }
    library.refresh_sources(words);
    let faces: Vec<&FaceRecord> = snapshot.faces_of(family).iter().collect();
    let name = family.name.to_string();

    if cfg!(windows) && faces.iter().any(|face| library.activation.state().face(face.id) != &FaceState::Inactive) {
        Notice::new(Tone::Info, words.styles_windows_note.clone()).layout(NoticeLayout::Bar).show(ui);
    }

    let mut selection = std::mem::take(&mut library.styles.selection);
    let state = library.activation.state();
    let sources = &library.sources;
    let refused = library.activation.refused(words);
    let loader = library.faces.clone();
    let view = library.view.clone();
    let rows = Rows(faces.iter().map(|face| face.id).collect());
    let mut toggled: Vec<(FaceId, bool)> = Vec::new();
    let mut show_info = false;
    let unavailable = &library.status().unavailable;
    let scripts = faces.iter().fold(0, |all, face| all | face.scripts);
    let text = samples::for_family(&view.sample, scripts, &family.own_sample, samples::Pick::of(&view));
    let points = view.size * (ui.available_width() / PANE_WIDTH).clamp(1.0, GROWTH_CAP);
    let band_points = (points * 1.6).max(1.0);
    let band = ThumbSize::Custom(craft::ui::list::ThumbPoints::new(band_points as u16));
    // The sample takes the width the name, state and toggle leave.
    let aspect = (ui.available_width() * SAMPLE_SHARE / band_points).max(SAMPLE_ASPECT);

    let out = List::<FaceId>::new(words.styles_list.fill(&[("family", &name)]))
        .id(list_id())
        .sizing(Sizing::FillWidth)
        .header(false)
        .empty(words.styles_none.clone())
        .space(SpaceAction::ActivateLead)
        .selection(craft::ui::contract::Bind::bound(&mut selection))
        .show_items(ui, &rows, &mut |id, icx| {
            let Some(face) = faces.iter().find(|face| face.id == *id) else { return ListRow::new("") };
            let face_state = face_state(&snapshot, state, face.id);
            let mut line = describe(&snapshot, face, face_state, state, unavailable, words);
            let installed = face.installed_origin();
            if installed.is_some() {
                line.state = words.badge_installed_tip.as_str().to_owned();
            }
            let full = format!("{name} {}", face.style);
            let change = toggle_for(face_state);
            let (button, label) = match change {
                Some(Change::Deactivate) => (&words.style_deactivate, &words.deactivate_family),
                _ => (&words.style_activate, &words.activate_family),
            };
            let mut detail = line.state.clone();
            if let Some(source) = sources.face(face.id) {
                detail = format!("{detail}{}{source}", words.detail_join.as_str());
            }
            if let Some(why) = refused.as_ref().filter(|_| installed.is_none()) {
                detail = format!("{detail}{}{}", words.detail_join.as_str(), why.as_str());
            }
            let sample_face = Arc::clone(&snapshot);
            let loader = loader.clone();
            let record = (*face).clone();
            let damaged = is_damaged(&snapshot, face, face_state);
            if damaged {
                detail = words.style_damaged_row.as_str().to_owned();
            }
            let mut row = ListRow::new(face.style.to_string()).state(icx.row.clone()).detail(detail).detail_tone(line.tone).trailing_tone(line.tone);
            // A damaged style has no sample: its row says why instead.
            if !damaged {
                row = row.thumb_aspect(band, ThumbAspect::from_ratio(aspect), move |cx, rect| {
                    if let Shown::Ready(font) = loader.shown(cx, &sample_face, &record) {
                        paint_line(cx, rect, Sample::new(text, &font, points, DataColor::new(cx.ink())), SampleAlign::Start);
                    }
                });
            } else {
                row = row.trailing_part(
                    DETAILS,
                    TrailingFace::Strong(words.style_details.clone()),
                    words.style_details_label.fill(&[("family", &full)]),
                );
            }
            // An installed face has no toggle: activation never changes it.
            if installed.is_none() {
                row = row
                    .trailing_part(TOGGLE, TrailingFace::Strong(button.clone()), label.fill(&[("family", &full)]))
                    .part_enabled(TOGGLE, change.is_some() && refused.is_none());
            }
            if let Some(icon) = state_icon(face_state) {
                row = row.trailing_icon(IconId::new(icon), line.state.clone());
            }
            if !line.warnings.is_empty() {
                row = row.lines(line.warnings.join(words.detail_join.as_str()));
            }
            row
        });
    let events = out.events;
    for event in &events {
        match event {
            CollectionEvent::Activate(id) => {
                if let Some(change) = toggle_for(face_state(&snapshot, state, *id)) {
                    toggled.push((*id, change == Change::Activate));
                }
            }
            CollectionEvent::Item(_, RowEvent::Trailing { part, .. }) if *part == DETAILS => show_info = true,
            CollectionEvent::Item(id, RowEvent::Trailing { part, .. }) if *part == TOGGLE => {
                if let Some(change) = toggle_for(face_state(&snapshot, state, *id)) {
                    toggled.push((*id, change == Change::Activate));
                }
            }
            _ => {}
        }
    }
    library.styles.selection = selection;
    if show_info {
        library.settings.lock().update(|prefs| prefs.details.tab = DetailsTab::Info);
    }
    for (id, activate) in toggled {
        let change = if activate { Change::Activate } else { Change::Deactivate };
        library.change_activation(&Target::Faces(vec![id]), change);
    }
}

/// Where the activation of `face` stands: installed for a face with no copy in the library,
/// which activation never sees.
fn face_state<'a>(snapshot: &Snapshot, state: &'a ActivationState, face: FaceId) -> &'a FaceState {
    static INSTALLED: FaceState = FaceState::Installed;
    match snapshot.face(face) {
        Some(record) if !record.in_library() => &INSTALLED,
        _ => state.face(face),
    }
}

/// Whether `face` can't be activated for its file's damage.
fn is_damaged(snapshot: &Snapshot, face: &FaceRecord, state: &FaceState) -> bool {
    matches!(state, FaceState::Blocked(Blocked::Damaged(_)))
        || snapshot.preferred(face).is_some_and(|(file, _)| matches!(file.check, Some(Check::Damaged(_))))
}

/// What a toggle of a face in `state` does: `None` while it can't change.
fn toggle_for(state: &FaceState) -> Option<Change> {
    match state {
        FaceState::Inactive | FaceState::Implied => Some(Change::Activate),
        FaceState::Active | FaceState::Waiting(_) | FaceState::Blocked(_) | FaceState::Failed(_) => Some(Change::Deactivate),
        FaceState::Pending | FaceState::Installed | FaceState::Unsupported(_) => None,
    }
}

/// The icon that repeats a face's state beside its words, so the tone is not the only signal.
fn state_icon(state: &FaceState) -> Option<&'static str> {
    match state {
        FaceState::Active => Some("check"),
        FaceState::Pending => Some("clock"),
        FaceState::Waiting(_) | FaceState::Blocked(_) | FaceState::Failed(_) => Some("warning"),
        FaceState::Inactive | FaceState::Implied | FaceState::Installed | FaceState::Unsupported(_) => None,
    }
}

/// What a row says of a face.
struct Line {
    /// Where its activation stands, in words.
    state: String,
    /// How the state reads: a face that needs attention is a warning.
    tone: Tone,
    /// What the integrity check found.
    warnings: Vec<String>,
}

/// The words for `face` in `state`, and the warnings of its file's check.
fn describe(
    snapshot: &Snapshot,
    face: &FaceRecord,
    state: &FaceState,
    all: &ActivationState,
    unavailable: &[std::path::PathBuf],
    words: &LibraryWords,
) -> Line {
    let file = snapshot.preferred(face).map(|(file, _)| file);
    let path = file.map(|file| file.key.path.as_path());
    let (state_words, tone) = match state {
        FaceState::Inactive => (words.style_state_inactive.as_str().to_owned(), Tone::Neutral),
        FaceState::Pending => (words.style_state_pending.as_str().to_owned(), Tone::Neutral),
        FaceState::Active => (words.style_state_active.as_str().to_owned(), Tone::Good),
        FaceState::Implied => {
            let other = file
                .into_iter()
                .flat_map(|file| file.faces.iter())
                .filter(|scanned| scanned.id != face.id && *all.face(scanned.id) == FaceState::Active)
                .map(|scanned| scanned.style.as_str())
                .next()
                .unwrap_or_default();
            (words.style_state_implied.fill(&[("style", other)]).to_string(), Tone::Neutral)
        }
        FaceState::Installed => (words.style_state_installed.as_str().to_owned(), Tone::Neutral),
        FaceState::Waiting(Waiting::Offline) => {
            let folder = path
                .and_then(|path| unavailable.iter().find(|root| path.starts_with(root)).map(|root| root.as_os_str()))
                .or_else(|| path.and_then(Path::parent).map(|root| root.as_os_str()));
            let folder = folder.map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            (words.style_state_offline.fill(&[("folder", &folder)]).to_string(), Tone::Warn)
        }
        FaceState::Waiting(Waiting::Missing) => (words.style_state_missing.as_str().to_owned(), Tone::Warn),
        FaceState::Blocked(Blocked::Conflict(other)) => {
            let name = other.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let place = other.parent().map(|p| p.display().to_string()).unwrap_or_default();
            (words.style_state_conflict.fill(&[("name", &name), ("path", &place)]).to_string(), Tone::Bad)
        }
        FaceState::Blocked(Blocked::Damaged(issues)) => {
            let reason = issues.first().map(|issue| issue_text(issue, words)).unwrap_or_default();
            (words.style_state_damaged.fill(&[("reason", &reason)]).to_string(), Tone::Bad)
        }
        FaceState::Failed(error) => (words.style_state_failed.fill(&[("reason", &error.to_string())]).to_string(), Tone::Bad),
        FaceState::Unsupported(why) => (words.style_state_unsupported.fill(&[("why", why)]).to_string(), Tone::Neutral),
    };
    let blocked = matches!(state, FaceState::Blocked(Blocked::Damaged(_)));
    let warnings = file
        .and_then(|file| file.check.as_ref())
        .map(|check| match check {
            Check::Damaged(_) if blocked => Vec::new(),
            Check::Damaged(issues) => {
                issues.iter().map(|issue| words.style_state_damaged.fill(&[("reason", &issue_text(issue, words))]).to_string()).collect()
            }
            Check::Warn(issues) => issues.iter().map(|issue| words.style_warning.fill(&[("issue", &issue_text(issue, words))]).to_string()).collect(),
            Check::Ok => Vec::new(),
        })
        .unwrap_or_default();
    Line { state: state_words, tone, warnings }
}

/// One English phrase for `issue`, without a capital or a full stop.
pub fn issue_text(issue: &Issue, words: &LibraryWords) -> String {
    let tag = |tag: &[u8; 4]| String::from_utf8_lossy(tag).trim_end().to_owned();
    match issue {
        Issue::Unreadable => words.issue_unreadable.as_str().to_owned(),
        Issue::TooManyTables => words.issue_too_many_tables.as_str().to_owned(),
        Issue::TableOutsideFile(t) => words.issue_table_outside.fill(&[("table", &tag(t))]).to_string(),
        Issue::TablesOverlap(a, b) => words.issue_tables_overlap.fill(&[("first", &tag(a)), ("second", &tag(b))]).to_string(),
        Issue::MissingTable(t) => words.issue_missing_table.fill(&[("table", &tag(t))]).to_string(),
        Issue::NoOutlines => words.issue_no_outlines.as_str().to_owned(),
        Issue::UnreadableTable(t) => words.issue_unreadable_table.fill(&[("table", &tag(t))]).to_string(),
        Issue::BadMagic => words.issue_bad_magic.as_str().to_owned(),
        Issue::BadUnitsPerEm(units) => words.issue_bad_units.fill(&[("units", &units.to_string())]).to_string(),
        Issue::LocaNotAscending => words.issue_loca_order.as_str().to_owned(),
        Issue::LocaPastGlyf => words.issue_loca_past.as_str().to_owned(),
        Issue::GlyphCountMismatch => words.issue_glyph_count.as_str().to_owned(),
        Issue::CmapGlyphOutOfRange => words.issue_cmap_range.as_str().to_owned(),
        Issue::NoPostScriptName => words.issue_no_ps_name.as_str().to_owned(),
        Issue::BadPostScriptName => words.issue_bad_ps_name.as_str().to_owned(),
        Issue::ChecksumMismatch(t) => words.issue_checksum.fill(&[("table", &tag(t))]).to_string(),
        Issue::AdjustmentWrong => words.issue_adjustment.as_str().to_owned(),
        Issue::MissingOptionalTable(t) => words.issue_optional_table.fill(&[("table", &tag(t))]).to_string(),
        Issue::NoWindowsFamilyName => words.issue_no_windows_family.as_str().to_owned(),
        Issue::NoVersion => words.issue_no_version.as_str().to_owned(),
    }
}
