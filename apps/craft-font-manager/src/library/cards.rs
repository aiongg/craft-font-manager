//! A family's tile, as a list row or a grid card. The caption line sits in a band at the top of
//! the picture, over the sample: the tile grid has no caption place above a picture, so the tiles
//! keep no caption of their own, and their name and detail stay their accessible name and
//! description. The activation mark starts the line in its own colour, drawn rather than a tile
//! badge, whose plate would dim it; the favourite star, or while comparing the family's number in
//! the comparison, takes the line's end, where the hover actions show.
//!
//! A row's line reads: the name, the styles and category in muted words, the user's tags as
//! chips, and the source at the end, in the same place on every row. A card's reads: the name,
//! the source and the styles.

use std::ops::RangeInclusive;

use craft::behavior::IconId;
use craft::egui::{Pos2, Rect, Vec2};
use craft::i18n::{Direction, Format};
use craft::theme::variant::Tone;
use craft::ui::list::ThumbAspect;
use craft::ui::primitives::{ContentPainterCx, Draw, IconSpec, PaintShape, StrokeWidth, TextRun};
use craft::ui::runtime::env::Label;
use craft::ui::style::{DataColor, StyleColor, StyleCx, TypeRole, UiTokens};
use craft::ui::tile_grid::{BadgeKind, Tile};
use craft_font_library::traits::TAG_VARIABLE;
use craft_font_library::{ActivationIndex, Category, FaceRecord, Family, FamilyActivity, FamilyKey, MarkId, MarksIndex, Snapshot};

use super::commands::LibraryCommand;
use super::faces::{FaceLoader, Sample, Shown, paint_line, paint_wrapped_sample, sample_face};
use super::marks_ui::FamilyMarks;
use super::samples;
use super::sources::Sources;
use super::view::tag_words;
use crate::prefs::{Layout, LibraryView};
use crate::words::LibraryWords;

/// A list row's sample band, as a multiple of the sample size.
const LIST_BAND: f32 = 1.6;
/// The most of a row's caption line its source takes, and the least it gives way to.
const SOURCE_MOST: f32 = 0.4;
const SOURCE_LEAST: f32 = 0.25;
/// A card's wish width, as a multiple of the sample size.
const CARD_EMS: f32 = 7.0;
/// The widest card, as a multiple of the theme's card thumbnail; the narrowest is one.
const CARD_MOST: f32 = 3.0;
/// The sample lines a card has room for at least.
const CARD_LINES: f32 = 2.0;
/// A sample line's height as a multiple of its size: room for the line gap of most faces.
const LINE_HEIGHT: f32 = 1.4;

/// The columns of a grid `room` wide whose cards wish to be `CARD_EMS` times the sample size
/// `points` wide, within `widths`, with `gap` between them: as many wish widths as fit, and one
/// at least.
pub(super) fn grid_columns(room: f32, points: f32, widths: RangeInclusive<f32>, gap: f32) -> usize {
    let wish = (points * CARD_EMS).clamp(*widths.start(), *widths.end()).max(1.0);
    let fit = ((room + gap) / (wish + gap)).floor();
    if fit.is_finite() && fit >= 1.0 { fit as usize } else { 1 }
}

/// How the families' tiles are shaped for a grid of a given width.
#[derive(Clone, Copy)]
pub(super) struct Shape {
    /// List rows or grid cards.
    pub layout: Layout,
    /// The columns: one for list rows.
    pub columns: usize,
    /// The picture's width over its height.
    pub aspect: f32,
}

impl Shape {
    /// The tiles of `layout` for a grid `width` wide at the sample size `points`. A row's picture
    /// is the caption band over a sample band `LIST_BAND` sizes high; a card's holds the caption
    /// band over at least `CARD_LINES` sample lines.
    pub(super) fn of(style: &StyleCx<'_>, layout: Layout, width: f32, points: f32) -> Shape {
        let tokens = style.tokens;
        let card = layout == Layout::Tiles;
        let band = Band::of(tokens, card);
        // The grid's equal columns share the width less their gaps, and a tile adds its inset on
        // each side of its picture.
        let (columns, gap) = if card {
            let least = tokens.size.thumb.card;
            let gap = tokens.space.gap.section;
            (grid_columns(width, points, least..=least * CARD_MOST, gap), gap)
        } else {
            (1, 0.0)
        };
        let cell = (width - (columns - 1) as f32 * gap) / columns as f32;
        let picture = (cell - 2.0 * band.inset).max(1.0);
        let sample = if card { CARD_LINES * LINE_HEIGHT * points + 2.0 * tokens.space.gap.tight } else { LIST_BAND * points };
        Shape { layout, columns, aspect: picture / (band.height + sample) }
    }
}

/// The caption band at the top of a tile's picture.
struct Band {
    /// The room between the picture's edges and the line, as the tile insets its badges.
    inset: f32,
    /// The height of a tile badge, the caption line centred on it.
    badge: f32,
    /// The band's height, from the picture's top.
    height: f32,
}

impl Band {
    fn of(tokens: &UiTokens, card: bool) -> Band {
        // A tile insets its badges by its own padding: a card's control padding, a bare tile's
        // tight gap.
        let inset = if card { tokens.space.pad.control } else { tokens.space.gap.tight };
        let caption = tokens.typography.get(TypeRole::Caption).line_height;
        let label = tokens.typography.get(TypeRole::Label).line_height;
        let badge = tokens.size.icon.md.max(caption + 2.0 * tokens.space.pad.chip).max(label);
        Band { inset, badge, height: inset + badge + tokens.space.gap.tight }
    }
}

/// What every family's tile reads.
pub(super) struct Card<'a> {
    pub snapshot: &'a Snapshot,
    pub view: &'a LibraryView,
    pub loader: &'a FaceLoader,
    pub words: &'a LibraryWords,
    pub format: &'a Format,
    pub shape: Shape,
    /// The marks of the shown families.
    pub marks: &'a FamilyMarks,
    /// The shown view is a tag.
    pub in_tag: bool,
    /// Each family's activation.
    pub activation: &'a ActivationIndex,
    /// The user's tags, in the sidebar's order.
    pub user_tags: &'a [(MarkId, String)],
    /// Which faces the user's tags hold.
    pub index: &'a MarksIndex,
    /// Where each family comes from.
    pub sources: &'a Sources,
    /// The compared families, in order, while comparing; else none.
    pub compared: &'a [FamilyKey],
}

impl<'a> Card<'a> {
    /// The tile of `family`: a caption line with its activation, name, number of styles,
    /// category, source and (a list row's) tags and its favourite star, over its sample in its
    /// own face. Its description names all of these and the file format and automatic tags too.
    pub(super) fn tile(&self, family: &'a Family) -> Tile<'a> {
        let words = self.words;
        let card = self.shape.layout == Layout::Tiles;
        let face = sample_face(self.snapshot, family);
        let faces = self.snapshot.faces_of(family);
        let count = u64::from(family.faces.end - family.faces.start);
        let styles = words.styles.text(count, &self.format.integer(count)).to_string();
        let file = face.and_then(|face| file_format(self.snapshot, face));
        let holds = |id: &MarkId| self.index.members(*id).is_some_and(|members| faces.iter().any(|face| members.contains(&face.id)));
        let chips: Vec<String> = self.user_tags.iter().filter(|(id, _)| holds(id)).map(|(_, name)| name.clone()).collect();
        let auto: Vec<&str> = tag_words(family.auto_tags, words).map(Label::as_str).collect();
        let partly = self.marks.is_partial(&family.key).then(|| if self.in_tag { &words.partly_tag } else { &words.partly_collection }.as_str());
        let favourite = self.marks.is_favourite(&family.key);
        // A row's muted run: styles, category, and whether the family is variable. A card's line
        // is short: its styles alone.
        let join = words.detail_join.as_str();
        let run = if card {
            styles.clone()
        } else {
            let category = (family.category != Category::Other).then(|| words.category_name(family.category).as_str());
            let variable = (family.auto_tags & TAG_VARIABLE != 0).then(|| words.tag_variable.as_str());
            [Some(styles.as_str()), category, variable].into_iter().flatten().collect::<Vec<_>>().join(join)
        };

        // The activation mark is painted at the caption's start, so its words end the description.
        let installed = family.installed_origin();
        let Mark { kind, tone, quiet, tip } = if installed.is_some() {
            Mark::installed(words)
        } else {
            activation_mark(&self.activation.of(self.snapshot, &family.key), words, self.format)
        };
        let source = self.sources.family(&family.key);
        let mut detail = vec![styles];
        detail.extend(file);
        detail.extend(source.map(str::to_owned));
        detail.extend(chips.iter().cloned());
        detail.extend(auto.iter().map(|word| (*word).to_owned()));
        detail.extend(partly.map(str::to_owned));
        if favourite {
            detail.push(words.favourite_mark.as_str().to_owned());
        }
        let compared = self.compared.iter().position(|key| *key == family.key).map(|at| self.format.integer(at as u64 + 1));
        if let Some(at) = &compared {
            let total = self.format.integer(self.compared.len() as u64);
            detail.push(words.compare_place.fill(&[("at", at), ("total", &total)]).to_string());
        }
        detail.push(tip.as_str().to_owned());
        let mut tile = Tile::new(family.name.to_string()).detail(detail.join(join));

        let name = &[("family", &*family.name)];
        tile = if favourite {
            tile.action_named(IconId::new("star_filled"), LibraryCommand::ToggleFavourite, words.unfavourite_family.fill(name))
        } else {
            tile.action_named(IconId::new("star"), LibraryCommand::ToggleFavourite, words.favourite_family.fill(name))
        };

        let chips = if card { Vec::new() } else { chips };
        let caption = Caption { mark: (kind, tone), quiet, name: &family.name, run, source, partly, chips, favourite, compared, card };
        let text = samples::for_family(&self.view.sample, family.scripts, &family.own_sample, samples::Pick::of(self.view));
        let (snapshot, loader, points) = (self.snapshot, self.loader, self.view.size);
        let (inverted, align) = (self.view.inverted, self.view.align);
        tile.thumb(ThumbAspect::from_ratio(self.shape.aspect), move |cx, rect| {
            let style = cx.style_cx();
            let tokens = style.tokens;
            let band = caption.paint(cx, rect);
            let area = Rect::from_min_max(
                Pos2::new(rect.left() + band.inset, rect.top() + band.height),
                Pos2::new(rect.right() - band.inset, rect.bottom()),
            );
            if area.width() <= 0.0 || area.height() <= 0.0 {
                return;
            }
            let (ink, note) = if inverted {
                let fill = Rect::from_min_max(Pos2::new(rect.left(), area.top()), rect.max);
                cx.with_draw(|draw| {
                    draw.fill(&PaintShape::Rect(fill, UiTokens::corner(tokens.shape.radius.sm)), style.color(tokens.color.surface.inverse))
                });
                let ink = style.color(tokens.color.text.on_inverse);
                (ink, ink)
            } else {
                (style.color(tokens.color.text.normal), style.color(tokens.color.text.muted))
            };
            let shown = face.map_or(Shown::Unavailable, |face| loader.shown(cx, snapshot, face));
            match shown {
                Shown::Ready(font) => {
                    let sample = Sample::new(text, &font, points, DataColor::new(ink.egui()));
                    if card { paint_wrapped_sample(cx, area, sample, align) } else { paint_line(cx, area, sample, align) }
                }
                // The sample shows once the face lands; the registry wakes the window.
                Shown::Loading => {}
                Shown::TooLarge => stand_in(cx, area, &family.name, &words.too_large, (ink, note)),
                Shown::Unavailable => stand_in(cx, area, &family.name, &words.unreadable, (ink, note)),
            }
        })
    }
}

/// A tile's caption line: what it shows, in reading order.
struct Caption<'a> {
    /// The activation mark, a glyph or words, and its tone.
    mark: (BadgeKind, Tone),
    /// The mark takes the quiet ink of a mark that can't be changed: nothing in the family can be
    /// activated.
    quiet: bool,
    name: &'a str,
    /// The styles, and a row's category, in muted words.
    run: String,
    /// Where the family comes from, in muted words: a row's line ends with it, a card's follows
    /// the name with it.
    source: Option<&'a str>,
    partly: Option<&'a str>,
    /// The user's tags, as chips.
    chips: Vec<String>,
    favourite: bool,
    /// The family's place in the comparison while comparing, as its numbered mark shows it.
    compared: Option<String>,
    card: bool,
}

impl Caption<'_> {
    /// Paints the line in the band at the top of `rect`, from the activation mark to before
    /// the favourite star, cut at its end where it doesn't fit; returns the band.
    fn paint(&self, cx: &ContentPainterCx<'_>, rect: Rect) -> Band {
        let style = cx.style_cx();
        let tokens = style.tokens;
        let band = Band::of(tokens, self.card);
        let (gap, tight) = (tokens.space.gap.inline, tokens.space.gap.tight);
        // The hover actions sit in the end corner a tight gap further in than the band's inset.
        let action = style.button_height().max(tokens.size.icon.md);
        let start = band.inset;
        let end = band.inset + tight + action + gap;
        let rtl = style.direction == Direction::Rtl;
        let (left, right) = if rtl { (end, start) } else { (start, end) };
        let mut line = Line {
            from: rect.left() + left,
            to: rect.right() - right,
            used: 0.0,
            rtl,
            centre: rect.top() + band.inset + band.badge / 2.0,
            full: false,
        };
        let normal = style.color(tokens.color.text.normal);
        let muted = style.color(tokens.color.text.muted);
        // Shape and words carry the activation; the tone only adds to them. A neutral mark takes
        // the text colour, so the empty circle reads as clearly as a filled one. A quiet mark
        // takes the meaningful-mark grey, lighter than any text but held to the non-text minimum.
        let (mark, tone) = &self.mark;
        let ink = match tone {
            _ if self.quiet => style.color(tokens.color.line.mark),
            Tone::Neutral => normal,
            _ => style.tone(*tone),
        };
        cx.with_draw(|draw| {
            match mark {
                BadgeKind::Glyph(icon) => line.icon(draw, icon, ink, tokens.size.icon.md, gap),
                BadgeKind::Text(text) => line.text(draw, text.as_str(), TypeRole::Caption, ink, gap),
                _ => {}
            }
            if self.card {
                line.text(draw, self.name, TypeRole::Label, normal, gap);
                for word in self.source.into_iter().chain([self.run.as_str()]) {
                    line.text(draw, word, TypeRole::Caption, muted, gap);
                }
            } else {
                if let Some(source) = self.source {
                    let room = self.source_room(draw, &style, source, line.left(), gap);
                    if room >= tokens.size.icon.md {
                        line.end(draw, source, muted, room, gap);
                    }
                }
                line.text(draw, self.name, TypeRole::Label, normal, gap);
                line.text(draw, &self.run, TypeRole::Caption, muted, gap);
                for chip in &self.chips {
                    line.chip(draw, chip, &style, gap);
                }
                if let Some(word) = self.partly {
                    line.text(draw, word, TypeRole::Caption, muted, gap);
                }
            }
            // A compared family's number takes the star's place while comparing.
            let side = tokens.size.icon.md;
            let x = if rtl { rect.left() + band.inset + tight + action / 2.0 } else { rect.right() - band.inset - tight - action / 2.0 };
            if let Some(number) = &self.compared {
                let centre = Pos2::new(x, line.centre);
                draw.fill(&PaintShape::Circle(centre, side / 2.0), style.color(tokens.color.accent.solid));
                let run = TextRun::new(number.as_str()).role(TypeRole::Caption).color(style.color(tokens.color.text.on_accent));
                let layout = draw.layout(&run, f32::INFINITY);
                let baseline = draw.line_baseline(line.centre, TypeRole::Caption);
                draw.galley(Pos2::new(centre.x - layout.size().x / 2.0, baseline - layout.first_baseline), &layout);
            } else if self.favourite {
                let at = Rect::from_center_size(Pos2::new(x, line.centre), Vec2::splat(side));
                draw.icon(at, &IconSpec::from(IconId::new("star_filled")));
            }
        });
        band
    }

    /// The width a row's `source` takes at the end of a line with `room` left: what it needs, up
    /// to `SOURCE_MOST` of the room; when the other parts need more, it gives way to them down to
    /// `SOURCE_LEAST` of the room, and always to the name.
    fn source_room(&self, draw: &Draw<'_>, style: &StyleCx<'_>, source: &str, room: f32, gap: f32) -> f32 {
        let width = |text: &str, role: TypeRole| draw.layout(&TextRun::new(text).role(role), f32::INFINITY).size().x;
        let pad = 2.0 * style.tokens.space.gap.tight;
        let name = width(self.name, TypeRole::Label) + gap;
        let others = name
            + width(&self.run, TypeRole::Caption)
            + gap
            + self.chips.iter().map(|chip| width(chip, TypeRole::Caption) + pad + gap).sum::<f32>()
            + self.partly.map_or(0.0, |word| width(word, TypeRole::Caption) + gap);
        let need = width(source, TypeRole::Caption);
        let (most, least) = (need.min(room * SOURCE_MOST), need.min(room * SOURCE_LEAST));
        (room - others - gap).clamp(least, most).min(room - name - gap).max(0.0)
    }
}

/// The caption line as it fills: the room between `from` and `to`, of which `used` is taken from
/// the reading start, and the line's centre.
struct Line {
    from: f32,
    to: f32,
    used: f32,
    rtl: bool,
    centre: f32,
    /// A part was cut: the line has no more room.
    full: bool,
}

impl Line {
    /// The room left on the line.
    fn left(&self) -> f32 {
        (self.to - self.from - self.used).max(0.0)
    }

    /// The left edge of a part `width` wide placed next on the line.
    fn place(&mut self, width: f32, gap: f32) -> f32 {
        let x = if self.rtl { self.to - self.used - width } else { self.from + self.used };
        self.used += width + gap;
        x
    }

    /// Paints `icon` `side` square next on the line in `color`.
    fn icon(&mut self, draw: &Draw<'_>, icon: &IconId, color: StyleColor, side: f32, gap: f32) {
        let x = self.place(side, gap);
        let at = Rect::from_center_size(Pos2::new(x + side / 2.0, self.centre), Vec2::splat(side));
        draw.icon(at, &IconSpec::from(icon.clone()).color(color));
    }

    /// Paints `text` next on the line, cut with an ellipsis where the line ends.
    fn text(&mut self, draw: &Draw<'_>, text: &str, role: TypeRole, color: StyleColor, gap: f32) {
        if self.full || text.is_empty() {
            return;
        }
        let run = TextRun::new(text).role(role).color(color);
        let mut layout = draw.layout(&run, f32::INFINITY);
        if layout.size().x > self.left() {
            self.full = true;
            layout = draw.layout(&run.elide(), self.left());
        }
        let baseline = draw.line_baseline(self.centre, TypeRole::Label);
        let x = self.place(layout.size().x, gap);
        draw.galley(Pos2::new(x, baseline - layout.first_baseline), &layout);
    }

    /// Paints `text` at the line's end in `color`, cut with an ellipsis to `room`, and keeps the
    /// rest of the line before it.
    fn end(&mut self, draw: &Draw<'_>, text: &str, color: StyleColor, room: f32, gap: f32) {
        let run = TextRun::new(text).role(TypeRole::Caption).color(color);
        let mut layout = draw.layout(&run, f32::INFINITY);
        if layout.size().x > room {
            layout = draw.layout(&run.elide(), room);
        }
        let width = layout.size().x;
        let x = if self.rtl {
            self.from += width + gap;
            self.from - width - gap
        } else {
            self.to -= width + gap;
            self.to + gap
        };
        let baseline = draw.line_baseline(self.centre, TypeRole::Label);
        draw.galley(Pos2::new(x, baseline - layout.first_baseline), &layout);
    }

    /// Paints `text` next on the line in an outlined chip; a chip that doesn't fit whole is left
    /// out and ends the line.
    fn chip(&mut self, draw: &Draw<'_>, text: &str, style: &StyleCx<'_>, gap: f32) {
        if self.full {
            return;
        }
        let tokens = style.tokens;
        let pad = tokens.space.gap.tight;
        let run = TextRun::new(text).role(TypeRole::Caption).color(style.color(tokens.color.text.normal));
        let layout = draw.layout(&run, f32::INFINITY);
        let width = layout.size().x + 2.0 * pad;
        if width > self.left() {
            self.full = true;
            return;
        }
        let height = layout.size().y + 2.0 * tokens.space.pad.chip;
        let x = self.place(width, gap);
        let rect = Rect::from_min_size(Pos2::new(x, self.centre - height / 2.0), Vec2::new(width, height));
        draw.stroke(&PaintShape::Rect(rect, UiTokens::corner(tokens.shape.radius.sm)), StrokeWidth::Thin, style.color(tokens.color.line.outline));
        let baseline = draw.line_baseline(self.centre, TypeRole::Label);
        draw.galley(Pos2::new(x + pad, baseline - layout.first_baseline), &layout);
    }
}

/// A family's activation mark: its glyph or words, tone and description, and whether it takes
/// the quiet ink of a mark activation can't change.
struct Mark {
    kind: BadgeKind,
    tone: Tone,
    quiet: bool,
    tip: Label,
}

impl Mark {
    /// The mark of a family nothing of which can be activated, because what it holds is installed
    /// on the system: a quiet checked circle, always available.
    fn installed(words: &LibraryWords) -> Mark {
        Mark { kind: BadgeKind::Glyph(IconId::new("success")), tone: Tone::Neutral, quiet: true, tip: words.badge_installed_tip.clone() }
    }
}

/// The mark of a family's activation, from its library faces: an empty circle when nothing is
/// active, a filled mark when every face that can be is active, the count of active faces when
/// some are, a clock while a change is pending. A family with nothing to activate but installed
/// faces takes the quiet installed mark. A wanted face that isn't active turns it to the warning
/// tone, with a glyph and a name that say so.
fn activation_mark(activity: &FamilyActivity, words: &LibraryWords, format: &Format) -> Mark {
    let (on, total) = (activity.on(), activity.activatable());
    if total == 0 && activity.installed > 0 && activity.pending == 0 && !activity.needs_attention() {
        return Mark::installed(words);
    }
    let counts = [("on", format.integer(on)), ("total", format.integer(total))];
    let counts: Vec<(&str, &str)> = counts.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let partly = words.badge_partly.fill(&counts).to_string();
    let (kind, tip) = if activity.pending > 0 {
        (BadgeKind::Glyph(IconId::new("clock")), words.badge_pending.clone())
    } else if total > 0 && on >= total {
        (BadgeKind::Glyph(IconId::new("success")), words.badge_active.clone())
    } else if on > 0 {
        (BadgeKind::Text(Label::from(words.badge_count.fill(&counts).to_string())), Label::from(partly.clone()))
    } else if activity.needs_attention() {
        (BadgeKind::Glyph(IconId::new("warning")), words.badge_attention.clone())
    } else {
        (BadgeKind::Glyph(IconId::new("circle")), words.badge_inactive.clone())
    };
    if !activity.needs_attention() {
        let tone = if matches!(kind, BadgeKind::Glyph(_)) && on > 0 { Tone::Good } else { Tone::Neutral };
        return Mark { kind, tone, quiet: false, tip };
    }
    let kind = if matches!(kind, BadgeKind::Text(_)) { kind } else { BadgeKind::Glyph(IconId::new("warning")) };
    let tip = if on > 0 {
        format!("{}{}{}", words.badge_attention.as_str(), words.outcome_join.as_str(), partly)
    } else {
        words.badge_attention.as_str().to_owned()
    };
    Mark { kind, tone: Tone::Warn, quiet: false, tip: Label::from(tip) }
}

/// The family name in the interface's face over a `note`, for a family whose own face isn't
/// drawn, in the inks of the name and of the note.
fn stand_in(cx: &ContentPainterCx<'_>, rect: Rect, name: &str, note: &Label, (ink, muted): (StyleColor, StyleColor)) {
    let (name_band, note_band) = rect.split_top_bottom_at_fraction(0.5);
    cx.with_draw(|draw| {
        draw.text(name_band, &TextRun::new(name).role(TypeRole::BodyStrong).color(ink).elide());
        draw.text(note_band, &TextRun::new(note.as_str()).role(TypeRole::Caption).color(muted).elide());
    });
}

/// The file format of `face`'s preferred copy, from its file name: "TTF", "OTC".
fn file_format(snapshot: &Snapshot, face: &FaceRecord) -> Option<String> {
    let (file, _) = snapshot.preferred(face)?;
    Some(file.key.path.extension()?.to_str()?.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_room_gives_more_columns_and_a_larger_size_fewer() {
        let (widths, gap) = (120.0..=360.0, 16.0);
        let at = |room: f32, points: f32| grid_columns(room, points, widths.clone(), gap);
        assert!(at(1600.0, 32.0) > at(800.0, 32.0));
        assert!(at(1600.0, 64.0) < at(1600.0, 32.0));
        // A pane narrower than one card still shows one column.
        assert_eq!(at(50.0, 120.0), 1);
    }
}
