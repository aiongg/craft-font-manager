//! Sample text: the text a family shows, chosen from the scripts it covers, and the toolbar's
//! presets.

use craft_font_library::traits::{SCRIPT_EMOJI, SCRIPT_LATIN, script_codes};

/// The English pangram, the sample for Latin.
pub const PANGRAM: &str = "The quick brown fox jumps over the lazy dog";
/// The Latin alphabet, both cases.
pub const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz";
/// Digits and common symbols.
pub const NUMERALS: &str = "0123456789 & ? ! @ # % ( ) [ ] { } $ € £ ¥";

/// Sentences by ISO 15924 script, for families without Latin.
const BY_SCRIPT: &[(&str, &str)] = &[
    ("Arab", "صف خلق خود كمثل الشمس إذ بزغت يحظى الضجيع بها نجلاء معطار"),
    ("Beng", "সমস্ত মানুষ স্বাধীনভাবে সমান মর্যাদা এবং অধিকার নিয়ে জন্মগ্রহণ করে"),
    ("Cyrl", "Съешь же ещё этих мягких французских булок, да выпей чаю"),
    ("Deva", "सभी मनुष्यों को गौरव और अधिकारों के मामले में जन्मजात स्वतन्त्रता प्राप्त है"),
    ("Grek", "Ξεσκεπάζω την ψυχοφθόρα βδελυγμία"),
    ("Hang", "다람쥐 헌 쳇바퀴에 타고파"),
    ("Hebr", "דג סקרן שט בים מאוכזב ולפתע מצא חברה"),
    ("Hira", "いろはにほへと ちりぬるを 色は匂へど 散りぬるを"),
    ("Kana", "いろはにほへと ちりぬるを 色は匂へど 散りぬるを"),
    ("Hani", "天地玄黄，宇宙洪荒。日月盈昃，辰宿列张。"),
    ("Taml", "மனிதப் பிறவியினர் சகலரும் சுதந்திரமாகவே பிறக்கின்றனர்"),
    ("Thai", "เป็นมนุษย์สุดประเสริฐเลิศคุณค่า"),
    ("Zsym", "← ↑ → ↓ ★ ☆ ✓ ✗ ♠ ♣ ♥ ♦"),
    ("Zmth", "∑ ∏ ∫ √ ∞ ≤ ≥ ≠ ± × ÷ ∂"),
    ("Zsye", "😀 👍 ❤ 🌍 🎉 🍕"),
];

/// A few letters by ISO 15924 script, for a tile: the start of the script's sentence, or letter
/// pairs where the script has cases.
const SHORT_BY_SCRIPT: &[(&str, &str)] = &[
    ("Arab", "صف خلق"),
    ("Beng", "সমস্ত"),
    ("Cyrl", "Аа Бб"),
    ("Deva", "सभी"),
    ("Grek", "Αα Ββ"),
    ("Hang", "다람쥐"),
    ("Hebr", "דג סקרן"),
    ("Hira", "いろは"),
    ("Kana", "いろは"),
    ("Hani", "天地玄黄"),
    ("Taml", "மனிதப்"),
    ("Thai", "มนุษย์"),
    ("Zsym", "← ★ ✓"),
    ("Zmth", "∑ ∫ √"),
    ("Zsye", "😀 👍"),
];

/// The Latin sample of a tile for the pangram and the alphabet.
const SHORT_LATIN: &str = "Aa Bb";
/// The tile sample for the numerals.
const SHORT_NUMERALS: &str = "0123";
/// The most characters of the user's own text a tile shows, in whole words.
const SHORT_CHARS: usize = 8;

/// A sentence in the ISO 15924 script `script`.
fn for_script(script: &str) -> Option<&'static str> {
    BY_SCRIPT.iter().find(|(code, _)| *code == script).map(|(_, text)| *text)
}

/// The sample of a family that covers the script set `scripts` (bits of
/// `craft_font_library::traits`), when the sample text is `text`: `text` (or the pangram while it
/// is empty) for a family with Latin or whose scripts are not known yet, else a sentence in the
/// first of its scripts there is one for, so a sample never comes out as boxes.
pub fn for_family(text: &str, scripts: u128) -> &str {
    let latin = || if text.is_empty() { PANGRAM } else { text };
    // An emoji font often carries a few ASCII characters, which the Latin sample would draw as boxes.
    if scripts & SCRIPT_EMOJI != 0 {
        return for_script("Zsye").unwrap_or_else(latin);
    }
    if scripts == 0 || scripts & SCRIPT_LATIN != 0 {
        return latin();
    }
    script_codes().filter(|(_, bit)| scripts & bit != 0).find_map(|(code, _)| for_script(code)).unwrap_or_else(latin)
}

/// The short sample of a family's tile, as [`for_family`] picks the sentence: a few letters of
/// the same script, or the first words of the user's own text, so the sample fits a tile at its
/// size without being cut.
pub fn short_for_family(text: &str, scripts: u128) -> &str {
    if scripts & SCRIPT_EMOJI != 0 {
        return SHORT_BY_SCRIPT.iter().find(|(code, _)| *code == "Zsye").map_or(SHORT_LATIN, |(_, text)| text);
    }
    if scripts == 0 || scripts & SCRIPT_LATIN != 0 {
        return match text {
            "" | PANGRAM | ALPHABET => SHORT_LATIN,
            NUMERALS => SHORT_NUMERALS,
            own => first_words(own),
        };
    }
    script_codes()
        .filter(|(_, bit)| scripts & bit != 0)
        .find_map(|(code, _)| SHORT_BY_SCRIPT.iter().find(|(have, _)| *have == code).map(|(_, text)| *text))
        .unwrap_or(SHORT_LATIN)
}

/// The words at the start of `text` that hold at most [`SHORT_CHARS`] characters, and at least
/// its first word.
fn first_words(text: &str) -> &str {
    let text = text.trim();
    let fits = |end: usize| text[..end].chars().count() <= SHORT_CHARS;
    if fits(text.len()) {
        return text;
    }
    let mut breaks = text.char_indices().filter(|(_, c)| c.is_whitespace()).map(|(at, _)| at);
    let first = breaks.next().unwrap_or(text.len());
    let end = breaks.take_while(|&at| fits(at)).last().unwrap_or(first);
    text[..end].trim_end()
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_font_library::traits::{SCRIPT_ARABIC, SCRIPT_CYRILLIC, SCRIPT_GREEK};

    #[test]
    fn the_sample_follows_the_scripts_a_family_covers() {
        let mine = "Hamburgefonstiv";
        assert_eq!(for_family(mine, SCRIPT_LATIN | SCRIPT_CYRILLIC), mine);
        assert_eq!(for_family("", SCRIPT_LATIN), PANGRAM);
        // Not analyzed yet: the user's text.
        assert_eq!(for_family(mine, 0), mine);
        let cyrillic = for_family(mine, SCRIPT_CYRILLIC);
        let arabic = for_family(mine, SCRIPT_ARABIC);
        assert_ne!(cyrillic, mine);
        assert!(cyrillic.chars().any(|c| ('\u{400}'..='\u{4FF}').contains(&c)));
        assert!(arabic.chars().any(|c| ('\u{600}'..='\u{6FF}').contains(&c)));
        // The first covered script with a sentence: Greek comes before Cyrillic.
        assert!(for_family("", SCRIPT_CYRILLIC | SCRIPT_GREEK).chars().any(|c| ('\u{370}'..='\u{3FF}').contains(&c)));

        // An emoji font with incidental ASCII still gets the emoji sample.
        assert!(for_family(mine, SCRIPT_LATIN | SCRIPT_EMOJI).contains('😀'));
        assert!(short_for_family(mine, SCRIPT_LATIN | SCRIPT_EMOJI).contains('😀'));

        // A tile's sample is shorter, in the same script, and never cut inside a word.
        for (text, scripts) in [("", SCRIPT_LATIN), (PANGRAM, SCRIPT_LATIN), ("", SCRIPT_ARABIC), ("", SCRIPT_CYRILLIC), (mine, 0)] {
            let short = short_for_family(text, scripts);
            assert!(short.chars().count() < for_family(text, scripts).chars().count() || short == mine, "{short}");
            assert!(!short.contains('…'));
        }
        assert!(short_for_family("", SCRIPT_ARABIC).chars().all(|c| c == ' ' || ('\u{600}'..='\u{6FF}').contains(&c)));
        assert_eq!(short_for_family("Sphinx of black quartz", SCRIPT_LATIN), "Sphinx");
        assert_eq!(short_for_family("Aa Bb Cc Dd", SCRIPT_LATIN), "Aa Bb Cc");
        assert_eq!(short_for_family("Hamburgefonstiv sample", SCRIPT_LATIN), "Hamburgefonstiv");
    }
}
