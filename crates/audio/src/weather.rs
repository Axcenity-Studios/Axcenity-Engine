//! The weather's own sound: rain, falling snow, wind and thunder, made as
//! it plays (so every layer follows how hard the weather is from moment
//! to moment), with rain on hard surfaces from recordings
//! ([`RainBeds`]).
//!
//! The host says how hard each layer is ([`GameAudio::set_weather`](crate::GameAudio::set_weather));
//! the engine hands that to a [`WeatherSynth`] playing on a track of its
//! own, heard like an outdoor bed: whole and all round out of doors (both
//! ears hear different drops, so it's wide, not a point overhead), and
//! indoors quieter, duller, narrower and from the openings' side
//! ([`WeatherParams::set_heard`]).
//!
//! - Rain (Paul, 2026-12-24: "really loud and overwhelming", "sounds like
//!   I am inside"): mostly the bright hiss of drops striking all round,
//!   single drops pattering near, and in a downpour only a soft low body.
//!   A low rumble with little else is what rain on a roof sounds like
//!   from under it, so outdoors the lows stay well under the hiss, and
//!   shut in the rumble grows as the roof's drumming.
//! - Snow: a faint soft hush.
//! - Wind: low rushing noise whose pitch and loudness gust, with a whistle
//!   in a gale.
//! - Thunder: a crack when the stroke is near, then a low roll with bumps,
//!   longer and darker the further it is.

use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use axcenity_core::sound::rain::{RainMix, RainSurface};

use crate::rain_beds::RainBeds;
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
    /// What the rain falls on round the listener (`sim::RainSurfaces`):
    /// each surface's drops sound their own.
    pub surfaces: RainMix,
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
            surfaces: RainMix::from_weights(self.surfaces.0),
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
/// How loud the whole weather is, before SoundService's volumes. Until
/// 2026-12-24 one kira spatial track folded both ears into one and heard
/// it from overhead (about 8 dB down); played wide now, this keeps wind,
/// snow and thunder as loud as they were.
const LOUDNESS: f32 = 0.56;
/// How loud the rain's layers are (at LOUDNESS): its hiss, its low body in
/// a downpour and its nearest drops. Every Intensity is heard about 8 dB
/// (A-weighted) under what it was before 2026-12-24, about half as loud;
/// SoundService's `RainVolume` turns it back up (to 4).
const RAIN_HISS: f32 = 0.11;
const RAIN_BODY: f32 = 0.022;
const RAIN_DROPS: f32 = 0.26;
/// How loud rain on glass is out of doors (a soft patter on the pane) and
/// heard from inside the room (fuller; Paul, 2026-12-24: the fuller one
/// "a bit loud", but right "on interior windows").
const GLASS_OUTDOORS: f32 = 0.8;
const GLASS_INSIDE: f32 = 1.4;
/// How loud the recordings of rain on hard ground, metal, glass, wood and
/// water play (`assets/sounds/rain/`, each matched to -28 dB).
const RAIN_BEDS: f32 = 1.2;
/// The low drumming of rain on the roof over a shut-in listener, added to
/// the body as the outdoors closes off (`open` 1 to 0): the walls' low-pass
/// keeps little of the hiss, and indoors a downpour is that rumble.
const ROOF_BODY: f32 = 0.06;
/// The band the hiss fills, in Hz: from the low mids to the top, as rain
/// sounds in the open.
const HISS_FROM: f32 = 450.0;
const HISS_TO: f32 = 7_000.0;
/// The top of a near drop's tick, in Hz: a splat, not a click.
const DROPS_TO: f32 = 6_000.0;
/// The most drops ticking at once.
const MOST_DROPS: usize = 40;
/// Seconds the surfaces' mix takes to follow a change (walking from the
/// street under a tin porch roof).
const SURFACE_GLIDE: f32 = 0.8;

/// The layers as the host last set them, shared with the sound.
pub(crate) struct WeatherParams {
    rain: AtomicU32,
    snow: AtomicU32,
    wind: AtomicU32,
    /// How out of doors the listener is, 0 shut in to 1 out, and which side
    /// the openings are on (-1 left, 1 right): [`set_heard`](Self::set_heard).
    open: AtomicU32,
    side: AtomicU32,
    /// [`RainMix`]'s shares.
    surfaces: [AtomicU32; 7],
}

impl Default for WeatherParams {
    fn default() -> Self {
        Self {
            rain: AtomicU32::new(0),
            snow: AtomicU32::new(0),
            wind: AtomicU32::new(0),
            open: AtomicU32::new(1f32.to_bits()),
            side: AtomicU32::new(0),
            surfaces: RainMix::default()
                .0
                .map(|share| AtomicU32::new(share.to_bits())),
        }
    }
}

impl WeatherParams {
    pub(crate) fn set(&self, layers: WeatherLayers) {
        let layers = layers.clamped();
        self.rain.store(layers.rain.to_bits(), Ordering::Relaxed);
        self.snow.store(layers.snow.to_bits(), Ordering::Relaxed);
        self.wind.store(layers.wind.to_bits(), Ordering::Relaxed);
        for (slot, share) in self.surfaces.iter().zip(layers.surfaces.0) {
            slot.store(share.to_bits(), Ordering::Relaxed);
        }
    }

    /// How the outdoors is heard: `open` 0 shut in (one narrow sound from
    /// the openings' `side`, -1 left to 1 right of the listener) to 1 out of
    /// doors (wide, all round).
    pub(crate) fn set_heard(&self, open: f32, side: f32) {
        let unit = |value: f32, low: f32, default: f32| {
            if value.is_finite() {
                value.clamp(low, 1.0)
            } else {
                default
            }
        };
        self.open
            .store(unit(open, 0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.side
            .store(unit(side, -1.0, 0.0).to_bits(), Ordering::Relaxed);
    }

    /// How open and which side, as [`set_heard`](Self::set_heard) left them.
    fn heard(&self) -> (f32, f32) {
        (
            f32::from_bits(self.open.load(Ordering::Relaxed)),
            f32::from_bits(self.side.load(Ordering::Relaxed)),
        )
    }

    fn get(&self) -> WeatherLayers {
        WeatherLayers {
            rain: f32::from_bits(self.rain.load(Ordering::Relaxed)),
            snow: f32::from_bits(self.snow.load(Ordering::Relaxed)),
            wind: f32::from_bits(self.wind.load(Ordering::Relaxed)),
            surfaces: RainMix(
                self.surfaces
                    .each_ref()
                    .map(|slot| f32::from_bits(slot.load(Ordering::Relaxed))),
            ),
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
        RainBeds::start();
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
    drops_low: f32,
    crack_high: f32,
    roll_low: [f32; 2],
}

/// One drop on leaves or soft ground: a tick of noise.
#[derive(Clone, Copy, Default)]
struct Drop {
    level: [f32; 2],
    fade: f32,
}

impl Drop {
    fn done(&self) -> bool {
        self.level == [0.0; 2]
    }
}

/// What rain striking each [`RainSurface`] is like.
#[derive(Clone, Copy)]
struct DropSound {
    /// How loud its recording plays ([`RainBeds`]); 0 where the synth
    /// ticks its drops instead.
    bed: f32,
    /// How loud a ticked drop is, and how long (seconds) at the least and
    /// most.
    tick: f32,
    tick_length: (f32, f32),
    /// How many more drops are ticked on it than the base rate.
    busy: f32,
    /// How bright the hiss on it is (1 as on hard ground) and how loud.
    hiss_tone: f32,
    hiss: f32,
}

/// Each surface's rain, in [`RainSurface::ALL`]'s order. Hard ground,
/// metal, glass, wood and water play their recordings; leaves and soft
/// ground tick. The beds' levels match each recording's loudness heard at
/// rain 0.7 to hard ground's, give or take a little for how loud rain on
/// it is (metal and glass louder, water a little softer).
const DROP_SOUNDS: [DropSound; 7] = [
    // Hard: a pavement in rain.
    DropSound {
        bed: 1.0,
        tick: 0.0,
        tick_length: (0.0, 0.0),
        busy: 0.0,
        hiss_tone: 1.0,
        hiss: 0.6,
    },
    // Metal: a garden shed's tin roof.
    DropSound {
        bed: 1.4,
        tick: 0.0,
        tick_length: (0.0, 0.0),
        busy: 0.0,
        hiss_tone: 1.0,
        hiss: 0.5,
    },
    // Glass: soft rain on a window (and from inside, GLASS_INSIDE).
    DropSound {
        bed: 1.4,
        tick: 0.0,
        tick_length: (0.0, 0.0),
        busy: 0.0,
        hiss_tone: 1.0,
        hiss: 0.5,
    },
    // Wood: rain on a porch's boards.
    DropSound {
        bed: 1.1,
        tick: 0.0,
        tick_length: (0.0, 0.0),
        busy: 0.0,
        hiss_tone: 0.8,
        hiss: 0.5,
    },
    // Leaves: a soft, busy crackle.
    DropSound {
        bed: 0.0,
        tick: 0.7,
        tick_length: (0.0006, 0.0025),
        busy: 1.8,
        hiss_tone: 1.0,
        hiss: 0.9,
    },
    // Soft ground: a muffled patter.
    DropSound {
        bed: 0.0,
        tick: 0.35,
        tick_length: (0.002, 0.008),
        busy: 0.8,
        hiss_tone: 0.55,
        hiss: 0.75,
    },
    // Water: rain on a lake, a fizz with small plops.
    DropSound {
        bed: 1.0,
        tick: 0.0,
        tick_length: (0.0, 0.0),
        busy: 0.0,
        hiss_tone: 1.0,
        hiss: 0.5,
    },
];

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
    /// How open and which side, gliding toward the params' (`set_heard`).
    open: f32,
    side: f32,
    noise: [Noise; 2],
    ears: [Ear; 2],
    /// Wind gusts: how hard now, where it's going and when it next turns.
    gust: f32,
    gust_to: f32,
    gust_in: f32,
    drops: [Drop; MOST_DROPS],
    /// The recordings, once decoded, and how far into each it's playing
    /// (frames).
    beds: Option<&'static RainBeds>,
    bed_at: [f64; RainSurface::ALL.len()],
    glass_inside_at: f64,
    claps: [Option<Clap>; MOST_CLAPS],
}

impl WeatherSynth {
    fn new(params: Arc<WeatherParams>, strikes: Receiver<(Strike, f32)>, seed: u32) -> Self {
        Self {
            params,
            strikes,
            now: WeatherLayers::default(),
            open: 1.0,
            side: 0.0,
            noise: [
                Noise::new(seed ^ 0x9e37_79b9),
                Noise::new(seed ^ 0x85eb_ca6b),
            ],
            ears: [Ear::default(); 2],
            gust: 0.6,
            gust_to: 0.6,
            gust_in: 0.0,
            drops: [Drop::default(); MOST_DROPS],
            beds: RainBeds::ready(),
            // Each starts somewhere of its own.
            bed_at: std::array::from_fn(|index| {
                (seed as f64 * 0.37 + index as f64 * 7_919.0) % 44_100.0
            }),
            glass_inside_at: 0.0,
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
        let surface_glide = 1.0 - (-block / SURFACE_GLIDE).exp();
        let mut surfaces = self.now.surfaces.0;
        for (now, to) in surfaces.iter_mut().zip(target.surfaces.0) {
            *now += (to - *now) * surface_glide;
        }
        self.now = WeatherLayers {
            rain: toward(self.now.rain, target.rain),
            snow: toward(self.now.snow, target.snow),
            wind: toward(self.now.wind, target.wind),
            surfaces: RainMix(surfaces),
        };
        let (open, side) = self.params.heard();
        self.open += (open - self.open) * glide;
        self.side += (side - self.side) * glide;
        if self.quiet() {
            out.fill(Frame::ZERO);
            return;
        }
        // How hard it is (to 1), and past that how much louder.
        let WeatherLayers {
            rain,
            snow,
            wind,
            surfaces,
        } = self.now;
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
        let sheet_high = pole(HISS_FROM, dt);
        // The surfaces' mix of drops: how busy, and the hiss's tone.
        let mixed = |of: fn(&DropSound) -> f32| {
            DROP_SOUNDS
                .iter()
                .zip(surfaces.0)
                .map(|(sound, share)| of(sound) * share)
                .sum::<f32>()
        };
        let sheet_low = pole(HISS_TO * mixed(|sound| sound.hiss_tone), dt);
        // The hiss breathes a little with the gusts.
        let sheet =
            RAIN_HISS * rain.powf(0.7) * (0.9 + 0.1 * gust) * mixed(|sound| sound.hiss) * rain_up;
        let roar_a = pole(220.0, dt);
        let body = RAIN_BODY + ROOF_BODY * (1.0 - self.open);
        let roar = body * rain.powf(1.6) * pole_gain(roar_a) * rain_up;
        let hush_high = pole(1800.0, dt);
        let hush_low = pole(6000.0, dt);
        let hush = 0.035 * snow.sqrt() * (0.8 + 0.2 * gust) * snow_up;
        let rush_low = pole(1200.0, dt);
        let rush_f = band_f(110.0 + 520.0 * gust * (0.4 + 0.6 * wind), dt);
        let rush = 0.7 * wind * (0.35 + 0.65 * gust) * wind_up;
        let whistle_f = band_f(650.0 + 900.0 * gust, dt);
        let whistle = 0.05 * ((wind - 0.45) / 0.55).clamp(0.0, 1.0) * gust * gust * wind_up;
        let ticking = mixed(|sound| sound.busy);
        let drop_rate = (30.0 + 700.0 * rain) * ticking * dt;
        // The recordings are of steady rain: quieter (and so further off)
        // as it eases.
        if self.beds.is_none() {
            self.beds = RainBeds::ready();
        }
        let bed_level = RAIN_BEDS * rain.powf(0.8) * rain_up;
        // Rain tapping a window is loudest heard from inside by it; out of
        // doors it's one sound among many.
        // Out of doors a soft patter, from inside the room a fuller beat on
        // the pane, crossing over (as loud either way) as the outdoors
        // closes off.
        let shut_in = (1.0 - self.open).clamp(0.0, 1.0);
        let bed_gains = RainSurface::ALL.map(|surface| {
            let mut gain =
                DROP_SOUNDS[surface.index()].bed * surfaces.0[surface.index()] * bed_level;
            if surface == RainSurface::Glass {
                gain *= GLASS_OUTDOORS * (1.0 - shut_in).sqrt();
            }
            gain
        });
        let glass_inside =
            surfaces.0[RainSurface::Glass.index()] * bed_level * GLASS_INSIDE * shut_in.sqrt();
        let drop_level = RAIN_DROPS * rain.powf(0.4) * rain_up;
        let drops_high = pole(1200.0, dt);
        let drops_low = pole(DROPS_TO, dt);
        let crack_high = pole(1800.0, dt);
        // How wide: both ears' own sound out of doors, folding into one
        // panned toward the openings shut in, as loud either way.
        let width = self.open;
        let pan = self.side * (1.0 - self.open) * 0.7;
        let keep = (2.0 / (1.0 + width * width)).sqrt();
        let narrow = [keep * (1.0 - pan).sqrt(), keep * (1.0 + pan).sqrt()];
        let width = width * keep;
        // The roll is brighter the nearer its nearest clap.
        let dark = pole(70.0 + 130.0 * self.claps_near(), dt);
        let dark_gain = pole_gain(dark);

        for frame in out.iter_mut() {
            // A new drop now and then, somewhere between the ears.
            if rain > 0.0
                && ticking > 0.0
                && self.noise[0].unit() < drop_rate
                && let Some(drop) = self.drops.iter_mut().find(|drop| drop.done())
            {
                let noise = &mut self.noise;
                // Which of the ticking surfaces it strikes, by their shares
                // of the ticks.
                let mut pick = noise[1].unit() * ticking;
                let mut struck = RainSurface::Leaves;
                for (surface, share) in RainSurface::ALL.into_iter().zip(surfaces.0) {
                    let ticks = share * DROP_SOUNDS[surface.index()].busy;
                    if ticks <= 0.0 {
                        continue;
                    }
                    struck = surface;
                    pick -= ticks;
                    if pick <= 0.0 {
                        break;
                    }
                }
                let sound = &DROP_SOUNDS[struck.index()];
                let loud = drop_level * (0.15 + 0.85 * noise[1].unit().powi(3));
                let side = noise[0].next();
                let pan = [(1.0 - side).sqrt(), (1.0 + side).sqrt()];
                let between = |(low, high): (f32, f32), at: f32| low + (high - low) * at;
                let length = between(sound.tick_length, noise[1].unit());
                *drop = Drop {
                    level: pan.map(|ear| ear * loud * sound.tick),
                    fade: (-dt / length).exp(),
                };
            }
            let mut drops = [0.0f32; 2];
            for drop in &mut self.drops {
                if drop.done() {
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

            // The recordings, each by its surface's share.
            let mut beds = [0.0f32; 2];
            if let Some(recorded) = self.beds {
                for (surface, gain) in RainSurface::ALL.into_iter().zip(bed_gains) {
                    let Some(bed) = recorded.of(surface) else {
                        continue;
                    };
                    let at = &mut self.bed_at[surface.index()];
                    if gain > 0.0 {
                        let heard = bed.at(*at);
                        beds[0] += heard.left * gain;
                        beds[1] += heard.right * gain;
                    }
                    *at = bed.on(*at, (bed.rate * dt) as f64);
                }
                if let Some(bed) = recorded.glass_inside() {
                    if glass_inside > 0.0 {
                        let heard = bed.at(self.glass_inside_at);
                        beds[0] += heard.left * glass_inside;
                        beds[1] += heard.right * glass_inside;
                    }
                    self.glass_inside_at = bed.on(self.glass_inside_at, (bed.rate * dt) as f64);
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
                    ear.drops_low += drops_low * (drops[index] - ear.drops_high - ear.drops_low);
                    sum += ear.drops_low + beds[index];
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
                *side = sum * LOUDNESS;
            }
            // Wide out of doors; shut in, one sound from the openings.
            let [left, right] = sides;
            let (mid, apart) = ((left + right) * 0.5, (left - right) * 0.5);
            let [mid_left, mid_right] = narrow;
            *frame = Frame {
                // Never past full scale, softly.
                left: (mid * mid_left + apart * width).tanh(),
                right: (mid * mid_right - apart * width).tanh(),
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
        RainBeds::wait();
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

    /// Three seconds of steady rain all on `surface`, the left ear.
    fn rain_on(surface: RainSurface) -> Vec<f32> {
        rain_heard(surface, 1.0)
    }

    /// The same, `open` to the outdoors (1) or shut in (0).
    fn rain_heard(surface: RainSurface, open: f32) -> Vec<f32> {
        let (mut synth, control) = synth();
        control.params.set(WeatherLayers {
            rain: 0.7,
            surfaces: RainMix::only(surface),
            ..WeatherLayers::default()
        });
        control.params.set_heard(open, 0.0);
        synth.open = open;
        let info = kira::info::MockInfoBuilder::new().build();
        let mut block = [Frame::ZERO; 128];
        let mut left = Vec::new();
        for _ in 0..(48_000 * 3 / 128) {
            synth.process(&mut block, 1.0 / 48_000.0, &info);
            left.extend(block.iter().map(|frame| frame.left));
        }
        // After the layers glide in.
        left.split_off(48_000)
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
    }

    /// `samples` through a two-pole low-pass at `cutoff` Hz.
    fn below(samples: &[f32], cutoff: f32) -> Vec<f32> {
        let a = pole(cutoff, 1.0 / 48_000.0);
        let mut low = [0.0f32; 2];
        samples
            .iter()
            .map(|&sample| {
                low[0] += a * (sample - low[0]);
                low[1] += a * (low[0] - low[1]);
                low[1]
            })
            .collect()
    }

    /// Shares of `samples`' loudness under 1 kHz, from 1 to 4 kHz and over
    /// 4 kHz.
    fn bands(samples: &[f32]) -> [f32; 3] {
        let low = below(samples, 1_000.0);
        let under_4k = below(samples, 4_000.0);
        let mid: Vec<f32> = under_4k.iter().zip(&low).map(|(a, b)| a - b).collect();
        let high: Vec<f32> = samples.iter().zip(&under_4k).map(|(a, b)| a - b).collect();
        let all = rms(samples);
        [rms(&low) / all, rms(&mid) / all, rms(&high) / all]
    }

    /// Paul (2026-12-24): rain on metal, glass or other materials should
    /// sound different, and like the real thing (not bells, keys or
    /// bubbles). Each hard surface plays its recording: wood and glass
    /// knock and tap in the low mids, metal patters in the low kHz,
    /// pavement and water fizz bright, rain on grass is quieter than on
    /// concrete, and none of them is much louder than another.
    #[test]
    fn each_surface_the_rain_falls_on_sounds_its_own() {
        let heard = RainSurface::ALL.map(|surface| {
            let samples = rain_on(surface);
            (surface, rms(&samples), bands(&samples))
        });
        for (surface, loud, bands) in &heard {
            eprintln!("{surface:?}: {loud} {bands:?}");
        }
        let of = |surface: RainSurface| heard[surface.index()];
        let (_, hard, [hard_low, hard_mid, hard_high]) = of(RainSurface::Hard);
        let (_, _, [wood_low, ..]) = of(RainSurface::Wood);
        let (_, _, [glass_low, ..]) = of(RainSurface::Glass);
        let (_, _, [_, metal_mid, metal_high]) = of(RainSurface::Metal);
        let (_, _, [water_low, water_mid, water_high]) = of(RainSurface::Water);
        let (_, soft, _) = of(RainSurface::Soft);
        assert!(wood_low > hard_low * 2.0, "wood knocks low");
        let (_, glass, _) = of(RainSurface::Glass);
        assert!(glass_low > hard_low * 1.5, "glass taps low");
        assert!(
            glass < hard * 0.75,
            "a soft patter on glass out of doors: {glass}"
        );
        assert!(
            metal_mid > hard_mid * 1.2 && metal_high < hard_high,
            "metal patters"
        );
        assert!(
            water_high > 0.3 && water_low < wood_low && water_mid > hard_mid,
            "water fizzes"
        );
        assert!(
            hard_high > hard_mid && hard_high > hard_low,
            "pavement is bright"
        );
        assert!(soft < hard * 0.7, "grass is quieter: {soft} vs {hard}");
        for (surface, loud, _) in heard {
            assert!(loud < hard * 1.6, "{surface:?} no louder than half again");
        }
    }

    /// Paul (2026-12-24): the fuller rain on glass is right "on interior
    /// windows", a softer one out of doors.
    #[test]
    fn rain_on_a_window_is_fuller_from_inside_the_room() {
        let ratio = |open: f32| {
            rms(&rain_heard(RainSurface::Glass, open)) / rms(&rain_heard(RainSurface::Hard, open))
        };
        let (outdoors, inside) = (ratio(1.0), ratio(0.0));
        eprintln!("glass over hard: outdoors {outdoors}, inside {inside}");
        assert!(outdoors < 0.75, "soft out of doors: {outdoors}");
        assert!(inside > outdoors * 1.4, "fuller from inside: {inside}");
    }

    #[test]
    fn layers_are_kept_between_0_and_4() {
        let params = WeatherParams::default();
        params.set(WeatherLayers {
            rain: 9.0,
            snow: f32::NAN,
            wind: -1.0,
            ..WeatherLayers::default()
        });
        assert_eq!(
            params.get(),
            WeatherLayers {
                rain: 4.0,
                snow: 0.0,
                wind: 0.0,
                ..WeatherLayers::default()
            }
        );
    }
}
