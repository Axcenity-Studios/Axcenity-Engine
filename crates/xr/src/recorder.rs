//! Recording: keeping the frames between Record and Stop.

use crate::frame::TrackedFrame;
use crate::headset::Headset;

/// Keeps the frames a headset gives while recording, with times counted
/// from the first one, ready for [`Solver::take`](crate::Solver::take).
#[derive(Clone, Debug, Default)]
pub struct Recorder {
    frames: Vec<TrackedFrame>,
    recording: bool,
    /// The headset's time of the first frame kept.
    start: Option<f64>,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a new recording, dropping any frames not yet taken.
    pub fn start(&mut self) {
        self.frames.clear();
        self.start = None;
        self.recording = true;
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    /// Keeps `frame` if recording.
    pub fn push(&mut self, frame: &TrackedFrame) {
        if !self.recording {
            return;
        }
        let start = *self.start.get_or_insert(frame.time);
        let mut frame = frame.clone();
        frame.time = (frame.time - start).max(0.0);
        // A frame from before the last one (a runtime hiccup) is dropped,
        // so times only go forward.
        if self
            .frames
            .last()
            .is_some_and(|last| frame.time < last.time)
        {
            return;
        }
        self.frames.push(frame);
    }

    /// Polls `headset` and keeps what it gives (if recording). Returns the
    /// newest frame, for a live preview, whether recording or not.
    pub fn poll(&mut self, headset: &mut dyn Headset) -> Option<TrackedFrame> {
        let frames = headset.poll();
        for frame in &frames {
            self.push(frame);
        }
        frames.into_iter().last()
    }

    /// Seconds recorded so far.
    pub fn seconds(&self) -> f64 {
        self.frames.last().map_or(0.0, |frame| frame.time)
    }

    /// Stops recording and hands over the frames, times from 0.
    pub fn stop(&mut self) -> Vec<TrackedFrame> {
        self.recording = false;
        self.start = None;
        std::mem::take(&mut self.frames)
    }
}
