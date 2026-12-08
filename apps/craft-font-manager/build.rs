//! Embeds the optional translation catalogs and interface faces from local checkouts:
//! craft-i18n's catalogs from `CRAFT_I18N_DIR`, and craft-fonts' faces from `CRAFT_FONTS_DIR`,
//! with the CJK interface faces cut to the characters those catalogs use. Either one unset gives
//! an empty table: the interface then shows in English, drawn with egui's and the system's fonts.

/// The app's catalog name in craft-i18n (`locales/<locale>/craft-font-manager.tsv`).
const CATALOG: &str = "craft-font-manager";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let locales = match craft_i18n_build::Catalogs::new(CATALOG).write("craft_i18n.rs") {
        Ok(locales) => locales,
        Err(e) => {
            println!("cargo::error={e}");
            Vec::new()
        }
    };
    let catalogs: Vec<std::path::PathBuf> = locales.iter().flat_map(|l| l.files()).map(Into::into).collect();
    if let Err(e) = craft_fonts_build::Embed::new().subset_to(catalogs).write("craft_fonts.rs") {
        println!("cargo::error={e}");
    }
}
