//! Dynamic resolution (PI-4): a frame rate to hold, which the render scale
//! moves for while the GPU is what holds frames back.
//!
//! [`ResolutionSteer`] is the controller: fed each frame's GPU time (as
//! it comes back, a frame or two late) and the CPU's work, it lowers the
//! scale when the GPU takes longer than the target frame and raises it
//! again when it has room, between [`DynamicResolution::min_scale`] and
//! [`DynamicResolution::max_scale`]. It never lowers the scale for a
//! frame the CPU holds back (fewer pixels wouldn't make it sooner), steps
//! in [`SCALE_STEP`]s so the scene's targets aren't made again every
//! frame, and waits for a full window of readings at the new scale
//! before deciding again. The UI is always drawn at the output's size;
//! only the scene is scaled, then upscaled (FSR 1 EASU and RCAS below
//! 100%, as for a fixed render scale), so another upscaler can take that
//! pass's place.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::RENDER_SCALE_RANGE;

/// The frame rates a target may be, frames a second.
pub const TARGET_FPS_RANGE: std::ops::RangeInclusive<f32> = 20.0..=360.0;
/// Scales go up and down by this much, and are always a whole number of it.
pub const SCALE_STEP: f32 = 0.05;
/// GPU readings a decision looks at.
pub const WINDOW: usize = 12;
/// Over this share of the target frame, the scale comes down.
pub const LOWER_ABOVE: f32 = 0.95;
/// Under this share of the target frame, the scale goes up again.
pub const RAISE_BELOW: f32 = 0.75;
/// What a new scale aims at, as a share of the target frame: some room
/// below [`LOWER_ABOVE`], so it doesn't come straight back down.
const AIM: f32 = 0.85;
/// The most one step lowers or raises the scale. Down is quicker than up:
/// a dropped frame is worse than a few frames a little soft.
const MOST_DOWN: f32 = 0.25;
const MOST_UP: f32 = 0.10;
/// Frames the CPU took this share of the GPU's time or more are the CPU's.
const CPU_BOUND_SHARE: f32 = 1.0;

/// The player's or editor's dynamic resolution setting
/// (`GraphicsSettings::dynamic_resolution`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DynamicResolution {
    /// The frame rate to hold, frames a second.
    pub target_fps: f32,
    /// The lowest and highest render scale it may pick.
    pub min_scale: f32,
    pub max_scale: f32,
}

impl Default for DynamicResolution {
    fn default() -> Self {
        Self {
            target_fps: 60.0,
            min_scale: 0.5,
            max_scale: 1.0,
        }
    }
}

impl DynamicResolution {
    /// The same within the ranges allowed: the target within
    /// [`TARGET_FPS_RANGE`], both scales within [`RENDER_SCALE_RANGE`] on
    /// whole steps, and the lowest no higher than the highest. A value
    /// that isn't a number takes the default's.
    pub fn checked(&self) -> DynamicResolution {
        let defaults = DynamicResolution::default();
        let number = |value: f32, default: f32| if value.is_finite() { value } else { default };
        let scale = |value: f32, default: f32| {
            let clamped = number(value, default)
                .clamp(*RENDER_SCALE_RANGE.start(), *RENDER_SCALE_RANGE.end());
            on_step(clamped)
        };
        let target_fps = number(self.target_fps, defaults.target_fps)
            .clamp(*TARGET_FPS_RANGE.start(), *TARGET_FPS_RANGE.end());
        let max_scale = scale(self.max_scale, defaults.max_scale);
        let min_scale = scale(self.min_scale, defaults.min_scale).min(max_scale);
        DynamicResolution {
            target_fps,
            min_scale,
            max_scale,
        }
    }

    /// The target frame's length, milliseconds.
    pub fn target_ms(&self) -> f32 {
        1000.0 / self.target_fps
    }
}

/// The nearest whole number of [`SCALE_STEP`]s.
fn on_step(scale: f32) -> f32 {
    (scale / SCALE_STEP).round() * SCALE_STEP
}

/// What one frame says, for [`ResolutionSteer::frame`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameReading {
    /// The GPU's time for a recent frame, milliseconds, and how many
    /// readings have come back so far (a reading counts once).
    pub gpu_ms: Option<f32>,
    pub gpu_readings: u64,
    /// The CPU's work for this frame, milliseconds, without waiting for
    /// the GPU or the display. `None` when the host doesn't know it: the
    /// GPU is taken to be what holds frames back.
    pub cpu_ms: Option<f32>,
}

/// Why the scale last stayed or moved, for a readout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steering {
    /// Waiting for a window of readings at this scale (or for the GPU's
    /// times at all: a GPU that can't be timed never moves it).
    Measuring,
    /// The GPU is within the target, or the scale is at its limit.
    Holding,
    /// The CPU holds frames back: fewer pixels wouldn't help.
    CpuBound,
    Lowered,
    Raised,
}

/// The controller: keeps the readings and the scale (see the module docs).
#[derive(Clone, Debug)]
pub struct ResolutionSteer {
    scale: f32,
    gpu: VecDeque<f32>,
    cpu: VecDeque<f32>,
    readings: u64,
    steering: Steering,
    /// Each frame's scale added up, and the frames, for the run's average.
    scale_sum: f64,
    frames: u64,
}

impl ResolutionSteer {
    /// Starts at `settings`' highest scale.
    pub fn new(settings: &DynamicResolution) -> ResolutionSteer {
        ResolutionSteer {
            scale: settings.checked().max_scale,
            gpu: VecDeque::with_capacity(WINDOW),
            cpu: VecDeque::with_capacity(WINDOW),
            readings: 0,
            steering: Steering::Measuring,
            scale_sum: 0.0,
            frames: 0,
        }
    }

    /// The scale to draw the scene at.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn steering(&self) -> Steering {
        self.steering
    }

    /// The average scale of the frames so far, since [`new`](Self::new)
    /// or [`reset_average`](Self::reset_average).
    pub fn average_scale(&self) -> f32 {
        if self.frames == 0 {
            self.scale
        } else {
            (self.scale_sum / self.frames as f64) as f32
        }
    }

    pub fn reset_average(&mut self) {
        self.scale_sum = 0.0;
        self.frames = 0;
    }

    /// Takes one frame's reading and returns the scale to draw the next
    /// one at, `settings` checked again (so a new setting counts at once).
    pub fn frame(&mut self, settings: &DynamicResolution, reading: FrameReading) -> f32 {
        let settings = settings.checked();
        self.scale_sum += f64::from(self.scale);
        self.frames += 1;
        let limited = self.scale.clamp(settings.min_scale, settings.max_scale);
        if limited != self.scale {
            self.moved_to(limited, Steering::Holding);
            return self.scale;
        }
        let fresh = reading
            .gpu_ms
            .filter(|ms| ms.is_finite() && *ms > 0.0 && reading.gpu_readings > self.readings);
        let Some(gpu_ms) = fresh else {
            return self.scale;
        };
        self.readings = reading.gpu_readings;
        push(&mut self.gpu, gpu_ms);
        if let Some(cpu) = reading.cpu_ms.filter(|ms| ms.is_finite()) {
            push(&mut self.cpu, cpu);
        }
        if self.gpu.len() < WINDOW {
            self.steering = Steering::Measuring;
            return self.scale;
        }
        let gpu = upper_quartile(&self.gpu);
        let target = settings.target_ms();
        if gpu > target * LOWER_ABOVE {
            // The CPU holds the frame back as long as the GPU does or
            // longer: lowering the scale wouldn't make the frame sooner.
            if self.cpu.len() == WINDOW && upper_quartile(&self.cpu) >= gpu * CPU_BOUND_SHARE {
                self.steering = Steering::CpuBound;
                return self.scale;
            }
            if self.scale <= settings.min_scale {
                self.steering = Steering::Holding;
                return self.scale;
            }
            // The GPU's time grows with the pixels: the square of the scale.
            let wanted = self.scale * (target * AIM / gpu).sqrt();
            let lower = (self.scale - MOST_DOWN).max(wanted);
            // Down to a whole step at or below what's wanted.
            let stepped = ((lower / SCALE_STEP) + 1e-3).floor() * SCALE_STEP;
            let next = stepped.min(self.scale - SCALE_STEP).max(settings.min_scale);
            self.moved_to(next, Steering::Lowered);
        } else if gpu < target * RAISE_BELOW && self.scale < settings.max_scale {
            let wanted = self.scale * (target * AIM / gpu).sqrt();
            let higher = (self.scale + MOST_UP).min(wanted);
            let stepped = ((higher / SCALE_STEP) + 1e-3).floor() * SCALE_STEP;
            let next = stepped.max(self.scale + SCALE_STEP).min(settings.max_scale);
            self.moved_to(next, Steering::Raised);
        } else {
            self.steering = Steering::Holding;
        }
        self.scale
    }

    /// Moves to `scale`, and measures afresh there.
    fn moved_to(&mut self, scale: f32, steering: Steering) {
        self.scale = on_step(scale);
        self.gpu.clear();
        self.cpu.clear();
        self.steering = steering;
    }
}

fn push(window: &mut VecDeque<f32>, value: f32) {
    if window.len() == WINDOW {
        window.pop_front();
    }
    window.push_back(value);
}

/// The value a quarter of the window is above: steadier than the worst,
/// and still sees a GPU that's over the target a good part of the time.
fn upper_quartile(window: &VecDeque<f32>) -> f32 {
    let mut sorted: Vec<f32> = window.iter().copied().collect();
    sorted.sort_by(f32::total_cmp);
    sorted[(sorted.len() * 3 / 4).min(sorted.len() - 1)]
}

#[cfg(test)]
mod tests;
