//! The pill at the bottom of the Scene View (layout A with B's floating
//! pill, Paul 2026-12-29): the tools of the thing being drawn or edited,
//! and nothing else, as a row of buttons in a rounded bar centred along the
//! Scene View's bottom edge. Their settings are in the tool's menu or in
//! Properties, never in the pill. The floor plan's steps and tools are the
//! first to use it (`floor_plan_panel.rs`); roads (Line, Curve, Freehand)
//! and transit (Draw track, Add stations, Done adding) are to follow, so
//! every in-view sub-tool row looks and sits the same.

use eframe::egui;

use crate::theme;

/// How far the pill sits above the Scene View's bottom edge, in points.
const LIFT: f32 = 12.0;

/// Draws a pill named `name` (one per tool, so each keeps its own place in
/// egui's memory) along the bottom of `scene`, with `body` laid out in a
/// row inside it, and returns what `body` returned.
pub(crate) fn scene_pill<R>(
    ctx: &egui::Context,
    scene: egui::Rect,
    name: &str,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let palette = theme::palette(ctx);
    egui::Area::new(egui::Id::new(("scene pill", name)))
        .order(egui::Order::Middle)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(egui::pos2(scene.center().x, scene.bottom() - LIFT))
        .constrain_to(scene)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(palette.elevated.gamma_multiply(0.94))
                .stroke(egui::Stroke::new(1.0_f32, palette.border))
                .corner_radius(14)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| ui.horizontal(body).inner)
                .inner
        })
        .inner
}

/// A thin upright line between groups of a pill's buttons.
pub(crate) fn divider(ui: &mut egui::Ui) {
    ui.add(egui::Separator::default().vertical().spacing(10.0));
}
