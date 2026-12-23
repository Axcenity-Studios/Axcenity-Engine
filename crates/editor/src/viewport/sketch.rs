//! The Sketch tools in the Scene view (sketch modeling).
//!
//! **New Sketch** (the Shape tab's Sketch group) waits for a click: on a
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
//! Points snap to the panel's grid (Shift for none) and to the first point
//! of a path. The app makes each change ([`SketchAction`]) one undo step.

use axcenity_core::spline::TangentMode;
use axcenity_core::{ClassName, InstanceId, World};
use axcenity_mesh_edit::profile::{PathPoint, Shape, outline};
use axcenity_procedural::sketch::{self as sketches, holes, outlines, point_of, shape_of};
use axcenity_render::glam::{DVec2, Quat, Vec3};
use eframe::egui;

use crate::screen::Screen;

/// How near the mouse must be to a point to take it, in points.
pub const POINT_POINTS: f32 = 10.0;
/// How near the mouse must be to a line to pick it, in points.
const LINE_POINTS: f32 = 6.0;
/// A press that moves less than this is a click, in points.
const CLICK_POINTS: f32 = 4.0;

const LINE_COLOR: egui::Color32 = egui::Color32::from_rgb(120, 210, 255);
const SELECTED_COLOR: egui::Color32 = crate::theme::overlay::SELECTED;
const GHOST_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 210, 90);
const HANDLE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 140, 200);
/// Holes, and shapes an Extrude cuts with.
const CUT_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 110, 90);
const AXIS_X: egui::Color32 = egui::Color32::from_rgb(235, 80, 80);
const AXIS_Z: egui::Color32 = egui::Color32::from_rgb(80, 140, 255);

/// The Sketch panel's tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SketchTool {
    Select,
    Line,
    Rectangle,
    Circle,
    Polygon,
    Slot,
    Hole,
}

/// A SketchHole's types, as the panel offers them.
pub const HOLE_TYPES: [&str; 3] = ["Simple", "Counterbore", "Countersink"];

impl SketchTool {
    pub const ALL: [SketchTool; 7] = [
        SketchTool::Select,
        SketchTool::Line,
        SketchTool::Rectangle,
        SketchTool::Circle,
        SketchTool::Polygon,
        SketchTool::Slot,
        SketchTool::Hole,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SketchTool::Select => "Select",
            SketchTool::Line => "Line",
            SketchTool::Rectangle => "Rectangle",
            SketchTool::Circle => "Circle",
            SketchTool::Polygon => "Polygon",
            SketchTool::Slot => "Slot",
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
    Place { origin: Vec3, turn: Quat },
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
    /// A hole drilled at `at` on the sketch.
    AddHole { sketch: InstanceId, at: DVec2 },
    /// A hole dragged here.
    MoveHole { hole: InstanceId, position: DVec2 },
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
    /// The sketch a Line is being drawn on, and its points so far.
    path: Option<(InstanceId, Vec<PathPoint>)>,
    /// Where a shape drag started.
    from: Option<DVec2>,
    drag: Option<Drag>,
    /// The mouse on the plane, snapped, for drawing.
    hover: Option<DVec2>,
    /// The surface the mouse is over while placing a sketch.
    place_hover: Option<(Vec3, Quat)>,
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
            path: None,
            from: None,
            drag: None,
            hover: None,
            place_hover: None,
            pressed: false,
            released: false,
        }
    }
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
        self.drag = None;
    }

    /// Whether a drag was let go since the last call.
    pub fn take_released(&mut self) -> bool {
        std::mem::take(&mut self.released)
    }

    /// Whether a shape is being drawn.
    pub fn drawing(&self) -> bool {
        self.path.is_some() || self.from.is_some()
    }

    fn snap(
        &self,
        plane: &Plane,
        screen: &Screen,
        pointer: egui::Pos2,
        free: bool,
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
        Some(DVec2::new(
            round_to(at.x, self.grid),
            round_to(at.y, self.grid),
        ))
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
                    Some((origin, turn))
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
                        (Vec3::new(snap(at.x), 0.0, snap(at.z)), Quat::IDENTITY)
                    })
                }
            }
        });
        if response.clicked_by(egui::PointerButton::Primary)
            && let Some((origin, turn)) = self.place_hover
        {
            self.placing = false;
            self.place_hover = None;
            return (Some(SketchAction::Place { origin, turn }), true);
        }
        (None, pointer.is_some())
    }

    /// What the mouse does to the Sketch `editing` (or, while placing, to
    /// the scene) this frame, and whether the left button is the sketch
    /// tools' (so nothing else takes it).
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        editing: Option<InstanceId>,
    ) -> (Option<SketchAction>, bool) {
        self.hover = None;
        if self.placing {
            return self.place_input(ui, response, screen, world);
        }
        let Some(sketch) = editing else {
            self.stop();
            return (None, false);
        };
        if self.path.as_ref().is_some_and(|(id, _)| *id != sketch) {
            self.path = None;
        }
        let plane = Plane::of(world, sketch);
        let (pressed, down, pointer, origin, modifiers) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.pointer.press_origin(),
                input.modifiers,
            )
        });
        let over = pointer.filter(|_| response.contains_pointer());
        // Escape drops a shape being drawn; Enter closes a path.
        if self.drawing() {
            let (enter, escape) = ui.input_mut(|input| {
                (
                    input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                )
            });
            if escape {
                self.stop();
                return (None, true);
            }
            if enter {
                return (self.close_path(), true);
            }
        }
        let moved = match (pointer, origin) {
            (Some(pointer), Some(origin)) => pointer.distance(origin) > CLICK_POINTS,
            _ => false,
        };
        if pressed && over.is_some() {
            self.pressed = true;
        }
        let was_pressed = self.pressed;
        if !down {
            self.pressed = false;
        }
        // Alt+left-drag orbits the camera, whatever the tool.
        if modifiers.alt && self.drag.is_none() && !self.drawing() {
            return (None, false);
        }
        self.hover = over.and_then(|p| self.snap(&plane, screen, p, modifiers.shift));
        match self.tool {
            SketchTool::Select => {
                self.select_input(screen, world, sketch, &plane, over, pressed, down)
            }
            SketchTool::Line => {
                if response.double_clicked() {
                    return (self.close_path(), true);
                }
                if pressed && over.is_some() {
                    let Some(at) = self.hover else {
                        return (None, true);
                    };
                    let points = &mut self.path.get_or_insert_with(|| (sketch, Vec::new())).1;
                    if points.len() >= 3 && points[0].position.distance(at) < 1e-9 {
                        return (self.close_path(), true);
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
                    && was_pressed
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
                (None, over.is_some() || was_pressed)
            }
            SketchTool::Rectangle | SketchTool::Circle | SketchTool::Polygon | SketchTool::Slot => {
                if pressed && over.is_some() {
                    self.from = self.hover;
                    return (None, true);
                }
                let Some(from) = self.from else {
                    return (None, over.is_some());
                };
                if down {
                    return (None, true);
                }
                self.from = None;
                let to = self.hover.unwrap_or(from);
                let shape = self.dragged_shape(from, to);
                let Some(shape) = shape.filter(|s| !outline(s).is_empty()) else {
                    return (None, true);
                };
                (Some(SketchAction::AddProfile { sketch, shape }), true)
            }
            SketchTool::Hole => {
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

    /// The path being drawn closed into a profile, if it has three points.
    fn close_path(&mut self) -> Option<SketchAction> {
        let (sketch, points) = self.path.take()?;
        (points.len() >= 3).then_some(SketchAction::AddProfile {
            sketch,
            shape: Shape::Path(points),
        })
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
        if let Some((origin, turn)) = input.place_hover {
            let plane = Plane { origin, turn };
            let square =
                [(-2.0, -2.0), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)].map(|(x, y)| DVec2::new(x, y));
            for i in 0..4 {
                if let Some(segment) = screen.line(
                    plane.to_world(square[i]),
                    plane.to_world(square[(i + 1) % 4]),
                ) {
                    painter.line_segment(segment, egui::Stroke::new(2.0, GHOST_COLOR));
                }
            }
            axes(painter, screen, &plane);
        }
        return;
    }
    let Some(sketch) = editing else {
        return;
    };
    let plane = Plane::of(world, sketch);
    axes(painter, screen, &plane);
    let line = |a: DVec2, b: DVec2| screen.line(plane.to_world(a), plane.to_world(b));
    for (profile, outline) in outlines(world, sketch) {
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
            if picked && let Some(text) = size_text(world, profile) {
                label(painter, at, text);
            }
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

/// A picked profile's sizes, shown by its middle.
fn size_text(world: &World, profile: InstanceId) -> Option<String> {
    Some(match shape_of(world, profile)? {
        Shape::Rectangle { size, .. } => format!("{} × {}", units(size.x), units(size.y)),
        Shape::Circle { radius, .. } => format!("R {}", units(radius)),
        Shape::Polygon { radius, sides, .. } => format!("{sides} sides, R {}", units(radius)),
        Shape::Slot { length, width, .. } => format!("{} × {}", units(length), units(width)),
        Shape::Path(_) => return None,
    })
}
