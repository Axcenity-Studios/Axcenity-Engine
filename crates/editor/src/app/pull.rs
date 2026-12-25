//! The Pull tool (`docs/editor/sketches.md`, Pull): a face the viewport
//! pulled (`viewport/pull.rs`) becomes a change to what it belongs to.
//! A part's face resizes the part, keeping the face across from it in
//! place; a sketch solid's top or bottom changes its Extrude's Distance
//! and Start Offset; its side moves that side of the shape it's made from;
//! a flat sketch shape gets an Extrude, and pushed into the part it's
//! drawn on, cuts into it. A floor plan wall's side moves the wall, its
//! top changes its Height and a free end its length. With Ctrl the face stays and a new solid is
//! made from it. Each pull is one undo step; a distance typed straight
//! after a pull changes that pull instead of making another.

use axcenity_core::spline::TangentMode;
use axcenity_core::{Vector2, Vector3};
use axcenity_editor_tools::pull as math;
use axcenity_locale::tr;
use axcenity_mesh_edit::profile::Shape;
use axcenity_procedural::plan_faces::{self, WallFace};
use axcenity_procedural::plan_sketches;
use axcenity_procedural::sketch as sketches;
use axcenity_render::glam::{DVec2, Vec3};

use super::*;
use crate::gizmo::Pose;
use crate::viewport::pull::{Face, PullAction, Target, up_or_down};

/// The Pull tool while it's on.
#[derive(Clone, Debug, Default)]
pub(crate) struct PullTool {
    /// The last pull, for a double click (as far again) and a distance
    /// typed after it (that pull, that far instead).
    last: Option<LastPull>,
}

#[derive(Clone, Debug)]
struct LastPull {
    face: Face,
    distance: f32,
    copy: bool,
    /// The undo step it made.
    step: u64,
}

/// What a pull made, if it made something new to select.
struct Pulled {
    label: String,
    select: Option<InstanceId>,
    /// A cut to make in the parts the new solid reaches: the sketch it's in.
    cut: Option<InstanceId>,
}

impl Pulled {
    fn label(label: String) -> Self {
        Self {
            label,
            select: None,
            cut: None,
        }
    }
}

impl EditorApp {
    /// Shape > Sketch > Pull: on, or off again.
    pub(super) fn toggle_pull_tool(&mut self) {
        self.viewport.pull.stop();
        if self.pull_tool.take().is_some() {
            return;
        }
        // One tool that takes the left button at a time.
        self.put_left_button_tools_away();
        self.pull_tool = Some(PullTool::default());
        self.output.info(tr(
            "Pull: drag a flat face to pull it out or push it in, or click it and click again \
             where it should go. Type a distance and press Enter for an exact one. Hold Ctrl \
             to make a new solid from the face, Shift to pull freely, and double-click a face \
             to pull it as far as the last one. Esc puts the tool away.",
        ));
    }

    /// What the Pull tool did in the viewport.
    pub(super) fn pull_action(&mut self, action: PullAction) {
        if self.pull_tool.is_none() || self.playing() {
            return;
        }
        let last = self.pull_tool.as_ref().and_then(|tool| tool.last.clone());
        match action {
            PullAction::Stop => {
                self.pull_tool = None;
                self.viewport.pull.stop();
            }
            PullAction::Pull {
                face,
                distance,
                copy,
            } => self.pull(face, distance, copy),
            PullAction::Repeat { face, copy } => match last {
                Some(last) => self.pull(face, last.distance, copy),
                None => self.output.info(tr(
                    "Pull: a double click pulls a face as far as the last pull went. Pull a \
                     face first.",
                )),
            },
            PullAction::Retype(distance) => {
                // Only while the last pull is still the newest step.
                let newest = self.history.step_numbers().0.first().copied();
                match last.filter(|last| Some(last.step) == newest) {
                    Some(last) if self.step_world(true) => {
                        self.pull(last.face, distance, last.copy)
                    }
                    _ => self.output.info(tr(
                        "Pull: type a distance while pulling a face, or straight after a pull \
                         to change how far it went.",
                    )),
                }
            }
        }
    }

    /// Pulls `face` `distance` out (in when less than 0), as one undo step.
    pub(super) fn pull(&mut self, face: Face, distance: f32, copy: bool) {
        if distance == 0.0 {
            return;
        }
        let before = self.world.clone();
        let pulled = match self.pull_face(&face, distance, copy) {
            Ok(pulled) => pulled,
            Err(problem) => {
                self.output.warning(format!("Pull: {problem}"));
                return;
            }
        };
        // A solid being made from the sketch cuts the parts it reaches
        // once it's kept (`app/shaping.rs`), so its depth can change first.
        if let Some(sketch) = pulled.cut.filter(|&sketch| !self.shaping(sketch)) {
            let tools = sketches::tools_of(&self.world, sketch);
            let folder = self.project.as_ref().map(|project| project.folder.clone());
            if let Some(folder) = folder {
                let (made, problems) = self.cut_reached_parts(&tools, &folder);
                for problem in problems {
                    self.output
                        .warning(format!("Could not cut a part: {problem}."));
                }
                for (_, path) in &made {
                    self.output.info(format!("Saved the cut part in {path}."));
                }
            }
        }
        self.history
            .record_world(&mut self.world, pulled.label, before);
        self.history.seal();
        if let Some(id) = pulled.select {
            self.select_from_viewport(Some(id));
        }
        self.generate_frame();
        let step = self.history.last_number();
        if let Some(tool) = self.pull_tool.as_mut() {
            tool.last = Some(LastPull {
                face,
                distance,
                copy,
                step,
            });
        }
    }

    /// Makes the change a pull of `face` makes, without an undo step.
    /// Nothing changes when it says why it can't.
    fn pull_face(&mut self, face: &Face, distance: f32, copy: bool) -> Result<Pulled, String> {
        let too_thin = || {
            format!(
                "that would leave it thinner than {}.",
                axcenity_editor_kit::lengths::text(math::THINNEST)
            )
        };
        let gone = || "what was pulled isn't there any more.".to_owned();
        match face.target {
            Target::Part { part, axis, side } => {
                let instance = self.world.get(part).ok_or_else(gone)?;
                let pose = Pose::of(instance).ok_or_else(gone)?;
                let name = instance.name().to_owned();
                let parent = instance.parent();
                let pulled = if copy {
                    math::pulled_copy
                } else {
                    math::pulled_box
                };
                let (size, middle) = pulled(
                    pose.position,
                    pose.rotation,
                    pose.size,
                    (axis, side),
                    distance,
                )
                .ok_or_else(too_thin)?;
                let target = if copy {
                    let made = self.world.duplicate(part).map_err(|e| e.to_string())?;
                    // Just the part: its scripts and the like stay with
                    // the original.
                    let children = self.world.get(made).map(|m| m.children().to_vec());
                    for child in children.unwrap_or_default() {
                        let _ = self.world.destroy(child);
                    }
                    let _ = self.world.set_parent(made, parent);
                    if let Some(parent) = parent {
                        let name = tree::unique_name(&self.world, parent, &name);
                        let _ = self.world.set_name(made, &name);
                    }
                    made
                } else {
                    part
                };
                let vector = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
                let _ = self.world.set_property(target, "Size", vector(size));
                let _ = self.world.set_property(target, "Position", vector(middle));
                Ok(if copy {
                    Pulled {
                        label: format!("Pull a new part from {name}"),
                        select: Some(target),
                        cut: None,
                    }
                } else {
                    Pulled::label(format!("Pull {name}"))
                })
            }
            Target::Cap { extrude, end } => {
                let sketch = sketches::sketch_of(&self.world, extrude).ok_or_else(gone)?;
                let instance = self.world.get(extrude).ok_or_else(gone)?;
                let name = instance.name().to_owned();
                let number = |name, default| {
                    instance
                        .property(name)
                        .and_then(Value::as_number)
                        .unwrap_or(default)
                };
                let symmetric = matches!(instance.property("Direction"),
                    Some(Value::EnumItem(item)) if item.item == "Symmetric");
                let (length, start) = (number("Distance", 4.0), number("StartOffset", 0.0));
                let up = up_or_down(&self.world, sketch, face.normal);
                let shift = f64::from(distance) * up;
                if copy {
                    if shift.abs() < math::THINNEST {
                        return Err(too_thin());
                    }
                    let (low, high) = math::cap_heights(symmetric, length, start);
                    let height = if up > 0.0 {
                        low.max(high)
                    } else {
                        low.min(high)
                    };
                    let (copy, made) = self.copy_sketch_with_extrude(sketch, height, shift)?;
                    let copy_name = self.world.get(copy).map_or("", |c| c.name()).to_owned();
                    return Ok(Pulled {
                        label: format!("Pull {copy_name} from {name}"),
                        select: Some(made),
                        cut: None,
                    });
                }
                let (length, start) = math::pulled_cap(symmetric, (length, start), end, shift)
                    .ok_or_else(too_thin)?;
                // Pushed through its sketch into the solid under it: a Cut.
                let cuts = crate::viewport::pull::turns_into_cut(&self.world, extrude, length);
                set_by_hand(&mut self.world, extrude, "Distance", Value::Number(length));
                set_by_hand(
                    &mut self.world,
                    extrude,
                    "StartOffset",
                    Value::Number(start),
                );
                if cuts {
                    let cut = Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "ExtrudeOperation".into(),
                        item: "Cut".into(),
                    });
                    set_by_hand(&mut self.world, extrude, "Operation", cut);
                    return Ok(Pulled {
                        label: format!("Cut {name} into what's under it"),
                        select: Some(extrude),
                        cut: Some(sketch),
                    });
                }
                Ok(Pulled::label(format!("Pull {name}")))
            }
            Target::Side {
                extrude,
                profile,
                at,
                normal,
            } => {
                if copy {
                    return Err("Ctrl makes a new solid from a part's face or a sketch \
                                solid's top or bottom; a solid's side is pulled as it is."
                        .to_owned());
                }
                let instance = self.world.get(extrude).ok_or_else(gone)?;
                let tapered = instance
                    .property("Taper")
                    .and_then(Value::as_number)
                    .is_some_and(|taper| taper != 0.0);
                if tapered {
                    return Err("a tapered solid's sides lean, so they can't be pulled \
                                straight out. Set its Taper to 0 first."
                        .to_owned());
                }
                let shape = sketches::shape_of(&self.world, profile).ok_or_else(gone)?;
                let name = self.world.get(profile).map_or("", |p| p.name()).to_owned();
                let distance = f64::from(distance);
                match shape {
                    Shape::Rectangle {
                        center,
                        size,
                        rotation,
                        ..
                    } => {
                        let (center, size) =
                            math::pulled_rectangle((center, size, rotation), at, normal, distance)
                                .ok_or_else(too_thin)?;
                        set_by_hand(&mut self.world, profile, "Center", vector2(center));
                        set_by_hand(&mut self.world, profile, "Size", vector2(size));
                    }
                    Shape::Circle { center, radius } => {
                        let radius =
                            math::pulled_radius((center, radius, None), at, normal, distance)
                                .ok_or_else(too_thin)?;
                        set_by_hand(&mut self.world, profile, "Radius", Value::Number(radius));
                    }
                    Shape::Polygon {
                        center,
                        radius,
                        sides,
                        ..
                    } => {
                        let radius = math::pulled_radius(
                            (center, radius, Some(sides)),
                            at,
                            normal,
                            distance,
                        )
                        .ok_or_else(too_thin)?;
                        set_by_hand(&mut self.world, profile, "Radius", Value::Number(radius));
                    }
                    Shape::Slot { .. } => {
                        return Err("a slot's round ends can't be pulled; change its Size \
                                    instead."
                            .to_owned());
                    }
                    Shape::Path(_) => {
                        let (a, b) =
                            straight_edge(&self.world, profile, at, normal).ok_or_else(|| {
                                "only a shape's straight edges can be pulled, not its curves."
                                    .to_owned()
                            })?;
                        for point in [a, b] {
                            let fixed = self
                                .world
                                .get(point)
                                .and_then(|p| p.property("Fixed"))
                                .and_then(Value::as_bool)
                                == Some(true);
                            if fixed {
                                return Err(
                                    "one of that edge's points is Fixed in place.".to_owned()
                                );
                            }
                        }
                        for point in [a, b] {
                            let Some(at) = sketches::point_of(&self.world, point) else {
                                continue;
                            };
                            let moved = at.position + normal.normalize_or_zero() * distance;
                            set_by_hand(&mut self.world, point, "Position", vector2(moved));
                        }
                    }
                }
                Ok(Pulled::label(format!("Pull {name}")))
            }
            Target::Shape { sketch, host } => {
                let up = up_or_down(&self.world, sketch, face.normal);
                let length = f64::from(distance) * up;
                if length.abs() < math::THINNEST {
                    return Err(too_thin());
                }
                // On a floor plan's wall or floor, the sketch goes in it (if
                // it isn't yet) to follow it, and a cut cuts it live:
                // nothing is saved.
                let plan_host =
                    host.filter(|&host| plan_sketches::item_of(&self.world, host) == Some(host));
                let cuts = host.is_some() && distance < 0.0 && !copy;
                if cuts && plan_host.is_none() && self.project.is_none() {
                    return Err("open or save a project first: the part with the hole is \
                                saved in it."
                        .to_owned());
                }
                let name = self.world.get(sketch).ok_or_else(gone)?.name().to_owned();
                if let Some(host) = plan_host
                    && plan_sketches::host_of(&self.world, sketch) != Some(host)
                {
                    let _ = self.world.set_parent(sketch, Some(host));
                }
                let (into, made) = if copy {
                    self.copy_sketch_with_extrude(sketch, 0.0, length)?
                } else {
                    (sketch, self.add_pulled_extrude(sketch, 0.0, length)?)
                };
                if cuts {
                    let _ = self.world.set_property(
                        made,
                        "Operation",
                        Value::EnumItem(axcenity_core::EnumItem {
                            enum_name: "ExtrudeOperation".to_owned(),
                            item: "Cut".to_owned(),
                        }),
                    );
                }
                let host_name = host
                    .and_then(|host| self.world.get(host))
                    .map(|host| host.name().to_owned());
                Ok(Pulled {
                    label: match host_name {
                        Some(host) if cuts => format!("Cut {name} into {host}"),
                        _ => format!("Pull {name}"),
                    },
                    select: Some(made),
                    // Parts are cut and saved; a plan item cuts itself.
                    cut: (cuts && plan_host.is_none()).then_some(into),
                })
            }
            Target::PlanWall { wall, face: which } => {
                if copy {
                    return Err("Ctrl makes a new solid from a part's face; a floor plan \
                                wall's face only moves. Draw a new wall with the Floor Plan's \
                                Wall tool."
                        .to_owned());
                }
                let name = self.world.get(wall).ok_or_else(gone)?.name().to_owned();
                for (id, property, value) in plan_faces::pulled(&self.world, wall, which, distance)?
                {
                    let _ = self.world.set_property(id, property, value);
                }
                Ok(Pulled::label(match which {
                    WallFace::Top => format!("Pull {name} taller"),
                    WallFace::Side(_) => format!("Move {name}"),
                    WallFace::End(_) => format!("Pull {name} longer"),
                }))
            }
        }
    }

    /// A copy of `sketch` with its shapes alone, and a new Extrude in it
    /// from `start` off the sketch, `length` long: the copy and its
    /// Extrude.
    fn copy_sketch_with_extrude(
        &mut self,
        sketch: InstanceId,
        start: f64,
        length: f64,
    ) -> Result<(InstanceId, InstanceId), String> {
        let original = self
            .world
            .get(sketch)
            .ok_or("the sketch isn't there any more.")?;
        let (name, parent) = (original.name().to_owned(), original.parent());
        let copy = self.world.duplicate(sketch).map_err(|e| e.to_string())?;
        let children = self.world.get(copy).map(|c| c.children().to_vec());
        for child in children.unwrap_or_default() {
            let shape = self
                .world
                .get(child)
                .is_some_and(|c| c.class() == ClassName::SketchProfile);
            if !shape {
                let _ = self.world.destroy(child);
            }
        }
        let _ = self.world.set_parent(copy, parent);
        if let Some(parent) = parent {
            let name = tree::unique_name(&self.world, parent, &name);
            let _ = self.world.set_name(copy, &name);
        }
        let made = self.add_pulled_extrude(copy, start, length)?;
        Ok((copy, made))
    }

    /// A new Extrude in `sketch`, from `start` off it, `length` long (down
    /// when less than 0).
    fn add_pulled_extrude(
        &mut self,
        sketch: InstanceId,
        start: f64,
        length: f64,
    ) -> Result<InstanceId, String> {
        let name = tree::unique_name(&self.world, sketch, "Extrude");
        let extrude = self
            .world
            .create(ClassName::Extrude)
            .map_err(|e| e.to_string())?;
        let _ = self.world.set_name(extrude, &name);
        let _ = self
            .world
            .set_property(extrude, "Distance", Value::Number(tidy(length)));
        let _ = self
            .world
            .set_property(extrude, "StartOffset", Value::Number(tidy(start)));
        self.world
            .set_parent(extrude, Some(sketch))
            .map_err(|e| e.to_string())?;
        Ok(extrude)
    }
}

/// Sets `property` of `id` as if by hand: rounded to a thousandth, and no
/// longer worked out by its formula.
fn set_by_hand(world: &mut World, id: InstanceId, property: &str, value: Value) {
    let value = match value {
        Value::Number(n) => Value::Number(tidy(n)),
        other => other,
    };
    if let Some(instance) = world.get(id)
        && let Some(text) = instance.property("Formulas").and_then(Value::as_str)
    {
        let axes = super::sketches::changed_axes(instance.property(property), &value);
        if let Some(kept) = sketches::formulas::without(text, property, &axes) {
            let _ = world.set_property(id, "Formulas", Value::String(kept));
        }
    }
    let _ = world.set_property(id, property, value);
}

fn tidy(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0 + 0.0
}

fn vector2(p: DVec2) -> Value {
    Value::Vector2(Vector2::new(tidy(p.x) as f32, tidy(p.y) as f32))
}

/// The two points of the Path `profile` whose straight edge runs through
/// `at` (on the sketch's plane) across `normal`, if one does: both ends
/// sharp-cornered or rounded, not curved by tangents.
fn straight_edge(
    world: &World,
    profile: InstanceId,
    at: DVec2,
    normal: DVec2,
) -> Option<(InstanceId, InstanceId)> {
    let points: Vec<(InstanceId, axcenity_mesh_edit::profile::PathPoint)> = world
        .get(profile)?
        .children()
        .iter()
        .filter_map(|&id| sketches::point_of(world, id).map(|point| (id, point)))
        .collect();
    let count = points.len();
    if count < 3 {
        return None;
    }
    (0..count).find_map(|i| {
        let ((a_id, a), (b_id, b)) = (&points[i], &points[(i + 1) % count]);
        let straight = a.mode == TangentMode::Linear && b.mode == TangentMode::Linear;
        let along = b.position - a.position;
        let length = along.length();
        if !straight || length < 1e-9 {
            return None;
        }
        let way = along / length;
        let across = (at - a.position).perp_dot(way).abs();
        let into = (at - a.position).dot(way);
        let lined_up = way.dot(normal.normalize_or_zero()).abs() < 1e-3;
        (lined_up && across < 1e-3 * length.max(1.0) && (-1e-6..=length + 1e-6).contains(&into))
            .then_some((*a_id, *b_id))
    })
}
