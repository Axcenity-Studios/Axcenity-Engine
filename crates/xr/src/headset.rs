//! Headsets: where tracked frames come from.
//!
//! A real headset (OpenXR, phase XR2) and [`Replay`] (frames from a take
//! file or from code) both give frames through [`Headset`], so the recorder,
//! the solver and the editor's live preview never know which one they have.
//! Replay is what lets everything run in tests without a headset.

use axcenity_assets::{XrTakeError, XrTakeFile};

use crate::frame::{RAW_LAYOUT, TrackedFrame, unpack_all};

/// What a headset can track. The Mocap panel shows these as ticks, so a
/// missing part shows before anything is recorded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tracks {
    pub head: bool,
    /// Hands without controllers (OpenXR `XR_EXT_hand_tracking`).
    pub hands: bool,
    /// Every finger joint, not only the hand.
    pub fingers: bool,
    /// The body below the head (Meta's `XR_FB_body_tracking` and the like).
    pub body: bool,
    pub controllers: bool,
}

/// What a headset is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeadsetInfo {
    /// The OpenXR runtime's name, such as `WiVRn` or `Oculus`, or `Replay`.
    pub runtime: String,
    /// The headset's name as the runtime gives it, such as `Meta Quest 3`.
    pub system: String,
    pub tracks: Tracks,
}

/// Something that tracks a wearer.
pub trait Headset: Send {
    fn info(&self) -> HeadsetInfo;

    /// The frames tracked since the last call, oldest first.
    fn poll(&mut self) -> Vec<TrackedFrame>;
}

/// A headset that plays back frames it was given: from a take file
/// ([`Replay::from_file`]) or made by code (`synth`). Time moves only
/// when [`advance`](Self::advance) says, so a test decides exactly which
/// frames each [`poll`](Headset::poll) gives.
#[derive(Clone, Debug, Default)]
pub struct Replay {
    frames: Vec<TrackedFrame>,
    /// The next frame to give.
    next: usize,
    /// Seconds played so far.
    clock: f64,
    /// Start again from the first frame after the last.
    pub looping: bool,
    info: HeadsetInfo,
}

impl Replay {
    /// Plays `frames`, which must be in time order.
    pub fn new(frames: Vec<TrackedFrame>) -> Self {
        let tracks = Tracks {
            head: frames.iter().any(|frame| frame.head.is_some()),
            hands: frames
                .iter()
                .any(|frame| frame.hands.iter().any(Option::is_some)),
            fingers: frames
                .iter()
                .any(|frame| frame.hands.iter().any(Option::is_some)),
            body: false,
            controllers: frames
                .iter()
                .any(|frame| frame.controllers.iter().any(Option::is_some)),
        };
        Self {
            frames,
            next: 0,
            clock: 0.0,
            looping: false,
            info: HeadsetInfo {
                runtime: "Replay".to_owned(),
                system: String::new(),
                tracks,
            },
        }
    }

    /// Plays a take file's raw frames.
    pub fn from_file(file: &XrTakeFile) -> Result<Self, XrTakeError> {
        let frames = unpack_all(&file.raw.layout, &file.raw.values).ok_or_else(|| {
            XrTakeError::Damaged(format!(
                "its frames are in layout `{}`, not `{RAW_LAYOUT}`",
                file.raw.layout
            ))
        })?;
        let mut replay = Self::new(frames);
        replay.info.system = file.recorded.system.clone();
        Ok(replay)
    }

    /// Moves the clock on by `seconds`.
    pub fn advance(&mut self, seconds: f64) {
        self.clock += seconds.max(0.0);
    }

    /// How long the frames last.
    pub fn duration(&self) -> f64 {
        self.frames.last().map_or(0.0, |frame| frame.time)
    }

    pub fn frames(&self) -> &[TrackedFrame] {
        &self.frames
    }
}

impl Headset for Replay {
    fn info(&self) -> HeadsetInfo {
        self.info.clone()
    }

    fn poll(&mut self) -> Vec<TrackedFrame> {
        let mut out = Vec::new();
        let duration = self.duration();
        loop {
            while let Some(frame) = self.frames.get(self.next)
                && frame.time <= self.clock
            {
                out.push(frame.clone());
                self.next += 1;
            }
            // Played to the end: go round again, if looping, with the clock
            // carried over so no time is lost.
            if self.looping && self.next >= self.frames.len() && duration > 0.0 {
                if self.clock <= duration {
                    break;
                }
                self.clock -= duration;
                self.next = 0;
                // The first frame of the next round is at the end of this
                // one, already given.
                if self.frames.first().is_some_and(|frame| frame.time <= 0.0) {
                    self.next = 1;
                }
            } else {
                break;
            }
        }
        out
    }
}
