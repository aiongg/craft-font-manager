//! Unicode character names, for the Glyphs tab's card, cell tooltips and search.
//!
//! The names come from `data/unicode-names.txt.gz`, written by `data/make_unicode_names.py`. The
//! file is read the first time a name is asked for.

use std::io::Read as _;
use std::sync::OnceLock;

use flate2::read::GzDecoder;

const DATA: &[u8] = include_bytes!("../data/unicode-names.txt.gz");

/// The names, in code point order.
struct Names {
    /// The decoded file: one `XXXX NAME` or `XXXX..YYYY PREFIX*` line per entry.
    text: String,
    /// The start of each line, with its first code point.
    lines: Vec<(u32, u32)>,
}

fn names() -> &'static Names {
    static NAMES: OnceLock<Names> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut text = String::new();
        // A damaged file leaves the tab without names, not without glyphs.
        if GzDecoder::new(DATA).read_to_string(&mut text).is_err() {
            text.clear();
        }
        let mut lines = Vec::new();
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let hex = line.split([' ', '.']).next().unwrap_or("");
            if let Ok(first) = u32::from_str_radix(hex, 16) {
                lines.push((first, at as u32));
            }
            at += line.len();
        }
        Names { text, lines }
    })
}

/// The Unicode name of `c`; none for a character without one (controls, private use, unassigned).
pub fn name_of(c: char) -> Option<String> {
    let code = u32::from(c);
    if let Some(name) = hangul_syllable(code) {
        return Some(name);
    }
    let names = names();
    let at = names.lines.partition_point(|(first, _)| *first <= code).checked_sub(1)?;
    let start = names.lines[at].1 as usize;
    let line = names.text[start..].lines().next()?;
    let (span, name) = line.split_once(' ')?;
    match span.split_once("..") {
        Some((_, last)) => {
            let last = u32::from_str_radix(last, 16).ok()?;
            (code <= last).then(|| name.replace('*', &format!("{code:04X}")))
        }
        None => (u32::from_str_radix(span, 16).ok()? == code).then(|| name.to_owned()),
    }
}

/// Whether `query`'s words are all words of the name of `c`, ignoring case. `words` are lower case.
pub fn matches(c: char, words: &[String]) -> bool {
    let Some(name) = name_of(c) else { return false };
    let name = name.to_lowercase();
    words.iter().all(|word| name.split(|ch: char| !ch.is_alphanumeric()).any(|have| have == word))
}

/// The words of a search query, lower case.
pub fn query_words(query: &str) -> Vec<String> {
    query.to_lowercase().split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_owned).collect()
}

/// The name of a precomposed Hangul syllable, made from its Jamo as the Unicode standard says.
fn hangul_syllable(code: u32) -> Option<String> {
    const LEADS: [&str; 19] = ["G", "GG", "N", "D", "DD", "R", "M", "B", "BB", "S", "SS", "", "J", "JJ", "C", "K", "T", "P", "H"];
    const VOWELS: [&str; 21] =
        ["A", "AE", "YA", "YAE", "EO", "E", "YEO", "YE", "O", "WA", "WAE", "OE", "YO", "U", "WEO", "WE", "WI", "YU", "EU", "YI", "I"];
    const TAILS: [&str; 28] = [
        "", "G", "GG", "GS", "N", "NJ", "NH", "D", "L", "LG", "LM", "LB", "LS", "LT", "LP", "LH", "M", "B", "BS", "S", "SS", "NG", "J", "C", "K",
        "T", "P", "H",
    ];
    const FIRST: u32 = 0xAC00;
    const LAST: u32 = 0xD7A3;
    if !(FIRST..=LAST).contains(&code) {
        return None;
    }
    let index = code - FIRST;
    let (lead, vowel, tail) = (index / (21 * 28), index % (21 * 28) / 28, index % 28);
    Some(format!("HANGUL SYLLABLE {}{}{}", LEADS[lead as usize], VOWELS[vowel as usize], TAILS[tail as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_the_table_ranges_and_hangul() {
        assert_eq!(name_of('&').as_deref(), Some("AMPERSAND"));
        assert_eq!(name_of('á').as_deref(), Some("LATIN SMALL LETTER A WITH ACUTE"));
        assert_eq!(name_of('中').as_deref(), Some("CJK UNIFIED IDEOGRAPH-4E2D"));
        assert_eq!(name_of('한').as_deref(), Some("HANGUL SYLLABLE HAN"));
        assert_eq!(name_of('\u{0}'), None);
        assert_eq!(name_of('\u{E000}'), None);
    }
}
