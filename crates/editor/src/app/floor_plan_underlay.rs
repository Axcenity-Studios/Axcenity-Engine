//! Drawings to trace over (architecture plan stage 4, "plans in"): a DXF
//! floor plan from a CAD program brought into the project and laid on a
//! floor plan's level as a PlanUnderlay, drawn faintly in the Scene view
//! (`viewport/underlay.rs`), with wall corners snapping to its lines
//! (`PlanInput::underlay_lines`, fed to the plan's edge snapping).
//!
//! A drawing comes from anyone, so it's read by `axcenity_convert`'s
//! underlay reader, which refuses a broken file with a plain reason; the
//! editor says it once in Output and draws nothing for it. Drawings are
//! read once and kept; the lines are placed again only when an underlay
//! or its plan changes.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

use axcenity_convert::Drawing;
use axcenity_core::{ClassName, InstanceId, Value, Vector2};
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::floor_plan::Plan;
use axcenity_render::glam::Vec2;
use eframe::egui;

use super::*;
use crate::history::{self, Field, Move, Place};
use crate::properties::Edit;
use crate::viewport::underlay::ShownUnderlay;
use crate::widgets::Tip;

/// Where imported drawings go in a project.
pub(crate) const DRAWINGS_FOLDER: &str = "assets/drawings";

/// The most lines drawn for all underlays together.
const MAX_SHOWN_LINES: usize = 200_000;

/// How high over the plan's ground the lines are drawn, so the floor
/// doesn't hide them.
const LIFT: f32 = 0.03;

/// The units a drawing can be in, for the panel's picker: name and metres.
pub(crate) const DRAWING_UNITS: [(&str, f64); 5] = [
    ("Millimeters", 0.001),
    ("Centimeters", 0.01),
    ("Meters", 1.0),
    ("Inches", 0.0254),
    ("Feet", 0.3048),
];

/// A unit's name in the interface's language.
fn unit_label(unit: &str) -> &'static str {
    match unit {
        "Millimeters" => tr("Millimeters"),
        "Centimeters" => tr("Centimeters"),
        "Meters" => tr("Meters"),
        "Inches" => tr("Inches"),
        _ => tr("Feet"),
    }
}

/// The drawings read so far and the lines last placed.
#[derive(Default)]
pub(crate) struct UnderlayState {
    /// Each drawing file read, by its project path, or why it couldn't be.
    drawings: HashMap<String, Result<Arc<Drawing>, String>>,
    /// The files whose problem Output has said.
    reported: HashSet<String>,
    /// What the shown lines were placed from.
    pub(in crate::app) key: Option<u64>,
    /// Each plan's underlay lines that corners snap to, on the plan.
    snap: HashMap<InstanceId, Arc<Vec<[Vec2; 2]>>>,
    /// The plan whose lines the Floor Plan tools were last given.
    given: Option<(InstanceId, usize)>,
}

/// A PlanUnderlay's settings, read from the instance.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UnderlaySettings {
    pub file: String,
    pub offset: Vec2,
    pub rotation: f32,
    pub scale: f32,
    pub opacity: f32,
    pub hidden: Vec<String>,
    pub snap: bool,
}

impl UnderlaySettings {
    pub(crate) fn of(world: &axcenity_core::World, id: InstanceId) -> Option<Self> {
        let instance = world.get(id)?;
        let number = |name| instance.property(name).and_then(Value::as_number);
        let text = |name| {
            instance
                .property(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let offset = instance
            .property("Offset")
            .and_then(Value::as_vector2)
            .map_or(Vec2::ZERO, |v| Vec2::new(v.x, v.y));
        Some(Self {
            file: text("File"),
            offset,
            rotation: number("Rotation").unwrap_or(0.0) as f32,
            scale: number("Scale").unwrap_or(1.0) as f32,
            opacity: number("Opacity").unwrap_or(0.6).clamp(0.0, 1.0) as f32,
            hidden: hidden_layers(&text("HiddenLayers")),
            snap: instance.property("Snap").and_then(Value::as_bool) != Some(false),
        })
    }

    /// A drawing point (x along, y up the page) on the plan. Up the page
    /// is away from the plan's +Y, so the drawing reads as it does on
    /// paper seen from above.
    pub(crate) fn to_plan(&self, [x, y]: [f64; 2]) -> Vec2 {
        let local = Vec2::new(x as f32, -(y as f32)) * self.scale;
        let (sin, cos) = self.rotation.to_radians().sin_cos();
        // Counter-clockwise seen from above is clockwise in plan X, Y
        // (Y is towards the viewer's bottom).
        self.offset
            + Vec2::new(
                cos * local.x + sin * local.y,
                -sin * local.x + cos * local.y,
            )
    }
}

/// The layer names in a HiddenLayers value.
pub(crate) fn hidden_layers(text: &str) -> Vec<String> {
    text.split(';')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Each drawn segment of `drawing` (its shown layers) on the plan, placed
/// by `settings`.
pub(crate) fn plan_segments(
    drawing: &Drawing,
    settings: &UnderlaySettings,
) -> Vec<(usize, [Vec2; 2])> {
    let mut segments = Vec::new();
    for polyline in &drawing.polylines {
        let Some(layer) = drawing.layers.get(polyline.layer) else {
            continue;
        };
        if settings.hidden.contains(&layer.name) {
            continue;
        }
        let points: Vec<Vec2> = polyline
            .points
            .iter()
            .map(|&p| settings.to_plan(p))
            .collect();
        for pair in points.windows(2) {
            segments.push((polyline.layer, [pair[0], pair[1]]));
        }
        if polyline.closed && points.len() > 2 {
            segments.push((polyline.layer, [points[points.len() - 1], points[0]]));
        }
    }
    segments
}

/// The box a drawing's points fill, in its own units.
pub(crate) fn drawing_bounds(drawing: &Drawing) -> Option<([f64; 2], [f64; 2])> {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for point in drawing.polylines.iter().flat_map(|p| p.points.iter()) {
        min = [min[0].min(point[0]), min[1].min(point[1])];
        max = [max[0].max(point[0]), max[1].max(point[1])];
    }
    (min[0] <= max[0]).then_some((min, max))
}

/// How many metres a unit of `drawing` is: what it says, else a guess from
/// its size (a house drawn in millimetres is thousands across), and
/// whether it was a guess.
pub(crate) fn drawing_metres(drawing: &Drawing) -> (f64, bool) {
    if let Some(metres) = drawing.metres_per_file_unit.filter(|m| *m > 0.0) {
        return (metres, false);
    }
    let across =
        drawing_bounds(drawing).map_or(0.0, |(min, max)| (max[0] - min[0]).max(max[1] - min[1]));
    let guess = if across > 2000.0 {
        0.001
    } else if across > 300.0 {
        0.01
    } else {
        1.0
    };
    (guess, true)
}

impl EditorApp {
    /// The drawing at the project path `file`, read the first time.
    pub(in crate::app) fn underlay_drawing(&mut self, file: &str) -> Result<Arc<Drawing>, String> {
        if let Some(found) = self.underlays.drawings.get(file) {
            return found.clone();
        }
        let read = match (self.project.as_ref(), axcenity_assets::safe_path(file)) {
            (Some(project), Some(relative)) => {
                axcenity_convert::read_underlay(&project.folder.join(relative))
                    .map(Arc::new)
                    .map_err(|err| err.to_string())
            }
            (None, _) => Err("there's no project open".to_owned()),
            (_, None) => Err("it isn't a file in the project".to_owned()),
        };
        if let Ok(drawing) = &read {
            for warning in &drawing.warnings {
                self.output
                    .info(format!("The drawing `{file}`: {warning}."));
            }
        }
        self.underlays
            .drawings
            .insert(file.to_owned(), read.clone());
        read
    }

    /// Places every PlanUnderlay's lines again if any changed, and gives
    /// the Floor Plan tools the edited plan's lines to snap to. Each
    /// frame while editing.
    pub(in crate::app) fn underlay_frame(&mut self) {
        if self.playing() {
            if !self.viewport.underlays.is_empty() {
                self.viewport.underlays = Default::default();
                self.underlays.key = None;
            }
            return;
        }
        let ids = self.world.all_below(self.world.workspace(), |class| {
            class == ClassName::PlanUnderlay
        });
        let mut hasher = DefaultHasher::new();
        for &id in &ids {
            id.hash(&mut hasher);
            let Some(instance) = self.world.get(id) else {
                continue;
            };
            for (name, value) in instance.properties() {
                name.hash(&mut hasher);
                format!("{value:?}").hash(&mut hasher);
            }
            // Where its plan is (a level's own place and its parents').
            let mut at = instance.parent();
            while let Some(plan) = at.and_then(|p| self.world.get(p)) {
                if plan.class() != ClassName::FloorPlan {
                    break;
                }
                format!(
                    "{:?}{:?}",
                    plan.property("Position"),
                    plan.property("Orientation")
                )
                .hash(&mut hasher);
                at = plan.parent();
            }
        }
        let key = hasher.finish();
        if self.underlays.key != Some(key) {
            self.underlays.key = Some(key);
            self.place_underlays(&ids);
            self.underlays.given = None;
        }
        let editing = self.floor_plan_editing();
        let lines = editing.and_then(|plan| self.underlays.snap.get(&plan).cloned());
        let given = editing.map(|plan| (plan, lines.as_ref().map_or(0, |l| l.len())));
        if self.underlays.given != given {
            self.underlays.given = given;
            self.viewport.plan.underlay_lines = lines.map(|l| l.to_vec()).unwrap_or_default();
        }
    }

    fn place_underlays(&mut self, ids: &[InstanceId]) {
        let mut shown = Vec::new();
        let mut snap: HashMap<InstanceId, Vec<[Vec2; 2]>> = HashMap::new();
        let mut total = 0;
        for &id in ids {
            let Some(settings) = UnderlaySettings::of(&self.world, id) else {
                continue;
            };
            let Some(plan_id) = self.world.get(id).and_then(|i| i.parent()) else {
                continue;
            };
            let Some(plan) = Plan::of(&self.world, plan_id) else {
                continue;
            };
            if settings.file.trim().is_empty() {
                continue;
            }
            let drawing = match self.underlay_drawing(&settings.file) {
                Ok(drawing) => drawing,
                Err(problem) => {
                    if self.underlays.reported.insert(settings.file.clone()) {
                        self.output.warning(format!(
                            "Couldn't read the drawing `{}`: {problem}.",
                            settings.file
                        ));
                    }
                    continue;
                }
            };
            let segments = plan_segments(&drawing, &settings);
            let colors: Vec<egui::Color32> = drawing
                .layers
                .iter()
                .map(|layer| {
                    // Pale, so it reads as a drawing under the walls.
                    let [r, g, b] = layer.color.unwrap_or([220, 220, 220]);
                    let pale = |c: u8| ((u16::from(c) + 2 * 235) / 3) as u8;
                    egui::Color32::from_rgba_unmultiplied(
                        pale(r),
                        pale(g),
                        pale(b),
                        (settings.opacity * 255.0) as u8,
                    )
                })
                .collect();
            let mut lines = Vec::new();
            if settings.opacity > 0.0 {
                for &(layer, [a, b]) in &segments {
                    if total >= MAX_SHOWN_LINES {
                        break;
                    }
                    total += 1;
                    lines.push((
                        [plan.to_world(a, LIFT), plan.to_world(b, LIFT)],
                        colors.get(layer).copied().unwrap_or(egui::Color32::GRAY),
                    ));
                }
            }
            if settings.snap {
                snap.entry(plan_id)
                    .or_default()
                    .extend(segments.iter().map(|(_, line)| *line));
            }
            shown.push(ShownUnderlay {
                plan: plan_id,
                lines,
            });
        }
        self.viewport.underlays = Arc::new(shown);
        self.underlays.snap = snap
            .into_iter()
            .map(|(plan, lines)| (plan, Arc::new(lines)))
            .collect();
    }

    /// Floor Plan panel ▸ Import DXF…: asks for a drawing, then lays it
    /// under `plan`.
    fn import_underlay_with_dialog(&mut self, plan: InstanceId) {
        let Some(file) = rfd::FileDialog::new()
            .set_title(tr("Import a floor plan drawing"))
            .add_filter("DXF", &["dxf", "DXF"])
            .pick_file()
        else {
            return;
        };
        self.import_underlay(plan, &file);
    }

    /// Copies the drawing `file` into the project's drawings folder and
    /// lays it under `plan` as a PlanUnderlay, centred on the plan's
    /// origin at its real size, as one undo step; selected. A file that
    /// can't be read is said in Output and nothing changes.
    pub(in crate::app) fn import_underlay(
        &mut self,
        plan: InstanceId,
        file: &Path,
    ) -> Option<InstanceId> {
        let Some(folder) = self.project.as_ref().map(|p| p.folder.clone()) else {
            self.output
                .warning("Open or save a project first: the drawing is copied into it.");
            return None;
        };
        let name = file.file_name().map_or_else(
            || "drawing.dxf".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let drawing = match axcenity_convert::read_underlay(file) {
            Ok(drawing) => drawing,
            Err(problem) => {
                self.output
                    .error(format!("Couldn't import the drawing `{name}`: {problem}."));
                self.toasts
                    .error(tr("Couldn't import the drawing. Output says why."));
                return None;
            }
        };
        let stem = file.file_stem().map_or_else(
            || "drawing".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        let stem = axcenity_assets::safe_file_name(&stem).unwrap_or_else(|| "drawing".to_owned());
        let target = folder.join(DRAWINGS_FOLDER);
        if let Err(err) = std::fs::create_dir_all(&target) {
            self.output
                .error(format!("Couldn't make the folder {DRAWINGS_FOLDER}: {err}"));
            return None;
        }
        let copy = axcenity_assets::unique_file_name(&format!("{stem}.dxf"), |taken| {
            target.join(taken).exists()
        });
        if let Err(err) = std::fs::copy(file, target.join(&copy)) {
            self.output.error(format!(
                "Couldn't copy the drawing `{name}` into the project: {err}"
            ));
            return None;
        }
        let path = format!("{DRAWINGS_FOLDER}/{copy}");

        let (metres, guessed) = drawing_metres(&drawing);
        let scale = metres * axcenity_core::units::UNITS_PER_METRE;
        let mut settings = UnderlaySettings {
            file: path.clone(),
            offset: Vec2::ZERO,
            rotation: 0.0,
            scale: scale as f32,
            opacity: 0.6,
            hidden: Vec::new(),
            snap: true,
        };
        if let Some((min, max)) = drawing_bounds(&drawing) {
            let middle = settings.to_plan([(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0]);
            settings.offset = -middle;
        }
        let id = self.world.create(ClassName::PlanUnderlay).ok()?;
        let _ = self.world.set_name(id, stem.clone());
        for (property, value) in [
            ("File", Value::String(path.clone())),
            ("Scale", Value::Number(f64::from(settings.scale))),
            (
                "Offset",
                Value::Vector2(Vector2::new(settings.offset.x, settings.offset.y)),
            ),
        ] {
            let _ = self.world.set_property(id, property, value);
        }
        let index = self.world.get(plan).map_or(0, |p| p.children().len());
        let place = Place {
            parent: plan,
            index,
        };
        if history::put(&mut self.world, id, Some(place)).is_err() {
            let _ = self.world.destroy(id);
            return None;
        }
        self.history.record_tree(
            &mut self.world,
            format!("Import drawing {stem}"),
            vec![Move {
                id,
                before: None,
                after: Some(place),
            }],
        );
        // It's read from the project from now on.
        self.underlays
            .drawings
            .insert(path.clone(), Ok(Arc::new(drawing.clone())));
        for warning in &drawing.warnings {
            self.output
                .info(format!("The drawing `{name}`: {warning}."));
        }
        let unit = DRAWING_UNITS
            .iter()
            .find(|(_, m)| (m - metres).abs() < 1e-9)
            .map_or("units", |(unit, _)| unit);
        if guessed {
            self.output.info(format!(
                "The drawing `{name}` doesn't say its units, so it's taken as {} from its size. Pick its units in the Floor Plan panel if that's wrong.",
                unit.to_lowercase()
            ));
        }
        self.output.info(format!(
            "Laid `{name}` under the floor plan ({} lines on {} layers, in {}). Wall corners snap to its lines.",
            drawing.polylines.len(),
            drawing.layers.len(),
            unit.to_lowercase()
        ));
        self.select_from_viewport(Some(id));
        Some(id)
    }

    /// The Floor Plan panel's Underlay section for `plan`: import a
    /// drawing, and for each laid under it, its units, opacity, layers
    /// and Remove.
    pub(in crate::app) fn underlay_section(&mut self, ui: &mut egui::Ui, plan: InstanceId) {
        let palette = theme::palette(ui.ctx());
        let ids: Vec<InstanceId> = self
            .world
            .get(plan)
            .map(|p| p.children().to_vec())
            .unwrap_or_default()
            .into_iter()
            .filter(|&id| self.world.get(id).map(|i| i.class()) == Some(ClassName::PlanUnderlay))
            .collect();
        let mut import = false;
        let mut edits: Vec<(InstanceId, &'static str, Value, String)> = Vec::new();
        let mut remove = None;
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::with_icon(icons::IMAGE, tr("Underlay")));
            import = ui
                .button(tr("Import DXF…"))
                .tip(tr(
                    "Lay a floor plan from a CAD program under this level, faintly, to trace walls over: wall corners snap to its lines. Save a DWG as DXF in your CAD program first.",
                ))
                .clicked();
        });
        for id in ids {
            let Some(settings) = UnderlaySettings::of(&self.world, id) else {
                continue;
            };
            let name = self
                .world
                .get(id)
                .map_or_else(String::new, |i| i.name().to_owned());
            let drawing = self.underlay_drawing(&settings.file);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(self.selection.contains(&id), &name)
                    .tip(tr("Select it, to move or turn it in Properties."))
                    .clicked()
                {
                    self.select_from_viewport(Some(id));
                }
                // Its units: the scale for one of them.
                let metres = f64::from(settings.scale) / axcenity_core::units::UNITS_PER_METRE;
                let current = DRAWING_UNITS
                    .iter()
                    .find(|(_, m)| ((m - metres) / m).abs() < 1e-4)
                    .map_or_else(
                        || tr("Custom scale").to_owned(),
                        |(unit, _)| unit_label(unit).to_owned(),
                    );
                egui::ComboBox::from_id_salt(("underlay units", id))
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (unit, unit_metres) in DRAWING_UNITS {
                            if ui.selectable_label(false, unit_label(unit)).clicked() {
                                let scale = unit_metres * axcenity_core::units::UNITS_PER_METRE;
                                edits.push((
                                    id,
                                    "Scale",
                                    Value::Number(scale),
                                    format!("Set {name} in {}", unit.to_lowercase()),
                                ));
                            }
                        }
                    })
                    .response
                    .tip(tr(
                        "The units the drawing was drawn in, so it lies at its real size.",
                    ));
                let mut opacity = settings.opacity;
                if axcenity_editor_kit::numeric::slider(
                    ui,
                    ("underlay opacity", id),
                    &mut opacity,
                    0.0..=1.0,
                    "",
                )
                .tip(tr("How strongly its lines show."))
                .changed()
                {
                    edits.push((
                        id,
                        "Opacity",
                        Value::Number(f64::from(opacity)),
                        format!("Set Opacity of {name}"),
                    ));
                }
                let mut snap = settings.snap;
                if ui
                    .checkbox(&mut snap, tr("Snap"))
                    .tip(tr("Wall corners snap to its lines' ends and along them."))
                    .changed()
                {
                    edits.push((id, "Snap", Value::Bool(snap), format!("Set Snap of {name}")));
                }
                if ui
                    .small_button(icons::TRASH)
                    .tip(tr(
                        "Remove the drawing from this level (its file stays in the project).",
                    ))
                    .clicked()
                {
                    remove = Some(id);
                }
            });
            match &drawing {
                Ok(drawing) if drawing.layers.len() > 1 => {
                    egui::CollapsingHeader::new(tr_args(
                        "Layers ({n})",
                        &[("n", &drawing.layers.len())],
                    ))
                    .id_salt(("underlay layers", id))
                    .show(ui, |ui| {
                        for layer in &drawing.layers {
                            let mut shown = !settings.hidden.contains(&layer.name);
                            if ui.checkbox(&mut shown, &layer.name).changed() {
                                let mut hidden = settings.hidden.clone();
                                hidden.retain(|h| *h != layer.name);
                                if !shown {
                                    hidden.push(layer.name.clone());
                                }
                                edits.push((
                                    id,
                                    "HiddenLayers",
                                    Value::String(hidden.join(";")),
                                    format!(
                                        "{} layer {} of {name}",
                                        if shown { "Show" } else { "Hide" },
                                        layer.name
                                    ),
                                ));
                            }
                        }
                    });
                }
                Ok(_) => {}
                Err(problem) => {
                    ui.label(
                        egui::RichText::new(tr_args(
                            "Couldn't read it: {problem}",
                            &[("problem", problem)],
                        ))
                        .color(palette.warning),
                    );
                }
            }
        }
        if import {
            self.import_underlay_with_dialog(plan);
        }
        for (id, property, value, label) in edits {
            self.change(
                id,
                Field::Property(property),
                label,
                vec![Edit::Property(property, value)],
            );
        }
        if let Some(id) = remove {
            self.delete(id);
        }
    }
}
