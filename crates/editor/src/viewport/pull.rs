//! The Pull tool in the Scene View (`docs/editor/sketches.md`, Pull): the
//! flat face under the mouse lights up; drag it (or click it, move, and
//! click again) to pull it out or push it in along the way it faces, and
//! the face's new place shows with its distance until it's let go. Typing
//! a distance and pressing Enter pulls it exactly that far; after a pull,
//! a typed distance changes that pull. Ctrl leaves the face where it was
//! and makes a new solid from it. A double click pulls a face as far as
//! the last pull went. The app makes the change (`app/pull.rs`).
//!
//! Faces it pulls: the flat faces of a Part (a block's six, a cylinder's
//! two ends, a wedge's bottom, back and sides), a sketch solid's top and
//! bottom and the sides of its rectangles, circles, polygons and straight
//! path edges, a sketch's flat shape that isn't a solid yet, and a floor
//! plan wall's long sides, top and free ends (`procedural::plan_faces`).
//! Other made pieces (sweeps, roofs) keep their own handles: they block
//! the mouse but don't light up.

use axcenity_core::{ClassName, InstanceId, PartType, Value, World};
use axcenity_editor_tools::pull::{self, PrismFace};
use axcenity_procedural::plan_faces::{self, WallFace};
use axcenity_procedural::plan_sketches;
use axcenity_procedural::sketch as sketches;
use axcenity_render::glam::{DVec2, Quat, Vec3};
use eframe::egui::{self, Color32, Stroke};

use super::section::{self, SectionCut};
use crate::gizmo::Pose;
use crate::screen::Screen;

const FACE_COLOR: Color32 = crate::theme::overlay::HOVER;
const GHOST_COLOR: Color32 = crate::theme::overlay::PREVIEW;
const LABEL_COLOR: Color32 = crate::theme::overlay::MEASURE;
const LABEL_BACK: Color32 = crate::theme::overlay::LABEL_BACK;
/// A press that moves less than this is a click, in points.
const CLICK_POINTS: f32 = 4.0;
/// How many sides a cylinder's round end is drawn with.
const ROUND_SIDES: usize = 32;

/// What a face belongs to, and which of its faces it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// One of a Part's flat faces: the box face on `axis` (0 X, 1 Y, 2 Z)
    /// at `side` (1 or -1).
    Part {
        part: InstanceId,
        axis: usize,
        side: f32,
    },
    /// An Extrude's top or bottom: `end` is the cap its Distance reaches,
    /// as opposed to the one it starts from.
    Cap { extrude: InstanceId, end: bool },
    /// The side of an Extrude over an edge of `profile`: `at` is where on
    /// the sketch's plane, `normal` the solid's outward way there (on the
    /// plane).
    Side {
        extrude: InstanceId,
        profile: InstanceId,
        at: DVec2,
        normal: DVec2,
    },
    /// The flat shapes of a sketch that makes no solid yet, drawn on the
    /// part `host`'s face if it is, or on a floor plan item (a wall, a
    /// room's floor) `host` (`procedural::plan_sketches`).
    Shape {
        sketch: InstanceId,
        host: Option<InstanceId>,
    },
    /// A floor plan wall's side, top or free end: pulling it changes the
    /// wall's plan numbers.
    PlanWall { wall: InstanceId, face: WallFace },
}

/// A face the Pull tool can take.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub target: Target,
    /// Where the mouse met it.
    pub anchor: Vec3,
    /// Out of the solid, one unit long.
    pub normal: Vec3,
    /// Its edges, as loops in the world, for drawing.
    pub loops: Vec<Vec<Vec3>>,
}

/// What the Pull tool did this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum PullAction {
    /// Pull `face` `distance` out (in when less than 0); with `copy`, as a
    /// new solid, leaving it where it was.
    Pull {
        face: Face,
        distance: f32,
        copy: bool,
    },
    /// A double click: pull `face` as far as the last pull went.
    Repeat { face: Face, copy: bool },
    /// A distance typed with no face being pulled: the last pull goes that
    /// far instead.
    Retype(f32),
    /// Escape with nothing to cancel: put the tool away.
    Stop,
}

/// A face being pulled.
#[derive(Clone, Debug, PartialEq)]
struct Pulling {
    face: Face,
    distance: f32,
    /// Where the press was, on the screen.
    from: egui::Pos2,
    /// The button is held (a drag), not clicked and let go (click, move,
    /// click).
    held: bool,
}

/// The Pull tool's state in the viewport.
#[derive(Clone, Debug, Default)]
pub struct PullInput {
    /// The face under the mouse.
    pub hover: Option<Face>,
    pulling: Option<Pulling>,
    /// A distance being typed.
    pub typed: String,
}

impl PullInput {
    /// Forgets the face being pulled and anything typed.
    pub fn stop(&mut self) {
        self.hover = None;
        self.pulling = None;
        self.typed.clear();
    }

    /// The face under `pointer`, its pull's distance with the mouse at
    /// `pointer` and how far that is, rounded to `step` (none while Shift
    /// is held).
    fn distance_at(face: &Face, screen: &Screen, pointer: egui::Pos2, step: f32) -> f32 {
        let ray = screen.ray(pointer);
        pull::along(face.anchor, face.normal, ray.origin, ray.direction)
            .map_or(0.0, |distance| pull::stepped(distance, step))
    }

    /// What the mouse and keys do to faces this frame (with the Pull tool
    /// on). `step` rounds distances (the Move snap); Shift pulls freely.
    #[allow(clippy::too_many_arguments)]
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        cut: Option<SectionCut>,
        step: f32,
    ) -> Option<PullAction> {
        let (pointer, modifiers) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers));
        let pointer = pointer.filter(|_| response.contains_pointer());
        let copy = modifiers.command;
        let step = if modifiers.shift { 0.0 } else { step };
        if let Some(action) = self.keys(ui, copy) {
            return Some(action);
        }
        // Alt and a drag still turn the camera.
        if modifiers.alt {
            return None;
        }
        // The second click of a double click on a face that the first
        // click took: pull it as far as the last pull went.
        if self.pulling.as_ref().is_some_and(|pulling| !pulling.held)
            && response.double_clicked_by(egui::PointerButton::Primary)
        {
            let pulling = self.pulling.take().expect("pulling");
            return Some(PullAction::Repeat {
                face: pulling.face,
                copy,
            });
        }
        if let Some(pulling) = &mut self.pulling {
            if let Some(pointer) = pointer {
                pulling.distance = Self::distance_at(&pulling.face, screen, pointer, step);
            }
            let moved = pointer.is_some_and(|p| p.distance(pulling.from) > CLICK_POINTS);
            let done = if pulling.held {
                response.drag_stopped_by(egui::PointerButton::Primary)
            } else {
                response.clicked_by(egui::PointerButton::Primary)
            };
            if done {
                let pulling = self.pulling.take().expect("pulling");
                if !moved && pulling.held {
                    // Pressed and let go in place: it's a click, so follow
                    // the mouse until the next one.
                    self.pulling = Some(Pulling {
                        held: false,
                        ..pulling
                    });
                    return None;
                }
                if pulling.distance != 0.0 {
                    return Some(PullAction::Pull {
                        face: pulling.face,
                        distance: pulling.distance,
                        copy,
                    });
                }
            }
            return None;
        }
        self.hover = pointer.and_then(|pointer| face_under(world, screen.ray(pointer), cut));
        let (Some(face), Some(from)) = (self.hover.clone(), pointer) else {
            return None;
        };
        // A drag pulls until it's let go; a click takes the face, and the
        // next click puts it down.
        let held = if response.drag_started_by(egui::PointerButton::Primary) {
            true
        } else if response.clicked_by(egui::PointerButton::Primary) {
            false
        } else {
            return None;
        };
        // A drag starts once the mouse has moved a little: take the face
        // where the button went down, which may be a small one now left.
        let (face, from) = match ui.input(|input| input.pointer.press_origin()) {
            Some(press) if held => match face_under(world, screen.ray(press), cut) {
                Some(face) => (face, press),
                None => (face, from),
            },
            _ => (face, from),
        };
        self.pulling = Some(Pulling {
            face,
            distance: 0.0,
            from,
            held,
        });
        None
    }

    /// The keys: a distance typed (Backspace takes a character back), Enter
    /// to use it, and Escape to forget it, cancel a pull, or put the tool
    /// away.
    fn keys(&mut self, ui: &egui::Ui, copy: bool) -> Option<PullAction> {
        if ui.ctx().egui_wants_keyboard_input() {
            return None;
        }
        take_typed(ui, &mut self.typed);
        let pressed = |key| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        if pressed(egui::Key::Escape) {
            if !self.typed.is_empty() {
                self.typed.clear();
            } else if self.pulling.take().is_none() {
                return Some(PullAction::Stop);
            }
            return None;
        }
        if !self.typed.is_empty()
            && (pressed(egui::Key::Enter)
                || ui.input_mut(|input| {
                    input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)
                }))
        {
            let distance = pull::typed_distance(&self.typed);
            self.typed.clear();
            let distance = distance?;
            return Some(match self.pulling.take() {
                Some(pulling) => PullAction::Pull {
                    face: pulling.face,
                    distance,
                    copy,
                },
                None => PullAction::Retype(distance),
            });
        }
        None
    }
}

/// Moves the characters of a distance typed this frame into `typed` (it
/// starts with a digit, `.`, `-` or `(`), and Backspace takes one back;
/// the keys it takes go no further.
pub fn take_typed(ui: &egui::Ui, typed: &mut String) {
    ui.input_mut(|input| {
        input.events.retain(|event| match event {
            egui::Event::Text(text) => {
                let starts = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '(');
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
}

/// How far into a solid the sketch's plane may be for a pushed-in
/// Extrude to count as going into it, in units.
const INTO_SOLID: f32 = 0.25;

/// Whether Extrude `id`, a new solid now, turns into a Cut with its
/// Distance set to `distance`: it crossed its sketch's plane and goes on
/// into a solid there (a part, or another sketch's solid), as an extrude
/// dragged into a body does in Fusion 360. A Both ways Extrude never does.
pub fn turns_into_cut(world: &World, id: InstanceId, distance: f64) -> bool {
    let Some(instance) = world.get(id) else {
        return false;
    };
    let symmetric = matches!(instance.property("Direction"),
        Some(Value::EnumItem(item)) if item.item == "Symmetric");
    if instance.class() != ClassName::Extrude || sketches::is_cut(instance) || symmetric {
        return false;
    }
    let before = instance
        .property("Distance")
        .and_then(Value::as_number)
        .unwrap_or(4.0);
    if distance.abs() < 1e-6 || (before >= 0.0) == (distance >= 0.0) {
        return false;
    }
    let Some(sketch) = sketches::sketch_of(world, id) else {
        return false;
    };
    let Some(outline) = sketches::feature_outlines(world, sketch, id)
        .into_iter()
        .map(|(_, outline)| outline)
        .find(|outline| outline.len() >= 3)
    else {
        return false;
    };
    let middle = outline.iter().copied().sum::<DVec2>() / outline.len() as f64;
    let (origin, turn) = sketches::frame(world, sketch);
    let way = turn * if distance > 0.0 { Vec3::Y } else { Vec3::NEG_Y };
    let at = origin + turn * Vec3::new(middle.x as f32, 0.0, middle.y as f32);
    // Not the sketch's own solids.
    let own: Vec<InstanceId> = world
        .get(sketch)
        .map(|s| s.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .flat_map(|feature| {
            world
                .get(feature)
                .map(|f| f.children().to_vec())
                .unwrap_or_default()
        })
        .collect();
    let ray = axcenity_scene::Ray {
        origin: at - way * 0.05,
        direction: way.normalize(),
    };
    axcenity_scene::pick_hit_skipping(world, ray, &own)
        .is_some_and(|hit| hit.distance < INTO_SOLID + 0.05)
}

/// The cap of Extrude `id` that its Distance reaches (a Symmetric one's
/// upper cap), as a face to pull: its anchor in the middle of its shapes.
/// A Cut's is the bottom of the hole it cuts. `None` for an Extrude whose
/// sketch has no closed shape.
pub fn far_cap(world: &World, id: InstanceId) -> Option<Face> {
    let instance = world.get(id)?;
    if instance.class() != ClassName::Extrude {
        return None;
    }
    let sketch = sketches::sketch_of(world, id)?;
    let outlines: Vec<Vec<DVec2>> = sketches::feature_outlines(world, sketch, id)
        .into_iter()
        .map(|(_, outline)| outline)
        .filter(|outline| outline.len() >= 3)
        .collect();
    if outlines.is_empty() {
        return None;
    }
    let number = |name, default| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(default)
    };
    let symmetric = matches!(instance.property("Direction"),
        Some(Value::EnumItem(item)) if item.item == "Symmetric");
    let distance = number("Distance", 4.0);
    let (low, high) = pull::cap_heights(symmetric, distance, number("StartOffset", 0.0));
    let up = symmetric || distance >= 0.0;
    let height = if up { low.max(high) } else { low.min(high) };
    let (origin, turn) = sketches::frame(world, sketch);
    let lift = |p: DVec2| origin + turn * Vec3::new(p.x as f32, height as f32, p.y as f32);
    let (mut min, mut max) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
    for point in outlines.iter().flatten() {
        min = min.min(*point);
        max = max.max(*point);
    }
    let normal = turn * if up { Vec3::Y } else { Vec3::NEG_Y };
    Some(Face {
        target: Target::Cap {
            extrude: id,
            end: true,
        },
        anchor: lift((min + max) / 2.0),
        normal: normal.normalize(),
        loops: outlines
            .iter()
            .map(|outline| outline.iter().map(|&p| lift(p)).collect())
            .collect(),
    })
}

/// Draws the face under the mouse, or the face being pulled where it
/// would go with its distance, and what's being typed.
pub fn paint(painter: &egui::Painter, screen: &Screen, input: &PullInput) {
    let edge = Stroke::new(2.5_f32, FACE_COLOR);
    let shadow = Stroke::new(4.5_f32, Color32::from_black_alpha(140));
    let draw_loops = |loops: &[Vec<Vec3>], offset: Vec3, stroke: Stroke| {
        for points in loops {
            let count = points.len();
            for i in 0..count {
                let (a, b) = (points[i] + offset, points[(i + 1) % count] + offset);
                if let Some(line) = screen.line(a, b) {
                    painter.line_segment(line, shadow);
                    painter.line_segment(line, stroke);
                }
            }
        }
    };
    let mut label_at = None;
    let mut label = None;
    if let Some(pulling) = &input.pulling {
        let face = &pulling.face;
        let offset = face.normal * pulling.distance;
        draw_loops(&face.loops, Vec3::ZERO, Stroke::new(1.5_f32, FACE_COLOR));
        draw_loops(&face.loops, offset, Stroke::new(2.5_f32, GHOST_COLOR));
        // Lines from the face's corners to where they go (a few, so a
        // round face stays readable).
        for points in &face.loops {
            let every = (points.len() / 8).max(1);
            for point in points.iter().step_by(every) {
                if let Some(line) = screen.line(*point, *point + offset) {
                    painter.line_segment(line, Stroke::new(1.0_f32, GHOST_COLOR));
                }
            }
        }
        label_at = screen.point(face.anchor + offset);
        label = Some(axcenity_editor_kit::lengths::text(pulling.distance.into()));
    } else if let Some(face) = &input.hover {
        draw_loops(&face.loops, Vec3::ZERO, edge);
        label_at = screen.point(face.anchor);
    }
    if !input.typed.is_empty() {
        label = Some(format!("{} ⏎", input.typed));
    }
    if let (Some(at), Some(text)) = (label_at, label) {
        let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
        let galley = painter.layout_no_wrap(text, font, LABEL_COLOR);
        let place = at + egui::vec2(14.0, -14.0 - galley.size().y);
        let back = egui::Rect::from_min_size(place, galley.size()).expand2(egui::vec2(6.0, 3.0));
        painter.rect_filled(back, 4, LABEL_BACK);
        painter.galley(place, galley, LABEL_COLOR);
    }
}

/// The flat face nearest along `ray` that the Pull tool can take, if the
/// nearest thing there is one (a floor plan wall or a sweep in front
/// blocks it). Parts and sketch solids a section cut hides aren't found.
pub fn face_under(
    world: &World,
    ray: axcenity_scene::Ray,
    cut: Option<SectionCut>,
) -> Option<Face> {
    let mut best: Option<(f32, Face)> = None;
    let mut keep = |distance: f32, face: Face| {
        if best.as_ref().is_none_or(|(near, _)| distance < *near) {
            best = Some((distance, face));
        }
    };
    for extrude in world.all_below(world.workspace(), |c| c == ClassName::Extrude) {
        if let Some((distance, face)) = extrude_face(world, extrude, ray) {
            keep(distance, face);
        }
    }
    // A sketch body is found above, by its real shape, so its box is
    // looked through here.
    let part_hit = section::pick_kept(world, ray, cut, |id| solid_of_extrude(world, id));
    for sketch in world.all_below(world.workspace(), |c| c == ClassName::Sketch) {
        if let Some((distance, face)) = shape_face(world, sketch, ray, part_hit) {
            // Drawn on a part's face, the shape is in front of it.
            keep(distance - 1e-3, face);
        }
    }
    if let Some(hit) = part_hit
        && best.as_ref().is_none_or(|(near, _)| hit.distance < *near)
    {
        let at = ray.at(hit.distance);
        return part_face(world, hit.part, at, hit.normal)
            .or_else(|| plan_wall_face(world, hit.part, at, hit.normal));
    }
    let (distance, face) = best?;
    // Nothing hidden by the section cut.
    if let Some(cut) = cut {
        let point = ray.at(distance);
        let (near, far) = cut.section().clip(ray.origin, ray.direction)?;
        if distance < near || distance > far || !point.is_finite() {
            return None;
        }
    }
    Some(face)
}

/// The face of the floor plan wall that made the piece `part`, hit at
/// `at` facing `normal`, if the Pull tool takes it.
fn plan_wall_face(world: &World, part: InstanceId, at: Vec3, normal: Vec3) -> Option<Face> {
    let wall = plan_sketches::item_of(world, part)?;
    // A solid pulled out of the wall is its sketch's, not the wall's.
    if axcenity_core::spline::generator_of(world, part) != Some(wall) {
        return None;
    }
    let found = plan_faces::wall_face(world, wall, at, normal)?;
    Some(Face {
        target: Target::PlanWall {
            wall,
            face: found.face,
        },
        anchor: at,
        normal: found.normal,
        loops: vec![found.outline],
    })
}

/// The floor plan item (a wall, a room's floor) `face` is on, if any: what
/// a sketch made from it goes in, to follow it (`procedural::plan_sketches`).
pub fn plan_host(world: &World, face: &Face) -> Option<InstanceId> {
    match face.target {
        Target::PlanWall { wall, .. } => Some(wall),
        Target::Shape { sketch, host } => host
            .filter(|&host| plan_sketches::item_of(world, host) == Some(host))
            .or_else(|| plan_sketches::host_of(world, sketch)),
        Target::Cap { extrude, .. } | Target::Side { extrude, .. } => {
            sketches::sketch_of(world, extrude).and_then(|s| plan_sketches::host_of(world, s))
        }
        Target::Part { .. } => None,
    }
}

/// Whether `id` is the solid an Extrude made.
fn solid_of_extrude(world: &World, id: InstanceId) -> bool {
    axcenity_core::spline::generator_of(world, id)
        .and_then(|maker| world.get(maker))
        .is_some_and(|maker| maker.class() == ClassName::Extrude)
}

/// The face of the Part `id` hit at `at`, facing `normal`, if it's one of
/// its flat faces the Pull tool takes.
pub fn part_face(world: &World, id: InstanceId, at: Vec3, normal: Vec3) -> Option<Face> {
    let instance = world.get(id)?;
    if instance.class() != ClassName::Part
        || axcenity_core::spline::is_generated(world, id)
        || instance.property("Locked").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    let shape = instance
        .property("Shape")
        .and_then(Value::as_part_type)
        .unwrap_or(PartType::Block);
    let pose = Pose::of(instance)?;
    let (axis, side) = pull::box_face(pose.rotation, normal)?;
    let half = pose.size / 2.0;
    let corner = |a: f32, b: f32, c: f32| pose.position + pose.rotation * Vec3::new(a, b, c);
    let rectangle = || {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(a, b)| {
                let mut local = Vec3::ZERO;
                local[axis] = side * half[axis];
                local[u] = a * half[u];
                local[v] = b * half[v];
                pose.position + pose.rotation * local
            })
            .to_vec()
    };
    let outline = match shape {
        PartType::Block => rectangle(),
        PartType::Cylinder if axis == 0 => {
            let radius = half.y.min(half.z);
            (0..ROUND_SIDES)
                .map(|i| {
                    let turn = std::f32::consts::TAU * i as f32 / ROUND_SIDES as f32;
                    corner(side * half.x, radius * turn.cos(), radius * turn.sin())
                })
                .collect()
        }
        // A wedge's bottom and back are whole rectangles, and its ends are
        // triangles; its slope isn't flat to any axis.
        PartType::Wedge if (axis, side) == (1, -1.0) || (axis, side) == (2, 1.0) => rectangle(),
        PartType::Wedge if axis == 0 => {
            let x = side * half.x;
            vec![
                corner(x, -half.y, -half.z),
                corner(x, -half.y, half.z),
                corner(x, half.y, half.z),
            ]
        }
        _ => return None,
    };
    Some(Face {
        target: Target::Part {
            part: id,
            axis,
            side,
        },
        anchor: at,
        normal: (pose.rotation * {
            let mut n = Vec3::ZERO;
            n[axis] = side;
            n
        })
        .normalize(),
        loops: vec![outline],
    })
}

/// The extrude `id`'s face `ray` meets first, and how far along it.
fn extrude_face(world: &World, id: InstanceId, ray: axcenity_scene::Ray) -> Option<(f32, Face)> {
    let instance = world.get(id)?;
    if sketches::is_cut(instance) {
        return None;
    }
    let sketch = sketches::sketch_of(world, id)?;
    let shapes: Vec<(InstanceId, Vec<DVec2>)> = sketches::feature_outlines(world, sketch, id)
        .into_iter()
        .filter(|(_, outline)| outline.len() >= 3)
        .collect();
    if shapes.is_empty() {
        return None;
    }
    let number = |name, default| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(default)
    };
    let symmetric = matches!(instance.property("Direction"),
        Some(Value::EnumItem(item)) if item.item == "Symmetric");
    let (low, high) = pull::cap_heights(
        symmetric,
        number("Distance", 4.0),
        number("StartOffset", 0.0),
    );
    let (origin, turn) = sketches::frame(world, sketch);
    let into = turn.inverse();
    let from = (into * (ray.origin - origin)).as_dvec3();
    let way = (into * ray.direction).as_dvec3();
    let outlines: Vec<Vec<DVec2>> = shapes.iter().map(|(_, o)| o.clone()).collect();
    let (t, which, normal) = pull::hit_prism(&outlines, (low, high), from, way)?;
    let anchor = ray.at(t as f32);
    let normal = (turn * normal.as_vec3()).normalize();
    let lift = |points: &[DVec2], height: f64| -> Vec<Vec3> {
        points
            .iter()
            .map(|p| origin + turn * Vec3::new(p.x as f32, height as f32, p.y as f32))
            .collect()
    };
    let (low, high) = (low.min(high), low.max(high));
    let (target, loops) = match which {
        PrismFace::Cap { high: up } => {
            let height = if up { high } else { low };
            // The cap Distance reaches is the higher one unless it's
            // below the sketch.
            let distance = number("Distance", 4.0);
            let far = if distance >= 0.0 { up } else { !up };
            (
                Target::Cap {
                    extrude: id,
                    end: if symmetric { up } else { far },
                },
                outlines.iter().map(|o| lift(o, height)).collect(),
            )
        }
        PrismFace::Side { outline, edge } => {
            let points = &outlines[outline];
            let (a, b) = (points[edge], points[(edge + 1) % points.len()]);
            let at = DVec2::new(from.x + way.x * t, from.z + way.z * t);
            let local = into * normal;
            let corners = vec![
                lift(&[a], low)[0],
                lift(&[b], low)[0],
                lift(&[b], high)[0],
                lift(&[a], high)[0],
            ];
            (
                Target::Side {
                    extrude: id,
                    profile: shapes[outline].0,
                    at,
                    normal: DVec2::new(local.x.into(), local.z.into()),
                },
                vec![corners],
            )
        }
    };
    Some((
        t as f32,
        Face {
            target,
            anchor,
            normal,
            loops,
        },
    ))
}

/// Whether `sketch` makes no solid: nothing made from it, and no Loft
/// grows into it, so its shapes are flat faces to pull.
pub fn is_flat_sketch(world: &World, sketch: InstanceId) -> bool {
    let Some(instance) = world.get(sketch) else {
        return false;
    };
    let makes = instance.children().iter().any(|&c| {
        world.get(c).is_some_and(|c| {
            matches!(
                c.class(),
                ClassName::Extrude | ClassName::Sweep | ClassName::Revolve | ClassName::Loft
            )
        })
    });
    let lofted_to = world
        .all_below(world.workspace(), |c| c == ClassName::Loft)
        .into_iter()
        .any(|loft| {
            world.get(loft).and_then(|l| l.property("To")) == Some(&Value::Instance(Some(sketch)))
        });
    !makes && !lofted_to
}

/// The flat sketch whose shape `ray` meets first (holes left out), and how
/// far along it: a click there picks the sketch, to draw in it again or
/// make a solid from it.
pub fn flat_sketch_under(world: &World, ray: axcenity_scene::Ray) -> Option<(f32, InstanceId)> {
    world
        .all_below(world.workspace(), |c| c == ClassName::Sketch)
        .into_iter()
        .filter_map(|sketch| shape_face(world, sketch, ray, None).map(|(d, _)| (d, sketch)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Where `ray` meets one of a flat sketch's shapes (holes left out), and
/// the part it's drawn on, if `part_hit` is the face right under it.
fn shape_face(
    world: &World,
    sketch: InstanceId,
    ray: axcenity_scene::Ray,
    part_hit: Option<axcenity_scene::Hit>,
) -> Option<(f32, Face)> {
    if !is_flat_sketch(world, sketch) || axcenity_core::spline::is_generated(world, sketch) {
        return None;
    }
    let outlines: Vec<Vec<DVec2>> = sketches::outlines(world, sketch)
        .into_iter()
        .map(|(_, outline)| outline)
        .filter(|outline| outline.len() >= 3)
        .collect();
    if outlines.is_empty() {
        return None;
    }
    let (origin, turn): (Vec3, Quat) = sketches::frame(world, sketch);
    let up = turn * Vec3::Y;
    let facing = ray.direction.dot(up);
    if facing.abs() < 1e-6 {
        return None;
    }
    let distance = (origin - ray.origin).dot(up) / facing;
    if distance <= 0.0 {
        return None;
    }
    let (at, _) = sketches::to_plane(world, sketch, ray.at(distance));
    if !pull::solid_at(&outlines, at) {
        return None;
    }
    // Out of the face is the side the camera looks from.
    let normal = if facing < 0.0 { up } else { -up };
    let host = part_hit
        .filter(|hit| (hit.distance - distance).abs() <= 0.01 + distance * 1e-4)
        .filter(|hit| hit.normal.dot(normal) > 0.99)
        .map(|hit| hit.part)
        .and_then(|part| {
            // A floor plan's wall or floor: the item, which a cut cuts live.
            if let Some(item) = plan_sketches::item_of(world, part) {
                return Some(item);
            }
            world
                .get(part)
                .is_some_and(|p| {
                    matches!(
                        p.class(),
                        ClassName::Part | ClassName::MeshPart | ClassName::UnionOperation
                    )
                })
                .then_some(part)
                .filter(|&part| !axcenity_core::spline::is_generated(world, part))
        })
        // A sketch already drawn on a wall or floor is on it.
        .or_else(|| plan_sketches::host_of(world, sketch));
    let loops = outlines
        .iter()
        .map(|o| {
            o.iter()
                .map(|p| sketches::to_world(world, sketch, *p, 0.0))
                .collect()
        })
        .collect();
    Some((
        distance,
        Face {
            target: Target::Shape { sketch, host },
            anchor: ray.at(distance),
            normal,
            loops,
        },
    ))
}

/// What `sketch` lies on at `at` on its plane: the part or floor plan item
/// (a wall, a room's floor) right under the plane there, else the item the
/// sketch is kept in. Also where `at` is in the world, and the sketch's up.
pub fn host_under(
    world: &World,
    sketch: InstanceId,
    at: DVec2,
) -> (Option<InstanceId>, Vec3, Vec3) {
    let (_, turn): (Vec3, Quat) = sketches::frame(world, sketch);
    let up = (turn * Vec3::Y).normalize();
    let anchor = sketches::to_world(world, sketch, at, 0.0);
    let own: Vec<InstanceId> = world.descendants_iter(sketch).collect();
    let ray = axcenity_scene::Ray {
        origin: anchor + up * 0.05,
        direction: -up,
    };
    let host = axcenity_scene::pick_hit_skipping(world, ray, &own)
        .filter(|hit| hit.distance < 0.1)
        .and_then(|hit| {
            if let Some(item) = plan_sketches::item_of(world, hit.part) {
                return Some(item);
            }
            world
                .get(hit.part)
                .is_some_and(|p| {
                    matches!(
                        p.class(),
                        ClassName::Part | ClassName::MeshPart | ClassName::UnionOperation
                    )
                })
                .then_some(hit.part)
                .filter(|&part| !axcenity_core::spline::is_generated(world, part))
        })
        .or_else(|| plan_sketches::host_of(world, sketch));
    (host, anchor, up)
}

/// The flat shape `profile` of `sketch` (with the shapes inside it, its
/// holes) as a face to pull up off the sketch into a solid, or push into
/// the part or floor plan item the sketch lies on, the sketch's arrow
/// standing in its middle. `None` for a shape with no area.
pub fn shape_cap(world: &World, sketch: InstanceId, profile: InstanceId) -> Option<Face> {
    let all = sketches::outlines(world, sketch);
    let outline = all
        .iter()
        .find(|(id, o)| *id == profile && o.len() >= 3)
        .map(|(_, o)| o.clone())?;
    let mut loops = vec![outline.clone()];
    loops.extend(
        all.iter()
            .filter(|(id, o)| {
                *id != profile
                    && o.first()
                        .is_some_and(|&p| axcenity_mesh_edit::profile::contains(&outline, p))
            })
            .map(|(_, o)| o.clone()),
    );
    let middle = outline.iter().copied().sum::<DVec2>() / outline.len() as f64;
    let (host, anchor, up) = host_under(world, sketch, middle);
    Some(Face {
        target: Target::Shape { sketch, host },
        anchor,
        normal: up,
        loops: loops
            .iter()
            .map(|o| {
                o.iter()
                    .map(|p| sketches::to_world(world, sketch, *p, 0.0))
                    .collect()
            })
            .collect(),
    })
}

/// The cap `normal` points off its sketch: 1 up, -1 down.
pub fn up_or_down(world: &World, sketch: InstanceId, normal: Vec3) -> f64 {
    let (_, turn) = sketches::frame(world, sketch);
    f64::from((turn * Vec3::Y).dot(normal)).signum()
}
