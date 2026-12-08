//! Drawing a family's sample in its own face. Each face is a document face of craft-ui's
//! registry, keyed `lib:{FaceId}`: the registry loads it on its job lanes, keeps the faces drawn
//! lately within its budget and wakes the window when one lands. The faces of one file (a
//! collection) share its bytes, so the file is read once while any of them is kept.
//!
//! The sample layout (`Sample`, `sample_text`, `sample_line`, `share`, `paint_sample`) is adapted
//! from craft-libs' `crates/font-manager/src/panel/faces.rs`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use craft::egui::{Pos2, Rect};
use craft::i18n::{Direction, base_direction};
use craft::ui::fonts::{FaceBytes, FaceState, FontRef};
use craft::ui::primitives::{ContentPainterCx, DocRun, DocText, FacesCx, TextLayout};
use craft::ui::style::DataColor;
use craft_font_library::{FaceFlags, FaceRecord, Family, Snapshot};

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

/// The layout of a sample's `runs`: one row, cut with an ellipsis where `room` does not fit it.
/// Measure and paint both lay the sample out with this, so the measured size is the painted size.
fn sample_text<'a>(runs: &'a [DocRun<'a>], room: Option<f32>) -> DocText<'a> {
    DocText { wrap: room, ..DocText::new(runs) }.elide()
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

/// How a sample meets the width it has.
#[derive(Clone, Copy)]
enum Room {
    /// Cut with an ellipsis where it does not fit: a line of text.
    Cut(f32),
    /// Drawn smaller where it does not fit: a few letters that show whole.
    Shrink(f32),
}

/// `sample` for a band `band` high, laid out by `layout` and fitted to `room`. Every face sits on
/// one baseline: that of the interface face's line at `points` centred in the band. The sample is
/// laid out at `points`, or, where its ink would cross the band's top or bottom from that
/// baseline, at the largest size whose ink stays inside the band; with [`Room::Shrink`], also at
/// most as large as fits the width.
fn sample_line(layout: impl Fn(&DocText<'_>) -> TextLayout, sample: Sample<'_>, band: f32, room: Room) -> SampleLine {
    let Sample { text, font, points, color } = sample;
    let probe = [DocRun::new(BASELINE_PROBE, FontRef::proportional(), points, color)];
    let line = layout(&DocText::new(&probe));
    let baseline = (band - line.size().y) / 2.0 + line.first_baseline;
    let at = |size: f32| {
        let runs = [DocRun::new(text, font.clone(), size, color)];
        let cut = match room {
            Room::Cut(width) => Some(width),
            Room::Shrink(_) => None,
        };
        layout(&sample_text(&runs, cut))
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
    if let Room::Shrink(width) = room {
        let wide = laid.size().x;
        if wide > width && width > 0.0 {
            size *= width / wide;
            laid = at(size);
        }
    }
    SampleLine { layout: laid, baseline }
}

/// The share of `ink` that `room` holds, at most all of it.
fn share(room: f32, ink: f32) -> f32 {
    if ink > room { room / ink } else { 1.0 }
}

/// `sample` on one line in the band `rect` ([`sample_line`]), at the reading start of `rect`,
/// cut with an ellipsis where it is wider. The sample keeps its own direction whatever the
/// interface's.
pub fn paint_sample(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>) {
    let line = sample_line(|doc| painter.layout(doc), sample, rect.height(), Room::Cut(rect.width()));
    let size = line.layout.size();
    let x = match base_direction(sample.text) {
        Some(Direction::Rtl) => rect.right() - size.x,
        _ => rect.left(),
    };
    place(painter, rect, line, x);
}

/// `sample` on one line centred in `rect`, drawn smaller where it is wider than `rect`: a tile's
/// few letters, which show whole.
pub fn paint_short_sample(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>) {
    let line = sample_line(|doc| painter.layout(doc), sample, rect.height(), Room::Shrink(rect.width()));
    let x = rect.center().x - line.layout.size().x / 2.0;
    place(painter, rect, line, x);
}

/// Paints `line` from `x` on its baseline in `rect`, clipped to `rect`.
fn place(painter: &ContentPainterCx<'_>, rect: Rect, line: SampleLine, x: f32) {
    let at = Pos2::new(x, rect.top() + line.baseline - line.layout.first_baseline);
    let clip = rect.intersect(painter.painter.clip_rect());
    painter.painter.with_clip_rect(clip).galley(at, line.layout.galley, painter.ink());
}
