//! Sample text: the text a family shows, chosen from the scripts it covers, and the preview toolbar's
//! presets.

use craft::i18n::{Direction, base_direction};
use craft_font_library::traits::{SCRIPT_EMOJI, SCRIPT_LATIN, script_codes};

use crate::prefs::LibraryView;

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

/// The right-to-left scripts with a sentence, in the order a family's sample prefers them.
const RTL_SCRIPTS: &[&str] = &["Arab", "Hebr"];

/// The view's choices that change which sentence a family shows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pick<'a> {
    /// Families that cover a right-to-left script show its sentence.
    pub rtl: bool,
    /// An ISO 15924 script code; every family shows that script's sentence. Empty: none chosen.
    pub script: &'a str,
}

impl<'a> Pick<'a> {
    /// What `view` chose.
    pub fn of(view: &'a LibraryView) -> Self {
        Pick { rtl: view.rtl, script: &view.filters.language }
    }
}

/// The scripts the Samples menu offers a sentence for, in the order of its list.
pub const SCRIPTS: [&str; 12] = ["Arab", "Beng", "Cyrl", "Deva", "Grek", "Hang", "Hebr", "Hira", "Hani", "Taml", "Thai", "Zsym"];

/// A sentence in the ISO 15924 script `script`, in any case.
pub fn for_script(script: &str) -> Option<&'static str> {
    BY_SCRIPT.iter().find(|(code, _)| code.eq_ignore_ascii_case(script)).map(|(_, text)| *text)
}

/// The sample of a family that covers the script set `scripts` (bits of
/// `craft_font_library::traits`) and maps the characters `own` (its own-character sample, empty
/// when it has none), when the sample text is `text`: `text` (or the pangram while it is empty)
/// for a family with Latin or whose scripts are not known yet, else a sentence in the first of its
/// scripts there is one for, else `own`, so a sample never comes out as boxes. A script `pick`ed
/// gives its sentence to every family; with `pick.rtl`, a family that covers a right-to-left script
/// gives that script's sentence unless `text` already reads right to left.
pub fn for_family<'a>(text: &'a str, scripts: u128, own: &'a str, pick: Pick<'_>) -> &'a str {
    if let Some(sentence) = for_script(pick.script) {
        return sentence;
    }
    if pick.rtl && base_direction(text) != Some(Direction::Rtl) {
        let covered = script_codes().filter(|(_, bit)| scripts & bit != 0).map(|(code, _)| code);
        if let Some(sentence) = covered.filter(|code| RTL_SCRIPTS.contains(code)).find_map(for_script) {
            return sentence;
        }
    }
    let latin = || if text.is_empty() { PANGRAM } else { text };
    // An emoji font often carries a few ASCII characters, which the Latin sample would draw as boxes.
    if scripts & SCRIPT_EMOJI != 0 {
        return for_script("Zsye").unwrap_or_else(latin);
    }
    if scripts & SCRIPT_LATIN != 0 || (scripts == 0 && own.is_empty()) {
        return latin();
    }
    let sentence = script_codes().filter(|(_, bit)| scripts & bit != 0).find_map(|(code, _)| for_script(code));
    sentence.or_else(|| Some(own).filter(|own| !own.is_empty())).unwrap_or_else(latin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_font_library::traits::{SCRIPT_ARABIC, SCRIPT_CYRILLIC, SCRIPT_GREEK};

    #[test]
    fn the_sample_follows_the_scripts_a_family_covers() {
        let mine = "Hamburgefonstiv";
        assert_eq!(for_family(mine, SCRIPT_LATIN | SCRIPT_CYRILLIC, "", Pick::default()), mine);
        assert_eq!(for_family("", SCRIPT_LATIN, "", Pick::default()), PANGRAM);
        // Not analyzed yet: the user's text.
        assert_eq!(for_family(mine, 0, "", Pick::default()), mine);
        let cyrillic = for_family(mine, SCRIPT_CYRILLIC, "", Pick::default());
        let arabic = for_family(mine, SCRIPT_ARABIC, "", Pick::default());
        assert_ne!(cyrillic, mine);
        assert!(cyrillic.chars().any(|c| ('\u{400}'..='\u{4FF}').contains(&c)));
        assert!(arabic.chars().any(|c| ('\u{600}'..='\u{6FF}').contains(&c)));
        // The first covered script with a sentence: Greek comes before Cyrillic.
        assert!(for_family("", SCRIPT_CYRILLIC | SCRIPT_GREEK, "", Pick::default()).chars().any(|c| ('\u{370}'..='\u{3FF}').contains(&c)));

        // An emoji font with incidental ASCII still gets the emoji sample.
        assert!(for_family(mine, SCRIPT_LATIN | SCRIPT_EMOJI, "", Pick::default()).contains('😀'));

        // A family none of whose scripts has a sentence shows its own characters; Latin still wins.
        assert_eq!(for_family(mine, 0, "ᚠ ᚢ ᚦ", Pick::default()), "ᚠ ᚢ ᚦ");
        assert_eq!(for_family(mine, 1 << 100, "ᚠ ᚢ ᚦ", Pick::default()), "ᚠ ᚢ ᚦ");
        assert_eq!(for_family(mine, 1 << 100, "", Pick::default()), mine);
        assert_eq!(for_family(mine, SCRIPT_LATIN, "ᚠ", Pick::default()), mine);
    }

    #[test]
    fn right_to_left_and_a_chosen_script_pick_the_sentence() {
        let both = SCRIPT_LATIN | SCRIPT_ARABIC;
        let arabic = |text: &str| text.chars().any(|c| ('\u{600}'..='\u{6FF}').contains(&c));
        let rtl = Pick { rtl: true, script: "" };
        // Off, a family with Latin shows the user's text; on, it shows the Arabic sentence.
        assert_eq!(for_family("Hello", both, "", Pick::default()), "Hello");
        assert!(arabic(for_family("Hello", both, "", rtl)));
        assert!(arabic(for_family("", both, "", rtl)));
        // Latin alone has nothing right to left to show; text already right to left stays.
        assert_eq!(for_family("Hello", SCRIPT_LATIN, "", rtl), "Hello");
        assert_eq!(for_family("שלום", both, "", rtl), "שלום");
        // A chosen script sets every family's sample.
        let hebrew = for_family("Hello", SCRIPT_LATIN, "", Pick { rtl: false, script: "hebr" });
        assert!(hebrew.chars().any(|c| ('\u{590}'..='\u{5FF}').contains(&c)));
    }
}
