//! The details pane's Tester tab: text the user types, drawn in the family's face as it is typed.
//! A toolbar picks the style, size and alignment over the text; the text is saved in `[tester]`
//! and is the same for every family, which shows its sample sentence until the user types.

use std::ops::Range;
use std::sync::Arc;

use craft::behavior::kurbo::Point;
use craft::egui::epaint::text::{CharIndex, PlacedRow};
use craft::egui::{Pos2, Rect, Shape, Ui, UiBuilder, pos2};
use craft::text::ui::editor::{
    CaretAffinity, CaretLine, EditKind, EditorEnd, EditorMode, HostLine, HostRun, TextEditor, TextEditorHost, TextReplacement, TextSelection,
};
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Entry, Gap, Outcome as _, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::fonts::FontRef;
use craft::ui::form::SliderField;
use craft::ui::layout_components::Row;
use craft::ui::pickers::{Select, SelectLook};
use craft::ui::primitives::ContentPainterCx;
use craft::ui::runtime::env::{Env, Label, UnitKind};
use craft::ui::runtime::focus::{self, FocusTarget};
use craft::ui::style::DataColor;
use craft_font_library::{Family, FamilyKey, Snapshot};

use crate::library::Library;
use crate::library::faces::{Block, Sample, Shown, lay_out_block, sample_face};
use crate::library::features_ui;
use crate::library::preview::Preview;
use crate::library::samples;
use crate::prefs::SampleAlign;
use crate::words::LibraryWords;

/// The sizes the text can be drawn at, in points. The glyph atlas holds glyphs up to about this.
const SIZES: std::ops::RangeInclusive<f64> = 8.0..=120.0;

/// Whether the tab is in the pane for `family`. A tab that isn't ready is absent, not disabled.
pub fn ready(_snapshot: &Snapshot, _family: &Family) -> bool {
    true
}

/// Where the keys go when they leave the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leave {
    /// To the control after the text: Tab.
    Forward,
    /// To the toolbar's last control: Shift+Tab and Escape.
    Back,
}

/// Fills the tab's body for the family `key`.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    let faces = snapshot.faces_of(family);
    let Some(first) = sample_face(&snapshot, family) else { return };
    let shown_face = preview.face.filter(|id| faces.iter().any(|face| face.id == *id)).unwrap_or(first.id);
    let mut face_id = shown_face;
    let prefs = library.settings.lock().get().tester.clone();
    let mut size = f64::from(prefs.size);
    let mut align = prefs.align;

    let mut back_to = None;
    Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
        let styles: Vec<Entry<_>> = faces.iter().map(|face| Entry::new(face.id, Label::from(face.style.to_string()))).collect();
        Select::new(words.tester_style.clone(), Bind::bound(&mut face_id), &styles).enabled(styles.len() > 1).show(ui);
        features_ui::button(ui, library, words, key, preview);
        SliderField::new(words.size.clone(), Bind::bound(&mut size), SIZES).unit_kind(UnitKind::Points).show(ui);
        // The closed select shows the alignment's icon alone; the list and the accessible value name it.
        let aligns = [
            Entry::new(SampleAlign::Start, words.align_start.clone())
                .icon(craft::behavior::IconId::new("align_edge_left"))
                .closed_label(Label::Empty),
            Entry::new(SampleAlign::Centre, words.align_centre.clone())
                .icon(craft::behavior::IconId::new("align_edge_hcenter"))
                .closed_label(Label::Empty),
            Entry::new(SampleAlign::End, words.align_end.clone()).icon(craft::behavior::IconId::new("align_edge_right")).closed_label(Label::Empty),
        ];
        let shown = Select::new(words.align.clone(), Bind::bound(&mut align), &aligns).look(SelectLook::Fitted).show(ui);
        back_to = Some(shown.response().id);
    });
    if face_id != shown_face {
        preview.face = Some(face_id);
    }
    let size = (size as f32).clamp(*SIZES.start() as f32, *SIZES.end() as f32);
    if size != prefs.size || align != prefs.align {
        library.settings.lock().update(|all| {
            all.tester.size = size;
            all.tester.align = align;
        });
    }

    let Some(face) = faces.iter().find(|face| face.id == face_id) else { return };
    let sentence = samples::for_family(&library.view.sample, family.scripts, &family.own_sample, samples::Pick::of(&library.view));
    let text = prefs.text.clone().unwrap_or_else(|| sentence.to_owned());
    let footer_key = ui.scope_id().with("tester footer");
    let selection_key = ui.scope_id().with("tester selection");
    let footer: f32 = ui.data(|data| data.get_temp(footer_key)).unwrap_or(0.0);
    let room = ui.available_rect_before_wrap();
    let gap = ui.spacing().item_spacing.y;
    let area = Rect::from_min_max(room.min, pos2(room.right(), (room.bottom() - footer - gap).max(room.top())));
    let env = Env::of(ui);
    let painter = ContentPainterCx::new(ui.painter_at(area), &env, env.ink);
    let mut leave = None;
    let mut edited = None;
    match library.faces.shown(&painter, &snapshot, face) {
        Shown::Ready(font) => {
            let features: Vec<([u8; 4], u32)> = preview.features.iter().map(|(tag, value)| (*tag, *value)).collect();
            let coords: Vec<([u8; 4], f32)> = preview.coords.iter().map(|(tag, value)| (*tag, *value)).collect();
            let mut host = Host::new(&painter, font, text, Style { points: size, align, features, coords }, area);
            let chars = host.text.chars().count();
            let mut selection: TextSelection = ui.data(|data| data.get_temp(selection_key)).unwrap_or_default();
            if selection.caret > chars || selection.anchor > chars {
                selection = TextSelection::caret_at(chars);
            }
            // The text is painted under the selection the editor fills, after the editor's edits.
            let slot = painter.painter.add(Shape::Noop);
            let out = TextEditor::new(words.details_tester_tab.clone(), &mut host, Bind::bound(&mut selection))
                .mode(EditorMode::FieldLines)
                .returns_focus(false)
                .show_at(ui, area);
            painter.painter.set(slot, Shape::galley(host.block.at, Arc::clone(&host.block.galley), painter.ink()));
            ui.data_mut(|data| data.insert_temp(selection_key, selection));
            leave = match out.ended {
                Some(EditorEnd::Next) => Some(Leave::Forward),
                Some(EditorEnd::Previous | EditorEnd::Commit | EditorEnd::Cancel) => Some(Leave::Back),
                _ => None,
            };
            if out.changed {
                edited = Some(host.text);
            }
        }
        Shown::Loading => {}
        Shown::TooLarge => unavailable(ui, area, words.too_large.clone()),
        Shown::Unavailable => unavailable(ui, area, words.unreadable.clone()),
    }
    if let Some(text) = edited {
        library.settings.lock().update(|all| all.tester.text = Some(text));
    }

    let below = Rect::from_min_max(pos2(room.left(), area.bottom() + gap), room.max);
    let reset = ui.scope_builder(UiBuilder::new().max_rect(below), |ui| Button::new(words.tester_reset.clone()).show(ui)).inner;
    let height = reset.response.rect.height();
    if (height - footer).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(footer_key, height));
        ui.ctx().request_repaint();
    }
    if reset.clicked() {
        library.settings.lock().update(|all| all.tester.text = None);
        ui.data_mut(|data| data.remove::<TextSelection>(selection_key));
    }
    let target = match leave {
        Some(Leave::Forward) => Some(reset.response.id),
        Some(Leave::Back) => back_to,
        None => None,
    };
    if let Some(id) = target {
        focus::request(ui.ctx(), FocusTarget::Id(id));
    }
}

/// Says in `area` why the face can't be drawn.
fn unavailable(ui: &mut Ui, area: Rect, why: Label) {
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| Text::new(why).shade(Shade::Muted).show(ui));
}

/// How the tester's text is set.
struct Style {
    points: f32,
    align: SampleAlign,
    features: Vec<([u8; 4], u32)>,
    coords: Vec<([u8; 4], f32)>,
}

/// The tester's text as the editor sees it: laid out in the face as a block in the tab's text
/// area, laid out again after each edit. Geometry is in screen points; the editor is not on a
/// canvas, so its document units are the screen's.
struct Host<'a> {
    painter: &'a ContentPainterCx<'a>,
    font: FontRef,
    text: String,
    style: Style,
    area: Rect,
    block: Block,
}

impl<'a> Host<'a> {
    fn new(painter: &'a ContentPainterCx<'a>, font: FontRef, text: String, style: Style, area: Rect) -> Self {
        let block = lay_out(painter, &font, &text, &style, area);
        Host { painter, font, text, style, area, block }
    }

    /// The chars of each laid-out row, without its line break.
    fn rows(&self) -> Vec<Range<usize>> {
        let mut start = 0;
        self.block
            .galley
            .rows
            .iter()
            .map(|placed| {
                let row = start..start + placed.row.glyphs.len();
                start += placed.char_count_including_newline().0;
                row
            })
            .collect()
    }

    /// The laid-out row `line`, placed on the screen: its left edge's x and its top and bottom.
    fn placed(&self, line: usize) -> Option<(&PlacedRow, f32, f32, f32)> {
        let placed = self.block.galley.rows.get(line)?;
        let at = self.block.at;
        Some((placed, at.x + placed.pos.x, at.y + placed.min_y(), at.y + placed.max_y()))
    }

    /// The screen x of the caret before char `column` of row `line`.
    fn x_of(&self, line: usize, column: usize) -> f32 {
        self.placed(line).map_or(self.block.at.x, |(placed, left, ..)| left + placed.row.x_offset(CharIndex(column)))
    }

    /// The char of row `line` nearest the screen x `x`, in the host's text.
    fn char_at(&self, rows: &[Range<usize>], line: usize, x: f32) -> usize {
        let Some(((placed, left, ..), chars)) = self.placed(line).zip(rows.get(line)) else { return 0 };
        chars.start + placed.row.char_at(x - left).0.min(chars.len())
    }

    /// The baseline of row `line` on the screen.
    fn baseline(&self, line: usize) -> f32 {
        let Some((placed, _, top, bottom)) = self.placed(line) else { return self.block.at.y };
        placed.row.glyphs.first().map_or(bottom, |glyph| top + glyph.pos.y)
    }
}

/// The text of `host` laid out in its face for its area.
fn lay_out(painter: &ContentPainterCx<'_>, font: &FontRef, text: &str, style: &Style, area: Rect) -> Block {
    let sample = Sample { features: &style.features, coords: &style.coords, ..Sample::new(text, font, style.points, DataColor::new(painter.ink())) };
    lay_out_block(painter, area, sample, style.align)
}

/// The row holding `offset`; at a soft wrap, the row ending there for an upstream caret.
fn row_of(rows: &[Range<usize>], offset: usize, affinity: CaretAffinity) -> usize {
    if affinity == CaretAffinity::Upstream
        && let Some(line) = rows.windows(2).position(|pair| pair[0].end == offset && pair[1].start == offset)
    {
        return line;
    }
    rows.iter().rposition(|row| row.start <= offset).unwrap_or(0)
}

/// The side of a soft wrap `offset` on row `line` belongs to: upstream at the end of a row that
/// the next one continues.
fn side_at(rows: &[Range<usize>], offset: usize, line: usize) -> CaretAffinity {
    let shared = rows.get(line).is_some_and(|row| row.end == offset) && rows.get(line + 1).is_some_and(|next| next.start == offset);
    if shared { CaretAffinity::Upstream } else { CaretAffinity::Downstream }
}

/// The byte of char `at` in `text`, or its end.
fn byte_of(text: &str, at: usize) -> usize {
    text.char_indices().nth(at).map_or(text.len(), |(byte, _)| byte)
}

impl TextEditorHost for Host<'_> {
    fn text(&self) -> &str {
        &self.text
    }

    fn replace(&mut self, range: Range<usize>, text: &str, _kind: EditKind) -> Option<TextReplacement> {
        let (from, to) = (byte_of(&self.text, range.start), byte_of(&self.text, range.end));
        self.text.replace_range(from..to, text);
        self.block = lay_out(self.painter, &self.font, &self.text, &self.style, self.area);
        let end = range.start + text.chars().count();
        Some(TextReplacement::new(range.start..end, TextSelection::caret_at(end)))
    }

    fn hit(&mut self, at: Point) -> (usize, usize) {
        let rows = self.rows();
        let y = at.y as f32;
        let last = rows.len().saturating_sub(1);
        let line = (0..rows.len()).find(|line| self.placed(*line).is_some_and(|(.., bottom)| y <= bottom)).unwrap_or(last);
        (self.char_at(&rows, line, at.x as f32), line)
    }

    fn caret(&mut self, offset: usize, affinity: CaretAffinity) -> Option<CaretLine> {
        let rows = self.rows();
        let line = row_of(&rows, offset, affinity);
        let chars = rows.get(line)?;
        let x = f64::from(self.x_of(line, offset.saturating_sub(chars.start).min(chars.len())));
        let (_, _, top, bottom) = self.placed(line)?;
        Some(CaretLine::new(Point::new(x, f64::from(top)), Point::new(x, f64::from(bottom))))
    }

    fn selection_quads(&mut self, range: Range<usize>) -> Vec<[Point; 4]> {
        let rows = self.rows();
        let mut quads = Vec::new();
        for (line, chars) in rows.iter().enumerate() {
            let (from, to) = (range.start.max(chars.start), range.end.min(chars.end));
            let Some((placed, left, top, bottom)) = self.placed(line).filter(|_| from < to) else { continue };
            let (top, bottom) = (f64::from(top), f64::from(bottom));
            for span in placed.row.x_ranges(CharIndex(from - chars.start)..CharIndex(to - chars.start)) {
                let (x0, x1) = (f64::from(left + span.min), f64::from(left + span.max));
                quads.push([Point::new(x0, top), Point::new(x1, top), Point::new(x1, bottom), Point::new(x0, bottom)]);
            }
        }
        quads
    }

    fn underline_segments(&mut self, range: Range<usize>) -> Vec<[Point; 2]> {
        let rows = self.rows();
        let mut segments = Vec::new();
        for (line, chars) in rows.iter().enumerate() {
            let (from, to) = (range.start.max(chars.start), range.end.min(chars.end));
            let Some((placed, left, _, bottom)) = self.placed(line).filter(|_| from < to) else { continue };
            let baseline = self.baseline(line);
            let y = f64::from(baseline + (bottom - baseline) / 3.0);
            for span in placed.row.x_ranges(CharIndex(from - chars.start)..CharIndex(to - chars.start)) {
                segments.push([Point::new(f64::from(left + span.min), y), Point::new(f64::from(left + span.max), y)]);
            }
        }
        segments
    }

    fn lines(&mut self) -> Vec<HostLine> {
        let rows = self.rows();
        let mut lines = Vec::with_capacity(rows.len());
        for (line, chars) in rows.into_iter().enumerate() {
            let Some((placed, left, top, bottom)) = self.placed(line) else { continue };
            let text = placed.row.text();
            let rect = Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + placed.row.size.x, bottom));
            // One run per stretch of glyphs in one direction.
            let mut runs: Vec<HostRun> = Vec::new();
            let mut stretch: Option<(usize, bool, Vec<f32>, Vec<f32>)> = None;
            let bytes: Vec<usize> = text.char_indices().map(|(byte, _)| byte).chain(std::iter::once(text.len())).collect();
            for (at, glyph) in placed.row.glyphs.iter().enumerate() {
                let rtl = glyph.is_rtl();
                if let Some((start, was, positions, widths)) = stretch.take_if(|(_, was, ..)| *was != rtl) {
                    runs.push(HostRun::new(bytes[start]..bytes[at], was, positions, widths));
                }
                let (_, _, positions, widths) = stretch.get_or_insert_with(|| (at, rtl, Vec::new(), Vec::new()));
                positions.push(glyph.pos.x);
                widths.push(glyph.advance_width);
            }
            if let Some((start, rtl, positions, widths)) = stretch {
                runs.push(HostRun::new(bytes[start]..text.len(), rtl, positions, widths));
            }
            let baseline = self.baseline(line);
            lines.push(HostLine::new(text, chars, rect, baseline, runs));
        }
        lines
    }

    fn line_range(&mut self, line: usize) -> Range<usize> {
        let rows = self.rows();
        rows.get(line.min(rows.len().saturating_sub(1))).cloned().unwrap_or(0..0)
    }

    fn line_step(&mut self, offset: usize, affinity: CaretAffinity, lines: i32) -> (usize, CaretAffinity) {
        let rows = self.rows();
        let line = row_of(&rows, offset, affinity);
        let Some(chars) = rows.get(line) else { return (offset, affinity) };
        let x = self.x_of(line, offset.saturating_sub(chars.start).min(chars.len()));
        let last = rows.len().saturating_sub(1);
        let target = line.saturating_add_signed(lines as isize).min(last);
        let to = self.char_at(&rows, target, x);
        (to, side_at(&rows, to, target))
    }

    fn line_edge(&mut self, offset: usize, affinity: CaretAffinity, end: bool) -> (usize, CaretAffinity) {
        let rows = self.rows();
        let line = row_of(&rows, offset, affinity);
        let Some(chars) = rows.get(line) else { return (offset, affinity) };
        if end { (chars.end, side_at(&rows, chars.end, line)) } else { (chars.start, CaretAffinity::Downstream) }
    }
}
