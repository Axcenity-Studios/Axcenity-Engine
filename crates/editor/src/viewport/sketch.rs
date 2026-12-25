//! The Sketch tools in the Scene view (sketch modeling).
//!
//! **New Sketch** (the Build tab's Sketch group) waits for a click: on a
//! part's face, the sketch lies on that face, lined up with the part; on
//! anything else, on the ground under the mouse. While a Sketch (or a
//! shape, point or Extrude in one, or the solid an Extrude made) is
//! selected, its shapes are drawn over the scene as lines on its plane and
//! the Sketch panel's tools take the left button:
//!
//! - **Select**: drag a path's point, a Bezier handle's end, or a shape's
//!   middle to move it; click a shape's line to select it. Anything else
//!   clicks through, so clicking the solid selects its Extrude.
//! - **Line**: click point after point. Dragging as you click pulls that
//!   point's Bezier handles out, so the path curves through it. Clicking
//!   the first point again, a double click or Enter closes the shape;
//!   Escape drops it.
//! - **Rectangle**, **Circle**, **Polygon**: drag from a corner to the
//!   opposite one, or from the middle out. **Slot**: drag from one end's
//!   middle to the other's.
//!
//! - **Arc**: from one end to the other, then click how far it bulges:
//!   an arc closed by the line between its ends.
//!
//! Drawing tools take a drag, or a click and another click where the shape
//! ends. Points snap to the corners, middles and edges of the sketch's
//! shapes and of the face it lies on, then straight along X or Z from the
//! point before, then to the panel's grid (Shift for none), and to the
//! first point of a path; what a point snapped to shows beside it
//! (`sketch/draw.rs`). While a shape is drawn its size can be typed and
//! entered with Enter: a rectangle's `3,4`, a circle's radius, the length
//! of a line's next stretch.
//!
//! The Sketch group's **Line**, **Rectangle**, **Circle** and **Arc** draw
//! on any surface without New Sketch ([`SketchInput::anywhere`],
//! `sketch/surface.rs`): each shape starts a flat sketch on the face under
//! the mouse (or goes into the flat sketch it's drawn on), to pull into a
//! solid or a hole with the Pull tool. The app makes each change
//! ([`SketchAction`]) one undo step.

use axcenity_core::spline::TangentMode;
use axcenity_core::{ClassName, InstanceId, World};
use axcenity_mesh_edit::profile::{PathPoint, Shape, outline};
use axcenity_procedural::sketch::{self as sketches, holes, outlines, point_of, shape_of};
use axcenity_render::glam::{DVec2, Quat, Vec3};
use eframe::egui;

use crate::screen::Screen;

mod arrow;
mod draw;
mod edge_handles;
mod facing;
mod sizes;
mod surface;
#[cfg(test)]
mod tests;

use draw::{Guides, arc_points, bulge, infer, typed_lengths};
pub use draw::{Hint, Snap};
pub use facing::facing;

/// How many taper and rounding handles Extrude `id` has on its top `cap`
/// (tests).
#[cfg(test)]
pub fn edge_handles_of(world: &World, id: InstanceId, cap: &pull::Face) -> usize {
    edge_handles::handles(world, id, cap).len()
}
pub use sizes::sized_profile;
pub use surface::{Surface, surface_under};

use super::pull;
use super::section::{self, SectionCut};

/// How near the mouse must be to a point to take it, in points.
pub const POINT_POINTS: f32 = 10.0;
/// How near the mouse must be to a line to pick it, in points.
const LINE_POINTS: f32 = 6.0;
/// A press that moves less than this is a click, in points.
const CLICK_POINTS: f32 = 4.0;

const LINE_COLOR: egui::Color32 = egui::Color32::from_rgb(120, 210, 255);
/// A flat sketch's closed shapes, filled (premultiplied: light blue, mostly clear).
const FILL_COLOR: egui::Color32 = egui::Color32::from_rgba_premultiplied(24, 42, 51, 51);
const SELECTED_COLOR: egui::Color32 = crate::theme::overlay::SELECTED;
const GHOST_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 210, 90);
const HANDLE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 140, 200);
/// Holes, and shapes an Extrude cuts with.
const CUT_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 110, 90);
const AXIS_X: egui::Color32 = egui::Color32::from_rgb(235, 80, 80);
const AXIS_Z: egui::Color32 = egui::Color32::from_rgb(80, 140, 255);
/// What a point snapped to (`hint`).
const ENDPOINT_COLOR: egui::Color32 = egui::Color32::from_rgb(90, 220, 120);
const MIDPOINT_COLOR: egui::Color32 = egui::Color32::from_rgb(80, 220, 235);
const EDGE_COLOR: egui::Color32 = egui::Color32::from_rgb(235, 90, 210);
/// Square or parallel to an edge, or in line with another corner: the
/// floor plan's guide colour.
const TURN_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 84, 196);

/// The Sketch panel's tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SketchTool {
    Select,
    Line,
    Rectangle,
    Circle,
    Polygon,
    Slot,
    Arc,
    Hole,
}

/// A SketchHole's types, as the panel offers them.
pub const HOLE_TYPES: [&str; 3] = ["Simple", "Counterbore", "Countersink"];

impl SketchTool {
    pub const ALL: [SketchTool; 8] = [
        SketchTool::Select,
        SketchTool::Line,
        SketchTool::Rectangle,
        SketchTool::Circle,
        SketchTool::Polygon,
        SketchTool::Slot,
        SketchTool::Arc,
        SketchTool::Hole,
    ];

    /// Whether it draws a shape (and so can draw on any surface).
    pub fn draws(self) -> bool {
        !matches!(self, SketchTool::Select | SketchTool::Hole)
    }

    pub fn label(self) -> &'static str {
        match self {
            SketchTool::Select => "Select",
            SketchTool::Line => "Line",
            SketchTool::Rectangle => "Rectangle",
            SketchTool::Circle => "Circle",
            SketchTool::Polygon => "Polygon",
            SketchTool::Slot => "Slot",
            SketchTool::Arc => "Arc",
            SketchTool::Hole => "Hole",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            SketchTool::Select => {
                "Drag a point, a Bezier handle or a shape's middle to move it; click a shape's line to select it and type its sizes."
            }
            SketchTool::Line => {
                "Click point after point. Drag as you click to pull Bezier handles and curve the line. Click the first point, double-click or press Enter to close the shape."
            }
            SketchTool::Rectangle => "Drag from one corner to the opposite one.",
            SketchTool::Circle => "Drag from the middle out to the edge.",
            SketchTool::Polygon => "Drag from the middle out to a corner.",
            SketchTool::Slot => "Drag from the middle of one round end to the other's.",
            SketchTool::Arc => {
                "Drag from one end of the arc to the other (or click both), then click how far it bulges. The line between its ends closes it."
            }
            SketchTool::Hole => {
                "Click where to drill a hole down into the face, as wide, deep and shaped as the panel says."
            }
        }
    }
}

/// What the Sketch tools did, for the app to make an undo step of.
#[derive(Clone, Debug, PartialEq)]
pub enum SketchAction {
    /// A new Sketch here, turned so its up is the surface's normal.
    Place {
        origin: Vec3,
        turn: Quat,
        /// How far the face it's on reaches from `origin`, to frame it.
        reach: f32,
        /// The floor plan item it's on, which it goes in.
        host: Option<InstanceId>,
    },
    /// Select this profile (or point).
    Pick(InstanceId),
    /// A shape drawn on the sketch.
    AddProfile { sketch: InstanceId, shape: Shape },
    /// A profile's middle dragged here.
    MoveProfile { profile: InstanceId, center: DVec2 },
    /// A path point dragged here.
    MovePoint { point: InstanceId, position: DVec2 },
    /// A Bezier handle's end dragged: the point's two handles, from it.
    MoveHandles {
        point: InstanceId,
        in_tangent: DVec2,
        out_tangent: DVec2,
    },
    /// A shape drawn on a surface with no sketch being edited: into the
    /// flat sketch `into`, or a new flat sketch at `origin`, turned by
    /// `turn`. `name` names the shape when its kind doesn't (an Arc).
    DrawOn {
        into: Option<InstanceId>,
        origin: Vec3,
        turn: Quat,
        shape: Shape,
        name: Option<&'static str>,
        /// The floor plan item the surface is on, which a new sketch
        /// goes in (`Surface::host`).
        host: Option<InstanceId>,
    },
    /// A hole drilled at `at` on the sketch.
    AddHole { sketch: InstanceId, at: DVec2 },
    /// A hole dragged here.
    MoveHole { hole: InstanceId, position: DVec2 },
    /// The extrude arrow let go: pull the Extrude's cap `face` this far
    /// (in when less than 0).
    PullCap { face: pull::Face, distance: f32 },
    /// The taper ring or rounding arrow let go: set these settings of the
    /// Extrude, one undo step.
    SetExtrude {
        extrude: InstanceId,
        edits: Vec<(&'static str, axcenity_core::Value)>,
    },
    /// A size typed on the sketch: set `property` of `target` (a profile,
    /// or a path's point) to `value`.
    SetSize {
        target: InstanceId,
        property: &'static str,
        value: axcenity_core::Value,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Point(InstanceId),
    /// The point, and whether the end dragged is its out handle's.
    Handle(InstanceId, bool),
    Profile(InstanceId),
    Hole(InstanceId),
}

/// The Sketch tools' state, kept while the editor runs.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchInput {
    pub tool: SketchTool,
    /// Units the grid snaps to; 0 is no grid.
    pub grid: f32,
    /// New Sketch waits for the click that places it.
    pub placing: bool,
    /// A Polygon's corners, and a Slot's width.
    pub sides: u32,
    pub slot_width: f64,
    /// A new hole's diameter, depth and type (an index into
    /// [`HOLE_TYPES`]).
    pub hole_diameter: f64,
    pub hole_depth: f64,
    pub hole_type: usize,
    /// The name typed for a new parameter, and the Formulas text being
    /// typed (with the item it's for).
    pub new_parameter: String,
    pub formulas: Option<(InstanceId, String)>,
    /// The drawing tools draw on any surface (the Sketch group's Line,
    /// Rectangle, Circle and Arc), not on the sketch being edited.
    pub anywhere: bool,
    /// A size being typed while a shape is drawn.
    pub typed: String,
    /// The Extrude the Sketch panel shows, whose cap carries the extrude
    /// arrow (set by the viewport each frame).
    pub extrude: Option<InstanceId>,
    /// With no Extrude shown, the picked flat shape the arrow stands on,
    /// to pull into a solid (set by the viewport each frame).
    pub shape_face: Option<pull::Face>,
    /// A solid is being made or changed from the sketch
    /// (`app/shaping.rs`): its arrow shows its depth and takes a typed one.
    pub shaping: bool,
    arrow: arrow::ArrowInput,
    edge_handles: edge_handles::EdgeHandles,
    /// The sketch a Line is being drawn on (none: on `surface`), and its
    /// points so far.
    path: Option<(Option<InstanceId>, Vec<PathPoint>)>,
    /// Where a shape drag started, and where on the screen.
    from: Option<DVec2>,
    press_at: Option<egui::Pos2>,
    /// The shape was started with a click, not a drag: the next click
    /// ends it.
    follow: bool,
    /// An arc's other end, once it's set: the next click sets its bulge.
    arc_end: Option<DVec2>,
    /// Drawing anywhere: the surface a shape is being drawn on, and the
    /// one under the mouse.
    surface: Option<Surface>,
    surface_hover: Option<Surface>,
    /// What the point under the mouse snapped to.
    snapped: Option<Snap>,
    drag: Option<Drag>,
    /// The mouse on the plane, snapped, for drawing.
    hover: Option<DVec2>,
    /// The surface the mouse is over while placing a sketch.
    place_hover: Option<PlaceHover>,
    /// Where the camera was before it turned to face a new sketch, to
    /// turn back to on Finish.
    pub camera_before: Option<axcenity_scene::FlyCamera>,
    /// The picked shape whose sizes show on the sketch (set by the
    /// viewport each frame, [`sized_profile`]).
    pub sized: Option<InstanceId>,
    /// The size on the sketch being typed into.
    sizing: Option<sizes::Sizing>,
    /// The Sketch panel's More options are open (they stay open).
    pub more: bool,
    /// The sketch New Sketch placed last, with the undo step that made it,
    /// so one left empty can be taken away again.
    pub placed: Option<(InstanceId, u64)>,
    /// The sketch being drawn in: the drawing tools add to it until it's
    /// finished, also when something else was clicked in between.
    pub active: Option<InstanceId>,
    pressed: bool,
    released: bool,
}

impl Default for SketchInput {
    fn default() -> Self {
        Self {
            tool: SketchTool::Select,
            grid: 0.5,
            placing: false,
            sides: 6,
            slot_width: 2.0,
            hole_diameter: 1.0,
            hole_depth: 2.0,
            hole_type: 0,
            new_parameter: String::new(),
            formulas: None,
            anywhere: false,
            typed: String::new(),
            extrude: None,
            shape_face: None,
            shaping: false,
            arrow: arrow::ArrowInput::default(),
            edge_handles: edge_handles::EdgeHandles::default(),
            path: None,
            from: None,
            press_at: None,
            follow: false,
            arc_end: None,
            surface: None,
            surface_hover: None,
            snapped: None,
            drag: None,
            hover: None,
            place_hover: None,
            camera_before: None,
            sized: None,
            sizing: None,
            more: false,
            placed: None,
            active: None,
            pressed: false,
            released: false,
        }
    }
}

/// Where a new sketch would go, under the mouse while placing one.
#[derive(Clone, Debug, PartialEq)]
struct PlaceHover {
    origin: Vec3,
    turn: Quat,
    /// How far the face reaches from `origin`, to frame it.
    reach: f32,
    /// The face's edges in the world, lit while hovered.
    loops: Vec<Vec<Vec3>>,
    /// The floor plan item it's on.
    host: Option<InstanceId>,
}

/// A sketch's plane, for turning between the plane and the world.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    origin: Vec3,
    turn: Quat,
}

impl Plane {
    pub fn of(world: &World, sketch: InstanceId) -> Self {
        let (origin, turn) = sketches::frame(world, sketch);
        Self { origin, turn }
    }

    fn of_surface(surface: &Surface) -> Self {
        Self {
            origin: surface.origin,
            turn: surface.turn,
        }
    }

    pub fn to_world(self, p: DVec2) -> Vec3 {
        // A hair off the plane, so lines show over a face it lies on.
        self.origin + self.turn * Vec3::new(p.x as f32, 0.02, p.y as f32)
    }

    fn to_plane(self, at: Vec3) -> DVec2 {
        let local = self.turn.inverse() * (at - self.origin);
        DVec2::new(local.x.into(), local.z.into())
    }

    /// Where `ray` meets the plane, on it.
    fn under(&self, ray: axcenity_scene::Ray) -> Option<DVec2> {
        let normal = self.turn * Vec3::Y;
        let facing = ray.direction.dot(normal);
        if facing.abs() < 1e-4 {
            return None;
        }
        let distance = (self.origin - ray.origin).dot(normal) / facing;
        (distance > 0.0 && distance < 5000.0).then(|| self.to_plane(ray.at(distance)))
    }
}

/// The Sketch the Sketch tools edit for `selected`: it, or the sketch it's
/// in (a profile, point or Extrude, or the solid an Extrude made).
pub fn editing(world: &World, selected: Option<InstanceId>) -> Option<InstanceId> {
    let mut at = selected?;
    if let Some(maker) = axcenity_core::spline::generator_of(world, at) {
        at = maker;
    }
    for _ in 0..3 {
        let instance = world.get(at)?;
        if instance.class() == ClassName::Sketch {
            return Some(at);
        }
        if !matches!(
            instance.class(),
            ClassName::SketchProfile
                | ClassName::SketchPoint
                | ClassName::Extrude
                | ClassName::SketchHole
                | ClassName::Sweep
                | ClassName::Revolve
                | ClassName::Loft
        ) {
            return None;
        }
        at = instance.parent()?;
    }
    None
}

fn round_to(value: f64, step: f32) -> f64 {
    if step > 0.0 {
        let step = f64::from(step);
        (value / step).round() * step + 0.0
    } else {
        value
    }
}

fn distance_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let length = ab.length_sq();
    let t = if length > 0.0 {
        ((p - a).dot(ab) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + ab * t).distance(p)
}

/// The turn that puts a sketch's up along `normal` on `part` (lined up
/// with the part's own axes when the face is one of its box's), or on the
/// ground.
fn turn_for(world: &World, part: Option<InstanceId>, normal: Vec3) -> Quat {
    let part_turn = part
        .and_then(|id| world.get(id))
        .and_then(|i| i.property("Orientation").and_then(|v| v.as_vector3()))
        .map(|o| axcenity_procedural::rotation_from_orientation(Vec3::new(o.x, o.y, o.z)));
    let Some(part_turn) = part_turn else {
        return Quat::from_rotation_arc(Vec3::Y, normal.normalize_or(Vec3::Y));
    };
    let local = part_turn.inverse() * normal;
    // The part's axis nearest the face's normal.
    let axes = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
    let axis = axes
        .into_iter()
        .max_by(|a, b| a.dot(local).total_cmp(&b.dot(local)))
        .unwrap_or(Vec3::Y);
    if axis.dot(local) > 0.99 {
        part_turn * Quat::from_rotation_arc(Vec3::Y, axis)
    } else {
        Quat::from_rotation_arc(Vec3::Y, normal.normalize_or(Vec3::Y))
    }
}

impl SketchInput {
    /// Drops what's being drawn or dragged.
    pub fn stop(&mut self) {
        self.path = None;
        self.from = None;
        self.press_at = None;
        self.follow = false;
        self.arc_end = None;
        self.surface = None;
        self.snapped = None;
        self.typed.clear();
        self.drag = None;
        self.arrow.stop();
        self.edge_handles.stop();
        self.sizing = None;
    }

    /// Whether a size is being typed, so Enter and Backspace are the
    /// sketch's.
    pub fn typing(&self) -> bool {
        !self.typed.is_empty() || !self.arrow.typed.is_empty() || self.sizing.is_some()
    }

    /// Whether the extrude arrow is being dragged, so number keys, Enter
    /// and Escape are its.
    pub fn arrow_busy(&self) -> bool {
        self.arrow.busy() || self.edge_handles.busy() || self.sizing.is_some()
    }

    /// Whether the drawing tools draw on any surface now.
    fn draws_anywhere(&self) -> bool {
        self.anywhere && self.tool.draws()
    }

    /// The plane shapes are being drawn on: the surface under the mouse
    /// (or the one a shape started on) drawing anywhere, else the sketch
    /// being edited.
    fn drawing_plane(&self, world: &World, editing: Option<InstanceId>) -> Option<Plane> {
        if self.draws_anywhere() {
            return self
                .surface
                .as_ref()
                .or(self.surface_hover.as_ref())
                .map(Plane::of_surface);
        }
        editing.map(|sketch| Plane::of(world, sketch))
    }

    /// Whether a drag was let go since the last call.
    pub fn take_released(&mut self) -> bool {
        std::mem::take(&mut self.released)
    }

    /// Whether a shape is being drawn.
    pub fn drawing(&self) -> bool {
        self.path.is_some() || self.from.is_some()
    }

    /// The point on `plane` under `pointer`, snapped: to the first point of
    /// a path being drawn, then (unless `free`) to what `guides` holds or
    /// along an axis from `anchor`, then to the grid.
    fn snap(
        &mut self,
        plane: &Plane,
        screen: &Screen,
        pointer: egui::Pos2,
        free: bool,
        (guides, anchor): (&Guides, Option<DVec2>),
    ) -> Option<DVec2> {
        let at = plane.under(screen.ray(pointer))?;
        // The first point of a path closes it.
        if let Some((_, points)) = &self.path
            && let Some(first) = points.first()
            && points.len() >= 3
            && let Some(on_screen) = screen.point(plane.to_world(first.position))
            && on_screen.distance(pointer) <= POINT_POINTS
        {
            return Some(first.position);
        }
        if free {
            return Some(at);
        }
        let place = |p: DVec2| screen.point(plane.to_world(p));
        if let Some(snap) = infer(
            guides,
            anchor,
            pointer,
            at,
            place,
            (POINT_POINTS, LINE_POINTS),
        ) {
            self.snapped = Some(snap);
            return Some(snap.at);
        }
        Some(DVec2::new(
            round_to(at.x, self.grid),
            round_to(at.y, self.grid),
        ))
    }

    /// The point a new one lines up with: a path's last point, or where a
    /// shape started (not while an arc's bulge is set).
    fn anchor(&self) -> Option<DVec2> {
        if let Some((_, points)) = &self.path {
            return points.last().map(|p| p.position);
        }
        self.from.filter(|_| self.arc_end.is_none())
    }

    /// What a point drawn on `plane` snaps to: the corners and straight
    /// edges of `sketch`'s shapes, of the face it lies on (`loops`, in the
    /// world) and of a path's points so far.
    fn guides(
        &self,
        world: &World,
        sketch: Option<InstanceId>,
        loops: &[Vec<Vec3>],
        plane: &Plane,
    ) -> Guides {
        let mut guides = Guides::default();
        for points in loops {
            let flat: Vec<DVec2> = points
                .iter()
                .filter(|&&p| {
                    let up = plane.turn * Vec3::Y;
                    (p - plane.origin).dot(up).abs() < 0.02
                })
                .map(|&p| plane.to_plane(p))
                .collect();
            if flat.len() == points.len() {
                guides.add_loop(&flat);
            }
        }
        if let Some(sketch) = sketch {
            for (_, shape) in sketches::profiles(world, sketch) {
                match shape {
                    Shape::Rectangle {
                        corner_radius,
                        center,
                        ..
                    } => {
                        if corner_radius <= 0.0 {
                            guides.add_loop(&outline(&shape));
                        } else {
                            guides.points.push(center);
                        }
                    }
                    Shape::Polygon { .. } => guides.add_loop(&outline(&shape)),
                    Shape::Circle { center, .. } | Shape::Slot { center, .. } => {
                        guides.points.push(center);
                    }
                    Shape::Path(points) => {
                        let n = points.len();
                        for i in 0..n {
                            let (a, b) = (&points[i], &points[(i + 1) % n]);
                            guides.points.push(a.position);
                            if a.mode == TangentMode::Linear && b.mode == TangentMode::Linear {
                                guides.edges.push([a.position, b.position]);
                            }
                        }
                    }
                }
            }
        }
        if let Some((_, points)) = &self.path {
            for pair in points.windows(2) {
                guides.edges.push([pair[0].position, pair[1].position]);
            }
            guides.points.extend(points.iter().map(|p| p.position));
        }
        add_guide_lines(world, plane, &mut guides);
        guides
    }

    /// The face the edited `sketch` lies on, if it's drawn on a part: its
    /// edges, for snapping to.
    fn host_loops(world: &World, plane: &Plane, cut: Option<SectionCut>) -> Vec<Vec<Vec3>> {
        let up = plane.turn * Vec3::Y;
        let ray = axcenity_scene::Ray {
            origin: plane.origin + up * 0.05,
            direction: -up,
        };
        // The sketch's own solids are looked through.
        let made = |id| axcenity_core::spline::generator_of(world, id).is_some();
        section::pick_kept(world, ray, cut, made)
            .filter(|hit| hit.distance < 0.1 && hit.normal.dot(up) > 0.99)
            .and_then(|hit| pull::part_face(world, hit.part, ray.at(hit.distance), hit.normal))
            .map(|face| face.loops)
            .unwrap_or_default()
    }

    /// A shape starts: drawing anywhere, it stays on the surface it
    /// started on.
    fn start(&mut self, at: DVec2, pointer: egui::Pos2) {
        self.from = Some(at);
        self.press_at = Some(pointer);
        self.follow = false;
        self.arc_end = None;
        if self.draws_anywhere() {
            self.surface = self.surface_hover.clone();
        }
    }

    /// `shape` drawn: on the edited sketch `on`, or on the surface it was
    /// started on.
    fn finish(
        &mut self,
        on: Option<InstanceId>,
        shape: Shape,
        name: Option<&'static str>,
    ) -> Option<SketchAction> {
        let surface = self.surface.take();
        self.stop();
        if outline(&shape).is_empty() {
            return None;
        }
        Some(match on {
            Some(sketch) => SketchAction::AddProfile { sketch, shape },
            None => {
                let surface = surface?;
                SketchAction::DrawOn {
                    into: surface.sketch,
                    origin: surface.origin,
                    turn: surface.turn,
                    shape,
                    name,
                    host: surface.host,
                }
            }
        })
    }

    /// The keys while a shape is drawn: a size typed (Backspace takes a
    /// character back), Enter to use it (or close a path), Escape to forget
    /// it or drop the shape. `Some` when they did something.
    fn keys(&mut self, ui: &egui::Ui, on: Option<InstanceId>) -> Option<Option<SketchAction>> {
        if ui.ctx().egui_wants_keyboard_input() {
            return None;
        }
        let typed = &mut self.typed;
        ui.input_mut(|input| {
            input.events.retain(|event| match event {
                egui::Event::Text(text) => {
                    let starts = |c: char| c.is_ascii_digit() || matches!(c, '.' | '(');
                    let before = typed.len();
                    for c in text.chars().filter(|c| !c.is_control()) {
                        if !typed.is_empty() || starts(c) {
                            typed.push(c);
                        }
                    }
                    typed.len() == before
                }
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    pressed: true,
                    ..
                } if !typed.is_empty() => {
                    typed.pop();
                    false
                }
                _ => true,
            })
        });
        let (enter, escape) = ui.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if escape {
            if self.typed.is_empty() {
                self.stop();
            } else {
                self.typed.clear();
            }
            return Some(None);
        }
        if !enter {
            return None;
        }
        if self.typed.is_empty() {
            return Some(self.close_path(on));
        }
        let text = std::mem::take(&mut self.typed);
        Some(self.typed_action(on, &text))
    }

    /// A size typed and entered: the shape being drawn made that big, the
    /// way the mouse points from where it started.
    fn typed_action(&mut self, on: Option<InstanceId>, text: &str) -> Option<SketchAction> {
        let hover = self.hover;
        let toward = |from: DVec2| {
            hover
                .map(|h| h - from)
                .filter(|d| d.length() > 1e-9)
                .map_or(DVec2::X, |d| d.normalize())
        };
        let one = typed_lengths(text, 1).map(|v| v[0]);
        if self.tool == SketchTool::Line {
            let length = one?;
            let (_, points) = self.path.as_mut()?;
            let last = points.last()?.position;
            points.push(PathPoint::corner(last + toward(last) * length));
            return None;
        }
        let from = self.from?;
        match self.tool {
            SketchTool::Rectangle => {
                let sizes = typed_lengths(text, 2)?;
                let way = hover.map_or(DVec2::ONE, |h| h - from);
                let sign = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
                let to = from + DVec2::new(sign(way.x) * sizes[0], sign(way.y) * sizes[1]);
                let shape = self.dragged_shape(from, to)?;
                self.finish(on, shape, None)
            }
            SketchTool::Circle | SketchTool::Polygon | SketchTool::Slot => {
                let to = from + toward(from) * one?;
                let shape = self.dragged_shape(from, to)?;
                self.finish(on, shape, None)
            }
            SketchTool::Arc => match self.arc_end {
                None => {
                    self.arc_end = Some(from + toward(from) * one?);
                    self.follow = false;
                    None
                }
                Some(end) => {
                    let side = hover.map_or(1.0, |h| bulge(from, end, h));
                    let side = if side < 0.0 { -1.0 } else { 1.0 };
                    let points = arc_points(from, end, side * one?)?;
                    self.finish(on, Shape::Path(points), Some("Arc"))
                }
            },
            _ => None,
        }
    }

    /// What the mouse does to the Sketch `editing` (or, while placing, to
    /// the scene; drawing anywhere, to the surface under it) this frame,
    /// and whether the left button is the sketch tools' (so nothing else
    /// takes it). `cut` is the section cut, if the view is cut open.
    #[allow(clippy::too_many_arguments)]
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        editing: Option<InstanceId>,
        cut: Option<SectionCut>,
    ) -> (Option<SketchAction>, bool) {
        self.hover = None;
        self.snapped = None;
        if self.placing {
            return self.place_input(ui, response, screen, world);
        }
        let (pressed, down, pointer, modifiers) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers,
            )
        });
        let over = pointer.filter(|_| response.contains_pointer());
        // What's drawn on: the edited sketch, or the surface under the
        // mouse (the one the shape started on, once it has).
        let (plane, on, loops) = if self.draws_anywhere() {
            if self.surface.is_none() {
                self.surface_hover =
                    over.and_then(|p| surface_under(world, screen.ray(p), cut, self.grid));
            }
            if !self.drawing()
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                // Nothing being drawn: Escape puts the tool away.
                self.anywhere = false;
                self.stop();
                return (None, true);
            }
            let Some(surface) = self.surface.clone().or_else(|| self.surface_hover.clone()) else {
                return (None, over.is_some());
            };
            (Plane::of_surface(&surface), surface.sketch, surface.loops)
        } else {
            self.surface = None;
            self.surface_hover = None;
            let Some(sketch) = editing else {
                self.stop();
                return (None, false);
            };
            // Nothing being drawn: Escape puts a drawing tool down, back
            // to Select (the next Escape clears the selection).
            if self.tool != SketchTool::Select
                && !self.drawing()
                && self.drag.is_none()
                && !self.arrow_busy()
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                self.stop();
                self.tool = SketchTool::Select;
                return (None, true);
            }
            if self
                .path
                .as_ref()
                .is_some_and(|(id, _)| *id != Some(sketch))
            {
                self.path = None;
            }
            let plane = Plane::of(world, sketch);
            (plane, Some(sketch), Self::host_loops(world, &plane, cut))
        };
        // A shape drawn anywhere goes on its surface, not into a sketch,
        // unless the surface is a flat sketch (then into it, `DrawOn`).
        let target = if self.draws_anywhere() { None } else { on };
        let guides = self.guides(world, on, &loops, &plane);
        let anchor = self.anchor();
        self.hover =
            over.and_then(|p| self.snap(&plane, screen, p, modifiers.shift, (&guides, anchor)));
        // Typed sizes go the way the mouse points, so after the mouse.
        if self.drawing()
            && let Some(done) = self.keys(ui, target)
        {
            return (done, true);
        }
        // Sizes on the sketch, then the extrude arrow, come before the
        // sketch's own handles and tools, until a shape is being drawn.
        if !self.draws_anywhere() && !self.drawing() && self.drag.is_none() {
            if let Some(done) = self.size_input(ui, screen, world, editing, (pressed, over)) {
                return (done, true);
            }
        } else {
            self.sizing = None;
        }
        if !self.draws_anywhere() && !self.drawing() && self.drag.is_none() {
            // The taper ring and rounding arrow on the top, unless the
            // extrude arrow is being dragged.
            // Not on a Cut: only its depth is shaped in the scene.
            let cap = self
                .extrude
                .filter(|&id| world.get(id).is_some_and(|e| !sketches::is_cut(e)))
                .and_then(|id| pull::far_cap(world, id));
            if !self.arrow.busy()
                && let Some(done) = self.edge_handles.input(
                    ui,
                    response,
                    screen,
                    world,
                    self.extrude,
                    cap.as_ref(),
                    self.grid,
                )
            {
                return (done, true);
            }
            // The arrow is in the way while a shape is drawn: on a flat
            // shape it shows only with Select.
            self.arrow.shape_face = self
                .shape_face
                .clone()
                .filter(|_| self.tool == SketchTool::Select);
            self.arrow.shaping = self.shaping;
            if let Some(pulled) = self.arrow.input(
                ui,
                response,
                screen,
                world,
                self.extrude,
                self.grid,
                self.tool == SketchTool::Select,
            ) {
                let action =
                    pulled.map(|(face, distance)| SketchAction::PullCap { face, distance });
                return (action, true);
            }
        } else {
            self.arrow.stop();
        }
        // Alt+left-drag orbits the camera, whatever the tool.
        if modifiers.alt && self.drag.is_none() && !self.drawing() {
            return (None, false);
        }
        let moved = match (over, self.press_at) {
            (Some(pointer), Some(at)) => pointer.distance(at) > CLICK_POINTS,
            _ => false,
        };
        match self.tool {
            SketchTool::Select => {
                let Some(sketch) = on else {
                    return (None, false);
                };
                self.select_input(screen, world, sketch, &plane, over, pressed, down)
            }
            SketchTool::Line => {
                if response.double_clicked() {
                    return (self.close_path(target), true);
                }
                if pressed && let (Some(pointer), Some(at)) = (over, self.hover) {
                    if self.path.is_none() {
                        self.start(at, pointer);
                        self.from = None;
                        self.path = Some((target, Vec::new()));
                    }
                    self.press_at = Some(pointer);
                    let points = &mut self.path.as_mut().expect("just made").1;
                    if points.len() >= 3 && points[0].position.distance(at) < 1e-9 {
                        return (self.close_path(target), true);
                    }
                    if points
                        .last()
                        .is_none_or(|last| last.position.distance(at) > 1e-6)
                    {
                        points.push(PathPoint::corner(at));
                    }
                    return (None, true);
                }
                // Dragging after a press pulls the new point's handles.
                if down
                    && moved
                    && let (Some((_, points)), Some(pointer)) = (&mut self.path, over)
                    && let Some(last) = points.last_mut()
                    && let Some(at) = plane.under(screen.ray(pointer))
                {
                    let out = at - last.position;
                    if out.length() > 1e-3 {
                        last.mode = TangentMode::Free;
                        last.out_tangent = out;
                        last.in_tangent = -out;
                    }
                }
                (None, over.is_some() || self.path.is_some())
            }
            SketchTool::Rectangle | SketchTool::Circle | SketchTool::Polygon | SketchTool::Slot => {
                let Some(from) = self.from else {
                    if pressed && let (Some(pointer), Some(at)) = (over, self.hover) {
                        self.start(at, pointer);
                        return (None, true);
                    }
                    return (None, over.is_some());
                };
                if self.follow {
                    if !(pressed && over.is_some()) {
                        return (None, true);
                    }
                } else if down {
                    return (None, true);
                } else if !moved {
                    // Clicked, not dragged: the next click ends it.
                    self.follow = true;
                    return (None, true);
                }
                let to = self.hover.unwrap_or(from);
                match self.dragged_shape(from, to) {
                    Some(shape) => (self.finish(target, shape, None), true),
                    None => {
                        self.stop();
                        (None, true)
                    }
                }
            }
            SketchTool::Arc => {
                let Some(from) = self.from else {
                    if pressed && let (Some(pointer), Some(at)) = (over, self.hover) {
                        self.start(at, pointer);
                        return (None, true);
                    }
                    return (None, over.is_some());
                };
                let hover = self.hover;
                let Some(end) = self.arc_end else {
                    let end = hover.filter(|end| end.distance(from) > 1e-3);
                    if self.follow {
                        if pressed && over.is_some() && end.is_some() {
                            self.arc_end = end;
                            self.follow = false;
                        }
                    } else if !down {
                        match end.filter(|_| moved) {
                            Some(end) => self.arc_end = Some(end),
                            None => self.follow = true,
                        }
                    }
                    return (None, true);
                };
                if pressed
                    && over.is_some()
                    && let Some(at) = hover
                    && let Some(points) = arc_points(from, end, bulge(from, end, at))
                {
                    return (self.finish(target, Shape::Path(points), Some("Arc")), true);
                }
                (None, true)
            }
            SketchTool::Hole => {
                let Some(sketch) = on else {
                    return (None, false);
                };
                if pressed && over.is_some() {
                    return (
                        self.hover.map(|at| SketchAction::AddHole { sketch, at }),
                        true,
                    );
                }
                (None, over.is_some())
            }
        }
    }

    /// The path being drawn closed into a profile, if it has three points.
    fn close_path(&mut self, on: Option<InstanceId>) -> Option<SketchAction> {
        let (_, points) = self.path.take()?;
        if points.len() < 3 {
            self.stop();
            return None;
        }
        self.finish(on, Shape::Path(points), None)
    }

    /// A size on the sketch: a press on one's label starts typing it, and
    /// while one is typed, keys go to it and a press elsewhere leaves it.
    /// `None` when the sizes don't take this frame's input.
    fn size_input(
        &mut self,
        ui: &egui::Ui,
        screen: &Screen,
        world: &World,
        editing: Option<InstanceId>,
        (pressed, over): (bool, Option<egui::Pos2>),
    ) -> Option<Option<SketchAction>> {
        let (Some(sketch), Some(profile)) = (editing, self.sized) else {
            self.sizing = None;
            return None;
        };
        let plane = Plane::of(world, sketch);
        let dimensions = sizes::dimensions(world, profile);
        let clicked = (pressed && !ui.input(|input| input.modifiers.alt))
            .then_some(over)
            .flatten()
            .and_then(|at| sizes::under(ui.painter(), screen, plane, &dimensions, at));
        if let Some(dimension) = clicked {
            self.sizing = Some(sizes::Sizing {
                dimension,
                typed: String::new(),
            });
            return Some(None);
        }
        let sizing = self.sizing.as_mut()?;
        if pressed
            || !dimensions
                .iter()
                .any(|d| d.target == sizing.dimension.target)
        {
            // A press elsewhere, or the shape's gone: leave it.
            self.sizing = None;
            return None;
        }
        let done = sizes::keys(ui, world, sizing)?;
        self.sizing = None;
        Some(done)
    }

    /// Placing a new sketch: the surface under the mouse, and the action
    /// once it's clicked.
    fn place_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
    ) -> (Option<SketchAction>, bool) {
        let pointer = ui
            .input(|input| input.pointer.latest_pos())
            .filter(|_| response.contains_pointer());
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.placing = false;
            self.place_hover = None;
            return (None, true);
        }
        self.place_hover = pointer.and_then(|pointer| {
            let ray = screen.ray(pointer);
            match axcenity_scene::pick_hit(world, ray, None) {
                Some(hit) => {
                    let part = world
                        .get(hit.part)
                        .filter(|i| i.class().is_base_part())
                        .map(|_| hit.part);
                    let turn = turn_for(world, part, hit.normal);
                    let point = ray.at(hit.distance);
                    // On a part's face: the origin at the face's middle, so
                    // the grid lines up with the part.
                    let origin = part
                        .and_then(|id| world.get(id))
                        .and_then(|i| {
                            let p = i.property("Position")?.as_vector3()?;
                            let center = Vec3::new(p.x, p.y, p.z);
                            let up = turn * Vec3::Y;
                            Some(center + up * (point - center).dot(up))
                        })
                        .unwrap_or(point);
                    let loops = pull::face_under(world, ray, None)
                        .map(|face| face.loops)
                        .unwrap_or_default();
                    Some(PlaceHover {
                        origin,
                        turn,
                        reach: facing::reach_of(world, part, turn),
                        loops,
                        host: axcenity_procedural::plan_sketches::item_of(world, hit.part),
                    })
                }
                None => {
                    // The ground, at Y = 0.
                    if ray.direction.y.abs() < 1e-4 {
                        return None;
                    }
                    let distance = -ray.origin.y / ray.direction.y;
                    (distance > 0.0 && distance < 5000.0).then(|| {
                        let at = ray.at(distance);
                        let step = self.grid.max(0.0);
                        let snap = |v: f32| round_to(v.into(), step) as f32;
                        PlaceHover {
                            origin: Vec3::new(snap(at.x), 0.0, snap(at.z)),
                            turn: Quat::IDENTITY,
                            reach: facing::GROUND_REACH,
                            loops: Vec::new(),
                            host: None,
                        }
                    })
                }
            }
        });
        if response.clicked_by(egui::PointerButton::Primary)
            && let Some(hover) = self.place_hover.take()
        {
            self.placing = false;
            return (
                Some(SketchAction::Place {
                    origin: hover.origin,
                    turn: hover.turn,
                    reach: hover.reach,
                    host: hover.host,
                }),
                true,
            );
        }
        (None, pointer.is_some())
    }

    /// The shape a drag from `from` to `to` makes with the tool picked.
    fn dragged_shape(&self, from: DVec2, to: DVec2) -> Option<Shape> {
        let radius = from.distance(to);
        match self.tool {
            SketchTool::Rectangle => {
                let size = (to - from).abs();
                (size.min_element() > 0.05).then(|| Shape::Rectangle {
                    center: (from + to) / 2.0,
                    size,
                    corner_radius: 0.0,
                    rotation: 0.0,
                })
            }
            SketchTool::Circle => (radius > 0.05).then_some(Shape::Circle {
                center: from,
                radius,
            }),
            SketchTool::Polygon => (radius > 0.05).then(|| Shape::Polygon {
                center: from,
                radius,
                sides: self.sides.max(3),
                rotation: (to - from).y.atan2((to - from).x).to_degrees(),
            }),
            SketchTool::Slot => (radius > 0.05).then(|| Shape::Slot {
                center: (from + to) / 2.0,
                length: radius + self.slot_width,
                width: self.slot_width,
                rotation: (to - from).y.atan2((to - from).x).to_degrees(),
            }),
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn select_input(
        &mut self,
        screen: &Screen,
        world: &World,
        sketch: InstanceId,
        plane: &Plane,
        over: Option<egui::Pos2>,
        pressed: bool,
        down: bool,
    ) -> (Option<SketchAction>, bool) {
        if let Some(drag) = self.drag {
            if !down {
                self.drag = None;
                self.released = true;
                return (None, true);
            }
            let Some(at) = self.hover else {
                return (None, true);
            };
            return (
                Some(match drag {
                    Drag::Point(point) => SketchAction::MovePoint {
                        point,
                        position: at,
                    },
                    Drag::Profile(profile) => SketchAction::MoveProfile {
                        profile,
                        center: at,
                    },
                    Drag::Hole(hole) => SketchAction::MoveHole { hole, position: at },
                    Drag::Handle(point, out) => {
                        let Some(p) = point_of(world, point) else {
                            return (None, true);
                        };
                        let free = over.and_then(|o| plane.under(screen.ray(o))).unwrap_or(at);
                        let pulled = free - p.position;
                        let (in_tangent, out_tangent) = if out {
                            (-pulled, pulled)
                        } else {
                            (pulled, -pulled)
                        };
                        SketchAction::MoveHandles {
                            point,
                            in_tangent,
                            out_tangent,
                        }
                    }
                }),
                true,
            );
        }
        let Some(pointer) = over else {
            return (None, false);
        };
        if !pressed {
            return (
                None,
                self.under(screen, world, sketch, plane, pointer).is_some(),
            );
        }
        match self.under(screen, world, sketch, plane, pointer) {
            Some(Under::Drag(drag)) => {
                self.drag = Some(drag);
                let id = match drag {
                    Drag::Point(id) | Drag::Handle(id, _) | Drag::Profile(id) | Drag::Hole(id) => {
                        id
                    }
                };
                (Some(SketchAction::Pick(id)), true)
            }
            Some(Under::Line(profile)) => (Some(SketchAction::Pick(profile)), true),
            None => (None, false),
        }
    }

    /// What of the sketch's is under `pointer`: a handle end, a point, a
    /// shape's middle, or a shape's line, in that order.
    fn under(
        &self,
        screen: &Screen,
        world: &World,
        sketch: InstanceId,
        plane: &Plane,
        pointer: egui::Pos2,
    ) -> Option<Under> {
        let near = |p: DVec2| {
            screen
                .point(plane.to_world(p))
                .map(|s| s.distance(pointer))
                .filter(|&d| d <= POINT_POINTS)
        };
        let mut best: Option<(f32, Under)> = None;
        let mut take = |d: f32, what: Under| {
            if best.as_ref().is_none_or(|(b, _)| d < *b) {
                best = Some((d, what));
            }
        };
        for (profile, shape) in axcenity_procedural::sketch::profiles(world, sketch) {
            match shape {
                Shape::Path(_) => {
                    let points = world
                        .get(profile)
                        .map(|p| p.children().to_vec())
                        .unwrap_or_default();
                    for id in points {
                        let Some(point) = point_of(world, id) else {
                            continue;
                        };
                        if point.mode == TangentMode::Free {
                            for (out, tangent) in
                                [(false, point.in_tangent), (true, point.out_tangent)]
                            {
                                if let Some(d) = near(point.position + tangent) {
                                    take(d - 1.0, Under::Drag(Drag::Handle(id, out)));
                                }
                            }
                        }
                        if let Some(d) = near(point.position) {
                            take(d - 2.0, Under::Drag(Drag::Point(id)));
                        }
                    }
                }
                _ => {
                    if let Some(center) = center_of(world, profile)
                        && let Some(d) = near(center)
                    {
                        take(d, Under::Drag(Drag::Profile(profile)));
                    }
                }
            }
        }
        for hole in holes(world, sketch) {
            if let Some(d) = near(hole.position) {
                take(d - 1.0, Under::Drag(Drag::Hole(hole.id)));
            }
        }
        if let Some((_, under)) = best {
            return Some(under);
        }
        // A hole's rim picks it too.
        let rim = holes(world, sketch).into_iter().find_map(|hole| {
            let n = 24;
            let ring: Vec<DVec2> = (0..n)
                .map(|i| {
                    let t = i as f64 / n as f64 * std::f64::consts::TAU;
                    hole.position + DVec2::new(t.cos(), t.sin()) * hole.radius
                })
                .collect();
            (0..n)
                .filter_map(|i| {
                    let a = screen.point(plane.to_world(ring[i]))?;
                    let b = screen.point(plane.to_world(ring[(i + 1) % n]))?;
                    Some(distance_to_segment(pointer, a, b))
                })
                .any(|d| d <= LINE_POINTS)
                .then_some(Under::Drag(Drag::Hole(hole.id)))
        });
        if rim.is_some() {
            return rim;
        }
        outlines(world, sketch)
            .into_iter()
            .filter_map(|(profile, outline)| {
                let n = outline.len();
                (0..n)
                    .filter_map(|i| {
                        let a = screen.point(plane.to_world(outline[i]))?;
                        let b = screen.point(plane.to_world(outline[(i + 1) % n]))?;
                        Some(distance_to_segment(pointer, a, b))
                    })
                    .fold(None, |m: Option<f32>, d| Some(m.map_or(d, |m| m.min(d))))
                    .filter(|&d| d <= LINE_POINTS)
                    .map(|d| (d, profile))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, profile)| Under::Line(profile))
    }
}

enum Under {
    Drag(Drag),
    Line(InstanceId),
}

/// A non-path profile's middle, where its marker is.
fn center_of(world: &World, profile: InstanceId) -> Option<DVec2> {
    match shape_of(world, profile)? {
        Shape::Rectangle { center, .. }
        | Shape::Circle { center, .. }
        | Shape::Polygon { center, .. }
        | Shape::Slot { center, .. } => Some(center),
        Shape::Path(_) => None,
    }
}

/// The mark a SketchPoint's held stretch shows: H or V for a Lock, its
/// Length, a pin for a Fixed point; `None` when it holds nothing.
fn hold_mark(world: &World, id: InstanceId) -> Option<String> {
    let point = world.get(id)?;
    let mut mark = String::new();
    match point.property("Lock") {
        Some(axcenity_core::Value::EnumItem(e)) if e.item == "Horizontal" => mark.push('H'),
        Some(axcenity_core::Value::EnumItem(e)) if e.item == "Vertical" => mark.push('V'),
        _ => {}
    }
    if let Some(length) = point
        .property("Length")
        .and_then(axcenity_core::Value::as_number)
        .filter(|&l| l > 0.0)
    {
        if !mark.is_empty() {
            mark.push(' ');
        }
        mark.push_str(&units(length));
    }
    (!mark.is_empty()).then_some(mark)
}

fn label(painter: &egui::Painter, at: egui::Pos2, text: String) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text, font, egui::Color32::WHITE);
    let rect = egui::Rect::from_center_size(
        at - egui::vec2(0.0, 14.0),
        galley.size() + egui::vec2(8.0, 4.0),
    );
    painter.rect_filled(rect, 3.0, egui::Color32::from_black_alpha(170));
    painter.galley(
        rect.min + egui::vec2(4.0, 2.0),
        galley,
        egui::Color32::WHITE,
    );
}

/// A length in units, in the unit lengths are shown in (Settings > Units).
fn units(value: f64) -> String {
    axcenity_editor_kit::lengths::text(value)
}

/// Draws the sketch being edited (its plane's axes, every shape, points
/// and handles), what's being drawn, and while placing, where the new
/// sketch would go.
pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    world: &World,
    editing: Option<InstanceId>,
    selection: &[InstanceId],
    input: &SketchInput,
) {
    if input.placing {
        if let Some(hover) = &input.place_hover {
            let plane = Plane {
                origin: hover.origin,
                turn: hover.turn,
            };
            // The face lit, and a patch of grid where the sketch would lie.
            let edge = egui::Stroke::new(2.5, GHOST_COLOR);
            for points in &hover.loops {
                let n = points.len();
                for i in 0..n {
                    if let Some(segment) = screen.line(points[i], points[(i + 1) % n]) {
                        painter.line_segment(segment, edge);
                    }
                }
            }
            let reach = f64::from(hover.reach.min(4.0));
            facing::paint_grid(
                painter,
                screen,
                plane,
                (DVec2::splat(-reach), DVec2::splat(reach)),
                1.0,
            );
            axes(painter, screen, &plane);
        }
        return;
    }
    flat_sketches(painter, screen, world, editing);
    if let Some(sketch) = editing {
        paint_sketch(painter, screen, world, sketch, selection, input.grid.into());
        if !input.draws_anywhere() && !input.drawing() {
            if let Some(profile) = input.sized {
                sizes::paint(
                    painter,
                    screen,
                    Plane::of(world, sketch),
                    &sizes::dimensions(world, profile),
                    input.sizing.as_ref(),
                );
            }
            if let Some(extrude) = input.extrude
                && !input.arrow.busy()
                && world.get(extrude).is_some_and(|e| !sketches::is_cut(e))
                && let Some(cap) = pull::far_cap(world, extrude)
            {
                edge_handles::paint(painter, screen, world, extrude, &cap, &input.edge_handles);
            }
            arrow::paint(painter, screen, world, &input.arrow);
        }
    }
    let Some(plane) = input.drawing_plane(world, editing) else {
        return;
    };
    let line = |a: DVec2, b: DVec2| screen.line(plane.to_world(a), plane.to_world(b));
    let ring = |center: DVec2, radius: f64, stroke: egui::Stroke| {
        let n = 32;
        for i in 0..n {
            let t0 = i as f64 / n as f64 * std::f64::consts::TAU;
            let t1 = (i + 1) as f64 / n as f64 * std::f64::consts::TAU;
            let a = center + DVec2::new(t0.cos(), t0.sin()) * radius;
            let b = center + DVec2::new(t1.cos(), t1.sin()) * radius;
            if let Some(segment) = line(a, b) {
                painter.line_segment(segment, stroke);
            }
        }
    };
    // Drawing anywhere: the face under the mouse, before a shape starts.
    if input.draws_anywhere()
        && !input.drawing()
        && let Some(surface) = &input.surface_hover
    {
        let edge = egui::Stroke::new(1.5, GHOST_COLOR.gamma_multiply(0.7));
        for points in &surface.loops {
            let n = points.len();
            for i in 0..n {
                if let Some(segment) = screen.line(points[i], points[(i + 1) % n]) {
                    painter.line_segment(segment, edge);
                }
            }
        }
        axes(painter, screen, &plane);
    }
    if input.tool == SketchTool::Hole
        && let Some(hover) = input.hover
    {
        ring(
            hover,
            input.hole_diameter / 2.0,
            egui::Stroke::new(2.0, GHOST_COLOR),
        );
    }
    // What's being drawn.
    let ghost = egui::Stroke::new(2.0, GHOST_COLOR);
    if let Some((_, points)) = &input.path {
        let mut preview = points.clone();
        if let Some(hover) = input.hover
            && preview
                .last()
                .is_none_or(|p| p.position.distance(hover) > 1e-6)
        {
            preview.push(PathPoint::corner(hover));
        }
        // The path open, as far as it's drawn: its curve through the
        // points but not back to the first.
        let shape = outline(&Shape::Path(preview.clone()));
        if shape.is_empty() || preview.len() < 3 {
            for w in preview.windows(2) {
                if let Some(segment) = line(w[0].position, w[1].position) {
                    painter.line_segment(segment, ghost);
                }
            }
        } else {
            let n = shape.len();
            for i in 0..n {
                let (a, b) = (shape[i], shape[(i + 1) % n]);
                // The closing stretch faintly: it closes when finished.
                let stroke = if b.distance(preview[0].position) < 1e-9 {
                    egui::Stroke::new(1.0, GHOST_COLOR.gamma_multiply(0.5))
                } else {
                    ghost
                };
                if let Some(segment) = line(a, b) {
                    painter.line_segment(segment, stroke);
                }
            }
        }
        for point in points {
            if let Some(at) = screen.point(plane.to_world(point.position)) {
                painter.circle_filled(at, 4.0, GHOST_COLOR);
            }
            if point.mode == TangentMode::Free {
                for tangent in [point.in_tangent, point.out_tangent] {
                    if let Some(segment) = line(point.position, point.position + tangent) {
                        painter.line_segment(segment, egui::Stroke::new(1.5, HANDLE_COLOR));
                    }
                }
            }
        }
        if let (Some(last), Some(hover)) = (points.last(), input.hover)
            && let Some(at) = screen.point(plane.to_world(hover))
        {
            label(painter, at, units(last.position.distance(hover)));
            // The angle to the line before at its corner, drawn as on
            // a floor plan wall.
            let before = points
                .len()
                .checked_sub(2)
                .map(|i| (points[i].position - last.position).as_vec2());
            let corner = super::angle_arc::Corner {
                corner: last.position.as_vec2(),
                before,
                way: (hover - last.position).as_vec2(),
                sweep: None,
            };
            super::angle_arc::paint(
                painter,
                screen,
                |p, _| plane.to_world(p.as_dvec2()),
                &corner,
                0.0,
                GHOST_COLOR,
            );
        }
    }
    if let (Some(from), Some(to)) = (input.from, input.hover)
        && let Some(shape) = input.dragged_shape(from, to)
    {
        let points = outline(&shape);
        let n = points.len();
        for i in 0..n {
            if let Some(segment) = line(points[i], points[(i + 1) % n]) {
                painter.line_segment(segment, ghost);
            }
        }
        let text = match shape {
            Shape::Rectangle { size, .. } => format!("{} × {}", units(size.x), units(size.y)),
            Shape::Circle { radius, .. } | Shape::Polygon { radius, .. } => {
                format!("R {}", units(radius))
            }
            Shape::Slot { length, .. } => units(length),
            Shape::Path(_) => String::new(),
        };
        if let Some(at) = screen.point(plane.to_world(to)) {
            label(painter, at, text);
        }
    }
    if let Some(hover) = input.hover
        && input.tool != SketchTool::Select
        && let Some(at) = screen.point(plane.to_world(hover))
    {
        painter.circle_stroke(at, 5.0, egui::Stroke::new(1.5, GHOST_COLOR));
    }
    // An arc: its first end to the mouse, then the arc through it.
    if input.tool == SketchTool::Arc
        && let (Some(from), Some(hover)) = (input.from, input.hover)
    {
        match input.arc_end {
            None => {
                if let Some(segment) = line(from, hover) {
                    painter.line_segment(segment, ghost);
                }
                if let Some(at) = screen.point(plane.to_world(hover)) {
                    label(painter, at, units(from.distance(hover)));
                }
            }
            Some(end) => {
                let bulged = bulge(from, end, hover);
                if let Some(points) = arc_points(from, end, bulged) {
                    let shape = outline(&Shape::Path(points));
                    let n = shape.len();
                    for i in 0..n {
                        if let Some(segment) = line(shape[i], shape[(i + 1) % n]) {
                            painter.line_segment(segment, ghost);
                        }
                    }
                } else if let Some(segment) = line(from, end) {
                    painter.line_segment(segment, ghost);
                }
                if let Some(at) = screen.point(plane.to_world(hover)) {
                    label(painter, at, units(bulged.abs()));
                }
            }
        }
    }
    hint(painter, screen, &plane, input);
}

/// The world's guides as the plane sees them: a guide line lying on it
/// (within 0.02 unit) is a line to snap along; one crossing it, and a guide
/// point on it, a mark.
fn add_guide_lines(world: &World, plane: &Plane, guides: &mut Guides) {
    use axcenity_core::guides::GuideShape;
    let up = plane.turn * Vec3::Y;
    let vec3 = |v: axcenity_core::Vector3| Vec3::new(v.x, v.y, v.z);
    for (_, guide) in axcenity_core::guides::guides(world) {
        match guide {
            GuideShape::Point(at) => {
                let at = vec3(at);
                if (at - plane.origin).dot(up).abs() < 0.02 {
                    guides.marks.push(plane.to_plane(at));
                }
            }
            GuideShape::Line { point, direction } => {
                let (point, direction) = (vec3(point), vec3(direction));
                let height = (point - plane.origin).dot(up);
                let climb = direction.dot(up);
                if climb.abs() < 1e-4 {
                    if height.abs() < 0.02 {
                        let a = plane.to_plane(point);
                        let way = plane.to_plane(point + direction) - a;
                        if let Some(way) = way.try_normalize() {
                            guides.lines.push([a, way]);
                        }
                    }
                } else {
                    guides
                        .marks
                        .push(plane.to_plane(point - direction * (height / climb)));
                }
            }
        }
    }
}

/// The closed shape of `sketch` the arrow stands on with no Extrude: the
/// picked one (or the one whose point is picked), else the sketch's only
/// outermost shape.
pub fn picked_shape(
    world: &World,
    sketch: InstanceId,
    selected: Option<InstanceId>,
) -> Option<InstanceId> {
    let shapes: Vec<(InstanceId, Vec<DVec2>)> = outlines(world, sketch)
        .into_iter()
        .filter(|(_, o)| o.len() >= 3)
        .collect();
    let outer: Vec<InstanceId> = shapes
        .iter()
        .filter(|(id, o)| {
            !shapes.iter().any(|(other, around)| {
                other != id && axcenity_mesh_edit::profile::contains(around, o[0])
            })
        })
        .map(|(id, _)| *id)
        .collect();
    sized_profile(world, sketch, selected)
        .filter(|id| shapes.iter().any(|(s, _)| s == id))
        .or_else(|| (outer.len() == 1).then(|| outer[0]))
}

/// The Extrude in `sketch` the panel shows: the selected one, else its
/// first.
pub fn shown_extrude(
    world: &World,
    sketch: InstanceId,
    selected: Option<InstanceId>,
) -> Option<InstanceId> {
    let extrudes: Vec<InstanceId> = world
        .get(sketch)?
        .children()
        .iter()
        .copied()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::Extrude)
        })
        .collect();
    let picked = selected.map(|id| axcenity_core::spline::generator_of(world, id).unwrap_or(id));
    picked
        .filter(|id| extrudes.contains(id))
        .or_else(|| extrudes.first().copied())
}

/// What the point under the mouse snapped to: a mark (green for an
/// endpoint, cyan for a middle, magenta on an edge, a line in the axis's
/// colour along X or Z) and its name, and any size being typed.
fn hint(painter: &egui::Painter, screen: &Screen, plane: &Plane, input: &SketchInput) {
    let hover = input.hover.and_then(|h| screen.point(plane.to_world(h)));
    if let Some(snap) = input.snapped
        && let Some(at) = screen.point(plane.to_world(snap.at))
    {
        let color = match snap.hint {
            Hint::Endpoint => ENDPOINT_COLOR,
            Hint::Midpoint => MIDPOINT_COLOR,
            Hint::OnEdge => EDGE_COLOR,
            Hint::AlongX => AXIS_X,
            Hint::AlongZ => AXIS_Z,
            Hint::OnGuide | Hint::Crossing => super::guide_tool::GUIDE_COLOR,
            Hint::Square | Hint::Parallel | Hint::InLine => TURN_COLOR,
        };
        if let Some(from) = snap.from
            && let Some(segment) = screen.line(plane.to_world(from), plane.to_world(snap.at))
        {
            painter.line_segment(segment, egui::Stroke::new(1.5, color));
        }
        painter.circle_filled(at, 5.0, color);
        painter.circle_stroke(at, 5.0, egui::Stroke::new(1.0, egui::Color32::BLACK));
        let font = egui::FontId::proportional(crate::theme::type_scale::SMALL);
        painter.text(
            at + egui::vec2(10.0, 8.0),
            egui::Align2::LEFT_TOP,
            axcenity_locale::tr(snap.hint.label()),
            font,
            color,
        );
    }
    if input.typing()
        && let Some(at) = hover
    {
        label(
            painter,
            at + egui::vec2(0.0, 40.0),
            format!("{} ⏎", input.typed),
        );
    }
}

/// The closed shapes `outlines` on `plane` filled with `color` (holes left
/// open), so a flat sketch reads as faces rather than loose lines.
fn fill_shapes(
    painter: &egui::Painter,
    screen: &Screen,
    plane: &Plane,
    outlines: Vec<Vec<DVec2>>,
    color: egui::Color32,
) {
    let closed: Vec<Vec<DVec2>> = outlines.into_iter().filter(|o| o.len() >= 3).collect();
    if closed.is_empty() {
        return;
    }
    let (points, triangles) = axcenity_mesh_edit::profile::filled(closed);
    let Some(on_screen) = points
        .iter()
        .map(|&p| screen.point(plane.to_world(p)))
        .collect::<Option<Vec<egui::Pos2>>>()
    else {
        return;
    };
    let mut mesh = egui::Mesh::default();
    for at in on_screen {
        mesh.colored_vertex(at, color);
    }
    for [a, b, c] in triangles {
        mesh.add_triangle(a, b, c);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The flat sketches (shapes with nothing made from them yet) other than
/// the one being edited: their shapes as thin lines, so a face drawn on a
/// surface stays in sight until it's pulled into a solid.
fn flat_sketches(
    painter: &egui::Painter,
    screen: &Screen,
    world: &World,
    editing: Option<InstanceId>,
) {
    let stroke = egui::Stroke::new(1.5, LINE_COLOR.gamma_multiply(0.75));
    for sketch in world.all_below(world.workspace(), |c| c == ClassName::Sketch) {
        if Some(sketch) == editing
            || !pull::is_flat_sketch(world, sketch)
            || axcenity_core::spline::is_generated(world, sketch)
        {
            continue;
        }
        let plane = Plane::of(world, sketch);
        let shapes = outlines(world, sketch);
        fill_shapes(
            painter,
            screen,
            &plane,
            shapes.iter().map(|(_, o)| o.clone()).collect(),
            FILL_COLOR.gamma_multiply(0.6),
        );
        for (_, points) in shapes {
            let n = points.len();
            for i in 0..n {
                let (a, b) = (
                    plane.to_world(points[i]),
                    plane.to_world(points[(i + 1) % n]),
                );
                if let Some(segment) = screen.line(a, b) {
                    painter.line_segment(segment, stroke);
                }
            }
        }
    }
}

/// The sketch being edited: its plane's axes, every shape, its points and
/// handles, and its holes.
fn paint_sketch(
    painter: &egui::Painter,
    screen: &Screen,
    world: &World,
    sketch: InstanceId,
    selection: &[InstanceId],
    grid: f64,
) {
    let plane = Plane::of(world, sketch);
    let shapes = outlines(world, sketch);
    facing::paint_grid(
        painter,
        screen,
        plane,
        facing::grid_bounds(shapes.iter().map(|(_, o)| &o[..])),
        grid,
    );
    axes(painter, screen, &plane);
    // A flat sketch's closed shapes, lightly filled; once a solid is made
    // from them, the solid shows instead.
    if pull::is_flat_sketch(world, sketch) {
        fill_shapes(
            painter,
            screen,
            &plane,
            shapes.iter().map(|(_, o)| o.clone()).collect(),
            FILL_COLOR,
        );
    }
    let line = |a: DVec2, b: DVec2| screen.line(plane.to_world(a), plane.to_world(b));
    for (profile, outline) in shapes {
        let picked = selection.contains(&profile)
            || world
                .get(profile)
                .is_some_and(|p| p.children().iter().any(|c| selection.contains(c)));
        let stroke = if picked {
            egui::Stroke::new(3.0, SELECTED_COLOR)
        } else {
            egui::Stroke::new(2.0, LINE_COLOR)
        };
        let n = outline.len();
        for i in 0..n {
            if let Some(segment) = line(outline[i], outline[(i + 1) % n]) {
                painter.line_segment(segment, stroke);
            }
        }
        if let Some(center) = center_of(world, profile)
            && let Some(at) = screen.point(plane.to_world(center))
        {
            painter.circle_filled(at, 4.0, stroke.color);
        }
        // A path's held stretches: a mark at each one's middle (H, V, its
        // length), so the constraints show where they are.
        let corners: Vec<(InstanceId, DVec2)> = world
            .get(profile)
            .map(|p| p.children().to_vec())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| Some((id, point_of(world, id)?.position)))
            .collect();
        for (k, &(id, from)) in corners.iter().enumerate() {
            let Some(mark) = hold_mark(world, id) else {
                continue;
            };
            let to = corners[(k + 1) % corners.len()].1;
            if let Some(at) = screen.point(plane.to_world((from + to) / 2.0)) {
                label(painter, at + egui::vec2(0.0, 14.0), mark);
            }
        }
        // A path's points, and a Free point's handles.
        for &id in world.get(profile).map(|p| p.children()).unwrap_or_default() {
            let Some(point) = point_of(world, id) else {
                continue;
            };
            let Some(at) = screen.point(plane.to_world(point.position)) else {
                continue;
            };
            if point.mode == TangentMode::Free {
                for tangent in [point.in_tangent, point.out_tangent] {
                    if let Some(end) = screen.point(plane.to_world(point.position + tangent)) {
                        painter.line_segment([at, end], egui::Stroke::new(1.5, HANDLE_COLOR));
                        painter.circle_filled(end, 3.5, HANDLE_COLOR);
                    }
                }
            }
            let chosen = selection.contains(&id);
            painter.circle_filled(at, if chosen { 5.0 } else { 4.0 }, egui::Color32::WHITE);
            painter.circle_stroke(
                at,
                if chosen { 5.0 } else { 4.0 },
                egui::Stroke::new(
                    1.0,
                    if chosen {
                        SELECTED_COLOR
                    } else {
                        egui::Color32::BLACK
                    },
                ),
            );
        }
    }
    // Holes: their rim, a counterbore's or countersink's wider ring, and
    // a cross at the middle.
    let ring = |center: DVec2, radius: f64, stroke: egui::Stroke| {
        let n = 32;
        for i in 0..n {
            let t0 = i as f64 / n as f64 * std::f64::consts::TAU;
            let t1 = (i + 1) as f64 / n as f64 * std::f64::consts::TAU;
            let a = center + DVec2::new(t0.cos(), t0.sin()) * radius;
            let b = center + DVec2::new(t1.cos(), t1.sin()) * radius;
            if let Some(segment) = line(a, b) {
                painter.line_segment(segment, stroke);
            }
        }
    };
    for hole in holes(world, sketch) {
        let chosen = selection.contains(&hole.id);
        let stroke = if chosen {
            egui::Stroke::new(3.0, SELECTED_COLOR)
        } else {
            egui::Stroke::new(2.0, CUT_COLOR)
        };
        ring(hole.position, hole.radius, stroke);
        // Its pattern's copies, fainter: they move with it.
        let faint = egui::Stroke::new(1.0, stroke.color.gamma_multiply(0.6));
        for copy in sketches::hole_copies(world, hole.id) {
            ring(copy, hole.radius, faint);
        }
        if hole.head_radius > hole.radius + 1e-6 {
            ring(
                hole.position,
                hole.head_radius,
                egui::Stroke::new(1.0, stroke.color),
            );
        }
        if let Some(at) = screen.point(plane.to_world(hole.position)) {
            let arm = egui::vec2(5.0, 0.0);
            painter.line_segment([at - arm, at + arm], stroke);
            let up = egui::vec2(0.0, 5.0);
            painter.line_segment([at - up, at + up], stroke);
            if chosen {
                label(painter, at, format!("⌀ {}", units(hole.radius * 2.0)));
            }
        }
    }
}

/// The plane's X (red) and Z (blue) axes at its origin.
fn axes(painter: &egui::Painter, screen: &Screen, plane: &Plane) {
    for (axis, color) in [(DVec2::X, AXIS_X), (DVec2::Y, AXIS_Z)] {
        if let Some(segment) = screen.line(plane.to_world(DVec2::ZERO), plane.to_world(axis * 2.0))
        {
            painter.line_segment(segment, egui::Stroke::new(2.0, color));
        }
    }
}
