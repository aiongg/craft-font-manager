//! The OpenType features of a face, grouped, each a checkbox that writes into the preview state's
//! `features`, beside a sample of what the feature changes in the face, drawn without and with it.
//! The Features tab lists them under a live sample of the text with every feature on; compare mode
//! has them in a popover; the details pane's applied line names the ones on ([`on_names`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use craft::behavior::ColumnWidth;
use craft::egui::{Id, Pos2, Rect, Ui};
use craft::ui::buttons::Button;
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{Bind, Gap, PopupKind, Props as _, Scroll, Show as _, ShowContainer as _};
use craft::ui::display::{Picture, PictureSize, Shade, Text};
use craft::ui::fonts::FontRef;
use craft::ui::layout::{GridFit, empty_cell};
use craft::ui::layout_components::{Grid, Row, Stack};
use craft::ui::list::{ThumbAspect, ThumbSize};
use craft::ui::popover::Popover;
use craft::ui::runtime::env::{Env, Label};
use craft::ui::sections::Section;
use craft::ui::style::{DataColor, TypeRole};
use craft_font_library::{FaceFacts, FaceId, FamilyKey, Snapshot};

use super::Library;
use super::faces::{FaceLoader, Sample, Shown, paint_exact, paint_name, sample_face, text_width};
use super::facts_cache::Facts;
use super::preview::{Preview, Tag};
use crate::prefs::SampleAlign;
use crate::words::LibraryWords;

/// The sections of the popover, in the order they show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Figures,
    Case,
    Ligatures,
    Alternates,
    Sets,
    Variants,
    Other,
}

/// A feature the face has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub tag: Tag,
    pub group: Group,
    /// The font's own name, for stylistic sets and character variants.
    pub name: Option<String>,
    /// What the feature changes, as text, and the face that shows it.
    pub sample: Option<(String, FaceId)>,
}

/// Features that stand for the same choice: turning one on turns the other off.
const PAIRS: [(Tag, Tag); 2] = [(*b"lnum", *b"onum"), (*b"pnum", *b"tnum")];
/// Features the shaper applies without being asked; they show as on until turned off.
const DEFAULT_ON: [Tag; 4] = [*b"liga", *b"clig", *b"calt", *b"kern"];
/// Features a script's shaping requires: not choices, so they are listed apart, read-only.
const REQUIRED: [&[u8; 4]; 33] = [
    b"ccmp", b"locl", b"mark", b"mkmk", b"rlig", b"rclt", b"curs", b"dist", b"abvf", b"abvs", b"akhn", b"blwf", b"blws", b"cfar", b"cjct", b"half",
    b"haln", b"init", b"isol", b"fina", b"fin2", b"fin3", b"med2", b"medi", b"nukt", b"pref", b"pres", b"pstf", b"psts", b"rkrf", b"rphf", b"vatu",
    b"abvm",
];

fn group_of(tag: Tag) -> Group {
    match &tag {
        b"lnum" | b"onum" | b"pnum" | b"tnum" | b"zero" | b"frac" | b"numr" | b"dnom" | b"sups" | b"subs" | b"sinf" | b"ordn" => Group::Figures,
        b"smcp" | b"c2sc" | b"pcap" | b"c2pc" | b"case" | b"titl" => Group::Case,
        b"liga" | b"dlig" | b"hlig" | b"calt" | b"clig" => Group::Ligatures,
        b"salt" | b"swsh" | b"cswh" | b"hist" | b"nalt" => Group::Alternates,
        _ if numbered(tag, *b"ss").is_some_and(|n| (1..=20).contains(&n)) => Group::Sets,
        _ if numbered(tag, *b"cv").is_some_and(|n| (1..=99).contains(&n)) => Group::Variants,
        _ => Group::Other,
    }
}

/// The number of a `ssNN` or `cvNN` tag.
fn numbered(tag: Tag, prefix: [u8; 2]) -> Option<u32> {
    let digits = tag.strip_prefix(&prefix)?;
    digits.iter().all(u8::is_ascii_digit).then(|| digits.iter().fold(0, |n, d| n * 10 + u32::from(d - b'0')))
}

/// The features the popover lists for the face `face` of `facts`, by group and tag: those that are
/// choices and change some character (have a sample).
pub fn entries(face: FaceId, facts: &FaceFacts) -> Vec<Entry> {
    listed(face, facts, false)
}

/// The features of the face `face` of `facts` its script's shaping requires and that change some
/// character, by tag.
pub fn always_on(face: FaceId, facts: &FaceFacts) -> Vec<Entry> {
    listed(face, facts, true)
}

fn listed(face: FaceId, facts: &FaceFacts, required: bool) -> Vec<Entry> {
    let mut list: Vec<Entry> = facts
        .features
        .iter()
        .filter(|feature| feature.sample.is_some() && REQUIRED.iter().any(|tag| **tag == feature.tag) == required)
        .map(|feature| Entry {
            tag: feature.tag,
            group: group_of(feature.tag),
            name: feature.name.clone(),
            sample: feature.sample.clone().map(|text| (text, face)),
        })
        .collect();
    list.sort_by_key(|entry| (entry.group, entry.tag));
    list.dedup_by_key(|entry| entry.tag);
    list
}

/// The features the popover lists for several faces: those any of them has, by group and tag. A
/// feature's sample is that of the first face that has one.
pub fn union<'a>(all: impl IntoIterator<Item = (FaceId, &'a FaceFacts)>) -> Vec<Entry> {
    let mut list: Vec<Entry> = all.into_iter().flat_map(|(face, facts)| entries(face, facts)).collect();
    list.sort_by_key(|entry| (entry.group, entry.tag, entry.sample.is_none()));
    list.dedup_by_key(|entry| entry.tag);
    list
}

/// The features turned on in `features` that `facts` lacks, by tag.
pub fn lacking(features: &BTreeMap<Tag, u32>, facts: &FaceFacts) -> Vec<Tag> {
    features.iter().filter(|&(&tag, &value)| value != 0 && facts.feature(tag).is_none()).map(|(&tag, _)| tag).collect()
}

/// `text` with the sample of each feature turned on in `features` that `facts` has and `text` has
/// none of the characters of, so that turning a feature on shows in a text that would not show it.
pub fn with_samples(text: &str, features: &BTreeMap<Tag, u32>, facts: &FaceFacts) -> String {
    let mut out = text.to_owned();
    for (&tag, _) in features.iter().filter(|&(_, &value)| value != 0) {
        let Some(sample) = facts.feature(tag).and_then(|feature| feature.sample.as_deref()) else { continue };
        if !sample.chars().any(|c| !c.is_whitespace() && out.contains(c)) {
            out.push_str("  ");
            out.push_str(sample);
        }
    }
    out
}

/// The font's examples of the features changed in `features`, or of every feature of `list` when
/// none is, each once.
pub fn examples(list: &[Entry], features: &BTreeMap<Tag, u32>) -> String {
    let changed: Vec<&Entry> = list.iter().filter(|entry| features.contains_key(&entry.tag)).collect();
    let shown = if changed.is_empty() { list.iter().collect() } else { changed };
    let mut out: Vec<&str> = Vec::new();
    for sample in shown.iter().filter_map(|entry| entry.sample.as_ref().map(|(text, _)| text.as_str())) {
        if !out.contains(&sample) {
            out.push(sample);
        }
    }
    out.join("  ")
}

/// Whether `tag` is on in `features`: as the user set it, else as the shaper does by default.
pub fn is_on(features: &BTreeMap<Tag, u32>, tag: Tag) -> bool {
    features.get(&tag).map_or(DEFAULT_ON.contains(&tag), |&value| value != 0)
}

/// Turns `tag` on or off. Turning a figure style on turns off its pair.
pub fn set(features: &mut BTreeMap<Tag, u32>, tag: Tag, on: bool) {
    if on {
        for &(a, b) in &PAIRS {
            if tag == a {
                features.remove(&b);
            } else if tag == b {
                features.remove(&a);
            }
        }
    }
    if on == DEFAULT_ON.contains(&tag) {
        features.remove(&tag);
    } else {
        features.insert(tag, u32::from(on));
    }
}

fn registered(words: &LibraryWords, tag: Tag) -> Option<&Label> {
    Some(match &tag {
        b"lnum" => &words.f_lnum,
        b"onum" => &words.f_onum,
        b"pnum" => &words.f_pnum,
        b"tnum" => &words.f_tnum,
        b"zero" => &words.f_zero,
        b"frac" => &words.f_frac,
        b"numr" => &words.f_numr,
        b"dnom" => &words.f_dnom,
        b"sinf" => &words.f_sinf,
        b"sups" => &words.f_sups,
        b"subs" => &words.f_subs,
        b"ordn" => &words.f_ordn,
        b"smcp" => &words.f_smcp,
        b"c2sc" => &words.f_c2sc,
        b"pcap" => &words.f_pcap,
        b"c2pc" => &words.f_c2pc,
        b"case" => &words.f_case,
        b"titl" => &words.f_titl,
        b"liga" => &words.f_liga,
        b"clig" => &words.f_clig,
        b"dlig" => &words.f_dlig,
        b"hlig" => &words.f_hlig,
        b"calt" => &words.f_calt,
        b"salt" => &words.f_salt,
        b"swsh" => &words.f_swsh,
        b"cswh" => &words.f_cswh,
        b"hist" => &words.f_hist,
        b"nalt" => &words.f_nalt,
        b"kern" => &words.f_kern,
        b"ccmp" => &words.f_ccmp,
        b"locl" => &words.f_locl,
        b"mark" => &words.f_mark,
        b"mkmk" => &words.f_mkmk,
        b"rlig" => &words.f_rlig,
        b"rclt" => &words.f_rclt,
        b"curs" => &words.f_curs,
        b"dist" => &words.f_dist,
        b"init" => &words.f_init,
        b"medi" | b"med2" => &words.f_medi,
        b"fina" | b"fin2" | b"fin3" => &words.f_fina,
        b"isol" => &words.f_isol,
        _ if REQUIRED.iter().any(|required| **required == tag) => &words.f_script_forms,
        _ => return None,
    })
}

pub fn name_of(words: &LibraryWords, entry: &Entry) -> Label {
    if let Some(name) = entry.name.as_ref().filter(|name| !name.is_empty()) {
        return Label::from(name.clone());
    }
    let tag_text = || String::from_utf8_lossy(&entry.tag).into_owned();
    match entry.group {
        Group::Sets => Label::from(words.feature_set.fill(&[("number", &numbered(entry.tag, *b"ss").unwrap_or(0).to_string())]).to_string()),
        Group::Variants => Label::from(words.feature_variant.fill(&[("number", &numbered(entry.tag, *b"cv").unwrap_or(0).to_string())]).to_string()),
        _ => registered(words, entry.tag).cloned().unwrap_or_else(|| Label::from(tag_text())),
    }
}

fn group_title(words: &LibraryWords, group: Group) -> Label {
    match group {
        Group::Figures => &words.fg_figures,
        Group::Case => &words.fg_case,
        Group::Ligatures => &words.fg_ligatures,
        Group::Alternates => &words.fg_alternates,
        Group::Sets => &words.fg_sets,
        Group::Variants => &words.fg_variants,
        Group::Other => &words.fg_other,
    }
    .clone()
}

/// The features the face `preview` shows of the family `key` has, by group and tag; none while
/// the face's tables are being read.
pub fn face_entries(library: &Library, key: &FamilyKey, preview: &Preview) -> Vec<Entry> {
    let snapshot = &library.snapshot;
    let face = snapshot.family(key).and_then(|family| preview.face.and_then(|id| snapshot.face(id)).or_else(|| sample_face(snapshot, family)));
    match face.map(|face| (face.id, library.facts.get(snapshot, face))) {
        Some((face, Facts::Ready(facts))) => entries(face, &facts),
        _ => Vec::new(),
    }
}

/// The names of the features `preview` changes, as the style it shows names them: each feature
/// turned on, and "… off" for each the shaper turns on by default that is turned off.
pub fn on_names(library: &Library, words: &LibraryWords, key: &FamilyKey, preview: &Preview) -> Vec<String> {
    let changed: Vec<(Tag, bool)> =
        preview.features.iter().map(|(&tag, &value)| (tag, value != 0)).filter(|&(tag, on)| on || DEFAULT_ON.contains(&tag)).collect();
    if changed.is_empty() {
        return Vec::new();
    }
    let list = face_entries(library, key, preview);
    changed
        .iter()
        .map(|&(tag, on)| {
            let name = match list.iter().find(|entry| entry.tag == tag) {
                Some(entry) => name_of(words, entry).as_str().to_owned(),
                None => tag_text(tag),
            };
            if on { name } else { words.feature_off.fill(&[("name", &name)]).to_string() }
        })
        .collect()
}

/// The figure choices that exclude each other, each a row of radio buttons: the row's name, and
/// each choice's feature and name. Default, with neither feature on, comes first.
fn figure_choices(words: &LibraryWords) -> [(Label, [(Tag, Label); 2]); 2] {
    [
        (words.features_height.clone(), [(*b"lnum", words.features_lining.clone()), (*b"onum", words.features_oldstyle.clone())]),
        (words.features_spacing.clone(), [(*b"pnum", words.features_proportional.clone()), (*b"tnum", words.features_tabular.clone())]),
    ]
}

/// The Features tab's body: each group of `list` under its title, a row to a feature, writing the
/// choices into `features`, then `always` folded under its own title. The samples are drawn in
/// `faces`.
pub fn tab_body(ui: &mut Ui, words: &LibraryWords, list: &[Entry], always: &[Entry], features: &mut BTreeMap<Tag, u32>, faces: &SampleFaces<'_>) {
    let cx = Rows { words, faces, height: Env::of(ui).tokens.size.thumb.md };
    let mut start = 0;
    while start < list.len() {
        let group = list[start].group;
        let end = start + list[start..].iter().take_while(|entry| entry.group == group).count();
        let rows = &list[start..end];
        Section::fixed(group_title(words, group)).id_salt(group as u8).show(ui, |ui, _| {
            Stack::new().gap(Gap::Item).show(ui, |ui, _| {
                if group == Group::Figures {
                    for (name, choices) in figure_choices(words) {
                        choice_row(ui, &cx, name, &choices, rows, features);
                    }
                }
                for entry in rows.iter().filter(|entry| !PAIRS.iter().any(|&(a, b)| entry.tag == a || entry.tag == b)) {
                    feature_row(ui, &cx, entry, features);
                }
            });
        });
        start = end;
    }
    if !always.is_empty() {
        Section::new(words.fg_always_on.clone()).initially_open(false).id_salt(u8::MAX).show(ui, |ui, _| {
            Grid::new(&ALWAYS_COLUMNS).fit(GridFit::Fixed).gap(Gap::Item).show(ui, |ui, _| {
                for entry in always {
                    Text::new(name_of(words, entry)).show(ui);
                    Text::new(tag_text(entry.tag)).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                }
            });
        });
    }
}

/// The Always On section's columns: the name and the tag.
const ALWAYS_COLUMNS: [ColumnWidth; 2] = [ColumnWidth::Content, ColumnWidth::Content];

fn tag_text(tag: Tag) -> String {
    String::from_utf8_lossy(&tag).into_owned()
}

/// What the tab's rows are drawn with: the words, the faces of the samples and the samples' height.
struct Rows<'a> {
    words: &'a LibraryWords,
    faces: &'a SampleFaces<'a>,
    height: f32,
}

/// A feature's row: its checkbox and name, its tag, whether the shaper turns it on by default,
/// and under them its sample without and with it.
fn feature_row(ui: &mut Ui, cx: &Rows<'_>, entry: &Entry, features: &mut BTreeMap<Tag, u32>) {
    let words = cx.words;
    Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
        Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
            let on = is_on(features, entry.tag);
            let (name, tag) = (name_of(words, entry), tag_text(entry.tag));
            // A feature without a name of its own is named by its tag, which then shows once.
            let named = name.as_str() != tag;
            let check = Checkbox::new(Bind::given(on)).label(name).description(tag.clone());
            if let Some(&now) = check.show(ui).value() {
                set(features, entry.tag, now);
            }
            if named {
                Text::new(tag).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            }
            if DEFAULT_ON.contains(&entry.tag) {
                Text::new(words.features_on_by_default.clone()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            }
        });
        if let Some(sample) = &entry.sample {
            row_sample(ui, cx, sample, entry.tag);
        }
    });
}

/// A row of radio buttons named `name` over the `choices` the face has of `rows`: Default, then
/// each choice. Under it the sample of the choice picked, else of the last choice the face has.
fn choice_row(ui: &mut Ui, cx: &Rows<'_>, name: Label, choices: &[(Tag, Label)], rows: &[Entry], features: &mut BTreeMap<Tag, u32>) {
    let has: Vec<&(Tag, Label)> = choices.iter().filter(|(tag, _)| rows.iter().any(|entry| entry.tag == *tag)).collect();
    if has.is_empty() {
        return;
    }
    let current = has.iter().map(|(tag, _)| *tag).find(|&tag| is_on(features, tag));
    let mut pick = current;
    Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
        RadioGroup::new(name.clone(), Bind::bound(&mut pick)).show(ui, |ui, _| {
            Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
                Text::new(name.clone()).show(ui);
                Radio::new(None::<Tag>).label(cx.words.features_default.clone()).show(ui);
                for (tag, label) in &has {
                    Radio::new(Some(*tag)).label(label.clone()).show(ui);
                }
            });
        });
        let shown = pick.or_else(|| has.last().map(|(tag, _)| *tag));
        if let Some((tag, sample)) =
            shown.and_then(|tag| rows.iter().find(|entry| entry.tag == tag)).and_then(|entry| Some((entry.tag, entry.sample.as_ref()?)))
        {
            row_sample(ui, cx, sample, tag);
        }
    });
    if pick != current {
        for (tag, _) in &has {
            features.remove(tag);
        }
        if let Some(tag) = pick {
            set(features, tag, true);
        }
    }
}

/// A row's sample, as high as the rows' samples and as wide as the room up to [`MAX_ASPECT`], so
/// the arrows of the rows stand in one column and each before sits as near its after as on the
/// others.
fn row_sample(ui: &mut Ui, cx: &Rows<'_>, sample: &(String, FaceId), tag: Tag) {
    let ratio = (ui.available_width() / cx.height).clamp(MIN_ASPECT, MAX_ASPECT);
    sample_picture(ui, cx.faces, sample, tag, ratio, ThumbSize::Medium);
}

/// The size of the live sample's type, in points.
const LIVE_POINTS: f32 = 36.0;
/// A live sample line's height, as a multiple of its type size.
const LIVE_LINE: f32 = 1.4;

/// The Features tab's live sample: `text` in the face `face` at a large size with `features`,
/// and with `show_default` the same text without them under it in muted ink.
pub fn live_sample(ui: &mut Ui, text: &str, face: FaceId, features: &BTreeMap<Tag, u32>, show_default: bool, faces: &SampleFaces<'_>) {
    let line = LIVE_POINTS * LIVE_LINE;
    let lines = if show_default { 2.0 } else { 1.0 };
    let aspect = (ui.available_width() / (line * lines)).max(1.0);
    let on: Vec<(Tag, u32)> = features.iter().map(|(&tag, &value)| (tag, value)).collect();
    Picture::painter(text.to_owned(), ThumbAspect::from_ratio(aspect), |cx, rect| {
        let Some(record) = faces.snapshot.face(face) else { return };
        let Shown::Ready(font) = faces.loader.shown(cx, faces.snapshot, record) else { return };
        let style = cx.style_cx();
        let ink = DataColor::new(style.color(style.tokens.color.text.normal).egui());
        let muted = DataColor::new(style.color(style.tokens.color.text.muted).egui());
        let top = Rect::from_min_size(rect.min, craft::egui::vec2(rect.width(), line));
        paint_exact(cx, top, Sample { features: &on, ..Sample::new(text, &font, LIVE_POINTS, ink) }, SampleAlign::Start);
        if show_default {
            paint_exact(cx, top.translate(craft::egui::vec2(0.0, line)), Sample::new(text, &font, LIVE_POINTS, muted), SampleAlign::Start);
        }
    })
    .extent(PictureSize::Fill)
    .show(ui);
}

/// A feature's sample as a picture of `size`.
fn sample_picture(ui: &mut Ui, faces: &SampleFaces<'_>, sample: &(String, FaceId), tag: Tag, ratio: f32, size: ThumbSize) {
    // Decorative: the checkbox or switch beside it carries the name.
    Picture::painter("", ThumbAspect::from_ratio(ratio), |cx, rect| paint_sample(cx, rect, faces, sample, tag))
        .extent(PictureSize::Thumb(size))
        .show(ui);
}

/// The library's faces, which the popover draws its samples in.
pub struct SampleFaces<'a> {
    pub snapshot: &'a Arc<Snapshot>,
    pub loader: &'a FaceLoader,
}

/// The popover's columns: the checkboxes with their names, and the samples.
const COLUMNS: [ColumnWidth; 2] = [ColumnWidth::Content, ColumnWidth::Content];
/// A sample's width, as a multiple of its height: room for a short sample twice and the arrow
/// between them.
const SAMPLE_ASPECT: f32 = 8.0;
/// The size of a sample's type, as a share of its band's height.
const SAMPLE_SHARE: f32 = 0.75;
/// The narrowest a tab sample's aspect gets, so a narrow pane still shows a few characters.
const MIN_ASPECT: f32 = 3.0;
/// The widest a tab sample's aspect gets, so in a wide pane a sample's before stays near its after.
const MAX_ASPECT: f32 = 12.0;
/// The fewest characters a cut sample keeps before its type is set smaller.
const MIN_CHARS: usize = 3;
/// The size of a sample set smaller to fit, as a share of the size it is first tried at.
const SMALL_SHARE: f32 = 0.6;
/// Between the sample without the feature and the sample with it.
const ARROW: &str = "→";

/// `text` cut to the longest start that `fits`, whole words dropped from the end first, then
/// characters, keeping at least `min_chars`; none when even that does not fit.
fn cut_to_fit(text: &str, min_chars: usize, fits: impl Fn(&str) -> bool) -> Option<String> {
    let min_chars = min_chars.min(text.chars().count());
    if fits(text) {
        return Some(text.to_owned());
    }
    let mut kept = text.trim_end();
    while let Some(at) = kept.rfind(char::is_whitespace) {
        let shorter = kept[..at].trim_end();
        if shorter.chars().count() < min_chars {
            break;
        }
        kept = shorter;
        if fits(kept) {
            return Some(kept.to_owned());
        }
    }
    let mut chars: Vec<char> = kept.chars().collect();
    while chars.len() > min_chars {
        chars.pop();
        let part: String = chars.iter().collect();
        if fits(&part) {
            return Some(part);
        }
    }
    None
}

/// Draws `text` in `face` across `rect`: on the left without `tag`, on the right with it, an arrow
/// between, in either reading direction as a diagram of the change. Draws nothing until the face has loaded.
fn paint_sample(
    painter: &craft::ui::primitives::ContentPainterCx<'_>,
    rect: Rect,
    faces: &SampleFaces<'_>,
    (text, face): &(String, FaceId),
    tag: Tag,
) {
    let Some(record) = faces.snapshot.face(*face) else { return };
    let Shown::Ready(font) = faces.loader.shown(painter, faces.snapshot, record) else { return };
    let style = painter.style_cx();
    let ink = DataColor::new(style.color(style.tokens.color.text.normal).egui());
    let muted = DataColor::new(style.color(style.tokens.color.text.muted).egui());
    let band = rect.height();
    let arrow = band;
    let half = (rect.width() - arrow) / 2.0;
    let (off, on) = ([(tag, 0)], [(tag, 1)]);
    // The type sits a little inside the band, so tall faces keep their size. Where the sample does
    // not fit the room in full it is cut, then set smaller, and cut again.
    let (font_ref, off_ref, on_ref) = (&font, &off, &on);
    let fits = |size: f32| {
        move |part: &str| {
            let width = |features: &[(Tag, u32)]| text_width(painter, Sample { features, ..Sample::new(part, font_ref, size, ink) });
            width(off_ref) <= half && width(on_ref) <= half
        }
    };
    let mut size = band * SAMPLE_SHARE;
    let cut = cut_to_fit(text, MIN_CHARS, fits(size)).or_else(|| {
        size *= SMALL_SHARE;
        cut_to_fit(text, MIN_CHARS, fits(size))
    });
    let cut = cut.unwrap_or_else(|| text.chars().take(MIN_CHARS).collect());
    let text = cut.as_str();
    let start = Rect::from_min_size(rect.min, craft::egui::vec2(half, band));
    let middle = Rect::from_min_size(Pos2::new(rect.left() + half, rect.top()), craft::egui::vec2(arrow, band));
    let end = Rect::from_min_size(Pos2::new(rect.left() + half + arrow, rect.top()), craft::egui::vec2(half, band));
    paint_name(painter, start, Sample { features: &off, ..Sample::new(text, &font, size, ink) });
    let interface = FontRef::proportional();
    paint_name(painter, middle, Sample::new(ARROW, &interface, size, muted));
    paint_name(painter, end, Sample { features: &on, ..Sample::new(text, &font, size, ink) });
}

/// The Features button over `list`, its popover writing into `features` and drawing the samples in
/// `faces`. `id` keeps whether the popover is open. The button is disabled, with a tooltip saying
/// why, when `list` is empty.
pub fn control(ui: &mut Ui, words: &LibraryWords, id: Id, list: &[Entry], features: &mut BTreeMap<Tag, u32>, faces: &SampleFaces<'_>) {
    popover_control(ui, words, id, list, features, Some(faces));
}

/// [`control`] with the features' names alone in its popover, for a quick change where the
/// samples show the result.
pub fn names_control(ui: &mut Ui, words: &LibraryWords, id: Id, list: &[Entry], features: &mut BTreeMap<Tag, u32>) {
    popover_control(ui, words, id, list, features, None);
}

/// The Features button and its popover; each name has its sample beside it when `faces` draws them.
fn popover_control(ui: &mut Ui, words: &LibraryWords, id: Id, list: &[Entry], features: &mut BTreeMap<Tag, u32>, faces: Option<&SampleFaces<'_>>) {
    let any_set = !features.is_empty();
    let mut open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    let shown = Button::new(words.features.clone()).popup(PopupKind::Dialog).expanded(open).selected(any_set).enabled(!list.is_empty());
    let shown = if list.is_empty() { shown.tooltip(words.features_none.clone()) } else { shown };
    let opener = shown.show(ui);
    if opener.clicked() {
        open = !open;
    }
    if !list.is_empty() {
        let mut reset = false;
        Popover::new(words.features.clone(), Bind::bound(&mut open)).opened_by(&opener).show(ui, |ui, _| {
            Stack::new().gap(Gap::Item).scroll(Scroll::vertical()).show(ui, |ui, _| {
                // A grid of content-wide columns keeps each name on one line and the samples in a
                // column of their own.
                let columns = if faces.is_some() { &COLUMNS[..] } else { &COLUMNS[..1] };
                Grid::new(columns).fit(GridFit::Fixed).gap(Gap::Item).show(ui, |ui, _| {
                    let mut previous = None;
                    for entry in list {
                        if previous != Some(entry.group) {
                            Text::new(group_title(words, entry.group)).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                            if faces.is_some() {
                                empty_cell(ui);
                            }
                            previous = Some(entry.group);
                        }
                        let on = is_on(features, entry.tag);
                        let check = Checkbox::new(Bind::given(on)).label(name_of(words, entry)).description(String::from_utf8_lossy(&entry.tag));
                        if let Some(&now) = check.show(ui).value() {
                            set(features, entry.tag, now);
                        }
                        match (faces, &entry.sample) {
                            (Some(faces), Some(sample)) => sample_picture(ui, faces, sample, entry.tag, SAMPLE_ASPECT, ThumbSize::Small),
                            (Some(_), None) => empty_cell(ui),
                            (None, _) => {}
                        }
                    }
                });
                reset = Button::new(words.features_reset.clone()).enabled(any_set).show(ui).clicked();
            });
        });
        if reset {
            features.clear();
        }
    }
    ui.data_mut(|data| data.insert_temp(id, open));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_is_cut_by_words_then_characters_down_to_a_few_characters() {
        let width = |limit: usize| move |text: &str| text.chars().count() <= limit;
        assert_eq!(cut_to_fit("H2O x2", 3, width(9)).as_deref(), Some("H2O x2"));
        assert_eq!(cut_to_fit("1/2 3/4 5/6", 3, width(8)).as_deref(), Some("1/2 3/4"));
        assert_eq!(cut_to_fit("0123456", 3, width(5)).as_deref(), Some("01234"));
        assert_eq!(cut_to_fit("0123456", 3, width(2)), None);
        assert_eq!(cut_to_fit("ab", 3, width(1)), None);
    }

    #[test]
    fn a_figure_style_turns_off_its_pair() {
        let mut features = BTreeMap::new();
        set(&mut features, *b"onum", true);
        assert!(is_on(&features, *b"onum"));
        set(&mut features, *b"lnum", true);
        assert!(is_on(&features, *b"lnum"));
        assert!(!is_on(&features, *b"onum"));
        set(&mut features, *b"tnum", true);
        set(&mut features, *b"pnum", true);
        assert!(is_on(&features, *b"pnum") && !is_on(&features, *b"tnum"));
        // A feature on by default turns off by an explicit zero.
        set(&mut features, *b"liga", false);
        assert!(!is_on(&features, *b"liga"));
    }

    fn facts_with(tags: &[&[u8; 4]]) -> FaceFacts {
        let features = tags
            .iter()
            .map(|tag| craft_font_library::Feature { tag: **tag, name: None, gsub: true, gpos: false, sample: Some("x".to_owned()) })
            .collect();
        FaceFacts { features, ..FaceFacts::default() }
    }

    #[test]
    fn a_face_lacks_the_enabled_features_it_does_not_have() {
        let mut features = BTreeMap::new();
        set(&mut features, *b"smcp", true);
        set(&mut features, *b"onum", true);
        // Turned off, and on by default: neither is an enabled choice.
        set(&mut features, *b"dlig", false);
        set(&mut features, *b"liga", false);
        assert_eq!(lacking(&features, &facts_with(&[b"onum"])), vec![*b"smcp"]);
        assert!(lacking(&features, &facts_with(&[b"smcp", b"onum"])).is_empty());
    }

    #[test]
    fn the_union_lists_each_feature_once() {
        let (a, b) = (facts_with(&[b"smcp", b"liga"]), facts_with(&[b"liga", b"onum"]));
        let tags: Vec<Tag> = union([(FaceId(1), &a), (FaceId(2), &b)]).iter().map(|entry| entry.tag).collect();
        assert_eq!(tags.len(), 3);
        assert!(tags.contains(b"smcp") && tags.contains(b"onum") && tags.contains(b"liga"));
    }

    #[test]
    fn a_feature_turned_on_adds_its_sample_only_to_a_text_that_would_not_show_it() {
        let mut facts = facts_with(&[b"onum"]);
        facts.features[0].sample = Some("0123456789".to_owned());
        let mut features = BTreeMap::new();
        assert_eq!(with_samples("The quick brown fox", &features, &facts), "The quick brown fox");
        set(&mut features, *b"onum", true);
        assert!(with_samples("The quick brown fox", &features, &facts).contains("0123456789"));
        assert_eq!(with_samples("Since 1984", &features, &facts), "Since 1984");
    }
}
