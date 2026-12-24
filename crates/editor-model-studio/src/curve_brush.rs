//! The curve brush in Sculpt mode (`mesh_edit::curve_brush`, tool
//! comparison stage 8). With **Draw curves** on, dragging over the model
//! draws a curve on its surface instead of sculpting; letting go lays a
//! shape along it as a new object after the one being sculpted: a
//! **Tube** (cables, piping, welds, trim), or **Copies** end to end of a
//! built-in shape (a ball, box, cylinder or ring) or of another object in
//! the file (studs, stitches, chain links, fence posts), bent to follow
//! the curve. Each curve is one undo step, and the object
//! being sculpted stays the active one.

use axcenity_locale::{tr, tr_args};
use axcenity_mesh_edit::curve_brush::{MAX_SIDES, MIN_SIDES, PathPoint, copies, even_path, tube};
use axcenity_mesh_edit::{DocObject, EditMesh, PrimitiveSettings, PrimitiveShape};
use eframe::egui;

use super::sculpt::sculpt_of;
use super::{ModelStudio, StudioDoc};
use crate::responsive;
use crate::screen::Screen;
use crate::theme;
use crate::widgets;

/// Mouse steps closer than this (in points) add no point to the curve.
const STEP: f32 = 3.0;

/// What a curve lays along itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CurveShape {
    #[default]
    Tube,
    Copies,
}

impl CurveShape {
    pub const ALL: [CurveShape; 2] = [CurveShape::Tube, CurveShape::Copies];

    pub fn label(self) -> &'static str {
        match self {
            CurveShape::Tube => tr("Tube"),
            CurveShape::Copies => tr("Copies"),
        }
    }

    fn tip(self) -> &'static str {
        match self {
            CurveShape::Tube => tr("A round tube along the curve: cables, pipes, welds, piping"),
            CurveShape::Copies => tr(
                "A shape or another object in the file, copied end to end along the curve and bent to follow it: studs, stitches, chain links",
            ),
        }
    }
}

/// What Copies copies: a built-in shape, `thickness` across, or an object
/// in the file (by place), at its own size times `scale`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopySource {
    Shape(PrimitiveShape),
    Object(usize),
}

/// The built-in shapes Copies offers.
const SHAPES: [PrimitiveShape; 4] = [
    PrimitiveShape::UvSphere,
    PrimitiveShape::Cube,
    PrimitiveShape::Cylinder,
    PrimitiveShape::Torus,
];

fn shape_label(shape: PrimitiveShape) -> &'static str {
    match shape {
        PrimitiveShape::UvSphere => tr("Balls"),
        PrimitiveShape::Cube => tr("Boxes"),
        PrimitiveShape::Cylinder => tr("Cylinders"),
        _ => tr("Rings"),
    }
}

/// A built-in shape one unit across, light enough to copy many times.
fn shape_mesh(shape: PrimitiveShape) -> EditMesh {
    let mut settings = PrimitiveSettings::of(shape);
    settings.size = 1.0;
    settings.height = 1.0;
    settings.thickness = 0.2;
    match shape {
        PrimitiveShape::UvSphere => (settings.segments, settings.rings) = (12, 6),
        PrimitiveShape::Cylinder => settings.segments = 12,
        PrimitiveShape::Torus => (settings.segments, settings.rings) = (16, 6),
        _ => {}
    }
    settings.build()
}

/// The curve brush's settings, and the curve being drawn.
#[derive(Clone, Debug)]
pub struct CurveTool {
    /// Dragging draws curves instead of sculpting.
    pub on: bool,
    pub shape: CurveShape,
    /// A tube's radius, and a built-in copy's size across, in units.
    pub thickness: f32,
    pub sides: u32,
    /// How far a tube sinks into the surface: 0 sits on top, 1 its middle
    /// on the surface.
    pub sink: f32,
    pub source: CopySource,
    /// An object's copies' size against its own, and the gap between
    /// copies (a share of a copy's length).
    pub scale: f32,
    pub gap: f32,
    /// Times the curve is smoothed before a shape is laid along it.
    pub smoothing: u32,
    /// The curve so far, on the view.
    drag: Option<Vec<egui::Pos2>>,
}

impl Default for CurveTool {
    fn default() -> Self {
        Self {
            on: false,
            shape: CurveShape::Tube,
            thickness: 0.05,
            sides: 8,
            sink: 0.3,
            source: CopySource::Shape(PrimitiveShape::UvSphere),
            scale: 1.0,
            gap: 0.0,
            smoothing: 2,
            drag: None,
        }
    }
}

impl StudioDoc {
    /// `object` put in the file beside the active object, after the rest of
    /// its group (at the end, for an object in no group), as one undo step
    /// named `label`. The active object stays the active one. Where it
    /// went.
    pub fn add_object_after_active(&mut self, label: &str, object: DocObject) -> usize {
        let active = self.active;
        let depth = self.model.objects.get(active).map_or(0, |o| o.depth);
        let at = (active + 1..self.model.objects.len())
            .find(|&k| self.model.objects[k].depth < depth)
            .unwrap_or(self.model.objects.len());
        let before = self.snapshot();
        self.model.objects.insert(at, DocObject { depth, ..object });
        self.record(label, before);
        at
    }
}

/// A new object named `name` holding `mesh`, drawn with `like`'s
/// materials.
fn new_object(name: String, mesh: EditMesh, like: &DocObject) -> DocObject {
    DocObject {
        name,
        depth: like.depth,
        mesh: Some(mesh),
        materials: like.materials.clone(),
        uvs: true,
        modifiers: Vec::new(),
        paint: Vec::new(),
        skin: None,
        mask: Vec::new(),
        vertex_paint: None,
        detail: None,
        sculpt_layers: None,
        regions: Vec::new(),
        surface: Default::default(),
    }
}

/// The first name of `stem`, `stem 2`, `stem 3` … no object has.
fn free_name(doc: &StudioDoc, stem: &str) -> String {
    let taken = |name: &str| doc.model.objects.iter().any(|o| o.name == name);
    if !taken(stem) {
        return stem.to_owned();
    }
    (2..)
        .map(|n| format!("{stem} {n}"))
        .find(|name| !taken(name))
        .expect("a free name")
}

impl ModelStudio {
    /// What the mouse does in the view while Draw curves is on: press,
    /// drag over the model and let go lays the shape. False if it's off.
    pub(super) fn curve_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
    ) -> bool {
        if !self.sculpt.curve.on {
            self.sculpt.curve.drag = None;
            return false;
        }
        let (pointer, pressed, down) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
            )
        });
        let over =
            pointer.is_some_and(|at| response.rect.contains(at)) && response.contains_pointer();
        let curve = &mut self.sculpt.curve;
        match (&mut curve.drag, pointer) {
            (None, Some(at)) if pressed && over => curve.drag = Some(vec![at]),
            (Some(drag), Some(at))
                if down && drag.last().is_none_or(|last| last.distance(at) >= STEP) =>
            {
                drag.push(at);
            }
            _ => {}
        }
        if curve.drag.is_some() && !down {
            let drag = curve.drag.take().unwrap_or_default();
            self.use_curve(screen, &drag);
        }
        if let Some(drag) = &self.sculpt.curve.drag
            && drag.len() > 1
        {
            let accent = theme::palette(ui.ctx()).accent;
            let painter = ui.painter_at(response.rect);
            painter.add(egui::Shape::line(
                drag.clone(),
                egui::Stroke::new(3.0, egui::Color32::WHITE),
            ));
            painter.add(egui::Shape::line(
                drag.clone(),
                egui::Stroke::new(1.5, accent),
            ));
        }
        true
    }

    /// Lays the curve brush's shape along the curve drawn through `points`
    /// on the view, over the object being sculpted, as a new object. False
    /// if nothing was laid (the status says why).
    pub fn use_curve(&mut self, screen: &Screen, points: &[egui::Pos2]) -> bool {
        let Some(doc) = &mut self.doc else {
            return false;
        };
        let Some(cache) = sculpt_of(&mut self.sculpt.cache, doc) else {
            return false;
        };
        let sculpt = &cache.sculpt;
        let path: Vec<PathPoint> = points
            .iter()
            .filter_map(|&at| {
                let ray = screen.ray(at);
                let (triangle, along) = sculpt.ray(ray.origin, ray.direction)?;
                let mut normal = sculpt.triangle_normal(triangle);
                if normal.dot(ray.direction) > 0.0 {
                    normal = -normal;
                }
                Some(PathPoint {
                    position: ray.origin + ray.direction * along,
                    normal,
                })
            })
            .collect();
        let curve = self.sculpt.curve.clone();
        let active = &doc.model.objects[doc.active];
        let laid = match curve.shape {
            CurveShape::Tube => {
                let radius = curve.thickness.max(1e-4);
                let path = even_path(&path, radius * 0.75, curve.smoothing);
                let lift = radius * (1.0 - curve.sink.clamp(0.0, 1.0));
                tube(&path, radius, curve.sides, lift)
                    .map(|mesh| new_object(free_name(doc, tr("Tube")), mesh, active))
            }
            CurveShape::Copies => {
                let (mesh, scale, name, like) = match curve.source {
                    CopySource::Shape(shape) => (
                        shape_mesh(shape),
                        curve.thickness.max(1e-4),
                        shape_label(shape).to_owned(),
                        active,
                    ),
                    CopySource::Object(k) => {
                        let Some((source, mesh)) = doc
                            .model
                            .objects
                            .get(k)
                            .filter(|_| k != doc.active)
                            .and_then(|o| Some((o, o.mesh.clone()?)))
                        else {
                            self.sculpt.status =
                                Some(tr("Pick the object to copy first").to_owned());
                            return false;
                        };
                        let name = tr_args("{object} Copies", &[("object", &source.name)]);
                        (mesh, curve.scale, name, source)
                    }
                };
                let (min, max) = bounds(&mesh);
                let spacing = ((max.x - min.x) * scale / 8.0).max(1e-4);
                let path = even_path(&path, spacing, curve.smoothing);
                copies(&mesh, &path, scale, curve.gap)
                    .map(|mesh| new_object(free_name(doc, &name), mesh, like))
            }
        };
        let Some(object) = laid else {
            self.sculpt.status =
                Some(tr("Draw the curve over the object, a little way along it").to_owned());
            return false;
        };
        let faces = object.mesh.as_ref().map_or(0, EditMesh::face_count);
        let name = object.name.clone();
        let label = match curve.shape {
            CurveShape::Tube => tr("Lay Tube"),
            CurveShape::Copies => tr("Lay Copies"),
        };
        let at = doc.add_object_after_active(label, object);
        // The sculpted mesh didn't change; only the file round it did.
        if let Some(cache) = &mut self.sculpt.cache {
            cache.revision = doc.revision;
        }
        if let CopySource::Object(source) = &mut self.sculpt.curve.source
            && *source >= at
        {
            *source += 1;
        }
        self.sculpt.status = Some(tr_args(
            "{object}: {faces} faces",
            &[("object", &name), ("faces", &faces)],
        ));
        true
    }

    /// The Curves section of the Sculpt panel.
    pub(super) fn curves_ui(&mut self, ui: &mut egui::Ui) {
        widgets::section_label(ui, tr("Curves"));
        let curve = &mut self.sculpt.curve;
        if ui
            .checkbox(&mut curve.on, tr("Draw curves"))
            .on_hover_text(tr(
                "Dragging over the model draws a curve on it instead of sculpting; letting go lays a tube or copies along it as a new object",
            ))
            .changed()
            && curve.on
        {
            // One drawing tool at a time.
            self.sculpt.area.on = false;
            self.sculpt.cut.on = false;
        }
        if !self.sculpt.curve.on {
            return;
        }
        let Some(doc) = &self.doc else {
            return;
        };
        let others: Vec<(usize, String)> = doc
            .model
            .objects
            .iter()
            .enumerate()
            .filter(|(k, o)| *k != doc.active && o.mesh.is_some())
            .map(|(k, o)| (k, o.name.clone()))
            .collect();
        let curve = &mut self.sculpt.curve;
        ui.horizontal_wrapped(|ui| {
            for shape in CurveShape::ALL {
                ui.selectable_value(&mut curve.shape, shape, shape.label())
                    .on_hover_text(shape.tip());
            }
        });
        responsive::form(ui, "studio sculpt curves", |ui| {
            match curve.shape {
                CurveShape::Tube => {
                    ui.label(tr("Thickness"));
                    ui.add(
                        egui::DragValue::new(&mut curve.thickness)
                            .speed(0.002)
                            .range(0.001..=100.0)
                            .suffix(tr(" units")),
                    )
                    .on_hover_text(tr("The tube's radius"));
                    ui.end_row();
                    ui.label(tr("Sides"));
                    ui.add(egui::DragValue::new(&mut curve.sides).range(MIN_SIDES..=MAX_SIDES));
                    ui.end_row();
                    ui.label(tr("Sink"));
                    ui.add(egui::Slider::new(&mut curve.sink, 0.0..=1.0))
                        .on_hover_text(tr(
                            "How far it sinks into the surface: 0 sits on top, 1 its middle on the surface",
                        ));
                    ui.end_row();
                }
                CurveShape::Copies => {
                    ui.label(tr("Copies of"));
                    let picked = match curve.source {
                        CopySource::Shape(shape) => shape_label(shape),
                        CopySource::Object(k) => others
                            .iter()
                            .find(|(o, _)| *o == k)
                            .map_or(tr("Pick one"), |(_, name)| name.as_str()),
                    };
                    egui::ComboBox::from_id_salt("studio curve source")
                        .selected_text(picked)
                        .show_ui(ui, |ui| {
                            for shape in SHAPES {
                                ui.selectable_value(
                                    &mut curve.source,
                                    CopySource::Shape(shape),
                                    shape_label(shape),
                                );
                            }
                            if !others.is_empty() {
                                ui.separator();
                            }
                            for (k, name) in &others {
                                ui.selectable_value(
                                    &mut curve.source,
                                    CopySource::Object(*k),
                                    name,
                                )
                                .on_hover_text(tr("An object in this file"));
                            }
                        });
                    ui.end_row();
                    ui.label(tr("Size"));
                    if let CopySource::Object(_) = curve.source {
                        ui.add(
                            egui::DragValue::new(&mut curve.scale)
                                .speed(0.01)
                                .range(0.01..=100.0)
                                .suffix("×"),
                        )
                        .on_hover_text(tr("Each copy's size against the object's own"));
                    } else {
                        ui.add(
                            egui::DragValue::new(&mut curve.thickness)
                                .speed(0.002)
                                .range(0.001..=100.0)
                                .suffix(tr(" units")),
                        )
                        .on_hover_text(tr("Each copy's size across"));
                    }
                    ui.end_row();
                    ui.label(tr("Gap"));
                    ui.add(egui::Slider::new(&mut curve.gap, -0.9..=3.0))
                        .on_hover_text(tr(
                            "Space between copies, in copy lengths: 0 end to end, 1 a copy apart",
                        ));
                    ui.end_row();
                }
            }
            ui.label(tr("Smoothing"));
            ui.add(egui::Slider::new(&mut curve.smoothing, 0..=8))
                .on_hover_text(tr("Evens out a shaky curve"));
            ui.end_row();
        });
        ui.weak(tr(
            "Each curve is a new object beside this one. A copied object's X runs along the curve and its Y up from the surface.",
        ));
    }
}

fn bounds(mesh: &EditMesh) -> (axcenity_render::glam::Vec3, axcenity_render::glam::Vec3) {
    let first = mesh.position(0);
    mesh.positions()
        .iter()
        .fold((first, first), |(min, max), &p| (min.min(p), max.max(p)))
}
