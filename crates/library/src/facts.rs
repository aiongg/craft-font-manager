//! What a face's tables state beyond its look: variation axes and named instances, the OpenType
//! features of GSUB and GPOS (with the font's own names for stylistic sets and character
//! variants), the colour tables, and glyph counts. A pure function over font bytes; a face whose
//! tables are damaged yields what could be read, never a panic.

use craft::font_manager::axes::{FontAxis, NamedInstance, read_axes, read_named_instances};
use skrifa::raw::TableProvider;
use skrifa::raw::tables::layout::{FeatureList, FeatureParams};
use skrifa::raw::types::{NameId, Tag};
use skrifa::{FontRef, MetadataProvider};

/// One OpenType feature a face has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feature {
    /// The feature tag (`liga`, `ss01`).
    pub tag: [u8; 4],
    /// The font's own name for it, for `ssXX` and `cvXX` features whose parameters give one.
    pub name: Option<String>,
    /// The face's GSUB lists it.
    pub gsub: bool,
    /// The face's GPOS lists it.
    pub gpos: bool,
    /// A few characters that show what the feature changes in this face: from the characters its
    /// lookups cover, else a fixed sample for its tag cut to what the face can draw, keeping only
    /// text that shapes differently with the feature on. None when no such text was found: the
    /// feature is taken to change nothing.
    pub sample: Option<String>,
}

impl Feature {
    /// The tag as text; non-ASCII bytes show as `?`.
    pub fn tag_text(&self) -> String {
        self.tag.iter().map(|&b| if b.is_ascii_graphic() { char::from(b) } else { '?' }).collect()
    }
}

/// The colour tables a face has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourFacts {
    /// The version of the COLR table (0 or 1); `None` without one.
    pub colr: Option<u16>,
    /// The number of CPAL palettes; 0 without a CPAL table.
    pub palettes: u16,
    /// The face has an sbix table (bitmap glyphs, Apple).
    pub sbix: bool,
    /// The face has CBDT and CBLC tables (bitmap glyphs, Google).
    pub cbdt: bool,
    /// The face has an SVG table.
    pub svg: bool,
}

impl ColourFacts {
    /// Whether the face has any colour glyph table.
    pub fn any(&self) -> bool {
        self.colr.is_some() || self.sbix || self.cbdt || self.svg
    }
}

/// The facts of one face.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FaceFacts {
    /// The variation axes, in font order; empty for a static face.
    pub axes: Vec<FontAxis>,
    /// The named instances, in font order.
    pub instances: Vec<NamedInstance>,
    /// The GSUB and GPOS features, one entry per tag, sorted by tag.
    pub features: Vec<Feature>,
    /// The colour tables.
    pub colour: ColourFacts,
    /// The number of glyphs (`maxp`).
    pub glyphs: u32,
    /// The number of code points the character map covers.
    pub chars: u32,
    /// The heights the `OS/2` table states, for guides.
    pub heights: Heights,
}

/// The heights of lowercase and capital letters above the baseline, as shares of the em; none
/// where the face's `OS/2` table does not state one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heights {
    pub x_height: Option<f32>,
    pub cap_height: Option<f32>,
}

impl FaceFacts {
    /// The facts of the face at `index` in `data`; `None` when the data is not a font. Tables
    /// that cannot be read leave their part empty.
    pub fn read(data: &[u8], index: u32) -> Option<FaceFacts> {
        let font = FontRef::from_index(data, index).ok()?;
        let chars = font.charmap().mappings().count();
        Some(FaceFacts {
            axes: read_axes(data, index),
            instances: read_named_instances(data, index),
            features: read_features(data, index, &font),
            colour: read_colour(&font),
            glyphs: font.maxp().map_or(0, |maxp| maxp.num_glyphs().into()),
            chars: u32::try_from(chars).unwrap_or(u32::MAX),
            heights: read_heights(&font),
        })
    }

    /// The feature `tag`, when the face has it.
    pub fn feature(&self, tag: [u8; 4]) -> Option<&Feature> {
        self.features.iter().find(|feature| feature.tag == tag)
    }
}

fn read_features(data: &[u8], index: u32, font: &FontRef) -> Vec<Feature> {
    let mut features: Vec<Feature> = Vec::new();
    let mut add = |list: FeatureList, gsub: bool| {
        for record in list.feature_records() {
            let tag = record.feature_tag().to_be_bytes();
            let name = feature_name(font, record.feature(list.offset_data()), tag);
            let at = match features.iter().position(|f| f.tag == tag) {
                Some(at) => at,
                None => {
                    features.push(Feature { tag, name: None, gsub: false, gpos: false, sample: None });
                    features.len() - 1
                }
            };
            let entry = &mut features[at];
            if gsub {
                entry.gsub = true;
            } else {
                entry.gpos = true;
            }
            if entry.name.is_none() {
                entry.name = name;
            }
        }
    };
    if let Some(list) = font.gsub().ok().and_then(|gsub| gsub.feature_list().ok()) {
        add(list, true);
    }
    if let Some(list) = font.gpos().ok().and_then(|gpos| gpos.feature_list().ok()) {
        add(list, false);
    }
    features.sort_by_key(|feature| feature.tag);
    let tags: Vec<[u8; 4]> = features.iter().map(|feature| feature.tag).collect();
    for (feature, sample) in features.iter_mut().zip(crate::feature_samples::samples(data, index, font, &tags)) {
        feature.sample = sample;
    }
    features
}

/// The font's name for a stylistic set or character variant, from its feature parameters.
fn feature_name(font: &FontRef, feature: Result<skrifa::raw::tables::layout::Feature, skrifa::raw::ReadError>, tag: [u8; 4]) -> Option<String> {
    if !(tag.starts_with(b"ss") || tag.starts_with(b"cv")) {
        return None;
    }
    let id: NameId = match feature.ok()?.feature_params()?.ok()? {
        FeatureParams::StylisticSet(params) => params.ui_name_id(),
        FeatureParams::CharacterVariant(params) => params.feat_ui_label_name_id(),
        FeatureParams::Size(_) => return None,
    };
    font.localized_strings(id).english_or_first().map(|name| name.to_string()).filter(|name| !name.is_empty())
}

/// Whether the face has colour glyphs that draw in colour: COLR, sbix or CBDT. SVG glyphs are not
/// drawn.
pub(crate) fn drawn_in_colour(font: &FontRef) -> bool {
    let colour = read_colour(font);
    colour.colr.is_some() || colour.sbix || colour.cbdt
}

fn read_heights(font: &FontRef) -> Heights {
    let metrics = font.metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default());
    let em = f32::from(metrics.units_per_em);
    let share = |height: Option<f32>| height.filter(|&h| h > 0.0 && em > 0.0).map(|h| h / em);
    Heights { x_height: share(metrics.x_height), cap_height: share(metrics.cap_height) }
}

fn read_colour(font: &FontRef) -> ColourFacts {
    let has = |tag: &[u8; 4]| font.data_for_tag(Tag::new(tag)).is_some();
    ColourFacts {
        colr: font.colr().ok().map(|colr| colr.version()),
        palettes: font.cpal().map_or(0, |cpal| cpal.num_palettes()),
        sbix: has(b"sbix"),
        cbdt: has(b"CBDT") && has(b"CBLC"),
        svg: has(b"SVG "),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use epaint_default_fonts::{HACK_REGULAR, UBUNTU_LIGHT};

    use super::*;

    pub(crate) fn u16s(words: &[u16]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_be_bytes()).collect()
    }

    /// A GSUB with the features `ss01` (named by name id 256) and `cv01` (named by 257), and one
    /// plain `liga`.
    fn gsub() -> Vec<u8> {
        // Header: 1.0, script list at 10, feature list at 12, lookup list at 12 + feature_list.
        let ss_params = u16s(&[0, 256]);
        let cv_params = u16s(&[0, 257, 0, 0, 0, 0, 0]);
        // Feature tables: params offset (from the feature table), no lookups.
        // Layout of the feature list: count, 3 records (6 bytes each), then 3 feature tables
        // (4 bytes each), then the two parameter tables.
        let features_end = 2 + 3 * 6 + 3 * 4;
        let ss_at = features_end;
        let cv_at = ss_at + ss_params.len();
        let mut list = u16s(&[3]);
        for (tag, at) in [(b"ss01", 2 + 18), (b"cv01", 2 + 18 + 4), (b"liga", 2 + 18 + 8)] {
            list.extend_from_slice(tag);
            list.extend(u16s(&[at as u16]));
        }
        list.extend(u16s(&[(ss_at - 20) as u16, 0]));
        list.extend(u16s(&[(cv_at - 24) as u16, 0]));
        list.extend(u16s(&[0, 0]));
        list.extend(ss_params);
        list.extend(cv_params);
        let lookups_at = 12 + list.len();
        let mut table = u16s(&[1, 0, 10, 12, lookups_at as u16]);
        table.extend(u16s(&[0])); // script list: no scripts
        table.extend(list);
        table.extend(u16s(&[0])); // lookup list: no lookups
        table
    }

    /// A name table with one Windows English record per `(id, text)`.
    fn names(records: &[(u16, &str)]) -> Vec<u8> {
        let strings: Vec<Vec<u8>> = records.iter().map(|(_, text)| text.encode_utf16().flat_map(u16::to_be_bytes).collect()).collect();
        let storage = 6 + 12 * records.len();
        let mut table = u16s(&[0, records.len() as u16, storage as u16]);
        let mut at = 0;
        for ((id, _), text) in records.iter().zip(&strings) {
            table.extend(u16s(&[3, 1, 0x409, *id, text.len() as u16, at as u16]));
            at += text.len();
        }
        for text in strings {
            table.extend(text);
        }
        table
    }

    /// `font` with its `replace` tables swapped for the given data, each added when missing.
    pub(crate) fn with_tables(font: &[u8], replace: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
        let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
        for i in 0..count {
            let r = 12 + 16 * i;
            let tag: [u8; 4] = font[r..r + 4].try_into().unwrap();
            let at = u32::from_be_bytes(font[r + 8..r + 12].try_into().unwrap()) as usize;
            let len = u32::from_be_bytes(font[r + 12..r + 16].try_into().unwrap()) as usize;
            tables.push((tag, font[at..at + len].to_vec()));
        }
        for (tag, data) in replace {
            match tables.iter_mut().find(|(t, _)| t == *tag) {
                Some(entry) => entry.1 = data.clone(),
                None => tables.push((**tag, data.clone())),
            }
        }
        tables.sort_by_key(|(tag, _)| *tag);
        let mut out = font[..4].to_vec();
        out.extend(u16s(&[tables.len() as u16, 0, 0, 0]));
        let mut at = 12 + 16 * tables.len();
        for (tag, data) in &tables {
            out.extend_from_slice(tag);
            out.extend(0u32.to_be_bytes());
            out.extend((at as u32).to_be_bytes());
            out.extend((data.len() as u32).to_be_bytes());
            at += data.len().next_multiple_of(4);
        }
        for (_, data) in &tables {
            out.extend_from_slice(data);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        out
    }

    fn named_font() -> Vec<u8> {
        with_tables(HACK_REGULAR, &[(b"GSUB", gsub()), (b"name", names(&[(256, "Single-storey a"), (257, "Slashed zero")]))])
    }

    #[test]
    fn stylistic_sets_and_variants_carry_the_fonts_names() {
        let facts = FaceFacts::read(&named_font(), 0).unwrap();
        let name = |tag: &[u8; 4]| facts.feature(*tag).and_then(|f| f.name.as_deref());
        assert_eq!(name(b"ss01"), Some("Single-storey a"));
        assert_eq!(name(b"cv01"), Some("Slashed zero"));
        assert!(facts.feature(*b"liga").is_some_and(|f| f.name.is_none() && f.gsub && !f.gpos));
        assert!(facts.glyphs > 0 && facts.chars > 0);
    }

    #[test]
    fn a_truncated_gsub_yields_no_features() {
        let mut gsub = gsub();
        gsub.truncate(13);
        let font = with_tables(HACK_REGULAR, &[(b"GSUB", gsub)]);
        let facts = FaceFacts::read(&font, 0).unwrap();
        assert!(facts.features.iter().all(|f| !f.gsub));
        assert!(facts.feature(*b"ss01").is_none());
    }

    #[test]
    fn static_outline_fonts_have_no_axes_or_colour() {
        let facts = FaceFacts::read(UBUNTU_LIGHT, 0).unwrap();
        assert!(facts.axes.is_empty() && facts.instances.is_empty());
        assert!(!facts.colour.any());
    }

    #[test]
    fn hostile_input_does_not_panic() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        assert!(FaceFacts::read(&[], 0).is_none());
        assert!(FaceFacts::read(b"ttcf\0\x01\0\0\xff\xff\xff\xff", 3).is_none());
        let named = named_font();
        for font in [HACK_REGULAR, UBUNTU_LIGHT, &named] {
            for len in (0..font.len()).step_by(font.len() / 97 + 1) {
                FaceFacts::read(&font[..len], 0);
            }
            let limit = font.len().min(2048);
            for _ in 0..400 {
                let mut f = font.to_vec();
                for _ in 0..=next() % 6 {
                    let at = (next() as usize) % limit;
                    f[at] = next() as u8;
                }
                FaceFacts::read(&f, 0);
            }
        }
        // Damage the synthetic tables themselves: they sit after the directory.
        for _ in 0..400 {
            let mut f = named.clone();
            for _ in 0..=next() % 4 {
                let at = (next() as usize) % f.len();
                f[at] = next() as u8;
            }
            FaceFacts::read(&f, 0);
        }
    }

    #[test]
    fn heights_are_shares_of_the_em_with_capitals_over_lowercase() {
        let heights = FaceFacts::read(UBUNTU_LIGHT, 0).expect("a font").heights;
        let (x, cap) = (heights.x_height.expect("an x-height"), heights.cap_height.expect("a cap-height"));
        assert!(0.0 < x && x < cap && cap < 1.0, "{heights:?}");
    }
}
