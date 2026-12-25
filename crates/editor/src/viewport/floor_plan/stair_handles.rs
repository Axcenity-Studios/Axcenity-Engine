//! Handles on selected stairs and ramps in the Scene view (the building
//! tools plan's step 8, approved by Paul 2026-12-25), with the Select
//! tool, in the shared handle shapes (`tools-ux-plan/shared-rules.md`
//! rule 11: round dot a point, arrow a push or pull, ring a turn):
//!
//! - an arrow out from each side of a flight or ramp piece: how wide it
//!   is (`Width`, both sides alike);
//! - a dot along a straight flight or ramp piece: drag it out to bend it
//!   there, into two pieces that meet at a landing;
//! - an up arrow over each landing between two ramp pieces: how high the
//!   landing is (the `Rise` of the piece below it; the rest of the run
//!   climbs what's left). A flight of stairs' top, a landing or not, has
//!   its own up arrow already (`Drag::StairTop`, which sets its Rise);
//! - a ring round the foot of a run: swing its bottom flight round the
//!   landing (or top) it climbs to, keeping its length.
//!
//! The points themselves (a foot, a top, a landing) are dragged as before,
//! with their round dots. Hovering a handle shows its value, beside it and
//! clear of the rest; a click picks a width, height or swing handle, and
//! typing a value (a length in any unit, a swing in degrees) and Enter
//! sets it, Esc lets go. Flat drags round to the panel's grid, heights to
//! the Move step and swings to 15°; Shift drags free. Each change is one
//! undo step.

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::{JOIN, Plan, StairShape, ramp_pieces};
use axcenity_render::glam::{Vec2, Vec3};
use eframe::egui;

use super::typed_line;
use super::{
    GHOST_COLOR, PlanAction, PlanInput, PlanTool, SELECTED_COLOR, label, length_text, round_to,
};
use crate::screen::Screen;

/// How near a handle the mouse must be to take it, in points.
const GRAB: f32 = 9.0;
/// The foot ring's radius on the screen, and how far either side of it
/// still takes it (inside that is the foot's own dot).
const RING: f32 = 17.0;
const RING_BAND: f32 = 5.0;
/// Units out past a piece's side its width arrows stand.
const ARROW_OUT: f32 = 0.8;
/// Units over a landing its height arrow stands.
const ARROW_UP: f32 = 1.2;
/// How far a handle's value stands off it on the screen, in points: out
/// the way it points, clear of it and the piece.
const LABEL_OFF: f32 = 34.0;
/// Units back from a piece's foot its own label stands, past the ring.
const SUMMARY_BACK: f32 = 2.5;
/// How far up a piece its width arrows stand.
const WIDTH_AT: f32 = 0.18;
/// How far up a piece its bend dot stands.
const BEND_AT: f32 = 0.65;
/// Degrees a swing rounds to, unless Shift is held.
const SWING_STEP: f32 = 15.0;
/// The narrowest a piece may be made, and the shortest either half of a
/// bend, in units.
const NARROWEST: f32 = 1.0;
const SHORTEST: f32 = 1.0;

/// One of a piece's handles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handle {
    /// The arrow out of its left (-1) or right (1) side, seen going up.
    Width { piece: InstanceId, side: i8 },
    /// The dot in its middle, to bend it.
    Bend(InstanceId),
    /// The up arrow over the landing at its top.
    Landing(InstanceId),
    /// The ring round its foot.
    Swing(InstanceId),
}

impl Handle {
    fn piece(self) -> InstanceId {
        match self {
            Handle::Width { piece, .. } => piece,
            Handle::Bend(piece) | Handle::Landing(piece) | Handle::Swing(piece) => piece,
        }
    }
}

/// A handle being dragged, from the piece as it was.
#[derive(Clone, Debug, PartialEq)]
pub struct HandleDrag {
    handle: Handle,
    /// Where the handle was grabbed, in the world.
    grab: Vec3,
    /// The piece as it was: its line, width and the height of its top.
    start: Vec2,
    end: Vec2,
    width: f32,
    top: f32,
    /// Where a bend goes now, on the plan.
    bend: Option<Vec2>,
    /// The mouse moved since.
    moved: bool,
    /// What the drag sets now, in words, for the label.
    now: Option<String>,
}

/// A flight of stairs or a ramp piece, as its handles see it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    id: InstanceId,
    ramp: bool,
    start: Vec2,
    end: Vec2,
    width: f32,
    /// How high its foot and top stand.
    foot: f32,
    top: f32,
    /// Its own `Rise`'s floor: its foot (stairs' Rise is from their own
    /// flight's foot, a ramp's from its piece's).
    straight: bool,
    /// Another piece of its run ends at its foot, or starts at its top.
    after_one: bool,
    before_one: bool,
}

impl Piece {
    fn along(&self) -> Vec2 {
        (self.end - self.start).normalize_or_zero()
    }

    /// Its middle line's point `t` of the way up, and how high its steps
    /// or slope are there.
    fn at(&self, t: f32) -> (Vec2, f32) {
        (
            self.start.lerp(self.end, t),
            self.foot + (self.top - self.foot) * t,
        )
    }
}

/// Every flight of stairs and ramp piece of `plan`.
fn pieces(plan: &Plan) -> Vec<Piece> {
    let mut out = Vec::new();
    for stair in &plan.stairs {
        let straight = stair.shape == StairShape::Straight;
        let (foot, top) = if straight {
            (stair.flight.base, stair.flight.top())
        } else {
            (stair.base, stair.base + stair.rise)
        };
        let joined = |a: Vec2, b: Vec2| straight && a.distance(b) <= JOIN;
        out.push(Piece {
            id: stair.id,
            ramp: false,
            start: stair.start,
            end: stair.end,
            width: stair.width,
            foot,
            top,
            straight,
            after_one: plan.stairs.iter().any(|s| {
                s.id != stair.id && s.shape == StairShape::Straight && joined(s.end, stair.start)
            }),
            before_one: plan.stairs.iter().any(|s| {
                s.id != stair.id && s.shape == StairShape::Straight && joined(s.start, stair.end)
            }),
        });
    }
    let shared = ramp_pieces(&plan.ramps);
    for (ramp, piece) in plan.ramps.iter().zip(&shared) {
        out.push(Piece {
            id: ramp.id,
            ramp: true,
            start: ramp.start,
            end: ramp.end,
            width: ramp.width,
            foot: piece.foot,
            top: piece.top(),
            straight: true,
            after_one: piece.before.is_some(),
            before_one: piece.after.is_some(),
        });
    }
    out
}

/// The selected pieces' handles and where they stand in the world.
fn handles(plan: &Plan, selection: &[InstanceId]) -> Vec<(Handle, Vec3)> {
    let mut out = Vec::new();
    let world = |p: Vec2, up: f32| plan.to_world(p, up);
    for piece in pieces(plan)
        .into_iter()
        .filter(|p| selection.contains(&p.id))
    {
        let along = piece.along();
        if along == Vec2::ZERO {
            continue;
        }
        // The width arrows near its foot, well clear of the Move arrows in
        // its middle, which point out the same ways.
        let (middle, up) = piece.at(WIDTH_AT);
        for side in [-1i8, 1] {
            // `perp` is to the left going up.
            let out_of = -along.perp() * f32::from(side);
            out.push((
                Handle::Width {
                    piece: piece.id,
                    side,
                },
                world(middle + out_of * (piece.width / 2.0 + ARROW_OUT), up + 0.1),
            ));
        }
        if piece.straight && piece.start.distance(piece.end) >= SHORTEST * 2.0 {
            // Past its middle, clear of the Move tool's up arrow there.
            let (middle, up) = piece.at(BEND_AT);
            out.push((Handle::Bend(piece.id), world(middle, up + 0.1)));
        }
        // Stairs' tops have their own up arrow (`Drag::StairTop`).
        if piece.ramp && piece.before_one {
            out.push((
                Handle::Landing(piece.id),
                world(piece.end, piece.top + ARROW_UP),
            ));
        }
        if !piece.after_one {
            out.push((Handle::Swing(piece.id), world(piece.start, piece.foot)));
        }
    }
    out
}

/// The handle under `pointer`: the foot ring by its band, the rest by
/// their middles.
fn under(handles: &[(Handle, Vec3)], screen: &Screen, pointer: egui::Pos2) -> Option<Handle> {
    handles
        .iter()
        .filter_map(|&(handle, at)| {
            let away = screen.point(at)?.distance(pointer);
            let off = match handle {
                Handle::Swing(_) => (away - RING).abs(),
                _ => away,
            };
            let reach = match handle {
                Handle::Swing(_) => RING_BAND,
                _ => GRAB,
            };
            (off <= reach).then_some((off, handle))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, handle)| handle)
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

/// "Stairs" or "Ramp", for an undo step's name.
fn noun(piece: &HandleDrag, plan: &Plan) -> &'static str {
    if plan.ramps.iter().any(|r| r.id == piece.handle.piece()) {
        "Ramp"
    } else {
        "Stairs"
    }
}

/// What dragging `drag` to where `ray` points does, and its value in
/// words. A bend is placed when it's let go (see [`input`]).
fn dragged(
    plan: &Plan,
    drag: &mut HandleDrag,
    ray: axcenity_scene::Ray,
    (grid, step, free): (f32, f32, bool),
) -> Option<(Option<PlanAction>, String)> {
    let along = (drag.end - drag.start).normalize_or_zero();
    match drag.handle {
        Handle::Width { piece, .. } => {
            let at = on_level(plan, ray, drag.grab.y)?;
            // Both sides alike: twice the mouse's distance from its middle
            // line, less the arrow's own way out.
            let out = (at - drag.start).dot(along.perp()).abs();
            let width = round_to(((out - ARROW_OUT) * 2.0).max(NARROWEST), grid).max(NARROWEST);
            let label = if noun(drag, plan) == "Ramp" {
                "Set Ramp Width"
            } else {
                "Set Stairs Width"
            };
            Some((
                Some(PlanAction::SetNumbers {
                    label,
                    values: vec![(piece, "Width", width)],
                }),
                format!("Width {}", length_text(width)),
            ))
        }
        Handle::Landing(piece) => {
            let by = round_to(up_along(drag.grab, ray)?, step);
            let piece_now = pieces(plan).into_iter().find(|p| p.id == piece)?;
            let top = (drag.top + by).max(piece_now.foot + 0.25);
            Some((
                Some(PlanAction::SetNumbers {
                    label: "Set Landing Height",
                    values: vec![(piece, "Rise", top - piece_now.foot)],
                }),
                format!("Landing {} up", length_text(top)),
            ))
        }
        Handle::Swing(piece) => {
            let at = on_level(plan, ray, drag.grab.y)?;
            let from = drag.start - drag.end;
            let to = at - drag.end;
            if to.length() < 0.1 {
                return None;
            }
            let mut turn = from.angle_to(to).to_degrees();
            if !free {
                turn = (turn / SWING_STEP).round() * SWING_STEP;
            }
            let start = drag.end + Vec2::from_angle(turn.to_radians()).rotate(from);
            let start = Vec2::new(round_to(start.x, 0.01), round_to(start.y, 0.01));
            Some((
                Some(PlanAction::SwingFoot { piece, start }),
                format!("Swing {turn:.0}°"),
            ))
        }
        Handle::Bend(_) => {
            let at = on_level(plan, ray, drag.grab.y)?;
            let at = Vec2::new(round_to(at.x, grid), round_to(at.y, grid));
            let fits = at.distance(drag.start) >= SHORTEST && at.distance(drag.end) >= SHORTEST;
            drag.bend = fits.then_some(at);
            let text = if fits {
                let turn = (at - drag.start).angle_to(drag.end - at).to_degrees().abs();
                format!("Bend {turn:.0}° at a landing")
            } else {
                "Too near an end to bend".to_owned()
            };
            Some((None, text))
        }
    }
}

/// The Select tool's input on the selected stairs' and ramps' handles.
/// None when the mouse isn't on one (and none is held): the Select tool
/// goes on.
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
        input.stair_drag = None;
        input.stair_hot = None;
        return None;
    }
    if input.drag.is_some() || input.arrow_drag.is_some() {
        return None;
    }
    // Shift drags free (the shared rules' one free key).
    let free = modifiers.shift;
    if let Some(mut drag) = input.stair_drag.take() {
        if !down {
            input.released = drag.moved;
            // A bend is made when it's let go, in one step.
            if let (Handle::Bend(piece), Some(at), true) = (drag.handle, drag.bend, drag.moved) {
                return Some((Some(PlanAction::BendRun { piece, at }), true));
            }
            // A click picks the handle, for a typed value.
            if !drag.moved && takes_a_value(drag.handle) {
                input.stair_picked = Some(drag.handle);
                input.typed.clear();
            }
            return Some((None, true));
        }
        let pointer = over?;
        let (grid, step) = if free {
            (0.0, 0.0)
        } else {
            (input.grid, input.move_step.unwrap_or(0.0))
        };
        let made = dragged(plan, &mut drag, screen.ray(pointer), (grid, step, free));
        drag.moved |= screen
            .point(drag.grab)
            .is_none_or(|at| at.distance(pointer) > 3.0);
        drag.now = made.as_ref().map(|(_, text)| text.clone());
        let action = made.and_then(|(action, _)| action).filter(|_| drag.moved);
        input.stair_drag = Some(drag);
        return Some((action, true));
    }
    let all = handles(plan, selection);
    if input
        .stair_picked
        .is_some_and(|picked| !all.iter().any(|(h, _)| *h == picked))
    {
        input.stair_picked = None;
    }
    input.stair_hot = over.and_then(|pointer| under(&all, screen, pointer));
    let Some(hot) = input.stair_hot else {
        // A press off the handles lets go of the picked one.
        if pressed {
            input.stair_picked = None;
        }
        return None;
    };
    if !pressed {
        return Some((None, true));
    }
    let piece = pieces(plan).into_iter().find(|p| p.id == hot.piece())?;
    let grab = all.iter().find(|(h, _)| *h == hot).map(|(_, at)| *at)?;
    input.stair_drag = Some(HandleDrag {
        handle: hot,
        grab,
        start: piece.start,
        end: piece.end,
        width: piece.width,
        top: piece.top,
        bend: None,
        moved: false,
        now: None,
    });
    Some((Some(PlanAction::Pick(piece.id)), true))
}

/// Whether a click on `handle` picks it for a typed value: a bend is
/// dragged out, not typed.
fn takes_a_value(handle: Handle) -> bool {
    !matches!(handle, Handle::Bend(_))
}

/// The picked handle's keys: typing a value and Enter sets it, Esc lets
/// go (or clears what's typed). What happened, if a key did something.
pub(super) fn keys(
    input: &mut PlanInput,
    ui: &egui::Ui,
    plan: &Plan,
) -> Option<(Option<PlanAction>, bool)> {
    let handle = input.stair_picked?;
    if input.tool != PlanTool::Select {
        input.stair_picked = None;
        return None;
    }
    typed_line::take_typing(ui, &mut input.typed);
    let key = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
    if key(egui::Key::Escape) {
        if input.typed.is_empty() {
            input.stair_picked = None;
        } else {
            input.typed.clear();
        }
        return Some((None, true));
    }
    if key(egui::Key::Enter) {
        let typed = std::mem::take(&mut input.typed);
        let action = typed_value(plan, handle, &typed);
        input.released = action.is_some();
        return Some((action, true));
    }
    // Tab sets what's typed, as Enter does, and goes on to the piece's
    // next value; Shift+Tab goes back (shared tool rule 8). Shift+Tab is
    // taken first: `consume_key` with no modifiers takes it too.
    let back = ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab));
    if back || key(egui::Key::Tab) {
        let typed = std::mem::take(&mut input.typed);
        let action = typed_value(plan, handle, &typed);
        input.released = action.is_some();
        input.stair_picked = next_value(plan, handle, back).or(Some(handle));
        return Some((action, true));
    }
    None
}

/// The handle after `handle` (before it, `back`) among its piece's typed
/// values, round and round: its width, the landing's height over it
/// (a ramp's), then its swing (at a run's foot).
fn next_value(plan: &Plan, handle: Handle, back: bool) -> Option<Handle> {
    let piece = pieces(plan).into_iter().find(|p| p.id == handle.piece())?;
    let mut values = vec![Handle::Width {
        piece: piece.id,
        side: 1,
    }];
    if piece.ramp && piece.before_one {
        values.push(Handle::Landing(piece.id));
    }
    if !piece.after_one {
        values.push(Handle::Swing(piece.id));
    }
    let same = |h: &Handle| match (h, handle) {
        (Handle::Width { .. }, Handle::Width { .. }) => true,
        _ => *h == handle,
    };
    let at = values.iter().position(same)?;
    let n = values.len();
    let next = if back { (at + n - 1) % n } else { (at + 1) % n };
    Some(values[next])
}

/// Degrees typed (`45`, `-30°`, `90/2`): left round is more than 0.
fn degrees_of(text: &str) -> Option<f32> {
    let text = text.trim().trim_end_matches('°');
    let value = axcenity_core::formula::evaluate(text)?;
    (value.is_finite() && value.abs() <= 360.0).then_some(value as f32)
}

/// What `typed` sets `handle` to: a width, a landing's height (how high
/// it stands) or a swing (degrees round from where the foot is now).
fn typed_value(plan: &Plan, handle: Handle, typed: &str) -> Option<PlanAction> {
    let piece = pieces(plan).into_iter().find(|p| p.id == handle.piece())?;
    match handle {
        Handle::Width { piece: id, .. } => {
            let width = typed_line::length_of(typed)?.max(NARROWEST);
            Some(PlanAction::SetNumbers {
                label: if piece.ramp {
                    "Set Ramp Width"
                } else {
                    "Set Stairs Width"
                },
                values: vec![(id, "Width", width)],
            })
        }
        Handle::Landing(id) => {
            let top = typed_line::length_of(typed)?.max(piece.foot + 0.25);
            Some(PlanAction::SetNumbers {
                label: "Set Landing Height",
                values: vec![(id, "Rise", top - piece.foot)],
            })
        }
        Handle::Swing(id) => {
            let turn = degrees_of(typed)?;
            let from = piece.start - piece.end;
            let start = piece.end + Vec2::from_angle(turn.to_radians()).rotate(from);
            Some(PlanAction::SwingFoot {
                piece: id,
                start: Vec2::new(round_to(start.x, 0.01), round_to(start.y, 0.01)),
            })
        }
        Handle::Bend(_) => None,
    }
}

/// Where a handle's value, a box `size` across, goes on the screen (the
/// point [`label`] draws it over): its near edge `LABEL_OFF` out from
/// `point` the way the handle points away from its piece (past a width
/// arrow's tip, beside a height arrow or the bend dot, below the foot's
/// ring), so it covers neither the handle nor the piece's other handles.
fn label_spot(
    plan: &Plan,
    screen: &Screen,
    (handle, point): (Handle, egui::Pos2),
    size: egui::Vec2,
) -> egui::Pos2 {
    // `label` draws its box's middle 14 above the point it's given.
    let given = |middle: egui::Pos2| middle + egui::vec2(0.0, 14.0);
    let Some(piece) = pieces(plan).into_iter().find(|p| p.id == handle.piece()) else {
        return given(point + egui::vec2(0.0, -LABEL_OFF));
    };
    let along = piece.along();
    let to_screen = |from: Vec3, way: Vec2| {
        let tip = screen.point(from + plan.to_world(way, 0.0) - plan.to_world(Vec2::ZERO, 0.0))?;
        let from = screen.point(from)?;
        let way = tip - from;
        (way.length() > 0.5).then(|| way.normalized())
    };
    let (middle, up) = piece.at(0.5);
    let centre = plan.to_world(middle, up);
    let (way, extra) = match handle {
        Handle::Width { side, .. } => (to_screen(centre, -along.perp() * f32::from(side)), 0.0),
        // Beside an up arrow or a dot: off to the piece's right.
        Handle::Landing(_) | Handle::Bend(_) => (to_screen(centre, along.perp() * -1.0), 0.0),
        // Past the ring, the way down the piece.
        Handle::Swing(_) => (to_screen(centre, -along), RING),
    };
    let way = way.unwrap_or(egui::vec2(0.0, -1.0));
    // Half the box, the way it goes out.
    let half = way.x.abs() * (size.x / 2.0 + 4.0) + way.y.abs() * (size.y / 2.0 + 2.0);
    given(point + way * (LABEL_OFF + extra + half))
}

/// The piece whose handle is held, under the mouse or picked: its own
/// label gives way to that handle's value.
pub(super) fn lit_piece(input: &PlanInput) -> Option<InstanceId> {
    if input.tool != PlanTool::Select {
        return None;
    }
    let held = input.stair_drag.as_ref().map(|d| d.handle);
    held.or(input.stair_hot)
        .or(input.stair_picked)
        .map(Handle::piece)
}

/// Where a selected flight's or ramp piece's own label ("up 9′ · 14
/// steps") goes, in the world: on the floor past its foot, beyond the
/// foot's ring, where none of its handles or Move arrows stand.
pub(super) fn summary_spot(plan: &Plan, id: InstanceId, lift: f32) -> Option<Vec3> {
    let piece = pieces(plan).into_iter().find(|p| p.id == id)?;
    let along = piece.along();
    if along == Vec2::ZERO {
        return None;
    }
    Some(plan.to_world(piece.start - along * SUMMARY_BACK, lift))
}

/// The selected stairs' and ramps' handles, with the Select tool: each
/// one (the one under the mouse or held lit) and the lit one's value, and
/// a bend's ghost while one is dragged out.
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
    let held = input.stair_drag.as_ref().map(|d| d.handle);
    let picked = input.stair_picked;
    let lit = held.or(input.stair_hot).or(picked);
    let all = handles(plan, selection);
    let ink = egui::Stroke::new(1.5, SELECTED_COLOR);
    for &(handle, at) in &all {
        let Some(point) = screen.point(at) else {
            continue;
        };
        let on = lit == Some(handle) || picked == Some(handle);
        let fill = if on {
            SELECTED_COLOR
        } else {
            egui::Color32::WHITE
        };
        match handle {
            Handle::Width { piece, side } => {
                let Some(p) = pieces(plan).into_iter().find(|p| p.id == piece) else {
                    continue;
                };
                let out_of = -p.along().perp() * f32::from(side);
                let tip =
                    screen.point(at + plan.to_world(out_of, 0.0) - plan.to_world(Vec2::ZERO, 0.0));
                if let Some(tip) = tip {
                    arrow_head(painter, point, (tip - point).normalized(), fill, ink);
                }
            }
            Handle::Landing(_) => {
                if let Some(up) = screen.point(at + Vec3::Y) {
                    let way = (up - point).normalized();
                    arrow_head(painter, point, way, fill, ink);
                    arrow_head(painter, point, -way, fill, ink);
                }
            }
            Handle::Bend(_) => {
                painter.circle_filled(point, 5.0, fill);
                painter.circle_stroke(point, 5.0, ink);
            }
            Handle::Swing(_) => {
                let width = if on { 3.5 } else { 2.0 };
                painter.circle_stroke(point, RING, egui::Stroke::new(width, SELECTED_COLOR));
            }
        }
    }
    // A bend being dragged out: the two pieces it'd make, meeting there.
    if let Some(drag) = &input.stair_drag
        && let (Handle::Bend(_), Some(at)) = (drag.handle, drag.bend)
    {
        let y = drag.grab.y;
        let level = |p: Vec2| {
            let w = plan.to_world(p, 0.0);
            screen.point(Vec3::new(w.x, y, w.z))
        };
        if let (Some(a), Some(b), Some(c)) = (level(drag.start), level(at), level(drag.end)) {
            let stroke = egui::Stroke::new(2.5, GHOST_COLOR);
            painter.line_segment([a, b], stroke);
            painter.line_segment([b, c], stroke);
            painter.circle_filled(b, 4.0, GHOST_COLOR);
        }
    }
    // The lit handle's value.
    let Some(handle) = lit else {
        return;
    };
    let Some(&(_, at)) = all.iter().find(|(h, _)| *h == handle) else {
        return;
    };
    let Some(point) = screen.point(at) else {
        return;
    };
    let text = match input.stair_drag.as_ref().and_then(|d| d.now.clone()) {
        Some(now) => now,
        None if picked == Some(handle) && !input.typed.is_empty() => format!("{}|", input.typed),
        None if picked == Some(handle) => {
            let what = if matches!(handle, Handle::Swing(_)) {
                "degrees"
            } else {
                "a value"
            };
            format!("{} (type {what}, Enter)", value_text(plan, handle))
        }
        None => value_text(plan, handle),
    };
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let size = painter
        .layout_no_wrap(text.clone(), font, egui::Color32::WHITE)
        .size();
    label(
        painter,
        label_spot(plan, screen, (handle, point), size),
        text,
    );
}

/// What `handle` stands at now, in words, for its label.
fn value_text(plan: &Plan, handle: Handle) -> String {
    let Some(piece) = pieces(plan).into_iter().find(|p| p.id == handle.piece()) else {
        return String::new();
    };
    match handle {
        Handle::Width { .. } => format!("Width {}", length_text(piece.width)),
        Handle::Landing(_) => format!("Landing {} up", length_text(piece.top)),
        Handle::Bend(_) => "Drag out to bend".to_owned(),
        Handle::Swing(_) => {
            if piece.ramp {
                "Swing the ramp's foot".to_owned()
            } else {
                "Swing the bottom flight".to_owned()
            }
        }
    }
}

/// The shared arrow handle: a filled triangle from `at` pointing `way`.
pub(super) fn arrow_head(
    painter: &egui::Painter,
    at: egui::Pos2,
    way: egui::Vec2,
    fill: egui::Color32,
    ink: egui::Stroke,
) {
    if !way.x.is_finite() || way.length() < 0.5 {
        return;
    }
    let side = egui::vec2(-way.y, way.x);
    let tip = at + way * 13.0;
    let base = at + way * 2.0;
    let points = vec![tip, base + side * 6.0, base - side * 6.0];
    painter.add(egui::Shape::convex_polygon(points, fill, ink));
}

#[cfg(test)]
mod tests {
    use axcenity_core::{ClassName, Value, Vector2, World};
    use axcenity_render::Camera;

    use super::super::tests::{SIZE, button, frame_on, screen, setup};
    use super::*;

    fn piece(
        world: &mut World,
        plan: InstanceId,
        class: ClassName,
        a: Vec2,
        b: Vec2,
    ) -> InstanceId {
        let id = world.create(class).unwrap();
        for (name, at) in [("Start", a), ("End", b)] {
            world
                .set_property(id, name, Value::Vector2(Vector2::new(at.x, at.y)))
                .unwrap();
        }
        world.set_parent(id, Some(plan)).unwrap();
        id
    }

    /// A drag from `from` to `to` with the Select tool, seen on `screen`
    /// with `selected` selected: every action it made.
    fn drag(
        world: &World,
        plan: InstanceId,
        (screen, selected): (&Screen, InstanceId),
        (from, to): (egui::Pos2, egui::Pos2),
        input: &mut PlanInput,
    ) -> Vec<PlanAction> {
        let ctx = crate::theme::test_context();
        [
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
            vec![egui::Event::PointerMoved(to)],
            vec![button(to, false)],
        ]
        .into_iter()
        .filter_map(|events| frame_on(&ctx, (screen, &[selected]), input, world, plan, events).0)
        .collect()
    }

    /// Where `handle` of the selected `id` is on `screen`.
    fn handle_at(
        world: &World,
        plan: InstanceId,
        id: InstanceId,
        handle: Handle,
        screen: &Screen,
    ) -> (Vec3, egui::Pos2) {
        let read = Plan::of(world, plan).unwrap();
        let at = handles(&read, &[id])
            .into_iter()
            .find(|(h, _)| *h == handle)
            .unwrap_or_else(|| panic!("no {handle:?}"))
            .1;
        (at, screen.point(at).unwrap())
    }

    #[test]
    fn a_width_arrow_drags_both_sides_out_alike() {
        let (_, mut world, plan) = setup();
        for class in [ClassName::PlanStair, ClassName::PlanRamp] {
            let id = piece(&mut world, plan, class, Vec2::ZERO, Vec2::new(0.0, 20.0));
            let screen = screen();
            let handle = Handle::Width { piece: id, side: 1 };
            let (at, from) = handle_at(&world, plan, id, handle, &screen);
            // Its right side goes up the plan's +x: dragged 2 out there.
            let to = screen.point(at + Vec3::X * 2.0).unwrap();
            let made = drag(
                &world,
                plan,
                (&screen, id),
                (from, to),
                &mut PlanInput::default(),
            );
            let width = made.iter().rev().find_map(|a| match a {
                PlanAction::SetNumbers { values, .. } => Some(values[0]),
                _ => None,
            });
            assert_eq!(width, Some((id, "Width", 8.0)), "{class:?} {made:?}");
            world.destroy(id).unwrap();
        }
    }

    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Clicks `at`, types `text` and presses Enter: what that sets.
    fn click_and_type(
        world: &World,
        plan: InstanceId,
        (screen, selected): (&Screen, InstanceId),
        at: egui::Pos2,
        text: &str,
        input: &mut PlanInput,
    ) -> Option<PlanAction> {
        let ctx = crate::theme::test_context();
        let mut frames = vec![
            vec![egui::Event::PointerMoved(at)],
            vec![button(at, true)],
            vec![button(at, false)],
        ];
        frames.extend(text.chars().map(|c| vec![egui::Event::Text(c.to_string())]));
        frames.push(vec![key(egui::Key::Enter)]);
        frames
            .into_iter()
            .filter_map(|events| {
                frame_on(&ctx, (screen, &[selected]), input, world, plan, events).0
            })
            .filter(|action| !matches!(action, PlanAction::Pick(_)))
            .last()
    }

    #[test]
    fn a_clicked_handle_takes_a_typed_width_height_or_swing() {
        let (_, mut world, plan) = setup();
        let screen = screen();
        // A width: both sides alike, in any unit.
        let id = piece(
            &mut world,
            plan,
            ClassName::PlanStair,
            Vec2::ZERO,
            Vec2::new(0.0, 20.0),
        );
        let (_, at) = handle_at(
            &world,
            plan,
            id,
            Handle::Width { piece: id, side: 1 },
            &screen,
        );
        let mut input = PlanInput::default();
        let made = click_and_type(&world, plan, (&screen, id), at, "6", &mut input);
        let Some(PlanAction::SetNumbers { label, values }) = made else {
            panic!("{made:?}");
        };
        assert_eq!(label, "Set Stairs Width");
        assert_eq!(values[0].0, id);
        assert!((values[0].2 - 6.0).abs() < 0.01, "{values:?}");
        assert!(input.takes_keys(), "picked, it keeps the keys till Esc");
        // A swing, in degrees round its top.
        let (_, middle) = handle_at(&world, plan, id, Handle::Swing(id), &screen);
        let ring = middle + egui::vec2(RING, 0.0);
        let mut input = PlanInput::default();
        let made = click_and_type(&world, plan, (&screen, id), ring, "90", &mut input);
        let Some(PlanAction::SwingFoot { start, .. }) = made else {
            panic!("{made:?}");
        };
        assert!(start.distance(Vec2::new(20.0, 20.0)) < 0.02, "{start}");
        world.destroy(id).unwrap();
        // A landing's height: how high it stands.
        let low = piece(
            &mut world,
            plan,
            ClassName::PlanRamp,
            Vec2::ZERO,
            Vec2::new(0.0, 12.0),
        );
        world.set_property(low, "Rise", Value::Number(1.0)).unwrap();
        piece(
            &mut world,
            plan,
            ClassName::PlanRamp,
            Vec2::new(0.0, 12.0),
            Vec2::new(12.0, 12.0),
        );
        let (_, at) = handle_at(&world, plan, low, Handle::Landing(low), &screen);
        let mut input = PlanInput::default();
        let made = click_and_type(&world, plan, (&screen, low), at, "0.7m", &mut input);
        let Some(PlanAction::SetNumbers { label, values }) = made else {
            panic!("{made:?}");
        };
        assert_eq!(label, "Set Landing Height");
        assert!(
            (values[0].2 - 2.0).abs() < 0.01,
            "0.7 m is 2 units up: {values:?}"
        );
    }

    #[test]
    fn tab_sets_a_typed_value_and_goes_on_to_the_next_and_shift_tab_goes_back() {
        let (_, mut world, plan) = setup();
        let screen = screen();
        let low = piece(
            &mut world,
            plan,
            ClassName::PlanRamp,
            Vec2::ZERO,
            Vec2::new(0.0, 12.0),
        );
        piece(
            &mut world,
            plan,
            ClassName::PlanRamp,
            Vec2::new(0.0, 12.0),
            Vec2::new(12.0, 12.0),
        );
        let ctx = crate::theme::test_context();
        let mut input = PlanInput::default();
        let width = Handle::Width {
            piece: low,
            side: 1,
        };
        let (_, at) = handle_at(&world, plan, low, width, &screen);
        let mut frame = |input: &mut PlanInput, events: Vec<egui::Event>| {
            frame_on(&ctx, (&screen, &[low]), input, &world, plan, events).0
        };
        frame(&mut input, vec![egui::Event::PointerMoved(at)]);
        frame(&mut input, vec![button(at, true)]);
        frame(&mut input, vec![button(at, false)]);
        assert_eq!(input.stair_picked, Some(width));
        let shift_tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        };
        // 6, Tab: the width is set, and the landing's height is next.
        frame(&mut input, vec![egui::Event::Text("6".into())]);
        let made = frame(&mut input, vec![key(egui::Key::Tab)]);
        assert!(
            matches!(
                &made,
                Some(PlanAction::SetNumbers {
                    label: "Set Ramp Width",
                    ..
                })
            ),
            "{made:?}"
        );
        assert!(input.take_released(), "its own undo step");
        assert_eq!(input.stair_picked, Some(Handle::Landing(low)));
        // Tab with nothing typed changes nothing: on to the swing, then
        // round to the width again.
        assert_eq!(frame(&mut input, vec![key(egui::Key::Tab)]), None);
        assert_eq!(input.stair_picked, Some(Handle::Swing(low)));
        frame(&mut input, vec![key(egui::Key::Tab)]);
        assert!(matches!(input.stair_picked, Some(Handle::Width { .. })));
        // Shift+Tab goes back, round to the swing.
        assert_eq!(frame(&mut input, vec![shift_tab]), None);
        assert_eq!(input.stair_picked, Some(Handle::Swing(low)));
        assert!(input.takes_keys());
    }

    #[test]
    fn the_foot_ring_swings_the_bottom_flight_round_its_top_in_15_degree_steps() {
        let (_, mut world, plan) = setup();
        let id = piece(
            &mut world,
            plan,
            ClassName::PlanStair,
            Vec2::ZERO,
            Vec2::new(0.0, 10.0),
        );
        let screen = screen();
        let (at, middle) = handle_at(&world, plan, id, Handle::Swing(id), &screen);
        let from = middle + egui::vec2(RING, 0.0);
        // A quarter turn round its top, and a little more.
        let to = screen.point(Vec3::new(10.0, at.y, 10.6)).unwrap();
        let made = drag(
            &world,
            plan,
            (&screen, id),
            (from, to),
            &mut PlanInput::default(),
        );
        let Some(PlanAction::SwingFoot { piece, start }) = made.last().cloned() else {
            panic!("{made:?}");
        };
        assert_eq!(piece, id);
        assert!(start.distance(Vec2::new(10.0, 10.0)) < 0.02, "{start}");
    }

    #[test]
    fn the_bend_dot_bends_a_flight_where_it_is_let_go() {
        let (_, mut world, plan) = setup();
        for class in [ClassName::PlanStair, ClassName::PlanRamp] {
            let id = piece(&mut world, plan, class, Vec2::ZERO, Vec2::new(0.0, 20.0));
            let screen = screen();
            let (at, from) = handle_at(&world, plan, id, Handle::Bend(id), &screen);
            let to = screen.point(at + Vec3::X * 6.0).unwrap();
            let mut input = PlanInput::default();
            let made = drag(&world, plan, (&screen, id), (from, to), &mut input);
            // Nothing till it's let go, then one bend there.
            let bends: Vec<&PlanAction> = made
                .iter()
                .filter(|a| matches!(a, PlanAction::BendRun { .. }))
                .collect();
            assert_eq!(
                bends,
                [&PlanAction::BendRun {
                    piece: id,
                    at: Vec2::new(6.0, 13.0)
                }],
                "{class:?} {made:?}"
            );
            assert!(input.stair_drag.is_none());
            world.destroy(id).unwrap();
        }
    }

    #[test]
    fn a_landings_arrow_sets_the_rise_of_the_ramp_below_it() {
        let (_, mut world, plan) = setup();
        let below = piece(
            &mut world,
            plan,
            ClassName::PlanRamp,
            Vec2::ZERO,
            Vec2::new(30.0, 0.0),
        );
        piece(
            &mut world,
            plan,
            ClassName::PlanRamp,
            Vec2::new(30.0, 0.0),
            Vec2::new(30.0, 30.0),
        );
        // Seen from beside the lower piece.
        let screen = Screen::new(
            Camera {
                position: Vec3::new(15.0, 3.0, -40.0),
                look_at: Vec3::new(15.0, 3.0, 0.0),
                fov_y_degrees: 60.0,
            },
            egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE),
        );
        let read = Plan::of(&world, plan).unwrap();
        let shared = ramp_pieces(&read.ramps);
        let (foot, top) = (shared[0].foot, shared[0].top());
        let (at, from) = handle_at(&world, plan, below, Handle::Landing(below), &screen);
        let to = screen.point(at - Vec3::Y).unwrap();
        let made = drag(
            &world,
            plan,
            (&screen, below),
            (from, to),
            &mut PlanInput::default(),
        );
        let Some(PlanAction::SetNumbers { label, values }) = made.last().cloned() else {
            panic!("{made:?}");
        };
        assert_eq!(label, "Set Landing Height");
        let (id, name, rise) = values[0];
        assert_eq!((id, name), (below, "Rise"));
        assert!(
            (rise - (top - 1.0 - foot)).abs() < 0.3,
            "{rise} from {foot} to {top}"
        );
        // The top piece has no landing over its top, and no foot ring;
        // stairs have their own top arrow instead.
        let top = read.ramps[1].id;
        let theirs = handles(&read, &[top]);
        assert!(
            !theirs
                .iter()
                .any(|(h, _)| matches!(h, Handle::Landing(_) | Handle::Swing(_)))
        );
    }

    #[test]
    fn unselected_pieces_have_no_handles() {
        let (_, mut world, plan) = setup();
        piece(
            &mut world,
            plan,
            ClassName::PlanStair,
            Vec2::ZERO,
            Vec2::new(0.0, 10.0),
        );
        let read = Plan::of(&world, plan).unwrap();
        assert!(handles(&read, &[]).is_empty());
    }

    /// Pictures of the handles, a bend being dragged out, a value being
    /// typed and a selected flight's own label, saved when
    /// `AXCENITY_SNAPSHOTS` names a folder.
    #[test]
    fn pictures_of_stair_handles() {
        let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from)
        else {
            return;
        };
        let size = egui::vec2(900.0, 600.0);
        let view = Screen::new(
            Camera {
                position: Vec3::new(17.0, 15.0, -8.0),
                look_at: Vec3::new(3.0, 3.0, 7.0),
                fov_y_degrees: 50.0,
            },
            egui::Rect::from_min_size(egui::Pos2::ZERO, size),
        );
        // Each picture: its name, ramps or stairs, the tool, and where the
        // mouse is each frame (held down when `true`).
        type Shot = (
            &'static str,
            ClassName,
            PlanTool,
            Vec<(Vec3, bool)>,
            &'static str,
        );
        let (_, mut world, plan) = setup();
        let mut shots: Vec<Shot> = Vec::new();
        for class in [ClassName::PlanStair, ClassName::PlanRamp] {
            let lower = piece(&mut world, plan, class, Vec2::ZERO, Vec2::new(0.0, 12.0));
            piece(
                &mut world,
                plan,
                class,
                Vec2::new(0.0, 12.0),
                Vec2::new(10.0, 12.0),
            );
            let read = Plan::of(&world, plan).unwrap();
            let all = handles(&read, &[lower]);
            let at = |h: Handle| all.iter().find(|(each, _)| *each == h).unwrap().1;
            let name = if class == ClassName::PlanRamp {
                "ramp"
            } else {
                "stair"
            };
            let width = at(Handle::Width {
                piece: lower,
                side: 1,
            });
            let bend = at(Handle::Bend(lower));
            shots.push((
                if name == "ramp" {
                    "ramp-handles"
                } else {
                    "stair-handles"
                },
                class,
                PlanTool::Select,
                vec![(width, false); 3],
                "",
            ));
            if name == "stair" {
                // Clicked, then 6 typed: what Enter will set.
                shots.push((
                    "stair-typed-width",
                    class,
                    PlanTool::Select,
                    vec![(width, false), (width, true), (width, false)],
                    "6",
                ));
                // Nothing lit: its own label, beside it.
                shots.push((
                    "stair-selected",
                    class,
                    PlanTool::Select,
                    vec![(Vec3::new(20.0, 0.0, -6.0), false); 2],
                    "",
                ));
            }
            shots.push((
                if name == "ramp" {
                    "ramp-bend"
                } else {
                    "stair-bend"
                },
                class,
                PlanTool::Select,
                vec![
                    (bend, false),
                    (bend, true),
                    (bend + Vec3::new(-5.0, 0.0, 0.0), true),
                    (bend + Vec3::new(-5.0, 0.0, 0.0), true),
                ],
                "",
            ));
            for id in world.get(plan).unwrap().children().to_vec() {
                world.destroy(id).unwrap();
            }
        }
        for (name, class, tool, mouse, typed) in shots {
            let (_, mut world, plan) = setup();
            let mut selection = Vec::new();
            if tool == PlanTool::Select {
                selection.push(piece(
                    &mut world,
                    plan,
                    class,
                    Vec2::ZERO,
                    Vec2::new(0.0, 12.0),
                ));
                piece(
                    &mut world,
                    plan,
                    class,
                    Vec2::new(0.0, 12.0),
                    Vec2::new(10.0, 12.0),
                );
            }
            let mut input = PlanInput {
                tool,
                ..PlanInput::default()
            };
            let mut held = false;
            let mut frames: Vec<Vec<egui::Event>> = mouse
                .iter()
                .map(|&(at, down)| {
                    let p = view.point(at).unwrap();
                    let mut events = vec![egui::Event::PointerMoved(p)];
                    if down != held {
                        events.push(button(p, down));
                        held = down;
                    }
                    events
                })
                .collect();
            for c in typed.chars() {
                frames.push(vec![egui::Event::Text(c.to_string())]);
            }
            if !typed.is_empty() {
                frames.push(Vec::new());
            }
            crate::snapshot::snapshot(&folder.join(format!("{name}.png")), size, frames, |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        let response =
                            ui.allocate_rect(ui.max_rect(), egui::Sense::click_and_drag());
                        ui.painter().rect_filled(
                            response.rect,
                            0.0,
                            egui::Color32::from_rgb(38, 42, 48),
                        );
                        input.input(ui, &response, &view, &world, Some(plan), &selection);
                        super::super::paint(
                            ui.painter(),
                            &view,
                            &world,
                            Some(plan),
                            &selection,
                            &input,
                        );
                    });
            });
        }
    }
}
