//! Drawing a family's sample in its own face. Each face is a document face of craft-ui's
//! registry, keyed `lib:{FaceId}`: the registry loads it on its job lanes, keeps the faces drawn
//! lately within its budget and wakes the window when one lands. The faces of one file (a
//! collection) share its bytes, so the file is read once while any of them is kept.
//!
//! The one-line sample layout (`sample_line`, `share`) is adapted from craft-libs'
//! `crates/font-manager/src/panel/faces.rs`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use craft::egui::epaint::text::{FontFeatures, FontId, VariationCoords};
use craft::egui::text::{LayoutJob, TextFormat};
use craft::egui::{Context, Galley, Pos2, Rect};
use craft::i18n::{Direction, base_direction};
use craft::ui::fonts::{FaceBytes, FaceState, FontRef};
use craft::ui::primitives::{ContentPainterCx, DocRun, DocText, FacesCx, HAlign};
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

/// A sample's text and the face, size, ink, features and variation it is drawn in. Every sample
/// of the app is drawn by this module's painters from one of these.
#[derive(Clone, Copy)]
pub struct Sample<'a> {
    pub text: &'a str,
    pub font: &'a FontRef,
    /// The size asked for, in points.
    pub points: f32,
    /// The ink: the pane's text colour, or the inverse surface's on an inverted sample.
    pub color: DataColor,
    /// OpenType features over the face's defaults, (tag, value); empty shapes with the defaults.
    pub features: &'a [([u8; 4], u32)],
    /// Variation coordinates over the face's own, (axis tag, value).
    pub coords: &'a [([u8; 4], f32)],
}

impl<'a> Sample<'a> {
    /// `text` in `font` at `points` in `color`, with the face's default features and variation.
    pub fn new(text: &'a str, font: &'a FontRef, points: f32, color: DataColor) -> Self {
        Sample { text, font, points, color, features: &[], coords: &[] }
    }
}

/// How a sample's size meets its band.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fit {
    /// The size asked for, or smaller where the ink would cross the band's top or bottom.
    Band,
    /// The size asked for, always; ink past the band is clipped.
    Exact,
}

/// How a sample's text is broken into lines.
#[derive(Clone, Copy)]
struct Breaks {
    /// The width lines wrap at, or one line where it is `None`.
    wrap: Option<f32>,
    /// One line, cut with an ellipsis where `wrap` does not fit it.
    elide: bool,
    /// The side of the widest line the others keep to.
    side: Side,
}

impl Breaks {
    /// One whole line.
    const LINE: Breaks = Breaks { wrap: None, elide: false, side: Side::Left };
}

/// A laid-out sample.
struct Laid {
    galley: Arc<Galley>,
    /// The first line's baseline, from the layout's top.
    first_baseline: f32,
}

impl Laid {
    fn size(&self) -> craft::egui::Vec2 {
        self.galley.size()
    }
}

/// The one layout of a sample's text: `sample` at `size` points, broken by `breaks`. Each
/// sample's direction is its own text's, whatever the interface's.
fn lay_out(painter: &ContentPainterCx<'_>, sample: &Sample<'_>, size: f32, breaks: Breaks) -> Laid {
    let runs = [DocRun::new(sample.text, sample.font.clone(), size, sample.color).coords(sample.coords)];
    let doc = DocText { wrap: breaks.wrap, align: breaks.side.align(), elide: breaks.elide, ..DocText::new(&runs) };
    if sample.features.is_empty() {
        let laid = painter.layout(&doc);
        return Laid { galley: laid.galley, first_baseline: laid.first_baseline };
    }
    with_features(painter.painter.ctx(), &doc, sample.features, breaks.side)
}

/// `doc` laid out as `DocText` lays it out, with `features` on each run. `DocRun` carries no
/// features yet, so this builds egui's layout job itself: the same wrap and elision, rows kept to
/// `side`, and each row's height rounded up to whole points as the framework's layout rounds it.
/// It goes once runs carry their features, and [`lay_out`] passes them to `DocRun`.
fn with_features(ctx: &Context, doc: &DocText<'_>, features: &[([u8; 4], u32)], side: Side) -> Laid {
    let mut job = LayoutJob::default();
    job.wrap.max_width = doc.wrap.unwrap_or(f32::INFINITY);
    if doc.elide {
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
    }
    for run in doc.runs {
        let format = TextFormat {
            font_id: FontId::new(run.size, run.font.family()),
            color: run.color.0,
            coords: VariationCoords::new(run.coords.iter().copied()),
            font_features: FontFeatures::new(features.iter().copied()),
            ..TextFormat::default()
        };
        job.append(run.text.as_ref(), run.indent, format);
    }
    let galley = ctx.fonts_mut(|fonts| {
        for section in &mut job.sections {
            section.format.line_height = Some(fonts.row_height(&section.format.font_id).ceil());
        }
        fonts.layout_job(job)
    });
    let galley = rows_to(galley, side, ctx.pixels_per_point());
    let first_baseline = galley.rows.first().map_or(0.0, |placed| match placed.row.glyphs.first() {
        Some(glyph) => placed.pos.y + glyph.pos.y,
        None => placed.pos.y + placed.row.size.y,
    });
    Laid { galley, first_baseline }
}

/// `galley` with each row placed within the widest one at `side`, on whole pixels.
fn rows_to(mut galley: Arc<Galley>, side: Side, pixels_per_point: f32) -> Arc<Galley> {
    let width = galley.rect.width();
    if side.share() == 0.0 || galley.rows.iter().all(|placed| placed.size.x >= width) {
        return galley;
    }
    for placed in &mut Arc::make_mut(&mut galley).rows {
        let free = (width - placed.size.x).max(0.0);
        placed.pos.x = (free * side.share() * pixels_per_point).round() / pixels_per_point;
    }
    galley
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
    laid: Laid,
    /// The band's baseline, from its top.
    baseline: f32,
}

/// `sample` for a band `band` high, cut with an ellipsis where `room` does not fit it; without
/// `room` it stays whole, for the painter to clip. Every face sits on one baseline: that of the
/// interface face's line at the asked size centred in the band. With [`Fit::Band`] the sample is
/// laid out at its size, or, where its ink would cross the band's top or bottom from that
/// baseline, at the largest size whose ink stays inside the band; with [`Fit::Exact`] always at its
/// size.
fn sample_line(painter: &ContentPainterCx<'_>, sample: Sample<'_>, band: f32, room: Option<f32>, fit: Fit) -> SampleLine {
    let probe = [DocRun::new(BASELINE_PROBE, FontRef::proportional(), sample.points, sample.color)];
    let line = painter.layout(&DocText::new(&probe));
    let baseline = (band - line.size().y) / 2.0 + line.first_baseline;
    let breaks = Breaks { wrap: room, elide: room.is_some(), ..Breaks::LINE };
    let mut size = sample.points;
    let mut laid = lay_out(painter, &sample, size, breaks);
    if fit == Fit::Band {
        for _ in 0..FIT_STEPS {
            let ink = laid.galley.mesh_bounds;
            if !ink.is_positive() {
                break;
            }
            let above = laid.first_baseline - ink.top();
            let below = ink.bottom() - laid.first_baseline;
            let share = share(baseline, above).min(share(band - baseline, below));
            if share >= 1.0 || share <= 0.0 {
                break;
            }
            size *= share;
            laid = lay_out(painter, &sample, size, breaks);
        }
    }
    SampleLine { laid, baseline }
}

/// The share of `ink` that `room` holds, at most all of it.
fn share(room: f32, ink: f32) -> f32 {
    if ink > room { room / ink } else { 1.0 }
}

/// `name` in its own face on one line in the band `rect`, at the reading start of `rect`, cut
/// with an ellipsis where it is wider, smaller where its ink would cross the band.
pub fn paint_name(painter: &ContentPainterCx<'_>, rect: Rect, name: Sample<'_>) {
    let line = sample_line(painter, name, rect.height(), Some(rect.width()), Fit::Band);
    place(painter, rect, line, name.text, SampleAlign::Start);
}

/// `sample` on one line in the band `rect`, placed across `rect` by `align`, smaller where its ink
/// would cross the band's top or bottom ([`sample_line`]). A sample wider than `rect` starts at its
/// reading start and is clipped at the other edge, as type on a page runs off it. The sample keeps
/// its own direction whatever the interface's: its reading start is the right edge for a
/// right-to-left sample.
pub fn paint_line(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>, align: SampleAlign) {
    let line = sample_line(painter, sample, rect.height(), None, Fit::Band);
    place(painter, rect, line, sample.text, align);
}

/// [`paint_line`] at exactly the asked size: ink past the band is clipped, never shrunk. For
/// previews whose size is the point, such as a waterfall of sizes.
pub fn paint_exact(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>, align: SampleAlign) {
    let line = sample_line(painter, sample, rect.height(), None, Fit::Exact);
    place(painter, rect, line, sample.text, align);
}

/// The baseline [`paint_exact`] puts `sample` on in the band `rect`, as its distance below the
/// band's top.
pub fn exact_baseline(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>) -> f32 {
    sample_line(painter, sample, rect.height(), None, Fit::Exact).baseline
}

/// `sample` wrapped to the width of `rect`, as many whole lines as its height holds, the lines
/// placed across `rect` by `align` and the block centred in its height. A face whose first line
/// does not fit the height shows on one line ([`paint_line`]).
pub fn paint_wrapped_sample(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>, align: SampleAlign) {
    let side = side_of(align, sample.text);
    let laid = lay_out(painter, &sample, sample.points, Breaks { wrap: Some(rect.width()), elide: false, side });
    let rows = &laid.galley.rows;
    let whole = rows.iter().take_while(|row| row.max_y() <= rect.height()).count();
    let Some(last) = whole.checked_sub(1).and_then(|at| rows.get(at)) else {
        paint_line(painter, rect, sample, align);
        return;
    };
    let height = last.max_y();
    let top = rect.top() + (rect.height() - height) / 2.0;
    let block = Rect::from_min_size(Pos2::new(rect.left(), top), craft::egui::vec2(rect.width(), height));
    let x = rect.left() + (rect.width() - laid.size().x).max(0.0) * side.share();
    let clip = block.intersect(painter.painter.clip_rect());
    painter.painter.with_clip_rect(clip).galley(Pos2::new(x, top), laid.galley, painter.ink());
}

/// A sample laid out as a block of lines, and where the block's top left sits.
pub struct Block {
    pub galley: Arc<Galley>,
    pub at: Pos2,
}

/// `sample` at exactly its size, wrapped to the width of `rect` from its top, the lines placed
/// across `rect` by `align` in the text's own direction. For text typed in the face: lines that
/// don't fit the height run past it rather than shrink.
pub fn lay_out_block(painter: &ContentPainterCx<'_>, rect: Rect, sample: Sample<'_>, align: SampleAlign) -> Block {
    let side = side_of(align, sample.text);
    let laid = lay_out(painter, &sample, sample.points, Breaks { wrap: Some(rect.width()), elide: false, side });
    let x = rect.left() + (rect.width() - laid.size().x).max(0.0) * side.share();
    Block { galley: laid.galley, at: Pos2::new(x, rect.top()) }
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

    /// The text alignment that keeps to this side in a left-to-right layout.
    fn align(self) -> HAlign {
        match self {
            Side::Left => HAlign::Start,
            Side::Centre => HAlign::Center,
            Side::Right => HAlign::End,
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

/// Paints `line` on its baseline in `rect`, placed across it by `align` in the direction of `text`,
/// or from its reading start where it is wider than `rect`; clipped to `rect`.
fn place(painter: &ContentPainterCx<'_>, rect: Rect, line: SampleLine, text: &str, align: SampleAlign) {
    let free = rect.width() - line.laid.size().x;
    let side = if free < 0.0 { side_of(SampleAlign::Start, text) } else { side_of(align, text) };
    let at = Pos2::new(rect.left() + free * side.share(), rect.top() + line.baseline - line.laid.first_baseline);
    let clip = rect.intersect(painter.painter.clip_rect());
    painter.painter.with_clip_rect(clip).galley(at, line.laid.galley, painter.ink());
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use craft::egui::Color32;
    use craft::host::{AppInfo, Host, ManualJobs};
    use craft::ui::runtime::env::Env;
    use craft::ui::testing::Frames;
    use epaint_default_fonts::UBUNTU_LIGHT;

    use super::*;

    /// Runs `measure` in a frame over a painter whose document face is Ubuntu Light, once the
    /// face has loaded.
    fn with_face<R>(measure: impl Fn(&ContentPainterCx<'_>, &FontRef) -> R) -> R {
        let jobs = Arc::new(ManualJobs::new());
        let host = Arc::new(Host::builder(AppInfo { id: "faces-test", name: "Faces test", version: "0" }).jobs(jobs.clone()).build());
        let mut frames = Frames::new();
        frames.host(host);
        let out = RefCell::new(None);
        for _ in 0..2 {
            frames.frame(Vec::new(), |ui| {
                let env = Env::of(ui);
                let cx = ContentPainterCx::new(ui.painter().clone(), &env, env.ink);
                let state = cx.document_face("test:ubuntu", || || Some(FaceBytes::new(Arc::from(UBUNTU_LIGHT), 0)));
                if let FaceState::Ready(font) = state {
                    *out.borrow_mut() = Some(measure(&cx, &font));
                }
            });
            jobs.run_all();
        }
        out.into_inner().expect("the face loaded")
    }

    /// A band shorter than a 40-point sample's ink, though taller than its capitals.
    const BAND: f32 = 30.0;

    #[test]
    fn features_change_the_sample_and_only_band_fitting_shrinks_it() {
        let ink = DataColor::new(Color32::BLACK);
        let (plain, proportional, absent, (tall, tall_ink), band, exact) = with_face(|cx, font| {
            let size = |sample: &Sample<'_>| lay_out(cx, sample, sample.points, Breaks::LINE);
            let figures = Sample::new("1111", font, 40.0, ink);
            let tall = Sample::new("Égy", font, 40.0, ink);
            let fitted = |fit| sample_line(cx, tall, BAND, None, fit).laid.size();
            let whole = size(&tall);
            (
                size(&figures).size(),
                size(&Sample { features: &[(*b"pnum", 1)], ..figures }).size(),
                size(&Sample { features: &[(*b"smcp", 1)], ..figures }).size(),
                (whole.size(), whole.galley.mesh_bounds.height()),
                fitted(Fit::Band),
                fitted(Fit::Exact),
            )
        });
        // Ubuntu's figures are tabular by default; proportional ones make "1" narrower.
        assert!(proportional.x < plain.x, "pnum narrows the figures: {proportional:?} against {plain:?}");
        // A feature the face lacks lays out as the default does, line height and all.
        assert_eq!(absent, plain, "the feature path lays out like the default one");
        assert!(tall_ink > BAND, "the sample's ink is taller than the band");
        assert!(band.x < tall.x, "a band shorter than the ink shrinks a fitted sample");
        assert_eq!(exact, tall, "an exact sample keeps its size in the same band");
    }
}
