//! The pill at the bottom of the Scene View (layout A with B's floating
//! pill, Paul 2026-12-29): the tools of the thing being drawn or edited,
//! and nothing else, as a row of buttons in a rounded bar centred along the
//! Scene View's bottom edge. Their settings are in the tool's menu or in
//! Properties, never in the pill. The floor plan's steps and tools are the
//! first to use it (`floor_plan_panel.rs`); roads (Line, Curve, Freehand)
//! and transit (Draw track, Add stations, Done adding) are to follow, so
//! every in-view sub-tool row looks and sits the same.

use eframe::egui;
use egui::{Color32, Painter, Rect, Stroke, pos2, vec2};

use crate::scene_folds;
use crate::theme;
use axcenity_locale::tr;

/// How far the pill sits above the Scene View's bottom edge, in points.
const LIFT: f32 = 12.0;

/// Draws a pill named `name` (one per tool, so each keeps its own place in
/// egui's memory) along the bottom of `scene`, with `body` laid out in a
/// row inside it, and returns what `body` returned. Its last button folds
/// it into a round button at the bottom middle (`scene_folds`); while
/// folded, that is drawn instead and `body` doesn't run (`None`).
pub(crate) fn scene_pill<R>(
    ctx: &egui::Context,
    scene: egui::Rect,
    name: &str,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let palette = theme::palette(ctx);
    let fold = scene_folds::pill(name);
    let at = egui::pos2(scene.center().x, scene.bottom() - LIFT);
    if scene_folds::is_folded(ctx, &fold) {
        let (icon, tip) = folded_look(name);
        let rect = scene_folds::tab(
            ctx,
            scene_folds::Tab {
                name: &fold,
                icon,
                tip,
                at,
                pivot: egui::Align2::CENTER_BOTTOM,
                scene,
                order: egui::Order::Middle,
            },
        );
        scene_folds::note_pill(ctx, rect);
        return None;
    }
    let shown = egui::Area::new(egui::Id::new(("scene pill", name)))
        .order(egui::Order::Middle)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(at)
        .constrain_to(scene)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(palette.elevated.gamma_multiply(0.94))
                .stroke(egui::Stroke::new(1.0_f32, palette.border))
                .corner_radius(14)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let inner = body(ui);
                        divider(ui);
                        scene_folds::fold_button(ui, &fold, tr("Fold this bar away"));
                        inner
                    })
                    .inner
                })
                .inner
        });
    scene_folds::note_pill(ctx, shown.response.rect);
    Some(shown.inner)
}

/// A folded pill's icon and what hovering its button says.
fn folded_look(name: &str) -> (&'static str, &'static str) {
    match name {
        "terrain" => (theme::icons::MOUNTAINS, tr("Show the terrain tools")),
        "floor plan" => (theme::icons::HOUSE_LINE, tr("Show the floor plan tools")),
        "transit" => (theme::icons::TRAIN, tr("Show the transit tools")),
        _ => (theme::icons::SLIDERS_HORIZONTAL, tr("Show the tools")),
    }
}

/// A thin upright line between groups of a pill's buttons.
pub(crate) fn divider(ui: &mut egui::Ui) {
    ui.add(egui::Separator::default().vertical().spacing(10.0));
}

/// The Scene View is this wide, in points, before every step in a pill
/// says its name; narrower, only the shown one does (the rest on hover).
/// The floor plan's, the terrain's and the transit tools' pills all switch
/// at the same width.
pub(crate) const NAMED_STEPS_FROM: f32 = 1250.0;

/// Points kept clear each side of a pill whose steps say their names, for
/// its fold button and the Scene View's edges.
const NAMED_ROOM: f32 = 60.0;

/// Whether a pill named `pill`, showing `step`, may name every step in
/// `scene`: it is [`NAMED_STEPS_FROM`] wide, and the pill last fitted with
/// every step named on this step (the beginner house walk, 2026-12-31: at
/// 1920 pixels the Roof step's seven tools pushed it past both sides).
/// [`named_width`] tells it how wide that was.
pub(crate) fn names_fit(ctx: &egui::Context, scene: Rect, pill: &str, step: &str) -> bool {
    let width: Option<f32> = ctx.data(|d| d.get_temp(named_id(pill, step)));
    scene.width() >= NAMED_STEPS_FROM && width.is_none_or(|w| w + NAMED_ROOM <= scene.width())
}

/// Notes that the pill `pill` was `width` points wide on `step` with its
/// steps named.
pub(crate) fn named_width(ctx: &egui::Context, pill: &str, step: &str, width: f32) {
    ctx.data_mut(|d| d.insert_temp(named_id(pill, step), width));
}

fn named_id(pill: &str, step: &str) -> egui::Id {
    egui::Id::new(("scene pill named width", pill, step))
}

/// Points across and up a tool's picture, beside its name: a pill is one
/// row high.
const PICTURE: egui::Vec2 = egui::vec2(26.0, 20.0);

/// Points up every tool's button, as tall as the pill's row.
const ROW_HEIGHT: f32 = 30.0;

/// One step of a tool's steps in its pill: a chip with its `number`, `icon`
/// and `name` (only the number and icon when not `named` and not `shown`),
/// and a tick once `done`, lit when `shown`.
pub(crate) fn step_chip(
    ui: &mut egui::Ui,
    number: usize,
    icon: &str,
    name: &str,
    shown: bool,
    done: bool,
    named: bool,
) -> egui::Response {
    let check = if done {
        format!(" {}", crate::theme::icons::CHECK)
    } else {
        String::new()
    };
    let label = if named || shown {
        format!("{number} {icon} {name}{check}")
    } else {
        format!("{number} {icon}{check}")
    };
    crate::widgets::chip(ui, &label, shown)
}

/// A tool's button in a pill: its picture (`draw` fills the rect it's
/// given, in the accent colour it's given), then its `name`, lit when `on`.
/// In a disabled `ui` (`add_enabled_ui`) it's dimmed, doesn't click and
/// says `why` on hover.
pub(crate) fn tool_button(
    ui: &mut egui::Ui,
    on: bool,
    name: &str,
    draw: impl FnOnce(&Painter, Rect, Color32),
) -> egui::Response {
    let colors = theme::palette(ui.ctx());
    let enabled = ui.is_enabled();
    let galley = ui.painter().layout_no_wrap(
        name.to_owned(),
        egui::FontId::proportional(theme::type_scale::SMALL),
        Color32::PLACEHOLDER,
    );
    let size = vec2(6.0 + PICTURE.x + 5.0 + galley.size().x + 9.0, ROW_HEIGHT);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, on, name));
    let fill = if on {
        colors.accent_soft
    } else if enabled && response.hovered() {
        colors.control_hover
    } else {
        colors.control
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, fill);
    let (edge, weight) = if on {
        (colors.accent, 1.5)
    } else {
        (colors.border, 1.0)
    };
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(weight, edge),
        egui::StrokeKind::Inside,
    );
    let picture = Rect::from_min_size(
        pos2(rect.min.x + 6.0, rect.center().y - PICTURE.y / 2.0),
        PICTURE,
    );
    draw(&painter, picture, colors.accent);
    let ink = if on { colors.accent_text } else { colors.text };
    painter.galley(
        pos2(picture.max.x + 5.0, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
    if !enabled {
        // Dimmed: the card's own colour, half see-through, over it.
        painter.rect_filled(rect, 6.0, fill.gamma_multiply(0.55));
        return response;
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A pill tool drawn as one of the editor's icons, in the accent colour.
pub(crate) fn icon_tool(ui: &mut egui::Ui, on: bool, icon: &str, name: &str) -> egui::Response {
    tool_button(ui, on, name, |painter, rect, accent| {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            egui::FontId::proportional(crate::theme::size::ICON_LARGE),
            accent,
        );
    })
}
