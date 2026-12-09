//! The details pane's Glyphs tab: a search field over craft-libs' `GlyphsPanel`, which shows the
//! characters and glyphs of the style picked. Double-click or Enter copies a cell's character;
//! a cell's menu copies its character or code point.

use std::sync::Arc;

use craft::egui::Ui;
use craft::font_manager::glyphs::GlyphsPanel;
use craft::ui::contract::{Bind, Politeness, Props as _, Show as _, ShowContainer as _, Sizing, announce};
use craft::ui::display::{Shade, Text};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::text::TextField;
use craft_font_library::{FaceRecord, Family, FamilyKey, Snapshot};

use crate::library::commands::LibraryCommand;
use crate::library::faces::sample_face;
use crate::library::glyphs::{CategoryNames, CopyWhat, Source, Status, copy_text};
use crate::library::preview::Preview;
use crate::library::{Action, Library};
use crate::words::LibraryWords;

/// The first of the panel's categories, the whole font.
const ENTIRE_FONT: &str = craft::font_manager::glyphs::CATEGORIES[0];

/// Whether the tab is in the pane for `family`. A tab that isn't ready is absent, not disabled.
pub fn ready(snapshot: &Snapshot, family: &Family) -> bool {
    !snapshot.faces_of(family).is_empty()
}

/// Fills the tab's body for the family `key`.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    let faces: Vec<&FaceRecord> = snapshot.faces_of(family).iter().collect();
    let Some(default) = sample_face(&snapshot, family) else { return };
    // The panel draws its own style list, named by style; the shared choice picks its entry.
    let face = super::shown_face(&faces, default, preview);
    let glyphs = &mut library.glyphs;

    TextField::search(words.glyphs_search.clone(), Bind::bound(&mut glyphs.query))
        .placeholder(words.glyphs_search_hint.clone())
        .sizing(Sizing::FillWidth)
        .show(ui);
    // A new query shows its matches; a cleared one shows the whole font again.
    if glyphs.query != glyphs.applied {
        match Source::search_id(&glyphs.query) {
            Some(id) => glyphs.settings.category = id,
            None if Source::search_id(&glyphs.applied).as_ref() == Some(&glyphs.settings.category) => {
                glyphs.settings.category = ENTIRE_FONT.to_owned();
            }
            None => {}
        }
        glyphs.applied.clone_from(&glyphs.query);
    }

    let script_words = words.clone();
    let names = CategoryNames {
        unencoded: words.glyphs_unencoded.as_str().to_owned(),
        search: words.glyphs_matches.fill(&[("query", glyphs.query.trim())]).to_string(),
        no_character: words.glyphs_no_character.as_str().to_owned(),
        script: Box::new(move |code| script_words.script_name(code).as_str().to_owned()),
    };
    let (source, status) = glyphs.source(&snapshot, face, names);
    if matches!(status, Status::Unavailable) {
        Text::new(words.glyphs_unavailable.clone()).shade(Shade::Muted).show(ui);
        return;
    }

    let styles: Vec<String> = faces.iter().map(|face| face.style.to_string()).collect();
    let mut family_name = family.name.to_string();
    let shown_style = face.style.to_string();
    let mut style = shown_style.clone();
    let out = GlyphsPanel::new(
        words.details_glyphs_tab.clone(),
        &source,
        Bind::bound(&mut family_name),
        Bind::bound(&mut style),
        Bind::bound(&mut glyphs.settings),
    )
    .styles(&styles)
    // The panel's insert is the tab's copy.
    .can_insert(true)
    .empty(words.glyphs_empty.clone())
    .show(ui);

    if style != shown_style {
        preview.face = faces.iter().find(|face| *face.style == *style).map(|face| face.id);
        glyphs.target = None;
    }
    // Another category picked while searching ends the search.
    if Source::search_id(&glyphs.query).is_some_and(|id| id != glyphs.settings.category) {
        glyphs.query.clear();
        glyphs.applied.clear();
    }
    if let Some(menu) = &out.menu {
        glyphs.target = Some(menu.cell);
        Menu::context(words.glyphs_menu.clone(), &menu.opener).show(ui, |ui, _| {
            MenuItem::command(LibraryCommand::CopyGlyphCharacter).show(ui);
            MenuItem::command(LibraryCommand::CopyGlyphCodePoint).show(ui);
        });
    }
    if let Some(cell) = out.activated {
        glyphs.target = Some(cell);
        match copy_text(cell, CopyWhat::Character) {
            Some(text) => library.ask(Action::CopyGlyph(text)),
            None => announce(ui.ctx(), words.glyphs_no_character.as_str().to_owned(), Politeness::Polite),
        }
    }
}
