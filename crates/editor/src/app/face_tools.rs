//! The Offset tool and Sweep Around (`docs/editor/sketches.md`): what the
//! viewport's face tools (`viewport/face_tool.rs`) do to the world, each one
//! undo step.
//!
//! An offset draws the face's outline moved in or out as a flat shape on
//! the face, the way a pull can take it. Offset in from a flat sketch
//! shape, the shape becomes a ring round the new one (its hole), so both
//! pull apart, a frame and its panel; offset out, the new shape is a ring
//! round it. Sweep Around runs a closed Spline round a face's edge and
//! sweeps the chosen sketch's shapes along it, its right side out of the
//! face.

use axcenity_core::{EnumItem, Vector3};
use axcenity_locale::tr;
use axcenity_mesh_edit::profile::{self, PathPoint, Shape};
use axcenity_render::glam::{DVec2, Quat, Vec3};

use super::*;
use crate::viewport::face_tool::{FaceAction, FaceToolKind};
use crate::viewport::pull::Face;

/// A face tool while it's on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FaceTool {
    pub kind: FaceToolKind,
    /// Sweep Around: the sketch whose shapes are swept.
    pub sketch: Option<InstanceId>,
}

impl EditorApp {
    /// Shape > Sketch > Offset: on, or off again.
    pub(super) fn toggle_offset_tool(&mut self) {
        if self
            .face_tool
            .as_ref()
            .is_some_and(|t| t.kind == FaceToolKind::Offset)
        {
            self.face_tool = None;
            self.viewport.face_tool.stop();
            return;
        }
        self.put_left_button_tools_away();
        self.face_tool = Some(FaceTool {
            kind: FaceToolKind::Offset,
            sketch: None,
        });
        self.output.info(tr(
            "Offset: drag on a flat face and a copy of its outline follows the mouse, moved in \
             or out by the same distance all round. Type a distance and press Enter for an \
             exact one. The copy is a flat shape on the face: pull it into a solid or push it \
             into a recess. Esc puts the tool away.",
        ));
    }

    /// The Sketch panel's Sweep Around: the next face clicked gets
    /// `sketch`'s shapes swept round its edge.
    pub(super) fn start_sweep_around(&mut self, sketch: InstanceId) {
        self.put_left_button_tools_away();
        self.face_tool = Some(FaceTool {
            kind: FaceToolKind::SweepAround,
            sketch: Some(sketch),
        });
        self.output.info(tr(
            "Sweep Around: click a flat face, and the sketch's shapes run all round its edge. \
             Esc stops.",
        ));
    }

    /// Turns off every tool that takes the left button, for another.
    pub(super) fn put_left_button_tools_away(&mut self) {
        self.pick_constraint_tool(None);
        self.measure_tool = None;
        self.pull_tool = None;
        self.face_tool = None;
        self.guide_tool = None;
        self.road_tool = None;
        self.hedge_tool = None;
        self.placing = None;
        self.transit.placing_station = None;
        self.viewport.pull.stop();
        self.viewport.road_tool.stop();
        self.viewport.guide_tool.stop();
        self.viewport.face_tool.stop();
        self.viewport.sketch.anywhere = false;
        self.viewport.sketch.stop();
    }

    /// What a face tool did in the viewport.
    pub(super) fn face_action(&mut self, action: FaceAction) {
        let Some(tool) = self.face_tool.clone() else {
            return;
        };
        if self.playing() {
            return;
        }
        match action {
            FaceAction::Stop => {
                self.face_tool = None;
                self.viewport.face_tool.stop();
            }
            FaceAction::Offset {
                surface,
                outer,
                distance,
            } => {
                if let Err(problem) = self.offset_face(
                    (surface.origin, surface.turn),
                    (surface.sketch, surface.host),
                    &outer,
                    distance,
                ) {
                    self.output.warning(problem);
                }
            }
            FaceAction::SweepAround { face } => {
                let Some(sketch) = tool.sketch else {
                    return;
                };
                match self.sweep_around(sketch, &face) {
                    Ok(()) => {
                        self.face_tool = None;
                        self.viewport.face_tool.stop();
                    }
                    Err(problem) => self.output.warning(problem),
                }
            }
        }
    }

    /// `outer` (on the plane at `origin` turned by `turn`) moved `distance`
    /// out (in when less than 0), drawn as a flat shape on that plane: in
    /// the flat sketch `into` the face belongs to, if it does, and a new
    /// flat sketch for the face between, as one step. On a floor plan's
    /// wall or floor (`host`) the new sketch goes in it, to follow it.
    pub(super) fn offset_face(
        &mut self,
        (origin, turn): (Vec3, Quat),
        (into, host): (Option<InstanceId>, Option<InstanceId>),
        outer: &[DVec2],
        distance: f64,
    ) -> Result<(), String> {
        let moved = profile::offset(outer, distance);
        if moved.is_empty() {
            return Err(tr(
                "Offset: that's further in than the face is wide. Try a smaller distance.",
            )
            .to_string());
        }
        let path =
            |points: &[DVec2]| Shape::Path(points.iter().map(|&p| PathPoint::corner(p)).collect());
        let before = self.world.clone();
        let into = into.filter(|&sketch| self.world.get(sketch).is_some());
        let made = self.flat_sketch(origin, turn);
        if let Some(host) = host.filter(|&host| self.world.get(host).is_some()) {
            let name = tree::unique_name(&self.world, host, "Sketch");
            let _ = self.world.set_parent(made, Some(host));
            let _ = self.world.set_name(made, &name);
        }
        if distance < 0.0 {
            // In: the face inside is new, and a flat sketch's shape gets
            // it as its hole, so the two pull apart.
            self.add_flat_shape(made, &path(&moved), "Offset");
            if let Some(sketch) = into {
                self.add_flat_shape(sketch, &path(&moved), "Offset");
            }
        } else {
            // Out: a ring round the face.
            self.add_flat_shape(made, &path(&moved), "Offset");
            self.add_flat_shape(made, &path(outer), "Inside");
        }
        let name = self.world.get(made).map_or("", |m| m.name()).to_owned();
        self.history
            .record_world(&mut self.world, format!("Offset into {name}"), before);
        self.history.seal();
        self.generate_frame();
        Ok(())
    }

    /// A new empty Sketch in the Workspace at `origin`, turned by `turn`,
    /// without an undo step.
    pub(super) fn flat_sketch(&mut self, origin: Vec3, turn: Quat) -> InstanceId {
        let workspace = self.world.workspace();
        let sketch = self
            .world
            .create(ClassName::Sketch)
            .expect("sketches can be made");
        let name = tree::unique_name(&self.world, workspace, "Sketch");
        self.world.set_name(sketch, &name).expect("just made");
        let orientation = axcenity_procedural::orientation_from_rotation(turn);
        let tidy = |v: f32| (v * 1000.0).round() / 1000.0 + 0.0;
        let at = Vector3::new(tidy(origin.x), tidy(origin.y), tidy(origin.z));
        let _ = self
            .world
            .set_property(sketch, "Position", Value::Vector3(at));
        let _ = self
            .world
            .set_property(sketch, "Orientation", Value::Vector3(orientation));
        let _ = self.world.set_parent(sketch, Some(workspace));
        sketch
    }

    /// Sweeps `sketch`'s shapes round `face`'s outer edge: a closed Spline
    /// of its corners, its right side out of the face, and the sketch's
    /// Sweep (a new one if it has none) set to follow it, as one step.
    pub(super) fn sweep_around(&mut self, sketch: InstanceId, face: &Face) -> Result<(), String> {
        if self
            .world
            .get(sketch)
            .is_none_or(|s| s.class() != ClassName::Sketch)
        {
            return Err(tr("Sweep Around: the sketch to sweep isn't there any more.").to_string());
        }
        let corners = right_side_out(face)?;
        let before = self.world.clone();
        let workspace = self.world.workspace();
        // Round a floor plan's wall or floor: the sketch and its path go in
        // it, so the sweep follows it when the plan changes.
        let host = crate::viewport::pull::plan_host(&self.world, face);
        if let Some(host) = host
            && axcenity_procedural::plan_sketches::host_of(&self.world, sketch) != Some(host)
        {
            let _ = self.world.set_parent(sketch, Some(host));
        }
        let sketch_name = self.world.get(sketch).map_or("", |s| s.name()).to_owned();
        let spline = self
            .world
            .create(ClassName::Spline)
            .map_err(|e| e.to_string())?;
        let name = tree::unique_name(&self.world, workspace, &format!("{sketch_name} Path"));
        let _ = self.world.set_name(spline, &name);
        let _ = self.world.set_property(spline, "Closed", Value::Bool(true));
        for (i, corner) in corners.iter().enumerate() {
            let point = self
                .world
                .create(ClassName::SplinePoint)
                .map_err(|e| e.to_string())?;
            let _ = self.world.set_name(point, format!("Point{}", i + 1));
            let _ = self.world.set_property(
                point,
                "Position",
                Value::Vector3(Vector3::new(corner.x, corner.y, corner.z)),
            );
            let _ = self.world.set_property(
                point,
                "TangentMode",
                Value::EnumItem(EnumItem {
                    enum_name: "SplineTangentMode".to_owned(),
                    item: "Linear".to_owned(),
                }),
            );
            let _ = self.world.set_parent(point, Some(spline));
        }
        let _ = self.world.set_parent(
            spline,
            Some(if host.is_some() { sketch } else { workspace }),
        );
        let sweep = self
            .world
            .get(sketch)
            .map(|s| s.children().to_vec())
            .unwrap_or_default()
            .into_iter()
            .find(|&c| {
                self.world
                    .get(c)
                    .is_some_and(|c| c.class() == ClassName::Sweep)
            });
        let sweep = match sweep {
            Some(sweep) => sweep,
            None => {
                let sweep = self
                    .world
                    .create(ClassName::Sweep)
                    .map_err(|e| e.to_string())?;
                let name = tree::unique_name(&self.world, sketch, "Sweep");
                let _ = self.world.set_name(sweep, &name);
                let _ = self.world.set_parent(sweep, Some(sketch));
                sweep
            }
        };
        let _ = self
            .world
            .set_property(sweep, "Path", Value::Instance(Some(spline)));
        self.history.record_world(
            &mut self.world,
            format!("Sweep {sketch_name} around a face"),
            before,
        );
        self.history.seal();
        self.select_from_viewport(Some(sweep));
        self.generate_frame();
        Ok(())
    }
}

/// `face`'s outer edge (its biggest outline), turned so that walking it,
/// the right (the way across the path a sweep's X goes, with up the
/// world's Y) points out of the face.
fn right_side_out(face: &Face) -> Result<Vec<Vec3>, String> {
    let outer = face
        .loops
        .iter()
        .max_by(|a, b| loop_size(a).total_cmp(&loop_size(b)))
        .filter(|l| l.len() >= 3)
        .ok_or("the face has no edge to sweep round.")?;
    let middle = outer.iter().copied().sum::<Vec3>() / outer.len() as f32;
    let n = outer.len();
    // A face that stands up (a wall's side) is swept with its own normal
    // as up (`procedural::sketch::path_up`), so its profile stands out of
    // it as it does out of a top.
    let up = if face.normal.y.abs() < 0.5 {
        face.normal
    } else {
        Vec3::Y
    };
    // Each stretch's say, by its length, on which way round is right.
    let out: f32 = (0..n)
        .map(|i| {
            let (a, b) = (outer[i], outer[(i + 1) % n]);
            let right = (b - a).cross(up);
            right.dot((a + b) / 2.0 - middle)
        })
        .sum();
    let mut corners = outer.clone();
    if out < 0.0 {
        corners.reverse();
    }
    Ok(corners)
}

/// How big a loop of points is round (for picking the outer one).
fn loop_size(points: &[Vec3]) -> f32 {
    let middle = points.iter().copied().sum::<Vec3>() / points.len().max(1) as f32;
    points.iter().map(|p| p.distance(middle)).sum()
}
