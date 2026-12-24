//! What rain striking each hard surface sounds like: a looping stretch of
//! a real recording for each (`assets/sounds/rain/`, CC0 from Freesound;
//! each file's source and licence are in `sources.json` beside them, and
//! `build.sh` there remakes them). The weather synth plays them by the
//! surfaces' shares under its own hiss ([`crate::weather`]).
//!
//! Paul (2026-12-24) on drops made of noise ticks and sine rings: metal
//! "like chandeliers or bells", glass "like keys jingling", wood "like
//! something underwater", water "like a weird blaster". Leaves and earth
//! stay made as they play; he liked them.

use std::io::Cursor;
use std::sync::{Once, OnceLock};

use axcenity_core::sound::rain::RainSurface;
use kira::Frame;
use kira::sound::static_sound::StaticSoundData;

/// One recording, looped: its frames, as 16-bit left and right (a
/// quarter of the room of kira's frames), and how many a second.
pub(crate) struct Bed {
    pub(crate) frames: Box<[[i16; 2]]>,
    pub(crate) rate: f32,
}

const SCALE: f32 = 1.0 / 32_768.0;

impl Bed {
    /// The bed at `at` frames in (wrapping round), between frames by a
    /// straight line.
    pub(crate) fn at(&self, at: f64) -> Frame {
        let length = self.frames.len();
        let whole = at.floor();
        let next = (at - whole) as f32;
        let index = (whole as usize) % length;
        let [a, b] = [self.frames[index], self.frames[(index + 1) % length]];
        let between = |a: i16, b: i16| (a as f32 + (b as f32 - a as f32) * next) * SCALE;
        Frame {
            left: between(a[0], b[0]),
            right: between(a[1], b[1]),
        }
    }

    /// `at` moved on by `frames`, kept within the loop.
    pub(crate) fn on(&self, at: f64, frames: f64) -> f64 {
        (at + frames) % self.frames.len() as f64
    }
}

/// The recordings built into the program, by surface.
static FILES: [(RainSurface, &[u8]); 5] = [
    (
        RainSurface::Hard,
        include_bytes!("../../../assets/sounds/rain/hard.ogg"),
    ),
    (
        RainSurface::Metal,
        include_bytes!("../../../assets/sounds/rain/metal.ogg"),
    ),
    (
        RainSurface::Glass,
        include_bytes!("../../../assets/sounds/rain/glass.ogg"),
    ),
    (
        RainSurface::Wood,
        include_bytes!("../../../assets/sounds/rain/wood.ogg"),
    ),
    (
        RainSurface::Water,
        include_bytes!("../../../assets/sounds/rain/water.ogg"),
    ),
];

/// Rain beating on a window heard from inside the room: fuller than the
/// soft patter heard on glass out of doors (Paul, 2026-12-24).
static GLASS_INSIDE: &[u8] = include_bytes!("../../../assets/sounds/rain/glass_inside.ogg");

/// Each surface's bed, in [`RainSurface::ALL`]'s order (none for leaves
/// and soft ground, whose drops the synth makes), and glass heard from
/// inside.
pub(crate) struct RainBeds {
    beds: [Option<Bed>; RainSurface::ALL.len()],
    glass_inside: Option<Bed>,
}

static BEDS: OnceLock<RainBeds> = OnceLock::new();

impl RainBeds {
    /// Starts decoding the beds on a thread of their own (about 2 MB of
    /// Ogg Vorbis, a few tenths of a second), once.
    pub(crate) fn start() {
        static START: Once = Once::new();
        START.call_once(|| {
            let spawned = std::thread::Builder::new()
                .name("rain beds".to_owned())
                .spawn(|| {
                    BEDS.get_or_init(Self::decode);
                });
            if spawned.is_err() {
                BEDS.get_or_init(Self::decode);
            }
        });
    }

    /// The beds once they're decoded ([`Self::start`]); until then rain on
    /// those surfaces is only the hiss. Doesn't wait or allocate.
    pub(crate) fn ready() -> Option<&'static RainBeds> {
        BEDS.get()
    }

    /// The beds, decoding them here if no thread has yet.
    #[cfg(test)]
    pub(crate) fn wait() -> &'static RainBeds {
        BEDS.get_or_init(Self::decode)
    }

    fn decode() -> Self {
        let mut beds = [const { None }; RainSurface::ALL.len()];
        for (surface, bytes) in &FILES {
            beds[surface.index()] = decode_bed(&format!("{surface:?}"), bytes);
        }
        Self {
            beds,
            glass_inside: decode_bed("glass inside", GLASS_INSIDE),
        }
    }

    pub(crate) fn of(&self, surface: RainSurface) -> Option<&Bed> {
        self.beds[surface.index()].as_ref()
    }

    /// Rain on a window heard from inside the room.
    pub(crate) fn glass_inside(&self) -> Option<&Bed> {
        self.glass_inside.as_ref()
    }

    /// Whether `surface` is heard through a recording.
    #[cfg(test)]
    pub(crate) fn has(&self, surface: RainSurface) -> bool {
        self.of(surface).is_some()
    }
}

/// One file's frames as a [`Bed`], or `None` (said on stderr) if it
/// won't decode.
fn decode_bed(name: &str, bytes: &'static [u8]) -> Option<Bed> {
    match StaticSoundData::from_cursor(Cursor::new(bytes)) {
        Ok(data) if !data.frames.is_empty() => {
            let sample = |value: f32| (value.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
            Some(Bed {
                frames: data
                    .frames
                    .iter()
                    .map(|frame| [sample(frame.left), sample(frame.right)])
                    .collect(),
                rate: data.sample_rate as f32,
            })
        }
        Ok(_) => {
            eprintln!("axcenity-audio: the rain bed {name} is empty");
            None
        }
        Err(err) => {
            eprintln!("axcenity-audio: the rain bed {name}: {err}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bed_is_built_in_and_loops_without_a_click() {
        let beds = RainBeds::wait();
        let mut each: Vec<(String, Option<&Bed>)> = [
            RainSurface::Hard,
            RainSurface::Metal,
            RainSurface::Glass,
            RainSurface::Wood,
            RainSurface::Water,
        ]
        .into_iter()
        .map(|surface| (format!("{surface:?}"), beds.of(surface)))
        .collect();
        each.push(("glass inside".to_owned(), beds.glass_inside()));
        for (surface, bed) in each {
            let bed = bed.unwrap_or_else(|| panic!("{surface}"));
            assert_eq!(bed.rate, 44_100.0, "{surface}");
            let frames = &bed.frames;
            assert!(frames.len() > 44_100 * 20, "{surface} at least 20 s");
            // The step from the last frame to the first is no bigger than
            // the bed's own steps.
            let step = |a: [i16; 2], b: [i16; 2]| (a[0] as i32 - b[0] as i32).abs();
            let mut steps: Vec<i32> = frames.windows(2).map(|w| step(w[0], w[1])).collect();
            steps.sort_unstable();
            let typical = steps[steps.len() * 99 / 100];
            let seam = step(frames[frames.len() - 1], frames[0]);
            assert!(seam <= typical, "{surface} seam {seam} vs {typical}");
        }
        assert!(!beds.has(RainSurface::Leaves) && !beds.has(RainSurface::Soft));
    }

    #[test]
    fn a_bed_wraps_round() {
        let bed = Bed {
            frames: Box::new([[0, 0], [16_384, 16_384]]),
            rate: 2.0,
        };
        assert_eq!(bed.at(0.5).left, 0.25);
        assert_eq!(bed.at(1.5).left, 0.25);
        assert_eq!(bed.at(3.0).left, 0.5);
        assert_eq!(bed.on(1.5, 1.0), 0.5);
    }
}
