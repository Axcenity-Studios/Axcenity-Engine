//! A level crossing's bell, made here so nothing is borrowed from a
//! recording: an electric bell's hammer striking a small gong three times
//! a second, each stroke ringing on a little into the next. Two seconds
//! that loop, kept as 16-bit mono WAV in a project's runtime assets and
//! played by a Sound on each signal (`crossing_gates`), heard loud near it
//! and fading out with distance.

use axcenity_assets::Assets;

use crate::ferry::sounds::{RATE, wav};

/// The bell's sound.
pub(crate) const BELL: &str = ":runtime/crossing-bell.wav";

/// Strokes a second (US crossing bells strike 100 to 325 times a minute)
/// and how long the loop is: a whole number of strokes.
const STROKES_A_SECOND: f32 = 3.0;
const LOOP: f32 = 2.0;
/// The gong's ring: its partials (hertz, a struck plate's inharmonic
/// ones), how loud each starts and how quickly each dies away (seconds to
/// fall to about a third).
const PARTIALS: [(f32, f32, f32); 4] = [
    (1_180.0, 1.0, 0.55),
    (2_740.0, 0.45, 0.28),
    (5_010.0, 0.22, 0.14),
    (7_820.0, 0.1, 0.07),
];
/// Metres within which it's heard at full loudness, and by which it's
/// silent.
pub(crate) const HEARD: (f64, f64) = (6.0, 150.0);

/// Keeps the bell's sound in `assets`, for Sounds to play.
pub(crate) fn keep(assets: &Assets) {
    if assets.read_file(BELL).is_err() {
        assets.insert_file(BELL, wav(&bell()));
    }
}

/// The bell: [`LOOP`] seconds of strokes. Each stroke's ring carries on
/// into the strokes after it, the loop's last ones into its start, so it
/// loops without a seam; each is a little louder or softer than the last,
/// as a real hammer strikes.
pub(crate) fn bell() -> Vec<f32> {
    let count = (LOOP * RATE as f32) as usize;
    let strokes = (LOOP * STROKES_A_SECOND).round() as usize;
    let tau = std::f32::consts::TAU;
    let mut out = vec![0.0_f32; count];
    for k in 0..strokes {
        let start = k as f32 / STROKES_A_SECOND;
        // A little uneven, the same every time.
        let strength = 0.85 + 0.15 * ((k * 7 + 3) % 5) as f32 / 4.0;
        // This loop's stroke and the last two loops' ringing on.
        for (i, sample) in out.iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            for back in 0..3 {
                let since = t - start + back as f32 * LOOP;
                if since < 0.0 {
                    continue;
                }
                let ring: f32 = PARTIALS
                    .iter()
                    .map(|&(hz, loud, dies)| {
                        loud * (-since / dies).exp() * (tau * hz * since).sin()
                    })
                    .sum();
                // The hammer's click, over in a few milliseconds.
                let click = (-since / 0.002).exp() * (tau * 3_300.0 * since).sin() * 0.3;
                *sample += strength * (ring + click);
            }
        }
    }
    let loudest = out.iter().fold(0.0_f32, |m, s| m.max(s.abs())).max(1e-6);
    out.iter().map(|s| s / loudest * 0.8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bell_strikes_three_times_a_second_and_loops_without_a_seam() {
        let samples = bell();
        assert_eq!(samples.len(), (LOOP * RATE as f32) as usize);
        // Loud just after each stroke, quieter just before the next.
        let window = RATE as usize / 50;
        let loudness = |at: f32| {
            let i = (at * RATE as f32) as usize;
            samples[i..i + window].iter().map(|s| s * s).sum::<f32>()
        };
        for k in 0..6 {
            let stroke = k as f32 / STROKES_A_SECOND;
            let before_next = stroke + 1.0 / STROKES_A_SECOND - 0.03;
            assert!(
                loudness(stroke) > 3.0 * loudness(before_next),
                "stroke {k}: {} then {}",
                loudness(stroke),
                loudness(before_next)
            );
        }
        // Its end runs on into its start: no jump at the seam.
        let (last, first) = (samples[samples.len() - 1], samples[0]);
        let step = samples
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(
            (last - first).abs() <= step,
            "{last} to {first}, steps up to {step}"
        );
        assert!(samples.iter().all(|s| s.abs() <= 0.8 + 1e-6));
    }
}
