//! Posing a skinned model in the Animation tab's previews: its bones as
//! joints you can pick, the gizmo that turns a bone or moves a joint, pins,
//! and the bone tree in the drawer.
//!
//! A [`Skeleton`] is a rig posed on a MeshPart in a preview's world. The
//! gizmo works in the world, as it does on parts; [`Skeleton::turned`] and
//! [`Skeleton::moved`] turn what it did back into the bone's own transform,
//! relative to its parent bone, which is what a `Bone` key stores.
//!
//! Moving a joint that isn't a root turns the bones above it so it gets
//! there (`axcenity_anim::ik`), [`PoseSettings::chain`] of them. A pinned
//! joint stays where it was pinned: after any pose, its own chain turns to
//! put it back ([`Skeleton::pose_with`]). Pins are kept per clip while the
//! editor runs, in the rig's file space, and never saved.
//!
//! [`PoseSettings`] are the snap steps, axes and chain above the preview,
//! kept while the editor runs. Holding Ctrl (Cmd on macOS) during a drag
//! flips snapping for as long as it's held; Shift turns finely. Dragging
//! the selected joint itself (with Move) moves it on a plane facing the
//! camera.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axcenity_anim::ik;
use axcenity_anim::{HumanBone, HumanoidMap};
use axcenity_assets::{BoneTransform, Rig};
use axcenity_core::{InstanceId, World};
use axcenity_render::glam::{Mat4, Quat, Vec3};
use eframe::egui;

use crate::gizmo::{self, Drag, Handle, Modes, MoveAxes, Pointer, RotatePivot, Snap, Tool};
use crate::screen::Screen;
use crate::theme::{self, icons};

pub mod body_poses;
mod controls;
pub mod hands;
pub mod library;
mod regions;
mod tree;

pub use controls::{Control, ControlKind, controls};
pub use regions::{Region, region_bones, regions, short_name};
pub use tree::{
    BoneStep, Folds, RegionRow, bone_path, bone_row, bone_rows, fold_toggle, region_header,
    step_from,
};
#[cfg(test)]
use tree::{OPEN_LEVELS, TreeRow, named_parents};

/// How close (in points) the mouse must be to a joint to pick it.
const PICK: f32 = 9.0;
/// A joint's radius, in points.
const JOINT: f32 = 4.0;
/// How far (in points) the mouse moves from where it was pressed before a
/// press on a joint, control or handle becomes a drag that poses.
const DRAG_START: f32 = 3.0;
/// The Turn snap steps, in degrees, and the Move snap steps, in units.
pub const TURN_STEPS: [f32; 4] = [1.0, 5.0, 15.0, 45.0];
pub const MOVE_STEPS: [f32; 4] = [0.01, 0.05, 0.1, 0.5];
/// How many bones above a moved joint can turn.
pub const CHAIN_LENGTHS: [usize; 4] = [1, 2, 3, 4];

/// Pinned joints, by bone, where they're pinned in the rig's file space.
pub type Pins = BTreeMap<usize, Vec3>;
static NO_PINS: Pins = BTreeMap::new();

/// Which axes the gizmo turns and moves a bone along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axes {
    /// The world's.
    #[default]
    World,
    /// The bone's own.
    Local,
}

/// The snap steps, axes and chain posing uses, set above the preview. Off
/// keeps its step, which holding Ctrl snaps to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoseSettings {
    pub snap: Snap,
    pub axes: Axes,
    /// How many bones above a moved joint turn to move it (1 to 4).
    pub chain: usize,
    /// Draw the skeleton bones & joints overlay in the preview (off by default).
    pub show_bones: bool,
    /// Draw bone name labels next to joints when `show_bones` is on.
    pub show_bone_names: bool,
    /// Draw a humanoid's controls (hand and foot handles, hips, chest and
    /// head rings) over the model (on by default).
    pub show_controls: bool,
}

impl Default for PoseSettings {
    /// Turns in 5° steps and moves in 0.05-unit steps, on the world's axes,
    /// turning a moved joint's parent and grandparent.
    fn default() -> Self {
        Self {
            snap: Snap {
                move_on: true,
                move_step: 0.05,
                rotate_on: true,
                rotate_step: 5.0,
                ..Snap::default()
            },
            axes: Axes::World,
            chain: 2,
            show_bones: false,
            show_bone_names: false,
            show_controls: true,
        }
    }
}

impl PoseSettings {
    /// The gizmo's tool options for these axes.
    fn modes(&self) -> Modes {
        match self.axes {
            Axes::World => Modes::default(),
            Axes::Local => Modes {
                axes: MoveAxes::Local,
                pivot: RotatePivot::Local,
                ..Modes::default()
            },
        }
    }

    /// Show Bones (then Show Bone Names) and Controls, for the preview's
    /// toolbar.
    pub fn overlay_toggles(&mut self, ui: &mut egui::Ui) {
        if ui
            .selectable_label(self.show_bones, format!("{} Show Bones", icons::BONE))
            .on_hover_text("Draw the skeleton over the model")
            .clicked()
        {
            self.show_bones = !self.show_bones;
        }
        // Always there (greyed out with the bones hidden), so the buttons
        // after it never move under the mouse.
        if ui
            .add_enabled(
                self.show_bones,
                egui::Button::selectable(self.show_bone_names, "Bone Names"),
            )
            .on_hover_text("Show bone names beside joints in the preview")
            .on_disabled_hover_text("Show Bones first")
            .clicked()
        {
            self.show_bone_names = !self.show_bone_names;
        }
        if ui
            .selectable_label(self.show_controls, format!("{} Controls", icons::HAND_GRABBING))
            .on_hover_text(
                "A humanoid's controls: drag a hand or foot handle and the arm or leg follows, drag the hips ring to move the body, click the chest or head ring to turn it",
            )
            .clicked()
        {
            self.show_controls = !self.show_controls;
        }
    }

    /// Turn snap, Move snap and World/Local, for the toolbar.
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        let snap = &mut self.snap;
        snap_picker(
            ui,
            "turn snap",
            icons::ARROW_CLOCKWISE,
            "Turn snap: bones turn in steps of this. Hold Ctrl to flip it while dragging.",
            (&mut snap.rotate_on, &mut snap.rotate_step),
            &TURN_STEPS,
            |step| format!("{step}°"),
        );
        snap_picker(
            ui,
            "move snap",
            icons::ARROWS_OUT_CARDINAL,
            "Move snap: joints move in steps of this. Hold Ctrl to flip it while dragging.",
            (&mut snap.move_on, &mut snap.move_step),
            &MOVE_STEPS,
            |step| format!("{step} units"),
        );
        let (text, hover) = match self.axes {
            Axes::World => (
                format!("{} World", icons::GLOBE),
                "The gizmo follows the world's axes. Click for the bone's own.",
            ),
            Axes::Local => (
                format!("{} Local", icons::CUBE),
                "The gizmo follows the bone's own axes. Click for the world's.",
            ),
        };
        if ui.button(text).on_hover_text(hover).clicked() {
            self.axes = match self.axes {
                Axes::World => Axes::Local,
                Axes::Local => Axes::World,
            };
        }
    }
}

/// A snap setting's menu: Off, then each of `steps`. Off keeps the step.
fn snap_picker(
    ui: &mut egui::Ui,
    id: &str,
    icon: &str,
    hover: &str,
    (on, step): (&mut bool, &mut f32),
    steps: &[f32],
    name: fn(f32) -> String,
) {
    let shown = if *on { name(*step) } else { "Off".to_owned() };
    egui::ComboBox::from_id_salt(id)
        .selected_text(format!("{icon} {shown}"))
        .show_ui(ui, |ui| {
            if ui.selectable_label(!*on, "Off").clicked() {
                *on = false;
            }
            for &choice in steps {
                if ui
                    .selectable_label(*on && *step == choice, name(choice))
                    .clicked()
                {
                    *on = true;
                    *step = choice;
                }
            }
        })
        .response
        .on_hover_text(hover);
}

/// The Chain menu: how many bones above a moved joint turn.
fn chain_picker(ui: &mut egui::Ui, chain: &mut usize) {
    egui::ComboBox::from_id_salt("ik chain")
        .selected_text(format!("{} Chain {chain}", icons::LINK))
        .show_ui(ui, |ui| {
            for length in CHAIN_LENGTHS {
                let name = match length {
                    1 => "1 bone".to_owned(),
                    n => format!("{n} bones"),
                };
                ui.selectable_value(chain, length, name);
            }
        })
        .response
        .on_hover_text(
            "Chain: how many bones above a moved joint turn to get it there. 2 turns a hand's forearm and upper arm.",
        );
}

/// How a bone was posed by hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Posing {
    /// Turned (or, a root, moved) to this.
    Set(usize, BoneTransform),
    /// Its joint moved to this point in the world: a root moves there, and
    /// any other joint is reached by turning the bones above it.
    Reach(usize, Vec3),
    /// A limb swung round the line from its `upper` bone's joint to its
    /// `end`'s by `angle` (radians, right-handed about that line): the
    /// elbow or knee points another way, and the hand or foot stays where
    /// it is, turned as it was.
    Swing {
        upper: usize,
        end: usize,
        angle: f32,
    },
}

impl Posing {
    /// The bone posed by hand.
    pub fn bone(&self) -> usize {
        match *self {
            Posing::Set(bone, _) | Posing::Reach(bone, _) => bone,
            Posing::Swing { end, .. } => end,
        }
    }
}

/// A skeleton after [`Skeleton::pose_with`].
#[derive(Clone, Debug, PartialEq)]
pub struct Posed {
    pub pose: Vec<BoneTransform>,
    /// The bones it changed, in bone order.
    pub changed: Vec<usize>,
    /// Pinned joints that couldn't be put back where they were pinned.
    pub slipped: Vec<usize>,
}

impl Posed {
    /// The bones to send (and so key) for `posing`: those it changed, and
    /// a bone turned by hand even when it's turned back to where it was.
    /// A joint moved with IK isn't itself turned, so it isn't sent.
    pub fn sent(&self, posing: Posing) -> BTreeSet<usize> {
        let mut bones: BTreeSet<usize> = self.changed.iter().copied().collect();
        if let Posing::Set(bone, _) = posing {
            bones.insert(bone);
        }
        bones
    }
}

/// Whether two transforms of a bone differ by more than rounding.
fn differs(a: &BoneTransform, b: &BoneTransform) -> bool {
    let turn = (a.rotation - b.rotation)
        .length()
        .min((a.rotation + b.rotation).length());
    turn > 1e-5
        || !a.translation.abs_diff_eq(b.translation, 1e-6)
        || !a.scale.abs_diff_eq(b.scale, 1e-6)
}

/// A rig posed on a MeshPart in a preview's world.
pub struct Skeleton<'a> {
    /// The MeshPart, which the gizmo's drag is for.
    pub part: InstanceId,
    pub rig: &'a Rig,
    pub pose: &'a [BoneTransform],
    /// The MeshPart's placement: its 1×1×1 box into the world.
    pub place: Mat4,
    /// One per bone: moved by the clip's linked take, so it can't be keyed.
    /// Empty when nothing is locked.
    pub locked: &'a [bool],
    /// Where each joint is drawn in the world, when that isn't where the
    /// pose puts it: a character's identity and body sliders move its
    /// bones after the clip (`Animators`), so the preview's mesh is posed
    /// past `pose`. Joints, bone lines, controls and the gizmo are shown
    /// here, and a joint moved to a point in the world is moved there by
    /// as much as this is off from the pose. `None` when they're the same.
    pub shown: Option<&'a [Vec3]>,
}

impl<'a> Skeleton<'a> {
    /// `part` in `world` with `rig` posed at `pose`, or `None` if it isn't
    /// a part.
    pub fn on(
        world: &World,
        part: InstanceId,
        rig: &'a Rig,
        pose: &'a [BoneTransform],
        locked: &'a [bool],
    ) -> Option<Self> {
        let at = gizmo::Pose::of(world.get(part)?)?;
        Some(Self {
            part,
            rig,
            pose,
            place: Mat4::from_scale_rotation_translation(at.size, at.rotation, at.position),
            locked,
            shown: None,
        })
    }

    /// The same skeleton with its joints drawn at `shown` (one per bone, in
    /// the world), if it has one for every bone.
    pub fn showing(self, shown: Option<&'a [Vec3]>) -> Self {
        let shown = shown.filter(|shown| shown.len() == self.rig.bones.len());
        Self { shown, ..self }
    }

    pub fn locked(&self, bone: usize) -> bool {
        self.locked.get(bone).copied().unwrap_or(false)
    }

    /// Whether `bone` can be posed: it has a name to key it by.
    pub fn posable(&self, bone: usize) -> bool {
        self.rig
            .bones
            .get(bone)
            .is_some_and(|bone| !bone.name.is_empty())
    }

    /// The bone `chain` bones above `bone` (or the highest there is): the
    /// joint a reach turns the limb about.
    fn chain_top(&self, bone: usize, chain: usize) -> usize {
        let mut top = bone;
        for _ in 0..chain {
            match self.rig.bones.get(top).and_then(|b| b.parent) {
                Some(parent) => top = parent,
                None => break,
            }
        }
        top
    }

    /// Whether `bone` is a root: no named bone is above it, or it is a
    /// humanoid's hips. A root can be moved as well as turned.
    pub fn is_root(&self, bone: usize) -> bool {
        is_root(self.rig, bone)
    }

    /// From the space of `bone`'s parent (the file's space for a root) into
    /// the world.
    fn parent_frame(&self, world: &[Mat4], bone: usize) -> Mat4 {
        let parent = self.rig.bones[bone]
            .parent
            .and_then(|parent| world.get(parent).copied())
            .unwrap_or(Mat4::IDENTITY);
        self.place * self.rig.fit * parent
    }

    /// From the rig's file space (where pins are kept) into the world.
    pub fn to_world(&self) -> Mat4 {
        self.place * self.rig.fit
    }

    /// Where each bone's joint is in the world.
    pub fn joints(&self) -> Vec<Vec3> {
        if let Some(shown) = self.shown {
            return shown.to_vec();
        }
        self.posed_joints()
    }

    /// Where each joint is in the world as the pose puts it, before what
    /// moves bones after the clip.
    pub fn posed_joints(&self) -> Vec<Vec3> {
        let to_world = self.to_world();
        self.file_joints()
            .into_iter()
            .map(|joint| to_world.transform_point3(joint))
            .collect()
    }

    /// Where each bone's joint is in the rig's file space.
    pub fn file_joints(&self) -> Vec<Vec3> {
        ik::joint_positions(self.rig, self.pose)
    }

    /// Each bone as a line in the world, from its joint toward the middle
    /// of the named bones under it (a hand's runs to its knuckles), or for
    /// a last bone, on along its parent's line. `None` for a bone without a
    /// name, or a lone root with nothing under it.
    pub fn segments(&self) -> Vec<Option<(Vec3, Vec3)>> {
        let joints = self.joints();
        let parents = tree::named_parents(self.rig);
        let mut ends: Vec<(Vec3, usize)> = vec![(Vec3::ZERO, 0); joints.len()];
        for (bone, parent) in parents.iter().enumerate() {
            if let Some(parent) = *parent
                && self.posable(bone)
            {
                ends[parent].0 += joints[bone];
                ends[parent].1 += 1;
            }
        }
        (0..joints.len())
            .map(|bone| {
                if !self.posable(bone) {
                    return None;
                }
                let start = joints[bone];
                let (sum, count) = ends[bone];
                if count > 0 {
                    return Some((start, sum / count as f32));
                }
                let parent = parents[bone]?;
                Some((start, start + (start - joints[parent]) * 0.6))
            })
            .collect()
    }

    /// What to look at to see `bone` and the bones under it: their middle,
    /// and how far they reach from it.
    pub fn focus(&self, bone: usize) -> Option<(Vec3, f32)> {
        let joints = self.joints();
        let segments = self.segments();
        let mut points = vec![*joints.get(bone)?];
        if let Some(Some((_, end))) = segments.get(bone) {
            points.push(*end);
        }
        for (other, point) in joints.iter().enumerate() {
            if self.below(other, bone) {
                points.push(*point);
                if let Some(Some((_, end))) = segments.get(other) {
                    points.push(*end);
                }
            }
        }
        let min = points
            .iter()
            .copied()
            .fold(Vec3::splat(f32::INFINITY), Vec3::min);
        let max = points
            .iter()
            .copied()
            .fold(Vec3::splat(f32::NEG_INFINITY), Vec3::max);
        let middle = (min + max) / 2.0;
        Some((middle, (max - min).length() / 2.0))
    }

    /// Whether `bone` is somewhere under `above`.
    fn below(&self, bone: usize, above: usize) -> bool {
        let mut at = self.rig.bones.get(bone).and_then(|b| b.parent);
        while let Some(parent) = at {
            if parent == above {
                return true;
            }
            at = self.rig.bones.get(parent).and_then(|b| b.parent);
        }
        false
    }

    /// The bone under `pointer`: the one whose line (or joint) is nearest,
    /// within [`PICK`] points. Of lines about as near, the one nearer the
    /// camera wins, so the finger in front is picked over the one behind.
    pub fn bone_at(&self, screen: &Screen, pointer: egui::Pos2) -> Option<usize> {
        self.bone_at_where(screen, pointer, |_| true)
    }

    /// [`Self::bone_at`] among the bones `keep` says.
    pub fn bone_at_where(
        &self,
        screen: &Screen,
        pointer: egui::Pos2,
        keep: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        let eye = screen.ray(pointer).origin;
        let mut best: Option<(usize, f32, f32)> = None;
        for (bone, segment) in self.segments().into_iter().enumerate() {
            let Some((start, end)) = segment.filter(|_| keep(bone)) else {
                continue;
            };
            let Some([a, b]) = screen.line(start, end) else {
                continue;
            };
            let (distance, along) = to_segment(pointer, a, b);
            // The joint itself counts as a little bigger than the line.
            let distance = distance.min(a.distance(pointer) - 2.0).max(0.0);
            if distance > PICK {
                continue;
            }
            let depth = eye.distance(start.lerp(end, along));
            let better = match best {
                None => true,
                Some((_, near, deep)) => {
                    distance < near - 1.5 || (distance <= near + 1.5 && depth < deep)
                }
            };
            if better {
                best = Some((bone, distance, depth));
            }
        }
        best.map(|(bone, ..)| bone)
    }

    /// The pose after `posing`, then with every other pinned joint in
    /// `pins` put back where it was pinned by turning up to `chain` bones
    /// above it. A moved joint's chain, and a pin's, never turns a bone
    /// above another pinned joint, a locked bone, or the bone posed by
    /// hand, so the result is always the same and a pin only slips (and is
    /// reported) when what may turn can't reach it.
    pub fn pose_with(&self, posing: Posing, chain: usize, pins: &Pins) -> Posed {
        let mut pose = self.pose.to_vec();
        // Bones a short pose leaves out rest.
        let resting = self.rig.bones.get(pose.len()..).unwrap_or_default();
        pose.extend(resting.iter().map(|bone| bone.rest));
        let mut goals = Vec::new();
        let bone = match posing {
            Posing::Set(bone, transform) => {
                if let Some(slot) = pose.get_mut(bone) {
                    *slot = transform;
                }
                bone
            }
            Posing::Swing { upper, end, angle } => {
                for (bone, transform) in self.swung(upper, end, angle) {
                    if let Some(slot) = pose.get_mut(bone) {
                        *slot = transform;
                    }
                }
                end
            }
            Posing::Reach(bone, at) if self.is_root(bone) => {
                let by = self.joints().get(bone).map(|&joint| at - joint);
                if let Some(moved) = by.and_then(|by| self.moved(bone, by)) {
                    pose[bone] = moved;
                }
                bone
            }
            Posing::Reach(bone, at) => {
                // `at` is where the joint is to be shown. Shown on a body
                // its sliders reshaped, the limb is longer or shorter than
                // the pose's: measured from the top of the chain that
                // turns, the pose's joint goes as far as the shown one
                // would, scaled back by how much longer the shown limb is.
                let at = match self.shown {
                    Some(shown) => {
                        let posed = self.posed_joints();
                        let top = self.chain_top(bone, chain);
                        let scale = shown[bone].distance(shown[top])
                            / posed[bone].distance(posed[top]).max(1e-6);
                        let scale = if scale.is_finite() && scale > 0.05 {
                            scale
                        } else {
                            1.0
                        };
                        posed[top] + (at - shown[top]) / scale
                    }
                    None => at,
                };
                let target = self.to_world().inverse().transform_point3(at);
                goals.push(ik::Goal {
                    joint: bone,
                    target,
                });
                bone
            }
        };
        goals.extend(
            pins.iter()
                .filter(|(pinned, _)| **pinned != bone)
                .map(|(&joint, &target)| ik::Goal { joint, target }),
        );
        let missed = ik::solve(self.rig, &mut pose, &goals, chain, |turning| {
            turning != bone && self.posable(turning) && !self.locked(turning)
        });
        let changed = (0..pose.len())
            .filter(|&b| self.pose.get(b).is_none_or(|was| differs(&pose[b], was)))
            .collect();
        Posed {
            pose,
            changed,
            slipped: missed.into_iter().filter(|&joint| joint != bone).collect(),
        }
    }

    /// Where the gizmo goes on `bone`: its joint, turned as the bone is.
    fn gizmo_pose(&self, bone: usize) -> Option<gizmo::Pose> {
        let world = self.rig.world(self.pose);
        let local = self.pose.get(bone)?;
        let frame = self.parent_frame(&world, bone);
        let (_, turn, _) = frame.to_scale_rotation_translation();
        let position = match self.shown.and_then(|shown| shown.get(bone)) {
            Some(&shown) => shown,
            None => frame.transform_point3(local.translation),
        };
        Some(gizmo::Pose {
            position,
            rotation: (turn * local.rotation).normalize(),
            size: Vec3::ONE,
        })
    }

    /// `bone`'s transform once it's turned by `turn` around the world's
    /// axes, about its joint.
    pub fn turned(&self, bone: usize, turn: Quat) -> Option<BoneTransform> {
        let world = self.rig.world(self.pose);
        let mut local = *self.pose.get(bone)?;
        let (_, frame, _) = self
            .parent_frame(&world, bone)
            .to_scale_rotation_translation();
        // The world turn, seen from the parent's space.
        let along = frame.inverse() * turn * frame;
        local.rotation = (along * local.rotation).normalize();
        Some(local)
    }

    /// `upper` and `end` once the limb between them is swung `angle`
    /// round the line through their joints: `upper` turns about that line
    /// (so every joint below it turns round it, and `end`'s stays put),
    /// and `end` turns back by as much, so it faces as it did.
    pub fn swung(&self, upper: usize, end: usize, angle: f32) -> Vec<(usize, BoneTransform)> {
        let joints = self.posed_joints();
        let (Some(&top), Some(&tip)) = (joints.get(upper), joints.get(end)) else {
            return Vec::new();
        };
        let axis = (tip - top).normalize_or_zero();
        if axis == Vec3::ZERO {
            return Vec::new();
        }
        let turn = Quat::from_axis_angle(axis, angle);
        [
            self.turned(upper, turn).map(|t| (upper, t)),
            self.turned(end, turn.inverse()).map(|t| (end, t)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// `bone`'s transform once its joint is moved `by` (in the world).
    pub fn moved(&self, bone: usize, by: Vec3) -> Option<BoneTransform> {
        let world = self.rig.world(self.pose);
        let mut local = *self.pose.get(bone)?;
        local.translation += self
            .parent_frame(&world, bone)
            .inverse()
            .transform_vector3(by);
        Some(local)
    }
}

/// Whether `bone` is a root of `rig`: no named bone is above it, or it is a
/// humanoid's hips (a skeleton may hold its hips under named top bones, such
/// as the default humanoid's `Root`, and the hips still move the body).
fn is_root(rig: &Rig, bone: usize) -> bool {
    if HumanoidMap::detect(&rig.bones).get(HumanBone::Hips) == Some(bone) {
        return true;
    }
    let mut at = rig.bones.get(bone).and_then(|b| b.parent);
    while let Some(parent) = at {
        if !rig.bones[parent].name.is_empty() {
            return false;
        }
        at = rig.bones[parent].parent;
    }
    true
}

/// What was done to the skeleton this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum BoneEvent {
    /// A joint was clicked.
    Select(usize),
    /// Bones were posed to these: the one dragged, and the ones turned to
    /// move its joint or to keep pinned joints in place.
    Pose(Vec<(usize, BoneTransform)>),
    /// A drag ended with pinned joints it couldn't keep in place.
    Warn(String),
}

/// What a pose that let these pinned joints of `rig` slip says.
pub fn slipped_message(rig: &Rig, slipped: &[usize]) -> String {
    let names: Vec<&str> = slipped
        .iter()
        .filter_map(|&bone| rig.bones.get(bone).map(|b| b.name.as_str()))
        .collect();
    format!(
        "Pinned {} couldn't stay in place: the bones allowed to turn can't reach. Try a longer Chain, or unpin it.",
        names.join(", ")
    )
}

/// What [`Poser::interact`] found.
#[derive(Default)]
pub struct Interaction {
    /// The mouse is on a joint or the gizmo, or dragging it: the preview
    /// shouldn't turn its camera or pick a part.
    pub captured: bool,
    pub event: Option<BoneEvent>,
    shapes: Vec<gizmo::Shape>,
    highlighted: Option<Handle>,
    hovered: Option<usize>,
    show_bones: bool,
    show_bone_names: bool,
    /// The humanoid's controls, where they are this frame.
    controls: Vec<controls::Placed>,
    /// The control under the mouse (an index into `controls`).
    hovered_control: Option<usize>,
    /// The control being dragged.
    dragged_control: Option<ControlKind>,
}

/// How a drag holds on.
enum Grip {
    /// By an elbow or knee knob: the limb from `upper` to `end` swings
    /// round `axis` (through `centre`) as the mouse goes round it, from
    /// where it was grabbed, `from` (square to the axis).
    Swing {
        upper: usize,
        end: usize,
        centre: Vec3,
        axis: Vec3,
        from: Vec3,
    },
    /// By a gizmo handle, which was at this pose.
    Handle(Drag, gizmo::Pose),
    /// By the joint itself, which was at `joint`, on a plane facing the
    /// camera through it with this `normal`, grabbed at `grab`.
    Free {
        joint: Vec3,
        grab: Vec3,
        normal: Vec3,
    },
}

/// A bone being dragged.
struct Dragging {
    bone: usize,
    grip: Grip,
    /// The bones as they were when the drag started. Each frame poses from
    /// these, so a drag never adds up on itself.
    pose: Vec<BoneTransform>,
    /// Every bone the drag has changed, so one it turns back is sent too.
    touched: BTreeSet<usize>,
    /// Pinned joints the drag can't keep in place, as of the last frame.
    slipped: Vec<usize>,
    /// The control it was grabbed by, which sets its own chain.
    control: Option<ControlKind>,
    /// Where the joints were shown when it started, which goes with `pose`.
    shown: Option<Vec<Vec3>>,
    /// Where the mouse was pressed, and whether it has moved far enough
    /// from there to pose: a click without a drag poses (and keys) nothing.
    from: Option<egui::Pos2>,
}

/// The selected bone, the tool that poses it, its drag, and each clip's
/// pins.
pub struct Poser {
    /// The bone the gizmo is on.
    pub selected: Option<usize>,
    /// More bones selected with it (Shift-click, or a body region): a turn
    /// of the selected bone turns each of them the same way, about its
    /// own joint, and they're keyed with it.
    pub also: BTreeSet<usize>,
    /// Isolate: only the selected bones and those under them show and can
    /// be picked in the preview.
    pub isolate: bool,
    /// Rotate, or Move.
    pub tool: Tool,
    drag: Option<Dragging>,
    /// Each clip's pinned joints, by the clip's path.
    pins: HashMap<String, Pins>,
    /// The clip being posed, whose pins are held and shown.
    clip: String,
    /// The joint whose right-click menu is open.
    menu: Option<usize>,
    /// Plant feet was clicked: pin (or unpin) both feet next frame, where
    /// the skeleton is known.
    plant: Option<bool>,
    /// Pin was clicked: pin (or unpin) this joint next frame.
    pin_toggle: Option<usize>,
}

impl Default for Poser {
    fn default() -> Self {
        Self {
            selected: None,
            also: BTreeSet::new(),
            isolate: false,
            tool: Tool::Rotate,
            drag: None,
            pins: HashMap::new(),
            clip: String::new(),
            menu: None,
            plant: None,
            pin_toggle: None,
        }
    }
}

impl Poser {
    /// Poses the clip at `path` from now on, with its own pins.
    pub fn for_clip(&mut self, path: &str) {
        if self.clip != path {
            self.clip = path.to_owned();
            self.drag = None;
            self.menu = None;
        }
    }

    /// Selects `bone` on its own, or with `add` (Shift or Ctrl held) adds it
    /// to the selection, or takes it out if it's in it.
    pub fn click(&mut self, bone: usize, add: bool) {
        if !add {
            self.selected = Some(bone);
            self.also.clear();
        } else if self.selected == Some(bone) {
            self.selected = self.also.pop_first();
        } else if !self.also.remove(&bone)
            && let Some(old) = self.selected.replace(bone)
        {
            self.also.insert(old);
        }
    }

    /// Selects `bones`, the first with the gizmo.
    pub fn select_all(&mut self, bones: &[usize]) {
        self.selected = bones.first().copied();
        self.also = bones.iter().skip(1).copied().collect();
    }

    /// A body region's header clicked: selects its `bones`, or with `add`
    /// adds them to the selection.
    pub fn pick_region(&mut self, bones: &[usize], add: bool) {
        if add && self.selected.is_some() {
            self.also.extend(bones.iter().copied());
            if let Some(selected) = self.selected {
                self.also.remove(&selected);
            }
        } else {
            self.select_all(bones);
        }
    }

    /// Whether every one of `bones` is selected (and there's at least one).
    pub fn has_all(&self, bones: &[usize]) -> bool {
        !bones.is_empty() && bones.iter().all(|&bone| self.is_selected(bone))
    }

    /// Every selected bone, the gizmo's first.
    pub fn selection(&self) -> Vec<usize> {
        self.selected
            .into_iter()
            .chain(
                self.also
                    .iter()
                    .copied()
                    .filter(|&b| Some(b) != self.selected),
            )
            .collect()
    }

    pub fn is_selected(&self, bone: usize) -> bool {
        self.selected == Some(bone) || self.also.contains(&bone)
    }

    /// Which bones of `rig` show and can be picked: all of them, or with
    /// Isolate on and something selected, the selected bones and every
    /// bone under them.
    pub fn visible(&self, rig: &Rig) -> Vec<bool> {
        let selection = self.selection();
        if !self.isolate || selection.is_empty() {
            return vec![true; rig.bones.len()];
        }
        let mut shown = vec![false; rig.bones.len()];
        for (index, bone) in rig.bones.iter().enumerate() {
            shown[index] =
                selection.contains(&index) || bone.parent.is_some_and(|parent| shown[parent]);
        }
        shown
    }

    /// The pinned joints of the clip being posed.
    pub fn pins(&self) -> &Pins {
        self.pins.get(&self.clip).unwrap_or(&NO_PINS)
    }

    /// Pins `bone`'s joint where it is in `skeleton`.
    pub fn pin(&mut self, skeleton: &Skeleton, bone: usize) {
        if let Some(&at) = skeleton.file_joints().get(bone) {
            self.pins
                .entry(self.clip.clone())
                .or_default()
                .insert(bone, at);
        }
    }

    pub fn unpin(&mut self, bone: usize) {
        if let Some(pins) = self.pins.get_mut(&self.clip) {
            pins.remove(&bone);
        }
    }

    /// `posing` done to `skeleton` with `settings`' chain, holding the
    /// clip's pins. A pinned joint posed by hand is pinned where it goes.
    pub fn pose(&mut self, skeleton: &Skeleton, posing: Posing, settings: &PoseSettings) -> Posed {
        self.pose_chain(skeleton, posing, settings.chain)
    }

    /// [`Poser::pose`] turning `chain` bones above a moved joint.
    fn pose_chain(&mut self, skeleton: &Skeleton, posing: Posing, chain: usize) -> Posed {
        let posed = skeleton.pose_with(posing, chain, self.pins());
        self.repin(skeleton.rig, posing.bone(), &posed.pose);
        posed
    }

    /// Moves `bone`'s pin, if it has one, to where it is in `pose`.
    fn repin(&mut self, rig: &Rig, bone: usize, pose: &[BoneTransform]) {
        if let Some(pin) = self
            .pins
            .get_mut(&self.clip)
            .and_then(|pins| pins.get_mut(&bone))
            && let Some(&at) = ik::joint_positions(rig, pose).get(bone)
        {
            *pin = at;
        }
    }

    /// The Rotate and Move buttons, how many bones a moved joint turns (for
    /// a joint that isn't a root), then the snap steps and axes.
    ///
    /// With no bone picked they're greyed out, so the row is the same
    /// width (and height) before and after a pick.
    pub fn tools(&mut self, ui: &mut egui::Ui, rig: &Rig, settings: &mut PoseSettings) {
        let picked = self.selected.is_some();
        ui.add_enabled_ui(picked, |ui| self.bone_tools(ui, rig, settings))
            .response
            .on_disabled_hover_text("Click a bone or a control in the preview to pose it");
    }

    fn bone_tools(&mut self, ui: &mut egui::Ui, rig: &Rig, settings: &mut PoseSettings) {
        let root = self.selected.is_some_and(|bone| is_root(rig, bone));
        if crate::widgets::icon_button(
            ui,
            icons::ARROW_CLOCKWISE,
            "Turn the bone (FK): the bones under it go with it",
            self.tool == Tool::Rotate,
        )
        .clicked()
        {
            self.tool = Tool::Rotate;
        }
        let hover = if root {
            "Move the root"
        } else {
            "Move the joint (IK): the bones above it turn to get it there. Drag an arrow, or the joint itself."
        };
        if crate::widgets::icon_button(
            ui,
            icons::ARROWS_OUT_CARDINAL,
            hover,
            self.tool == Tool::Move,
        )
        .clicked()
        {
            self.tool = Tool::Move;
        }
        if self.tool == Tool::Move {
            ui.add_enabled_ui(!root, |ui| chain_picker(ui, &mut settings.chain));
        }
        if crate::widgets::icon_button(
            ui,
            icons::EYE,
            "Isolate: show only the selected bones and those under them",
            self.isolate,
        )
        .clicked()
        {
            self.isolate = !self.isolate;
        }
        let pinned = self
            .selected
            .is_some_and(|bone| self.pins().contains_key(&bone));
        let pin = ui
            .add_enabled(
                !root,
                egui::Button::selectable(pinned, format!("{} Pin", icons::PUSH_PIN)),
            )
            .on_hover_text(
                "Pin this joint where it is: moving other bones keeps it there (a planted foot, a hand on a wall). Right-click a joint does the same.",
            )
            .on_disabled_hover_text("The root moves the whole body: pin a hand or foot instead");
        if pin.clicked() {
            self.pin_toggle = self.selected;
        }
        let feet = controls::feet(&controls(rig));
        if !feet.is_empty() {
            let planted = feet.iter().all(|foot| self.pins().contains_key(foot));
            if ui
                .selectable_label(planted, format!("{} Plant feet", icons::PUSH_PIN))
                .on_hover_text(
                    "Pin both feet where they are, so moving the hips bends the knees and the feet stay",
                )
                .clicked()
            {
                self.plant = Some(!planted);
            }
        }
        settings.controls(ui);
    }

    /// The selected bone, where its gizmo starts, the tool it shows and
    /// where its handles go with `settings`' axes, unless nothing posable
    /// is selected.
    fn gizmo_frame(
        &self,
        skeleton: &Skeleton,
        settings: &PoseSettings,
    ) -> Option<(usize, gizmo::Pose, Tool, gizmo::Pose)> {
        let bone = self.selected.filter(|&bone| !skeleton.locked(bone))?;
        let pose = skeleton.gizmo_pose(bone)?;
        let tool = self.tool;
        let frame = gizmo::handle_frame(tool, settings.modes(), &[pose])?;
        Some((bone, pose, tool, frame))
    }

    /// Picks joints and drags the selected bone's gizmo, in a preview drawn
    /// in `response`'s rectangle through `screen`, snapping and turning on
    /// the axes `settings` say.
    pub fn interact(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        skeleton: &Skeleton,
        settings: &PoseSettings,
    ) -> Interaction {
        let mut out = Interaction::default();
        if self.selected.is_some_and(|bone| !skeleton.posable(bone)) {
            self.selected = None;
        }
        if self.selected.is_none() {
            self.also.clear();
        }
        self.also.retain(|&bone| skeleton.posable(bone));
        if let Some(bone) = self.pin_toggle.take()
            && skeleton.posable(bone)
        {
            if self.pins().contains_key(&bone) {
                self.unpin(bone);
            } else {
                self.pin(skeleton, bone);
            }
        }
        if let Some(plant) = self.plant.take() {
            for foot in controls::feet(&controls(skeleton.rig)) {
                if plant {
                    self.pin(skeleton, foot);
                } else {
                    self.unpin(foot);
                }
            }
        }
        let visible = self.visible(skeleton.rig);
        let gizmo = self.gizmo_frame(skeleton, settings);
        out.shapes = gizmo.map_or_else(Vec::new, |(_, _, tool, frame)| {
            gizmo::shapes(tool, frame, screen)
        });

        let (pressed, down, pointer, flip, fine) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers.command,
                input.modifiers.shift,
            )
        });
        let over = pointer.filter(|_| response.contains_pointer());
        let joints = skeleton.joints();
        // With Move, the middle of the gizmo is the joint itself, which
        // drags freely rather than along an arrow.
        let on_joint = |pointer: egui::Pos2| {
            self.tool == Tool::Move
                && gizmo.is_some_and(|(bone, ..)| {
                    screen
                        .point(joints[bone])
                        .is_some_and(|at| at.distance(pointer) <= JOINT + 2.0)
                })
        };
        let handle = match over {
            Some(pointer) if self.drag.is_none() && !on_joint(pointer) => {
                gizmo::hovered(&out.shapes, pointer)
            }
            _ => None,
        };
        out.show_bones = settings.show_bones;
        out.show_bone_names = settings.show_bone_names;
        if settings.show_controls {
            let usable: Vec<Control> = controls(skeleton.rig)
                .into_iter()
                .filter(|control| {
                    visible[control.bone]
                        && skeleton.posable(control.bone)
                        && !skeleton.locked(control.bone)
                })
                .collect();
            out.controls = controls::place(skeleton.rig, &usable, &joints);
        }
        // A control under the mouse comes before a bone's line (the gizmo's
        // handles come before both).
        out.hovered_control = over
            .filter(|_| handle.is_none() && self.drag.is_none())
            .and_then(|pointer| controls::hit(&out.controls, screen, pointer));
        let control = out.hovered_control.map(|index| out.controls[index].control);
        // Bones can be picked whether or not they're drawn: the one under
        // the mouse lights up.
        out.hovered = over
            .filter(|_| handle.is_none() && self.drag.is_none())
            .and_then(|pointer| {
                if let Some(control) = control {
                    return Some(control.bone);
                }
                // With Move, the selected joint itself is what's dragged.
                if on_joint(pointer) {
                    return self.selected;
                }
                skeleton.bone_at_where(screen, pointer, |bone| visible[bone])
            });

        // A hand, foot or hips control drags its joint whatever is
        // selected, picking its bone.
        let grabbed = match (pressed, control, pointer) {
            (true, Some(control), Some(pointer)) if control.kind.is_pole() => {
                controls::limb(skeleton.rig, control.kind).and_then(|(upper, _, end)| {
                    let (centre, tip) = (joints[upper], joints[end]);
                    let axis = (tip - centre).normalize_or_zero();
                    let hit = on_plane(screen.ray(pointer), joints[control.bone], axis)?;
                    let off = hit - centre;
                    let from = (off - axis * off.dot(axis)).normalize_or_zero();
                    (axis != Vec3::ZERO && from != Vec3::ZERO).then(|| {
                        self.click(control.bone, false);
                        self.tool = control.kind.tool();
                        out.event = Some(BoneEvent::Select(control.bone));
                        (
                            control.bone,
                            Grip::Swing {
                                upper,
                                end,
                                centre,
                                axis,
                                from,
                            },
                        )
                    })
                })
            }
            (true, Some(control), Some(pointer)) if control.kind.drags() => {
                let joint = joints[control.bone];
                let normal = screen.ray(pointer).direction;
                on_plane(screen.ray(pointer), joint, normal).map(|grab| {
                    self.click(control.bone, false);
                    self.tool = control.kind.tool();
                    out.event = Some(BoneEvent::Select(control.bone));
                    (
                        control.bone,
                        Grip::Free {
                            joint,
                            grab,
                            normal,
                        },
                    )
                })
            }
            _ => None,
        };
        let grip = grabbed.or_else(|| match (pressed, handle, pointer, gizmo) {
            (true, Some(handle), Some(pointer), Some((bone, start, _, frame))) => Drag::start_many(
                handle,
                frame,
                vec![(skeleton.part, start)],
                settings.modes(),
                screen,
                pointer,
            )
            .map(|drag| (bone, Grip::Handle(drag, start))),
            // With Move, the selected joint itself can be dragged.
            (true, None, Some(pointer), Some((bone, ..)))
                if self.tool == Tool::Move && out.hovered == Some(bone) =>
            {
                let joint = joints[bone];
                let normal = screen.ray(pointer).direction;
                on_plane(screen.ray(pointer), joint, normal).map(|grab| {
                    (
                        bone,
                        Grip::Free {
                            joint,
                            grab,
                            normal,
                        },
                    )
                })
            }
            _ => None,
        });
        if let Some((bone, grip)) = grip {
            self.drag = Some(Dragging {
                bone,
                grip,
                pose: skeleton.pose.to_vec(),
                touched: BTreeSet::new(),
                slipped: Vec::new(),
                control: control
                    .filter(|control| control.kind.drags())
                    .map(|c| c.kind),
                shown: skeleton.shown.map(<[Vec3]>::to_vec),
                from: pointer,
            });
        }
        out.dragged_control = self.drag.as_ref().and_then(|dragging| dragging.control);
        out.highlighted = match &self.drag {
            Some(Dragging {
                grip: Grip::Handle(drag, _),
                ..
            }) => Some(drag.handle),
            _ => handle,
        };
        // Out of `self` while it poses, which may move a pin.
        if let Some(mut dragging) = self.drag.take() {
            if !down {
                if !dragging.slipped.is_empty() {
                    let message = slipped_message(skeleton.rig, &dragging.slipped);
                    out.event = Some(BoneEvent::Warn(message));
                }
            } else if let Some(pointer) = pointer
                && dragging
                    .from
                    .is_some_and(|from| from.distance(pointer) < DRAG_START)
            {
                // Not a drag yet.
                self.drag = Some(dragging);
            } else if let Some(pointer) = pointer {
                dragging.from = None;
                // Ctrl flips snapping only while it's held: the drag works
                // its pose out from where it started each frame.
                let snap = if flip {
                    settings.snap.flipped()
                } else {
                    settings.snap
                };
                let bone = dragging.bone;
                let start = Skeleton {
                    pose: &dragging.pose,
                    shown: dragging.shown.as_deref(),
                    ..*skeleton
                };
                let posing = match &mut dragging.grip {
                    Grip::Handle(drag, at) => drag
                        .update_all(Pointer::on(screen, pointer, fine), &snap)
                        .and_then(|parts| parts.into_iter().next())
                        .and_then(|(_, values)| posing_by(&start, bone, *at, &values)),
                    Grip::Free {
                        joint,
                        grab,
                        normal,
                    } => on_plane(screen.ray(pointer), *grab, *normal)
                        .map(|hit| Posing::Reach(bone, *joint + snapped(hit - *grab, &snap))),
                    Grip::Swing {
                        upper,
                        end,
                        centre,
                        axis,
                        from,
                    } => on_plane(screen.ray(pointer), *centre, *axis).and_then(|hit| {
                        let off = hit - *centre;
                        let to = (off - *axis * off.dot(*axis)).normalize_or_zero();
                        (to != Vec3::ZERO).then(|| {
                            let angle = from.cross(to).dot(*axis).atan2(from.dot(to));
                            let degrees = angle.to_degrees();
                            let degrees = if snap.rotate_on && snap.rotate_step > 0.0 {
                                (degrees / snap.rotate_step).round() * snap.rotate_step
                            } else {
                                degrees
                            };
                            Posing::Swing {
                                upper: *upper,
                                end: *end,
                                angle: degrees.to_radians(),
                            }
                        })
                    }),
                };
                if let Some(posing) = posing {
                    let chain = dragging
                        .control
                        .and_then(ControlKind::chain)
                        .unwrap_or(settings.chain);
                    let mut posed = self.pose_chain(&start, posing, chain);
                    dragging.touched.extend(posed.sent(posing));
                    // The other selected bones turn as the dragged one did,
                    // each about its own joint.
                    if let Posing::Set(bone, turned) = posing
                        && self.tool == Tool::Rotate
                    {
                        let delta = dragging.pose[bone].rotation.inverse() * turned.rotation;
                        for &other in &self.also {
                            if other == bone || skeleton.locked(other) {
                                continue;
                            }
                            if let (Some(from), Some(slot)) =
                                (dragging.pose.get(other), posed.pose.get_mut(other))
                            {
                                slot.rotation = (from.rotation * delta).normalize();
                                dragging.touched.insert(other);
                            }
                        }
                    }
                    dragging.slipped = posed.slipped;
                    if !dragging.touched.is_empty() {
                        out.event = Some(BoneEvent::Pose(
                            dragging
                                .touched
                                .iter()
                                .map(|&b| (b, posed.pose[b]))
                                .collect(),
                        ));
                    }
                }
                self.drag = Some(dragging);
            } else {
                self.drag = Some(dragging);
            }
        }
        if response.clicked()
            && let Some(bone) = out.hovered
        {
            let add = ui.input(|input| input.modifiers.shift || input.modifiers.command);
            self.click(bone, add);
            if let Some(control) = control {
                self.tool = control.kind.tool();
            }
            out.event = Some(BoneEvent::Select(bone));
        }
        // [ and ] walk the tree: the bone above, the first bone under.
        if response.hovered()
            && self.drag.is_none()
            && let Some(bone) = self.selected
        {
            use crate::shortcuts::{Action, pressed};
            let step = ui.input(|input| {
                if pressed(input, Action::ParentBone) {
                    Some(BoneStep::Parent)
                } else if pressed(input, Action::ChildBone) {
                    Some(BoneStep::Child)
                } else {
                    None
                }
            });
            if let Some(to) = step.and_then(|step| {
                step_from(skeleton.rig, bone, step, |b| {
                    skeleton.posable(b) && visible[b]
                })
            }) {
                self.click(to, false);
                out.event = Some(BoneEvent::Select(to));
            }
        }
        // Right-click a joint to pin or unpin it.
        if response.secondary_clicked() {
            self.menu = out.hovered;
        }
        if let Some(bone) = self.menu {
            let pinned = self.pins().contains_key(&bone);
            let name = skeleton.rig.bones[bone].name.clone();
            let mut toggle = false;
            let open = response.context_menu(|ui| {
                ui.label(egui::RichText::new(&name).strong());
                let (text, hover) = if pinned {
                    (
                        format!("{} Unpin", icons::PUSH_PIN_SLASH),
                        "Let the joint move with the bones above it again",
                    )
                } else {
                    (
                        format!("{} Pin", icons::PUSH_PIN),
                        "Keep the joint where it is in the world: when other bones move, the bones above it turn to hold it there",
                    )
                };
                if ui.button(text).on_hover_text(hover).clicked() {
                    toggle = true;
                    ui.close();
                }
            });
            match (toggle, pinned) {
                (true, true) => self.unpin(bone),
                (true, false) => self.pin(skeleton, bone),
                _ => {}
            }
            if open.is_none() {
                self.menu = None;
            }
        }
        out.captured = handle.is_some() || self.drag.is_some() || out.hovered.is_some();
        if out.captured {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if let Some(bone) = out.hovered
            && let Some(at) = screen.point(joints[bone])
        {
            let name = &skeleton.rig.bones[bone].name;
            let text = if let Some(control) = control {
                let what = if control.kind.drags() {
                    "drag"
                } else {
                    "click to turn"
                };
                format!("{} ({what})", control.kind.label())
            } else if skeleton.locked(bone) {
                format!("{} {name} (moved by the take)", icons::LOCK)
            } else if self.pins().contains_key(&bone) {
                format!("{} {name} (pinned)", icons::PUSH_PIN)
            } else {
                name.clone()
            };
            ui.painter().text(
                at + egui::vec2(8.0, -8.0),
                egui::Align2::LEFT_BOTTOM,
                text,
                egui::FontId::proportional(theme::type_scale::SMALL),
                egui::Color32::WHITE,
            );
        }
        out
    }

    /// Draws the bones as lines between their joints, the joints (the
    /// selected one in the accent colour, locked ones dimmed), and the
    /// gizmo.
    pub fn paint(
        &self,
        painter: &egui::Painter,
        screen: &Screen,
        skeleton: &Skeleton,
        interaction: &Interaction,
    ) {
        let palette = theme::palette(painter.ctx());
        // The selected bone, and the one under the mouse, show as lines
        // even with the bones hidden, so picking one is never blind.
        let segments = skeleton.segments();
        let visible = self.visible(skeleton.rig);
        let shown = |bone: Option<usize>| bone.and_then(|b| segments.get(b).copied().flatten());
        for &bone in &self.also {
            if let Some((start, end)) = shown(Some(bone))
                && let Some(line) = screen.line(start, end)
            {
                painter.line_segment(line, egui::Stroke::new(2.5_f32, palette.accent));
            }
        }
        if let Some((start, end)) = shown(self.selected)
            && let Some(line) = screen.line(start, end)
        {
            painter.line_segment(line, egui::Stroke::new(3.0_f32, palette.accent));
        }
        if interaction.hovered != self.selected
            && let Some((start, end)) = shown(interaction.hovered)
            && let Some(line) = screen.line(start, end)
        {
            painter.line_segment(
                line,
                egui::Stroke::new(3.0_f32, egui::Color32::from_white_alpha(220)),
            );
        }
        // The bone under the mouse is named (unless every name shows), so
        // a beginner knows what a click will pick.
        if !(interaction.show_bones && interaction.show_bone_names)
            && let Some(bone) = interaction.hovered
            && let Some((start, _)) = shown(Some(bone))
            && let Some(at) = screen.point(start)
        {
            let name = &skeleton.rig.bones[bone].name;
            let font = egui::FontId::proportional(theme::type_scale::CAPTION);
            let galley = painter.layout_no_wrap(name.clone(), font, egui::Color32::WHITE);
            let rect = egui::Align2::LEFT_BOTTOM
                .anchor_size(at + egui::vec2(8.0, -6.0), galley.size())
                .expand2(egui::vec2(4.0, 2.0));
            painter.rect_filled(
                rect,
                theme::radius::CONTROL,
                egui::Color32::from_black_alpha(170),
            );
            painter.galley(
                rect.min + egui::vec2(4.0, 2.0),
                galley,
                egui::Color32::WHITE,
            );
        }
        if interaction.show_bones {
            let joints = skeleton.joints();
            let bone_line = egui::Stroke::new(1.5_f32, egui::Color32::from_white_alpha(140));
            for (bone, info) in skeleton.rig.bones.iter().enumerate() {
                if let Some(parent) = info.parent.filter(|&p| skeleton.posable(p) && visible[p])
                    && skeleton.posable(bone)
                    && visible[bone]
                    && let Some(line) = screen.line(joints[parent], joints[bone])
                {
                    painter.line_segment(line, bone_line);
                }
            }
            for (bone, &joint) in joints.iter().enumerate() {
                if !skeleton.posable(bone) || !visible[bone] {
                    continue;
                }
                let Some(at) = screen.point(joint) else {
                    continue;
                };
                let fill = if self.is_selected(bone) {
                    palette.accent
                } else if skeleton.locked(bone) {
                    egui::Color32::from_gray(110)
                } else {
                    egui::Color32::WHITE
                };
                // Joints close together on screen (fingers seen from
                // afar) are drawn smaller, so they don't cover the hand.
                let room = skeleton.rig.bones[bone]
                    .parent
                    .and_then(|parent| screen.point(joints[parent]))
                    .map_or(JOINT, |parent| parent.distance(at) * 0.3);
                let radius = if interaction.hovered == Some(bone) {
                    JOINT + 1.5
                } else {
                    room.clamp(1.5, JOINT)
                };
                painter.circle(
                    at,
                    radius,
                    fill,
                    egui::Stroke::new(1.0_f32, egui::Color32::from_black_alpha(180)),
                );
                if interaction.show_bone_names {
                    painter.text(
                        at + egui::vec2(6.0, -4.0),
                        egui::Align2::LEFT_BOTTOM,
                        &skeleton.rig.bones[bone].name,
                        egui::FontId::proportional(theme::type_scale::CAPTION),
                        egui::Color32::from_white_alpha(200),
                    );
                }
            }
            // A pin where each pinned joint is held.
            let to_world = skeleton.to_world();
            for &at in self.pins().values() {
                if let Some(at) = screen.point(to_world.transform_point3(at)) {
                    painter.text(
                        at + egui::vec2(0.0, -JOINT - 1.0),
                        egui::Align2::CENTER_BOTTOM,
                        icons::PUSH_PIN,
                        egui::FontId::proportional(theme::size::ICON_MEDIUM),
                        palette.warning,
                    );
                }
            }
        }
        self.paint_controls(painter, screen, interaction);
        gizmo::paint(painter, &interaction.shapes, interaction.highlighted);
    }

    /// The humanoid's controls: rings round the hips, chest and head, and
    /// a square at each hand and foot; the selected one's bone in the
    /// accent colour, the one under the mouse (or dragged) brighter.
    fn paint_controls(&self, painter: &egui::Painter, screen: &Screen, interaction: &Interaction) {
        let palette = theme::palette(painter.ctx());
        for (index, placed) in interaction.controls.iter().enumerate() {
            let kind = placed.control.kind;
            let lit = interaction.hovered_control == Some(index)
                || interaction.dragged_control == Some(kind);
            let colour = if self.is_selected(placed.control.bone) {
                palette.accent
            } else {
                controls::colour(kind)
            };
            let width = if lit { 3.0_f32 } else { 1.75 };
            let colour = if lit {
                colour
            } else {
                colour.gamma_multiply(0.85)
            };
            if kind.is_ring() {
                for line in controls::ring_lines(placed, screen) {
                    painter.line_segment(line, egui::Stroke::new(width, colour));
                }
            } else if kind.is_pole() {
                // A diamond out from the elbow or knee, joined to it.
                let Some(at) = screen.point(placed.joint) else {
                    continue;
                };
                if let Some(joint) = placed.anchor.and_then(|a| screen.point(a)) {
                    painter.add(egui::Shape::dashed_line(
                        &[joint, at],
                        egui::Stroke::new(1.0_f32, colour),
                        4.0,
                        3.0,
                    ));
                }
                let r = controls::HANDLE * 0.8;
                let diamond = vec![
                    at + egui::vec2(0.0, -r),
                    at + egui::vec2(r, 0.0),
                    at + egui::vec2(0.0, r),
                    at + egui::vec2(-r, 0.0),
                ];
                painter.add(egui::Shape::convex_polygon(
                    diamond,
                    colour.gamma_multiply(0.25),
                    egui::Stroke::new(width, colour),
                ));
            } else if let Some(at) = screen.point(placed.joint) {
                let rect =
                    egui::Rect::from_center_size(at, egui::Vec2::splat(controls::HANDLE * 2.0));
                painter.rect_filled(rect, 2.0, colour.gamma_multiply(0.25));
                painter.rect_stroke(
                    rect,
                    2.0,
                    egui::Stroke::new(width, colour),
                    egui::StrokeKind::Middle,
                );
            }
        }
    }
}

/// How a gizmo drag from `start` that gave the handle these `values` poses
/// the bone: a turned Orientation turns it, and a moved Position takes its
/// joint there.
fn posing_by(
    skeleton: &Skeleton,
    bone: usize,
    start: gizmo::Pose,
    values: &[(&'static str, axcenity_core::Value)],
) -> Option<Posing> {
    let vector = |name| {
        values
            .iter()
            .find(|(n, _)| *n == name)
            .and_then(|(_, value)| value.as_vector3())
    };
    if let Some(orientation) = vector("Orientation") {
        let rotation = axcenity_scene::rotation_from_orientation(orientation);
        let turned = skeleton.turned(bone, rotation * start.rotation.inverse())?;
        return Some(Posing::Set(bone, turned));
    }
    let position = vector("Position")?;
    Some(Posing::Reach(
        bone,
        Vec3::new(position.x, position.y, position.z),
    ))
}

/// Where `ray` meets the plane through `point` facing along `normal`, if
/// it does in front of the camera.
fn on_plane(ray: axcenity_scene::Ray, point: Vec3, normal: Vec3) -> Option<Vec3> {
    let facing = ray.direction.dot(normal);
    if facing.abs() < 1e-6 {
        return None;
    }
    let along = (point - ray.origin).dot(normal) / facing;
    (along > 0.0).then(|| ray.origin + ray.direction * along)
}

/// `by` in whole Move snap steps, when it's on.
fn snapped(by: Vec3, snap: &Snap) -> Vec3 {
    if snap.move_on && snap.move_step > 0.0 {
        (by / snap.move_step).round() * snap.move_step
    } else {
        by
    }
}

/// How far `point` is from the line `a`–`b` (in points), and where along
/// it (0 at `a`, 1 at `b`) the nearest place is.
fn to_segment(point: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> (f32, f32) {
    let line = b - a;
    let length = line.length_sq();
    let along = if length < 1e-6 {
        0.0
    } else {
        ((point - a).dot(line) / length).clamp(0.0, 1.0)
    };
    ((a + line * along).distance(point), along)
}

#[cfg(test)]
mod tests;
