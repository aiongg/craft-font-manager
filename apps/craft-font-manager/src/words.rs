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
        resize_sidebar: "fontLibrary.resizeSidebar" = "Resize sidebar";
        sidebar_actions: "fontLibrary.sidebarActions" = "Library actions";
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
        smart_new: "fontLibrary.smartNew" = "New Smart Filter…";
        smart_menu: "fontLibrary.smartMenu" = "Smart filter";
        smart_edit: "fontLibrary.smartEdit" = "Edit…";
        smart_duplicate: "fontLibrary.smartDuplicate" = "Duplicate";
        smart_delete_menu: "fontLibrary.smartDeleteMenu" = "Delete…";
        smart_copy_name: template "fontLibrary.smartCopyName" = "{name} copy";
        smart_delete_question: template "fontLibrary.smartDeleteQuestion" = "Delete the smart filter {name}?";
        smart_delete_note: "fontLibrary.smartDeleteNote" = "The fonts stay in your library.";
        smart_delete: "fontLibrary.smartDelete" = "Delete";
        smart_save_search: "fontLibrary.smartSaveSearch" = "Save Search as Smart Filter…";
        smart_search_needed: "fontLibrary.smartSearchNeeded" = "Type something in the search field first.";
        smart_read_only: "fontLibrary.smartReadOnly" = "The library data can't be changed until you restore the backup or start over.";
        smart_name_needed: "fontLibrary.smartNameNeeded" = "Give the filter a name.";
        smart_title_new: "fontLibrary.smartTitleNew" = "New Smart Filter";
        smart_title_edit: "fontLibrary.smartTitleEdit" = "Edit Smart Filter";
        smart_save: "fontLibrary.smartSave" = "Save";
        smart_name: "fontLibrary.smartName" = "Name";
        smart_match: "fontLibrary.smartMatch" = "Match";
        smart_all: "fontLibrary.smartAll" = "All rules";
        smart_any: "fontLibrary.smartAny" = "Any rule";
        smart_field: "fontLibrary.smartField" = "Field";
        smart_op: "fontLibrary.smartOp" = "Comparison";
        smart_value: "fontLibrary.smartValue" = "Value";
        smart_f_name: "fontLibrary.smartFName" = "Name";
        smart_f_designer: "fontLibrary.smartFDesigner" = "Designer";
        smart_f_foundry: "fontLibrary.smartFFoundry" = "Foundry";
        smart_f_class: "fontLibrary.smartFClass" = "Class";
        smart_f_auto_tag: "fontLibrary.smartFAutoTag" = "Automatic tag";
        smart_f_tag: "fontLibrary.smartFTag" = "Tag";
        smart_f_collection: "fontLibrary.smartFCollection" = "Collection";
        smart_f_folder: "fontLibrary.smartFFolder" = "Folder";
        smart_f_script: "fontLibrary.smartFScript" = "Script";
        smart_f_format: "fontLibrary.smartFFormat" = "File format";
        smart_f_variable: "fontLibrary.smartFVariable" = "Variable font";
        smart_f_favourite: "fontLibrary.smartFFavourite" = "Favourite";
        smart_f_styles: "fontLibrary.smartFStyles" = "Number of styles";
        smart_f_added: "fontLibrary.smartFAdded" = "Date added";
        smart_op_is: "fontLibrary.smartOpIs" = "is";
        smart_op_is_not: "fontLibrary.smartOpIsNot" = "is not";
        smart_op_contains: "fontLibrary.smartOpContains" = "contains";
        smart_op_not_contains: "fontLibrary.smartOpNotContains" = "does not contain";
        smart_op_before: "fontLibrary.smartOpBefore" = "is before";
        smart_op_after: "fontLibrary.smartOpAfter" = "is after";
        smart_op_fewer: "fontLibrary.smartOpFewer" = "is fewer than";
        smart_op_more: "fontLibrary.smartOpMore" = "is more than";
        smart_yes: "fontLibrary.smartYes" = "Yes";
        smart_no: "fontLibrary.smartNo" = "No";
        smart_suitcase: "fontLibrary.smartSuitcase" = "Mac suitcase";
        smart_on_date: "fontLibrary.smartOnDate" = "a date";
        smart_days_ago: "fontLibrary.smartDaysAgo" = "days ago";
        smart_date_kind: "fontLibrary.smartDateKind" = "Kind of date";
        smart_date_hint: "fontLibrary.smartDateHint" = "YYYY-MM-DD";
        smart_number_hint: "fontLibrary.smartNumberHint" = "Number";
        smart_add_rule: "fontLibrary.smartAddRule" = "Add Rule";
        smart_remove_rule: "fontLibrary.smartRemoveRule" = "Remove Rule";
        smart_unknown_rule: "fontLibrary.smartUnknownRule" = "A rule this version doesn't know";
        smart_warn_op: "fontLibrary.smartWarnOp" = "This comparison isn't known to this version.";
        smart_warn_wrong_op: "fontLibrary.smartWarnWrongOp" = "This comparison doesn't apply to this field.";
        smart_warn_value: "fontLibrary.smartWarnValue" = "This value doesn't fit the field.";
        smart_warn_no_mark: "fontLibrary.smartWarnNoMark" = "Nothing has that name.";
        smart_matches: count "fontLibrary.smartMatches" = "{n} family matches" | "{n} families match";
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
        show_styles: "fontLibrary.showStyles" = "Show Styles";
        styles_title: template "fontLibrary.stylesTitle" = "Styles of {family}";
        styles_list: template "fontLibrary.stylesList" = "{family} styles";
        styles_none: "fontLibrary.stylesNone" = "This family has no styles.";
        styles_windows_note: "fontLibrary.stylesWindowsNote" = "An active font's file can't be moved or renamed. Deactivate it first.";
        style_state_inactive: "fontLibrary.styleStateInactive" = "Inactive";
        style_state_pending: "fontLibrary.styleStatePending" = "Changing activation";
        style_state_active: "fontLibrary.styleStateActive" = "Active";
        style_state_implied: template "fontLibrary.styleStateImplied" = "Active with {style} — same file";
        style_state_installed: "fontLibrary.styleStateInstalled" = "Installed on this system";
        style_state_offline: template "fontLibrary.styleStateOffline" = "Waiting: {folder} is not connected";
        style_state_missing: "fontLibrary.styleStateMissing" = "Missing";
        style_state_conflict: template "fontLibrary.styleStateConflict" = "Conflicts with {name} in {path}";
        style_state_damaged: template "fontLibrary.styleStateDamaged" = "Damaged: {reason}";
        style_state_failed: template "fontLibrary.styleStateFailed" = "The system refused: {reason}";
        style_state_unsupported: template "fontLibrary.styleStateUnsupported" = "Not supported here: {why}";
        style_warning: template "fontLibrary.styleWarning" = "Warning: {issue}";
        issue_unreadable: "fontLibrary.issueUnreadable" = "the file header or a table directory can't be read";
        issue_too_many_tables: "fontLibrary.issueTooManyTables" = "it lists far more tables than a font has";
        issue_table_outside: template "fontLibrary.issueTableOutside" = "the {table} table lies outside the file";
        issue_tables_overlap: template "fontLibrary.issueTablesOverlap" = "the {first} and {second} tables share bytes";
        issue_missing_table: template "fontLibrary.issueMissingTable" = "the {table} table is missing";
        issue_no_outlines: "fontLibrary.issueNoOutlines" = "the file has no glyph data";
        issue_unreadable_table: template "fontLibrary.issueUnreadableTable" = "the {table} table can't be read";
        issue_bad_magic: "fontLibrary.issueBadMagic" = "the header lacks the font magic number";
        issue_bad_units: template "fontLibrary.issueBadUnits" = "the units per em, {units}, are out of range";
        issue_loca_order: "fontLibrary.issueLocaOrder" = "the glyph locations go backwards";
        issue_loca_past: "fontLibrary.issueLocaPast" = "the glyph locations point past the end of the glyph table";
        issue_glyph_count: "fontLibrary.issueGlyphCount" = "the tables disagree on how many glyphs there are";
        issue_cmap_range: "fontLibrary.issueCmapRange" = "the character map points to glyphs that don't exist";
        issue_no_ps_name: "fontLibrary.issueNoPsName" = "it has no PostScript name";
        issue_bad_ps_name: "fontLibrary.issueBadPsName" = "its PostScript name is not valid";
        issue_checksum: template "fontLibrary.issueChecksum" = "the checksum of the {table} table is wrong";
        issue_adjustment: "fontLibrary.issueAdjustment" = "the file's checksum adjustment is wrong";
        issue_optional_table: template "fontLibrary.issueOptionalTable" = "the {table} table is missing";
        issue_no_windows_family: "fontLibrary.issueNoWindowsFamily" = "it has no family name for Windows";
        issue_no_version: "fontLibrary.issueNoVersion" = "it has no version";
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
        favourite_family: template "fontLibrary.favouriteFamily" = "Add {family} to Favourites";
        unfavourite_family: template "fontLibrary.unfavouriteFamily" = "Remove {family} from Favourites";
        sidebar_matches: "fontLibrary.sidebarMatches" = "Matching places";
        match_collection: template "fontLibrary.matchCollection" = "Collection: {name}";
        match_tag: template "fontLibrary.matchTag" = "Tag: {name}";
        match_smart_filter: template "fontLibrary.matchSmartFilter" = "Smart filter: {name}";
        match_folder: template "fontLibrary.matchFolder" = "Folder: {name}";
        detail_join: "fontLibrary.detailJoin" = " · ";
        status: "fontLibrary.status" = "Library status";
        shown_families: count "fontLibrary.shownFamilies" = "{n} family" | "{n} families";
        selected_families: count "fontLibrary.selectedFamilies" = "{n} selected" | "{n} selected";
        active_view: "fontLibrary.activeView" = "Active";
        inactive_view: "fontLibrary.inactiveView" = "Inactive";
        attention_view: "fontLibrary.attentionView" = "Needs Attention";
        style_activate: "fontLibrary.styleActivate" = "Activate";
        style_deactivate: "fontLibrary.styleDeactivate" = "Deactivate";
        activate_family: template "fontLibrary.activateFamily" = "Activate {family}";
        deactivate_family: template "fontLibrary.deactivateFamily" = "Deactivate {family}";
        badge_active: "fontLibrary.badgeActive" = "Active";
        badge_count: template "fontLibrary.badgeCount" = "{on}/{total}";
        badge_partly: template "fontLibrary.badgePartly" = "{on} of {total} styles active";
        badge_installed: "fontLibrary.badgeInstalled" = "Installed";
        badge_installed_tip: "fontLibrary.badgeInstalledTip" = "Installed on this computer";
        badge_attention: "fontLibrary.badgeAttention" = "Needs attention: some wanted styles aren't active";
        badge_pending: "fontLibrary.badgePending" = "Changing activation";
        activation_elsewhere: "fontLibrary.activationElsewhere" = "Another copy of Craft Font Manager is managing activation.";
        activation_read_only: template "fontLibrary.activationReadOnly" = "Activation can't be changed: {reason}";
        activation_unsupported: template "fontLibrary.activationUnsupported" = "Font activation isn't available: {reason}";
        fonts_activated: count "fontLibrary.fontsActivated" = "{n} font activated" | "{n} fonts activated";
        fonts_deactivated: count "fontLibrary.fontsDeactivated" = "{n} font deactivated" | "{n} fonts deactivated";
        fonts_skipped: count "fontLibrary.fontsSkipped" = "{n} skipped" | "{n} skipped";
        outcome_join: "fontLibrary.outcomeJoin" = ", ";
        smart_f_activation: "fontLibrary.smartFActivation" = "Activation";
        smart_a_active: "fontLibrary.smartAActive" = "Active";
        smart_a_partly: "fontLibrary.smartAPartly" = "Partly active";
        smart_a_inactive: "fontLibrary.smartAInactive" = "Inactive";
        smart_a_waiting: "fontLibrary.smartAWaiting" = "Waiting";
        smart_a_conflict: "fontLibrary.smartAConflict" = "Conflict";
        smart_a_damaged: "fontLibrary.smartADamaged" = "Damaged";
        smart_a_installed: "fontLibrary.smartAInstalled" = "Installed";
        act_decision_title: "fontLibrary.actDecisionTitle" = "Fonts Need a Decision";
        act_decision_note: "fontLibrary.actDecisionNote" = "These fonts have the same name as a font on this computer or in this request. Choose what to do with each. The other fonts in the request are already done.";
        act_decision_needed: count "fontLibrary.actDecisionNeeded" = "{n} font needs a decision" | "{n} fonts need a decision";
        act_activate: "fontLibrary.actActivate" = "Activate";
        act_in_library: template "fontLibrary.actInLibrary" = "In your library: {detail}";
        act_on_system: template "fontLibrary.actOnSystem" = "Already on this system: {detail}";
        act_active_ours: template "fontLibrary.actActiveOurs" = "Active from your library: {detail}";
        act_origin_os: "fontLibrary.actOriginOs" = "shipped with the system";
        act_origin_store: "fontLibrary.actOriginStore" = "font store";
        act_origin_user: "fontLibrary.actOriginUser" = "installed by you or another app";
        act_blocked_line: "fontLibrary.actBlockedLine" = "Blocked: the system ships a font with this name, so this one can't be activated.";
        act_answer_skip: "fontLibrary.actAnswerSkip" = "Skip";
        act_answer_anyway: "fontLibrary.actAnswerAnyway" = "Activate anyway";
        act_answer_keep: "fontLibrary.actAnswerKeep" = "Keep the active one";
        act_answer_use: "fontLibrary.actAnswerUse" = "Use this one";
        act_answer_for: template "fontLibrary.actAnswerFor" = "Choice for {font}";
        act_apply_all: "fontLibrary.actApplyAll" = "Apply to all like this";
        act_clash: template "fontLibrary.actClash" = "{font}: several files in this request have this name. Only one can be active.";
        act_clash_pick: template "fontLibrary.actClashPick" = "Use one of the files for {font}";
        act_damaged_title: "fontLibrary.actDamagedTitle" = "Damaged files";
        act_damaged_note: "fontLibrary.actDamagedNote" = "These files can't be activated.";
        act_waiting: count "fontLibrary.actWaiting" = "{n} active font is waiting for a folder that isn't connected." | "{n} active fonts are waiting for a folder that isn't connected.";
        act_back: template "fontLibrary.actBack" = "{folder} is connected again. Its active fonts are on.";
        act_missing: count "fontLibrary.actMissing" = "{n} active font's file is gone from the library." | "{n} active fonts' files are gone from the library.";
        act_blocked: count "fontLibrary.actBlocked" = "{n} font is blocked: its file is damaged, or it would replace a font the system ships." | "{n} fonts are blocked: their files are damaged, or they would replace fonts the system ships.";
        act_not_found: count "fontLibrary.actNotFound" = "{n} font wasn't found in the library." | "{n} fonts weren't found in the library.";
        act_failed: count "fontLibrary.actFailed" = "The system refused {n} font." | "The system refused {n} fonts.";
        act_error: template "fontLibrary.actError" = "Activation changes couldn't be saved: {error}";
        act_ledger_title: "fontLibrary.actLedgerTitle" = "Activation is read-only";
        act_ledger_text: template "fontLibrary.actLedgerText" = "The record of active fonts can't be used ({reason}). Fonts can't be activated or deactivated until you restore its backup.";
        act_page: "fontLibrary.actPage" = "Activation";
        act_about_mac: "fontLibrary.actAboutMac" = "Active fonts stay on until you log out; the app turns them back on when it starts. Deactivating a font turns it off at once.";
        act_about_other: "fontLibrary.actAboutOther" = "Active fonts stay on across restarts. Deactivating a font turns it off at once.";
        act_quit: "fontLibrary.actQuit" = "Deactivate all fonts when the app quits";
        act_deactivate_now: "fontLibrary.actDeactivateNow" = "Deactivate All Now";
        act_settings_title: "fontLibrary.actSettingsTitle" = "Settings";
        act_remove_deactivates: count "fontLibrary.actRemoveDeactivates" = "{n} active font in this folder will be deactivated." | "{n} active fonts in this folder will be deactivated.";
    }
}
