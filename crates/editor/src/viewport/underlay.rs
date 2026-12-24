//! Drawings laid under floor plans to trace over (PlanUnderlay,
//! `app/floor_plan_underlay.rs`): their lines drawn faintly on the plan's
//! ground in the Scene view while editing, never in Play or a game.

use std::sync::Arc;

use axcenity_core::InstanceId;
use axcenity_render::glam::Vec3;
use eframe::egui;

use crate::screen::Screen;

/// One PlanUnderlay's lines, worked out from its drawing and placement.
#[derive(Clone, Debug)]
pub struct ShownUnderlay {
    /// The FloorPlan (level) it lies on.
    pub plan: InstanceId,
    /// Its lines in the world, each with its layer's colour (opacity in
    /// its alpha).
    pub lines: Vec<([Vec3; 2], egui::Color32)>,
}

/// Every drawing to show, as the app last worked them out.
pub type Shown = Arc<Vec<ShownUnderlay>>;

/// Draws the drawings' lines, a little brighter on `editing`'s level.
pub fn paint(painter: &egui::Painter, screen: &Screen, shown: &Shown, editing: Option<InstanceId>) {
    let clip = painter.clip_rect().expand(4.0);
    for underlay in shown.iter() {
        let boost = if Some(underlay.plan) == editing {
            1.0
        } else {
            0.6
        };
        for &([a, b], color) in &underlay.lines {
            let Some([a, b]) = screen.line(a, b) else {
                continue;
            };
            if !clip.intersects(egui::Rect::from_two_pos(a, b)) {
                continue;
            }
            let color = color.gamma_multiply(boost);
            painter.line_segment([a, b], egui::Stroke::new(1.0, color));
        }
    }
}
