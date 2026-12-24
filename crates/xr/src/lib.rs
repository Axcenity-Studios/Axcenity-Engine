//! Axcenity XR: headsets as the engine's own input, starting with motion
//! capture.
//!
//! Everything but the OpenXR headset is testable without a headset:
//!
//! - [`TrackedFrame`]: one moment of tracking (head, 26 joints a hand,
//!   controllers), in OpenXR's tracking space ([`frame`]).
//! - [`Headset`]: where frames come from. [`Replay`] plays a take file or
//!   frames made by code; `openxr::OpenXrHeadset` (feature `openxr`)
//!   reads a real headset through the system's OpenXR runtime.
//! - [`Recorder`]: the frames between Record and Stop.
//! - [`Solver`]: frames onto a humanoid rig as an ordinary
//!   [`Take`](axcenity_assets::Take), so clips link to it, retarget it and
//!   convert it to keys like any FBX take. [`Calibration`] lines the wearer
//!   up with the character.
//! - [`Mirror`]: a left-handed recording as a right-handed one (and
//!   back), mirrored before solving ([`solve`] with `mirrored`).
//! - [`hands`]: hands the headset can't see. [`GripLock`] holds a hand or
//!   some fingers in a captured shape; [`fill_gaps`] blends over stretches
//!   where a hand was lost and lists them as [`Gap`]s.
//! - [`body`]: whole-body tracking (torso, arms, estimated legs) solved
//!   onto the rig, and [`LimbLock`]s.
//! - [`take_file`]: a take and its raw frames as an `.xrtake` file
//!   ([`XrTakeFile`](axcenity_assets::XrTakeFile)).
//!
//! The design and its phases: `docs/research/xr/README.md`.

pub mod body;
mod contact;
pub mod controls;
pub mod frame;
pub mod hands;
mod headset;
pub mod hud;
pub mod mirror;
#[cfg(feature = "openxr")]
pub mod openxr;
mod recorder;
mod solve;
pub mod synth;

pub use body::{BodyShape, Limb, LimbLock, apply_limb_locks};
pub use frame::{
    ALL_BODY_JOINTS, ALL_JOINTS, BODY_JOINTS, Body, BodyJoint, Controller, HAND_JOINTS, Hand,
    HandJoint, HandSide, Pose, TrackedFrame,
};
pub use hands::{Gap, GripLock, HandShape, apply_locks, fill_gaps};
pub use headset::{Headset, HeadsetInfo, Replay, Tracks};
pub use mirror::{Mirror, mirrored};
pub use recorder::Recorder;
pub use solve::{Calibration, SolveError, Solver, Viewpoints, wrist_targets};

use axcenity_assets::{Take, XrRaw, XrRecorded, XrTakeFile};

/// The frame rate takes are solved at unless asked otherwise.
pub const TAKE_FRAME_RATE: f32 = 60.0;

/// How a take was solved from its frames: kept in the take file, so the
/// same take (or its other-handed twin) can be solved again.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SolveSettings {
    /// Lines the (mirrored, when `mirrored`) frames up with the character.
    pub calibration: Calibration,
    /// The frames were mirrored before solving ([`mirrored`]): a
    /// left-handed recording solved as right-handed, or the reverse. The
    /// file's raw frames are always as recorded.
    #[serde(default)]
    pub mirrored: bool,
    /// Grip locks put on the frames (as recorded) before solving.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locks: Vec<GripLock>,
    /// Limb locks put on the frames (as recorded) before solving.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limb_locks: Vec<LimbLock>,
    /// Where a hand wasn't seen and was filled in (as recorded: the
    /// wearer's own hands).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<Gap>,
    /// Which layers the take keys.
    #[serde(default)]
    pub parts: Parts,
}

/// The layers a take keys. The base is the head, body and arms (to the
/// wrists); the fingers and the legs are layers of their own, so a
/// fingers-only take (a grip, a trigger squeeze) can go on top of any body
/// animation, and estimated legs can be left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Parts {
    /// Head, spine, hips and arms, the hands turning at the wrists.
    pub body: bool,
    /// Every finger bone.
    pub fingers: bool,
    /// Thighs, shins, feet and toes (only moved with full-body tracking).
    #[serde(default = "yes")]
    pub legs: bool,
}

fn yes() -> bool {
    true
}

impl Default for Parts {
    fn default() -> Self {
        Self {
            body: true,
            fingers: true,
            legs: true,
        }
    }
}

/// What to do to a recording's frames before solving them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SolveOptions {
    /// Mirror them ([`mirrored`]), after locks and gap filling.
    pub mirrored: bool,
    /// The wearer's standing eye height in metres; the recording's
    /// [`standing_eye_height`] when `None`.
    pub eye_height: Option<f32>,
    /// Grip locks (as recorded), applied first.
    pub locks: Vec<GripLock>,
    /// Limb locks (as recorded), applied first.
    pub limb_locks: Vec<LimbLock>,
    /// Which layers to key.
    pub parts: Parts,
}

/// The wearer's standing eye height in a recording, in metres: the head's
/// height that only 5 % of the frames are above, so sitting, crouching
/// or bending for most of a take doesn't shrink it, and a moment on
/// tiptoe doesn't stretch it. `None` without a tracked head.
pub fn standing_eye_height(frames: &[TrackedFrame]) -> Option<f32> {
    let mut heights: Vec<f32> = frames
        .iter()
        .filter_map(|frame| Some(frame.head?.position.y))
        .collect();
    if heights.is_empty() {
        return None;
    }
    heights.sort_by(f32::total_cmp);
    let at = ((heights.len() - 1) as f32 * 0.95).round() as usize;
    Some(heights[at])
}

/// `frames` (as recorded) ready to solve: `locks` put on, then the
/// stretches where a hand wasn't seen filled in ([`fill_gaps`]). Returns
/// the frames and the stretches filled.
pub fn prepare(
    frames: &[TrackedFrame],
    locks: &[GripLock],
    limb_locks: &[LimbLock],
) -> (Vec<TrackedFrame>, Vec<Gap>) {
    let mut frames = frames.to_vec();
    apply_locks(&mut frames, locks);
    apply_limb_locks(&mut frames, limb_locks);
    let gaps = fill_gaps(&mut frames);
    (frames, gaps)
}

/// The character's hand length over the wearer's (seen in `frames`), kept
/// within half and twice: `None` when either can't be measured.
pub fn hand_scale(solver: &Solver, frames: &[TrackedFrame]) -> Option<f32> {
    let wearer = hands::wearer_hand_length(frames)?;
    let character: Vec<f32> = HandSide::BOTH
        .into_iter()
        .filter_map(|side| solver.hand_length(side))
        .collect();
    if character.is_empty() {
        return None;
    }
    let character = character.iter().sum::<f32>() / character.len() as f32;
    Some((character / wearer).clamp(0.5, 2.0))
}

/// Solves `frames` (as recorded, times from 0) into a take named `name`:
/// grip locks put on and lost hands filled in ([`prepare`]), then mirrored
/// when asked. The wearer faces the way the first tracked head looks and
/// is sized by the options' eye height. `None` when no frame has a head
/// to calibrate on.
pub fn solve(
    solver: &Solver,
    name: &str,
    frames: &[TrackedFrame],
    options: &SolveOptions,
    frame_rate: f32,
) -> Option<(Take, SolveSettings)> {
    let (mut frames, gaps) = prepare(frames, &options.locks, &options.limb_locks);
    if options.mirrored {
        frames = mirror::mirrored(&frames);
    }
    let eye_height = options
        .eye_height
        .or_else(|| standing_eye_height(&frames))?;
    let mut calibration = frames
        .iter()
        .find_map(|frame| Calibration::standing_at(frame, solver, eye_height))?;
    match hand_scale(solver, &frames) {
        // An eye height typed in is the wearer's word for their size.
        Some(hands) if options.eye_height.is_none() => calibration.size_by_hands(solver, hands),
        Some(hands) => calibration.hand_scale = hands,
        None => calibration.hand_scale = calibration.scale,
    }
    let mut take = solver.take(name, &frames, &calibration, frame_rate);
    let fingers = solver.finger_bone_names();
    let legs = solver.leg_bone_names();
    take.tracks.retain(|track| {
        if fingers.contains(&track.bone.as_str()) {
            options.parts.fingers
        } else if legs.contains(&track.bone.as_str()) {
            options.parts.legs
        } else {
            options.parts.body
        }
    });
    Some((
        take,
        SolveSettings {
            calibration,
            mirrored: options.mirrored,
            locks: options.locks.clone(),
            limb_locks: options.limb_locks.clone(),
            gaps,
            parts: options.parts,
        },
    ))
}

/// A take file holding `take` (solved from `frames`, as recorded, with
/// `settings`), the frames themselves, and the settings.
pub fn take_file(
    take: Take,
    frames: &[TrackedFrame],
    recorded: XrRecorded,
    settings: &SolveSettings,
) -> XrTakeFile {
    XrTakeFile {
        recorded,
        raw: XrRaw {
            layout: frame::RAW_LAYOUT.to_owned(),
            stride: frame::RAW_STRIDE as u32,
            values: frame::pack_all(frames),
        },
        settings: serde_json::to_value(settings).unwrap_or_default(),
        take,
    }
}

/// How a take file's take was solved, if it says.
pub fn file_settings(file: &XrTakeFile) -> Option<SolveSettings> {
    serde_json::from_value(file.settings.clone()).ok()
}

#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod hand_tests;
#[cfg(test)]
mod tests;
