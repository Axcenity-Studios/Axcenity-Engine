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
//! - [`take_file`]: a take and its raw frames as an `.xrtake` file
//!   ([`XrTakeFile`](axcenity_assets::XrTakeFile)).
//!
//! The design and its phases: `docs/research/xr/README.md`.

pub mod frame;
mod headset;
pub mod mirror;
#[cfg(feature = "openxr")]
pub mod openxr;
mod recorder;
mod solve;
pub mod synth;

pub use frame::{Controller, HAND_JOINTS, Hand, HandJoint, HandSide, Pose, TrackedFrame};
pub use headset::{Headset, HeadsetInfo, Replay, Tracks};
pub use mirror::{Mirror, mirrored};
pub use recorder::Recorder;
pub use solve::{Calibration, SolveError, Solver};

use axcenity_assets::{Take, XrRaw, XrRecorded, XrTakeFile};

/// The frame rate takes are solved at unless asked otherwise.
pub const TAKE_FRAME_RATE: f32 = 60.0;

/// How a take was solved from its frames: kept in the take file, so the
/// same take (or its other-handed twin) can be solved again.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SolveSettings {
    /// Lines the (mirrored, when `mirrored`) frames up with the character.
    pub calibration: Calibration,
    /// The frames were mirrored before solving ([`mirrored`]): a
    /// left-handed recording solved as right-handed, or the reverse. The
    /// file's raw frames are always as recorded.
    #[serde(default)]
    pub mirrored: bool,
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

/// Solves `frames` (as recorded, times from 0) into a take named `name`,
/// mirrored first when `mirrored`. The wearer faces the way the first
/// tracked head looks and is sized by `eye_height` (metres; the
/// recording's [`standing_eye_height`] when `None`). `None` when no frame
/// has a head to calibrate on.
pub fn solve(
    solver: &Solver,
    name: &str,
    frames: &[TrackedFrame],
    mirrored: bool,
    eye_height: Option<f32>,
    frame_rate: f32,
) -> Option<(Take, SolveSettings)> {
    let mirrored_frames;
    let frames = if mirrored {
        mirrored_frames = mirror::mirrored(frames);
        &mirrored_frames
    } else {
        frames
    };
    let eye_height = eye_height.or_else(|| standing_eye_height(frames))?;
    let calibration = frames
        .iter()
        .find_map(|frame| Calibration::standing_at(frame, solver, eye_height))?;
    let take = solver.take(name, frames, &calibration, frame_rate);
    Some((
        take,
        SolveSettings {
            calibration,
            mirrored,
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
mod tests;
