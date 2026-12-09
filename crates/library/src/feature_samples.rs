//! A short sample per OpenType feature that shows what the feature changes in one face. The
//! sample comes from the face's own tables: the characters whose glyphs the feature's GSUB and
//! GPOS lookups cover, mapped back through the character map. Ligatures give their whole
//! sequences ("fi", "ffl"), contextual rules the sequence they match, kerning its pairs. When the
//! lookups cover glyphs but none a character map can name, a fixed sample per tag stands in, cut
//! to the words the face can draw. A feature whose lookups cover no glyph changes nothing and has
//! no sample.

use std::collections::{HashMap, HashSet};

use skrifa::raw::TableProvider;
use skrifa::raw::tables::gpos::{PairPos, PositionLookup, PositionSubtables, SinglePos};
use skrifa::raw::tables::gsub::{SingleSubst, SubstitutionLookup, SubstitutionSubtables};
use skrifa::raw::tables::layout::{ChainedSequenceContext, ClassDef, CoverageTable, FeatureList, SequenceContext};
use skrifa::{FontRef, MetadataProvider};

/// The most whole sequences (ligatures, pairs, contexts) a sample shows.
const MAX_UNITS: usize = 3;
/// The most characters, spaces included, a sample of sequences has: a sample is drawn twice side
/// by side in a narrow column.
const MAX_CHARS: usize = 8;
/// The most characters a sequence may have to be shown.
const MAX_UNIT_CHARS: usize = 4;
/// The most single characters a sample shows.
const MAX_SINGLES: usize = 5;
/// How many covered glyphs, ligature sets or class pairs one subtable is read for at most, so a
/// large face stays quick to read.
const READ_LIMIT: usize = 512;

/// The samples of `tags` in `font`, in the same order; `None` where the feature's lookups cover no
/// glyph, or neither they nor the fixed table give one the face can draw.
pub(crate) fn samples(font: &FontRef, tags: &[[u8; 4]]) -> Vec<Option<String>> {
    let chars = Chars::of(font);
    let gsub = font.gsub().ok();
    let gpos = font.gpos().ok();
    let gsub_lookups = gsub.as_ref().and_then(|gsub| gsub.lookup_list().ok());
    let gpos_lookups = gpos.as_ref().and_then(|gpos| gpos.lookup_list().ok());
    let gsub_features = gsub.as_ref().and_then(|gsub| gsub.feature_list().ok());
    let gpos_features = gpos.as_ref().and_then(|gpos| gpos.feature_list().ok());
    tags.iter()
        .map(|&tag| {
            let mut found = Found::default();
            if let (Some(features), Some(lookups)) = (&gsub_features, &gsub_lookups) {
                for index in lookup_indices(features, tag) {
                    if let Ok(lookup) = lookups.lookups().get(index) {
                        found.substitution(&chars, &lookup);
                    }
                }
            }
            if let (Some(features), Some(lookups)) = (&gpos_features, &gpos_lookups) {
                for index in lookup_indices(features, tag) {
                    if let Ok(lookup) = lookups.lookups().get(index) {
                        found.position(&chars, &lookup);
                    }
                }
            }
            match found.sample() {
                Some((text, Source::Sequences)) => Some(text),
                // A sample made for the tag reads better than covered characters out of their
                // context, where it holds a character the feature acts on.
                Some((text, Source::Covered)) => {
                    let made = (!open_ended(tag)).then(|| fixed(font, tag)).flatten();
                    Some(made.filter(|made| made.chars().any(|c| found.covered.contains(&c))).unwrap_or(text))
                }
                None if found.glyphs => fixed(font, tag),
                None => None,
            }
        })
        .collect()
}

/// The lookups every record of `tag` in `list` names, in lookup order, each once.
fn lookup_indices(list: &FeatureList, tag: [u8; 4]) -> Vec<usize> {
    let mut indices: Vec<usize> = list
        .feature_records()
        .iter()
        .filter(|record| record.feature_tag().to_be_bytes() == tag)
        .filter_map(|record| record.feature(list.offset_data()).ok())
        .flat_map(|feature| feature.lookup_list_indices().iter().map(|index| usize::from(index.get())).collect::<Vec<_>>())
        .collect();
    indices.sort_unstable();
    indices.dedup();
    indices
}

/// How well a character reads on its own in a sample: lower is better. Basic Latin letters first,
/// then digits, then other ASCII, then Latin letters, then other letters, then the rest.
fn rank(c: char) -> u8 {
    match c {
        'A'..='Z' | 'a'..='z' => 0,
        '0'..='9' => 1,
        c if c.is_ascii_graphic() => 2,
        c if u32::from(c) < 0x250 && c.is_alphanumeric() => 3,
        c if c.is_alphanumeric() => 4,
        _ => 5,
    }
}

/// Whether `c` draws something by itself: not a control, a space, a format or variation
/// character, a combining mark or a private-use code point.
fn drawable(c: char) -> bool {
    let code = u32::from(c);
    !(c.is_control()
        || c.is_whitespace()
        || (0x0300..=0x036F).contains(&code)
        || (0x200B..=0x200F).contains(&code)
        || (0x2028..=0x202E).contains(&code)
        || (0x2060..=0x206F).contains(&code)
        || (0xE000..=0xF8FF).contains(&code)
        || (0xFE00..=0xFE0F).contains(&code)
        || code == 0xFEFF
        || code >= 0xE0000)
}

/// The face's character map read backwards: for each glyph, the best character that maps to it.
struct Chars(HashMap<u32, char>);

impl Chars {
    fn of(font: &FontRef) -> Self {
        let mut map: HashMap<u32, char> = HashMap::new();
        for (code, glyph) in font.charmap().mappings() {
            let Some(c) = char::from_u32(code).filter(|&c| drawable(c)) else { continue };
            let entry = map.entry(glyph.to_u32()).or_insert(c);
            if (rank(c), c) < (rank(*entry), *entry) {
                *entry = c;
            }
        }
        Chars(map)
    }

    fn get(&self, glyph: impl Into<skrifa::GlyphId>) -> Option<char> {
        self.0.get(&glyph.into().to_u32()).copied()
    }

    /// The characters of `coverage`, best first.
    fn all_of(&self, coverage: &CoverageTable) -> Vec<char> {
        let mut found: Vec<char> = coverage.iter().take(READ_LIMIT * 8).filter_map(|glyph| self.get(glyph)).collect();
        found.sort_by_key(|&c| (rank(c), c));
        found.dedup();
        found
    }

    /// The best character of each class of `classes`, by class.
    fn best_by_class(&self, classes: &ClassDef) -> HashMap<u16, char> {
        let mut best: HashMap<u16, char> = HashMap::new();
        for (glyph, class) in classes.iter() {
            let Some(c) = self.get(glyph) else { continue };
            let entry = best.entry(class).or_insert(c);
            if (rank(c), c) < (rank(*entry), *entry) {
                *entry = c;
            }
        }
        best
    }
}

/// What a feature's lookups gave, by kind.
#[derive(Default)]
struct Found {
    /// Whole ligature sequences.
    ligatures: Vec<String>,
    /// Kerning pairs, each with the size of its adjustment.
    pairs: Vec<(String, i32)>,
    /// Sequences a contextual rule matches.
    contexts: Vec<String>,
    /// The best covered characters of each subtable.
    singles: Vec<Vec<char>>,
    /// Every character a coverage names.
    covered: HashSet<char>,
    /// Some coverage names a glyph, mapped by a character or not.
    glyphs: bool,
}

/// Where a sample came from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    /// Whole sequences the face joins or kerns: they show the feature as they stand.
    Sequences,
    /// Contextual sequences or single covered characters: they may not meet the context the feature
    /// needs.
    Covered,
}

impl Found {
    fn substitution(&mut self, chars: &Chars, lookup: &SubstitutionLookup) {
        let Ok(subtables) = lookup.subtables() else { return };
        match subtables {
            SubstitutionSubtables::Single(tables) => {
                for table in tables.iter().flatten() {
                    let coverage = match &table {
                        SingleSubst::Format1(table) => table.coverage(),
                        SingleSubst::Format2(table) => table.coverage(),
                    };
                    self.cover(chars, coverage.ok());
                }
            }
            SubstitutionSubtables::Multiple(tables) => tables.iter().flatten().for_each(|table| self.cover(chars, table.coverage().ok())),
            SubstitutionSubtables::Alternate(tables) => tables.iter().flatten().for_each(|table| self.cover(chars, table.coverage().ok())),
            SubstitutionSubtables::Reverse(tables) => tables.iter().flatten().for_each(|table| self.cover(chars, table.coverage().ok())),
            SubstitutionSubtables::Ligature(tables) => {
                for table in tables.iter().flatten() {
                    let Ok(coverage) = table.coverage() else { continue };
                    self.glyphs |= coverage.iter().next().is_some();
                    for (first, set) in coverage.iter().zip(table.ligature_sets().iter()).take(READ_LIMIT) {
                        let (Some(first), Ok(set)) = (chars.get(first), set) else { continue };
                        for ligature in set.ligatures().iter().flatten() {
                            let rest: Option<String> = ligature.component_glyph_ids().iter().map(|glyph| chars.get(glyph.get())).collect();
                            if let Some(rest) = rest.filter(|rest| rest.chars().count() < MAX_UNIT_CHARS) {
                                self.ligatures.push(format!("{first}{rest}"));
                            }
                        }
                    }
                }
            }
            SubstitutionSubtables::Contextual(tables) => tables.iter().flatten().for_each(|table| self.context(chars, &table)),
            SubstitutionSubtables::ChainContextual(tables) => tables.iter().flatten().for_each(|table| self.chain(chars, &table)),
            SubstitutionSubtables::EmptyExtension => {}
        }
    }

    fn position(&mut self, chars: &Chars, lookup: &PositionLookup) {
        let Ok(subtables) = lookup.subtables() else { return };
        match subtables {
            PositionSubtables::Single(tables) => {
                for table in tables.iter().flatten() {
                    let coverage = match &table {
                        SinglePos::Format1(table) => table.coverage(),
                        SinglePos::Format2(table) => table.coverage(),
                    };
                    self.cover(chars, coverage.ok());
                }
            }
            PositionSubtables::Pair(tables) => tables.iter().flatten().for_each(|table| self.pair(chars, &table)),
            PositionSubtables::Contextual(tables) => tables.iter().flatten().for_each(|table| self.context(chars, &table)),
            PositionSubtables::ChainContextual(tables) => tables.iter().flatten().for_each(|table| self.chain(chars, &table)),
            _ => {}
        }
    }

    fn cover(&mut self, chars: &Chars, coverage: Option<CoverageTable>) {
        self.glyphs |= coverage.as_ref().is_some_and(|coverage| coverage.iter().next().is_some());
        let mut all = coverage.map(|coverage| chars.all_of(&coverage)).unwrap_or_default();
        self.covered.extend(all.iter().copied());
        all.truncate(MAX_SINGLES);
        if !all.is_empty() {
            self.singles.push(all);
        }
    }

    /// A sequence of the best character of each of `coverages`, when each has one.
    fn sequence<'a>(&mut self, chars: &Chars, coverages: impl Iterator<Item = Option<CoverageTable<'a>>>) -> Option<String> {
        let mut text = String::new();
        for coverage in coverages {
            let coverage = coverage?;
            self.glyphs |= coverage.iter().next().is_some();
            let all = chars.all_of(&coverage);
            text.push(*all.first()?);
            self.covered.extend(all);
        }
        Some(text).filter(|text| (1..=MAX_UNIT_CHARS).contains(&text.chars().count()))
    }

    fn context(&mut self, chars: &Chars, table: &SequenceContext) {
        match table {
            SequenceContext::Format1(table) => self.cover(chars, table.coverage().ok()),
            SequenceContext::Format2(table) => self.cover(chars, table.coverage().ok()),
            SequenceContext::Format3(table) => {
                if let Some(text) = self.sequence(chars, table.coverages().iter().map(Result::ok)) {
                    self.contexts.push(text);
                }
            }
        }
    }

    fn chain(&mut self, chars: &Chars, table: &ChainedSequenceContext) {
        match table {
            ChainedSequenceContext::Format1(table) => self.cover(chars, table.coverage().ok()),
            ChainedSequenceContext::Format2(table) => self.cover(chars, table.coverage().ok()),
            ChainedSequenceContext::Format3(table) => {
                // The backtrack coverages run from the input outward.
                let backtrack: Vec<_> = table.backtrack_coverages().iter().map(Result::ok).collect();
                let all = backtrack
                    .into_iter()
                    .rev()
                    .chain(table.input_coverages().iter().map(Result::ok))
                    .chain(table.lookahead_coverages().iter().map(Result::ok));
                if let Some(text) = self.sequence(chars, all) {
                    self.contexts.push(text);
                }
            }
        }
    }

    fn pair(&mut self, chars: &Chars, table: &PairPos) {
        match table {
            PairPos::Format1(table) => {
                let Ok(coverage) = table.coverage() else { return };
                self.glyphs |= coverage.iter().next().is_some();
                for (first, set) in coverage.iter().zip(table.pair_sets().iter()).take(READ_LIMIT) {
                    let (Some(first), Ok(set)) = (chars.get(first), set) else { continue };
                    for record in set.pair_value_records().iter().flatten().take(READ_LIMIT) {
                        let shift = adjustment(record.value_record1());
                        if let Some(second) = chars.get(record.second_glyph()).filter(|_| shift != 0) {
                            self.pairs.push((format!("{first}{second}"), shift));
                        }
                    }
                }
            }
            PairPos::Format2(table) => {
                self.glyphs |= table.coverage().is_ok_and(|coverage| coverage.iter().next().is_some());
                let (Ok(first), Ok(second)) = (table.class_def1(), table.class_def2()) else { return };
                let (first, second) = (chars.best_by_class(&first), chars.best_by_class(&second));
                for (class1, record) in table.class1_records().iter().enumerate().take(READ_LIMIT) {
                    let (Some(a), Ok(record)) = (u16::try_from(class1).ok().and_then(|class| first.get(&class)), record) else { continue };
                    for (class2, value) in record.class2_records().iter().enumerate().take(READ_LIMIT) {
                        let Ok(value) = value else { continue };
                        let shift = adjustment(value.value_record1());
                        let b = u16::try_from(class2).ok().filter(|&class| class != 0).and_then(|class| second.get(&class));
                        if let Some(b) = b.filter(|_| shift != 0) {
                            self.pairs.push((format!("{a}{b}"), shift));
                        }
                    }
                }
            }
        }
    }

    /// The sample: whole ligatures, else kerning pairs, else contextual sequences, else single
    /// characters.
    fn sample(&mut self) -> Option<(String, Source)> {
        let (units, source) = if !self.ligatures.is_empty() {
            (best_units(std::mem::take(&mut self.ligatures)), Source::Sequences)
        } else if !self.pairs.is_empty() {
            // The pairs whose adjustment shows most.
            self.pairs.sort_by_key(|(text, shift)| (text.chars().map(rank).max(), -shift.abs()));
            (best_units(self.pairs.drain(..).map(|(text, _)| text).collect()), Source::Sequences)
        } else {
            (best_units(std::mem::take(&mut self.contexts)), Source::Covered)
        };
        if !units.is_empty() {
            return Some((units.join(" "), source));
        }
        let lists = self.singles.len();
        if lists == 0 {
            return None;
        }
        let each = MAX_SINGLES.div_ceil(lists).max(2);
        let mut text: Vec<char> = Vec::new();
        for c in self.singles.iter().flat_map(|list| list.iter().take(each)) {
            if !text.contains(c) && text.len() < MAX_SINGLES {
                text.push(*c);
            }
        }
        Some((text.into_iter().collect(), Source::Covered))
    }
}

/// The horizontal adjustment of a value record, in font units.
fn adjustment(value: &skrifa::raw::tables::gpos::ValueRecord) -> i32 {
    i32::from(value.x_advance().unwrap_or(0)) + i32::from(value.x_placement().unwrap_or(0))
}

/// The best of `units`, at most `MAX_UNITS` and `MAX_CHARS` joined: the most readable
/// characters, then the shortest. A stable sort keeps an earlier order among equals.
fn best_units(mut units: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    units.retain(|unit| seen.insert(unit.clone()));
    units.sort_by_key(|unit| (unit.chars().map(rank).max(), unit.chars().count()));
    let mut kept: Vec<String> = Vec::new();
    let mut chars = 0;
    for unit in units.into_iter().take(MAX_UNITS) {
        let more = unit.chars().count() + usize::from(!kept.is_empty());
        if !kept.is_empty() && chars + more > MAX_CHARS {
            break;
        }
        chars += more;
        kept.push(unit);
    }
    kept
}

/// The fixed sample for `tag`, cut to the words `font` has every character of.
fn fixed(font: &FontRef, tag: [u8; 4]) -> Option<String> {
    let text = fixed_text(tag)?;
    let charmap = font.charmap();
    let words: Vec<&str> = text.split(' ').filter(|word| word.chars().all(|c| charmap.map(c).is_some())).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Whether `tag` changes characters each face chooses (stylistic sets, character variants,
/// alternates): a fixed sample would show mostly unchanged characters, so the covered ones show.
fn open_ended(tag: [u8; 4]) -> bool {
    let numbered = |prefix: &[u8; 2]| tag.starts_with(prefix) && tag[2..].iter().all(u8::is_ascii_digit);
    numbered(b"ss") || numbered(b"cv") || matches!(&tag, b"salt" | b"swsh" | b"cswh" | b"hist" | b"nalt" | b"aalt")
}

/// A sample that shows `tag` in most Latin faces that have it.
fn fixed_text(tag: [u8; 4]) -> Option<&'static str> {
    let numbered = |prefix: &[u8; 2]| tag.starts_with(prefix) && tag[2..].iter().all(u8::is_ascii_digit);
    Some(match &tag {
        b"liga" | b"clig" => "fi fl ffi",
        b"dlig" | b"hlig" => "ct st sp",
        b"calt" => "Hamburg",
        b"frac" => "1/2 3/4",
        b"lnum" | b"onum" => "0123456",
        b"pnum" | b"tnum" => "1100",
        b"zero" => "0",
        b"smcp" => "Small",
        b"c2sc" | b"pcap" | b"c2pc" | b"titl" => "ABC",
        b"case" => "(H-[E])",
        b"sups" | b"subs" => "H2O x2",
        b"ordn" => "1a 2o",
        b"salt" | b"swsh" | b"cswh" | b"hist" | b"nalt" => "AQRaey",
        b"kern" => "AV To",
        _ if numbered(b"ss") || numbered(b"cv") => "aegy QR",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use epaint_default_fonts::{HACK_REGULAR, UBUNTU_LIGHT};
    use skrifa::MetadataProvider;

    use super::*;
    use crate::facts::FaceFacts;
    use crate::facts::tests::{u16s, with_tables};

    fn sample(data: &[u8], tag: &[u8; 4]) -> Option<String> {
        FaceFacts::read(data, 0).and_then(|facts| facts.feature(*tag).and_then(|feature| feature.sample.clone()))
    }

    #[test]
    fn ligatures_and_fractions_show_the_sequences_the_font_joins() {
        let font = FontRef::new(UBUNTU_LIGHT).unwrap();
        let charmap = font.charmap();
        for tag in [b"liga", b"frac"] {
            let text = sample(UBUNTU_LIGHT, tag).unwrap_or_else(|| panic!("a {tag:?} sample"));
            assert!(text.chars().filter(|c| *c != ' ').all(|c| charmap.map(c).is_some()), "{text}");
            // Each word is a sequence the ligature lookups join, not single characters.
            assert!(text.split(' ').all(|word| word.chars().count() > 1), "{tag:?}: {text}");
        }
        assert!(sample(UBUNTU_LIGHT, b"liga").unwrap().split(' ').all(|word| word.starts_with('f')));
    }

    /// A GSUB whose `ss01` replaces the glyph of `from` by that of `to`, and whose `liga` has no
    /// lookups.
    fn substituting(from: u16, to: u16) -> Vec<u8> {
        // Feature list: 2 records, then `ss01` (one lookup) and `liga` (none).
        let mut list = u16s(&[2]);
        list.extend_from_slice(b"liga");
        list.extend(u16s(&[2 + 12]));
        list.extend_from_slice(b"ss01");
        list.extend(u16s(&[2 + 12 + 4]));
        list.extend(u16s(&[0, 0])); // liga: no params, no lookups
        list.extend(u16s(&[0, 1, 0])); // ss01: no params, lookup 0
        // Lookup list: one single substitution (format 2) with a format 1 coverage.
        let subst = {
            let mut table = u16s(&[2, 8, 1, to]);
            table.extend(u16s(&[1, 1, from]));
            table
        };
        let mut lookups = u16s(&[1, 4, 1, 0, 1, 8]);
        lookups.extend(subst);
        let lookups_at = 12 + list.len();
        let mut table = u16s(&[1, 0, 10, 12, lookups_at as u16]);
        table.extend(u16s(&[0]));
        table.extend(list);
        table.extend(lookups);
        table
    }

    #[test]
    fn a_feature_samples_what_its_lookups_cover_and_one_without_lookups_has_none() {
        let font = FontRef::new(HACK_REGULAR).unwrap();
        let glyph = |c: char| u16::try_from(font.charmap().map(c).unwrap().to_u32()).unwrap();
        let data = with_tables(HACK_REGULAR, &[(b"GSUB", substituting(glyph('Q'), glyph('R')))]);
        assert_eq!(sample(&data, b"ss01").as_deref(), Some("Q"));
        // `liga` has no lookups: it changes nothing, so it has no sample.
        let facts = FaceFacts::read(&data, 0).expect("facts");
        assert!(facts.feature(*b"liga").is_some_and(|liga| liga.sample.is_none()));
        // A lookup on a glyph no character maps (glyph 0, the missing glyph) falls back to the
        // fixed sample.
        let data = with_tables(HACK_REGULAR, &[(b"GSUB", substituting(0, glyph('R')))]);
        assert_eq!(sample(&data, b"ss01").as_deref(), fixed_text(*b"ss01"));
    }

    #[test]
    fn a_fixed_sample_keeps_only_the_words_the_face_can_draw() {
        let font = FontRef::new(HACK_REGULAR).unwrap();
        assert_eq!(fixed(&font, *b"onum").as_deref(), fixed_text(*b"onum"));
        assert!(fixed(&font, *b"rand").is_none());
    }
}
