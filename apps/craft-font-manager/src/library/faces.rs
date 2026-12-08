//! Drawing a family's sample in its own face. Each face is a document face of craft-ui's
//! registry, keyed `lib:{FaceId}`: the registry loads it on its job lanes, keeps the faces drawn
//! lately within its budget and wakes the window when one lands. The faces of one file (a
//! collection) share its bytes, so the file is read once while any of them is kept.
//!
//! The one-line sample layout (`Sample`, `sample_text`, `sample_line`, `share`, `paint_sample`) is adapted
//! from craft-libs' `crates/font-manager/src/panel/faces.rs`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use craft::egui::{Pos2, Rect};
use craft::i18n::{Direction, base_direction};
use craft::ui::fonts::{FaceBytes, FaceState, FontRef};
use craft::ui::primitives::{ContentPainterCx, DocRun, DocText, FacesCx, HAlign, TextLayout};
use craft::ui::style::DataColor;
use craft_font_library::{FaceFlags, FaceRecord, Family, Snapshot};

use crate::prefs::SampleAlign;

/// Larger files are not drawn: a whole CJK family can be hundreds of megabytes.
pub const MAX_FILE_BYTES: u64 = 48 << 20;

/// How a family's sample face stands.
pub enum Shown {
    /// Ready to draw in this font.
    Ready(FontRef),
    /// Still loading; the window is woken when it lands.
    Loading,
    /// Its file is over [`MAX_FILE_BYTES`].
    TooLarge,
    /// It could not be read or drawn.
    Unavailable,
}

/// Loads library faces into the registry, sharing the bytes of each file among its faces.
#[derive(Clone, Default)]
pub struct FaceLoader {
    /// The bytes of the files read, while any face the registry keeps holds them.
    files: Arc<Mutex<HashMap<PathBuf, Weak<[u8]>>>>,
}

impl FaceLoader {
    /// The bytes of the file at `path`, shared with the faces that hold them.
    pub fn bytes(&self, path: &Path) -> Option<Arc<[u8]>> {
        read_shared(&self.files, path)
    }

    /// The face of `face` in `snapshot`, from its preferred copy; `at` is the context the caller
    /// draws in. The first ask starts the load.
    pub fn shown(&self, at: &impl FacesCx, snapshot: &Snapshot, face: &FaceRecord) -> Shown {
        let Some((file, scanned)) = snapshot.preferred(face) else { return Shown::Unavailable };
        if file.key.stamp.len > MAX_FILE_BYTES {
            return Shown::TooLarge;
        }
        let state = at.document_face(&format!("lib:{}", face.id), || {
            let files = Arc::clone(&self.files);
            let path = file.key.path.clone();
            let (index, coords) = (scanned.index, scanned.variations.clone());
            move || Some(FaceBytes::new(read_shared(&files, &path)?, index).coords(coords))
        });
        match state {
            FaceState::Ready(font) => Shown::Ready(font),
            FaceState::Loading => Shown::Loading,
            _ => Shown::Unavailable,
        }
    }
}

/// The bytes of the file at `path`: the ones a face still holds, or read now.
fn read_shared(files: &Mutex<HashMap<PathBuf, Weak<[u8]>>>, path: &Path) -> Option<Arc<[u8]>> {
    if let Some(bytes) = files.lock().unwrap_or_else(PoisonError::into_inner).get(path).and_then(Weak::upgrade) {
        return Some(bytes);
    }
    let bytes: Arc<[u8]> = match std::fs::read(path) {
        Ok(bytes) => bytes.into(),
        Err(e) => {
            log::debug!("library face {}: {e}", path.display());
            return None;
        }
    };
    let mut files = files.lock().unwrap_or_else(PoisonError::into_inner);
    // Two loads of one file may race; the second keeps the first one's bytes.
    if let Some(held) = files.get(path).and_then(Weak::upgrade) {
        return Some(held);
    }
    files.retain(|_, held| held.strong_count() > 0);
    files.insert(path.to_path_buf(), Arc::downgrade(&bytes));
    Some(bytes)
}

/// The regular weight, and the normal width as `FaceRecord::width` holds it.
const REGULAR: (i32, i32) = (400, 1000);

/// The face a family's sample is drawn in: the upright one nearest the regular weight and width.
pub fn sample_face<'a>(snapshot: &'a Snapshot, family: &Family) -> Option<&'a FaceRecord> {
    snapshot.faces_of(family).iter().min_by_key(|face| {
        let italic = face.flags.contains(FaceFlags::ITALIC);
        (italic, (i32::from(face.weight) - REGULAR.0).abs(), (i32::from(face.width) - REGULAR.1).abs())
    })
}

/// The layout of a sample's `runs`: one row, cut with an ellipsis where `room` does not fit it,
/// or whole without `room`.
fn sample_text<'a>(runs: &'a [DocRun<'a>], room: Option<f32>) -> DocText<'a> {
    match room {
        Some(_) => DocText { wrap: room, ..DocText::new(runs) }.elide(),
        None => DocText::new(runs),
    }
}

/// The text the interface face's line is laid out with for a band's baseline: any letter gives
/// the face's line.
const BASELINE_PROBE: &str = "x";

/// The most times a sample is laid out smaller to fit its band. A glyph's ink covers whole device
/// pixels, so a face scaled by the ratio its ink crossed by can still cross by a pixel; the next
/// step settles it.
const FIT_STEPS: usize = 3;

/// A sample laid out for its band: the layout and the baseline it sits on, below the band's top.
struct SampleLine {
    /// The sample at the size it is drawn at.
    layout: TextLayout,
    /// The band's baseline, from its top.
    baseline: f32,
}

/// A sample's text and the face, size and colour it is drawn in.
#[derive(Clone, Copy)]
pub struct Sample<'a> {
    pub text: &'a str,
    pub font: &'a FontRef,
    pub points: f32,
    pub color: DataColor,
}

/// `sample` for a band `band` high, laid out by `layout` and cut with an ellipsis where `room` does
/// not fit it; without `room` it stays whole, for the painter to clip. Every face sits on one baseline: that of the interface face's line at `points`
/// centred in the band. The sample is laid out at `points`, or, where its ink would cross the
/// band's top or bottom from that baseline, at the largest size whose ink stays inside the band.
fn sample_line(layout: impl Fn(&DocText<'_>) -> TextLayout, sample: Sample<'_>, band: f32, room: Option<f32>) -> SampleLine {
    let Sample { text, font, points, color } = sample;
    let probe = [DocRun::new(BASELINE_PROBE, FontRef::proportional(), points, color)];
    let line = layout(&DocText::new(&probe));
    let baseline = (band - line.size().y) / 2.0 + line.first_baseline;
    let at = |size: f32| {
        let runs = [DocRun::new(text, font.clone(), size, color)];
        layout(&sample_text(&runs, room))
    };
    let mut size = points;
    let mut laid = at(size);
    for _ in 0..FIT_STEPS {
        let ink = laid.galley.mesh_bounds;
        if !ink.is_positive() {
            break;
        }
        let above = laid.first_baseline - ink.top();
        let below = ink.bottom() - laid.first_baseline;
        let fit = share(baseline, above).min(share(band - baseline, below));
        if fit >= 1.0 || fit <= 0.0 {
            break;
        }
        size *= fit;
        laid = at(size);
    }
    SampleLine { layout: laid, baseline }
}

/// The share of `ink` that `room` holds, at most all of it.
fn share(room: f32, ink: f32) -> f32 {
    if ink > room { room / ink } else { 1.0 }
}

/// `sample` on one line in the band `rect` ([`sample_line`]), at the reading start of `rect`,
/// clipped at its edge where it is wider.
pub fn paint_sample(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>) {
    paint_line(painter, rect, sample, SampleAlign::Start);
}

/// `name` in its own face on one line in the band `rect`, at the reading start of `rect`, cut
/// with an ellipsis where it is wider.
pub fn paint_name(painter: &ContentPainterCx<'_>, rect: Rect, name: Sample<'_>) {
    let line = sample_line(|doc| painter.layout(doc), name, rect.height(), Some(rect.width()));
    let free = (rect.width() - line.layout.size().x).max(0.0);
    let x = rect.left() + free * side_of(SampleAlign::Start, name.text).share();
    place(painter, rect, line, x);
}

/// `sample` on one line in the band `rect` ([`sample_line`]), placed across `rect` by `align`.
/// A sample wider than `rect` starts at its reading start and is clipped at the other edge, as
/// type on a page runs off it. The sample keeps its own direction whatever the interface's: its
/// reading start is the right edge for a right-to-left sample.
pub fn paint_line(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>, align: SampleAlign) {
    let line = sample_line(|doc| painter.layout(doc), sample, rect.height(), None);
    let free = rect.width() - line.layout.size().x;
    let side = if free < 0.0 { side_of(SampleAlign::Start, sample.text) } else { side_of(align, sample.text) };
    let x = rect.left() + free * side.share();
    place(painter, rect, line, x);
}

/// `sample` wrapped to the width of `rect`, as many whole lines as its height holds, the lines
/// placed across `rect` by `align` and the block centred in its height. A face whose first line
/// does not fit the height shows on one line ([`paint_line`]).
pub fn paint_wrapped_sample(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>, align: SampleAlign) {
    let Sample { text, font, points, color } = sample;
    let runs = [DocRun::new(text, font.clone(), points, color)];
    let rtl = painter.style_cx().direction == Direction::Rtl;
    let doc = DocText { wrap: Some(rect.width()), align: side_of(align, text).align(rtl), ..DocText::new(&runs) };
    let laid = painter.layout(&doc);
    let rows = &laid.galley.rows;
    let whole = rows.iter().take_while(|row| row.max_y() <= rect.height()).count();
    let Some(last) = whole.checked_sub(1).and_then(|at| rows.get(at)) else {
        paint_line(painter, rect, sample, align);
        return;
    };
    let height = last.max_y();
    let top = rect.top() + (rect.height() - height) / 2.0;
    let block = Rect::from_min_size(Pos2::new(rect.left(), top), craft::egui::vec2(rect.width(), height));
    painter.clipped(block, |cx| {
        cx.with_draw(|draw| {
            draw.doc(block, &doc);
        });
    });
}

/// The side of a sample's band its lines keep to.
#[derive(Clone, Copy)]
enum Side {
    Left,
    Centre,
    Right,
}

impl Side {
    /// The share of the free room before the line.
    fn share(self) -> f32 {
        match self {
            Side::Left => 0.0,
            Side::Centre => 0.5,
            Side::Right => 1.0,
        }
    }

    /// The text alignment that keeps to this side in an interface that reads right to left or not.
    fn align(self, rtl: bool) -> HAlign {
        match (self, rtl) {
            (Side::Centre, _) => HAlign::Center,
            (Side::Left, false) | (Side::Right, true) => HAlign::Start,
            (Side::Left, true) | (Side::Right, false) => HAlign::End,
        }
    }
}

/// The side `align` puts `text` at, read in the text's own direction.
fn side_of(align: SampleAlign, text: &str) -> Side {
    let rtl = base_direction(text) == Some(Direction::Rtl);
    match (align, rtl) {
        (SampleAlign::Centre, _) => Side::Centre,
        (SampleAlign::Start, false) | (SampleAlign::End, true) => Side::Left,
        (SampleAlign::Start, true) | (SampleAlign::End, false) => Side::Right,
    }
}

/// Paints `line` from `x` on its baseline in `rect`, clipped to `rect`.
fn place(painter: &ContentPainterCx<'_>, rect: Rect, line: SampleLine, x: f32) {
    let at = Pos2::new(x, rect.top() + line.baseline - line.layout.first_baseline);
    let clip = rect.intersect(painter.painter.clip_rect());
    painter.painter.with_clip_rect(clip).galley(at, line.layout.galley, painter.ink());
}
