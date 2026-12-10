//! The details pane's Glyphs tab: the style and the set of characters to show, a search field,
//! the grid of the characters and glyphs of the style picked, and a card for the focused glyph.
//! The card sits under the grid in a narrow pane and beside it in a wide one. Double-click or
//! Enter copies a cell's character; a cell's menu and the card's Copy button copy its character,
//! code point, HTML entity or glyph name.

use std::sync::Arc;

use craft::behavior::{DisplayOrder, IconId, ItemSource, Selection};
use craft::egui::{Ui, vec2};
use craft::font_manager::glyphs::{CATEGORIES, GlyphCell, GlyphSource as _, GlyphsWords, ZOOM, glyph_painter};
use craft::theme::variant::Variant;
use craft::ui::buttons::{Button, IconButton};
use craft::ui::contract::{
    Bind, CollectionEvent, Entry, Politeness, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing, Trigger, announce,
};
use craft::ui::display::{Elide, Picture, PictureSize, Shade, Spinner, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::{ThumbAspect, ThumbSize};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::pickers::Select;
use craft::ui::runtime::env::{Env, UnitKind};
use craft::ui::text::{NumberField, TextField};
use craft::ui::tile_grid::{CaptionPlace, GridZoom, PictureEdge, ThumbnailSlider, Tile, TileGrid};
use craft_font_library::{FaceRecord, Family, FamilyKey, Snapshot};

use crate::library::faces::sample_face;
use crate::library::glyphs::names;
use crate::library::glyphs::{CategoryNames, CopyWhat, Source, Status, copy_text};
use crate::library::preview::Preview;
use crate::library::print;
use crate::library::print::sheets::{DEFAULT_GLYPH_SIZE, GLYPH_SIZES};
use crate::library::{Action, Library};
use crate::words::LibraryWords;

/// The first of the panel's categories, the whole font.
const ENTIRE_FONT: &str = CATEGORIES[0];
/// The categories the panel offers that this tab has no use for: it keeps no recents and has no
/// text selection to find alternates for.
const LEFT_OUT: [&str; 2] = ["Recently Used", "Alternates for Selection"];
/// The width, in points, from which the card sits beside the grid: room for a dozen cells and the card.
const WIDE: f32 = 620.0;
/// The width of the card beside the grid.
const CARD_WIDTH: f32 = 200.0;
/// The height of the card under the grid.
const CARD_HEIGHT: f32 = 132.0;

/// Whether the tab is in the pane for `family`. A tab that isn't ready is absent, not disabled.
pub fn ready(snapshot: &Snapshot, family: &Family) -> bool {
    !snapshot.faces_of(family).is_empty()
}

/// The cells as a tile source: a cell's position is its key.
struct Cells<'a>(&'a [GlyphCell]);

impl DisplayOrder<usize> for Cells<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < self.0.len()).then_some(*key)
    }
}

impl ItemSource<usize> for Cells<'_> {}

/// The face the cells are drawn from: the family and style names key the pictures.
struct Shown<'a> {
    source: &'a Source,
    family: &'a str,
    style: &'a str,
}

/// What the grid reports in a pass.
#[derive(Default)]
struct GridOut {
    activated: Option<GlyphCell>,
    /// The cell a context menu was asked for this pass.
    asked: Option<GlyphCell>,
    /// The grid's response, while a context menu is open on it.
    menu: Option<craft::egui::Response>,
}

/// Fills the tab's body for the family `key`.
pub fn show(ui: &mut Ui, library: &mut Library, words: &LibraryWords, key: &FamilyKey, preview: &mut Preview) {
    let snapshot = Arc::clone(&library.snapshot);
    let Some(family) = snapshot.family(key) else { return };
    let faces: Vec<&FaceRecord> = snapshot.faces_of(family).iter().collect();
    let Some(default) = sample_face(&snapshot, family) else { return };
    // The shared style choice picks the face.
    let face = super::shown_face(&faces, default, preview);
    let glyphs = &mut library.glyphs;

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
    if glyphs.settings.category.is_empty() || LEFT_OUT.contains(&glyphs.settings.category.as_str()) {
        glyphs.settings.category = ENTIRE_FONT.to_owned();
    }

    let script_words = words.clone();
    let names = CategoryNames {
        unencoded: words.glyphs_unencoded.as_str().to_owned(),
        search: words.glyphs_matches.fill(&[("query", glyphs.query.trim())]).to_string(),
        no_character: words.glyphs_no_character.as_str().to_owned(),
        script: Box::new(move |code| script_words.script_name(code).as_str().to_owned()),
    };
    let (source, status) = glyphs.source(&snapshot, face, names);
    match status {
        Status::Unavailable => {
            Text::new(words.glyphs_unavailable.clone()).shade(Shade::Muted).show(ui);
            return;
        }
        Status::Loading => {
            let loading = Env::of(ui).words::<GlyphsWords>().loading.clone();
            Row::new().show(ui, |ui, _| {
                Spinner::new().label(loading.clone()).show(ui);
                Text::new(loading.clone()).shade(Shade::Muted).show(ui);
            });
            return;
        }
        Status::Ready => {}
    }

    let styles: Vec<String> = faces.iter().map(|face| face.style.to_string()).collect();
    let shown_style = face.style.to_string();
    let mut style = shown_style.clone();
    let mut category = glyphs.settings.category.clone();
    let saved_size = library.settings.lock().get().print.glyph_size;
    let mut print_size = if saved_size.is_finite() { f64::from(saved_size) } else { f64::from(DEFAULT_GLYPH_SIZE) };
    let print_press = print_row(ui, words, &mut print_size);
    let print_size = print_size.clamp(*GLYPH_SIZES.start(), *GLYPH_SIZES.end()) as f32;
    if print_size != saved_size {
        library.settings.lock().update(|all| all.print.glyph_size = print_size);
    }
    let glyphs = &mut library.glyphs;
    controls(ui, words, &source, &styles, &mut style, &mut category);
    if style != shown_style {
        preview.face = faces.iter().find(|face| *face.style == *style).map(|face| face.id);
        glyphs.target = None;
    }
    // Another set picked while searching ends the search.
    if category != glyphs.settings.category {
        glyphs.settings.category = category;
        if Source::search_id(&glyphs.query).is_some_and(|id| id != glyphs.settings.category) {
            glyphs.query.clear();
            glyphs.applied.clear();
        }
    }
    let cells = glyphs.cells_of(&source, face.id);
    // The card always shows the selected cell: with none, the first cell that draws something is
    // selected, so the grid marks and announces the glyph the card shows.
    if glyphs.selection.lead.is_none_or(|at| at >= cells.len())
        && let Some(at) = cells.iter().position(|cell| !matches!(cell, GlyphCell::Char(c) if c.is_whitespace()))
    {
        glyphs.selection = Selection::single(at);
    }
    let mut zoom = f64::from(glyphs.settings.zoom);
    if !(zoom.is_finite() && ZOOM.range().contains(&zoom)) {
        zoom = ZOOM.default_value();
    }
    let mut folded = library.settings.lock().get().glyphs.tools_folded;
    let was_folded = folded;
    count_and_zoom(ui, words, &cells, &mut zoom, &mut folded);
    glyphs.settings.zoom = zoom as f32;
    if folded != was_folded {
        library.settings.lock().update(|all| all.glyphs.tools_folded = folded);
    }
    // The search and the card sit under the toggle, so folding them moves only the grid.
    if !folded {
        TextField::search(words.glyphs_search.clone(), Bind::bound(&mut glyphs.query))
            .placeholder(words.glyphs_search_hint.clone())
            .sizing(Sizing::FillWidth)
            .show(ui);
    }
    if glyphs.query != glyphs.applied {
        ui.ctx().request_repaint();
    }

    let family_name = family.name.to_string();
    let shown = Shown { source: &source, family: &family_name, style: &shown_style };
    let wide = ui.available_width() >= WIDE;
    let room = ui.available_size();
    let gap = ui.spacing().item_spacing;
    let mut out = GridOut::default();
    let mut copied: Option<String> = None;
    let card_cell = |glyphs: &crate::library::glyphs::Glyphs| glyphs.selection.lead.and_then(|at| cells.get(at)).copied();
    if folded {
        out = grid(ui, words, &shown, &cells, &mut glyphs.selection, zoom);
    } else if wide {
        ui.horizontal_top(|ui| {
            ui.allocate_ui(vec2(room.x - CARD_WIDTH - gap.x, room.y), |ui| {
                out = grid(ui, words, &shown, &cells, &mut glyphs.selection, zoom);
            });
            let focused = card_cell(glyphs);
            ui.allocate_ui(vec2(CARD_WIDTH, room.y), |ui| copied = card(ui, words, &shown, focused, true));
        });
    } else {
        ui.allocate_ui(vec2(room.x, (room.y - CARD_HEIGHT - gap.y).max(0.0)), |ui| {
            out = grid(ui, words, &shown, &cells, &mut glyphs.selection, zoom);
        });
        let focused = card_cell(glyphs);
        ui.allocate_ui(vec2(room.x, CARD_HEIGHT), |ui| copied = card(ui, words, &shown, focused, false));
    }

    // The menu stays on the cell it was asked for, whatever the selection does meanwhile.
    if out.asked.is_some() {
        glyphs.target = out.asked;
    }
    if let (Some(opener), Some(cell)) = (&out.menu, glyphs.target) {
        Menu::context(words.glyphs_menu.clone(), opener).show(ui, |ui, _| {
            if let Some(text) = copy_rows(ui, words, &shown, cell) {
                copied = Some(text);
            }
        });
    }
    if let Some(cell) = out.activated {
        glyphs.target = Some(cell);
        match copy_text(cell, CopyWhat::Character) {
            Some(text) => copied = Some(text),
            None => announce(ui.ctx(), words.glyphs_no_character.as_str().to_owned(), Politeness::Polite),
        }
    }
    if let Some(text) = copied {
        library.ask(Action::CopyText(text));
    }
    let (kind, family, face) = (print::Kind::Glyphs, key.clone(), Some(face.id));
    match print_press {
        PrintPress::Print => library.ask(Action::Print(print::Ask::Open { kind, family, face })),
        PrintPress::Save => library.ask(Action::Print(print::Ask::SaveAs { kind, family, face })),
        PrintPress::None => {}
    }
}

/// What the print row asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PrintPress {
    None,
    /// Print…: the Print dialog.
    Print,
    /// Save as PDF…: straight to the save picker.
    Save,
}

/// The print row: the glyphs' size on the sheet, Print… and Save as PDF…; returns which was pressed.
fn print_row(ui: &mut Ui, words: &LibraryWords, size: &mut f64) -> PrintPress {
    let ids = ui.scope_id().with("glyph-print");
    let mut pressed = PrintPress::None;
    Row::new().id(ids).fill_width().wrap(true).show(ui, |ui, _| {
        Text::new(words.glyphs_print_at.clone()).show(ui);
        let mut typed = Some(*size);
        NumberField::new(words.glyphs_print_at.clone(), Bind::bound(&mut typed))
            .range(GLYPH_SIZES)
            .unit_kind(UnitKind::Points)
            .id(ids.with("size"))
            .show(ui);
        *size = typed.unwrap_or(*size);
        if Button::new(words.print_button.clone()).variant(Variant::GHOST).id_salt("print-glyphs").show(ui).clicked() {
            pressed = PrintPress::Print;
        }
        if Button::new(words.glyphs_save_pdf.clone()).variant(Variant::GHOST).id_salt("save-glyphs-pdf").show(ui).clicked() {
            pressed = PrintPress::Save;
        }
    });
    pressed
}

/// The style and the set to show.
fn controls(ui: &mut Ui, words: &LibraryWords, source: &Source, styles: &[String], style: &mut String, category: &mut String) {
    let env = Env::of(ui);
    let gw = env.words::<GlyphsWords>();
    let ids = ui.scope_id().with("glyph-controls");
    Row::new().id(ids).fill_width().wrap(true).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            Text::new(words.glyphs_style.clone()).show(ui);
            let entries: Vec<Entry<String>> = styles.iter().map(|name| Entry::new(name.clone(), name.clone())).collect();
            Select::new(gw.style.clone(), Bind::bound(style), &entries).id(ids.with("style")).show(ui);
        });
        Row::new().show(ui, |ui, _| {
            Text::new(words.glyphs_show.clone()).show(ui);
            let entries: Vec<Entry<String>> = CATEGORIES
                .iter()
                .filter(|name| !LEFT_OUT.contains(name))
                .map(|name| Entry::new((*name).to_owned(), gw.category_name(name).to_owned()))
                .chain(source.categories("", "").into_iter().map(|(id, name)| Entry::new(id, name)))
                .collect();
            Select::new(gw.category.clone(), Bind::bound(category), &entries).id(ids.with("category")).show(ui);
        });
    });
}

/// How many characters and glyphs are shown, and the cell size.
fn count_and_zoom(ui: &mut Ui, words: &LibraryWords, cells: &[GlyphCell], zoom: &mut f64, folded: &mut bool) {
    let env = Env::of(ui);
    let format = env.format();
    let characters = cells.iter().filter(|cell| matches!(cell, GlyphCell::Char(_))).count() as u64;
    let unencoded = cells.len() as u64 - characters;
    let mut text = String::new();
    if characters > 0 || unencoded == 0 {
        text.push_str(&words.glyphs_count.text(characters, &format.integer(characters)));
    }
    if unencoded > 0 {
        if !text.is_empty() {
            text.push_str(words.detail_join.as_str());
        }
        text.push_str(&words.glyphs_count_unencoded.text(unencoded, &format.integer(unencoded)));
    }
    let size = env.words::<GlyphsWords>().zoom.clone();
    // The count gives way to the size slider: it is cut at the pane's width, whole in its tooltip.
    Row::new().fill_width().show(ui, |ui, _| {
        let (label, icon) = if *folded { (&words.glyphs_show_tools, "chevron_down") } else { (&words.glyphs_hide_tools, "chevron_up") };
        if IconButton::new(IconId::new(icon)).label(label.clone()).show(ui).clicked() {
            *folded = !*folded;
        }
        Text::new(text.clone()).shade(Shade::Muted).elide(Elide::End).show(ui);
        ThumbnailSlider::new(size.clone(), Bind::bound(zoom), ZOOM).show(ui);
    });
}

/// The grid of `cells`; reports the cell activated and the one a menu is open for.
fn grid(ui: &mut Ui, words: &LibraryWords, shown: &Shown, cells: &[GlyphCell], selection: &mut Selection<usize>, zoom: f64) -> GridOut {
    let env = Env::of(ui);
    let gw = env.words::<GlyphsWords>();
    let ctx = ui.ctx().clone();
    let mut out = GridOut::default();
    if cells.is_empty() {
        Text::new(words.glyphs_empty.clone()).shade(Shade::Muted).show(ui);
        return out;
    }
    let grid = TileGrid::<usize>::new(gw.grid.clone())
        .thumb_size(ThumbSize::Medium)
        .zoom(GridZoom::Fixed(zoom))
        .caption(CaptionPlace::None)
        .select(SelectMode::Single)
        .picture_edge(PictureEdge::Fill)
        .selection(Bind::bound(selection))
        .show_items(ui, &Cells(cells), &mut |key, _| {
            let cell = cells[*key];
            let info = shown.source.describe("", "", cell);
            let name = match cell {
                GlyphCell::Char(c) => gw.cell.fill(&[("char", &c.to_string()), ("code", &format!("{:04X}", u32::from(c)))]),
                GlyphCell::Glyph(id) => {
                    let gid = id.to_string();
                    gw.glyph_cell.fill(&[("name", info.name.as_deref().unwrap_or(gid.as_str())), ("gid", gid.as_str())])
                }
                _ => String::new(),
            };
            let tile = Tile::new(name).thumb(ThumbAspect::SQUARE, glyph_painter(&ctx, shown.source, shown.family, shown.style, cell));
            let tip = match cell {
                GlyphCell::Char(c) => names::name_of(c),
                _ => info.note,
            };
            match tip {
                Some(tip) => tile.tooltip(tip),
                None => tile,
            }
        });
    for event in &grid.response.events {
        match event {
            CollectionEvent::Activate(key) => out.activated = cells.get(*key).copied().or(out.activated),
            CollectionEvent::ContextMenu(request) => out.asked = cells.get(request.key).copied(),
            _ => {}
        }
    }
    if grid.response.menu.is_some() {
        out.menu = Some(grid.response.response.clone());
    }
    out
}

/// The card of the focused glyph: it large, its code point and glyph name, and Copy. Returns the
/// text a Copy menu row picked.
fn card(ui: &mut Ui, words: &LibraryWords, shown: &Shown, cell: Option<GlyphCell>, stacked: bool) -> Option<String> {
    let cell = cell?;
    let info = shown.source.describe("", "", cell);
    let (code, name) = match cell {
        GlyphCell::Char(c) => (format!("U+{:04X}", u32::from(c)), info.name.clone()),
        GlyphCell::Glyph(id) => (words.glyphs_card_id.fill(&[("gid", &id.to_string())]).to_string(), info.name.clone()),
        _ => (String::new(), None),
    };
    let side = if stacked { CARD_WIDTH - 40.0 } else { CARD_HEIGHT - 36.0 };
    let mut copied = None;
    if stacked {
        Stack::new().show(ui, |ui, _| copied = card_body(ui, words, shown, cell, &code, name.as_deref(), side));
    } else {
        Row::new().show(ui, |ui, _| copied = card_body(ui, words, shown, cell, &code, name.as_deref(), side));
    }
    copied
}

fn card_body(ui: &mut Ui, words: &LibraryWords, shown: &Shown, cell: GlyphCell, code: &str, name: Option<&str>, side: f32) -> Option<String> {
    let ctx = ui.ctx().clone();
    let mut copied = None;
    ui.allocate_ui(vec2(side, side), |ui| {
        Picture::painter(words.glyphs_card.clone(), ThumbAspect::SQUARE, glyph_painter(&ctx, shown.source, shown.family, shown.style, cell))
            .extent(PictureSize::Fill)
            .show(ui);
    });
    Stack::new().show(ui, |ui, _| {
        Text::new(code.to_owned()).show(ui);
        if let GlyphCell::Char(c) = cell
            && let Some(unicode) = names::name_of(c)
        {
            Text::new(unicode).show(ui);
        }
        if let Some(name) = name {
            Text::new(name.to_owned()).shade(Shade::Muted).show(ui);
        }
        let opener = Button::new(words.glyphs_copy.clone()).trailing_icon(IconId::new("chevron_down")).show(ui);
        Menu::new(words.glyphs_copy.clone()).opened_by(&opener.response, Trigger::Click).show(ui, |ui, _| {
            if let Some(text) = copy_rows(ui, words, shown, cell) {
                copied = Some(text);
            }
        });
    });
    copied
}

/// The four copy rows of a glyph's menu; returns the text of the one that ran.
fn copy_rows(ui: &mut Ui, words: &LibraryWords, shown: &Shown, cell: GlyphCell) -> Option<String> {
    let mut picked = None;
    let character = matches!(cell, GlyphCell::Char(_));
    for (label, what) in [
        (&words.glyphs_copy_character, CopyWhat::Character),
        (&words.glyphs_copy_code_point, CopyWhat::CodePoint),
        (&words.glyphs_copy_entity, CopyWhat::HtmlEntity),
    ] {
        if MenuItem::new(label.clone()).enabled(character).show(ui).ran {
            picked = copy_text(cell, what);
        }
    }
    let name = shown.source.describe("", "", cell).name;
    if MenuItem::new(words.glyphs_copy_name.clone()).enabled(name.is_some()).show(ui).ran {
        picked = name;
    }
    picked
}
