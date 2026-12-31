//! Crossovers: where a line's trains cross from one track of a railway to
//! the next after turning back at a terminus ([`route`](crate::transit::route)
//! decides where, past the platforms' end). The train's middle eases from
//! one track's middle to the other's along an S ([`ease`]); the rails it
//! runs on there follow that S a half gauge either side, and the track
//! makes way for them:
//!
//! - each crossover rail starts as a blade lying against the rail it
//!   leaves, a few millimetres low, rises to full height as it parts from
//!   it, and ends the same way against the rail it joins;
//! - where a crossover rail crosses a track's rail (a frog), that rail
//!   has a gap for the wheels' flanges, and its track's other rail a
//!   check rail inside it that holds a through train's wheels to their
//!   line over the gap;
//! - long timbers, laid across every track, carry the rails between the
//!   tracks where ordinary ties don't reach.

use glam::DVec3;

use crate::paths::PathSettings;
use crate::rail_crossings::{Crossed, FLANGEWAY};

use super::{
    Cant, GAUGE, HEAD_UNITS, Piece, Sweep, TILE, frame_at, rail_line, rail_outline, sweep_rail,
    tie_top, track_middles, u,
};

/// One crossover on a railway: along its line (flat units from its first
/// point) where a train starts to leave its track and where it's on the
/// other (`end` is before `start` when it runs toward the railway's
/// first point), and the two tracks' middles (units right of its line).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossover {
    pub start: f64,
    pub end: f64,
    pub from: f64,
    pub to: f64,
}

/// How far along an S from 0 to 1 a train is `t` of the way through a
/// crossover: level at both ends, so it leaves and joins each track
/// running along it.
pub fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The `t` at which [`ease`] reaches `v` (0 to 1).
fn ease_back(v: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if ease(mid) < v {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

/// The most a crossover's tracks may tilt across (rise over run) for its
/// rails to cross theirs level: each track turns about its own inner rail
/// on a curve, so where they tilt more a crossover's rail crosses the
/// other track's rail off its height (the route looks for a level place).
pub const LEVEL_ACROSS: f64 = 0.005;

/// How far apart (units) a crossover rail and the rail it leaves or joins
/// are where its blade's tip lies against it.
const TIP: f64 = 0.012 / 0.35;
/// How far (metres) a blade's tip stands under the rail beside it, rising
/// to the rails' height as the two part by a head's width.
const TIP_DROP: f64 = 0.006;
/// How far past a frog's gap its check rail reaches each way (metres).
const CHECK_PAST: f64 = 1.5;
/// How far inside its running rail a check rail stands (metres between
/// their heads' sides).
const CHECK_FLANGEWAY: f64 = 0.05;
/// How far before a crossover's blades and past them its long timbers are
/// laid (units).
const TIMBERS_PAST: f64 = 1.0 / 0.35;
/// The longest step (units) along a crossover rail between the points it's
/// swept along.
const STEP: f64 = 0.5;

/// Units from a track's middle to each of its rails' middles.
fn half_gauge() -> f64 {
    u(GAUGE / 2.0) + HEAD_UNITS / 2.0
}

impl Crossover {
    /// How far through it (0 to 1) `along` is.
    fn share(&self, along: f64) -> f64 {
        let length = self.end - self.start;
        if length.abs() < 1e-9 {
            return 1.0;
        }
        ((along - self.start) / length).clamp(0.0, 1.0)
    }

    /// The middle of a train crossing over, units right of the line,
    /// `along` units along it.
    pub fn middle_at(&self, along: f64) -> f64 {
        self.from + (self.to - self.from) * ease(self.share(along))
    }

    /// Where along the line it's `t` of the way through.
    fn along_at(&self, t: f64) -> f64 {
        self.start + (self.end - self.start) * t
    }

    /// From and to (along, least first) where its rails are laid: from
    /// blade tip to blade tip.
    fn blades(&self) -> Option<(f64, f64)> {
        let apart = (self.to - self.from).abs();
        if apart < 4.0 * TIP {
            return None;
        }
        let a = self.along_at(ease_back(TIP / apart));
        let b = self.along_at(ease_back(1.0 - TIP / apart));
        Some((a.min(b), a.max(b)))
    }

    /// The sine of the angle its middle makes with the line `t` of the way
    /// through.
    fn sin_at(&self, t: f64) -> f64 {
        let length = (self.end - self.start).abs().max(1e-9);
        let slope = (self.to - self.from).abs() * 6.0 * t * (1.0 - t) / length;
        slope / (1.0 + slope * slope).sqrt()
    }
}

/// Where a crossover rail crosses a track's rail: which track and which
/// of its rails (0 its left, 1 its right), how far along, and half its
/// gap's length.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frog {
    track: usize,
    side: usize,
    along: f64,
    half: f64,
}

/// Every frog of `crossover` on a railway whose tracks' middles are
/// `middles`.
fn frogs(middles: &[f64], crossover: &Crossover) -> Vec<Frog> {
    let g = half_gauge();
    let apart = crossover.to - crossover.from;
    if apart.abs() < 4.0 * TIP {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (track, &middle) in middles.iter().enumerate() {
        for (side, rail) in [middle - g, middle + g].into_iter().enumerate() {
            for crossing in [-g, g] {
                // How far through the S the crossover rail is on it.
                let v = (rail - crossing - crossover.from) / apart;
                // At 0 or 1 it's the rail the blade lies against.
                if v <= 0.02 || v >= 0.98 {
                    continue;
                }
                let t = ease_back(v);
                let sin = crossover.sin_at(t).max(0.05);
                out.push(Frog {
                    track,
                    side,
                    along: crossover.along_at(t),
                    half: (HEAD_UNITS / 2.0 + FLANGEWAY) / sin,
                });
            }
        }
    }
    out
}

/// Makes way in `crossed` (a railway laid as `path`, `length` units long)
/// for the rails of each of `crossovers`: gaps in its tracks' rails at
/// the frogs, and long timbers under them. A ring's crossovers are left
/// out: no train turns back on one.
pub(crate) fn make_way(
    crossed: &mut Crossed,
    path: &PathSettings,
    length: f64,
    closed: bool,
    crossovers: &[Crossover],
) {
    if closed || crossovers.is_empty() {
        return;
    }
    let middles = track_middles(path);
    let reach = middles.iter().fold(0.0_f64, |m, x| m.max(x.abs())) + u(path.ties.size().0 / 2.0);
    for crossover in crossovers {
        let Some((a, b)) = crossover.blades() else {
            continue;
        };
        let (a, b) = ((a - TIMBERS_PAST).max(0.0), (b + TIMBERS_PAST).min(length));
        if b <= a {
            continue;
        }
        crossed.timbers.push((a, b, reach));
        if crossed.gaps.len() < middles.len() {
            crossed.gaps.resize_with(middles.len(), Default::default);
        }
        for frog in frogs(&middles, crossover) {
            crossed.gaps[frog.track][frog.side]
                .push((frog.along - frog.half, frog.along + frog.half));
        }
        crossed.crossovers.push(*crossover);
    }
}

/// How far (metres) the worst of `crossed`'s crossovers on a railway laid
/// as `path` along `open` crosses a rail off its height, where its tracks
/// tilt past [`LEVEL_ACROSS`] (none: level enough).
pub(crate) fn off_level(path: &PathSettings, open: &[DVec3], crossed: &Crossed) -> Option<f64> {
    let tilts = super::line_tilts(path, open);
    let alongs = super::cant::alongs(open);
    let g = half_gauge();
    let worst = crossed
        .crossovers
        .iter()
        .filter_map(Crossover::blades)
        .flat_map(|(a, b)| {
            alongs
                .iter()
                .zip(&tilts)
                .filter(move |&(&at, _)| at >= a && at <= b)
                .map(|(_, tilt)| tilt.abs())
        })
        .fold(0.0_f64, f64::max);
    // A crossover rail crossing the other track's rail stands as that
    // track's outer rail would, the rail it crosses as its inner one.
    (worst > LEVEL_ACROSS).then_some(worst * 2.0 * g * 0.35)
}

/// Lays the rails of `crossed`'s crossovers on a railway laid as `path`
/// along `open`: two crossover rails each, and a check rail by every frog
/// (see the module's notes).
pub(super) fn lay(
    path: &PathSettings,
    open: &[DVec3],
    cant: &Cant,
    crossed: &Crossed,
    pieces: &mut Vec<Piece>,
) -> Result<(), String> {
    let length = cant.alongs.last().copied().unwrap_or(0.0);
    let seat = tie_top(path) + path.ties.seat();
    let rust = path.rail_rust;
    let shape = rail_outline();
    let how = Sweep {
        tile: TILE,
        ..Sweep::default()
    };
    let g = half_gauge();
    for crossover in &crossed.crossovers {
        let Some((a, b)) = crossover.blades() else {
            continue;
        };
        let (a, b) = (a.max(0.0), b.min(length));
        if b - a < STEP {
            continue;
        }
        // The train's middle crossing over, seen from above, and how far
        // each point is along the line.
        let count = ((b - a) / STEP).ceil() as usize;
        let mut middles: Vec<(f64, DVec3)> = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let along = a + (b - a) * i as f64 / count as f64;
            let Some((at, _, right, _)) = frame_at(open, &cant.alongs, along) else {
                continue;
            };
            middles.push((along, at + right * crossover.middle_at(along)));
        }
        if middles.len() < 2 {
            continue;
        }
        let n = middles.len();
        for side in [-1.0, 1.0] {
            let line: Vec<DVec3> = (0..n)
                .map(|i| {
                    let (along, at) = middles[i];
                    let (p, q) = (
                        middles[i.saturating_sub(1)].1,
                        middles[(i + 1).min(n - 1)].1,
                    );
                    let way = DVec3::new(q.x - p.x, 0.0, q.z - p.z).normalize_or_zero();
                    let right = way.cross(DVec3::Y).normalize_or_zero();
                    let middle = crossover.middle_at(along);
                    // How far it's parted from the rail it leaves or joins:
                    // its blade's tip lies low against that rail.
                    let parted = (middle - crossover.from)
                        .abs()
                        .min((crossover.to - middle).abs());
                    let rise = ((parted - TIP) / (HEAD_UNITS - TIP)).clamp(0.0, 1.0);
                    let lift = cant.lift(along, middle, middle + side * g);
                    at + right * (side * g) + DVec3::Y * (lift - u(TIP_DROP) * (1.0 - rise))
                })
                .collect();
            sweep_rail(pieces, &shape, &line, seat, rust, &how, true)?;
        }
        // A check rail inside the other rail of each frog's track.
        let middles_of_tracks = track_middles(path);
        for frog in frogs(&middles_of_tracks, crossover) {
            let Some(&middle) = middles_of_tracks.get(frog.track) else {
                continue;
            };
            let inward = if frog.side == 1 { 1.0 } else { -1.0 };
            let x = middle - inward * g + inward * (HEAD_UNITS + u(CHECK_FLANGEWAY));
            let from = (frog.along - frog.half - u(CHECK_PAST)).max(0.0);
            let to = (frog.along + frog.half + u(CHECK_PAST)).min(length);
            let run = crate::roads::cut(open, from, to);
            if run.len() < 2 {
                continue;
            }
            let line = rail_line(&run, from, false, cant, middle, x);
            sweep_rail(pieces, &shape, &line, seat, rust, &how, false)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_s_eases_out_level_and_back() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert!((ease(0.5) - 0.5).abs() < 1e-12);
        for v in [0.01, 0.2, 0.37, 0.8] {
            assert!((ease(ease_back(v)) - v).abs() < 1e-9);
        }
        let over = Crossover {
            start: 100.0,
            end: 60.0,
            from: 5.0,
            to: -5.0,
        };
        assert_eq!(over.middle_at(120.0), 5.0);
        assert_eq!(over.middle_at(40.0), -5.0);
        assert!(over.middle_at(80.0).abs() < 1e-9);
    }

    #[test]
    fn a_double_track_crossover_has_a_frog_on_each_tracks_inner_rail() {
        let spacing = 4.1 / 0.35;
        let middles = [-spacing / 2.0, spacing / 2.0];
        let over = Crossover {
            start: 0.0,
            end: 114.0,
            from: middles[1],
            to: middles[0],
        };
        let frogs = frogs(&middles, &over);
        assert_eq!(frogs.len(), 2, "{frogs:?}");
        // Leaving the right track for the left, it crosses the right
        // track's left rail first and the left track's right rail after.
        let first = frogs.iter().find(|f| f.track == 1).unwrap();
        let second = frogs.iter().find(|f| f.track == 0).unwrap();
        assert_eq!(first.side, 0);
        assert_eq!(second.side, 1);
        assert!(first.along < second.along);
        // Mirror images about the middle.
        assert!((first.along + second.along - 114.0).abs() < 1e-6);
        // A flangeway's gap each side of the crossing head, at the S's
        // angle there: about a metre long all told.
        assert!((0.8..1.6).contains(&(first.half * 2.0 * 0.35)), "{first:?}");
    }
}
