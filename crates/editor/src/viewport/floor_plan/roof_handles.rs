//! A selected roof's handles in the Scene view (Paul 2026-12-25: draw
//! your own roof "and adjust its height etc"), with the Select tool, in
//! the shared handle shapes (`tools-ux-plan/shared-rules.md` rule 11:
//! round dot a point, arrow a push or pull, ring a turn):
//!
//! - an up and down arrow over its peak: how high it stands over its
//!   eaves (`Height`);
//! - Raise, an up and down arrow on a bar off its first corner: the whole
//!   roof up or down (`Base`);
//! - an arrow out from each eave: how far its eaves reach (`Overhang`,
//!   every eave's);
//! - on a gable or hip roof, a small gable or slope picture up from each
//!   edge: a click switches that edge between sloping and a gable end
//!   (`GableEnds`; a hip roof given one becomes a gable roof with its ends
//!   chosen, so the rest stay hipped). Over four corners, a ring over its
//!   middle turns the ridge across: the gables onto the other two sides;
//! - on a drawn roof (one with an `Outline`), a dot on each corner (drag
//!   it on the plan) and an arrow out from each side (drag the side out or
//!   in, both its corners with it; double-click it to add a corner there).
//!
//! Hovering a handle shows its value; a click picks it, and typing a
//! number (any unit) and Enter sets it (a side's: how far out to move
//! it). Tab sets it too and picks the next handle that takes a value
//! (height, then how high it stands, its eaves, a drawn roof's sides);
//! Shift+Tab the one before. Delete or Backspace takes a picked corner away while three are
//! left; Esc lets go of it. Flat drags round to the panel's grid, up and
//! down drags to the Move step; Shift drags free. Each change is one undo
//! step.

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::{
    DRAWN_FEWEST, Plan, Roof, RoofShape, can_be_end, drawn_outline, gable_points_text,
    outline_text, roof_ends, roof_reach,
};
use axcenity_render::glam::{Vec2, Vec3};
use eframe::egui;

use super::typed_line;
use super::{PlanAction, PlanInput, PlanTool, SELECTED_COLOR, label, length_text, round_to};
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
    /// Switches edge `edge` of the straightened outline `outline` between
    /// sloping and a gable end (a click).
    End {
        outline: usize,
        edge: usize,
    },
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
        if let Some((_, middle)) = ridge_turn(plan, roof) {
            out.push((Handle::Ridge, at(middle, peak.y + 3.5)));
        }
        if switches_ends(roof.shape) {
            for (o, (outline, _)) in roof_ends(plan, roof).iter().enumerate() {
                let n = outline.len();
                for edge in 0..n {
                    let middle = (outline[edge] + outline[(edge + 1) % n]) / 2.0;
                    let inward = -outward(outline, edge) * 2.5;
                    out.push((
                        Handle::End { outline: o, edge },
                        at(middle + inward, reach.base + 1.2),
                    ));
                }
            }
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
    // A drawn roof's sides have their own arrows in their middles, so its
    // eaves' arrows stand a quarter of the way along.
    let along = if roof.outline.is_empty() { 0.5 } else { 0.25 };
    for (o, outline) in reach.outlines.iter().enumerate() {
        let n = outline.len();
        for edge in 0..n {
            let middle = outline[edge].lerp(outline[(edge + 1) % n], along);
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

/// Whether `shape`'s edges switch between sloping and gable ends.
fn switches_ends(shape: RoofShape) -> bool {
    matches!(
        shape,
        RoofShape::Gable
            | RoofShape::Hip
            | RoofShape::Gambrel
            | RoofShape::Saltbox
            | RoofShape::ClippedGable
            | RoofShape::DutchGable
    )
}

/// A roof over one four-cornered outline with two gable ends: the other
/// two sides' middles (where the ends go when the ridge turns), and the
/// outline's middle (where its ring stands).
fn ridge_turn(plan: &Plan, roof: &Roof) -> Option<(Vec<Vec2>, Vec2)> {
    if !switches_ends(roof.shape) {
        return None;
    }
    let all = roof_ends(plan, roof);
    let [(outline, ends)] = all.as_slice() else {
        return None;
    };
    if outline.len() != 4 || ends.iter().filter(|&&e| e).count() != 2 {
        return None;
    }
    let middle = |i: usize| (outline[i] + outline[(i + 1) % 4]) / 2.0;
    let others = (0..4)
        .filter(|&i| !ends[i] && can_be_end(outline, i))
        .map(middle)
        .collect::<Vec<_>>();
    (others.len() == 2).then(|| (others, outline.iter().copied().sum::<Vec2>() / 4.0))
}

/// What a click on edge `edge` of outline `outline`'s end switch does:
/// a gable end there slopes, a slope becomes a gable end (not beside
/// another, and only where both its corners stick out). None if it
/// can't.
fn switched(plan: &Plan, roof: &Roof, outline: usize, edge: usize) -> Option<PlanAction> {
    let all = roof_ends(plan, roof);
    let (line, ends) = all.get(outline)?;
    let n = line.len();
    let on = !*ends.get(edge)?;
    if on && (!can_be_end(line, edge) || ends[(edge + n - 1) % n] || ends[(edge + 1) % n]) {
        return None;
    }
    // Every outline's ends, by their edges' middles, with this one
    // switched.
    let mut points = Vec::new();
    for (o, (line, ends)) in all.iter().enumerate() {
        let n = line.len();
        for i in 0..n {
            let end = if o == outline && i == edge {
                on
            } else {
                ends[i]
            };
            if end {
                points.push((line[i] + line[(i + 1) % n]) / 2.0);
            }
        }
    }
    let shape = (roof.shape == RoofShape::Hip && on).then_some(RoofShape::Gable);
    Some(PlanAction::SetGableEnds {
        roof: roof.id,
        points: gable_points_text(&points),
        shape,
        what: if on {
            "Gable an Edge of"
        } else {
            "Slope an Edge of"
        },
    })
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
    // Shift drags free (the shared rules' one free key).
    let free = modifiers.shift;
    if let Some(drag) = input.roof_drag.clone() {
        if !down {
            input.roof_drag = None;
            input.released = drag.moved;
            if drag.moved {
                return Some((None, true));
            }
            // A click picks the handle, for a typed value; a double-click
            // on a side adds a corner there.
            if input.double_clicked {
                input.roof_picked = None;
                return Some((clicked(plan, &drag), true));
            }
            input.roof_picked = Some((drag.roof, drag.handle));
            input.typed.clear();
            return Some((None, true));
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
    let Some(roof) = selected(plan, selection) else {
        input.roof_picked = None;
        return None;
    };
    if input.roof_picked.is_some_and(|(id, _)| id != roof.id) {
        input.roof_picked = None;
    }
    let all = handles(plan, roof);
    input.roof_hot = over.and_then(|pointer| under(&all, screen, pointer));
    let Some(hot) = input.roof_hot else {
        // A press off the handles lets go of the picked one.
        if pressed {
            input.roof_picked = None;
        }
        return None;
    };
    if !pressed {
        return Some((None, true));
    }
    // The ring and the end switches are clicked, not dragged.
    let click = match hot {
        Handle::Ridge => ridge_turn(plan, roof).map(|(others, _)| PlanAction::SetGableEnds {
            roof: roof.id,
            points: gable_points_text(&others),
            shape: None,
            what: "Turn the Ridge of",
        }),
        Handle::End { outline, edge } => switched(plan, roof, outline, edge),
        _ => {
            return start_drag(input, plan, roof, hot, &all);
        }
    };
    input.released = click.is_some();
    Some((click, true))
}

/// Starts dragging `hot`, one of `roof`'s handles `all`.
fn start_drag(
    input: &mut PlanInput,
    plan: &Plan,
    roof: &Roof,
    hot: Handle,
    all: &[(Handle, Vec3)],
) -> Option<(Option<PlanAction>, bool)> {
    let grab = all.iter().find(|(h, _)| *h == hot).map(|(_, at)| *at)?;
    let reach = roof_reach(plan, roof);
    let value = match hot {
        Handle::Peak => height_now(plan, roof),
        Handle::Raise => reach.base,
        Handle::Overhang { .. } => roof.overhang,
        Handle::Ridge | Handle::End { .. } | Handle::Corner(_) | Handle::Side(_) => 0.0,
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
        Handle::Ridge | Handle::End { .. } => None,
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

/// What a double-click on `drag`'s handle does: on a side, a corner
/// added in its middle.
fn clicked(plan: &Plan, drag: &RoofDrag) -> Option<PlanAction> {
    plan.roofs.iter().find(|r| r.id == drag.roof)?;
    let mut outline = drag.outline.clone();
    let n = outline.len();
    let Handle::Side(k) = drag.handle else {
        return None;
    };
    let middle = (outline[k] + outline[(k + 1) % n]) / 2.0;
    outline.insert(k + 1, middle);
    // Kept as it's given: a corner on a straight side is one to drag,
    // not dropped as straight-through.
    set_outline_raw(drag.roof, &outline, "Add a corner to")
}

/// The picked handle's keys: typing a value and Enter sets it, Delete or
/// Backspace takes a picked corner away, Esc lets go. What happened, if a
/// key did something.
pub(super) fn keys(
    input: &mut PlanInput,
    ui: &egui::Ui,
    plan: &Plan,
) -> Option<(Option<PlanAction>, bool)> {
    let (id, handle) = input.roof_picked?;
    if input.tool != PlanTool::Select {
        input.roof_picked = None;
        return None;
    }
    let Some(roof) = plan.roofs.iter().find(|r| r.id == id) else {
        input.roof_picked = None;
        return None;
    };
    typed_line::take_typing(ui, &mut input.typed);
    let key = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
    if key(egui::Key::Escape) {
        if input.typed.is_empty() {
            input.roof_picked = None;
        } else {
            input.typed.clear();
        }
        return Some((None, true));
    }
    // Tab uses what's typed, as Enter does, and picks the next handle
    // that takes a value (shared tool rule 8); Shift+Tab the one before.
    // (Shift+Tab first: a plain Tab's check would take it too.)
    let back = ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab));
    if back || key(egui::Key::Tab) {
        let typed = std::mem::take(&mut input.typed);
        let action = typed_value(plan, roof, handle, &typed);
        if let Some(next) = next_typed(plan, roof, handle, back) {
            input.roof_picked = Some((id, next));
        }
        input.released = action.is_some();
        return Some((action, true));
    }
    if key(egui::Key::Enter) {
        let typed = std::mem::take(&mut input.typed);
        let action = typed_value(plan, roof, handle, &typed);
        input.released = action.is_some();
        return Some((action, true));
    }
    if input.typed.is_empty()
        && let Handle::Corner(k) = handle
        && (key(egui::Key::Delete) || key(egui::Key::Backspace))
    {
        input.roof_picked = None;
        let mut outline = roof.outline.clone();
        if outline.len() <= DRAWN_FEWEST || k >= outline.len() {
            return Some((None, true));
        }
        outline.remove(k);
        input.released = true;
        return Some((set_outline(id, &outline, "Take a corner away from"), true));
    }
    None
}

/// The handle after `handle` (before it, `back`) of those that take a
/// typed value, in order: its height, how high it stands, its eaves (one
/// value for every eave), then a drawn roof's sides; round again after the
/// last. From a handle that takes none (a corner), the first (or last).
fn next_typed(plan: &Plan, roof: &Roof, handle: Handle, back: bool) -> Option<Handle> {
    let eaves = |h: &Handle| matches!(h, Handle::Overhang { .. });
    let mut order: Vec<Handle> = Vec::new();
    for (h, _) in handles(plan, roof) {
        let takes = match h {
            Handle::Peak | Handle::Raise | Handle::Side(_) => true,
            Handle::Overhang { .. } => !order.iter().any(eaves),
            _ => false,
        };
        if takes {
            order.push(h);
        }
    }
    // Its height first, then its base, its eaves and its sides.
    let rank = |h: &Handle| match h {
        Handle::Peak => 0,
        Handle::Raise => 1,
        Handle::Overhang { .. } => 2,
        _ => 3,
    };
    order.sort_by_key(rank);
    let n = order.len();
    if n == 0 {
        return None;
    }
    let at = order
        .iter()
        .position(|h| *h == handle || (eaves(h) && eaves(&handle)));
    Some(match (at, back) {
        (Some(at), false) => order[(at + 1) % n],
        (Some(at), true) => order[(at + n - 1) % n],
        (None, false) => order[0],
        (None, true) => order[n - 1],
    })
}

/// A typed length: any unit, as walls take; a side's may be less than 0
/// (moved in).
fn signed_length(text: &str) -> Option<f32> {
    let text = text.trim();
    match text.strip_prefix('-') {
        Some(rest) => typed_line::length_of(rest).map(|v| -v),
        None => typed_line::length_of(text),
    }
}

/// What `typed` sets `handle` of `roof` to.
fn typed_value(plan: &Plan, roof: &Roof, handle: Handle, typed: &str) -> Option<PlanAction> {
    let value = signed_length(typed)?;
    let number = |label: &'static str, name: &'static str, value: f32| PlanAction::SetNumbers {
        label,
        values: vec![(roof.id, name, value)],
    };
    match handle {
        Handle::Peak => Some(number("Set Roof Height", "Height", value.max(LOWEST))),
        Handle::Raise => Some(number("Raise Roof", "Base", value.max(0.1))),
        Handle::Overhang { .. } => Some(number(
            "Set Eave Overhang",
            "Overhang",
            value.clamp(0.0, 20.0),
        )),
        Handle::Side(k) => {
            let mut outline = roof.outline.clone();
            let n = outline.len();
            if k >= n {
                return None;
            }
            let way = outward(&outline, k);
            outline[k] += way * value;
            outline[(k + 1) % n] += way * value;
            set_outline(roof.id, &outline, "Move a side of")
        }
        Handle::Ridge | Handle::End { .. } | Handle::Corner(_) => {
            let _ = plan;
            None
        }
    }
}

/// What `handle` of `roof` stands at now, in words, for its label.
fn value_text(plan: &Plan, roof: &Roof, handle: Handle) -> String {
    match handle {
        Handle::Peak => format!("Peak {}", length_text(height_now(plan, roof))),
        Handle::Raise => format!("Eaves at {}", length_text(roof_reach(plan, roof).base)),
        Handle::Overhang { .. } => format!("Overhang {}", length_text(roof.overhang)),
        Handle::Ridge => "Turn the ridge".to_owned(),
        Handle::End { outline, edge } => {
            let gable = roof_ends(plan, roof)
                .get(outline)
                .and_then(|(_, ends)| ends.get(edge).copied())
                .unwrap_or(false);
            if gable {
                "Gable end: click to slope it".to_owned()
            } else {
                "Slope: click for a gable end".to_owned()
            }
        }
        Handle::Corner(k) => roof.outline.get(k).map_or(String::new(), |p| {
            format!("{}, {}", length_text(p.x), length_text(p.y))
        }),
        Handle::Side(k) => {
            let n = roof.outline.len().max(1);
            let (a, b) = (roof.outline[k % n], roof.outline[(k + 1) % n]);
            format!("Side {}: type how far out", length_text(a.distance(b)))
        }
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
/// eaves' foot, each handle (the one under the mouse, held or picked
/// lit) and the lit one's value, or what's being typed for it.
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
    let picked = input
        .roof_picked
        .filter(|(id, _)| *id == roof.id)
        .map(|(_, h)| h);
    let lit = held.or(input.roof_hot).or(picked);
    let all = handles(plan, roof);
    let ends_now = roof_ends(plan, roof);
    for &(handle, at) in &all {
        let Some(on_screen) = screen.point(at) else {
            continue;
        };
        let on = lit == Some(handle) || picked == Some(handle);
        let (fill, ink) = if on {
            (SELECTED_COLOR, egui::Color32::WHITE)
        } else {
            (egui::Color32::WHITE, SELECTED_COLOR)
        };
        let stroke = egui::Stroke::new(1.5, SELECTED_COLOR);
        // Which way an arrow points on the screen: up, or out on the plan.
        let toward = |way: Vec3| {
            screen
                .point(at + way)
                .map(|p| (p - on_screen).normalized())
                .unwrap_or(egui::vec2(0.0, -1.0))
        };
        match handle {
            Handle::Peak => arrows(painter, on_screen, toward(Vec3::Y), true, (fill, stroke)),
            Handle::Raise => {
                arrows(painter, on_screen, toward(Vec3::Y), true, (fill, stroke));
                let across = toward(Vec3::Y).rot90() * 8.0;
                painter.line_segment(
                    [on_screen - across, on_screen + across],
                    egui::Stroke::new(3.0, SELECTED_COLOR),
                );
            }
            Handle::Overhang { outline, edge } => {
                let way = reach
                    .outlines
                    .get(outline)
                    .map_or(Vec2::X, |line| outward(line, edge));
                let world = plan.to_world(way, 0.0) - plan.to_world(Vec2::ZERO, 0.0);
                arrows(painter, on_screen, toward(world), false, (fill, stroke));
            }
            Handle::Side(k) => {
                let way = outward(&roof.outline, k);
                let world = plan.to_world(way, 0.0) - plan.to_world(Vec2::ZERO, 0.0);
                arrows(painter, on_screen, toward(world), true, (fill, stroke));
            }
            Handle::End { outline, edge } => {
                let gable = ends_now
                    .get(outline)
                    .and_then(|(_, ends)| ends.get(edge).copied())
                    .unwrap_or(false);
                end_picture(painter, on_screen, gable, (fill, stroke));
            }
            Handle::Corner(_) => {
                painter.circle_filled(on_screen, 5.0, fill);
                painter.circle_stroke(on_screen, 5.0, stroke);
            }
            Handle::Ridge => {
                // A ring with an arrowhead: turn.
                painter.circle_filled(on_screen, 8.0, fill);
                let ring: Vec<egui::Pos2> = (0..=12)
                    .map(|k| {
                        let a = std::f32::consts::FRAC_PI_2 * 3.0 * k as f32 / 12.0;
                        on_screen + egui::vec2(a.cos(), -a.sin()) * 5.0
                    })
                    .collect();
                let tip = *ring.last().unwrap_or(&on_screen);
                painter.add(egui::Shape::line(ring, egui::Stroke::new(2.0, ink)));
                let stroke = egui::Stroke::new(2.0, ink);
                painter.line_segment([tip, tip + egui::vec2(-3.0, -2.5)], stroke);
                painter.line_segment([tip, tip + egui::vec2(3.0, -2.5)], stroke);
                painter.circle_stroke(on_screen, 8.0, egui::Stroke::new(1.5, SELECTED_COLOR));
            }
        }
    }
    // The lit handle's value: what a drag sets it to, what's typed, or
    // what it is now.
    let Some(handle) = lit else {
        return;
    };
    let Some(at) = all
        .iter()
        .find(|(h, _)| *h == handle)
        .and_then(|(_, at)| screen.point(*at))
    else {
        return;
    };
    let text = match (&input.roof_drag, picked == Some(handle)) {
        (Some(drag), _) if drag.now.is_some() => drag.now.clone().unwrap_or_default(),
        (_, true) if !input.typed.is_empty() => format!("{}|", input.typed),
        (_, true) if handle != Handle::Ridge => {
            format!("{} (type a value, Enter)", value_text(plan, roof, handle))
        }
        _ => value_text(plan, roof, handle),
    };
    label(painter, at + egui::vec2(0.0, -24.0), text);
}

/// An edge's end switch: a little gable (a house end with its peak) when
/// it's a gable end, a slope (a wedge leaning in) when it slopes.
fn end_picture(
    painter: &egui::Painter,
    at: egui::Pos2,
    gable: bool,
    (fill, stroke): (egui::Color32, egui::Stroke),
) {
    let rect = egui::Rect::from_center_size(at, egui::vec2(14.0, 12.0));
    painter.rect_filled(rect, 2.0, fill);
    painter.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Middle);
    let ink = if fill == egui::Color32::WHITE {
        stroke.color
    } else {
        egui::Color32::WHITE
    };
    let (l, r, t, b) = (
        rect.left() + 3.0,
        rect.right() - 3.0,
        rect.top() + 2.5,
        rect.bottom() - 2.5,
    );
    let shape = if gable {
        vec![
            egui::pos2(l, b),
            egui::pos2(l, t + 4.0),
            egui::pos2(at.x, t),
            egui::pos2(r, t + 4.0),
            egui::pos2(r, b),
        ]
    } else {
        vec![egui::pos2(l, b), egui::pos2(r, t), egui::pos2(r, b)]
    };
    painter.add(egui::Shape::convex_polygon(shape, ink, egui::Stroke::NONE));
}

/// The shared arrow handle at `at` pointing `way` on the screen (and back
/// too if `both`), filled with `fill`.
fn arrows(
    painter: &egui::Painter,
    at: egui::Pos2,
    way: egui::Vec2,
    both: bool,
    (fill, stroke): (egui::Color32, egui::Stroke),
) {
    let side = way.rot90();
    let head = |tip: egui::Pos2, way: egui::Vec2| {
        vec![
            tip,
            tip - way * 6.0 + side * 4.5,
            tip - way * 6.0 - side * 4.5,
        ]
    };
    let reach = 9.0;
    painter.line_segment(
        [if both { at - way * reach } else { at }, at + way * reach],
        egui::Stroke::new(3.0, stroke.color),
    );
    painter.add(egui::Shape::convex_polygon(
        head(at + way * reach, way),
        fill,
        stroke,
    ));
    if both {
        painter.add(egui::Shape::convex_polygon(
            head(at - way * reach, -way),
            fill,
            stroke,
        ));
    } else {
        painter.circle_filled(at, 3.0, stroke.color);
    }
}
