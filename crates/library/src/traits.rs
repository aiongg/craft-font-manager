//! What a face's data says about its look: class, scripts, contrast, x-height, and the automatic
//! tags derived from them. Pure functions over font bytes; nothing here touches the disk.

use serde::{Deserialize, Serialize};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::TableProvider;
use skrifa::raw::types::Tag;
use skrifa::{FontRef, MetadataProvider};

use crate::face::{FaceFlags, ScannedFace};

/// The design class of a face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Class {
    /// Serif, bracketed or not.
    Serif,
    /// Slab serif.
    Slab,
    /// Sans serif.
    Sans,
    /// Formal or connected script.
    Script,
    /// Monospaced.
    Mono,
    /// Handwriting, marker, brush.
    Handwritten,
    /// Blackletter (fraktur, textura).
    Blackletter,
    /// Decorative, ornamental or symbol faces.
    Decorative,
}

/// What [`analyze`] found out about one face.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Traits {
    /// The design class, when the tables or the family name state one.
    pub class: Option<Class>,
    /// The automatic tags of the face, a set of `TAG_*` bits.
    pub auto_tags: u32,
    /// The scripts the face covers, a set of `SCRIPT_*` bits.
    pub scripts: u128,
    /// Thickest over thinnest stroke of the letter `o` (about 1 for monoline, 3 and more for
    /// high contrast), or the value a PANOSE contrast digit stands for; `None` when unknown.
    pub contrast: Option<f32>,
    /// The x-height over the em; `None` when unknown.
    pub x_height: Option<f32>,
    /// Width over normal width: 1.0 is normal.
    pub width_ratio: f32,
    /// 1 to 1000; 400 is regular.
    pub weight: u16,
    /// Italic or oblique.
    pub italic: bool,
    /// The font has variation axes.
    pub variable: bool,
    /// The font has glyphs that draw in colour (COLR, sbix or CBDT); SVG glyphs do not count, as
    /// they are not drawn.
    pub colour: bool,
    /// A short sample made only of characters the face maps, separated by spaces; empty when the
    /// face has Latin letters, which a sample text can use.
    pub own_sample: String,
}

macro_rules! bits {
    ($ty:ty; $($(#[$doc:meta])* $name:ident = $n:expr, $label:expr;)*) => {
        $($(#[$doc])* pub const $name: $ty = 1 << $n;)*
    };
}

bits! { u32;
    /// Serif class.
    TAG_SERIF = 0, "serif";
    /// Slab serif class.
    TAG_SLAB = 1, "slab";
    /// Sans serif class.
    TAG_SANS = 2, "sans";
    /// Script class.
    TAG_SCRIPT = 3, "script";
    /// Monospaced class.
    TAG_MONO = 4, "mono";
    /// Handwritten class.
    TAG_HANDWRITTEN = 5, "handwritten";
    /// Blackletter class.
    TAG_BLACKLETTER = 6, "blackletter";
    /// Decorative class.
    TAG_DECORATIVE = 7, "decorative";
    /// A variable font.
    TAG_VARIABLE = 8, "variable";
    /// An italic or oblique face.
    TAG_ITALIC = 9, "italic";
    /// Weight under 350 at regular width.
    TAG_LIGHT = 10, "light";
    /// Weight from 550.
    TAG_HEAVY = 11, "heavy";
    /// Under 87.5% of normal width.
    TAG_CONDENSED = 12, "condensed";
    /// Over 112.5% of normal width.
    TAG_WIDE = 13, "wide";
    /// Stroke contrast from 3.0.
    TAG_HIGH_CONTRAST = 14, "high contrast";
    /// Stroke contrast under 1.5.
    TAG_MONOLINE = 15, "monoline";
    /// X-height from 0.52 em.
    TAG_BIG_X_HEIGHT = 16, "big x-height";
    /// X-height under 0.45 em.
    TAG_SMALL_X_HEIGHT = 17, "small x-height";
    /// Colour glyphs that draw in colour.
    TAG_COLOUR = 18, "colour";
}

/// Every automatic tag with the English name search matches against, in bit order.
pub fn tag_names() -> &'static [(u32, &'static str)] {
    &[
        (TAG_SERIF, "serif"),
        (TAG_SLAB, "slab"),
        (TAG_SANS, "sans"),
        (TAG_SCRIPT, "script"),
        (TAG_MONO, "mono"),
        (TAG_HANDWRITTEN, "handwritten"),
        (TAG_BLACKLETTER, "blackletter"),
        (TAG_DECORATIVE, "decorative"),
        (TAG_VARIABLE, "variable"),
        (TAG_ITALIC, "italic"),
        (TAG_LIGHT, "light"),
        (TAG_HEAVY, "heavy"),
        (TAG_CONDENSED, "condensed"),
        (TAG_WIDE, "wide"),
        (TAG_HIGH_CONTRAST, "high contrast"),
        (TAG_MONOLINE, "monoline"),
        (TAG_BIG_X_HEIGHT, "big x-height"),
        (TAG_SMALL_X_HEIGHT, "small x-height"),
        (TAG_COLOUR, "colour"),
    ]
}

/// A script a face can cover: its ISO 15924 code, the bit in a script set and the characters
/// that all have to be mapped in the `cmap`.
struct ScriptProbe {
    code: &'static str,
    bit: u128,
    chars: &'static [u32],
}

/// The first code point of an Indic block; every block has the letter KA and vowel sign AA at the
/// same offsets.
const INDIC_KA: u32 = 0x15;
const INDIC_AA: u32 = 0x3E;

const fn indic(block: u32) -> [u32; 2] {
    [block + INDIC_KA, block + INDIC_AA]
}

macro_rules! scripts {
    ($($bit_name:ident = $n:expr, $code:expr, $chars:expr;)*) => {
        $(
            #[doc = concat!("The script set bit of ISO 15924 `", $code, "`.")]
            pub const $bit_name: u128 = 1 << $n;
        )*
        const PROBES: &[ScriptProbe] = &[$(ScriptProbe { code: $code, bit: $bit_name, chars: &$chars }),*];
    };
}

scripts! {
    SCRIPT_LATIN = 0, "Latn", [0x41, 0x5A, 0x61, 0x7A, 0x45, 0x65];
    SCRIPT_GREEK = 1, "Grek", [0x3B1, 0x3B2, 0x3B3, 0x391, 0x392, 0x393];
    SCRIPT_CYRILLIC = 2, "Cyrl", [0x430, 0x431, 0x432, 0x410, 0x411, 0x412];
    SCRIPT_ARMENIAN = 3, "Armn", [0x531, 0x561, 0x562];
    SCRIPT_GEORGIAN = 4, "Geor", [0x10D0, 0x10D1, 0x10D2];
    SCRIPT_HEBREW = 5, "Hebr", [0x5D0, 0x5D1, 0x5D2];
    SCRIPT_ARABIC = 6, "Arab", [0x627, 0x628, 0x62A];
    SCRIPT_DEVANAGARI = 7, "Deva", indic(0x0900);
    SCRIPT_BENGALI = 8, "Beng", indic(0x0980);
    SCRIPT_GURMUKHI = 9, "Guru", indic(0x0A00);
    SCRIPT_GUJARATI = 10, "Gujr", indic(0x0A80);
    SCRIPT_ODIA = 11, "Orya", indic(0x0B00);
    SCRIPT_TAMIL = 12, "Taml", indic(0x0B80);
    SCRIPT_TELUGU = 13, "Telu", indic(0x0C00);
    SCRIPT_KANNADA = 14, "Knda", indic(0x0C80);
    SCRIPT_MALAYALAM = 15, "Mlym", indic(0x0D00);
    SCRIPT_THAI = 16, "Thai", [0x0E01, 0x0E32];
    SCRIPT_LAO = 17, "Laoo", [0x0E81, 0x0EB2];
    SCRIPT_TIBETAN = 18, "Tibt", [0x0F40, 0x0F41, 0x0F42];
    SCRIPT_MYANMAR = 19, "Mymr", [0x1000, 0x1001, 0x102C];
    SCRIPT_KHMER = 20, "Khmr", [0x1780, 0x1781, 0x17B6];
    SCRIPT_SINHALA = 21, "Sinh", [0x0D9A, 0x0DAF, 0x0DCF];
    SCRIPT_ETHIOPIC = 22, "Ethi", [0x1200, 0x1201, 0x1208];
    SCRIPT_HANGUL = 23, "Hang", [0xD55C, 0xAE00, 0xAC00];
    SCRIPT_HIRAGANA = 24, "Hira", [0x3042, 0x3044, 0x3046];
    SCRIPT_KATAKANA = 25, "Kana", [0x30A2, 0x30A4, 0x30A6];
    SCRIPT_HAN = 26, "Hani", [0x4E2D, 0x56FD, 0x65E5];
    SCRIPT_SYMBOLS = 27, "Zsym", [0x2192, 0x2605, 0x2713];
    SCRIPT_MATH = 28, "Zmth", [0x2211, 0x222B, 0x2264, 0x2260];
    SCRIPT_EMOJI = 29, "Zsye", [0x1F600, 0x1F44D, 0x2764];
}

/// The ISO 15924 code and bit of every script a script set can hold, in bit order.
pub fn script_codes() -> impl Iterator<Item = (&'static str, u128)> {
    PROBES.iter().map(|p| (p.code, p.bit))
}

/// Name fragments (lowercase) that mark a blackletter face; the tables have no class for it.
const BLACKLETTER: [&str; 7] = ["fraktur", "blackletter", "black letter", "textura", "old english", "schwabacher", "rotunda"];

/// The class of a face from its OS/2 `sFamilyClass` (high byte: the IBM class), the PANOSE
/// digits, the fixed-pitch flag and, last, the family name.
fn classify(family: &str, family_class: i16, panose: [u8; 10], fixed_pitch: bool) -> Option<Class> {
    let name = family.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    // Whole words of the name, so "Encode Sans" isn't read as a "code" font.
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    // PANOSE Latin Text proportion 9 is monospaced.
    if fixed_pitch || (panose[0] == 2 && panose[3] == 9) {
        return Some(Class::Mono);
    }
    if has(&BLACKLETTER) {
        return Some(Class::Blackletter);
    }
    // PANOSE family kind: 3 Latin Hand Written, 4 Latin Decoratives, 5 Latin Symbol.
    match panose[0] {
        3 => return Some(if family_class >> 8 == 10 { Class::Script } else { Class::Handwritten }),
        4 | 5 => return Some(Class::Decorative),
        _ => {}
    }
    match family_class >> 8 {
        // 4 is Clarendon: bracketed serifs (Georgia), not slabs.
        1..=4 | 7 => return Some(Class::Serif),
        5 => return Some(Class::Slab),
        8 => return Some(Class::Sans),
        9 | 12 => return Some(Class::Decorative),
        10 => return Some(if has(&["hand", "marker", "brush", "pen", "chalk"]) { Class::Handwritten } else { Class::Script }),
        _ => {}
    }
    // PANOSE Latin Text serif style: 11-15 are sans (normal, obtuse, perpendicular, flared,
    // rounded); square (6) is a slab; the rest, the square coves (bracketed serifs, as Georgia's)
    // included, are serifs.
    if panose[0] == 2 {
        match panose[1] {
            11..=15 => return Some(Class::Sans),
            6 => return Some(Class::Slab),
            2..=10 => return Some(Class::Serif),
            _ => {}
        }
    }
    // Last, the name.
    if words.iter().any(|w| matches!(*w, "mono" | "monospace" | "monospaced" | "code" | "courier") || w.starts_with("consol")) {
        Some(Class::Mono)
    } else if has(&["slab"]) {
        Some(Class::Slab)
    } else if has(&["sans", "grotesk", "grotesque", "gothic"]) {
        Some(Class::Sans)
    } else if has(&["serif", "roman", "garamond", "times", "bodoni", "baskerville", "caslon"]) {
        Some(Class::Serif)
    } else if has(&["hand", "marker", "brush", "chalk"]) {
        Some(Class::Handwritten)
    } else if has(&["script"]) {
        Some(Class::Script)
    } else {
        None
    }
}

/// A box in font units: left, bottom, right, top.
type Box2 = [f32; 4];

/// The box of each contour of an outline: its on-curve points and the extremes of its curves.
#[derive(Default)]
struct ContourBoxes {
    boxes: Vec<Box2>,
    at: (f32, f32),
}

impl ContourBoxes {
    fn add(&mut self, (x, y): (f32, f32)) {
        if let Some(b) = self.boxes.last_mut() {
            *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
    }

    /// Adds the points of the curve from the current point through `controls` to `to` where either coordinate turns.
    fn add_curve(&mut self, controls: &[(f32, f32)], to: (f32, f32)) {
        let mut points = vec![self.at];
        points.extend_from_slice(controls);
        points.push(to);
        let axis = |pick: fn(&(f32, f32)) -> f32| points.iter().map(pick).collect::<Vec<f32>>();
        let (xs, ys) = (axis(|p| p.0), axis(|p| p.1));
        for t in turns(&xs).into_iter().chain(turns(&ys)) {
            self.add((bezier(&xs, t), bezier(&ys, t)));
        }
        self.add(to);
        self.at = to;
    }
}

/// The value at `t` of the Bézier curve with the coordinates `c` (three for a quadratic, four for a cubic).
fn bezier(c: &[f32], t: f32) -> f32 {
    let u = 1.0 - t;
    match c {
        [a, b, d] => u * u * a + 2.0 * u * t * b + t * t * d,
        [a, b, d, e] => u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * d + t * t * t * e,
        _ => 0.0,
    }
}

/// The parameters inside (0, 1) where the Bézier coordinate `c` stops rising or falling.
fn turns(c: &[f32]) -> Vec<f32> {
    let inside = |t: &f32| *t > 0.0 && *t < 1.0;
    match c {
        [a, b, d] => {
            let denominator = a - 2.0 * b + d;
            if denominator == 0.0 { Vec::new() } else { [(a - b) / denominator].into_iter().filter(inside).collect() }
        }
        [a, b, d, e] => {
            // The derivative over 3: qa t² + qb t + qc.
            let (qa, qb, qc) = (-a + 3.0 * b - 3.0 * d + e, 2.0 * (a - 2.0 * b + d), b - a);
            let roots = if qa.abs() < f32::EPSILON {
                if qb == 0.0 { Vec::new() } else { vec![-qc / qb] }
            } else {
                let discriminant = qb * qb - 4.0 * qa * qc;
                if discriminant < 0.0 {
                    Vec::new()
                } else {
                    let root = discriminant.sqrt();
                    vec![(-qb + root) / (2.0 * qa), (-qb - root) / (2.0 * qa)]
                }
            };
            roots.into_iter().filter(inside).collect()
        }
        _ => Vec::new(),
    }
}

impl OutlinePen for ContourBoxes {
    fn move_to(&mut self, x: f32, y: f32) {
        self.boxes.push([x, y, x, y]);
        self.at = (x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.add((x, y));
        self.at = (x, y);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.add_curve(&[(cx0, cy0)], (x, y));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.add_curve(&[(cx0, cy0), (cx1, cy1)], (x, y));
    }

    fn close(&mut self) {}
}

/// The thickest stroke of a ring over its thinnest, from the outer contour's box and the largest box inside it: the
/// widest of the four clearances between them (left, right, top and bottom) over the narrowest, so a counter set off
/// center counts. `None` without an inner contour or with a stroke of no thickness.
fn stroke_ratio(boxes: &[Box2]) -> Option<f32> {
    let area = |b: &Box2| (b[2] - b[0]) * (b[3] - b[1]);
    let outer = boxes.iter().copied().max_by(|a, b| area(a).total_cmp(&area(b)))?;
    let inside = |b: &&Box2| **b != outer && b[0] > outer[0] && b[1] > outer[1] && b[2] < outer[2] && b[3] < outer[3];
    let inner = boxes.iter().filter(inside).max_by(|a, b| area(a).total_cmp(&area(b)))?;
    let clearances = [inner[0] - outer[0], outer[2] - inner[2], inner[1] - outer[1], outer[3] - inner[3]];
    let thin = clearances.iter().copied().fold(f32::INFINITY, f32::min);
    let thick = clearances.iter().copied().fold(0.0, f32::max);
    (thin > 0.0).then(|| thick / thin)
}

/// The contrast a PANOSE contrast digit states for a Latin text face: 2 to 4 low, 5 to 7 medium, 8 and 9 high,
/// as a ratio inside the matching tag band.
fn panose_contrast(panose: [u8; 10]) -> Option<f32> {
    if panose[0] != 2 {
        return None;
    }
    match panose[4] {
        2..=4 => Some(1.0),
        5..=7 => Some(2.0),
        8 | 9 => Some(3.5),
        _ => None,
    }
}

/// The scripts whose key characters the `cmap` maps, as a script set.
fn read_scripts(font: &FontRef<'_>) -> u128 {
    let map = font.charmap();
    let mapped = |c: u32| char::from_u32(c).is_some_and(|c| map.map(c).is_some());
    PROBES.iter().filter(|p| p.chars.iter().copied().all(mapped)).fold(0, |set, p| set | p.bit)
}

/// The most characters in [`Traits::own_sample`].
const OWN_SAMPLE_LEN: usize = 36;

/// Whether `c` is drawn as a visible mark rather than as spacing, control, format or combining.
fn is_visible(c: char) -> bool {
    !(c.is_control()
        || c.is_whitespace()
        || matches!(u32::from(c), 0xAD | 0x300..=0x36F | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0xFE00..=0xFE0F | 0xFEFF | 0xE0000..=0xE0FFF))
}

/// Up to [`OWN_SAMPLE_LEN`] visible characters the `cmap` maps, taken at even steps through its
/// code points in order, so a font with several blocks shows all of them.
fn own_sample(font: &FontRef<'_>) -> String {
    let mut mapped: Vec<char> =
        font.charmap().mappings().filter_map(|(c, g)| char::from_u32(c).filter(|c| g.to_u32() != 0 && is_visible(*c))).collect();
    mapped.sort_unstable();
    mapped.dedup();
    let step = mapped.len().div_ceil(OWN_SAMPLE_LEN).max(1);
    let picked: Vec<String> = mapped.iter().step_by(step).take(OWN_SAMPLE_LEN).map(char::to_string).collect();
    picked.join(" ")
}

/// The shape numbers read from outlines and metrics: the x-height over the em and the contrast of `o`.
fn read_shape(font: &FontRef<'_>, face: &ScannedFace, panose: [u8; 10]) -> (Option<f32>, Option<f32>) {
    let Ok(head) = font.head() else { return (None, None) };
    let em = f32::from(head.units_per_em());
    if em <= 0.0 {
        return (None, None);
    }
    let location = font.axes().location(face.variations.iter().map(|(tag, value)| (Tag::new(tag), *value)));
    let map = font.charmap();
    let outlines = font.outline_glyphs();
    let boxes = |c: char| -> Option<Vec<Box2>> {
        let id = map.map(c)?;
        let mut pen = ContourBoxes::default();
        outlines.get(id)?.draw(DrawSettings::unhinted(Size::unscaled(), LocationRef::from(&location)), &mut pen).ok()?;
        Some(pen.boxes)
    };
    let metrics = font.metrics(Size::unscaled(), &location);
    let x_top = || boxes('x')?.iter().map(|b| b[3]).reduce(f32::max);
    let x_height = metrics.x_height.filter(|v| *v > 0.0).or_else(x_top).map(|x| x / em);
    let contrast = boxes('o').and_then(|b| stroke_ratio(&b)).or_else(|| panose_contrast(panose));
    (x_height, contrast)
}

/// The automatic tags of a face with these traits (class, weight, width, contrast, x-height, and
/// the italic and variable flags).
fn tags_of(t: &Traits) -> u32 {
    let tags = match t.class {
        Some(Class::Serif) => TAG_SERIF,
        Some(Class::Slab) => TAG_SLAB,
        Some(Class::Sans) => TAG_SANS,
        Some(Class::Script) => TAG_SCRIPT,
        Some(Class::Mono) => TAG_MONO,
        Some(Class::Handwritten) => TAG_HANDWRITTEN,
        Some(Class::Blackletter) => TAG_BLACKLETTER,
        Some(Class::Decorative) => TAG_DECORATIVE,
        None => 0,
    };
    let regular_width = (0.875..=1.125).contains(&t.width_ratio);
    let flags = [
        (t.variable, TAG_VARIABLE),
        (t.colour, TAG_COLOUR),
        (t.italic, TAG_ITALIC),
        (regular_width && t.weight < 350, TAG_LIGHT),
        (t.weight >= 550, TAG_HEAVY),
        (t.width_ratio < 0.875, TAG_CONDENSED),
        (t.width_ratio > 1.125, TAG_WIDE),
        (t.contrast.is_some_and(|c| c >= 3.0), TAG_HIGH_CONTRAST),
        (t.contrast.is_some_and(|c| c < 1.5), TAG_MONOLINE),
        (t.x_height.is_some_and(|x| x >= 0.52), TAG_BIG_X_HEIGHT),
        (t.x_height.is_some_and(|x| x < 0.45), TAG_SMALL_X_HEIGHT),
    ];
    flags.iter().filter(|(on, _)| *on).fold(tags, |acc, (_, bit)| acc | bit)
}

/// The traits of face `index` of the font file `data`, with `face` as the scan read it. `None`
/// when the data cannot be parsed as that face.
pub fn analyze(data: &[u8], index: u32, face: &ScannedFace) -> Option<Traits> {
    let font = FontRef::from_index(data, index).ok()?;
    let os2 = font.os2().ok();
    let family_class = os2.as_ref().map_or(0, |t| t.s_family_class());
    let panose: [u8; 10] = os2.as_ref().and_then(|t| t.panose_10().try_into().ok()).unwrap_or([0; 10]);
    let fixed_pitch = face.flags.contains(FaceFlags::FIXED_PITCH) || font.post().is_ok_and(|p| p.is_fixed_pitch() != 0);
    let scripts = read_scripts(&font);
    // Monospacing, contrast and x-height are read from Latin letters: a face without them (an
    // emoji, symbol or math face, or one for other scripts) gets none of them.
    let letters = scripts & SCRIPT_LATIN != 0;
    let (x_height, contrast) = if letters { read_shape(&font, face, panose) } else { (None, None) };
    let class = classify(&face.family, family_class, panose, fixed_pitch).filter(|class| letters || *class != Class::Mono);
    let mut traits = Traits {
        class,
        auto_tags: 0,
        scripts,
        contrast,
        x_height,
        width_ratio: if face.width > 0.0 { face.width / 100.0 } else { 1.0 },
        weight: face.weight.clamp(1.0, 1000.0) as u16,
        italic: face.flags.contains(FaceFlags::ITALIC),
        variable: face.flags.contains(FaceFlags::VARIABLE),
        colour: crate::facts::drawn_in_colour(&font),
        own_sample: if letters { String::new() } else { own_sample(&font) },
    };
    traits.auto_tags = tags_of(&traits);
    Some(traits)
}

/// The tags that describe a family's look as one face shows it: weight, width, contrast and
/// x-height.
const LOOK_TAGS: u32 = TAG_LIGHT | TAG_HEAVY | TAG_CONDENSED | TAG_WIDE | TAG_HIGH_CONTRAST | TAG_MONOLINE | TAG_BIG_X_HEIGHT | TAG_SMALL_X_HEIGHT;

/// The regular weight.
const REGULAR_WEIGHT: i32 = 400;

/// The face that stands for a family's look: the upright one nearest the regular weight, then
/// nearest the normal width.
fn representative(faces: &[Traits]) -> Option<&Traits> {
    faces.iter().min_by(|a, b| {
        let key = |t: &Traits| (t.italic, (i32::from(t.weight) - REGULAR_WEIGHT).abs());
        key(a).cmp(&key(b)).then((a.width_ratio - 1.0).abs().total_cmp(&(b.width_ratio - 1.0).abs()))
    })
}

/// The tags of a family. Weight, width, contrast and x-height are those of its [`representative`]
/// face, so a family with a Light style is not a light family; the other tags are those of any of
/// its faces, so one italic face makes the family italic.
pub fn family_tags(faces: &[Traits]) -> u32 {
    let any = faces.iter().fold(0, |tags, t| tags | t.auto_tags) & !LOOK_TAGS;
    any | representative(faces).map_or(0, |t| t.auto_tags & LOOK_TAGS)
}

#[cfg(test)]
mod tests {
    use epaint_default_fonts::{HACK_REGULAR, NOTO_EMOJI_REGULAR, UBUNTU_LIGHT};

    use super::*;
    use crate::id::FaceId;

    fn analyzed(data: &[u8], family: &str) -> Traits {
        let face = ScannedFace {
            id: FaceId(0),
            index: 0,
            family: family.to_owned(),
            localized_families: Vec::new(),
            style: String::new(),
            postscript_name: None,
            weight: 400.0,
            width: 100.0,
            variations: Vec::new(),
            flags: FaceFlags::default(),
            version: None,
            designer: None,
            manufacturer: None,
            traits: None,
        };
        analyze(data, 0, &face).expect("fixture parses")
    }

    #[test]
    fn colour_tag_follows_the_drawn_colour_tables() {
        use crate::facts::tests::{u16s, with_tables};
        // An empty COLR v0 table: version, no base glyph records, no layers.
        let colr = u16s(&[0, 0, 0, 0, 0, 0, 0]);
        let svg = u16s(&[0, 0, 0, 0, 0]);
        let coloured = with_tables(HACK_REGULAR, &[(b"COLR", colr)]);
        let svg_only = with_tables(HACK_REGULAR, &[(b"SVG ", svg)]);
        assert!(analyzed(&coloured, "Hack").auto_tags & TAG_COLOUR != 0);
        assert_eq!(analyzed(HACK_REGULAR, "Hack").auto_tags & TAG_COLOUR, 0);
        // SVG glyphs are not drawn, so they do not make a colour font.
        assert_eq!(analyzed(&svg_only, "Hack").auto_tags & TAG_COLOUR, 0);
    }

    #[test]
    fn hack_is_mono_and_ubuntu_is_sans() {
        let hack = analyzed(HACK_REGULAR, "Hack");
        assert_eq!(hack.class, Some(Class::Mono));
        assert!(hack.auto_tags & TAG_MONO != 0);
        let ubuntu = analyzed(UBUNTU_LIGHT, "Ubuntu");
        assert_eq!(ubuntu.class, Some(Class::Sans));
        assert!(ubuntu.auto_tags & TAG_SANS != 0);
        for t in [&hack, &ubuntu] {
            assert!(t.scripts & SCRIPT_LATIN != 0 && t.scripts & SCRIPT_CYRILLIC != 0);
        }

        // An emoji face has no letters to be monospaced, monoline or tall in.
        let emoji = analyzed(NOTO_EMOJI_REGULAR, "Noto Emoji");
        assert!(emoji.scripts & SCRIPT_EMOJI != 0 && emoji.scripts & SCRIPT_LATIN == 0);
        // A face without Latin gets a sample of characters it maps; one with Latin gets none.
        assert!(ubuntu.own_sample.is_empty());
        let map = FontRef::from_index(NOTO_EMOJI_REGULAR, 0).expect("fixture parses").charmap();
        let chars: Vec<char> = emoji.own_sample.split(' ').flat_map(str::chars).collect();
        assert!(!chars.is_empty() && chars.len() <= OWN_SAMPLE_LEN, "sample: {:?}", emoji.own_sample);
        assert!(chars.iter().all(|c| is_visible(*c) && map.map(*c).is_some()));
        let letter_tags = TAG_MONO | TAG_HIGH_CONTRAST | TAG_MONOLINE | TAG_BIG_X_HEIGHT | TAG_SMALL_X_HEIGHT;
        assert_eq!(emoji.auto_tags & letter_tags, 0, "emoji tags: {:#x}", emoji.auto_tags);

        // A family's weight and width are its regular face's; italic is any face's.
        let face = |weight: u16, width_ratio: f32, italic: bool| {
            let mut t = Traits { weight, width_ratio, italic, ..ubuntu.clone() };
            t.auto_tags = tags_of(&t);
            t
        };
        let family = [face(300, 1.0, false), face(900, 1.0, false), face(400, 0.75, false), face(400, 1.0, true), face(400, 1.0, false)];
        let tags = family_tags(&family);
        assert_eq!(tags & (TAG_LIGHT | TAG_HEAVY | TAG_CONDENSED), 0, "family tags: {tags:#x}");
        assert!(tags & TAG_ITALIC != 0 && tags & TAG_SANS != 0);
        // A family of only light faces is light.
        assert!(family_tags(&[face(300, 1.0, false), face(300, 1.0, true)]) & TAG_LIGHT != 0);
    }
}
