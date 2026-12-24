//! The Model Studio tab (Phase 55): opening a `.glb`, `.gltf` or `.fbx`
//! (or making a New shape), editing its meshes in Object and Edit mode, and
//! saving it as a `.glb` that MeshParts using it reload.
//!
//! - **Object mode** picks whole objects; G, R and S move them.
//! - **Edit mode** (Tab) picks the active object's vertices, edges or faces
//!   (1, 2, 3): click, Shift-click, box (drag), loop (Alt-click), linked
//!   (L), all (A), grow and shrink (Ctrl + and Ctrl −).
//! - G, R and S (`modal.rs`) or the editor's handles (Move, Rotate and
//!   Scale in the Studio's toolbar) move what's picked, with the toolbar's
//!   snapping and Global or Local axes, round the pivot, and with
//!   proportional editing (O) moving what's near too (`proportional.rs`).
//! - Modeling operations (Phase 56: E, I, Ctrl+B, Ctrl+R, K, M, F and the
//!   Mesh menu; `tools.rs`) run on what's picked as one undo step each;
//!   the adjust panel runs the last one again with new settings in place
//!   of it.
//! - Modifiers (Phase 57; `modifiers.rs`): a stack per object, drawn on
//!   the mesh in the view and saved on it in the `.glb`; the mesh and the
//!   stack go in the model's sidecar.
//! - UVs (Phase 58; `uv_editor.rs`): seams, unwrapping and projections
//!   (U, or the toolbar's UV menu), and the UV editor pane beside the
//!   view, with a checker drawn on the uvs in the view.
//! - Paint mode (Phase 59; `paint.rs`): the active object's material maps
//!   painted in layers, in the view or the UV editor, saved as PNGs.
//! - Sculpt mode (Phase 60; `sculpt.rs`): brushes push the active
//!   object's surface about, with a mask, symmetry, Voxel Remesh and
//!   Subdivide; the view draws it in chunks, sending only touched ones to
//!   the GPU again.
//! - Baking (Phase 61, back in R15; `bake.rs`): a reference object (the
//!   sculpt), Make Low Poly, and Bake (normal, occlusion, curvature and
//!   base color maps onto the active object's uvs). Retopology by hand
//!   stays out (Phase 90).
//! - Rigging (Phase 62; `rig.rs`): Rig mode edits the armature (the
//!   Humanoid template, bones added, extruded, parented, rolled and
//!   mirrored) and skins objects to it; Weights mode paints the weights;
//!   Pose mode turns bones to test them. Save writes a skinned `.glb`.
//!
//! The Studio keeps its own undo history while the mouse is over it; each
//! edit is one step. Save writes the file and records it as one step of the
//! editor's history (`app/model_studio.rs`). The 3D view, picking and the
//! overlay are `view.rs`.

pub mod bake;
mod collision;
mod curve_brush;
mod cut_lines;
mod detail_levels;
mod lattice;
mod live_detail;
mod lods;
pub mod materials;
mod modal;
mod modifiers;
pub mod paint;
mod projector;
mod proportional;
mod quad_remesh;
mod regions;
pub mod rig;
pub mod sculpt;
mod sculpt_layers;
mod stamps;
mod surface;
mod tools;
pub mod uv_editor;
mod validation;
mod vertex_paint;
mod view;

use axcenity_locale::{tr, tr_args, tr_ctx, tr_key};
pub use bake::BakeState;
pub use collision::{COLLISION_HEADER, CollisionShape};
pub use curve_brush::{CopySource, CurveShape, CurveTool};
pub use cut_lines::{CutAction, CutLineTool};
pub use live_detail::LiveDetail;
pub use materials::{MaterialDropTarget, MaterialState};
pub use modal::{Modal, ModalKind};
pub use paint::PaintState;
pub use projector::ProjectorState;
pub use proportional::{Falloff, Pivot, Proportional};
pub use regions::{AreaAction, AreaShape, AreaTool};
pub use rig::RigState;
pub use sculpt::SculptState;
pub use uv_editor::UvEditor;
pub use validation::GameReadyReport;
pub use vertex_paint::PaintChannels;

use std::collections::{BTreeSet, HashMap};

use axcenity_mesh_edit::{
    MeshOp, ModelDoc, PrimitiveSettings, PrimitiveShape, Purpose, SelectMode, Selection, apply,
};
use axcenity_render::glam::{Mat4, Vec3};
use eframe::egui;
use eframe::egui_wgpu::RenderState;

// The editor kit's and editor tools' modules under the names this code
// used inside the editor, so `crate::theme`, `crate::gizmo` and so on work.
#[cfg(any(test, feature = "test-support"))]
use axcenity_editor_kit::snapshot;
use axcenity_editor_kit::theme::{self, icons};
use axcenity_editor_kit::widgets::{self, Role};
use axcenity_editor_kit::{color_palette, responsive, screen, wheel};
use axcenity_editor_tools::gizmo::{self, MoveAxes, Snap, Tool};
use axcenity_editor_tools::preview;
use axcenity_editor_tools::shortcuts::{self, Action};

/// Object mode, Edit mode, Paint, Sculpt, Rig, Weights or Pose mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Object,
    Edit,
    /// Texture painting on the active object (Phase 59).
    Paint,
    /// Sculpting the active object (Phase 60).
    Sculpt,
    /// Editing the model's armature and skinning objects to it (Phase 62).
    Armature,
    /// Painting the active object's weights to the active bone.
    Weights,
    /// Turning bones to test the deformation (not saved).
    Pose,
}

/// What each of the toolbar's modes is for, in the switch's order.
const MODE_TIPS: [&str; 5] = [
    tr_key("Object: pick, move, turn and scale whole objects (Tab goes to Edit)"),
    tr_key("Edit: change the active object's shape, its vertices, edges and faces (Tab)"),
    tr_key("Paint: paint color and surface maps onto the active object"),
    tr_key("Sculpt: push, pull and smooth the surface like clay"),
    tr_key(
        "Rig: give the model bones so it can be animated, paint how much each bone moves, and test a pose",
    ),
];

/// What each of Rig's steps is for.
const RIG_TIPS: [&str; 3] = [
    tr_key("Step 1, Skeleton: add and place bones (Add Humanoid fits a ready-made skeleton)"),
    tr_key(
        "Step 2, Weights: give the mesh weights (Automatic Weights), then paint how strongly each bone moves each part of it",
    ),
    tr_key(
        "Step 3, Test Pose: turn bones to see how the mesh bends. Nothing here is saved: animate in the Animation tab",
    ),
];

/// What the tab asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StudioAction {
    /// Open the model file at this project path.
    Open(String),
    /// Save the open model.
    Save,
    /// Read this project image as the paint brush's image.
    BrushImage(String),
    /// Read this project image as the brush's stamp: the sculpt brush's
    /// in Sculpt mode, else the paint brush's
    /// ([`ModelStudio::use_stamp_image`]).
    StampImage(String),
    /// Read this project image as the Sculpt Projector's
    /// ([`ModelStudio::use_projector_image`]).
    ProjectorImage(String),
    /// Bake the reference onto the active object and write the maps.
    Bake,
    /// Save the open model if it needs it, then open its file in Blender
    /// (R15.4).
    EditInBlender,
    /// Open the model file at this project path again, in place of the
    /// open one: it changed on disk and the user chose to load it.
    Reload(String),
    /// A material asset (`.material.json` / `.vmat`) was dropped onto a
    /// hierarchy material slot or a viewport face; the editor resolves it
    /// into a `ModelMaterial` and calls [`ModelStudio::apply_loaded_material`].
    ApplyMaterialAsset {
        path: String,
        target: MaterialDropTarget,
    },
}

/// Everything an undo step puts back.
#[derive(Clone, Debug)]
struct Snapshot {
    model: ModelDoc,
    mode: Mode,
    active: usize,
    objects: BTreeSet<usize>,
    selection: Selection,
}

/// The last modeling operation run, which the adjust panel can run again
/// with other settings, from the state before it.
#[derive(Clone, Debug)]
pub struct LastOp {
    pub op: MeshOp,
    before: Snapshot,
    /// Each object it ran on, and what was picked of it.
    targets: Vec<(usize, Selection)>,
}

/// A model open in the Studio.
pub struct StudioDoc {
    /// The project path Save writes (a `.glb`).
    pub path: String,
    pub model: ModelDoc,
    pub mode: Mode,
    /// The object Edit mode edits (an index into `model.objects`; one with
    /// a mesh).
    pub active: usize,
    /// The objects picked in Object mode.
    pub objects: BTreeSet<usize>,
    /// What's picked of the active object in Edit mode.
    pub selection: Selection,
    undo: Vec<(String, Snapshot)>,
    redo: Vec<(String, Snapshot)>,
    /// Goes up with every change to the meshes, so the view knows to draw
    /// them again.
    pub revision: u64,
    /// Goes up as a stroke paints, so the view shows the materials again
    /// (the meshes are the same).
    pub paint_revision: u64,
    /// The revision last saved.
    saved: u64,
    /// True once a mask changed since the last save (R15.1b): masks are
    /// saved but aren't undo steps, so they don't change the revision.
    masks_changed: bool,
    /// The last operation, until anything else is done.
    pub last_op: Option<LastOp>,
    /// The object and undo step a modifier change under way goes into.
    modifier_edit: Option<(usize, usize)>,
    /// The object and undo step a sculpt layer change under way goes into
    /// (a drag of its amount is one step).
    layer_edit: Option<(usize, usize)>,
    /// The high-poly object Make Low Poly copies and Bake bakes from
    /// (Phase 61). Not an undo step.
    pub reference: Option<usize>,
    /// The level of detail the view draws objects at: `None` is Auto (swaps
    /// dynamically by screen size using the renderer's `LOD_SCREEN_SIZES`),
    /// `Some(level)` locks the viewport to that level.
    pub lod_preview: Option<usize>,
    /// The shares of the triangles Generate LODs keeps in `_LOD1` and
    /// `_LOD2`.
    pub lod_ratios: [f32; 2],
    /// The active object's levels, for the revision and object they were
    /// counted for ([`StudioDoc::lod_rows`]).
    lod_rows: Option<((u64, usize), Vec<lods::LodRow>)>,
    /// Whether the view outlines collision pieces (R15.2b).
    pub show_collision: bool,
    /// How many pieces Generate Convex Pieces may make.
    pub collision_pieces: u32,
    /// The images embedded in the file it was opened from, as the files
    /// the saved `.glb` names (`textures/…` beside it, relative to the
    /// project) and their bytes. Saving writes those not there yet, or the
    /// saved model would name textures that don't exist.
    pub embedded_textures: Vec<(String, Vec<u8>)>,
}

impl StudioDoc {
    /// `model`, to be saved at `path`. `saved` says whether the file
    /// already holds it.
    pub fn new(path: String, model: ModelDoc, saved: bool) -> StudioDoc {
        let active = model
            .objects
            .iter()
            .position(|object| object.mesh.is_some())
            .unwrap_or(0);
        StudioDoc {
            path,
            model,
            mode: Mode::Object,
            active,
            objects: BTreeSet::from([active]),
            selection: Selection::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 1,
            paint_revision: 0,
            saved: if saved { 1 } else { 0 },
            masks_changed: false,
            last_op: None,
            modifier_edit: None,
            layer_edit: None,
            reference: None,
            lod_preview: None,
            lod_ratios: lods::default_ratios(),
            lod_rows: None,
            show_collision: true,
            collision_pieces: collision::DEFAULT_PIECES,
            embedded_textures: Vec::new(),
        }
    }

    pub fn unsaved(&self) -> bool {
        self.revision != self.saved || self.masks_changed
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.revision;
        self.masks_changed = false;
    }

    /// Puts `mask` (one value per vertex) on object `index`, to be saved
    /// with it (R15.1b). Not an undo step.
    pub fn set_mask(&mut self, index: usize, mask: &[f32]) {
        let Some(object) = self.model.objects.get_mut(index) else {
            return;
        };
        let masked = mask.iter().any(|&value| value > 0.0);
        let kept: &[f32] = if masked { mask } else { &[] };
        if object.mask != kept {
            object.mask = kept.to_vec();
            self.masks_changed = true;
        }
    }

    /// Its file's name, for the tab.
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            model: self.model.clone(),
            mode: self.mode,
            active: self.active,
            objects: self.objects.clone(),
            selection: self.selection.clone(),
        }
    }

    fn restore(&mut self, snapshot: Snapshot) {
        // Masks aren't undo steps: each object keeps the one it has now
        // where its vertices and faces are still the same ones (a stroke
        // only moves them; Voxel Remesh makes new ones).
        let now = std::mem::replace(&mut self.model, snapshot.model);
        for (object, old) in self.model.objects.iter_mut().zip(now.objects) {
            let same = match (&object.mesh, &old.mesh) {
                (Some(a), Some(b)) => {
                    a.vertex_count() == b.vertex_count()
                        && a.half_edges().len() == b.half_edges().len()
                        && a.half_edges()
                            .iter()
                            .zip(b.half_edges())
                            .all(|(a, b)| a.vertex == b.vertex)
                }
                _ => false,
            };
            if object.name == old.name && same {
                object.mask = old.mask;
            }
        }
        self.mode = snapshot.mode;
        self.active = snapshot.active;
        self.objects = snapshot.objects;
        self.selection = snapshot.selection;
        self.revision += 1;
    }

    /// Records `before` (taken with [`snapshot`](Self::snapshot) before an
    /// edit) as an undo step named `label`.
    fn record(&mut self, label: &str, before: Snapshot) {
        self.undo.push((label.to_owned(), before));
        self.redo.clear();
        self.revision += 1;
        self.last_op = None;
    }

    /// Runs `op` on what's picked, as one undo step: in Edit mode on the
    /// active object's picked parts; in Object mode (shading only) on every
    /// face of each picked object.
    pub fn run(&mut self, op: MeshOp) -> Result<(), String> {
        let targets: Vec<(usize, Selection)> = match self.mode {
            Mode::Edit => vec![(self.active, self.selection.clone())],
            Mode::Object
            | Mode::Paint
            | Mode::Sculpt
            | Mode::Armature
            | Mode::Weights
            | Mode::Pose => self
                .objects
                .iter()
                .filter_map(|&object| {
                    let mesh = self.model.objects.get(object)?.mesh.as_ref()?;
                    let mut all = Selection {
                        mode: SelectMode::Face,
                        ..Selection::default()
                    };
                    all.faces = (0..mesh.face_count() as u32).collect();
                    Some((object, all))
                })
                .collect(),
        };
        if targets.is_empty() {
            return Err(tr("Pick something to run it on").to_owned());
        }
        let shading = matches!(
            op,
            MeshOp::ShadeSmooth | MeshOp::ShadeFlat | MeshOp::AutoSmooth { .. }
        );
        if self.mode != Mode::Edit && !shading {
            return Err(tr_args(
                "{operation} works in Edit mode (Tab)",
                &[("operation", &op.label())],
            ));
        }
        let before = self.snapshot();
        self.perform(&op, &before, &targets)?;
        self.record(op.label(), before.clone());
        self.last_op = Some(LastOp {
            op,
            before,
            targets,
        });
        Ok(())
    }

    /// Runs the last operation again with `op`'s settings, in place of how
    /// it ran: no new undo step. On an error the last result stays.
    pub fn adjust(&mut self, op: MeshOp) -> Result<(), String> {
        let Some(last) = self.last_op.take() else {
            return Err(tr("No operation to adjust").to_owned());
        };
        let result = self.perform(&op, &last.before, &last.targets);
        self.last_op = Some(LastOp {
            op: if result.is_ok() { op } else { last.op },
            ..last
        });
        result
    }

    /// Takes the last operation back without a step to redo (a drag that
    /// was cancelled).
    pub fn cancel_last(&mut self) {
        if self.last_op.take().is_some()
            && let Some((_, before)) = self.undo.pop()
        {
            self.restore(before);
        }
    }

    /// `op` on each target's mesh as it was in `before`, put in place.
    fn perform(
        &mut self,
        op: &MeshOp,
        before: &Snapshot,
        targets: &[(usize, Selection)],
    ) -> Result<(), String> {
        let mut results = Vec::new();
        for (object, selection) in targets {
            let Some(mesh) = before
                .model
                .objects
                .get(*object)
                .and_then(|o| o.mesh.as_ref())
            else {
                continue;
            };
            results.push((*object, apply(mesh, selection, op)?));
        }
        for (object, (mesh, selection)) in results {
            self.model.objects[object].mesh = Some(mesh);
            if before.mode == Mode::Edit {
                self.selection = selection;
            }
        }
        self.revision += 1;
        Ok(())
    }

    /// Puts the last edit back. False if there's none.
    pub fn undo(&mut self) -> bool {
        let Some((label, before)) = self.undo.pop() else {
            return false;
        };
        let now = self.snapshot();
        self.restore(before);
        self.redo.push((label, now));
        self.last_op = None;
        self.modifier_edit = None;
        self.layer_edit = None;
        true
    }

    /// Does the last undone edit again. False if there's none.
    pub fn redo(&mut self) -> bool {
        let Some((label, after)) = self.redo.pop() else {
            return false;
        };
        let now = self.snapshot();
        self.restore(after);
        self.undo.push((label, now));
        self.last_op = None;
        self.modifier_edit = None;
        self.layer_edit = None;
        true
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|(label, _)| label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|(label, _)| label.as_str())
    }

    /// About how many bytes its undo and redo steps keep: each is a copy
    /// of the whole model (production readiness P3.1, audit EA03-2).
    pub fn undo_bytes(&self) -> usize {
        self.undo
            .iter()
            .chain(&self.redo)
            .map(|(_, snapshot)| snapshot.model.memory_bytes())
            .sum()
    }

    /// Lets go of the oldest undo step, to keep within the editor's undo
    /// budget. The newest step always stays; false when there's no older
    /// one.
    pub fn drop_oldest_step(&mut self) -> bool {
        if self.undo.len() < 2 {
            return false;
        }
        self.undo.remove(0);
        true
    }

    /// Every step Undo can undo, newest first, then every step Redo can
    /// redo, the next first (EA03-1: Edit ▸ Undo History).
    pub fn step_labels(&self) -> (Vec<&str>, Vec<&str>) {
        let undo = self.undo.iter().rev().map(|(label, _)| label.as_str());
        let redo = self.redo.iter().rev().map(|(label, _)| label.as_str());
        (undo.collect(), redo.collect())
    }

    /// The active object's mesh.
    pub fn mesh(&self) -> Option<&axcenity_mesh_edit::EditMesh> {
        self.model.objects.get(self.active)?.mesh.as_ref()
    }

    /// Tab: into Edit mode on the active object, or back to Object mode.
    pub fn toggle_mode(&mut self) {
        self.last_op = None;
        self.mode = match self.mode {
            Mode::Object if self.mesh().is_some() => Mode::Edit,
            _ => Mode::Object,
        };
    }

    /// Into `mode`, unless [`refuses`](Self::refuses) says why not.
    pub fn set_mode(&mut self, mode: Mode) {
        if self.refuses(mode).is_none() {
            self.last_op = None;
            self.mode = mode;
        }
    }

    /// Why `mode` can't be entered now, in words for the toolbar, or
    /// `None` if it can. Edit, Paint, Sculpt and Weights mode need the
    /// active object to have a mesh; Weights and Pose mode need bones.
    pub fn refuses(&self, mode: Mode) -> Option<&'static str> {
        let bones = self
            .model
            .armature
            .as_ref()
            .is_some_and(|arm| !arm.bones.is_empty());
        match mode {
            Mode::Object | Mode::Armature => None,
            Mode::Edit | Mode::Paint | Mode::Sculpt | Mode::Weights if self.mesh().is_none() => {
                Some(tr("Pick an object with a mesh first (a group has none)."))
            }
            Mode::Weights | Mode::Pose if !bones => Some(tr(
                "Add bones first: in Bones, click Add Humanoid or Add Bone.",
            )),
            _ => None,
        }
    }

    /// 1, 2 or 3: what Edit mode picks, keeping what's covered.
    pub fn set_select_mode(&mut self, mode: SelectMode) {
        let Some(mesh) = self
            .model
            .objects
            .get(self.active)
            .and_then(|o| o.mesh.as_ref())
        else {
            return;
        };
        self.selection.convert(mesh, mode);
    }

    /// Makes `object` the active one and picks it (or with `extend` adds
    /// or takes it off).
    pub fn click_object(&mut self, object: Option<usize>, extend: bool) {
        match (object, extend) {
            (Some(object), true) => {
                if !self.objects.remove(&object) {
                    self.objects.insert(object);
                }
            }
            (Some(object), false) => self.objects = BTreeSet::from([object]),
            (None, false) => self.objects.clear(),
            (None, true) => {}
        }
        if let Some(object) = object
            && self.objects.contains(&object)
            && self.model.objects[object].mesh.is_some()
            && object != self.active
        {
            self.active = object;
            self.selection.clear();
        }
    }

    /// A selection command on the active mesh (picking, loops, linked,
    /// grow, shrink), which isn't an undo step.
    pub fn select(&mut self, change: impl FnOnce(&mut Selection, &axcenity_mesh_edit::EditMesh)) {
        let Some(mesh) = self
            .model
            .objects
            .get(self.active)
            .and_then(|o| o.mesh.as_ref())
        else {
            return;
        };
        change(&mut self.selection, mesh);
        self.last_op = None;
    }

    /// What a move moves: each object and its vertices.
    pub fn targets(&self) -> Vec<(usize, Vec<u32>)> {
        match self.mode {
            Mode::Edit => self
                .mesh()
                .map(|mesh| vec![(self.active, self.selection.vertices_of(mesh))])
                .unwrap_or_default()
                .into_iter()
                .filter(|(_, vertices)| !vertices.is_empty())
                .collect(),
            Mode::Object
            | Mode::Paint
            | Mode::Sculpt
            | Mode::Armature
            | Mode::Weights
            | Mode::Pose => self
                .objects
                .iter()
                .filter_map(|&object| {
                    let mesh = self.model.objects.get(object)?.mesh.as_ref()?;
                    Some((object, (0..mesh.vertex_count() as u32).collect()))
                })
                .collect(),
        }
    }

    /// The middle of what a move moves, and its own axes' Y (the picked
    /// faces' normal in Edit mode).
    pub fn pivot(&self) -> Option<(Vec3, Vec3)> {
        if self.mode == Mode::Edit {
            let mesh = self.mesh()?;
            return Some((self.selection.center(mesh)?, self.selection.normal(mesh)));
        }
        let (sum, count) = self
            .targets()
            .iter()
            .flat_map(|(object, vertices)| {
                let mesh = self.model.objects[*object].mesh.as_ref();
                vertices
                    .iter()
                    .filter_map(move |&v| Some(mesh?.position(v)))
            })
            .fold((Vec3::ZERO, 0), |(sum, count), p| (sum + p, count + 1));
        (count > 0).then(|| (sum / count as f32, Vec3::ZERO))
    }

    /// The positions of `targets` now, to move from or put back.
    fn positions_of(&self, targets: &[(usize, Vec<u32>)]) -> Vec<Vec<Vec3>> {
        targets
            .iter()
            .map(|(object, vertices)| {
                let mesh = self.model.objects[*object].mesh.as_ref();
                vertices
                    .iter()
                    .map(|&v| mesh.map_or(Vec3::ZERO, |mesh| mesh.position(v)))
                    .collect()
            })
            .collect()
    }

    /// Puts `targets` at `positions` (one each).
    fn set_points(&mut self, targets: &[(usize, Vec<u32>)], positions: &[Vec<Vec3>]) {
        for ((object, vertices), positions) in targets.iter().zip(positions) {
            if let Some(mesh) = self.model.objects[*object].mesh.as_mut() {
                mesh.set_positions(vertices, positions);
            }
        }
        self.revision += 1;
    }

    /// Moves what's picked by `matrix` at once, as one undo step named
    /// `label`.
    #[cfg(any(test, feature = "test-support"))]
    pub fn transform(&mut self, label: &str, matrix: Mat4) -> bool {
        let targets = self.targets();
        if targets.is_empty() {
            return false;
        }
        let before = self.snapshot();
        let moved: Vec<Vec<Vec3>> = self
            .positions_of(&targets)
            .into_iter()
            .map(|start| start.iter().map(|&p| matrix.transform_point3(p)).collect())
            .collect();
        self.set_points(&targets, &moved);
        self.record(label, before);
        true
    }
}

/// A move being dragged (a handle or a key's): what it moves, from where,
/// and the state to undo to.
struct Moving {
    targets: Vec<(usize, Vec<u32>)>,
    start: Vec<Vec<Vec3>>,
    /// Each vertex's distance from the nearest picked one (0 for picked
    /// ones; others are there for proportional editing).
    distances: Vec<Vec<f32>>,
    /// Each vertex's own pivot, with Individual Origins.
    origins: Vec<Vec<Option<Vec3>>>,
    /// The move's pivot.
    center: Vec3,
    before: Snapshot,
}

impl Moving {
    /// What a move of `doc`'s picked parts round `center` moves: with
    /// proportional editing on (in Edit mode), every vertex, by its
    /// distance.
    fn begin(doc: &StudioDoc, center: Vec3, how: &MoveSettings) -> Option<Moving> {
        let picked = doc.targets();
        if picked.is_empty() {
            return None;
        }
        let mut targets = Vec::new();
        let mut distances = Vec::new();
        let mut origins = Vec::new();
        for (object, vertices) in picked {
            let Some(mesh) = doc.model.objects[object].mesh.as_ref() else {
                continue;
            };
            let near: Vec<(u32, f32)> = if doc.mode == Mode::Edit && how.proportional.on {
                let mut near: Vec<(u32, f32)> =
                    proportional::distances(mesh, &vertices, f32::INFINITY)
                        .into_iter()
                        .collect();
                near.sort_by_key(|&(v, _)| v);
                near
            } else {
                vertices.iter().map(|&v| (v, 0.0)).collect()
            };
            let own: HashMap<u32, Vec3> = match (how.pivot, doc.mode) {
                (Pivot::Individual, Mode::Edit) => proportional::origins(mesh, &doc.selection),
                (Pivot::Individual, Mode::Object) => {
                    let middle = vertices.iter().map(|&v| mesh.position(v)).sum::<Vec3>()
                        / vertices.len().max(1) as f32;
                    vertices.iter().map(|&v| (v, middle)).collect()
                }
                _ => HashMap::new(),
            };
            origins.push(near.iter().map(|(v, _)| own.get(v).copied()).collect());
            distances.push(near.iter().map(|&(_, d)| d).collect());
            targets.push((object, near.into_iter().map(|(v, _)| v).collect()));
        }
        Some(Moving {
            start: doc.positions_of(&targets),
            targets,
            distances,
            origins,
            center,
            before: doc.snapshot(),
        })
    }

    /// Shows the move as `matrix` takes it, each vertex as much of the way
    /// as proportional editing says. In Edit mode a clipping Mirror keeps
    /// vertices from crossing its plane.
    fn update(&self, doc: &mut StudioDoc, matrix: Mat4, proportional: &Proportional) {
        let mut moved: Vec<Vec<Vec3>> = self
            .start
            .iter()
            .zip(&self.distances)
            .zip(&self.origins)
            .map(|((start, distances), origins)| {
                start
                    .iter()
                    .zip(distances)
                    .zip(origins)
                    .map(|((&p, &distance), origin)| {
                        let weight = if proportional.on {
                            proportional.falloff.weight(distance, proportional.radius)
                        } else if distance == 0.0 {
                            1.0
                        } else {
                            0.0
                        };
                        let (matrix, center) = match origin {
                            Some(origin) => {
                                (proportional::around(matrix, self.center, *origin), *origin)
                            }
                            None => (matrix, self.center),
                        };
                        proportional::partial(matrix, weight, center).transform_point3(p)
                    })
                    .collect()
            })
            .collect();
        if doc.mode == Mode::Edit {
            for ((object, _), (moved, start)) in
                self.targets.iter().zip(moved.iter_mut().zip(&self.start))
            {
                let stack = &doc.model.objects[*object].modifiers;
                for (point, &from) in moved.iter_mut().zip(start) {
                    *point = axcenity_mesh_edit::clip(stack, from, *point);
                }
            }
        }
        doc.set_points(&self.targets, &moved);
    }

    /// Keeps the move as one undo step named `label`.
    fn finish(self, doc: &mut StudioDoc, label: &str) {
        doc.record(label, self.before);
    }

    /// Puts everything back where it started.
    fn cancel(self, doc: &mut StudioDoc) {
        doc.set_points(&self.targets, &self.start);
    }
}

/// How moves move: the pivot, the 3D cursor and proportional editing.
#[derive(Clone, Copy, Debug, Default)]
pub struct MoveSettings {
    pub pivot: Pivot,
    pub cursor: Vec3,
    pub proportional: Proportional,
}

impl MoveSettings {
    /// The point a move of `doc`'s picked parts goes round.
    fn center(&self, doc: &StudioDoc) -> Option<Vec3> {
        let (median, _) = doc.pivot()?;
        Some(match self.pivot {
            Pivot::Median | Pivot::Individual => median,
            Pivot::Cursor => self.cursor,
            Pivot::BoundingBox => {
                let (min, max) = doc
                    .targets()
                    .iter()
                    .flat_map(|(object, vertices)| {
                        let mesh = doc.model.objects[*object].mesh.as_ref();
                        vertices
                            .iter()
                            .filter_map(move |&v| Some(mesh?.position(v)))
                    })
                    .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(min, max), p| {
                        (min.min(p), max.max(p))
                    });
                (min + max) / 2.0
            }
        })
    }
}

/// Undockable inspector icon tabs along the edge of Model Studio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InspectorTab {
    #[default]
    ObjectPhysics,
    MaterialsLods,
    RiggingWeights,
}

impl InspectorTab {
    pub const ALL: [InspectorTab; 3] = [
        InspectorTab::ObjectPhysics,
        InspectorTab::MaterialsLods,
        InspectorTab::RiggingWeights,
    ];

    pub fn label(self) -> &'static str {
        match self {
            InspectorTab::ObjectPhysics => tr("Object / Physics"),
            InspectorTab::MaterialsLods => tr("Materials / LODs"),
            InspectorTab::RiggingWeights => tr("Rigging / Weights"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            InspectorTab::ObjectPhysics => icons::CUBE,
            InspectorTab::MaterialsLods => icons::PAINT_BRUSH,
            InspectorTab::RiggingWeights => icons::BONE,
        }
    }
}

/// About how wide Edit mode's Vertex, Edge and Face buttons are.
const SELECT_MODES_WIDTH: f32 = 250.0;
/// Narrower than this (points), the inspector stacks above the view
/// instead of docking beside it.
const STACK_BELOW: f32 = 420.0;

/// The Model Studio tab.
pub struct ModelStudio {
    pub doc: Option<StudioDoc>,
    /// The shape and sizes New makes.
    pub new_settings: PrimitiveSettings,
    /// Which handles the view shows (Select shows none).
    pub tool: Tool,
    /// Global or Local axes, for the handles.
    pub axes: MoveAxes,
    /// Draw each face's normal.
    pub show_normals: bool,
    /// When true (Alt+Z), Edit-mode overlays and selection pass through the mesh.
    pub xray: bool,
    /// The pivot, the 3D cursor and proportional editing.
    pub moves: MoveSettings,
    /// The UV editor pane and the uv tools' settings.
    pub uv: UvEditor,
    /// Paint mode's brush, map, layer and strokes.
    pub paint: PaintState,
    /// Sculpt mode's brush, the sculpt and its strokes.
    pub sculpt: SculptState,
    /// The reference, Make Low Poly and Bake (Phase 61, back in R15).
    pub bake: BakeState,
    /// The active bone, the weight brush and the pose tested (Phase 62).
    pub rig: RigState,
    /// Material slots & direct face material painting state.
    pub materials: MaterialState,
    /// Path of a material asset currently being dragged from the Assets panel
    /// (set by the editor each frame while hovering).
    pub dragged_material: Option<String>,
    /// Path of a material asset released this frame from the Assets panel.
    pub dropped_material: Option<String>,
    /// The project's images, for a paint brush's image.
    pub images: Vec<String>,
    /// A keyboard move under way, and what it moves.
    modal: Option<(Modal, Moving)>,
    /// The knife or loop cut under way, a value being dragged, or a menu.
    tools: tools::Tools,
    view: view::View,
    /// The mouse was over the tab last frame, so undo and keys are its.
    hovered: bool,
    /// A model waiting to replace one with unsaved changes.
    pending: Option<StudioDoc>,
    /// The open model's file changed on disk since it was opened or saved
    /// (Blender saved it, say), and the user hasn't answered yet.
    changed_on_disk: bool,
    /// A hash of the bytes the editor last wrote to the open model's file,
    /// so its own save isn't taken for another program's.
    written: Option<u64>,
    /// Why the last mode picked on the toolbar couldn't be entered, and
    /// the mode the Studio stayed in (the note goes once that changes).
    mode_note: Option<(Mode, &'static str)>,
    /// Lines for the Console.
    pub notices: Vec<String>,
    /// Active inspector icon tab in the side panel.
    pub inspector_tab: InspectorTab,
    /// Whether the side panel (the inspector) is open: it docks on the
    /// right and collapses like every workspace's settings (`panels`).
    pub inspector_open: bool,
    /// Inspector tabs popped out into floating windows (multi-monitor friendly).
    pub undocked_tabs: BTreeSet<InspectorTab>,
    /// Last mode seen, so mode switches auto-focus the matching inspector tab.
    last_mode: Mode,
    /// The active object's modifiers that couldn't run, worked out for
    /// this revision and object.
    stack_errors: (u64, usize, Vec<(usize, String)>),
    /// A Lattice modifier's points being edited in the view.
    lattice: lattice::LatticeEdit,
}

impl Default for ModelStudio {
    fn default() -> Self {
        Self {
            doc: None,
            new_settings: PrimitiveSettings::default(),
            tool: Tool::Select,
            axes: MoveAxes::Global,
            show_normals: false,
            xray: false,
            moves: MoveSettings::default(),
            uv: UvEditor::default(),
            paint: PaintState::default(),
            sculpt: SculptState::default(),
            bake: BakeState::default(),
            rig: RigState::default(),
            materials: MaterialState::default(),
            dragged_material: None,
            dropped_material: None,
            images: Vec::new(),
            modal: None,
            tools: tools::Tools::default(),
            view: view::View::default(),
            hovered: false,
            pending: None,
            changed_on_disk: false,
            written: None,
            mode_note: None,
            notices: Vec::new(),
            inspector_tab: InspectorTab::ObjectPhysics,
            inspector_open: true,
            undocked_tabs: BTreeSet::new(),
            last_mode: Mode::Object,
            stack_errors: (0, 0, Vec::new()),
            lattice: lattice::LatticeEdit::default(),
        }
    }
}

impl ModelStudio {
    /// True while the mouse is over the tab: undo, redo and the Studio's
    /// keys are its, not the world's.
    pub fn has_pointer(&self) -> bool {
        self.hovered
    }

    /// Until the tab is drawn again, the mouse isn't over it.
    pub fn forget_pointer(&mut self) {
        self.hovered = false;
    }

    /// As if the mouse were over the tab (or not), for tests.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_pointer(&mut self, over: bool) {
        self.hovered = over;
    }

    /// True while a move is being dragged, which undo mustn't interrupt.
    pub fn is_dragging(&self) -> bool {
        self.modal.is_some()
            || self.view.dragging()
            || self.tools.busy()
            || self.uv.busy()
            || self.paint.busy()
            || self.sculpt.busy()
            || self.rig.busy()
            || self.materials.busy()
            || self.lattice.dragging()
    }

    /// Applies a material asset resolved by the editor onto a hierarchy slot
    /// or onto viewport face(s).
    pub fn apply_loaded_material(
        &mut self,
        target: MaterialDropTarget,
        material: axcenity_assets::ModelMaterial,
    ) {
        let Some(doc) = &mut self.doc else {
            return;
        };
        match target {
            MaterialDropTarget::Slot { object, slot } => {
                if doc.replace_material_slot(object, slot, material) {
                    self.materials.active_slot = slot;
                    self.paint.slot = slot as u32;
                }
            }
            MaterialDropTarget::Faces { object, faces } => {
                if let Some(slot) = doc.paint_faces_with_material(object, &faces, material) {
                    self.materials.active_slot = slot;
                    self.paint.slot = slot as u32;
                }
            }
        }
    }

    /// Shows `doc`, unless the open one has unsaved changes: then it waits
    /// for an answer.
    /// The path of the model waiting to open once the open one's unsaved
    /// changes are kept or given up, if any.
    pub fn pending_path(&self) -> Option<&str> {
        self.pending.as_ref().map(|doc| doc.path.as_str())
    }

    pub fn open(&mut self, doc: StudioDoc) {
        if self.doc.as_ref().is_some_and(StudioDoc::unsaved) {
            self.pending = Some(doc);
        } else {
            self.show_doc(doc);
        }
    }

    fn show_doc(&mut self, doc: StudioDoc) {
        self.modal = None;
        self.tools = tools::Tools::default();
        self.uv.forget();
        self.paint.forget();
        self.sculpt.forget();
        self.bake.forget();
        self.rig.forget();
        self.materials.forget();
        self.view.frame_doc(&doc);
        self.doc = Some(doc);
        self.changed_on_disk = false;
        self.written = None;
    }

    /// The editor wrote `bytes` to the open model's file (Save).
    pub fn note_written(&mut self, bytes: &[u8]) {
        self.written = Some(hash(bytes));
    }

    /// The project file `path` changed on disk, now holding `bytes`
    /// (`None` if it's gone). If it's the open model's and not what the
    /// editor last wrote there, the tab offers to load it again (R15.4).
    pub fn file_changed(&mut self, path: &str, bytes: Option<&[u8]>) {
        let Some(doc) = &self.doc else {
            return;
        };
        if doc.path.is_empty() || doc.path != path {
            return;
        }
        if let Some(bytes) = bytes
            && self.written != Some(hash(bytes))
        {
            self.changed_on_disk = true;
        }
    }

    /// True while the tab offers to load its file again.
    pub fn offers_reload(&self) -> bool {
        self.changed_on_disk
    }

    /// Undoes the open model's last edit. False if there was none.
    pub fn undo(&mut self) -> bool {
        if self.is_dragging() {
            return true;
        }
        self.doc.as_mut().is_some_and(StudioDoc::undo)
    }

    pub fn redo(&mut self) -> bool {
        if self.is_dragging() {
            return true;
        }
        self.doc.as_mut().is_some_and(StudioDoc::redo)
    }

    /// The tab: its toolbar, object list and 3D view. `models` are the
    /// project's model files, for Open.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        models: &[String],
        snap: Snap,
        editable: bool,
    ) -> Vec<StudioAction> {
        let mut actions = Vec::new();
        self.hovered = ui.rect_contains_pointer(ui.max_rect());
        self.pending_bar(ui);
        self.disk_bar(ui, editable, &mut actions);
        self.toolbar(ui, models, editable, &mut actions);
        ui.separator();
        // With none open, the editor draws its start screen below (the
        // kit's `opener`).
        if self.doc.is_none() {
            return actions;
        };

        // Auto-switch the docked inspector tab when the user changes Studio mode.
        if let Some(mode) = self.doc.as_ref().map(|d| d.mode)
            && mode != self.last_mode
        {
            self.last_mode = mode;
            self.inspector_tab = match mode {
                Mode::Paint => InspectorTab::MaterialsLods,
                Mode::Armature | Mode::Weights | Mode::Pose => InspectorTab::RiggingWeights,
                Mode::Object | Mode::Edit | Mode::Sculpt => InspectorTab::ObjectPhysics,
            };
        }

        // Reserve space at the bottom for the one-click Game Ready validation bar.
        let bar_height = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(validation::bar_height_id()))
            .unwrap_or(validation::MIN_BAR_HEIGHT);
        let main_height = (ui.available_height() - bar_height).max(64.0);
        ui.allocate_ui(egui::vec2(ui.available_width(), main_height), |ui| {
            if ui.available_width() < STACK_BELOW {
                // Too narrow for a side panel: the inspector above the view.
                responsive::split(ui, STACK_BELOW, 0.28, |ui, pane| {
                    if pane == 0 {
                        self.inspector_side(ui, editable, &mut actions);
                    } else {
                        self.view_side(ui, render_state, snap, editable, &mut actions);
                    }
                });
                return;
            }
            let mut open = self.inspector_open;
            axcenity_editor_kit::panels::panel(
                ui,
                axcenity_editor_kit::panels::Edge::Right,
                "studio inspector",
                &mut open,
                |ui| self.inspector_side(ui, editable, &mut actions),
            );
            self.inspector_open = open;
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    self.view_side(ui, render_state, snap, editable, &mut actions)
                });
        });

        // Floating windows for any undocked inspector tabs.
        self.show_undocked_tabs(ui.ctx(), editable, &mut actions);

        // One-click "Game Ready" validation status bar along the bottom edge.
        self.validation_bar(ui, editable);

        actions
    }

    /// The side panel: its icon tabs (each can be undocked into a window)
    /// and the active tab's contents.
    fn inspector_side(
        &mut self,
        ui: &mut egui::Ui,
        editable: bool,
        actions: &mut Vec<StudioAction>,
    ) {
        // Clean icon tab bar along the top edge of the inspector,
        // with an undock/pop-out button per tab.
        ui.horizontal(|ui| {
            for tab in InspectorTab::ALL {
                let undocked = self.undocked_tabs.contains(&tab);
                let tip = if undocked {
                    tr_args("{tab} (undocked — click to dock back)", &[("tab", &tab.label())])
                } else {
                    tab.label().to_owned()
                };
                if widgets::icon_button(
                    ui,
                    tab.icon(),
                    &tip,
                    !undocked && self.inspector_tab == tab,
                )
                .clicked()
                {
                    self.undocked_tabs.remove(&tab);
                    self.inspector_tab = tab;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let current = self.inspector_tab;
                let is_undocked = self.undocked_tabs.contains(&current);
                if widgets::icon_button(
                    ui,
                    icons::ARROW_SQUARE_OUT,
                    if is_undocked {
                        tr("Dock this inspector tab back into the side panel")
                    } else {
                        tr("Undock this inspector tab into a floating window (multi-monitor friendly)")
                    },
                    is_undocked,
                )
                .clicked()
                {
                    if is_undocked {
                        self.undocked_tabs.remove(&current);
                    } else {
                        self.undocked_tabs.insert(current);
                    }
                }
            });
        });
        ui.separator();
        let active_tab = self.inspector_tab;
        // A solid scroll bar, shown whenever there's more below, rather
        // than one that only appears under the mouse: a row cut off at the
        // bottom then reads as more to scroll to.
        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::vertical()
            .id_salt(("studio side", active_tab))
            .show(ui, |ui| {
                if self.undocked_tabs.contains(&active_tab) {
                    ui.weak(tr_args(
                        "{tab} is open in a floating window.",
                        &[("tab", &active_tab.label())],
                    ));
                    if ui.button(tr("Dock back here")).clicked() {
                        self.undocked_tabs.remove(&active_tab);
                    }
                } else {
                    self.inspector_tab_contents(ui, active_tab, editable, actions);
                }
            });
    }

    /// The 3D view, with the UV editor beside it when that's open.
    fn view_side(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        snap: Snap,
        editable: bool,
        actions: &mut Vec<StudioAction>,
    ) {
        if self.uv.open && self.doc.as_ref().is_some_and(|doc| shows_uvs(doc.mode)) {
            self.view_and_uvs(ui, render_state, snap, editable, actions);
        } else {
            self.viewport(ui, render_state, snap, editable, actions);
        }
    }

    /// Renders the contents of one inspector tab (either docked or in a
    /// floating undocked window).
    fn inspector_tab_contents(
        &mut self,
        ui: &mut egui::Ui,
        tab: InspectorTab,
        editable: bool,
        actions: &mut Vec<StudioAction>,
    ) {
        match tab {
            InspectorTab::ObjectPhysics => {
                self.object_list(ui, editable, actions);
                ui.add_space(8.0);
                if self.doc.as_ref().is_some_and(|d| d.mode == Mode::Sculpt) {
                    self.sculpt_panel(ui, editable, actions);
                } else {
                    self.modifier_panel(ui, editable);
                    self.bake_panel(ui, editable, actions);
                }
            }
            InspectorTab::MaterialsLods => {
                if let Some(doc) = &mut self.doc {
                    materials::panel(ui, doc, &mut self.materials, editable);
                    ui.add_space(8.0);
                    lods::panel(ui, doc, editable, &mut self.notices);
                }
                if self.doc.as_ref().is_some_and(|d| d.mode == Mode::Paint) {
                    ui.add_space(8.0);
                    self.paint_panel(ui, editable, actions);
                }
            }
            InspectorTab::RiggingWeights => {
                self.rig_panel(ui, editable);
            }
        }
    }

    /// Renders any undocked inspector tabs as movable, resizable floating
    /// windows. Closing a window docks the tab back.
    fn show_undocked_tabs(
        &mut self,
        ctx: &egui::Context,
        editable: bool,
        actions: &mut Vec<StudioAction>,
    ) {
        let tabs: Vec<InspectorTab> = self.undocked_tabs.iter().copied().collect();
        for tab in tabs {
            let mut open = true;
            egui::Window::new(theme::with_icon(tab.icon(), tab.label()))
                .id(egui::Id::new(("studio undocked", tab)))
                .open(&mut open)
                .default_width(300.0)
                .resizable(true)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("studio undocked scroll", tab))
                        .show(ui, |ui| {
                            self.inspector_tab_contents(ui, tab, editable, actions);
                        });
                });
            if !open {
                self.undocked_tabs.remove(&tab);
            }
        }
    }

    /// Offers to load the open model's file again after another program
    /// (Blender) saved it, keeping the edits here if the user says so.
    fn disk_bar(&mut self, ui: &mut egui::Ui, editable: bool, actions: &mut Vec<StudioAction>) {
        if !self.changed_on_disk {
            return;
        }
        let Some(doc) = &self.doc else {
            return;
        };
        let palette = theme::palette(ui.ctx());
        let unsaved = doc.unsaved();
        let path = doc.path.clone();
        responsive::toolbar(ui, |ui| {
            let text = if unsaved {
                tr_args(
                    "{model} was changed outside the editor. Load it again, losing your edits here?",
                    &[("model", &doc.name())],
                )
            } else {
                tr_args(
                    "{model} was changed outside the editor.",
                    &[("model", &doc.name())],
                )
            };
            ui.colored_label(palette.warning, text);
            let role = if unsaved { Role::Danger } else { Role::Primary };
            if ui
                .add_enabled(
                    editable,
                    widgets::button(
                        role,
                        Some(icons::ARROW_CLOCKWISE),
                        tr("Load it again"),
                        &palette,
                    ),
                )
                .clicked()
            {
                actions.push(StudioAction::Reload(path.clone()));
                self.changed_on_disk = false;
            }
            let keep = if unsaved {
                tr("Keep my edits")
            } else {
                tr("Not now")
            };
            if ui.button(keep).clicked() {
                self.changed_on_disk = false;
            }
        });
    }

    /// Asks before a model replaces one with unsaved changes.
    fn pending_bar(&mut self, ui: &mut egui::Ui) {
        let Some(pending) = &self.pending else {
            return;
        };
        let current = self.doc.as_ref().map_or("", StudioDoc::name).to_owned();
        let palette = theme::palette(ui.ctx());
        let mut answer = None;
        responsive::toolbar(ui, |ui| {
            ui.colored_label(
                palette.warning,
                tr_args(
                    "{current} has unsaved changes. Open {other} anyway?",
                    &[("current", &current), ("other", &pending.name())],
                ),
            );
            if ui
                .add(widgets::button(
                    Role::Danger,
                    None,
                    tr("Discard and open"),
                    &palette,
                ))
                .clicked()
            {
                answer = Some(true);
            }
            if ui.button(tr("Keep editing")).clicked() {
                answer = Some(false);
            }
        });
        match answer {
            Some(true) => {
                let doc = self.pending.take().expect("checked above");
                self.show_doc(doc);
            }
            Some(false) => self.pending = None,
            None => {}
        }
    }

    fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        models: &[String],
        editable: bool,
        actions: &mut Vec<StudioAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        responsive::toolbar(ui, |ui| {
            ui.add_enabled_ui(editable, |ui| {
                axcenity_editor_kit::widgets::menu_button(ui, Some(icons::PLUS), tr("New"), |ui| {
                    if self.new_menu(ui) {
                        let doc = StudioDoc::new(
                            String::new(),
                            ModelDoc::primitive(&self.new_settings),
                            false,
                        );
                        self.open(doc);
                        ui.close();
                    }
                });
                axcenity_editor_kit::widgets::menu_button(
                    ui,
                    Some(icons::FOLDER_OPEN),
                    tr("Open"),
                    |ui| {
                        if models.is_empty() {
                            ui.weak(tr("The project has no models yet."));
                        }
                        egui::ScrollArea::vertical()
                            .max_height(320.0)
                            .show(ui, |ui| {
                                for path in models {
                                    if ui.button(path).clicked() {
                                        actions.push(StudioAction::Open(path.clone()));
                                        ui.close();
                                    }
                                }
                            });
                    },
                );
            });
            let Some(doc) = &mut self.doc else {
                return;
            };
            let label = if doc.unsaved() {
                tr("Save*")
            } else {
                tr("Save")
            };
            if ui
                .add_enabled(
                    editable,
                    widgets::button(Role::Primary, Some(icons::FLOPPY_DISK), label, &palette),
                )
                .on_hover_text(tr_args(
                    "Write {file} as a .glb. MeshParts using it reload.",
                    &[("file", &save_name(doc))],
                ))
                .clicked()
            {
                actions.push(StudioAction::Save);
            }
            if ui
                .add_enabled(
                    editable,
                    widgets::button(
                        Role::Secondary,
                        Some(icons::ARROW_SQUARE_OUT),
                        tr("Edit in Blender"),
                        &palette,
                    ),
                )
                .on_hover_text(tr(
                    "Save, then open the .glb in Blender. Saving there (Ctrl+S) sends it \
                     back, and this tab offers to load it again.",
                ))
                .clicked()
            {
                actions.push(StudioAction::EditInBlender);
            }
            ui.separator();
            // Five modes; Rig's three steps (bones, weights, a test pose)
            // are a second switch beside it, as Edit's vertex, edge and
            // face are.
            let shown = match doc.mode {
                Mode::Weights | Mode::Pose => Mode::Armature,
                mode => mode,
            };
            let mut picked = shown;
            let (changed, _) = widgets::segmented_tips(
                ui,
                &mut picked,
                &[
                    (Mode::Object, Some(icons::CUBE), tr("Object")),
                    (Mode::Edit, Some(icons::POLYGON), tr("Edit")),
                    (Mode::Paint, Some(icons::PAINT_BRUSH), tr("Paint")),
                    (Mode::Sculpt, Some(icons::HAND_GRABBING), tr("Sculpt")),
                    (Mode::Armature, Some(icons::BONE), tr("Rig")),
                ],
                &MODE_TIPS.map(tr),
            );
            if changed {
                self.mode_note = doc.refuses(picked).map(|why| (doc.mode, why));
                doc.set_mode(picked);
            }
            if matches!(doc.mode, Mode::Armature | Mode::Weights | Mode::Pose) {
                let mut step = doc.mode;
                // One control of three buttons: wrap it whole.
                responsive::room_for(ui, 310.0);
                let (changed, _) = widgets::segmented_tips(
                    ui,
                    &mut step,
                    &[
                        (Mode::Armature, Some(icons::BONE), tr("1 Skeleton")),
                        (Mode::Weights, Some(icons::DROP_HALF), tr("2 Weights")),
                        (
                            Mode::Pose,
                            Some(icons::PERSON_SIMPLE_RUN),
                            tr("3 Test Pose"),
                        ),
                    ],
                    &RIG_TIPS.map(tr),
                );
                if changed {
                    self.mode_note = doc.refuses(step).map(|why| (doc.mode, why));
                    doc.set_mode(step);
                }
            }
            if doc.mode == Mode::Edit {
                let mut select = doc.selection.mode;
                // Three buttons drawn as one: onto the next row when they
                // don't fit, not past the tab's edge.
                responsive::room_for(ui, SELECT_MODES_WIDTH);
                if widgets::segmented(
                    ui,
                    &mut select,
                    &[
                        (SelectMode::Vertex, Some(icons::DOT_OUTLINE), tr("Vertex")),
                        (SelectMode::Edge, Some(icons::LINE_SEGMENT), tr("Edge")),
                        (
                            SelectMode::Face,
                            Some(icons::SELECTION),
                            tr_ctx("mesh", "Face"),
                        ),
                    ],
                ) {
                    doc.set_select_mode(select);
                }
            }
            match self.mode_note {
                Some((stayed, note)) if stayed == doc.mode => {
                    ui.colored_label(palette.warning, theme::with_icon(icons::WARNING, note));
                }
                _ => self.mode_note = None,
            }
            // Only what works in this mode: the handles, axes, Mesh menu
            // and pivot are for modeling; Paint keeps the UV tools, and
            // Rig the 3D cursor its Add Bone uses.
            let mode = doc.mode;
            let modeling = matches!(mode, Mode::Object | Mode::Edit);
            if modeling {
                ui.separator();
                for (tool, icon, name) in [
                    (Tool::Select, icons::CURSOR, tr("Select (no handles)")),
                    (
                        Tool::Move,
                        icons::ARROWS_OUT_CARDINAL,
                        tr("Move handles (G)"),
                    ),
                    (
                        Tool::Rotate,
                        icons::ARROWS_CLOCKWISE,
                        tr("Rotate handles (R)"),
                    ),
                    (Tool::Scale, icons::ARROWS_OUT, tr("Scale handles (S)")),
                ] {
                    if widgets::icon_button(ui, icon, name, self.tool == tool).clicked() {
                        self.tool = tool;
                    }
                }
                let mut local = self.axes == MoveAxes::Local;
                if widgets::icon_button(
                    ui,
                    icons::GLOBE,
                    tr("Local axes: the selection's own (the picked faces' normal is Y)"),
                    local,
                )
                .clicked()
                {
                    local = !local;
                    self.axes = if local {
                        MoveAxes::Local
                    } else {
                        MoveAxes::Global
                    };
                }
                if widgets::icon_button(
                    ui,
                    icons::ARROW_UP_RIGHT,
                    tr("Show normals"),
                    self.show_normals,
                )
                .clicked()
                {
                    self.show_normals = !self.show_normals;
                }
                if widgets::icon_button(
                    ui,
                    icons::EYE,
                    tr("X-Ray / Select Through (Alt+Z): draw and pick occluded back-faces"),
                    self.xray,
                )
                .clicked()
                {
                    self.xray = !self.xray;
                }
                if widgets::icon_button(
                    ui,
                    icons::SHIELD,
                    tr("Show Collisions: toggle green wireframe collision hulls"),
                    doc.show_collision,
                )
                .clicked()
                {
                    doc.show_collision = !doc.show_collision;
                }
            }
            ui.separator();
            let undo = doc
                .undo_label()
                .map(|label| tr_args("Undo {label} (Ctrl+Z)", &[("label", &label)]));
            if ui
                .add_enabled(undo.is_some(), egui::Button::new(icons::ARROW_U_UP_LEFT))
                .on_hover_text(undo.unwrap_or_else(|| tr("Nothing to undo").to_owned()))
                .clicked()
            {
                doc.undo();
            }
            let redo = doc
                .redo_label()
                .map(|label| tr_args("Redo {label} (Ctrl+Y)", &[("label", &label)]));
            if ui
                .add_enabled(redo.is_some(), egui::Button::new(icons::ARROW_U_UP_RIGHT))
                .on_hover_text(redo.unwrap_or_else(|| tr("Nothing to redo").to_owned()))
                .clicked()
            {
                doc.redo();
            }
            let uvs = shows_uvs(mode);
            if editable && (uvs || mode == Mode::Armature) {
                ui.separator();
                if modeling {
                    self.mesh_menu(ui);
                }
                if uvs {
                    self.uv_menu(ui);
                }
                if modeling || mode == Mode::Armature {
                    self.pivot_menu(ui);
                }
            }
            if uvs
                && widgets::icon_button(
                    ui,
                    icons::SQUARES_FOUR,
                    tr("UV editor: the active object's uvs beside the view"),
                    self.uv.open,
                )
                .clicked()
            {
                self.uv.open = !self.uv.open;
            }
            if self.doc.is_some() {
                ui.separator();
                let mut panels = axcenity_editor_kit::panels::Panels {
                    right: self.inspector_open,
                    ..Default::default()
                };
                panels.toggles(
                    ui,
                    &[(axcenity_editor_kit::panels::Edge::Right, "the settings")],
                );
                self.inspector_open = panels.right;
            }
        });
    }

    /// New's menu: the shape and its sizes. True when Create is clicked.
    fn new_menu(&mut self, ui: &mut egui::Ui) -> bool {
        let settings = &mut self.new_settings;
        let mut shape = settings.shape;
        egui::ComboBox::from_id_salt("studio new shape")
            .selected_text(shape.label())
            .show_ui(ui, |ui| {
                for option in PrimitiveShape::ALL {
                    ui.selectable_value(&mut shape, option, option.label());
                }
            });
        if shape != settings.shape {
            *settings = PrimitiveSettings::of(shape);
        }
        let (height, thickness, segments, rings, subdivisions) = shape.uses();
        let width_name = match shape {
            PrimitiveShape::Cube | PrimitiveShape::Plane => tr("Size"),
            _ => tr("Width"),
        };
        egui::Grid::new("studio new sizes")
            .num_columns(2)
            .show(ui, |ui| {
                let row = |ui: &mut egui::Ui, name: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
                    ui.label(name);
                    add(ui);
                    ui.end_row();
                };
                row(ui, width_name, &mut |ui| {
                    ui.add(
                        egui::DragValue::new(&mut settings.size)
                            .speed(0.05)
                            .range(0.01..=1000.0)
                            .suffix(tr(" units")),
                    );
                });
                if height {
                    row(ui, tr("Height"), &mut |ui| {
                        ui.add(
                            egui::DragValue::new(&mut settings.height)
                                .speed(0.05)
                                .range(0.01..=1000.0)
                                .suffix(tr(" units")),
                        );
                    });
                }
                if thickness {
                    row(ui, tr("Thickness"), &mut |ui| {
                        ui.add(
                            egui::DragValue::new(&mut settings.thickness)
                                .speed(0.02)
                                .range(0.01..=1000.0)
                                .suffix(tr(" units")),
                        );
                    });
                }
                if segments {
                    let name = match shape {
                        PrimitiveShape::Cube | PrimitiveShape::Plane => tr("Cuts"),
                        _ => tr("Segments"),
                    };
                    row(ui, name, &mut |ui| {
                        ui.add(egui::DragValue::new(&mut settings.segments).range(1..=256));
                    });
                }
                if rings {
                    let name = match shape {
                        PrimitiveShape::Torus => tr("Ring steps"),
                        PrimitiveShape::UvSphere => tr("Rings"),
                        _ => tr("Height cuts"),
                    };
                    row(ui, name, &mut |ui| {
                        ui.add(egui::DragValue::new(&mut settings.rings).range(1..=256));
                    });
                }
                if subdivisions {
                    row(ui, tr("Subdivisions"), &mut |ui| {
                        ui.add(egui::DragValue::new(&mut settings.subdivisions).range(0..=5));
                    });
                }
            });
        let palette = theme::palette(ui.ctx());
        ui.add(widgets::button(
            Role::Primary,
            Some(icons::PLUS),
            &tr_args("Create {shape}", &[("shape", &shape.label())]),
            &palette,
        ))
        .clicked()
    }

    /// The file's objects, indented inside their groups. Collision pieces
    /// (`_COL`) are visually parented under their visual mesh with a green
    /// shield icon, active material slots appear as sub-item badges (accepting
    /// drag-and-drop material assets), and each visual mesh row offers a quick
    /// inline menu to Auto-Generate Box / Convex Hull / Capsule / Convex Pieces.
    fn object_list(&mut self, ui: &mut egui::Ui, editable: bool, actions: &mut Vec<StudioAction>) {
        let Some(doc) = &mut self.doc else {
            return;
        };
        widgets::section_label(ui, tr("Objects"));
        let palette = theme::palette(ui.ctx());
        let collision_color = egui::Color32::from_rgb(64, 217, 102);
        let mut clicked = None;
        let mut gen_col: Option<(usize, CollisionShape)> = None;
        let mut remove_col: Option<usize> = None;
        let mut picked_slot: Option<(usize, usize)> = None;

        // Track which collision pieces are rendered as children of their owner
        // so we don't draw them twice as flat siblings.
        let mut owned_pieces: BTreeSet<usize> = BTreeSet::new();
        for index in 0..doc.model.objects.len() {
            for piece in doc.model.collision_pieces(index) {
                owned_pieces.insert(piece);
            }
        }

        let count = doc.model.objects.len();
        for index in 0..count {
            if owned_pieces.contains(&index) {
                continue;
            }
            let object = &doc.model.objects[index];
            let has_mesh = object.mesh.is_some();
            let depth = object.depth;
            let name = object.name.clone();
            let is_lod = doc.model.is_lod_copy(index);
            let is_col = doc.model.is_collision_piece(index);
            let pieces = doc.model.collision_pieces(index);
            let is_visual_mesh = has_mesh && !is_lod && !is_col;

            ui.horizontal(|ui| {
                ui.add_space(depth as f32 * 12.0);
                let icon = if is_col {
                    icons::SHIELD
                } else if has_mesh {
                    icons::CUBE
                } else {
                    icons::FOLDER_OPEN
                };
                let mut text = theme::with_icon(icon, &name);
                if index == doc.active && has_mesh {
                    text.push_str("  ·  active");
                }
                let label = if is_col {
                    egui::RichText::new(text).color(collision_color)
                } else {
                    egui::RichText::new(text)
                };
                let mut response = ui.selectable_label(doc.objects.contains(&index), label);
                if is_lod {
                    response = response
                        .on_hover_text(tr("A far-away copy: games draw it, this view doesn't"));
                } else if is_col {
                    response = response.on_hover_text(tr(
                        "A collision piece: games collide with it and don't draw it",
                    ));
                }
                if response.clicked() && has_mesh {
                    clicked = Some((index, ui.input(|i| i.modifiers.shift)));
                }
                // Quick inline Auto-Generate Collision menu on each visual mesh row
                if is_visual_mesh && editable {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button(
                            egui::RichText::new(icons::SHIELD).color(if pieces.is_empty() {
                                theme::palette(ui.ctx()).text_secondary
                            } else {
                                collision_color
                            }),
                            |ui| {
                                ui.label(
                                    egui::RichText::new(tr("Auto-Generate Collision")).strong(),
                                );
                                if ui.button(tr("Convex Hull")).clicked() {
                                    gen_col = Some((index, CollisionShape::Hull));
                                    ui.close();
                                }
                                if ui.button(tr("Box")).clicked() {
                                    gen_col = Some((index, CollisionShape::Box));
                                    ui.close();
                                }
                                if ui.button(tr("Capsule")).clicked() {
                                    gen_col = Some((index, CollisionShape::Capsule));
                                    ui.close();
                                }
                                if ui
                                    .button(tr_args(
                                        "Convex Pieces (≤{max})",
                                        &[("max", &doc.collision_pieces)],
                                    ))
                                    .clicked()
                                {
                                    gen_col =
                                        Some((index, CollisionShape::Pieces(doc.collision_pieces)));
                                    ui.close();
                                }
                                if !pieces.is_empty() {
                                    ui.separator();
                                    if ui.button(tr("Remove Collision")).clicked() {
                                        remove_col = Some(index);
                                        ui.close();
                                    }
                                }
                            },
                        )
                        .response
                        .on_hover_text(tr("Auto-Generate Box / Convex Hull / Capsule collision"));
                    });
                }
            });

            // Active material slots displayed as sub-item badges under this visual mesh
            if is_visual_mesh {
                let face_counts = doc.slot_face_counts(index);
                let mats: Vec<(String, [f32; 4])> = doc.model.objects[index]
                    .materials
                    .iter()
                    .map(|m| (m.name.clone(), m.base_color))
                    .collect();
                for (slot, (mat_name, color)) in mats.into_iter().enumerate() {
                    let faces = face_counts.get(slot).copied().unwrap_or(0);
                    let row_resp = ui.horizontal(|ui| {
                        ui.add_space((depth + 1) as f32 * 12.0);
                        let (swatch_rect, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            swatch_rect,
                            2.0,
                            materials::swatch_color(color),
                        );
                        ui.painter().rect_stroke(
                            swatch_rect,
                            2.0,
                            egui::Stroke::new(1.0, palette.border),
                            egui::StrokeKind::Inside,
                        );
                        let is_sel = index == doc.active && self.materials.active_slot == slot;
                        let resp = ui
                            .selectable_label(
                                is_sel,
                                egui::RichText::new(format!("{mat_name} ({faces})")).small(),
                            )
                            .on_hover_text(
                                tr("Material slot: click to select, or drop a material asset here to replace all faces using it"),
                            );
                        if resp.clicked() {
                            picked_slot = Some((index, slot));
                        }
                        resp
                    });
                    let row_rect = row_resp.response.rect;
                    let pointer_over = ui.rect_contains_pointer(row_rect);
                    if editable && pointer_over && self.dragged_material.is_some() {
                        ui.painter().rect_stroke(
                            row_rect,
                            3.0,
                            egui::Stroke::new(1.5, palette.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if editable
                        && pointer_over
                        && let Some(path) = self.dropped_material.take()
                    {
                        actions.push(StudioAction::ApplyMaterialAsset {
                            path,
                            target: MaterialDropTarget::Slot {
                                object: index,
                                slot,
                            },
                        });
                    }
                }
            }

            // Visually parent owned `_COL` pieces under this visual mesh
            for piece_idx in pieces {
                let piece = &doc.model.objects[piece_idx];
                ui.horizontal(|ui| {
                    ui.add_space((depth + 1) as f32 * 12.0);
                    let mut text = theme::with_icon(icons::SHIELD, &piece.name);
                    if piece_idx == doc.active {
                        text.push_str("  ·  active");
                    }
                    let response = ui
                        .selectable_label(
                            doc.objects.contains(&piece_idx),
                            egui::RichText::new(text).color(collision_color),
                        )
                        .on_hover_text(tr(
                            "Collision hull parented to this mesh (green wireframe in viewport)",
                        ));
                    if response.clicked() {
                        clicked = Some((piece_idx, ui.input(|i| i.modifiers.shift)));
                    }
                });
            }
        }
        if let Some((index, extend)) = clicked {
            doc.click_object(Some(index), extend);
        }
        if let Some((index, slot)) = picked_slot {
            doc.click_object(Some(index), false);
            self.materials.active_slot = slot;
            self.paint.slot = slot as u32;
        }
        if let Some((index, shape)) = gen_col {
            doc.click_object(Some(index), false);
            if let Err(why) = doc.generate_collision(shape) {
                self.notices.push(why);
            }
        }
        if let Some(index) = remove_col {
            doc.click_object(Some(index), false);
            if let Err(why) = doc.remove_collision() {
                self.notices.push(why);
            }
        }
    }

    /// The active object's modifier stack, and what couldn't run in it.
    fn modifier_panel(&mut self, ui: &mut egui::Ui, editable: bool) {
        let dragging = self.is_dragging();
        let Some(doc) = &mut self.doc else {
            return;
        };
        let (revision, active, _) = &self.stack_errors;
        if !dragging && (*revision != doc.revision || *active != doc.active) {
            let errors = doc
                .model
                .objects
                .get(doc.active)
                .filter(|object| !object.modifiers.is_empty())
                .and_then(|object| {
                    let mesh = object.mesh.as_ref()?;
                    let stack = &object.modifiers;
                    Some(axcenity_mesh_edit::evaluate(mesh, stack, Purpose::Viewport).errors)
                })
                .unwrap_or_default();
            self.stack_errors = (doc.revision, doc.active, errors);
        }
        surface::panel(ui, doc, editable);
        modifiers::panel(
            ui,
            doc,
            &self.stack_errors.2,
            editable,
            &mut self.lattice,
            &mut self.notices,
        );
        collision::panel(ui, doc, editable, &mut self.notices);
    }

    /// The 3D view and what the mouse and keys do in it.
    fn viewport(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        snap: Snap,
        editable: bool,
        actions: &mut Vec<StudioAction>,
    ) {
        let size = ui.available_size().max(egui::vec2(64.0, 64.0));
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let mode = self.doc.as_ref().map(|doc| doc.mode);
        let painting = mode == Some(Mode::Paint);
        let sculpting = mode == Some(Mode::Sculpt);
        let rigging = mode.is_some_and(rig::shows_bones);
        let lattice = editable && self.editing_lattice();
        let context = view::Frame {
            rect,
            response: &response,
            snap,
            // A lattice's points take the clicks, so no handles then.
            tool: if editable && !lattice && matches!(mode, Some(Mode::Object | Mode::Edit)) {
                self.tool
            } else {
                Tool::Select
            },
            axes: self.axes,
            show_normals: self.show_normals,
            xray: self.xray,
            cursor: self.moves.cursor,
            checker: self
                .uv
                .checker
                .then_some(self.uv.channel)
                .filter(|_| !painting && !sculpting),
            sculpt: self.sculpt_items(),
        };
        if editable && response.contains_pointer() {
            // Alt+Z toggles X-Ray / Select Through in the viewport.
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::Z)) {
                self.xray = !self.xray;
            }
            if painting || sculpting || rigging {
                if painting {
                    self.paint_keys(ui);
                } else if sculpting {
                    self.sculpt_keys(ui);
                } else {
                    let at = ui
                        .input(|input| input.pointer.latest_pos())
                        .unwrap_or(rect.center());
                    self.rig_keys(ui, at);
                }
                if ui.input_mut(|i| shortcuts::consume(i, Action::StudioMode))
                    && let Some(doc) = &mut self.doc
                {
                    doc.toggle_mode();
                }
            } else {
                self.keys(ui, &context);
            }
        }
        let mut extras = self.extras();
        if painting {
            extras.hint = self.paint.status.clone();
        }
        if sculpting {
            extras.hint = self.sculpt.status.clone();
        }
        if lattice {
            extras.hint = Some(lattice::hint());
        }
        // Weights and Pose mode draw the model skinned.
        match self.rig_model_key() {
            Some(key) if self.view.handed() != Some(key) => {
                let model = self.rig_model();
                self.view.use_model(Some(key), model);
            }
            Some(_) => {}
            None => self.view.use_model(None, None),
        }
        let Some(doc) = &mut self.doc else {
            return;
        };
        let modal = self.modal.as_mut().map(|(modal, _)| &*modal);
        let mut event = self
            .view
            .show(ui, &context, render_state, doc, modal, &extras);
        let screen_size = self.view.screen_size(doc);
        lods::viewport_ribbon(ui, rect, doc, screen_size);

        // Drag-and-drop a material asset directly onto a viewport face.
        if editable && ui.rect_contains_pointer(rect) {
            if self.dragged_material.is_some() {
                let accent = theme::palette(ui.ctx()).accent;
                ui.painter().rect_stroke(
                    rect.shrink(2.0),
                    4.0,
                    egui::Stroke::new(2.0, accent),
                    egui::StrokeKind::Inside,
                );
            }
            if let Some(path) = self.dropped_material.take()
                && let Some(at) = event.pointer
            {
                let ray = event.screen.ray(at);
                if let Some(mesh) = doc.mesh()
                    && let Some((hit_face, _)) = view::pick_face(mesh, ray)
                {
                    let faces = if doc.mode == Mode::Edit
                        && doc.selection.mode == SelectMode::Face
                        && doc.selection.faces.contains(&hit_face)
                    {
                        doc.selection.faces.iter().copied().collect()
                    } else {
                        vec![hit_face]
                    };
                    actions.push(StudioAction::ApplyMaterialAsset {
                        path,
                        target: MaterialDropTarget::Faces {
                            object: doc.active,
                            faces,
                        },
                    });
                }
            }
        }

        if rigging {
            self.paint_bones(&ui.painter_at(rect), &event.screen);
            if editable {
                self.rig_in_view(ui, &response, &event.screen);
            }
            return;
        }
        if painting || sculpting {
            if editable && painting {
                self.paint_in_view(ui, &response, &event.screen);
            } else if editable {
                self.sculpt_in_view(ui, &response, &event.screen);
            }
            return;
        }
        // Direct Face Material Painting brush when toggled on in Object/Edit mode.
        if editable && self.materials.face_paint {
            let (pressed, down) =
                ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
            let over =
                event.pointer.is_some_and(|at| rect.contains(at)) && response.contains_pointer();
            if pressed && over {
                self.materials.begin_stroke(doc);
            }
            if down
                && over
                && self.materials.busy()
                && let Some(at) = event.pointer
                && let Some(mesh) = doc.mesh()
                && let Some((face, _)) = view::pick_face(mesh, event.screen.ray(at))
            {
                self.materials.paint_face(doc, face);
            }
            if !down && self.materials.busy() {
                self.materials.end_stroke(doc);
            }
            return;
        }
        if lattice {
            self.lattice_in_view(ui, &response, &mut event);
        }
        self.handle(event, ui, &context);
        if editable {
            self.overlays(ui, rect);
            self.uv_key_menu(ui);
        }
    }

    /// The 3D view and the UV editor, side by side (or one above the
    /// other when the tab is narrow).
    fn view_and_uvs(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        snap: Snap,
        editable: bool,
        actions: &mut Vec<StudioAction>,
    ) {
        let size = ui.available_size();
        let wide = size.x >= 520.0;
        let half = if wide {
            egui::vec2((size.x - 8.0) / 2.0, size.y)
        } else {
            egui::vec2(size.x, (size.y - 8.0) / 2.0)
        };
        let layout = if wide {
            egui::Layout::left_to_right(egui::Align::Min)
        } else {
            egui::Layout::top_down(egui::Align::Min)
        };
        ui.with_layout(layout, |ui| {
            let top_down = egui::Layout::top_down(egui::Align::Min);
            ui.allocate_ui_with_layout(half, top_down, |ui| {
                self.viewport(ui, render_state, snap, editable, actions);
            });
            ui.separator();
            ui.allocate_ui_with_layout(half, top_down, |ui| {
                self.uv_pane(ui, editable);
            });
        });
    }

    /// The Studio's keys, while the mouse is over its view.
    fn keys(&mut self, ui: &mut egui::Ui, frame: &view::Frame) {
        let pointer = ui
            .input(|input| input.pointer.latest_pos())
            .unwrap_or(frame.rect.center());
        if self.tool_keys(ui) {
            return;
        }
        if let Some((modal, _)) = &mut self.modal {
            let proportional = self.moves.proportional.on;
            let (grab_again, wider) = ui.input_mut(|input| {
                let grab_again =
                    modal.kind == ModalKind::Grab && shortcuts::consume(input, Action::EdgeSlide);
                // Proportional editing's radius: Page Up and Down, or the
                // wheel (which then doesn't zoom).
                let mut wider = 0.0;
                if proportional {
                    // The first key widens, the second narrows.
                    let keys = shortcuts::consume_each(input, Action::ProportionalRadius);
                    for (pressed, by) in keys.into_iter().zip([1.0, -1.0]) {
                        if pressed {
                            wider += by;
                        }
                    }
                    let wheel = crate::wheel::raw(input).y;
                    if wheel != 0.0 {
                        wider += wheel.signum();
                    }
                    crate::wheel::take(input);
                }
                (grab_again, wider)
            });
            if grab_again {
                // G G: edge slide in place of the grab.
                self.cancel_modal();
                self.begin_edge_slide(pointer);
                return;
            }
            if wider != 0.0 {
                let radius = &mut self.moves.proportional.radius;
                *radius = (*radius * 1.1_f32.powf(wider)).clamp(0.001, 10_000.0);
            }
            let Some((modal, _)) = &mut self.modal else {
                return;
            };
            let (axes, typed, back, enter, escape) = ui.input_mut(|input| {
                // X, Y and Z, in that order.
                let axes: Vec<usize> = shortcuts::consume_each(input, Action::LockAxis)
                    .into_iter()
                    .enumerate()
                    .filter_map(|(axis, pressed)| pressed.then_some(axis))
                    .collect();
                let typed: Vec<char> = input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        egui::Event::Text(text) => Some(text.chars().collect::<Vec<_>>()),
                        _ => None,
                    })
                    .flatten()
                    .collect();
                (
                    axes,
                    typed,
                    shortcuts::consume(input, Action::EraseDigit),
                    shortcuts::consume(input, Action::FinishMove),
                    shortcuts::consume(input, Action::CancelMove),
                )
            });
            for axis in axes {
                modal.lock = modal.lock.press(axis);
            }
            for c in typed {
                modal.type_char(c);
            }
            if back {
                modal.typed.pop();
            }
            if enter {
                self.finish_modal();
            } else if escape {
                self.cancel_modal();
            }
            return;
        }
        if self.uv_keys(ui, pointer) || self.op_keys(ui, pointer) {
            return;
        }
        let pressed = ui.input_mut(|input| {
            let take = |input: &mut egui::InputState, action| shortcuts::consume(input, action);
            // Vertices, edges, faces.
            let modes = shortcuts::consume_each(input, Action::SelectMode);
            StudioKeys {
                tab: take(input, Action::StudioMode),
                modes: [0, 1, 2].map(|mode| modes.get(mode) == Some(&true)),
                grab: take(input, Action::Grab),
                rotate: take(input, Action::Turn),
                scale: take(input, Action::Resize),
                linked: take(input, Action::SelectLinked),
                all: take(input, Action::SelectAll),
                grow: take(input, Action::GrowSelection),
                shrink: take(input, Action::ShrinkSelection),
            }
        });
        let Some(doc) = &mut self.doc else {
            return;
        };
        if pressed.tab {
            doc.toggle_mode();
        }
        if doc.mode == Mode::Edit {
            for (pressed, mode) in pressed.modes.into_iter().zip([
                SelectMode::Vertex,
                SelectMode::Edge,
                SelectMode::Face,
            ]) {
                if pressed {
                    doc.set_select_mode(mode);
                }
            }
            if pressed.linked {
                doc.select(|selection, mesh| selection.linked(mesh));
            }
            if pressed.all {
                doc.select(|selection, mesh| selection.all(mesh));
            }
            if pressed.grow {
                doc.select(|selection, mesh| selection.grow(mesh));
            }
            if pressed.shrink {
                doc.select(|selection, mesh| selection.shrink(mesh));
            }
        } else if pressed.all {
            doc.objects = (0..doc.model.objects.len())
                .filter(|&k| doc.model.objects[k].mesh.is_some())
                .collect();
        }
        let kind = [
            (pressed.grab, ModalKind::Grab),
            (pressed.rotate, ModalKind::Rotate),
            (pressed.scale, ModalKind::Scale),
        ]
        .into_iter()
        .find_map(|(pressed, kind)| pressed.then_some(kind));
        if let Some(kind) = kind {
            self.begin_modal(kind, pointer);
        }
    }

    /// Starts a keyboard move of what's picked, from the mouse at `at`.
    pub fn begin_modal(&mut self, kind: ModalKind, at: egui::Pos2) -> bool {
        let Some(doc) = &self.doc else {
            return false;
        };
        let Some((_, normal)) = doc.pivot() else {
            return false;
        };
        let Some(center) = self.moves.center(doc) else {
            return false;
        };
        let Some(moving) = Moving::begin(doc, center, &self.moves) else {
            return false;
        };
        self.modal = Some((
            Modal::new(kind, at, center, modal::frame_of(normal)),
            moving,
        ));
        true
    }

    /// Shows the keyboard move with the mouse at `mouse`.
    pub fn update_modal(&mut self, screen: &crate::screen::Screen, mouse: egui::Pos2, snap: &Snap) {
        let (Some((modal, moving)), Some(doc)) = (&self.modal, &mut self.doc) else {
            return;
        };
        moving.update(
            doc,
            modal.matrix(screen, mouse, snap),
            &self.moves.proportional,
        );
    }

    /// Keeps the keyboard move as one undo step.
    pub fn finish_modal(&mut self) {
        if let (Some((modal, moving)), Some(doc)) = (self.modal.take(), &mut self.doc) {
            moving.finish(doc, modal.kind.label());
        }
    }

    /// Puts back what the keyboard move moved.
    pub fn cancel_modal(&mut self) {
        if let (Some((_, moving)), Some(doc)) = (self.modal.take(), &mut self.doc) {
            moving.cancel(doc);
        }
    }

    /// Acts on what happened in the view.
    fn handle(&mut self, event: view::Event, ui: &egui::Ui, frame: &view::Frame) {
        if self.handle_tools(&event) {
            return;
        }
        let screen = event.screen;
        if self.modal.is_some() {
            if let Some(mouse) = ui.input(|input| input.pointer.latest_pos()) {
                let snap = if ui.input(|input| input.modifiers.command) {
                    frame.snap.flipped()
                } else {
                    frame.snap
                };
                self.update_modal(&screen, mouse, &snap);
            }
            if event.clicked {
                self.finish_modal();
            } else if event.secondary_clicked {
                self.cancel_modal();
            }
            return;
        }
        let Some(doc) = &mut self.doc else {
            return;
        };
        match event.action {
            view::ViewAction::None => {}
            view::ViewAction::PickObject { object, extend } => doc.click_object(object, extend),
            view::ViewAction::Pick { element, extend } => {
                doc.select(|selection, _| selection.click(element, extend));
            }
            view::ViewAction::Loop { edge, extend } => {
                doc.select(|selection, mesh| selection.select_loop(mesh, edge, extend));
            }
            view::ViewAction::Box { elements, extend } => doc.select(|selection, _| {
                let mode = selection.mode;
                let set = selection.set_mut(mode);
                if !extend {
                    set.clear();
                }
                set.extend(elements);
            }),
            view::ViewAction::BeginHandle => {
                let Some(doc) = &mut self.doc else {
                    return;
                };
                // The handles go round the middle of their box.
                let center = view::handle_pose(doc, self.axes).map(|pose| pose.position);
                self.view.moving =
                    center.and_then(|center| Moving::begin(doc, center, &self.moves));
            }
            view::ViewAction::Handle(matrix) => {
                if let Some(moving) = &self.view.moving {
                    moving.update(doc, matrix, &self.moves.proportional);
                }
            }
            view::ViewAction::Cursor(at) => self.moves.cursor = at,
            view::ViewAction::EndHandle(label) => {
                if let Some(moving) = self.view.moving.take() {
                    moving.finish(doc, label);
                }
            }
        }
    }
}

/// The Studio keys pressed this frame.
struct StudioKeys {
    tab: bool,
    modes: [bool; 3],
    grab: bool,
    rotate: bool,
    scale: bool,
    linked: bool,
    all: bool,
    grow: bool,
    shrink: bool,
}

/// The UV menu and editor work in Object, Edit and Paint mode.
fn shows_uvs(mode: Mode) -> bool {
    matches!(mode, Mode::Object | Mode::Edit | Mode::Paint)
}

/// Where Save writes `doc`, as the tooltip names it.
fn save_name(doc: &StudioDoc) -> String {
    if doc.path.is_empty() {
        let name = doc
            .model
            .objects
            .first()
            .map_or("Model", |o| o.name.as_str());
        format!("assets/models/{name}.glb")
    } else {
        doc.path.clone()
    }
}

/// A hash of a file's bytes, to tell the editor's own writes from others'.
fn hash(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

// The test modules' helpers (a cube, a chair, a rigged humanoid, a sculpted
// face, strokes and screens) are shared with the editor's own tests, behind
// the `test-support` feature. Outside `cargo test` their `#[test]`s drop out,
// so helpers only those use look unused.
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod bake_tests;
#[cfg(test)]
mod collision_tests;
#[cfg(test)]
mod curve_brush_tests;
#[cfg(test)]
mod cut_lines_tests;
#[cfg(test)]
mod detail_levels_tests;
#[cfg(test)]
mod lattice_tests;
#[cfg(test)]
mod live_detail_tests;
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod modifiers_tests;
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod paint_tests;
#[cfg(test)]
mod panel_fit_tests;
#[cfg(test)]
mod projector_tests;
#[cfg(test)]
mod quad_remesh_tests;
#[cfg(test)]
mod regions_tests;
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod rig_tests;
#[cfg(test)]
mod sculpt_layers_tests;
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod sculpt_tests;

#[cfg(test)]
mod studio_upgrade_tests;
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod tests;
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod tools_tests;
#[cfg(test)]
mod usability_tests;
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
mod uv_tests;
#[cfg(test)]
mod vertex_paint_tests;
