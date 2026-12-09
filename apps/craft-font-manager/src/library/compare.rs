//! The comparison: two to six families in one text, size and colours, in a place of its own. Its
//! members and their styles are saved in `[compare]`; the sheet shows one member per full-width
//! band, a caption line over the text drawn at the exact size.

use std::borrow::Cow;
use std::sync::Arc;

use craft::behavior::{DisplayOrder, EditEvent, IconId, ItemSource, ReorderKeys, Selection};
use craft::egui::{Pos2, Rect, Ui, UiBuilder};
use craft::i18n::{Direction, Format};
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::Button;
use craft::ui::contract::{
    Bind, CollectionEvent, Entry, Gap, Politeness, Props as _, ReorderRule, RowAlign, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
    announce,
};
use craft::ui::layout_components::Row;
use craft::ui::list::ThumbAspect;
use craft::ui::pickers::{Select, SelectLook};
use craft::ui::primitives::{ContentPainterCx, PaintShape, TextRun};
use craft::ui::runtime::commands::{FireSource, fire};
use craft::ui::runtime::env::{Env, Label};
use craft::ui::style::{DataColor, StyleColor, StyleCx, TypeRole, UiTokens};
use craft::ui::tile_grid::{CaptionPlace, ColumnRule, GridZoom, Tile, TileGrid, TilePartEvent};
use craft_font_library::traits::SCRIPT_LATIN;
use craft_font_library::{FaceRecord, Family, FamilyKey, Snapshot};

use super::activation::Target;
use super::commands::LibraryCommand;
use super::faces::{Sample, Shown, paint_exact, sample_face};
use super::samples::{self, Pick};
use super::view::SIZES;
use super::{Library, Place, Problem, View};
use crate::prefs::{CompareLayout, CompareMember, ComparePrefs, LibraryView, SAMPLE_SIZE};
use crate::words::LibraryWords;

/// The most families a comparison holds.
pub const MOST: usize = 6;
/// A sample line's height as a multiple of its size: room for the line gap of most faces.
const LINE_HEIGHT: f32 = 1.4;

/// A family in the comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub family: FamilyKey,
    /// The style shown; none shows the family's sample face.
    pub style: Option<Arc<str>>,
}

/// A change to the comparison, announced once the window has the words for it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Said {
    Started(usize),
    Added(usize),
    Removed(usize),
    Moved { family: FamilyKey, to: usize },
    Cleared,
    Full,
}

/// The comparison and what its sheet keeps between frames.
#[derive(Debug, Default)]
pub struct State {
    members: Vec<Member>,
    layout: CompareLayout,
    /// The members selected in the sheet.
    pub(crate) selection: Selection<FamilyKey>,
    /// The place shown before the comparison, which Close Comparison returns to.
    before: Option<Place>,
    /// The changes not announced yet.
    said: Vec<Said>,
}

impl State {
    /// The comparison the settings saved.
    pub fn from_prefs(prefs: &ComparePrefs) -> Self {
        let mut members: Vec<Member> = Vec::new();
        for saved in &prefs.members {
            let family = FamilyKey(Arc::from(saved.family.as_str()));
            if members.len() < MOST && !members.iter().any(|m| m.family == family) {
                members.push(Member { family, style: saved.style.as_deref().map(Arc::from) });
            }
        }
        State { members, layout: prefs.layout, ..State::default() }
    }

    fn prefs(&self) -> ComparePrefs {
        let members =
            self.members.iter().map(|m| CompareMember { family: m.family.0.to_string(), style: m.style.as_deref().map(str::to_owned) }).collect();
        ComparePrefs { members, layout: self.layout }
    }

    /// The members, in the sheet's order.
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    /// The selected member the details pane follows: the lead, or the last one selected.
    pub(crate) fn lead(&self) -> Option<FamilyKey> {
        let lead = self.selection.lead.as_ref().filter(|key| self.selection.contains(key));
        lead.or_else(|| self.selection.items.last()).cloned()
    }

    /// Where the lead member stands in the sheet.
    pub(crate) fn lead_at(&self) -> Option<usize> {
        let lead = self.lead()?;
        self.members.iter().position(|m| m.family == lead)
    }

    /// Keeps only selected members that are still in the comparison.
    fn prune(&mut self) {
        let members = &self.members;
        let held = |key: &FamilyKey| members.iter().any(|m| m.family == *key);
        self.selection.items.retain(held);
        self.selection.lead.take_if(|key| !held(key));
        self.selection.anchor.take_if(|key| !held(key));
    }
}

impl Library {
    /// The families a comparison command acts on: those a family menu was opened on, else the
    /// selected ones, in the list's order.
    pub(super) fn compare_target(&mut self, source: FireSource) -> Vec<FamilyKey> {
        let menu = if source == FireSource::Menu { self.menu_target.take() } else { None };
        if let Some(Target::Families(keys)) = menu {
            return keys;
        }
        let mut keys = self.selection.items.clone();
        if matches!(self.place, Place::Library(_)) {
            let families = self.families();
            keys.sort_by_key(|key| families.index_of(key).unwrap_or(usize::MAX));
        }
        keys
    }

    /// Starts a comparison of `keys` in place of the one there was, and shows it. Fewer than two
    /// families make no comparison; more than [`MOST`] are refused with a notice.
    pub(crate) fn start_comparison(&mut self, keys: Vec<FamilyKey>) {
        let mut members: Vec<Member> = Vec::new();
        for family in keys {
            if !members.iter().any(|m| m.family == family) {
                members.push(Member { family, style: None });
            }
        }
        if members.len() < 2 {
            return;
        }
        if members.len() > MOST {
            self.refuse_comparison();
            return;
        }
        let count = members.len();
        self.compare.members = members;
        self.compare.selection = Selection::default();
        self.compare.said.push(Said::Started(count));
        self.place = Place::Compare;
        self.save_comparison();
    }

    /// Adds the families of `keys` the comparison lacks, at its end. When they would take it past
    /// [`MOST`], none is added and a notice says the limit.
    pub(crate) fn add_to_comparison(&mut self, keys: Vec<FamilyKey>) {
        let mut added: Vec<Member> = Vec::new();
        for family in keys {
            if !self.compare.members.iter().chain(&added).any(|m| m.family == family) {
                added.push(Member { family, style: None });
            }
        }
        if added.is_empty() {
            return;
        }
        if self.compare.members.len() + added.len() > MOST {
            self.refuse_comparison();
            return;
        }
        self.compare.said.push(Said::Added(added.len()));
        self.compare.members.extend(added);
        self.save_comparison();
    }

    fn refuse_comparison(&mut self) {
        self.problem = Some(Problem::ComparisonFull);
        self.compare.said.push(Said::Full);
    }

    /// Shows the comparison, when it has members.
    pub(crate) fn show_comparison(&mut self) {
        if !self.compare.members.is_empty() {
            self.place = Place::Compare;
        }
    }

    /// Takes the families of `keys` out of the comparison. Without members its place closes.
    pub(crate) fn remove_from_comparison(&mut self, keys: &[FamilyKey]) {
        let before = self.compare.members.len();
        self.compare.members.retain(|m| !keys.contains(&m.family));
        let removed = before - self.compare.members.len();
        if removed == 0 {
            return;
        }
        self.compare.prune();
        self.compare.said.push(Said::Removed(removed));
        if self.compare.members.is_empty() && self.place == Place::Compare {
            self.close_comparison();
        }
        self.save_comparison();
    }

    /// Moves the members of `keys` together to `to`, counted among the members left once they
    /// are taken out.
    pub(crate) fn move_members(&mut self, keys: &[FamilyKey], to: usize) {
        let (moved, mut rest): (Vec<Member>, Vec<Member>) = self.compare.members.drain(..).partition(|m| keys.contains(&m.family));
        let to = to.min(rest.len());
        let lead = moved.first().map(|m| m.family.clone());
        rest.splice(to..to, moved);
        let changed = rest != self.compare.members;
        self.compare.members = rest;
        if let Some(family) = lead {
            self.compare.said.push(Said::Moved { family, to });
        }
        if changed {
            self.save_comparison();
        }
    }

    /// Moves the lead member one place later, or earlier.
    pub(crate) fn step_lead_member(&mut self, later: bool) {
        let Some(at) = self.compare.lead_at() else { return };
        let to = if later { at + 1 } else { at.wrapping_sub(1) };
        if to >= self.compare.members.len() {
            return;
        }
        let key = self.compare.members[at].family.clone();
        self.move_members(&[key], to);
    }

    /// Shows `style` for the member `family`; none shows its sample face.
    pub(crate) fn set_member_style(&mut self, family: &FamilyKey, style: Option<Arc<str>>) {
        if let Some(member) = self.compare.members.iter_mut().find(|m| m.family == *family)
            && member.style != style
        {
            member.style = style;
            self.save_comparison();
        }
    }

    /// Empties the comparison; its place closes.
    pub(crate) fn clear_comparison(&mut self) {
        if self.compare.members.is_empty() {
            return;
        }
        self.compare.members.clear();
        self.compare.prune();
        self.compare.said.push(Said::Cleared);
        if self.place == Place::Compare {
            self.close_comparison();
        }
        self.save_comparison();
    }

    /// Returns from the comparison to the place shown before it.
    pub(crate) fn close_comparison(&mut self) {
        if self.place == Place::Compare {
            self.place = self.compare.before.clone().unwrap_or(Place::Library(View::All));
        }
    }

    fn save_comparison(&self) {
        let prefs = self.compare.prefs();
        let mut settings = self.settings.lock();
        if settings.get().compare != prefs {
            settings.update(|saved| saved.compare = prefs);
        }
    }
}

/// Remembers the place shown before the comparison. Call once per frame.
pub(super) fn follow_place(library: &mut Library) {
    if library.place != Place::Compare && library.compare.before.as_ref() != Some(&library.place) {
        library.compare.before = Some(library.place.clone());
    }
}

/// Announces the comparison's changes since the last call, politely.
pub(super) fn say(library: &mut Library, words: &LibraryWords, format: &Format) {
    let said = std::mem::take(&mut library.compare.said);
    for said in said {
        let count = |n: usize| (n as u64, format.integer(n as u64));
        let text = match said {
            Said::Started(n) => {
                let (n, shown) = count(n);
                words.compare_started.text(n, &shown).to_string()
            }
            Said::Added(n) => {
                let (n, shown) = count(n);
                words.compare_added.text(n, &shown).to_string()
            }
            Said::Removed(n) => {
                let (n, shown) = count(n);
                words.compare_removed.text(n, &shown).to_string()
            }
            Said::Moved { family, to } => {
                let name = library.snapshot.family(&family).map_or_else(|| family.0.to_string(), |f| f.name.to_string());
                let (at, total) = (format.integer(to as u64 + 1), format.integer(library.compare.members.len() as u64));
                words.compare_moved.fill(&[("family", &name), ("at", &at), ("total", &total)]).to_string()
            }
            Said::Cleared => words.compare_cleared.as_str().to_owned(),
            Said::Full => full_text(words, format),
        };
        announce(&library.repaint, text, Politeness::Polite);
    }
}

/// The notice of a refused addition: the comparison's limit.
pub(super) fn full_text(words: &LibraryWords, format: &Format) -> String {
    words.compare_full.fill(&[("most", &format.integer(MOST as u64))]).to_string()
}

/// The members in the sheet's order, for the tile grid.
struct Members<'a>(&'a [Member]);

impl DisplayOrder<FamilyKey> for Members<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> FamilyKey {
        self.0.get(at).map_or_else(|| FamilyKey(Arc::from("")), |m| m.family.clone())
    }

    fn index_of(&self, key: &FamilyKey) -> Option<usize> {
        self.0.iter().position(|m| m.family == *key)
    }

    fn text(&self, _at: usize) -> Option<Cow<'_, str>> {
        None
    }
}

impl ItemSource<FamilyKey> for Members<'_> {}

/// The caption band at the top of a member's band: room for the style choice on one line.
struct Band {
    /// The room between the picture's edges and the caption line.
    inset: f32,
    /// The caption line's height.
    line: f32,
    /// The band's height, from the picture's top.
    height: f32,
    /// The room the hover action takes at the line's end.
    action: f32,
}

impl Band {
    fn of(style: &StyleCx<'_>) -> Band {
        let tokens = style.tokens;
        let inset = tokens.space.gap.tight;
        let line = style.button_height().max(tokens.typography.get(TypeRole::Label).line_height);
        let action = style.button_height().max(tokens.size.icon.md) + tokens.space.gap.tight + tokens.space.gap.inline;
        Band { inset, line, height: inset + line + tokens.space.gap.tight, action }
    }
}

/// The member `member`'s face: the style it shows, else its family's sample face.
fn face_of<'a>(snapshot: &'a Snapshot, family: &Family, member: &Member) -> Option<&'a FaceRecord> {
    let picked = member.style.as_ref().and_then(|style| snapshot.faces_of(family).iter().find(|face| face.style == *style));
    picked.or_else(|| sample_face(snapshot, family))
}

/// The text each member shows, as the view picks it ([`samples::Pick`]): the sample bar's when it
/// has one; else a sentence in a script every member covers; else each member's own sample. A
/// picked script, or a right-to-left script every member covers with right to left on, gives its
/// sentence in place of the sample bar's.
fn texts<'a>(view: &'a LibraryView, families: &[Option<&'a Family>]) -> Vec<&'a str> {
    let pick = Pick::of(view);
    let known = families.iter().flatten().map(|f| f.scripts).filter(|&scripts| scripts != 0);
    let common = known.reduce(|a, b| a & b).unwrap_or(0);
    if !view.sample.is_empty() {
        // Counted as Latin, the sample bar's text stands unless the pick asks for a sentence.
        return vec![samples::for_family(&view.sample, common | SCRIPT_LATIN, "", pick); families.len()];
    }
    if common != 0 {
        let shared = samples::for_family("", common, "", pick);
        // A pangram for scripts without Latin means no sentence fits them all.
        if common & SCRIPT_LATIN != 0 || shared != samples::PANGRAM {
            return vec![shared; families.len()];
        }
    }
    families.iter().map(|f| f.map_or(samples::PANGRAM, |f| samples::for_family("", f.scripts, &f.own_sample, pick))).collect()
}

/// Fills the body with the comparison's sheet: its controls over the members' bands.
pub(super) fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords) {
    if library.compare.members.is_empty() {
        library.close_comparison();
        ui.ctx().request_repaint();
        return;
    }
    Bar::new(words.compare_controls.clone(), BarKind::Tool).tab_stops().gap(Gap::Item).show(ui, |ui, _| {
        super::toolbar::sample_controls(ui, words, &mut library.view, None);
        Button::command(LibraryCommand::ClearComparison).show(ui);
    });
    let size = library.view.size;
    library.view.size = if size.is_finite() { size.clamp(*SIZES.start() as f32, *SIZES.end() as f32) } else { SAMPLE_SIZE };
    let view = library.view.clone();
    let snapshot = Arc::clone(&library.snapshot);
    let loader = library.faces.clone();
    let members = library.compare.members.clone();
    let env = Env::of(ui);
    let style = StyleCx::of_env(ui.ctx(), &env);
    let band = Band::of(&style);
    let rtl = style.direction == Direction::Rtl;
    let families: Vec<Option<&Family>> = members.iter().map(|m| snapshot.family(&m.family)).collect();
    let texts = texts(&view, &families);
    let picture = (ui.available_width() - 2.0 * band.inset).max(1.0);
    let aspect = picture / (band.height + LINE_HEIGHT * view.size);

    let source = Members(&members);
    let grid = TileGrid::new(words.comparison.clone())
        .selection(Bind::bound(&mut library.compare.selection))
        .zoom(GridZoom::Fixed(1.0))
        .column_rule(ColumnRule::Exactly(1))
        .caption(CaptionPlace::None)
        .aspect(aspect)
        .reorder(ReorderRule::new().keys(ReorderKeys::AltArrows))
        .deletable(true);
    let out = grid.show_items(ui, &source, &mut |_, item| {
        let (Some(member), Some(text)) = (members.get(item.at), texts.get(item.at).copied()) else { return Tile::new(Label::Empty) };
        let family = families.get(item.at).copied().flatten();
        let face = family.and_then(|family| face_of(&snapshot, family, member));
        let name = family.map_or_else(|| member.family.0.to_string(), |f| f.name.to_string());
        let style_name = face.map_or_else(String::new, |face| face.style.to_string());
        let named = words.compare_member.fill(&[("family", &name), ("style", &style_name)]).to_string();
        let tile = Tile::new(named).detail(text.to_owned()).action_named(
            IconId::new("close"),
            LibraryCommand::RemoveFromComparison,
            words.compare_remove_member.fill(&[("family", &name)]),
        );
        let (snapshot, loader, points, align, inverted) = (&*snapshot, &loader, view.size, view.align, view.inverted);
        let note = if family.is_none() { &words.unavailable } else { &words.unreadable };
        tile.thumb(ThumbAspect::from_ratio(aspect), move |cx, rect| {
            let style = cx.style_cx();
            let tokens = style.tokens;
            let normal = style.color(tokens.color.text.normal);
            let muted = style.color(tokens.color.text.muted);
            // The name takes the line's reading half; the style choice stands in the other.
            let half = rect.width() / 2.0 - band.inset;
            let top = rect.top() + band.inset;
            let caption = if rtl {
                Rect::from_min_max(Pos2::new(rect.right() - band.inset - half, top), Pos2::new(rect.right() - band.inset, top + band.line))
            } else {
                Rect::from_min_max(Pos2::new(rect.left() + band.inset, top), Pos2::new(rect.left() + band.inset + half, top + band.line))
            };
            cx.with_draw(|draw| draw.text(caption, &TextRun::new(name.as_str()).role(TypeRole::Label).color(normal).elide()));
            let area = Rect::from_min_max(
                Pos2::new(rect.left() + band.inset, rect.top() + band.height),
                Pos2::new(rect.right() - band.inset, rect.bottom()),
            );
            if area.width() <= 0.0 || area.height() <= 0.0 {
                return;
            }
            let (ink, note_ink) = if inverted {
                let fill = Rect::from_min_max(Pos2::new(rect.left(), area.top()), rect.max);
                cx.with_draw(|draw| {
                    draw.fill(&PaintShape::Rect(fill, UiTokens::corner(tokens.shape.radius.sm)), style.color(tokens.color.surface.inverse))
                });
                let ink = style.color(tokens.color.text.on_inverse);
                (ink, ink)
            } else {
                (normal, muted)
            };
            let shown = face.map_or(Shown::Unavailable, |face| loader.shown(cx, snapshot, face));
            match shown {
                Shown::Ready(font) => paint_exact(cx, area, Sample::new(text, &font, points, DataColor::new(ink.egui())), align),
                // The text shows once the face lands; the registry wakes the window.
                Shown::Loading => {}
                Shown::TooLarge => stand_in(cx, area, &words.too_large, note_ink),
                Shown::Unavailable => stand_in(cx, area, note, note_ink),
            }
        })
    });

    let ctx = ui.ctx().clone();
    for event in &out.response.events {
        match event {
            // Enter takes the keys to the details pane, which follows the lead member.
            CollectionEvent::Activate(_) => {
                fire(&ctx, LibraryCommand::ShowDetails, FireSource::Key);
            }
            CollectionEvent::Delete(keys) => {
                library.menu_target = Some(Target::Families(keys.clone()));
                library.run(&ctx, LibraryCommand::RemoveFromComparison, FireSource::Menu);
            }
            CollectionEvent::Reorder(EditEvent::Set { after, .. } | EditEvent::Commit { after, .. }) => library.move_members(&after.keys, after.to),
            // The tile's one action removes it, or the selection when the tile is in it.
            CollectionEvent::Item(key, TilePartEvent::Action(_)) => {
                let selection = &library.compare.selection;
                let keys = if selection.contains(key) { selection.items.clone() } else { vec![key.clone()] };
                library.menu_target = Some(Target::Families(keys));
                library.run(&ctx, LibraryCommand::RemoveFromComparison, FireSource::Menu);
            }
            _ => {}
        }
    }
    style_choices(ui, library, words, &out.response.shown, out.response.response.rect, &band, rtl);
}

/// The style choice of each member band in view, on the caption line's end half, before the
/// band's hover action. The tile grid draws its tiles' insides, so the choices stand over them.
fn style_choices(
    ui: &mut Ui,
    library: &mut Library,
    words: &LibraryWords,
    shown: &[craft::ui::contract::ShownRow<FamilyKey>],
    view: Rect,
    band: &Band,
    rtl: bool,
) {
    let snapshot = Arc::clone(&library.snapshot);
    let mut picked: Vec<(FamilyKey, Option<Arc<str>>)> = Vec::new();
    for row in shown {
        let Some(member) = library.compare.members.iter().find(|m| m.family == row.key) else { continue };
        let Some(family) = snapshot.family(&member.family) else { continue };
        let Some(face) = face_of(&snapshot, family, member) else { continue };
        let rect = row.rect;
        let (top, bottom) = (rect.top() + band.inset, rect.top() + band.inset + band.line);
        let (start, end) = (rect.center().x, if rtl { rect.left() + band.action } else { rect.right() - band.action });
        let line = Rect::from_min_max(Pos2::new(start.min(end), top), Pos2::new(start.max(end), bottom));
        if !view.contains_rect(line) || line.width() <= 0.0 {
            continue;
        }
        let entries: Vec<Entry<String>> =
            snapshot.faces_of(family).iter().map(|face| Entry::new(face.style.to_string(), Label::from(face.style.to_string()))).collect();
        let mut style = face.style.to_string();
        let label = words.compare_style.fill(&[("family", &family.name)]);
        let mut child = ui.new_child(UiBuilder::new().max_rect(line).id_salt(("compare-style", &*member.family.0)));
        Row::new().sizing(Sizing::FillWidth).align(RowAlign::End).show(&mut child, |ui, _| {
            Select::new(label.clone(), Bind::bound(&mut style), &entries).look(SelectLook::Caption).enabled(entries.len() > 1).show(ui);
        });
        if *style != *face.style {
            picked.push((member.family.clone(), Some(Arc::from(style))));
        }
    }
    for (family, style) in picked {
        library.set_member_style(&family, style);
    }
}

/// A muted `note` in place of a member's text that can't be drawn.
fn stand_in(cx: &ContentPainterCx<'_>, rect: Rect, note: &Label, ink: StyleColor) {
    cx.with_draw(|draw| draw.text(rect, &TextRun::new(note.as_str()).role(TypeRole::Caption).color(ink).elide()));
}
