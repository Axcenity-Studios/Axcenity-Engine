//! Where two railways cross at the same level: a **diamond**. A track
//! path laid across another (each a TerrainPath with `Surface` Track)
//! doesn't lay its ballast over the other's: the higher ranking of the two
//! ([`outranks`]: more tracks, then wider, then first in the tree) runs
//! through, and the other comes to its height ([`meet_through`]) and
//! makes way ([`crossed`]):
//!
//! - its ballast bed stops where it would lie over the through track's
//!   flat top, so the two beds are one there;
//! - its own ties stop short of the through track's, and the through track
//!   lays long timbers under the whole diamond instead, which carry both
//!   tracks' rails;
//! - every rail of each is cut where a rail of the other crosses it, a
//!   flangeway either side of the other's head, so the wheels pass.
//!
//! Crossings shallower than 1 in 8 ([`SHALLOWEST`]) aren't diamonds (a
//! real one that flat would need moving points): they're left as they are,
//! for the drawing tool to refuse. Nor are crossings where one passes over
//! the other ([`elevation::meeting`](crate::elevation::meeting)).
//!
//! Lengths are in units (0.35 m) seen from above, along each line.

use axcenity_core::{ClassName, InstanceId, World};
use glam::{DVec2, Vec3};

use crate::paths::{PathSettings, Surface};
use crate::rail;

/// The shallowest a diamond may cross: the sine of its angle (1 in 8,
/// about 7°).
pub const SHALLOWEST: f64 = 0.124;
/// The steepest a track climbs or falls coming to a crossing's height
/// (2%), and the least it eases over either side of the through track.
pub const GRADE: f64 = 0.02;
const LEAST_EASE: f64 = 12.0;
/// The gap either side of a rail's head where another crosses it, for
/// the wheels' flanges (about 50 mm), in units.
const FLANGEWAY: f64 = 0.05 / 0.35;
/// How far the long timbers reach past the outermost rail they carry, and
/// past the ties' usual ends.
const TIMBER_PAST: f64 = 0.45 / 0.35;

/// What a track path does where others cross it: where its bed stops,
/// where its own ties stop, where it lays long timbers instead, and where
/// each of its rails has a gap. Along its line, seen from above.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crossed {
    /// Where its ballast bed isn't laid: over the through track's.
    pub bed: Vec<(f64, f64)>,
    /// Where it lays no ties of its own.
    pub ties: Vec<(f64, f64)>,
    /// Where its first track lays one long timber across the whole bed
    /// for every tie, reaching this far either side of its line, and its
    /// other tracks none.
    pub timbers: Vec<(f64, f64, f64)>,
    /// Each track's gaps, its left rail's then its right's (as
    /// [`rail::track_middles`] orders the tracks).
    pub gaps: Vec<[Vec<(f64, f64)>; 2]>,
}

impl Crossed {
    pub fn is_empty(&self) -> bool {
        self.bed.is_empty()
            && self.ties.is_empty()
            && self.timbers.is_empty()
            && self.gaps.iter().all(|g| g.iter().all(Vec::is_empty))
    }

    /// The reach either side of its line of the long timber at `along`,
    /// if one's laid there.
    pub fn timber_at(&self, along: f64) -> Option<f64> {
        self.timbers
            .iter()
            .filter(|(from, to, _)| (*from..=*to).contains(&along))
            .map(|(_, _, reach)| *reach)
            .reduce(f64::max)
    }
}

/// `stretches` cut where either rail of a track has a gap (`gaps`, its left
/// rail's then its right's): each piece, and which of the two rails is
/// laid along it.
pub(crate) fn rail_runs(
    stretches: &[(f64, f64)],
    gaps: Option<&[Vec<(f64, f64)>; 2]>,
) -> Vec<(f64, f64, [bool; 2])> {
    let Some(gaps) = gaps.filter(|g| g.iter().any(|g| !g.is_empty())) else {
        return stretches.iter().map(|&(a, b)| (a, b, [true; 2])).collect();
    };
    let inside = |side: usize, at: f64| gaps[side].iter().any(|&(f, t)| f < at && at < t);
    let mut runs: Vec<(f64, f64, [bool; 2])> = Vec::new();
    for &(a, b) in stretches {
        let mut cuts: Vec<f64> = gaps
            .iter()
            .flatten()
            .flat_map(|&(f, t)| [f, t])
            .filter(|&x| x > a && x < b)
            .collect();
        cuts.push(a);
        cuts.push(b);
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        for pair in cuts.windows(2) {
            let middle = (pair[0] + pair[1]) / 2.0;
            let laid = [!inside(0, middle), !inside(1, middle)];
            if laid == [false; 2] {
                continue;
            }
            // Joined to the run before where nothing changed.
            match runs.last_mut() {
                Some(last) if last.1 == pair[0] && last.2 == laid => last.1 = pair[1],
                _ => runs.push((pair[0], pair[1], laid)),
            }
        }
    }
    runs
}

/// A track path, as its crossings are worked out.
#[derive(Clone, Debug)]
struct Track {
    id: InstanceId,
    settings: PathSettings,
    /// Its place among the track paths, in tree order.
    order: usize,
}

impl Track {
    fn rank(&self) -> (u32, i64, std::cmp::Reverse<usize>) {
        (
            self.settings.tracks.max(1),
            (f64::from(self.settings.width) * 1000.0) as i64,
            std::cmp::Reverse(self.order),
        )
    }
}

/// Every track path in the Workspace, in tree order.
fn tracks(world: &World) -> Vec<Track> {
    world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter_map(|id| {
            let settings = PathSettings::of(world.get(id)?)?;
            (settings.surface == Surface::Track).then_some((id, settings))
        })
        .enumerate()
        .map(|(order, (id, settings))| Track {
            id,
            settings,
            order,
        })
        .collect()
}

/// Whether the track path `a` runs through where it crosses `b` (and `b`
/// makes way): more tracks, then wider, then first in the tree.
fn outranks(a: &Track, b: &Track) -> bool {
    a.rank() > b.rank()
}

/// Where two lines seen from above cross: the point, how far along each
/// it is, and each one's way there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cross {
    pub at: DVec2,
    pub along: [f64; 2],
    pub way: [DVec2; 2],
}

impl Cross {
    /// The sine of the angle between them.
    pub fn sin(&self) -> f64 {
        self.way[0].perp_dot(self.way[1]).abs()
    }

    pub fn cos(&self) -> f64 {
        self.way[0].dot(self.way[1]).abs()
    }
}

/// Units along `plan` at each of its points.
fn alongs(plan: &[DVec2]) -> Vec<f64> {
    let mut along = Vec::with_capacity(plan.len());
    let mut total = 0.0;
    for (i, p) in plan.iter().enumerate() {
        if i > 0 {
            total += p.distance(plan[i - 1]);
        }
        along.push(total);
    }
    along
}

/// Every place `a` and `b` (seen from above) cross.
pub fn crosses(a: &[DVec2], b: &[DVec2]) -> Vec<Cross> {
    let (along_a, along_b) = (alongs(a), alongs(b));
    let (low_b, high_b) = bounds(b);
    let mut found = Vec::new();
    for i in 1..a.len() {
        let (p, q) = (a[i - 1], a[i]);
        if p.max(q).cmplt(low_b).any() || p.min(q).cmpgt(high_b).any() {
            continue;
        }
        for j in 1..b.len() {
            let (r, s) = (b[j - 1], b[j]);
            let (d, e) = (q - p, s - r);
            let den = d.perp_dot(e);
            if den.abs() < 1e-12 {
                continue;
            }
            let t = (r - p).perp_dot(e) / den;
            let u = (r - p).perp_dot(d) / den;
            // Each crossing once: at the start of a segment, not its end.
            if !(0.0..1.0).contains(&t) || !(0.0..1.0).contains(&u) {
                continue;
            }
            found.push(Cross {
                at: p + d * t,
                along: [
                    along_a[i - 1] + d.length() * t,
                    along_b[j - 1] + e.length() * u,
                ],
                way: [d.normalize(), e.normalize()],
            });
        }
    }
    found
}

fn bounds(plan: &[DVec2]) -> (DVec2, DVec2) {
    plan.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(low, high), p| (low.min(*p), high.max(*p)),
    )
}

/// The line `x` units right of `plan` (right of the way it runs, as
/// [`rail`] lays its tracks).
fn offset(plan: &[DVec2], x: f64) -> Vec<DVec2> {
    (0..plan.len())
        .map(|i| {
            let before = plan[i.saturating_sub(1)];
            let after = plan[(i + 1).min(plan.len() - 1)];
            let way = (after - before).normalize_or_zero();
            plan[i] + DVec2::new(-way.y, way.x) * x
        })
        .collect()
}

fn plan_of(line: &[Vec3]) -> Vec<DVec2> {
    line.iter()
        .map(|p| DVec2::new(f64::from(p.x), f64::from(p.z)))
        .collect()
}

/// The height of `line` (its `plan`'s points' heights) `along` units along
/// it.
fn height_along(line: &[Vec3], along: &[f64], at: f64) -> f32 {
    let i = along
        .partition_point(|&a| a < at)
        .clamp(1, line.len().max(2) - 1);
    if line.len() < 2 {
        return line.first().map_or(0.0, |p| p.y);
    }
    let span = (along[i] - along[i - 1]).max(1e-9);
    let t = ((at - along[i - 1]) / span).clamp(0.0, 1.0) as f32;
    line[i - 1].y + (line[i].y - line[i - 1].y) * t
}

/// Units across the through track's bed's flat top, each side of its line.
fn crest(path: &PathSettings) -> f64 {
    rail::bed_crest(path)
}

/// Where the track path `path` (a TerrainPath with `Surface` Track) comes
/// to the height of each track that runs through where it crosses one at
/// the same level, as a road comes to a bigger road's
/// ([`junctions::meet_majors`](crate::junctions::meet_majors)): its rails'
/// tops level with the through track's over the through track's bed, then
/// easing back to its own heights no steeper than [`GRADE`]. `line` is its
/// line, every `spacing` units; `through_line` gives another track path's.
pub fn meet_through(
    world: &World,
    path: InstanceId,
    line: &mut [Vec3],
    mut through_line: impl FnMut(InstanceId) -> Option<Vec<Vec3>>,
) {
    if line.len() < 2 {
        return;
    }
    let all = tracks(world);
    let Some(me) = all.iter().find(|t| t.id == path) else {
        return;
    };
    let plan = plan_of(line);
    let along = alongs(&plan);
    for other in all.iter().filter(|t| t.id != path && outranks(t, me)) {
        let Some(theirs) = through_line(other.id) else {
            continue;
        };
        if theirs.len() < 2 {
            continue;
        }
        let their_plan = plan_of(&theirs);
        let their_along = alongs(&their_plan);
        for cross in crosses(&plan, &their_plan) {
            let sin = cross.sin();
            if sin < SHALLOWEST {
                continue;
            }
            // Rail top to rail top.
            let target = height_along(&theirs, &their_along, cross.along[1])
                + (rail::rail_top(&other.settings) - rail::rail_top(&me.settings)) as f32;
            let mine = height_along(line, &along, cross.along[0]);
            if crate::elevation::meeting(mine, target) < 1.0 {
                // One passes over the other, or they're too far apart to
                // meet: the drawing tool says so ([`level_fit`]).
                continue;
            }
            let level = (crest(&other.settings) + crest(&me.settings) * cross.cos()) / sin;
            ease_to(line, &along, cross.along[0], target, level, GRADE);
        }
    }
}

/// Brings `line` (its points `along` along it) to `target` `at` units
/// along it and `level` either side, easing back to its own heights no
/// steeper than `grade` (as a share: 0.02 is 2%).
fn ease_to(line: &mut [Vec3], along: &[f64], at: f64, target: f32, level: f64, grade: f64) {
    let mine = height_along(line, along, at);
    let rise = f64::from((target - mine).abs());
    // A smoothstep is steepest in its middle, at 1.5 times its mean slope.
    let ease = (1.5 * rise / grade).max(LEAST_EASE);
    for (point, &on) in line.iter_mut().zip(along) {
        let off = (on - at).abs();
        let weight = if off <= level {
            1.0
        } else {
            1.0 - smoothstep(level, level + ease, off)
        };
        if weight <= 0.0 {
            continue;
        }
        // Toward the crossing's height by its share of the difference
        // there, so a slope through it is kept.
        point.y += (target - mine) * weight as f32;
    }
}

fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from).max(1e-9)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where the track path `path` (`settings`, laid along `line`) makes way
/// for the tracks crossing it at the same level, or carries them: see the
/// module's notes. Empty for a path that isn't a track.
pub fn crossed(
    world: &World,
    path: InstanceId,
    settings: &PathSettings,
    line: &[Vec3],
    mut other_line: impl FnMut(InstanceId) -> Option<Vec<Vec3>>,
) -> Crossed {
    let mut out = Crossed {
        gaps: vec![[Vec::new(), Vec::new()]; rail::track_middles(settings).len()],
        ..Crossed::default()
    };
    if settings.surface != Surface::Track || line.len() < 2 {
        return out;
    }
    let all = tracks(world);
    let Some(me) = all.iter().find(|t| t.id == path) else {
        return out;
    };
    let plan = plan_of(line);
    let along = alongs(&plan);
    let my_rails = rail::rail_offsets(settings);
    for other in all.iter().filter(|t| t.id != path) {
        let Some(theirs) = other_line(other.id) else {
            continue;
        };
        if theirs.len() < 2 {
            continue;
        }
        let their_plan = plan_of(&theirs);
        let their_along = alongs(&their_plan);
        let through = outranks(me, other);
        let their_rails = rail::rail_offsets(&other.settings);
        for cross in crosses(&plan, &their_plan) {
            let (sin, cos) = (cross.sin(), cross.cos());
            if sin < SHALLOWEST {
                continue;
            }
            let mine = height_along(line, &along, cross.along[0]) as f64 + rail::rail_top(settings);
            let there = height_along(&theirs, &their_along, cross.along[1]) as f64
                + rail::rail_top(&other.settings);
            if crate::elevation::meeting(mine as f32, there as f32) < 1.0
                || (mine - there).abs() > 1.0
            {
                continue;
            }
            let at = cross.along[0];
            let their_outmost = outmost(&their_rails);
            if through {
                // Long timbers under the whole diamond: wherever their
                // rails cross our bed's top.
                let reach = (their_outmost + TIMBER_PAST + crest(settings) * cos) / sin;
                let half = crest(settings) - rail::SHOULDER_UNITS;
                out.timbers.push((at - reach, at + reach, half));
            } else {
                // Our bed stops where all of it would lie on theirs, our
                // ties where theirs (and their timbers) begin.
                let their_crest = crest(&other.settings);
                let bed = (their_crest - crest(settings) * cos) / sin;
                if bed > 0.0 {
                    out.bed.push((at - bed, at + bed));
                }
                let ties = (their_crest + rail::tie_half(settings) * cos) / sin;
                out.ties.push((at - ties, at + ties));
            }
            // Every rail of ours cut where one of theirs crosses it.
            let gap = (rail::HEAD_UNITS / 2.0 + FLANGEWAY) / sin;
            let near = |p: &Cross| {
                p.at.distance(cross.at) < (their_outmost + outmost(&my_rails)) / sin + 2.0
            };
            for (track, rails) in my_rails.iter().enumerate() {
                for (side, &x) in rails.iter().enumerate() {
                    let mine = offset(&plan, x);
                    for &y in their_rails.iter().flatten() {
                        let other_rail = offset(&their_plan, y);
                        for hit in crosses(&mine, &other_rail).iter().filter(|p| near(p)) {
                            // Along our line, as the rails are laid.
                            let on = along_on(&plan, &along, hit.at);
                            out.gaps[track][side].push((on - gap, on + gap));
                        }
                    }
                }
            }
        }
    }
    out
}

/// The farthest rail from the line, in units.
fn outmost(rails: &[[f64; 2]]) -> f64 {
    rails
        .iter()
        .flatten()
        .fold(0.0_f64, |most, x| most.max(x.abs()))
}

/// How far along `plan` (its points `along` along it) the point nearest
/// `at` is.
fn along_on(plan: &[DVec2], along: &[f64], at: DVec2) -> f64 {
    let mut best = (f64::MAX, 0.0);
    for i in 1..plan.len() {
        let (a, b) = (plan[i - 1], plan[i]);
        let ab = b - a;
        let t = ((at - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let d = (a + ab * t).distance_squared(at);
        if d < best.0 {
            best = (d, along[i - 1] + ab.length() * t);
        }
    }
    best.1
}

/// The shallowest a road (or any path that isn't track) may cross a track
/// at the same level: the sine of its angle (30°). Shallower, a wheel or a
/// bicycle's tyre runs along a flangeway.
pub const ROAD_SHALLOWEST: f64 = 0.5;
/// The steepest a road comes down or up to a level crossing (5%): the
/// rails are the crossing's level, and a car shouldn't ground on a hump.
pub const ROAD_GRADE: f64 = 0.05;
/// Units between two lines' running surfaces (rail top or road surface)
/// for one to pass over the other: over a track, room for the trains and
/// their wires and the deck (about 7 m); over a road, for lorries and the
/// deck (about 6 m).
pub const CLEAR_OVER_TRACK: f32 = 7.0 / 0.35;
pub const CLEAR_OVER_ROAD: f32 = 6.0 / 0.35;
/// Units a road comes level either side of a track's middle line past its
/// outermost rail: the crossing's panels and a car length's flat.
const ROAD_LEVEL_PAST: f64 = 3.0 / 0.35;

/// How a line being drawn meets another path where it crosses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meets {
    /// Track across track at the same level.
    Diamond,
    /// A road (or path) across a track at the same level.
    LevelCrossing,
    /// It passes over the other: it needs a bridge there.
    Over,
    /// It passes under the other: the other needs a bridge there (or
    /// this a tunnel).
    Under,
}

/// One place a line being drawn crosses another path, as [`level_fit`]
/// found it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    /// The other path (a TerrainPath).
    pub other: InstanceId,
    /// Where they cross, on the drawn line as fitted.
    pub at: Vec3,
    pub meets: Meets,
    /// Units the drawn line came up (or, less than 0, down) there to meet
    /// it. 0 where it passes, or where the other comes to it instead (a
    /// track with more tracks runs through; a road comes to a track).
    pub moved: f32,
}

/// What a line being drawn looks like once its crossings are lined up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fit {
    /// The drawn line with its heights lined up, as it will be laid.
    pub line: Vec<Vec3>,
    /// Each crossing, in order along the line.
    pub met: Vec<Met>,
}

/// Why a line being drawn can't cross another path where it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// It crosses too shallow for a diamond or a level crossing.
    TooShallow {
        other: InstanceId,
        at: Vec3,
        /// Its angle across the other, and the least it may be.
        degrees: f32,
        least: f32,
    },
    /// Too far above or below the other to come to its level, and too
    /// near to pass over or under it.
    TooFarApart {
        other: InstanceId,
        at: Vec3,
        /// Units its running surface is above the other's (less than 0:
        /// below).
        apart: f32,
        /// It meets within `meet` units and passes `clear` apart.
        meet: f32,
        clear: f32,
    },
    /// Two crossings too near each other for both their levels to be met
    /// within the slope it may take.
    TooClose {
        other: InstanceId,
        then: InstanceId,
        at: Vec3,
        /// Units along the line between the two.
        apart: f32,
    },
}

/// Whether a line being drawn (`drawn`, every few units, with `settings`)
/// can cross the paths it crosses, and how: track across track at the
/// same level is a [diamond](Meets::Diamond), a road or path across a
/// track a [level crossing](Meets::LevelCrossing), far enough above or
/// below one passes over or under it. Where they're near the same level
/// the drawn line is brought to the other's ([`Fit::line`]), as laying it
/// will, unless it's the other that comes to it (see [`Met::moved`]).
/// Road across road is the junctions' work, and isn't judged here.
/// `skip` is the path being redrawn, if any; `other_line` gives another
/// path's line.
pub fn level_fit(
    world: &World,
    drawn: &[Vec3],
    settings: &PathSettings,
    skip: Option<InstanceId>,
    mut other_line: impl FnMut(InstanceId) -> Option<Vec<Vec3>>,
) -> Result<Fit, Why> {
    let mut fit = Fit {
        line: drawn.to_vec(),
        met: Vec::new(),
    };
    if drawn.len() < 2 {
        return Ok(fit);
    }
    let track = settings.surface == Surface::Track;
    let plan = plan_of(drawn);
    let along = alongs(&plan);
    // The drawn track as it'll rank, last in the tree.
    let me = Track {
        // Not in the tree yet: only its rank counts.
        id: world.workspace(),
        settings: settings.clone(),
        order: usize::MAX,
    };
    let top = |s: &PathSettings| {
        if s.surface == Surface::Track {
            rail::rail_top(s) as f32
        } else {
            road_top()
        }
    };
    // (along, target, level, grade, other) for each crossing the drawn
    // line comes to.
    let mut targets: Vec<(f64, f32, f64, f64, InstanceId)> = Vec::new();
    let mut found: Vec<(f64, Met)> = Vec::new();
    let others = world.all_below(world.workspace(), |class| class == ClassName::TerrainPath);
    for (order, other) in others.into_iter().enumerate() {
        if Some(other) == skip {
            continue;
        }
        let Some(their) = world.get(other).and_then(PathSettings::of) else {
            continue;
        };
        let their_track = their.surface == Surface::Track;
        if !track && !their_track {
            continue;
        }
        let Some(theirs) = other_line(other).filter(|l| l.len() >= 2) else {
            continue;
        };
        let their_plan = plan_of(&theirs);
        let their_along = alongs(&their_plan);
        for cross in crosses(&plan, &their_plan) {
            let mine = height_along(drawn, &along, cross.along[0]);
            let here = Vec3::new(cross.at.x as f32, mine, cross.at.y as f32);
            let there = height_along(&theirs, &their_along, cross.along[1]);
            let apart = (mine + top(settings)) - (there + top(&their));
            let lower_track = if apart > 0.0 { their_track } else { track };
            let clear = if lower_track {
                CLEAR_OVER_TRACK
            } else {
                CLEAR_OVER_ROAD
            };
            if apart.abs() >= clear {
                let meets = if apart > 0.0 {
                    Meets::Over
                } else {
                    Meets::Under
                };
                found.push((
                    cross.along[0],
                    Met {
                        other,
                        at: here,
                        meets,
                        moved: 0.0,
                    },
                ));
                continue;
            }
            let (sin, cos) = (cross.sin(), cross.cos());
            let both = track && their_track;
            let least = if both { SHALLOWEST } else { ROAD_SHALLOWEST };
            if sin < least {
                return Err(Why::TooShallow {
                    other,
                    at: here,
                    degrees: sin.asin().to_degrees() as f32,
                    least: least.asin().to_degrees().round() as f32,
                });
            }
            if apart.abs() > crate::elevation::MEET_HEIGHT {
                return Err(Why::TooFarApart {
                    other,
                    at: here,
                    apart,
                    meet: crate::elevation::MEET_HEIGHT,
                    clear,
                });
            }
            // Who comes to whom: a road to a track; of two tracks, the
            // one that makes way.
            let they_run_through = if both {
                outranks(
                    &Track {
                        id: other,
                        settings: their.clone(),
                        order,
                    },
                    &me,
                )
            } else {
                their_track
            };
            let meets = if both {
                Meets::Diamond
            } else {
                Meets::LevelCrossing
            };
            if they_run_through {
                let (level, grade) = if both {
                    ((crest(&their) + crest(settings) * cos) / sin, GRADE)
                } else {
                    (road_level(&their, settings, sin, cos), ROAD_GRADE)
                };
                targets.push((cross.along[0], mine - apart, level, grade, other));
            }
            found.push((
                cross.along[0],
                Met {
                    other,
                    at: here,
                    meets,
                    moved: if they_run_through { -apart } else { 0.0 },
                },
            ));
        }
    }
    for &(at, target, level, grade, _) in &targets {
        ease_to(&mut fit.line, &along, at, target, level, grade);
    }
    // Each level met, or two crossings too near for both.
    for (i, &(at, target, _, _, other)) in targets.iter().enumerate() {
        let got = height_along(&fit.line, &along, at);
        if (got - target).abs() > 0.05 {
            let (then_at, then) = targets
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, t)| (t.0, t.4))
                .min_by(|a, b| (a.0 - at).abs().total_cmp(&(b.0 - at).abs()))
                .unwrap_or((at, other));
            return Err(Why::TooClose {
                other,
                then,
                at: Vec3::new(
                    plan_at(&plan, &along, at).x as f32,
                    got,
                    plan_at(&plan, &along, at).y as f32,
                ),
                apart: (then_at - at).abs() as f32,
            });
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    fit.met = found
        .into_iter()
        .map(|(at, mut met)| {
            met.at.y = height_along(&fit.line, &along, at);
            met
        })
        .collect();
    Ok(fit)
}

/// The point `at` units along `plan` (its points `along` along it).
fn plan_at(plan: &[DVec2], along: &[f64], at: f64) -> DVec2 {
    let i = along.partition_point(|&a| a < at).clamp(1, plan.len() - 1);
    let span = (along[i] - along[i - 1]).max(1e-9);
    plan[i - 1].lerp(plan[i], ((at - along[i - 1]) / span).clamp(0.0, 1.0))
}

/// Units a level crossing's panels reach past a track's outermost rail.
const PANEL_PAST: f64 = 0.6 / 0.35;
/// Units deep a level crossing's panels are, down from the rails' tops to
/// the ties.
const PANEL_DEEP: f64 = 0.17 / 0.35;
/// Units a level crossing's panels are long along the track, and the joint
/// between them (as the street kit's RailCrossing lays them: 2.44 m).
const PANEL_LONG: f64 = 2.44 / 0.35;
const PANEL_JOINT: f64 = 0.012 / 0.35;
/// The flangeway inside each rail's head, where a wheel's flange runs.
const PANEL_FLANGEWAY: f64 = 0.075 / 0.35;
/// Units a road's surface comes under a level crossing's panels' tops, so
/// the panels show over it where it runs under their ends.
pub const UNDER_PANELS: f32 = 0.006 / 0.35;
/// Concrete crossing panels, weathered grey.
pub const PANEL_COLOR: axcenity_core::Color3 = axcenity_core::Color3 {
    r: 0.56,
    g: 0.55,
    b: 0.52,
};

/// Units over its line a road's (or path's) running surface is, as a
/// level crossing brings it to a track's rails.
fn road_top() -> f32 {
    crate::paths::SURFACE_RISE + UNDER_PANELS
}

/// Units along a road either side of where it crosses a track's middle
/// line (`track`, at an angle of `sin`, `cos`) that it lies level with
/// the rails: past its own edges, the track's panels and a car's length.
fn road_level(track: &PathSettings, road: &PathSettings, sin: f64, cos: f64) -> f64 {
    (outmost(&rail::rail_offsets(track)) + ROAD_LEVEL_PAST) / sin
        + f64::from(road.span()) * cos / sin
}

/// Where the road (or path) `path` comes to the height of each track it
/// crosses at the same level: its surface just under the rails' tops over
/// the crossing, easing back to its own heights no steeper than
/// [`ROAD_GRADE`]. Not where it's too shallow for a level crossing
/// ([`ROAD_SHALLOWEST`]) or too far apart to meet (the drawing tool says
/// so, [`level_fit`]). `line` is its line; `track_line` gives a track's.
pub fn meet_tracks(
    world: &World,
    settings: &PathSettings,
    line: &mut [Vec3],
    mut track_line: impl FnMut(InstanceId) -> Option<Vec<Vec3>>,
) {
    if line.len() < 2 || settings.surface == Surface::Track {
        return;
    }
    let all = tracks(world);
    if all.is_empty() {
        return;
    }
    let plan = plan_of(line);
    let along = alongs(&plan);
    for track in &all {
        let Some(theirs) = track_line(track.id).filter(|l| l.len() >= 2) else {
            continue;
        };
        let their_plan = plan_of(&theirs);
        let their_along = alongs(&their_plan);
        for cross in crosses(&plan, &their_plan) {
            let (sin, cos) = (cross.sin(), cross.cos());
            if sin < ROAD_SHALLOWEST {
                continue;
            }
            let target = height_along(&theirs, &their_along, cross.along[1])
                + rail::rail_top(&track.settings) as f32
                - road_top();
            let mine = height_along(line, &along, cross.along[0]);
            if crate::elevation::meeting(mine, target) < 1.0 {
                continue;
            }
            let level = road_level(&track.settings, settings, sin, cos);
            ease_to(line, &along, cross.along[0], target, level, ROAD_GRADE);
        }
    }
}

/// What a road (or path) lays where it crosses tracks at the same level.
#[derive(Clone, Debug, Default)]
pub(crate) struct LevelCrossings {
    /// Where along it its surface, curbs and sidewalks stop: wholly over a
    /// crossing's panels.
    pub surface: Vec<(f64, f64)>,
    /// Where its paint stops: anywhere over the panels.
    pub paint: Vec<(f64, f64)>,
    /// The panels, flush with the rails' tops, between and beside the
    /// rails, a flangeway inside each rail's head.
    pub panels: axcenity_mesh_edit::profile::Body,
}

/// The level crossings of the road (or path) `path` (`settings`, laid
/// along `line`) over the tracks it crosses at the same level.
pub(crate) fn level_crossings(
    world: &World,
    settings: &PathSettings,
    line: &[Vec3],
    mut track_line: impl FnMut(InstanceId) -> Option<Vec<Vec3>>,
) -> LevelCrossings {
    let mut out = LevelCrossings::default();
    if line.len() < 2 || settings.surface == Surface::Track {
        return out;
    }
    let plan = plan_of(line);
    let along = alongs(&plan);
    let span = f64::from(settings.span());
    for track in tracks(world) {
        let Some(theirs) = track_line(track.id).filter(|l| l.len() >= 2) else {
            continue;
        };
        let their_plan = plan_of(&theirs);
        let their_along = alongs(&their_plan);
        let rails = rail::rail_offsets(&track.settings);
        let reach = outmost(&rails) + PANEL_PAST;
        let top = rail::rail_top(&track.settings) as f32;
        for cross in crosses(&plan, &their_plan) {
            let (sin, cos) = (cross.sin(), cross.cos());
            if sin < ROAD_SHALLOWEST {
                continue;
            }
            let mine = height_along(line, &along, cross.along[0]) + road_top();
            let there = height_along(&theirs, &their_along, cross.along[1]) + top;
            if (mine - there).abs() > 0.1 {
                continue;
            }
            let at = cross.along[0];
            // Wholly over the panels, and anywhere over them.
            let inner = (reach - span * cos) / sin;
            if inner > 0.0 {
                out.surface.push((at - inner, at + inner));
            }
            let outer = (reach + span * cos) / sin;
            out.paint.push((at - outer, at + outer));
            // Along the track as far as the road's outside reaches.
            let long = (span + reach * cos) / sin;
            lay_panels(
                &mut out.panels,
                &theirs,
                &their_along,
                top,
                &rails,
                reach,
                (cross.along[1] - long, cross.along[1] + long),
            );
        }
    }
    out
}

/// Concrete panels on the track `line` (its points `along` along it, its
/// rails' tops `top` over it, its rails at `rails` across it) from
/// `stretch.0` to `stretch.1` along it, `reach` either side of its line:
/// in [`PANEL_LONG`] lengths, cut for each rail's head and a flangeway
/// inside it.
fn lay_panels(
    body: &mut axcenity_mesh_edit::profile::Body,
    line: &[Vec3],
    along: &[f64],
    top: f32,
    rails: &[[f64; 2]],
    reach: f64,
    stretch: (f64, f64),
) {
    let plan = plan_of(line);
    let length = along.last().copied().unwrap_or(0.0);
    let (from, to) = (stretch.0.max(0.0), stretch.1.min(length));
    if to - from < 1.0 {
        return;
    }
    // Across the track: from -reach to reach, less each rail's head and
    // the flangeway inside it (the side toward its track's middle).
    let head = rail::HEAD_UNITS / 2.0;
    let mut gone: Vec<(f64, f64)> = Vec::new();
    for pair in rails {
        let middle = (pair[0] + pair[1]) / 2.0;
        for &x in pair {
            let inward = (middle - x).signum();
            let (a, b) = (x - head, x + head);
            gone.push(if inward > 0.0 {
                (a, b + PANEL_FLANGEWAY)
            } else {
                (a - PANEL_FLANGEWAY, b)
            });
        }
    }
    gone.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut strips = Vec::new();
    let mut start = -reach;
    for (a, b) in gone {
        if a > start {
            strips.push((start, a));
        }
        start = start.max(b);
    }
    if start < reach {
        strips.push((start, reach));
    }
    let count = ((to - from) / PANEL_LONG).ceil().max(1.0);
    let each = (to - from) / count;
    for k in 0..count as usize {
        let (a, b) = (
            from + each * k as f64 + PANEL_JOINT / 2.0,
            from + each * (k + 1) as f64 - PANEL_JOINT / 2.0,
        );
        let middle = (a + b) / 2.0;
        let point = plan_at(&plan, along, middle);
        let (p, q) = (plan_at(&plan, along, a), plan_at(&plan, along, b));
        let way2 = (q - p).normalize_or_zero();
        let rise = f64::from(height_along(line, along, b) - height_along(line, along, a));
        let way = glam::DVec3::new(way2.x * (b - a), rise, way2.y * (b - a)).normalize_or_zero();
        let right = glam::DVec3::new(-way2.y, 0.0, way2.x);
        let up = right.cross(way).normalize_or_zero() * -1.0;
        let up = if up.y < 0.0 { -up } else { up };
        let base = glam::DVec3::new(
            point.x,
            f64::from(height_along(line, along, middle) + top),
            point.y,
        );
        for &(l, r) in &strips {
            crate::rail::brick(
                body,
                base + right * ((l + r) / 2.0) - up * (PANEL_DEEP / 2.0),
                [way, up, right],
                [(b - a) / 2.0, PANEL_DEEP / 2.0, (r - l) / 2.0],
            );
        }
    }
}
