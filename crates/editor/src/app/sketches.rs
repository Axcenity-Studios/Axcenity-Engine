//! Sketches in the editor (sketch modeling): New Sketch (the Build tab's
//! Sketch group, Insert > Sketch, the command palette), what the Sketch
//! tools do in the viewport (`viewport::sketch`), the Sketch panel over
//! the Scene view, and Bake. Each change is one undo step: a sketch
//! placed, a shape drawn, a point's, handle's or shape's drag, a size
//! typed. Drawing never makes a solid: the sketch stays flat until the
//! user picks Extrude, Cut, Sweep, Revolve or Loft (`sketches/making.rs`),
//! which stays open to adjust until it's kept (`app/shaping.rs`).

use axcenity_locale::tr;

use super::*;
use crate::viewport::sketch::{HOLE_TYPES, SketchAction, SketchTool, shown_extrude};
use crate::widgets::Tip;
use axcenity_core::{EnumItem, Vector2};
use axcenity_mesh_edit::profile::{PathPoint, Shape};
use axcenity_procedural::sketch as sketches;
use axcenity_render::glam::{DVec2, Quat, Vec3};

mod making;
mod panel;
mod steps;

fn vector2(p: DVec2) -> Value {
    Value::Vector2(Vector2::new(tidy(p.x), tidy(p.y)))
}

fn tidy(value: f64) -> f32 {
    ((value * 1000.0).round() / 1000.0 + 0.0) as f32
}

fn number(value: f64) -> Value {
    Value::Number(f64::from(tidy(value)))
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// Properties to set on a new Instance.
type Properties = Vec<(&'static str, Value)>;

/// The properties a SketchProfile of `shape` has, and the points a path
/// has (each a SketchPoint's properties).
fn profile_properties(shape: &Shape) -> (&'static str, Properties, Vec<Properties>) {
    let shape_item = |name| ("Shape", item("SketchShape", name));
    match shape {
        Shape::Rectangle {
            center,
            size,
            corner_radius,
            rotation,
        } => (
            "Rectangle",
            vec![
                shape_item("Rectangle"),
                ("Center", vector2(*center)),
                ("Size", vector2(*size)),
                ("CornerRadius", number(*corner_radius)),
                ("Rotation", number(*rotation)),
            ],
            Vec::new(),
        ),
        Shape::Circle { center, radius } => (
            "Circle",
            vec![
                shape_item("Circle"),
                ("Center", vector2(*center)),
                ("Radius", number(*radius)),
            ],
            Vec::new(),
        ),
        Shape::Polygon {
            center,
            radius,
            sides,
            rotation,
        } => (
            "Polygon",
            vec![
                shape_item("Polygon"),
                ("Center", vector2(*center)),
                ("Radius", number(*radius)),
                ("Sides", Value::Number(f64::from(*sides))),
                ("Rotation", number(*rotation)),
            ],
            Vec::new(),
        ),
        Shape::Slot {
            center,
            length,
            width,
            rotation,
        } => (
            "Slot",
            vec![
                shape_item("Slot"),
                ("Center", vector2(*center)),
                ("Size", vector2(DVec2::new(*length, *width))),
                ("Rotation", number(*rotation)),
            ],
            Vec::new(),
        ),
        Shape::Path(points) => (
            "Path",
            vec![shape_item("Path")],
            points.iter().map(point_properties).collect(),
        ),
    }
}

fn point_properties(point: &PathPoint) -> Properties {
    let mode = match point.mode {
        axcenity_core::spline::TangentMode::Auto => "Auto",
        axcenity_core::spline::TangentMode::Linear => "Linear",
        axcenity_core::spline::TangentMode::Free => "Free",
    };
    vec![
        ("Position", vector2(point.position)),
        ("TangentMode", item("SplineTangentMode", mode)),
        ("InTangent", vector2(point.in_tangent)),
        ("OutTangent", vector2(point.out_tangent)),
    ]
}

/// The Sweep (or Revolve, or Loft: `class`) the panel shows for
/// `sketch`: the selected one (or the one whose Body is selected), else
/// its first.
fn shown_of(
    world: &World,
    sketch: InstanceId,
    selected: Option<InstanceId>,
    class: ClassName,
) -> Option<InstanceId> {
    let sweeps: Vec<InstanceId> = world
        .get(sketch)?
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).is_some_and(|i| i.class() == class))
        .collect();
    let picked = selected.map(|id| axcenity_core::spline::generator_of(world, id).unwrap_or(id));
    picked
        .filter(|id| sweeps.contains(id))
        .or_else(|| sweeps.first().copied())
}

/// Whether Cut Parts may cut `id`: a Part, MeshPart or union of the
/// scene's own (not a sketch's solid or another generator's piece, not a
/// part already inside a union).
fn cuttable(world: &World, id: InstanceId) -> bool {
    let Some(instance) = world.get(id) else {
        return false;
    };
    matches!(
        instance.class(),
        ClassName::Part | ClassName::MeshPart | ClassName::UnionOperation
    ) && !axcenity_core::spline::is_generated(world, id)
        && !axcenity_core::csg::in_union(world, id)
}

/// A box sure to hold `id`: round its Position, as far as half its Size's
/// diagonal.
fn rough_box(world: &World, id: InstanceId) -> Option<(Vec3, Vec3)> {
    let instance = world.get(id)?;
    let Some(Value::Vector3(p)) = instance.property("Position") else {
        return None;
    };
    let reach = match instance.property("Size") {
        Some(Value::Vector3(s)) => Vec3::new(s.x, s.y, s.z).length() / 2.0,
        _ => 1.0,
    };
    let middle = Vec3::new(p.x, p.y, p.z);
    Some((middle - Vec3::splat(reach), middle + Vec3::splat(reach)))
}

/// The widest the Sketch panel grows, in points; its rows wrap inside.
const PANEL_WIDTH: f32 = 560.0;

/// What the Sketch panel asked for this frame.
#[derive(Default)]
struct PanelAsk {
    look_at: bool,
    add_extrude: bool,
    add_sweep: bool,
    /// Sweep Around: pick a face for the sketch's shapes to run round.
    sweep_around: bool,
    add_revolve: bool,
    add_loft: bool,
    moulding: Option<sketches::Moulding>,
    cut_parts: bool,
    finish: bool,
    /// Edit Sketch (or the strip's Draw): back to drawing the shapes.
    edit_sketch: bool,
    /// Done: keep what's being made and leave the sketch.
    done: bool,
    /// A Cut made from the sketch (an Extrude cutting into what it's on).
    add_cut: bool,
    /// Through all: this Cut as deep as what the sketch is on.
    through_all: Option<InstanceId>,
    /// Cancel: take back what's being made.
    cancel: bool,
    /// New Sketch: start another sketch.
    new_sketch: bool,
    /// Every corner of a Path profile rounded by this radius.
    round_corners: Option<(InstanceId, f64)>,
    /// A parameter set: on which Instance, its name and value.
    parameter: Option<(InstanceId, String, f64)>,
    edits: Vec<(InstanceId, &'static str, Value)>,
}

impl EditorApp {
    /// The Sketch the selection edits, outside Play.
    pub(super) fn sketch_editing(&self) -> Option<InstanceId> {
        if self.playing() {
            return None;
        }
        crate::viewport::sketch::editing(&self.world, self.selected)
    }

    /// New Sketch: the next click in the viewport places a sketch on the
    /// face (or ground) clicked.
    pub(super) fn start_sketch(&mut self) {
        if self.playing() {
            return;
        }
        self.viewport.sketch.stop();
        self.viewport.sketch.placing = true;
        self.output
            .info("New Sketch: click a part's face to sketch on it, or the ground. Esc cancels.");
    }

    /// Does what the Sketch tools did in the viewport.
    pub(super) fn sketch_action(&mut self, action: SketchAction) {
        if self.playing() {
            return;
        }
        match action {
            SketchAction::Place {
                origin,
                turn,
                reach,
                host,
            } => self.place_sketch(origin, turn, reach, host),
            SketchAction::Pick(id) => self.select_from_viewport(Some(id)),
            SketchAction::AddProfile { sketch, shape } => self.add_sketch_profile(sketch, &shape),
            SketchAction::DrawOn {
                into,
                origin,
                turn,
                shape,
                name,
                host,
            } => self.draw_on_surface(into, (origin, turn), &shape, name, host),
            SketchAction::MoveProfile { profile, center } => {
                self.set_sketch_property(profile, "Center", vector2(center));
            }
            SketchAction::MovePoint { point, position } => {
                self.set_sketch_property(point, "Position", vector2(position));
            }
            SketchAction::AddHole { sketch, at } => self.add_sketch_hole(sketch, at),
            SketchAction::MoveHole { hole, position } => {
                self.set_sketch_property(hole, "Position", vector2(position));
            }
            SketchAction::PullCap { face, distance } => self.pull_sketch_arrow(face, distance),
            SketchAction::SetExtrude { extrude, edits } => {
                if let Some(sketch) = sketches::sketch_of(&self.world, extrude) {
                    self.begin_shaping(sketch);
                }
                let Some(&(first, _)) = edits.first() else {
                    return;
                };
                let name = self.world.get(extrude).map_or("", |i| i.name()).to_owned();
                let what = if first == "Taper" {
                    "Taper"
                } else {
                    "Round the edges of"
                };
                self.change(
                    extrude,
                    Field::Property(first),
                    format!("{what} {name}"),
                    edits
                        .into_iter()
                        .map(|(property, value)| Edit::Property(property, value))
                        .collect(),
                );
                self.generate_frame();
            }
            SketchAction::SetSize {
                target,
                property,
                value,
            } => self.set_sketch_property(target, property, value),
            SketchAction::MoveHandles {
                point,
                in_tangent,
                out_tangent,
            } => {
                let name = self.world.get(point).map_or("", |i| i.name()).to_owned();
                self.change(
                    point,
                    Field::Property("OutTangent"),
                    format!("Move {name}'s handles"),
                    vec![
                        Edit::Property("InTangent", vector2(in_tangent)),
                        Edit::Property("OutTangent", vector2(out_tangent)),
                    ],
                );
                self.generate_frame();
            }
        }
    }

    /// Sets one property, merged into one step while a drag or typing
    /// lasts.
    pub(super) fn set_sketch_property(
        &mut self,
        id: InstanceId,
        property: &'static str,
        value: Value,
    ) {
        let name = self.world.get(id).map_or("", |i| i.name()).to_owned();
        let label = match property {
            "Center" | "Position" => format!("Move {name}"),
            _ => format!("Change {property} of {name}"),
        };
        // A setting set by hand is no longer worked out by its formula.
        let mut edits = Vec::new();
        if property != "Formulas"
            && let Some(instance) = self.world.get(id)
            && let Some(text) = instance.property("Formulas").and_then(Value::as_str)
        {
            let axes = changed_axes(instance.property(property), &value);
            if let Some(kept) = sketches::formulas::without(text, property, &axes) {
                edits.push(Edit::Property("Formulas", Value::String(kept)));
            }
        }
        edits.insert(0, Edit::Property(property, value));
        self.change(id, Field::Property(property), label, edits);
        self.generate_frame();
    }

    /// A new Sketch at `origin`, turned by `turn`, selected, with the
    /// Rectangle tool picked so the first drag draws, and the camera turned
    /// to look straight at it, framing a face reaching `reach` (Finish
    /// turns it back). On a floor plan's wall or floor (`host`), it goes
    /// in that item, to cut it and follow it before Bake.
    pub(super) fn place_sketch(
        &mut self,
        origin: Vec3,
        turn: Quat,
        reach: f32,
        host: Option<InstanceId>,
    ) {
        let orientation = axcenity_procedural::orientation_from_rotation(turn);
        let at = Vector3::new(
            tidy(origin.x.into()),
            tidy(origin.y.into()),
            tidy(origin.z.into()),
        );
        let properties = vec![
            ("Position", Value::Vector3(at)),
            ("Orientation", Value::Vector3(orientation)),
        ];
        match host.filter(|&host| self.world.get(host).is_some()) {
            Some(host) => {
                let sketch = self
                    .world
                    .create(ClassName::Sketch)
                    .expect("sketches can be made");
                for (property, value) in properties {
                    let _ = self.world.set_property(sketch, property, value);
                }
                let name = tree::unique_name(&self.world, host, "Sketch");
                self.world.set_name(sketch, &name).expect("just made");
                let end = self.world.get(host).map_or(0, |h| h.children().len());
                let place = Place {
                    parent: host,
                    index: end,
                };
                if self.place(sketch, Some(place), format!("Insert {name}")) {
                    self.select_from_viewport(Some(sketch));
                }
            }
            None => self.insert_named(Insertable::Sketch, None, "Sketch", properties),
        }
        self.viewport.sketch.stop();
        self.viewport.sketch.placing = false;
        self.viewport.sketch.tool = SketchTool::Rectangle;
        let placed = self.selected.filter(|&id| {
            self.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::Sketch)
        });
        self.viewport.sketch.placed = placed.map(|id| (id, self.history.top_step()));
        self.viewport.sketch.active = placed;
        self.viewport.sketch.camera_before = Some(self.viewport.fly_camera());
        self.viewport
            .swing_to(crate::viewport::sketch::facing(origin, turn, reach));
    }

    /// `shape` drawn on `sketch`, as a SketchProfile (with its points), as
    /// one step. Nothing is made from it: the sketch stays flat until
    /// Extrude, Cut or another is picked. The profile is selected.
    pub(super) fn add_sketch_profile(&mut self, sketch: InstanceId, shape: &Shape) {
        let (kind, _, _) = profile_properties(shape);
        let profile = self.new_profile(sketch, shape, kind);
        let name = self.world.get(profile).map_or("", |p| p.name()).to_owned();
        self.place_in_sketch(sketch, vec![profile], format!("Draw {name}"));
        self.select_from_viewport(Some(profile));
        self.viewport.sketch.active = Some(sketch);
    }

    /// The sketch's arrow let go: pulling a flat shape makes an Extrude of
    /// it (a Cut, pushed into what it's on), pulling a solid's top changes
    /// it; either way it stays open to adjust (`app/shaping.rs`).
    fn pull_sketch_arrow(&mut self, face: crate::viewport::pull::Face, distance: f32) {
        use crate::viewport::pull::Target;
        let sketch = match face.target {
            Target::Shape { sketch, .. } => Some(sketch),
            Target::Cap { extrude, .. } | Target::Side { extrude, .. } => {
                sketches::sketch_of(&self.world, extrude)
            }
            _ => None,
        };
        let Some(sketch) = sketch else {
            return self.pull(face, distance, false);
        };
        let shapes = matches!(face.target, Target::Shape { .. })
            .then(|| self.picked_shapes_of(sketch))
            .flatten();
        self.begin_shaping(sketch);
        self.pull(face, distance, false);
        // The Extrude just made from the pulled shape uses that shape alone.
        if let Some(shapes) = shapes
            && let Some(made) = self.selected.filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::Extrude && i.parent() == Some(sketch))
            })
        {
            let _ = self
                .world
                .set_property(made, "Shapes", Value::String(shapes));
            self.generate_frame();
        }
    }

    /// `shape` drawn on a surface (the Sketch group's drawing tools, with
    /// no sketch edited): into the flat sketch `into`, or a new flat sketch
    /// at `origin` turned by `turn`, as one step. Nothing is made from it:
    /// the Pull tool pulls it into a solid, or pushes it into a hole.
    pub(super) fn draw_on_surface(
        &mut self,
        into: Option<InstanceId>,
        (origin, turn): (Vec3, Quat),
        shape: &Shape,
        name: Option<&'static str>,
        host: Option<InstanceId>,
    ) {
        let before = self.world.clone();
        let into = into.filter(|&sketch| {
            self.world
                .get(sketch)
                .is_some_and(|s| s.class() == ClassName::Sketch)
        });
        let sketch = match into {
            Some(sketch) => sketch,
            None => {
                let sketch = self.flat_sketch(origin, turn);
                // On a floor plan's wall or floor: in it, to cut it and
                // follow it before Bake.
                if let Some(host) = host.filter(|&host| self.world.get(host).is_some()) {
                    let name = tree::unique_name(&self.world, host, "Sketch");
                    let _ = self.world.set_parent(sketch, Some(host));
                    let _ = self.world.set_name(sketch, &name);
                }
                sketch
            }
        };
        let (kind, _, _) = profile_properties(shape);
        let profile = self.add_flat_shape(sketch, shape, name.unwrap_or(kind));
        let shown = self.world.get(profile).map_or("", |p| p.name()).to_owned();
        self.history
            .record_world(&mut self.world, format!("Draw {shown}"), before);
        self.history.seal();
        // It's the sketch being drawn in now: the next shapes go into it
        // (on its plane), not each into a sketch of its own.
        let tool = self.viewport.sketch.tool;
        self.select_from_viewport(Some(profile));
        let input = &mut self.viewport.sketch;
        input.anywhere = false;
        input.tool = tool;
        input.active = Some(sketch);
        self.generate_frame();
    }

    /// The Sketch group's Line, Rectangle, Circle or Arc: drawing on any
    /// surface with `tool`, or (picked again) not.
    pub(super) fn toggle_draw_tool(&mut self, tool: SketchTool) {
        // A sketch being drawn in (picked, or the last one drawn in and not
        // finished): the tool draws on it.
        let active = self.sketch_editing().or_else(|| {
            self.viewport.sketch.active.filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::Sketch && i.parent().is_some())
            })
        });
        if let Some(sketch) = active {
            if self.sketch_editing() != Some(sketch) {
                self.select_from_viewport(Some(sketch));
            }
            let input = &mut self.viewport.sketch;
            input.stop();
            input.placing = false;
            input.anywhere = false;
            input.tool = tool;
            let name = self.world.get(sketch).map_or("", |s| s.name()).to_owned();
            self.output.info(format!(
                "Drawing in {name}. To draw somewhere else, Finish it or click New Sketch in the Sketch menu."
            ));
            return;
        }
        let input = &mut self.viewport.sketch;
        let on = input.anywhere && input.tool == tool;
        input.stop();
        input.placing = false;
        if on {
            input.anywhere = false;
            return;
        }
        // One tool that takes the left button at a time.
        self.put_left_button_tools_away();
        let input = &mut self.viewport.sketch;
        input.anywhere = true;
        input.tool = tool;
        self.output.info(axcenity_locale::tr(
            "Draw on any face or the ground: the shape lies flat on the face under the mouse. \
             Drag it, or click where it starts and again where it ends; type a size and press \
             Enter for an exact one (3,4 for a rectangle). Points snap to corners, middles and \
             edges, and straight along X or Z. Then use Pull to pull the shape into a solid or \
             push it into a hole. Esc puts the tool away.",
        ));
    }

    /// `shape` added to `sketch` as a SketchProfile named from `base`,
    /// without an undo step and without an Extrude.
    pub(super) fn add_flat_shape(
        &mut self,
        sketch: InstanceId,
        shape: &Shape,
        base: &str,
    ) -> InstanceId {
        let profile = self.new_profile(sketch, shape, base);
        let _ = self.world.set_parent(profile, Some(sketch));
        profile
    }

    /// A SketchProfile of `shape` (with its points), named from `base`
    /// among `sketch`'s children, not yet in the sketch.
    fn new_profile(&mut self, sketch: InstanceId, shape: &Shape, base: &str) -> InstanceId {
        let (_, properties, points) = profile_properties(shape);
        let name = tree::unique_name(&self.world, sketch, base);
        let profile = self
            .world
            .create(ClassName::SketchProfile)
            .expect("profiles can be made");
        self.world.set_name(profile, &name).expect("just made");
        for (property, value) in properties {
            let _ = self.world.set_property(profile, property, value);
        }
        for (i, point) in points.into_iter().enumerate() {
            let id = self
                .world
                .create(ClassName::SketchPoint)
                .expect("points can be made");
            let _ = self.world.set_name(id, format!("Point{}", i + 1));
            for (property, value) in point {
                let _ = self.world.set_property(id, property, value);
            }
            let _ = self.world.set_parent(id, Some(profile));
        }
        profile
    }

    /// Puts each of `items` at the end of `sketch`, as one undo step.
    fn place_in_sketch(&mut self, sketch: InstanceId, items: Vec<InstanceId>, label: String) {
        let mut moves = Vec::new();
        for id in items {
            let index = self.world.get(sketch).map_or(0, |p| p.children().len());
            let place = Place {
                parent: sketch,
                index,
            };
            if history::put(&mut self.world, id, Some(place)).is_ok() {
                moves.push(Move {
                    id,
                    before: None,
                    after: Some(place),
                });
            } else {
                let _ = self.world.destroy(id);
            }
        }
        self.history.record_tree(&mut self.world, label, moves);
        self.generate_frame();
    }

    /// A SketchHole at `at` on `sketch`, as wide, deep and shaped as the
    /// Hole tool's settings, selected, as one step.
    pub(super) fn add_sketch_hole(&mut self, sketch: InstanceId, at: DVec2) {
        let input = &self.viewport.sketch;
        let (diameter, depth) = (input.hole_diameter, input.hole_depth);
        let kind = crate::viewport::sketch::HOLE_TYPES[input.hole_type.min(2)];
        let name = tree::unique_name(&self.world, sketch, "Hole");
        let hole = self
            .world
            .create(ClassName::SketchHole)
            .expect("holes can be made");
        self.world.set_name(hole, &name).expect("just made");
        for (property, value) in [
            ("Position", vector2(at)),
            ("Diameter", number(diameter)),
            ("Depth", number(depth)),
            ("HoleType", item("SketchHoleType", kind)),
            ("HeadDiameter", number(diameter * 2.0)),
        ] {
            let _ = self.world.set_property(hole, property, value);
        }
        self.place_in_sketch(sketch, vec![hole], format!("Drill {name}"));
        self.select_from_viewport(Some(hole));
    }

    /// Cut Parts: `sketch`'s Cut Extrudes and holes cut out of every
    /// ordinary part they reach (Parts, MeshParts and unions in the
    /// Workspace; not sketch solids, which cut themselves), each made a
    /// UnionOperation holding the part as it was, as one undo step.
    pub(super) fn cut_parts(&mut self, sketch: InstanceId) {
        let tools = sketches::tools_of(&self.world, sketch);
        if tools.is_empty() {
            self.output.warning(
                "This sketch has nothing that cuts: add a hole, or set an Extrude to Cut.",
            );
            return;
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("Open or save a project first: the cut parts are saved in it.");
            return;
        };
        let before = self.world.clone();
        let (made, problems) = self.cut_reached_parts(&tools, &folder);
        for problem in problems {
            self.output
                .warning(format!("Could not cut a part: {problem}."));
        }
        if made.is_empty() {
            self.output
                .info("Cut Parts: the sketch's cuts don't reach any part, so nothing was changed.");
            return;
        }
        let label = format!(
            "Cut {} part{}",
            made.len(),
            if made.len() == 1 { "" } else { "s" }
        );
        self.history.record_world(&mut self.world, label, before);
        for (_, path) in &made {
            self.output.info(format!("Saved the cut part in {path}."));
        }
    }

    /// Cuts `tools` out of every ordinary part they reach, each made a
    /// UnionOperation saved in `folder` holding the part as it was, without
    /// an undo step: the unions made (with their files) and what went
    /// wrong.
    pub(super) fn cut_reached_parts(
        &mut self,
        tools: &[axcenity_mesh_edit::Mesh],
        folder: &std::path::Path,
    ) -> (Vec<(InstanceId, String)>, Vec<String>) {
        let reach: Vec<(Vec3, Vec3)> = tools.iter().map(|tool| tool.bounds()).collect();
        let targets: Vec<InstanceId> = self
            .world
            .descendants_iter(self.world.workspace())
            .filter(|&id| cuttable(&self.world, id))
            .filter(|&id| {
                rough_box(&self.world, id).is_some_and(|b| {
                    reach
                        .iter()
                        .any(|&r| axcenity_mesh_edit::profile::boxes_meet(b, r))
                })
            })
            .collect();
        let mut made = Vec::new();
        let mut problems = Vec::new();
        for part in targets {
            let solid = match axcenity_mesh_edit::solid_of_with(
                &self.world,
                &self.assets,
                part,
                super::group_mesh::built_in_embedded,
            ) {
                Ok(solid) => solid,
                Err(problem) => {
                    problems.push(problem);
                    continue;
                }
            };
            let (low, high) = solid.mesh.bounds();
            let corners = (0..8).map(|i| {
                let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
                let local = Vec3::new(
                    pick(1, low.x, high.x),
                    pick(2, low.y, high.y),
                    pick(4, low.z, high.z),
                );
                solid.position + solid.rotation * local
            });
            let exact = corners.fold(
                (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
                |(a, b), p| (a.min(p), b.max(p)),
            );
            let cuts: Vec<axcenity_mesh_edit::Solid> = tools
                .iter()
                .zip(&reach)
                .filter(|(_, r)| axcenity_mesh_edit::profile::boxes_meet(exact, **r))
                .map(|(tool, _)| axcenity_mesh_edit::Solid {
                    name: "cut".to_owned(),
                    mesh: tool.clone(),
                    looks: solid.looks.first().cloned().into_iter().collect(),
                    position: Vec3::ZERO,
                    rotation: Quat::IDENTITY,
                    notes: Vec::new(),
                })
                .collect();
            if cuts.is_empty() {
                continue;
            }
            let volume = solid.mesh.volume();
            let combined = match axcenity_mesh_edit::combine(
                std::slice::from_ref(&solid),
                &cuts,
                axcenity_mesh_edit::Operation::Union,
            ) {
                Ok(combined) => combined,
                Err(problem) => {
                    problems.push(format!("{}: {problem}", solid.name));
                    continue;
                }
            };
            // A tool that only grazed the part's box leaves it whole.
            if (combined.mesh.volume() - volume).abs() <= volume.abs() * 1e-5 {
                continue;
            }
            let Some(place) = history::place_of(&self.world, part) else {
                continue;
            };
            let base = format!("{} Cut", solid.name);
            match self.make_union(folder, place, &base, &combined, &[part]) {
                Ok((union, path)) => made.push((union, path)),
                Err(problem) => problems.push(problem),
            }
        }
        (made, problems)
    }

    /// Adds a Sweep, Revolve or Loft (`class`) to `sketch`, selected, as
    /// one step: the panel then picks a Sweep's Spline or a Loft's other
    /// sketch.
    /// Rounds every corner of the Path profile `profile` by `radius` (each
    /// SketchPoint's CornerRadius), as one step merged while a drag lasts.
    pub(super) fn round_path_corners(&mut self, profile: InstanceId, radius: f64) {
        let Some(instance) = self.world.get(profile) else {
            return;
        };
        let name = instance.name().to_owned();
        let edits: Vec<(InstanceId, Vec<Edit>)> = instance
            .children()
            .iter()
            .filter(|&&id| {
                self.world
                    .get(id)
                    .is_some_and(|p| p.class() == ClassName::SketchPoint)
            })
            .map(|&id| (id, vec![Edit::Property("CornerRadius", number(radius))]))
            .collect();
        if edits.is_empty() {
            return;
        }
        self.change_many(
            Field::Property("CornerRadius"),
            format!("Round the corners of {name}"),
            edits,
        );
        self.generate_frame();
    }

    /// `moulding`'s profile drawn on `sketch` as a Path, its points
    /// editable, with a Sweep if the sketch has nothing to make a solid
    /// with yet, as one step. The profile is selected.
    pub(super) fn add_sketch_moulding(&mut self, sketch: InstanceId, moulding: sketches::Moulding) {
        let profile = self.new_profile(sketch, &moulding.shape(), moulding.name());
        let mut items = vec![profile];
        let makes = self.world.get(sketch).is_some_and(|s| {
            s.children().iter().any(|&c| {
                self.world
                    .get(c)
                    .is_some_and(|c| matches!(c.class(), ClassName::Extrude | ClassName::Sweep))
            })
        });
        if !makes {
            let sweep = self
                .world
                .create(ClassName::Sweep)
                .expect("sweeps can be made");
            self.world.set_name(sweep, "Sweep").expect("just made");
            items.push(sweep);
        }
        let label = format!("Draw {}", moulding.label());
        self.place_in_sketch(sketch, items, label);
        self.select_from_viewport(Some(profile));
    }

    /// Turns the camera to look straight at `sketch`'s plane, from above
    /// it (its up side).
    fn look_at_sketch(&mut self, sketch: InstanceId) {
        let outlines = sketches::outlines(&self.world, sketch);
        let points: Vec<DVec2> = outlines
            .iter()
            .flat_map(|(_, o)| o.iter().copied())
            .collect();
        let (low, high) = points.iter().fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(low, high), p| (low.min(*p), high.max(*p)),
        );
        let (middle, size) = if points.is_empty() {
            (DVec2::ZERO, 20.0)
        } else {
            ((low + high) / 2.0, (high - low).max_element().max(8.0))
        };
        let center = sketches::to_world(&self.world, sketch, middle, 0.0);
        let (_, turn) = sketches::frame(&self.world, sketch);
        self.viewport.swing_to(crate::viewport::sketch::facing(
            center,
            turn,
            size as f32 / 2.0,
        ));
    }

    /// The Sketch panel, at the top of the viewport while a sketch is
    /// edited (or a new one is being placed): the step being done
    /// (`sketches/steps.rs`), then More options.
    pub(super) fn sketch_panel(&mut self, ctx: &egui::Context, viewport: egui::Rect) {
        let placing = self.viewport.sketch.placing && !self.playing();
        let sketch = self.sketch_editing();
        // Left the sketch a solid was being made from: it's kept.
        if let Some(shaped) = self.shaping.as_ref().map(|s| s.sketch)
            && sketch != Some(shaped)
        {
            self.confirm_shaping();
        }
        // Left a New Sketch with nothing drawn: it's taken away.
        if let Some((placed, _)) = self.viewport.sketch.placed
            && sketch != Some(placed)
            && !placing
        {
            self.drop_if_empty(placed);
            self.viewport.sketch.placed = None;
        }
        if let Some(sketch) = sketch {
            self.viewport.sketch.active = Some(sketch);
        }
        self.viewport.sketch.shaping = sketch.is_some_and(|s| self.shaping(s));
        if sketch.is_none() && !placing {
            // Left some other way than Finish: the camera stays.
            self.viewport.sketch.camera_before = None;
            return;
        }
        if self.layout.is_open(Pane::Sketch) {
            return;
        }
        let menu = super::tool_panel::ToolMenu {
            pane: Pane::Sketch,
            width: PANEL_WIDTH,
            start: super::tool_panel::Start::TopCenter,
        };
        self.tool_menu(
            ctx,
            viewport,
            menu,
            |app, ui| app.sketch_menu_heading(ui),
            |app, ui| app.sketch_menu_rows(ui),
        );
    }

    /// The Sketch tab: the Sketch menu, docked.
    pub(super) fn sketch_pane(&mut self, ui: &mut egui::Ui) {
        let placing = self.viewport.sketch.placing && !self.playing();
        if self.sketch_editing().is_none() && !placing {
            Self::tool_menu_waiting(
                ui,
                tr("Click New Sketch, or select a sketch or anything in one, to draw on it here."),
            );
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            self.sketch_menu_heading(ui);
            ui.separator();
            self.sketch_menu_rows(ui);
        });
    }

    /// The Sketch menu's name in its header: which step, and which sketch.
    fn sketch_menu_heading(&mut self, ui: &mut egui::Ui) {
        let placing = self.viewport.sketch.placing && !self.playing();
        let sketch = self.sketch_editing();
        let step = steps::step_of(&self.world, sketch, self.selected, placing);
        let name = sketch
            .and_then(|s| self.world.get(s))
            .map_or(String::new(), |s| s.name().to_owned());
        let cut = self
            .selected
            .map(|id| axcenity_core::spline::generator_of(&self.world, id).unwrap_or(id))
            .and_then(|id| self.world.get(id))
            .is_some_and(|f| f.class() == ClassName::Extrude && sketches::is_cut(f));
        super::tool_panel::heading(ui, icons::PENCIL_RULER, &steps::title(step, &name, cut));
    }

    /// The Sketch menu's rows (its step strip and sentence, then the
    /// step's own rows), over the Scene view or in its tab, and what they
    /// ask for done.
    fn sketch_menu_rows(&mut self, ui: &mut egui::Ui) {
        let placing = self.viewport.sketch.placing && !self.playing();
        let sketch = self.sketch_editing();
        let extrude = sketch.and_then(|s| shown_extrude(&self.world, s, self.selected));
        let sweep = sketch.and_then(|s| shown_of(&self.world, s, self.selected, ClassName::Sweep));
        let revolve =
            sketch.and_then(|s| shown_of(&self.world, s, self.selected, ClassName::Revolve));
        let loft = sketch.and_then(|s| shown_of(&self.world, s, self.selected, ClassName::Loft));
        let mut other_sketches: Vec<(InstanceId, String)> = self
            .world
            .all_of(ClassName::Sketch)
            .filter(|&id| Some(id) != sketch)
            .filter_map(|id| Some((id, self.world.get(id)?.name().to_owned())))
            .collect();
        other_sketches.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        let mut splines: Vec<(InstanceId, String)> = self
            .world
            .all_of(ClassName::Spline)
            .filter_map(|id| Some((id, self.world.get(id)?.name().to_owned())))
            .collect();
        splines.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        let profile = self.selected.filter(|&id| {
            self.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::SketchProfile)
        });
        let point = self.selected.filter(|&id| {
            self.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::SketchPoint)
        });
        let hole = self.selected.filter(|&id| {
            self.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::SketchHole)
        });
        // What the Pattern row sets out copies of: the picked feature or
        // hole of this sketch (or the one whose Body is picked), else the
        // Extrude shown.
        let pattern_target = sketch.and_then(|s| {
            let picked = self
                .selected
                .map(|id| axcenity_core::spline::generator_of(&self.world, id).unwrap_or(id));
            picked
                .filter(|&id| {
                    self.world.get(id).is_some_and(|i| {
                        i.parent() == Some(s)
                            && matches!(
                                i.class(),
                                ClassName::Extrude
                                    | ClassName::Sweep
                                    | ClassName::Revolve
                                    | ClassName::Loft
                                    | ClassName::SketchHole
                            )
                    })
                })
                .or(extrude)
        });
        // Whose formulas the Formulas row shows: the picked item of this
        // sketch (a shape, point, feature or hole, or the solid's feature),
        // else the sketch itself.
        let formula_target = sketch.map(|s| {
            self.selected
                .map(|id| axcenity_core::spline::generator_of(&self.world, id).unwrap_or(id))
                .filter(|&id| {
                    crate::viewport::sketch::editing(&self.world, Some(id)) == Some(s)
                        && self.world.get(id).is_some_and(|i| {
                            sketches::formulas::FORMULA_CLASSES.contains(&i.class())
                        })
                })
                .unwrap_or(s)
        });
        let parameters = sketch
            .map(|s| sketches::formulas::parameters(&self.world, s))
            .unwrap_or_default();
        let cuts = sketch.is_some_and(|s| {
            self.world.get(s).is_some_and(|s| {
                s.children().iter().any(|&c| {
                    self.world.get(c).is_some_and(|c| {
                        c.class() == ClassName::SketchHole
                            || (c.class() == ClassName::Extrude && sketches::is_cut(c))
                    })
                })
            })
        });
        let step = steps::step_of(&self.world, sketch, self.selected, placing);
        let has_shapes = sketch.is_some_and(|s| !sketches::outlines(&self.world, s).is_empty());
        // The feature being shaped is a Cut (an Extrude that cuts).
        let shaping_cut = self
            .selected
            .map(|id| axcenity_core::spline::generator_of(&self.world, id).unwrap_or(id))
            .and_then(|id| self.world.get(id))
            .is_some_and(|f| f.class() == ClassName::Extrude && sketches::is_cut(f));
        let world = &self.world;
        let input = &mut self.viewport.sketch;
        let mut ask = PanelAsk::default();
        steps::header(ui, step, (has_shapes, shaping_cut), &mut ask);
        if placing {
            if ui.button("Cancel").tip("Stop: no new sketch.").clicked() {
                input.placing = false;
            }
            return;
        }
        let rows = panel::Rows {
            world,
            sketch,
            extrude,
            sweep,
            revolve,
            loft,
            splines: &splines,
            other_sketches: &other_sketches,
            parameters: &parameters,
            formula_target,
            pattern_target,
            profile,
            point,
            hole,
            cuts,
        };
        steps::body(ui, step, rows, input, &mut ask);
        for (id, property, value) in ask.edits {
            self.set_sketch_property(id, property, value);
        }
        let Some(sketch) = sketch else {
            return;
        };
        if ask.look_at {
            self.look_at_sketch(sketch);
        }
        if ask.add_extrude {
            self.make_from_sketch(sketch, ClassName::Extrude, false);
        }
        if ask.add_cut {
            self.make_from_sketch(sketch, ClassName::Extrude, true);
        }
        if let Some(extrude) = ask.through_all {
            self.begin_shaping(sketch);
            self.cut_through_all(extrude);
        }
        if ask.cancel {
            self.cancel_shaping();
        }
        if ask.new_sketch {
            self.finish_sketch(sketch);
            self.start_sketch();
            return;
        }
        if ask.cut_parts {
            self.cut_parts(sketch);
        }
        if let Some((owner, name, value)) = ask.parameter {
            self.apply(owner, Edit::Attribute(name, Some(Value::Number(value))));
        }
        if let Some((profile, radius)) = ask.round_corners {
            self.round_path_corners(profile, radius);
        }
        if ask.add_sweep {
            self.make_from_sketch(sketch, ClassName::Sweep, false);
        }
        if ask.sweep_around {
            self.start_sweep_around(sketch);
        }
        if ask.add_revolve {
            self.make_from_sketch(sketch, ClassName::Revolve, false);
        }
        if ask.add_loft {
            self.make_from_sketch(sketch, ClassName::Loft, false);
        }
        if let Some(moulding) = ask.moulding {
            self.add_sketch_moulding(sketch, moulding);
        }
        if ask.finish {
            self.finish_sketch(sketch);
        }
        if ask.edit_sketch {
            self.edit_sketch(sketch);
        }
        if ask.done {
            self.confirm_shaping();
            self.viewport.sketch.stop();
            self.viewport.sketch.tool = SketchTool::Select;
            self.viewport.sketch.active = None;
            self.select_from_viewport(None);
        }
    }

    /// Edit Sketch: back to drawing `sketch`'s shapes, with the Select
    /// tool, the camera turned to face it (Finish turns it back).
    pub(super) fn edit_sketch(&mut self, sketch: InstanceId) {
        self.viewport.sketch.stop();
        self.viewport.sketch.tool = SketchTool::Select;
        self.select_from_viewport(Some(sketch));
        self.viewport.sketch.camera_before = Some(self.viewport.fly_camera());
        self.look_at_sketch(sketch);
    }

    /// Finish: stop sketching and select the sketch's solid (its Extrude),
    /// with the camera back where it was before it turned to the sketch.
    pub(super) fn finish_sketch(&mut self, sketch: InstanceId) {
        self.confirm_shaping();
        self.viewport.sketch.stop();
        self.viewport.sketch.tool = SketchTool::Select;
        self.viewport.sketch.active = None;
        if let Some(camera) = self.viewport.sketch.camera_before.take() {
            self.viewport.swing_to(camera);
        }
        self.drop_if_empty(sketch);
        let made = self.world.get(sketch).is_some_and(|s| {
            s.children().iter().any(|&c| {
                self.world
                    .get(c)
                    .is_some_and(|c| sketches::is_feature(c.class()))
            })
        });
        // A solid made from it is selected; a flat sketch is left as it
        // is, to come back to (click its shapes, or pick it in the
        // Explorer).
        let select = made
            .then(|| shown_extrude(&self.world, sketch, None))
            .flatten();
        self.select_from_viewport(select);
    }

    /// Bake: each of `sketch`'s solids saved as
    /// `assets/models/<name>.sketch.glb` (with its collision pieces) and
    /// kept as a MeshPart, in a Model named after the sketch where it was,
    /// and the sketch removed, as one undo step. The files stay on undo,
    /// as a Fracture's pieces do.
    pub(super) fn bake_sketch(&mut self, sketch: InstanceId) {
        if self.playing() {
            return;
        }
        self.generate_frame();
        let Some(instance) = self.world.get(sketch) else {
            return;
        };
        let name = instance.name().to_owned();
        let Some(holder) = instance.parent() else {
            return;
        };
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("Open or save a project first: the sketch's solids are saved in it.");
            return;
        };
        let extrudes: Vec<InstanceId> = instance
            .children()
            .iter()
            .copied()
            .filter(|&id| {
                self.world.get(id).is_some_and(|i| {
                    matches!(
                        i.class(),
                        ClassName::Extrude
                            | ClassName::Sweep
                            | ClassName::Revolve
                            | ClassName::Loft
                    )
                })
            })
            .collect();
        // Each Extrude's, Sweep's, Revolve's and Loft's Body and the model
        // it draws.
        let mut bodies = Vec::new();
        for extrude in extrudes {
            let Some(&body) = self.world.get(extrude).and_then(|e| e.children().first()) else {
                continue;
            };
            let Some(model) = self
                .world
                .get(body)
                .and_then(|b| b.property("MeshId"))
                .and_then(Value::as_str)
                .and_then(|id| self.assets.model_blocking(id))
            else {
                continue;
            };
            let extrude_name = self.world.get(extrude).map_or("", |e| e.name()).to_owned();
            bodies.push((body, model, extrude_name));
        }
        if bodies.is_empty() {
            self.output.warning(format!(
                "{name} hasn't made a solid to bake: draw a closed shape and give it an Extrude, or a Sweep along a Spline."
            ));
            return;
        }
        let mut files = Vec::new();
        for (_, model, extrude_name) in &bodies {
            let file_name = if bodies.len() > 1 {
                format!("{name} {extrude_name}")
            } else {
                name.clone()
            };
            match axcenity_mesh_edit::save_model(&folder, &self.assets, &file_name, "sketch", model)
            {
                Ok(path) => files.push(path),
                Err(problem) => {
                    self.output.warning(problem);
                    return;
                }
            }
        }
        let before = self.world.clone();
        let model = self
            .world
            .create(ClassName::Model)
            .expect("a Model can be made");
        for ((body, _, extrude_name), file) in bodies.iter().zip(&files) {
            let _ = self
                .world
                .set_property(*body, "MeshId", Value::String(file.clone()));
            let _ = self.world.set_name(*body, extrude_name);
            let _ = self.world.set_parent(*body, Some(model));
        }
        let index = self
            .world
            .get(holder)
            .and_then(|h| h.children().iter().position(|&c| c == sketch))
            .unwrap_or(0);
        let _ = self.world.destroy(sketch);
        let unique = tree::unique_name(&self.world, holder, &name);
        self.world.set_name(model, unique).expect("just made");
        let _ = self.world.set_parent_at(model, holder, index);
        self.history
            .record_world(&mut self.world, format!("Bake {name}"), before);
        self.select_from_viewport(Some(model));
        self.output.info(format!(
            "Baked {name}: {} saved in {}. Open it in the Model Studio to keep shaping it.",
            if files.len() == 1 {
                "its solid"
            } else {
                "its solids"
            },
            files.join(", ")
        ));
    }
}

/// A picked path point's constraints on the stretch to the next point
/// (Lock, Length), whether it's Fixed, and its corner's radius.
fn point_settings(
    ui: &mut egui::Ui,
    id: InstanceId,
    instance: &axcenity_core::Instance,
    edits: &mut Vec<(InstanceId, &'static str, Value)>,
) {
    let read = |name| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(0.0)
    };
    ui.label(theme::with_icon(icons::DOT_OUTLINE, instance.name()));
    ui.label("To the next point");
    let lock = item_of(instance, "Lock", "None");
    for (name, label, tip) in [
        (
            "None",
            "Free",
            "The stretch to the next point can go any way.",
        ),
        (
            "Horizontal",
            "Horizontal",
            "Keep the stretch to the next point along the sketch's X.",
        ),
        (
            "Vertical",
            "Vertical",
            "Keep the stretch to the next point along the sketch's Y.",
        ),
    ] {
        if ui.selectable_label(lock == name, label).tip(tip).clicked() {
            edits.push((id, "Lock", item("SketchLock", name)));
        }
    }
    if let Some(length) = size_box(
        ui,
        "Length",
        read("Length"),
        0.0..=100_000.0,
        "Keep the stretch to the next point this long, in units (0 for any). The other points move to fit; drag one and the rest follow.",
    ) {
        edits.push((id, "Length", number(length)));
    }
    let mut fixed = instance.property("Fixed") == Some(&Value::Bool(true));
    if ui
        .checkbox(&mut fixed, "Fixed")
        .tip("Never move this point to keep the constraints: the others move instead.")
        .changed()
    {
        edits.push((id, "Fixed", Value::Bool(fixed)));
    }
    if let Some(radius) = size_box(
        ui,
        "Corner",
        read("CornerRadius"),
        0.0..=100_000.0,
        "Round the corner at this point by an arc of this radius (0 for sharp).",
    ) {
        edits.push((id, "CornerRadius", number(radius)));
    }
}

/// The sketch's parameters (number attributes of it and the Models it's
/// in, nearest first), each a box to set it, and a name box to add one.
fn parameter_settings(
    ui: &mut egui::Ui,
    sketch: InstanceId,
    parameters: &[(String, f64, InstanceId)],
    new_name: &mut String,
    ask: &mut PanelAsk,
) {
    ui.label(theme::with_icon(icons::SLIDERS_HORIZONTAL, "Parameters"))
        .tip("Named sizes formulas work from: number attributes of the sketch or of the Models it's in (the nearest wins). Change one and every setting worked out from it follows, in scripts too (SetAttribute).");
    for (name, value, owner) in parameters {
        ui.label(name);
        let mut v = *value;
        if ui
            .add(egui::DragValue::new(&mut v).speed(0.05).max_decimals(3))
            .tip(if *owner == sketch {
                "A parameter of this sketch."
            } else {
                "A parameter of a Model this sketch is in."
            })
            .changed()
        {
            ask.parameter = Some((*owner, name.clone(), v));
        }
    }
    let typed = ui.add(
        egui::TextEdit::singleline(new_name)
            .hint_text("New name")
            .desired_width(80.0),
    );
    let name = new_name.trim().to_owned();
    let usable = !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !parameters.iter().any(|(n, ..)| *n == name);
    let entered = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let clicked = ui
        .add_enabled(usable, egui::Button::new(theme::with_icon(icons::PLUS, "Add")))
        .tip("Add a parameter of this name to the sketch, at 1. Names are letters, digits and _, starting with a letter.")
        .clicked();
    if clicked || (entered && usable) {
        ask.parameter = Some((sketch, name, 1.0));
        new_name.clear();
    }
}

/// The picked item's Formulas, one line a setting, applied when typing
/// stops (Enter on the last line, or a click away).
fn formula_settings(
    ui: &mut egui::Ui,
    id: InstanceId,
    instance: &axcenity_core::Instance,
    typing: &mut Option<(InstanceId, String)>,
    edits: &mut Vec<(InstanceId, &'static str, Value)>,
) {
    let saved = instance
        .property("Formulas")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    ui.label(theme::with_icon(icons::FUNCTION, "Formulas"))
        .tip("Settings worked out from parameters, one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Set a setting by hand and its formula goes.");
    ui.label(egui::RichText::new(instance.name()).weak());
    if typing.as_ref().is_none_or(|(of, _)| *of != id) {
        *typing = Some((id, saved.clone()));
    }
    let Some((_, text)) = typing.as_mut() else {
        return;
    };
    let response = ui.add(
        egui::TextEdit::multiline(text)
            .hint_text("Distance = Height * 2")
            .desired_rows(1)
            .desired_width(260.0),
    );
    if response.lost_focus() && *text != saved {
        edits.push((id, "Formulas", Value::String(text.clone())));
    }
    if !response.has_focus() && !response.lost_focus() && *text != saved {
        // Changed elsewhere (undo, a script): show what it is now.
        *text = saved;
    }
}

/// The axes (0 X, 1 Y, 2 Z) of a Vector2 or Vector3 setting that `new`
/// changes from `old`.
pub(super) fn changed_axes(old: Option<&Value>, new: &Value) -> Vec<usize> {
    let axes = |v: &Value| -> Vec<f32> {
        match v {
            Value::Vector2(v) => vec![v.x, v.y],
            Value::Vector3(v) => vec![v.x, v.y, v.z],
            _ => Vec::new(),
        }
    };
    let (old, new) = (old.map(axes).unwrap_or_default(), axes(new));
    (0..new.len())
        .filter(|&k| old.get(k) != new.get(k))
        .collect()
}

/// The corner radius a Path profile's points show (its first point's),
/// or `None` for another shape.
fn path_corners(world: &World, instance: &axcenity_core::Instance) -> Option<f64> {
    if !matches!(instance.property("Shape"), Some(Value::EnumItem(e)) if e.item == "Path") {
        return None;
    }
    let first = instance
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .find(|p| p.class() == ClassName::SketchPoint)?;
    Some(
        first
            .property("CornerRadius")
            .and_then(Value::as_number)
            .unwrap_or(0.0),
    )
}

/// An enum setting's item on `instance`, or `default`.
fn item_of(instance: &axcenity_core::Instance, name: &str, default: &str) -> String {
    match instance.property(name) {
        Some(Value::EnumItem(e)) => e.item.clone(),
        _ => default.to_owned(),
    }
}

/// A box to type a length (units) in, `None` unless it changed.
fn size_box(
    ui: &mut egui::Ui,
    label: &str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    tip: &str,
) -> Option<f64> {
    if !label.is_empty() {
        ui.label(label);
    }
    let mut value = value;
    length_box(ui, &mut value, range)
        .tip(tip)
        .changed()
        .then_some(value)
}

/// A box for a length in units, shown in the unit chosen for lengths
/// (Settings > Viewport > Units), where a number typed without a unit is
/// in that unit and `30cm` or `2'` works too. `changed()` when it changed.
fn length_box(
    ui: &mut egui::Ui,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> egui::Response {
    let current = *value;
    let drag = egui::DragValue::new(value)
        .range(range)
        .speed(0.05)
        .max_decimals(3)
        .suffix(axcenity_editor_kit::lengths::box_suffix());
    axcenity_editor_kit::number_math::add_length(ui, drag, current).0
}

/// A box for an angle in degrees, `None` unless it changed.
fn angle_box(
    ui: &mut egui::Ui,
    label: &str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    tip: &str,
) -> Option<f64> {
    ui.label(label);
    let mut value = value;
    ui.add(
        egui::DragValue::new(&mut value)
            .range(range)
            .speed(0.25)
            .suffix("°")
            .max_decimals(2),
    )
    .tip(tip)
    .changed()
    .then_some(value)
}

/// The Extrude's edge finish (sharp, rounded or bevelled, how big, on
/// which caps) and its hollow (the wall's thickness, the open ends).
fn finish_settings(
    ui: &mut egui::Ui,
    id: InstanceId,
    instance: &axcenity_core::Instance,
    edits: &mut Vec<(InstanceId, &'static str, Value)>,
) {
    let read = |name| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(0.0)
    };
    ui.label(theme::with_icon(icons::SQUARE_HALF, "Edges"));
    let edges = item_of(instance, "Edges", "Sharp");
    for (name, label, tip) in [
        (
            "Sharp",
            "Sharp",
            "Leave the edges round the top and bottom sharp.",
        ),
        (
            "Fillet",
            "Round",
            "Round the edges round the top and bottom (a fillet).",
        ),
        (
            "Chamfer",
            "Bevel",
            "Cut the edges round the top and bottom off flat (a chamfer).",
        ),
    ] {
        if ui.selectable_label(edges == name, label).tip(tip).clicked() {
            edits.push((id, "Edges", item("ExtrudeEdges", name)));
        }
    }
    if edges != "Sharp" {
        if let Some(size) = size_box(
            ui,
            "Size",
            read("EdgeSize"),
            0.001..=100_000.0,
            "How far in the rounding or bevel reaches, in units.",
        ) {
            edits.push((id, "EdgeSize", number(size)));
        }
        let on = item_of(instance, "EdgesOn", "Both");
        for (name, label) in [
            ("Both", "Top and bottom"),
            ("Top", "Top"),
            ("Bottom", "Bottom"),
        ] {
            if ui.selectable_label(on == name, label).clicked() {
                edits.push((id, "EdgesOn", item("ExtrudeEdgeEnds", name)));
            }
        }
    }
    if axcenity_procedural::sketch::is_cut(instance) {
        return;
    }
    ui.separator();
    let thickness = read("ShellThickness");
    let mut hollow = thickness > 0.0;
    if ui
        .checkbox(&mut hollow, theme::with_icon(icons::CUBE, "Hollow"))
        .tip("Hollow the solid out to walls of a thickness, leaving an end open (a shell): a box, a cup, a tube.")
        .changed()
    {
        edits.push((id, "ShellThickness", number(if hollow { 0.25 } else { 0.0 })));
    }
    if hollow {
        if let Some(wall) = size_box(
            ui,
            "Wall",
            thickness,
            0.001..=100_000.0,
            "How thick its walls are, in units.",
        ) {
            edits.push((id, "ShellThickness", number(wall)));
        }
        let open = item_of(instance, "ShellOpen", "Top");
        ui.label("Open");
        for (name, label, tip) in [
            ("Top", "Top", "Open at the top: a box or a cup."),
            (
                "Bottom",
                "Bottom",
                "Open underneath: a cover or a lampshade.",
            ),
            ("Both", "Both ends", "Open at both ends: a tube or a frame."),
        ] {
            if ui.selectable_label(open == name, label).tip(tip).clicked() {
                edits.push((id, "ShellOpen", item("ShellOpen", name)));
            }
        }
    }
}

/// A sketch feature's or hole's pattern: none, or copies in a row, a
/// grid or round a circle, with their counts and spacing.
fn pattern_settings(
    ui: &mut egui::Ui,
    id: InstanceId,
    instance: &axcenity_core::Instance,
    edits: &mut Vec<(InstanceId, &'static str, Value)>,
) {
    let read = |name, default| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(default)
    };
    let vector_of = |name| match instance.property(name) {
        Some(Value::Vector2(v)) => DVec2::new(v.x.into(), v.y.into()),
        _ => DVec2::ZERO,
    };
    ui.label(theme::with_icon(icons::GRID_FOUR, "Pattern"))
        .tip("Copies of the picked feature or hole, set out on the sketch. Pick another (or its solid) to pattern it instead.");
    ui.label(egui::RichText::new(instance.name()).weak());
    let pattern = item_of(instance, "Pattern", "None");
    for (name, label, tip) in [
        ("None", "None", "Just the one."),
        (
            "Row",
            "Row",
            "Copies in a line, each a step on from the last.",
        ),
        (
            "Grid",
            "Grid",
            "Copies in rows and columns along the sketch's X and Y.",
        ),
        (
            "Circle",
            "Circle",
            "Copies turned round a point on the sketch.",
        ),
    ] {
        if ui
            .selectable_label(pattern == name, label)
            .tip(tip)
            .clicked()
        {
            edits.push((id, "Pattern", item("SketchPattern", name)));
        }
    }
    let count = |ui: &mut egui::Ui,
                 label: &str,
                 name: &'static str,
                 default: f64,
                 tip: &str,
                 edits: &mut Vec<(InstanceId, &'static str, Value)>| {
        ui.label(label);
        let mut n = read(name, default);
        if ui
            .add(
                egui::DragValue::new(&mut n)
                    .range(1.0..=f64::from(axcenity_mesh_edit::profile::MOST_COPIES))
                    .speed(0.1)
                    .max_decimals(0),
            )
            .tip(tip)
            .changed()
        {
            edits.push((id, name, Value::Number(n.round())));
        }
    };
    let pair = |ui: &mut egui::Ui,
                label: &str,
                name: &'static str,
                tip: &str,
                edits: &mut Vec<(InstanceId, &'static str, Value)>| {
        let v = vector_of(name);
        if let Some(x) = size_box(ui, label, v.x, -100_000.0..=100_000.0, tip) {
            edits.push((id, name, vector2(DVec2::new(x, v.y))));
        }
        if let Some(y) = size_box(ui, "", v.y, -100_000.0..=100_000.0, tip) {
            edits.push((id, name, vector2(DVec2::new(v.x, y))));
        }
    };
    match pattern.as_str() {
        "Row" => {
            count(
                ui,
                "Copies",
                "PatternCount",
                3.0,
                "How many, the original included.",
                edits,
            );
            pair(
                ui,
                "Step",
                "PatternSpacing",
                "How far each copy is from the one before, along the sketch's X and Y.",
                edits,
            );
        }
        "Grid" => {
            count(
                ui,
                "Across",
                "PatternCount",
                3.0,
                "How many along the sketch's X.",
                edits,
            );
            count(
                ui,
                "Rows",
                "PatternRows",
                2.0,
                "How many along the sketch's Y.",
                edits,
            );
            pair(
                ui,
                "Spacing",
                "PatternSpacing",
                "How far apart they are along the sketch's X and Y.",
                edits,
            );
        }
        "Circle" => {
            count(
                ui,
                "Copies",
                "PatternCount",
                3.0,
                "How many, the original included.",
                edits,
            );
            pair(
                ui,
                "Round",
                "PatternCenter",
                "The point on the sketch they turn round.",
                edits,
            );
            if let Some(angle) = angle_box(
                ui,
                "Angle",
                read("PatternAngle", 360.0),
                -360.0..=360.0,
                "How far round they go: 360 shares a whole turn out evenly; less puts a copy at each end.",
            ) {
                edits.push((id, "PatternAngle", number(angle)));
            }
        }
        _ => {}
    }
}

/// A picked hole's settings, to type exactly: its diameter and depth, its
/// type, and a counterbore's or countersink's head.
fn hole_sizes(
    ui: &mut egui::Ui,
    id: InstanceId,
    instance: &axcenity_core::Instance,
    edits: &mut Vec<(InstanceId, &'static str, Value)>,
) {
    let read = |name| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(0.0)
    };
    let mut size = |ui: &mut egui::Ui, label: &str, name: &'static str| {
        let mut value = read(name);
        ui.label(label);
        if length_box(ui, &mut value, 0.01..=1000.0).changed() {
            edits.push((id, name, number(value)));
        }
    };
    size(ui, "Diameter", "Diameter");
    size(ui, "Depth", "Depth");
    let kind = match instance.property("HoleType") {
        Some(Value::EnumItem(e)) => e.item.clone(),
        _ => "Simple".to_owned(),
    };
    let mut picked = None;
    for name in HOLE_TYPES {
        if ui.selectable_label(kind == name, name).clicked() {
            picked = Some(name);
        }
    }
    match kind.as_str() {
        "Counterbore" => {
            size(ui, "Head", "HeadDiameter");
            size(ui, "Head depth", "HeadDepth");
        }
        "Countersink" => {
            size(ui, "Head", "HeadDiameter");
            let angle = read("CountersinkAngle");
            let tip = "The cone's angle across, in degrees (90 or 82 for most screws).";
            if let Some(angle) = angle_box(ui, "Angle", angle, 0.01..=179.0, tip) {
                edits.push((id, "CountersinkAngle", number(angle)));
            }
        }
        _ => {}
    }
    if let Some(name) = picked {
        edits.push((id, "HoleType", item("SketchHoleType", name)));
    }
}

/// The picked SketchProfile's sizes as boxes to type in.
fn shape_sizes(
    ui: &mut egui::Ui,
    id: InstanceId,
    instance: &axcenity_core::Instance,
    edits: &mut Vec<(InstanceId, &'static str, Value)>,
) {
    let shape = match instance.property("Shape") {
        Some(Value::EnumItem(e)) => e.item.clone(),
        _ => return,
    };
    ui.label(theme::with_icon(icons::SHAPES, instance.name()));
    let number_of = |name| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(0.0)
    };
    let vector_of = |name| match instance.property(name) {
        Some(Value::Vector2(v)) => DVec2::new(v.x.into(), v.y.into()),
        _ => DVec2::ZERO,
    };
    let drag = |ui: &mut egui::Ui, label: &str, value: f64, min: f64| -> Option<f64> {
        ui.label(label);
        let mut value = value;
        ui.add(
            egui::DragValue::new(&mut value)
                .range(min..=100_000.0)
                .speed(0.05)
                .max_decimals(3),
        )
        .changed()
        .then_some(value)
    };
    match shape.as_str() {
        "Rectangle" | "Slot" => {
            let size = vector_of("Size");
            let (across, deep) = if shape == "Slot" {
                ("Length", "Width")
            } else {
                ("Width", "Depth")
            };
            if let Some(x) = drag(ui, across, size.x, 0.01) {
                edits.push((id, "Size", vector2(DVec2::new(x, size.y))));
            }
            if let Some(y) = drag(ui, deep, size.y, 0.01) {
                edits.push((id, "Size", vector2(DVec2::new(size.x, y))));
            }
            if shape == "Rectangle"
                && let Some(r) = drag(ui, "Corners", number_of("CornerRadius"), 0.0)
            {
                edits.push((id, "CornerRadius", number(r)));
            }
        }
        "Circle" | "Polygon" => {
            if let Some(r) = drag(ui, "Radius", number_of("Radius"), 0.01) {
                edits.push((id, "Radius", number(r)));
            }
            if shape == "Polygon"
                && let Some(n) = drag(ui, "Sides", number_of("Sides"), 3.0)
            {
                edits.push((id, "Sides", Value::Number(n.round())));
            }
        }
        _ => {
            ui.label("Drag its points, or set each SketchPoint in Properties.");
            return;
        }
    }
    if shape != "Circle"
        && let Some(r) = drag(ui, "Turn", number_of("Rotation"), -100_000.0)
    {
        edits.push((id, "Rotation", number(r)));
    }
}
