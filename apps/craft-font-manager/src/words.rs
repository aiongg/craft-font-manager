//! The interface's translations: craft-i18n's catalogs embedded at build time (`CRAFT_I18N_DIR`,
//! see build.rs), joined with the rows the Fonts panel ships for its own words. A word without a
//! row shows in English.

use craft::font_manager::CATALOGS;
use craft::i18n::I18n;

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

/// The translations of every language the app offers: the ones with the app's craft-i18n catalog
/// and the ones the panel has rows for.
pub fn catalogs() -> I18n {
    let mut locales: Vec<(String, String, String)> =
        CRAFT_I18N.iter().map(|&(code, shared, app)| (code.to_owned(), shared.to_owned(), app.to_owned())).collect();
    for &(code, panel, _) in CATALOGS {
        match locales.iter_mut().find(|(have, _, _)| have.eq_ignore_ascii_case(code)) {
            Some((_, shared, _)) => {
                shared.push('\n');
                shared.push_str(panel);
            }
            None => locales.push((code.to_owned(), panel.to_owned(), String::new())),
        }
    }
    let mut offered: Vec<&str> = CRAFT_I18N_OFFERED.to_vec();
    for &(code, _, _) in CATALOGS {
        if !offered.iter().any(|have| have.eq_ignore_ascii_case(code)) {
            offered.push(code);
        }
    }
    let (i18n, problems) = I18n::from_owned(locales, &offered);
    for problem in problems {
        log::warn!("translation catalog: {problem}");
    }
    i18n
}
