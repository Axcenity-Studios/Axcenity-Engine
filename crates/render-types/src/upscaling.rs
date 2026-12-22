//! Upscaling: which upscaler takes the scene to the output's size while the
//! render scale is below 100%, the named render scales players pick from
//! (Quality, Balanced, Performance...), how much the upscale sharpens, and
//! the texture mip bias that keeps surfaces as sharp as the output's
//! pixels. The renderer's side is in `render/src/renderer/post.rs` and
//! `temporal.rs`; behavior in `docs/rendering/upscaling.md`.

use serde::{Deserialize, Serialize};

/// How the scene is taken to the output's size while it's drawn smaller.
/// Above 100% render scale the composite pass scales it down whatever this
/// says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Upscaler {
    /// Temporal while anti-aliasing is TAA; otherwise FSR 1, or Light on a
    /// phone ([`crate::Capabilities::phone`]).
    #[default]
    Automatic,
    /// An edge-adaptive upscale and a contrast-adaptive sharpen of the
    /// finished picture, after AMD FSR 1.0 (EASU and RCAS). Cheapest; works
    /// with every anti-aliasing mode. With TAA, TAA runs at the scene's size
    /// first.
    Fsr1,
    /// TAA upscales: the jittered scene's samples are gathered over frames
    /// into a picture at the output's size. Sharper than FSR 1, and it
    /// smooths edges itself, so anti-aliasing is TAA while it's chosen.
    Temporal,
    /// The temporal upscale of AMD FSR 3.1 (MIT), ported to compute
    /// shaders: like Temporal, plus FSR's reactive masks, shading-change
    /// and disocclusion detection and locks that keep thin detail. Costs a
    /// little more than Temporal; needs compute shaders (Temporal in its
    /// place without them). Anti-aliasing is TAA while it's chosen.
    Fsr3,
    /// One pass that upscales and sharpens the finished picture together,
    /// after Qualcomm's Snapdragon Game Super Resolution 1 (BSD-3-Clause):
    /// 12 texels read in four gathers, and only near edges. Made for phones,
    /// whose GPUs pay most for each picture written to memory: it skips FSR
    /// 1's second pass and its output-sized picture in between. A little
    /// softer than FSR 1. Works with every anti-aliasing mode.
    Light,
}

impl Upscaler {
    pub const ALL: [Upscaler; 5] = [
        Upscaler::Automatic,
        Upscaler::Fsr1,
        Upscaler::Temporal,
        Upscaler::Fsr3,
        Upscaler::Light,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Upscaler::Automatic => "Automatic",
            Upscaler::Fsr1 => "FSR 1",
            Upscaler::Temporal => "Temporal",
            Upscaler::Fsr3 => "FSR 3",
            Upscaler::Light => "Light",
        }
    }

    /// The name scripts use (`Enum.Upscaler`).
    pub fn script_name(self) -> &'static str {
        match self {
            Upscaler::Automatic => "Automatic",
            Upscaler::Fsr1 => "FSR1",
            Upscaler::Temporal => "Temporal",
            Upscaler::Fsr3 => "FSR3",
            Upscaler::Light => "Light",
        }
    }

    /// Whether TAA upscales, with TAA on or not.
    pub fn temporal(self, taa: bool) -> bool {
        match self {
            Upscaler::Automatic => taa,
            Upscaler::Fsr1 | Upscaler::Light => false,
            Upscaler::Temporal | Upscaler::Fsr3 => true,
        }
    }
}

/// The named render scales (the scene's size against the output's on each
/// side), as upscalers name them: FSR's and most games' Quality, Balanced,
/// Performance and Ultra Performance. They set
/// `GraphicsSettings::render_scale`; any other scale is Custom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UpscalingMode {
    /// 100%: nothing is upscaled (with TAA, anti-aliasing at full size).
    Native,
    /// 67% (1.5× each way).
    Quality,
    /// 59% (1.7×).
    Balanced,
    /// 50% (2×).
    Performance,
    /// 33% (3×), for 4K screens and slow GPUs.
    UltraPerformance,
    /// Any other render scale.
    Custom,
}

impl UpscalingMode {
    pub const ALL: [UpscalingMode; 6] = [
        UpscalingMode::Native,
        UpscalingMode::Quality,
        UpscalingMode::Balanced,
        UpscalingMode::Performance,
        UpscalingMode::UltraPerformance,
        UpscalingMode::Custom,
    ];
    /// The modes that are a scale (all but Custom).
    pub const NAMED: [UpscalingMode; 5] = [
        UpscalingMode::Native,
        UpscalingMode::Quality,
        UpscalingMode::Balanced,
        UpscalingMode::Performance,
        UpscalingMode::UltraPerformance,
    ];

    pub fn label(self) -> &'static str {
        match self {
            UpscalingMode::Native => "Native",
            UpscalingMode::Quality => "Quality",
            UpscalingMode::Balanced => "Balanced",
            UpscalingMode::Performance => "Performance",
            UpscalingMode::UltraPerformance => "Ultra Performance",
            UpscalingMode::Custom => "Custom",
        }
    }

    /// The name scripts use (`Enum.UpscalingMode`).
    pub fn script_name(self) -> &'static str {
        match self {
            UpscalingMode::UltraPerformance => "UltraPerformance",
            other => other.label(),
        }
    }

    /// The render scale it sets, or `None` for Custom.
    pub fn scale(self) -> Option<f32> {
        match self {
            UpscalingMode::Native => Some(1.0),
            UpscalingMode::Quality => Some(1.0 / 1.5),
            UpscalingMode::Balanced => Some(1.0 / 1.7),
            UpscalingMode::Performance => Some(0.5),
            UpscalingMode::UltraPerformance => Some(1.0 / 3.0),
            UpscalingMode::Custom => None,
        }
    }

    /// The mode a render scale is: a named one within half a percent, or
    /// Custom.
    pub fn of_scale(scale: f32) -> UpscalingMode {
        UpscalingMode::NAMED
            .into_iter()
            .find(|mode| {
                mode.scale()
                    .is_some_and(|named| (named - scale).abs() < 0.005)
            })
            .unwrap_or(UpscalingMode::Custom)
    }
}

/// How much the upscale sharpens, 0 to 1: 1 is FSR's RCAS at its
/// strongest, each tenth below it 0.2 stops softer (FSR 2's mapping).
pub const UPSCALE_SHARPNESS_RANGE: std::ops::RangeInclusive<f32> = 0.0..=1.0;
/// FSR's default: 0.2 stops below the strongest.
pub const DEFAULT_UPSCALE_SHARPNESS: f32 = 0.9;

/// RCAS's sharpening for `sharpness`, in stops below its strongest.
pub fn sharpness_stops(sharpness: f32) -> f32 {
    2.0 - 2.0 * in_range(sharpness)
}

/// How far the Light upscale pushes an edge past its smooth value for
/// `sharpness`: 1 (not at all) at 0, 2 (Snapdragon GSR's) at the default.
pub fn light_edge_sharpness(sharpness: f32) -> f32 {
    1.0 + in_range(sharpness) / DEFAULT_UPSCALE_SHARPNESS
}

/// `sharpness` within [`UPSCALE_SHARPNESS_RANGE`]; the default if it isn't
/// a number.
fn in_range(sharpness: f32) -> f32 {
    if sharpness.is_finite() {
        sharpness.clamp(
            *UPSCALE_SHARPNESS_RANGE.start(),
            *UPSCALE_SHARPNESS_RANGE.end(),
        )
    } else {
        DEFAULT_UPSCALE_SHARPNESS
    }
}

/// The mip bias surface textures are sampled with while the scene is drawn
/// at `scale` of the output's size: textures pick the mips the output's
/// pixels would, so they stay as sharp as the output, not the scene. A
/// temporal upscaler sees each texel over several jittered frames and can
/// take a little more (FSR 2 recommends a whole extra mip, which made fine
/// patterns shimmer here; see the docs' measurements). 0 at 100% and above.
pub fn texture_mip_bias(scale: f32, temporal: bool) -> f32 {
    if !scale.is_finite() || scale >= 1.0 || scale <= 0.0 {
        return 0.0;
    }
    let extra = if temporal {
        TEMPORAL_EXTRA_MIP_BIAS
    } else {
        0.0
    };
    scale.log2() + extra
}

/// What a temporal upscaler adds to [`texture_mip_bias`].
pub const TEMPORAL_EXTRA_MIP_BIAS: f32 = -0.5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_named_mode_is_its_own_scale_and_others_are_custom() {
        for mode in UpscalingMode::NAMED {
            assert_eq!(UpscalingMode::of_scale(mode.scale().unwrap()), mode);
        }
        assert_eq!(UpscalingMode::of_scale(0.8), UpscalingMode::Custom);
        assert_eq!(UpscalingMode::of_scale(1.25), UpscalingMode::Custom);
        assert_eq!(UpscalingMode::of_scale(0.666), UpscalingMode::Quality);
        assert_eq!(UpscalingMode::Custom.scale(), None);
    }

    #[test]
    fn sharpness_maps_to_rcas_stops_as_fsr_2_does() {
        assert!((sharpness_stops(DEFAULT_UPSCALE_SHARPNESS) - 0.2).abs() < 1e-6);
        assert_eq!(sharpness_stops(1.0), 0.0);
        assert_eq!(sharpness_stops(0.0), 2.0);
        assert_eq!(sharpness_stops(5.0), 0.0);
        assert!((sharpness_stops(f32::NAN) - 0.2).abs() < 1e-6);
        assert!((light_edge_sharpness(DEFAULT_UPSCALE_SHARPNESS) - 2.0).abs() < 1e-6);
        assert_eq!(light_edge_sharpness(0.0), 1.0);
        assert!((light_edge_sharpness(f32::NAN) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn mip_bias_follows_the_scale_and_is_nothing_at_full_size() {
        assert_eq!(texture_mip_bias(1.0, true), 0.0);
        assert_eq!(texture_mip_bias(1.5, false), 0.0);
        assert_eq!(texture_mip_bias(f32::NAN, false), 0.0);
        assert_eq!(texture_mip_bias(0.5, false), -1.0);
        assert_eq!(texture_mip_bias(0.5, true), -1.0 + TEMPORAL_EXTRA_MIP_BIAS);
    }

    #[test]
    fn automatic_upscales_temporally_only_with_taa() {
        assert!(!Upscaler::Light.temporal(true));
        assert!(Upscaler::Automatic.temporal(true));
        assert!(!Upscaler::Automatic.temporal(false));
        assert!(!Upscaler::Fsr1.temporal(true));
        assert!(Upscaler::Temporal.temporal(false));
        assert!(Upscaler::Fsr3.temporal(false));
    }
}
