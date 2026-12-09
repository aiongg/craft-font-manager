//! The sample bar under the library: the sample text every family shows, how many families the
//! view shows, hides and has selected (or how far the library has read its folders), and the
//! Samples menu.

use craft::egui::Ui;
use craft::ui::bars::{Bar, BarKind, StatusMessage, StatusProgress};
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Gap, Props as _, Show as _, ShowContainer as _, Sizing, Trigger};
use craft::ui::display::Divider;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::env::Env;
use craft::ui::text::TextField;

use super::{Library, samples};
use crate::words::LibraryWords;

/// The version of what the sample bar shows: the counts and the reading progress. The sample
/// text is a bound value the shell follows itself.
pub fn version(library: &Library) -> u64 {
    let (shown, selected) = library.shown;
    let progress = library.status().progress.map_or(0, |p| (p.done as u64) << 32 | p.total as u64);
    ((shown as u64) << 32 | selected as u64) ^ progress.rotate_left(16) ^ (library.hidden as u64).rotate_left(48)
}

/// Shows the sample bar.
pub fn show(ui: &mut Ui, library: &mut Library) {
    let env = Env::of(ui);
    let words = env.words::<LibraryWords>().clone();
    let format = env.format();
    let progress = library.status().progress;
    let counts = progress.is_none().then(|| {
        let (shown, selected) = (library.shown.0 as u64, library.shown.1 as u64);
        let mut text = words.shown_families.text(shown, &format.integer(shown)).to_string();
        let hidden = library.hidden as u64;
        if hidden > 0 {
            text.push_str(words.detail_join.as_str());
            text.push_str(&words.hidden_families.text(hidden, &format.integer(hidden)));
        }
        if selected > 0 {
            text.push_str(words.detail_join.as_str());
            text.push_str(&words.selected_families.text(selected, &format.integer(selected)));
        }
        text
    });
    let reading = progress.map(|p| {
        let (done, total) = (format.integer(p.done as u64), format.integer(p.total as u64));
        let fraction = if p.total > 0 { Some(p.done as f32 / p.total as f32) } else { None };
        (words.reading.fill(&[("done", &done), ("total", &total)]).to_string(), fraction)
    });
    let mut picked = None;
    let view = &mut library.view;
    Bar::new(words.sample_bar.clone(), BarKind::Tool)
        .gap(Gap::Item)
        .trailing(|ui, _| {
            if let Some(text) = &counts {
                StatusMessage::new(text.clone()).show(ui);
            }
            if let Some((text, fraction)) = &reading {
                StatusProgress::new(text.clone(), *fraction).show(ui);
            }
            let opener = Button::new(words.samples.clone()).show(ui);
            Menu::new(words.samples.clone()).opened_by(&opener.response, Trigger::Click).show(ui, |ui, _| {
                for (text, label) in [(samples::PANGRAM, &words.sentence), (samples::ALPHABET, &words.alphabet), (samples::NUMERALS, &words.numerals)]
                {
                    if MenuItem::new(label.clone()).show(ui).ran {
                        picked = Some(text.to_owned());
                    }
                }
                Menu::submenu_row(ui, words.by_script.clone(), |ui, _| {
                    for code in samples::SCRIPTS {
                        if MenuItem::new(words.script_name(code)).show(ui).ran {
                            picked = samples::for_script(code).map(str::to_owned);
                        }
                    }
                });
                Divider::horizontal().show(ui);
                if MenuItem::new(words.sample_own.clone()).show(ui).ran {
                    picked = Some(String::new());
                }
            });
        })
        .show(ui, |ui, _| {
            TextField::new(words.sample.clone(), Bind::bound(&mut view.sample))
                .placeholder(words.sample_own.clone())
                .sizing(Sizing::FillWidth)
                .show(ui);
        });
    if let Some(text) = picked {
        library.view.sample = text;
    }
}
