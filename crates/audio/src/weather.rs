//! The weather's own sound: rain, falling snow, wind and thunder, made as
//! it plays (no sound files, so nothing loops or repeats, and every layer
//! follows how hard the weather is from moment to moment).
//!
//! The host says how hard each layer is ([`GameAudio::set_weather`](crate::GameAudio::set_weather));
//! the engine hands that to a [`WeatherSynth`] playing on a spatial track
//! of its own, heard like an outdoor bed: whole out of doors, and indoors
//! quieter, duller and from the openings' side.
//!
//! - Rain: a sheet of fine hiss, single drops ticking at a rate that grows
//!   with the rain, and a low roar in a downpour.
//! - Snow: a faint soft hush.
//! - Wind: low rushing noise whose pitch and loudness gust, with a whistle
//!   in a gale.
//! - Thunder: a crack when the stroke is near, then a low roll with bumps,
//!   longer and darker the further it is.

use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use kira::Frame;
use kira::info::Info;
use kira::sound::{Sound, SoundData};

/// How hard each layer of the weather is heard: 0 to 1 is how hard it
/// rains, snows or blows, and past 1 (up to 4) only louder.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeatherLayers {
    pub rain: f32,
    pub snow: f32,
    pub wind: f32,
}

impl WeatherLayers {
    /// Whether any layer can be heard.
    pub fn audible(self) -> bool {
        self.rain > 0.0 || self.snow > 0.0 || self.wind > 0.0
    }

    fn clamped(self) -> Self {
        let unit = |value: f32| {
            if value.is_finite() {
                value.clamp(0.0, MOST_LAYER)
            } else {
                0.0
            }
        };
        Self {
            rain: unit(self.rain),
            snow: unit(self.snow),
            wind: unit(self.wind),
        }
    }
}

/// One clap of thunder to come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Seconds until it's heard (below 0: it began that long ago).
    pub delay: f64,
    /// How loud: 1 a full clap (up to 4).
    pub strength: f32,
    /// 0 far (a long low roll) to 1 overhead (a crack first).
    pub near: f32,
    /// Which way the stroke is, along the ground (world X and Z).
    pub way: [f32; 2],
}

/// The most a layer or a clap is turned up.
const MOST_LAYER: f32 = 4.0;
/// Seconds the layers take to follow a change, so nothing jumps.
const LAYER_GLIDE: f32 = 0.5;
/// The most claps of thunder heard at once; past it the newest waits out.
const MOST_CLAPS: usize = 4;
/// A clap that began longer ago than this isn't worth starting.
const STALE_CLAP: f64 = 2.0;
/// How loud the whole weather is, before SoundService's volumes: an
/// ambience under the game, a downpour about -20 dB.
const LOUDNESS: f32 = 1.4;
/// The most drops ticking at once.
const MOST_DROPS: usize = 12;

/// The layers as the host last set them, shared with the sound.
#[derive(Default)]
pub(crate) struct WeatherParams {
    rain: AtomicU32,
    snow: AtomicU32,
    wind: AtomicU32,
}

impl WeatherParams {
    pub(crate) fn set(&self, layers: WeatherLayers) {
        let layers = layers.clamped();
        self.rain.store(layers.rain.to_bits(), Ordering::Relaxed);
        self.snow.store(layers.snow.to_bits(), Ordering::Relaxed);
        self.wind.store(layers.wind.to_bits(), Ordering::Relaxed);
    }

    fn get(&self) -> WeatherLayers {
        WeatherLayers {
            rain: f32::from_bits(self.rain.load(Ordering::Relaxed)),
            snow: f32::from_bits(self.snow.load(Ordering::Relaxed)),
            wind: f32::from_bits(self.wind.load(Ordering::Relaxed)),
        }
    }
}

/// The engine's side of a playing [`WeatherSynth`]: dropping it ends the
/// sound.
pub(crate) struct WeatherControl {
    pub(crate) params: Arc<WeatherParams>,
    pub(crate) strikes: Sender<(Strike, f32)>,
    // Each strike goes with how far to the listener's right it is, -1 to 1.
}

/// What [`kira`] plays: a new [`WeatherSynth`] and its [`WeatherControl`].
pub(crate) struct WeatherSynthData {
    pub(crate) seed: u32,
}

impl SoundData for WeatherSynthData {
    type Error = std::convert::Infallible;
    type Handle = WeatherControl;

    fn into_sound(self) -> Result<(Box<dyn Sound>, Self::Handle), Self::Error> {
        let params = Arc::new(WeatherParams::default());
        let (strikes, heard) = channel();
        let synth = WeatherSynth::new(Arc::clone(&params), heard, self.seed);
        Ok((Box::new(synth), WeatherControl { params, strikes }))
    }
}

/// White noise from a small xorshift generator, -1 to 1.
#[derive(Clone, Copy)]
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// 0 to 1.
    fn unit(&mut self) -> f32 {
        self.next() * 0.5 + 0.5
    }
}

/// How much of a step a one-pole filter at `cutoff` Hz takes each sample.
fn pole(cutoff: f32, dt: f32) -> f32 {
    1.0 - (-TAU * cutoff * dt).exp()
}

/// What white noise through a one-pole low-pass stepping `a` is scaled by
/// to stay as loud.
fn pole_gain(a: f32) -> f32 {
    ((2.0 - a) / a.max(1e-6)).sqrt()
}

/// A state-variable filter (Chamberlin's): its band-pass.
#[derive(Clone, Copy, Default)]
struct BandPass {
    low: f32,
    band: f32,
}

impl BandPass {
    /// `x` through a band at `f` (2 sin(pi fc dt)) with damping `q` (1/Q).
    fn run(&mut self, x: f32, f: f32, q: f32) -> f32 {
        self.low += f * self.band;
        let high = x - self.low - q * self.band;
        self.band += f * high;
        self.band
    }
}

fn band_f(cutoff: f32, dt: f32) -> f32 {
    2.0 * (std::f32::consts::PI * (cutoff * dt).min(0.2)).sin()
}

/// One ear's filters.
#[derive(Clone, Copy, Default)]
struct Ear {
    noise_low: f32,
    sheet_high: f32,
    sheet_low: f32,
    roar_low: [f32; 2],
    hush_high: f32,
    hush_low: f32,
    rush_low: f32,
    rush: BandPass,
    whistle: BandPass,
    drops_high: f32,
    crack_high: f32,
    roll_low: [f32; 2],
}

/// One drop ticking.
#[derive(Clone, Copy, Default)]
struct Drop {
    level: [f32; 2],
    fade: f32,
}

/// One clap of thunder playing (or waiting to).
#[derive(Clone, Copy)]
struct Clap {
    /// Seconds since it began (below 0: still to come).
    time: f32,
    strength: f32,
    near: f32,
    /// How long its roll lasts.
    length: f32,
    /// The roll's slow bumps: now and where they're going.
    bump: f32,
    bump_to: f32,
    bump_in: f32,
    /// Its loudness, left and right.
    pan: [f32; 2],
}

/// Plays the weather ([`WeatherSynthData`]).
pub(crate) struct WeatherSynth {
    params: Arc<WeatherParams>,
    strikes: Receiver<(Strike, f32)>,
    /// The layers as heard now, gliding toward the params.
    now: WeatherLayers,
    noise: [Noise; 2],
    ears: [Ear; 2],
    /// Wind gusts: how hard now, where it's going and when it next turns.
    gust: f32,
    gust_to: f32,
    gust_in: f32,
    drops: [Drop; MOST_DROPS],
    claps: [Option<Clap>; MOST_CLAPS],
}

impl WeatherSynth {
    fn new(params: Arc<WeatherParams>, strikes: Receiver<(Strike, f32)>, seed: u32) -> Self {
        Self {
            params,
            strikes,
            now: WeatherLayers::default(),
            noise: [
                Noise::new(seed ^ 0x9e37_79b9),
                Noise::new(seed ^ 0x85eb_ca6b),
            ],
            ears: [Ear::default(); 2],
            gust: 0.6,
            gust_to: 0.6,
            gust_in: 0.0,
            drops: [Drop::default(); MOST_DROPS],
            claps: [None; MOST_CLAPS],
        }
    }

    /// Starts the thunder the host sent since the last block.
    fn take_strikes(&mut self) {
        while let Ok((strike, right)) = self.strikes.try_recv() {
            if !strike.delay.is_finite() || strike.delay < -STALE_CLAP {
                continue;
            }
            let Some(slot) = self.claps.iter_mut().find(|clap| clap.is_none()) else {
                continue;
            };
            let near = strike.near.clamp(0.0, 1.0);
            let side = if right.is_finite() {
                right.clamp(-1.0, 1.0) * 0.6
            } else {
                0.0
            };
            *slot = Some(Clap {
                time: -(strike.delay as f32),
                strength: if strike.strength.is_finite() {
                    strike.strength.clamp(0.0, MOST_LAYER)
                } else {
                    0.0
                },
                near,
                length: 2.0 + 3.5 * (1.0 - near) + self.noise[1].unit(),
                bump: 1.0,
                bump_to: 1.0,
                bump_in: 0.0,
                pan: [(1.0 - side).sqrt(), (1.0 + side).sqrt()],
            });
        }
    }

    fn quiet(&self) -> bool {
        !self.now.audible() && self.claps.iter().all(Option::is_none)
    }
}

impl Sound for WeatherSynth {
    fn process(&mut self, out: &mut [Frame], dt: f64, _info: &Info) {
        self.take_strikes();
        let dt = dt as f32;
        let block = dt * out.len() as f32;
        let target = self.params.get();
        let glide = 1.0 - (-block / LAYER_GLIDE).exp();
        let toward = |now: f32, to: f32| {
            let next = now + (to - now) * glide;
            if next < 1e-4 && to == 0.0 { 0.0 } else { next }
        };
        self.now = WeatherLayers {
            rain: toward(self.now.rain, target.rain),
            snow: toward(self.now.snow, target.snow),
            wind: toward(self.now.wind, target.wind),
        };
        if self.quiet() {
            out.fill(Frame::ZERO);
            return;
        }
        // How hard it is (to 1), and past that how much louder.
        let WeatherLayers { rain, snow, wind } = self.now;
        let (rain_up, snow_up, wind_up) = (rain.max(1.0), snow.max(1.0), wind.max(1.0));
        let (rain, snow, wind) = (rain.min(1.0), snow.min(1.0), wind.min(1.0));

        // Gusts turn every couple of seconds and glide there.
        self.gust_in -= block;
        if self.gust_in <= 0.0 {
            self.gust_to = 0.25 + 0.75 * self.noise[0].unit();
            self.gust_in = 1.5 + 3.0 * self.noise[1].unit();
        }
        self.gust += (self.gust_to - self.gust) * (1.0 - (-block / 1.2).exp());
        let gust = self.gust;

        // This block's filters and levels.
        let noise_a = pole(9000.0, dt);
        let sheet_high = pole(700.0, dt);
        let sheet_low = pole(5500.0, dt);
        let sheet = 0.26 * rain.powf(0.7) * rain_up;
        let roar_a = pole(350.0, dt);
        let roar = 0.3 * rain.powf(1.6) * pole_gain(roar_a) * rain_up;
        let hush_high = pole(1800.0, dt);
        let hush_low = pole(6000.0, dt);
        let hush = 0.035 * snow.sqrt() * (0.8 + 0.2 * gust) * snow_up;
        let rush_low = pole(1200.0, dt);
        let rush_f = band_f(110.0 + 520.0 * gust * (0.4 + 0.6 * wind), dt);
        let rush = 0.7 * wind * (0.35 + 0.65 * gust) * wind_up;
        let whistle_f = band_f(650.0 + 900.0 * gust, dt);
        let whistle = 0.05 * ((wind - 0.45) / 0.55).clamp(0.0, 1.0) * gust * gust * wind_up;
        let drop_rate = (30.0 + 1100.0 * rain) * dt;
        let drop_level = 0.45 * rain.sqrt() * rain_up;
        let drops_high = pole(1500.0, dt);
        let crack_high = pole(1800.0, dt);
        // The roll is brighter the nearer its nearest clap.
        let dark = pole(70.0 + 130.0 * self.claps_near(), dt);
        let dark_gain = pole_gain(dark);

        for frame in out.iter_mut() {
            // A new drop now and then, somewhere between the ears.
            if rain > 0.0
                && self.noise[0].unit() < drop_rate
                && let Some(drop) = self.drops.iter_mut().find(|drop| drop.level == [0.0; 2])
            {
                let loud = drop_level * (0.15 + 0.85 * self.noise[1].unit().powi(3));
                let side = self.noise[0].next();
                let length = 0.0015 + 0.006 * self.noise[1].unit();
                *drop = Drop {
                    level: [loud * (1.0 - side).sqrt(), loud * (1.0 + side).sqrt()],
                    fade: (-dt / length).exp(),
                };
            }
            let mut drops = [0.0f32; 2];
            for drop in &mut self.drops {
                if drop.level == [0.0; 2] {
                    continue;
                }
                let tick = self.noise[1].next();
                drops[0] += tick * drop.level[0];
                drops[1] += tick * drop.level[1];
                drop.level = drop.level.map(|level| level * drop.fade);
                if drop.level[0].max(drop.level[1]) < 1e-4 {
                    drop.level = [0.0; 2];
                }
            }

            // Thunder: shared by both ears, each clap panned.
            let mut crack_in = [0.0f32; 2];
            let mut roll_in = [0.0f32; 2];
            for slot in &mut self.claps {
                let Some(clap) = slot else { continue };
                clap.time += dt;
                if clap.time < 0.0 {
                    continue;
                }
                let t = clap.time;
                if t > clap.length + 0.5 {
                    *slot = None;
                    continue;
                }
                clap.bump_in -= dt;
                if clap.bump_in <= 0.0 {
                    clap.bump_to = 0.3 + 0.9 * self.noise[0].unit();
                    clap.bump_in = 0.12 + 0.35 * self.noise[1].unit();
                }
                clap.bump += (clap.bump_to - clap.bump) * (1.0 - (-dt / 0.08).exp());
                let attack = 0.05 + 0.35 * (1.0 - clap.near);
                let roll = (1.0 - (-t / attack).exp())
                    * (-t / (clap.length * 0.35)).exp()
                    * clap.bump
                    * clap.strength
                    * (0.6 + 0.4 * clap.near);
                let crack = if clap.near > 0.5 {
                    (-t / 0.07).exp()
                        * (1.0 - (-t / 0.002).exp())
                        * clap.strength
                        * (clap.near - 0.5)
                        * 2.0
                } else {
                    0.0
                };
                for ear in 0..2 {
                    roll_in[ear] += roll * clap.pan[ear];
                    crack_in[ear] += crack * clap.pan[ear];
                }
            }
            let thunder = roll_in[0] > 0.0 || roll_in[1] > 0.0 || crack_in[0] > 0.0;

            let mut sides = [0.0f32; 2];
            for (index, side) in sides.iter_mut().enumerate() {
                let white = self.noise[index].next();
                let ear = &mut self.ears[index];
                ear.noise_low += noise_a * (white - ear.noise_low);
                let soft = ear.noise_low;
                let mut sum = 0.0;
                if rain > 0.0 {
                    ear.sheet_high += sheet_high * (soft - ear.sheet_high);
                    let high = soft - ear.sheet_high;
                    ear.sheet_low += sheet_low * (high - ear.sheet_low);
                    sum += ear.sheet_low * sheet;
                    ear.roar_low[0] += roar_a * (white - ear.roar_low[0]);
                    ear.roar_low[1] += roar_a * (ear.roar_low[0] - ear.roar_low[1]);
                    sum += ear.roar_low[1] * roar;
                    ear.drops_high += drops_high * (drops[index] - ear.drops_high);
                    sum += drops[index] - ear.drops_high;
                }
                if snow > 0.0 {
                    ear.hush_high += hush_high * (soft - ear.hush_high);
                    let high = soft - ear.hush_high;
                    ear.hush_low += hush_low * (high - ear.hush_low);
                    sum += ear.hush_low * hush;
                }
                if wind > 0.0 {
                    ear.rush_low += rush_low * (white - ear.rush_low);
                    sum += ear.rush.run(ear.rush_low, rush_f, 0.7) * rush * 2.2;
                    if whistle > 0.0 {
                        sum += ear.whistle.run(white, whistle_f, 0.08) * whistle;
                    }
                }
                if thunder {
                    ear.crack_high += crack_high * (white - ear.crack_high);
                    sum += (white - ear.crack_high) * crack_in[index] * 0.9;
                    ear.roll_low[0] += dark * (white - ear.roll_low[0]);
                    ear.roll_low[1] += dark * (ear.roll_low[0] - ear.roll_low[1]);
                    sum += ear.roll_low[1] * roll_in[index] * dark_gain * 1.1;
                }
                // Never past full scale, softly.
                *side = (sum * LOUDNESS).tanh();
            }
            *frame = Frame {
                left: sides[0],
                right: sides[1],
            };
        }
    }

    fn finished(&self) -> bool {
        // The engine dropped its control: nothing will set the weather.
        Arc::strong_count(&self.params) == 1
    }
}

impl WeatherSynth {
    /// How near the nearest clap playing is (the roll is brighter near).
    fn claps_near(&self) -> f32 {
        self.claps
            .iter()
            .flatten()
            .filter(|clap| clap.time >= 0.0)
            .map(|clap| clap.near)
            .fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth() -> (WeatherSynth, WeatherControl) {
        let params = Arc::new(WeatherParams::default());
        let (strikes, heard) = channel();
        (
            WeatherSynth::new(Arc::clone(&params), heard, 7),
            WeatherControl { params, strikes },
        )
    }

    #[test]
    fn it_ends_once_the_engine_lets_go() {
        let (synth, control) = synth();
        assert!(!synth.finished());
        drop(control);
        assert!(synth.finished());
    }

    #[test]
    fn layers_are_kept_between_0_and_4() {
        let params = WeatherParams::default();
        params.set(WeatherLayers {
            rain: 9.0,
            snow: f32::NAN,
            wind: -1.0,
        });
        assert_eq!(
            params.get(),
            WeatherLayers {
                rain: 4.0,
                snow: 0.0,
                wind: 0.0
            }
        );
    }
}
