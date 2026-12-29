//! The Move, Resize (`Scale`) and Rotate tools: handles drawn over the
//! selection, and what dragging one does to every selected part.
//!
//! - **Move**: an arrow along each axis. Dragging one slides the parts
//!   along it. With Global axes the arrows are the world's, from the middle
//!   of the selection; with Local or Last they're the last selected part's
//!   own (see [`MoveAxes`]).
//! - **Resize**: a ball on each face of the last selected part, along its
//!   own axes. Dragging one moves that face of every part (along each
//!   part's own axis), and the opposite face stays where it is, or with
//!   Both directions both faces move.
//! - **Rotate**: a ring around each axis. Dragging one turns the parts
//!   around it, through the pivot (see [`RotatePivot`]). A ring that faces
//!   the camera follows the mouse round: the part turns as far as the mouse
//!   has gone around the ring's middle, whatever path it took. A ring seen
//!   nearly edge-on can't say where around it the mouse is, so it turns by
//!   how far the mouse moves along it, at a steady [`TURN_PER_POINT`].
//!   Holding Shift turns at a quarter of the speed.
//! - **Transform**: all three at once, like Studio's: the rings, the Resize
//!   balls, and Move arrows reaching out past the rings.
//!
//! With snapping on, moves and size changes go in steps of `Snap::move_step`
//! units and turns in steps of `Snap::rotate_step` degrees, counted from
//! where the drag started (like Studio), so a part off the grid stays off it.
//! With Surfaces on, a move or resize that comes near a face of a part in
//! its way lands flush with it instead; with Collisions on, parts stop at
//! solid parts instead of going into them (see `snapping.rs`).
//!
//! The handles keep the same size on screen however far away the part is.
//! Everything here is plain math on rays and points, so tests can drive a
//! drag without a window; `viewport.rs` feeds it the mouse as a [`Pointer`].

use axcenity_core::{CFrame, ClassName, Instance, InstanceId, Value, Vector3, World};
use axcenity_locale::tr;
use axcenity_render::glam::{Quat, Vec3};
use axcenity_scene::{Ray, orientation_from_rotation, rotation_from_orientation};
use eframe::egui;

use crate::screen::Screen;
use crate::snapping::points::{self, DragKind, DragReport, Freedom, Sites, SnapPoint};
use crate::snapping::{self, Obb, Obstacle, edges};

/// The smallest a part can be on any axis. Zero would
/// leave nothing to see or click. The Scale tool stops here too.
pub const MIN_SIZE: f32 = 0.001;
/// How long the Move arrows and how big the Rotate rings are, in points.
const HANDLE_POINTS: f32 = 90.0;
/// How far the Scale balls sit out from the part's faces, in points.
const SCALE_HANDLE_POINTS: f32 = 35.0;
/// How close (in points) the mouse must be to a handle to grab it.
const GRAB_POINTS: f32 = 8.0;
/// Handles shorter than this on screen point almost straight at the camera,
/// where dragging along them can't work, so they're hidden.
const MIN_VISIBLE_POINTS: f32 = 12.0;
/// The Rotate rings are drawn as this many straight pieces.
const RING_PIECES: usize = 64;
const ARROW_LENGTH: f32 = 14.0;
const ARROW_HALF_WIDTH: f32 = 6.0;
const BALL_RADIUS: f32 = 6.0;
const LINE_WIDTH: f32 = 3.0;
/// The handle under the mouse, or being dragged.
const HIGHLIGHT: egui::Color32 = crate::theme::overlay::HOVER;
/// Rays this close to parallel with a handle's line can't say where along
/// it the mouse is.
const PARALLEL: f32 = 1e-3;
/// How far (radians) a ring turns for each point the mouse moves along it:
/// one ring radius of travel turns one radian, so on a ring facing the
/// camera the mouse keeps up with the ring.
pub const TURN_PER_POINT: f32 = 1.0 / HANDLE_POINTS;
/// Holding Shift turns at this much of the speed.
pub const FINE_TURN: f32 = 0.25;
/// A ring follows the mouse round when the camera looks along its axis by
/// at least this much (the cosine of the angle between them): below it the
/// ring is too thin an ellipse to say where around it the mouse is.
const FOLLOW_MIN_FACING: f32 = 0.3;
/// How far from a ring's middle the mouse must be, as a share of its
/// radius, for its angle to count: right by the middle, a tiny movement
/// would swing the angle right round.
const FOLLOW_DEAD_ZONE: f32 = 0.12;
/// With the Transform tool, how far the Move arrows reach, as a share of
/// [`HANDLE_POINTS`]: they start at the rings and end out past them.
const TRANSFORM_ARROW_REACH: f32 = 1.4;
/// With Collisions, how far apart (radians, about 2°) the angles a turn
/// checks on its way are.
const TURN_CHECK_STEP: f32 = 0.035;

/// The tool picked in the toolbar. Select only selects; Move, Resize
/// (`Scale`), Rotate and Transform (all three) also show handles on the
/// selection, and the others
/// (modelled on F3X Building Tools) show an options panel in the viewport
/// that acts on every selected part (see `build_tools.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tool {
    #[default]
    Select,
    Move,
    Scale,
    Rotate,
    /// Move, Resize and Rotate's handles together, like Studio's Transform.
    Transform,
    Paint,
    Material,
    Lighting,
    /// Places copies of a part at an angle, like Archimedes (`angular.rs`).
    Angular,
}

impl Tool {
    /// Select, Move, Resize, Rotate and Transform: the tools on the Create tab.
    pub const TRANSFORM: [Tool; 5] = [
        Tool::Select,
        Tool::Move,
        Tool::Scale,
        Tool::Rotate,
        Tool::Transform,
    ];

    /// Paint through Angular: the tools on the Shape tab.
    pub const BUILD: [Tool; 4] = [Tool::Paint, Tool::Material, Tool::Lighting, Tool::Angular];

    pub const ALL: [Tool; 9] = [
        Tool::Select,
        Tool::Move,
        Tool::Scale,
        Tool::Rotate,
        Tool::Transform,
        Tool::Paint,
        Tool::Material,
        Tool::Lighting,
        Tool::Angular,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => tr("Select"),
            Tool::Move => tr("Move"),
            Tool::Scale => tr("Resize"),
            Tool::Rotate => tr("Rotate"),
            Tool::Transform => tr("Transform"),
            Tool::Paint => tr("Paint"),
            Tool::Material => tr("Material"),
            Tool::Lighting => tr("Lighting"),
            Tool::Angular => tr("Angular"),
        }
    }

    const _TOOLS_SPLIT: () = assert!(Self::TRANSFORM.len() + Self::BUILD.len() == Self::ALL.len());

    /// The single key that picks the tool, pressed on its own while
    /// editing (not typing, not during Play), from the shortcut table.
    /// Escape goes back to Select too (see `EditorApp::shortcuts`).
    pub fn key(self) -> Option<egui::Key> {
        crate::shortcuts::Action::Tool(self)
            .keys()
            .first()
            .map(|chord| chord.logical_key)
    }

    /// True for the tools with handles to drag.
    pub fn has_handles(self) -> bool {
        matches!(
            self,
            Tool::Move | Tool::Scale | Tool::Rotate | Tool::Transform
        )
    }
}

/// The snapping settings in the toolbar. Scale uses the move step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub move_on: bool,
    /// In units.
    pub move_step: f32,
    pub rotate_on: bool,
    /// In degrees.
    pub rotate_step: f32,
    /// Moves and resizes land flush with (or in line with) the faces of
    /// parts near them.
    pub surfaces: bool,
    /// Moved, resized and turned parts stop at solid parts instead of
    /// going into them.
    pub collisions: bool,
    /// When a drag ends, the parts it moved are welded to the parts
    /// they're left touching.
    pub join: bool,
    /// Markers show on the parts around a move, and its corners, edge and
    /// face middles and Attachments click to theirs.
    pub points: bool,
    /// Moved parts line their faces and middles up with those of the parts
    /// beside them, not only the ones in their way (see `snapping::edges`).
    pub edges: bool,
}

impl Default for Snap {
    /// Studio's defaults: 1 unit and 15 degrees, both on, and parts snap
    /// to each other's faces; Collisions and Join Surfaces start off.
    fn default() -> Self {
        Self {
            move_on: true,
            move_step: 1.0,
            rotate_on: true,
            rotate_step: 15.0,
            surfaces: true,
            collisions: false,
            join: false,
            points: true,
            edges: true,
        }
    }
}

impl Snap {
    /// The smallest steps the toolbar allows, so a step of 0 can't freeze a drag.
    pub const MIN_MOVE_STEP: f32 = MIN_SIZE;
    pub const MIN_ROTATE_STEP: f32 = 0.1;

    /// Snapping turned the other way for both moves and turns, as holding
    /// Ctrl does while posing; the steps stay as they are.
    pub fn flipped(self) -> Self {
        Self {
            move_on: !self.move_on,
            rotate_on: !self.rotate_on,
            ..self
        }
    }

    /// No snapping at all while Ctrl is held during a viewport move: the
    /// grid steps, Surfaces, Edges and Snap Points let go, so a part goes
    /// exactly where the mouse takes it. Collisions still stop it, and
    /// Join Surfaces still welds where it's let go.
    pub fn free(self) -> Self {
        Self {
            move_on: false,
            rotate_on: false,
            surfaces: false,
            points: false,
            edges: false,
            ..self
        }
    }

    /// `distance` rounded to the move step, if move snapping is on.
    pub fn grid_step(&self) -> f32 {
        if self.move_on { self.move_step } else { 1.0 }
    }

    pub fn units(&self, distance: f32) -> f32 {
        snap(distance, self.move_on, self.move_step)
    }

    fn degrees(&self, angle: f32) -> f32 {
        snap(angle, self.rotate_on, self.rotate_step)
    }
}

/// `value` rounded to the nearest whole number of `step`s, if snapping is on.
fn snap(value: f32, on: bool, step: f32) -> f32 {
    if on && step > 0.0 {
        (value / step).round() * step
    } else {
        value
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    fn vector(self) -> Vec3 {
        match self {
            Axis::X => Vec3::X,
            Axis::Y => Vec3::Y,
            Axis::Z => Vec3::Z,
        }
    }

    /// Where this axis is in a `Vec3`, so `size[axis.index()]` is its size.
    fn index(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }

    /// Red, green and blue for X, Y and Z, as in most 3D tools.
    fn color(self) -> egui::Color32 {
        match self {
            Axis::X => crate::theme::overlay::AXIS_X,
            Axis::Y => crate::theme::overlay::AXIS_Y,
            Axis::Z => crate::theme::overlay::AXIS_Z,
        }
    }

    /// Two directions across a ring around this axis, a quarter turn apart,
    /// so that turning from the first toward the second is a positive turn
    /// around the axis (the right-hand rule).
    fn ring_directions(self) -> (Vec3, Vec3) {
        match self {
            Axis::X => (Vec3::Y, Vec3::Z),
            Axis::Y => (Vec3::Z, Vec3::X),
            Axis::Z => (Vec3::X, Vec3::Y),
        }
    }
}

/// Which face a Scale handle sits on: the axis's positive or negative side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Plus,
    Minus,
}

impl Side {
    fn sign(self) -> f32 {
        match self {
            Side::Plus => 1.0,
            Side::Minus => -1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Move(Axis),
    Scale(Axis, Side),
    /// Uniform (all-axis) scale handle at the center of the selection.
    ScaleUniform,
    Rotate(Axis),
}

impl Handle {
    fn color(self) -> egui::Color32 {
        match self {
            Handle::Move(axis) | Handle::Scale(axis, _) | Handle::Rotate(axis) => axis.color(),
            Handle::ScaleUniform => egui::Color32::from_rgb(235, 240, 248),
        }
    }

    /// What a number typed while this handle is dragged means (see
    /// [`Drag::exact`]).
    pub fn measure(self) -> Measure {
        match self {
            Handle::Move(_) => Measure::Distance,
            Handle::Scale(..) => Measure::Size,
            Handle::ScaleUniform => Measure::Scale,
            Handle::Rotate(_) => Measure::Angle,
        }
    }
}

/// What a typed number means for a drag: how far to move (units, the way
/// it was dragged), the new size along the pulled axis (units), how many
/// times bigger, or how far to turn (degrees, the way it was turned).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    Distance,
    Size,
    Scale,
    Angle,
}

/// Where a part is, how it's turned and how big it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub rotation: Quat,
    pub size: Vec3,
}

impl Pose {
    /// The pose of a Part, or `None` for anything without a position,
    /// orientation and size.
    pub fn of(instance: &Instance) -> Option<Pose> {
        let vector = |name| instance.property(name).and_then(Value::as_vector3);
        Some(Pose {
            position: to_vec3(vector("Position")?),
            rotation: rotation_from_orientation(vector("Orientation")?),
            size: to_vec3(vector("Size")?),
        })
    }
}

fn to_vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn to_value(v: Vec3) -> Value {
    Value::Vector3(Vector3::new(v.x, v.y, v.z))
}

/// A handle as it shows in the viewport.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub handle: Handle,
    /// Where the handles it's one of are (see [`handle_frame`]): a drag
    /// that grabs it starts from here.
    pub frame: Pose,
    lines: Vec<[egui::Pos2; 2]>,
    end: End,
}

impl Shape {
    /// The pieces of line the handle is drawn with.
    #[cfg(any(test, feature = "test-support"))]
    pub fn lines(&self) -> &[[egui::Pos2; 2]] {
        &self.lines
    }

    /// Where a press takes the handle: its end, or the middle of its line.
    #[cfg(any(test, feature = "test-support"))]
    pub fn grab_point(&self) -> Option<egui::Pos2> {
        match self.end {
            End::Arrow { tip, toward } => Some(tip + toward * (ARROW_LENGTH / 2.0)),
            End::Ball(at) | End::Cube(at) => Some(at),
            End::None => {
                let [a, b] = *self.lines.get(self.lines.len() / 2)?;
                Some(a + (b - a) / 2.0)
            }
        }
    }

    /// How far `point` is from the handle as it's drawn (its line and
    /// its end), in points: what's set beside the handles keeps clear of
    /// them by this.
    pub fn distance_to(&self, point: egui::Pos2) -> f32 {
        distance_to_shape(self, point)
    }
}

/// What's drawn at the end of a handle's line.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    /// An arrowhead at `tip`, pointing `toward` (one point long).
    Arrow {
        tip: egui::Pos2,
        toward: egui::Vec2,
    },
    Ball(egui::Pos2),
    /// Centered square handle for uniform all-axis scaling.
    Cube(egui::Pos2),
    None,
}

/// Which way the Move handles point, as in F3X: the world's axes (from the
/// middle of the selection), or the last selected part's own axes, with
/// each part moving along its own axes (Local) or all along the last
/// part's (Last).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MoveAxes {
    #[default]
    Global,
    Local,
    Last,
}

/// Whether dragging a Resize handle moves one face (Normal) or both
/// opposite faces, keeping the center (Both), as in F3X.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResizeDirections {
    #[default]
    Normal,
    Both,
}

/// What the Rotate tool turns parts around, as in F3X: the middle of the
/// selection on the world's axes (Center), each part's own center and axes
/// (Local), or the last selected part's center and axes (Last).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RotatePivot {
    #[default]
    Center,
    Local,
    Last,
}

/// The tool options that change what the handles do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modes {
    pub axes: MoveAxes,
    pub directions: ResizeDirections,
    pub pivot: RotatePivot,
}

/// The custom `PivotOffset` on `instance`, or `None` when it is at the
/// default identity pivot.
pub fn pivot_offset_of(instance: &Instance) -> Option<(Vec3, Quat)> {
    let Some(Value::CFrame(cf)) = instance.property("PivotOffset") else {
        return None;
    };
    if cf.is_identity() {
        return None;
    }
    let rotation = Quat::from_array(cf.rotation);
    let rotation = if rotation.length_squared() > 1e-8 {
        rotation.normalize()
    } else {
        Quat::IDENTITY
    };
    Some((to_vec3(cf.position), rotation))
}

/// The world-space pivot pose of a BasePart (`Position` and `Orientation`
/// followed by `PivotOffset`), or `None` for anything without a part pose.
pub fn part_world_pivot(instance: &Instance) -> Option<Pose> {
    let pose = Pose::of(instance)?;
    let Some((offset_pos, offset_rot)) = pivot_offset_of(instance) else {
        return Some(pose);
    };
    Some(Pose {
        position: pose.position + pose.rotation * offset_pos,
        rotation: (pose.rotation * offset_rot).normalize(),
        size: pose.size,
    })
}

/// The world-aligned bounding-box middle of the visible parts inside
/// `model` (skipping parts kept inside a union or grouped mesh).
pub fn model_bbox_center(world: &World, model: InstanceId) -> Option<Vec3> {
    let poses: Vec<Pose> = world
        .descendants(model)
        .into_iter()
        .filter(|&id| !axcenity_core::csg::out_of_world(world, id))
        .filter_map(|id| world.get(id).and_then(Pose::of))
        .collect();
    (!poses.is_empty()).then(|| middle_of(&poses))
}

/// The world-space pivot pose of a `Model`: its bounding-box middle shifted
/// and rotated by its `PivotOffset`.
pub fn model_world_pivot(world: &World, model: InstanceId) -> Option<Pose> {
    let instance = world.get(model)?;
    if instance.class() != ClassName::Model {
        return None;
    }
    let center = model_bbox_center(world, model)?;
    let (offset_pos, offset_rot) =
        pivot_offset_of(instance).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
    Some(Pose {
        position: center + offset_pos,
        rotation: offset_rot,
        size: Vec3::ONE,
    })
}

/// Converts a world-space pivot `world_pivot` back into a Part's local
/// `PivotOffset` CFrame.
pub fn world_pivot_to_part_offset(part: Pose, world_pivot: Pose) -> CFrame {
    let inv = part.rotation.inverse();
    let local_pos = inv * (world_pivot.position - part.position);
    let local_rot = (inv * world_pivot.rotation).normalize();
    tidy_cframe(local_pos, local_rot)
}

/// Converts a world-space pivot `world_pivot` back into a Model's
/// `PivotOffset` CFrame (relative to its bounding-box center).
pub fn world_pivot_to_model_offset(bbox_center: Vec3, world_pivot: Pose) -> CFrame {
    tidy_cframe(
        world_pivot.position - bbox_center,
        world_pivot.rotation.normalize(),
    )
}

fn tidy_cframe(position: Vec3, rotation: Quat) -> CFrame {
    let tidy = |v: f32| {
        let rounded = (v * 1000.0).round() / 1000.0;
        if rounded.abs() < 1e-5 { 0.0 } else { rounded }
    };
    let rotation = if rotation.w < 0.0 {
        -rotation
    } else {
        rotation
    };
    let cf = CFrame {
        position: Vector3::new(tidy(position.x), tidy(position.y), tidy(position.z)),
        rotation: rotation.normalize().to_array(),
    };
    if cf.is_identity() {
        CFrame::IDENTITY
    } else {
        cf
    }
}

/// Where `tool`'s handles go for the selected parts `poses`, placing them at
/// `custom_pivot` when one is active (a single selected Part or Model with a
/// custom `PivotOffset`).
pub fn handle_frame_with_pivot(
    tool: Tool,
    modes: Modes,
    poses: &[Pose],
    custom_pivot: Option<Pose>,
) -> Option<Pose> {
    let Some(pivot) = custom_pivot else {
        return handle_frame(tool, modes, poses);
    };
    let last = *poses.last()?;
    Some(match tool {
        Tool::Move | Tool::Transform | Tool::Rotate => Pose {
            position: pivot.position,
            rotation: pivot.rotation,
            size: last.size,
        },
        Tool::Scale => last,
        _ => last,
    })
}

/// The handles `tool` shows for `poses`, respecting `custom_pivot` when set.
pub fn shapes_for_pivot(
    tool: Tool,
    modes: Modes,
    poses: &[Pose],
    custom_pivot: Option<Pose>,
    screen: &Screen,
) -> Vec<Shape> {
    if custom_pivot.is_none() {
        return shapes_for(tool, modes, poses, screen);
    }
    if tool == Tool::Transform {
        return [Tool::Rotate, Tool::Scale, Tool::Transform]
            .into_iter()
            .filter_map(|sub| {
                Some((
                    sub,
                    handle_frame_with_pivot(sub, modes, poses, custom_pivot)?,
                ))
            })
            .flat_map(|(sub, frame)| handles_of(sub, frame, screen))
            .collect();
    }
    handle_frame_with_pivot(tool, modes, poses, custom_pivot)
        .map_or_else(Vec::new, |frame| shapes(tool, frame, screen))
}

/// The Edit Pivot gizmo's handles: Move arrows and Rotate rings around
/// `pivot`, with no Resize balls.
pub fn pivot_shapes(pivot: Pose, screen: &Screen) -> Vec<Shape> {
    [Tool::Rotate, Tool::Transform]
        .into_iter()
        .flat_map(|tool| handles_of(tool, pivot, screen))
        .collect()
}

/// Paints the pivot indicator (a ringed dot with small
/// local X/Y/Z axis ticks) at `pivot`.
pub fn paint_pivot_indicator(painter: &egui::Painter, screen: &Screen, pivot: Pose, editing: bool) {
    let Some(center) = screen.point(pivot.position) else {
        return;
    };
    let tick_points = if editing { 18.0 } else { 12.0 };
    let tick_studs = screen.studs_per_point(pivot.position) * tick_points;
    let width = if editing { 2.0 } else { 1.5 };
    for axis in Axis::ALL {
        let dir = pivot.rotation * axis.vector();
        if let Some(line) = screen.line(pivot.position, pivot.position + dir * tick_studs) {
            painter.line_segment(line, egui::Stroke::new(width, axis.color()));
        }
    }
    let radius = if editing { 6.0 } else { 4.5 };
    let fill = if editing {
        crate::theme::overlay::HOVER
    } else {
        egui::Color32::WHITE
    };
    painter.circle_filled(
        center,
        radius + 1.5,
        egui::Color32::from_rgba_unmultiplied(15, 18, 24, 220),
    );
    painter.circle_filled(center, radius, fill);
    painter.circle_stroke(
        center,
        radius + 1.5,
        egui::Stroke::new(
            1.2,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 190),
        ),
    );
}

/// Where `tool`'s handles go for the selected parts `poses` (the last one
/// is the last selected): a center and the axes they follow, with the last
/// part's size for the Resize balls. Transform's handles each go where
/// their own tool's would (see [`transform_shapes`]); this is its arrows'.
pub fn handle_frame(tool: Tool, modes: Modes, poses: &[Pose]) -> Option<Pose> {
    let last = *poses.last()?;
    let middle = || Pose {
        position: middle_of(poses),
        rotation: Quat::IDENTITY,
        size: last.size,
    };
    Some(match tool {
        Tool::Move | Tool::Transform if modes.axes == MoveAxes::Global => middle(),
        Tool::Rotate if modes.pivot == RotatePivot::Center => middle(),
        _ => last,
    })
}

/// The middle of the world-aligned box around the parts at `poses`.
pub fn middle_of(poses: &[Pose]) -> Vec3 {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for pose in poses {
        let half = pose.size / 2.0;
        let reach = [Vec3::X, Vec3::Y, Vec3::Z]
            .map(|axis| pose.rotation * axis)
            .iter()
            .zip([half.x, half.y, half.z])
            .fold(Vec3::ZERO, |sum, (edge, half)| sum + edge.abs() * half);
        min = min.min(pose.position - reach);
        max = max.max(pose.position + reach);
    }
    (min + max) / 2.0
}

/// The handles `tool` shows for the selected parts `poses` (the last one
/// is the last selected) with `modes`, as seen through `screen`. Each of
/// Transform's goes where its own tool's would.
pub fn shapes_for(tool: Tool, modes: Modes, poses: &[Pose], screen: &Screen) -> Vec<Shape> {
    if tool == Tool::Transform {
        return transform_shapes(modes, poses, screen);
    }
    handle_frame(tool, modes, poses).map_or_else(Vec::new, |frame| shapes(tool, frame, screen))
}

/// The Transform tool's handles: Resize's balls and Rotate's rings, each
/// where their own tool puts them, and Move's arrows out past the rings.
pub fn transform_shapes(modes: Modes, poses: &[Pose], screen: &Screen) -> Vec<Shape> {
    [Tool::Rotate, Tool::Scale, Tool::Transform]
        .into_iter()
        .filter_map(|tool| Some((tool, handle_frame(tool, modes, poses)?)))
        .flat_map(|(tool, frame)| handles_of(tool, frame, screen))
        .collect()
}

/// Where the handles `handle` is one of are, among `shapes`.
pub fn frame_of(shapes: &[Shape], handle: Handle) -> Option<Pose> {
    shapes
        .iter()
        .find(|shape| shape.handle == handle)
        .map(|shape| shape.frame)
}

/// The handles `tool` shows around `pose` (from [`handle_frame`]), as seen
/// through `screen`. Transform shows all three tools' around it.
pub fn shapes(tool: Tool, pose: Pose, screen: &Screen) -> Vec<Shape> {
    if tool == Tool::Transform {
        return [Tool::Rotate, Tool::Scale, Tool::Transform]
            .into_iter()
            .flat_map(|tool| handles_of(tool, pose, screen))
            .collect();
    }
    handles_of(tool, pose, screen)
}

/// `tool`'s handles around `pose`; for Transform, only its arrows.
fn handles_of(tool: Tool, pose: Pose, screen: &Screen) -> Vec<Shape> {
    let length = screen.studs_per_point(pose.position) * HANDLE_POINTS;
    let center = pose.position;
    let mut shapes = Vec::new();
    match tool {
        Tool::Move | Tool::Transform => {
            // Transform's arrows start at the rings, so they don't run
            // through the Resize balls inside them.
            let (from, to) = if tool == Tool::Transform {
                (1.0, TRANSFORM_ARROW_REACH)
            } else {
                (0.0, 1.0)
            };
            for axis in Axis::ALL {
                let direction = pose.rotation * axis.vector();
                let Some(whole) = screen.line(center, center + direction * length * to) else {
                    continue;
                };
                if (whole[1] - whole[0]).length() < MIN_VISIBLE_POINTS {
                    continue;
                }
                let Some(line) = screen.line(
                    center + direction * length * from,
                    center + direction * length * to,
                ) else {
                    continue;
                };
                shapes.push(Shape {
                    handle: Handle::Move(axis),
                    frame: pose,
                    lines: vec![line],
                    end: End::Arrow {
                        tip: line[1],
                        toward: (whole[1] - whole[0]).normalized(),
                    },
                });
            }
        }
        Tool::Scale => {
            let out = screen.studs_per_point(center) * SCALE_HANDLE_POINTS;
            for axis in Axis::ALL {
                for side in [Side::Plus, Side::Minus] {
                    let (_, direction) = handle_line(Handle::Scale(axis, side), pose);
                    let face = center + direction * pose.size[axis.index()] / 2.0;
                    let Some(line) = screen.line(face, face + direction * out) else {
                        continue;
                    };
                    if (line[1] - line[0]).length() < MIN_VISIBLE_POINTS / 2.0 {
                        continue;
                    }
                    shapes.push(Shape {
                        handle: Handle::Scale(axis, side),
                        frame: pose,
                        lines: vec![line],
                        end: End::Ball(line[1]),
                    });
                }
            }
            if let Some(mid) = screen.point(center) {
                shapes.push(Shape {
                    handle: Handle::ScaleUniform,
                    frame: pose,
                    lines: Vec::new(),
                    end: End::Cube(mid),
                });
            }
        }
        Tool::Rotate => {
            for axis in Axis::ALL {
                let (across, up) = axis.ring_directions();
                let (across, up) = (pose.rotation * across, pose.rotation * up);
                let point = |i: usize| {
                    let angle = i as f32 / RING_PIECES as f32 * std::f32::consts::TAU;
                    center + (across * angle.cos() + up * angle.sin()) * length
                };
                let lines = (0..RING_PIECES)
                    .filter_map(|i| screen.line(point(i), point(i + 1)))
                    .collect();
                shapes.push(Shape {
                    handle: Handle::Rotate(axis),
                    frame: pose,
                    lines,
                    end: End::None,
                });
            }
        }
        // The other tools have no handles.
        _ => {}
    }
    shapes
}

/// The handle under `pointer`, if it's close enough to grab one. The nearest wins.
pub fn hovered(shapes: &[Shape], pointer: egui::Pos2) -> Option<Handle> {
    shapes
        .iter()
        .map(|shape| (shape.handle, distance_to_shape(shape, pointer)))
        .filter(|&(_, distance)| distance <= GRAB_POINTS)
        // `total_cmp` compares floats (which plain `cmp` can't, because of NaN).
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(handle, _)| handle)
}

fn distance_to_shape(shape: &Shape, pointer: egui::Pos2) -> f32 {
    let to_lines = shape
        .lines
        .iter()
        .map(|&[a, b]| distance_to_segment(pointer, a, b));
    let to_end = match shape.end {
        End::Arrow { tip, toward } => {
            distance_to_segment(pointer, tip, tip + toward * ARROW_LENGTH)
        }
        End::Ball(center) => (pointer.distance(center) - BALL_RADIUS).max(0.0),
        End::Cube(center) => (pointer.distance(center) - (BALL_RADIUS + 1.0)).max(0.0),
        End::None => f32::INFINITY,
    };
    to_lines.fold(to_end, f32::min)
}

fn distance_to_segment(point: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let along = b - a;
    let length_squared = along.length_sq();
    let t = if length_squared == 0.0 {
        0.0
    } else {
        ((point - a).dot(along) / length_squared).clamp(0.0, 1.0)
    };
    point.distance(a + along * t)
}

/// The dark edge round [`paint_outlined`]'s handles.
const HANDLE_EDGE: egui::Color32 = egui::Color32::from_rgba_premultiplied(13, 15, 20, 200);

/// [`paint`] with a dark edge round every handle, so they read on any
/// background: the Sketch view's blue or grey paper, where a blue or green
/// arrow alone would fade into it.
pub fn paint_outlined(painter: &egui::Painter, shapes: &[Shape], highlighted: Option<Handle>) {
    let edge = egui::Stroke::new(LINE_WIDTH + 3.0, HANDLE_EDGE);
    for shape in shapes {
        for &line in &shape.lines {
            painter.line_segment(line, edge);
        }
        match shape.end {
            End::Arrow { tip, toward } => {
                let across = toward.rot90() * ARROW_HALF_WIDTH;
                let points = vec![tip + toward * ARROW_LENGTH, tip + across, tip - across];
                painter.add(egui::Shape::convex_polygon(
                    points,
                    HANDLE_EDGE,
                    egui::Stroke::new(3.0, HANDLE_EDGE),
                ));
            }
            End::Ball(center) => {
                painter.circle_filled(center, BALL_RADIUS + 1.5, HANDLE_EDGE);
            }
            End::Cube(_) | End::None => {}
        }
    }
    paint(painter, shapes, highlighted);
}

/// Draws the handles, with `highlighted` (hovered or being dragged) in yellow.
pub fn paint(painter: &egui::Painter, shapes: &[Shape], highlighted: Option<Handle>) {
    for shape in shapes {
        let color = if highlighted == Some(shape.handle) {
            HIGHLIGHT
        } else {
            shape.handle.color()
        };
        let stroke = egui::Stroke::new(LINE_WIDTH, color);
        for &line in &shape.lines {
            painter.line_segment(line, stroke);
        }
        match shape.end {
            End::Arrow { tip, toward } => {
                let across = toward.rot90() * ARROW_HALF_WIDTH;
                let points = vec![tip + toward * ARROW_LENGTH, tip + across, tip - across];
                painter.add(egui::Shape::convex_polygon(
                    points,
                    color,
                    egui::Stroke::NONE,
                ));
            }
            End::Ball(center) => {
                painter.circle_filled(center, BALL_RADIUS, color);
            }
            End::Cube(center) => {
                let rect = egui::Rect::from_center_size(
                    center,
                    egui::vec2((BALL_RADIUS + 1.0) * 2.0, (BALL_RADIUS + 1.0) * 2.0),
                );
                painter.rect(
                    rect,
                    2.0,
                    color,
                    egui::Stroke::new(1.5, egui::Color32::from_rgba_unmultiplied(15, 18, 24, 220)),
                    egui::StrokeKind::Outside,
                );
            }
            End::None => {}
        }
    }
}

/// How far around a move markers show, as a multiple of the snap reach.
const MARKER_REACH: f32 = 5.0;

/// A handle being dragged.
#[derive(Clone, Debug)]
pub struct Drag {
    pub handle: Handle,
    /// Where the handles were when the drag started (see [`handle_frame`]).
    frame: Pose,
    /// Every part being changed, as it was when the drag started. Every
    /// frame works out the new poses from these, so snapping and rounding
    /// errors never add up.
    parts: Vec<(InstanceId, Pose)>,
    modes: Modes,
    /// Move and Scale: how far along the handle's line the mouse grabbed it.
    grabbed: f32,
    /// Rotate only: the way on screen (one point long) the ring turns
    /// forward where it was grabbed, where the mouse was last frame, and
    /// how far it has turned in all, in radians (which can go past a whole
    /// turn).
    spin: egui::Vec2,
    last_at: egui::Pos2,
    turned: f32,
    /// Rotate only: set when the ring faces the camera enough to follow
    /// the mouse round it.
    follow: Option<Follow>,
    /// The other parts, for Surfaces and Collisions (see [`Drag::among`]).
    obstacles: Vec<Obstacle>,
    /// How far (units) a part is pulled to line up with a face.
    reach: f32,
    /// With Collisions, the last turn (radians) that didn't go into a
    /// solid part: each turn sweeps from here, so it can't pass through one.
    free_turn: f32,
    /// The Attachments around it, as snap points (see [`Drag::among`]).
    sites: Box<Sites>,
    /// Optional custom pivot state (boxed so `Drag` stays compact when no
    /// custom pivot is active).
    pivots: Option<Box<DragPivots>>,
    /// A move's distance and markers, for drawing.
    report: Option<Box<DragReport>>,
    /// Which way a typed amount goes: 1 the way the drag has gone so far
    /// (along the handle, or round the ring), -1 the other way.
    way: f32,
    /// The drag's amount so far, as [`Drag::exact`] takes it.
    amount: f32,
    /// Resize spreads the parts apart rather than growing each one (see
    /// [`Drag::spreading`]).
    spread: bool,
}

#[derive(Clone, Debug, Default)]
struct DragPivots {
    parts: Vec<(Vec3, Quat)>,
    model: Option<(InstanceId, Pose)>,
}

/// A ring drag that follows the mouse round the ring.
#[derive(Clone, Copy, Debug)]
struct Follow {
    /// Where around the ring the mouse was last frame, in radians.
    last_angle: f32,
    /// How close to the ring's middle (units) is too close to count.
    dead_zone: f32,
}

/// The mouse during a drag: the ray it points along, where it is in the
/// viewport, and whether Shift is held for fine turns.
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub ray: Ray,
    pub at: egui::Pos2,
    pub fine: bool,
}

impl Pointer {
    pub fn on(screen: &Screen, at: egui::Pos2, fine: bool) -> Self {
        Self {
            ray: screen.ray(at),
            at,
            fine,
        }
    }
}

/// Move and Resize drags only need the ray.
#[cfg(any(test, feature = "test-support"))]
impl From<Ray> for Pointer {
    fn from(ray: Ray) -> Self {
        Self {
            ray,
            at: egui::Pos2::ZERO,
            fine: false,
        }
    }
}

/// New property values for each part a drag changes.
pub type PartValues = Vec<(InstanceId, Vec<(&'static str, Value)>)>;

impl Drag {
    /// Starts dragging the Move or Resize `handle` of one `part` (at
    /// `start`) where `ray` points, with world axes. `None` if the ray runs
    /// alongside the handle and can't grab it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn start(handle: Handle, part: InstanceId, start: Pose, ray: Ray) -> Option<Drag> {
        assert!(!matches!(handle, Handle::Rotate(_)), "rings use `turn`");
        // Resize handles follow the part's own axes; the others the world's.
        let frame = match handle {
            Handle::Scale(..) => start,
            _ => Pose {
                rotation: Quat::IDENTITY,
                ..start
            },
        };
        Self::begin(
            handle,
            frame,
            vec![(part, start)],
            Modes::default(),
            ray,
            None,
        )
    }

    /// Starts dragging the Rotate `handle` of one `part` (at `start`),
    /// grabbed at `at` in `screen`, with world axes.
    #[cfg(any(test, feature = "test-support"))]
    pub fn turn(
        handle: Handle,
        part: InstanceId,
        start: Pose,
        screen: &Screen,
        at: egui::Pos2,
    ) -> Option<Drag> {
        let frame = Pose {
            rotation: Quat::IDENTITY,
            ..start
        };
        Self::start_many(
            handle,
            frame,
            vec![(part, start)],
            Modes::default(),
            screen,
            at,
        )
    }

    /// Starts dragging `handle`, placed at `frame`, for every one of
    /// `parts` (the last is the one the handles are on), grabbed at `at`
    /// in `screen`.
    pub fn start_many(
        handle: Handle,
        frame: Pose,
        parts: Vec<(InstanceId, Pose)>,
        modes: Modes,
        screen: &Screen,
        at: egui::Pos2,
    ) -> Option<Drag> {
        let spin = match handle {
            Handle::Rotate(axis) => Some((ring_spin(frame, axis, screen, at), at)),
            Handle::ScaleUniform => Some((egui::Vec2::ZERO, at)),
            _ => None,
        };
        let mut drag = Self::begin(handle, frame, parts, modes, screen.ray(at), spin)?;
        if let Handle::Rotate(axis) = handle {
            drag.follow = ring_follow(frame, axis, screen, at);
        }
        Some(drag)
    }

    fn begin(
        handle: Handle,
        frame: Pose,
        parts: Vec<(InstanceId, Pose)>,
        modes: Modes,
        ray: Ray,
        spin: Option<(egui::Vec2, egui::Pos2)>,
    ) -> Option<Drag> {
        parts.last()?;
        let grabbed = match handle {
            Handle::Move(_) | Handle::Scale(..) => {
                let (origin, direction) = handle_line(handle, frame);
                along_line(origin, direction, ray)?
            }
            Handle::ScaleUniform | Handle::Rotate(_) => 0.0,
        };
        let (spin, last_at) = spin.unwrap_or((egui::Vec2::ZERO, egui::Pos2::ZERO));
        Some(Drag {
            handle,
            frame,
            parts,
            modes,
            grabbed,
            spin,
            last_at,
            turned: 0.0,
            follow: None,
            obstacles: Vec::new(),
            reach: 0.0,
            free_turn: 0.0,
            sites: Box::default(),
            pivots: None,
            report: None,
            way: 1.0,
            amount: 0.0,
            spread: false,
        })
    }

    /// Resize moves the parts apart (or together) along the handle's axis,
    /// from the far side of them all, rather than growing each: for
    /// things that have only a place, such as a Spline's points.
    pub fn spreading(mut self) -> Self {
        self.spread = true;
        self
    }

    /// Sets each part's world-space pivot `(position, rotation)`, aligned
    /// with `parts`, so Local moves and rotations honor each part's custom
    /// `PivotOffset`.
    pub fn with_part_pivots(mut self, pivots: Vec<(Vec3, Quat)>) -> Self {
        self.pivots.get_or_insert_with(Default::default).parts = pivots;
        self
    }

    /// When a single `Model` with a custom `PivotOffset` is being rotated,
    /// keeps the Model's `PivotOffset` pinned to its rotated world pivot.
    pub fn with_model_pivot(mut self, model: InstanceId, pivot: Pose) -> Self {
        self.pivots.get_or_insert_with(Default::default).model = Some((model, pivot));
        self
    }

    /// The drag with the other parts around it (see `snapping::obstacles`),
    /// for Surfaces and Collisions, pulling faces into line from up to
    /// `reach` units away.
    pub fn among(mut self, obstacles: Vec<Obstacle>, reach: f32) -> Self {
        self.obstacles = obstacles;
        self.reach = reach;
        self
    }

    /// The drag with the Attachments it can click to (see `points::sites`).
    pub fn with_sites(mut self, sites: Sites) -> Self {
        self.sites = Box::new(sites);
        self
    }

    /// Each part being changed and how it started.
    pub fn starts(&self) -> &[(InstanceId, Pose)] {
        &self.parts
    }

    /// How far a Move drag has come and what it can click to, once it's
    /// been updated.
    pub fn report(&self) -> Option<&DragReport> {
        self.report.as_deref()
    }

    /// Clicks a move of `boxes` by `raw` along `direction` to the nearest
    /// snap point in reach. Gives the new distance and the two points.
    fn click_to_point(&self, boxes: &[Obb], direction: Vec3, raw: f32) -> Option<(f32, Vec3)> {
        let by = direction * raw;
        let moved: Vec<Obb> = boxes.iter().map(|obb| obb.moved(by)).collect();
        let own = points::own_points(&moved, &self.sites.own, by);
        let around = points::nearby(&moved, &self.obstacles, &self.sites.others, self.reach);
        let link = points::nearest(&own, &around, Freedom::Along(direction), self.reach)?;
        Some((raw + link.shift.dot(direction), link.to))
    }

    /// Clicks the face of `last` being pulled `raw` units to the nearest
    /// snap point in reach. Gives the new pull and the point.
    fn click_face_to_point(
        &self,
        last: Pose,
        (axis, side): (Axis, Side),
        raw: f32,
    ) -> Option<(f32, Vec3)> {
        let outward = last.rotation * axis.vector() * side.sign();
        let grown = Obb::of(resize(last, axis, side, raw, self.modes));
        let plane = grown.center.dot(outward) + grown.reach(outward);
        let face: Vec<SnapPoint> = grown
            .snap_points()
            .into_iter()
            .filter(|point| (point.at.dot(outward) - plane).abs() < 0.001)
            .collect();
        let around = points::nearby(&[grown], &self.obstacles, &self.sites.others, self.reach);
        let link = points::nearest(&face, &around, Freedom::Along(outward), self.reach)?;
        Some((raw + link.shift.dot(outward), link.to))
    }

    /// Notes how far a Resize drag has pulled its face.
    fn note_resize(
        &mut self,
        (axis, side): (Axis, Side),
        pulled: f32,
        link: Option<Vec3>,
        snap: &Snap,
    ) {
        let Some(&(_, last)) = self.parts.last() else {
            return;
        };
        let outward = last.rotation * axis.vector() * side.sign();
        let face = |pose: Pose| pose.position + outward * pose.size.dot(axis.vector()).abs() / 2.0;
        let grown = resize(last, axis, side, pulled, self.modes);
        let targets = if snap.points {
            let radius = self.reach * MARKER_REACH;
            points::nearby(
                &[Obb::of(grown)],
                &self.obstacles,
                &self.sites.others,
                radius,
            )
        } else {
            Vec::new()
        };
        let (start, moved) = (face(last), face(grown) - face(last));
        let mut report = DragReport::new(start, moved, None, targets, link);
        report.kind = DragKind::Resize {
            pulled: moved.dot(outward),
            outward,
        };
        self.report = Some(Box::new(report));
    }

    /// Notes how far a Rotate drag has turned.
    fn note_turn(&mut self, axis: Axis, radians: f32) {
        let Some(&(_, last)) = self.parts.last() else {
            return;
        };
        let (pivot, rotation) = match self.modes.pivot {
            RotatePivot::Local => self
                .pivots
                .as_deref()
                .and_then(|p| p.parts.last().copied())
                .unwrap_or((last.position, last.rotation)),
            RotatePivot::Center | RotatePivot::Last => (self.frame.position, self.frame.rotation),
        };
        let mut report = DragReport::new(pivot, Vec3::ZERO, None, Vec::new(), None);
        report.kind = DragKind::Turn {
            pivot,
            axis: rotation * axis.vector(),
            from: rotation * axis.ring_directions().0,
            radians,
        };
        self.report = Some(Box::new(report));
    }

    /// Notes how far a Move drag has come, with the markers to show.
    fn note_move(&mut self, way: Vec3, moved: f32, link: Option<Vec3>, snap: &Snap) {
        let Some(&(_, last)) = self.parts.last() else {
            return;
        };
        let by = way * moved;
        let at = Obb::of(last).moved(by);
        let targets = if snap.points {
            // What's near enough to matter: about a hand's width on screen.
            let radius = self.reach * MARKER_REACH;
            points::nearby(&[at], &self.obstacles, &self.sites.others, radius)
        } else {
            Vec::new()
        };
        self.report = Some(Box::new(DragReport::new(
            last.position,
            by,
            Some(&at),
            targets,
            link,
        )));
    }

    /// Each part's box as the drag started.
    fn start_boxes(&self) -> Vec<Obb> {
        self.parts.iter().map(|(_, pose)| Obb::of(*pose)).collect()
    }

    /// A ring drag's forward way on screen, one point long.
    #[cfg(any(test, feature = "test-support"))]
    pub fn spin(&self) -> egui::Vec2 {
        self.spin
    }

    /// The new property values of the part the handles are on, for the
    /// mouse now at `pointer`, or `None` if it can't tell.
    #[cfg(any(test, feature = "test-support"))]
    pub fn update(
        &mut self,
        pointer: impl Into<Pointer>,
        snap: &Snap,
    ) -> Option<Vec<(&'static str, Value)>> {
        let part = self.parts.last()?.0;
        self.update_all(pointer.into(), snap)?
            .into_iter()
            .find(|(id, _)| *id == part)
            .map(|(_, values)| values)
    }

    /// The new property values of every part, for the mouse now at
    /// `pointer`, or `None` if it can't tell (its ray runs alongside a Move
    /// or Resize handle).
    pub fn update_all(&mut self, pointer: Pointer, snap: &Snap) -> Option<PartValues> {
        let ray = pointer.ray;
        let frame = self.frame;
        let modes = self.modes;
        match self.handle {
            Handle::Move(axis) => {
                let (origin, direction) = handle_line(self.handle, frame);
                let raw = along_line(origin, direction, ray)? - self.grabbed;
                let mut moved = snap.units(raw);
                let directions = self.move_ways(axis, direction);
                let boxes = self.start_boxes();
                let mut link = None;
                // Flush faces only when every part goes the same way.
                if snap.surfaces
                    && modes.axes != MoveAxes::Local
                    && let Some(flush) =
                        snapping::flush_moves(&boxes, direction, raw, self.reach, &self.obstacles)
                {
                    moved = flush;
                }
                // The selection's outline lines up with the parts beside
                // it too, as one box (see `snapping::edges`).
                let mut guides = Vec::new();
                let mut lined = Vec::new();
                if snap.edges
                    && modes.axes != MoveAxes::Local
                    && let Some(outline) = edges::group(&boxes)
                    && let Some(found) = edges::align(
                        &outline.moved(direction * raw),
                        Freedom::Along(direction),
                        &self.obstacles,
                        self.reach,
                        self.reach * edges::NEIGHBOURS,
                    )
                {
                    moved = raw + found.shift.dot(direction);
                    guides = found.guides;
                    lined = found.lined;
                }
                // A point beats a face: it's the more exact of the two.
                if snap.points
                    && modes.axes != MoveAxes::Local
                    && let Some((clicked, pair)) = self.click_to_point(&boxes, direction, raw)
                {
                    moved = clicked;
                    link = Some(pair);
                    guides.clear();
                }
                if snap.collisions {
                    let wanted = moved;
                    // As far as the part that's stopped soonest can go.
                    moved = boxes
                        .iter()
                        .zip(&directions)
                        .map(|(obb, &way)| {
                            snapping::limit_travel(&[*obb], way, moved, &self.obstacles)
                        })
                        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                        .unwrap_or(moved);
                    // Stopped short: the two points aren't together.
                    if (moved - wanted).abs() > 1e-4 {
                        link = None;
                        guides.clear();
                    }
                }
                let way = directions.last().copied().unwrap_or(direction);
                self.note_move(way, moved, link, snap);
                if let Some(report) = self.report.as_deref_mut() {
                    report.guides = guides;
                    report.lined = lined;
                }
                self.note_amount(moved);
                Some(self.moved_values(&directions, moved))
            }
            Handle::Scale(axis, side) => {
                let (origin, direction) = handle_line(self.handle, frame);
                let raw = along_line(origin, direction, ray)? - self.grabbed;
                // Holding Shift disables unit snapping for smooth fine-grained scaling.
                let mut pulled = if pointer.fine { raw } else { snap.units(raw) };
                let mut link = None;
                if snap.surfaces
                    && modes.directions == ResizeDirections::Normal
                    && let Some(&(_, last)) = self.parts.last()
                {
                    let outward = last.rotation * axis.vector() * side.sign();
                    if let Some(flush) = snapping::flush_faces(
                        &Obb::of(last),
                        outward,
                        raw,
                        self.reach,
                        &self.obstacles,
                    ) {
                        pulled = flush;
                    }
                }
                // A point beats a face: it's the more exact of the two.
                if snap.points
                    && modes.directions == ResizeDirections::Normal
                    && let Some(&(_, last)) = self.parts.last()
                    && let Some((clicked, point)) =
                        self.click_face_to_point(last, (axis, side), raw)
                {
                    pulled = clicked;
                    link = Some(point);
                }
                // Growing stops where a face meets a solid part; the most
                // it can grow is found by halving.
                if snap.collisions && pulled > 0.0 {
                    let boxes = self.start_boxes();
                    let blocked = |pulled: f32| {
                        let grown: Vec<Obb> = self
                            .resized(axis, side, pulled)
                            .into_iter()
                            .map(|(_, pose)| Obb::of(pose))
                            .collect();
                        snapping::collides(&boxes, &grown, &self.obstacles)
                    };
                    if blocked(pulled) {
                        let (mut free, mut hit) = (0.0, pulled);
                        for _ in 0..16 {
                            let middle = (free + hit) / 2.0;
                            if blocked(middle) {
                                hit = middle;
                            } else {
                                free = middle;
                            }
                        }
                        pulled = free;
                        link = None;
                    }
                }
                self.note_resize((axis, side), pulled, link, snap);
                self.amount = self.size_after(axis, side, pulled);
                Some(self.resize_values(axis, side, pulled))
            }
            Handle::ScaleUniform => {
                let speed = if pointer.fine { FINE_TURN } else { 1.0 };
                let delta = (pointer.at.x - self.last_at.x) - (pointer.at.y - self.last_at.y);
                self.last_at = pointer.at;
                self.turned += delta * speed;
                // Smooth exponential uniform scaling: 160 points doubles/halves size.
                let factor = 2.0_f32.powf(self.turned / 160.0);
                self.amount = factor;
                Some(self.uniform_values(factor))
            }
            Handle::Rotate(axis) => {
                // Only this frame's move counts at this frame's speed, so
                // pressing or letting go of Shift never makes the part jump.
                let speed = if pointer.fine { FINE_TURN } else { 1.0 };
                match &mut self.follow {
                    Some(follow) => {
                        // Off the ring's plane or by its middle, the part
                        // holds still until the mouse is somewhere that counts.
                        if let Some(angle) = ring_angle(frame, axis, ray, follow.dead_zone) {
                            self.turned += shortest_turn(angle - follow.last_angle) * speed;
                            follow.last_angle = angle;
                        }
                    }
                    None => {
                        self.turned +=
                            (pointer.at - self.last_at).dot(self.spin) * TURN_PER_POINT * speed;
                    }
                }
                self.last_at = pointer.at;
                let mut radians = snap.degrees(self.turned.to_degrees()).to_radians();
                // A turn stops at the last angle, on the way from the last
                // free one, that didn't go into a solid part.
                if snap.collisions {
                    let from: Vec<Obb> = self.start_boxes();
                    let blocked = |radians: f32| {
                        let to: Vec<Obb> = self
                            .turned_by(axis, radians)
                            .iter()
                            .map(|(_, _, pose)| Obb::of(*pose))
                            .collect();
                        snapping::collides(&from, &to, &self.obstacles)
                    };
                    let steps =
                        ((radians - self.free_turn).abs() / TURN_CHECK_STEP).ceil() as usize;
                    let mut free = self.free_turn;
                    for step in 1..=steps {
                        let at = self.free_turn
                            + (radians - self.free_turn) * step as f32 / steps as f32;
                        if blocked(at) {
                            break;
                        }
                        free = at;
                    }
                    radians = free;
                    self.free_turn = free;
                }
                self.note_amount(radians.to_degrees());
                Some(self.turn_values(axis, radians))
            }
        }
    }

    /// The new property values of every part for a typed `amount` instead
    /// of the mouse, as [`Handle::measure`] says: units moved the way the
    /// drag went (negative goes back), the last part's new size along the
    /// pulled axis, how many times bigger, or degrees turned the way the
    /// drag went. Exact, so no snapping, and nothing stops it. `None` for
    /// a size or a scale of 0 or less.
    pub fn exact(&mut self, amount: f32) -> Option<PartValues> {
        if !amount.is_finite() {
            return None;
        }
        // Exactly as typed, so no markers or rings to click to.
        let plain = Snap {
            points: false,
            ..Snap::default()
        };
        let frame = self.frame;
        let values = match self.handle {
            Handle::Move(axis) => {
                let (_, direction) = handle_line(self.handle, frame);
                let directions = self.move_ways(axis, direction);
                let moved = amount * self.way;
                let way = directions.last().copied().unwrap_or(direction);
                self.note_move(way, moved, None, &plain);
                self.moved_values(&directions, moved)
            }
            Handle::Scale(axis, side) => {
                if amount <= 0.0 {
                    return None;
                }
                let last = self.parts.last()?.1;
                let change = amount.max(MIN_SIZE) - last.size[axis.index()];
                let pulled = match self.modes.directions {
                    ResizeDirections::Normal => change,
                    ResizeDirections::Both => change / 2.0,
                };
                self.note_resize((axis, side), pulled, None, &plain);
                self.resize_values(axis, side, pulled)
            }
            Handle::ScaleUniform => {
                if amount <= 0.0 {
                    return None;
                }
                self.uniform_values(amount)
            }
            Handle::Rotate(axis) => self.turn_values(axis, (amount * self.way).to_radians()),
        };
        self.amount = amount.abs();
        Some(values)
    }

    /// How far the drag has gone, as [`Drag::exact`] would take it: units
    /// moved, the new size, how many times bigger, or degrees turned.
    pub fn amount(&self) -> f32 {
        self.amount
    }

    /// Notes a move's or a turn's signed `amount`: how far, and which way a
    /// typed one goes.
    fn note_amount(&mut self, amount: f32) {
        self.amount = amount.abs();
        if amount.abs() > 1e-4 {
            self.way = amount.signum();
        }
    }

    /// Each part's own way along the Move handle's `axis` (`direction` in
    /// the world).
    fn move_ways(&self, axis: Axis, direction: Vec3) -> Vec<Vec3> {
        self.parts
            .iter()
            .enumerate()
            .map(|(i, (_, start))| match self.modes.axes {
                MoveAxes::Local => {
                    let rot = self
                        .pivots
                        .as_deref()
                        .and_then(|p| p.parts.get(i))
                        .map_or(start.rotation, |&(_, rot)| rot);
                    rot * axis.vector()
                }
                MoveAxes::Global | MoveAxes::Last => direction,
            })
            .collect()
    }

    /// Every part moved `moved` units along its own way.
    fn moved_values(&self, directions: &[Vec3], moved: f32) -> PartValues {
        self.parts
            .iter()
            .zip(directions)
            .map(|(&(id, start), &way)| {
                let position = start.position + way * moved;
                (id, vec![("Position", to_value(position))])
            })
            .collect()
    }

    /// Every part with the face on `side` of `axis` pulled `pulled` units.
    fn resized(&self, axis: Axis, side: Side, pulled: f32) -> Vec<(InstanceId, Pose)> {
        self.parts
            .iter()
            .map(|&(id, start)| (id, resize(start, axis, side, pulled, self.modes)))
            .collect()
    }

    /// The last part's size along `axis` once pulled `pulled` units.
    fn size_after(&self, axis: Axis, side: Side, pulled: f32) -> f32 {
        self.parts.last().map_or(0.0, |&(_, start)| {
            resize(start, axis, side, pulled, self.modes).size[axis.index()]
        })
    }

    fn resize_values(&self, axis: Axis, side: Side, pulled: f32) -> PartValues {
        if self.spread {
            return self.spread_values(axis, side, pulled);
        }
        self.resized(axis, side, pulled)
            .into_iter()
            .map(|(id, pose)| {
                let values = vec![
                    ("Size", to_value(pose.size)),
                    ("Position", to_value(pose.position)),
                ];
                (id, values)
            })
            .collect()
    }

    /// The parts' places spread along `axis` (the handles' own) so their
    /// span grows by `pulled`, the side away from the handle held still.
    fn spread_values(&self, axis: Axis, side: Side, pulled: f32) -> PartValues {
        let way = self.frame.rotation * axis.vector();
        let along: Vec<f32> = self
            .parts
            .iter()
            .map(|(_, p)| p.position.dot(way))
            .collect();
        let (low, high) = along
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &d| {
                (lo.min(d), hi.max(d))
            });
        let span = high - low;
        let factor = if span > 1e-3 {
            ((span + pulled) / span).max(0.0)
        } else {
            1.0
        };
        let held = match side {
            Side::Plus => low,
            Side::Minus => high,
        };
        self.parts
            .iter()
            .zip(along)
            .map(|(&(id, start), d)| {
                let position = start.position + way * ((d - held) * (factor - 1.0));
                (id, vec![("Position", to_value(position))])
            })
            .collect()
    }

    /// Every part `factor` times its size, spread out from the handles.
    fn uniform_values(&self, factor: f32) -> PartValues {
        let pivot = self.frame.position;
        self.parts
            .iter()
            .map(|&(id, start)| {
                let size = (start.size * factor).max(Vec3::splat(MIN_SIZE));
                let position = pivot + (start.position - pivot) * factor;
                (
                    id,
                    vec![("Size", to_value(size)), ("Position", to_value(position))],
                )
            })
            .collect()
    }

    /// Each part, as it started and turned `radians` round the Rotate
    /// handle's `axis`.
    fn turned_by(&self, axis: Axis, radians: f32) -> Vec<(InstanceId, Pose, Pose)> {
        let frame = self.frame;
        let world_axis = frame.rotation * axis.vector();
        self.parts
            .iter()
            .enumerate()
            .map(|(i, &(id, start))| {
                let (turn, pivot) = match self.modes.pivot {
                    RotatePivot::Local => {
                        let (p_pos, p_rot) = self
                            .pivots
                            .as_deref()
                            .and_then(|p| p.parts.get(i).copied())
                            .unwrap_or((start.position, start.rotation));
                        (Quat::from_axis_angle(p_rot * axis.vector(), radians), p_pos)
                    }
                    RotatePivot::Center | RotatePivot::Last => {
                        (Quat::from_axis_angle(world_axis, radians), frame.position)
                    }
                };
                // `turn * start.rotation` turns the already-turned
                // part further around the axis.
                let pose = Pose {
                    position: pivot + turn * (start.position - pivot),
                    rotation: turn * start.rotation,
                    size: start.size,
                };
                (id, start, pose)
            })
            .collect()
    }

    /// The new values of every part turned `radians` round `axis`, and the
    /// turn noted for drawing.
    fn turn_values(&mut self, axis: Axis, radians: f32) -> PartValues {
        let frame = self.frame;
        let world_axis = frame.rotation * axis.vector();
        let rotated = self.turned_by(axis, radians);
        let mut values: PartValues = rotated
            .iter()
            .map(|&(id, start, pose)| {
                let orientation = orientation_from_rotation(pose.rotation);
                let mut values = vec![("Orientation", Value::Vector3(orientation))];
                if !pose.position.abs_diff_eq(start.position, 1e-5) {
                    values.push(("Position", to_value(pose.position)));
                }
                (id, values)
            })
            .collect();
        if let Some((model_id, start_pivot)) = self.pivots.as_deref().and_then(|p| p.model) {
            let poses_after: Vec<Pose> = rotated.iter().map(|&(_, _, pose)| pose).collect();
            let new_center = middle_of(&poses_after);
            let turn = Quat::from_axis_angle(world_axis, radians);
            let new_pivot = Pose {
                position: frame.position,
                rotation: (turn * start_pivot.rotation).normalize(),
                size: Vec3::ONE,
            };
            let offset = world_pivot_to_model_offset(new_center, new_pivot);
            values.push((model_id, vec![("PivotOffset", Value::CFrame(offset))]));
        }
        self.note_turn(axis, radians);
        values
    }
}

/// Dragging a Part's or Model's pivot handle in Edit Pivot mode: moves or
/// turns only the pivot point (`PivotOffset`) without moving the geometry.
#[derive(Clone, Debug)]
pub struct PivotDrag {
    pub target: InstanceId,
    pub handle: Handle,
    /// Part pose (when `!is_model`), or `(bbox_center, IDENTITY)` when
    /// `is_model`.
    base: Pose,
    is_model: bool,
    start_pivot: Pose,
    drag: Drag,
}

impl PivotDrag {
    pub fn start(
        target: InstanceId,
        handle: Handle,
        world_pivot: Pose,
        base: Pose,
        is_model: bool,
        screen: &Screen,
        at: egui::Pos2,
    ) -> Option<PivotDrag> {
        let modes = Modes {
            axes: MoveAxes::Local,
            directions: ResizeDirections::Normal,
            pivot: RotatePivot::Local,
        };
        let drag = Drag::start_many(
            handle,
            world_pivot,
            vec![(target, world_pivot)],
            modes,
            screen,
            at,
        )?;
        Some(PivotDrag {
            target,
            handle,
            base,
            is_model,
            start_pivot: world_pivot,
            drag,
        })
    }

    pub fn report(&self) -> Option<&DragReport> {
        self.drag.report()
    }

    /// Updates the pivot drag for `pointer` and `snap`, returning the new
    /// world pivot pose and the resulting `PivotOffset` CFrame.
    pub fn update(&mut self, pointer: Pointer, snap: &Snap) -> Option<(Pose, CFrame)> {
        // Edit Pivot uses Move/Rotate snapping without surface/collision body constraints.
        let pivot_snap = Snap {
            surfaces: false,
            collisions: false,
            join: false,
            points: false,
            edges: false,
            ..*snap
        };
        let parts = self.drag.update_all(pointer, &pivot_snap)?;
        let (_, values) = parts.into_iter().next()?;
        let mut world_pivot = self.start_pivot;
        for (name, value) in values {
            match (name, value) {
                ("Position", Value::Vector3(v)) => world_pivot.position = to_vec3(v),
                ("Orientation", Value::Vector3(v)) => {
                    world_pivot.rotation = rotation_from_orientation(v);
                }
                _ => {}
            }
        }
        let offset = if self.is_model {
            world_pivot_to_model_offset(self.base.position, world_pivot)
        } else {
            world_pivot_to_part_offset(self.base, world_pivot)
        };
        Some((world_pivot, offset))
    }
}

/// `start` with its face on `side` of `axis` pulled `pulled` units out
/// (both opposite faces, with Both directions), as a Resize drag does.
fn resize(start: Pose, axis: Axis, side: Side, pulled: f32, modes: Modes) -> Pose {
    let i = axis.index();
    let outward = start.rotation * axis.vector() * side.sign();
    let mut size = start.size;
    let position = match modes.directions {
        ResizeDirections::Normal => {
            size[i] = (start.size[i] + pulled).max(MIN_SIZE);
            // The center moves half as far as the face, so the opposite
            // face stays put.
            start.position + outward * (size[i] - start.size[i]) / 2.0
        }
        ResizeDirections::Both => {
            size[i] = (start.size[i] + pulled * 2.0).max(MIN_SIZE);
            start.position
        }
    };
    Pose {
        position,
        size,
        ..start
    }
}

/// The line a Move or Scale handle drags along: through the part's center,
/// pointing the way the handle points (one unit long).
fn handle_line(handle: Handle, pose: Pose) -> (Vec3, Vec3) {
    let direction = match handle {
        Handle::Move(axis) | Handle::Rotate(axis) => pose.rotation * axis.vector(),
        // Scale handles use the part's own (turned) axes, like `Size` does.
        Handle::Scale(axis, side) => pose.rotation * axis.vector() * side.sign(),
        Handle::ScaleUniform => Vec3::X,
    };
    (pose.position, direction)
}

/// How far along the line (from `origin`, going `direction`, one unit long)
/// is the point closest to `ray`. `None` if the ray is nearly parallel to it.
fn along_line(origin: Vec3, direction: Vec3, ray: Ray) -> Option<f32> {
    // The standard closest-points-of-two-lines formula, with both directions
    // one unit long: solve for where the line between them is at right
    // angles to both.
    let between = origin - ray.origin;
    let cos = direction.dot(ray.direction);
    let denominator = 1.0 - cos * cos;
    if denominator < PARALLEL {
        return None;
    }
    let t = (cos * ray.direction.dot(between) - direction.dot(between)) / denominator;
    t.is_finite().then_some(t)
}

/// Where the ring around `axis` of the handles at `frame` is drawn in
/// `screen`, `angle` (radians) around from its first direction.
#[cfg(any(test, feature = "test-support"))]
pub fn ring_point(screen: &Screen, frame: Pose, axis: Axis, angle: f32) -> egui::Pos2 {
    let length = screen.studs_per_point(frame.position) * HANDLE_POINTS;
    let (across, up) = axis.ring_directions();
    let (across, up) = (frame.rotation * across, frame.rotation * up);
    let point = frame.position + (across * angle.cos() + up * angle.sin()) * length;
    screen.point(point).expect("in front of the camera")
}

/// Where around the ring for `axis` at `frame` the `ray` points, in radians
/// from its first direction, positive the way the ring turns forward. `None`
/// if the ray misses the ring's plane or lands within `dead_zone` units of
/// its middle.
fn ring_angle(frame: Pose, axis: Axis, ray: Ray, dead_zone: f32) -> Option<f32> {
    let normal = frame.rotation * axis.vector();
    let toward = ray.direction.dot(normal);
    if toward.abs() < PARALLEL {
        return None;
    }
    let along = (frame.position - ray.origin).dot(normal) / toward;
    if along <= 0.0 {
        return None;
    }
    let out = ray.at(along) - frame.position;
    let (across, up) = axis.ring_directions();
    let (x, y) = (
        out.dot(frame.rotation * across),
        out.dot(frame.rotation * up),
    );
    (x * x + y * y >= dead_zone * dead_zone).then(|| y.atan2(x))
}

/// `angle` (radians) as the shortest way round: from -π to π.
fn shortest_turn(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

/// How a ring drag grabbed at `at` follows the mouse, or `None` when the
/// ring is too near edge-on to.
fn ring_follow(frame: Pose, axis: Axis, screen: &Screen, at: egui::Pos2) -> Option<Follow> {
    let middle = screen.point(frame.position)?;
    let facing = screen
        .ray(middle)
        .direction
        .dot(frame.rotation * axis.vector());
    if facing.abs() < FOLLOW_MIN_FACING {
        return None;
    }
    let radius = screen.studs_per_point(frame.position) * HANDLE_POINTS;
    let dead_zone = radius * FOLLOW_DEAD_ZONE;
    let last_angle = ring_angle(frame, axis, screen.ray(at), dead_zone)?;
    Some(Follow {
        last_angle,
        dead_zone,
    })
}

/// The way on screen (one point long) that the ring for `axis` around
/// `frame` turns forward at the point of it nearest `at`: along the ring
/// as drawn. Where the ring runs straight at the camera there, it's the
/// way around the ring's middle instead.
fn ring_spin(frame: Pose, axis: Axis, screen: &Screen, at: egui::Pos2) -> egui::Vec2 {
    let center = frame.position;
    let length = screen.studs_per_point(center) * HANDLE_POINTS;
    let (across, up) = axis.ring_directions();
    let (across, up) = (frame.rotation * across, frame.rotation * up);
    let point = |angle: f32| center + (across * angle.cos() + up * angle.sin()) * length;
    let nearest = (0..RING_PIECES * 4)
        .map(|i| i as f32 / (RING_PIECES * 4) as f32 * std::f32::consts::TAU)
        .filter_map(|angle| Some((angle, screen.point(point(angle))?.distance(at))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(angle, _)| angle);
    if let Some(angle) = nearest {
        let ahead = (up * angle.cos() - across * angle.sin()) * length * 0.01;
        let here = point(angle);
        if let (Some(a), Some(b)) = (screen.point(here), screen.point(here + ahead)) {
            let along = b - a;
            if along.length() > 0.05 {
                return along.normalized();
            }
        }
    }
    // Around the middle: anticlockwise on screen when the axis points at
    // the camera (egui's Y runs down).
    let Some(middle) = screen.point(center) else {
        return egui::Vec2::X;
    };
    let out = at - middle;
    if out.length() < 1e-3 {
        return egui::Vec2::X;
    }
    let toward_camera = -screen
        .ray(middle)
        .direction
        .dot(frame.rotation * axis.vector());
    let anticlockwise = egui::vec2(out.y, -out.x).normalized();
    if toward_camera >= 0.0 {
        anticlockwise
    } else {
        -anticlockwise
    }
}

#[cfg(test)]
mod tests;
