//! Settings › Duplicates: every font that is in the library more than once (the same font in
//! several files), so the person can pick the copies to delete. Fonts installed on the computer
//! are left out – they are never offered for deletion here.

use super::*;
use egui::{RichText, Ui};
use std::collections::BTreeMap;

/// One font with all its copies (files), the oldest first.
struct Group {
    /// "Arial MT Pro Regular"
    name: String,
    /// (file, folder name, size in bytes, added – seconds, active)
    files: Vec<(PathBuf, String, u64, u64, bool)>,
}

fn human_size(b: u64) -> String {
    if b > 1_000_000 {
        format!("{:.1} MB", b as f64 / 1_000_000.0)
    } else {
        format!("{:.0} KB", b as f64 / 1000.0)
    }
}

impl FontCraftApp {
    /// The fonts with more than one file in the library – installed fonts left out. A font counts
    /// as the same when its PostScript name (or full name and style) is the same.
    fn duplicate_list(&self) -> Vec<Group> {
        let mut by_key: BTreeMap<String, Group> = BTreeMap::new();
        for f in &self.faces {
            if f.system {
                continue;
            }
            let m = &f.meta;
            let key = library::font_key(&m.postscript, &m.full_name, &m.style);
            let g = by_key.entry(key).or_insert_with(|| Group {
                name: if m.full_name.trim().is_empty() { format!("{} {}", m.family, m.style) } else { m.full_name.trim().to_string() },
                files: vec![],
            });
            if g.files.iter().any(|(p, ..)| *p == m.path) {
                continue;
            }
            let folder = m.path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let added = self.cfg.added.get(&f.path_key).copied().unwrap_or(0);
            let active = self.cfg.active.contains(&f.path_key);
            g.files.push((m.path.clone(), folder, m.file_size, added, active));
        }
        let mut out: Vec<Group> = by_key.into_values().filter(|g| g.files.len() > 1).collect();
        for g in &mut out {
            g.files.sort_by_key(|(p, _, _, added, _)| (*added, p.clone()));
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    pub(super) fn settings_duplicates(&mut self, ui: &mut Ui, p: &Pal) {
        let groups = self.duplicate_list();
        let note = |ui: &mut Ui, s: &str| {
            ui.add(egui::Label::new(RichText::new(s).size(12.0).color(p.weak)).wrap());
        };
        note(
            ui,
            "Fonts that are in your library more than once – the same font in several files, for example in two project folders. \
             Tick the copies you want to delete. Fonts installed on this computer are not listed.",
        );
        ui.add_space(8.0);
        if groups.is_empty() {
            ui.label(RichText::new("No duplicate fonts in your library.").color(p.text));
            return;
        }
        // only marks of files that are still duplicates count
        let all: BTreeSet<String> = groups.iter().flat_map(|g| g.files.iter().map(|f| f.0.to_string_lossy().to_string())).collect();
        self.dup_marked.retain(|k| all.contains(k));
        let copies: usize = groups.iter().map(|g| g.files.len() - 1).sum();
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} font{} with {} extra cop{}",
                    groups.len(),
                    if groups.len() == 1 { "" } else { "s" },
                    copies,
                    if copies == 1 { "y" } else { "ies" }
                ))
                .color(p.text),
            );
            ui.add_space(12.0);
            if ui.button("Tick all but the oldest copy").on_hover_text("For every font, keep the copy that came into FontCraft first").clicked() {
                self.dup_marked.clear();
                for g in &groups {
                    for f in g.files.iter().skip(1) {
                        self.dup_marked.insert(f.0.to_string_lossy().to_string());
                    }
                }
            }
            if ui.button("Untick all").clicked() {
                self.dup_marked.clear();
            }
        });
        ui.add_space(6.0);
        let mut show: Option<PathBuf> = None;
        for g in &groups {
            ui.add_space(8.0);
            ui.label(RichText::new(&g.name).strong().color(p.text));
            let all_marked = g.files.iter().all(|f| self.dup_marked.contains(&f.0.to_string_lossy().to_string()));
            for (path, folder, size, added, active) in &g.files {
                let key = path.to_string_lossy().to_string();
                ui.horizontal(|ui| {
                    let mut on = self.dup_marked.contains(&key);
                    if ui.checkbox(&mut on, RichText::new(folder).color(p.text)).changed() {
                        if on {
                            self.dup_marked.insert(key.clone());
                        } else {
                            self.dup_marked.remove(&key);
                        }
                    }
                    let mut info = vec![human_size(*size)];
                    if *added > 0 {
                        info.push(format!("added {}", super::facts::date_of(*added)));
                    }
                    if *active {
                        info.push("active".into());
                    }
                    ui.label(RichText::new(info.join("  ·  ")).size(11.5).color(p.weak));
                    if ui.small_button("Show").on_hover_text("Show the file in its folder").clicked() {
                        show = Some(path.clone());
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.add(egui::Label::new(RichText::new(path.display().to_string()).size(11.0).color(p.weak)).truncate())
                        .on_hover_text(path.display().to_string());
                });
            }
            if all_marked {
                ui.label(RichText::new("⚠ All copies of this font are ticked – it would be gone from your library.").size(11.5).color(p.accent));
            }
        }
        if let Some(path) = show {
            activation::show_in_folder(&path);
        }
        // the action, at the end and always visible on the page
        ui.add_space(16.0);
        ui.separator();
        let n = self.dup_marked.len();
        ui.horizontal(|ui| {
            let b = egui::Button::new(RichText::new(format!("Delete {n} ticked file{}…", if n == 1 { "" } else { "s" })).color(p.on_accent)).fill(p.accent);
            if ui.add_enabled(n > 0, b).on_hover_text("Asks once more before anything is deleted").clicked() {
                let files: Vec<PathBuf> = self.dup_marked.iter().map(PathBuf::from).collect();
                let title = format!("Delete {n} duplicate font file{}?", if n == 1 { "" } else { "s" });
                self.dup_marked.clear();
                self.show_settings = false;
                self.show_delete(title, vec![], files, vec![]);
            }
            ui.label(RichText::new("The files are deleted from your disk.").size(11.5).color(p.weak));
        });
    }
}
