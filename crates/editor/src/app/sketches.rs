//! Sketches in the editor (sketch modeling): New Sketch (the Shape tab's
//! Sketch group, Insert > Sketch, the command palette), what the Sketch
//! tools do in the viewport (`viewport::sketch`), the Sketch panel over
//! the Scene view, and Bake. Each change is one undo step: a sketch
//! placed, a shape drawn (with the sketch's first Extrude, so a solid
//! shows at once), a point's, handle's or shape's drag, a size typed.

use super::*;
use crate::viewport::sketch::{SketchAction, SketchTool};
use crate::widgets::Tip;
use axcenity_core::{EnumItem, Vector2};
use axcenity_mesh_edit::profile::{PathPoint, Shape};
use axcenity_procedural::sketch as sketches;
use axcenity_render::glam::{DVec2, Quat, Vec3};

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

/// The Extrude in `sketch` the panel shows: the selected one, else its
/// first.
fn shown_extrude(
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

/// What the Sketch panel asked for this frame.
#[derive(Default)]
struct PanelAsk {
    look_at: bool,
    add_extrude: bool,
    finish: bool,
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
            SketchAction::Place { origin, turn } => self.place_sketch(origin, turn),
            SketchAction::Pick(id) => self.select_from_viewport(Some(id)),
            SketchAction::AddProfile { sketch, shape } => self.add_sketch_profile(sketch, &shape),
            SketchAction::MoveProfile { profile, center } => {
                self.set_sketch_property(profile, "Center", vector2(center));
            }
            SketchAction::MovePoint { point, position } => {
                self.set_sketch_property(point, "Position", vector2(position));
            }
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
    fn set_sketch_property(&mut self, id: InstanceId, property: &'static str, value: Value) {
        let name = self.world.get(id).map_or("", |i| i.name()).to_owned();
        let label = match property {
            "Center" | "Position" => format!("Move {name}"),
            _ => format!("Change {property} of {name}"),
        };
        self.change(
            id,
            Field::Property(property),
            label,
            vec![Edit::Property(property, value)],
        );
        self.generate_frame();
    }

    /// A new Sketch at `origin`, turned by `turn`, selected, with the
    /// Rectangle tool picked so the first drag draws.
    pub(super) fn place_sketch(&mut self, origin: Vec3, turn: Quat) {
        let orientation = axcenity_procedural::orientation_from_rotation(turn);
        let at = Vector3::new(
            tidy(origin.x.into()),
            tidy(origin.y.into()),
            tidy(origin.z.into()),
        );
        self.insert_named(
            Insertable::Sketch,
            None,
            "Sketch",
            vec![
                ("Position", Value::Vector3(at)),
                ("Orientation", Value::Vector3(orientation)),
            ],
        );
        self.viewport.sketch.stop();
        self.viewport.sketch.placing = false;
        self.viewport.sketch.tool = SketchTool::Rectangle;
    }

    /// `shape` drawn on `sketch`, as a SketchProfile (with its points),
    /// and the sketch's first Extrude if it has none, as one step. The
    /// profile is selected.
    pub(super) fn add_sketch_profile(&mut self, sketch: InstanceId, shape: &Shape) {
        let (kind, properties, points) = profile_properties(shape);
        let name = tree::unique_name(&self.world, sketch, kind);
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
        let mut items = vec![profile];
        let has_extrude = self.world.get(sketch).is_some_and(|s| {
            s.children().iter().any(|&c| {
                self.world
                    .get(c)
                    .is_some_and(|c| c.class() == ClassName::Extrude)
            })
        });
        if !has_extrude {
            let extrude = self
                .world
                .create(ClassName::Extrude)
                .expect("extrudes can be made");
            self.world.set_name(extrude, "Extrude").expect("just made");
            items.push(extrude);
        }
        self.place_in_sketch(sketch, items, format!("Draw {name}"));
        self.select_from_viewport(Some(profile));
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

    /// Adds an Extrude to `sketch` (a second one pushes the same shapes
    /// another way), selected, as one step.
    pub(super) fn add_sketch_extrude(&mut self, sketch: InstanceId) {
        let name = tree::unique_name(&self.world, sketch, "Extrude");
        let extrude = self
            .world
            .create(ClassName::Extrude)
            .expect("extrudes can be made");
        self.world.set_name(extrude, &name).expect("just made");
        self.place_in_sketch(sketch, vec![extrude], format!("Add {name}"));
        self.select_from_viewport(Some(extrude));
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
        let up = turn * Vec3::Y;
        // A hair off straight on, so the camera knows which way is up.
        let eye = center + up * (size as f32 * 1.3) + turn * Vec3::Z * 0.01;
        self.viewport.look_at(eye, center);
    }

    /// The Sketch panel: the tools, the grid, the Extrude's settings and
    /// the picked shape's sizes, at the top of the viewport while a
    /// sketch is edited (or a new one is being placed).
    pub(super) fn sketch_panel(&mut self, ctx: &egui::Context, viewport: egui::Rect) {
        let placing = self.viewport.sketch.placing && !self.playing();
        let sketch = self.sketch_editing();
        if sketch.is_none() && !placing {
            return;
        }
        let below_bar = super::viewport_bar::below_bar(viewport, self.viewport_bar);
        let extrude = sketch.and_then(|s| shown_extrude(&self.world, s, self.selected));
        let profile = self.selected.filter(|&id| {
            self.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::SketchProfile)
        });
        let world = &self.world;
        let input = &mut self.viewport.sketch;
        let mut ask = PanelAsk::default();
        let mut cancel_placing = false;
        egui::Area::new(egui::Id::new("sketch panel"))
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(egui::pos2(below_bar.center().x, below_bar.min.y + 10.0))
            .constrain_to(below_bar)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .corner_radius(0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        if placing {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(theme::with_icon(icons::PENCIL_RULER, "New Sketch"));
                                ui.separator();
                                ui.label("Click a part's face to sketch on it, or the ground.");
                                if ui.button("Cancel").clicked() {
                                    cancel_placing = true;
                                }
                            });
                            return;
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::with_icon(icons::PENCIL_RULER, "Sketch"));
                            ui.separator();
                            for tool in SketchTool::ALL {
                                let icon = match tool {
                                    SketchTool::Select => icons::CURSOR,
                                    SketchTool::Line => icons::BEZIER_CURVE,
                                    SketchTool::Rectangle => icons::RECTANGLE,
                                    SketchTool::Circle => icons::CIRCLE,
                                    SketchTool::Polygon => icons::HEXAGON,
                                    SketchTool::Slot => icons::PILL,
                                };
                                if ui
                                    .selectable_label(
                                        input.tool == tool,
                                        theme::with_icon(icon, tool.label()),
                                    )
                                    .tip(tool.hint())
                                    .clicked()
                                {
                                    input.stop();
                                    input.tool = tool;
                                }
                            }
                            ui.separator();
                            ui.label("Grid");
                            ui.add(
                                egui::DragValue::new(&mut input.grid)
                                    .range(0.0..=64.0)
                                    .speed(0.05)
                                    .max_decimals(2),
                            )
                            .tip("Units points snap to; 0 for none. Hold Shift while drawing for none.");
                            if input.tool == SketchTool::Polygon {
                                ui.label("Sides");
                                ui.add(egui::DragValue::new(&mut input.sides).range(3..=64));
                            }
                            if input.tool == SketchTool::Slot {
                                ui.label("Width");
                                ui.add(
                                    egui::DragValue::new(&mut input.slot_width)
                                        .range(0.05..=1000.0)
                                        .speed(0.05)
                                        .max_decimals(2),
                                );
                            }
                            if ui
                                .button(theme::with_icon(icons::ARROW_LINE_DOWN, "Look at"))
                                .tip("Look straight at the sketch's plane.")
                                .clicked()
                            {
                                ask.look_at = true;
                            }
                            if ui
                                .button(theme::with_icon(icons::CHECK, "Finish"))
                                .tip("Stop sketching: select the solid's Extrude, so clicks select parts again.")
                                .clicked()
                            {
                                ask.finish = true;
                            }
                        });
                        // The Extrude: how far, which way, the taper.
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::with_icon(icons::ARROW_FAT_LINE_UP, "Extrude"));
                            match extrude.and_then(|id| Some((id, world.get(id)?))) {
                                Some((id, instance)) => {
                                    let read = |name| {
                                        instance.property(name).and_then(Value::as_number).unwrap_or(0.0)
                                    };
                                    let mut distance = read("Distance");
                                    ui.label("Distance");
                                    if ui
                                        .add(egui::DragValue::new(&mut distance).speed(0.05).max_decimals(3))
                                        .tip("Units it rises off the sketch (below it when negative).")
                                        .changed()
                                    {
                                        ask.edits.push((id, "Distance", number(distance)));
                                    }
                                    let symmetric = matches!(
                                        instance.property("Direction"),
                                        Some(Value::EnumItem(e)) if e.item == "Symmetric"
                                    );
                                    for (on, label, tip) in [
                                        (false, "One side", "Rise from the sketch."),
                                        (true, "Symmetric", "Go half the distance to each side of the sketch."),
                                    ] {
                                        if ui.selectable_label(symmetric == on, label).tip(tip).clicked() {
                                            let name = if on { "Symmetric" } else { "OneSide" };
                                            ask.edits.push((id, "Direction", item("ExtrudeDirection", name)));
                                        }
                                    }
                                    let mut taper = read("Taper");
                                    ui.label("Taper");
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut taper)
                                                .range(-60.0..=60.0)
                                                .speed(0.25)
                                                .suffix("°")
                                                .max_decimals(2),
                                        )
                                        .tip("Degrees its sides lean in as it rises (out when negative).")
                                        .changed()
                                    {
                                        ask.edits.push((id, "Taper", number(taper)));
                                    }
                                    if ui
                                        .button(theme::with_icon(icons::PLUS, "Another"))
                                        .tip("Another Extrude of the same shapes, to push them another way.")
                                        .clicked()
                                    {
                                        ask.add_extrude = true;
                                    }
                                }
                                None => {
                                    if ui
                                        .button(theme::with_icon(icons::PLUS, "Add Extrude"))
                                        .tip("Push the sketch's shapes up into a solid.")
                                        .clicked()
                                    {
                                        ask.add_extrude = true;
                                    }
                                }
                            }
                        });
                        // The picked shape's sizes, to type exactly.
                        if let Some(id) = profile
                            && let Some(instance) = world.get(id)
                        {
                            ui.horizontal_wrapped(|ui| {
                                shape_sizes(ui, id, instance, &mut ask.edits);
                            });
                        }
                    });
            });
        if cancel_placing {
            self.viewport.sketch.placing = false;
        }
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
            self.add_sketch_extrude(sketch);
        }
        if ask.finish {
            self.viewport.sketch.stop();
            self.viewport.sketch.tool = SketchTool::Select;
            let extrude = shown_extrude(&self.world, sketch, None);
            self.select_from_viewport(extrude.or(Some(sketch)));
        }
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
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::Extrude)
            })
            .collect();
        // Each Extrude's Body and the model it draws.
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
                "{name} hasn't made a solid to bake: draw a closed shape and give it an Extrude."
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
