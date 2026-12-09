//! What each OpenType feature does and what it is for, in plain words, for the Features tab's
//! about card. Stylistic sets and character variants share a description; a tag with none of its
//! own gets a generic one.

use craft::ui::runtime::env::Label;

use super::features_ui::{set_number, variant_number};
use super::preview::Tag;
use crate::words::LibraryWords;

/// What `tag` does, and what it is for.
pub fn about(words: &LibraryWords, tag: Tag) -> (Label, Label) {
    if set_number(tag).is_some() {
        return (words.fa_set.clone(), words.fu_set.clone());
    }
    if variant_number(tag).is_some() {
        return (words.fa_variant.clone(), words.fu_variant.clone());
    }
    let (does, for_what) = match &tag {
        b"lnum" => (&words.fa_lnum, &words.fu_lnum),
        b"onum" => (&words.fa_onum, &words.fu_onum),
        b"pnum" => (&words.fa_pnum, &words.fu_pnum),
        b"tnum" => (&words.fa_tnum, &words.fu_tnum),
        b"zero" => (&words.fa_zero, &words.fu_zero),
        b"frac" => (&words.fa_frac, &words.fu_frac),
        b"numr" => (&words.fa_numr, &words.fu_numr),
        b"dnom" => (&words.fa_dnom, &words.fu_dnom),
        b"sinf" => (&words.fa_sinf, &words.fu_sinf),
        b"sups" => (&words.fa_sups, &words.fu_sups),
        b"subs" => (&words.fa_subs, &words.fu_subs),
        b"ordn" => (&words.fa_ordn, &words.fu_ordn),
        b"smcp" => (&words.fa_smcp, &words.fu_smcp),
        b"c2sc" => (&words.fa_c2sc, &words.fu_c2sc),
        b"pcap" => (&words.fa_pcap, &words.fu_pcap),
        b"c2pc" => (&words.fa_c2pc, &words.fu_c2pc),
        b"case" => (&words.fa_case, &words.fu_case),
        b"titl" => (&words.fa_titl, &words.fu_titl),
        b"liga" => (&words.fa_liga, &words.fu_liga),
        b"clig" => (&words.fa_clig, &words.fu_clig),
        b"dlig" => (&words.fa_dlig, &words.fu_dlig),
        b"hlig" => (&words.fa_hlig, &words.fu_hlig),
        b"calt" => (&words.fa_calt, &words.fu_calt),
        b"salt" => (&words.fa_salt, &words.fu_salt),
        b"swsh" => (&words.fa_swsh, &words.fu_swsh),
        b"cswh" => (&words.fa_cswh, &words.fu_cswh),
        b"hist" => (&words.fa_hist, &words.fu_hist),
        b"nalt" => (&words.fa_nalt, &words.fu_nalt),
        b"kern" => (&words.fa_kern, &words.fu_kern),
        _ => (&words.fa_unknown, &words.fu_unknown),
    };
    (does.clone(), for_what.clone())
}
