//! The colour ramps the editor's heatmaps share, so one colour means the
//! same on each: the acoustics view's echo times and loudness (Paul's
//! building acoustics ask, 2026-12-23) and the illuminance view's lux
//! (architecture plan M7, which draws it per pixel and mirrors these stops
//! in WGSL). A value is put on 0 to 1 by a [`HeatScale`] (straight or by
//! its logarithm), then [`HeatRamp::sample`] gives its colour: the stops
//! below, blended straight between neighbours.
//!
//! The stops are sRGB, 0 to 1, eleven evenly spaced (t = 0, 0.1, ... 1):
//! [`HeatRamp::Turbo`] from Google's polynomial fit of its Turbo map
//! (Apache-2.0), dark blue through green and yellow to dark red, for
//! "more is hotter"; [`HeatRamp::Viridis`] matplotlib's (CC0), dark violet
//! to yellow, even in lightness and readable with colour blindness.

/// A colour ramp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeatRamp {
    /// Dark blue, cyan, green, yellow, orange, dark red.
    #[default]
    Turbo,
    /// Dark violet, blue, green, yellow.
    Viridis,
}

/// Turbo's stops, sRGB.
pub const TURBO: [[f32; 3]; 11] = [
    [0.136, 0.091, 0.107],
    [0.288, 0.346, 0.867],
    [0.184, 0.618, 0.960],
    [0.154, 0.844, 0.765],
    [0.304, 0.975, 0.512],
    [0.589, 0.982, 0.313],
    [0.876, 0.862, 0.196],
    [1.000, 0.637, 0.136],
    [0.958, 0.363, 0.091],
    [0.721, 0.125, 0.031],
    [0.566, 0.050, 0.000],
];

/// Viridis's stops, sRGB.
pub const VIRIDIS: [[f32; 3]; 11] = [
    [0.267, 0.004, 0.329],
    [0.282, 0.141, 0.459],
    [0.255, 0.267, 0.529],
    [0.208, 0.373, 0.553],
    [0.165, 0.471, 0.557],
    [0.129, 0.569, 0.549],
    [0.133, 0.659, 0.518],
    [0.267, 0.749, 0.439],
    [0.478, 0.820, 0.3176],
    [0.741, 0.875, 0.149],
    [0.992, 0.906, 0.145],
];

impl HeatRamp {
    /// Its stops, sRGB, evenly spaced from t = 0 to 1.
    pub fn stops(self) -> &'static [[f32; 3]] {
        match self {
            HeatRamp::Turbo => &TURBO,
            HeatRamp::Viridis => &VIRIDIS,
        }
    }

    /// The colour at `t` (0 to 1, clamped; NaN is 0), sRGB 0 to 1.
    pub fn sample(self, t: f32) -> [f32; 3] {
        let stops = self.stops();
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        let at = t * (stops.len() - 1) as f32;
        let below = (at.floor() as usize).min(stops.len() - 2);
        let blend = at - below as f32;
        let (a, b) = (stops[below], stops[below + 1]);
        std::array::from_fn(|i| a[i] * (1.0 - blend) + b[i] * blend)
    }

    /// The colour at `t` in linear light, for a shader's output.
    pub fn sample_linear(self, t: f32) -> [f32; 3] {
        self.sample(t).map(|channel| {
            if channel <= 0.040_45 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        })
    }
}

/// How a value is put on a ramp: `min` at 0, `max` at 1, straight or by
/// its logarithm (each doubling the same step: echo times, lux).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeatScale {
    pub min: f32,
    pub max: f32,
    pub log: bool,
}

impl HeatScale {
    /// Where `value` falls, 0 to 1 (clamped). A log scale needs `min` above
    /// 0; values at or below 0 fall at 0.
    pub fn t(self, value: f32) -> f32 {
        let t = if self.log {
            if value <= 0.0 || self.min <= 0.0 || self.max <= self.min {
                return 0.0;
            }
            (value / self.min).ln() / (self.max / self.min).ln()
        } else {
            if self.max == self.min {
                return 0.0;
            }
            (value - self.min) / (self.max - self.min)
        };
        if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) }
    }

    /// The value at `t` (0 to 1): the inverse of [`t`](Self::t), for a
    /// legend's marks.
    pub fn value(self, t: f32) -> f32 {
        if self.log {
            self.min * (self.max / self.min).powf(t)
        } else {
            self.min + (self.max - self.min) * t
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramp_runs_through_its_stops_and_blends_between() {
        for ramp in [HeatRamp::Turbo, HeatRamp::Viridis] {
            let stops = ramp.stops();
            assert_eq!(ramp.sample(0.0), stops[0]);
            assert_eq!(ramp.sample(1.0), stops[10]);
            assert_eq!(ramp.sample(-3.0), stops[0]);
            assert_eq!(ramp.sample(f32::NAN), stops[0]);
            let half = ramp.sample(0.05);
            for i in 0..3 {
                assert!((half[i] - (stops[0][i] + stops[1][i]) / 2.0).abs() < 1e-5);
            }
            // Linear light is darker than sRGB in between, the same at the ends.
            let mid = ramp.sample(0.5);
            let linear = ramp.sample_linear(0.5);
            assert!((0..3).all(|i| linear[i] <= mid[i]));
        }
        // Viridis gets lighter all the way.
        let lightness = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        assert!(
            VIRIDIS
                .windows(2)
                .all(|w| lightness(w[1]) > lightness(w[0]))
        );
    }

    #[test]
    fn a_log_scale_gives_each_doubling_the_same_step() {
        let scale = HeatScale {
            min: 0.25,
            max: 4.0,
            log: true,
        };
        assert_eq!(scale.t(0.25), 0.0);
        assert!((scale.t(0.5) - 0.25).abs() < 1e-6);
        assert!((scale.t(1.0) - 0.5).abs() < 1e-6);
        assert_eq!(scale.t(10.0), 1.0);
        assert_eq!(scale.t(0.0), 0.0);
        assert!((scale.value(0.5) - 1.0).abs() < 1e-6);
        let straight = HeatScale {
            min: -60.0,
            max: 0.0,
            log: false,
        };
        assert!((straight.t(-30.0) - 0.5).abs() < 1e-6);
        assert!((straight.value(0.25) + 45.0).abs() < 1e-4);
    }
}
