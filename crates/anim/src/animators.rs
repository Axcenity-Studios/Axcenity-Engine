//! Running every Animator in a world, owned by the host (the player, or
//! the editor's Play session) like its physics.
//!
//! Each animated thing (the parent of an Animator, or of Animations) has
//! one runner. Each frame it plays, in this order, so later ones win where
//! two animate the same thing:
//! 1. the Animator's state machine, if it has one, and over its base layer
//!    each of its layers, by the layer's weight and mask;
//! 2. what plays on top, oldest start first: AnimationTracks from
//!    `animator:LoadAnimation`, by their weight (fading in and out), and
//!    Animations played with `AutoPlay`.
//!
//! On a MeshPart with a skeleton they pose its bones; on anything they set
//! the properties their tracks key. A Ragdoll in the MeshPart overrides the
//! pose while it's on, and blends back to it over `BlendTime` once it's
//! off (see [`crate::ragdoll`]). Properties keep the value last given
//! when nothing plays them any more; bones go back to what plays under them.
//!
//! Over a skeleton's pose (not while its Ragdoll is on) come its character
//! controller's foot placement ([`crate::feet`]) and then its IKControls
//! ([`crate::ik_control`]), all before drawing. Last, a FaceControls in
//! the MeshPart turns its eye and jaw bones and sets its blend shapes
//! ([`crate::face`]); a model with blend shapes and no skeleton is posed
//! for its face alone.
//!
//! A clip, state machine or model file that changed on disk
//! ([`Animators::reload`]) is bound again at the next update, and each
//! Animator using it stays in the state it was in, matched by name.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use axcenity_assets::{
    Assets, BoneTransform, FaceProfiles, LiveIdentity, Model, ModelFormat, Posed, Rig,
    RigDefinitions, Slot, Take,
};
use axcenity_core::{
    ClassName, InstanceId, LayerWeight, Parameter, PlayRequest, Value, Vector3, World,
};
use glam::{EulerRot, Quat, Vec3};

use crate::body_capsules::BodyCapsules;

/// [`Animators`]' body capsules, by model key and a second key.
type BodyShapes = HashMap<(u64, u64), Option<Arc<BodyCapsules>>>;
use crate::body_shape::BodyShape;
use crate::clip::{Clip, RootMotion};
use crate::controller::{Compiled, Machine, Playing};
use crate::face::{FaceRig, choose_face_profile};
use crate::face_play::{FaceDetail, FaceLayers, FaceLod, FaceMotion};
use crate::face_world::{Lookers, face_layers};
use crate::feet::{self, GroundProbe, Legs};
use crate::files::{
    CLIP_EXTENSION, ClipFile, DEFAULT_BLEND, STATE_MACHINE_EXTENSION, StateMachineFile,
};
use crate::ik_control;
use crate::live_identity::LiveIdentities;
use crate::property_clip::{Applied, apply_evaluated, blend_evaluated};
use crate::ragdoll;
use crate::retarget::{HumanBone, HumanoidMap, RetargetProfile};
use crate::sockets;
use crate::threads::{ThreadTimes, Threads};

mod captured;
mod files;
mod held_ik;
mod hold;
mod matching;
mod ragdoll_run;

use files::*;
use matching::*;
use ragdoll_run::*;

/// The bones a Tool's `HoldBones` names, for `hold_tests.rs`.
#[cfg(test)]
pub(crate) fn hold_mask_for_test(rig: &axcenity_assets::Rig, bones: &str) -> Arc<[bool]> {
    hold::mask(rig, bones)
}
mod inspect;
pub use files::{LoadedClip, load_clip, read_retarget_profile, read_state_machine};
pub use inspect::{
    AnimatorView, FadeView, FiredView, LayerView, MachineView, MatchView, PlayingView,
};

/// Each animated MeshPart's posed model, by the MeshPart. The draw list
/// uses these in place of the model's still triangles.
pub type Poses = HashMap<InstanceId, Arc<Posed>>;

/// Something scripts hear about, which the host fires after updating.
#[derive(Clone, Debug, PartialEq)]
pub enum AnimatorEvent {
    /// The Animator's `StateChanged`: the new state's name and the old one's.
    StateChanged {
        animator: InstanceId,
        state: String,
        previous: String,
    },
    /// The Animator's `AnimationEvent`: its state machine's clip passed this
    /// event.
    Marker { animator: InstanceId, name: String },
    /// An Animation's `AnimationEvent`, from AutoPlay.
    AnimationMarker { animation: InstanceId, name: String },
    /// An Animation's `Completed`: AutoPlay reached the end of a
    /// clip it doesn't loop.
    AnimationCompleted { animation: InstanceId },
    /// An AnimationTrack's `KeyframeReached` (and its
    /// `GetMarkerReachedSignal(name)`): it passed this event.
    TrackMarker { track: InstanceId, name: String },
    /// An AnimationTrack's `Stopped`: it stopped and has faded out.
    TrackStopped { track: InstanceId },
}

impl AnimatorEvent {
    /// The Instance, event name and handler arguments to fire it with
    /// (`ScriptRuntime::fire_instance_event`).
    pub fn script_event(&self) -> (InstanceId, &'static str, Vec<String>) {
        match self {
            AnimatorEvent::StateChanged {
                animator,
                state,
                previous,
            } => (
                *animator,
                "StateChanged",
                vec![state.clone(), previous.clone()],
            ),
            AnimatorEvent::Marker { animator, name } => {
                (*animator, "AnimationEvent", vec![name.clone()])
            }
            AnimatorEvent::AnimationMarker { animation, name } => {
                (*animation, "AnimationEvent", vec![name.clone()])
            }
            AnimatorEvent::AnimationCompleted { animation } => {
                (*animation, "Completed", Vec::new())
            }
            AnimatorEvent::TrackMarker { track, name } => {
                (*track, "KeyframeReached", vec![name.clone()])
            }
            AnimatorEvent::TrackStopped { track } => (*track, "Stopped", Vec::new()),
        }
    }
}

/// How a thing's clips move this frame. A UI element's are `Reduced`
/// while the game UI setting reduced motion is on: a clip that doesn't
/// loop jumps to its end (firing its events, then Completed or Stopped)
/// and one that loops holds where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Full,
    Reduced,
}

/// Every animated thing's runner, and the poses they make.
#[derive(Default)]
pub struct Animators {
    running: HashMap<InstanceId, Running>,
    poses: Poses,
    /// This update's skeletal poses, by MeshPart, with the skeleton each is
    /// of: what the skinned MeshParts inside one follow ([`Self::follow`]).
    local: HashMap<InstanceId, (Arc<Rig>, axcenity_assets::Pose, Vec<glam::Vec3>)>,
    errors: Vec<String>,
    /// Errors already given, so each is reported once.
    reported: HashSet<String>,
    /// Files changed on disk since the last update ([`Animators::reload`]).
    changed: HashSet<String>,
    /// How foot placement finds the ground. Without one, feet stay where
    /// the animation has them.
    ground: Option<GroundProbe>,
    /// Seconds of updates so far, to time what the inspector lists.
    clock: f64,
    /// Where poses are worked out (unified Phase 93).
    threads: Threads,
    /// How long each thread spent posing in the last update.
    thread_times: ThreadTimes,
    /// Where the camera is, which faces with GazeMode Camera look at and
    /// facial LOD measures from, and which way it looks (a unit vector).
    viewer: Option<Vec3>,
    look: Option<Vec3>,
    /// The character the device's player moves (`set_own_character`).
    own: Option<InstanceId>,
    /// What faces cost in the last update (F7).
    face_stats: FaceStats,
    /// The resting head of each skinned model a face has looked at, in
    /// its file's space, by model key.
    heads: HashMap<u64, Option<Vec3>>,
    /// Which of a leader's blend shapes each of a follower's takes its
    /// weight from, by the two models' keys ([`same_shapes`]).
    shape_maps: HashMap<(u64, u64), Arc<[Option<usize>]>>,
    /// How each model wears each identity live (R2a, ADR-0041).
    identities: LiveIdentities,
    /// Motion Sets' databases, shared by every Animator that plays them
    /// on the same model (MM3, MM4).
    motion_sets: crate::motion_db::MotionDatabases,
    /// Poses given in place of what plays, by MeshPart ([`Self::hold`]).
    held: HashMap<InstanceId, axcenity_assets::Pose>,
    /// IKControls whose Target is in a Tool wait for
    /// [`Self::solve_held_ik`], after Tools are placed (E2).
    defer_held_ik: bool,
    /// This update's IKControls waiting for [`Self::solve_held_ik`].
    late: Vec<held_ik::LateIk>,
    /// Each model's body capsules, by model key and a second key, once
    /// asked for: the base body's under 0 ([`Self::body_capsules`]); for
    /// `arms_clear`, the body as it wears its identity and its clothes,
    /// under a key made of theirs ([`Self::dressed_capsules`]).
    body_shapes: std::sync::Mutex<BodyShapes>,
    /// Worn garments simulated as cloth (`ClothSimulation`, AP6).
    pub(crate) garments: crate::garment_cloth::Garments,
}

/// A pose to work out off the calling thread: everything it needs from
/// the World, read beforehand. Its state machine is the owner's in
/// `Animators::running`, which nothing changes while poses are made.
struct PoseJob {
    owner: InstanceId,
    model: Arc<Model>,
    rig: Arc<Rig>,
    parameters: BTreeMap<String, Parameter>,
    /// Each state machine layer's weight, in the file's order.
    layer_weights: Vec<f32>,
    /// What plays over the state machine and moves bones, in order.
    bone_layers: Vec<Layer>,
    /// Its face, over the body's pose.
    face: Option<FaceFrame>,
    /// Its body sliders, if any is set.
    shape: Option<BodyShape>,
    /// The identity it wears live, if any.
    live: Option<Arc<LiveIdentity>>,
    /// A pose given in place of the clips' ([`Animators::hold`]).
    held: Option<axcenity_assets::Pose>,
    /// Its walk's turn toward where it goes (`heading_turn`).
    turn: Option<crate::heading_turn::Turn>,
    /// Its upper arms and body capsules, to keep its hands out of its body,
    /// and how far each arm turned the frame before and may grow by now
    /// (`arms_clear`).
    arms: Option<([usize; 2], Arc<crate::body_capsules::BodyCapsules>)>,
    arms_eased: Option<([f32; 2], f32)>,
}

/// A face's layers this frame (shared with the frames that reuse them
/// at a lower LOD), and the profile matched to its model.
#[derive(Clone)]
struct FaceFrame {
    rig: Arc<FaceRig>,
    layers: Arc<FaceLayers>,
}

/// Where a face's LOD has got to: its level, the seconds since it was
/// last worked out, and the layers it made then.
#[derive(Default)]
struct FaceLodRun {
    level: FaceLod,
    waited: f64,
    last: Option<Arc<FaceLayers>>,
}

/// What faces cost in an update, for the Profiler (facial animation F7).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FaceStats {
    /// Faces at each level, in [`FaceLod::ALL`]'s order.
    pub faces: [usize; 4],
    /// Faces worked out this update; the rest reused their last layers.
    pub evaluated: usize,
    /// Controls that move something, over the faces shown.
    pub controls: usize,
    /// Time spent reading faces and moving them on, on the calling
    /// thread (composing them is part of posing).
    pub time: std::time::Duration,
}

impl FaceFrame {
    /// Composes the face over the body's `pose` (of `skeleton`), turns the
    /// eye and jaw bones in it, poses `model` and sets its blend shapes.
    /// The bones are turned in the `pose` the caller keeps, so a
    /// character's parts with those bones (eyes and teeth of their own,
    /// which follow that pose by bone name) look and open with the face.
    fn pose(
        &self,
        model: &Model,
        skeleton: &Rig,
        pose: &mut axcenity_assets::Pose,
        shape: &[glam::Vec3],
    ) -> Option<Posed> {
        // The face's life turns the body first (the breath, the head after
        // the eyes), so the eyes are aimed from where the head ends up.
        let procedural = &self.layers.procedural;
        self.rig
            .live(skeleton, pose, &procedural.life, &procedural.accent);
        let controls = self.layers.compose(&self.rig, Some(skeleton), Some(pose));
        self.rig.turn(pose, &controls);
        let mut posed = model.pose_shaped(pose, shape)?;
        self.set_shapes(model, &controls, &mut posed);
        Some(posed)
    }

    /// A model with blend shapes and no skeleton, posed for its face.
    fn shapes_only(&self, model: &Model) -> Posed {
        let controls = self.layers.compose(&self.rig, None, None);
        let mut posed = model.rest_posed();
        self.set_shapes(model, &controls, &mut posed);
        posed
    }

    fn set_shapes(&self, model: &Model, controls: &[f32], posed: &mut Posed) {
        let mut weights = Vec::with_capacity(model.morph_targets.len());
        self.rig.weights(model, controls, &mut weights);
        posed.set_morph_weights(&weights);
    }
}

/// Poses `model`'s skin for a finished `pose` of its skeleton `rig` (body
/// slider scales in `shape`, its face over it if it has one). Both ways a
/// pose is made, on the pose threads and with IK, feet or a ragdoll, end
/// here.
///
/// **The twist and helper bones' one call site (CO4, `twist.rs`):** they
/// are turned here, after everything that poses a bone and before the skin
/// is posed, in the `pose` the caller keeps, so a character's parts
/// (followers, which take that pose by bone name) get them too.
///
/// A live identity (`live`, R2a) is put on last: its shape weights over
/// the face's and the correctives', and its joint corrections. Its bone
/// changes were added to `pose` after the clips by the caller.
fn skinned(
    model: &Model,
    rig: &Rig,
    face: Option<&FaceFrame>,
    pose: &mut axcenity_assets::Pose,
    shape: &mut [glam::Vec3],
    live: Option<&LiveIdentity>,
) -> Option<Posed> {
    crate::twist::drive(rig, pose, shape);
    let mut posed = match face {
        Some(face) => face.pose(model, rig, pose, shape),
        None => model.pose_shaped(pose, shape),
    }?;
    // The pose-driven corrective shapes' one call site (CO5,
    // `correctives.rs`): leaned on for the finished pose, after the face's
    // own shapes are set.
    crate::correctives::drive(model, rig, pose, &mut posed);
    if let Some(live) = live {
        live.dress(&mut posed);
    }
    Some(posed)
}

/// [`skinned`] for a model without a face, for `twist.rs`'s test of the
/// call site.
#[cfg(test)]
pub(crate) fn skinned_for_test(
    model: &Model,
    rig: &Rig,
    pose: &mut axcenity_assets::Pose,
    shape: &mut [glam::Vec3],
) -> Option<Posed> {
    skinned(model, rig, None, pose, shape, None)
}

/// The profile a FaceControls was matched to its model with.
struct FaceRun {
    model_key: u64,
    /// Its `Profile` when it was matched.
    wanted: String,
    /// The project's profiles then; new ones (a file changed) match again.
    profiles: Arc<FaceProfiles>,
    rig: Option<Arc<FaceRig>>,
}

/// The weight a track blends in by: its `weight` moves to its target at
/// a steady rate over its fade, and the blend follows that eased in and
/// out (smoothstep from the weight the fade left to the one it's going
/// to), so a clip comes in and gives way without a sudden start or stop
/// (2026-12-29: a fighter's moves switched at a constant speed, and Paul
/// found them stiff). A fade begins wherever the weight was (`before`
/// this frame's step) when the target changed, also part way through
/// another.
fn eased_weight(
    fades: &mut HashMap<InstanceId, (f64, f64)>,
    track: InstanceId,
    (before, weight): (f64, f64),
    target: f64,
) -> f32 {
    let weight = weight.clamp(0.0, 1.0);
    let target = target.clamp(0.0, 1.0);
    if (weight - target).abs() < 1e-9 {
        fades.remove(&track);
        return weight as f32;
    }
    let before = before.clamp(0.0, 1.0);
    let &mut (to, from) = fades
        .entry(track)
        .and_modify(|fade| {
            if (fade.0 - target).abs() > 1e-9 {
                *fade = (target, before);
            }
        })
        .or_insert((target, before));
    let span = to - from;
    if span.abs() < 1e-9 {
        return weight as f32;
    }
    let u = ((weight - from) / span).clamp(0.0, 1.0);
    (from + span * u * u * (3.0 - 2.0 * u)) as f32
}

/// One animated thing being played.
#[derive(Default)]
struct Running {
    /// The skeleton's model it was made for; a new one binds clips again.
    model_key: Option<u64>,
    machine: Option<RunningMachine>,
    /// Clips by path, bound for this thing (`None`: it couldn't be read).
    clips: HashMap<String, Option<Arc<Clip>>>,
    applied: Applied,
    /// Its AutoPlay Animations have been started.
    started: bool,
    /// Where each track and Animation was after the last frame, in seconds,
    /// so a script's seek doesn't fire the events it jumps over.
    seen: HashMap<InstanceId, f64>,
    /// Each fading track's fade: the weight it's going to and the one it
    /// left, so the blend eases in and out of it (`eased_weight`).
    fades: HashMap<InstanceId, (f64, f64)>,
    ragdoll: RagdollRun,
    /// Each IKControl's progress.
    ik: HashMap<InstanceId, ik_control::Run>,
    /// The progress of each IKControl solved after Tools are placed.
    late_ik: HashMap<InstanceId, ik_control::Run>,
    /// The hold of the Tool its character holds (E1).
    hold: hold::HoldRun,
    /// The hips and legs (below the lowest spine bone), for the model they
    /// were found on: what a track's `LowerBodyWeight` weighs.
    lower_body: Option<(u64, Arc<[bool]>)>,
    /// Its Animator at the last update, for the inspector.
    animator: Option<InstanceId>,
    /// What it played over the state machine at the last update.
    layers: Vec<Layer>,
    /// What it fired lately, newest last ([`inspect::RECENT`] at most).
    recent: std::collections::VecDeque<inspect::Fired>,
    /// The skeleton's legs (found again for a new model), if it has them.
    legs: Option<Legs>,
    feet: feet::Run,
    /// The skeleton's hands and feet, kept on top of the floor while it
    /// slides (`floor.rs`).
    floor_bones: Option<crate::floor::FloorBones>,
    floor: crate::floor::Run,
    /// The skeleton's spine, neck and head for looking around (found
    /// again for a new model), and what it looks at.
    look_bones: Option<crate::look_around::LookBones>,
    look: crate::look_around::Run,
    /// The skeleton's arms for `HandPlacement`, and where the hands are.
    hand_bones: Option<crate::hands::HandBones>,
    hands: crate::hands::Run,
    /// The skeleton's legs for hanging loose from a ledge, and their swing.
    hang_legs_bones: Option<crate::hang_legs::LegBones>,
    hang_legs: crate::hang_legs::Run,
    /// The skeleton's spine for `BodyLean` (found again for a new model).
    lean_bones: Option<crate::lean::LeanBones>,
    lean: crate::lean::Run,
    /// The skeleton's upper arms (left, right), for hands that hang clear
    /// of the body (`arms_clear`; found again for a new model), and how
    /// far the pass turned each the frame it last posed them (`None`
    /// before it first has: the first pose isn't eased).
    arms: Option<[usize; 2]>,
    arms_turned: Option<[f32; 2]>,
    face: Option<FaceRun>,
    /// Its face's blinks, darts and gaze, carried from frame to frame.
    face_motion: Option<FaceMotion>,
    /// Its face answering the body in play (FaceControls `Reactions`).
    face_react: crate::face_react::Reactions,
    face_lod: FaceLodRun,
    /// The simulated character its predicted path follows (MM2), while
    /// its Animator has an intent.
    trajectory: Option<crate::trajectory::Simulated>,
    /// Its walk's turn toward where it goes (`heading_turn`).
    heading: crate::heading_turn::Turning,
}

/// Where a thing's Ragdoll has got to.
#[derive(Default)]
struct RagdollRun {
    /// It was on at the last update.
    on: bool,
    /// The pose physics gave it last, blended from as it lets go.
    held: Option<axcenity_assets::Pose>,
    /// Seconds since it was turned off.
    since: f64,
    /// Where its first body was at the last update, while it's on: the
    /// MeshPart follows it across the ground.
    root_at: Option<Vec3>,
    /// Where it's flinching from `Hit`s while it's off (`hit_reaction.rs`).
    flinch: crate::hit_reaction::Flinch,
    /// Whether it lay face down at the last update while it was on, so it
    /// gets up with `GetUpFaceDownState`.
    face_down: bool,
    /// The joints a powered ragdoll (`Strength`) is driving, with their own
    /// stiffness and damping to put back.
    undriven: std::collections::HashMap<InstanceId, ragdoll::Undriven>,
}

/// An Animator's state machine and where it is in it.
struct RunningMachine {
    /// The `StateMachine` it was made for; a change starts it again.
    path: String,
    compiled: Arc<Compiled>,
    machine: Machine,
    /// Where each of its layers is, in the file's order.
    layers: Vec<Machine>,
    /// How far root motion moved it at the last update (in the rig's space).
    motion: RootMotion,
    /// How fast its character went across the ground at the last update,
    /// units a second (from its movement record), to tell how quickly it
    /// slows.
    speed: Option<f32>,
    /// The braking steps of each stop it has played (`steps::Brakes`).
    brakes: HashMap<usize, Option<Arc<crate::steps::Brakes>>>,
    /// Whether a held stride (`AnimatorState::stride_hold`) has got to its
    /// foot out ahead and plays on slowly from there.
    stride_held: bool,
}

/// Something playing over the state machine this frame.
#[derive(Clone)]
struct Layer {
    /// The Animation or AnimationTrack playing it, and its clip's path.
    source: InstanceId,
    path: String,
    clip: Arc<Clip>,
    /// Phase in the clip (0 to 1, or more for a loop's later passes).
    phase: f64,
    weight: f32,
    order: u64,
    /// The bones it may move (a Tool's hold: `hold.rs`); `None`: every
    /// bone its clip moves.
    mask: Option<Arc<[bool]>>,
    /// Bones that take their own weight in place of `weight` (a Tool's
    /// hold: the fingers, which blend faster than the arms; a track's
    /// `LowerBodyWeight`: the hips and legs).
    fingers: Option<(Arc<[bool]>, f32)>,
}

/// The most of the hips and legs any of `layers` takes (0 to 1): a layer
/// moving every bone takes its weight, one with a `LowerBodyWeight` that
/// share of it, and one held to some bones (a Tool's hold) none.
fn legs_taken(layers: &[Layer]) -> f32 {
    layers
        .iter()
        .filter(|layer| layer.mask.is_none())
        .map(|layer| {
            layer
                .fingers
                .as_ref()
                .map_or(layer.weight, |(_, legs)| *legs)
        })
        .fold(0.0, f32::max)
        .clamp(0.0, 1.0)
}

/// What an animated thing has: its Animator (the first, if several), and
/// the Animations under it or under that Animator.
#[derive(Default)]
struct Parts {
    animator: Option<InstanceId>,
    animations: Vec<InstanceId>,
    ragdoll: Option<InstanceId>,
    ik: Vec<InstanceId>,
    face: Option<InstanceId>,
}

impl Animators {
    pub fn new() -> Self {
        Self::default()
    }

    /// Animators that work out poses on `threads` threads of their own (1:
    /// the calling thread), for tests and benchmarks; [`Animators::new`]
    /// shares one pool (see `threads.rs`).
    pub fn with_threads(threads: usize) -> Self {
        Self {
            threads: Threads::of(threads),
            ..Self::default()
        }
    }

    /// How long each thread spent working out poses in the last
    /// [`Animators::update`], by the thread's name (`main` is the calling
    /// thread), for the Profiler.
    pub fn thread_times(&self) -> &ThreadTimes {
        &self.thread_times
    }

    /// One whose characters can plant their feet (`FootPlacement`), finding
    /// the ground with `probe`.
    pub fn with_ground(probe: GroundProbe) -> Self {
        Self {
            ground: Some(probe),
            ..Self::default()
        }
    }

    /// Where the camera is in the world (the viewer) and which way it
    /// looks: faces with GazeMode Camera look at it, and facial LOD is
    /// measured from it (out of view or far off, a face costs less). Hosts
    /// set it before each update; `None` (a dedicated server) leaves those
    /// faces looking ahead and whole.
    pub fn set_viewer(
        &mut self,
        at: Option<axcenity_core::Vector3>,
        look: Option<axcenity_core::Vector3>,
    ) {
        self.viewer = at.map(crate::ragdoll::to_vec3);
        self.look = look
            .map(crate::ragdoll::to_vec3)
            .map(Vec3::normalize_or_zero)
            .filter(|look| *look != Vec3::ZERO);
    }

    /// Makes garments' cloth off the frame, each drawn skinned until it's
    /// made (a frame or three), rather than in the update that first
    /// wants it: hosts drawing frames turn it on, so a character's
    /// clothes coming in reach don't stall one ([`crate::garment_cloth`]).
    pub fn set_cloth_made_in_background(&mut self, background: bool) {
        self.garments.set_background(background);
    }

    /// The character (Model or part) the device's player moves, if any:
    /// with its controller's LookAround on it looks where the camera looks
    /// (`look_around.rs`). Hosts set it before each update.
    pub fn set_own_character(&mut self, character: Option<InstanceId>) {
        self.own = character;
    }

    /// What faces cost in the last [`update`](Self::update), for the
    /// Profiler.
    pub fn face_stats(&self) -> FaceStats {
        self.face_stats
    }

    /// Asks the foot on `side` of the character skinned to `part` (its
    /// MeshPart) to step now, with FootPlacement on: a foot held where it was
    /// put down steps across to where the animation has it, skimming the
    /// floor, instead of waiting until the body carries it too far (a
    /// punch's step-in, say). The other foot waits for it to land before it
    /// steps itself. A foot that isn't held, or a character with no feet
    /// placed, ignores it. It's used by the next [`update`](Self::update).
    pub fn step_foot(&mut self, part: InstanceId, side: crate::ragdoll::Side) {
        if let Some(running) = self.running.get_mut(&part) {
            running.feet.step_foot(side);
        }
    }

    /// The face controls `owner`'s face showed at the last
    /// [`update`](Self::update), every layer composed (tests).
    #[cfg(test)]
    pub(crate) fn shown_face(&self, owner: InstanceId) -> Option<Vec<f32>> {
        let running = self.running.get(&owner)?;
        let rig = running.face.as_ref()?.rig.clone()?;
        let layers = running.face_lod.last.as_ref()?;
        Some(layers.compose(&rig, None, None))
    }

    /// The posed models, by MeshPart, after the last [`update`](Self::update).
    pub fn poses(&self) -> &Poses {
        &self.poses
    }

    /// The body of the skinned MeshPart `part` as capsules in the world,
    /// where the last [`update`](Self::update) posed it
    /// ([`crate::body_capsules`]): what cloth collides with. `None` if it
    /// wasn't posed, its model isn't loaded, or it has no humanoid
    /// skeleton. The capsules are worked out once per model.
    pub fn body_capsules(
        &self,
        world: &World,
        assets: &Assets,
        part: InstanceId,
    ) -> Option<Vec<crate::body_capsules::Capsule>> {
        let posed = self.poses.get(&part)?;
        let model = mesh_model(world, assets, part)?;
        if model.key() != posed.model_key {
            return None;
        }
        let shape = {
            let mut shapes = self.body_shapes.lock().unwrap_or_else(|e| e.into_inner());
            shapes
                .entry((model.key(), 0))
                .or_insert_with(|| crate::body_capsules::BodyCapsules::of(&model).map(Arc::new))
                .clone()?
        };
        let rig = model.rig.as_deref()?;
        let place = ragdoll::placement(world, part, rig)?;
        let unfit = rig.fit.inverse();
        let places: Vec<Vec3> = posed
            .bones()
            .iter()
            .map(|bone| unfit.transform_point3(bone.position))
            .collect();
        Some(shape.place(&places, place))
    }

    /// `part`'s posed skin, for a garment worn on it to hang off.
    fn body_skin(
        &self,
        world: &World,
        assets: &Assets,
        part: InstanceId,
    ) -> Option<crate::garment_cloth::Skin> {
        let posed = self.poses.get(&part)?.clone();
        let model = mesh_model(world, assets, part)?;
        if model.key() != posed.model_key {
            return None;
        }
        let place = ragdoll::placement_with(world, part, glam::Mat4::IDENTITY)?;
        // A body hiding the skin under its clothes: the same body whole,
        // for the ties to find the skin under the cloth.
        let whole = world
            .get(part)
            .and_then(|instance| instance.property("MeshId").and_then(Value::as_str))
            .and_then(|mesh_id| match axcenity_assets::split_hidden(mesh_id) {
                (base, Some(_)) => match assets.model_slot(base) {
                    Slot::Ready(whole) => Some(whole),
                    _ => None,
                },
                _ => None,
            });
        Some(crate::garment_cloth::Skin {
            model,
            posed,
            place,
            whole,
        })
    }

    /// Problems since the last call, one line each ("The Animator
    /// `Workspace.Hero.Animator` …"), each given once.
    pub fn take_errors(&mut self) -> Vec<String> {
        std::mem::take(&mut self.errors)
    }

    /// Forgets everything, so the next update starts each Animator from its
    /// default state with its files read again.
    pub fn clear(&mut self) {
        self.running.clear();
        self.poses.clear();
        self.reported.clear();
        self.changed.clear();
        self.shape_maps.clear();
        self.identities.clear();
    }

    /// Poses the skinned MeshPart `part` with `pose` (one transform per
    /// bone of its rig, as clips' `Bone` keys give them) in place of what
    /// its Animator plays, from the next update, or goes back to that
    /// with `None`. Everything after the clips still goes on (its
    /// identity, body sliders, twist bones, its face) and the parts inside
    /// it follow, so an editor's preview shows a pose as Play would. The
    /// MeshPart needs an Animator.
    pub fn hold(&mut self, part: InstanceId, pose: Option<axcenity_assets::Pose>) {
        match pose {
            Some(pose) => {
                self.held.insert(part, pose);
            }
            None => {
                self.held.remove(&part);
            }
        }
    }

    /// Plays the new version of the clip, state machine or model file at
    /// `path` from the next update, after it changed on disk (other files
    /// are ignored). Each Animator using it stays in the state it was in,
    /// matched by name, at the same point in it. A clip or state machine
    /// that can't be read any more keeps its last good version, and that's
    /// reported once. True if a clip or state machine playing now uses it.
    pub fn reload(&mut self, path: &str) -> bool {
        let file = path.split('#').next().unwrap_or(path);
        if path.ends_with(CLIP_EXTENSION)
            || path.ends_with(STATE_MACHINE_EXTENSION)
            || rebinds_everything(file)
        {
            self.changed.insert(file.to_owned());
        }
        self.plays(file)
    }

    /// True if a clip or state machine playing now is the file at `path`.
    fn plays(&self, path: &str) -> bool {
        self.running.values().any(|running| {
            running.clips.contains_key(path)
                || running
                    .machine
                    .as_ref()
                    .is_some_and(|machine| machine.uses(|used| used == path))
        })
    }

    /// The changed files something plays that can be read now. Those that
    /// can't are reported and left out, so what uses them keeps its last
    /// good version.
    fn readable_changes(&mut self, assets: &Assets) -> HashSet<String> {
        let mut changed = std::mem::take(&mut self.changed);
        changed.retain(|path| {
            if !rebinds_everything(path) && !self.plays(path) {
                return false;
            }
            let problem = if path.ends_with(CLIP_EXTENSION) {
                load_clip(assets, path).err()
            } else if path.ends_with(STATE_MACHINE_EXTENSION) {
                read_state_machine(assets, path).err()
            } else {
                None
            };
            if let Some(problem) = &problem {
                self.errors.push(format!(
                    "Could not reload `{path}`: {problem}. The last good version stays."
                ));
            }
            problem.is_none()
        });
        changed
    }

    /// Places the sockets and accessories of every posed character again,
    /// from this frame's poses. The host calls it after scripts heard
    /// [`update`](Self::update)'s events: a handler that hangs a part on a
    /// socket (a magazine taken into the hand at a clip's event) then has
    /// it there in the frame that fired the event, not the next one
    /// (weapons POC E3 re-test: 99.6 mm off on the grab frame).
    pub fn place_sockets(&self, world: &mut World) {
        sockets::place_sockets(world, &self.local);
    }

    /// Moves everything animated in the Workspace on by `dt` seconds of
    /// game time (0 just applies it), posing skeletons and setting keyed
    /// properties. Fills in the state machine's parameters an Animator
    /// doesn't have yet, starts the states scripts asked for
    /// (`animator:Play`), the AutoPlay Animations the first time, and keeps
    /// `CurrentState` and each track's `TimePosition` up to date. Returns
    /// what scripts should hear about, in order.
    pub fn update(&mut self, world: &mut World, assets: &Assets, dt: f64) -> Vec<AnimatorEvent> {
        self.local.clear();
        self.late.clear();
        self.identities.next_frame();
        let mut owners: Vec<(InstanceId, Parts)> = Vec::new();
        let animated = world.all_below(world.workspace(), |class| {
            matches!(
                class,
                ClassName::Animator
                    | ClassName::Animation
                    | ClassName::Ragdoll
                    | ClassName::IKControl
                    | ClassName::FaceControls
            )
        });
        for id in animated {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let class = instance.class();
            let Some(mut owner) = instance.parent() else {
                continue;
            };
            // An Animation or IKControl under an Animator animates the
            // Animator's parent.
            if matches!(class, ClassName::Animation | ClassName::IKControl)
                && world
                    .get(owner)
                    .is_some_and(|parent| parent.class() == ClassName::Animator)
            {
                match world.get(owner).and_then(|parent| parent.parent()) {
                    Some(above) => owner = above,
                    None => continue,
                }
            }
            let index = match owners.iter().position(|(o, _)| *o == owner) {
                Some(index) => index,
                None => {
                    owners.push((owner, Parts::default()));
                    owners.len() - 1
                }
            };
            let parts = &mut owners[index].1;
            match class {
                ClassName::Animator => {
                    parts.animator.get_or_insert(id);
                }
                ClassName::Ragdoll => {
                    parts.ragdoll.get_or_insert(id);
                }
                ClassName::IKControl => parts.ik.push(id),
                ClassName::FaceControls => {
                    parts.face.get_or_insert(id);
                }
                _ => parts.animations.push(id),
            }
        }
        self.face_stats = FaceStats::default();
        let alive: HashSet<InstanceId> = owners.iter().map(|(owner, _)| *owner).collect();
        self.running.retain(|owner, _| alive.contains(owner));
        let changed = self.readable_changes(assets);

        self.clock += dt;
        let mut events = Vec::new();
        let mut posed = HashSet::new();
        let mut jobs = Vec::new();
        let mut parts_timed = SlowParts::new();
        for (owner, parts) in owners {
            let fired = events.len();
            let posed_one = self.update_one(
                world,
                assets,
                owner,
                &parts,
                &changed,
                dt,
                &mut events,
                &mut jobs,
            );
            if posed_one {
                posed.insert(owner);
            }
            if let Some(running) = self.running.get_mut(&owner) {
                inspect::remember(world, running, &events[fired..], self.clock);
            }
        }
        parts_timed.lap("each animator (states, faces, IK)");
        // The poses that need nothing more from the World, across threads.
        let running = &self.running;
        let (made, times) = self.threads.map(&jobs, |job| {
            let machine = running
                .get(&job.owner)
                .and_then(|running| running.machine.as_ref());
            let mut pose = match &job.held {
                Some(held) => fitted(held, &job.rig),
                None => pose_of(
                    machine,
                    &job.rig,
                    &job.parameters,
                    &job.layer_weights,
                    &job.bone_layers,
                ),
            };
            // A character's identity moves its bones after the clips, so
            // every clip plays on every character: a baked one's (a
            // derived model) or one worn live.
            job.model.settle(&mut pose);
            if let Some(live) = &job.live {
                live.settle(&mut pose);
            }
            let mut shape = match &job.shape {
                Some(shape) => shape.apply(&job.rig, &mut pose),
                None => Vec::new(),
            };
            if let Some(turn) = &job.turn {
                crate::heading_turn::apply(&job.rig, &mut pose, turn);
            }
            let turned = job.arms.as_ref().map(|(arms, capsules)| {
                crate::arms_clear::keep_clear(&job.rig, capsules, &mut pose, *arms, job.arms_eased)
            });
            let posed = skinned(
                &job.model,
                &job.rig,
                job.face.as_ref(),
                &mut pose,
                &mut shape,
                job.live.as_deref(),
            );
            (pose, shape, posed, turned)
        });
        self.thread_times = times;
        parts_timed.lap("poses across threads");
        for (job, (local, shape, pose, turned)) in jobs.iter().zip(made) {
            if let Some(running) = self.running.get_mut(&job.owner) {
                running.arms_turned = turned;
            }
            match pose {
                Some(pose) => {
                    self.poses.insert(job.owner, Arc::new(pose));
                    self.local
                        .insert(job.owner, (Arc::clone(&job.rig), local, shape));
                }
                None => {
                    posed.remove(&job.owner);
                }
            }
        }
        let leaders = self.local.keys().copied().collect();
        self.follow(world, assets, leaders, &mut posed);
        sockets::place_sockets(world, &self.local);
        // A MeshPart nothing poses any more goes back to its still model.
        self.poses.retain(|part, _| posed.contains(part));
        parts_timed.lap("followers and sockets");
        self.simulate_garments(world, assets, dt);
        parts_timed.lap("garment cloth");
        events
    }

    /// Steps each posed garment with an enabled ClothSimulation inside
    /// ([`crate::garment_cloth`]), after everything is posed.
    fn simulate_garments(&mut self, world: &mut World, assets: &Assets, dt: f64) {
        use crate::garment_cloth::{GarmentSettings, Garments, MOST_GARMENTS, Worn, near};
        let mut wanted = Vec::new();
        for (simulation, garment, body) in Garments::wanted(world) {
            let Some(settings) = world.get(simulation).map(GarmentSettings::of) else {
                continue;
            };
            if !settings.enabled {
                continue;
            }
            let (Some(posed), Some(model)) = (
                self.poses.get(&garment).cloned(),
                mesh_model(world, assets, garment),
            ) else {
                continue;
            };
            if model.key() != posed.model_key {
                continue;
            }
            let Some(place) = ragdoll::placement_with(world, garment, glam::Mat4::IDENTITY) else {
                continue;
            };
            // Far from the viewer it's drawn skinned; nearer ones first.
            let simulated = self.garments.simulates(garment);
            let distance = match self.viewer {
                Some(viewer) => place.w_axis.truncate().distance(viewer),
                None => 0.0,
            };
            if !near(distance, simulated) {
                continue;
            }
            // One already simulated keeps its place a little longer.
            let rank = if simulated { distance * 0.9 } else { distance };
            wanted.push((rank, distance, garment, body, settings, posed, model, place));
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        wanted.truncate(MOST_GARMENTS);
        let mut worn = Vec::with_capacity(wanted.len());
        for (_, distance, garment, body, settings, posed, model, place) in wanted {
            // Cheap to hand over: its corners are read only when the
            // garment starts simulating.
            let skin = self.body_skin(world, assets, body);
            let shape = BodyShape::read(world, body);
            let on = body;
            let order = world
                .get(garment)
                .and_then(|g| g.attribute(crate::garment_layers::WEARING_ORDER))
                .and_then(Value::as_number)
                .map(|n| n as f32);
            let body = self.body_capsules(world, assets, body).unwrap_or_default();
            worn.push(Worn {
                garment,
                settings,
                model,
                posed,
                place,
                body,
                skin,
                tie: crate::garment_cloth::tie_for(distance),
                shape,
                on,
                order,
            });
        }
        self.garments.step(world, worn, dt);
    }

    /// The capsules of `owner`'s body as it is now: its model wearing its
    /// identity `worn`, with the clothes it wears over it (its skinned
    /// MeshParts made on its skeleton, each as it wears its own identity),
    /// for `arms_clear`. Worked out once for each such outfit, then looked
    /// up.
    fn dressed_capsules(
        &mut self,
        world: &World,
        assets: &Assets,
        owner: InstanceId,
        model: &Arc<Model>,
        worn: Option<&axcenity_assets::LiveIdentity>,
    ) -> Option<Arc<crate::body_capsules::BodyCapsules>> {
        let rig = model.rig.as_deref()?;
        let children = world
            .get(owner)
            .map(|instance| instance.children().to_vec())
            .unwrap_or_default();
        let mut clothes: Vec<(Arc<Model>, Option<Arc<axcenity_assets::LiveIdentity>>)> = Vec::new();
        // FNV-1a over the body's identity and each garment's model and
        // identity: the same outfit, the same key.
        let mut key: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |value: u64| {
            for byte in value.to_le_bytes() {
                key = (key ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(worn
            .and(crate::live_identity::identity_key(world, owner))
            .unwrap_or(0));
        for child in children {
            let Some(garment) = mesh_model(world, assets, child) else {
                continue;
            };
            let Some(own) = garment.rig.as_deref() else {
                continue;
            };
            if !own.bones.iter().any(|bone| rig.bone(&bone.name).is_some()) {
                continue;
            }
            let live = self.identities.of(world, assets, child, &garment);
            mix(garment.key());
            mix(live
                .as_ref()
                .and(crate::live_identity::identity_key(world, child))
                .unwrap_or(0));
            clothes.push((garment, live));
        }
        // 0 is the base body's ([`Self::body_capsules`]).
        let key = key.max(1);
        let mut shapes = self.body_shapes.lock().unwrap_or_else(|e| e.into_inner());
        // Outfits come and go (a slider dragged in Character Studio makes
        // one per step): don't keep them for ever.
        if shapes.len() > 256 {
            shapes.retain(|(_, outfit), _| *outfit == 0);
        }
        shapes
            .entry((model.key(), key))
            .or_insert_with(|| {
                let clothes: Vec<(&Model, Option<&axcenity_assets::LiveIdentity>)> = clothes
                    .iter()
                    .map(|(garment, live)| (garment.as_ref(), live.as_deref()))
                    .collect();
                crate::body_capsules::BodyCapsules::of_dressed(model, worn, &clothes).map(Arc::new)
            })
            .clone()
    }

    /// Poses each skinned MeshPart directly inside a posed one, that
    /// nothing animates itself and that has at least one of its bones, as
    /// its parent is posed: each of its bones
    /// takes the parent's bone of the same name, the rest stay at rest. So
    /// a character's parts (hair, a jacket) made on its skeleton move with
    /// it from one Animator (default humanoid HD4). Followers lead their
    /// own skinned children in turn. A follower is kept where its parent's
    /// skeleton puts it ([`place_follower`]), so changing its `MeshId` to
    /// another part of the same skeleton is all a swap takes. Each of a
    /// follower's blend shapes takes the weight of its leader's shape of
    /// the same name (brows and lashes blink with the face); shapes the
    /// leader hasn't got keep the follower's own weight.
    fn follow(
        &mut self,
        world: &mut World,
        assets: &Assets,
        mut leaders: Vec<InstanceId>,
        posed: &mut HashSet<InstanceId>,
    ) {
        // Derived models come and go (a slider dragged in Character
        // Studio makes one per step): don't keep their maps for ever.
        if self.shape_maps.len() > 512 {
            self.shape_maps.clear();
        }
        while let Some(leader) = leaders.pop() {
            let Some((rig, pose, shape)) = self.local.get(&leader).cloned() else {
                continue;
            };
            // The leader's shapes, if it has any, as it's posed now.
            let leading = mesh_model(world, assets, leader)
                .filter(|model| !model.morph_targets.is_empty())
                .zip(self.poses.get(&leader).cloned())
                .filter(|(model, posed)| posed.model_key == model.key());
            let children = world
                .get(leader)
                .map(|instance| instance.children().to_vec())
                .unwrap_or_default();
            for child in children {
                if self.running.contains_key(&child) || posed.contains(&child) {
                    continue;
                }
                let Some(model) = mesh_model(world, assets, child) else {
                    continue;
                };
                let Some(own) = model.rig.clone() else {
                    continue;
                };
                // A skinned part that shares no bone with its leader (a held
                // pistol with its own slide and magazine bones) wasn't made
                // on its skeleton: it isn't worn, so it's left as it is
                // rather than fitted into the leader's file space.
                if !own.bones.iter().any(|bone| rig.bone(&bone.name).is_some()) {
                    continue;
                }
                place_follower(world, leader, &rig, child, &own);
                let follows: axcenity_assets::Pose = own
                    .bones
                    .iter()
                    .map(|bone| {
                        rig.bone(&bone.name)
                            .and_then(|index| pose.get(index).copied())
                            .unwrap_or(bone.rest)
                    })
                    .collect();
                // The leader's body sliders, bone by bone.
                let follows_shape: Vec<glam::Vec3> = if shape.is_empty() {
                    Vec::new()
                } else {
                    own.bones
                        .iter()
                        .map(|bone| {
                            rig.bone(&bone.name)
                                .and_then(|index| shape.get(index).copied())
                                .unwrap_or(glam::Vec3::ONE)
                        })
                        .collect()
                };
                let Some(mut made) = model.pose_shaped(&follows, &follows_shape) else {
                    continue;
                };
                // Its own live identity (the body's, plus an item's own
                // parameters), put on after its leader's shapes.
                let live = self.identities.of(world, assets, child, &model);
                if let Some((leader_model, leader_posed)) = &leading
                    && !model.morph_targets.is_empty()
                {
                    let same = self
                        .shape_maps
                        .entry((leader_model.key(), model.key()))
                        .or_insert_with(|| same_shapes(leader_model, &model));
                    if same.iter().any(Option::is_some) {
                        let leads = leader_posed.morph_weights();
                        let weights: Vec<f32> = made
                            .morph_weights()
                            .iter()
                            .zip(same.iter())
                            .map(|(own, from)| {
                                from.and_then(|index| leads.get(index).copied())
                                    .unwrap_or(*own)
                            })
                            .collect();
                        if weights != made.morph_weights() {
                            made.set_morph_weights(&weights);
                        }
                    }
                }
                // Its own corrective shapes (the default shirt's back pulled
                // taut as the chest bends), which its leader hasn't got.
                crate::correctives::drive_own(&model, &own, &follows, &mut made);
                if let Some(live) = &live {
                    live.dress(&mut made);
                }
                self.poses.insert(child, Arc::new(made));
                posed.insert(child);
                self.local.insert(child, (own, follows, follows_shape));
                leaders.push(child);
            }
        }
    }

    /// Plays one animated thing, binding again what uses the `changed`
    /// files. Returns true if it posed a skeleton.
    #[allow(clippy::too_many_arguments)]
    fn update_one(
        &mut self,
        world: &mut World,
        assets: &Assets,
        owner: InstanceId,
        parts: &Parts,
        changed: &HashSet<String>,
        dt: f64,
        events: &mut Vec<AnimatorEvent>,
        jobs: &mut Vec<PoseJob>,
    ) -> bool {
        let mesh = mesh_model(world, assets, owner);
        let model = mesh.clone().filter(|model| model.rig.is_some());
        let rig = model.as_ref().and_then(|model| model.rig.clone());
        let model_key = model.as_ref().map(|model| model.key());
        let (enabled, speed) = parts.animator.map_or((true, 1.0), |id| settings(world, id));
        // The game's time, for the ragdoll, which the Animator's speed
        // doesn't change.
        let game_dt = dt;
        let dt = if enabled { dt * speed } else { 0.0 };
        // Reduced motion: a UI element's clips don't move (see `Motion`).
        let motion = if world.ui_settings().reduced_motion
            && world.get(owner).is_some_and(|thing| thing.class().is_gui())
        {
            Motion::Reduced
        } else {
            Motion::Full
        };

        let mut running = self.running.remove(&owner).unwrap_or_default();
        // A machine made again (for a new model or changed files) goes on
        // from the state it was in.
        let mut was_in = None;
        if running.model_key != model_key {
            running.model_key = model_key;
            running.clips.clear();
            running.legs = rig.as_deref().and_then(Legs::find);
            running.feet = feet::Run::default();
            running.floor_bones = rig.as_deref().and_then(crate::floor::FloorBones::find);
            running.floor = crate::floor::Run::default();
            running.look_bones = rig.as_deref().and_then(crate::look_around::LookBones::find);
            running.hand_bones = rig.as_deref().and_then(crate::hands::HandBones::find);
            running.hands = crate::hands::Run::default();
            running.hang_legs_bones = rig.as_deref().and_then(crate::hang_legs::LegBones::find);
            running.hang_legs = crate::hang_legs::Run::default();
            running.lean_bones = rig.as_deref().and_then(crate::lean::LeanBones::find);
            running.lean = crate::lean::Run::default();
            running.arms = rig.as_deref().and_then(|rig| {
                let map = HumanoidMap::detect(&rig.bones);
                Some([
                    map.get(HumanBone::LeftUpperArm)?,
                    map.get(HumanBone::RightUpperArm)?,
                ])
            });
            was_in = running.machine.take().map(RunningMachine::where_it_is);
        }
        if !changed.is_empty() {
            // A changed model file has new takes for its linked clips; a
            // changed rig definition can change how any take retargets.
            let models = changed.iter().any(|path| rebinds_everything(path));
            if models {
                running.clips.clear();
            } else {
                running.clips.retain(|path, _| !changed.contains(path));
            }
            let stale = running
                .machine
                .as_ref()
                .is_some_and(|machine| models || machine.uses(|used| changed.contains(used)));
            if stale {
                was_in = running.machine.take().map(RunningMachine::where_it_is);
            }
        }

        // A ragdoll just turned off gets up with its `GetUpState`.
        if let (Some(ragdoll), Some(animator)) = (parts.ragdoll, parts.animator)
            && running.ragdoll.on
            && !is_on(world, ragdoll)
        {
            let state_of = |name| {
                world
                    .get(ragdoll)
                    .and_then(|r| r.property(name))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            // Face down, it gets up the face-down way if it has one.
            let face_down = state_of("GetUpFaceDownState");
            let state = if running.ragdoll.face_down && !face_down.is_empty() {
                face_down
            } else {
                state_of("GetUpState")
            };
            if !state.is_empty()
                && let Some(live) = world.animator_mut(animator)
            {
                live.play = Some(PlayRequest {
                    state,
                    blend: Some(0.0),
                });
            }
        }

        // 1. The state machine.
        let machine_path = parts
            .animator
            .and_then(|id| world.get(id))
            .and_then(|animator| animator.property("StateMachine"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if machine_path.is_empty() {
            running.machine = None;
        } else if running
            .machine
            .as_ref()
            .is_none_or(|machine| machine.path != machine_path)
        {
            let animator = parts
                .animator
                .expect("a state machine comes from an Animator");
            running.machine = self
                .compile(
                    world,
                    assets,
                    animator,
                    &machine_path,
                    rig.as_deref(),
                    model_key,
                )
                .map(|compiled| {
                    let mut machine = Machine::new(&compiled);
                    if let Some((path, state, phase)) = was_in
                        && path == machine_path
                        && let Some(state) = compiled.state_index(&state)
                    {
                        machine.current = Playing { state, phase };
                    }
                    RunningMachine {
                        path: machine_path.clone(),
                        machine,
                        layers: compiled
                            .layers()
                            .iter()
                            .map(|layer| Machine::new(&layer.machine))
                            .collect(),
                        compiled,
                        motion: RootMotion::default(),
                        speed: None,
                        brakes: HashMap::new(),
                        stride_held: false,
                    }
                });
        }
        // 0. The predicted path, which the state machine may match.
        if let Some(animator) = parts.animator {
            predict_path(world, owner, animator, &mut running.trajectory, game_dt);
            if let (Some(machine), Some(rig)) = (&mut running.machine, rig.as_deref()) {
                machine.machine.desired = desired(world, owner, animator, rig);
            }
        }
        // Shorter, quicker steps going sideways (`heading_turn`).
        let quicker = running.heading.quicker();
        if let (Some(animator), Some(machine)) = (parts.animator, &mut running.machine) {
            self.run_machine(
                world,
                owner,
                animator,
                machine,
                rig.as_deref(),
                (dt, quicker),
                enabled,
                events,
            );
        }
        if let Some(animator) = parts.animator {
            let path = running
                .machine
                .as_ref()
                .zip(rig.as_deref())
                .and_then(|(machine, rig)| matched_path(world, owner, animator, machine, rig));
            if let Some(state) = world.animator_mut(animator)
                && state.matched != path
            {
                state.matched = path;
            }
        }

        // 2. What plays on top.
        if !running.started {
            running.started = true;
            for &animation in &parts.animations {
                let auto = world
                    .get(animation)
                    .and_then(|a| a.property("AutoPlay"))
                    .and_then(Value::as_bool)
                    == Some(true);
                if auto && let Some(state) = world.property_animation_mut(animation) {
                    state.play = true;
                }
            }
        }
        let mut layers = Vec::new();
        for &animation in &parts.animations {
            if let Some(layer) = self.run_animation(
                world,
                assets,
                &mut running,
                parts.animator,
                animation,
                rig.as_deref(),
                (dt, motion),
                events,
            ) {
                layers.push(layer);
            }
        }
        if let Some(animator) = parts.animator {
            let tracks = world
                .animator(animator)
                .map(|state| state.tracks.clone())
                .unwrap_or_default();
            let tracks: Vec<InstanceId> = tracks
                .into_iter()
                .filter(|&track| world.animation_track(track).is_some())
                .collect();
            if let Some(state) = world.animator_mut(animator) {
                state.tracks.clone_from(&tracks);
            }
            for track in tracks {
                if let Some(layer) = self.run_track(
                    world,
                    assets,
                    &mut running,
                    track,
                    rig.as_deref(),
                    (dt, motion),
                    events,
                ) {
                    layers.push(layer);
                }
            }
        }
        layers.sort_by_key(|layer| layer.order);
        // The hold of a Tool its character holds, over everything (E1).
        let mut support = None;
        if let (Some(_), Some(rig), Some(key)) = (parts.animator, &rig, model_key) {
            let hold = self.tool_hold(world, assets, &mut running, owner, rig, key, game_dt);
            layers.extend(hold.layer);
            support = hold.support;
        }
        running.animator = parts.animator;
        running.layers.clone_from(&layers);

        // Properties: the state machine's, then each layer over them.
        if let Some(machine) = &running.machine {
            let current = machine.machine.current;
            let parameters = parts
                .animator
                .and_then(|id| world.animator(id))
                .map(|live| live.parameters.clone())
                .unwrap_or_default();
            let values = machine
                .compiled
                .properties(current.state, current.phase, &parameters);
            apply_evaluated(world, owner, &values, &mut running.applied);
        }
        for layer in &layers {
            let values = blend_evaluated(
                world,
                owner,
                layer.clip.properties(layer.phase),
                layer.weight,
                &running.applied,
            );
            apply_evaluated(world, owner, &values, &mut running.applied);
        }
        let missing: Vec<String> = running.applied.missing.iter().cloned().collect();
        if !missing.is_empty() {
            let name = world.full_name(owner).unwrap_or_default();
            for target in missing {
                self.report(format!(
                    "`{name}` has no `{target}` for its animation to move, so that track is skipped."
                ));
            }
        }

        // What the character looks at, before its face (whose eyes look
        // there too) and its pose.
        let look = parts
            .animator
            .map(|_| crate::look_around::wanted(world, owner))
            .unwrap_or_default();
        if let (Some(rig), Some(bones)) = (rig.as_deref(), &running.look_bones)
            && (look.any() || running.look.busy())
        {
            crate::look_around::choose(
                world,
                assets,
                owner,
                rig,
                bones,
                look,
                crate::look_around::Around {
                    look: self.look,
                    own: self.own,
                    heads: &mut self.heads,
                },
                &mut running.look,
                game_dt,
            );
        }
        let wants_look = running.look_bones.is_some() && running.look.busy();

        // The face's controls, read now so the pose can be made anywhere.
        let face = parts.face.and_then(|face| {
            self.face_frame(
                world,
                assets,
                face,
                owner,
                mesh.as_deref(),
                &mut running,
                game_dt,
            )
        });

        // The identity it wears live (R2a), if any.
        let worn = mesh
            .as_ref()
            .and_then(|mesh| self.identities.of(world, assets, owner, mesh));

        // Bones: the state machine's pose, then each layer over it.
        let mut posed = false;
        if let (Some(model), Some(rig)) = (&model, &rig) {
            let bone_layers: Vec<Layer> = layers
                .iter()
                .filter(|layer| layer.clip.animated_bones().iter().any(|&moved| moved))
                .cloned()
                .collect();
            // A controller's foot placement needs a pose under it, and one
            // just turned off still has its feet to bring back.
            let controller = parts.animator.and_then(|_| feet::wanted(world, owner));
            let wants_feet = controller.is_some_and(|(on, _)| on);
            // A controller's HandPlacement puts the hands on what's beside it.
            let hands_wanted = parts
                .animator
                .and_then(|_| crate::hands::wanted(world, owner))
                .filter(|_| self.ground.is_some() && running.hand_bones.is_some());
            let wants_hands = hands_wanted.is_some_and(|(on, _)| on) || running.hands.busy();
            // What the movement record and a fight say of the hands and
            // the lean (`AnimatorState::movement`, `combat_weight`).
            let moving = parts
                .animator
                .and_then(|animator| world.animator(animator))
                .map(|live| crate::hands::Moving {
                    frame: live.movement,
                    combat: live.combat_weight,
                })
                .unwrap_or_default();
            // A controller's BodyLean leans the body as it moves: not while
            // the hands hold on or a hit has the body, and less as a fight
            // move owns the pose.
            let lean_amount = parts
                .animator
                .and_then(|_| crate::lean::wanted(world, owner))
                .unwrap_or(0.0)
                * crate::lean::share_left(&moving);
            let wants_lean =
                running.lean_bones.is_some() && (lean_amount > 0.0 || running.lean.busy());
            // An Animator with nothing to play still leads the parts
            // inside its MeshPart: it's posed at rest, so they're placed
            // on it (a character standing still wears its clothes).
            // So does one holding a part on a socket (a prop in the hand).
            let leads = parts.animator.is_some()
                && (world.get(owner).is_some_and(|instance| {
                    instance.children().iter().any(|child| {
                        world
                            .get(*child)
                            .is_some_and(|child| child.class() == ClassName::MeshPart)
                    })
                }) || sockets::holds_on_a_socket(world, owner));
            let held = self.held.get(&owner).map(|held| fitted(held, rig));
            // Its upper arms and its own body's capsules (as it wears its
            // identity and its clothes), to keep its hands out of its body:
            // only when clips move it, not at rest or in a pose held still
            // (fitting clothes, posing in Character Studio).
            let arms = match running.arms {
                Some(arms)
                    if held.is_none() && (running.machine.is_some() || !bone_layers.is_empty()) =>
                {
                    self.dressed_capsules(world, assets, owner, model, worn.as_deref())
                        .map(|capsules| (arms, capsules))
                }
                _ => None,
            };
            if arms.is_none() {
                running.arms_turned = None;
            }
            let arms_eased = running
                .arms_turned
                .map(|turned| (turned, crate::arms_clear::EASE * game_dt as f32));
            if running.machine.is_some()
                || leads
                || held.is_some()
                || !bone_layers.is_empty()
                || parts.ragdoll.is_some()
                || !parts.ik.is_empty()
                || wants_feet
                || running.feet.busy()
                || wants_look
                || wants_lean
                || wants_hands
                || face.is_some()
                || support.is_some()
            {
                let live = parts.animator.and_then(|animator| world.animator(animator));
                let parameters = live.map(|live| live.parameters.clone()).unwrap_or_default();
                let layer_weights = running
                    .machine
                    .as_ref()
                    .map(|machine| {
                        machine
                            .compiled
                            .layers()
                            .iter()
                            .map(|layer| {
                                live.and_then(|live| live.layer_weights.get(&layer.name))
                                    .map_or(layer.weight, |w| w.weight)
                                    as f32
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                // A walk turned toward where it goes, by the state playing
                // and the movement record (`heading_turn`).
                let heading = running
                    .machine
                    .as_ref()
                    .and_then(|machine| machine.compiled.file.state(&live?.current_state)?.heading);
                let movement = live.and_then(|live| live.movement.as_ref());
                // Less as a track playing over it takes the hips and legs
                // (a fighter's stance, shuffling sideways close in, would
                // otherwise cross its feet).
                let legs_free = 1.0 - legs_taken(&bone_layers);
                let wanted = crate::heading_turn::wanted(heading, movement) * legs_free;
                let shorter = crate::heading_turn::shortening(heading, movement) * legs_free;
                let turn = running.heading.step(rig, wanted, shorter, game_dt as f32);
                // Nothing after the clips reads the World: the pose can be
                // made on another thread, with the others (`update`).
                let only_clips = parts.ragdoll.is_none()
                    && parts.ik.is_empty()
                    && support.is_none()
                    && !wants_feet
                    && !running.feet.busy()
                    && !wants_look
                    && !wants_lean
                    && !wants_hands;
                if only_clips {
                    running.ik.clear();
                    jobs.push(PoseJob {
                        owner,
                        model: Arc::clone(model),
                        rig: Arc::clone(rig),
                        parameters,
                        layer_weights,
                        bone_layers,
                        face,
                        shape: BodyShape::read(world, owner),
                        live: worn.clone(),
                        held,
                        turn,
                        arms: arms.clone(),
                        arms_eased,
                    });
                    posed = true;
                } else {
                    let mut pose = held.unwrap_or_else(|| {
                        pose_of(
                            running.machine.as_ref(),
                            rig,
                            &parameters,
                            &layer_weights,
                            &bone_layers,
                        )
                    });
                    model.settle(&mut pose);
                    if let Some(worn) = &worn {
                        worn.settle(&mut pose);
                    }
                    // Body sliders first, so IK and the feet work on the
                    // body as it's shaped.
                    let mut shape = match BodyShape::read(world, owner) {
                        Some(shape) => shape.apply(rig, &mut pose),
                        None => Vec::new(),
                    };
                    if let Some(turn) = &turn {
                        crate::heading_turn::apply(rig, &mut pose, turn);
                    }
                    if let Some(ragdoll) = parts.ragdoll {
                        pose = run_ragdoll(
                            world,
                            owner,
                            ragdoll,
                            rig,
                            pose,
                            &mut running.ragdoll,
                            game_dt,
                        );
                    }
                    // A ragdoll that's on is physics' to pose: IK waits.
                    let mut late = Vec::new();
                    let mut late_support = None;
                    if parts.ragdoll.is_some_and(|ragdoll| is_on(world, ragdoll)) {
                        running.feet = feet::Run::default();
                        running.look = crate::look_around::Run::default();
                        running.hands = crate::hands::Run::default();
                        running.hang_legs = crate::hang_legs::Run::default();
                        running.lean = crate::lean::Run::default();
                        running.ik.clear();
                        running.late_ik.clear();
                    } else {
                        // The lean first, so the feet are planted under it.
                        if let (true, Some(bones)) = (wants_lean, &running.lean_bones) {
                            crate::lean::lean(
                                world,
                                owner,
                                rig,
                                bones,
                                &mut pose,
                                &mut running.lean,
                                lean_amount,
                                wants_feet && running.legs.is_some(),
                                game_dt,
                            );
                        }
                        // Hands and feet a slide's, a landing's or a
                        // roll's take puts in the floor go on top of it,
                        // before the feet are placed on the ground under
                        // them.
                        let sliding = moving.frame.is_some_and(|frame| {
                            use axcenity_core::locomotion::MoveKind;
                            frame.grounded
                                && matches!(
                                    frame.kind,
                                    MoveKind::Slide | MoveKind::Land | MoveKind::Roll
                                )
                        });
                        if let (Some(_), Some(bones)) = (controller, &running.floor_bones)
                            && (sliding || running.floor.busy())
                        {
                            crate::floor::keep_on_top(
                                world,
                                owner,
                                rig,
                                bones,
                                &mut pose,
                                &mut running.floor,
                                sliding,
                                game_dt,
                            );
                        }
                        if let (Some(probe), Some((on, holder))) = (self.ground, controller) {
                            // Climbing up onto a top or vaulting over it,
                            // the take places the feet (planted on the top
                            // as they come over it, a knee swung out to the
                            // side, or a foot stepped onto it at a walk:
                            // planted again, it went the top's height
                            // higher, 2026-12-31), so they let go for it
                            // and come back once it's done.
                            let climbing = moving.frame.is_some_and(|frame| {
                                matches!(
                                    frame.kind,
                                    axcenity_core::locomotion::MoveKind::ClimbUp
                                        | axcenity_core::locomotion::MoveKind::Vault
                                )
                            });
                            match &running.legs {
                                Some(legs) => feet::plant(
                                    world,
                                    assets,
                                    probe,
                                    owner,
                                    holder,
                                    rig,
                                    legs,
                                    &mut pose,
                                    &mut running.feet,
                                    on && !climbing,
                                    moving.frame,
                                    game_dt,
                                ),
                                None if on => {
                                    let name = world.full_name(owner).unwrap_or_default();
                                    self.report(format!(
                                        "`{name}` has FootPlacement on, but its skeleton has no legs (bones named such as `LeftFoot` and `RightFoot`), so its feet stay where the animation has them."
                                    ));
                                }
                                None => {}
                            }
                        }
                        // Stepping over at a walk, a foot over the top is
                        // kept on it, not in it.
                        let step_top = moving
                            .frame
                            .filter(|frame| {
                                frame.kind == axcenity_core::locomotion::MoveKind::Vault
                            })
                            .and_then(|frame| frame.ledge)
                            .filter(|ledge| ledge.hand_in.is_some());
                        if let (Some(ledge), Some(bones), Some(place), Some(floor)) = (
                            step_top,
                            &running.floor_bones,
                            crate::ragdoll::placement(world, owner, rig),
                            crate::floor::bottom_of(world, owner),
                        ) {
                            let edge = crate::ragdoll::to_vec3(ledge.edge);
                            let into = -crate::ragdoll::to_vec3(ledge.normal);
                            let across = ledge.across.unwrap_or(f32::INFINITY);
                            crate::floor::lift_feet_onto(
                                rig,
                                bones,
                                &mut pose,
                                place,
                                (floor, ledge.top),
                                |at| (0.0..across).contains(&(at - edge).dot(into)),
                            );
                        }
                        // Hanging from a ledge, the legs swing loose and
                        // the toes rest on a wall under it (after the feet,
                        // which leave a hang alone).
                        if let (Some(probe), Some((true, holder)), Some(bones)) =
                            (self.ground, controller, &running.hang_legs_bones)
                            && (moving.frame.is_some_and(|frame| frame.kind.holds_on())
                                || running.hang_legs.busy())
                        {
                            crate::hang_legs::hang(
                                world,
                                assets,
                                probe,
                                owner,
                                holder,
                                rig,
                                bones,
                                &mut pose,
                                &mut running.hang_legs,
                                moving.frame,
                                game_dt,
                            );
                        }
                        // Hands out of a wider body than the clip's
                        // (after the feet, which may move the hips; before
                        // IKControls, so a hand that reaches still does).
                        running.arms_turned = arms.as_ref().map(|(arms, capsules)| {
                            crate::arms_clear::keep_clear(
                                rig, capsules, &mut pose, *arms, arms_eased,
                            )
                        });
                        // The head turns to what it looks at, before
                        // IKControls (a script's LookAt wins).
                        if let (true, Some(bones)) = (wants_look, &running.look_bones) {
                            crate::look_around::turn(
                                world,
                                owner,
                                rig,
                                bones,
                                &mut pose,
                                &running.look,
                            );
                        }
                        // The hands on what's beside the character, after
                        // the head and before IKControls.
                        if let (true, Some(probe), Some(bones), Some((on, holder))) =
                            (wants_hands, self.ground, &running.hand_bones, hands_wanted)
                        {
                            crate::hands::place(
                                world,
                                assets,
                                probe,
                                owner,
                                holder,
                                rig,
                                bones,
                                &mut pose,
                                &mut running.hands,
                                on,
                                moving,
                                game_dt,
                            );
                        }
                        // Controls reaching for a Tool wait until it's in
                        // the hand this pose puts it in (E2).
                        let now: Vec<InstanceId> = if self.defer_held_ik {
                            let (held, now) = parts
                                .ik
                                .iter()
                                .partition(|&&control| held_ik::reaches_into_tool(world, control));
                            late = held;
                            now
                        } else {
                            parts.ik.clone()
                        };
                        let problems = ik_control::apply(
                            world,
                            owner,
                            rig,
                            &mut pose,
                            &now,
                            &mut running.ik,
                            game_dt,
                        );
                        for problem in problems {
                            self.report(problem);
                        }
                        if late.is_empty() {
                            running.late_ik.clear();
                        }
                        // The left hand on a held Tool's support grip (E1),
                        // after the Tool is placed where the game places it.
                        if let Some(support) = support {
                            if self.defer_held_ik {
                                late_support = Some(support);
                            } else {
                                hold::reach_support(world, owner, rig, &mut pose, support);
                            }
                        }
                    }
                    if !late.is_empty() || late_support.is_some() {
                        self.late.push(held_ik::LateIk {
                            owner,
                            controls: late,
                            model: Arc::clone(model),
                            rig: Arc::clone(rig),
                            face: face.clone(),
                            worn: worn.clone(),
                            pose: pose.clone(),
                            shape: shape.clone(),
                            dt: game_dt,
                            support: late_support,
                        });
                    }
                    let made = skinned(
                        model,
                        rig,
                        face.as_ref(),
                        &mut pose,
                        &mut shape,
                        worn.as_deref(),
                    );
                    if let Some(made) = made {
                        self.poses.insert(owner, Arc::new(made));
                        self.local.insert(owner, (Arc::clone(rig), pose, shape));
                        posed = true;
                    }
                }
            }
        } else if let (Some(face), Some(mesh)) = (&face, &mesh) {
            // Blend shapes and no skeleton: posed for the face alone.
            let mut made = face.shapes_only(mesh);
            if let Some(worn) = &worn {
                worn.dress(&mut made);
            }
            self.poses.insert(owner, Arc::new(made));
            posed = true;
        } else if mesh.is_some()
            && let Some(&control) = parts.ik.first()
        {
            // Only a model that has loaded can be said to lack a skeleton:
            // one still loading (a built game's first frames) is posed once
            // it's in.
            let name = world.full_name(control).unwrap_or_default();
            self.report(format!(
                "The IKControl `{name}` only works in a MeshPart with a skeleton."
            ));
        }
        self.running.insert(owner, running);
        posed
    }

    /// Moves `animator`'s state machine on by `dt`, takes its requests and
    /// transitions, and moves its MeshPart by root motion.
    #[allow(clippy::too_many_arguments)]
    fn run_machine(
        &mut self,
        world: &mut World,
        owner: InstanceId,
        animator: InstanceId,
        running: &mut RunningMachine,
        rig: Option<&Rig>,
        (dt, quicker): (f64, f64),
        enabled: bool,
        events: &mut Vec<AnimatorEvent>,
    ) {
        let compiled = running.compiled.clone();
        // Parameters the animator doesn't have yet start at their defaults.
        let request = world.animator_mut(animator).and_then(|state| {
            for def in &compiled.file.parameters {
                state
                    .parameters
                    .entry(def.name().to_owned())
                    .or_insert_with(|| def.initial());
            }
            for layer in compiled.layers() {
                let weight = state
                    .layer_weights
                    .entry(layer.name.clone())
                    .or_insert_with(|| LayerWeight::new(layer.weight));
                weight.step(dt);
            }
            state.play.take()
        });
        // How the body goes and slows, for a stop to glide as far.
        let speed = world
            .animator(animator)
            .and_then(|live| live.movement.as_ref())
            .map(|movement| movement.velocity.x.hypot(movement.velocity.z));
        let was = std::mem::replace(&mut running.speed, speed);
        let body = match (speed, was) {
            (Some(speed), Some(was)) if dt > 0.0 => world
                .get(owner)
                .and_then(|part| part.property("Size"))
                .and_then(Value::as_vector3)
                .map(|size| Body {
                    speed,
                    slowing: (was - speed) / dt as f32,
                    size: Vec3::new(size.x, size.y, size.z),
                }),
            _ => None,
        };
        if let Some(request) = request {
            match compiled.state_index(&request.state) {
                Some(state) => {
                    let stepped = rig.and_then(|rig| {
                        let parameters = world.animator(animator)?.parameters.clone();
                        in_step(
                            &compiled,
                            rig,
                            &parameters,
                            &running.machine,
                            state,
                            (request.blend, body),
                        )
                    });
                    let blend = stepped
                        .and_then(|stepped| stepped.blend)
                        .or(request.blend)
                        .unwrap_or(DEFAULT_BLEND)
                        .max(0.0);
                    let state = stepped.and_then(|stepped| stepped.state).unwrap_or(state);
                    running.machine.play(state, blend);
                    if let Some(phase) = stepped.and_then(|stepped| stepped.phase) {
                        running.machine.current.phase = phase;
                    }
                }
                None => {
                    let name = world.full_name(animator).unwrap_or_default();
                    self.report(format!(
                        "The Animator `{name}` was asked to play `{}`, but its state machine has no state with that name.",
                        request.state
                    ));
                }
            }
        }
        // Blend trees mix by the parameters as they are now.
        let parameters = world
            .animator(animator)
            .map(|live| live.parameters.clone())
            .unwrap_or_default();
        let mut markers = Vec::new();
        if enabled {
            // Its own clock runs quicker for shorter steps; the layers'
            // don't.
            let before = running.machine.current;
            let advanced = running
                .machine
                .advance(&compiled, rig, &parameters, dt * quicker);
            // A take keeping step with the body's movement plays where the
            // movement has got to (`AnimatorState::phase_hold`).
            if let Some(hold) = world
                .animator(animator)
                .and_then(|live| live.phase_hold.as_ref())
                .filter(|hold| compiled.state_name(running.machine.current.state) == hold.state)
                .filter(|hold| hold.phase.is_finite())
            {
                running.machine.current.phase = f64::from(hold.phase.clamp(0.0, 0.999));
            }
            // Off an edge, a walk's or a run's stride plays on until a foot
            // is out ahead, then holds there till it lands or falls
            // (`AnimatorState::stride_hold`).
            if running.machine.current.state == before.state
                && world
                    .animator(animator)
                    .and_then(|live| live.stride_hold.as_deref())
                    == Some(compiled.state_name(running.machine.current.state))
            {
                let (phase, held) = held_stride(
                    before.phase,
                    running.machine.current.phase,
                    running.stride_held,
                );
                running.machine.current.phase = phase;
                running.stride_held = held;
            } else {
                running.stride_held = false;
            }
            // A stop's feet glide as far as the body still goes.
            if let (Some(rig), Some(body)) = (rig, body)
                && running.machine.current.state == before.state
                && let Some(phase) =
                    matched_stop(running, &compiled, rig, &parameters, before, dt, body)
            {
                running.machine.current.phase = phase;
            }
            markers = advanced.events;
            running.motion = advanced.motion;
            if let Some(rig) = rig {
                move_by_root_motion(world, owner, rig, advanced.motion);
            }
            // Layers move on by the same clock, without root motion.
            for (layer, machine) in compiled.layers().iter().zip(&mut running.layers) {
                let advanced = machine.advance(&layer.machine, None, &parameters, dt);
                markers.extend(advanced.events);
            }
            // Transitions whose time has come, now the clock has moved on.
            if let Some(live) = world.animator_mut(animator) {
                running
                    .machine
                    .evaluate(&compiled, rig, &mut live.parameters);
                // Layers crossfade even on inertial transitions.
                for (layer, machine) in compiled.layers().iter().zip(&mut running.layers) {
                    machine.evaluate(&layer.machine, None, &mut live.parameters);
                }
            }
        }
        // Parameters a script set that the state machine doesn't have can't
        // change anything: say so, once each.
        if let Some(live) = world.animator(animator) {
            let unknown: Vec<String> = live
                .parameters
                .keys()
                .filter(|name| {
                    !compiled
                        .file
                        .parameters
                        .iter()
                        .any(|def| def.name() == name.as_str())
                })
                .cloned()
                .collect();
            if !unknown.is_empty() {
                let name = world.full_name(animator).unwrap_or_default();
                for parameter in unknown {
                    self.report(format!(
                        "The Animator `{name}` was given the parameter `{parameter}`, which its state machine `{path}` doesn't have, so it changes nothing.",
                        path = running.path
                    ));
                }
            }
        }
        // The same for layer weights set for a layer it doesn't have.
        if let Some(live) = world.animator(animator) {
            let unknown: Vec<String> = live
                .layer_weights
                .keys()
                .filter(|name| !compiled.layers().iter().any(|l| &l.name == *name))
                .cloned()
                .collect();
            if !unknown.is_empty() {
                let name = world.full_name(animator).unwrap_or_default();
                for layer in unknown {
                    self.report(format!(
                        "The Animator `{name}` was given a weight for the layer `{layer}`, which its state machine `{path}` doesn't have, so it changes nothing.",
                        path = running.path
                    ));
                }
            }
        }
        let state = compiled
            .state_name(running.machine.current.state)
            .to_owned();
        if let Some(live) = world.animator_mut(animator)
            && live.current_state != state
        {
            let previous = std::mem::replace(&mut live.current_state, state.clone());
            events.push(AnimatorEvent::StateChanged {
                animator,
                state,
                previous,
            });
        }
        events.extend(
            markers
                .into_iter()
                .map(|name| AnimatorEvent::Marker { animator, name }),
        );
    }

    /// Takes a play (AutoPlay) or stop request and moves its playback on. A layer once it has been played (it keeps its last
    /// frame after it ends or stops).
    #[allow(clippy::too_many_arguments)]
    fn run_animation(
        &mut self,
        world: &mut World,
        assets: &Assets,
        running: &mut Running,
        animator: Option<InstanceId>,
        animation: InstanceId,
        rig: Option<&Rig>,
        (dt, motion): (f64, Motion),
        events: &mut Vec<AnimatorEvent>,
    ) -> Option<Layer> {
        let (path, enabled, speed, looping) = {
            let instance = world.get(animation)?;
            let path = instance
                .property("Clip")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let (enabled, speed) = settings(world, animation);
            let looping = instance.property("Looped").and_then(Value::as_bool) == Some(true);
            (path, enabled, speed, looping)
        };
        let requested = world
            .property_animation(animation)
            .is_some_and(|state| state.play || state.stop || state.order > 0);
        if path.is_empty() || !requested {
            return None;
        }
        let clip = self.clip(world, assets, running, animation, &path, rig)?;
        let order = match animator {
            Some(animator) if world.property_animation(animation).is_some_and(|s| s.play) => world
                .animator_mut(animator)
                .map(|state| state.start_order()),
            _ => None,
        };
        let state = world.property_animation_mut(animation)?;
        if let Some(time) = state.seek.take() {
            state.time = time.max(0.0);
        }
        if std::mem::take(&mut state.stop) {
            state.playing = false;
            state.time = 0.0;
        }
        if std::mem::take(&mut state.play) {
            state.playing = true;
            state.time = 0.0;
            state.order = order.unwrap_or(state.order.max(1));
            running.seen.remove(&animation);
        }
        let from = running.seen.get(&animation).copied().unwrap_or(state.time);
        let duration = clip.duration();
        let mut completed = false;
        if enabled && state.playing {
            let mut next = match motion {
                Motion::Full => state.time + dt * speed,
                Motion::Reduced if looping => state.time,
                Motion::Reduced => duration,
            };
            if !looping && next >= duration {
                next = duration;
                state.playing = false;
                completed = true;
            }
            if next.is_finite() {
                state.time = next;
            }
        }
        let time = state.time;
        let order = state.order;
        running.seen.insert(animation, time);
        events.extend(
            events_between(&clip, from, time, looping)
                .into_iter()
                .map(|name| AnimatorEvent::AnimationMarker { animation, name }),
        );
        if completed {
            events.push(AnimatorEvent::AnimationCompleted { animation });
        }
        Some(Layer {
            source: animation,
            path,
            phase: phase_at(time, duration, looping),
            clip,
            weight: 1.0,
            order,
            mask: None,
            fingers: None,
        })
    }

    /// Moves an AnimationTrack on: its time, its fade, and its end. A layer
    /// while it counts for anything.
    #[allow(clippy::too_many_arguments)]
    fn run_track(
        &mut self,
        world: &mut World,
        assets: &Assets,
        running: &mut Running,
        track: InstanceId,
        rig: Option<&Rig>,
        (dt, motion): (f64, Motion),
        events: &mut Vec<AnimatorEvent>,
    ) -> Option<Layer> {
        let animation = world.animation_track(track)?.animation;
        let path = world
            .get(animation)
            .and_then(|a| a.property("Clip"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let clip = if path.is_empty() {
            None
        } else {
            self.clip(world, assets, running, animation, &path, rig)
        };
        let state = world.animation_track_mut(track)?;
        let Some(clip) = clip else {
            // Nothing to play: it stops at once.
            if state.playing || state.stopping {
                state.playing = false;
                state.stopping = false;
                state.weight = 0.0;
                events.push(AnimatorEvent::TrackStopped { track });
            }
            return None;
        };
        let duration = clip.duration();
        state.length = clip.file().duration;
        let looping = *state.looped.get_or_insert(clip.looping());
        if !(state.playing || state.stopping) {
            running.seen.remove(&track);
            return None;
        }
        let from = running.seen.get(&track).copied().unwrap_or(state.time);
        let before = state.weight;
        let mut ended = false;
        if motion == Motion::Reduced {
            // It ends at once at the end it's going toward, or (looping)
            // holds where it is; fades are instant.
            if !looping && state.playing && state.speed != 0.0 {
                state.time = if state.speed < 0.0 { 0.0 } else { duration };
                ended = true;
            }
            state.weight = state.target_weight;
        } else if dt > 0.0 {
            let mut next = state.time + dt * state.speed;
            if !looping && state.playing && (next >= duration || next < 0.0) {
                next = next.clamp(0.0, duration);
                ended = true;
            }
            if next.is_finite() {
                state.time = next;
            }
            // The weight moves to its target over the fade.
            let step = if state.fade > 0.0 {
                dt / state.fade
            } else {
                1.0
            };
            let gap = state.target_weight - state.weight;
            state.weight += gap.clamp(-step, step);
        } else if state.fade <= 0.0 {
            state.weight = state.target_weight;
        }
        let time = state.time;
        let weight = eased_weight(
            &mut running.fades,
            track,
            (before, state.weight),
            state.target_weight,
        );
        let lower_body = if state.lower_body.is_finite() {
            state.lower_body.clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        let order = state.order;
        if ended {
            // A clip that doesn't loop stops at its end: its last frame is
            // applied this once, then it lets go.
            state.playing = false;
            state.stopping = false;
            state.weight = 0.0;
        } else if state.stopping && state.weight <= 0.0 {
            state.stopping = false;
            ended = true;
        }
        running.seen.insert(track, time);
        events.extend(
            events_between(&clip, from, time, looping)
                .into_iter()
                .map(|name| AnimatorEvent::TrackMarker { track, name }),
        );
        if ended {
            events.push(AnimatorEvent::TrackStopped { track });
        }
        // Below the spine it moves the body by `lower_body` of its weight.
        let fingers = match rig {
            Some(rig) if lower_body < 1.0 => {
                let key = running.model_key.unwrap_or_default();
                let legs = match &running.lower_body {
                    Some((of, legs)) if *of == key && legs.len() == rig.bones.len() => legs.clone(),
                    _ => {
                        let upper = hold::mask(rig, "UpperBody");
                        let legs: Arc<[bool]> = upper.iter().map(|&up| !up).collect();
                        running.lower_body = Some((key, legs.clone()));
                        legs
                    }
                };
                Some((legs, weight * lower_body))
            }
            _ => None,
        };
        (weight > 0.0).then(|| Layer {
            source: track,
            path,
            phase: phase_at(time, duration, looping),
            clip,
            weight,
            order,
            mask: None,
            fingers,
        })
    }

    /// The clip at `path`, bound for this thing (read once, reported once if
    /// it can't be). `user` names who asked, for the message.
    fn clip(
        &mut self,
        world: &World,
        assets: &Assets,
        running: &mut Running,
        user: InstanceId,
        path: &str,
        rig: Option<&Rig>,
    ) -> Option<Arc<Clip>> {
        if let Some(clip) = running.clips.get(path) {
            return clip.clone();
        }
        let clip = load_clip(assets, path)
            .and_then(|loaded| loaded.bind(rig))
            .map(Arc::new);
        let clip = match clip {
            Ok(clip) => Some(clip),
            Err(problem) => {
                let name = world.full_name(user).unwrap_or_default();
                self.report(format!(
                    "The Animation `{name}` could not load `{path}`: {problem}"
                ));
                None
            }
        };
        running.clips.insert(path.to_owned(), clip.clone());
        clip
    }

    /// Reads and makes ready `animator`'s state machine and its clips,
    /// reporting what goes wrong. `None` if it can't be used at all.
    fn compile(
        &mut self,
        world: &World,
        assets: &Assets,
        animator: InstanceId,
        path: &str,
        rig: Option<&Rig>,
        model_key: Option<u64>,
    ) -> Option<Arc<Compiled>> {
        let name = world.full_name(animator).unwrap_or_default();
        let file = match read_state_machine(assets, path) {
            Ok(file) => file,
            Err(problem) => {
                self.report(format!(
                    "Could not load the state machine `{path}`: {problem}"
                ));
                return None;
            }
        };
        if file.states.is_empty() {
            self.report(format!(
                "The Animator `{name}` plays `{path}`, which has no states yet."
            ));
            return None;
        }
        let (mut compiled, mut problems) = Compiled::new(file, rig, |clip| load_clip(assets, clip));
        let matches = compiled
            .file
            .all_states()
            .any(|(_, state)| state.motion.motion_set().is_some());
        if matches {
            let sets = &mut self.motion_sets;
            let mut built = Vec::new();
            problems.extend(compiled.bind_motion_sets(&mut |set| {
                let (Some(rig), Some(key)) = (rig, model_key) else {
                    return Err("motion matching needs a skinned MeshPart".to_owned());
                };
                let (db, left_out) = sets.get(assets, set, rig, key)?;
                built.extend(
                    left_out
                        .into_iter()
                        .map(|why| format!("the Motion Set `{set}`: {why}")),
                );
                Ok(db)
            }));
            problems.extend(built);
        }
        for problem in problems {
            self.report(format!("The state machine `{path}`: {problem}."));
        }
        Some(Arc::new(compiled))
    }

    /// The FaceControls `face`'s controls this frame and the profile matched
    /// to `model`, or `None` when it's off or has nothing to move (said
    /// once).
    #[allow(clippy::too_many_arguments)]
    fn face_frame(
        &mut self,
        world: &mut World,
        assets: &Assets,
        face: InstanceId,
        owner: InstanceId,
        model: Option<&Model>,
        running: &mut Running,
        dt: f64,
    ) -> Option<FaceFrame> {
        let instance = world.get(face)?;
        if instance.property("Enabled").and_then(Value::as_bool) == Some(false) {
            return None;
        }
        let name = || world.full_name(face).unwrap_or_default();
        let in_mesh_part = instance
            .parent()
            .and_then(|parent| world.get(parent))
            .is_some_and(|parent| parent.class() == ClassName::MeshPart);
        // A model still loading (or that can't be, which Assets reports)
        // just has no face yet.
        if in_mesh_part && model.is_none() {
            return None;
        }
        let Some(model) =
            model.filter(|model| !model.morph_targets.is_empty() || model.rig.is_some())
        else {
            self.report(format!(
                "The FaceControls `{}` moves nothing: it works in a MeshPart whose model has blend shapes or eye and jaw bones.",
                name()
            ));
            return None;
        };
        let wanted = instance
            .property("Profile")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let profiles = assets.face_profiles();
        let stale = running.face.as_ref().is_none_or(|run| {
            run.model_key != model.key()
                || run.wanted != wanted
                || !Arc::ptr_eq(&run.profiles, &profiles)
        });
        if stale {
            let rig = match choose_face_profile(model, &profiles, &wanted) {
                Ok((profile_name, profile)) => {
                    let (rig, problems) = FaceRig::bind(model, &profile_name, &profile);
                    for problem in problems {
                        if problem.severity() == crate::retarget::Severity::Error {
                            self.report(format!(
                                "The FaceControls `{}` (face profile `{profile_name}`): {problem}",
                                name()
                            ));
                        }
                    }
                    Some(Arc::new(rig))
                }
                Err(why) => {
                    self.report(format!("The FaceControls `{}`: {why}.", name()));
                    None
                }
            };
            running.face = Some(FaceRun {
                model_key: model.key(),
                wanted,
                profiles,
                rig,
            });
        }
        let rig = running.face.as_ref()?.rig.clone()?;
        let held = captured::captured(world, owner, face, &rig, running);
        if let Some(state) = world.face_mut(face) {
            state.captured = held;
        }
        let started = web_time::Instant::now();
        let lod = self.face_lod(world, face, owner);
        let lod_run = &mut running.face_lod;
        lod_run.waited += dt;
        let due = lod_run.level != lod
            || lod_run.waited >= lod.interval()
            || (lod != FaceLod::Off && lod_run.last.is_none());
        self.face_stats.faces[lod as usize] += 1;
        if lod != FaceLod::Off {
            self.face_stats.controls += rig.controls_used();
        }
        if !due {
            let layers = lod_run.last.clone();
            self.face_stats.time += started.elapsed();
            return Some(FaceFrame {
                rig,
                layers: layers?,
            });
        }
        let step = std::mem::take(&mut lod_run.waited);
        lod_run.level = lod;
        let procedural = world
            .get(face)
            .and_then(|face| face.property("ProceduralEnabled"))
            .and_then(Value::as_bool)
            != Some(false);
        let mut detail = FaceDetail::at(lod, procedural);
        // A ragdoll's body is physics': its life leaves it alone.
        detail.body &= !running.ragdoll.on;
        // The face answering the body (FaceControls `Reactions`).
        let reacting = world
            .get(face)
            .and_then(|face| face.property("Reactions"))
            .and_then(Value::as_number)
            .unwrap_or(0.0) as f32;
        let shown = running
            .face_react
            .step(react_body(world, owner, running), reacting, step);
        let motion = running
            .face_motion
            .get_or_insert_with(|| FaceMotion::new(face.to_bits()));
        motion.life.set_pace(running.face_react.out_of_breath());
        let mut problems = Vec::new();
        let lookers = Lookers {
            viewer: self.viewer,
            heads: &mut self.heads,
            around: running.look.point,
        };
        let layers = face_layers(
            world,
            assets,
            face,
            owner,
            model,
            motion,
            lookers,
            detail,
            step,
            &mut problems,
        )
        .map(|mut layers| {
            // Under the expressions scripts play, which win where they meet.
            if !shown.is_empty() {
                let reaction = crate::face_react::layer_of(&shown, &assets.face_expressions());
                layers.expression = crate::face_react::over(&layers.expression, &reaction);
            }
            Arc::new(layers)
        });
        for problem in problems {
            self.report(problem);
        }
        self.face_stats.evaluated += 1;
        self.face_stats.time += started.elapsed();
        // Off, it only kept time: the face rests.
        running.face_lod.last = layers.clone().filter(|_| lod != FaceLod::Off);
        Some(FaceFrame {
            rig,
            layers: layers.filter(|_| lod != FaceLod::Off)?,
        })
    }

    /// The LOD of the FaceControls `face` in `owner`: by its LodDistance,
    /// how far the owner is from the viewer and whether it's in view (in
    /// front of the camera, within 75 degrees of where it looks).
    fn face_lod(&self, world: &World, face: InstanceId, owner: InstanceId) -> FaceLod {
        let lod_distance = world
            .get(face)
            .and_then(|face| face.property("LodDistance"))
            .and_then(Value::as_number)
            .unwrap_or(30.0) as f32;
        let (Some(viewer), Some(at)) = (self.viewer, ik_control::frame_of(world, owner)) else {
            return FaceLod::Full;
        };
        let to = at.position - viewer;
        let distance = to.length();
        let in_view = self.look.is_none_or(|look| {
            distance < 2.0 || look.dot(to / distance) > 75f32.to_radians().cos()
        });
        FaceLod::of(Some(distance), lod_distance, in_view)
    }

    fn report(&mut self, message: String) {
        if self.reported.insert(message.clone()) {
            self.errors.push(message);
        }
    }
}

/// The pose the clips make: the state machine's (each of its layers over
/// the ones under it, at `layer_weights`), or the rest pose without one,
/// then each of `bone_layers` over that. Reads nothing but its arguments,
/// so it runs on any thread.
/// `pose` with one transform per bone of `rig`: bones it hasn't got are
/// at rest, and any past the rig's are left out.
fn fitted(pose: &[BoneTransform], rig: &Rig) -> axcenity_assets::Pose {
    let mut fitted = rig.rest_pose();
    for (slot, transform) in fitted.iter_mut().zip(pose) {
        *slot = *transform;
    }
    fitted
}

fn pose_of(
    machine: Option<&RunningMachine>,
    rig: &Rig,
    parameters: &BTreeMap<String, Parameter>,
    layer_weights: &[f32],
    bone_layers: &[Layer],
) -> axcenity_assets::Pose {
    let mut pose = match machine {
        Some(machine) => {
            let mut pose = machine.machine.pose(&machine.compiled, rig, parameters);
            // Each layer over the ones under it, the last on top.
            for ((layer, run), &weight) in machine
                .compiled
                .layers()
                .iter()
                .zip(&machine.layers)
                .zip(layer_weights)
            {
                if weight <= 0.0 {
                    continue;
                }
                let (over, cover) = run.layer_pose(&layer.machine, rig, parameters);
                layer.mix(&mut pose, &over, &cover, weight, rig);
            }
            pose
        }
        None => rig.rest_pose(),
    };
    for layer in bone_layers {
        let mut over = rig.rest_pose();
        layer.clip.sample(layer.phase, rig, &mut over);
        for (bone, moved) in layer.clip.animated_bones().iter().enumerate() {
            let allowed = layer
                .mask
                .as_ref()
                .is_none_or(|mask| mask.get(bone).copied().unwrap_or(false));
            if *moved
                && allowed
                && let (Some(under), Some(over)) = (pose.get_mut(bone), over.get(bone))
            {
                let weight = match &layer.fingers {
                    Some((fingers, weight)) if fingers.get(bone).copied().unwrap_or(false) => {
                        *weight
                    }
                    _ => layer.weight,
                };
                *under = under.lerp(over, weight);
            }
        }
    }
    pose
}

/// For each of `follower`'s blend shapes, the place of `leader`'s shape of
/// the same name, if it has one.
fn same_shapes(leader: &Model, follower: &Model) -> Arc<[Option<usize>]> {
    follower
        .morph_targets
        .iter()
        .map(|target| {
            leader
                .morph_targets
                .iter()
                .position(|leads| leads.name == target.name)
        })
        .collect()
}

/// Sets the follower MeshPart `part` (of skeleton `own`) where the
/// skeleton of its parent `leader` (of skeleton `rig`) puts it: the same
/// file space in the world, so the two files' meshes line up as they do in
/// the files. Its `Orientation` is the leader's, its `Size` and `Position`
/// what its own fit needs. Written only when they differ, so a follower
/// moved with its leader is left alone.
fn place_follower(world: &mut World, leader: InstanceId, rig: &Rig, part: InstanceId, own: &Rig) {
    let Some(file_space) = ragdoll::placement(world, leader, rig) else {
        return;
    };
    let Some(orientation) = world
        .get(leader)
        .and_then(|instance| instance.property("Orientation"))
        .and_then(Value::as_vector3)
    else {
        return;
    };
    let wanted = file_space * own.fit.inverse();
    let (scale, _, translation) = wanted.to_scale_rotation_translation();
    if !scale.is_finite() || !translation.is_finite() {
        return;
    }
    let size = Vector3::new(scale.x.abs(), scale.y.abs(), scale.z.abs());
    let position = Vector3::new(translation.x, translation.y, translation.z);
    for (name, value) in [
        ("Size", size),
        ("Position", position),
        ("Orientation", orientation),
    ] {
        let now = world
            .get(part)
            .and_then(|instance| instance.property(name))
            .and_then(Value::as_vector3);
        let close = now.is_some_and(|now| {
            (now.x - value.x).abs() < 1e-4
                && (now.y - value.y).abs() < 1e-4
                && (now.z - value.z).abs() < 1e-4
        });
        if !close {
            let _ = world.set_property(part, name, Value::Vector3(value));
        }
    }
}

/// The model of `owner` if it's a MeshPart whose model is loaded.
pub(crate) fn mesh_model(world: &World, assets: &Assets, owner: InstanceId) -> Option<Arc<Model>> {
    let part = world.get(owner)?;
    if part.class() != ClassName::MeshPart {
        return None;
    }
    let mesh_id = part.property("MeshId").and_then(Value::as_str)?;
    // Like drawing, this never waits: a model still loading has no pose yet.
    let Slot::Ready(model) = assets.model_slot(mesh_id) else {
        return None;
    };
    Some(model)
}

/// The phase of a clip `duration` seconds long at `time` seconds: a loop
/// goes round (the very end of a pass holds its last frame), otherwise it
/// holds at either end.
fn phase_at(time: f64, duration: f64, looping: bool) -> f64 {
    let phase = time / duration.max(1e-9);
    if !phase.is_finite() {
        return 0.0;
    }
    if looping {
        let through = phase.rem_euclid(1.0);
        if through == 0.0 && phase > 0.0 {
            1.0
        } else {
            through
        }
    } else {
        phase.clamp(0.0, 1.0)
    }
}

/// The events `clip` passes from `from` to `to` seconds of playback.
fn events_between(clip: &Clip, from: f64, to: f64, looping: bool) -> Vec<String> {
    let duration = clip.duration();
    let (mut a, mut b) = (from / duration, to / duration);
    if !looping {
        a = a.clamp(0.0, 1.0);
        b = b.clamp(0.0, 1.0);
        // The very end counts as passed when a clip that doesn't loop stops there.
        if b >= 1.0 {
            b = 1.0 + 1e-9;
        }
    }
    clip.events_between(a, b)
}

/// Moves and turns the MeshPart `part` by root `motion` (in its model's
/// file space): fitted into the model's box, stretched by the part's `Size`,
/// then turned with the part. The turn is around the world's up.
/// What a face's reactions read of the character `owner` is in: where it
/// is, its Health, the gravity and whether it's a ragdoll now.
fn react_body(world: &World, owner: InstanceId, running: &Running) -> crate::face_react::Body {
    // The nearest Health: in the MeshPart or the character around it.
    let health = std::iter::successors(Some(owner), |&id| world.get(id)?.parent())
        .take_while(|&id| id != world.workspace())
        .find_map(|id| {
            world.get(id)?.children().iter().find_map(|&child| {
                let child = world.get(child)?;
                (child.class() == ClassName::Health)
                    .then(|| child.property("Health").and_then(Value::as_number))
                    .flatten()
            })
        });
    let moving = world
        .get(owner)
        .and_then(|part| {
            part.children().iter().copied().find(|&child| {
                world
                    .get(child)
                    .is_some_and(|child| child.class() == ClassName::Animator)
            })
        })
        .and_then(|animator| world.animator(animator)?.movement);
    crate::face_react::Body {
        at: ik_control::frame_of(world, owner).map(|frame| frame.position),
        health,
        pace: crate::pace::Pace::of(world, owner),
        moving: moving.map(|frame| frame.kind),
        own_velocity: moving.map(|frame| crate::ragdoll::to_vec3(frame.velocity)),
        ragdoll: running.ragdoll.on,
    }
}

fn move_by_root_motion(world: &mut World, part: InstanceId, rig: &Rig, motion: RootMotion) {
    if motion == RootMotion::default() {
        return;
    }
    let Some(instance) = world.get(part) else {
        return;
    };
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    let (Some(position), Some(orientation), Some(size)) =
        (vector("Position"), vector("Orientation"), vector("Size"))
    else {
        return;
    };
    // Orientation is degrees, applied around Z, then X, then Y.
    let rotation = Quat::from_euler(
        EulerRot::YXZ,
        orientation.y.to_radians(),
        orientation.x.to_radians(),
        orientation.z.to_radians(),
    );
    let fitted = rig.fit.transform_vector3(motion.travel);
    let moved = rotation * (fitted * Vec3::new(size.x, size.y, size.z));
    if !moved.is_finite() || !motion.yaw.is_finite() {
        return;
    }
    let position = Vector3::new(
        position.x + moved.x,
        position.y + moved.y,
        position.z + moved.z,
    );
    let turned = Vector3::new(
        orientation.x,
        orientation.y + motion.yaw.to_degrees(),
        orientation.z,
    );
    let _ = world.set_property(part, "Position", Value::Vector3(position));
    if motion.yaw != 0.0 {
        let _ = world.set_property(part, "Orientation", Value::Vector3(turned));
    }
}

/// The phase a stop playing at `before` moves on to over `dt` so its feet
/// glide as far as `body` goes (`steps::Brakes::matched`).
fn matched_stop(
    running: &mut RunningMachine,
    compiled: &Compiled,
    rig: &Rig,
    parameters: &crate::Parameters,
    before: Playing,
    dt: f64,
    body: Body,
) -> Option<f64> {
    let state = before.state;
    compiled
        .file
        .state(compiled.state_name(state))?
        .other_foot
        .as_ref()?;
    let brakes = running
        .brakes
        .entry(state)
        .or_insert_with(|| {
            let anatomy = crate::anatomy::Anatomy::of(rig)?;
            crate::steps::brakes(compiled, rig, &anatomy, parameters, state).map(Arc::new)
        })
        .clone()?;
    let duration = compiled.duration(state, parameters);
    if !(duration.is_finite() && duration > 0.0) {
        return None;
    }
    let per_unit = (rig.fit.transform_vector3(brakes.ahead) * body.size).length();
    let went = (body.speed > 0.05).then(|| body.speed * dt as f32 / per_unit.max(1e-6));
    brakes.matched(before.phase, dt / duration, went)
}

/// How a switch to `to` keeps in step with the feet (`steps`): the phase
/// a walk or a stop starts at, the blend a stop takes, and the stop on
/// the other foot played instead of `to`.
#[derive(Clone, Copy, Debug, Default)]
struct InStep {
    phase: Option<f64>,
    blend: Option<f64>,
    state: Option<usize>,
}

/// How a character's body goes across the ground as a state is switched
/// to: its speed (units a second), how quickly it's slowing (units a
/// second each second) and its MeshPart's size (the rig's units to the
/// World's).
#[derive(Clone, Copy, Debug)]
struct Body {
    speed: f32,
    slowing: f32,
    size: Vec3,
}

/// The most seconds a stop blends in over, waiting for the foot to come
/// down: a foot far from it is put down short, as a person stopping does.
const BRAKE_BLEND: f64 = 0.25;
/// The fewest seconds a stop blends in over.
const BRAKE_SOONEST: f64 = 0.06;

fn in_step(
    compiled: &Compiled,
    rig: &Rig,
    parameters: &crate::Parameters,
    machine: &Machine,
    to: usize,
    (blend, body): (Option<f64>, Option<Body>),
) -> Option<InStep> {
    let def = |state: usize| compiled.file.state(compiled.state_name(state));
    let walks = |state: usize| def(state).is_some_and(|def| def.heading.is_some());
    let from = match machine.fade {
        Some(fade) if fade.weight() < 0.5 => fade.from,
        _ => machine.current,
    };
    let from_walk = blend.is_none() && walks(from.state);
    let stops = from_walk && def(to).is_some_and(|def| def.ends_walk);
    let other_foot = def(to)
        .and_then(|def| def.other_foot.as_deref())
        .and_then(|name| compiled.state_index(name))
        .filter(|_| from_walk);
    if !walks(to) && !stops && other_foot.is_none() {
        return None;
    }
    let anatomy = crate::anatomy::Anatomy::of(rig)?;
    let mut stepped = InStep::default();
    if let Some(other) = other_foot {
        // Brake on the foot the walk brings down next: the one ahead when
        // its feet are furthest apart.
        let until = crate::steps::until_down(compiled, rig, &anatomy, parameters, from);
        let swinging = match until {
            Some(until) => {
                crate::steps::apart_in(compiled, rig, &anatomy, parameters, from, until)?
            }
            None => crate::steps::swinging(compiled, rig, &anatomy, parameters, from)?,
        };
        // Blend in as it comes down, or put it down short.
        let until = until
            .unwrap_or(BRAKE_BLEND)
            .clamp(BRAKE_SOONEST, BRAKE_BLEND);
        stepped.blend = Some(until);
        // Where the body still goes from `seconds` on, in the rig's units.
        let still = |seconds: f64| {
            body.filter(|body| body.slowing > 0.0).map(|body| {
                let per_unit = (rig.fit.transform_vector3(anatomy.ahead) * body.size).length();
                let left = (body.speed - body.slowing * seconds as f32).max(0.0);
                left * left / (2.0 * body.slowing) / per_unit.max(1e-6)
            })
        };
        // Each braking step glides from as the walk's foot comes down.
        let off = |brake: &crate::steps::Brake| Some((brake.glide - still(until)?).abs());
        let chosen = [to, other]
            .into_iter()
            .filter_map(|state| {
                let brakes = crate::steps::brakes(compiled, rig, &anatomy, parameters, state)?;
                Some(brakes.steps.into_iter().map(move |brake| (state, brake)))
            })
            .flatten()
            .filter(|(_, brake)| brake.foot.signum() == swinging.signum())
            .filter_map(|(state, brake)| Some((state, brake, off(&brake)?)))
            .min_by(|a, b| a.2.total_cmp(&b.2));
        match chosen {
            Some((state, brake, _)) => {
                let duration = compiled.duration(state, parameters);
                // It plays on as it blends in, so the foot comes down as
                // the walk's does; before its first pose, it holds it.
                let ahead = if duration > 0.0 {
                    until / duration
                } else {
                    0.0
                };
                stepped.phase = Some(if brake.phase == 0.0 {
                    -ahead
                } else {
                    (brake.phase - ahead).max(0.0)
                });
                stepped.state = (state != to).then_some(state);
            }
            None => {
                // Not knowing how the body goes: the stop starts with the
                // foot ahead that comes down next.
                let braking = crate::steps::braking_foot(compiled, rig, &anatomy, parameters, to)?;
                if swinging.signum() != braking.signum() {
                    stepped.state = Some(other);
                }
            }
        }
    } else if walks(to) {
        let now = machine.pose(compiled, rig, parameters);
        stepped.phase = crate::steps::start_phase(compiled, rig, &anatomy, parameters, to, &now);
    } else {
        stepped.blend = Some(
            crate::steps::until_together(compiled, rig, &anatomy, parameters, from)
                .unwrap_or(DEFAULT_BLEND)
                .clamp(crate::steps::LEAST, crate::steps::MOST),
        );
    }
    Some(stepped)
}

/// How fast a held stride (`AnimatorState::stride_hold`) plays on once
/// its foot is out ahead: the legs go on scissoring slowly rather than
/// freezing.
const HELD_STRIDE_RATE: f64 = 0.2;

/// Where a held stride plays, gone on from `was` toward `now` (in passes),
/// and whether it's held: on, up to the next half pass, where the default
/// walk and run takes have a foot out ahead, and from there (`held`) on at
/// [`HELD_STRIDE_RATE`].
fn held_stride(was: f64, now: f64, held: bool) -> (f64, bool) {
    if held {
        return (was + (now - was).max(0.0) * HELD_STRIDE_RATE, true);
    }
    let next = ((was * 2.0).floor() + 1.0) * 0.5;
    if now >= next {
        (next, true)
    } else {
        (now, false)
    }
}

/// `AXCENITY_SLOW_STEPS`' timing of an update's parts: each part slower
/// than the limit is printed.
struct SlowParts(Option<(f64, std::time::Instant)>);

impl SlowParts {
    fn new() -> Self {
        Self(crate::slow_steps_ms().map(|limit| (limit, std::time::Instant::now())))
    }

    fn lap(&mut self, name: &str) {
        if let Some((limit, since)) = &mut self.0 {
            let ms = since.elapsed().as_secs_f64() * 1000.0;
            if ms > *limit {
                eprintln!("slow animators part {name}: {ms:.1} ms");
            }
            *since = std::time::Instant::now();
        }
    }
}

#[cfg(test)]
mod eased_fade_tests {
    use super::*;

    /// A track's blend eases out of the weight it had and into its target
    /// (smoothstep), ending exactly there, and a fade that changes target
    /// part way starts again from where it was.
    #[test]
    fn a_fade_eases_out_of_one_weight_and_into_the_next() {
        let track = World::new().workspace();
        let mut fades = HashMap::new();
        let mut weight = 0.0;
        let mut seen = Vec::new();
        for _ in 0..10 {
            let before = weight;
            weight = f64::min(weight + 0.1, 1.0);
            seen.push(eased_weight(&mut fades, track, (before, weight), 1.0));
        }
        assert!(seen[0] < 0.05, "it starts slowly: {seen:?}");
        assert!((seen[4] - 0.5).abs() < 1e-6, "halfway at half: {seen:?}");
        assert!(seen.windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(seen[9], 1.0);
        assert!(fades.is_empty(), "a fade that's done is let go");
        // Down to a light weight: from 1 to 0.45, ending on it.
        let mut weight = 1.0;
        let mut last = 1.0;
        while weight > 0.45 {
            let before = weight;
            weight = f64::max(weight - 0.05, 0.45);
            last = eased_weight(&mut fades, track, (before, weight), 0.45);
        }
        assert!((last - 0.45).abs() < 1e-6);
        // Turned back part way: the new fade starts from the weight then.
        let (before, weight) = (0.45, 0.55);
        let a = eased_weight(&mut fades, track, (before, weight), 1.0);
        assert!(
            a > 0.45 && a < 0.55,
            "eases out of 0.45, slower than the weight: {a}"
        );
    }
}
