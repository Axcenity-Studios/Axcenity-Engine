//! The tone mapping curves: how the scene's linear, high dynamic range light
//! becomes colors from 0 to 1 that a screen can show. The composite pass in
//! `post.wgsl` runs them on the GPU; [`ToneMapping::apply`] is the same
//! math on the CPU, so tests can check each curve and the shader against it.

/// A tone mapping curve (Lighting's `ToneMapping`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToneMapping {
    /// Each channel on its own: up to 0.6 passes unchanged, and brighter
    /// light rolls off toward 1. It shifts the hue of bright colors.
    #[default]
    Classic,
    /// Khronos PBR Neutral: a lit base color comes out close to its sRGB
    /// value, and highlights roll off without changing hue.
    Neutral,
    /// Stephen Hill's fit of the ACES curves: more contrast, and very bright
    /// colors wash out toward white.
    Filmic,
    /// AgX (Troy Sobotka's, as Blender 4 has it): a gentle curve over a wide
    /// range of light that takes very bright colors toward white instead of
    /// keeping them saturated, so highlights don't turn neon or clip.
    AgX,
}

impl ToneMapping {
    /// The curve's number in `post.wgsl` (the composite's `flags.z`).
    pub(crate) fn index(self) -> f32 {
        match self {
            ToneMapping::Classic => 0.0,
            ToneMapping::Neutral => 1.0,
            ToneMapping::Filmic => 2.0,
            ToneMapping::AgX => 3.0,
        }
    }

    /// The color shown for linear light `color` (after exposure), each
    /// channel from 0 to 1.
    pub fn apply(self, color: [f32; 3]) -> [f32; 3] {
        let mapped = match self {
            ToneMapping::Classic => color.map(classic),
            ToneMapping::Neutral => neutral(color),
            ToneMapping::Filmic => filmic(color),
            ToneMapping::AgX => agx(color),
        };
        mapped.map(|c| c.clamp(0.0, 1.0))
    }
}

/// Where the classic curve starts to bend.
const KNEE: f32 = 0.6;

fn classic(c: f32) -> f32 {
    if c <= KNEE {
        c
    } else {
        KNEE + (1.0 - KNEE) * (1.0 - (-(c - KNEE) / (1.0 - KNEE)).exp())
    }
}

/// Where Neutral starts to compress highlights.
const NEUTRAL_START: f32 = 0.8 - 0.04;
/// How much Neutral pulls the brightest highlights toward white.
const NEUTRAL_DESATURATION: f32 = 0.15;

/// Khronos PBR Neutral. It takes off the 4% every non-metal reflects (less
/// in the darkest colors, which it leaves almost untouched), so a lit color
/// comes out as it was picked.
///
/// One change from Khronos's: in the darkest colors (the lowest channel
/// under 0.08) what's taken off each channel is in proportion to its share
/// of the light, fading to the same off each by 0.08, so greys and lit
/// colors are as Khronos's. Taking the same off each took nearly all the
/// red out of a shade lit by a blue sky: blue 2.8 times red on the way in
/// came out 11 times, and the shade beside a house drew teal (Paul's new
/// house, 2026-12-25).
fn neutral(color: [f32; 3]) -> [f32; 3] {
    let lowest = color[0].min(color[1]).min(color[2]);
    let offset: [f32; 3] = if lowest < 0.08 {
        let light = (0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2]).max(1e-6);
        let even = lowest / 0.08;
        let toe = lowest - 6.25 * lowest * lowest;
        color.map(|c| toe * (c / light + (1.0 - c / light) * even))
    } else {
        [0.04; 3]
    };
    let color = [
        color[0] - offset[0],
        color[1] - offset[1],
        color[2] - offset[2],
    ];
    let peak = color[0].max(color[1]).max(color[2]);
    if peak < NEUTRAL_START {
        return color;
    }
    let d = 1.0 - NEUTRAL_START;
    let new_peak = 1.0 - d * d / (peak + d - NEUTRAL_START);
    let blend = 1.0 - 1.0 / (NEUTRAL_DESATURATION * (peak - new_peak) + 1.0);
    color.map(|c| {
        let scaled = c * new_peak / peak;
        scaled + (new_peak - scaled) * blend
    })
}

/// Filmic scales light up by this first, so a mid-grey comes out about as
/// bright as with the other curves (the fit alone darkens it).
const FILMIC_EXPOSURE: f32 = 1.0 / 0.6;

/// sRGB to the ACES working space, with the look's slight desaturation.
const ACES_INPUT: [[f32; 3]; 3] = [
    [0.59719, 0.35458, 0.04823],
    [0.076, 0.90834, 0.01566],
    [0.0284, 0.13383, 0.83777],
];
/// Back from the ACES working space to sRGB.
const ACES_OUTPUT: [[f32; 3]; 3] = [
    [1.60475, -0.53108, -0.07367],
    [-0.10208, 1.10813, -0.00605],
    [-0.00327, -0.07276, 1.07602],
];

fn times(matrix: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    matrix.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

fn filmic(color: [f32; 3]) -> [f32; 3] {
    let v = times(&ACES_INPUT, color.map(|c| c * FILMIC_EXPOSURE));
    times(&ACES_OUTPUT, v.map(filmic_toe))
}

/// Where Filmic's soft toe takes over from Hill's fit (in the fit's own
/// units, after the input matrix), the fit's value there, and the power
/// that meets the fit there with the same slope.
const FILMIC_TOE: f32 = 0.02;
const FILMIC_TOE_VALUE: f32 = 0.0032413;
const FILMIC_TOE_POWER: f32 = 1.5741567;

/// Hill's ACES fit, with a soft toe: the fit falls below 0 under 0.00325,
/// so all the darkest light came out pure black (Overgrown Street's forest
/// shade, 2026-12-01). Under [`FILMIC_TOE`] a power curve takes its place,
/// meeting the fit there with the same value and slope, so everything above
/// is as before and the near-black keeps its colors, fading to black at 0.
fn filmic_toe(v: f32) -> f32 {
    if v < FILMIC_TOE {
        FILMIC_TOE_VALUE * (v.max(0.0) / FILMIC_TOE).powf(FILMIC_TOE_POWER)
    } else {
        (v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.432951) + 0.238081)
    }
}

/// Linear sRGB (Rec. 709 primaries) to linear Rec. 2020, which AgX works
/// in (ITU-R BT.2087). Each row adds up to 1, so greys stay grey.
const SRGB_TO_REC2020: [[f64; 3]; 3] = [
    [
        0.627_403_895_934_699,
        0.329_283_038_377_884,
        0.043_313_065_687_417,
    ],
    [
        0.069_097_289_358_232,
        0.919_540_395_075_459,
        0.011_362_315_566_309,
    ],
    [
        0.016_391_438_875_15,
        0.088_013_307_877_226,
        0.895_595_253_247_624,
    ],
];
/// Back from linear Rec. 2020 to linear sRGB: the inverse of the above.
const REC2020_TO_SRGB: [[f64; 3]; 3] = [
    [
        1.660_491_002_108_434,
        -0.587_641_138_788_55,
        -0.072_849_863_319_885,
    ],
    [
        -0.124_550_474_521_591,
        1.132_899_897_125_96,
        -0.008_349_422_604_369,
    ],
    [
        -0.018_150_763_354_905,
        -0.100_578_898_008_008,
        1.118_729_661_362_913,
    ],
];
/// AgX's inset: pulls each primary a little toward the others, so the
/// brightest colors reach white rather than a saturated edge.
const AGX_INSET: [[f64; 3]; 3] = [
    [
        0.856_627_153_315_983,
        0.095_121_240_538_159,
        0.048_251_606_145_858,
    ],
    [
        0.137_318_972_929_847,
        0.761_241_990_602_591,
        0.101_439_036_467_562,
    ],
    [
        0.111_898_212_999_95,
        0.076_799_418_603_19,
        0.811_302_368_396_859,
    ],
];
/// AgX's outset, which undoes most of the inset after the curve.
const AGX_OUTSET: [[f64; 3]; 3] = [
    [
        1.127_100_581_814_437,
        -0.110_606_643_096_603,
        -0.016_493_938_717_835,
    ],
    [
        -0.141_329_763_498_438,
        1.157_823_702_216_272,
        -0.016_493_938_717_834,
    ],
    [
        -0.141_329_763_498_438,
        -0.110_606_643_096_603,
        1.251_936_406_595_041,
    ],
];
/// The range of light AgX spans, in stops (log2): from 10 stops under
/// middle grey (0.18) to 6.5 over it.
const AGX_MIN_EV: f64 = -12.473_931_188_332_413;
const AGX_MAX_EV: f64 = 4.026_068_811_667_588;

fn times64(matrix: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

/// AgX's S-curve on light already encoded from 0 to 1 by stops: a fit of
/// Blender's curve by Benjamin Wrensch (iolite engine).
fn agx_contrast(x: f64) -> f64 {
    let x2 = x * x;
    let x4 = x2 * x2;
    15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x
        - 0.00232
}

/// AgX as Google Filament and three.js run it (from Blender's, in Rec.
/// 2020): into the inset space, light as stops across AgX's range, the
/// S-curve, back out, then from the curve's 2.2 gamma to linear light.
/// Worked in `f64` because the S-curve's large terms cancel: in `f32` it
/// wobbles by more than it rises between close light levels.
fn agx(color: [f32; 3]) -> [f32; 3] {
    let color = color.map(f64::from);
    let inset = times64(&AGX_INSET, times64(&SRGB_TO_REC2020, color));
    let curved = inset.map(|c| {
        let stops = c.max(1e-10).log2();
        agx_contrast(((stops - AGX_MIN_EV) / (AGX_MAX_EV - AGX_MIN_EV)).clamp(0.0, 1.0))
    });
    let linear = times64(&AGX_OUTSET, curved).map(|c| c.max(0.0).powf(2.2));
    times64(&REC2020_TO_SRGB, linear).map(|c| c as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURVES: [ToneMapping; 4] = [
        ToneMapping::Classic,
        ToneMapping::Neutral,
        ToneMapping::Filmic,
        ToneMapping::AgX,
    ];

    fn grey(curve: ToneMapping, light: f32) -> f32 {
        curve.apply([light; 3])[0]
    }

    fn srgb_level(linear: f32) -> f32 {
        let c = if linear <= 0.0031308 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        c * 255.0
    }

    #[test]
    fn every_curve_maps_black_to_black_rises_steadily_and_stays_at_or_under_one() {
        for curve in CURVES {
            assert_eq!(curve.apply([0.0; 3]), [0.0; 3], "{curve:?}");
            let mut previous = 0.0;
            for step in 1..=20_000 {
                let light = step as f32 * 0.001;
                let shown = grey(curve, light);
                assert!(shown >= previous, "{curve:?} falls at {light}");
                assert!(shown <= 1.0, "{curve:?} passes 1 at {light}");
                previous = shown;
            }
            // Ordinary light still gets brighter as it rises, rather than
            // flattening out early.
            assert!(grey(curve, 0.1) < grey(curve, 0.3), "{curve:?}");
            assert!(grey(curve, 0.5) < grey(curve, 1.0), "{curve:?}");
            assert!(grey(curve, 1.0) < grey(curve, 2.0), "{curve:?}");
            // Bright colors never go past 1 in any channel either.
            for color in [[20.0, 1.0, 0.1], [0.0, 50.0, 3.0], [4.0, 4.0, 9.0]] {
                let shown = curve.apply(color);
                assert!(shown.iter().all(|c| (0.0..=1.0).contains(c)), "{curve:?}");
            }
        }
    }

    /// A mid-grey plastic under white light reflects its own color plus the
    /// 4% every non-metal reflects. Neutral takes that 4% back off.
    #[test]
    fn neutral_keeps_a_lit_mid_grey_within_two_levels() {
        for level in [64.0f32, 128.0, 192.0] {
            let srgb = level / 255.0;
            let linear = ((srgb + 0.055) / 1.055).powf(2.4);
            let shown = srgb_level(grey(ToneMapping::Neutral, linear + 0.04));
            assert!((shown - level).abs() <= 2.0, "{level} came out as {shown}");
        }
    }

    #[test]
    fn neutral_filmic_and_agx_keep_greys_grey_and_classic_passes_dim_light_unchanged() {
        for light in [0.05, 0.3, 1.0, 5.0] {
            for curve in [ToneMapping::Neutral, ToneMapping::Filmic, ToneMapping::AgX] {
                let [r, g, b] = curve.apply([light; 3]);
                assert!((r - g).abs() < 1e-4 && (g - b).abs() < 1e-4, "{curve:?}");
            }
        }
        assert_eq!(grey(ToneMapping::Classic, 0.4), 0.4);
    }

    /// Filmic's toe meets Hill's fit with the same value and slope, leaves
    /// everything from it up as it was, and keeps the near-black's colors
    /// instead of taking them to pure black (2026-12-01).
    #[test]
    fn filmics_toe_keeps_near_black_colors_and_joins_the_fit_smoothly() {
        let fit = |v: f32| {
            (v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.432951) + 0.238081)
        };
        let below = filmic_toe(FILMIC_TOE - 1e-4);
        let above = filmic_toe(FILMIC_TOE + 1e-4);
        assert!((filmic_toe(FILMIC_TOE) - fit(FILMIC_TOE)).abs() < 1e-6);
        let slope_toe = (filmic_toe(FILMIC_TOE) - below) / 1e-4;
        let slope_fit = (above - filmic_toe(FILMIC_TOE)) / 1e-4;
        assert!(
            (slope_toe - slope_fit).abs() < 0.01 * slope_fit,
            "{slope_toe} {slope_fit}"
        );
        for v in [0.02, 0.05, 0.3, 1.0, 4.0] {
            assert_eq!(filmic_toe(v), fit(v));
        }
        // A dark brown the fit took to pure black keeps its hue.
        let brown = [0.0012, 0.0008, 0.0004];
        let old = times(
            &ACES_OUTPUT,
            times(&ACES_INPUT, brown.map(|c| c * FILMIC_EXPOSURE)).map(|v| fit(v).max(0.0)),
        );
        let [r, g, b] = ToneMapping::Filmic.apply(brown);
        assert!(old.iter().all(|&c| c <= 1e-5), "the fit's black: {old:?}");
        assert!(r > g && g > b && b >= 0.0 && r > 1e-5, "{r} {g} {b}");
    }

    /// A shade lit by a clear sky, blue about 2.8 times red (the feet
    /// diagnostic's ground in shadow, before tone mapping), keeps about
    /// that: Khronos's curve took it to 11 times.
    #[test]
    fn neutral_keeps_a_blue_sky_shades_red() {
        let shade = [0.03, 0.05, 0.085];
        let [r, _, b] = ToneMapping::Neutral.apply(shade);
        assert!(b / r < 5.0, "{r} {b}");
        // Lit colors are as Khronos's: the same 4% off each.
        let brown = [0.3, 0.15, 0.1];
        let shown = ToneMapping::Neutral.apply(brown);
        for (shown, lit) in shown.iter().zip(brown) {
            assert!((shown - (lit - 0.04)).abs() < 1e-6, "{shown:?}");
        }
    }

    #[test]
    fn neutral_rolls_off_bright_colors_without_shifting_their_hue() {
        // Classic flattens each channel on its own, so a bright orange turns
        // yellow; Neutral keeps red well above green.
        let orange = [4.0, 2.0, 0.2];
        let [r, g, _] = ToneMapping::Neutral.apply(orange);
        let [cr, cg, _] = ToneMapping::Classic.apply(orange);
        assert!(r - g > cr - cg, "neutral {r} {g}, classic {cr} {cg}");
    }

    /// AgX shows middle grey (18% of white) at the middle of the screen's
    /// range, as Blender's does.
    #[test]
    fn agx_shows_middle_grey_halfway() {
        let shown = srgb_level(grey(ToneMapping::AgX, 0.18));
        assert!((125.0..=131.0).contains(&shown), "{shown}");
    }

    /// Light far brighter than white goes to white in every channel instead
    /// of staying a saturated color: a blinding green turns pale, where
    /// Classic keeps it neon (each channel flattened on its own).
    #[test]
    fn agx_takes_blinding_colors_toward_white() {
        let green = [0.5, 8.0, 0.3];
        let [r, g, b] = ToneMapping::AgX.apply(green);
        assert!(g > r && r > b, "{r} {g} {b}");
        assert!(b > 0.55, "{r} {g} {b}");
        let [_, _, classic_b] = ToneMapping::Classic.apply(green);
        assert!(classic_b < 0.35, "{classic_b}");
        let [r, g, b] = ToneMapping::AgX.apply([20.0, 0.5, 0.2]);
        assert!(r > 0.99 && g > 0.7 && b > 0.6, "{r} {g} {b}");
    }

    /// Bright light keeps getting brighter well past 1 (AgX reaches white
    /// only at about 16), so a sunlit wall and the bright sky behind it stay
    /// apart where Neutral shows both nearly white.
    #[test]
    fn agx_keeps_highlights_apart_further_than_neutral() {
        let step = |curve: ToneMapping| grey(curve, 4.0) - grey(curve, 2.0);
        assert!(step(ToneMapping::AgX) > 2.0 * step(ToneMapping::Neutral));
    }
}
