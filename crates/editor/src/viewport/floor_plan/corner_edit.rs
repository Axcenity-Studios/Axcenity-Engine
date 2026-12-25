//! Changing a corner's angles and its lines' lengths after they're
//! drawn: the floor plan Select tool's Point and Edge picks.
//!
//! - **Point.** A corner (or a railing's or beam's end) clicked shows the
//!   angle between each pair of neighbouring lines meeting there, drawn
//!   as the Wall tool draws it, and each line's length in a box. Drag an
//!   arc, or click its degrees and type a number, to turn one of the two
//!   lines; click a length to type a new one. Two lines show the angle
//!   between them the short way; three or more show one angle for each
//!   neighbouring pair, going round, so they add up to a full turn.
//! - **Which line moves.** The one clicked (its length box or its line
//!   near the corner), else the one drawn later. It's drawn highlighted.
//!   It turns about the corner and keeps its length, or grows along its
//!   own line; the corner stays put.
//! - **Edge.** A wall, railing or beam selected shows its length in a box
//!   to click and type into: its End moves, its Start stays.
//! - **Joined lines follow.** Every wall, railing, stairs or column end
//!   at the moving line's far end goes with it, so rooms stay closed.
//!
//! [`layout`] works out where every piece goes on screen, for both the
//! clicks ([`super::PlanInput`]'s Select input) and [`paint`].

use std::f32::consts::TAU;

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::{JOIN, Plan};
use axcenity_render::glam::Vec2;
use eframe::egui;

use super::guides;
use super::typed_line;
use super::{PlanAction, length_text};
use crate::screen::Screen;
use crate::viewport::angle_arc::{self, Corner, Look};

/// How high over the ground the pieces are drawn.
const LIFT: f32 = 0.05;

/// The arcs and the boxes.
const ANGLE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 210, 90);
/// The line that moves.
const MOVING_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 150, 60);

/// A dragged angle rounds to this many degrees, and to [`ROUND_STEP`]
/// within [`ROUND_WITHIN`] of one.
const DRAG_STEP: f32 = 1.0;
const ROUND_STEP: f32 = 15.0;
const ROUND_WITHIN: f32 = 2.0;

/// How near (in points) a press must be to a line to pick it to move.
const LINE_POINTS: f32 = 8.0;

/// What Select's clicks pick on a plan, as Model Studio's Vertex, Edge
/// and Face (Face is the Pull tool on the plan's walls).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickMode {
    /// Corners and ends: drag them; click one for its angles.
    #[default]
    Point,
    /// Whole walls: drag them; click one for its length.
    Edge,
}

/// A line meeting at a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub id: InstanceId,
    /// Whether its Start is at the corner (else its End).
    pub start_here: bool,
    /// Its other end.
    pub far: Vec2,
    /// Its place among the plan's lines: a later one was drawn later.
    pub order: usize,
}

impl Side {
    /// Along it, away from the corner `at`, its whole length.
    pub fn way(&self, at: Vec2) -> Vec2 {
        self.far - at
    }
}

/// The walls, railings and beams with an end at `at`, in order round it
/// (anticlockwise on the plan).
pub fn sides_at(plan: &Plan, at: Vec2) -> Vec<Side> {
    let mut sides: Vec<Side> = guides::segments(plan)
        .into_iter()
        .enumerate()
        .filter_map(|(order, line)| {
            let (start_here, far) = if line.start.distance(at) <= JOIN {
                (true, line.end)
            } else if line.end.distance(at) <= JOIN {
                (false, line.start)
            } else {
                return None;
            };
            (far.distance(at) > 1e-3).then_some(Side {
                id: line.id,
                start_here,
                far,
                order,
            })
        })
        .collect();
    let heading = |side: &Side| {
        let way = side.way(at);
        way.y.atan2(way.x)
    };
    sides.sort_by(|a, b| heading(a).total_cmp(&heading(b)));
    sides
}

/// The angle between two neighbouring sides: from `sides[from]` round to
/// `sides[to]`, `sweep` radians (anticlockwise positive).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub from: usize,
    pub to: usize,
    pub sweep: f32,
}

/// The angles at a corner with `sides` (from [`sides_at`]): none for one
/// line, the short way between two, and each neighbouring pair going
/// round for three or more.
pub fn pairs(sides: &[Side], at: Vec2) -> Vec<Pair> {
    match sides.len() {
        0 | 1 => Vec::new(),
        2 => vec![Pair {
            from: 0,
            to: 1,
            sweep: sides[0].way(at).angle_to(sides[1].way(at)),
        }],
        n => (0..n)
            .filter_map(|from| {
                let to = (from + 1) % n;
                let sweep = sides[from]
                    .way(at)
                    .angle_to(sides[to].way(at))
                    .rem_euclid(TAU);
                (sweep > 1e-4).then_some(Pair { from, to, sweep })
            })
            .collect(),
    }
}

/// Which of the pair's sides moves: the one `picked`, else the one drawn
/// later.
pub fn mover(sides: &[Side], pair: &Pair, picked: Option<InstanceId>) -> usize {
    let (a, b) = (pair.from, pair.to);
    match picked {
        Some(id) if sides[a].id == id => a,
        Some(id) if sides[b].id == id => b,
        _ if sides[a].order > sides[b].order => a,
        _ => b,
    }
}

/// Where the moving side's far end goes for the pair's angle to be
/// `degrees`: turned about the corner `at` from the other side, the
/// same way round as now, keeping its length.
pub fn turned(sides: &[Side], pair: &Pair, at: Vec2, moving: usize, degrees: f32) -> Option<Vec2> {
    let turn = pair.sweep.signum() * degrees.to_radians();
    let (fixed, turn) = if moving == pair.to {
        (pair.from, turn)
    } else {
        (pair.to, -turn)
    };
    let along = sides[fixed].way(at).try_normalize()?;
    Some(at + Vec2::from_angle(turn).rotate(along) * sides[moving].way(at).length())
}

/// Where `side`'s far end goes for it to be `length` long, along itself.
pub fn lengthened(side: &Side, at: Vec2, length: f32) -> Option<Vec2> {
    Some(at + side.way(at).try_normalize()? * length)
}

/// The degrees a dragged angle rounds to: whole degrees, a multiple of 15
/// within 2 of one, or as it is with `free`.
pub fn round_angle(degrees: f32, free: bool) -> f32 {
    if free {
        return degrees;
    }
    let near = (degrees / ROUND_STEP).round() * ROUND_STEP;
    if (degrees - near).abs() <= ROUND_WITHIN {
        near
    } else {
        (degrees / DRAG_STEP).round() * DRAG_STEP
    }
}

/// Moves the far end of a line from `from` to `to`, and every end joined
/// there with it, as one step called `label`.
pub fn move_end(plan: &Plan, from: Vec2, to: Vec2, label: &'static str) -> PlanAction {
    PlanAction::SetPoints {
        walls: super::ends_at(plan, from)
            .into_iter()
            .map(|end| (end, to))
            .collect(),
        others: super::stair_ends_at(plan, from)
            .into_iter()
            .map(|end| (end, to))
            .collect(),
        label,
    }
}

/// A box a number is typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The angle between two sides (by their ids, the lower first, so it
    /// stays the same angle while a drag turns one past the other).
    Angle { from: InstanceId, to: InstanceId },
    /// A side's length.
    Length(InstanceId),
}

impl Field {
    pub fn angle(a: InstanceId, b: InstanceId) -> Self {
        Field::Angle {
            from: a.min(b),
            to: a.max(b),
        }
    }
}

/// What a click would pick, drawn so it's clear before clicking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hot {
    /// A corner or an end.
    Point(Vec2),
    /// A wall's line.
    Line(InstanceId),
    /// An angle's arc or degrees, or a length's box.
    Field(Field),
    /// A line near the clicked corner, to move.
    Side(InstanceId),
}

/// An angle's arc being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleDrag {
    pub field: Field,
    /// The side that turns.
    pub moving: InstanceId,
    /// The mouse has moved since the press (else it's a click: type).
    pub moved: bool,
}

/// The Select tool's corner editing: what's picked, typed and dragged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CornerEdit {
    /// The side clicked to move, while its corner is picked.
    pub moving: Option<InstanceId>,
    /// A number being typed, and into which box.
    pub typing: Option<(Field, String)>,
    pub drag: Option<AngleDrag>,
    /// What a click would pick now.
    pub hot: Option<Hot>,
}

impl CornerEdit {
    /// Forgets what's typed, dragged and picked.
    pub fn stop(&mut self) {
        *self = Self::default();
    }
}

/// An angle at the corner, where it goes on screen.
pub struct AngleBox {
    pub pair: Pair,
    pub field: Field,
    pub corner: Corner,
    /// Its degrees' box and its arc.
    pub rect: egui::Rect,
    pub arc: Vec<egui::Pos2>,
    /// The side it turns.
    pub moving: usize,
}

/// A side's length, where it goes on screen.
pub struct LengthBox {
    pub side: usize,
    pub rect: egui::Rect,
    pub galley: std::sync::Arc<egui::Galley>,
}

/// Where everything for the corner at `at` (or a selected line) goes on
/// screen.
pub struct Layout {
    pub at: Vec2,
    pub sides: Vec<Side>,
    pub angles: Vec<AngleBox>,
    pub lengths: Vec<LengthBox>,
    /// Picked by Point (a corner), not Edge (a line).
    pub corner: bool,
}

impl Layout {
    /// Which side moves when nothing's being changed: the one clicked,
    /// else the one drawn last.
    pub fn moving(&self, edit: &CornerEdit) -> Option<usize> {
        if !self.corner {
            return Some(0);
        }
        if let Some(i) = edit
            .moving
            .and_then(|id| self.sides.iter().position(|s| s.id == id))
        {
            return Some(i);
        }
        (0..self.sides.len()).max_by_key(|&i| self.sides[i].order)
    }

    /// The side moving for `field`.
    pub fn moving_for(&self, field: Field, edit: &CornerEdit) -> Option<usize> {
        match field {
            Field::Length(id) => self.sides.iter().position(|s| s.id == id),
            Field::Angle { .. } => self
                .angles
                .iter()
                .find(|angle| angle.field == field)
                .map(|angle| angle.moving)
                .or_else(|| self.moving(edit)),
        }
    }

    /// The box or arc under `pointer`.
    pub fn field_under(&self, pointer: egui::Pos2) -> Option<Field> {
        if let Some(length) = self.lengths.iter().find(|l| l.rect.contains(pointer)) {
            return Some(Field::Length(self.sides[length.side].id));
        }
        self.angles
            .iter()
            .find(|angle| {
                angle.rect.contains(pointer)
                    || angle
                        .arc
                        .windows(2)
                        .any(|w| super::distance_to_segment(pointer, w[0], w[1]) <= LINE_POINTS)
            })
            .map(|angle| angle.field)
    }

    /// The side whose line is under `pointer`, for a click to pick it to
    /// move.
    pub fn side_under(&self, screen: &Screen, plan: &Plan, pointer: egui::Pos2) -> Option<usize> {
        if !self.corner || self.sides.len() < 2 {
            return None;
        }
        (0..self.sides.len())
            .filter_map(|i| {
                let [a, b] = screen.line(
                    plan.to_world(self.at, LIFT),
                    plan.to_world(self.sides[i].far, LIFT),
                )?;
                let away = super::distance_to_segment(pointer, a, b);
                // Not on the corner itself: that's the corner's.
                (away <= LINE_POINTS && pointer.distance(a) > super::CORNER_POINTS)
                    .then_some((away, i))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, i)| i)
    }
}

/// The text in `field`'s box: what's typed, with a caret and Enter.
fn typed_text(edit: &CornerEdit, field: Field) -> Option<String> {
    match &edit.typing {
        // A plain bar for the caret: "▏" isn't in the editor's font.
        Some((f, typed)) if *f == field => Some(format!("{typed}| ⏎")),
        _ => None,
    }
}

/// Where the pieces go: for the corner or end `point` with Point, or the
/// one wall, railing or beam `selected` with Edge.
pub fn layout(
    painter: &egui::Painter,
    screen: &Screen,
    plan: &Plan,
    point: Option<Vec2>,
    selected: Option<InstanceId>,
    edit: &CornerEdit,
) -> Option<Layout> {
    let (at, sides, corner) = match (point, selected) {
        (Some(at), _) => (at, sides_at(plan, at), true),
        (None, Some(id)) => {
            let line = guides::segments(plan)
                .into_iter()
                .enumerate()
                .find(|(_, line)| line.id == id)?;
            let (order, line) = line;
            let side = Side {
                id,
                start_here: true,
                far: line.end,
                order,
            };
            (line.start, vec![side], false)
        }
        (None, None) => return None,
    };
    if sides.is_empty() {
        return None;
    }
    let to_world = |p: Vec2, lift: f32| plan.to_world(p, lift);
    let mut angles = Vec::new();
    if corner {
        for pair in pairs(&sides, at) {
            let field = Field::angle(sides[pair.from].id, sides[pair.to].id);
            let corner = Corner {
                corner: at,
                before: Some(sides[pair.from].way(at)),
                way: sides[pair.to].way(at),
                sweep: Some(pair.sweep),
            };
            let moving = match edit.drag {
                Some(drag) if drag.field == field => sides
                    .iter()
                    .position(|s| s.id == drag.moving)
                    .unwrap_or(pair.to),
                _ => mover(&sides, &pair, edit.moving),
            };
            let text = typed_text(edit, field);
            let Some((rect, arc)) =
                angle_arc::hit_area(painter, screen, to_world, &corner, LIFT, text)
            else {
                continue;
            };
            angles.push(AngleBox {
                pair,
                field,
                corner,
                rect,
                arc,
                moving,
            });
        }
    }
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let lengths = (0..sides.len())
        .filter_map(|i| {
            let side = &sides[i];
            let [a, b] = screen.line(plan.to_world(at, LIFT), plan.to_world(side.far, LIFT))?;
            let text = typed_text(edit, Field::Length(side.id))
                .unwrap_or_else(|| length_text(side.way(at).length()));
            let galley = painter.layout_no_wrap(text, font.clone(), egui::Color32::WHITE);
            // Past the line's middle, away from the corner's arcs.
            let rect = super::label_rect(a.lerp(b, 0.6), galley.size());
            Some(LengthBox {
                side: i,
                rect,
                galley,
            })
        })
        .collect();
    Some(Layout {
        at,
        sides,
        angles,
        lengths,
        corner,
    })
}

/// Draws the corner's angles and lengths, the moving line highlighted,
/// and what a click would pick.
pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    plan: &Plan,
    layout: &Layout,
    edit: &CornerEdit,
) {
    let busy = edit
        .drag
        .map(|d| d.field)
        .or(edit.typing.as_ref().map(|t| t.0));
    let hot = match edit.hot {
        Some(Hot::Field(field)) => Some(field),
        _ => None,
    };
    // The line that would move, highlighted, with its far end ringed.
    let moving = match busy.or(hot) {
        Some(field) => layout.moving_for(field, edit),
        None => layout.moving(edit),
    };
    let picked_side = match edit.hot {
        Some(Hot::Side(id)) => layout.sides.iter().position(|s| s.id == id),
        _ => None,
    };
    for (i, side) in layout.sides.iter().enumerate() {
        let Some(segment) = screen.line(
            plan.to_world(layout.at, LIFT),
            plan.to_world(side.far, LIFT),
        ) else {
            continue;
        };
        if Some(i) == moving {
            painter.line_segment(segment, egui::Stroke::new(5.0, MOVING_COLOR));
            painter.circle_stroke(segment[1], 9.0, egui::Stroke::new(2.0, MOVING_COLOR));
        } else if Some(i) == picked_side {
            painter.line_segment(
                segment,
                egui::Stroke::new(4.0, MOVING_COLOR.gamma_multiply(0.6)),
            );
        }
    }
    for angle in &layout.angles {
        let strong = busy == Some(angle.field) || hot == Some(angle.field);
        let look = Look {
            color: ANGLE_COLOR,
            text: typed_text(edit, angle.field),
            strong,
        };
        angle_arc::paint_with(
            painter,
            screen,
            |p, lift| plan.to_world(p, lift),
            &angle.corner,
            LIFT,
            &look,
        );
    }
    for length in &layout.lengths {
        let field = Field::Length(layout.sides[length.side].id);
        let strong = busy == Some(field) || hot == Some(field);
        painter.rect_filled(length.rect, 3.0, egui::Color32::from_black_alpha(190));
        painter.rect_stroke(
            length.rect,
            3.0,
            egui::Stroke::new(if strong { 2.0 } else { 1.0 }, ANGLE_COLOR),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            length.rect.min + egui::vec2(4.0, 2.0),
            length.galley.clone(),
            egui::Color32::WHITE,
        );
    }
}

impl super::PlanInput {
    /// The Select tool's presses, drags and typing on a clicked corner's
    /// angles and lengths (or, with Edge, a selected line's length), or
    /// `None` to leave them to the rest of Select.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn corner_input(
        &mut self,
        ui: &egui::Ui,
        screen: &Screen,
        plan: &Plan,
        selection: &[InstanceId],
        over: Option<egui::Pos2>,
        (pressed, down, moved): (bool, bool, bool),
        modifiers: egui::Modifiers,
    ) -> Option<(Option<PlanAction>, bool)> {
        let point = match self.point {
            Some(super::Target::Corner(at) | super::Target::End(at)) => Some(at),
            _ => None,
        };
        let line = match (self.pick, selection) {
            (PickMode::Edge, [id]) => Some(*id),
            _ => None,
        };
        self.corner.hot = None;
        let Some(layout) = layout(ui.painter(), screen, plan, point, line, &self.corner) else {
            self.corner.stop();
            return None;
        };
        if self
            .corner
            .moving
            .is_some_and(|id| !layout.sides.iter().any(|s| s.id == id))
        {
            self.corner.moving = None;
        }
        let at = layout.at;
        // A number typed into a box: Enter uses it, Escape forgets it.
        if let Some((field, mut typed)) = self.corner.typing.take() {
            typed_line::take_typing(ui, &mut typed);
            let key = |key| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
            if key(egui::Key::Escape) {
                return Some((None, true));
            }
            if key(egui::Key::Enter) {
                return Some((
                    typed_change(plan, &layout, &self.corner, field, &typed),
                    true,
                ));
            }
            // A press anywhere but its box lets it go.
            let elsewhere =
                pressed && over.is_some_and(|pointer| layout.field_under(pointer) != Some(field));
            if !elsewhere {
                self.corner.typing = Some((field, typed));
                return Some((None, true));
            }
        }
        // An arc dragged round: the moving side follows the mouse, in
        // whole degrees (15s near one; Shift or Ctrl freely). Let go
        // without moving, it's a click: type the angle.
        if let Some(mut drag) = self.corner.drag {
            if !down {
                self.corner.drag = None;
                if drag.moved {
                    self.released = true;
                } else {
                    self.corner.typing = Some((drag.field, String::new()));
                }
                return Some((None, true));
            }
            let pointer = over.filter(|_| moved)?;
            drag.moved = true;
            self.corner.drag = Some(drag);
            let action = (|| {
                let angle = layout.angles.iter().find(|a| a.field == drag.field)?;
                let moving = layout.sides.iter().position(|s| s.id == drag.moving)?;
                let fixed = if moving == angle.pair.to {
                    angle.pair.from
                } else {
                    angle.pair.to
                };
                let fixed_way = layout.sides[fixed].way(at).try_normalize()?;
                let ground = super::on_ground(plan, screen.ray(pointer))?;
                let wanted = (ground - at).try_normalize()?;
                let degrees = round_angle(
                    fixed_way.angle_to(wanted).to_degrees(),
                    super::free_key(modifiers),
                );
                let side = &layout.sides[moving];
                let to = at
                    + Vec2::from_angle(degrees.to_radians()).rotate(fixed_way)
                        * side.way(at).length();
                Some(move_end(plan, side.far, to, "Change Angle"))
            })();
            return Some((action, true));
        }
        let pointer = over?;
        if pressed {
            if let Some(field) = layout.field_under(pointer) {
                match field {
                    Field::Length(id) => {
                        if layout.corner {
                            self.corner.moving = Some(id);
                        }
                        self.corner.typing = Some((field, String::new()));
                    }
                    Field::Angle { .. } => {
                        let moving = layout.moving_for(field, &self.corner)?;
                        self.corner.drag = Some(AngleDrag {
                            field,
                            moving: layout.sides[moving].id,
                            moved: false,
                        });
                    }
                }
                return Some((None, true));
            }
            if self.pick == PickMode::Point
                && let Some(side) = layout.side_under(screen, plan, pointer)
            {
                self.corner.moving = Some(layout.sides[side].id);
                return Some((None, true));
            }
            return None;
        }
        self.corner.hot = layout.field_under(pointer).map(Hot::Field).or_else(|| {
            (self.pick == PickMode::Point)
                .then(|| layout.side_under(screen, plan, pointer))
                .flatten()
                .map(|i| Hot::Side(layout.sides[i].id))
        });
        None
    }

    /// What a click at `pointer` would pick with Select: a corner or an
    /// end with Point, a wall with Edge.
    pub(super) fn hot_under(
        &self,
        screen: &Screen,
        plan: &Plan,
        pointer: egui::Pos2,
    ) -> Option<Hot> {
        match self.pick {
            PickMode::Point => self
                .corner_under(screen, plan, pointer, &[])
                .or_else(|| self.stair_point_under(screen, plan, pointer, &[]))
                .map(Hot::Point),
            PickMode::Edge => self
                .wall_under(screen, plan, pointer, &[])
                .map(|(id, _)| Hot::Line(id)),
        }
    }
}

/// What a number typed into `field` changes, or nothing if it isn't one.
fn typed_change(
    plan: &Plan,
    layout: &Layout,
    edit: &CornerEdit,
    field: Field,
    typed: &str,
) -> Option<PlanAction> {
    let at = layout.at;
    let moving = layout.moving_for(field, edit)?;
    let side = &layout.sides[moving];
    match field {
        Field::Length(_) => {
            let length = typed_line::length_of(typed)?;
            let to = lengthened(side, at, length)?;
            Some(move_end(plan, side.far, to, "Change Length"))
        }
        Field::Angle { .. } => {
            let angle = layout.angles.iter().find(|a| a.field == field)?;
            let degrees =
                axcenity_core::formula::evaluate(typed.trim().trim_end_matches('°'))? as f32;
            let most = if layout.sides.len() == 2 {
                180.0
            } else {
                360.0
            };
            if !(degrees > 0.0 && degrees < most) {
                return None;
            }
            let to = turned(&layout.sides, &angle.pair, at, angle.moving, degrees)?;
            Some(move_end(plan, side.far, to, "Change Angle"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{add_wall, button, click, frame, frame_on, screen, setup, spot};
    use super::super::{PlanInput, Target};
    use super::*;
    use axcenity_core::World;
    use axcenity_render::glam::Vec3;

    /// Where the clicked corner's pieces are on the test screen.
    fn layout_now(
        ctx: &egui::Context,
        input: &PlanInput,
        world: &World,
        plan: InstanceId,
    ) -> Layout {
        let plan = Plan::of(world, plan).unwrap();
        let point = match input.point {
            Some(Target::Corner(at) | Target::End(at)) => Some(at),
            _ => None,
        };
        layout_with(ctx, &screen(), &plan, (point, None), &input.corner)
            .expect("a corner is picked")
    }

    fn layout_with(
        ctx: &egui::Context,
        screen: &Screen,
        plan: &Plan,
        (point, line): (Option<Vec2>, Option<InstanceId>),
        edit: &CornerEdit,
    ) -> Option<Layout> {
        let mut out = None;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            out = layout(ui.painter(), screen, plan, point, line, edit);
        });
        output.textures_delta.clear();
        out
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

    /// Clicks on screen at `at`, and returns the frames' actions.
    fn click_at(
        ctx: &egui::Context,
        input: &mut PlanInput,
        world: &World,
        plan: InstanceId,
        at: egui::Pos2,
    ) -> Vec<PlanAction> {
        [
            vec![egui::Event::PointerMoved(at)],
            vec![button(at, true)],
            vec![button(at, false)],
            vec![],
        ]
        .into_iter()
        .filter_map(|events| frame(ctx, input, world, plan, events).0)
        .collect()
    }

    /// An L of walls round (10, 0), the second going on to a third.
    fn corner_walls(world: &mut World, plan: InstanceId) -> [InstanceId; 3] {
        [
            add_wall(world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0)),
            add_wall(world, plan, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)),
            add_wall(world, plan, Vec2::new(10.0, 10.0), Vec2::new(0.0, 10.0)),
        ]
    }

    fn moves_of(action: &PlanAction) -> (&[(super::super::WallEnd, Vec2)], &'static str) {
        let PlanAction::SetPoints {
            walls,
            others,
            label,
        } = action
        else {
            panic!("{action:?}");
        };
        assert!(others.is_empty());
        (walls, label)
    }

    #[test]
    fn a_typed_angle_turns_the_later_wall_and_the_wall_joined_to_it_follows() {
        let (ctx, mut world, plan) = setup();
        let [_, second, third] = corner_walls(&mut world, plan);
        let mut input = PlanInput::default();
        click(&ctx, &mut input, &world, plan, (10.0, 0.0));
        assert_eq!(input.point, Some(Target::Corner(Vec2::new(10.0, 0.0))));
        let shown = layout_now(&ctx, &input, &world, plan);
        assert_eq!(shown.angles.len(), 1);
        assert_eq!(shown.lengths.len(), 2);
        // The later wall is the one that would move.
        assert_eq!(shown.sides[shown.moving(&input.corner).unwrap()].id, second);
        let degrees = shown.angles[0].rect.center();
        assert!(click_at(&ctx, &mut input, &world, plan, degrees).is_empty());
        assert!(input.takes_keys(), "a click on the degrees types one");
        frame(
            &ctx,
            &mut input,
            &world,
            plan,
            vec![egui::Event::Text("60".into())],
        );
        let (action, taken) = frame(&ctx, &mut input, &world, plan, vec![key(egui::Key::Enter)]);
        assert!(taken);
        let action = action.expect("Enter changes the angle");
        let (walls, label) = moves_of(&action);
        assert_eq!(label, "Change Angle");
        let to = walls[0].1;
        let mut ends: Vec<_> = walls.iter().map(|(end, _)| *end).collect();
        ends.sort();
        let mut wanted = vec![(second, false), (third, true)];
        wanted.sort();
        assert_eq!(ends, wanted, "the third wall's start goes with it");
        let at = Vec2::new(10.0, 0.0);
        assert!((to.distance(at) - 10.0).abs() < 1e-4, "{to}");
        let degrees = Vec2::NEG_X.angle_to(to - at).abs().to_degrees();
        assert!((degrees - 60.0).abs() < 1e-3, "{degrees}");
        assert!(!input.takes_keys());
    }

    #[test]
    fn dragging_an_arc_turns_the_line_in_whole_degrees() {
        let (ctx, mut world, plan) = setup();
        corner_walls(&mut world, plan);
        let mut input = PlanInput::default();
        click(&ctx, &mut input, &world, plan, (10.0, 0.0));
        let shown = layout_now(&ctx, &input, &world, plan);
        let from = shown.angles[0].rect.center();
        // Towards (10 - 7, 7.3) from the corner: about 46.2° off the
        // first wall, which rounds to 45.
        let to = spot((3.0, 7.3));
        frame(
            &ctx,
            &mut input,
            &world,
            plan,
            vec![egui::Event::PointerMoved(from)],
        );
        frame(&ctx, &mut input, &world, plan, vec![button(from, true)]);
        let mut last = None;
        for events in [
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
            vec![egui::Event::PointerMoved(to)],
        ] {
            let (action, taken) = frame(&ctx, &mut input, &world, plan, events);
            assert!(taken);
            last = action.or(last);
        }
        let action = last.expect("the drag turns the wall");
        let (walls, _) = moves_of(&action);
        let at = Vec2::new(10.0, 0.0);
        let degrees = Vec2::NEG_X.angle_to(walls[0].1 - at).abs().to_degrees();
        assert!((degrees - 45.0).abs() < 1e-3, "{degrees}");
        frame(&ctx, &mut input, &world, plan, vec![button(to, false)]);
        assert!(input.take_released(), "letting go ends the step");
    }

    #[test]
    fn a_clicked_length_picks_its_line_to_move_and_takes_a_typed_length() {
        let (ctx, mut world, plan) = setup();
        let [first, ..] = corner_walls(&mut world, plan);
        let mut input = PlanInput::default();
        click(&ctx, &mut input, &world, plan, (10.0, 0.0));
        let shown = layout_now(&ctx, &input, &world, plan);
        let i = shown.sides.iter().position(|s| s.id == first).unwrap();
        let length = shown
            .lengths
            .iter()
            .find(|l| l.side == i)
            .unwrap()
            .rect
            .center();
        click_at(&ctx, &mut input, &world, plan, length);
        assert_eq!(input.corner.moving, Some(first));
        frame(
            &ctx,
            &mut input,
            &world,
            plan,
            vec![egui::Event::Text("4".into())],
        );
        let (action, _) = frame(&ctx, &mut input, &world, plan, vec![key(egui::Key::Enter)]);
        let action = action.expect("Enter changes the length");
        let (walls, label) = moves_of(&action);
        assert_eq!(label, "Change Length");
        assert_eq!(
            walls.iter().map(|w| w.0).collect::<Vec<_>>(),
            [(first, true)]
        );
        let units = axcenity_editor_kit::lengths::shown().in_units() as f32;
        let to = walls[0].1;
        assert!(
            (to - Vec2::new(10.0 - 4.0 * units, 0.0)).length() < 1e-4,
            "{to}"
        );
        // The first wall is the one an angle now turns.
        let shown = layout_now(&ctx, &input, &world, plan);
        assert_eq!(shown.angles[0].moving, i);
    }

    #[test]
    fn three_walls_at_a_corner_show_an_angle_for_each_neighbouring_pair() {
        let (ctx, mut world, plan) = setup();
        corner_walls(&mut world, plan);
        add_wall(
            &mut world,
            plan,
            Vec2::new(10.0, 0.0),
            Vec2::new(16.0, -6.0),
        );
        let mut input = PlanInput::default();
        click(&ctx, &mut input, &world, plan, (10.0, 0.0));
        let shown = layout_now(&ctx, &input, &world, plan);
        assert_eq!(shown.angles.len(), 3);
        let mut degrees: Vec<f32> = shown
            .angles
            .iter()
            .map(|a| a.pair.sweep.to_degrees().round())
            .collect();
        degrees.sort_by(f32::total_cmp);
        assert_eq!(degrees, [90.0, 135.0, 135.0]);
    }

    #[test]
    fn edge_drags_a_wall_from_near_its_corner_and_point_does_not_move_walls() {
        let (ctx, mut world, plan) = setup();
        let [first, ..] = corner_walls(&mut world, plan);
        let drag = |input: &mut PlanInput, from: (f32, f32), to: (f32, f32)| {
            let (from, to) = (spot(from), spot(to));
            frame(
                &ctx,
                input,
                &world,
                plan,
                vec![egui::Event::PointerMoved(from)],
            );
            let mut actions = Vec::new();
            for events in [
                vec![button(from, true)],
                vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
                vec![egui::Event::PointerMoved(to)],
                vec![button(to, false)],
            ] {
                actions.extend(frame(&ctx, input, &world, plan, events).0);
            }
            actions
        };
        // Point: a press on a wall picks it, but a drag doesn't move it.
        let mut input = PlanInput::default();
        let actions = drag(&mut input, (5.0, 0.0), (5.0, 3.0));
        assert_eq!(actions, [PlanAction::Pick(first)]);
        // Edge: just beside the corner the wall is taken, whole.
        let mut input = PlanInput {
            pick: PickMode::Edge,
            ..PlanInput::default()
        };
        let actions = drag(&mut input, (9.6, 0.0), (9.6, 3.0));
        assert_eq!(actions[0], PlanAction::Pick(first));
        assert!(matches!(actions.last(), Some(PlanAction::SetEnds(moves)) if moves.len() == 3));
    }

    #[test]
    fn edge_types_a_selected_walls_length_and_moves_its_end() {
        let (ctx, mut world, plan) = setup();
        let [first, second, _] = corner_walls(&mut world, plan);
        let mut input = PlanInput {
            pick: PickMode::Edge,
            ..PlanInput::default()
        };
        let selection = [first];
        let on = |input: &mut PlanInput, events| {
            frame_on(&ctx, (&screen(), &selection), input, &world, plan, events)
        };
        let drawn = Plan::of(&world, plan).unwrap();
        let shown =
            layout_with(&ctx, &screen(), &drawn, (None, Some(first)), &input.corner).unwrap();
        assert!(shown.angles.is_empty());
        let length = shown.lengths[0].rect.center();
        for events in [
            vec![egui::Event::PointerMoved(length)],
            vec![button(length, true)],
            vec![button(length, false)],
            vec![egui::Event::Text("12".into())],
        ] {
            on(&mut input, events);
        }
        let action = on(&mut input, vec![key(egui::Key::Enter)]).0.unwrap();
        let (walls, _) = moves_of(&action);
        let mut ends: Vec<_> = walls.iter().map(|w| w.0).collect();
        ends.sort();
        let mut wanted = vec![(first, false), (second, true)];
        wanted.sort();
        assert_eq!(ends, wanted, "its End moves, and the wall joined there");
        let units = axcenity_editor_kit::lengths::shown().in_units() as f32;
        assert!((walls[0].1 - Vec2::new(12.0 * units, 0.0)).length() < 1e-4);
    }

    fn side(id: u32, far: Vec2, order: usize) -> Side {
        Side {
            id: InstanceId::from_bits(u64::from(id)),
            start_here: true,
            far,
            order,
        }
    }

    #[test]
    fn two_lines_have_one_angle_the_short_way() {
        let at = Vec2::ZERO;
        let sides = [
            side(1, Vec2::new(4.0, 0.0), 0),
            side(2, Vec2::new(0.0, -3.0), 1),
        ];
        let pairs = pairs(&sides, at);
        assert_eq!(pairs.len(), 1);
        assert!((pairs[0].sweep.to_degrees() + 90.0).abs() < 1e-3);
    }

    #[test]
    fn three_lines_have_an_angle_for_each_neighbouring_pair_round_a_full_turn() {
        let at = Vec2::ZERO;
        let sides = [
            side(1, Vec2::new(4.0, 0.0), 0),
            side(2, Vec2::new(0.0, 3.0), 1),
            side(3, Vec2::new(-2.0, -2.0), 2),
        ];
        let pairs = pairs(&sides, at);
        assert_eq!(pairs.len(), 3);
        let total: f32 = pairs.iter().map(|p| p.sweep.to_degrees()).sum();
        assert!((total - 360.0).abs() < 1e-3, "{total}");
        assert!((pairs[0].sweep.to_degrees() - 90.0).abs() < 1e-3);
        assert!((pairs[1].sweep.to_degrees() - 135.0).abs() < 1e-3);
    }

    #[test]
    fn the_later_line_turns_about_the_corner_and_keeps_its_length() {
        let at = Vec2::new(1.0, 1.0);
        let sides = [
            side(1, at + Vec2::new(4.0, 0.0), 0),
            side(2, at + Vec2::new(0.0, 3.0), 1),
        ];
        let pair = pairs(&sides, at)[0];
        let moving = mover(&sides, &pair, None);
        assert_eq!(moving, 1);
        let to = turned(&sides, &pair, at, moving, 60.0).unwrap();
        assert!((to.distance(at) - 3.0).abs() < 1e-4);
        assert!((Vec2::X.angle_to(to - at).to_degrees() - 60.0).abs() < 1e-3);
        // The first line, picked, turns the other way round instead.
        let moving = mover(&sides, &pair, Some(sides[0].id));
        assert_eq!(moving, 0);
        let to = turned(&sides, &pair, at, moving, 60.0).unwrap();
        assert!((to.distance(at) - 4.0).abs() < 1e-4);
        assert!(((to - at).angle_to(Vec2::Y).to_degrees() - 60.0).abs() < 1e-3);
    }

    #[test]
    fn a_dragged_angle_rounds_to_whole_degrees_and_to_fifteens_near_one() {
        assert_eq!(round_angle(47.4, false), 47.0);
        assert_eq!(round_angle(43.6, false), 45.0);
        assert_eq!(round_angle(91.9, false), 90.0);
        assert_eq!(round_angle(47.4, true), 47.4);
    }

    /// Pictures of Vertex and Edge on a house's corners, saved when
    /// `AXCENITY_SNAPSHOTS` names a folder.
    #[test]
    #[allow(clippy::type_complexity)]
    fn pictures_of_corner_editing() {
        let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from)
        else {
            return;
        };
        let size = egui::vec2(900.0, 600.0);
        let camera = axcenity_render::Camera {
            position: Vec3::new(12.0, 30.0, 32.0),
            look_at: Vec3::new(12.0, 0.0, 6.0),
            fov_y_degrees: 50.0,
        };
        let view = Screen::new(camera, egui::Rect::from_min_size(egui::Pos2::ZERO, size));
        let ctx = crate::theme::test_context();
        // Each picture: its name, Edge or not, the corner clicked (or the
        // wall selected, by its number), what's typed, and where the
        // mouse is: over the angle (`None`), or at a point on the plan.
        type Shot = (
            &'static str,
            PickMode,
            Option<Vec2>,
            Option<usize>,
            Option<&'static str>,
            Option<(f32, f32)>,
        );
        let shots: [Shot; 6] = [
            (
                "plan-vertex-hover-corner",
                PickMode::Point,
                None,
                None,
                None,
                Some((20.0, 0.0)),
            ),
            (
                "plan-vertex-corner-angle",
                PickMode::Point,
                Some(Vec2::new(20.0, 0.0)),
                None,
                None,
                None,
            ),
            (
                "plan-vertex-typing-angle",
                PickMode::Point,
                Some(Vec2::new(20.0, 0.0)),
                None,
                Some("60"),
                Some((4.0, 7.0)),
            ),
            (
                "plan-vertex-three-walls",
                PickMode::Point,
                Some(Vec2::new(20.0, 14.0)),
                None,
                None,
                Some((25.6, 18.2)),
            ),
            (
                "plan-edge-hover-wall",
                PickMode::Edge,
                None,
                None,
                None,
                Some((20.0, 6.0)),
            ),
            (
                "plan-edge-wall-length",
                PickMode::Edge,
                None,
                Some(0),
                Some("24"),
                Some((4.0, 7.0)),
            ),
        ];
        for (name, pick, corner, wall, typed, mouse) in shots {
            let (_, mut world, plan) = setup();
            let corners =
                [(0.0, 0.0), (20.0, 0.0), (20.0, 14.0), (0.0, 14.0)].map(|(x, y)| Vec2::new(x, y));
            let walls: Vec<InstanceId> = (0..4)
                .map(|i| add_wall(&mut world, plan, corners[i], corners[(i + 1) % 4]))
                .collect();
            add_wall(
                &mut world,
                plan,
                Vec2::new(20.0, 14.0),
                Vec2::new(28.0, 20.0),
            );
            let selection: Vec<InstanceId> = wall.map(|i| walls[i]).into_iter().collect();
            let mut input = PlanInput {
                pick,
                point: corner.map(Target::Corner),
                ..PlanInput::default()
            };
            let drawn = Plan::of(&world, plan).unwrap();
            let shown = layout_with(
                &ctx,
                &view,
                &drawn,
                (corner, wall.map(|i| walls[i])),
                &input.corner,
            );
            if let (Some(typed), Some(shown)) = (typed, &shown) {
                let field = match shown.angles.first() {
                    Some(angle) => angle.field,
                    None => Field::Length(shown.sides[0].id),
                };
                input.corner.typing = Some((field, typed.to_owned()));
            }
            let p = match mouse {
                Some((x, y)) => view.point(Vec3::new(x, 0.0, y)).unwrap(),
                None => shown.as_ref().unwrap().angles[0].rect.center(),
            };
            let frames = vec![vec![egui::Event::PointerMoved(p)]; 3];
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
