//! The property clip's preview: a copy of the chosen Part, Model or
//! ScreenGui in a world of its own, posed at the playhead, so keying never
//! touches the world being edited.
//!
//! The copy keeps every `InstanceId` (it's taken with `World::clone`), so
//! picking something in the Explorer picks the same thing here. Click a
//! part (or a UI element) to select it; the Move, Rotate and Resize handles
//! (or a UI element's handles) then move it, and [`PreviewEvent::Edit`]
//! says what it became. A Model's handles move its pivot.
//!
//! A skinned MeshPart also shows its bones as joints (see `posing.rs`):
//! click one to select it, and its gizmo turns it (or moves the root),
//! as a `Bone` edit. It's drawn posed as Play poses it, with the parts
//! inside it following (`stage.rs`).

use axcenity_locale::tr;
use std::sync::Arc;

use axcenity_anim::{
    Applied, EvaluatedProperty, PropertyName, apply_evaluated, bone_numbers, bone_paths,
    numbers_of, pivot_offset_of, reach_path, reaches_outside, resolve_target,
};
use axcenity_assets::{Assets, BoneTransform, Model};
use axcenity_core::{CFrame, ClassName, InstanceId, Value, World};
use axcenity_render::Camera;
use axcenity_render::glam::{Mat4, Vec3};
use axcenity_ui::{Stylesheet, UiLayout, UiRect};
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use super::posing::{BoneEvent, PoseSettings, Poser, Skeleton};
use super::preview::{Canvas, add_floor};
use crate::gizmo::{
    self, Drag, Handle, Modes, MoveAxes, PivotDrag, Pointer, Pose, RotatePivot, Snap, Tool,
};
use crate::screen::Screen;
use crate::theme::{self, icons};
use crate::ui_handles::{Grip, Handles, UiDrag};
use axcenity_editor_tools::orbit::Orbit;

mod stage;

/// How far the camera starts from what's shown, as a multiple of its size.
const START_ZOOM: f32 = 2.0;
/// How far round from straight in front a character is first seen
/// (degrees): a three-quarter view shows its depth.
const FRONT_TURN: f32 = 25.0;

/// The camera yaw that looks at a humanoid skeleton from the front, from
/// where its legs are (`joints`, in the world): its right leg is on its
/// right whichever way the file faces.
fn facing_yaw(rig: &axcenity_assets::Rig, joints: &[Vec3]) -> Option<f32> {
    let map = axcenity_anim::HumanoidMap::detect(&rig.bones);
    let at = |role| joints.get(map.get(role)?).copied();
    let right =
        at(axcenity_anim::HumanBone::RightUpperLeg)? - at(axcenity_anim::HumanBone::LeftUpperLeg)?;
    let forward = Vec3::Y.cross(right);
    (forward.x.abs() + forward.z.abs() > 1e-4).then(|| forward.x.atan2(forward.z).to_degrees())
}

use stage::Stage;

/// What happened in the preview this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewEvent {
    /// Something was clicked (or nothing, to clear the selection).
    Select(Option<InstanceId>),
    /// A handle was dragged: the new values, by target path from the root.
    Edit(Vec<EvaluatedProperty>),
    /// The selected Part's or Model's `PivotOffset` was moved, turned or reset
    /// in Edit Pivot mode (applied to the edit world, not keyed as a track).
    SetPivot { id: InstanceId, offset: CFrame },
    /// Something to say in Output: pinned joints a drag couldn't hold.
    Warn(String),
}

/// The selected object, as the dope sheet and Key selected need it.
#[derive(Clone, Debug, PartialEq)]
pub struct Focus {
    /// Its path from the root (`.` is the root).
    pub target: String,
    pub name: String,
    /// Every property of it that can be keyed, with its value now.
    pub values: Vec<EvaluatedProperty>,
    /// What Key selected keys when it has no tracks yet: where it is.
    pub transform: Vec<PropertyName>,
}

enum Dragging {
    Handle(Drag),
    Pivot(PivotDrag),
    Ui(Box<UiDrag>),
}

/// A copy of one object, posed, with its own camera and handles.
pub struct ObjectPreview {
    canvas: Canvas,
    /// What it shows, by its id in the world being edited.
    root: Option<InstanceId>,
    /// The Explorer selection last seen, so a change can be followed once.
    followed: Option<InstanceId>,
    /// Objects outside the root the clip also animates (its tracks climb
    /// out, `../Pistol`), shown and keyable beside it: those its tracks
    /// name, and those added with "+ Add".
    extras: Vec<InstanceId>,
    added: Vec<InstanceId>,
    /// The copy as taken, and posed at the playhead this frame.
    pristine: World,
    posed: World,
    applied: Applied,
    /// The root is a UI element: show its ScreenGui flat, not in 3D.
    flat: bool,
    pub selected: Option<InstanceId>,
    pub tool: Tool,
    /// Whether Move and Rotate handles follow world axes or the object's /
    /// pivot's own axes.
    pub axes: MoveAxes,
    /// When true, the 3D handles edit the selected object's `PivotOffset`
    /// without moving its geometry or creating keyframes.
    pub edit_pivot: bool,
    /// A pivot reset triggered from the toolbar, emitted on the next `show_ui`.
    pending_pivot: Option<(InstanceId, CFrame)>,
    drag: Option<Dragging>,
    /// The camera: it orbits, pans, zooms and frames (`orbit.rs`).
    orbit: Orbit,
    /// The middle of the copy as taken, and how big it is.
    middle: Vec3,
    height: f32,
    /// The root's bones, when it's a skinned MeshPart: the selected bone
    /// and its gizmo.
    pub bones: Poser,
    /// The root's model and its bones' pose at the playhead, when it's a
    /// skinned MeshPart.
    skeleton: Option<(Arc<Model>, Vec<BoneTransform>)>,
    /// A face to show on the skinned root: a value for each of the
    /// standard face controls (face capture).
    face: Option<Vec<f32>>,
    /// The skinned root posed as Play poses it, with what follows it.
    stage: Option<Stage>,
    /// Where the stage last drew the root's joints, in the world: past the
    /// clip's pose by the character's identity and body sliders, so the
    /// skeleton and controls are drawn on the mesh.
    shown: Option<Vec<Vec3>>,
    /// The skinned parts' poses the preview last drew, so what a hand
    /// touches is found on the prop as it's drawn (a skinned prop's bones
    /// can carry it away from its own place).
    drawn_poses: axcenity_scene::Poses,
    /// Whether the camera was turned to face the root's skeleton yet (once
    /// per root, when its joints are first known).
    faced: bool,
    /// Whether the root's own handles show while its skeleton is drawn:
    /// only once it was clicked (or picked in the Scene list), so its move
    /// handles and box don't cover the bones to pose.
    root_handles: bool,
    /// The last press began on a joint, control or bone handle, so its
    /// click is the bone's, not the body's behind it.
    pressed_on_bones: bool,
    /// The edited world's change counters when the copy was last checked
    /// against it, and what the shown objects were then (`signature`), so
    /// an edit in the Explorer or Properties is copied again (`sync`).
    synced: (u64, u64, u64),
    signature: u64,
}

impl Default for ObjectPreview {
    fn default() -> Self {
        Self {
            canvas: Canvas::default(),
            root: None,
            followed: None,
            extras: Vec::new(),
            added: Vec::new(),
            pristine: World::new(),
            posed: World::new(),
            applied: Applied::default(),
            flat: false,
            selected: None,
            tool: Tool::Move,
            axes: MoveAxes::Global,
            edit_pivot: false,
            pending_pivot: None,
            drag: None,
            orbit: Orbit::new(35.0, 20.0),
            drawn_poses: axcenity_scene::Poses::new(),
            faced: false,
            root_handles: false,
            pressed_on_bones: false,
            synced: (0, 0, 0),
            signature: 0,
            middle: Vec3::ZERO,
            height: 1.0,
            bones: Poser::default(),
            skeleton: None,
            face: None,
            stage: None,
            shown: None,
        }
    }
}

/// UI elements (and ScreenGuis), which preview flat.
fn is_ui(class: ClassName) -> bool {
    matches!(
        class,
        ClassName::ScreenGui
            | ClassName::Frame
            | ClassName::TextLabel
            | ClassName::TextButton
            | ClassName::TextBox
            | ClassName::ImageLabel
            | ClassName::PageLayout
            | ClassName::Table
            | ClassName::ScrollingFrame
            | ClassName::Slider
            | ClassName::Toggle
            | ClassName::Dropdown
            | ClassName::ProgressBar
    )
}

impl ObjectPreview {
    pub fn root(&self) -> Option<InstanceId> {
        self.root
    }

    pub fn root_name(&self) -> Option<&str> {
        Some(self.pristine.get(self.root?)?.name())
    }

    /// The copy as taken, for the drawer's tree.
    pub fn world(&self) -> &World {
        &self.pristine
    }

    /// Follows the Explorer: picking something new shows it, and picking
    /// something inside what's shown selects it here.
    pub fn follow(&mut self, world: &World, selection: Option<InstanceId>) {
        if self.root.is_some_and(|root| !world.contains(root)) {
            self.forget();
        }
        if selection == self.followed {
            return;
        }
        self.followed = selection;
        let Some(id) = selection else {
            return;
        };
        if let Some(root) = self.root
            && (id == root || world.is_descendant_of(id, root) || self.is_extra(world, id))
        {
            self.selected = Some(id);
            return;
        }
        self.show(world, id);
    }

    /// Shows a copy of `root` (taking one if it isn't shown), and follows
    /// the Explorer inside it: picking something inside selects it here.
    /// Picking something outside changes nothing.
    pub fn follow_within(
        &mut self,
        world: &World,
        root: InstanceId,
        selection: Option<InstanceId>,
    ) {
        if self.root != Some(root) || !world.contains(root) {
            self.show_root(world, root);
        }
        if selection == self.followed {
            return;
        }
        self.followed = selection;
        if let Some(id) = selection
            && (id == root || world.is_descendant_of(id, root) || self.is_extra(world, id))
        {
            self.selected = Some(id);
        }
    }

    /// Whether `id` is one of the objects shown beside the root, or inside
    /// one, in `world`.
    fn is_extra(&self, world: &World, id: InstanceId) -> bool {
        self.extras
            .iter()
            .any(|&extra| id == extra || world.is_descendant_of(id, extra))
    }

    /// The objects outside the root shown beside it.
    #[cfg(test)]
    pub fn extras(&self) -> &[InstanceId] {
        &self.extras
    }

    /// Shows beside the root what the clip's `targets` reach outside it
    /// (`../Pistol`), and what was added, copying again when that changes.
    pub fn reach(&mut self, world: &World, targets: &[&str]) {
        let Some(root) = self.root else {
            return;
        };
        if self.flat || !world.contains(root) {
            return;
        }
        let mut wanted: Vec<InstanceId> = Vec::new();
        for target in targets.iter().filter(|t| reaches_outside(t)) {
            if let Some(id) = resolve_target(world, root, target)
                && id != root
                && !world.is_descendant_of(id, root)
                && !world.is_descendant_of(root, id)
            {
                wanted.push(id);
            }
        }
        self.added.retain(|&id| world.contains(id));
        wanted.extend(self.added.iter().copied());
        // Only the outermost: a part inside another shown one comes with it.
        let outer: Vec<InstanceId> = wanted
            .iter()
            .copied()
            .filter(|&id| {
                !wanted
                    .iter()
                    .any(|&other| other != id && world.is_descendant_of(id, other))
            })
            .fold(Vec::new(), |mut out, id| {
                if !out.contains(&id) {
                    out.push(id);
                }
                out
            });
        if outer != self.extras {
            self.extras = outer;
            let selected = self.selected;
            self.show(world, root);
            self.selected = selected.filter(|&id| self.pristine.contains(id));
        }
    }

    /// The object picked in the Explorer that could be added beside the
    /// root: a Part or Model in the Workspace, outside the root and not
    /// shown yet, that the root isn't inside.
    pub fn addable(&self, world: &World) -> Option<InstanceId> {
        let root = self.root?;
        let id = self.followed?;
        let instance = world.get(id)?;
        let shown = id == root || world.is_descendant_of(id, root) || self.is_extra(world, id);
        let movable = instance.class().is_base_part() || instance.class() == ClassName::Model;
        (!self.flat
            && !shown
            && movable
            && !world.is_descendant_of(root, id)
            && world.is_descendant_of(id, world.workspace())
            && world.is_descendant_of(root, world.workspace()))
        .then_some(id)
    }

    /// Shows `id` beside the root, to animate it in this clip too.
    pub fn add(&mut self, world: &World, id: InstanceId) {
        if !self.added.contains(&id) {
            self.added.push(id);
        }
        let selected = self.selected;
        self.extras.clear();
        self.reach(world, &[]);
        self.selected = Some(id)
            .filter(|&id| self.pristine.contains(id))
            .or(selected);
    }

    /// Shows a fresh copy of `root`.
    pub fn show_root(&mut self, world: &World, root: InstanceId) {
        self.show(world, root);
    }

    /// Shows nothing until something is picked again.
    pub fn forget(&mut self) {
        self.root = None;
        self.extras.clear();
        self.added.clear();
        self.selected = None;
        self.drag = None;
        self.bones.selected = None;
        self.skeleton = None;
        self.stage = None;
        self.shown = None;
        self.pristine = World::new();
        self.posed = World::new();
    }

    /// Takes a new copy of the root from `world` (after it was edited).
    pub fn refresh(&mut self, world: &World) {
        if let Some(root) = self.root {
            let selected = self.selected;
            self.show(world, root);
            self.selected = selected.filter(|&id| self.pristine.contains(id));
        }
    }

    /// Copies `root` from `world` into a world of its own: alone in the
    /// Workspace on a floor, or for a UI element, its whole ScreenGui.
    fn show(&mut self, world: &World, root: InstanceId) {
        let Some(class) = world.get(root).map(|i| i.class()) else {
            return;
        };
        let mut copy = world.clone();
        let workspace = copy.workspace();
        let flat = is_ui(class);
        let mut keep = root;
        if flat {
            let mut at = Some(root);
            while let Some(id) = at {
                if copy
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::ScreenGui)
                {
                    keep = id;
                    break;
                }
                at = copy.get(id).and_then(|i| i.parent());
            }
        }
        if self.root != Some(root) {
            self.extras.clear();
            self.added.clear();
        }
        let extras: Vec<InstanceId> = if flat {
            Vec::new()
        } else {
            self.extras.clone()
        };
        if !extras.is_empty() && copy.is_descendant_of(root, workspace) {
            // Where it is, so tracks that climb out of it (`../Pistol`)
            // find what's beside it: everything else goes but the root,
            // the objects shown beside it and the objects they're in.
            let kept: Vec<InstanceId> = std::iter::once(root)
                .chain(extras.iter().copied())
                .collect();
            let mut stack: Vec<InstanceId> = copy
                .get(workspace)
                .map(|w| w.children().to_vec())
                .unwrap_or_default();
            while let Some(id) = stack.pop() {
                if kept.contains(&id) {
                    continue;
                }
                if kept.iter().any(|&k| copy.is_descendant_of(k, id)) {
                    stack.extend(
                        copy.get(id)
                            .map(|i| i.children().to_vec())
                            .unwrap_or_default(),
                    );
                } else {
                    let _ = copy.destroy(id);
                }
            }
        } else {
            if copy.set_parent(keep, Some(workspace)).is_err() {
                return;
            }
            let others: Vec<InstanceId> = copy
                .get(workspace)
                .map(|w| w.children().to_vec())
                .unwrap_or_default();
            for child in others.into_iter().filter(|&child| child != keep) {
                let _ = copy.destroy(child);
            }
        }
        if !flat {
            let (min, max) = std::iter::once(root)
                .chain(extras.iter().copied())
                .filter_map(|id| bounds(&copy, id))
                .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
                .unwrap_or((Vec3::splat(-1.0), Vec3::splat(1.0)));
            let size = (max - min).max(Vec3::splat(0.1));
            self.height = size.max_element();
            self.middle = (min + max) / 2.0;
            let tile = (self.height / 3.0).max(0.25);
            add_floor(
                &mut copy,
                Vec3::new(self.middle.x, 0.0, self.middle.z),
                min.y,
                tile,
            );
        }
        self.flat = flat;
        if self.root != Some(root) {
            self.bones.selected = None;
            self.orbit
                .fit(self.middle, self.height.max(0.5), START_ZOOM);
            self.faced = false;
            self.root_handles = false;
        }
        self.root = Some(root);
        self.selected = Some(root);
        self.drag = None;
        self.posed = copy.clone();
        self.pristine = copy;
        self.applied = Applied::default();
        self.stage = None;
        self.shown = None;
        self.synced = versions(world);
        self.signature = self.signature_of(world);
    }

    /// What the copy was taken from: the root, the objects shown beside it
    /// and everything in them, each with its revision (name, parent,
    /// properties), in order.
    fn signature_of(&self, world: &World) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let tops = self.root.into_iter().chain(self.extras.iter().copied());
        for top in tops.chain(self.added.iter().copied()) {
            for id in std::iter::once(top).chain(world.descendants(top)) {
                id.hash(&mut hasher);
                if let Some(instance) = world.get(id) {
                    instance.revision().hash(&mut hasher);
                    instance.children().hash(&mut hasher);
                }
            }
        }
        hasher.finish()
    }

    /// Copies the root again when what it shows was changed in the edited
    /// world (something added, removed, renamed, moved or replaced in the
    /// Explorer or Properties). Returns the objects whose path from the
    /// root changed (renamed or moved into another parent), old and new,
    /// so tracks naming them can follow.
    pub fn sync(&mut self, world: &World) -> Vec<(String, String)> {
        let Some(root) = self.root else {
            return Vec::new();
        };
        let now = versions(world);
        if now == self.synced || self.drag.is_some() || !world.contains(root) {
            return Vec::new();
        }
        self.synced = now;
        if self.signature_of(world) == self.signature {
            return Vec::new();
        }
        let before: Vec<(InstanceId, String)> = self
            .tree()
            .into_iter()
            .filter_map(|(id, _)| Some((id, reach_path(&self.pristine, root, id)?)))
            .collect();
        self.refresh(world);
        before
            .into_iter()
            .filter_map(|(id, old)| {
                let new = reach_path(&self.pristine, root, id)?;
                (new != old).then_some((old, new))
            })
            .collect()
    }

    /// What `edit`'s property was in the copy as it was taken, before the
    /// clip moved it: where a first key after 0 starts from.
    pub fn rest_value(&self, edit: &EvaluatedProperty) -> Option<Vec<f32>> {
        let id = resolve_target(&self.pristine, self.root?, &edit.target)?;
        numbers_of(self.pristine.get(id)?.property(edit.property.as_str())?)
    }

    /// Poses the copy: `evaluated` applied to the copy as it was taken.
    pub fn pose(&mut self, evaluated: &[EvaluatedProperty]) {
        let Some(root) = self.root else {
            return;
        };
        self.posed = self.pristine.clone();
        self.applied = Applied::default();
        apply_evaluated(&mut self.posed, root, evaluated, &mut self.applied);
    }

    /// The root's model, if it's a MeshPart whose model has a skeleton: the
    /// one its clip's bone tracks pose.
    pub fn rigged(&self, assets: &Assets) -> Option<Arc<Model>> {
        let root = self.pristine.get(self.root?)?;
        if root.class() != ClassName::MeshPart || self.flat {
            return None;
        }
        let model = assets.model_blocking(root.property("MeshId").and_then(Value::as_str)?)?;
        model.rig.is_some().then_some(model)
    }

    /// Poses the root's bones (`None` when it has none).
    pub fn pose_bones(&mut self, skeleton: Option<(Arc<Model>, Vec<BoneTransform>)>) {
        if skeleton.is_none() {
            self.bones.selected = None;
        }
        self.skeleton = skeleton;
    }

    /// Shows `face` (a value for each of the standard face controls, 0 to
    /// 1) on the skinned root's face, or its own resting face for none.
    pub fn pose_face(&mut self, face: Option<Vec<f32>>) {
        self.face = face;
    }

    /// The skinned root and the parts inside it posed as Play would pose
    /// them at the playhead ([`Stage`]), placing those parts in the posed
    /// copy. Until the stage has posed the root (a model still loading),
    /// the root's own model is posed alone.
    pub fn staged(&mut self, assets: &Assets) -> axcenity_scene::Poses {
        let (Some(root), Some((model, pose))) = (self.root, &self.skeleton) else {
            return axcenity_scene::Poses::new();
        };
        if self.stage.as_ref().is_none_or(|stage| stage.root != root) {
            self.stage = Some(Stage::new(&self.pristine, root));
        }
        let stage = self.stage.as_mut().expect("just made");
        let mut poses = stage.pose(&mut self.posed, assets, pose, self.face.as_deref());
        if !poses.contains_key(&root)
            && let Some(posed) = model.pose(pose)
        {
            poses.insert(root, Arc::new(posed));
        }
        let place = self
            .posed
            .get(root)
            .and_then(gizmo::Pose::of)
            .map(|at| Mat4::from_scale_rotation_translation(at.size, at.rotation, at.position));
        self.shown = poses.get(&root).zip(place).map(|(posed, place)| {
            posed
                .bones()
                .iter()
                .map(|bone| place.transform_point3(bone.position))
                .collect()
        });
        self.drawn_poses = poses.clone();
        if !self.faced
            && let (Some(rig), Some(shown)) = (model.rig.clone(), &self.shown)
        {
            self.faced = true;
            if let Some(yaw) = facing_yaw(&rig, shown) {
                self.orbit.yaw = yaw + FRONT_TURN;
            }
        }
        poses
    }

    /// The parts a hand of the root can hold or touch, as placed this
    /// frame: every MeshPart in the preview but the root that isn't fitted
    /// to the body like clothing (one with no skeleton, or with an Animator
    /// of its own, as a held prop has).
    pub fn held_parts(&self, assets: &Assets) -> Vec<InstanceId> {
        let Some(root) = self.root else {
            return Vec::new();
        };
        let world = &self.posed;
        world
            .descendants_iter(world.workspace())
            .filter(|&id| id != root)
            .filter(|&id| {
                let Some(part) = world.get(id).filter(|i| i.class() == ClassName::MeshPart) else {
                    return false;
                };
                let own_animator = part.children().iter().any(|&child| {
                    world
                        .get(child)
                        .is_some_and(|c| c.class() == ClassName::Animator)
                });
                let skinned = part
                    .property("MeshId")
                    .and_then(Value::as_str)
                    .and_then(|mesh| assets.model_blocking(mesh))
                    .is_some_and(|model| model.rig.is_some());
                own_animator || !skinned
            })
            .collect()
    }

    /// Whether the line from `a` to `b` (in the world) passes through one
    /// of `parts` as placed this frame.
    pub fn line_meets(&self, assets: &Assets, parts: &[InstanceId], a: Vec3, b: Vec3) -> bool {
        let length = a.distance(b);
        if parts.is_empty() || length <= 0.0 {
            return false;
        }
        let ray = axcenity_scene::Ray {
            origin: a,
            direction: (b - a) / length,
        };
        axcenity_scene::ray_parts(&self.posed, assets, &self.drawn_poses, parts, ray)
            .is_some_and(|hit| hit.hit.distance <= length)
    }

    /// The root's bones as posed.
    pub fn bone_pose(&self) -> Option<&[BoneTransform]> {
        self.skeleton.as_ref().map(|(_, pose)| &pose[..])
    }

    /// A bone clicked in the drawer: selects it (and the root), or with
    /// `add` adds it to the selection or takes it out.
    pub fn click_bone(&mut self, bone: usize, add: bool) {
        self.bones.click(bone, add);
        self.selected = self.root;
    }

    /// A body region's header clicked: selects its `bones` (and the root).
    pub fn pick_region(&mut self, bones: &[usize], add: bool) {
        self.bones.pick_region(bones, add);
        self.selected = self.root;
    }

    /// Selects `bone` of the root's skeleton (and the root).
    pub fn select_bone(&mut self, bone: Option<usize>) {
        self.bones.selected = bone;
        if bone.is_some() {
            self.selected = self.root;
        }
    }

    /// Draws the copy as the preview last showed it (posed and staged), as
    /// `camera` sees it, with `renderer`: pictures of the character for
    /// somewhere else, such as the headset's panel.
    pub fn draw_into(
        &self,
        assets: &Assets,
        camera: Camera,
        renderer: &mut axcenity_render::TextureRenderer,
    ) -> Result<(), String> {
        let list = axcenity_scene::build_draw_list_posed(
            &self.posed,
            assets,
            camera,
            &self.drawn_poses,
            &mut axcenity_scene::TerrainCache::new(),
        );
        renderer
            .render(&list)
            .map_err(|error| format!("{error:#}"))?;
        renderer.take_shader_errors();
        Ok(())
    }

    /// The skeleton as posed, on the root in the posed copy.
    pub fn skeleton(&self) -> Option<Skeleton<'_>> {
        let (model, pose) = self.skeleton.as_ref()?;
        Skeleton::on(&self.posed, self.root?, model.rig.as_deref()?, pose, &[])
            .map(|skeleton| skeleton.showing(self.shown.as_deref()))
    }

    /// The root's bone paths, as bone tracks name them.
    pub fn bone_paths(&self) -> Vec<String> {
        self.rig().map(bone_paths).unwrap_or_default()
    }

    /// The root's `MeshId`, if it's a MeshPart.
    pub fn mesh_id(&self) -> Option<String> {
        let root = self.pristine.get(self.root?)?;
        root.property("MeshId")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// The root's rig, when it has bones.
    pub fn rig(&self) -> Option<&axcenity_assets::Rig> {
        self.skeleton.as_ref()?.0.rig.as_deref()
    }

    /// Targets and properties the clip has that the copy hasn't.
    pub fn missing(&self) -> Vec<String> {
        self.applied.missing.iter().cloned().collect()
    }

    /// The value of `property` on `id` as posed: a Model's pivot (or a
    /// Part's custom pivot) for its Position and Orientation.
    fn value(&self, id: InstanceId, property: PropertyName) -> Option<Vec<f32>> {
        let instance = self.posed.get(id)?;
        if instance.class() == ClassName::Model
            || (pivot_offset_of(&self.posed, id).is_some()
                && matches!(property, PropertyName::Position | PropertyName::Orientation))
        {
            let pivot = self.applied.pivot(&self.posed, id)?;
            let (position, orientation) = pivot.numbers();
            return match property {
                PropertyName::Position => Some(position.to_vec()),
                PropertyName::Orientation => Some(orientation.to_vec()),
                _ => None,
            };
        }
        let numbers = numbers_of(instance.property(property.as_str())?)?;
        property
            .widths()
            .contains(&numbers.len())
            .then_some(numbers)
    }

    /// The selected object, with what can be keyed on it: the selected
    /// bone, if one is.
    pub fn focus(&self) -> Option<Focus> {
        if let Some(bone) = self.bones.selected
            && let Some((model, pose)) = &self.skeleton
            && let Some(rig) = model.rig.as_deref()
            && let (Some(path), Some(transform)) = (bone_paths(rig).get(bone), pose.get(bone))
        {
            return Some(Focus {
                target: path.clone(),
                name: rig.bones[bone].name.clone(),
                values: vec![EvaluatedProperty {
                    target: path.clone(),
                    property: PropertyName::Bone,
                    value: bone_numbers(transform),
                }],
                transform: vec![PropertyName::Bone],
            });
        }
        let root = self.root?;
        let id = self.selected?;
        let instance = self.posed.get(id)?;
        let target = reach_path(&self.posed, root, id)?;
        let values = PropertyName::keyable()
            .filter_map(|property| {
                Some(EvaluatedProperty {
                    target: target.clone(),
                    property,
                    value: self.value(id, property)?,
                })
            })
            .collect();
        let transform = if is_ui(instance.class()) {
            vec![PropertyName::Position, PropertyName::Size]
        } else {
            vec![PropertyName::Position, PropertyName::Orientation]
        };
        Some(Focus {
            target,
            name: instance.name().to_owned(),
            values,
            transform,
        })
    }

    fn camera(&self) -> Camera {
        self.orbit.camera()
    }

    /// The copy as posed, for tests.
    #[cfg(test)]
    pub fn posed_world(&self) -> &World {
        &self.posed
    }

    /// The camera as it is, for tests.
    #[cfg(test)]
    pub fn camera_now(&self) -> Camera {
        self.camera()
    }

    /// Frames the selected bone and the bones under it (F), or with none
    /// selected, the whole copy.
    pub fn frame(&mut self) {
        let focus = self
            .skeleton()
            .zip(self.bones.selected)
            .and_then(|(skeleton, bone)| skeleton.focus(bone));
        match focus {
            Some((at, radius)) => self.orbit.frame(at, radius),
            None => self
                .orbit
                .fit(self.middle, self.height.max(0.5), START_ZOOM),
        }
    }

    /// Frames `bone` and the bones under it (a close look at the face from
    /// the head). Whether it could: not before the skeleton is drawn.
    pub fn frame_bone(&mut self, bone: usize) -> bool {
        let Some((at, radius)) = self.skeleton().and_then(|skeleton| skeleton.focus(bone)) else {
            return false;
        };
        self.orbit.frame(at, radius);
        true
    }

    /// Where the selected object's handles go: a part's pose, or a Model's
    /// pivot (which can't be resized).
    fn selected_pose(&self) -> Option<(InstanceId, Pose)> {
        let id = self.selected?;
        let instance = self.posed.get(id)?;
        if instance.class() == ClassName::Model {
            let pivot = self.applied.pivot(&self.posed, id)?;
            return Some((
                id,
                Pose {
                    position: pivot.position,
                    rotation: pivot.rotation,
                    size: Vec3::ONE,
                },
            ));
        }
        Some((id, Pose::of(instance)?))
    }

    /// Where the selected object's pivot is in the posed preview:
    /// `(id, base_pose, world_pivot, is_model)`.
    fn selected_pivot(&self) -> Option<(InstanceId, Pose, Pose, bool)> {
        let id = self.selected?;
        let instance = self.posed.get(id)?;
        if instance.class() == ClassName::Model {
            let center = gizmo::model_bbox_center(&self.posed, id)?;
            let pivot = self.applied.pivot(&self.posed, id)?;
            let base = Pose {
                position: center,
                rotation: axcenity_render::glam::Quat::IDENTITY,
                size: Vec3::ONE,
            };
            let world_pivot = Pose {
                position: pivot.position,
                rotation: pivot.rotation,
                size: Vec3::ONE,
            };
            return Some((id, base, world_pivot, true));
        }
        let base = Pose::of(instance)?;
        let pivot = self.applied.pivot(&self.posed, id)?;
        let world_pivot = Pose {
            position: pivot.position,
            rotation: pivot.rotation,
            size: base.size,
        };
        Some((id, base, world_pivot, false))
    }

    /// Updates `PivotOffset` on `id` inside both the pristine copy and posed
    /// world so the preview immediately reflects the new pivot.
    pub fn apply_pivot_offset(&mut self, id: InstanceId, offset: CFrame) {
        let _ = self
            .pristine
            .set_property(id, "PivotOffset", Value::CFrame(offset));
        let _ = self
            .posed
            .set_property(id, "PivotOffset", Value::CFrame(offset));
        self.applied = Applied::default();
    }

    /// The Move / Rotate / Resize and Pivot buttons, shown above a 3D preview,
    /// or with a bone selected its tools and `settings`.
    pub fn tools(&mut self, ui: &mut egui::Ui, settings: &mut PoseSettings) {
        if self.flat || self.root.is_none() {
            return;
        }
        if self.bones.selected.is_some()
            && let Some((model, _)) = &self.skeleton
            && let Some(rig) = model.rig.as_deref()
        {
            self.bones.tools(ui, rig, settings);
            return;
        }
        for (tool, icon) in [
            (Tool::Move, icons::ARROWS_OUT_CARDINAL),
            (Tool::Rotate, icons::ARROW_CLOCKWISE),
            (Tool::Scale, icons::ARROWS_OUT),
        ] {
            if crate::widgets::icon_button(
                ui,
                icon,
                tool.label(),
                !self.edit_pivot && self.tool == tool,
            )
            .clicked()
            {
                self.tool = tool;
                self.edit_pivot = false;
            }
        }
        ui.separator();
        let local = self.axes == MoveAxes::Local;
        if ui
            .selectable_label(local, if local { "Local" } else { "World" })
            .on_hover_text(tr(
                "Switch between world axes and the object's / pivot's own axes.",
            ))
            .clicked()
        {
            self.axes = if local {
                MoveAxes::Global
            } else {
                MoveAxes::Local
            };
        }
        let target = self.selected_pivot();
        let has_custom = target.is_some_and(|(id, _, _, _)| {
            self.posed
                .get(id)
                .and_then(gizmo::pivot_offset_of)
                .is_some()
        });
        if ui
            .add_enabled(
                target.is_some(),
                egui::Button::new(theme::with_icon(icons::CROSSHAIR_SIMPLE, tr("Pivot")))
                    .selected(self.edit_pivot),
            )
            .on_hover_text(tr(
                "Edit Pivot: move or rotate the selected object's pivot point and angle without \
                 moving the object or adding keyframes.",
            ))
            .clicked()
        {
            self.edit_pivot = !self.edit_pivot;
        }
        if let Some((id, _, _, _)) = target
            && ui
                .add_enabled(
                    has_custom,
                    egui::Button::new(theme::with_icon(
                        icons::ARROW_COUNTER_CLOCKWISE,
                        tr("Reset"),
                    )),
                )
                .on_hover_text(tr("Reset the selected object's pivot back to its center."))
                .clicked()
        {
            self.apply_pivot_offset(id, CFrame::IDENTITY);
            self.pending_pivot = Some((id, CFrame::IDENTITY));
        }
    }

    /// Draws the posed copy `height` points tall, and handles clicks and
    /// drags on it (posing bones as `settings` say).
    pub fn show_ui(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        assets: &Assets,
        stylesheets: &[Stylesheet],
        height: f32,
        settings: &PoseSettings,
    ) -> Option<PreviewEvent> {
        let size = egui::vec2(ui.available_width(), height.max(80.0));
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let message = match (render_state, self.root) {
            (None, _) => Some(tr("The preview needs the wgpu renderer.")),
            (_, None) => Some(tr(
                "Select a Part, Model or Screen in the Explorer to animate a copy of it here.",
            )),
            _ => None,
        };
        let (Some(render_state), None) = (render_state, message) else {
            painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                message.unwrap_or_default(),
                egui::FontId::proportional(theme::type_scale::BODY),
                ui.visuals().weak_text_color(),
            );
            return None;
        };
        if self.flat {
            self.show_flat(ui, rect, &response, render_state, assets, stylesheets)
        } else {
            self.show_3d(ui, rect, &response, render_state, assets, settings)
        }
    }

    fn show_3d(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
        render_state: &RenderState,
        assets: &Assets,
        settings: &PoseSettings,
    ) -> Option<PreviewEvent> {
        // Posed as Play poses it first, so a prop a hand holds is picked
        // and handled where it's drawn (in the hand), not where it was.
        let poses = self.staged(assets);
        let screen = Screen::new(self.camera(), rect);
        let tool = self.tool;
        let mut event = self
            .pending_pivot
            .take()
            .map(|(id, offset)| PreviewEvent::SetPivot { id, offset });
        // With a bone selected, its gizmo shows instead of the part's.
        let bone_active = self.skeleton.is_some()
            && (self.bones.selected.is_some()
                || (self.selected == self.root && !self.root_handles));
        let pose = self.selected_pose().filter(|_| !bone_active);
        let target_pivot = self.selected_pivot().filter(|_| !bone_active);
        let model = self
            .selected
            .and_then(|id| self.posed.get(id))
            .is_some_and(|i| i.class() == ClassName::Model);
        let has_custom_pivot = target_pivot.is_some_and(|(id, _, _, _)| {
            self.posed
                .get(id)
                .and_then(gizmo::pivot_offset_of)
                .is_some()
        });
        let custom_pivot = target_pivot
            .filter(|_| has_custom_pivot || model)
            .map(|(_, _, world_pivot, _)| world_pivot);
        let modes = Modes {
            axes: self.axes,
            pivot: if self.axes == MoveAxes::Local || has_custom_pivot || model {
                RotatePivot::Local
            } else {
                RotatePivot::Center
            },
            ..Modes::default()
        };
        let (shapes, pivot_indicator) = if self.edit_pivot {
            match target_pivot {
                Some((_, _, world_pivot, _)) => (
                    gizmo::pivot_shapes(world_pivot, &screen),
                    Some((world_pivot, true)),
                ),
                None => (Vec::new(), None),
            }
        } else {
            let shapes = pose
                .filter(|_| !(model && tool == Tool::Scale))
                .map_or_else(Vec::new, |(_, p)| {
                    gizmo::shapes_for_pivot(tool, modes, &[p], custom_pivot, &screen)
                });
            let indicator = target_pivot
                .filter(|_| has_custom_pivot)
                .map(|(_, _, world_pivot, _)| (world_pivot, false));
            (shapes, indicator)
        };
        let (pressed, down, pointer, fine) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers.shift,
            )
        });
        let mut bones = std::mem::take(&mut self.bones);
        let posing = self
            .skeleton()
            .map(|skeleton| bones.interact(ui, response, &screen, &skeleton, settings));
        let captured = posing.as_ref().is_some_and(|done| done.captured);
        let hovered = match pointer {
            Some(pointer) if response.contains_pointer() && self.drag.is_none() && !captured => {
                gizmo::hovered(&shapes, pointer)
            }
            _ => None,
        };
        if pressed
            && self.edit_pivot
            && let (Some(handle), Some(pointer), Some((id, base, world_pivot, is_model))) =
                (hovered, pointer, target_pivot)
        {
            self.drag = PivotDrag::start(id, handle, world_pivot, base, is_model, &screen, pointer)
                .map(Dragging::Pivot);
        } else if pressed
            && let (Some(handle), Some(pointer), Some(part)) = (hovered, pointer, pose)
            && let Some(frame) = gizmo::frame_of(&shapes, handle)
        {
            // For a Part with a custom PivotOffset (or a Model), Move and Rotate
            // key its world pivot directly so playback sweeps cleanly around it.
            let drag_part = match (tool, target_pivot) {
                (Tool::Move | Tool::Rotate, Some((id, _, world_pivot, _)))
                    if has_custom_pivot || model =>
                {
                    (id, world_pivot)
                }
                _ => part,
            };
            self.drag = Drag::start_many(handle, frame, vec![drag_part], modes, &screen, pointer)
                .map(Dragging::Handle);
        }

        let highlighted: Option<Handle> = match &self.drag {
            Some(Dragging::Handle(drag)) => Some(drag.handle),
            Some(Dragging::Pivot(drag)) => Some(drag.handle),
            _ => hovered,
        };
        if let Some(Dragging::Pivot(drag)) = &mut self.drag {
            if !down {
                self.drag = None;
            } else if let Some(pointer) = pointer
                && let Some((_, offset)) =
                    drag.update(Pointer::on(&screen, pointer, fine), &Snap::default())
            {
                let id = drag.target;
                self.apply_pivot_offset(id, offset);
                event = Some(PreviewEvent::SetPivot { id, offset });
            }
        } else if let Some(Dragging::Handle(drag)) = &mut self.drag {
            if !down {
                self.drag = None;
            } else if let Some(pointer) = pointer
                && let Some(parts) =
                    drag.update_all(Pointer::on(&screen, pointer, fine), &Snap::default())
            {
                event = self.edits(parts.into_iter().flat_map(|(id, values)| {
                    values
                        .into_iter()
                        .map(move |(name, value)| (id, name, value))
                }));
            }
        } else {
            self.orbit.handle(ui, response, captured);
        }
        // F frames the selected bone, once the poser is back in place.
        let frame_asked = response.hovered()
            && ui.input(|input| {
                crate::shortcuts::pressed(input, crate::shortcuts::Action::FrameCurves)
            });
        let on_bones = captured
            || matches!(
                posing.as_ref().and_then(|done| done.event.as_ref()),
                Some(BoneEvent::Select(_) | BoneEvent::Pose(_))
            );
        if pressed {
            self.pressed_on_bones = on_bones;
        }
        match posing.as_ref().and_then(|done| done.event.clone()) {
            Some(BoneEvent::Select(_)) => {
                self.selected = self.root;
                event = Some(PreviewEvent::Select(self.root));
            }
            Some(BoneEvent::Pose(bones)) => event = self.bone_edits(&bones),
            Some(BoneEvent::Warn(message)) => event = Some(PreviewEvent::Warn(message)),
            None => {}
        }
        // A click that began on a joint or control (it selected the bone)
        // isn't a click on the body behind it.
        if response.clicked()
            && hovered.is_none()
            && !captured
            && !std::mem::take(&mut self.pressed_on_bones)
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let hit = axcenity_scene::pick(&self.posed, screen.ray(pointer))
                .filter(|&id| self.inside(id));
            self.selected = hit;
            self.root_handles = hit.is_some() && hit == self.root;
            bones.selected = None;
            event = Some(PreviewEvent::Select(hit));
        }
        if hovered.is_some() || self.drag.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        let list = axcenity_scene::build_draw_list_posed(
            &self.posed,
            assets,
            self.camera(),
            &poses,
            &mut axcenity_scene::TerrainCache::new(),
        );
        self.canvas.paint(ui, rect, render_state, &list);
        let painter = ui.painter_at(rect);
        if let (Some(done), Some(skeleton)) = (&posing, self.skeleton()) {
            bones.paint(&painter, &screen, &skeleton, done);
        }
        self.bones = bones;
        if frame_asked {
            self.frame();
        }
        if let Some((_, pose)) = pose {
            outline(
                &painter,
                &screen,
                pose,
                model,
                theme::palette(ui.ctx()).accent,
            );
        }
        gizmo::paint(&painter, &shapes, highlighted);
        if let Some((pivot, editing_pivot)) = pivot_indicator {
            gizmo::paint_pivot_indicator(&painter, &screen, pivot, editing_pivot);
        }
        if super::preview::view_corner(ui, rect, &mut self.orbit) {
            self.frame();
        }
        if response.hovered() && self.drag.is_none() {
            hint(
                &painter,
                rect,
                if self.skeleton.is_some() {
                    tr(
                        "Click a bone or part to select it · drag to orbit · right-drag to pan · F to frame",
                    )
                } else {
                    tr("Click to select · drag to orbit · right-drag to pan · scroll to zoom")
                },
            );
        }
        event
    }

    fn show_flat(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
        render_state: &RenderState,
        assets: &Assets,
        stylesheets: &[Stylesheet],
    ) -> Option<PreviewEvent> {
        let ppp = ui.ctx().pixels_per_point();
        let (width, height) = Canvas::pixels(ui, rect);
        let layout: UiLayout = axcenity_ui::layout_ui(&self.posed, width, height, stylesheets);
        // The handles ignore stylesheets: a key sets the properties, never CSS.
        let handles = self
            .selected
            .and_then(|id| layout.element(id))
            .map(|&element| Handles::new(element, &self.posed, &[], rect.min, ppp));
        let (pressed, down, pointer) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
            )
        });
        let grip = match (pointer, &handles) {
            (Some(pointer), Some(handles)) if response.contains_pointer() => {
                handles.grip_at(pointer)
            }
            _ => None,
        };
        if pressed
            && self.drag.is_none()
            && let (Some(grip), Some(pointer), Some(handles)) = (grip, pointer, &handles)
        {
            self.drag = UiDrag::start(handles, grip, pointer, &self.posed)
                .map(|drag| Dragging::Ui(Box::new(drag)));
        }
        let mut event = None;
        if let Some(Dragging::Ui(drag)) = &self.drag {
            if !down {
                self.drag = None;
            } else if let Some(pointer) = pointer {
                let viewport = UiRect {
                    x: 0.0,
                    y: 0.0,
                    width: width as f32,
                    height: height as f32,
                };
                let edit = drag.update(pointer, ppp, &self.posed, &layout.elements, viewport);
                let id = edit.id;
                event = self.edits(
                    edit.values
                        .into_iter()
                        .map(|(name, value)| (id, name, value)),
                );
            }
        }
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let at = (pointer - rect.min) * ppp;
            let hit = layout.hit(at.x, at.y).filter(|&id| self.inside(id));
            if hit != self.selected {
                self.selected = hit;
                event = Some(PreviewEvent::Select(hit));
            }
        }
        match (&self.drag, &handles) {
            (Some(Dragging::Ui(drag)), Some(handles)) => {
                ui.ctx().set_cursor_icon(handles.cursor(drag.grip));
            }
            (None, Some(handles)) if grip.is_some_and(|g| g != Grip::BODY) => {
                ui.ctx()
                    .set_cursor_icon(handles.cursor(grip.expect("checked")));
            }
            _ => {}
        }

        let mut list = axcenity_scene::build_draw_list_posed(
            &self.posed,
            assets,
            self.camera(),
            &axcenity_scene::Poses::new(),
            &mut axcenity_scene::TerrainCache::new(),
        );
        list.ui = layout.draw_items;
        self.canvas.paint(ui, rect, render_state, &list);
        let painter = ui.painter_at(rect);
        if let Some(handles) = &handles {
            let highlighted = match &self.drag {
                Some(Dragging::Ui(drag)) => Some(drag.grip),
                _ => grip,
            };
            handles.paint(&painter, theme::palette(ui.ctx()).accent, highlighted);
        }
        if response.hovered() && self.drag.is_none() {
            hint(
                &painter,
                rect,
                tr("Click an element to select it · drag it or its handles"),
            );
        }
        event
    }

    /// Bones turned or moved in the preview, as edits of their `Bone`s.
    pub(super) fn bone_edits(&self, bones: &[(usize, BoneTransform)]) -> Option<PreviewEvent> {
        let paths = self.bone_paths();
        let edits: Vec<EvaluatedProperty> = bones
            .iter()
            .filter_map(|(bone, transform)| {
                Some(EvaluatedProperty {
                    target: paths.get(*bone)?.clone(),
                    property: PropertyName::Bone,
                    value: bone_numbers(transform),
                })
            })
            .collect();
        (!edits.is_empty()).then_some(PreviewEvent::Edit(edits))
    }

    /// Whether `id` is the root or inside it (not the floor).
    fn inside(&self, id: InstanceId) -> bool {
        self.root
            .is_some_and(|root| id == root || self.posed.is_descendant_of(id, root))
            || self.is_extra(&self.posed, id)
    }

    /// Dragged values as an edit, by target path. Values the clip can't
    /// key are left out.
    fn edits(
        &self,
        values: impl Iterator<Item = (InstanceId, &'static str, Value)>,
    ) -> Option<PreviewEvent> {
        let root = self.root?;
        let edits: Vec<EvaluatedProperty> = values
            .filter_map(|(id, name, value)| {
                Some(EvaluatedProperty {
                    target: reach_path(&self.posed, root, id)?,
                    property: PropertyName::from_name(name)?,
                    value: numbers_of(&value)?,
                })
            })
            .collect();
        (!edits.is_empty()).then_some(PreviewEvent::Edit(edits))
    }

    /// The copy's tree under the root, parents first: each object with its
    /// depth.
    pub fn tree(&self) -> Vec<(InstanceId, usize)> {
        let Some(root) = self.root else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut stack: Vec<(InstanceId, usize)> =
            self.extras.iter().rev().map(|&id| (id, 0)).collect();
        stack.push((root, 0));
        while let Some((id, depth)) = stack.pop() {
            let Some(instance) = self.pristine.get(id) else {
                continue;
            };
            out.push((id, depth));
            for &child in instance.children().iter().rev() {
                stack.push((child, depth + 1));
            }
        }
        out
    }
}

/// The counters that go up when anything in `world` changes: its tree,
/// an Instance's revision, or an order of children.
fn versions(world: &World) -> (u64, u64, u64) {
    (
        world.structure_version(),
        world.revision_version(),
        world.child_order_version(),
    )
}

/// The world-aligned box around `root` and the parts inside it.
fn bounds(world: &World, root: InstanceId) -> Option<(Vec3, Vec3)> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for id in std::iter::once(root).chain(world.descendants(root)) {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let Some(pose) = Pose::of(instance) else {
            continue;
        };
        let reach = [Vec3::X, Vec3::Y, Vec3::Z]
            .into_iter()
            .zip(pose.size.to_array())
            .fold(Vec3::ZERO, |sum, (axis, length)| {
                sum + (pose.rotation * axis).abs() * length / 2.0
            });
        min = min.min(pose.position - reach);
        max = max.max(pose.position + reach);
    }
    min.x.is_finite().then_some((min, max))
}

/// A box around a selected part, or a small cross on a Model's pivot.
fn outline(
    painter: &egui::Painter,
    screen: &Screen,
    pose: Pose,
    pivot: bool,
    color: egui::Color32,
) {
    let stroke = egui::Stroke::new(1.5_f32, color);
    if pivot {
        let length = screen.studs_per_point(pose.position) * 10.0;
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let along = pose.rotation * axis * length;
            if let Some(line) = screen.line(pose.position - along, pose.position + along) {
                painter.line_segment(line, stroke);
            }
        }
        return;
    }
    let half = pose.size / 2.0;
    let corner = |x: f32, y: f32, z: f32| {
        pose.position + pose.rotation * Vec3::new(x * half.x, y * half.y, z * half.z)
    };
    let signs = [-1.0, 1.0];
    for a in signs {
        for b in signs {
            for (from, to) in [
                (corner(-1.0, a, b), corner(1.0, a, b)),
                (corner(a, -1.0, b), corner(a, 1.0, b)),
                (corner(a, b, -1.0), corner(a, b, 1.0)),
            ] {
                if let Some(line) = screen.line(from, to) {
                    painter.line_segment(line, stroke);
                }
            }
        }
    }
}

fn hint(painter: &egui::Painter, rect: egui::Rect, text: &str) {
    painter.text(
        rect.left_bottom() + egui::vec2(8.0, -6.0),
        egui::Align2::LEFT_BOTTOM,
        text,
        egui::FontId::proportional(theme::type_scale::SMALL),
        egui::Color32::from_white_alpha(160),
    );
}

#[cfg(test)]
mod tests;
