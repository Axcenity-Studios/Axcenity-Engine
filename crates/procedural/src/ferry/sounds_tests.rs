//! The ferry's own sounds are proper WAV of the right length, the engines'
//! hum loops without a click, the horn blows and dies away, and a ramp's
//! hydraulics end in a clank.
use super::*;

fn loudest(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |a, s| a.max(s.abs()))
}

/// How loud `samples` are between `from` and `to` seconds (root mean
/// square).
fn loudness(samples: &[f32], from: f32, to: f32) -> f32 {
    let range = &samples[(from * RATE as f32) as usize..(to * RATE as f32) as usize];
    (range.iter().map(|s| s * s).sum::<f32>() / range.len() as f32).sqrt()
}

#[test]
fn each_sound_is_mono_16_bit_wav_and_kept_once() {
    for samples in [engine(), horn(), ramp()] {
        let bytes = wav(&samples);
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(bytes.len(), 44 + 2 * samples.len());
        assert!(loudest(&samples) > 0.2 && loudest(&samples) <= 1.0);
    }
    let assets = axcenity_assets::Assets::new(std::env::temp_dir());
    keep(&assets);
    for file in [ENGINE, HORN, RAMP] {
        assert!(assets.read_file(file).is_ok(), "{file}");
    }
}

#[test]
fn the_engines_hum_loops_without_a_click() {
    let hum = engine();
    assert_eq!(hum.len(), (ENGINE_LOOP * RATE as f32) as usize);
    // From its last sample to its first is no bigger a step than the
    // biggest one inside it.
    let steps = hum.windows(2).map(|w| (w[1] - w[0]).abs());
    let biggest = steps.fold(0.0, f32::max);
    let seam = (hum[0] - hum[hum.len() - 1]).abs();
    assert!(seam <= biggest, "{seam} vs {biggest}");
    // And it's low: its sample-to-sample change is small beside it, as a
    // tone under about 500 Hz's is (2π × 500 / 22,050 = 0.14).
    let rms = |x: &mut dyn Iterator<Item = f32>| {
        let (sum, n) = x.fold((0.0, 0), |(s, n), v| (s + v * v, n + 1));
        (sum / n as f32).sqrt()
    };
    let change = rms(&mut hum.windows(2).map(|w| w[1] - w[0]));
    let level = rms(&mut hum.iter().copied());
    assert!(change < 0.14 * level, "{change} vs {level}");
}

#[test]
fn the_engines_hum_rises_and_falls_slowly_and_unevenly() {
    let hum = engine();
    // A loop under 8 s is heard as one.
    assert!(hum.len() >= 8 * RATE as usize, "{} samples", hum.len());
    // Its loudness, second by second, changes by a little (under 6 dB),
    // and not the same each time.
    let seconds: Vec<f32> = (0..ENGINE_LOOP as usize)
        .map(|s| loudness(&hum, s as f32, s as f32 + 1.0))
        .collect();
    let most = seconds.iter().copied().fold(0.0, f32::max);
    let least = seconds.iter().copied().fold(f32::MAX, f32::min);
    assert!(most / least > 1.08 && most / least < 2.0, "{seconds:?}");
    let changes: Vec<f32> = seconds.windows(2).map(|w| w[1] - w[0]).collect();
    let first = changes[0];
    assert!(
        changes
            .iter()
            .any(|c| (c - first).abs() > 0.1 * first.abs().max(0.01)),
        "{changes:?}"
    );
}

#[test]
fn the_horn_blows_then_dies_away() {
    let horn = horn();
    let blowing = loudness(&horn, 0.5, 2.0);
    assert!(blowing > 0.15, "{blowing}");
    assert!(
        loudness(
            &horn,
            horn.len() as f32 / RATE as f32 - 0.2,
            horn.len() as f32 / RATE as f32
        ) < 0.1 * blowing
    );
}

#[test]
fn a_ramps_hydraulics_last_its_swing_and_end_in_a_clank() {
    let ramp = ramp();
    let swing = super::super::run::SWING as f32;
    let working = loudness(&ramp, 1.0, swing - 1.0);
    assert!(working > 0.02, "{working}");
    let clank = loudness(&ramp, swing - 0.15, swing);
    assert!(clank > 2.0 * working, "{clank} vs {working}");
}
