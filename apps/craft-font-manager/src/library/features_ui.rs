//! The OpenType features of a face, grouped, each a checkbox that writes into the preview state's
//! `features`, beside a sample of what the feature changes in the face, drawn without and with it.
//! The Features tab lists them; compare mode has them in a popover; the other preview tabs
//! summarise the ones on with [`on_line`].

use std::collections::BTreeMap;
use std::sync::Arc;

use craft::behavior::ColumnWidth;
use craft::egui::{Id, Pos2, Rect, Ui};
use craft::ui::buttons::{Button, Link};
use craft::ui::choice::Checkbox;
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
use super::faces::{FaceLoader, Sample, Shown, paint_name, sample_face, text_width};
use super::facts_cache::Facts;
use super::preview::{Preview, Tag};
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
/// Features a script's shaping requires: not choices, so they are not listed.
const REQUIRED: [&[u8; 4]; 33] = [
    b"ccmp", b"locl", b"mark", b"mkmk", b"rlig", b"rclt", b"curs", b"dist", b"abvf", b"abvs", b"akhn", b"blwf", b"blws", b"cfar", b"cjct", b"half",
    b"haln", b"init", b"isol", b"fina", b"fin2", b"fin3", b"med2", b"medi", b"nukt", b"pref", b"pres", b"pstf", b"psts", b"rkrf", b"rphf", b"vatu",
    b"abvm",
];

fn group_of(tag: Tag) -> Group {
    match &tag {
        b"lnum" | b"onum" | b"pnum" | b"tnum" | b"zero" | b"frac" | b"sups" | b"subs" | b"ordn" => Group::Figures,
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

/// The features the popover lists for the face `face` of `facts`, by group and tag.
pub fn entries(face: FaceId, facts: &FaceFacts) -> Vec<Entry> {
    let mut list: Vec<Entry> = facts
        .features
        .iter()
        .filter(|feature| !REQUIRED.iter().any(|tag| **tag == feature.tag))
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
        b"sups" => &words.f_sups,
        b"subs" => &words.f_subs,
        b"ordn" => &words.f_ordn,
        b"smcp" => &words.f_smcp,
        b"c2sc" => &words.f_c2sc,
        b"pcap" => &words.f_pcap,
        b"c2pc" => &words.f_c2pc,
        b"case" => &words.f_case,
        b"titl" => &words.f_titl,
        b"liga" | b"clig" => &words.f_liga,
        b"dlig" => &words.f_dlig,
        b"hlig" => &words.f_hlig,
        b"calt" => &words.f_calt,
        b"salt" => &words.f_salt,
        b"swsh" => &words.f_swsh,
        b"cswh" => &words.f_cswh,
        b"hist" => &words.f_hist,
        b"nalt" => &words.f_nalt,
        b"kern" => &words.f_kern,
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

/// Under the header of a tab that draws samples: "Features on: Fractions, Small capitals" and a
/// Clear link, when any feature is on. Nothing when none is.
pub fn on_line(ui: &mut Ui, library: &Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let on: Vec<Tag> = preview.features.iter().filter(|&(_, &value)| value != 0).map(|(&tag, _)| tag).collect();
    if on.is_empty() {
        return;
    }
    let list = face_entries(library, key, preview);
    let names: Vec<String> = on
        .iter()
        .map(|&tag| match list.iter().find(|entry| entry.tag == tag) {
            Some(entry) => name_of(words, entry).as_str().to_owned(),
            None => String::from_utf8_lossy(&tag).into_owned(),
        })
        .collect();
    let mut clear = false;
    Row::new().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
        Text::new(words.features_on.fill(&[("names", &names.join(", "))])).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
        clear = Link::new(words.clear_selection.clone()).show(ui).clicked();
    });
    if clear {
        preview.features.clear();
    }
}

/// The Features tab's columns: the checkbox with its name, the tag, the sample.
const TAB_COLUMNS: [ColumnWidth; 3] = [ColumnWidth::Content, ColumnWidth::Content, ColumnWidth::Content];

/// The Features tab's body: each group of `list` under its title, a row to a feature, writing the
/// choices into `features`. The samples are drawn in `faces`.
pub fn tab_body(ui: &mut Ui, words: &LibraryWords, list: &[Entry], features: &mut BTreeMap<Tag, u32>, faces: &SampleFaces<'_>) {
    // The samples take what the names and tags leave of the pane's width, estimated from the
    // longest name; each pair of samples is cut to fit it.
    let tokens = Env::of(ui).tokens.clone();
    let label = tokens.typography.get(TypeRole::Label).size;
    let caption = tokens.typography.get(TypeRole::Caption).size;
    let names = list.iter().map(|entry| name_of(words, entry).as_str().chars().count()).max().unwrap_or(0);
    let taken = (names as f32 * label + 4.0 * caption) * AVERAGE_ADVANCE + CHECKBOX_AND_GAPS * tokens.space.gap.tight;
    let height = tokens.size.thumb.md;
    let ratio = ((ui.available_width() - taken) / height).max(MIN_ASPECT);
    let mut start = 0;
    while start < list.len() {
        let group = list[start].group;
        let end = start + list[start..].iter().take_while(|entry| entry.group == group).count();
        Section::new(group_title(words, group)).initially_open(true).id_salt(group as u8).show(ui, |ui, _| {
            Grid::new(&TAB_COLUMNS).fit(GridFit::Fixed).gap(Gap::Item).show(ui, |ui, _| {
                for entry in &list[start..end] {
                    let on = is_on(features, entry.tag);
                    if let Some(&now) = Checkbox::new(Bind::given(on)).label(name_of(words, entry)).show(ui).value() {
                        set(features, entry.tag, now);
                    }
                    Text::new(String::from_utf8_lossy(&entry.tag).into_owned()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                    match &entry.sample {
                        Some(sample) => sample_picture(ui, faces, sample, entry.tag, ratio, ThumbSize::Medium),
                        None => empty_cell(ui),
                    }
                }
            });
        });
        start = end;
    }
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
/// A character's average advance, as a share of its type size.
const AVERAGE_ADVANCE: f32 = 0.55;
/// The checkbox, the gaps between columns and the section's inset, in units of the tight gap.
const CHECKBOX_AND_GAPS: f32 = 9.0;
/// The narrowest a tab sample's aspect gets, so a narrow pane still shows a few characters.
const MIN_ASPECT: f32 = 3.0;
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
                Grid::new(&COLUMNS).fit(GridFit::Fixed).gap(Gap::Item).show(ui, |ui, _| {
                    let mut previous = None;
                    for entry in list {
                        if previous != Some(entry.group) {
                            Text::new(group_title(words, entry.group)).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                            empty_cell(ui);
                            previous = Some(entry.group);
                        }
                        let on = is_on(features, entry.tag);
                        let check = Checkbox::new(Bind::given(on)).label(name_of(words, entry)).description(String::from_utf8_lossy(&entry.tag));
                        if let Some(&now) = check.show(ui).value() {
                            set(features, entry.tag, now);
                        }
                        match &entry.sample {
                            Some(sample) => sample_picture(ui, faces, sample, entry.tag, SAMPLE_ASPECT, ThumbSize::Small),
                            None => empty_cell(ui),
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
        let features = tags.iter().map(|tag| craft_font_library::Feature { tag: **tag, name: None, gsub: true, gpos: false, sample: None }).collect();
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
