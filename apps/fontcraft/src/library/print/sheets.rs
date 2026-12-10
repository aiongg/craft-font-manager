//! The printed sheets: a family's specimen and a style's glyphs, laid out on the paper and written
//! as PDF with their fonts embedded (only the glyphs the pages use).
//!
//! Layout first makes each page a list of [`Item`]s, measured with the fonts' own advances, so the
//! page count is known before anything is written; the footers then name it.

use std::sync::Arc;

use craft::i18n::{Direction, Format, base_direction};
use craft::pdf::write::backend::color::rgb;
use craft::pdf::write::backend::geom::{PathBuilder, Point};
use craft::pdf::write::backend::page::PageSettings;
use craft::pdf::write::backend::paint::{Fill, Stroke};
use craft::pdf::write::backend::text::{Font, GlyphId, KrillaGlyph, TextDirection};
use craft::pdf::write::backend::{SerializeSettings, surface::Surface};
use craft::pdf::write::{self, Metadata, WriteError, Writer};
use skrifa::instance::{LocationRef, Size};
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

use crate::words::LibraryWords;

/// The paper a sheet is laid out on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paper {
    #[default]
    A4,
    Letter,
}

impl Paper {
    pub const ALL: [Paper; 2] = [Paper::A4, Paper::Letter];

    /// Width and height in points.
    pub fn size(self) -> (f32, f32) {
        match self {
            Paper::A4 => (595.28, 841.89),
            Paper::Letter => (612.0, 792.0),
        }
    }

    /// The key the dialog and the settings keep it under.
    pub fn key(self) -> &'static str {
        match self {
            Paper::A4 => "a4",
            Paper::Letter => "letter",
        }
    }

    pub fn from_key(key: &str) -> Option<Paper> {
        Paper::ALL.into_iter().find(|paper| paper.key() == key)
    }

    /// The usual paper where the language tag `tag` (such as `en-US`) is spoken: Letter in the
    /// Americas' Letter countries and the Philippines, A4 elsewhere and without a region.
    pub fn for_language(tag: &str) -> Paper {
        const LETTER: [&str; 9] = ["US", "CA", "MX", "PH", "CL", "CO", "VE", "GT", "PR"];
        let region = tag.split(['-', '_']).skip(1).find(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()));
        match region {
            Some(region) if LETTER.iter().any(|letter| letter.eq_ignore_ascii_case(region)) => Paper::Letter,
            _ => Paper::A4,
        }
    }
}

/// A font as read from its file.
#[derive(Clone)]
pub struct FaceData {
    pub style: String,
    pub data: Arc<[u8]>,
    pub index: u32,
}

/// What a sheet shows.
pub enum Content {
    /// A family's specimen: the style at `shown` of `faces` on the first page, then, with
    /// `every_style` and more than one style, a section for each style.
    Specimen { faces: Vec<FaceData>, shown: usize, every_style: bool, sample: String, paragraph: String },
    /// Every character of one style in a grid of outlined cells, grouped by Unicode block, with
    /// its code point under it.
    Glyphs(FaceData, GlyphLook),
}

/// How a glyph sheet looks.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphLook {
    /// The glyphs' size in points, within [`GLYPH_SIZES`].
    pub size: f32,
    /// The font file's format, such as OTF; empty leaves it out.
    pub format: String,
    /// The colour of the headings and the cells' outlines: see [`paper_accent`].
    pub accent: Rgb,
    /// The date in the top corner, written out; none leaves the corner empty.
    pub date: Option<String>,
}

impl Default for GlyphLook {
    fn default() -> Self {
        GlyphLook { size: DEFAULT_GLYPH_SIZE, format: String::new(), accent: DARK_GRAY, date: None }
    }
}

/// The sizes a glyph sheet can print its glyphs at, in points.
pub const GLYPH_SIZES: std::ops::RangeInclusive<f64> = 6.0..=48.0;
/// The glyphs' size until the user picks another.
pub const DEFAULT_GLYPH_SIZE: f32 = 12.0;
/// The headings' colour when the theme's accent is too pale for white paper.
const DARK_GRAY: Rgb = [64, 64, 64];

/// The theme's `accent` as the sheet's headings and outlines show it on white paper: itself when
/// text in it reads on white (4.5:1), else dark gray.
pub fn paper_accent(accent: Rgb) -> Rgb {
    let linear = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let luminance = 0.2126 * linear(accent[0]) + 0.7152 * linear(accent[1]) + 0.0722 * linear(accent[2]);
    if 1.05 / (luminance + 0.05) >= 4.5 { accent } else { DARK_GRAY }
}

/// `color` mixed with white paper: `part` of it, the rest white.
fn on_paper(color: Rgb, part: f32) -> Rgb {
    color.map(|c| (f32::from(c) * part + 255.0 * (1.0 - part)).round().clamp(0.0, 255.0) as u8)
}

/// A sheet to write.
pub struct Sheet {
    pub family: String,
    pub content: Content,
    pub paper: Paper,
    /// The interface's face, for the headings, notes and code points; none draws them in the
    /// sheet's own face.
    pub label: Option<FaceData>,
    pub words: LibraryWords,
    pub format: Format,
}

/// A written sheet.
#[derive(Debug)]
pub struct Written {
    pub pdf: Vec<u8>,
    pub pages: usize,
}

/// Why a sheet could not be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The font of this style can't be read or embedded.
    Font(String),
    /// The PDF writer's message.
    Pdf(String),
}

impl From<WriteError> for Failure {
    fn from(e: WriteError) -> Self {
        Failure::Pdf(e.to_string())
    }
}

/// The margin round each page, in points.
const MARGIN: f32 = 48.0;
/// The width of a rule across the page, in points.
const RULE_WIDTH: f32 = 0.5;
/// The waterfall's sizes, smallest first; the page takes as many as fit.
const WATERFALL: [f32; 12] = [8.0, 9.0, 10.0, 12.0, 14.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 72.0];
/// Room for the size beside each waterfall line.
const SIZE_COLUMN: f32 = 34.0;
/// The glyph grid's cells: the narrowest a cell may be, as a multiple of the glyphs' size and in
/// points, and the room round a glyph and under its code point.
const CELL_WIDTH_PER_SIZE: f32 = 2.2;
const CELL_MIN_WIDTH: f32 = 22.0;
const CELL_PAD: f32 = 6.0;
/// The size of a cell's code point and of the section headings.
const CODE_SIZE: f32 = 5.5;
const HEADING_SIZE: f32 = 7.0;
/// The width of the rule under the glyph sheet's title.
const TITLE_RULE_WIDTH: f32 = 1.5;
/// The size of the glyph sheet's title.
const TITLE_SIZE: f32 = 26.0;
/// The most lines the character summary takes.
const CHARACTER_LINES: usize = 4;
/// The most lines a style's paragraph takes in the every-style sections.
const SECTION_LINES: usize = 3;

/// A colour on the page: red, green and blue.
pub type Rgb = [u8; 3];

const INK: Rgb = [0, 0, 0];
const MUTED: Rgb = [96, 96, 96];
const RULE: Rgb = [180, 180, 180];

/// A font ready to measure and to embed.
struct Face {
    data: Arc<[u8]>,
    index: u32,
    font: Font,
    upem: f32,
    ascent: f32,
    descent: f32,
}

impl Face {
    fn load(face: &FaceData) -> Result<Face, Failure> {
        let unreadable = || Failure::Font(face.style.clone());
        let parsed = FontRef::from_index(&face.data, face.index).map_err(|_| unreadable())?;
        let metrics = parsed.metrics(Size::unscaled(), LocationRef::default());
        let font = write::font(&face.data, face.index, None).map_err(|_| unreadable())?;
        Ok(Face {
            data: Arc::clone(&face.data),
            index: face.index,
            font,
            upem: f32::from(metrics.units_per_em.max(1)),
            ascent: metrics.ascent,
            descent: metrics.descent,
        })
    }

    fn parsed(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(&self.data, self.index).ok()
    }

    /// The width of `text` at `size`, from the advances of the characters' glyphs.
    fn width(&self, text: &str, size: f32) -> f32 {
        let Some(font) = self.parsed() else { return 0.0 };
        let (charmap, metrics) = (font.charmap(), font.glyph_metrics(Size::unscaled(), LocationRef::default()));
        let units: f32 = text.chars().filter_map(|c| charmap.map(c)).filter_map(|gid| metrics.advance_width(gid)).sum();
        units * size / self.upem
    }

    /// The distance between lines at `size`.
    fn line(&self, size: f32) -> f32 {
        ((self.ascent - self.descent) / self.upem).max(1.0) * size * 1.15
    }

    /// The height above the baseline at `size`.
    fn above(&self, size: f32) -> f32 {
        (self.ascent / self.upem).clamp(0.5, 1.5) * size
    }
}

/// One thing drawn on a page; `face` indexes the sheet's faces.
enum Item {
    Text {
        face: usize,
        size: f32,
        x: f32,
        y: f32,
        text: String,
        color: Rgb,
    },
    Glyph {
        face: usize,
        size: f32,
        x: f32,
        y: f32,
        glyph: u32,
        advance: f32,
        text: String,
    },
    Rule {
        x0: f32,
        x1: f32,
        y: f32,
        color: Rgb,
        width: f32,
    },
    /// A rectangle's outline: its top left corner and size.
    Frame {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgb,
    },
}

/// How the pages' footers read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Footer {
    /// The title and "Page 1 of 2".
    Pages,
    /// A rule in this colour, then the title and "1 / 2".
    Ruled(Rgb),
}

/// The pages being laid out, and the faces they draw with: the sheet's styles first, then the label face.
struct Layout {
    faces: Vec<Face>,
    label: usize,
    width: f32,
    height: f32,
    pages: Vec<Vec<Item>>,
    footer: Footer,
}

impl Layout {
    fn right(&self) -> f32 {
        self.width - MARGIN
    }

    fn bottom(&self) -> f32 {
        // The footer's line sits in the margin.
        self.height - MARGIN
    }

    fn room(&self) -> f32 {
        self.right() - MARGIN
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
    }

    fn put(&mut self, item: Item) {
        if self.pages.is_empty() {
            self.new_page();
        }
        if let Some(page) = self.pages.last_mut() {
            page.push(item);
        }
    }

    /// Draws `text` in `face` with its baseline at `y`, from the left margin, or ending at the
    /// right one when it reads right to left; cut to the line's room.
    fn line(&mut self, face: usize, size: f32, y: f32, x: f32, text: &str, color: Rgb) {
        let room = self.right() - x;
        let text = self.cut(face, size, text, room);
        let rtl = base_direction(&text) == Some(Direction::Rtl);
        let x = if rtl { self.right() - self.faces[face].width(&text, size) } else { x };
        self.put(Item::Text { face, size, x, y, text, color });
    }

    /// `text`, cut at the last character that fits in `room`.
    fn cut(&self, face: usize, size: f32, text: &str, room: f32) -> String {
        let face = &self.faces[face];
        if face.width(text, size) <= room {
            return text.to_owned();
        }
        let mut kept = String::new();
        for c in text.chars() {
            kept.push(c);
            if face.width(&kept, size) > room {
                kept.pop();
                break;
            }
        }
        kept.trim_end().to_owned()
    }

    /// `text` broken into lines of at most `room`: at spaces, and inside a word too long for a line.
    fn wrap(&self, face: usize, size: f32, text: &str, room: f32) -> Vec<String> {
        let measure = |s: &str| self.faces[face].width(s, size);
        let mut lines = Vec::new();
        let mut current = String::new();
        for word in text.split_inclusive(char::is_whitespace) {
            let tried = format!("{current}{word}");
            if measure(tried.trim_end()) <= room {
                current = tried;
                continue;
            }
            if !current.trim().is_empty() {
                lines.push(current.trim_end().to_owned());
            }
            current = String::new();
            for c in word.chars() {
                current.push(c);
                if measure(current.trim_end()) > room && current.chars().count() > 1 {
                    current.pop();
                    lines.push(current.trim_end().to_owned());
                    current = c.to_string();
                }
            }
        }
        if !current.trim().is_empty() {
            lines.push(current.trim_end().to_owned());
        }
        lines
    }

    /// Writes the pages, each with its footer: `title` and the page's number.
    fn finish(self, title: &str, words: &LibraryWords, format: &Format) -> Result<Written, Failure> {
        let count = self.pages.len().max(1);
        let metadata =
            Metadata { creator: crate::NAME.to_owned(), producer: crate::NAME.to_owned(), title: Some(title.to_owned()), ..Metadata::default() };
        let Layout { faces, label, width, height, mut pages, footer } = self;
        if pages.is_empty() {
            pages.push(Vec::new());
        }
        write::guard(|| {
            let mut writer = Writer::new(SerializeSettings::default(), metadata);
            for (at, items) in pages.iter().enumerate() {
                let settings = PageSettings::from_wh(width, height).ok_or_else(|| Failure::Pdf("paper size".to_owned()))?;
                let mut page = writer.document_mut().start_page_with(settings);
                let mut surface = page.surface();
                for item in items {
                    draw(&mut surface, &faces, item);
                }
                let numbers = [("n", format.integer(at as u64 + 1)), ("count", format.integer(count as u64))];
                let numbers = numbers.iter().map(|(key, value)| (*key, value.as_str())).collect::<Vec<_>>();
                let y = height - MARGIN / 2.0;
                let number = match footer {
                    Footer::Pages => words.print_page.fill(&numbers),
                    Footer::Ruled(color) => {
                        draw(&mut surface, &faces, &Item::Rule { x0: MARGIN, x1: width - MARGIN, y: y - 12.0, color, width: RULE_WIDTH });
                        words.print_page_short.fill(&numbers)
                    }
                };
                let items = [
                    Item::Text { face: label, size: 7.0, x: MARGIN, y, text: title.to_owned(), color: MUTED },
                    Item::Text { face: label, size: 7.0, x: width - MARGIN - faces[label].width(&number, 7.0), y, text: number, color: MUTED },
                ];
                for item in &items {
                    draw(&mut surface, &faces, item);
                }
                surface.finish();
                page.finish();
            }
            Ok(Written { pdf: writer.finish()?, pages: count })
        })
    }
}

fn paint(color: Rgb) -> rgb::Color {
    rgb::Color::new(color[0], color[1], color[2])
}

/// Strokes `path` in `color`, `width` wide.
fn stroke(surface: &mut Surface<'_>, path: PathBuilder, color: Rgb, width: f32) {
    if let Some(path) = path.finish() {
        surface.set_fill(None);
        surface.set_stroke(Some(Stroke { paint: paint(color).into(), width, ..Stroke::default() }));
        surface.draw_path(&path);
        surface.set_stroke(None);
    }
}

fn draw(surface: &mut Surface<'_>, faces: &[Face], item: &Item) {
    match item {
        Item::Text { face, size, x, y, text, color } => {
            surface.set_fill(Some(Fill { paint: paint(*color).into(), ..Fill::default() }));
            surface.draw_text(Point::from_xy(*x, *y), faces[*face].font.clone(), *size, text, false, TextDirection::Auto);
        }
        Item::Glyph { face, size, x, y, glyph, advance, text } => {
            surface.set_fill(Some(Fill { paint: paint(INK).into(), ..Fill::default() }));
            let glyphs = [KrillaGlyph::new(GlyphId::new(*glyph), *advance, 0.0, 0.0, 0.0, 0..text.len(), None)];
            surface.draw_glyphs(Point::from_xy(*x, *y), &glyphs, faces[*face].font.clone(), text, *size, false);
        }
        Item::Rule { x0, x1, y, color, width } => {
            let mut path = PathBuilder::new();
            path.move_to(*x0, *y);
            path.line_to(*x1, *y);
            stroke(surface, path, *color, *width);
        }
        Item::Frame { x, y, w, h, color } => {
            let mut path = PathBuilder::new();
            path.move_to(*x, *y);
            path.line_to(*x + *w, *y);
            path.line_to(*x + *w, *y + *h);
            path.line_to(*x, *y + *h);
            path.close();
            stroke(surface, path, *color, RULE_WIDTH);
        }
    }
}

/// Loads the sheet's faces: the styles, then the label face, or the first style again without one.
fn layout_for(sheet: &Sheet, styles: &[FaceData]) -> Result<Layout, Failure> {
    let mut faces = styles.iter().map(Face::load).collect::<Result<Vec<_>, _>>()?;
    let label = match sheet.label.as_ref().and_then(|label| Face::load(label).ok()) {
        Some(face) => {
            faces.push(face);
            faces.len() - 1
        }
        None => 0,
    };
    let (width, height) = sheet.paper.size();
    Ok(Layout { faces, label, width, height, pages: Vec::new(), footer: Footer::Pages })
}

/// The family and style as a sheet's title: the style left out when it is the regular one.
fn title(family: &str, style: &str) -> String {
    if style.trim().is_empty() || style.eq_ignore_ascii_case("regular") { family.to_owned() } else { format!("{family} {style}") }
}

/// Whether `c` stands on its own in a line of characters: no controls, spaces, combining marks
/// or private-use characters.
fn shows_alone(c: char) -> bool {
    let code = u32::from(c);
    let combining = matches!(code, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F);
    !(c.is_control() || c.is_whitespace() || combining || (0xE000..=0xF8FF).contains(&code))
}

/// The characters `face` maps, in code point order, with their glyphs.
fn characters(face: &Face) -> Vec<(char, u32)> {
    let Some(font) = face.parsed() else { return Vec::new() };
    let mut mapped: Vec<(char, u32)> = font.charmap().mappings().filter_map(|(code, gid)| Some((char::from_u32(code)?, gid.to_u32()))).collect();
    mapped.sort_unstable();
    mapped.dedup_by_key(|(c, _)| *c);
    mapped
}

/// The facts line under a specimen's title: the style, designer, foundry and version.
fn facts(face: &Face, style: &str, words: &LibraryWords) -> String {
    let mut parts = vec![style.to_owned()];
    if let Some(font) = face.parsed() {
        let text = |id: StringId| font.localized_strings(id).english_or_first().map(|s| s.to_string().trim().to_owned()).filter(|s| !s.is_empty());
        if let Some(name) = text(StringId::DESIGNER) {
            parts.push(words.print_designer.fill(&[("name", &name)]));
        }
        if let Some(name) = text(StringId::MANUFACTURER) {
            parts.push(words.print_foundry.fill(&[("name", &name)]));
        }
        if let Some(version) = text(StringId::VERSION_STRING) {
            // What follows a semicolon is the build's own notes.
            let version = version.split(';').next().unwrap_or_default();
            let version = version.strip_prefix("Version ").unwrap_or(version).trim().to_owned();
            if !version.is_empty() {
                parts.push(words.print_version.fill(&[("version", &version)]));
            }
        }
    }
    parts.retain(|part| !part.trim().is_empty());
    parts.join(" \u{b7} ")
}

/// Writes `sheet` as PDF.
pub fn write(sheet: &Sheet) -> Result<Written, Failure> {
    match &sheet.content {
        Content::Specimen { faces, shown, every_style, sample, paragraph } => {
            specimen(sheet, faces, (*shown).min(faces.len().saturating_sub(1)), *every_style, sample, paragraph)
        }
        Content::Glyphs(face, look) => glyph_sheet(sheet, face, look),
    }
}

fn specimen(sheet: &Sheet, styles: &[FaceData], shown: usize, every_style: bool, sample: &str, paragraph: &str) -> Result<Written, Failure> {
    let Some(style) = styles.get(shown) else { return Err(Failure::Font(String::new())) };
    let mut out = layout_for(sheet, styles)?;
    let (words, format, label) = (&sheet.words, &sheet.format, out.label);
    let name = title(&sheet.family, &style.style);
    out.new_page();

    // The title and the facts.
    let mut y = MARGIN + out.faces[label].above(22.0);
    out.line(label, 22.0, y, MARGIN, &name, INK);
    y += out.faces[label].line(9.0) + 4.0;
    let facts = facts(&out.faces[shown], &style.style, words);
    out.line(label, 9.0, y, MARGIN, &facts, MUTED);
    y += 10.0;
    out.put(Item::Rule { x0: MARGIN, x1: out.right(), y, color: RULE, width: RULE_WIDTH });
    y += 18.0;

    // What goes under the waterfall, measured first so the waterfall takes the rest.
    let room = out.room();
    let paragraph_lines = out.wrap(shown, 10.0, paragraph, room);
    let mapped = characters(&out.faces[shown]);
    let shown_chars: String = mapped.iter().map(|(c, _)| *c).filter(|c| shows_alone(*c)).take(400).collect();
    let mut char_lines = out.wrap(shown, 14.0, &shown_chars, room);
    char_lines.truncate(CHARACTER_LINES);
    let heading = out.faces[label].line(10.0) + 4.0;
    let below = 2.0 * (heading + 14.0)
        + paragraph_lines.len() as f32 * out.faces[shown].line(10.0)
        + out.faces[label].line(9.0)
        + char_lines.len() as f32 * out.faces[shown].line(14.0);

    // The waterfall: each size on a line, as many sizes as fit.
    let mut used = 0.0;
    for size in WATERFALL {
        let step = out.faces[shown].line(size);
        if y + used + step + below > out.bottom() {
            break;
        }
        let baseline = y + used + out.faces[shown].above(size);
        let points = words.print_points.fill(&[("size", &format.integer(size as i64))]);
        out.line(label, 7.0, baseline, MARGIN, &points, MUTED);
        out.line(shown, size, baseline, MARGIN + SIZE_COLUMN, sample, INK);
        used += step;
    }
    y += used + 14.0;

    // The paragraph.
    out.put(Item::Rule { x0: MARGIN, x1: out.right(), y: y - 8.0, color: RULE, width: RULE_WIDTH });
    y += out.faces[label].above(10.0);
    out.line(label, 10.0, y, MARGIN, words.print_paragraph.as_str(), MUTED);
    y += heading - out.faces[label].above(10.0) + out.faces[shown].above(10.0);
    for line in &paragraph_lines {
        out.line(shown, 10.0, y, MARGIN, line, INK);
        y += out.faces[shown].line(10.0);
    }
    y += 14.0;

    // The characters: how many, and the first of them.
    out.put(Item::Rule { x0: MARGIN, x1: out.right(), y: y - 8.0, color: RULE, width: RULE_WIDTH });
    y += out.faces[label].above(10.0);
    out.line(label, 10.0, y, MARGIN, words.print_characters.as_str(), MUTED);
    y += heading - out.faces[label].above(10.0) + out.faces[label].above(9.0);
    let count = mapped.len() as u64;
    out.line(label, 9.0, y, MARGIN, &words.glyphs_count.text(count, &format.integer(count)), MUTED);
    y += out.faces[label].line(9.0) - out.faces[label].above(9.0) + out.faces[shown].above(14.0);
    for line in &char_lines {
        out.line(shown, 14.0, y, MARGIN, line, INK);
        y += out.faces[shown].line(14.0);
    }

    // Every style: a section for each, as many pages as they take.
    if every_style && styles.len() > 1 {
        out.new_page();
        let mut y = MARGIN;
        for (at, face) in styles.iter().enumerate() {
            let mut lines = out.wrap(at, 9.0, paragraph, room);
            lines.truncate(SECTION_LINES);
            let height = out.faces[label].line(11.0) + out.faces[at].line(20.0) + lines.len() as f32 * out.faces[at].line(9.0) + 16.0;
            if y + height > out.bottom() && y > MARGIN {
                out.new_page();
                y = MARGIN;
            }
            y += out.faces[label].above(11.0);
            out.line(label, 11.0, y, MARGIN, &face.style, MUTED);
            y += out.faces[label].line(11.0) - out.faces[label].above(11.0) + out.faces[at].above(20.0);
            out.line(at, 20.0, y, MARGIN, sample, INK);
            y += out.faces[at].line(20.0) - out.faces[at].above(20.0) + out.faces[at].above(9.0);
            for line in &lines {
                out.line(at, 9.0, y, MARGIN, line, INK);
                y += out.faces[at].line(9.0);
            }
            y += 8.0;
            out.put(Item::Rule { x0: MARGIN, x1: out.right(), y, color: RULE, width: RULE_WIDTH });
            y += 12.0;
        }
    }
    let title = if every_style && styles.len() > 1 { sheet.family.clone() } else { name };
    out.finish(&title, words, format)
}

fn glyph_sheet(sheet: &Sheet, style: &FaceData, look: &GlyphLook) -> Result<Written, Failure> {
    let mut out = layout_for(sheet, std::slice::from_ref(style))?;
    let (words, format, label) = (&sheet.words, &sheet.format, out.label);
    let accent = look.accent;
    let outline = on_paper(accent, 0.3);
    out.footer = Footer::Ruled(outline);
    let name = title(&sheet.family, &style.style);
    // Spaces and controls draw nothing, so they get no cell.
    let mapped: Vec<(char, u32)> = characters(&out.faces[0]).into_iter().filter(|(c, _)| !c.is_control() && !c.is_whitespace()).collect();
    let size = if look.size.is_finite() { look.size.clamp(*GLYPH_SIZES.start() as f32, *GLYPH_SIZES.end() as f32) } else { DEFAULT_GLYPH_SIZE };

    // The grid: as many columns as cells of the narrowest width fit, stretched to the room.
    let columns = ((out.room() / (size * CELL_WIDTH_PER_SIZE).max(CELL_MIN_WIDTH)).floor() as usize).max(1);
    let cell_width = out.room() / columns as f32;
    let cell_height = CELL_PAD + size * 1.3 + CODE_SIZE + CELL_PAD;
    let face = &out.faces[0];
    let upem = face.upem;
    let advances = face.parsed().map(|font| {
        let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
        mapped.iter().map(|(_, gid)| metrics.advance_width(skrifa::GlyphId::new(*gid)).unwrap_or(0.0)).collect::<Vec<f32>>()
    });
    let advances = advances.unwrap_or_else(|| vec![0.0; mapped.len()]);

    // The characters by block, in code point order; the blocks the table leaves out are one "Other".
    let mut sections: Vec<(String, Vec<usize>)> = Vec::new();
    for (at, (c, _)) in mapped.iter().enumerate() {
        let block = super::blocks::block_of(*c).map_or_else(|| words.print_other_block.as_str().to_owned(), str::to_owned);
        match sections.last_mut() {
            Some((name, ats)) if *name == block => ats.push(at),
            _ => sections.push((block, vec![at])),
        }
    }

    // The heading: the sheet's kind and the date, the name in the font itself when it can draw
    // it, the facts, and a strong rule.
    out.new_page();
    let mut y = MARGIN + out.faces[label].above(HEADING_SIZE);
    out.line(label, HEADING_SIZE, y, MARGIN, &words.print_glyph_overview.as_str().to_uppercase(), accent);
    if let Some(date) = &look.date {
        let x = out.right() - out.faces[label].width(date, HEADING_SIZE);
        out.put(Item::Text { face: label, size: HEADING_SIZE, x, y, text: date.clone(), color: MUTED });
    }
    let title_face = if draws_all(&out.faces[0], &name) { 0 } else { label };
    y += out.faces[title_face].above(TITLE_SIZE) + 4.0;
    out.line(title_face, TITLE_SIZE, y, MARGIN, &name, INK);
    y += out.faces[label].line(9.0) + 8.0;
    let count = mapped.len() as u64;
    let points = if size.fract() == 0.0 { format.integer(size as i64) } else { format.number(f64::from(size), 1) };
    let facts: Vec<String> = [
        style.style.clone(),
        look.format.clone(),
        words.glyphs_count.text(count, &format.integer(count)).to_string(),
        words.print_points.fill(&[("size", &points)]),
    ]
    .into_iter()
    .filter(|fact| !fact.trim().is_empty())
    .collect();
    out.line(label, 9.0, y, MARGIN, &facts.join(" \u{b7} "), MUTED);
    y += 12.0;
    out.put(Item::Rule { x0: MARGIN, x1: out.right(), y, color: INK, width: TITLE_RULE_WIDTH });
    y += 18.0;

    // Each block: its name and count over a rule, then its cells, a row at a time.
    let heading = out.faces[label].line(HEADING_SIZE) + 4.0;
    for (block, ats) in &sections {
        // A block's name stays with its first row.
        if y + heading + cell_height > out.bottom() {
            out.new_page();
            y = MARGIN;
        }
        let baseline = y + out.faces[label].above(HEADING_SIZE);
        let text = format!("{} \u{b7} {}", block.to_uppercase(), format.integer(ats.len() as u64));
        out.line(label, HEADING_SIZE, baseline, MARGIN, &text, accent);
        let after = MARGIN + out.faces[label].width(&text, HEADING_SIZE) + 8.0;
        if after < out.right() {
            out.put(Item::Rule { x0: after, x1: out.right(), y: baseline - HEADING_SIZE * 0.3, color: outline, width: RULE_WIDTH });
        }
        y += heading;
        for row in ats.chunks(columns) {
            if y + cell_height > out.bottom() {
                out.new_page();
                y = MARGIN;
            }
            for column in 0..columns {
                let left = MARGIN + column as f32 * cell_width;
                out.put(Item::Frame { x: left, y, w: cell_width, h: cell_height, color: outline });
                let Some(&at) = row.get(column) else { continue };
                let (c, glyph) = mapped[at];
                let advance = advances.get(at).copied().unwrap_or(0.0) / upem;
                // A glyph wider than its cell is drawn smaller.
                let room = cell_width - 4.0;
                let shown = if advance * size > room && advance > 0.0 { room / advance } else { size };
                let x = left + (cell_width - advance * shown) / 2.0;
                out.put(Item::Glyph { face: 0, size: shown, x, y: y + CELL_PAD + size, glyph, advance, text: c.to_string() });
                let code = format!("{:04X}", u32::from(c));
                let code_x = left + (cell_width - out.faces[label].width(&code, CODE_SIZE)) / 2.0;
                out.put(Item::Text { face: label, size: CODE_SIZE, x: code_x, y: y + cell_height - CELL_PAD + 1.0, text: code, color: MUTED });
            }
            y += cell_height;
        }
        y += 12.0;
    }
    let footer = words.print_glyphs_footer.fill(&[("name", &name)]);
    out.finish(&footer, words, format)
}

/// Whether `face` draws every character of `text` but its spaces.
fn draws_all(face: &Face, text: &str) -> bool {
    let Some(font) = face.parsed() else { return false };
    let charmap = font.charmap();
    text.chars().filter(|c| !c.is_whitespace()).all(|c| charmap.map(c).is_some())
}

#[cfg(test)]
mod tests {
    use epaint_default_fonts::HACK_REGULAR;

    use super::*;

    /// A tiny font of a few glyphs.
    const SLIDER: &[u8] = include_bytes!("../testdata/SliderTest-Variable.ttf");

    fn face(style: &str, data: &[u8]) -> FaceData {
        FaceData { style: style.to_owned(), data: Arc::from(data), index: 0 }
    }

    fn sheet(content: Content) -> Sheet {
        Sheet { family: "Hack".to_owned(), content, paper: Paper::A4, label: None, words: LibraryWords::default(), format: Format::from_tag("en") }
    }

    fn specimen(faces: Vec<FaceData>, every_style: bool) -> Content {
        let sample = crate::library::samples::PANGRAM.to_owned();
        Content::Specimen { faces, shown: 0, every_style, sample: sample.clone(), paragraph: [sample.as_str(); 4].join(" ") }
    }

    fn pages(written: &Written) -> usize {
        craft::pdf::open_slice(&written.pdf, None).expect("the PDF opens").pages().len()
    }

    #[test]
    fn a_specimen_takes_one_page_and_every_style_of_a_large_family_takes_more() {
        let one = write(&sheet(specimen(vec![face("Regular", HACK_REGULAR)], false))).expect("the specimen is written");
        assert_eq!((one.pages, pages(&one)), (1, 1), "one style fits on one page");
        let styles: Vec<FaceData> = (0..24).map(|at| face(&format!("Style {at}"), HACK_REGULAR)).collect();
        let all = write(&sheet(specimen(styles, true))).expect("the family's specimen is written");
        assert!(pages(&all) > 1, "a family of many styles runs over more pages");
        assert_eq!(all.pages, pages(&all), "the footers count the pages the PDF has");
    }

    #[test]
    fn a_glyph_sheet_has_more_pages_for_a_font_of_more_characters() {
        let small = write(&sheet(Content::Glyphs(face("Regular", SLIDER), GlyphLook::default()))).expect("the glyph sheet is written");
        let large = write(&sheet(Content::Glyphs(face("Regular", HACK_REGULAR), GlyphLook::default()))).expect("the glyph sheet is written");
        assert_eq!(pages(&small), 1, "a few characters fit on one page");
        assert!(pages(&large) > pages(&small), "a font of many characters takes more pages");
    }

    #[test]
    fn larger_glyphs_take_more_pages_and_the_footers_count_them() {
        let at = |size: f32| {
            let look = GlyphLook { size, ..GlyphLook::default() };
            write(&sheet(Content::Glyphs(face("Regular", HACK_REGULAR), look))).expect("the glyph sheet is written")
        };
        let (small, large) = (at(8.0), at(36.0));
        assert!(pages(&large) > pages(&small), "bigger cells hold fewer glyphs a page");
        assert_eq!(large.pages, pages(&large), "the footers count the pages the PDF has");
    }

    #[test]
    fn a_pale_accent_prints_dark_gray_and_a_deep_one_as_itself() {
        let deep = [40, 60, 160];
        assert_eq!(paper_accent(deep), deep, "a deep accent reads on white paper");
        assert_ne!(paper_accent([250, 230, 120]), [250, 230, 120], "a pale accent would not read on white paper");
    }
}
