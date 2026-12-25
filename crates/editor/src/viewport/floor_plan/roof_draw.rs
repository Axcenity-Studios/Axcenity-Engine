//! The Roof tool (Paul 2026-12-25: "Similar to sims I want to be able to
//! draw my own roof whatever type it may be onto a structure and adjust
//! its height"): pick a roof type, then drag a rectangle over the
//! building, or click corner after corner for an outline of any shape
//! (click the first corner again, double-click or press Enter to finish;
//! Escape forgets it). Corners snap as walls' do (corners, wall middles,
//! guides, the grid) and to the corners of the roofs drawn already. The
//! roof shows as it's drawn: its outline, its eaves' height and its
//! ridges and hips. Letting go adds a PlanRoof with that `Outline`
//! (`PlanAction::AddRoof`), not tied to rooms or walls.

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::{
    DRAWN_FEWEST, DRAWN_MOST, LineKind, Plan, drawn_outline, drawn_preview, outline_text,
};
use axcenity_render::glam::Vec2;
use eframe::egui;

use super::{
    CORNER_POINTS, GHOST_COLOR, LINE_COLOR, NO_GUIDES, PlanAction, PlanInput, PlanTool, SnapKind,
    Snapped, label, length_text,
};
use crate::screen::Screen;

/// The smallest a dragged rectangle is across, in units.
const SMALLEST: f32 = 0.5;

/// The drawn roofs' outlines, a little paler than the walls.
const DRAWN_COLOR: egui::Color32 = egui::Color32::from_rgb(200, 170, 255);

/// Enter finishes the outline being clicked (if it has its corners),
/// Escape forgets it. What happened, if a key did something.
pub(super) fn keys(
    input: &mut PlanInput,
    ui: &egui::Ui,
    plan: InstanceId,
) -> Option<(Option<PlanAction>, bool)> {
    if input.tool != PlanTool::Roof || input.roof_points.is_empty() {
        return None;
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        input.stop();
        return Some((None, true));
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
        return Some((finish(input, plan), true));
    }
    None
}

/// The press, drag and clicks of the Roof tool. `over` is the pointer
/// when it's over the view.
pub(super) fn input(
    input: &mut PlanInput,
    screen: &Screen,
    plan: &Plan,
    plan_id: InstanceId,
    over: Option<egui::Pos2>,
    (pressed, down, clicked, double): (bool, bool, bool, bool),
    free: bool,
) -> (Option<PlanAction>, bool) {
    // A rectangle's corners snap as a Room's do; the next corner clicked
    // also turns square to, or in line with, the last one.
    let last = input.roof_points.last().copied();
    input.hover = over.and_then(|p| {
        roof_corner_under(input, screen, plan, p)
            .map(|at| Snapped {
                at,
                kind: SnapKind::Corner,
                guides: NO_GUIDES,
            })
            .or_else(|| input.snap_corner(screen, plan, p, last, &[], free))
    });
    // Clicking corners: each click adds one; the first again, or a
    // double-click, finishes.
    if !input.roof_points.is_empty() {
        if double {
            return (finish(input, plan_id), true);
        }
        if !clicked {
            return (None, true);
        }
        let Some(hover) = input.hover else {
            return (None, true);
        };
        let first = input.roof_points[0];
        if input.roof_points.len() >= DRAWN_FEWEST && hover.at.distance(first) < 0.01 {
            return (finish(input, plan_id), true);
        }
        let repeat = last.is_some_and(|last| last.distance(hover.at) < 0.1);
        if !repeat && input.roof_points.len() < DRAWN_MOST {
            input.roof_points.push(hover.at);
        }
        return (None, true);
    }
    // A drag is a rectangle; a click starts an outline of corners.
    if pressed && over.is_some() {
        input.room_from = input.hover.map(|h| h.at);
        return (None, true);
    }
    let Some(from) = input.room_from else {
        return (None, over.is_some());
    };
    if down {
        return (None, true);
    }
    input.room_from = None;
    let to = input.hover.map_or(from, |h| h.at);
    let size = (to - from).abs();
    if size.x < SMALLEST || size.y < SMALLEST {
        if size.x < 0.1 && size.y < 0.1 {
            input.roof_points.push(from);
        }
        return (None, true);
    }
    let outline = rectangle(from, to);
    (
        Some(PlanAction::AddRoof {
            plan: plan_id,
            shape: input.roof_shape,
            outline,
        }),
        true,
    )
}

/// The roof over the corners clicked, if they make an outline; the
/// corners are forgotten either way.
fn finish(input: &mut PlanInput, plan: InstanceId) -> Option<PlanAction> {
    let points = std::mem::take(&mut input.roof_points);
    input.stop();
    let outline = drawn_outline(&outline_text(&points));
    (!outline.is_empty()).then_some(PlanAction::AddRoof {
        plan,
        shape: input.roof_shape,
        outline: points,
    })
}

/// The rectangle with opposite corners `from` and `to`.
fn rectangle(from: Vec2, to: Vec2) -> Vec<Vec2> {
    vec![from, Vec2::new(to.x, from.y), to, Vec2::new(from.x, to.y)]
}

/// A corner of a roof drawn already, or the first corner clicked (to
/// close the outline), under `pointer`.
fn roof_corner_under(
    input: &PlanInput,
    screen: &Screen,
    plan: &Plan,
    pointer: egui::Pos2,
) -> Option<Vec2> {
    plan.roofs
        .iter()
        .flat_map(|roof| roof.outline.iter().copied())
        .chain(input.roof_points.first().copied())
        .filter_map(|at| {
            let away = screen.point(plan.to_world(at, 0.0))?.distance(pointer);
            (away <= CORNER_POINTS).then_some((away, at))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, at)| at)
}

/// With the Roof tool: the drawn roofs' outlines (to snap to), and the
/// roof being drawn: its outline on the plan, the same at its eaves'
/// height and its ridges, hips and valleys, with its size.
pub(super) fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    plan: &Plan,
    plan_id: InstanceId,
    input: &PlanInput,
) {
    if input.tool != PlanTool::Roof {
        return;
    }
    let lift = 0.05;
    let on_plan = |a: Vec2, b: Vec2, up: f32| {
        screen.line(plan.to_world(a, lift + up), plan.to_world(b, lift + up))
    };
    let closed = |points: &[Vec2], up: f32, stroke: egui::Stroke| {
        let n = points.len();
        for i in 0..n {
            if let Some(segment) = on_plan(points[i], points[(i + 1) % n], up) {
                painter.line_segment(segment, stroke);
            }
        }
    };
    for roof in plan.roofs.iter().filter(|r| !r.outline.is_empty()) {
        closed(&roof.outline, 0.0, egui::Stroke::new(1.5, DRAWN_COLOR));
    }
    let hover = input.hover.map(|h| h.at);
    // The outline being drawn: the rectangle dragged, or the corners
    // clicked and the mouse.
    let mut outline = match (input.room_from, hover) {
        (Some(from), Some(to)) => rectangle(from, to),
        _ => input.roof_points.clone(),
    };
    if input.room_from.is_none()
        && let Some(at) = hover
        && !outline.is_empty()
        && outline.last().is_none_or(|last| last.distance(at) > 0.01)
    {
        outline.push(at);
    }
    match outline.len() {
        0 => return,
        1 => {}
        2 => {
            if let Some(segment) = on_plan(outline[0], outline[1], 0.0) {
                painter.line_segment(segment, egui::Stroke::new(3.0, GHOST_COLOR));
            }
        }
        _ => closed(&outline, 0.0, egui::Stroke::new(3.0, GHOST_COLOR)),
    }
    // Each corner clicked, the first ringed (a click there finishes).
    for (i, &at) in input.roof_points.iter().enumerate() {
        if let Some(at) = screen.point(plan.to_world(at, lift)) {
            painter.circle_filled(at, 3.5, GHOST_COLOR);
            if i == 0 && input.roof_points.len() >= DRAWN_FEWEST {
                painter.circle_stroke(at, 7.0, egui::Stroke::new(2.0, GHOST_COLOR));
            }
        }
    }
    // The roof it makes: its eaves' foot and its lines up top.
    if let Some((base, lines)) = drawn_preview(plan, plan_id, input.roof_shape, &outline) {
        closed(&outline, base, egui::Stroke::new(1.5, GHOST_COLOR));
        for line in lines {
            let width = match line.kind {
                LineKind::Ridge | LineKind::Hip => 2.5,
                _ => 1.5,
            };
            let seg = screen.line(
                plan.to_world(Vec2::new(line.a.x, line.a.z), line.a.y),
                plan.to_world(Vec2::new(line.b.x, line.b.z), line.b.y),
            );
            if let Some(segment) = seg {
                painter.line_segment(segment, egui::Stroke::new(width, LINE_COLOR));
            }
        }
    }
    // Its size, while a rectangle is dragged.
    if let (Some(from), Some(to)) = (input.room_from, hover)
        && let Some(at) = screen.point(plan.to_world((from + to) / 2.0, lift))
    {
        let size = (to - from).abs();
        label(
            painter,
            at,
            format!("{} × {}", length_text(size.x), length_text(size.y)),
        );
    }
}
