//! The One Euro filter (Casiez, Roussel and Vogel, CHI 2012): smooths hard
//! while a value holds still and lets go as it moves fast, so a still face
//! doesn't shimmer and a blink isn't late.

use std::f32::consts::TAU;

/// How one value is smoothed.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Smoothing {
    /// Cut-off (Hz) while the value holds still: lower is steadier.
    pub min_cutoff: f32,
    /// How fast the cut-off rises with speed: higher follows quick moves
    /// with less lag.
    pub beta: f32,
}

impl Smoothing {
    /// No smoothing at all.
    pub const OFF: Smoothing = Smoothing {
        min_cutoff: f32::INFINITY,
        beta: 0.0,
    };
}

/// One filtered value.
#[derive(Clone, Copy, Debug, Default)]
pub struct OneEuro {
    last: Option<(f32, f32)>,
}

/// The cut-off for the speed estimate itself.
const SPEED_CUTOFF: f32 = 1.0;

impl OneEuro {
    /// The smoothed value for `value`, `dt` seconds after the last one.
    pub fn filter(&mut self, value: f32, dt: f32, smoothing: Smoothing) -> f32 {
        let Some((last, last_speed)) = self.last else {
            self.last = Some((value, 0.0));
            return value;
        };
        if dt.is_nan() || dt <= 0.0 || smoothing.min_cutoff.is_infinite() {
            self.last = Some((value, last_speed));
            return value;
        }
        let speed = blend(last_speed, (value - last) / dt, alpha(SPEED_CUTOFF, dt));
        let cutoff = smoothing.min_cutoff + smoothing.beta * speed.abs();
        let out = blend(last, value, alpha(cutoff, dt));
        self.last = Some((out, speed));
        out
    }

    /// Starts again from the next value.
    pub fn reset(&mut self) {
        self.last = None;
    }
}

fn alpha(cutoff: f32, dt: f32) -> f32 {
    let tau = 1.0 / (TAU * cutoff);
    1.0 / (1.0 + tau / dt)
}

fn blend(from: f32, to: f32, a: f32) -> f32 {
    from + (to - from) * a
}
