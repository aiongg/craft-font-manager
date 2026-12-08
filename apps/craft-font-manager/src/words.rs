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

craft::ui::words! {
    /// The words of the library: the sidebar, the library view and their notices and prompts.
    pub struct LibraryWords {
        sidebar: "fontLibrary.sidebar" = "Library sidebar";
        places: "fontLibrary.places" = "Places";
        library: "fontLibrary.library" = "Library";
        all_fonts: "fontLibrary.allFonts" = "All Fonts";
        recent: "fontLibrary.recent" = "Recently Added";
        favourites: "fontLibrary.favourites" = "Favourites";
        collections: "fontLibrary.collections" = "Collections";
        smart_filters: "fontLibrary.smartFilters" = "Smart Filters";
        tags: "fontLibrary.tags" = "Tags";
        folders: "fontLibrary.folders" = "Folders";
        sources: "fontLibrary.sources" = "Sources";
        catalogue: "fontLibrary.catalogue" = "Google Fonts and Noto";
        installed: "fontLibrary.installed" = "Installed";
        add_folder: "fontLibrary.addFolder" = "Add Folder…";
        pick_folder: "fontLibrary.pickFolder" = "Add a Folder of Fonts";
        folder_menu: "fontLibrary.folderMenu" = "Folder";
        remove_folder: "fontLibrary.removeFolder" = "Remove from Library…";
        remove_question: template "fontLibrary.removeQuestion" = "Remove {folder} from the library?";
        remove_note: "fontLibrary.removeNote" = "The folder and its fonts stay on your computer. Collections, tags and favourites keep their fonts, and get them back if you add the folder again.";
        remove: "fontLibrary.remove" = "Remove";
        unavailable: "fontLibrary.unavailable" = "Unavailable";
        unavailable_notice: count "fontLibrary.unavailableNotice" = "{n} folder can't be reached. Its fonts stay in the library as they were until it is back." | "{n} folders can't be reached. Their fonts stay in the library as they were until they are back.";
        reading: template "fontLibrary.reading" = "Reading fonts: {done} of {total}";
        read_only_title: "fontLibrary.readOnlyTitle" = "Your library data couldn't be read";
        read_only_text: "fontLibrary.readOnlyText" = "Folders, collections, tags and favourites can't be changed until you choose: restore the last backup, or start over with an empty library. The current file is kept beside it.";
        restore_backup: "fontLibrary.restoreBackup" = "Restore Backup";
        start_over: "fontLibrary.startOver" = "Start Over";
        recovery_failed: template "fontLibrary.recoveryFailed" = "That didn't work: {error}";
        change_failed: template "fontLibrary.changeFailed" = "The library couldn't be changed: {error}";
        why_read_only: "fontLibrary.whyReadOnly" = "the library data can't be changed until you restore the backup or start over";
        why_no_backup: "fontLibrary.whyNoBackup" = "there is no backup to restore";
        why_backup_unusable: "fontLibrary.whyBackupUnusable" = "the backup can't be read either";
        not_folders: "fontLibrary.notFolders" = "Only folders can be added to the library.";
        drop_folders: "fontLibrary.dropFolders" = "Add to the library";
        empty_title: "fontLibrary.emptyTitle" = "No font folders yet";
        empty_text: "fontLibrary.emptyText" = "Add a folder of fonts, or drop one here. The fonts stay where they are.";
        no_families: "fontLibrary.noFamilies" = "No fonts here";
        families: "fontLibrary.families" = "Font families";
        styles: count "fontLibrary.styles" = "{n} style" | "{n} styles";
        toolbar: "fontLibrary.toolbar" = "Library toolbar";
        search: "fontLibrary.search" = "Search";
        search_hint: "fontLibrary.searchHint" = "Search the library";
        sort: "fontLibrary.sort" = "Sort";
        sort_name: "fontLibrary.sortName" = "Name";
        sort_recent: "fontLibrary.sortRecent" = "Recently Added";
        sort_styles: "fontLibrary.sortStyles" = "Number of Styles";
        sample: "fontLibrary.sample" = "Sample text";
        sample_own: "fontLibrary.sampleOwn" = "Each family's own sample";
        sentence: "fontLibrary.sentence" = "Sentence";
        alphabet: "fontLibrary.alphabet" = "Alphabet";
        numerals: "fontLibrary.numerals" = "Numerals";
        size: "fontLibrary.size" = "Size";
        layout: "fontLibrary.layout" = "Layout";
        layout_list: "fontLibrary.layoutList" = "List";
        layout_tiles: "fontLibrary.layoutTiles" = "Tiles";
        too_large: "fontLibrary.tooLarge" = "Too large to preview";
        unreadable: "fontLibrary.unreadable" = "Can't be previewed";
        family_menu: "fontLibrary.familyMenu" = "Font family";
        mark_menu: "fontLibrary.markMenu" = "Collection or tag";
        new_collection: "fontLibrary.newCollection" = "New Collection";
        new_tag: "fontLibrary.newTag" = "New Tag";
        new_collection_name: "fontLibrary.newCollectionName" = "New Collection";
        new_tag_name: "fontLibrary.newTagName" = "New Tag";
        rename: "fontLibrary.rename" = "Rename";
        colour: "fontLibrary.colour" = "Colour";
        colour_n: template "fontLibrary.colourN" = "Colour {n}";
        delete_mark: "fontLibrary.deleteMark" = "Delete…";
        delete: "fontLibrary.delete" = "Delete";
        delete_collection_question: template "fontLibrary.deleteCollectionQuestion" = "Delete the collection {name}?";
        delete_tag_question: template "fontLibrary.deleteTagQuestion" = "Delete the tag {name}?";
        delete_holds: count "fontLibrary.deleteHolds" = "It holds {n} font. The font stays in the library." | "It holds {n} fonts. The fonts stay in the library.";
        add_to_collection: "fontLibrary.addToCollection" = "Add to Collection";
        add_to_tag: "fontLibrary.addToTag" = "Tag";
        new_collection_dots: "fontLibrary.newCollectionDots" = "New Collection…";
        new_tag_dots: "fontLibrary.newTagDots" = "New Tag…";
        remove_from_collection: "fontLibrary.removeFromCollection" = "Remove from This Collection";
        remove_from_tag: "fontLibrary.removeFromTag" = "Remove from This Tag";
        add_favourite: "fontLibrary.addFavourite" = "Add to Favourites";
        remove_favourite: "fontLibrary.removeFavourite" = "Remove from Favourites";
        favourite_mark: "fontLibrary.favouriteMark" = "Favourite";
        partly_collection: "fontLibrary.partlyCollection" = "Partly in this collection";
        partly_tag: "fontLibrary.partlyTag" = "Partly with this tag";
        marks_read_only: "fontLibrary.marksReadOnly" = "The library data is read-only until you restore the backup or start over.";
        tag_serif: "fontLibrary.tagSerif" = "Serif";
        tag_slab: "fontLibrary.tagSlab" = "Slab";
        tag_sans: "fontLibrary.tagSans" = "Sans";
        tag_script: "fontLibrary.tagScript" = "Script";
        tag_mono: "fontLibrary.tagMono" = "Mono";
        tag_handwritten: "fontLibrary.tagHandwritten" = "Handwritten";
        tag_blackletter: "fontLibrary.tagBlackletter" = "Blackletter";
        tag_decorative: "fontLibrary.tagDecorative" = "Decorative";
        tag_variable: "fontLibrary.tagVariable" = "Variable";
        tag_italic: "fontLibrary.tagItalic" = "Italic";
        tag_light: "fontLibrary.tagLight" = "Light";
        tag_heavy: "fontLibrary.tagHeavy" = "Heavy";
        tag_condensed: "fontLibrary.tagCondensed" = "Condensed";
        tag_wide: "fontLibrary.tagWide" = "Wide";
        tag_high_contrast: "fontLibrary.tagHighContrast" = "High contrast";
        tag_monoline: "fontLibrary.tagMonoline" = "Monoline";
        tag_big_x_height: "fontLibrary.tagBigXHeight" = "Large x-height";
        tag_small_x_height: "fontLibrary.tagSmallXHeight" = "Small x-height";
    }
}
