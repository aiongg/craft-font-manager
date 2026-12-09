//! The characters a face maps, kept as merged code point ranges, and the characters of a sample
//! text that judge whether a family can show it.

use serde::{Deserialize, Serialize};

/// The code points a face's `cmap` maps to a glyph other than `.notdef`, as sorted, merged,
/// inclusive ranges.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coverage(Box<[(u32, u32)]>);

impl Coverage {
    /// The coverage of `code_points`, in any order, repeats allowed.
    pub fn from_code_points(code_points: impl IntoIterator<Item = u32>) -> Coverage {
        let mut all: Vec<u32> = code_points.into_iter().collect();
        all.sort_unstable();
        all.dedup();
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        for c in all {
            match ranges.last_mut() {
                Some(last) if last.1.checked_add(1) == Some(c) => last.1 = c,
                _ => ranges.push((c, c)),
            }
        }
        Coverage(ranges.into_boxed_slice())
    }

    /// Whether the face maps `c`.
    pub fn contains(&self, c: char) -> bool {
        let c = u32::from(c);
        let at = self.0.partition_point(|range| range.1 < c);
        self.0.get(at).is_some_and(|range| range.0 <= c)
    }

    /// Whether nothing is known to be mapped.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many of `chars` the face does not map.
    pub fn missing(&self, chars: &[char]) -> usize {
        chars.iter().filter(|c| !self.contains(**c)).count()
    }
}

/// Whether `c` is left out when a text's characters judge a family: spaces, controls, format
/// characters and common punctuation, which say nothing about the script a text is in.
pub fn ignored(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || c.is_ascii_punctuation()
        || matches!(
            c,
            '\u{A1}' | '\u{A7}' | '\u{AB}' | '\u{AD}' | '\u{B6}' | '\u{B7}' | '\u{BB}' | '\u{BF}'
                // General Punctuation: dashes, quotes, ellipsis, zero-width and direction marks.
                | '\u{2000}'..='\u{206F}'
                // CJK Symbols and Punctuation.
                | '\u{3000}'..='\u{303F}'
                // Variation selectors and the byte order mark.
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                // Fullwidth punctuation.
                | '\u{FF01}'..='\u{FF0F}'
                | '\u{FF1A}'..='\u{FF20}'
                | '\u{FF3B}'..='\u{FF40}'
                | '\u{FF5B}'..='\u{FF65}'
                | '\u{E0100}'..='\u{E01EF}'
        )
}

/// The distinct characters of `text` that judge whether a family can show it ([`ignored`] ones
/// left out), sorted.
pub fn text_chars(text: &str) -> Vec<char> {
    let mut chars: Vec<char> = text.chars().filter(|c| !ignored(*c)).collect();
    chars.sort_unstable();
    chars.dedup();
    chars
}

/// Whether a family missing `missing` of a text's `distinct` characters can show it: it draws at
/// least half of them, or, with `every`, all of them.
pub fn can_show(missing: usize, distinct: usize, every: bool) -> bool {
    if every { missing == 0 } else { 2 * (distinct - missing.min(distinct)) >= distinct }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_merge_and_answer_membership() {
        let coverage = Coverage::from_code_points([0x43, 0x41, 0x42, 0x42, 0x3042, 0x10FFFF]);
        assert_eq!(coverage.0.len(), 3);
        for c in ['A', 'B', 'C', 'あ', '\u{10FFFF}'] {
            assert!(coverage.contains(c), "{c}");
        }
        for c in ['@', 'D', 'い'] {
            assert!(!coverage.contains(c), "{c}");
        }
        assert_eq!(text_chars("Hello, world! «Hé»"), vec!['H', 'd', 'e', 'l', 'o', 'r', 'w', 'é']);
        assert_eq!(text_chars("いろは、いろは。"), vec!['い', 'は', 'ろ']);
    }
}
