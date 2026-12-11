//! The collection menu's colours: a row of coloured tiles, one radio group, after the theme tiles
//! of Settings › Appearance.

use craft::behavior::{Insets, Metrics, Sense};
use craft::egui::{CornerRadius, Ui, Vec2};
use craft::theme::{Stateful, States};
use craft::ui::choice::{RadioGroup, RadioKind};
use craft::ui::contract::{
    Bind, Common, Component, Cx, GroupHandle, MeasureCx, PaintUi, Props as _, Role, Show as _, ShowContainer as _, Styled as _,
};
use craft::ui::layout_components::Row;
use craft::ui::primitives::{PaintShape, StrokeWidth};
use craft::ui::runtime::env::Label;
use craft::ui::style::{ComponentStyle, Flags, FocusLook, StyleColor, StyleCx, SurfaceKind};

/// The look of a colour tile.
#[derive(Clone, Debug, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub struct ColourTileStyle {
    #[style(metrics)]
    metrics: Metrics,
    #[style(focus)]
    focus: FocusLook,
    /// The tile's side inside its padding: a small control's height.
    side: f32,
    /// The outline: the card border, the muted ink under the pointer, the accent when chosen.
    outline: Stateful<StyleColor>,
    /// The corner radius of the outline and of the fill.
    radius: CornerRadius,
    /// The room between the outline and the fill.
    inset: f32,
}

/// A tile filled with one colour of the palette, named for it, a member of the
/// [`RadioGroup`] it is shown in: the group picks it on a click or Space, moves between tiles with
/// the arrow keys and takes Tab to the chosen one. The chosen tile has the accent outline.
#[derive(craft::ui::contract::Component)]
#[component(unregistered)]
struct ColourTile {
    #[common]
    common: Common,
    at: u8,
    colour: StyleColor,
    checked: bool,
}

impl Component for ColourTile {
    const ROLE: Role = Role::RADIO_BUTTON;
    const PARTS: bool = false;
    const OVERLAYS: bool = false;
    const SHOWS_LABEL: bool = false;
    type Style = ColourTileStyle;
    type Output = craft::egui::Response;

    fn style(cx: &StyleCx<'_>, _: ColourTileStyleKey) -> ColourTileStyle {
        let tokens = cx.tokens;
        let rest = cx.color(tokens.color.line.border);
        let muted = cx.color(tokens.color.text.muted);
        let accent = cx.color(tokens.color.accent.solid);
        let disabled = cx.color(tokens.color.text.disabled);
        let mut metrics = Metrics::new();
        metrics.padding = Insets::uniform(tokens.space.gap.tight);
        ColourTileStyle {
            metrics,
            focus: cx.focus_look(),
            side: tokens.size.control.sm,
            outline: Stateful::new(rest).off(States::new(rest, muted, muted, disabled)).on(States::new(accent, accent, accent, disabled)),
            radius: cx.surface(SurfaceKind::Raised).radius,
            inset: tokens.space.gap.tight,
        }
    }

    fn measure(&mut self, cx: &MeasureCx<'_, Self>) -> Vec2 {
        Vec2::splat(cx.style.side)
    }

    fn sense(&self) -> Sense {
        Sense::CLICK | Sense::FOCUS
    }

    fn update(&mut self, cx: &mut Cx<'_, Self>) {
        let group = cx.env.get::<GroupHandle<RadioKind<u8>>>();
        group.register(self.at, cx.id, cx.resolved.enabled);
        cx.join_roving();
        self.checked = group.is(&self.at);
    }

    fn flags(&self) -> Flags {
        let mut flags = Flags::empty();
        flags.set(Flags::CHECKED, self.checked);
        flags
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        let (style, rect) = (cx.style, cx.rect);
        let draw = ui.draw();
        draw.fill(&PaintShape::Rect(rect.shrink(style.inset), style.radius), self.colour);
        let width = if self.checked { StrokeWidth::Medium } else { StrokeWidth::Thin };
        draw.stroke(&PaintShape::Rect(rect, style.radius), width, cx.resolve(&style.outline));
    }

    fn finish(self, cx: Cx<'_, Self>) -> Self::Output {
        cx.response.clone()
    }
}

/// One row of tiles, one per `colours`, each named by `name_of` its place, in a radio group named
/// `label` whose chosen tile is `current`; off while `enabled` is false. The colour picked this
/// pass, when it isn't `current`.
pub(super) fn colour_tiles(
    ui: &mut Ui,
    label: Label,
    colours: &[StyleColor],
    current: u8,
    enabled: bool,
    name_of: impl Fn(usize) -> String,
) -> Option<u8> {
    let group = RadioGroup::new(label, Bind::given(current)).enabled(enabled).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            for (at, colour) in colours.iter().enumerate() {
                let Ok(at_u8) = u8::try_from(at) else { break };
                ColourTile { common: Common::new(), at: at_u8, colour: *colour, checked: false }.label(name_of(at)).id_salt(at).show(ui);
            }
        });
    });
    group.output.value().copied().filter(|picked| *picked != current)
}
