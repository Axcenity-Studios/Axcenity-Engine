//! A road's utility poles standing on their own (`UtilityPolesSeparate`,
//! `docs/architecture/splines.md`, Street kit): each one a StreetFixture
//! inside the road's TerrainPath, which keeps it when it makes its pieces
//! again (`core::spline::kept_in_generator`), so it can be selected,
//! moved, copied or deleted like any pole the Street kit inserts, its
//! lines following while it's dragged.
//!
//! Each time the road is made ([`stand`]):
//!
//! - Its spots are worked out as the drawn poles' were
//!   (`road_props::utility_runs`), behind its curb and sidewalk and past
//!   its barriers and streetlights, on ground: slid a little along the
//!   road to find some, left out where there's none.
//! - On one side, the same whichever way the road was drawn
//!   ([`side_of`]): the north side of a road running east to west, the
//!   east side of one running north to south, so a grid's streets agree
//!   ([`favoured`], the one place that rule is). Roads joined end to end
//!   are taken as one, so their poles stay on one side through the join;
//!   `UtilityPolesOtherSide` puts them on the other.
//! - A pole still where the road last stood it (its `RoadSpot` says
//!   where) is moved to its spot's new place; one moved or turned by
//!   hand since goes with its spot too, keeping the same way off it and
//!   the same turn against it ([`carry`]). A spot the road has never stood a pole
//!   on gets one; one whose pole was deleted, or dragged out of the road,
//!   stays empty (`PlacedPoles`). A pole whose spot is gone (a shorter
//!   road) goes, unless it was moved by hand.
//! - The poles in it are strung in order along each run, each one's
//!   `LinesTo` the one before, past one with `JoinsRun` off and past a
//!   deleted one or across a junction when the span allows it
//!   ([`LONGEST_SPAN`]). A pole put
//!   into the road between two others (`street_kit`'s insert) splits
//!   the line.
//!
//! Deleting the road deletes the poles inside it, and their lines, in one
//! step, moved ones too: they're its poles. One dragged out of the road
//! in the Explorer is the user's own, and stays.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use axcenity_core::spline::SplineCurve;
use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use axcenity_terrain::Placement;
use glam::{DVec2, DVec3, Vec2};

use crate::junctions::Cuts;
use crate::obstacles::Obstacles;
use crate::paths::{PathSettings, spline_of};
use crate::rng::Rng;
use crate::road_props::{Poles, PropSettings, Sides, utility_runs};
use crate::{add_instance, rotation_from_orientation};

/// A span longer than this many of the road's pole spacings isn't
/// strung: past a deleted pole the next one joins the one before only
/// when it's this close.
pub const LONGEST_SPAN: f64 = 2.2;
/// How near two roads' ends must be, in units, to be taken as one road
/// for which side their poles stand on.
const JOINED: f64 = 3.0;
/// How far another road may turn where it joins, at most, in degrees, to
/// carry on as one road.
const CARRIES_ON: f64 = 60.0;
/// How high above the road's own height, in units, a part can be and
/// still be the ground a pole stands on (not a roof over it).
const GROUND_ABOVE: f32 = 20.0;
/// How far from a run, in units, a pole put into the road by hand joins
/// it.
const RUN_REACH: f64 = 30.0;

/// The way a road running along `way` (level) has its poles, so the side
/// is the same whichever way it was drawn: its north side when it runs
/// more east to west than north to south, else its east side, so the
/// streets of a grid agree (the road tools plan's rule; the world's north
/// is Lighting's `NorthOffset` from -Z). The one place the rule is: to
/// change it, change this.
fn favoured(world: &World, way: DVec3) -> DVec3 {
    let offset = world
        .get(world.lighting())
        .and_then(|lighting| lighting.property("NorthOffset"))
        .and_then(Value::as_number)
        .unwrap_or(0.0)
        .to_radians();
    let north = DVec3::new(offset.sin(), 0.0, -offset.cos());
    let east = DVec3::new(offset.cos(), 0.0, offset.sin());
    if way.dot(east).abs() >= way.dot(north).abs() {
        north
    } else {
        east
    }
}

/// What a road's separate poles are made from, besides its own settings:
/// which StreetFixtures it holds and whether each joins its run, so
/// deleting, adding or leaving out a pole strings the run again (moving
/// one doesn't: its lines follow it on their own).
pub(crate) fn inputs(world: &World, road: InstanceId, hasher: &mut impl Hasher) {
    for pole in poles_in(world, road) {
        pole.hash(hasher);
        world
            .get(pole)
            .and_then(|i| i.property("JoinsRun"))
            .map(|v| format!("{v:?}"))
            .hash(hasher);
    }
}

/// The utility poles `road` holds (StreetFixtures of a pole piece), in
/// order.
fn poles_in(world: &World, road: InstanceId) -> Vec<InstanceId> {
    fixtures_in(world, road, |piece| piece.contains("UtilityPole"))
}

/// The StreetFixtures `road` holds whose piece is one `kind` takes, in
/// order.
pub(crate) fn fixtures_in(
    world: &World,
    road: InstanceId,
    kind: impl Fn(&str) -> bool,
) -> Vec<InstanceId> {
    world.get(road).map_or_else(Vec::new, |instance| {
        instance
            .children()
            .iter()
            .copied()
            .filter(|&id| {
                world.get(id).is_some_and(|c| {
                    c.class() == ClassName::StreetFixture
                        && kind(
                            c.property("Piece")
                                .and_then(Value::as_str)
                                .unwrap_or_default(),
                        )
                })
            })
            .collect()
    })
}

/// Where the road last stood a pole: its spot, the `Position` and
/// `Orientation` Y it gave it and the piece, as `RoadSpot` keeps them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Record {
    pub(crate) spot: String,
    pub(crate) position: DVec3,
    pub(crate) yaw: f64,
    pub(crate) piece: String,
}

impl Record {
    fn parse(text: &str) -> Option<Record> {
        let mut words = text.split_whitespace();
        let spot = words.next()?.to_owned();
        let mut number = || words.next()?.parse::<f64>().ok();
        let position = DVec3::new(number()?, number()?, number()?);
        let yaw = number()?;
        let piece = words.next()?.to_owned();
        Some(Record {
            spot,
            position,
            yaw,
            piece,
        })
    }

    pub(crate) fn text(&self) -> String {
        format!(
            "{} {} {} {} {} {}",
            self.spot,
            tidy(self.position.x),
            tidy(self.position.y),
            tidy(self.position.z),
            tidy(self.yaw),
            self.piece
        )
    }

    /// Whether `pole` is still as the road left it.
    pub(crate) fn untouched(&self, world: &World, pole: InstanceId) -> bool {
        let Some(instance) = world.get(pole) else {
            return false;
        };
        let vector = |name| instance.property(name).and_then(Value::as_vector3);
        let near = |a: f32, b: f64| (f64::from(a) - b).abs() < 0.01;
        let piece = instance.property("Piece").and_then(Value::as_str);
        vector("Position").is_some_and(|p| {
            near(p.x, self.position.x) && near(p.y, self.position.y) && near(p.z, self.position.z)
        }) && vector("Orientation")
            .is_some_and(|o| near(o.x, 0.0) && near(o.z, 0.0) && near(o.y, self.yaw))
            && piece == Some(self.piece.as_str())
    }
}

/// `v` to a thousandth, as the editor writes positions.
pub(crate) fn tidy(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0 + 0.0
}

pub(crate) fn record_of(world: &World, pole: InstanceId) -> Option<Record> {
    world
        .get(pole)?
        .property("RoadSpot")
        .and_then(Value::as_str)
        .and_then(Record::parse)
}

/// The kit pieces of `poles`: plain and with a transformer.
fn pieces_of(poles: Poles) -> (&'static str, &'static str) {
    match poles {
        Poles::Concrete => ("ConcreteUtilityPole", "ConcreteUtilityPoleTransformer"),
        _ => ("WoodUtilityPole", "WoodUtilityPoleTransformer"),
    }
}

/// Whether the pole at `spot` carries a transformer: about one in four,
/// the same each time for the same spot.
fn carries_transformer(spot: &str) -> bool {
    let seed = crate::terrain_scatter::fnv(spot.as_bytes());
    Rng::new(seed, 0).unit() < 0.25
}

/// A pole's box middle and size, from its piece's model (its foot at its
/// origin), worked out once a piece.
#[derive(Default)]
pub(crate) struct Boxes(HashMap<String, Option<(DVec3, DVec3)>>);

impl Boxes {
    pub(crate) fn of(&mut self, piece: &str) -> Option<(DVec3, DVec3)> {
        *self.0.entry(piece.to_owned()).or_insert_with(|| {
            let model = crate::street_kit::make(piece)?.model()?;
            let v = |v: [f32; 3]| DVec3::new(v[0].into(), v[1].into(), v[2].into());
            Some((v(model.center), v(model.size)))
        })
    }
}

/// The turn (degrees round Y, as `Orientation` Y) that points a pole's
/// own X, its crossarm's way away from the road, along `x`.
pub(crate) fn yaw_toward(x: DVec3) -> f64 {
    let yaw = (-x.z).atan2(x.x).to_degrees();
    tidy(yaw.rem_euclid(360.0))
}

/// The ground under world (X, Z), for a pole beside a road at `road_y`:
/// the terrain, or the top of a part laid as ground (a baseplate, a
/// slab), the higher of the two; `None` with neither there.
fn ground_at(
    terrains: &[(Placement, Arc<TerrainData>)],
    parts: &[crate::obstacles::Obstacle],
    at: DVec2,
    road_y: f64,
) -> Option<f64> {
    let flat = Vec2::new(at.x as f32, at.y as f32);
    let terrain = crate::paths::ground_at(terrains, flat).map(f64::from);
    let from = road_y as f32 + GROUND_ABOVE;
    let part = parts
        .iter()
        .filter_map(|part| part.top_under(flat, from))
        .fold(None, |best: Option<f32>, top| {
            Some(best.map_or(top, |b| b.max(top)))
        })
        .map(f64::from);
    match (terrain, part) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// Which side (0 right, 1 left, going from the Spline's first point) the
/// separate poles of `road` stand on when they stand on one: the side
/// favoured by [`favoured`] for the roads joined end to end with it taken
/// as one, or outside a ring, then the other one with
/// `UtilityPolesOtherSide`.
pub(crate) fn side_of(world: &World, road: InstanceId, props: &PropSettings) -> usize {
    let side = chain_side(world, road);
    if props.poles_other_side {
        1 - side
    } else {
        side
    }
}

/// The side (0 right, 1 left, going from its Spline's first point) the
/// separate poles of `road` pick by themselves, before
/// `UtilityPolesOtherSide` (the Utility line tool sets that to put them
/// on the side it was drawn along).
pub fn auto_side(world: &World, road: InstanceId) -> usize {
    chain_side(world, road)
}

/// The side `road`'s separate poles stand on now, when they stand on one
/// side: `None` with no poles, poles on both sides or drawn ones.
pub fn standing_side(world: &World, road: InstanceId) -> Option<usize> {
    let props = PropSettings::of(world.get(road)?)?;
    (props.separate_poles && props.poles != Poles::None && props.pole_sides != Sides::Both)
        .then(|| side_of(world, road, &props))
}

/// `road`'s middle line as its Spline lays it, a point about every 4
/// units, at the Spline's own heights.
pub fn road_line(world: &World, road: InstanceId) -> Option<Vec<DVec3>> {
    let curve = SplineCurve::of(world, spline_of(world, road)?)?;
    let line: Vec<DVec3> = curve
        .polyline(4.0)
        .into_iter()
        .map(|p| DVec3::new(p.x.into(), p.y.into(), p.z.into()))
        .collect();
    (line.len() >= 2).then_some(line)
}

/// Which side of `line` `at` is, seen from above (0 right, 1 left, going
/// from its first point, as [`auto_side`] counts), how far from it, and
/// the nearest point on it with the line's way there.
pub fn side_of_line(line: &[DVec3], at: DVec3) -> Option<LineSide> {
    let flat = |v: DVec3| v.with_y(0.0);
    line.windows(2)
        .filter_map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let along = flat(b - a);
            let length = along.length();
            if length < 1e-9 {
                return None;
            }
            let way = along / length;
            let t = flat(at - a).dot(way).clamp(0.0, length);
            let nearest = a + (b - a) * (t / length);
            let off = flat(at - nearest);
            let right = DVec3::new(-way.z, 0.0, way.x);
            Some(LineSide {
                side: usize::from(off.dot(right) < 0.0),
                distance: off.length(),
                nearest,
                way,
            })
        })
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// Where a point is beside a road's line ([`side_of_line`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineSide {
    /// 0 right, 1 left, going from the line's first point.
    pub side: usize,
    /// How far from the line, level, in units.
    pub distance: f64,
    /// The nearest point on the line.
    pub nearest: DVec3,
    /// The line's way there, level.
    pub way: DVec3,
}

/// A road's ends as its Spline lays them: its first and last points and
/// the ways it leaves each (out of the road), and every point between.
struct Ends {
    line: Vec<DVec3>,
}

impl Ends {
    fn of(world: &World, road: InstanceId) -> Option<Ends> {
        let curve = SplineCurve::of(world, spline_of(world, road)?)?;
        let line: Vec<DVec3> = curve
            .polyline(4.0)
            .into_iter()
            .map(|p| DVec3::new(p.x.into(), 0.0, p.z.into()))
            .collect();
        (line.len() >= 2).then_some(Ends { line })
    }

    /// End 0 (its start) or 1 (its end): where it is, and the way out of
    /// the road from it.
    fn end(&self, which: usize) -> (DVec3, DVec3) {
        let n = self.line.len();
        let (at, inner) = if which == 0 {
            (self.line[0], self.line[1])
        } else {
            (self.line[n - 1], self.line[n - 2])
        };
        (at, (at - inner).normalize_or_zero())
    }
}

/// [`side_of`] before `UtilityPolesOtherSide`.
fn chain_side(world: &World, road: InstanceId) -> usize {
    let roads: Vec<InstanceId> = world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter(|&id| {
            id == road
                || world
                    .get(id)
                    .and_then(PropSettings::of)
                    .is_some_and(|p| p.poles != Poles::None && p.pole_sides != Sides::Both)
        })
        .collect();
    let ends: HashMap<InstanceId, Ends> = roads
        .iter()
        .filter_map(|&id| Some((id, Ends::of(world, id)?)))
        .collect();
    if !ends.contains_key(&road) {
        return 0;
    }
    // Walk on from each end through roads joined end to end, the one that
    // turns least where several meet. Each step: the road, and whether it
    // runs the other way to this one.
    let mut chain: Vec<(InstanceId, bool)> = vec![(road, false)];
    let mut seen: HashSet<InstanceId> = HashSet::from([road]);
    for forward in [true, false] {
        let (mut at_road, mut flipped) = (road, false);
        while let Some(here) = ends.get(&at_road) {
            // The end walked out of: its last point going forward the way
            // it runs in the chain.
            let leaving = if forward != flipped { 1 } else { 0 };
            let (point, out) = here.end(leaving);
            let next = ends
                .iter()
                .filter(|(id, _)| !seen.contains(id))
                .flat_map(|(&id, other)| (0..2).map(move |which| (id, which, other.end(which))))
                .filter(|(_, _, (there, _))| there.distance(point) <= JOINED)
                .map(|(id, which, (_, way_out))| {
                    // Carrying on: into the other road, against its way out.
                    let bend = out.dot(-way_out).clamp(-1.0, 1.0).acos().to_degrees();
                    (id, which, bend)
                })
                .filter(|&(_, _, bend)| bend <= CARRIES_ON)
                .min_by(|a, b| a.2.total_cmp(&b.2));
            let Some((id, which, _)) = next else {
                break;
            };
            // Joined at its start, it runs on the way we walk.
            let runs_on = which == 0;
            let other_flipped = if forward { !runs_on } else { runs_on };
            seen.insert(id);
            if forward {
                chain.push((id, other_flipped));
            } else {
                chain.insert(0, (id, other_flipped));
            }
            (at_road, flipped) = (id, other_flipped);
        }
    }
    // The chain as one line, the way this road runs.
    let mut line: Vec<DVec3> = Vec::new();
    for &(id, flipped) in &chain {
        if let Some(ends) = ends.get(&id) {
            let mut points = ends.line.clone();
            if flipped {
                points.reverse();
            }
            line.extend(points);
        }
    }
    let first = line[0];
    let last = *line.last().unwrap_or(&first);
    let length: f64 = line.windows(2).map(|p| p[0].distance(p[1])).sum();
    let chord = last - first;
    let right = |way: DVec3| DVec3::new(-way.z, 0.0, way.x);
    if chord.length() > length * 0.25 {
        let lean = right(chord.normalize()).dot(favoured(world, chord));
        if lean.abs() > 1e-6 {
            usize::from(lean < 0.0)
        } else {
            usize::from(right(chord).x < 0.0)
        }
    } else {
        // Round, or nearly: outside it.
        let middle = line.iter().copied().sum::<DVec3>() / line.len() as f64;
        let outward: f64 = line
            .windows(2)
            .map(|p| right(p[1] - p[0]).dot((p[0] + p[1]) / 2.0 - middle))
            .sum();
        usize::from(outward < 0.0)
    }
}

/// Stands (or moves, or takes away) `road`'s separate utility poles as
/// [`road_poles`](self) says, for its road laid along `line` less `cuts`.
/// With no props, no poles or separate poles off, any it stood go.
pub(crate) fn stand(
    world: &mut World,
    road: InstanceId,
    path: &PathSettings,
    props: Option<&PropSettings>,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
) {
    let props = props.filter(|p| p.separate_poles && p.poles != Poles::None);
    let Some(props) = props else {
        // Turned off: the poles it stood go (none were drawn by hand).
        for pole in poles_in(world, road) {
            if record_of(world, pole).is_some() {
                let _ = world.destroy(pole);
            }
        }
        set_string(world, road, "PlacedPoles", String::new());
        return;
    };
    let mut props = props.clone();
    if props.pole_sides != Sides::Both {
        props.pole_sides = if side_of(world, road, &props) == 1 {
            Sides::Left
        } else {
            Sides::Right
        };
    }
    let terrains = crate::paths::ground(world);
    let parts = Obstacles::grounds().update(world).to_vec();
    let road_y = line.iter().map(|p| p.y).sum::<f64>() / line.len().max(1) as f64;
    let ground = |at: DVec2| ground_at(&terrains, &parts, at, road_y);
    let runs = utility_runs(path, &props, line, ring, cuts, Some(&ground));

    let placed_before: HashSet<String> = world
        .get(road)
        .and_then(|i| i.property("PlacedPoles"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut placed = placed_before.clone();
    // Its poles by the spot each stands on (the first, if a copy claims
    // the same one).
    let mut by_spot: HashMap<String, InstanceId> = HashMap::new();
    let mut others = Vec::new();
    for pole in poles_in(world, road) {
        match record_of(world, pole) {
            Some(record) if !by_spot.contains_key(&record.spot) => {
                by_spot.insert(record.spot, pole);
            }
            _ => others.push(pole),
        }
    }
    let (plain, with_transformer) = pieces_of(props.poles);
    let mut boxes = Boxes::default();
    let mut wanted: HashSet<String> = HashSet::new();
    // Each run's poles, in order along it, with how far along each is.
    let mut strung: Vec<Vec<(f64, InstanceId)>> = Vec::new();
    for run in &runs {
        let n = run.feet.len();
        let mut members = Vec::new();
        let mut along = 0.0;
        for i in 0..n {
            if i > 0 {
                along += run.feet[i - 1]
                    .with_y(0.0)
                    .distance(run.feet[i].with_y(0.0));
            }
            let spot = &run.spots[i];
            wanted.insert(spot.clone());
            // Its crossarm across the line (bisecting a bend), pointing
            // away from the road.
            let before = run.feet[i.saturating_sub(1)];
            let after = run.feet[(i + 1).min(n - 1)];
            let way = DVec3::new(after.x - before.x, 0.0, after.z - before.z)
                .try_normalize()
                .unwrap_or(DVec3::Z);
            let across = DVec3::new(-way.z, 0.0, way.x);
            let x = if across.dot(run.inward[i]) > 0.0 {
                -across
            } else {
                across
            };
            let yaw = yaw_toward(x);
            let existing = by_spot.get(spot).copied();
            let piece = match existing.and_then(|pole| record_of(world, pole)) {
                // Keeps its transformer (or none) as the road moves.
                Some(record) if record.piece.ends_with("Transformer") => with_transformer,
                Some(_) => plain,
                None if i > 0 && i + 1 < n && carries_transformer(spot) => with_transformer,
                None => plain,
            };
            let Some((center, size)) = boxes.of(piece) else {
                continue;
            };
            let turn = rotation_from_orientation(glam::Vec3::new(0.0, yaw as f32, 0.0)).as_dquat();
            let middle = run.feet[i] + turn * center;
            let record = Record {
                spot: spot.clone(),
                position: DVec3::new(tidy(middle.x), tidy(middle.y), tidy(middle.z)),
                yaw,
                piece: piece.to_owned(),
            };
            let pole = match existing {
                Some(pole) => {
                    match record_of(world, pole) {
                        Some(was) if was.untouched(world, pole) => {
                            set_place(world, pole, &record, size);
                        }
                        Some(was) => carry(world, pole, &was, &record),
                        None => {}
                    }
                    Some(pole)
                }
                // Deleted or taken out of the road: stays gone.
                None if placed_before.contains(spot) => None,
                None => {
                    placed.insert(spot.clone());
                    new_pole(world, road, &record, size, props.poles)
                }
            };
            if let Some(pole) = pole {
                members.push((along, pole));
            }
        }
        strung.push(members);
    }
    // Poles whose spot is gone: those left as the road stood them go, and
    // can come back if the spot does; moved ones stay.
    for (spot, pole) in &by_spot {
        if wanted.contains(spot) {
            continue;
        }
        if record_of(world, *pole).is_some_and(|was| was.untouched(world, *pole)) {
            let _ = world.destroy(*pole);
            placed.remove(spot);
        } else {
            others.push(*pole);
        }
    }
    // Poles put in by hand (or whose spot went): into the nearest run
    // within reach, where they stand along it.
    for pole in others {
        let Some(foot) = foot_of(world, pole) else {
            continue;
        };
        let best = runs
            .iter()
            .enumerate()
            .filter_map(|(r, run)| {
                let (along, off) = along_line(&run.feet, foot)?;
                (off <= RUN_REACH).then_some((r, along, off))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((r, along, _)) = best {
            strung[r].push((along, pole));
        }
    }
    let longest = props.pole_spacing * LONGEST_SPAN;
    let in_run: HashSet<InstanceId> = strung.iter().flatten().map(|&(_, id)| id).collect();
    // A side's runs carry on into each other, so its line crosses a
    // junction (or a gap with no ground) when the span isn't too long.
    let mut previous: Option<InstanceId> = None;
    let mut side = None;
    for (run, mut members) in runs.iter().zip(strung) {
        let run_side = run.spots.first().and_then(|spot| spot.chars().next());
        if run_side != side {
            previous = None;
            side = run_side;
        }
        members.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, pole) in members {
            let joins =
                world.get(pole).and_then(|i| i.property("JoinsRun")) != Some(&Value::Bool(false));
            if !joins {
                set_lines_to(world, pole, None);
                continue;
            }
            let to =
                previous.filter(
                    |&before| match (foot_of(world, before), foot_of(world, pole)) {
                        (Some(a), Some(b)) => a.with_y(0.0).distance(b.with_y(0.0)) <= longest,
                        _ => false,
                    },
                );
            set_lines_to(world, pole, to);
            previous = Some(pole);
        }
    }
    // A road pole in no run any more strings nothing.
    for pole in poles_in(world, road) {
        if !in_run.contains(&pole) && record_of(world, pole).is_some() {
            set_lines_to(world, pole, None);
        }
    }
    if placed != placed_before {
        let mut list: Vec<String> = placed.into_iter().collect();
        list.sort();
        set_string(world, road, "PlacedPoles", list.join(" "));
    }
}

/// Where `pole`'s foot is: the origin of its piece's own space.
fn foot_of(world: &World, pole: InstanceId) -> Option<DVec3> {
    let standing = world
        .get(pole)
        .and_then(crate::street_kit::standing::Standing::of)?;
    let model = crate::street_kit::make(&standing.piece)?.model()?;
    let v = |v: [f32; 3]| DVec3::new(v[0].into(), v[1].into(), v[2].into());
    Some(
        standing
            .place(v(model.center), v(model.size))
            .point(DVec3::ZERO),
    )
}

/// How far along `line` (seen from above) the point nearest `at` is, and
/// how far `at` is from it.
fn along_line(line: &[DVec3], at: DVec3) -> Option<(f64, f64)> {
    let flat = |p: DVec3| DVec2::new(p.x, p.z);
    let point = flat(at);
    let mut walked = 0.0;
    let mut best: Option<(f64, f64)> = None;
    for pair in line.windows(2) {
        let (a, b) = (flat(pair[0]), flat(pair[1]));
        let length = a.distance(b);
        let t = if length > 1e-9 {
            ((point - a).dot(b - a) / (length * length)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let off = point.distance(a.lerp(b, t));
        if best.is_none_or(|(_, o)| off < o) {
            best = Some((walked + t * length, off));
        }
        walked += length;
    }
    if line.len() == 1 {
        return Some((0.0, flat(line[0]).distance(point)));
    }
    best
}

pub(crate) fn vector3(v: DVec3) -> Value {
    Value::Vector3(Vector3::new(v.x as f32, v.y as f32, v.z as f32))
}

/// Sets `name` on `id` only when it changes, so nothing reads as changed
/// that wasn't.
pub(crate) fn set_if_changed(world: &mut World, id: InstanceId, name: &str, value: Value) {
    if world.get(id).and_then(|i| i.property(name)) != Some(&value) {
        let _ = world.set_property(id, name, value);
    }
}

pub(crate) fn set_string(world: &mut World, id: InstanceId, name: &str, text: String) {
    set_if_changed(world, id, name, Value::String(text));
}

fn set_lines_to(world: &mut World, pole: InstanceId, to: Option<InstanceId>) {
    set_if_changed(world, pole, "LinesTo", Value::Instance(to));
}

/// Moves `pole` to where `record` says, as the road stands it.
pub(crate) fn set_place(world: &mut World, pole: InstanceId, record: &Record, size: DVec3) {
    set_if_changed(world, pole, "Piece", Value::String(record.piece.clone()));
    set_if_changed(world, pole, "Position", vector3(record.position));
    set_if_changed(
        world,
        pole,
        "Orientation",
        vector3(DVec3::new(0.0, record.yaw, 0.0)),
    );
    set_if_changed(world, pole, "Size", vector3(size));
    set_string(world, pole, "RoadSpot", record.text());
}

/// Moves the pole `pole`, moved by hand from where the road stood it
/// (`was`), with its spot to where the road stands it now (`now`): the
/// same way off it and turned the same against it, so it keeps where it
/// was put beside the road as the road's reshaped. Its record becomes
/// `now`; nothing changes while the spot stays put.
pub(crate) fn carry(world: &mut World, pole: InstanceId, was: &Record, now: &Record) {
    let still = was.position.distance(now.position) < 0.01 && (was.yaw - now.yaw).abs() < 0.01;
    let place = world.get(pole).and_then(|instance| {
        let v = |name| instance.property(name).and_then(Value::as_vector3);
        Some((v("Position")?, v("Orientation")?))
    });
    let Some((position, orientation)) = place else {
        return;
    };
    if !still {
        let turn =
            |yaw: f64| rotation_from_orientation(glam::Vec3::new(0.0, yaw as f32, 0.0)).as_dquat();
        let by = turn(now.yaw) * turn(was.yaw).inverse();
        let off =
            DVec3::new(position.x.into(), position.y.into(), position.z.into()) - was.position;
        let at = now.position + by * off;
        let own =
            rotation_from_orientation(glam::Vec3::new(orientation.x, orientation.y, orientation.z))
                .as_dquat();
        let turned = crate::orientation_from_rotation((by * own).as_quat());
        let tidy3 = |v: DVec3| DVec3::new(tidy(v.x), tidy(v.y), tidy(v.z));
        set_if_changed(world, pole, "Position", vector3(tidy3(at)));
        set_if_changed(
            world,
            pole,
            "Orientation",
            vector3(tidy3(DVec3::new(
                turned.x.into(),
                turned.y.into(),
                turned.z.into(),
            ))),
        );
    }
    let record = Record {
        piece: was.piece.clone(),
        ..now.clone()
    };
    set_string(world, pole, "RoadSpot", record.text());
}

/// A new pole in `road`, where `record` says.
fn new_pole(
    world: &mut World,
    road: InstanceId,
    record: &Record,
    size: DVec3,
    poles: Poles,
) -> Option<InstanceId> {
    let name = match poles {
        Poles::Concrete => "Concrete pole",
        _ => "Wooden pole",
    };
    let pole = add_instance(world, road, ClassName::StreetFixture, name, Vec::new())?;
    set_place(world, pole, record, size);
    Some(pole)
}
