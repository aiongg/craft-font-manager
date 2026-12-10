//! What each OpenType feature does and what it is for, in plain words, for the Features tab's
//! about card. Stylistic sets, character variants and the East Asian forms each share a
//! description; a tag with none of its own gets a generic one.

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
        b"aalt" => (&words.fa_aalt, &words.fu_aalt),
        b"afrc" => (&words.fa_afrc, &words.fu_afrc),
        b"cpsp" => (&words.fa_cpsp, &words.fu_cpsp),
        b"dtls" => (&words.fa_dtls, &words.fu_dtls),
        b"falt" => (&words.fa_falt, &words.fu_falt),
        b"flac" => (&words.fa_flac, &words.fu_flac),
        b"ital" => (&words.fa_ital, &words.fu_ital),
        b"jalt" => (&words.fa_jalt, &words.fu_jalt),
        b"lfbd" | b"rtbd" | b"opbd" => (&words.fa_opbd, &words.fu_opbd),
        b"mgrk" => (&words.fa_mgrk, &words.fu_mgrk),
        b"ornm" => (&words.fa_ornm, &words.fu_ornm),
        b"rand" => (&words.fa_rand, &words.fu_rand),
        b"ssty" => (&words.fa_ssty, &words.fu_ssty),
        b"unic" => (&words.fa_unic, &words.fu_unic),
        // The widths, spacing, vertical forms and character standards of Chinese, Japanese and
        // Korean typesetting share a description.
        b"apkn" | b"chws" | b"cpct" | b"expt" | b"fwid" | b"halt" | b"hkna" | b"hngl" | b"hojo" | b"hwid" | b"jp78" | b"jp83" | b"jp90" | b"jp04"
        | b"nlck" | b"palt" | b"pkna" | b"pwid" | b"qwid" | b"ruby" | b"smpl" | b"tnam" | b"trad" | b"twid" | b"valt" | b"vapk" | b"vchw"
        | b"vert" | b"vhal" | b"vkna" | b"vkrn" | b"vpal" | b"vrt2" | b"vrtr" => (&words.fa_east_asian, &words.fu_east_asian),
        _ => (&words.fa_unknown, &words.fu_unknown),
    };
    (does.clone(), for_what.clone())
}
