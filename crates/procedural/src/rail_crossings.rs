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
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3, Vec2, Vec3};

use crate::paths::{PathSettings, PavedBeside, Surface};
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
pub(crate) const FLANGEWAY: f64 = 0.05 / 0.35;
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
    /// Its first and last ends where another railway's end meets it (as a
    /// line's trains find them, [`crate::transit::route::JOIN`]): trains
    /// run on from one into the other, so no buffer stop stands there.
    pub joined: [bool; 2],
    /// Where its lines' trains cross over from one of its tracks to the
    /// next, whose rails it lays ([`rail::crossovers`]).
    pub crossovers: Vec<rail::crossovers::Crossover>,
}

impl Crossed {
    pub fn is_empty(&self) -> bool {
        self.bed.is_empty()
            && self.ties.is_empty()
            && self.timbers.is_empty()
            && self.gaps.iter().all(|g| g.iter().all(Vec::is_empty))
            && self.crossovers.is_empty()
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
///
/// Its own height there is read across the level stretch, from either
/// end of it: the ground under the crossing itself is the other's, laid
/// at the other's height (lower, under a track's bed), and read there it
/// pushed the whole ramp up by the dip (1.5 units over the crossing once
/// the ground was applied).
fn ease_to(line: &mut [Vec3], along: &[f64], at: f64, target: f32, level: f64, grade: f64) {
    let last = along.last().copied().unwrap_or(0.0);
    let (from, to) = ((at - level).max(0.0), (at + level).min(last));
    let (low, high) = (
        height_along(line, along, from),
        height_along(line, along, to),
    );
    let across = |on: f64| {
        let t = ((on - from) / (to - from).max(1e-9)).clamp(0.0, 1.0) as f32;
        low + (high - low) * t
    };
    let mine = across(at);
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
        if off <= level {
            point.y = across(on);
        }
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
        // Its ends that meet one of theirs.
        let their_ends = [theirs[0], theirs[theirs.len() - 1]];
        for (end, mine) in [line[0], line[line.len() - 1]].into_iter().enumerate() {
            out.joined[end] |= their_ends
                .iter()
                .any(|&e| crate::transit::route::ends_meet(mine.as_dvec3(), e.as_dvec3()));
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

/// Units a level crossing's panels reach past a track's outermost rail: to
/// where a train's sides pass (1.7 m from a track's middle), so the
/// sidewalks' ramps down to them stand clear of it.
const PANEL_PAST: f64 = 1.0 / 0.35;
/// Units deep a level crossing's panels are, down from the rails' tops to
/// the ties.
const PANEL_DEEP: f64 = 0.17 / 0.35;
/// Units a level crossing's panels are long along the track, and the joint
/// between them (as the street kit's RailCrossing lays them: 2.44 m).
const PANEL_LONG: f64 = 2.44 / 0.35;
const PANEL_JOINT: f64 = 0.02 / 0.35;
/// The gap outside each rail's head, as wide as the joints.
const PANEL_GAP: f64 = 0.02 / 0.35;
/// How far under the panels' tops the black rubber under them lies.
const RUBBER_UNDER: f64 = 0.05 / 0.35;
/// The flangeway inside each rail's head, where a wheel's flange runs.
const PANEL_FLANGEWAY: f64 = 0.075 / 0.35;
/// Units a road's surface comes under a level crossing's panels' tops, so
/// the panels show over it where it runs under their ends.
pub const UNDER_PANELS: f32 = 0.006 / 0.35;
/// Concrete crossing panels, weathered grey, and the black rubber seen
/// between them.
pub const PANEL_COLOR: axcenity_core::Color3 = axcenity_core::Color3 {
    r: 0.47,
    g: 0.47,
    b: 0.455,
};
pub const RUBBER_COLOR: axcenity_core::Color3 = axcenity_core::Color3 {
    r: 0.035,
    g: 0.035,
    b: 0.035,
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

/// Whether a road laid along `line` meets the track `track` (laid along
/// `theirs`) at a level crossing somewhere: across it steeply enough,
/// its surface at the rails' tops (as [`meet_tracks`] brings it).
fn crosses_at_level(line: &[Vec3], theirs: &[Vec3], track: &PathSettings) -> bool {
    let (plan, their_plan) = (plan_of(line), plan_of(theirs));
    let (along, their_along) = (alongs(&plan), alongs(&their_plan));
    let top = rail::rail_top(track) as f32;
    crosses(&plan, &their_plan).iter().any(|cross| {
        let mine = height_along(line, &along, cross.along[0]) + road_top();
        let there = height_along(theirs, &their_along, cross.along[1]) + top;
        cross.sin() >= ROAD_SHALLOWEST && (mine - there).abs() <= 0.1
    })
}

/// How far past a level crossing's sidewalk ramps' top Apply keeps the
/// ground low under them, units.
const RAMP_GROUND_PAST: f32 = 0.5;

/// What Apply leaves where the TerrainPath `id` and another cross at a
/// level crossing: a road's leaves each track's bed's flat top
/// (`beside.tracks`), a track's leaves each road's strip either side of
/// it, out to the road's banked sides (`beside.smaller`), each to the
/// other's own Apply: the road's fill buries the bed's sloped sides under
/// it. Without it the
/// road's fill lifted the track, which follows the ground, the road came
/// up to its rails again, and both rose each time the ground was applied
/// (3.8 units after twice).
pub(crate) fn crossing_beside(world: &World, id: InstanceId, beside: &mut PavedBeside) {
    let spacing = crate::roads::SPACING;
    let Some(settings) = world.get(id).and_then(PathSettings::of) else {
        return;
    };
    let Some(line) = crate::paths::road_line(world, id, spacing).filter(|l| l.len() >= 2) else {
        return;
    };
    let flat = |line: &[Vec3]| -> Vec<Vec2> { line.iter().map(|p| Vec2::new(p.x, p.z)).collect() };
    if settings.surface != Surface::Track {
        for track in tracks(world) {
            let Some(theirs) = crate::paths::road_line(world, track.id, spacing) else {
                continue;
            };
            if theirs.len() >= 2 && crosses_at_level(&line, &theirs, &track.settings) {
                let ramps = outmost(&rail::rail_offsets(&track.settings))
                    + PANEL_PAST
                    + CROSSING_TACTILE
                    + CROSSING_RAMP;
                beside.tracks.push((
                    flat(&theirs),
                    crest(&track.settings) as f32,
                    ramps as f32 + RAMP_GROUND_PAST,
                ));
            }
        }
        return;
    }
    let mine = flat(&line);
    let half = crest(&settings) as f32;
    // As far out as a road's banked sides reach where it's brought up to
    // the rails from the ground.
    let banked = rail::rail_top(&settings) as f32 * crate::elevation::SKIRT_RUN + 1.0;
    let roads = world.all_below(world.workspace(), |class| class == ClassName::TerrainPath);
    for road in roads.into_iter().filter(|&road| road != id) {
        let Some(theirs) = world
            .get(road)
            .and_then(PathSettings::of)
            .filter(|s| s.surface != Surface::Track)
        else {
            continue;
        };
        let Some(their_line) = crate::paths::road_line(world, road, spacing) else {
            continue;
        };
        if their_line.len() < 2 || !crosses_at_level(&their_line, &line, &settings) {
            continue;
        }
        let outside = crate::paths::strips_outside(&flat(&their_line), |p| {
            crate::paths::on_line(&mine, half, p)
        });
        for strip in outside {
            let reach = theirs.level_span().max(theirs.span() + banked);
            beside.smaller.push((strip, reach));
        }
    }
}

/// What a road (or path) lays where it crosses tracks at the same level,
/// as stretches (from, to) along it and the pieces it lays there.
#[derive(Clone, Debug, Default)]
pub(crate) struct LevelCrossings {
    /// Where its surface stops: wholly over a crossing's panels.
    pub surface: Vec<(f64, f64)>,
    /// Where its curbs and sidewalks stop, right of its line then left:
    /// from where their ramps down to the panels begin ([`ramps`]).
    pub kerb: [Vec<(f64, f64)>; 2],
    /// Where its paint stops: between the stop lines either side.
    pub paint: Vec<(f64, f64)>,
    /// Where it's flat across, uncrowned: anywhere over the panels.
    pub level: Vec<(f64, f64)>,
    /// From stop line to stop line, kept clear of its lights, manholes and
    /// storm drains.
    pub clear: Vec<(f64, f64)>,
    /// The panels, flush with the rails' tops, between and beside the
    /// rails, in each of [`PANEL_TONES`].
    pub panels: [Body; 3],
    /// Black rubber under the panels, seen in the joints between them and
    /// the gaps beside the rails.
    pub rubber: Body,
    /// Each curb and sidewalk's ramp down to the panels.
    pub ramps: Body,
    /// The tactile strip at each sidewalk's ramp's foot.
    pub tactile: Body,
    /// A stop line across the lanes coming to the track on each side.
    pub stop_lines: Body,
    /// Its own bank, where it's brought up off ground Apply doesn't bank
    /// up under it ([`banks`]).
    pub bank: Body,
    /// Each crossing's track, and how far either side of its middle line
    /// its bed and panels reach: where a bank stops.
    beds: Vec<(Across, f64)>,
    /// A flashing-light signal with its gate for the traffic coming to
    /// each crossing each way ([`Signal`]).
    pub signals: Vec<Signal>,
}

/// Where a level crossing's flashing-light signal stands (the street kit's
/// [`crossing_signal`](crate::street_kit::railroad)): its mast's foot, the
/// way to the road it stands beside (its own X), and how long its gate's
/// arm is (metres), reaching across the lanes coming in; and the crossing
/// it guards: where the road's middle meets the track's, and how far
/// (units) from there a train is on the road; and the middle of its lanes'
/// stop line's edge toward the traffic coming in, where a car stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Signal {
    pub foot: DVec3,
    pub toward_road: DVec3,
    pub arm: f64,
    pub crossing: DVec3,
    pub clear: f64,
    pub stop_line: DVec3,
}

/// Units a level crossing's signal stands back from the track's nearest
/// rail (4 m: between the sidewalk's ramp and the stop line), out past a
/// road's sidewalk (behind it, so people walk past it), its curb (without
/// a sidewalk) or its edge, and how near
/// the road's middle its gate's arm reaches (metres).
const SIGNAL_FROM_RAIL: f64 = 4.0 / 0.35;
const SIGNAL_PAST_CURB: f64 = 0.45 / 0.35;
/// Past a sidewalk's back edge: its foundation (0.7 m square) clear of it.
const SIGNAL_PAST_WALK: f64 = 0.45 / 0.35;
const SIGNAL_PAST_EDGE: f64 = 0.8 / 0.35;
/// Its tip just over the centre line's paint (a double line is 0.3 m
/// across), so the lanes coming in are closed right across.
const ARM_SHORT_OF_MIDDLE: f64 = 0.15;
/// The kit signal's gate pivot, metres out from its mast toward the road.
const ARM_PIVOT: f64 = 0.3;

/// The panels' tones: each panel's, from a hash of where it is, a little
/// paler or deeper, as worn panels are.
pub(crate) const PANEL_TONES: [(&str, f32); 3] = [
    ("CrossingPanels", 1.0),
    ("CrossingPanelsPale", 1.07),
    ("CrossingPanelsDeep", 0.9),
];

/// How a road lies across a track it crosses at a level crossing: its
/// point nearest the crossing `at` along it, and `a` and `b` such that a
/// point `s` further along it and `x` right of its line is `a * s + b * x`
/// right of the track's middle line.
#[derive(Clone, Copy, Debug)]
struct Across {
    at: f64,
    a: f64,
    b: f64,
}

impl Across {
    /// The stretch (from, to) along the road, from [`Across::at`], where
    /// any of a band from `x0` to `x1` across it comes within `reach` of
    /// the track's middle line.
    fn within(&self, x0: f64, x1: f64, reach: f64) -> (f64, f64) {
        let (lo, hi) = (
            (self.b * x0).min(self.b * x1),
            (self.b * x0).max(self.b * x1),
        );
        let (p, q) = ((-reach - hi) / self.a, (reach - lo) / self.a);
        (p.min(q), p.max(q))
    }

    /// Units along the road from [`Across::at`] where a point `x` across
    /// it is `w` from the track's middle line on its side `sign`.
    fn along_at(&self, sign: f64, w: f64, x: f64) -> f64 {
        (sign * w - self.b * x) / self.a
    }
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
    let edge = road_edge(settings);
    for track in tracks(world) {
        let Some(theirs) = track_line(track.id).filter(|l| l.len() >= 2) else {
            continue;
        };
        let their_plan = plan_of(&theirs);
        let their_along = alongs(&their_plan);
        let rails = rail::rail_offsets(&track.settings);
        let nearest_rail = outmost(&rails);
        let reach = nearest_rail + PANEL_PAST;
        let top = rail::rail_top(&track.settings) as f32;
        for cross in crosses(&plan, &their_plan) {
            if cross.sin() < ROAD_SHALLOWEST {
                continue;
            }
            let mine = height_along(line, &along, cross.along[0]) + road_top();
            let there = height_along(&theirs, &their_along, cross.along[1]) + top;
            if (mine - there).abs() > 0.1 {
                continue;
            }
            let at = cross.along[0];
            let (_, right) = road_frame(&plan, &along, at);
            let (_, track_right) = road_frame(&their_plan, &their_along, cross.along[1]);
            // Along it: its right turned back a quarter.
            let way = DVec2::new(right.y, -right.x);
            let across = Across {
                at,
                a: way.dot(track_right),
                b: right.dot(track_right),
            };
            let (sin, cos) = (across.a.abs(), across.b.abs());
            let shifted = |(from, to): (f64, f64)| (at + from, at + to);
            // Its surface wholly over the panels, and any of it over them.
            let inner = (reach - edge * cos) / sin;
            if inner > 0.0 {
                out.surface.push((at - inner, at + inner));
            }
            out.level.push(shifted(across.within(-span, span, reach)));
            let bed = reach.max(crest(&track.settings)) + BANK_CLEAR;
            out.beds.push((across, bed));
            // Its curbs and sidewalks, from where their ramps begin.
            let band = side_band(settings);
            let ramp_out = reach + CROSSING_TACTILE + CROSSING_RAMP;
            for (side, sign) in [(0, 1.0), (1, -1.0)] {
                let cut = match band {
                    Some((lip, _)) => across.within(sign * lip, sign * span, ramp_out),
                    None => across.within(sign * edge, sign * span, reach),
                };
                out.kerb[side].push(shifted(cut));
                if let Some((lip, face)) = band {
                    let road = RoadAt {
                        line,
                        plan: &plan,
                        along: &along,
                    };
                    for track_side in [1.0, -1.0] {
                        ramp(
                            &mut out,
                            settings,
                            &road,
                            &across,
                            (sign, track_side),
                            [lip, face, span],
                            (reach, cut),
                        );
                    }
                }
            }
            // A signal for the lanes coming in each way, on their right.
            let half = f64::from(settings.width) / 2.0;
            // Behind the sidewalk, out of its walking line; without
            // one, just behind the curb.
            let mast = if band.is_some() && settings.walk_width() > 0.0 {
                f64::from(settings.span()) + SIGNAL_PAST_WALK
            } else if band.is_some() {
                half + f64::from(crate::paths::CURB_WIDTH) + SIGNAL_PAST_CURB
            } else {
                half + SIGNAL_PAST_EDGE
            };
            let rise = if band.is_some() {
                f64::from(settings.curb_height)
            } else {
                0.0
            };
            let back = nearest_rail + SIGNAL_FROM_RAIL;
            // Where each way's gate comes down across its lanes: along the
            // road from `at` at its mast, which stands `back` from the
            // track beside the road.
            let gate_at = |way_sign: f64| {
                let x = way_sign * mast;
                let (lo, hi) = across.within(x, x, back);
                if way_sign > 0.0 { lo } else { hi }
            };
            let before_gate = (ARM_FACE + STOP_BEFORE_GATE) / 0.35;
            // A stop line across the lanes coming in, each side.
            let stop_at = nearest_rail + STOP_FROM_RAIL;
            let lane = edge - STOP_IN_FROM_EDGE;
            let one_way = settings.lanes_each_way == 0;
            // At least 4.6 m from the nearest rail, and 8 ft before the
            // gate.
            let coming = across
                .within(if one_way { -lane } else { 0.0 }, lane, stop_at)
                .0
                .min(gate_at(1.0) - before_gate);
            let going = across
                .within(-lane, if one_way { lane } else { 0.0 }, stop_at)
                .1;
            let going = if one_way {
                going
            } else {
                going.max(gate_at(-1.0) + before_gate)
            };
            let road = RoadAt {
                line,
                plan: &plan,
                along: &along,
            };
            stop_line(
                &mut out.stop_lines,
                &road,
                (at + coming - STOP_WIDE, at + coming),
                (if one_way { -lane } else { 0.0 }, lane),
            );
            if !one_way {
                stop_line(
                    &mut out.stop_lines,
                    &road,
                    (at + going, at + going + STOP_WIDE),
                    (-lane, 0.0),
                );
            }
            out.paint.push((at + coming, at + going));
            let crossing = {
                let (middle, _) = road_frame(&plan, &along, at);
                let y = f64::from(height_along(line, &along, at) + road_top());
                DVec3::new(middle.x, y, middle.y)
            };
            let ways: &[f64] = if one_way { &[1.0] } else { &[1.0, -1.0] };
            for &way_sign in ways {
                let x = way_sign * mast;
                let s = at + gate_at(way_sign);
                let (plan_at, right) = road_frame(&plan, &along, s);
                let y = f64::from(height_along(line, &along, s) + road_top()) + rise;
                let foot = DVec3::new(plan_at.x + right.x * x, y, plan_at.y + right.y * x);
                let toward_road = -DVec3::new(right.x, 0.0, right.y) * way_sign;
                // To just short of the middle, or across a one-way road.
                let far = if one_way { half } else { 0.0 };
                let arm = ((mast + far) * 0.35 - ARM_PIVOT - ARM_SHORT_OF_MIDDLE).max(2.0);
                // Its lanes' stop line, at its edge toward the cars.
                let (line_at, lanes_middle) = if way_sign > 0.0 {
                    (
                        at + coming - STOP_WIDE,
                        if one_way { 0.0 } else { lane / 2.0 },
                    )
                } else {
                    (at + going + STOP_WIDE, -lane / 2.0)
                };
                let stop_line = road.point(line_at, lanes_middle, 0.0);
                out.signals.push(Signal {
                    foot,
                    toward_road,
                    arm,
                    crossing,
                    clear: (span + reach * cos) / sin,
                    stop_line,
                });
            }
            let kerbs = out.kerb.iter().filter_map(|k| k.last());
            let from = kerbs
                .clone()
                .map(|k| k.0)
                .fold(at + coming - STOP_WIDE, f64::min);
            let to = kerbs.map(|k| k.1).fold(at + going + STOP_WIDE, f64::max);
            out.clear.push((from, to));
            // Along the track as far as the road's outside reaches.
            let long = (span + reach * cos) / sin;
            lay_panels(
                &mut out,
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

/// Units a road's stop line before a level crossing stands back from the
/// track's nearest rail at the least (4.6 m, the MUTCD's 15 ft), and in
/// metres how far its gate's arm's face toward the road is from the mast
/// and how far before that face it stands (8 ft, 8B.28; at 4.6 m from the
/// rail it lay all but under the arm, so a car waiting at it was under the
/// gate); how wide it's painted (300 mm), and how far in from the
/// surface's edge it stops.
const STOP_FROM_RAIL: f64 = 4.6 / 0.35;
const ARM_FACE: f64 = 0.33;
const STOP_BEFORE_GATE: f64 = 2.44;
const STOP_WIDE: f64 = 0.3 / 0.35;
const STOP_IN_FROM_EDGE: f64 = 0.15 / 0.35;
/// A sidewalk's tactile strip at a level crossing: flat, at the panels'
/// edge, 600 mm deep; then its ramp up from there to the sidewalk (2 m: 8%
/// for a 16 cm curb, as a curb ramp may be).
const CROSSING_TACTILE: f64 = 0.6 / 0.35;
const CROSSING_RAMP: f64 = 2.0 / 0.35;
/// Units across the columns a ramp is laid in at most.
const RAMP_COLUMN: f64 = 1.5;
/// Units a ramp's sides reach down into the ground.
const RAMP_SKIRT: f64 = 0.5;

/// The half width of `settings`'s surface: to its gutters' lips.
fn road_edge(settings: &PathSettings) -> f64 {
    let half = f64::from(settings.width) / 2.0;
    if settings.curbs {
        half - f64::from(crate::paths::GUTTER).min(half)
    } else {
        half
    }
}

/// Where a road with curbs or sidewalks lays them each side: from its
/// gutter's lip and from its curb's face (where its sidewalk starts, with
/// none), units from its line.
fn side_band(settings: &PathSettings) -> Option<(f64, f64)> {
    if !settings.curbs && settings.sidewalk <= 0.0 {
        return None;
    }
    let half = f64::from(settings.width) / 2.0;
    Some((road_edge(settings), half))
}

/// A road's line, seen from above (`plan`) and with its heights (`line`),
/// its points `along` along it.
struct RoadAt<'a> {
    line: &'a [Vec3],
    plan: &'a [DVec2],
    along: &'a [f64],
}

impl RoadAt<'_> {
    /// The point `s` along it and `x` right of its line, `lift` over its
    /// surface there (uncrowned).
    fn point(&self, s: f64, x: f64, lift: f64) -> DVec3 {
        let (at, right) = road_frame(self.plan, self.along, s);
        let p = at + right * x;
        let y = f64::from(height_along(self.line, self.along, s) + crate::paths::SURFACE_RISE);
        DVec3::new(p.x, y + lift, p.y)
    }

    /// Its right, seen from above, `s` along it.
    fn right(&self, s: f64) -> DVec3 {
        let (_, right) = road_frame(self.plan, self.along, s);
        DVec3::new(right.x, 0.0, right.y)
    }
}

/// The point `s` along `plan` (its points `along` along it) and its right
/// there, seen from above.
fn road_frame(plan: &[DVec2], along: &[f64], s: f64) -> (DVec2, DVec2) {
    let length = along.last().copied().unwrap_or(0.0);
    let (a, b) = ((s - 0.5).clamp(0.0, length), (s + 0.5).clamp(0.0, length));
    let way = (plan_at(plan, along, b) - plan_at(plan, along, a)).normalize_or_zero();
    (plan_at(plan, along, s), DVec2::new(-way.y, way.x))
}

/// The ramp down to the panels of a road's curb and sidewalk on its side
/// `sides.0` (1 right, -1 left) and the track's side `sides.1`: from the
/// stretch `cut` (along it from the crossing) where they stop, square to
/// the road, to the panels' edge `reach` from the track's middle line,
/// along the track. Across it (`x` the gutter's lip, the curb's face and
/// the sidewalk's outside), its gutter lies at the road's surface and the
/// rest comes down from the sidewalk's top over [`CROSSING_RAMP`] to a
/// flat [`CROSSING_TACTILE`] by the panels, flush with them, with a
/// tactile strip on the sidewalk's part.
fn ramp(
    out: &mut LevelCrossings,
    settings: &PathSettings,
    road: &RoadAt,
    across: &Across,
    sides: (f64, f64),
    x: [f64; 3],
    (reach, cut): (f64, (f64, f64)),
) {
    let (sign, track_side) = sides;
    let [lip, face, outside] = x.map(|x| sign * x);
    let foot = reach + CROSSING_TACTILE;
    let ramp_out = foot + CROSSING_RAMP;
    // Where it stops, square to the road: the end of the cut further from
    // the track on this side of it.
    let end = if track_side * across.a > 0.0 {
        cut.1
    } else {
        cut.0
    };
    let off = |x: f64| track_side * (across.a * end + across.b * x);
    let walk_top = if settings.curbs {
        f64::from(settings.curb_height)
    } else {
        0.03
    };
    let lift = |w: f64, gutter: bool| -> f64 {
        if gutter {
            0.0
        } else if w <= foot {
            f64::from(UNDER_PANELS)
        } else {
            let t = ((w - foot) / CROSSING_RAMP).clamp(0.0, 1.0);
            f64::from(UNDER_PANELS) + (walk_top - f64::from(UNDER_PANELS)) * t
        }
    };
    let point = |w: f64, x: f64, lift: f64| {
        road.point(across.at + across.along_at(track_side, w, x), x, lift)
    };
    // Its columns across: the gutter, then the rest no wider than
    // [`RAMP_COLUMN`], broken where the sidewalk's tactile strip starts.
    let walk_from = sign * (f64::from(settings.span()) - f64::from(settings.sidewalk));
    let mut xs = vec![lip, face];
    let count = ((outside - face).abs() / RAMP_COLUMN).ceil().max(1.0) as usize;
    for k in 1..=count {
        xs.push(face + (outside - face) * k as f64 / count as f64);
    }
    if settings.sidewalk > 0.0 && (walk_from - face) * sign > 1e-6 {
        xs.push(walk_from);
    }
    xs.sort_by(|p, q| (p * sign).total_cmp(&(q * sign)));
    xs.dedup_by(|p, q| (*p - *q).abs() < 1e-6);
    let toward_track = |s: f64| -> DVec3 {
        // The track's middle line lies this way (-sign of the offset).
        let r = road.right(s);
        let way = DVec3::new(r.z, 0.0, -r.x);
        let grow = way * across.a + r * across.b;
        -grow * track_side
    };
    let up = DVec3::Y;
    for pair in xs.windows(2) {
        let (xa, xb) = (pair[0], pair[1]);
        let gutter = (xa - lip).abs() < 1e-9;
        let rows: Vec<f64> = if gutter {
            vec![reach, ramp_out]
        } else {
            vec![reach, foot, ramp_out]
        };
        // Each row's quad, then the flat to where the sidewalk carries on.
        let mut quads: Vec<[(f64, f64); 4]> = rows
            .windows(2)
            .map(|r| [(r[0], xa), (r[0], xb), (r[1], xb), (r[1], xa)])
            .collect();
        quads.push([(ramp_out, xa), (ramp_out, xb), (off(xb), xb), (off(xa), xa)]);
        for q in quads {
            let mid_x = (xa + xb) / 2.0;
            let corners = q.map(|(w, x)| point(w, x, lift(w, gutter)));
            if !quad(&mut out.ramps, corners, up) {
                continue;
            }
            let down = DVec3::Y * RAMP_SKIRT;
            out.ramps.pieces.push(
                corners
                    .iter()
                    .flat_map(|&c| [c, c - down])
                    .map(|c| c.as_vec3().to_array())
                    .collect(),
            );
            if !gutter && (xa - face).abs() < 1e-9 {
                // The curb's face, from the gutter up to the ramp.
                let (p, q2) = (corners[3], corners[0]);
                let (pg, qg) = (point(q[3].0, xa, 0.0), point(q[0].0, xa, 0.0));
                quad(
                    &mut out.ramps,
                    [qg, pg, p, q2],
                    -road.right(across.at) * sign,
                );
            }
            if (xb - outside).abs() < 1e-9 {
                let (p, q2) = (corners[1], corners[2]);
                quad(
                    &mut out.ramps,
                    [p - down, q2 - down, q2, p],
                    road.right(across.at) * sign,
                );
            }
            if (q[0].0 - reach).abs() < 1e-9 {
                let s = across.at + across.along_at(track_side, reach, mid_x);
                let (p, q2) = (corners[0], corners[1]);
                quad(
                    &mut out.ramps,
                    [p - down, q2 - down, q2, p],
                    toward_track(s),
                );
            }
        }
        // The tactile strip, on the sidewalk's part of the flat.
        if settings.sidewalk > 0.0 && (xa - walk_from) * sign >= -1e-6 {
            tactile_strip(
                &mut out.tactile,
                &point,
                (reach, foot),
                (xa, xb),
                across.a.abs(),
            );
        }
    }
}

/// A tactile strip of truncated domes, its plate on the flat from `w.0` to
/// `w.1` from the track and `x.0` to `x.1` across the road (`point` gives
/// where each is, a lift over the road's surface): its rows square to the
/// track, `sin` the angle's sine, so they're [`streetscape::DOME_PITCH`]
/// apart along it.
fn tactile_strip(
    body: &mut Body,
    point: &impl Fn(f64, f64, f64) -> DVec3,
    w: (f64, f64),
    x: (f64, f64),
    sin: f64,
) {
    use crate::streetscape::{DOME_PITCH, PAD_RISE};
    let base = f64::from(UNDER_PANELS);
    let plate = |lift: f64| {
        [
            point(w.0, x.0, lift),
            point(w.0, x.1, lift),
            point(w.1, x.1, lift),
            point(w.1, x.0, lift),
        ]
    };
    quad(body, plate(base + PAD_RISE), DVec3::Y);
    let (low, high) = (plate(base - 0.02), plate(base + PAD_RISE));
    for k in 0..4 {
        let j = (k + 1) % 4;
        let middle = (high[0] + high[1] + high[2] + high[3]) / 4.0;
        let outward = ((high[k] + high[j]) / 2.0 - middle).with_y(0.0);
        quad(body, [low[k], low[j], high[j], high[k]], outward);
    }
    // Along x at fixed w is along the track, stretched by 1 / sin.
    let step_x = DOME_PITCH * sin;
    let rows_w = (((w.1 - w.0) - DOME_PITCH) / DOME_PITCH).floor().max(0.0) as usize + 1;
    let wide = (x.1 - x.0).abs();
    let rows_x = ((wide - step_x) / step_x).floor().max(0.0) as usize + 1;
    let start_w = w.0 + ((w.1 - w.0) - (rows_w - 1) as f64 * DOME_PITCH) / 2.0;
    let start_x = (wide - (rows_x - 1) as f64 * step_x) / 2.0;
    let dir = (x.1 - x.0).signum();
    for i in 0..rows_w {
        for j in 0..rows_x {
            let at = point(
                start_w + i as f64 * DOME_PITCH,
                x.0 + dir * (start_x + j as f64 * step_x),
                base + PAD_RISE - 0.004,
            );
            crate::streetscape::add(body, crate::streetscape::dome(at));
        }
    }
}

/// A road's stop line, from `s.0` to `s.1` along it and `x.0` to `x.1`
/// across it, painted on its surface.
fn stop_line(body: &mut Body, road: &RoadAt, s: (f64, f64), x: (f64, f64)) {
    let rise = crate::roads::LINE_RISE;
    let at = |s: f64, x: f64, lift: f64| road.point(s, x, lift);
    // Broken across where the crown may bend it ([`crate::roads`] cuts
    // paint where the surface bends), so a column at least each unit.
    let count = ((x.1 - x.0).abs().ceil()).max(1.0) as usize;
    for k in 0..count {
        let (xa, xb) = (
            x.0 + (x.1 - x.0) * k as f64 / count as f64,
            x.0 + (x.1 - x.0) * (k + 1) as f64 / count as f64,
        );
        let top = [
            at(s.0, xa, rise),
            at(s.0, xb, rise),
            at(s.1, xb, rise),
            at(s.1, xa, rise),
        ];
        quad(body, top, DVec3::Y);
        let low = top.map(|p| p - DVec3::Y * 0.05);
        let middle = (top[0] + top[2]) / 2.0;
        for e in 0..4 {
            let j = (e + 1) % 4;
            let outward = ((top[e] + top[j]) / 2.0 - middle).with_y(0.0);
            quad(body, [low[e], low[j], top[j], top[e]], outward);
        }
    }
}

/// Adds the quad `corners` to `body`, wound to face `outward`'s way, its
/// texture laid by where it is. False when it has no area.
fn quad(body: &mut Body, corners: [DVec3; 4], outward: DVec3) -> bool {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0])
        + (corners[2] - corners[0]).cross(corners[3] - corners[0]);
    if normal.length_squared() < 1e-12 {
        return false;
    }
    let (order, normal) = if normal.dot(outward) >= 0.0 {
        ([0, 1, 2, 3], normal.normalize())
    } else {
        ([0, 3, 2, 1], -normal.normalize())
    };
    let start = body.positions.len() as u32;
    // Laid on whichever plane it faces most.
    let flat = normal.y.abs() > 0.5;
    let sideways = DVec3::new(-normal.z, 0.0, normal.x).normalize_or_zero();
    for i in order {
        let c = corners[i];
        let uv = if flat {
            [c.x / RAMP_TILE, c.z / RAMP_TILE]
        } else {
            [c.dot(sideways) / RAMP_TILE, c.y / RAMP_TILE]
        };
        body.positions.push(c.as_vec3().to_array());
        body.normals.push(normal.as_vec3().to_array());
        body.uvs.push([uv[0] as f32, uv[1] as f32]);
    }
    body.indices
        .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
    true
}

/// Units a ramp's texture repeats over.
const RAMP_TILE: f64 = 4.0;

/// Concrete panels on the track `line` (its points `along` along it, its
/// rails' tops `top` over it, its rails at `rails` across it) from
/// `stretch.0` to `stretch.1` along it, `reach` either side of its line:
/// in [`PANEL_LONG`] lengths, cut for each rail's head with a gap outside
/// it and a flangeway inside, each panel its own tone, and black rubber
/// under them all that shows in the joints and gaps.
fn lay_panels(
    out: &mut LevelCrossings,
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
    // Across the track: from -reach to reach, less each rail's head, the
    // gap outside it and the flangeway inside it (the side toward its
    // track's middle).
    let head = rail::HEAD_UNITS / 2.0;
    let mut gone: Vec<(f64, f64)> = Vec::new();
    for pair in rails {
        let middle = (pair[0] + pair[1]) / 2.0;
        for &x in pair {
            let inward = (middle - x).signum();
            let (a, b) = (x - head, x + head);
            gone.push(if inward > 0.0 {
                (a - PANEL_GAP, b + PANEL_FLANGEWAY)
            } else {
                (a - PANEL_FLANGEWAY, b + PANEL_GAP)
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
    let frame = |a: f64, b: f64| {
        let middle = (a + b) / 2.0;
        let point = plan_at(&plan, along, middle);
        let (p, q) = (plan_at(&plan, along, a), plan_at(&plan, along, b));
        let way2 = (q - p).normalize_or_zero();
        let rise = f64::from(height_along(line, along, b) - height_along(line, along, a));
        let way = DVec3::new(way2.x * (b - a), rise, way2.y * (b - a)).normalize_or_zero();
        let right = DVec3::new(-way2.y, 0.0, way2.x);
        let up = right.cross(way).normalize_or_zero() * -1.0;
        let up = if up.y < 0.0 { -up } else { up };
        let base = DVec3::new(
            point.x,
            f64::from(height_along(line, along, middle) + top),
            point.y,
        );
        (base, [way, up, right])
    };
    for k in 0..count as usize {
        let (a, b) = (
            from + each * k as f64 + PANEL_JOINT / 2.0,
            from + each * (k + 1) as f64 - PANEL_JOINT / 2.0,
        );
        let (base, axes) = frame(a, b);
        for (n, &(l, r)) in strips.iter().enumerate() {
            let tone = (panel_noise(k, n) * 3.0) as usize % 3;
            let body = &mut out.panels[tone];
            let at = base + axes[2] * ((l + r) / 2.0) - axes[1] * (PANEL_DEEP / 2.0);
            let half = [(b - a) / 2.0, PANEL_DEEP / 2.0, (r - l) / 2.0];
            let start = body.positions.len();
            crate::rail::brick(body, at, axes, half);
            body.pieces.push(body.positions[start..].to_vec());
        }
    }
    // The rubber, a thin sheet the panels' depth under their tops.
    let (base, axes) = frame(from, to);
    crate::rail::brick(
        &mut out.rubber,
        base - axes[1] * (RUBBER_UNDER + 0.02),
        axes,
        [(to - from) / 2.0, 0.02, reach],
    );
}

/// How far a crossing's own bank reaches down into what it stands on,
/// units, so no light shows under its foot.
const BANK_SINK: f64 = 0.1;
/// How far under a road's line a crossing's own bank's top is, units.
const BANK_UNDER: f64 = 0.02;

/// How far a crossing's own bank stops short of the track's bed or panels,
/// whichever reaches further, units.
const BANK_CLEAR: f64 = 0.05;
/// The widest column a crossing's own bank is laid in, units.
const BANK_COLUMN: f64 = 1.5;
/// Units a crossing's own bank's flat top reaches past the road's span
/// where it has signals: past the farthest a mast stands out
/// ([`SIGNAL_PAST_EDGE`]), its foundation's half (0.35 m) and 0.3 m more.
pub(crate) const SIGNAL_SHOULDER: f64 = SIGNAL_PAST_EDGE + (0.35 + 0.3) / 0.35;

/// Where a level crossing brings a road (`settings`, laid along `line`,
/// held up by `held`) up off ground that Apply doesn't bank up under it
/// (`own(i, at)` for its point `i` at world `at` (X, Z): a block's top, no
/// terrain, or a road that doesn't flatten the ground): its own bank,
/// under it from its line out to its span and down to the ground it lay
/// on, its sides sloping out [`SKIRT_RUN`] across for each unit down, cut
/// along each track's angle where it meets its bed or panels (`laid`'s
/// crossings). It's laid in columns along the road, each a convex piece.
///
/// [`SKIRT_RUN`]: crate::elevation::SKIRT_RUN
pub(crate) fn banks(
    settings: &PathSettings,
    line: &[Vec3],
    held: &[crate::elevation::Held],
    laid: &LevelCrossings,
    own: impl Fn(usize, Vec2) -> bool,
) -> Body {
    let mut body = Body::default();
    if line.len() < 2 || held.len() != line.len() {
        return body;
    }
    let plan = plan_of(line);
    let along = alongs(&plan);
    // Its flat top reaches past the road's span far enough to carry its
    // signals' foundations (before, a block hung over the slope).
    let shoulder = if laid.signals.is_empty() {
        0.0
    } else {
        SIGNAL_SHOULDER
    };
    let span = f64::from(settings.span()) + shoulder;
    let run = f64::from(crate::elevation::SKIRT_RUN);
    let down = |i: usize| {
        let at = Vec2::new(line[i].x, line[i].z);
        let banked = f64::from(held[i].banked);
        (banked > 0.0 && own(i, at)).then_some(banked)
    };
    // How far down it reaches at `s` along the road, and the line's height.
    let height = |s: f64| f64::from(height_along(line, &along, s));
    let deep = |i: usize, s: f64| {
        let (a, b) = (down(i).unwrap_or(0.0), down(i + 1).unwrap_or(0.0));
        let t = ((s - along[i]) / (along[i + 1] - along[i]).max(1e-9)).clamp(0.0, 1.0);
        a + (b - a) * t + BANK_SINK
    };
    let widest = (0..line.len()).filter_map(down).fold(0.0_f64, f64::max);
    let wide = span + (widest + BANK_SINK) * run;
    // Its columns across, from its left foot to its right.
    let mut xs = vec![-wide, -span];
    let count = (2.0 * span / BANK_COLUMN).ceil().max(1.0) as usize;
    xs.extend((1..count).map(|k| -span + 2.0 * span * k as f64 / count as f64));
    xs.extend([span, wide]);
    // The stretch of the road's segment `from`..`to` an edge `x` across it
    // keeps clear of every crossing's bed, if any: only the side away
    // from it, where the bed cuts the segment.
    let clear = |from: f64, to: f64, x: f64| -> Option<(f64, f64)> {
        let (mut a, mut b) = (from, to);
        for (across, bed) in &laid.beds {
            let (p, q) = across.within(x, x, *bed);
            let (p, q) = (across.at + p, across.at + q);
            if q <= a || p >= b {
                continue;
            }
            if p <= a && q >= b {
                return None;
            }
            if p > a {
                b = b.min(p);
            } else {
                a = a.max(q);
            }
        }
        (b - a > 1e-6).then_some((a, b))
    };
    let point = |s: f64, x: f64, y: f64| {
        let (at, right) = road_frame(&plan, &along, s);
        DVec3::new(at.x + right.x * x, y, at.y + right.y * x)
    };
    // The bank's top at `x` across, `s` along, and its foot.
    let top = |i: usize, s: f64, x: f64| {
        let y = height(s) - BANK_UNDER;
        let foot = height(s) - deep(i, s);
        (y - (x.abs() - span).max(0.0) / run).max(foot)
    };
    let drawn = |i: usize| down(i).is_some() || down(i + 1).is_some();
    // Each segment's columns: where each of its two edges runs, if it's
    // laid there.
    type Column = Option<((f64, f64), (f64, f64))>;
    let columns: Vec<Vec<Column>> = (0..line.len() - 1)
        .map(|i| {
            xs.windows(2)
                .map(|pair| {
                    if !drawn(i) {
                        return None;
                    }
                    let (from, to) = (along[i], along[i + 1]);
                    Some((clear(from, to, pair[0])?, clear(from, to, pair[1])?))
                })
                .collect()
        })
        .collect();
    for (i, row) in columns.iter().enumerate() {
        let (from, to) = (along[i], along[i + 1]);
        for (k, column) in row.iter().enumerate() {
            let Some((e0, e1)) = *column else {
                continue;
            };
            let (x0, x1) = (xs[k], xs[k + 1]);
            let foot = |s: f64, x: f64| point(s, x, height(s) - deep(i, s));
            let up = |s: f64, x: f64| point(s, x, top(i, s, x));
            let tops = [up(e0.0, x0), up(e1.0, x1), up(e1.1, x1), up(e0.1, x0)];
            let feet = [
                foot(e0.0, x0),
                foot(e1.0, x1),
                foot(e1.1, x1),
                foot(e0.1, x0),
            ];
            quad(&mut body, tops, DVec3::Y);
            let middle = tops.iter().chain(&feet).copied().sum::<DVec3>() / 8.0;
            let mut face = |a: usize, b: usize| {
                let corners = [feet[a], feet[b], tops[b], tops[a]];
                let centre = corners.iter().copied().sum::<DVec3>() / 4.0;
                quad(&mut body, corners, centre - middle);
            };
            // Its sides, where the column beside it isn't laid.
            if k == 0 || row[k - 1].is_none() {
                face(0, 3);
            }
            if k + 1 == row.len() || row[k + 1].is_none() {
                face(1, 2);
            }
            // Its ends: where a bed cuts it, or the bank stops.
            let starts = (e0.0 - from).abs() > 1e-6
                || (e1.0 - from).abs() > 1e-6
                || i == 0
                || columns[i - 1][k]
                    .is_none_or(|(p, q)| (p.1 - from).abs() > 1e-6 || (q.1 - from).abs() > 1e-6);
            let stops = (e0.1 - to).abs() > 1e-6
                || (e1.1 - to).abs() > 1e-6
                || columns.get(i + 1).is_none_or(|next| {
                    next[k].is_none_or(|(p, q)| (p.0 - to).abs() > 1e-6 || (q.0 - to).abs() > 1e-6)
                });
            if starts {
                face(0, 1);
            }
            if stops {
                face(3, 2);
            }
            body.pieces.push(
                tops.iter()
                    .chain(&feet)
                    .map(|c| c.as_vec3().to_array())
                    .collect(),
            );
        }
    }
    body
}

/// A stable number from 0 to 1 for the panel `k` along a crossing and `n`
/// across it.
fn panel_noise(k: usize, n: usize) -> f64 {
    let mut h = 0x9e37_79b9_7f4a_7c15_u64 ^ (k as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= (n as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    h = h.wrapping_mul(0xd6e8_feb8_6659_fd93);
    h ^= h >> 32;
    (h % 10_000) as f64 / 10_000.0
}

/// Where the roads cross a train's way at level crossings: for each, the
/// units along `line` (the way the train runs, every few units) to where
/// the road's middle crosses it, and how far either way of there a train
/// is on the road ([`Signal::clear`]), in order along it. A level crossing
/// is one only within [`ON_THE_WAY`] of `line` (one of a double track's
/// tracks runs either side of the railway's middle line).
pub(crate) fn level_crossings_along(world: &World, line: &[DVec3]) -> Vec<(f64, f64)> {
    if line.len() < 2 {
        return Vec::new();
    }
    let flat = |p: DVec3| DVec2::new(p.x, p.z);
    let plan: Vec<DVec2> = line.iter().map(|&p| flat(p)).collect();
    let along = alongs(&plan);
    let (low, high) = bounds(&plan);
    let lines = |id: InstanceId| crate::paths::road_line(world, id, crate::roads::SPACING);
    let mut found: Vec<(f64, f64)> = Vec::new();
    let roads = world.all_below(world.workspace(), |class| class == ClassName::TerrainPath);
    for road in roads {
        let Some(settings) = world.get(road).and_then(PathSettings::of) else {
            continue;
        };
        if settings.surface == Surface::Track {
            continue;
        }
        let Some(road_line) = lines(road).filter(|l| l.len() >= 2) else {
            continue;
        };
        // Only a road that comes near the train's way.
        let road_plan = plan_of(&road_line);
        let (a, b) = bounds(&road_plan);
        if a.cmpgt(high + ON_THE_WAY).any() || b.cmplt(low - ON_THE_WAY).any() {
            continue;
        }
        for signal in level_crossings(world, &settings, &road_line, lines).signals {
            let at = flat(signal.crossing);
            let (on, off) = nearest_on(&plan, &along, at);
            if off > ON_THE_WAY {
                continue;
            }
            // A crossing's signals each say where it is: once each.
            if found.iter().any(|&(was, _)| (was - on).abs() < 1.0) {
                continue;
            }
            found.push((on, signal.clear));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

/// Units from a railway's middle line a train's way may be and still
/// count as running through a level crossing on it: past a double
/// track's other track.
const ON_THE_WAY: f64 = 20.0;

/// How far along `plan` (seen from above) the point nearest `at` is, and
/// how far from it `at` is.
fn nearest_on(plan: &[DVec2], along: &[f64], at: DVec2) -> (f64, f64) {
    let mut best = (f64::MAX, 0.0);
    for i in 1..plan.len() {
        let (a, b) = (plan[i - 1], plan[i]);
        let ab = b - a;
        let t = ((at - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let d = at.distance(a + ab * t);
        if d < best.0 {
            best = (d, along[i - 1] + ab.length() * t);
        }
    }
    (best.1, best.0)
}
