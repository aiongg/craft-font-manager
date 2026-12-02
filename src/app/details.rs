//! The right-hand font details panel.

use super::ui::{paint_dot, paint_toggle};
use super::*;
use egui::{pos2, vec2, Align, Align2, FontFamily, FontId, Id, Layout, Rect, RichText, Sense, StrokeKind, Ui};

fn human_size(b: u64) -> String {
    if b > 1_000_000 {
        format!("{:.1} MB", b as f64 / 1_000_000.0)
    } else {
        format!("{:.0} KB", b as f64 / 1000.0)
    }
}

fn weight_name(w: u16) -> &'static str {
    match w {
        0..=149 => "Thin",
        150..=249 => "Extra Light",
        250..=349 => "Light",
        350..=449 => "Regular",
        450..=549 => "Medium",
        550..=649 => "Semi Bold",
        650..=749 => "Bold",
        750..=849 => "Extra Bold",
        _ => "Black",
    }
}

impl FontCraftApp {
    pub(super) fn details(&mut self, ctx: &egui::Context, acts: &mut Vec<Action>) {
        let Some(fi) = self.primary else { return };
        if fi >= self.families.len() {
            return;
        }
        let p = self.p();
        let mut close = false;
        use super::sidebar::{DETAILS_MAX, DETAILS_MIN};
        // drag its left edge to make it wider or narrower; the width is remembered
        let dmax = self.details_max(ctx).min(DETAILS_MAX);
        let panel = egui::SidePanel::right("details")
            .default_width(self.cfg.details_w.clamp(DETAILS_MIN, dmax))
            .width_range(DETAILS_MIN..=dmax)
            .resizable(true)
            .frame(egui::Frame::new().fill(p.detail).inner_margin(egui::Margin::symmetric(18, 14)).stroke(Stroke::new(1.0_f32, p.line)))
            .show(ctx, |ui| {
                let fam_name = self.families[fi].name.clone();
                let nfaces = self.families[fi].faces.len();
                let system = self.families[fi].system;
                let primary = self.families[fi].primary;
                let pf = &self.faces[primary];
                let fam_font = self.loader.family(pf.id, &pf.meta.path, pf.meta.index);
                ui.horizontal(|ui| {
                    let font = FontId::new(26.0, fam_font.clone().unwrap_or(FontFamily::Proportional));
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if ui.add(egui::Button::new(RichText::new("✖").size(14.0).color(p.weak)).frame(false)).on_hover_text("Close").clicked() {
                            close = true;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(&fam_name).font(font).color(p.text)).truncate());
                        });
                    });
                });
                let src = if system {
                    "Installed on this computer".to_string()
                } else if let Some(prov) = google::Provider::ALL.iter().find(|p| self.faces[primary].meta.path.starts_with(p.fonts_dir())) {
                    prov.label().to_string()
                } else {
                    let path = self.faces[primary].meta.path.parent().map(|d| d.to_path_buf());
                    path.and_then(|d| self.node_index.get(&d).map(|i| self.nodes[*i].name.clone())).unwrap_or_default()
                };
                let styles = format!("{nfaces} style{}", if nfaces == 1 { "" } else { "s" });
                let line = if src.is_empty() { styles } else { format!("{styles} · {src}") };
                ui.label(RichText::new(line).color(p.weak).size(12.0));
                // what FontCraft knows about the family: format, category, designer, languages, date added…
                let facts: Vec<(&str, String)> = self.family_facts(fi).into_iter().filter(|(k, _)| !matches!(*k, "Styles" | "Source")).collect();
                if !facts.is_empty() {
                    egui::CollapsingHeader::new(RichText::new("About this font").size(12.0).color(p.weak))
                        .id_salt("aboutfont")
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::Grid::new(("facts", fi)).num_columns(2).spacing([12.0, 3.0]).show(ui, |ui| {
                                for (k, v) in &facts {
                                    ui.label(RichText::new(*k).size(11.5).color(p.weak));
                                    ui.add(egui::Label::new(RichText::new(v).size(12.0).color(p.text)).wrap());
                                    ui.end_row();
                                }
                            });
                        });
                }
                // the same style in more than one file (for example imported as a duplicate): shown once in
                // the list; here every such style with its files – the first is the original, the others
                // are marked as duplicates. Other styles of the family are not duplicates and aren't listed.
                let groups = self.duplicate_groups(fi);
                let dups: usize = groups.iter().map(|(_, files)| files.len() - 1).sum();
                if dups > 0 {
                    let title = format!("{dups} duplicate file{}", if dups == 1 { "" } else { "s" });
                    egui::CollapsingHeader::new(RichText::new(title).size(12.0).color(p.accent))
                        .id_salt(("dupfiles", fi))
                        .default_open(self.shot.is_some())
                        .show(ui, |ui| {
                        for (style, files) in &groups {
                            ui.label(RichText::new(style).size(12.0).strong().color(p.text));
                            for (k, f) in files.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    if ui.small_button("Show").on_hover_text("Show the file in its folder").clicked() {
                                        acts.push(Action::ShowInFolder(f.clone()));
                                    }
                                    let (tag, col) = if k == 0 { ("original", p.weak) } else { ("duplicate", p.accent) };
                                    ui.label(RichText::new(tag).size(11.0).color(col));
                                    ui.add(egui::Label::new(RichText::new(f.display().to_string()).size(11.5).color(p.weak)).truncate());
                                });
                            }
                        }
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if !system {
                        let (a, n) = self.fam_state(fi);
                        let (tr, tresp) = ui.allocate_exact_size(vec2(38.0, 20.0), Sense::click());
                        let t = ui.ctx().animate_bool(Id::new(("dt", fi)), a == n);
                        paint_toggle(ui, tr, t, &p);
                        if tresp.clicked() {
                            acts.push(Action::SetFamilies(vec![fi], a != n));
                        }
                        let label = if a == n {
                            "Active in all apps".to_string()
                        } else if a == 0 {
                            "Not active".to_string()
                        } else {
                            format!("{a} of {n} styles active")
                        };
                        ui.label(RichText::new(label).color(if a > 0 { p.accent } else { p.weak }));
                    } else {
                        ui.label(RichText::new("✔ Installed — always available").color(p.weak));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let fav = self.cfg.favorites.contains(&fam_name);
                        let heart = RichText::new("❤").color(if fav { p.heart } else { p.weak });
                        if ui.add(egui::Button::new(heart).frame(false)).on_hover_text("Favorite").clicked() {
                            acts.push(Action::ToggleFavorite(vec![fi]));
                        }
                        ui.menu_button(RichText::new("…").color(p.text), |ui| self.family_menu(ui, fi, acts));
                    });
                });
                // tags on this family
                let tags: Vec<String> = self.cfg.tags.iter().filter(|(_, s)| s.contains(&fam_name)).map(|(t, _)| t.clone()).collect();
                let in_cols: Vec<(String, [u8; 3])> =
                    self.cfg.collections.iter().filter(|c| c.families.contains(&fam_name)).map(|c| (c.name.clone(), c.color)).collect();
                if !tags.is_empty() || !in_cols.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for (n, c) in &in_cols {
                            let col = Color32::from_rgb(c[0], c[1], c[2]);
                            egui::Frame::new().fill(col.gamma_multiply(0.18)).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                                ui.label(RichText::new(n).size(11.5).color(p.text));
                            });
                        }
                        for t in &tags {
                            egui::Frame::new().fill(p.input).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                                ui.label(RichText::new(format!("#{t}")).size(11.5).color(p.text));
                            });
                        }
                    });
                }
                ui.add_space(8.0);
                let has_var = self.families[fi].variable;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    ui.spacing_mut().button_padding.x = 0.0;
                    let mut tabs = vec![(Tab::Styles, "Styles"), (Tab::Glyphs, "Glyphs"), (Tab::Waterfall, "Waterfall"), (Tab::Print, "Print"), (Tab::Tester, "Tester")];
                    if has_var {
                        tabs.push((Tab::Variable, "Variable"));
                    }
                    tabs.push((Tab::Playground, "Playground"));
                    tabs.push((Tab::Info, "Info"));
                    for (t, l) in tabs {
                        let sel = self.tab == t;
                        let txt = RichText::new(l).size(13.0).color(if sel { p.text } else { p.weak });
                        let r = ui.add(egui::Button::new(txt).frame(false));
                        if sel {
                            ui.painter().hline(r.rect.x_range(), r.rect.bottom() + 3.0, Stroke::new(2.0_f32, p.accent));
                        }
                        if r.clicked() {
                            self.tab = t;
                        }
                    }
                });
                if self.tab == Tab::Variable && !has_var {
                    self.tab = Tab::Styles;
                }
                let r = ui.max_rect();
                ui.painter().hline(r.x_range(), ui.cursor().top() + 3.0, Stroke::new(1.0_f32, p.line));
                ui.add_space(12.0);
                match self.tab {
                    Tab::Styles => self.tab_styles(ui, fi, acts),
                    Tab::Glyphs => self.tab_glyphs(ui, fi),
                    Tab::Waterfall => self.tab_waterfall(ui, fi),
                    Tab::Print => self.tab_print(ui, fi),
                    Tab::Tester => self.tab_tester(ui, fi),
                    Tab::Variable => self.tab_variable(ui, fi),
                    Tab::Info => self.tab_info(ui, fi, acts),
                    Tab::Playground => self.tab_playground(ui, fi),
                }
            });
        self.remember_width(panel.response.rect.width(), false);
        if close {
            self.primary = None;
            self.selected.clear();
        }
    }

    /// The styles of a family that are in more than one file: (style, files). The same style counts
    /// as a duplicate when name, size and version are the same (as when the list shows it once). The
    /// original comes first: a file outside FontCraft's import folder, else the one added first.
    pub(super) fn duplicate_groups(&self, fi: usize) -> Vec<(String, Vec<PathBuf>)> {
        let import = self.cfg.import_dir();
        let mut groups: Vec<((String, u64, String), Vec<PathBuf>)> = vec![];
        for x in &self.families[fi].files {
            let m = &self.faces[*x].meta;
            let key = (m.style.clone(), m.file_size, m.version.clone());
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, v)) => {
                    if !v.contains(&m.path) {
                        v.push(m.path.clone());
                    }
                }
                None => groups.push((key, vec![m.path.clone()])),
            }
        }
        groups
            .into_iter()
            .filter(|(_, v)| v.len() > 1)
            .map(|((style, _, _), mut v)| {
                let added = |p: &PathBuf| self.cfg.added.get(&p.to_string_lossy().to_string()).copied().unwrap_or(0);
                v.sort_by_key(|p| (p.starts_with(&import), added(p)));
                (style, v)
            })
            .collect()
    }

    pub(super) fn face_picker(&mut self, ui: &mut Ui, fi: usize, only_variable: bool) -> usize {
        let faces: Vec<usize> = self.families[fi]
            .faces
            .iter()
            .copied()
            .filter(|i| !only_variable || !self.faces[*i].meta.axes.is_empty())
            .collect();
        if faces.is_empty() {
            return self.families[fi].primary;
        }
        if self.detail_face >= faces.len() {
            self.detail_face = faces.iter().position(|x| *x == self.families[fi].primary).unwrap_or(0);
        }
        if faces.len() > 1 {
            let cur = self.faces[faces[self.detail_face]].meta.style.clone();
            egui::ComboBox::from_id_salt(("facepick", fi)).selected_text(cur).width(ui.available_width().min(260.0)).show_ui(ui, |ui| {
                for (k, f) in faces.iter().enumerate() {
                    if ui.selectable_label(self.detail_face == k, &self.faces[*f].meta.style).clicked() {
                        self.detail_face = k;
                        self.glyph_sel = None;
                    }
                }
            });
            ui.add_space(6.0);
        }
        faces[self.detail_face]
    }

    fn tab_styles(&mut self, ui: &mut Ui, fi: usize, acts: &mut Vec<Action>) {
        let p = self.p();
        let size = self.cfg.preview_size.min(40.0);
        let text = self.sample_text();
        let faces = self.families[fi].faces.clone();
        let system = self.families[fi].system;
        egui::ScrollArea::vertical().id_salt("styles").auto_shrink([false, false]).show(ui, |ui| {
            for f in faces {
                let text = self.panel_text(fi, f, &text);
                let face = &self.faces[f];
                let active = self.act[f];
                let style = face.meta.style.clone();
                let path_key = face.path_key.clone();
                let font = self.loader.family(face.id, &face.meta.path, face.meta.index);
                ui.horizontal(|ui| {
                    if !system {
                        let (dr, dresp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::click());
                        paint_dot(ui.painter(), dr.center(), (active as usize, 1), &p, 4.0);
                        if dresp.on_hover_text("Switch just this style on or off").clicked() {
                            acts.push(Action::SetPaths(vec![path_key.clone()], !active));
                        }
                    }
                    ui.label(RichText::new(&style).size(11.5).color(p.weak));
                });
                match font {
                    Some(ff) => {
                        ui.label(RichText::new(&text).font(FontId::new(size, ff)).color(p.text));
                    }
                    None => {
                        ui.spinner();
                    }
                }
                ui.add_space(10.0);
            }
        });
    }

    /// The sample text for one style in the panel: the person's text, or – for a font that can't show
    /// it – a sample in one of its scripts or its own first glyphs (as in the list). Text that needs
    /// shaping stays as it is, because the panel draws plain text.
    fn panel_text(&mut self, fi: usize, face: usize, base: &str) -> String {
        let want = self.script_want();
        let fam = &self.families[fi];
        let m = &self.faces[face].meta;
        let (t, _) = super::rtl::preview_text(&mut self.shaped, &fam.name, &fam.rtl, fam.scripts, Some((&m.path, m.index)), base, self.cfg.align, false, want);
        if crate::shape::needs_shaping(&t) {
            base.to_string()
        } else {
            t
        }
    }

    /// "Print all glyphs at 12 pt": every glyph of the style, one size, as many pages as it takes.
    fn glyph_print_row(&mut self, ui: &mut Ui, face: usize) {
        let p = self.p();
        let busy = self.print_rx.is_some();
        let before = self.cfg.print_sheet.glyph_pt;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Print all glyphs at").size(12.0).color(p.weak));
            ui.add(egui::DragValue::new(&mut self.cfg.print_sheet.glyph_pt).range(4.0..=72.0).speed(0.25).suffix(" pt"));
            if ui.add_enabled(!busy, egui::Button::new("Print…")).on_hover_text("Every glyph of this style, on as many pages as it takes").clicked() {
                self.print_glyphs(face, false);
            }
            if ui.add_enabled(!busy, egui::Button::new("Save as PDF…")).clicked() {
                self.print_glyphs(face, true);
            }
            if busy {
                ui.spinner();
            }
        });
        if self.cfg.print_sheet.glyph_pt != before {
            self.dirty = true;
        }
    }

    fn tab_glyphs(&mut self, ui: &mut Ui, fi: usize) {
        let p = self.p();
        let f = self.face_picker(ui, fi, false);
        let face_id = self.faces[f].id;
        if self.glyphs.as_ref().map(|g| g.0) != Some(face_id) {
            let list = library::glyph_list(&self.faces[f].meta.path, self.faces[f].meta.index);
            self.glyphs = Some((face_id, list));
            self.glyph_sel = None;
        }
        let face = &self.faces[f];
        let Some(ff) = self.loader.family(face.id, &face.meta.path, face.meta.index) else {
            ui.spinner();
            return;
        };
        // search, printing and the big glyph fold away (like "About this font"), so the table of
        // glyphs gets the room; the choice is remembered
        let open = self.cfg.glyph_tools;
        let head = RichText::new(format!("{}  Search, print and the selected glyph", if open { "▼" } else { "▶" })).size(12.0).color(p.weak);
        if ui.add(egui::Button::new(head).frame(false)).on_hover_text(if open { "Fold away" } else { "Show" }).clicked() {
            self.cfg.glyph_tools = !open;
            self.dirty = true;
        }
        if open {
            ui.add(
                egui::TextEdit::singleline(&mut self.glyph_query)
                    .hint_text("Search glyphs: a character, a name (e.g. ampersand, e with circumflex) or U+0041")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);
            self.glyph_print_row(ui, f);
        }
        ui.add_space(6.0);
        let all = &self.glyphs.as_ref().unwrap().1;
        // a search only counts while it can be seen
        let q = if open { self.glyph_query.trim().to_lowercase() } else { String::new() };
        // Unicode names are written in capitals ("LATIN SMALL LETTER E WITH CIRCUMFLEX")
        let q_upper = q.to_uppercase();
        let idx: Vec<usize> = (0..all.len())
            .filter(|i| {
                if q.is_empty() {
                    return true;
                }
                let g = &all[*i];
                let code = format!("u+{:04x}", g.ch as u32);
                q.chars().count() == 1 && g.ch.to_lowercase().to_string() == q
                    || code.contains(q.trim_start_matches("0x"))
                    || g.name.as_ref().map(|n| n.to_lowercase().contains(&q)).unwrap_or(false)
                    || (q.chars().count() > 2 && library::unicode_block(g.ch).to_lowercase().contains(&q))
                    || (q.chars().count() > 2 && unicode_names2::name(g.ch).map(|n| n.to_string().contains(&q_upper)).unwrap_or(false))
            })
            .collect();
        if idx.is_empty() {
            ui.label(RichText::new(if all.is_empty() { "No characters found in this font." } else { "No glyph matches your search." }).color(p.weak));
            return;
        }
        let sel = self
            .glyph_sel
            .filter(|s| idx.contains(s))
            .unwrap_or_else(|| idx.iter().copied().find(|i| all[*i].ch == 'A').unwrap_or(idx[0]));
        let g = &all[sel];
        if open {
        egui::Frame::new().fill(p.card).corner_radius(CornerRadius::same(8)).stroke(Stroke::new(1.0_f32, p.line)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(130.0, 130.0), Sense::hover());
                ui.painter().hline(r.x_range(), r.center().y + 30.0, Stroke::new(1.0_f32, p.line));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, g.ch.to_string(), FontId::new(96.0, ff.clone()), p.text);
                ui.vertical(|ui| {
                    ui.add_space(14.0);
                    ui.label(RichText::new(format!("U+{:04X}", g.ch as u32)).monospace().size(15.0).color(p.text));
                    // the name in the Unicode standard; below it the glyph's own name in the font
                    // (written without spaces – that's how fonts name glyphs, e.g. "ecircumflex")
                    let uname = library::unicode_name(g.ch);
                    if let Some(u) = &uname {
                        ui.add(egui::Label::new(RichText::new(u).color(p.text).size(12.5)).wrap());
                    }
                    if let Some(n) = &g.name {
                        let same = uname.as_ref().map(|u| u.replace(' ', "").eq_ignore_ascii_case(n)).unwrap_or(false);
                        if !same {
                            ui.label(RichText::new(format!("Glyph name in the font: {n}")).color(p.weak).size(11.5))
                                .on_hover_text("The name the font itself gives this glyph – used by design apps and font tools");
                        }
                    }
                    // which character this is, counted through the whole font
                    ui.label(RichText::new(format!("{} of {} characters", sel + 1, all.len())).color(p.weak).size(12.0));
                    if ui.small_button("Copy character").clicked() {
                        ui.ctx().copy_text(g.ch.to_string());
                    }
                });
            });
        });
        ui.add_space(6.0);
        }
        // Unicode blocks present in this font
        let mut blocks: Vec<(&'static str, usize)> = vec![];
        for i in &idx {
            let b = library::unicode_block(all[*i].ch);
            match blocks.iter_mut().find(|(n, _)| *n == b) {
                Some(e) => e.1 += 1,
                None => blocks.push((b, 1)),
            }
        }
        if let Some(b) = &self.glyph_block {
            if !blocks.iter().any(|(n, _)| n == b) {
                self.glyph_block = None;
            }
        }
        let shown: Vec<usize> = idx
            .iter()
            .copied()
            .filter(|i| self.glyph_block.as_deref().map(|b| library::unicode_block(all[*i].ch) == b).unwrap_or(true))
            .collect();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("glyphblock")
                .selected_text(self.glyph_block.clone().unwrap_or_else(|| "All blocks".into()))
                .width(200.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(self.glyph_block.is_none(), "All blocks").clicked() {
                        self.glyph_block = None;
                    }
                    for (b, n) in &blocks {
                        if ui.selectable_label(self.glyph_block.as_deref() == Some(*b), format!("{b}  ({n})")).clicked() {
                            self.glyph_block = Some(b.to_string());
                        }
                    }
                });
            ui.label(RichText::new(format!("Displaying {} of {} glyphs", shown.len(), all.len())).size(11.5).color(p.weak));
        });
        ui.add_space(4.0);
        // rows: a heading per block, then the glyphs of that block
        enum Row {
            Head(&'static str),
            Cells(Vec<usize>),
        }
        let cell = 44.0;
        let cols = ((ui.available_width() / cell).floor() as usize).max(1);
        let mut rows: Vec<Row> = vec![];
        let mut cur: Option<&'static str> = None;
        let mut line: Vec<usize> = vec![];
        for gi in &shown {
            let b = library::unicode_block(all[*gi].ch);
            if cur != Some(b) {
                if !line.is_empty() {
                    rows.push(Row::Cells(std::mem::take(&mut line)));
                }
                rows.push(Row::Head(b));
                cur = Some(b);
            }
            line.push(*gi);
            if line.len() == cols {
                rows.push(Row::Cells(std::mem::take(&mut line)));
            }
        }
        if !line.is_empty() {
            rows.push(Row::Cells(line));
        }
        let mut new_sel = None;
        let mut copy: Option<String> = None;
        egui::ScrollArea::vertical().id_salt("glyphs").auto_shrink([false, false]).show_rows(ui, cell, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for r in range {
                match &rows[r] {
                    Row::Head(b) => {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), cell), Sense::hover());
                        ui.painter().text(pos2(rect.left() + 2.0, rect.bottom() - 10.0), Align2::LEFT_BOTTOM, *b, FontId::proportional(12.5), p.text);
                    }
                    Row::Cells(cells) => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            for gi in cells {
                                let gi = *gi;
                                let (rect, resp) = ui.allocate_exact_size(vec2(cell, cell), Sense::click());
                                let bg = if gi == sel {
                                    p.accent_soft
                                } else if resp.hovered() {
                                    p.hover
                                } else {
                                    p.card
                                };
                                ui.painter().rect(rect.shrink(1.0), CornerRadius::same(4), bg, Stroke::new(1.0_f32, p.line), StrokeKind::Inside);
                                ui.painter_at(rect).text(rect.center(), Align2::CENTER_CENTER, all[gi].ch.to_string(), FontId::new(22.0, ff.clone()), p.text);
                                let resp = resp.on_hover_ui(|ui| {
                                    let ch = all[gi].ch;
                                    let name = library::unicode_name(ch).or_else(|| all[gi].name.clone()).unwrap_or_default();
                                    ui.label(format!("U+{:04X}  {name}", ch as u32));
                                    ui.label(RichText::new("double-click to copy").size(11.0).weak());
                                });
                                if resp.clicked() {
                                    new_sel = Some(gi);
                                }
                                if resp.double_clicked() {
                                    copy = Some(all[gi].ch.to_string());
                                }
                                resp.context_menu(|ui| {
                                    if ui.button("Copy character").clicked() {
                                        copy = Some(all[gi].ch.to_string());
                                        ui.close_menu();
                                    }
                                    if ui.button("Copy code (U+…)").clicked() {
                                        copy = Some(format!("U+{:04X}", all[gi].ch as u32));
                                        ui.close_menu();
                                    }
                                    if ui.button("Copy HTML entity").clicked() {
                                        copy = Some(format!("&#x{:X};", all[gi].ch as u32));
                                        ui.close_menu();
                                    }
                                });
                            }
                        });
                    }
                }
            }
        });
        if new_sel.is_some() {
            self.glyph_sel = new_sel;
        }
        if let Some(c) = copy {
            ui.ctx().copy_text(c.clone());
            self.set_status(format!("Copied {c}"));
        }
    }

    fn tab_waterfall(&mut self, ui: &mut Ui, fi: usize) {
        let p = self.p();
        let f = self.face_picker(ui, fi, false);
        let face = &self.faces[f];
        let Some(ff) = self.loader.family(face.id, &face.meta.path, face.meta.index) else {
            ui.spinner();
            return;
        };
        let base = self.sample_text();
        let text = self.panel_text(fi, f, &base);
        egui::ScrollArea::both().id_salt("water").auto_shrink([false, false]).show(ui, |ui| {
            for s in [9.0, 10.0, 12.0, 14.0, 16.0, 18.0, 21.0, 24.0, 28.0, 32.0, 36.0, 42.0, 48.0, 60.0, 72.0, 96.0] {
                ui.horizontal(|ui| {
                    ui.add_sized([34.0, s * 1.2], egui::Label::new(RichText::new(format!("{s:.0}")).monospace().size(11.0).color(p.weak)));
                    ui.add(egui::Label::new(RichText::new(&text).font(FontId::new(s, ff.clone())).color(p.text)).extend());
                });
            }
        });
    }

    /// A one-page print sheet of this font: a waterfall with the name and size (each line at its
    /// real size), the sample text, the characters and paragraphs of running text.
    fn tab_print(&mut self, ui: &mut Ui, fi: usize) {
        let p = self.p();
        let f = self.face_picker(ui, fi, false);
        let before = self.cfg.print_sheet.clone();
        let busy = self.print_rx.is_some();
        let sample_line = self.sample_text();
        // every row wraps inside the panel's width: nothing here may push the panel wider (a field
        // sized from the space left over made it grow a little on every frame)
        egui::ScrollArea::vertical().id_salt("printsheet").auto_shrink([false, false]).show(ui, |ui| {
            // measured inside the scroll area, so the scroll bar's room is already taken off
            let width = ui.available_width();
            ui.set_max_width(width);
            ui.add(egui::Label::new(RichText::new("One A4 page of this style, black on white. Every size is printed at exactly that size.").size(12.0).color(p.weak)).wrap());
            ui.add_space(8.0);
            let c = &mut self.cfg.print_sheet;
            let head = |ui: &mut Ui, t: &str| {
                ui.add_space(6.0);
                ui.label(RichText::new(t).size(11.0).strong().color(p.weak));
            };
            head(ui, "WATERFALL");
            ui.checkbox(&mut c.waterfall, "Waterfall of sizes");
            ui.add_enabled_ui(c.waterfall, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(&mut c.waterfall_sample, false, "Font name and size");
                    ui.radio_value(&mut c.waterfall_sample, true, "Sample text");
                });
                ui.label(RichText::new("Sizes (pt)").color(p.weak));
                ui.horizontal(|ui| {
                    let field = (width - 100.0).clamp(80.0, 420.0);
                    ui.add(egui::TextEdit::singleline(&mut c.sizes).desired_width(field));
                    if ui.small_button("Reset").on_hover_text("6, 8, 10 … 72").clicked() {
                        c.sizes = config::SHEET_SIZES.into();
                    }
                });
            });
            head(ui, "SAMPLE TEXT");
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut c.sample, "The sample text at");
                ui.add_enabled(c.sample, egui::DragValue::new(&mut c.sample_pt).range(6.0..=72.0).speed(0.5).suffix(" pt"));
            });
            ui.add(egui::Label::new(RichText::new(format!("“{}”", sample_line.trim())).size(11.5).italics().color(p.weak)).truncate());
            ui.checkbox(&mut c.charset, "Characters: A–Z, a–z, 0–9 and punctuation");
            head(ui, "RUNNING TEXT");
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut c.lorem, "Lorem ipsum");
                ui.add_enabled(c.lorem, egui::DragValue::new(&mut c.lorem_paras).range(1..=5).suffix(" paragraphs"));
                ui.label(RichText::new("at").color(p.weak));
                ui.add_enabled(c.lorem, egui::DragValue::new(&mut c.lorem_pt).range(5.0..=24.0).speed(0.25).suffix(" pt"));
            });
            ui.add(egui::Label::new(RichText::new("Next to the small sizes, as much as the page holds.").size(11.5).color(p.weak)).wrap());
            ui.add_space(12.0);
            let c = self.cfg.print_sheet.clone();
            let nothing = !(c.waterfall && !c.size_list().is_empty()) && !c.sample && !c.charset && !c.lorem;
            ui.horizontal_wrapped(|ui| {
                let print = egui::Button::new(RichText::new("Print…").color(p.on_accent)).fill(p.accent);
                if ui.add_enabled(!busy && !nothing, print).on_hover_text("Opens the sheet in your PDF app to print it").clicked() {
                    self.print_sheet(f, false);
                }
                if ui.add_enabled(!busy && !nothing, egui::Button::new("Save as PDF…")).clicked() {
                    self.print_sheet(f, true);
                }
                if busy {
                    ui.spinner();
                }
                if ui.small_button("Defaults").clicked() {
                    self.cfg.print_sheet = config::PrintSheet::default();
                }
            });
            if nothing {
                ui.label(RichText::new("Choose at least one part to print.").size(11.5).color(p.accent));
            }
            ui.add_space(16.0);
            ui.label(RichText::new("GLYPH OVERVIEW").size(11.0).strong().color(p.weak));
            ui.add(egui::Label::new(RichText::new("Every glyph of this style at one size, with its code – on as many pages as it takes.").size(11.5).color(p.weak)).wrap());
            self.glyph_print_row(ui, f);
        });
        if self.cfg.print_sheet != before {
            self.dirty = true;
        }
    }

    fn tab_tester(&mut self, ui: &mut Ui, fi: usize) {
        let p = self.p();
        let f = self.face_picker(ui, fi, false);
        let face = &self.faces[f];
        let Some(ff) = self.loader.family(face.id, &face.meta.path, face.meta.index) else {
            ui.spinner();
            return;
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new("Size").color(p.weak));
            ui.add(egui::Slider::new(&mut self.tester_size, 8.0..=120.0).suffix(" px"));
        });
        ui.label(RichText::new("Type anything below to try the font.").color(p.weak).size(12.0));
        egui::ScrollArea::vertical().id_salt("tester").auto_shrink([false, false]).show(ui, |ui| {
            if ui
                .add(
                    egui::TextEdit::multiline(&mut self.cfg.tester_text)
                        .font(FontId::new(self.tester_size, ff))
                        .desired_width(f32::INFINITY)
                        .desired_rows(10),
                )
                .changed()
            {
                self.dirty = true;
            }
        });
    }

    fn tab_variable(&mut self, ui: &mut Ui, fi: usize) {
        let p = self.p();
        let f = self.face_picker(ui, fi, true);
        let axes = self.faces[f].meta.axes.clone();
        if axes.is_empty() {
            ui.label(RichText::new("This style has no variable axes.").color(p.weak));
            return;
        }
        ui.label(RichText::new("Move the sliders to explore every in-between style of this variable font.").color(p.weak).size(12.0));
        ui.add_space(4.0);
        egui::Grid::new("axes").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            for a in &axes {
                let v = self.var_values.entry(a.tag.clone()).or_insert(a.def);
                ui.label(RichText::new(format!("{} ({})", a.name, a.tag)).color(p.text));
                ui.add(egui::Slider::new(v, a.min..=a.max).fixed_decimals(0));
                ui.end_row();
            }
        });
        if ui.small_button("Reset").clicked() {
            self.var_values.clear();
        }
        ui.add_space(8.0);
        let vars: Vec<(String, f32)> = axes.iter().map(|a| (a.tag.clone(), *self.var_values.get(&a.tag).unwrap_or(&a.def))).collect();
        let text: String = {
            let t = if self.cfg.preview_text.is_empty() { "Handgloves" } else { &self.cfg.preview_text };
            t.chars().take(60).collect()
        };
        let key = activation::fnv(&format!("{}{:?}{}{:?}", self.faces[f].id, vars, text, self.cfg.theme));
        if self.var_tex.as_ref().map(|t| t.0) != Some(key) {
            let face = &self.faces[f];
            if let Some(img) = library::render_line(&face.meta.path, face.meta.index, &text, 64.0, &vars, p.text) {
                let tex = ui.ctx().load_texture("var-preview", img, egui::TextureOptions::LINEAR);
                self.var_tex = Some((key, tex));
            }
        }
        if let Some((_, tex)) = &self.var_tex {
            let sz = tex.size_vec2();
            let scale = (ui.available_width() / sz.x).clamp(0.4, 1.0);
            egui::ScrollArea::horizontal().id_salt("varimg").show(ui, |ui| {
                ui.image(egui::load::SizedTexture::new(tex.id(), sz * scale));
            });
        }
    }

    fn tab_info(&mut self, ui: &mut Ui, fi: usize, acts: &mut Vec<Action>) {
        let p = self.p();
        let f = self.face_picker(ui, fi, false);
        let m = self.faces[f].meta.clone();
        egui::ScrollArea::vertical().id_salt("info").auto_shrink([false, false]).show(ui, |ui| {
            let row = |ui: &mut Ui, k: &str, v: &str| {
                if v.is_empty() {
                    return;
                }
                ui.label(RichText::new(k).color(p.weak).size(12.0));
                ui.add(egui::Label::new(RichText::new(v).color(p.text).size(12.5)).wrap());
                ui.end_row();
            };
            egui::Grid::new("infogrid").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                row(ui, "Family", &m.family);
                row(ui, "Style", &m.style);
                row(ui, "Full name", &m.full_name);
                row(ui, "PostScript", &m.postscript);
                row(ui, "Version", &m.version);
                row(ui, "Designer", &m.designer);
                row(ui, "Foundry", &m.manufacturer);
                row(ui, "Website", &m.url);
                row(ui, "Format", &m.format);
                row(ui, "Weight", &format!("{} ({})", m.weight, weight_name(m.weight)));
                row(ui, "Width", &m.width.to_string());
                row(ui, "Italic", if m.italic { "Yes" } else { "No" });
                row(ui, "Monospace", if m.monospace { "Yes" } else { "No" });
                row(ui, "Glyphs", &m.glyph_count.to_string());
                row(ui, "File size", &human_size(m.file_size));
                row(ui, "File", &m.path.display().to_string());
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Show in folder").clicked() {
                    acts.push(Action::ShowInFolder(m.path.clone()));
                }
                if !m.postscript.is_empty() && ui.button("Copy PostScript name").clicked() {
                    acts.push(Action::Copy(m.postscript.clone()));
                }
                if ui.button("Copy CSS").clicked() {
                    acts.push(Action::ExportCss(vec![fi], m.family.clone()));
                }
                if ui.button("Print specimen").clicked() {
                    acts.push(Action::Specimen(vec![fi], m.family.clone()));
                }
            });
            if !m.axes.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new("VARIABLE AXES").size(11.0).strong().color(p.weak));
                for a in &m.axes {
                    ui.label(format!("{} ({}) — {:.0} to {:.0}, default {:.0}", a.name, a.tag, a.min, a.max, a.def));
                }
            }
            if !m.features.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new("OPENTYPE FEATURES").size(11.0).strong().color(p.weak));
                ui.horizontal_wrapped(|ui| {
                    for t in &m.features {
                        let nm = library::feature_name(t);
                        let r = egui::Frame::new()
                            .fill(p.input)
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| ui.label(RichText::new(t).monospace().size(11.5).color(p.text)));
                        if !nm.is_empty() {
                            r.response.on_hover_text(nm);
                        }
                    }
                });
            }
            for (k, v) in [("DESCRIPTION", &m.description), ("COPYRIGHT", &m.copyright)] {
                if !v.is_empty() {
                    ui.add_space(10.0);
                    ui.label(RichText::new(k).size(11.0).strong().color(p.weak));
                    ui.add(egui::Label::new(RichText::new(v.as_str()).size(12.0).color(p.text)).wrap());
                }
            }
            let _ = (pos2(0.0, 0.0), Rect::NOTHING);
        });
    }
}
