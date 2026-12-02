//! Previews in right-to-left and other complex scripts: drawn by `shape.rs` (joined letters,
//! right-to-left order) and kept as pictures, so scrolling stays smooth.

use super::*;
use crate::shape::{self, HAlign};
use egui::{pos2, vec2, Rect};
use std::path::Path;
use std::sync::Arc;

/// A drawn preview: its picture, size in points and where its first baseline is.
struct Drawn {
    tex: egui::TextureHandle,
    size: egui::Vec2,
    baseline: f32,
}

pub struct ShapedText {
    ctx: egui::Context,
    cache: HashMap<u64, Drawn>,
    fonts: HashMap<PathBuf, Arc<Vec<u8>>>,
    /// how much of a text's letters a font file has: (file, index, text) → 0..1
    covered: HashMap<(PathBuf, u32, u64), f32>,
    /// the first glyphs of a font, for fonts that can't show any sample text
    samples: HashMap<(PathBuf, u32), String>,
    /// the sample of the script a font's name says it is made for (None: no such script)
    made_for: HashMap<(PathBuf, u32), Option<String>>,
    /// pictures that may still be drawn in this frame (the rest follow in the next ones)
    budget: usize,
}

/// For right-to-left text "left" means where the line starts: on the right.
pub fn mirror(a: config::TextAlign) -> config::TextAlign {
    use config::TextAlign::*;
    match a {
        Left => Right,
        Right => Left,
        JustifyLeft => JustifyRight,
        JustifyRight => JustifyLeft,
        x => x,
    }
}

/// The right-to-left script a family can be shown in: the one it was detected as made for, else
/// Arabic or Hebrew when it has those letters (`scripts`: its `LANGUAGES` bits).
pub fn rtl_script(rtl: &str, scripts: u32) -> Option<&'static str> {
    if let Some((n, _, _)) = shape::RTL_SCRIPTS.iter().find(|(n, _, _)| *n == rtl) {
        return Some(n);
    }
    ["Arabic", "Hebrew"].into_iter().find(|name| {
        crate::library::LANGUAGES.iter().position(|(l, _)| l == name).map(|k| scripts & (1 << k) != 0).unwrap_or(false)
    })
}

/// Scripts a font's name can say it is made for ("Noto Sans Runic", "… Egyptian Hieroglyphs"), with
/// their characters. Right-to-left scripts aren't here: fonts for them that also have Latin letters
/// show the sample text like other fonts unless the RTL switch is on.
const NAMED_SCRIPTS: &[(&str, &[(u32, u32)])] = &[
    ("Egyptian Hieroglyph", &[(0x13000, 0x1345F)]),
    ("Anatolian Hieroglyph", &[(0x14400, 0x1467F)]),
    ("Cuneiform", &[(0x12000, 0x1254F)]),
    ("Linear A", &[(0x10600, 0x1077F)]),
    ("Linear B", &[(0x10000, 0x100FF)]),
    ("Runic", &[(0x16A0, 0x16FF)]),
    ("Ogham", &[(0x1680, 0x169F)]),
    ("Gothic", &[(0x10330, 0x1034F)]),
    ("Old Italic", &[(0x10300, 0x1032F)]),
    ("Glagolitic", &[(0x2C00, 0x2C5F), (0x1E000, 0x1E02F)]),
    ("Coptic", &[(0x2C80, 0x2CFF)]),
    ("Tifinagh", &[(0x2D30, 0x2D7F)]),
    ("Armenian", &[(0x0530, 0x058F)]),
    ("Georgian", &[(0x10A0, 0x10FF), (0x2D00, 0x2D2F), (0x1C90, 0x1CBF)]),
    ("Greek", &[(0x0370, 0x03FF), (0x1F00, 0x1FFF)]),
    ("Cyrillic", &[(0x0400, 0x04FF)]),
    ("Devanagari", &[(0x0900, 0x097F)]),
    ("Bengali", &[(0x0980, 0x09FF)]),
    ("Gurmukhi", &[(0x0A00, 0x0A7F)]),
    ("Gujarati", &[(0x0A80, 0x0AFF)]),
    ("Oriya", &[(0x0B00, 0x0B7F)]),
    ("Tamil", &[(0x0B80, 0x0BFF)]),
    ("Telugu", &[(0x0C00, 0x0C7F)]),
    ("Kannada", &[(0x0C80, 0x0CFF)]),
    ("Malayalam", &[(0x0D00, 0x0D7F)]),
    ("Sinhala", &[(0x0D80, 0x0DFF)]),
    ("Thai", &[(0x0E00, 0x0E7F)]),
    ("Lao", &[(0x0E80, 0x0EFF)]),
    ("Tibetan", &[(0x0F00, 0x0FFF)]),
    ("Myanmar", &[(0x1000, 0x109F)]),
    ("Khmer", &[(0x1780, 0x17FF)]),
    ("Mongolian", &[(0x1800, 0x18AF)]),
    ("Ethiopic", &[(0x1200, 0x139F)]),
    ("Cherokee", &[(0x13A0, 0x13FF), (0xAB70, 0xABBF)]),
    ("Canadian Aboriginal", &[(0x1400, 0x167F)]),
    ("Javanese", &[(0xA980, 0xA9DF)]),
    ("Balinese", &[(0x1B00, 0x1B7F)]),
    ("Ol Chiki", &[(0x1C50, 0x1C7F)]),
    ("Vai", &[(0xA500, 0xA63F)]),
    ("Bamum", &[(0xA6A0, 0xA6FF)]),
    ("Yi", &[(0xA000, 0xA4CF)]),
    ("Deseret", &[(0x10400, 0x1044F)]),
    ("Shavian", &[(0x10450, 0x1047F)]),
    ("Osage", &[(0x104B0, 0x104FF)]),
    ("Braille", &[(0x2800, 0x28FF)]),
];

/// The script a font is made for, going by its name – when it really has that script's letters:
/// that script's sample sentence, else up to 40 of its letters in that script.
fn made_for_sample(data: &[u8], index: u32, name: &str) -> Option<String> {
    let lower = format!(" {} ", name.to_lowercase());
    let (_, ranges) = NAMED_SCRIPTS.iter().find(|(n, _)| {
        let n = n.to_lowercase();
        lower.contains(&format!(" {n} ")) || lower.contains(&format!(" {n}s ")) || lower.contains(&format!(" {n}-"))
    })?;
    let inside = |c: char| ranges.iter().any(|(a, b)| (*a..=*b).contains(&(c as u32)));
    let face = ttf_parser::Face::parse(data, index).ok()?;
    // a known sample sentence for this script, when the font has all of its letters
    for (_, sample, _) in crate::library::SCRIPT_INFO {
        if let Some(s) = sample {
            if s.chars().find(|c| c.is_alphabetic()).map(inside).unwrap_or(false)
                && s.chars().filter(|c| c.is_alphabetic()).all(|c| face.glyph_index(c).is_some())
            {
                return Some(s.to_string());
            }
        }
    }
    let own: String = glyph_sample_where(&face, 40, &inside);
    (own.chars().count() >= 8).then_some(own)
}

/// Up to `n` characters a font draws: letters first (in code order), then other visible signs.
pub fn glyph_sample_of(data: &[u8], index: u32, n: usize) -> String {
    let Ok(face) = ttf_parser::Face::parse(data, index) else { return String::new() };
    glyph_sample_where(&face, n, &|_| true)
}

/// Like `glyph_sample_of`, only with characters `keep` says yes to.
fn glyph_sample_where(face: &ttf_parser::Face, n: usize, keep: &dyn Fn(char) -> bool) -> String {
    let mut chars = std::collections::BTreeSet::new();
    if let Some(cmap) = face.tables().cmap {
        for st in cmap.subtables {
            if st.is_unicode() {
                st.codepoints(|u| {
                    if let Some(c) = char::from_u32(u).filter(|c| keep(*c)) {
                        chars.insert(c);
                    }
                });
            }
        }
    }
    // something to see: a glyph with an outline and a width (no spaces, controls or bare marks)
    let visible = |c: char| {
        !c.is_control()
            && !c.is_whitespace()
            && face
                .glyph_index(c)
                .map(|g| face.glyph_hor_advance(g).unwrap_or(0) > 0 && face.glyph_bounding_box(g).is_some())
                .unwrap_or(false)
    };
    let mut out: Vec<char> = chars.iter().copied().filter(|c| c.is_alphabetic() && visible(*c)).take(n).collect();
    if out.len() < n {
        out.extend(chars.iter().copied().filter(|c| !c.is_alphabetic() && visible(*c)).take(n - out.len()));
    }
    out.into_iter().collect()
}

/// A font that has at least this share of the text's letters shows the text (the rest just stays
/// missing); below it, a font gets a sample it can really show.
const MOSTLY: f32 = 0.6;

/// Is `text` (partly) written in the same script as `sample`? Compared by Unicode block.
fn same_script(text: &str, sample: &str) -> bool {
    let Some(first) = sample.chars().find(|c| c.is_alphabetic()) else { return false };
    let block = crate::library::unicode_block(first);
    text.chars().any(|c| c.is_alphabetic() && crate::library::unicode_block(c) == block)
}

/// What a font's preview shows and how it is aligned.
///
/// * Text the person typed in a right-to-left script is always shown as typed (from the right).
/// * A script chosen in the script menu (`want`, a place in `LANGUAGES`): every font shows that
///   script's sample, or the typed text when it is in that script already – exactly as it is, with
///   any letters a font lacks left missing (never another sample).
/// * Right-to-left switch on: every font that has a right-to-left script shows it first, from the
///   right; all other text keeps its direction but is aligned to the right.
/// * A font that can't show most of the sample text (no Latin letters: Greek, Cyrillic, CJK, Indic,
///   historic scripts…) shows a sample in a script it has, and if none fits, its own first glyphs –
///   never a line of empty boxes or another font's letters. A few missing letters don't count.
#[allow(clippy::too_many_arguments)]
pub fn preview_text(
    shaped: &mut ShapedText,
    name: &str,
    rtl: &str,
    scripts: u32,
    file: Option<(&Path, u32)>,
    base: &str,
    align: config::TextAlign,
    rtl_mode: bool,
    want: Option<usize>,
) -> (String, config::TextAlign) {
    if base.chars().any(shape::is_rtl_char) {
        return (base.to_string(), align);
    }
    // right-to-left text is placed by the drawing itself; other text moves right in RTL mode
    let fit = |t: &str| if shape::base_rtl(t) || !rtl_mode { align } else { mirror(align) };
    // A script chosen in the script menu: every font shows that script's text exactly as it is – the
    // person's own text when it is written in that script, else the sample sentence. Letters a font
    // lacks (an accented "ί", say) simply stay missing: it never switches to another sample.
    if let Some(k) = want {
        let t = match crate::library::script_sample(k) {
            Some(s) if !same_script(base, s) => s,
            _ => base,
        };
        return (t.to_string(), fit(t));
    }
    let script = rtl_script(rtl, scripts);
    if rtl_mode {
        if let Some(s) = script.and_then(shape::rtl_sample) {
            return (s.to_string(), align);
        }
    }
    if let Some((p, i)) = file {
        // a font made for a script (its name says so, and it has the letters) shows that script,
        // even when it also has Latin letters ("Noto Sans Runic", "… Egyptian Hieroglyphs")
        if let Some(s) = shaped.made_for(p, i, name) {
            return (s.clone(), fit(&s));
        }
        // only a font that can't show most of the text gets another sample – a few missing letters
        // (accents a font doesn't have) are no reason to switch
        if shaped.coverage(p, i, base) < MOSTLY {
            if let Some(s) = script.and_then(shape::rtl_sample) {
                return (s.to_string(), align);
            }
            // a script the font was found to have (online fonts: every script is tried)
            for (k, info) in crate::library::SCRIPT_INFO.iter().enumerate() {
                let Some(s) = info.1 else { continue };
                if (scripts == 0 || scripts & (1 << k) != 0) && shaped.covers(p, i, s) {
                    return (s.to_string(), fit(s));
                }
            }
            let g = shaped.glyph_sample(p, i);
            if !g.is_empty() {
                return (g.clone(), fit(&g));
            }
        }
    }
    (base.to_string(), fit(base))
}

impl ShapedText {
    pub fn new(ctx: egui::Context) -> Self {
        Self { ctx, cache: HashMap::new(), fonts: HashMap::new(), covered: HashMap::new(), samples: HashMap::new(), made_for: HashMap::new(), budget: 0 }
    }

    /// The sample of the script the font's name says it is made for ("Noto Sans Runic"), if it has
    /// that script. Remembered.
    pub fn made_for(&mut self, path: &Path, index: u32, name: &str) -> Option<String> {
        let key = (path.to_path_buf(), index);
        if let Some(v) = self.made_for.get(&key) {
            return v.clone();
        }
        if self.made_for.len() > 4000 {
            self.made_for.clear();
        }
        // only names that mention a script are worth opening the file for
        let lower = name.to_lowercase();
        let v = if NAMED_SCRIPTS.iter().any(|(n, _)| lower.contains(&n.to_lowercase())) {
            self.font(path).and_then(|data| made_for_sample(&data, index, name))
        } else {
            None
        };
        self.made_for.insert(key, v.clone());
        v
    }

    /// About 40 of the font's own characters, for a font that can't show any sample text (historic
    /// scripts, hieroglyphs, constructed scripts, symbols…): letters first, in code order, then other
    /// signs. Spaces, controls and marks without width are left out. Remembered.
    pub fn glyph_sample(&mut self, path: &Path, index: u32) -> String {
        let key = (path.to_path_buf(), index);
        if let Some(s) = self.samples.get(&key) {
            return s.clone();
        }
        if self.samples.len() > 2000 {
            self.samples.clear();
        }
        let sample = self.font(path).map(|data| glyph_sample_of(&data, index, 40)).unwrap_or_default();
        self.samples.insert(key, sample.clone());
        sample
    }

    pub fn begin_frame(&mut self) {
        self.budget = 16;
        if self.cache.len() > 900 {
            self.cache.clear();
        }
        if self.fonts.len() > 48 {
            self.fonts.clear();
        }
    }

    fn font(&mut self, path: &Path) -> Option<Arc<Vec<u8>>> {
        if let Some(d) = self.fonts.get(path) {
            return Some(d.clone());
        }
        let d = Arc::new(crate::library::read_font(path).ok()?);
        self.fonts.insert(path.to_path_buf(), d.clone());
        Some(d)
    }

    /// Does the font file have every letter of the text (spaces and marks aside)? Remembered.
    pub fn covers(&mut self, path: &Path, index: u32, text: &str) -> bool {
        self.coverage(path, index, text) >= 1.0
    }

    /// How much of the text's letters the font has, from 0 (none) to 1 (all; also for text without
    /// letters). Remembered.
    pub fn coverage(&mut self, path: &Path, index: u32, text: &str) -> f32 {
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hs = std::collections::hash_map::DefaultHasher::new();
            text.hash(&mut hs);
            (path.to_path_buf(), index, hs.finish())
        };
        if let Some(v) = self.covered.get(&key) {
            return *v;
        }
        if self.covered.len() > 4000 {
            self.covered.clear();
        }
        let v = self
            .font(path)
            .and_then(|data| {
                ttf_parser::Face::parse(&data, index).ok().map(|face| {
                    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
                    if letters.is_empty() {
                        return 1.0;
                    }
                    letters.iter().filter(|c| face.glyph_index(**c).is_some()).count() as f32 / letters.len() as f32
                })
            })
            .unwrap_or(0.0);
        self.covered.insert(key, v);
        v
    }

    /// Draw `text` (which needs shaping) in the font file `path` into `area`, starting at the same
    /// baseline as the other previews. `wrap`: the width to wrap at (tiles). Returns false while the
    /// picture isn't ready yet (the caller shows a placeholder).
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        painter: &egui::Painter,
        area: Rect,
        path: &Path,
        index: u32,
        text: &str,
        size: f32,
        color: Color32,
        align: config::TextAlign,
        wrap: Option<f32>,
    ) -> bool {
        let align = if shape::base_rtl(text) { mirror(align) } else { align };
        let h = match align.halign() {
            egui::Align::Min => HAlign::Left,
            egui::Align::Center => HAlign::Center,
            egui::Align::Max => HAlign::Right,
        };
        let ppp = self.ctx.pixels_per_point();
        let max_lines = match wrap {
            Some(_) => ((area.height() - size * 0.2) / (size * 1.3)).floor().max(1.0) as usize,
            None => 1,
        };
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hs = std::collections::hash_map::DefaultHasher::new();
            (path, index, text, size.to_bits(), color, wrap.map(|w| w.to_bits()), h, ppp.to_bits(), max_lines).hash(&mut hs);
            hs.finish()
        };
        if !self.cache.contains_key(&key) {
            if self.budget == 0 {
                self.ctx.request_repaint();
                return false;
            }
            self.budget -= 1;
            let Some(data) = self.font(path) else { return false };
            let Some(pic) = shape::render(&data, index, text, size * ppp, wrap.map(|w| w * ppp), h, max_lines) else { return false };
            let mut rgba = Vec::with_capacity(pic.w * pic.h * 4);
            for a in &pic.alpha {
                let a = ((*a as u32 * color.a() as u32) / 255) as u8;
                rgba.extend_from_slice(&[color.r(), color.g(), color.b(), a]);
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([pic.w, pic.h], &rgba);
            let tex = self.ctx.load_texture(format!("shaped-{key}"), img, egui::TextureOptions::LINEAR);
            self.cache.insert(key, Drawn { tex, size: vec2(pic.w as f32 / ppp, pic.h as f32 / ppp), baseline: pic.baseline / ppp });
        }
        let d = &self.cache[&key];
        let x = match (wrap, h) {
            (Some(_), _) | (None, HAlign::Left) => area.left() - 2.0 / ppp,
            (None, HAlign::Center) => area.center().x - d.size.x / 2.0,
            (None, HAlign::Right) => area.right() - d.size.x + 2.0 / ppp,
        };
        let y = area.top() + size * 0.98 - d.baseline;
        let rect = Rect::from_min_size(pos2(x, y), d.size);
        painter.image(d.tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use config::TextAlign;

    /// A font with Latin and Arabic letters shows the sample text normally; with the switch on it
    /// shows Arabic first. A Latin-only font with the switch on keeps its text, set from the right.
    #[test]
    fn rtl_switch() {
        let win = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let tahoma = win.join("Fonts").join("tahoma.ttf");
        if !tahoma.exists() {
            return;
        }
        let mut sh = ShapedText::new(egui::Context::default());
        let base = "Pack my box with five dozen liquor jugs.";
        let file = Some((tahoma.as_path(), 0));
        // a font made for Arabic that also has Latin letters: normal, from the left
        let (t, a) = preview_text(&mut sh, "", "Arabic", 0, file, base, TextAlign::Left, false, None);
        assert_eq!((t.as_str(), a), (base, TextAlign::Left));
        // switch on: Arabic first (drawn from the right, as right-to-left text)
        let (t, a) = preview_text(&mut sh, "", "Arabic", 0, file, base, TextAlign::Left, true, None);
        assert!(shape::base_rtl(&t));
        assert_eq!(a, TextAlign::Left);
        // a font without a right-to-left script, switch on: same text, aligned right
        let (t, a) = preview_text(&mut sh, "", "", 0, file, base, TextAlign::Left, true, None);
        assert_eq!((t.as_str(), a), (base, TextAlign::Right));
        // a font that can't show the sample text shows its own script, also with the switch off
        let (t, _) = preview_text(&mut sh, "", "Arabic", 0, Some((tahoma.as_path(), 0)), "日本語", TextAlign::Left, false, None);
        assert!(shape::base_rtl(&t));
        // text typed in Arabic stays as typed
        let (t, _) = preview_text(&mut sh, "", "", 0, file, "مرحبا", TextAlign::Left, false, None);
        assert_eq!(t, "مرحبا");
    }

    /// What a font file's preview would show (FONTCRAFT_FONT = the file): `cargo test what_shows -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn what_shows() {
        let Some(p) = std::env::var_os("FONTCRAFT_FONT").map(PathBuf::from) else { return };
        let mut sh = ShapedText::new(egui::Context::default());
        let base = "The quick brown fox jumps over the lazy dog.";
        println!("covers the sample: {}", sh.covers(&p, 0, base));
        let (t, _) = preview_text(&mut sh, "", "", 0, Some((p.as_path(), 0)), base, TextAlign::Left, false, None);
        println!("shows: {t}");
        println!("own glyphs: {}", sh.glyph_sample(&p, 0));
    }

    /// A font without Latin letters shows a sample in a script it has, or its own glyphs; the script
    /// menu switches every font that has the script to that script's sample.
    #[test]
    fn fonts_without_latin() {
        let win = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let tahoma = win.join("Fonts").join("tahoma.ttf");
        let icons = win.join("Fonts").join("segmdl2.ttf");
        if !tahoma.exists() || !icons.exists() {
            return;
        }
        let mut sh = ShapedText::new(egui::Context::default());
        let base = "The quick brown fox jumps over the lazy dog.";
        let greek = crate::library::language_index("Greek").unwrap();
        let cyrillic = crate::library::language_index("Cyrillic").unwrap();
        // an icon font: no Latin, no known script – its own glyphs
        let (t, _) = preview_text(&mut sh, "", "", 0, Some((icons.as_path(), 0)), base, TextAlign::Left, false, None);
        assert!(!t.is_empty() && t != base, "{t}");
        assert!(t.chars().count() <= 40);
        assert!(sh.covers(&icons, 0, &t) || !t.chars().any(|c| c.is_alphabetic()));
        // the script menu: Tahoma has Greek and Cyrillic
        let (t, _) = preview_text(&mut sh, "", "", 0, Some((tahoma.as_path(), 0)), base, TextAlign::Left, false, Some(greek));
        assert_eq!(Some(t.as_str()), crate::library::script_sample(greek));
        let (t, _) = preview_text(&mut sh, "", "", 0, Some((tahoma.as_path(), 0)), base, TextAlign::Left, false, Some(cyrillic));
        assert_eq!(Some(t.as_str()), crate::library::script_sample(cyrillic));
        // typed in Greek already: kept as typed
        let (t, _) = preview_text(&mut sh, "", "", 0, Some((tahoma.as_path(), 0)), "Καλημέρα", TextAlign::Left, false, Some(greek));
        assert_eq!(t, "Καλημέρα");
        // with a script chosen, a font missing letters still shows that text – it never switches
        let (t, _) = preview_text(&mut sh, "", "", 0, Some((icons.as_path(), 0)), "Δημοκρατία", TextAlign::Left, false, Some(greek));
        assert_eq!(t, "Δημοκρατία");
        let (t, _) = preview_text(&mut sh, "", "", 0, Some((icons.as_path(), 0)), base, TextAlign::Left, false, Some(greek));
        assert_eq!(Some(t.as_str()), crate::library::script_sample(greek));
        // a few missing letters (here 2 of 7) are no reason to show another sample
        let mixed = "abcde日本";
        assert!(sh.coverage(&tahoma, 0, mixed) > 0.6 && !sh.covers(&tahoma, 0, mixed));
        let (t, _) = preview_text(&mut sh, "", "", 0, Some((tahoma.as_path(), 0)), mixed, TextAlign::Left, false, None);
        assert_eq!(t, mixed);
        // a font that has a Latin sample stays on it without the menu
        let (t, _) = preview_text(&mut sh, "", "", 0, Some((tahoma.as_path(), 0)), base, TextAlign::Left, false, None);
        assert_eq!(t, base);
        // every sample text is in the script it is listed for (the font check uses it)
        for (k, info) in crate::library::SCRIPT_INFO.iter().enumerate() {
            assert_eq!(info.0, crate::library::LANGUAGES[k].0);
        }
    }
}