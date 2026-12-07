//! Axcenity XR: headsets as the engine's own input, starting with motion
//! capture.
//!
//! Phase XR1 (this crate today) is everything below the OpenXR line, all
//! of it testable without a headset:
//!
//! - [`TrackedFrame`]: one moment of tracking (head, 26 joints a hand,
//!   controllers), in OpenXR's tracking space ([`frame`]).
//! - [`Headset`]: where frames come from. [`Replay`] plays a take file or
//!   frames made by code; the OpenXR headset arrives in XR2.
//! - [`Recorder`]: the frames between Record and Stop.
//! - [`Solver`]: frames onto a humanoid rig as an ordinary
//!   [`Take`](axcenity_assets::Take), so clips link to it, retarget it and
//!   convert it to keys like any FBX take. [`Calibration`] lines the wearer
//!   up with the character.
//! - [`take_file`]: a take and its raw frames as an `.xrtake` file
//!   ([`XrTakeFile`](axcenity_assets::XrTakeFile)).
//!
//! The design and its phases: `docs/research/xr/README.md`.

pub mod frame;
mod headset;
mod recorder;
mod solve;
pub mod synth;

pub use frame::{Controller, HAND_JOINTS, Hand, HandJoint, HandSide, Pose, TrackedFrame};
pub use headset::{Headset, HeadsetInfo, Replay, Tracks};
pub use recorder::Recorder;
pub use solve::{Calibration, SolveError, Solver};

use axcenity_assets::{Take, XrRaw, XrRecorded, XrTakeFile};

/// The frame rate takes are solved at unless asked otherwise.
pub const TAKE_FRAME_RATE: f32 = 60.0;

/// A take file holding `take` (solved from `frames`), the frames
/// themselves, and the calibration it was solved with.
pub fn take_file(
    take: Take,
    frames: &[TrackedFrame],
    recorded: XrRecorded,
    calibration: &Calibration,
) -> XrTakeFile {
    XrTakeFile {
        recorded,
        raw: XrRaw {
            layout: frame::RAW_LAYOUT.to_owned(),
            stride: frame::RAW_STRIDE as u32,
            values: frame::pack_all(frames),
        },
        settings: serde_json::json!({ "calibration": calibration }),
        take,
    }
}

/// The calibration a take file was solved with, if it says.
pub fn file_calibration(file: &XrTakeFile) -> Option<Calibration> {
    serde_json::from_value(file.settings.get("calibration")?.clone()).ok()
}

#[cfg(test)]
mod tests;
