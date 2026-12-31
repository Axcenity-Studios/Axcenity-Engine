//! Axcenity animation: what plays animation on Parts, Models, UI and
//! skinned MeshParts.
//!
//! - [`files`]: the clip (`*.anim.json`) and state machine
//!   (`*.statemachine.json`) files in a project.
//! - [`Clip`]: a clip ready to play: its property tracks, and on a skeleton
//!   its linked take and bone tracks.
//! - [`convert_to_keys`] and the other bone helpers: how a bone track
//!   names its bone and stores its transform, and baking a take into keys.
//! - [`ik`]: turning the bones above a joint so it reaches a point
//!   (Move with IK and pins in the Animation tab), keeping bone lengths.
//! - [`ease`] and [`cubic_bezier`]: how an eased or Bezier key moves to the
//!   next one, shared with tweens.
//! - [`Compiled`] and [`Machine`]: a state machine made ready to run, and
//!   what runs it (which state plays, and blends between them), with its
//!   layers ([`CompiledLayer`]) and 2D blend spaces ([`blend_space_weights`]).
//! - [`inertialize`]: hiding a switch between poses by letting each bone's
//!   offset die away on a spring, for inertial transitions (MM1).
//! - [`trajectory`]: a character's predicted path from where it means to
//!   go, on springs (MM2).
//! - [`motion_set`] and [`motion_db`]: a Motion Set (`*.motionset.json`,
//!   the clips motion matching picks from) and its database of every
//!   frame's features, with the search and the disk cache (MM3).
//! - [`motion_match`]: what a Motion Matching state plays, its searches and
//!   jumps (MM4).
//! - [`Animators`]: runs every Animator, AnimationTrack and played Animation
//!   in a world each frame, posing skeletons ([`Poses`]) and setting keyed
//!   properties; owned by the host like physics.
//!
//! - [`sequence`]: cutscene sequences (`*.sequence.json`) and putting a
//!   world where one has it at a time, shared by the editor's preview and
//!   the Sequence Instance.
//! - `ik_control` and `feet`: an IKControl and a character's FootPlacement
//!   turning bones during the game, after the Animator and before drawing.
//! - [`speech`] and [`pronounce`]: a spoken line (typed, recorded or
//!   both) made into a lip sync with the moments the face reacts to.
//! - [`strike`]: where an attack's striking parts go through its clip, its
//!   hit window, and swept capsule contacts (hand combat).
//! - [`ragdoll`]: building a Ragdoll's capsules and joints from a skeleton,
//!   and the pose its bodies give the bones while physics moves them.
//!
//! Poses come from `assets` ([`axcenity_assets::Model::pose`]); `scene`
//! draws them.

pub mod anatomy;
mod animators;
mod blend_space;
pub mod arms_clear;
pub mod body_capsules;
pub mod body_reach;
mod body_shape;
mod bones;
mod cleanup;
mod clip;
mod controller;
pub mod correctives;
mod easing;
pub mod environment;
mod face;
mod face_life;
mod face_play;
mod face_react;
mod face_world;
mod feet;
mod floor;
mod hands;
mod hang_legs;
mod landing_give;
pub mod files;
pub mod garment_cloth;
pub mod garment_layers;
pub mod heading_turn;
mod head_turn;
pub mod hit_reaction;
pub mod ik;
mod ik_control;
pub mod inertialize;
mod lean;
mod pace;
pub mod limb;
pub mod line_mood;
mod lip_sync;
mod live_identity;
mod look_around;
mod measure;
pub mod motion_db;
pub mod motion_match;
pub mod motion_set;
pub mod pronounce;
mod property_clip;
pub mod ragdoll;
mod retarget;
pub mod sequence;
mod sockets;
pub mod speech;
pub mod steps;
pub mod strike;
mod threads;
pub mod trajectory;
pub mod twist;

pub use animators::{
    AnimatorEvent, AnimatorView, Animators, FadeView, FiredView, LayerView, LoadedClip,
    MachineView, MatchView, PlayingView, Poses, load_clip, read_retarget_profile,
    read_state_machine,
};
pub use blend_space::{blend_space_weights, triangulate};
pub use body_shape::{BODY_SLIDERS, BodyShape};
pub use bones::{
    bone_from_numbers, bone_numbers, bone_paths, convert_to_keys, convert_to_keys_with, find_bone,
    pose_bones, take_bones,
};
pub use cleanup::{
    Mirrored, PoseMirror, Tolerance, fix_loop_seam, mirror, partners, reduce_keys, retime, smooth,
};
pub use clip::{Clip, RootMotion};
pub use controller::{
    Advanced, Compiled, CompiledLayer, Fade, Inertia, Machine, Parameters, Playing, bone_mask,
    exit_reached, holds,
};
pub use easing::{DEFAULT_BEZIER, Easing, EasingDirection, EasingStyle, cubic_bezier, ease};
pub use face::{
    BUILT_IN_FACE_PROFILES, FaceBoneRole, FaceProblem, FaceRig, GazeAim, built_in_face_profile,
    check_face, choose_face_profile, face_point, pose_face,
};
pub use face_play::{
    BUILT_IN_EXPRESSIONS, FaceLod, LID_ATTRIBUTES, built_in_expression, expression_names,
    find_expression,
};
pub use feet::{GroundHit, GroundProbe};
pub use files::{
    ANIMATIONS_FOLDER, ANY_STATE, BlendChild, BlendMode, BlendSpace, BlendSpaceChild, BlendTree,
    CLIP_EXTENSION, ClipEvent, ClipFile, Condition, DEFAULT_BLEND, FileError, Interp, LayerDef,
    LayerMode, Motion, MotionMatching, MoveBy, ParameterDef, PropertyKeyframe, PropertyName,
    PropertyTrack, ReturnDef, ReturnWhen, SHARED_FOLDER, STATE_MACHINE_EXTENSION, StateDef,
    StateMachineFile, TagFilter, TakeLink, Test, TransitionDef, blend_weights, with_returns,
};
pub use lip_sync::{
    CompiledVisemes, LipStyle, LipTiming, default_viseme_map, find_viseme_map, lip_sync_from_audio,
    lip_sync_from_phonemes, phoneme_viseme, viseme_weights,
};
pub use live_identity::{IDENTITY, identity_key, set_identity_key};
pub use measure::{
    Measures, centimetres, feet_and_inches, height_for, measure as measure_body, parse_length,
};
pub use property_clip::{
    Applied, EvaluatedProperty, Placement, PropertyClip, apply_evaluated, blend_evaluated,
    current_numbers, model_pivot, numbers_of, part_pivot, pivot_offset_of, reach_path,
    reaches_outside, resolve_target, sample_time, sample_track, target_path, value_from_numbers,
};
pub use retarget::{
    Digit, HipsTravel, HumanBone, HumanoidMap, RETARGET_EXTENSION, ROLE_COUNT, RetargetProfile,
    RigProblem, RigReport, RoleSetting, Segment, Severity, Side, check_pair, check_rig,
    is_retarget_profile, rest_arm_angle,
};
pub use sockets::SOCKET_BONE;
pub use threads::{MAX_THREADS as ANIM_MAX_THREADS, ThreadTimes};

// Facial LOD's counters (F7a), kept apart from the list above so pull
// requests that add to that list don't conflict with this one.
pub use animators::FaceStats;

// Face capture's head turn (`head_turn.rs`), also kept apart.
pub use head_turn::HeadTurn;

#[cfg(test)]
mod body_capsules_tests;
#[cfg(test)]
mod body_reach_tests;
#[cfg(test)]
mod face_capture_tests;
#[cfg(test)]
mod face_tests;
#[cfg(test)]
mod garment_cloth_tests;
#[cfg(test)]
mod heading_turn_tests;
#[cfg(test)]
mod hit_reaction_tests;
#[cfg(test)]
mod hold_tests;
#[cfg(test)]
mod ik_control_tests;
#[cfg(test)]
mod inertial_tests;
#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod limb_tests;
#[cfg(test)]
mod motion_db_tests;
#[cfg(test)]
mod motion_match_tests;
#[cfg(test)]
mod motion_tuning_tests;
#[cfg(test)]
mod state_machine_tests;
#[cfg(test)]
mod strike_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trajectory_tests;

#[cfg(test)]
mod format_pins;

/// `AXCENITY_SLOW_STEPS=<ms>`, read once: a measuring switch. Each frame
/// step, drawing section and garment cloth start that takes longer than
/// this many milliseconds is printed, to name what a stutter is.
pub fn slow_steps_ms() -> Option<f64> {
    static LIMIT: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *LIMIT.get_or_init(|| {
        std::env::var("AXCENITY_SLOW_STEPS")
            .ok()
            .and_then(|ms| ms.trim().parse::<f64>().ok())
            .filter(|ms| *ms >= 0.0)
    })
}
