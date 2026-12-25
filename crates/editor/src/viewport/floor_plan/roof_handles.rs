//! A selected roof's handles in the Scene view (Paul 2026-12-25: draw
//! your own roof "and adjust its height etc"), with the Select tool:
//!
//! - its peak (a round handle over the top): drag up or down for how high
//!   it stands over its eaves (`Height`);
//! - Raise (a square handle off its first corner): drag up or down to
//!   raise the whole roof (`Base`);
//! - on a gable roof over four corners, a turn handle over its middle:
//!   click it to turn the ridge across (`RidgeTurned`), the gables onto
//!   the long sides;
//! - a diamond out at each eave: drag in or out for how far its eaves
//!   reach (`Overhang`, every eave's);
//! - on a drawn roof (one with an `Outline`), a dot on each corner and a
//!   bar in the middle of each side: drag a corner on the plan, or a side
//!   out or in (its two corners with it). Click a side's bar to add a
//!   corner there; Ctrl-click a corner (Cmd on a Mac) to take it away.
//!
//! Flat drags round to the panel's grid, up and down drags to the Move
//! step (Shift or Ctrl: free). Each drag is one undo step; the value
//! shows by the mouse, and Properties takes a typed one.

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::{
    DRAWN_FEWEST, Plan, Roof, RoofShape, drawn_outline, outline_text, roof_reach,
};
use axcenity_render::glam::{Vec2, Vec3};
use eframe::egui;

use super::{
    PlanAction, PlanInput, PlanTool, SELECTED_COLOR, free_key, label, length_text, round_to,
};
use crate::screen::Screen;

/// How near a handle the mouse must be to take it, in points.
const GRAB: f32 = 9.0;
/// How far out past its eaves the Raise handle stands, in units.
const RAISE_OUT: f32 = 1.5;
/// The fewest units a roof's peak stands over its eaves, by hand.
const LOWEST: f32 = 0.5;

/// One of a roof's handles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handle {
    Peak,
    /// Turns the ridge (a click).
    Ridge,
    Raise,
    /// The eave of edge `edge` of the roof's outline `outline`.
    Overhang {
        outline: usize,
        edge: usize,
    },
    /// A drawn roof's corner and side.
    Corner(usize),
    Side(usize),
}

/// A handle being dragged, from the roof as it was.
#[derive(Clone, Debug, PartialEq)]
pub struct RoofDrag {
    roof: InstanceId,
    handle: Handle,
    /// Where the handle was grabbed, in the world.
    grab: Vec3,
    /// The handle's value when grabbed: Height, Base or Overhang.
    value: f32,
    /// The outline when grabbed.
    outline: Vec<Vec2>,
    /// The mouse moved since.
    moved: bool,
    /// What the drag sets it to now, for the label.
    pub now: Option<String>,
}

/// The roof selected (the first in `selection`), if any.
pub(super) fn selected<'a>(plan: &'a Plan, selection: &[InstanceId]) -> Option<&'a Roof> {
    selection
        .iter()
        .find_map(|id| plan.roofs.iter().find(|roof| roof.id == *id))
}

/// Out from edge `i` of the anticlockwise `outline`, on the plan.
fn outward(outline: &[Vec2], i: usize) -> Vec2 {
    let n = outline.len();
    -(outline[(i + 1) % n] - outline[i])
        .normalize_or_zero()
        .perp()
}

/// `roof`'s handles and where they stand in the world.
pub(super) fn handles(plan: &Plan, roof: &Roof) -> Vec<(Handle, Vec3)> {
    let reach = roof_reach(plan, roof);
    let mut out = Vec::new();
    let at = |p: Vec2, up: f32| plan.to_world(p, up);
    if let Some(peak) = reach.peak {
        out.push((Handle::Peak, at(Vec2::new(peak.x, peak.z), peak.y + 0.4)));
        let gabled = matches!(
            roof.shape,
            RoofShape::Gable
                | RoofShape::Gambrel
                | RoofShape::Saltbox
                | RoofShape::ClippedGable
                | RoofShape::DutchGable
        );
        if let [outline] = reach.outlines.as_slice()
            && gabled
            && outline.len() == 4
        {
            let middle = outline.iter().copied().sum::<Vec2>() / 4.0;
            out.push((Handle::Ridge, at(middle, peak.y + 1.5)));
        }
    }
    if let Some(first) = reach.outlines.first().filter(|o| o.len() >= DRAWN_FEWEST) {
        let n = first.len();
        let out_of = (outward(first, n - 1) + outward(first, 0)).normalize_or_zero();
        out.push((
            Handle::Raise,
            at(first[0] + out_of * (roof.overhang + RAISE_OUT), reach.base),
        ));
    }
    for (o, outline) in reach.outlines.iter().enumerate() {
        let n = outline.len();
        for edge in 0..n {
            let middle = (outline[edge] + outline[(edge + 1) % n]) / 2.0;
            let p = middle + outward(outline, edge) * roof.overhang.max(0.3);
            out.push((Handle::Overhang { outline: o, edge }, at(p, reach.base)));
        }
    }
    let drawn = &roof.outline;
    let n = drawn.len();
    for k in 0..n {
        out.push((Handle::Corner(k), at(drawn[k], reach.base)));
        let middle = (drawn[k] + drawn[(k + 1) % n]) / 2.0;
        out.push((Handle::Side(k), at(middle, reach.base)));
    }
    out
}

/// The handle under `pointer`: a corner first, then a side, then the
/// rest.
fn under(handles: &[(Handle, Vec3)], screen: &Screen, pointer: egui::Pos2) -> Option<Handle> {
    let rank = |h: &Handle| match h {
        Handle::Corner(_) => 0,
        Handle::Side(_) => 1,
        _ => 2,
    };
    handles
        .iter()
        .filter_map(|&(handle, at)| {
            let away = screen.point(at)?.distance(pointer);
            (away <= GRAB).then_some((rank(&handle), away, handle))
        })
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|(_, _, handle)| handle)
}

/// Where along the upright line through `origin` comes nearest `ray`.
fn up_along(origin: Vec3, ray: axcenity_scene::Ray) -> Option<f32> {
    let w = origin - ray.origin;
    let b = Vec3::Y.dot(ray.direction);
    let denom = 1.0 - b * b;
    if denom.abs() < 1e-4 {
        return None;
    }
    let (d, e) = (Vec3::Y.dot(w), ray.direction.dot(w));
    Some((b * e - d) / denom)
}

/// Where `ray` meets the level `y` in the world, on the plan.
fn on_level(plan: &Plan, ray: axcenity_scene::Ray, y: f32) -> Option<Vec2> {
    if ray.direction.y.abs() < 1e-4 {
        return None;
    }
    let t = (y - ray.origin.y) / ray.direction.y;
    (t > 0.0).then(|| plan.to_plan(ray.origin + ray.direction * t))
}

/// How high `roof`'s peak stands over its eaves now: its Height, or (at
/// its pitch) how high its peak comes out, measured as Height is.
fn height_now(plan: &Plan, roof: &Roof) -> f32 {
    if roof.height > 0.0 {
        return roof.height;
    }
    let peak_at = |roof: &Roof| {
        let reach = roof_reach(plan, roof);
        reach.peak.map(|peak| peak.y - reach.base)
    };
    // A peak's surface stands a little over its Height (the slab's
    // thickness): measured from one with a Height, it's the same offset.
    let given = Roof {
        height: 10.0,
        ..roof.clone()
    };
    match (peak_at(roof), peak_at(&given)) {
        (Some(now), Some(ten)) => (now - (ten - 10.0)).max(LOWEST),
        _ => LOWEST,
    }
}

/// The Select tool's input on a selected roof's handles. None when the
/// mouse isn't on one (and none is held): the Select tool goes on.
pub(super) fn input(
    input: &mut PlanInput,
    screen: &Screen,
    plan: &Plan,
    selection: &[InstanceId],
    over: Option<egui::Pos2>,
    (pressed, down): (bool, bool),
    modifiers: egui::Modifiers,
) -> Option<(Option<PlanAction>, bool)> {
    if input.tool != PlanTool::Select {
        input.roof_drag = None;
        input.roof_hot = None;
        return None;
    }
    let free = free_key(modifiers);
    if let Some(drag) = input.roof_drag.clone() {
        if !down {
            input.roof_drag = None;
            input.released = drag.moved;
            let click = (!drag.moved).then(|| clicked(plan, &drag, modifiers.command));
            return Some((click.flatten(), true));
        }
        let pointer = over?;
        let ray = screen.ray(pointer);
        let (grid, step) = if free {
            (0.0, 0.0)
        } else {
            (input.grid, input.move_step.unwrap_or(0.0))
        };
        let action = dragged(plan, &drag, ray, (grid, step));
        let moved = screen
            .point(drag.grab)
            .is_none_or(|at| at.distance(pointer) > 3.0);
        if let Some(held) = input.roof_drag.as_mut() {
            held.moved |= moved;
            held.now = action.as_ref().map(|(_, text)| text.clone());
        }
        let moved = input.roof_drag.as_ref().is_some_and(|d| d.moved);
        return Some((action.filter(|_| moved).map(|(a, _)| a), true));
    }
    let roof = selected(plan, selection)?;
    let all = handles(plan, roof);
    input.roof_hot = over.and_then(|pointer| under(&all, screen, pointer));
    let hot = input.roof_hot?;
    if !pressed {
        return Some((None, true));
    }
    if hot == Handle::Ridge {
        input.released = true;
        return Some((Some(PlanAction::TurnRidge { roof: roof.id }), true));
    }
    let grab = all.iter().find(|(h, _)| *h == hot).map(|(_, at)| *at)?;
    let reach = roof_reach(plan, roof);
    let value = match hot {
        Handle::Peak => height_now(plan, roof),
        Handle::Raise => reach.base,
        Handle::Overhang { .. } => roof.overhang,
        Handle::Ridge | Handle::Corner(_) | Handle::Side(_) => 0.0,
    };
    input.roof_drag = Some(RoofDrag {
        roof: roof.id,
        handle: hot,
        grab,
        value,
        outline: roof.outline.clone(),
        moved: false,
        now: None,
    });
    Some((Some(PlanAction::Pick(roof.id)), true))
}

/// What dragging `drag` to where `ray` points does, and its new value
/// in words.
fn dragged(
    plan: &Plan,
    drag: &RoofDrag,
    ray: axcenity_scene::Ray,
    (grid, step): (f32, f32),
) -> Option<(PlanAction, String)> {
    let roof = plan.roofs.iter().find(|r| r.id == drag.roof)?;
    let number = |label: &'static str, name: &'static str, value: f32| PlanAction::SetNumbers {
        label,
        values: vec![(drag.roof, name, value)],
    };
    match drag.handle {
        Handle::Ridge => None,
        Handle::Peak => {
            let by = round_to(up_along(drag.grab, ray)?, step);
            let height = (drag.value + by).max(LOWEST);
            Some((
                number("Set Roof Height", "Height", height),
                format!("Peak {}", length_text(height)),
            ))
        }
        Handle::Raise => {
            let by = round_to(up_along(drag.grab, ray)?, step);
            let base = (drag.value + by).max(0.1);
            Some((
                number("Raise Roof", "Base", base),
                format!("Eaves at {}", length_text(base)),
            ))
        }
        Handle::Overhang { outline, edge } => {
            let reach = roof_reach(plan, roof);
            let line = reach.outlines.get(outline)?;
            let at = on_level(plan, ray, drag.grab.y)?;
            let out = (at - line[edge]).dot(outward(line, edge));
            let overhang = round_to(out, grid.min(0.25)).clamp(0.0, 20.0);
            Some((
                number("Set Eave Overhang", "Overhang", overhang),
                format!("Overhang {}", length_text(overhang)),
            ))
        }
        Handle::Corner(k) => {
            let at = on_level(plan, ray, drag.grab.y)?;
            let at = Vec2::new(round_to(at.x, grid), round_to(at.y, grid));
            let mut outline = drag.outline.clone();
            *outline.get_mut(k)? = at;
            let action = set_outline(drag.roof, &outline, "Move a corner of")?;
            Some((
                action,
                format!("{}, {}", length_text(at.x), length_text(at.y)),
            ))
        }
        Handle::Side(k) => {
            let at = on_level(plan, ray, drag.grab.y)?;
            let start = drag.outline.clone();
            let n = start.len();
            let way = outward(&start, k);
            let middle = (start[k] + start[(k + 1) % n]) / 2.0;
            let by = round_to((at - middle).dot(way), grid);
            let mut outline = start;
            outline[k] += way * by;
            outline[(k + 1) % n] += way * by;
            let action = set_outline(drag.roof, &outline, "Move a side of")?;
            Some((action, format!("{} out", length_text(by))))
        }
    }
}

/// What a click (no drag) on `drag`'s handle does: on a side, a corner
/// added in its middle; with `remove` on a corner, that corner taken away
/// (while three are left).
fn clicked(plan: &Plan, drag: &RoofDrag, remove: bool) -> Option<PlanAction> {
    plan.roofs.iter().find(|r| r.id == drag.roof)?;
    let mut outline = drag.outline.clone();
    let n = outline.len();
    match drag.handle {
        Handle::Side(k) if !remove => {
            let middle = (outline[k] + outline[(k + 1) % n]) / 2.0;
            outline.insert(k + 1, middle);
            // Kept as it's given: a corner on a straight side is one
            // to drag, not dropped as straight-through.
            set_outline_raw(drag.roof, &outline, "Add a corner to")
        }
        Handle::Corner(k) if remove && n > DRAWN_FEWEST => {
            outline.remove(k);
            set_outline(drag.roof, &outline, "Take a corner away from")
        }
        _ => None,
    }
}

/// `outline` as `roof`'s, if it's one (not crossing itself, three
/// corners or more).
fn set_outline(roof: InstanceId, outline: &[Vec2], what: &'static str) -> Option<PlanAction> {
    let text = outline_text(outline);
    if drawn_outline(&text).is_empty() {
        return None;
    }
    Some(PlanAction::SetRoofOutline {
        roof,
        outline: text,
        what,
    })
}

/// `outline` as `roof`'s as it is, straight-through corners and all.
fn set_outline_raw(roof: InstanceId, outline: &[Vec2], what: &'static str) -> Option<PlanAction> {
    Some(PlanAction::SetRoofOutline {
        roof,
        outline: outline_text(outline),
        what,
    })
}

/// A selected roof's handles, with the Select tool: its outline at its
/// eaves' foot, each handle (the one under the mouse or held lit), and
/// what a held one sets.
pub(super) fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    plan: &Plan,
    selection: &[InstanceId],
    input: &PlanInput,
) {
    if input.tool != PlanTool::Select {
        return;
    }
    let Some(roof) = selected(plan, selection) else {
        return;
    };
    let reach = roof_reach(plan, roof);
    let thin = egui::Stroke::new(1.5, SELECTED_COLOR);
    for outline in &reach.outlines {
        let n = outline.len();
        for i in 0..n {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let seg = screen.line(plan.to_world(a, reach.base), plan.to_world(b, reach.base));
            if let Some(segment) = seg {
                painter.line_segment(segment, thin);
            }
        }
    }
    let held = input.roof_drag.as_ref().map(|d| d.handle);
    let lit = held.or(input.roof_hot);
    for (handle, at) in handles(plan, roof) {
        let Some(at) = screen.point(at) else {
            continue;
        };
        let on = lit == Some(handle);
        let fill = if on {
            SELECTED_COLOR
        } else {
            egui::Color32::WHITE
        };
        let stroke = egui::Stroke::new(1.5, SELECTED_COLOR);
        match handle {
            Handle::Peak => {
                painter.circle_filled(at, 6.5, fill);
                painter.circle_stroke(at, 6.5, stroke);
                arrow_up_down(
                    painter,
                    at,
                    if on {
                        egui::Color32::WHITE
                    } else {
                        SELECTED_COLOR
                    },
                );
            }
            Handle::Raise => {
                let rect = egui::Rect::from_center_size(at, egui::vec2(12.0, 12.0));
                painter.rect_filled(rect, 2.0, fill);
                painter.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Middle);
                arrow_up_down(
                    painter,
                    at,
                    if on {
                        egui::Color32::WHITE
                    } else {
                        SELECTED_COLOR
                    },
                );
            }
            Handle::Ridge => {
                painter.circle_filled(at, 7.0, fill);
                painter.circle_stroke(at, 7.0, stroke);
                let ink = if on {
                    egui::Color32::WHITE
                } else {
                    SELECTED_COLOR
                };
                // A turn: three quarters of a ring and its arrowhead.
                let ring: Vec<egui::Pos2> = (0..=12)
                    .map(|k| {
                        let a = std::f32::consts::FRAC_PI_2 * 3.0 * k as f32 / 12.0;
                        at + egui::vec2(a.cos(), -a.sin()) * 4.0
                    })
                    .collect();
                let tip = *ring.last().unwrap_or(&at);
                painter.add(egui::Shape::line(ring, egui::Stroke::new(1.5, ink)));
                painter.line_segment(
                    [tip, tip + egui::vec2(-2.5, -2.0)],
                    egui::Stroke::new(1.5, ink),
                );
                painter.line_segment(
                    [tip, tip + egui::vec2(2.5, -2.0)],
                    egui::Stroke::new(1.5, ink),
                );
            }
            Handle::Overhang { .. } => {
                let d = 5.0;
                let diamond = vec![
                    at + egui::vec2(0.0, -d),
                    at + egui::vec2(d, 0.0),
                    at + egui::vec2(0.0, d),
                    at + egui::vec2(-d, 0.0),
                ];
                painter.add(egui::Shape::convex_polygon(diamond, fill, stroke));
            }
            Handle::Corner(_) => {
                painter.circle_filled(at, 5.0, fill);
                painter.circle_stroke(at, 5.0, stroke);
            }
            Handle::Side(_) => {
                let rect = egui::Rect::from_center_size(at, egui::vec2(10.0, 6.0));
                painter.rect_filled(rect, 1.5, fill);
                painter.rect_stroke(rect, 1.5, stroke, egui::StrokeKind::Middle);
            }
        }
    }
    if let Some(drag) = &input.roof_drag
        && let Some(text) = &drag.now
        && let Some(at) = handles(plan, roof)
            .into_iter()
            .find(|(h, _)| *h == drag.handle)
            .and_then(|(_, at)| screen.point(at))
    {
        label(painter, at + egui::vec2(0.0, -22.0), text.clone());
    }
}

/// A small up and down arrow at `at`.
fn arrow_up_down(painter: &egui::Painter, at: egui::Pos2, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.5, color);
    painter.line_segment(
        [at + egui::vec2(0.0, -4.0), at + egui::vec2(0.0, 4.0)],
        stroke,
    );
    for (tip, side) in [(-4.0, 1.0), (4.0, -1.0)] {
        let tip = at + egui::vec2(0.0, tip);
        painter.line_segment([tip, tip + egui::vec2(-2.5, 2.5 * side)], stroke);
        painter.line_segment([tip, tip + egui::vec2(2.5, 2.5 * side)], stroke);
    }
}
