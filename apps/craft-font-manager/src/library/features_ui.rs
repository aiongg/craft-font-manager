//! The Features button and its popover: the OpenType features the face of a preview has, grouped,
//! each a switch that writes into the preview state's `features`. The details tabs that draw
//! samples place the button in their header with [`button`].

use std::collections::BTreeMap;

use craft::egui::{Id, Ui};
use craft::ui::buttons::Button;
use craft::ui::choice::Switch;
use craft::ui::contract::{Bind, Gap, PopupKind, Props as _, Scroll, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::Stack;
use craft::ui::popover::Popover;
use craft::ui::runtime::env::Label;
use craft::ui::style::TypeRole;
use craft_font_library::{FaceFacts, FamilyKey};

use super::Library;
use super::faces::sample_face;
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

/// The features the popover lists for `facts`, by group and tag.
pub fn entries(facts: &FaceFacts) -> Vec<Entry> {
    let mut list: Vec<Entry> = facts
        .features
        .iter()
        .filter(|feature| !REQUIRED.iter().any(|tag| **tag == feature.tag))
        .map(|feature| Entry { tag: feature.tag, group: group_of(feature.tag), name: feature.name.clone() })
        .collect();
    list.sort_by_key(|entry| (entry.group, entry.tag));
    list.dedup_by_key(|entry| entry.tag);
    list
}

/// The features the popover lists for several faces: those any of them has, by group and tag.
pub fn union<'a>(all: impl IntoIterator<Item = &'a FaceFacts>) -> Vec<Entry> {
    let mut list: Vec<Entry> = all.into_iter().flat_map(entries).collect();
    list.sort_by_key(|entry| (entry.group, entry.tag));
    list.dedup_by_key(|entry| entry.tag);
    list
}

/// The features turned on in `features` that `facts` lacks, by tag.
pub fn lacking(features: &BTreeMap<Tag, u32>, facts: &FaceFacts) -> Vec<Tag> {
    features.iter().filter(|&(&tag, &value)| value != 0 && facts.feature(tag).is_none()).map(|(&tag, _)| tag).collect()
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

/// Places the Features button in the header of a tab that draws samples of the family `key`. Its
/// popover lists the features of the style the preview shows and writes the choices into
/// `preview.features`. The button is disabled while the face's tables are being read and when it
/// has no feature to turn on.
pub fn button(ui: &mut Ui, library: &Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = &library.snapshot;
    let face = snapshot.family(key).and_then(|family| preview.face.and_then(|id| snapshot.face(id)).or_else(|| sample_face(snapshot, family)));
    let list = match face.map(|face| library.facts.get(snapshot, face)) {
        Some(Facts::Ready(facts)) => entries(&facts),
        _ => Vec::new(),
    };
    let id = ui.scope_id().with(("features-popover", key));
    control(ui, words, id, &list, &mut preview.features);
}

/// The Features button over `list`, its popover writing into `features`. `id` keeps whether the
/// popover is open. The button is disabled, with a tooltip saying why, when `list` is empty.
pub fn control(ui: &mut Ui, words: &LibraryWords, id: Id, list: &[Entry], features: &mut BTreeMap<Tag, u32>) {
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
                let mut previous = None;
                for entry in list {
                    if previous != Some(entry.group) {
                        Text::new(group_title(words, entry.group)).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                        previous = Some(entry.group);
                    }
                    let on = is_on(features, entry.tag);
                    let switch = Switch::new(Bind::given(on)).label(name_of(words, entry)).description(String::from_utf8_lossy(&entry.tag));
                    if let Some(&now) = switch.show(ui).value() {
                        set(features, entry.tag, now);
                    }
                }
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
        let features = tags.iter().map(|tag| craft_font_library::Feature { tag: **tag, name: None, gsub: true, gpos: false }).collect();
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
        let tags: Vec<Tag> = union([&a, &b]).iter().map(|entry| entry.tag).collect();
        assert_eq!(tags.len(), 3);
        assert!(tags.contains(b"smcp") && tags.contains(b"onum") && tags.contains(b"liga"));
    }
}
