//! The way a bus line runs between its stops, found over the paved roads.
//!
//! Roads meet where one's end comes to another (end to end, or ending on
//! it at a T-junction, within its half width and [`MEET_SLACK`]) and where
//! two cross. Each road is cut at those places and at the stops on it;
//! a run from one stop to the next is the shortest way over those pieces
//! (Dijkstra over where a bus is and which way it's going), turning onto
//! any road at a place where roads meet but never turning round on a
//! road, except at a dead end or at the end of a turn-back line, so a bus
//! goes on the way it came from each stop it calls at.
//!
//! Buses keep right, in the road's kerb lane (the outermost lane the way
//! they're going), so every stop is at the kerb on the bus's right, where
//! its doors are.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use glam::DVec3;

use super::route::{Gap, Leg, Route, RouteStop, StopOn, alongs_of, point_at};

/// Units in `metres`.
const fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// How far past a road's edge another's end may stop and still meet it.
pub const MEET_SLACK: f64 = u(2.0);
/// How much higher or lower two roads may be where they meet.
const MEET_RISE: f64 = u(2.0);
/// What turning onto another road costs a run, units, so it keeps to one
/// road when two ways are about as long.
const TURN_COST: f64 = u(5.0);
/// What turning round at a dead end or a line's end costs.
const TURN_ROUND_COST: f64 = u(30.0);
/// Places along a road this near are one.
const SAME_PLACE: f64 = u(0.5);

/// One paved road as a bus route reads it.
#[derive(Clone, Debug)]
pub struct RoadPiece {
    /// The middle of the road, units, every few units along it.
    pub line: Vec<DVec3>,
    /// Half its width, units.
    pub half_width: f64,
    /// How far right of the middle a bus keeps, units (the kerb lane's
    /// middle).
    pub lane: f64,
}

impl RoadPiece {
    fn alongs(&self) -> Vec<f64> {
        alongs_of(&self.line)
    }
}

fn flat(a: DVec3, b: DVec3) -> f64 {
    DVec3::new(b.x - a.x, 0.0, b.z - a.z).length()
}

/// The place on `line` (with its `alongs`) nearest `at` seen from above:
/// its along and how far it is.
pub fn nearest(line: &[DVec3], alongs: &[f64], at: DVec3) -> Option<(f64, f64, DVec3)> {
    let mut best: Option<(f64, f64, DVec3)> = None;
    for k in 1..line.len() {
        let (a, b) = (line[k - 1], line[k]);
        let ab = DVec3::new(b.x - a.x, 0.0, b.z - a.z);
        let length2 = ab.length_squared();
        let t = if length2 > 1e-12 {
            (DVec3::new(at.x - a.x, 0.0, at.z - a.z).dot(ab) / length2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let p = a.lerp(b, t);
        let d = flat(p, at);
        if best.is_none_or(|(_, bd, _)| d < bd) {
            best = Some((alongs[k - 1] + t * (alongs[k] - alongs[k - 1]), d, p));
        }
    }
    best
}

/// Where two flat segments cross, as how far along each (0 to 1).
fn crossing(a: (DVec3, DVec3), b: (DVec3, DVec3)) -> Option<(f64, f64)> {
    let (p, r) = (a.0, a.1 - a.0);
    let (q, s) = (b.0, b.1 - b.0);
    let cross = |u: DVec3, v: DVec3| u.x * v.z - u.z * v.x;
    let denom = cross(r, s);
    if denom.abs() < 1e-12 {
        return None;
    }
    let t = cross(q - p, s) / denom;
    let w = cross(q - p, r) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&w)).then_some((t, w))
}

/// Every road cut where roads meet and at the stops: the places along
/// each road (sorted), each with the meeting place it's part of.
struct Network {
    alongs: Vec<Vec<f64>>,
    /// For each road, its places: (along, meeting place).
    places: Vec<Vec<(f64, usize)>>,
    /// Each meeting place's road places: (road, index in `places`).
    meeting: Vec<Vec<(usize, usize)>>,
}

/// A union-find of meeting places.
fn root(parent: &mut [usize], mut k: usize) -> usize {
    while parent[k] != k {
        parent[k] = parent[parent[k]];
        k = parent[k];
    }
    k
}

impl Network {
    fn new(pieces: &[RoadPiece], stops: &[StopOn]) -> Network {
        let alongs: Vec<Vec<f64>> = pieces.iter().map(RoadPiece::alongs).collect();
        // Every place, by road, and which places are one.
        let mut marks: Vec<(usize, f64)> = Vec::new();
        let mut links: Vec<(usize, usize)> = Vec::new();
        let mark = |marks: &mut Vec<(usize, f64)>, road: usize, along: f64| {
            marks.push((road, along));
            marks.len() - 1
        };
        for (i, road) in alongs.iter().enumerate() {
            let end = road.last().copied().unwrap_or(0.0);
            mark(&mut marks, i, 0.0);
            mark(&mut marks, i, end);
        }
        for stop in stops {
            mark(&mut marks, stop.railway, stop.along);
        }
        for (i, a) in pieces.iter().enumerate() {
            let a_end = alongs[i].last().copied().unwrap_or(0.0);
            for (j, b) in pieces.iter().enumerate() {
                if i == j {
                    continue;
                }
                // An end of `a` on `b`.
                for (end, along) in [(a.line[0], 0.0), (a.line[a.line.len() - 1], a_end)] {
                    let Some((t, d, p)) = nearest(&b.line, &alongs[j], end) else {
                        continue;
                    };
                    if d <= b.half_width + MEET_SLACK && (p.y - end.y).abs() <= MEET_RISE {
                        let x = mark(&mut marks, i, along);
                        let y = mark(&mut marks, j, t);
                        links.push((x, y));
                    }
                }
                // Crossings, once a pair.
                if j < i {
                    continue;
                }
                for k in 1..a.line.len() {
                    for l in 1..b.line.len() {
                        let sa = (a.line[k - 1], a.line[k]);
                        let sb = (b.line[l - 1], b.line[l]);
                        if let Some((t, w)) = crossing(sa, sb) {
                            let ta = alongs[i][k - 1] + t * (alongs[i][k] - alongs[i][k - 1]);
                            let tb = alongs[j][l - 1] + w * (alongs[j][l] - alongs[j][l - 1]);
                            let ya = sa.0.lerp(sa.1, t).y;
                            let yb = sb.0.lerp(sb.1, w).y;
                            if (ya - yb).abs() <= MEET_RISE {
                                let x = mark(&mut marks, i, ta);
                                let y = mark(&mut marks, j, tb);
                                links.push((x, y));
                            }
                        }
                    }
                }
            }
        }
        // Places close along one road are one.
        let mut parent: Vec<usize> = (0..marks.len()).collect();
        let mut order: Vec<usize> = (0..marks.len()).collect();
        order.sort_by(|&x, &y| {
            marks[x]
                .0
                .cmp(&marks[y].0)
                .then(marks[x].1.total_cmp(&marks[y].1))
        });
        for w in order.windows(2) {
            let (x, y) = (marks[w[0]], marks[w[1]]);
            if x.0 == y.0 && (y.1 - x.1).abs() < SAME_PLACE {
                links.push((w[0], w[1]));
            }
        }
        for (x, y) in links {
            let (rx, ry) = (root(&mut parent, x), root(&mut parent, y));
            if rx != ry {
                parent[rx] = ry;
            }
        }
        // Each road's places, one per run of close marks.
        let mut places: Vec<Vec<(f64, usize)>> = vec![Vec::new(); pieces.len()];
        let mut ids: HashMap<usize, usize> = HashMap::new();
        for &k in &order {
            let (road, along) = marks[k];
            let r = root(&mut parent, k);
            let next = ids.len();
            let id = *ids.entry(r).or_insert(next);
            let list = &mut places[road];
            match list.last() {
                Some(&(last, _)) if (along - last).abs() < SAME_PLACE => {}
                _ => list.push((along, id)),
            }
        }
        let mut meeting = vec![Vec::new(); ids.len()];
        for (road, list) in places.iter().enumerate() {
            for (index, &(_, id)) in list.iter().enumerate() {
                meeting[id].push((road, index));
            }
        }
        Network {
            alongs,
            places,
            meeting,
        }
    }

    /// The index of the place on `road` nearest `along`.
    fn place(&self, road: usize, along: f64) -> usize {
        let list = &self.places[road];
        (0..list.len())
            .min_by(|&x, &y| {
                (list[x].0 - along)
                    .abs()
                    .total_cmp(&(list[y].0 - along).abs())
            })
            .unwrap_or(0)
    }

    /// Whether only this road comes to its place `index` and it's an end
    /// of the road: a dead end, where a bus may turn round.
    fn dead_end(&self, road: usize, index: usize) -> bool {
        let list = &self.places[road];
        let id = list[index].1;
        (index == 0 || index + 1 == list.len()) && self.meeting[id].len() == 1
    }
}

/// Where a bus is in a run: on which road, at which of its places, and
/// whether it's going forward (toward the road's last point).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct At {
    road: usize,
    index: usize,
    forward: bool,
}

#[derive(PartialEq)]
struct Queued(f64, At);

impl Eq for Queued {}

impl PartialOrd for Queued {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Queued {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0)
    }
}

/// A stretch of a run along one road: which, and from and to where along
/// it (flat units; backward when `to` is less).
type Stretch = (usize, f64, f64);

/// The shortest run from `a` to `b`: where it goes, as each stretch along
/// a road (road, from, to), its length and the way it's going at `b`.
/// `leaving` is the way it must leave `a` (forward along `a`'s road or
/// not) when it goes on the way it came; `None` lets it set off either way.
fn run(
    net: &Network,
    a: StopOn,
    b: StopOn,
    leaving: Option<bool>,
) -> Option<(Vec<Stretch>, f64, bool)> {
    let start = net.place(a.railway, a.along);
    let goal = net.place(b.railway, b.along);
    let mut best: HashMap<At, (f64, Option<At>)> = HashMap::new();
    let mut queue = BinaryHeap::new();
    for forward in [true, false] {
        if leaving.is_some_and(|way| way != forward) {
            continue;
        }
        let at = At {
            road: a.railway,
            index: start,
            forward,
        };
        best.insert(at, (0.0, None));
        queue.push(Queued(0.0, at));
    }
    let mut found = None;
    while let Some(Queued(cost, at)) = queue.pop() {
        if best.get(&at).is_some_and(|&(c, _)| c < cost) {
            continue;
        }
        if at.road == b.railway && at.index == goal && (cost > 0.0 || a != b) {
            found = Some(at);
            break;
        }
        let list = &net.places[at.road];
        let mut next: Vec<(f64, At)> = Vec::new();
        // On along the road.
        let ahead = if at.forward {
            (at.index + 1 < list.len()).then(|| at.index + 1)
        } else {
            at.index.checked_sub(1)
        };
        if let Some(index) = ahead {
            let length = (list[index].0 - list[at.index].0).abs();
            next.push((length, At { index, ..at }));
        }
        // Onto another road where they meet, either way along it.
        for &(road, index) in &net.meeting[list[at.index].1] {
            if road == at.road {
                continue;
            }
            for forward in [true, false] {
                next.push((
                    TURN_COST,
                    At {
                        road,
                        index,
                        forward,
                    },
                ));
            }
        }
        // Round at a dead end.
        if net.dead_end(at.road, at.index) {
            next.push((
                TURN_ROUND_COST,
                At {
                    forward: !at.forward,
                    ..at
                },
            ));
        }
        for (step, to) in next {
            let cost = cost + step;
            if best.get(&to).is_none_or(|&(c, _)| cost < c) {
                best.insert(to, (cost, Some(at)));
                queue.push(Queued(cost, to));
            }
        }
    }
    let end = found?;
    // Back from the goal: each stretch along one road.
    let mut chain = vec![end];
    while let Some(&(_, Some(before))) = best.get(chain.last()?) {
        chain.push(before);
    }
    chain.reverse();
    let mut stretches: Vec<(usize, f64, f64)> = Vec::new();
    for pair in chain.windows(2) {
        let (x, y) = (pair[0], pair[1]);
        if x.road == y.road && x.index != y.index {
            let from = net.places[x.road][x.index].0;
            let to = net.places[y.road][y.index].0;
            match stretches.last_mut() {
                // On along the same road the same way: one stretch.
                Some(last)
                    if last.0 == x.road && last.2 == from && (last.2 > last.1) == (to > from) =>
                {
                    last.2 = to
                }
                _ => stretches.push((x.road, from, to)),
            }
        }
    }
    // The stops' own places, not their nearest cut.
    if let Some(first) = stretches.first_mut()
        && first.0 == a.railway
    {
        first.1 = a.along;
    }
    if let Some(last) = stretches.last_mut()
        && last.0 == b.railway
    {
        last.2 = b.along;
    }
    let length = stretches.iter().map(|s| (s.2 - s.1).abs()).sum();
    Some((stretches, length, end.forward))
}

/// The points a bus's middle goes through along `stretches`, in its lane.
fn lane_points(pieces: &[RoadPiece], net: &Network, stretches: &[(usize, f64, f64)]) -> Vec<DVec3> {
    let mut points: Vec<DVec3> = Vec::new();
    for &(road, from, to) in stretches {
        let piece = &pieces[road];
        let alongs = &net.alongs[road];
        let end = alongs.last().copied().unwrap_or(0.0);
        let (lo, hi) = (from.min(to), from.max(to));
        let mut at = vec![from];
        let inner = alongs
            .iter()
            .copied()
            .filter(|&a| a > lo + 1e-6 && a < hi - 1e-6);
        if to >= from {
            at.extend(inner);
        } else {
            at.extend(inner.rev());
        }
        at.push(to);
        for along in at {
            let p = point_at(&piece.line, alongs, along);
            let ahead = point_at(&piece.line, alongs, (along + 1.0).min(end));
            let behind = point_at(&piece.line, alongs, (along - 1.0).max(0.0));
            let mut way =
                DVec3::new(ahead.x - behind.x, 0.0, ahead.z - behind.z).normalize_or_zero();
            if to < from {
                way = -way;
            }
            let right = DVec3::new(-way.z, 0.0, way.x);
            let q = p + right * piece.lane;
            if points.last().is_none_or(|&last| flat(last, q) > 1e-3) {
                points.push(q);
            }
        }
    }
    points
}

/// A bus line's route over `pieces` calling at `stops` in order: out and
/// back (turning round at each end), or round and round when `looped`.
pub fn build(pieces: &[RoadPiece], stops: &[StopOn], looped: bool) -> Result<Route, Gap> {
    if stops.len() < 2 {
        return Err(Gap::TooFewStops);
    }
    let net = Network::new(pieces, stops);
    // The calls of each leg, as indices into `stops`.
    let order: Vec<usize> = (0..stops.len()).collect();
    let legs: Vec<Vec<usize>> = if looped {
        let mut round = order.clone();
        round.push(0);
        vec![round]
    } else {
        vec![order.clone(), order.iter().rev().copied().collect()]
    };
    let mut out = Vec::new();
    for calls in legs {
        let mut line: Vec<DVec3> = Vec::new();
        let mut at_stops: Vec<(f64, usize)> = vec![(0.0, calls[0])];
        let mut leaving: Option<bool> = None;
        for pair in calls.windows(2) {
            let (from, to) = (stops[pair[0]], stops[pair[1]]);
            let gap = Gap::NotJoined {
                from: pair[0],
                to: pair[1],
            };
            let (stretches, _, forward) = run(&net, from, to, leaving).ok_or(gap)?;
            for q in lane_points(pieces, &net, &stretches) {
                if line.last().is_none_or(|&last| flat(last, q) > 1e-3) {
                    line.push(q);
                }
            }
            let along = alongs_of(&line).last().copied().unwrap_or(0.0);
            at_stops.push((along, pair[1]));
            leaving = Some(forward);
        }
        if line.len() < 2 {
            return Err(Gap::NotJoined {
                from: calls[0],
                to: calls[1],
            });
        }
        let alongs = alongs_of(&line);
        let mut leg_stops: Vec<RouteStop> = at_stops
            .iter()
            .map(|&(along, stop)| RouteStop {
                along,
                stop,
                left_doors: false,
                right_doors: true,
            })
            .collect();
        if looped {
            // Round to the first again: it's called at once, at the start.
            leg_stops.pop();
        }
        out.push(Leg {
            line,
            alongs,
            stops: leg_stops,
        });
    }
    Ok(Route {
        legs: out,
        looped,
        single_track: false,
    })
}

#[cfg(test)]
#[path = "road_route_tests.rs"]
mod tests;
