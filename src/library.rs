//! Reading font files: names, styles, metadata, glyphs. Folder scanning with a cache.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use ttf_parser::{name_id, Face, Language};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Axis {
    pub tag: String,
    pub name: String,
    pub min: f32,
    pub def: f32,
    pub max: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FaceMeta {
    pub path: PathBuf,
    pub index: u32,
    pub family: String,
    pub style: String,
    pub full_name: String,
    pub postscript: String,
    pub version: String,
    pub designer: String,
    pub manufacturer: String,
    pub description: String,
    pub license: String,
    pub copyright: String,
    pub url: String,
    pub weight: u16,
    pub width: u16,
    pub italic: bool,
    pub monospace: bool,
    pub glyph_count: u16,
    pub axes: Vec<Axis>,
    pub features: Vec<String>,
    pub format: String,
    pub file_size: u64,
    /// Measured shape, for Super search (None for symbol fonts without an "o").
    #[serde(default)]
    pub shape: Option<Shape>,
    /// serif / sans / script / display / symbol (from the font's PANOSE class), or empty.
    #[serde(default)]
    pub class: String,
    /// The languages / writing systems it has letters for: one bit per entry of `LANGUAGES`.
    #[serde(default)]
    pub scripts: u32,
    /// The right-to-left script the font is made for ("Arabic", "Hebrew"…), or empty.
    #[serde(default)]
    pub rtl: String,
}

/// Languages and writing systems, each with letters a font needs to have for it.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("Latin (Western Europe)", "aeéèüöñçßAÉ"),
    ("Central European", "ąčęłőřšžĄŁ"),
    ("Vietnamese", "ơưạảấầẩẫậắđ"),
    ("Turkish", "ğışĞİŞ"),
    ("Greek", "αβγδΩΣ"),
    ("Cyrillic", "абвгджЖЯ"),
    ("Arabic", "ابتثجح"),
    ("Hebrew", "אבגדה"),
    ("Devanagari (Hindi)", "कखगघ"),
    ("Bengali", "কখগঘ"),
    ("Tamil", "கஙசஞ"),
    ("Thai", "กขฃค"),
    ("Armenian", "ԱԲԳաբգ"),
    ("Georgian", "აბგდ"),
    ("Chinese", "中文字国"),
    ("Japanese", "あいうアイウ"),
    ("Korean", "한글가나"),
];

/// For each entry of `LANGUAGES` (same order): a sample sentence when it isn't written in Latin
/// letters (Latin ones use the person's own sample text), and Google Fonts' names for the script.
pub const SCRIPT_INFO: &[(&str, Option<&str>, &[&str])] = &[
    ("Latin (Western Europe)", None, &["latin"]),
    ("Central European", None, &["latin-ext"]),
    ("Vietnamese", None, &["vietnamese"]),
    ("Turkish", None, &["latin-ext"]),
    ("Greek", Some("Ξεσκεπάζω την ψυχοφθόρα βδελυγμία."), &["greek", "greek-ext"]),
    ("Cyrillic", Some("Съешь же ещё этих мягких французских булок, да выпей чаю."), &["cyrillic", "cyrillic-ext"]),
    ("Arabic", Some("نص حكيم له سر قاطع وذو شأن عظيم مكتوب على ثوب أخضر ومغلف بجلد أزرق"), &["arabic"]),
    ("Hebrew", Some("דג סקרן שט בים מאוכזב ולפתע מצא לו חברה"), &["hebrew"]),
    ("Devanagari (Hindi)", Some("नमस्ते दुनिया, यह एक नमूना पाठ है।"), &["devanagari"]),
    ("Bengali", Some("আমার সোনার বাংলা, আমি তোমায় ভালোবাসি।"), &["bengali"]),
    ("Tamil", Some("யாமறிந்த மொழிகளிலே தமிழ்மொழி போல் இனிதாவது எங்கும் காணோம்"), &["tamil"]),
    ("Thai", Some("เป็นมนุษย์สุดประเสริฐเลิศคุณค่า กว่าบรรดาฝูงสัตว์เดรัจฉาน"), &["thai"]),
    ("Armenian", Some("Բարև աշխարհ · Աա Բբ Գգ Դդ Եե Զզ Էէ Ըը Թթ Ժժ"), &["armenian"]),
    ("Georgian", Some("გამარჯობა მსოფლიო · ა ბ გ დ ე ვ ზ თ ი კ ლ მ ნ ო"), &["georgian"]),
    ("Chinese", Some("我能吞下玻璃而不伤身体。永和九年，岁在癸丑。"), &["chinese-simplified", "chinese-traditional", "chinese-hongkong"]),
    ("Japanese", Some("いろはにほへと ちりぬるを わかよたれそ つねならむ"), &["japanese"]),
    ("Korean", Some("키스의 고유조건은 입술끼리 만나야 하고 특별한 기술은 필요치 않다."), &["korean"]),
];

/// The place of a language in `LANGUAGES` (and `SCRIPT_INFO`), by its name.
pub fn language_index(name: &str) -> Option<usize> {
    LANGUAGES.iter().position(|(n, _)| *n == name)
}

/// The sample sentence of a non-Latin script of `LANGUAGES` (None for the Latin ones).
pub fn script_sample(k: usize) -> Option<&'static str> {
    SCRIPT_INFO.get(k).and_then(|s| s.1)
}

/// Which of `LANGUAGES` the face has all letters for.
fn scripts_of(face: &Face) -> u32 {
    let mut bits = 0;
    for (k, (_, chars)) in LANGUAGES.iter().enumerate() {
        if chars.chars().all(|c| face.glyph_index(c).is_some()) {
            bits |= 1 << k;
        }
    }
    bits
}

/// Only the languages and writing direction of the faces in a file (for fonts read by an older FontCraft).
fn add_scripts(path: &Path, faces: &mut [FaceMeta]) {
    let Ok(data) = read_font(path) else { return };
    for f in faces {
        if let Ok(face) = Face::parse(&data, f.index) {
            f.scripts = scripts_of(&face);
            f.rtl = crate::shape::rtl_script_of(&face, &f.family);
        }
    }
}

/// Shape measurements, each 0..1.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Shape {
    /// 0 = even strokes everywhere, 1 = very thin hairlines next to thick stems
    pub contrast: f32,
    /// 0 = very narrow letters, 1 = very wide
    pub proportion: f32,
    /// 0 = tiny lowercase, 1 = lowercase almost as tall as capitals
    pub xheight: f32,
    /// 0 = hairline, 1 = black
    pub weight: f32,
}

impl Shape {
    pub fn get(&self, k: usize) -> f32 {
        [self.contrast, self.proportion, self.xheight, self.weight][k]
    }
}

pub const SHAPE_NAMES: [&str; 4] = ["Contrast", "Proportion", "x-height", "Weight"];

/// Rasterise "o" and measure its strokes; read x-height and letter widths.
fn measure_shape(data: &[u8], index: u32, face: &Face) -> Option<Shape> {
    use ab_glyph::{Font, FontRef, PxScale};
    let font = FontRef::try_from_slice_and_index(data, index).ok()?;
    let gid = font.glyph_id('o');
    if gid.0 == 0 {
        return None;
    }
    let scale = PxScale::from(600.0);
    let glyph = gid.with_scale_and_position(scale, ab_glyph::point(0.0, 0.0));
    let og = font.outline_glyph(glyph)?;
    let b = og.px_bounds();
    let (w, h) = (b.width().ceil() as usize + 1, b.height().ceil() as usize + 1);
    if w < 8 || h < 8 || w > 2000 || h > 2000 {
        return None;
    }
    let mut ink = vec![false; w * h];
    og.draw(|x, y, c| {
        if c > 0.5 && (x as usize) < w && (y as usize) < h {
            ink[y as usize * w + x as usize] = true;
        }
    });
    let run = |cells: &mut dyn Iterator<Item = bool>| -> usize {
        let mut started = false;
        let mut n = 0;
        for c in cells {
            if c {
                started = true;
                n += 1;
            } else if started {
                break;
            }
        }
        n
    };
    let cy = h / 2;
    let cx = w / 2;
    let thick = run(&mut (0..w).map(|x| ink[cy * w + x])).max(run(&mut (0..w).rev().map(|x| ink[cy * w + x]))) as f32;
    let thin = run(&mut (0..h).map(|y| ink[y * w + cx])).min(run(&mut (0..h).rev().map(|y| ink[y * w + cx]))) as f32;
    if thick < 1.0 {
        return None;
    }
    let contrast = (1.0 - thin / thick).clamp(0.0, 1.0);
    let weight = ((thick / h as f32 - 0.04) / 0.32).clamp(0.0, 1.0);
    let upem = face.units_per_em() as f32;
    let xh = face
        .x_height()
        .filter(|v| *v > 0)
        .map(|v| v as f32)
        .or_else(|| face.glyph_index('x').and_then(|g| face.glyph_bounding_box(g)).map(|r| r.y_max as f32))?;
    let xheight = ((xh / upem - 0.3) / 0.35).clamp(0.0, 1.0);
    // letter widths in font units (same units as the x-height)
    let mut adv = 0.0;
    let mut n = 0.0;
    for c in "abcdefghijklmnopqrstuvwxyz".chars() {
        if let Some(a) = face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)) {
            adv += a as f32;
            n += 1.0;
        }
    }
    let ratio = if n > 0.0 && xh > 0.0 { adv / n / xh } else { 1.0 };
    let proportion = ((ratio - 0.6) / 1.0).clamp(0.0, 1.0);
    Some(Shape { contrast, proportion, xheight, weight })
}

/// PANOSE classification from the OS/2 table.
fn panose_class(face: &Face) -> String {
    let Some(os2) = face.raw_face().table(ttf_parser::Tag::from_bytes(b"OS/2")) else { return String::new() };
    if os2.len() < 42 {
        return String::new();
    }
    let (family, serif) = (os2[32], os2[33]);
    match family {
        2 => match serif {
            2..=10 => "serif",
            11..=15 => "sans",
            _ => "",
        },
        3 => "script",
        4 => "display",
        5 => "symbol",
        _ => "",
    }
    .to_string()
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    System,
    Folder(PathBuf),
}

pub const FONT_EXTS: &[&str] = &["ttf", "otf", "ttc", "otc", "woff2", "woff"];

/// Is this file a web font (WOFF or WOFF2)? Told by its first bytes, not by its name.
pub fn is_web_font(p: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 4];
    std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut head)).map(|_| &head == b"wOF2" || &head == b"wOFF").unwrap_or(false)
}

/// A web font (WOFF / WOFF2) unpacked to the plain font it contains; any other data as it is.
pub fn unpack_font(data: Vec<u8>) -> Result<Vec<u8>, String> {
    match data.get(..4) {
        Some(b"wOF2") => wuff::decompress_woff2(&data).map_err(|e| format!("this WOFF2 file could not be unpacked ({e:?})")),
        Some(b"wOFF") => wuff::decompress_woff1(&data).map_err(|e| format!("this WOFF file could not be unpacked ({e:?})")),
        _ => Ok(data),
    }
}

/// The bytes of a font file, ready to read: WOFF and WOFF2 files are unpacked on the way, so
/// everything else in FontCraft (previews, glyphs, printing, the Font finder…) sees a plain font.
pub fn read_font(p: &Path) -> std::io::Result<Vec<u8>> {
    let data = std::fs::read(p)?;
    unpack_font(data).map_err(std::io::Error::other)
}

/// The file extension that fits plain font data: "otf" (CFF outlines), "ttc" (a collection) or "ttf".
pub fn plain_ext(data: &[u8]) -> &'static str {
    match data.get(..4) {
        Some(b"OTTO") => "otf",
        Some(b"ttcf") => "ttc",
        _ => "ttf",
    }
}

/// Folders that aren't shown: hidden ones (".git", ".Trash") and the Mac's leftovers in zip files.
fn is_hidden_dir(e: &walkdir::DirEntry) -> bool {
    let n = e.file_name().to_string_lossy();
    e.file_type().is_dir() && (n.starts_with('.') || n == "__MACOSX")
}

pub fn is_font_file(p: &Path) -> bool {
    p.extension()
        .map(|e| FONT_EXTS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn name_of(face: &Face, id: u16) -> Option<String> {
    let mut best: Option<String> = None;
    for n in face.names() {
        if n.name_id != id {
            continue;
        }
        if let Some(s) = n.to_string() {
            let s = s.trim().to_string();
            if s.is_empty() {
                continue;
            }
            if n.language() == Language::English_UnitedStates {
                return Some(s);
            }
            if best.is_none() {
                best = Some(s);
            }
        }
    }
    best
}

fn tag_str(t: ttf_parser::Tag) -> String {
    String::from_utf8_lossy(&t.to_bytes()).trim().to_string()
}

pub fn parse_file(path: &Path) -> Vec<FaceMeta> {
    let data = match read_font(path) {
        Ok(d) => d,
        Err(_) => return vec![],
    };
    let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
    let is_collection = ttf_parser::fonts_in_collection(&data).is_some();
    let mut out = Vec::new();
    for index in 0..count.min(64) {
        let Ok(face) = Face::parse(&data, index) else { continue };
        // Make sure the renderer can read it too.
        if ab_glyph::FontRef::try_from_slice_and_index(&data, index).is_err() {
            continue;
        }
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let family = name_of(&face, name_id::TYPOGRAPHIC_FAMILY)
            .or_else(|| name_of(&face, name_id::FAMILY))
            .unwrap_or_else(|| stem.clone());
        let style = name_of(&face, name_id::TYPOGRAPHIC_SUBFAMILY)
            .or_else(|| name_of(&face, name_id::SUBFAMILY))
            .unwrap_or_else(|| "Regular".into());
        let mut features = BTreeSet::new();
        if let Some(t) = face.tables().gsub {
            for f in t.features {
                features.insert(tag_str(f.tag));
            }
        }
        if let Some(t) = face.tables().gpos {
            for f in t.features {
                features.insert(tag_str(f.tag));
            }
        }
        let axes = face
            .variation_axes()
            .into_iter()
            .filter(|a| !a.hidden)
            .map(|a| Axis {
                tag: tag_str(a.tag),
                name: name_of(&face, a.name_id).unwrap_or_else(|| tag_str(a.tag)),
                min: a.min_value,
                def: a.def_value,
                max: a.max_value,
            })
            .collect::<Vec<_>>();
        let cff = face.tables().cff.is_some() || face.tables().cff2.is_some();
        let mut format = if cff { "OpenType (PostScript outlines)".to_string() } else { "TrueType".to_string() };
        if is_collection {
            format.push_str(" collection");
        }
        if !axes.is_empty() {
            format.push_str(", variable");
        }
        out.push(FaceMeta {
            path: path.to_path_buf(),
            index,
            full_name: name_of(&face, name_id::FULL_NAME).unwrap_or_else(|| format!("{family} {style}")),
            postscript: name_of(&face, name_id::POST_SCRIPT_NAME).unwrap_or_default(),
            version: name_of(&face, name_id::VERSION).unwrap_or_default(),
            designer: name_of(&face, name_id::DESIGNER).unwrap_or_default(),
            manufacturer: name_of(&face, name_id::MANUFACTURER).unwrap_or_default(),
            description: name_of(&face, name_id::DESCRIPTION).unwrap_or_default(),
            license: name_of(&face, name_id::LICENSE).unwrap_or_default(),
            copyright: name_of(&face, name_id::COPYRIGHT_NOTICE).unwrap_or_default(),
            url: name_of(&face, name_id::DESIGNER_URL)
                .or_else(|| name_of(&face, name_id::VENDOR_URL))
                .unwrap_or_default(),
            weight: face.weight().to_number(),
            width: face.width().to_number(),
            italic: face.is_italic() || face.is_oblique(),
            monospace: face.is_monospaced(),
            glyph_count: face.number_of_glyphs(),
            axes,
            features: features.into_iter().collect(),
            format,
            file_size: data.len() as u64,
            shape: measure_shape(&data, index, &face),
            class: panose_class(&face),
            scripts: scripts_of(&face),
            rtl: crate::shape::rtl_script_of(&face, &family),
            family,
            style,
        });
    }
    out
}

/// What makes two fonts "the same font" when importing: the PostScript name, or (when a font
/// has none) its full name and style.
pub fn font_key(postscript: &str, full_name: &str, style: &str) -> String {
    if postscript.trim().is_empty() {
        format!("{}#{}", full_name.trim().to_lowercase(), style.trim().to_lowercase())
    } else {
        postscript.trim().to_lowercase()
    }
}

/// The keys (see `font_key`) and family names of the faces in a file, read quickly (names only).
/// Empty when the file is no readable font.
pub fn quick_names(path: &Path) -> Vec<(String, String)> {
    let Ok(data) = read_font(path) else { return vec![] };
    let n = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
    let mut out = vec![];
    for i in 0..n.min(64) {
        let Ok(face) = Face::parse(&data, i) else { continue };
        let ps = name_of(&face, name_id::POST_SCRIPT_NAME).unwrap_or_default();
        let family = name_of(&face, name_id::TYPOGRAPHIC_FAMILY).or_else(|| name_of(&face, name_id::FAMILY)).unwrap_or_default();
        let style = name_of(&face, name_id::TYPOGRAPHIC_SUBFAMILY).or_else(|| name_of(&face, name_id::SUBFAMILY)).unwrap_or_default();
        let full = name_of(&face, name_id::FULL_NAME).unwrap_or_else(|| format!("{family} {style}"));
        out.push((font_key(&ps, &full, &style), family));
    }
    out
}

// ---------------------------------------------------------------- scan cache

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct CacheEntry {
    pub mtime: u64,
    pub size: u64,
    pub faces: Vec<FaceMeta>,
    /// Entries from older FontCraft versions lack newer measurements and are read again.
    #[serde(default)]
    pub version: u32,
}

const CACHE_VERSION: u32 = 5;

pub type ScanCache = HashMap<String, CacheEntry>;

fn file_stamp(p: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    let t = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((t, m.len()))
}

pub enum ScanMsg {
    Progress { done: usize, total: usize },
    /// `offline`: library folders that could not be reached (a network share that is away)
    /// `network`: library folders that live on another computer
    /// `dirs`: every folder inside the library folders (also those without fonts)
    Done { faces: Vec<(FaceMeta, Origin)>, cache: ScanCache, offline: Vec<PathBuf>, network: Vec<PathBuf>, dirs: Vec<PathBuf> },
}

pub fn system_font_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(windows)]
    {
        let win = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        v.push(win.join("Fonts"));
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            v.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        v.push(PathBuf::from("/System/Library/Fonts"));
        v.push(PathBuf::from("/Library/Fonts"));
        if let Some(h) = std::env::var_os("HOME") {
            v.push(PathBuf::from(h).join("Library/Fonts"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        v.push(PathBuf::from("/usr/share/fonts"));
        v.push(PathBuf::from("/usr/local/share/fonts"));
        if let Some(h) = std::env::var_os("HOME") {
            v.push(PathBuf::from(&h).join(".local/share/fonts"));
            v.push(PathBuf::from(&h).join(".fonts"));
        }
    }
    v
}

/// Scan system font folders plus the user's library folders in the background.
pub fn spawn_scan(folders: Vec<PathBuf>, cache: ScanCache, ctx: egui::Context) -> Receiver<ScanMsg> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut files: Vec<(PathBuf, Origin)> = Vec::new();
        let mut seen = BTreeSet::new();
        // fonts FontCraft itself put in the system's font folders while they're active
        let placed = crate::activation::placed_files();
        for dir in system_font_dirs() {
            for e in walkdir::WalkDir::new(&dir).follow_links(false).into_iter().filter_map(|e| e.ok()) {
                let p = e.path();
                let name = e.file_name().to_string_lossy();
                if name.starts_with(crate::activation::LINK_PREFIX)
                    || p.components().any(|c| c.as_os_str() == "FontCraft")
                    || placed.contains(&p.to_string_lossy().to_lowercase())
                {
                    continue;
                }
                if e.file_type().is_file() && is_font_file(p) && seen.insert(p.to_path_buf()) {
                    files.push((p.to_path_buf(), Origin::System));
                }
            }
        }
        let mut offline = vec![];
        let mut network = vec![];
        let mut dirs = vec![];
        for dir in &folders {
            let net = crate::netfs::is_network_path(dir);
            if net {
                network.push(dir.clone());
            }
            let ok = if net {
                crate::netfs::reachable(dir, std::time::Duration::from_secs(4))
            } else {
                dir.is_dir()
            };
            if !ok {
                offline.push(dir.clone());
                continue;
            }
            // hidden folders (".git", "__MACOSX"…) are left out
            let walk = walkdir::WalkDir::new(dir).follow_links(true).into_iter().filter_entry(|e| e.depth() == 0 || !is_hidden_dir(e));
            for e in walk.filter_map(|e| e.ok()) {
                let p = e.path();
                // every sub-folder shows in the folder tree, also one without fonts (with 0)
                if e.file_type().is_dir() {
                    dirs.push(p.to_path_buf());
                    continue;
                }
                // only font files count; other files in the folder are ignored
                if e.file_type().is_file() && is_font_file(p) && seen.insert(p.to_path_buf()) {
                    files.push((p.to_path_buf(), Origin::Folder(dir.clone())));
                }
            }
        }
        let total = files.len();
        let mut new_cache = ScanCache::new();
        let mut faces = Vec::new();
        for (i, (p, origin)) in files.into_iter().enumerate() {
            let key = p.to_string_lossy().to_string();
            let stamp = file_stamp(&p).unwrap_or((0, 0));
            let entry = match cache.get(&key) {
                Some(c) if c.mtime == stamp.0 && c.size == stamp.1 && c.version == CACHE_VERSION => c.clone(),
                // read by an older FontCraft: only the languages and the writing direction are new
                Some(c) if c.mtime == stamp.0 && c.size == stamp.1 && (c.version == 3 || c.version == 4) => {
                    let mut c = c.clone();
                    add_scripts(&p, &mut c.faces);
                    c.version = CACHE_VERSION;
                    c
                }
                _ => CacheEntry { mtime: stamp.0, size: stamp.1, faces: parse_file(&p), version: CACHE_VERSION },
            };
            for f in &entry.faces {
                faces.push((f.clone(), origin.clone()));
            }
            new_cache.insert(key, entry);
            if i % 25 == 0 {
                let _ = tx.send(ScanMsg::Progress { done: i, total });
                ctx.request_repaint();
            }
        }
        // keep what is known about files in folders that are away, so they are quick when they're back
        for (k, v) in cache {
            if offline.iter().any(|o| Path::new(&k).starts_with(o)) {
                new_cache.entry(k).or_insert(v);
            }
        }
        let _ = tx.send(ScanMsg::Done { faces, cache: new_cache, offline, network, dirs });
        ctx.request_repaint();
    });
    rx
}

// ---------------------------------------------------------------- glyphs

pub struct GlyphInfo {
    pub ch: char,
    /// the glyph's name inside the font ("ecircumflex", "uni00EA"…), if the font has names
    pub name: Option<String>,
}

/// The character's name in the Unicode standard, written like a sentence:
/// "LATIN SMALL LETTER E WITH CIRCUMFLEX" → "Latin small letter e with circumflex".
/// Abbreviations (CJK, APL…) and codes ("ideograph-4E2D") keep their capitals.
pub fn unicode_name(c: char) -> Option<String> {
    const KEEP: &[&str] = &["CJK", "APL", "IPA", "ASCII", "OCR", "UCAS", "TV", "ATM", "DVD", "SOS", "OK", "UP", "NG", "ID", "VS", "CL"];
    let raw = unicode_names2::name(c)?.to_string();
    // each part of a word on its own: "IDEOGRAPH-4E2D" → "ideograph-4E2D"
    let part = |w: &str| if KEEP.contains(&w) || w.chars().any(|ch| ch.is_ascii_digit()) { w.to_string() } else { w.to_lowercase() };
    let words: Vec<String> = raw.split(' ').map(|w| w.split('-').map(part).collect::<Vec<_>>().join("-")).collect();
    let mut s = words.join(" ");
    // a capital at the start, unless it starts with an abbreviation or a code
    if let Some(first) = s.chars().next().filter(|f| f.is_lowercase()) {
        s = first.to_uppercase().collect::<String>() + &s[first.len_utf8()..];
    }
    Some(s)
}

pub fn glyph_list(path: &Path, index: u32) -> Vec<GlyphInfo> {
    let Ok(data) = read_font(path) else { return vec![] };
    let Ok(face) = Face::parse(&data, index) else { return vec![] };
    let mut set = BTreeSet::new();
    if let Some(cmap) = face.tables().cmap {
        for st in cmap.subtables {
            if st.is_unicode() {
                st.codepoints(|cp| {
                    set.insert(cp);
                });
            }
        }
        if set.is_empty() {
            for st in cmap.subtables {
                st.codepoints(|cp| {
                    set.insert(cp);
                });
            }
        }
    }
    set.into_iter()
        .filter_map(char::from_u32)
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .map(|ch| GlyphInfo {
            ch,
            name: face.glyph_index(ch).and_then(|g| face.glyph_name(g)).map(|s| s.to_string()),
        })
        .collect()
}

// ---------------------------------------------------------------- variable-font rendering

/// Render one line of text with chosen variable axis values into an image.
pub fn render_line(
    path: &Path,
    index: u32,
    text: &str,
    px: f32,
    variations: &[(String, f32)],
    color: egui::Color32,
) -> Option<egui::ColorImage> {
    use ab_glyph::{point, Font, FontVec, PxScale, ScaleFont, VariableFont};
    let data = read_font(path).ok()?;
    let mut font = FontVec::try_from_vec_and_index(data, index).ok()?;
    for (tag, v) in variations {
        let b = tag.as_bytes();
        if b.len() == 4 {
            font.set_variation(&[b[0], b[1], b[2], b[3]], *v);
        }
    }
    let scale = PxScale::from(px);
    let sf = font.as_scaled(scale);
    let ascent = sf.ascent();
    let height = (sf.ascent() - sf.descent()).ceil().max(1.0);
    let mut x = 2.0f32;
    let mut glyphs = Vec::new();
    let mut prev = None;
    for c in text.chars() {
        let id = sf.glyph_id(c);
        if let Some(p) = prev {
            x += sf.kern(p, id);
        }
        glyphs.push(id.with_scale_and_position(scale, point(x, ascent)));
        x += sf.h_advance(id);
        prev = Some(id);
    }
    let w = (x.ceil() as usize + 4).clamp(1, 4000);
    let h = (height as usize + 4).clamp(1, 1000);
    let mut img = egui::ColorImage::new([w, h], egui::Color32::TRANSPARENT);
    for g in glyphs {
        if let Some(og) = font.outline_glyph(g) {
            let b = og.px_bounds();
            og.draw(|gx, gy, cov| {
                let px_ = b.min.x as i32 + gx as i32;
                let py_ = b.min.y as i32 + gy as i32;
                if px_ >= 0 && py_ >= 0 && (px_ as usize) < w && (py_ as usize) < h {
                    let a = (cov.clamp(0.0, 1.0) * 255.0) as u8;
                    let i = py_ as usize * w + px_ as usize;
                    let old = img.pixels[i].a();
                    let a = a.max(old);
                    img.pixels[i] = egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a);
                }
            });
        }
    }
    Some(img)
}

/// Friendly names for common OpenType feature tags.
pub fn feature_name(tag: &str) -> &'static str {
    match tag {
        "aalt" => "Access All Alternates",
        "c2sc" => "Small Capitals From Capitals",
        "calt" => "Contextual Alternates",
        "case" => "Case-Sensitive Forms",
        "ccmp" => "Glyph Composition",
        "cpsp" => "Capital Spacing",
        "cv01" | "cv02" | "cv03" | "cv04" | "cv05" | "cv06" | "cv07" | "cv08" | "cv09" => "Character Variant",
        "dlig" => "Discretionary Ligatures",
        "dnom" => "Denominators",
        "frac" => "Fractions",
        "hist" => "Historical Forms",
        "kern" => "Kerning",
        "liga" => "Standard Ligatures",
        "lnum" => "Lining Figures",
        "locl" => "Localized Forms",
        "mark" => "Mark Positioning",
        "mkmk" => "Mark to Mark Positioning",
        "numr" => "Numerators",
        "onum" => "Oldstyle Figures",
        "ordn" => "Ordinals",
        "pnum" => "Proportional Figures",
        "salt" => "Stylistic Alternates",
        "sinf" => "Scientific Inferiors",
        "smcp" => "Small Capitals",
        "subs" => "Subscript",
        "sups" => "Superscript",
        "swsh" => "Swash",
        "titl" => "Titling",
        "tnum" => "Tabular Figures",
        "zero" => "Slashed Zero",
        t if t.starts_with("ss") => "Stylistic Set",
        _ => "",
    }
}

// ---------------------------------------------------------------- Unicode blocks

const BLOCKS: &[(u32, u32, &str)] = &[
    (0x0000, 0x007F, "Basic Latin"),
    (0x0080, 0x00FF, "Latin-1 Supplement"),
    (0x0100, 0x017F, "Latin Extended-A"),
    (0x0180, 0x024F, "Latin Extended-B"),
    (0x0250, 0x02AF, "IPA Extensions"),
    (0x02B0, 0x02FF, "Spacing Modifier Letters"),
    (0x0300, 0x036F, "Combining Diacritical Marks"),
    (0x0370, 0x03FF, "Greek and Coptic"),
    (0x0400, 0x04FF, "Cyrillic"),
    (0x0500, 0x052F, "Cyrillic Supplement"),
    (0x0530, 0x058F, "Armenian"),
    (0x0590, 0x05FF, "Hebrew"),
    (0x0600, 0x06FF, "Arabic"),
    (0x0700, 0x074F, "Syriac"),
    (0x0750, 0x077F, "Arabic Supplement"),
    (0x0780, 0x07BF, "Thaana"),
    (0x07C0, 0x07FF, "NKo"),
    (0x0800, 0x08FF, "Samaritan, Mandaic and Arabic Extended"),
    (0x0900, 0x097F, "Devanagari"),
    (0x0980, 0x09FF, "Bengali"),
    (0x0A00, 0x0A7F, "Gurmukhi"),
    (0x0A80, 0x0AFF, "Gujarati"),
    (0x0B00, 0x0B7F, "Oriya"),
    (0x0B80, 0x0BFF, "Tamil"),
    (0x0C00, 0x0C7F, "Telugu"),
    (0x0C80, 0x0CFF, "Kannada"),
    (0x0D00, 0x0D7F, "Malayalam"),
    (0x0D80, 0x0DFF, "Sinhala"),
    (0x0E00, 0x0E7F, "Thai"),
    (0x0E80, 0x0EFF, "Lao"),
    (0x0F00, 0x0FFF, "Tibetan"),
    (0x1000, 0x109F, "Myanmar"),
    (0x10A0, 0x10FF, "Georgian"),
    (0x1100, 0x11FF, "Hangul Jamo"),
    (0x1200, 0x139F, "Ethiopic"),
    (0x13A0, 0x13FF, "Cherokee"),
    (0x1400, 0x167F, "Unified Canadian Aboriginal Syllabics"),
    (0x1680, 0x16FF, "Ogham and Runic"),
    (0x1700, 0x17FF, "Philippine scripts and Khmer"),
    (0x1800, 0x18AF, "Mongolian"),
    (0x1AB0, 0x1AFF, "Combining Diacritical Marks Extended"),
    (0x1B00, 0x1BFF, "Balinese, Sundanese and Batak"),
    (0x1C80, 0x1CFF, "Cyrillic Extended-C and Vedic"),
    (0x1D00, 0x1DBF, "Phonetic Extensions"),
    (0x1DC0, 0x1DFF, "Combining Diacritical Marks Supplement"),
    (0x1E00, 0x1EFF, "Latin Extended Additional"),
    (0x1F00, 0x1FFF, "Greek Extended"),
    (0x2000, 0x206F, "General Punctuation"),
    (0x2070, 0x209F, "Superscripts and Subscripts"),
    (0x20A0, 0x20CF, "Currency Symbols"),
    (0x20D0, 0x20FF, "Combining Marks for Symbols"),
    (0x2100, 0x214F, "Letterlike Symbols"),
    (0x2150, 0x218F, "Number Forms"),
    (0x2190, 0x21FF, "Arrows"),
    (0x2200, 0x22FF, "Mathematical Operators"),
    (0x2300, 0x23FF, "Miscellaneous Technical"),
    (0x2400, 0x245F, "Control Pictures and OCR"),
    (0x2460, 0x24FF, "Enclosed Alphanumerics"),
    (0x2500, 0x257F, "Box Drawing"),
    (0x2580, 0x259F, "Block Elements"),
    (0x25A0, 0x25FF, "Geometric Shapes"),
    (0x2600, 0x26FF, "Miscellaneous Symbols"),
    (0x2700, 0x27BF, "Dingbats"),
    (0x27C0, 0x27FF, "Mathematical Symbols and Arrows"),
    (0x2800, 0x28FF, "Braille Patterns"),
    (0x2900, 0x2BFF, "Arrows and Symbols"),
    (0x2C00, 0x2C7F, "Glagolitic and Latin Extended-C"),
    (0x2C80, 0x2CFF, "Coptic"),
    (0x2D00, 0x2DFF, "Georgian Supplement, Tifinagh and Ethiopic Extended"),
    (0x2E00, 0x2E7F, "Supplemental Punctuation"),
    (0x2E80, 0x2FFF, "CJK Radicals"),
    (0x3000, 0x303F, "CJK Symbols and Punctuation"),
    (0x3040, 0x309F, "Hiragana"),
    (0x30A0, 0x30FF, "Katakana"),
    (0x3100, 0x31FF, "Bopomofo and Kana Extensions"),
    (0x3200, 0x33FF, "Enclosed CJK Letters and Compatibility"),
    (0x3400, 0x4DBF, "CJK Unified Ideographs Extension A"),
    (0x4DC0, 0x4DFF, "Yijing Hexagram Symbols"),
    (0x4E00, 0x9FFF, "CJK Unified Ideographs"),
    (0xA000, 0xA4CF, "Yi"),
    (0xA4D0, 0xA63F, "Lisu and Vai"),
    (0xA640, 0xA69F, "Cyrillic Extended-B"),
    (0xA700, 0xA71F, "Modifier Tone Letters"),
    (0xA720, 0xA7FF, "Latin Extended-D"),
    (0xA800, 0xAB2F, "Indic and Southeast Asian scripts"),
    (0xAB30, 0xAB6F, "Latin Extended-E"),
    (0xAC00, 0xD7AF, "Hangul Syllables"),
    (0xE000, 0xF8FF, "Private Use Area"),
    (0xF900, 0xFAFF, "CJK Compatibility Ideographs"),
    (0xFB00, 0xFB4F, "Alphabetic Presentation Forms"),
    (0xFB50, 0xFDFF, "Arabic Presentation Forms-A"),
    (0xFE00, 0xFE0F, "Variation Selectors"),
    (0xFE10, 0xFE6F, "Vertical and Small Form Variants"),
    (0xFE70, 0xFEFF, "Arabic Presentation Forms-B"),
    (0xFF00, 0xFFEF, "Halfwidth and Fullwidth Forms"),
    (0xFFF0, 0xFFFF, "Specials"),
    (0x1D400, 0x1D7FF, "Mathematical Alphanumeric Symbols"),
    (0x1F000, 0x1F0FF, "Game Symbols"),
    (0x1F100, 0x1F2FF, "Enclosed Alphanumeric Supplement"),
    (0x1F300, 0x1F5FF, "Miscellaneous Symbols and Pictographs"),
    (0x1F600, 0x1F64F, "Emoticons"),
    (0x1F650, 0x1F6FF, "Transport and Map Symbols"),
    (0x1F700, 0x1FAFF, "Symbols and Pictographs Extended"),
];

/// The Unicode block a character belongs to.
pub fn unicode_block(c: char) -> &'static str {
    let u = c as u32;
    BLOCKS.iter().find(|(a, b, _)| u >= *a && u <= *b).map(|(_, _, n)| *n).unwrap_or("Other")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unicode names read like a sentence, with their spaces; abbreviations and codes keep capitals.
    #[test]
    fn unicode_names() {
        assert_eq!(unicode_name('ê').as_deref(), Some("Latin small letter e with circumflex"));
        assert_eq!(unicode_name('&').as_deref(), Some("Ampersand"));
        assert_eq!(unicode_name('Ω').as_deref(), Some("Greek capital letter omega"));
        assert_eq!(unicode_name('中').as_deref(), Some("CJK unified ideograph-4E2D"));
        assert_eq!(unicode_name('ж').as_deref(), Some("Cyrillic small letter zhe"));
        assert!(unicode_name('\u{E000}').is_none());
    }

    /// A font folder's sub-folders are all listed, also empty ones; hidden folders are not, and
    /// files that aren't fonts are ignored.
    #[test]
    fn lists_empty_folders_and_ignores_other_files() {
        let d = std::env::temp_dir().join("fontcraft-folders-test");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Empty")).unwrap();
        std::fs::create_dir_all(d.join("With notes").join("Deeper")).unwrap();
        std::fs::create_dir_all(d.join(".hidden")).unwrap();
        std::fs::write(d.join("With notes").join("readme.txt"), b"not a font").unwrap();
        std::fs::write(d.join("With notes").join("picture.png"), b"not a font").unwrap();
        let rx = spawn_scan(vec![d.clone()], crate::config::load_cache(), egui::Context::default());
        let (faces, dirs) = loop {
            match rx.recv().unwrap() {
                ScanMsg::Done { faces, dirs, .. } => break (faces, dirs),
                ScanMsg::Progress { .. } => {}
            }
        };
        assert!(dirs.contains(&d.join("Empty")), "{dirs:?}");
        assert!(dirs.contains(&d.join("With notes").join("Deeper")));
        assert!(!dirs.iter().any(|x| x.ends_with(".hidden")));
        assert!(!faces.iter().any(|(_, o)| matches!(o, Origin::Folder(_))), "no font files in there");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn measures_shapes_of_installed_fonts() {
        let win = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let f = |n: &str| win.join("Fonts").join(n);
        let (Some(reg), Some(bold)) = (parse_file(&f("arial.ttf")).pop(), parse_file(&f("arialbd.ttf")).pop()) else { return };
        let (r, b) = (reg.shape.unwrap(), bold.shape.unwrap());
        assert!(b.weight > r.weight, "bold {b:?} regular {r:?}");
        if let Some(times) = parse_file(&f("times.ttf")).pop() {
            assert!(times.shape.unwrap().contrast > r.contrast, "times {:?} arial {:?}", times.shape, r);
            assert_eq!(times.class, "serif");
        }
        assert_eq!(unicode_block('A'), "Basic Latin");
        assert_eq!(unicode_block('€'), "Currency Symbols");
    }
    /// WOFF2 and WOFF files are read like any font (names, glyphs, the plain font inside) and are
    /// switched on as an unpacked .otf/.ttf copy. Needs the internet (downloads two free web fonts).
    #[test]
    #[ignore]
    fn web_fonts() {
        let dir = std::env::temp_dir().join(format!("fontcraft-woff-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let get = |url: &str, name: &str, agent: &str| -> PathBuf {
            let p = dir.join(name);
            let ok = crate::google::curl().args(["-sSL", "--fail", "--max-time", "60", "-A", agent, "-o"]).arg(&p).arg(url).status().map(|s| s.success()).unwrap_or(false);
            assert!(ok, "download {url}");
            p
        };
        let woff2 = get("https://raw.githubusercontent.com/stipub/stixfonts/v2.13b171/archive/STIXv2.0.2/WOFF2/STIX2Text-Regular.woff2", "STIX2Text-Regular.woff2", "FontCraft");
        // Google hands old browsers WOFF (version 1)
        let css = dir.join("lora.css");
        let ok = crate::google::curl()
            .args(["-sSL", "--fail", "-A", "Mozilla/5.0 (Windows NT 6.1; Trident/7.0; rv:11.0) like Gecko", "-o"])
            .arg(&css)
            .arg("https://fonts.googleapis.com/css?family=Lora")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok);
        let css = std::fs::read_to_string(&css).unwrap();
        let url = css.split("url(").nth(1).and_then(|r| r.split(')').next()).unwrap().to_string();
        assert!(url.ends_with(".woff"), "{url}");
        let woff = get(&url, "Lora-Regular.woff", "FontCraft");
        for (p, fam) in [(&woff2, "STIX Two Text"), (&woff, "Lora")] {
            assert!(is_font_file(p) && is_web_font(p));
            let data = read_font(p).unwrap();
            assert!(ttf_parser::Face::parse(&data, 0).is_ok());
            let faces = parse_file(p);
            assert!(!faces.is_empty(), "{}", p.display());
            assert_eq!(faces[0].family, fam);
            assert!(glyph_list(p, 0).len() > 100);
            println!("{}: {} / {} / {} glyphs / plain {}", p.display(), faces[0].family, faces[0].style, glyph_list(p, 0).len(), plain_ext(&data));
        }
        // switched on: an unpacked copy goes into the user's fonts, and away again when switched off
        for p in [&woff2, &woff] {
            let errs = crate::activation::activate(&[p.clone()]);
            assert!(errs.is_empty(), "{errs:?}");
            let map = crate::activation::placed_files();
            let placed: Vec<&String> = map.iter().filter(|f| f.contains(&p.file_stem().unwrap().to_string_lossy().to_lowercase())).collect();
            assert_eq!(placed.len(), 1, "{map:?}");
            assert!(placed[0].ends_with(".otf") || placed[0].ends_with(".ttf"), "{}", placed[0]);
            let errs = crate::activation::deactivate(&[p.clone()]);
            assert!(errs.is_empty(), "{errs:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
