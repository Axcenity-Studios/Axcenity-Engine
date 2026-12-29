//! The ferry's own sounds, made here so nothing is borrowed from a real
//! ship: its engines' hum (looped, its loudness and pitch following its
//! speed), its horn as it sets off, and its ramps' hydraulics ending in
//! the clank of the ramp landing. 16-bit mono WAV kept in a project's
//! runtime assets, played by Sounds on the hull and ramps (`Speakers`).

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, World};

/// Samples a second.
pub const RATE: u32 = 22_050;

/// The engines' hum: nine seconds that loop.
pub const ENGINE: &str = ":runtime/ferry-engine.wav";
/// The horn: one long low blast.
pub const HORN: &str = ":runtime/ferry-horn.wav";
/// A ramp swinging: hydraulics for its whole swing, then a clank.
pub const RAMP: &str = ":runtime/ferry-ramp.wav";

/// How long the engine loop is (seconds): long enough that its slow
/// swells don't read as a pattern, and a whole number of cycles of every
/// tone and swell in it, so it loops without a click.
pub const ENGINE_LOOP: f32 = 9.0;
/// The two engines' firing rates (hertz): a medium-speed diesel's, the
/// second a little faster so the pair beat slowly (about once every two
/// seconds), each a whole number of firings (324 and 328) in the loop.
const FIRING: [f32; 2] = [36.0, 328.0 / 9.0];
/// Each engine's slow swells: (period in seconds, a whole fraction of
/// the loop; how much its loudness and its pitch change; where it starts).
const SWELLS: [[(f32, f32, f32, f32); 2]; 2] = [
    [(9.0, 0.1, 0.004, 0.0), (3.0, 0.05, 0.002, 1.3)],
    [(4.5, 0.09, 0.003, 2.1), (1.8, 0.04, 0.0015, 0.4)],
];
/// The horn's two notes (hertz), a low fifth apart, and how long it blows.
const HORN_NOTES: [f32; 2] = [98.0, 147.0];
const HORN_LONG: f32 = 2.6;

/// Keeps the three sounds in `assets`, for Sounds to play.
pub fn keep(assets: &Assets) {
    for (file, samples) in [
        (ENGINE, engine as fn() -> Vec<f32>),
        (HORN, horn),
        (RAMP, ramp),
    ] {
        if assets.read_file(file).is_err() {
            assets.insert_file(file, wav(&samples()));
        }
    }
}

/// Noise from -1 to 1, the same every time: `state` is its seed.
fn noise(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 8) as f32 / (1u32 << 23) as f32 - 1.0
}

/// The engines: two of them, each its firing rate and its harmonics and
/// a thump of low rumble each firing, rising and falling slowly and a
/// little unevenly (two swells each, of different lengths), and a little
/// mechanical hiss. Nine seconds; every tone and swell a whole number of
/// cycles long and the rumble's noise crossfaded over the seam, so it
/// loops smoothly.
pub fn engine() -> Vec<f32> {
    let count = (ENGINE_LOOP * RATE as f32) as usize;
    let tau = std::f32::consts::TAU;
    // The rumble: noise through a low-pass filter, a little longer than
    // the loop so its end can be faded into its start.
    let fade = RATE as usize / 5;
    let mut state = 7;
    let mut low = 0.0;
    let mut lower = 0.0;
    let mut hiss_low = 0.0;
    // Filtered twice, so it's a low rumble with no edge to it.
    let rumble: Vec<(f32, f32)> = (0..count + fade)
        .map(|_| {
            let n = noise(&mut state);
            low += (n - low) * 0.03;
            lower += (low - lower) * 0.03;
            hiss_low += (n - hiss_low) * 0.3;
            (lower, n - hiss_low)
        })
        .collect();
    (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let (mut rumble_now, mut hiss_now) = rumble[i];
            if i < fade {
                let k = i as f32 / fade as f32;
                let (r, s) = rumble[count + i];
                rumble_now = rumble_now * k + r * (1.0 - k);
                hiss_now = hiss_now * k + s * (1.0 - k);
            }
            let mut out = 0.008 * hiss_now;
            for (engine, firing) in FIRING.into_iter().enumerate() {
                // How loud it is now, and how many firings it has made:
                // its pitch wavers with its swells, worked out whole so
                // the count comes back to a whole number at the seam.
                let mut loud = 1.0;
                // The second fires between the first's firings.
                let mut fired = firing * t + 0.5 * engine as f32;
                for (period, louder, faster, from) in SWELLS[engine] {
                    let turn = tau * t / period + from;
                    loud += louder * turn.sin();
                    fired -= firing * faster * period / tau * (turn.cos() - from.cos());
                }
                // Harmonics of half the firing rate fall off gently; a
                // few carry more, as a hull's resonances do.
                let mut tone = 0.0;
                for h in 1..=12 {
                    let weight =
                        (1.0 / (h as f32).powf(0.9)) * if h == 4 || h == 6 { 1.6 } else { 1.0 };
                    let at = (fired * h as f32 / 2.0).fract();
                    tone += weight * (tau * at + h as f32 * (0.7 + engine as f32)).sin();
                }
                // Each firing's thump swells in and dies away, with no
                // edge to click.
                let beat = fired.fract() / 0.11;
                let thump = beat * (1.0 - beat).exp();
                out += 0.45 * loud * (0.09 * tone + 2.0 * rumble_now * (0.5 + thump));
            }
            out
        })
        .map(|s| s.clamp(-1.0, 1.0))
        .collect()
}

/// The horn: two low notes together, rich in harmonics (a reed's), rising
/// in quickly, wavering a little, and dying away.
pub fn horn() -> Vec<f32> {
    let count = ((HORN_LONG + 0.8) * RATE as f32) as usize;
    let tau = std::f32::consts::TAU;
    let mut phases = [0.0f32; 2];
    (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let rise = (t / 0.15).min(1.0);
            let fall = if t < HORN_LONG {
                1.0
            } else {
                (-(t - HORN_LONG) * 6.0).exp()
            };
            let mut out = 0.0;
            for (k, hz) in HORN_NOTES.into_iter().enumerate() {
                // Its pitch sags a little as it starts, then wavers.
                let bend = 1.0 - 0.03 * (-t * 8.0).exp() + 0.002 * (tau * 5.0 * t).sin();
                phases[k] += hz * bend / RATE as f32;
                let p = phases[k];
                for h in 1..=14 {
                    out +=
                        (tau * h as f32 * p).sin() / h as f32 * if h % 2 == 1 { 1.0 } else { 0.6 };
                }
            }
            0.22 * rise * fall * out
        })
        .map(|s| s.clamp(-1.0, 1.0))
        .collect()
}

/// A ramp swinging over `super::run::SWING` seconds: a hydraulic pump's
/// whine, rising a little in pitch as it works, over its motor's hum and
/// the hiss of oil, then the ramp landing: a clank (a burst of noise and
/// steel ringing).
pub fn ramp() -> Vec<f32> {
    let swing = super::run::SWING as f32;
    let count = ((swing + 0.9) * RATE as f32) as usize;
    let tau = std::f32::consts::TAU;
    let mut state = 11;
    let mut hiss = 0.0;
    let mut whine = 0.0f32;
    let land = swing - 0.15;
    (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let n = noise(&mut state);
            hiss += (n - hiss) * 0.15;
            let working = (t / 0.3).min(1.0) * ((land - t) / 0.2).clamp(0.0, 1.0);
            whine += (210.0 + 30.0 * (t / swing)) / RATE as f32;
            let pump = (tau * whine).sin()
                + 0.4 * (tau * 2.0 * whine).sin()
                + 0.15 * (tau * 3.0 * whine).sin();
            let motor = (tau * 50.0 * t).sin() + 0.5 * (tau * 100.0 * t).sin();
            let mut out = working * (0.07 * pump + 0.08 * motor + 0.12 * hiss);
            if t >= land {
                let since = t - land;
                let burst = (-since * 30.0).exp() * n;
                let ring = [(310.0, 1.0), (780.0, 0.6), (1430.0, 0.4)]
                    .into_iter()
                    .map(|(hz, a)| a * (tau * hz * since).sin())
                    .sum::<f32>()
                    * (-since * 6.0).exp();
                out += 0.6 * burst + 0.25 * ring;
            }
            out
        })
        .map(|s| s.clamp(-1.0, 1.0))
        .collect()
}

/// `samples` from -1 to 1 as 16-bit mono WAV bytes at [`RATE`].
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + samples.len() * 2);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        bytes.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
    }
    bytes
}

/// Units in `metres`.
fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// A Sound called `name` on `part` playing `file`, at full loudness
/// within `near` metres, silent by `far`.
fn speaker(
    world: &mut World,
    part: InstanceId,
    name: &str,
    file: &str,
    (near, far): (f64, f64),
    looped: bool,
) -> Option<InstanceId> {
    let sound = world.create(ClassName::Sound).ok()?;
    let _ = world.set_name(sound, name);
    for (key, value) in [
        ("SoundId", Value::String(file.to_owned())),
        ("Volume", Value::Number(if looped { 0.4 } else { 0.9 })),
        ("Looped", Value::Bool(looped)),
        ("Spatial", Value::Bool(true)),
        ("RollOffMinDistance", Value::Number(u(near))),
        ("RollOffMaxDistance", Value::Number(u(far))),
    ] {
        let _ = world.set_property(sound, key, value);
    }
    world.set_parent(sound, Some(part)).ok()?;
    Some(sound)
}

/// Its Sounds: the engines and horn on the hull, one on each ramp.
#[derive(Clone, Debug)]
pub(crate) struct Speakers {
    pub engine: InstanceId,
    pub horn: InstanceId,
    pub ramps: [InstanceId; 2],
}

impl Speakers {
    /// Puts them on `hull` and `ramps`: the engines heard to 150 m, the
    /// horn across the water to 2 km, the ramps to 80 m.
    pub(crate) fn on(
        world: &mut World,
        hull: InstanceId,
        ramps: [InstanceId; 2],
    ) -> Option<Speakers> {
        Some(Speakers {
            engine: speaker(world, hull, "FerryEngine", ENGINE, (15.0, 150.0), true)?,
            horn: speaker(world, hull, "FerryHorn", HORN, (60.0, 2000.0), false)?,
            ramps: [
                speaker(world, ramps[0], "FerryRampSound", RAMP, (8.0, 80.0), false)?,
                speaker(world, ramps[1], "FerryRampSound", RAMP, (8.0, 80.0), false)?,
            ],
        })
    }

    /// Plays the sound `id` from its start.
    pub(crate) fn play(world: &mut World, id: InstanceId) {
        let _ = world.set_property(id, "TimePosition", Value::Number(0.0));
        let _ = world.set_property(id, "Playing", Value::Bool(true));
    }

    /// The engines' hum at `share` of its top speed (0 to 1): idling
    /// quietly and low at a slip, louder and a little higher at speed.
    /// Only written when it changes enough to hear.
    pub(crate) fn hum(&self, world: &mut World, share: f64) {
        let share = share.clamp(0.0, 1.0);
        let volume = 0.3 + 0.45 * share;
        let pitch = 0.85 + 0.3 * share;
        let now = |name: &str| {
            world
                .get(self.engine)
                .and_then(|i| i.property(name))
                .and_then(Value::as_number)
        };
        let (was_volume, was_pitch) = (now("Volume"), now("PlaybackSpeed"));
        if was_volume.is_none_or(|v| (v - volume).abs() > 0.01) {
            let _ = world.set_property(self.engine, "Volume", Value::Number(volume));
        }
        if was_pitch.is_none_or(|v| (v - pitch).abs() > 0.005) {
            let _ = world.set_property(self.engine, "PlaybackSpeed", Value::Number(pitch));
        }
        let playing = world
            .get(self.engine)
            .and_then(|i| i.property("Playing"))
            .and_then(Value::as_bool);
        if playing != Some(true) {
            let _ = world.set_property(self.engine, "Playing", Value::Bool(true));
        }
    }
}

#[cfg(test)]
#[path = "sounds_tests.rs"]
mod tests;
