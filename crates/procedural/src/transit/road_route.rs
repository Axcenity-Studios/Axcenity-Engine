//! The way a bus line runs between its stops, found over the paved roads.
//!
//! Roads meet where one's end comes to another (end to end, or ending on
//! it at a T-junction, within its half width and [`MEET_SLACK`]) and where
//! two cross. Each road is cut at those places and at the stops on it;
//! a run from one stop to the next is the shortest way over those pieces
//! (Dijkstra over where a bus is and which way it's going), turning onto
//! any road at a place where roads meet but never turning round on a
//! road except at a dead end, so a bus goes on the way it came from each
//! stop it calls at.
//!
//! Buses keep right, in the road's kerb lane (the outermost lane the way
//! they're going), so every stop is at the kerb on the bus's right, where
//! its doors are. A stop may have its other side across the road: going
//! out a bus calls at one side and coming back at the other, whichever
//! way round makes the shorter route. At each end of a turn-back line it
//! drives on round to the other side (round a block or a roundabout, or
//! to a dead end), and only where the roads give no way round at all does
//! it turn on the spot, out of sight ([`Leg::turns`]).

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
/// What turning round at a dead end costs: so much that a bus drives
/// round a block (or any way round there is, under 2 km longer) rather
/// than back into a dead end to turn.
const TURN_ROUND_COST: f64 = u(2_000.0);
/// What turning round on the spot elsewhere costs: only at the end of a
/// turn-back line, and only where the roads give no way round.
const SPIN_COST: f64 = u(100_000.0);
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

/// Where a bus calls: at which of the stops, going which way along its
/// road (forward, toward the road's last point, or not).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Calling {
    stop: usize,
    forward: bool,
}

/// A run from one call to the next: each stretch along a road, its
/// length (with what turning costs), and after how many stretches it turns
/// round on the spot.
#[derive(Clone, Debug)]
struct Run {
    stretches: Vec<Stretch>,
    cost: f64,
    turns: Vec<usize>,
}

/// The shortest run from `a` to `b` (stops in `stops`), leaving `a` and
/// coming to `b` the ways they're called going. It turns round only at a
/// dead end, or, with `spin` (at the end of a turn-back line, where it has
/// to), anywhere, at a great cost, so only where the roads give no way
/// round.
fn run(net: &Network, stops: &[StopOn], a: Calling, b: Calling, spin: bool) -> Option<Run> {
    let (sa, sb) = (stops[a.stop], stops[b.stop]);
    let start = net.place(sa.railway, sa.along);
    let goal = net.place(sb.railway, sb.along);
    let first = At {
        road: sa.railway,
        index: start,
        forward: a.forward,
    };
    let last = At {
        road: sb.railway,
        index: goal,
        forward: b.forward,
    };
    let mut best: HashMap<At, (f64, Option<At>)> = HashMap::new();
    let mut queue = BinaryHeap::new();
    best.insert(first, (0.0, None));
    queue.push(Queued(0.0, first));
    let mut found = false;
    while let Some(Queued(cost, at)) = queue.pop() {
        if best.get(&at).is_some_and(|&(c, _)| c < cost) {
            continue;
        }
        if at == last && (cost > 0.0 || first != last) {
            found = true;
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
        // Onto another road where they meet, either way along it, and on
        // to its next place that way (so it can't turn off and straight
        // back the other way: that's turning round).
        for &(road, index) in &net.meeting[list[at.index].1] {
            if road == at.road {
                continue;
            }
            let places = &net.places[road];
            for forward in [true, false] {
                let ahead = if forward {
                    (index + 1 < places.len()).then(|| index + 1)
                } else {
                    index.checked_sub(1)
                };
                if let Some(to) = ahead {
                    next.push((
                        TURN_COST + (places[to].0 - places[index].0).abs(),
                        At {
                            road,
                            index: to,
                            forward,
                        },
                    ));
                }
            }
        }
        // Round at a dead end, or where it has to.
        let round = if net.dead_end(at.road, at.index) {
            Some(TURN_ROUND_COST)
        } else {
            spin.then_some(SPIN_COST)
        };
        if let Some(step) = round {
            next.push((
                step,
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
    if !found {
        return None;
    }
    let cost = best.get(&last)?.0;
    // Back from the goal: each stretch along one road.
    let mut chain = vec![last];
    while let Some(&(_, Some(before))) = best.get(chain.last()?) {
        chain.push(before);
        if chain.len() > best.len() + 1 {
            return None;
        }
    }
    chain.reverse();
    let mut stretches: Vec<Stretch> = Vec::new();
    let mut turns = Vec::new();
    for pair in chain.windows(2) {
        let (x, y) = (pair[0], pair[1]);
        if x.road == y.road && x.index == y.index && x.forward != y.forward {
            turns.push(stretches.len());
        }
        // Along a road, or onto another and along it from where it met.
        let from_index = if x.road == y.road {
            Some(x.index).filter(|&i| i != y.index)
        } else if y.forward {
            y.index.checked_sub(1)
        } else {
            Some(y.index + 1)
        };
        if let Some(from_index) = from_index {
            let from = net.places[y.road][from_index].0;
            let to = net.places[y.road][y.index].0;
            let turned_here = turns.last() == Some(&stretches.len());
            match stretches.last_mut() {
                // On along the same road the same way: one stretch.
                Some(last)
                    if last.0 == y.road
                        && last.2 == from
                        && (last.2 > last.1) == (to > from)
                        && !turned_here =>
                {
                    last.2 = to
                }
                _ => stretches.push((y.road, from, to)),
            }
        }
    }
    // The stops' own places, not their nearest cut.
    if let Some(first) = stretches.first_mut()
        && first.0 == sa.railway
    {
        first.1 = sa.along;
    }
    if let Some(end) = stretches.last_mut()
        && end.0 == sb.railway
    {
        end.2 = sb.along;
    }
    Some(Run {
        stretches,
        cost,
        turns,
    })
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

/// How a bus line calls at one of its stops: going out (or round a
/// loop) at `out`, and coming back at `back`.
#[derive(Clone, Copy, Debug)]
struct Choice {
    out: Calling,
    back: Calling,
}

/// The ways a line may call at `call` (one stop, or a stop and its other
/// side across the road): a stop by itself both ways, its two headings
/// either way round; a pair, one side each way, each side the way that has
/// it on the bus's right (its `right` or `left` of the road).
fn choices(stops: &[StopOn], call: &[usize]) -> Vec<Choice> {
    let ways = |k: usize| -> Vec<bool> {
        let stop = stops[k];
        match (stop.right, stop.left) {
            (true, false) => vec![true],
            (false, true) => vec![false],
            _ => vec![true, false],
        }
    };
    let mut out = Vec::new();
    match *call {
        [k] => {
            for forward in [true, false] {
                out.push(Choice {
                    out: Calling { stop: k, forward },
                    back: Calling {
                        stop: k,
                        forward: !forward,
                    },
                });
            }
        }
        [x, y, ..] => {
            for (a, b) in [(x, y), (y, x)] {
                for &fa in &ways(a) {
                    for &fb in &ways(b) {
                        if stops[a].right == stops[a].left
                            && stops[b].right == stops[b].left
                            && fa == fb
                        {
                            continue;
                        }
                        out.push(Choice {
                            out: Calling {
                                stop: a,
                                forward: fa,
                            },
                            back: Calling {
                                stop: b,
                                forward: fb,
                            },
                        });
                    }
                }
            }
        }
        [] => {}
    }
    out
}

/// Runs between calls, found once each.
struct Runs<'a> {
    net: &'a Network,
    stops: &'a [StopOn],
    found: HashMap<(Calling, Calling, bool), Option<Run>>,
}

impl Runs<'_> {
    fn get(&mut self, a: Calling, b: Calling, spin: bool) -> Option<Run> {
        let (net, stops) = (self.net, self.stops);
        self.found
            .entry((a, b, spin))
            .or_insert_with(|| run(net, stops, a, b, spin))
            .clone()
    }

    fn cost(&mut self, a: Calling, b: Calling, spin: bool) -> f64 {
        self.get(a, b, spin).map_or(f64::INFINITY, |r| r.cost)
    }
}

/// The cheapest choice at each call: `link(i, from, to)` is what going
/// from call `i` (choice `from`) to call `i + 1` (choice `to`) costs,
/// `first` and `last` what the ends cost. `None` names the first call
/// nothing joins to the next.
fn cheapest(
    options: &[Vec<Choice>],
    mut link: impl FnMut(usize, Choice, Choice) -> f64,
    mut first: impl FnMut(Choice) -> f64,
    mut last: impl FnMut(Choice) -> f64,
) -> Result<Vec<usize>, usize> {
    let n = options.len();
    // best[i][c]: the least cost to choice c at call i, and the choice
    // before it.
    let mut best: Vec<Vec<(f64, usize)>> =
        vec![options[0].iter().map(|&c| (first(c), 0)).collect()];
    for i in 1..n {
        let row: Vec<(f64, usize)> = options[i]
            .iter()
            .map(|&to| {
                (0..options[i - 1].len())
                    .map(|p| (best[i - 1][p].0 + link(i - 1, options[i - 1][p], to), p))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap_or((f64::INFINITY, 0))
            })
            .collect();
        if row.iter().all(|r| !r.0.is_finite()) {
            return Err(i - 1);
        }
        best.push(row);
    }
    let ends: Vec<f64> = (0..options[n - 1].len())
        .map(|c| best[n - 1][c].0 + last(options[n - 1][c]))
        .collect();
    let (mut c, cost) = ends
        .iter()
        .copied()
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .ok_or(n - 1)?;
    if !cost.is_finite() {
        return Err(n - 1);
    }
    let mut picked = vec![0; n];
    for i in (0..n).rev() {
        picked[i] = c;
        c = best[i][c].1;
    }
    Ok(picked)
}

/// One leg of a bus route through `calls` in order, on to `end` (where
/// the next leg begins) when it's a turn-back line's.
fn leg(
    pieces: &[RoadPiece],
    runs: &mut Runs,
    calls: &[Calling],
    end: Option<Calling>,
) -> Result<Leg, Gap> {
    let net = runs.net;
    let mut line: Vec<DVec3> = Vec::new();
    let mut turns: Vec<f64> = Vec::new();
    let mut at_stops: Vec<(f64, usize)> = vec![(0.0, calls[0].stop)];
    let mut hops: Vec<(Calling, Calling, bool)> = calls
        .windows(2)
        .map(|pair| (pair[0], pair[1], false))
        .collect();
    if let (Some(end), Some(&from)) = (end, calls.last()) {
        hops.push((from, end, true));
    }
    let length = |line: &[DVec3]| alongs_of(line).last().copied().unwrap_or(0.0);
    for (k, &(from, to, spin)) in hops.iter().enumerate() {
        let gap = Gap::NotJoined {
            from: from.stop,
            to: to.stop,
        };
        let found = runs.get(from, to, spin).ok_or(gap)?;
        for (s, stretch) in found.stretches.iter().enumerate() {
            if found.turns.contains(&s) {
                turns.push(length(&line));
            }
            for q in lane_points(pieces, net, std::slice::from_ref(stretch)) {
                if line.last().is_none_or(|&last| flat(last, q) > 1e-3) {
                    line.push(q);
                }
            }
        }
        if found.turns.contains(&found.stretches.len()) {
            turns.push(length(&line));
        }
        if k + 1 < calls.len() {
            at_stops.push((length(&line), to.stop));
        }
    }
    if line.len() < 2 {
        return Err(Gap::NotJoined {
            from: calls[0].stop,
            to: calls.get(1).map_or(calls[0].stop, |c| c.stop),
        });
    }
    let alongs = alongs_of(&line);
    let stops = at_stops
        .iter()
        .map(|&(along, stop)| RouteStop {
            along,
            stop,
            left_doors: false,
            right_doors: true,
        })
        .collect();
    Ok(Leg {
        line,
        alongs,
        stops,
        turns,
        crossovers: Vec::new(),
        rail_crossovers: Vec::new(),
    })
}

/// A bus line's route over `pieces` calling at `calls` in order, each
/// one stop (`stops`, by index) or a stop and its other side across the
/// road: out and back, or round and round when `looped`. A stop's own
/// side is its `right` or `left` of its road; going out a bus calls at the
/// side on its right (one stop by itself it calls at both ways), and at
/// each end of a turn-back line it drives round to the other side (round
/// a block, a roundabout or a dead end), turning on the spot only where
/// the roads give no way round ([`Leg::turns`]).
pub fn build(
    pieces: &[RoadPiece],
    stops: &[StopOn],
    calls: &[Vec<usize>],
    looped: bool,
) -> Result<Route, Gap> {
    let calls: Vec<&Vec<usize>> = calls.iter().filter(|c| !c.is_empty()).collect();
    if calls.len() < 2 {
        return Err(Gap::TooFewStops);
    }
    let net = Network::new(pieces, stops);
    // Each closure below asks for runs, so they share them.
    let runs = std::cell::RefCell::new(Runs {
        net: &net,
        stops,
        found: HashMap::new(),
    });
    let cost = |a: Calling, b: Calling, spin: bool| runs.borrow_mut().cost(a, b, spin);
    let gap = |i: usize| Gap::NotJoined {
        from: calls[i][0],
        to: calls[(i + 1) % calls.len()][0],
    };
    let mut options: Vec<Vec<Choice>> = calls.iter().map(|c| choices(stops, c)).collect();
    if looped {
        // Round and round one way: each call at one side, as it comes.
        for (k, call) in calls.iter().enumerate() {
            options[k] = call
                .iter()
                .flat_map(|&stop| {
                    let ways = match (stops[stop].right, stops[stop].left) {
                        (true, false) => vec![true],
                        (false, true) => vec![false],
                        _ => vec![true, false],
                    };
                    ways.into_iter().map(move |forward| {
                        let c = Calling { stop, forward };
                        Choice { out: c, back: c }
                    })
                })
                .collect();
        }
        let mut best: Option<(f64, Vec<usize>)> = None;
        let mut first_gap = None;
        for start in 0..options[0].len() {
            let mut fixed = options.clone();
            fixed[0] = vec![options[0][start]];
            let first = fixed[0][0];
            let picked = cheapest(
                &fixed,
                |_, a, b| cost(a.out, b.out, false),
                |_| 0.0,
                |c| cost(c.out, first.out, false),
            );
            match picked {
                Ok(picked) => {
                    let total: f64 = (0..picked.len())
                        .map(|i| {
                            let a = fixed[i][picked[i]].out;
                            let b =
                                fixed[(i + 1) % picked.len()][picked[(i + 1) % picked.len()]].out;
                            cost(a, b, false)
                        })
                        .sum();
                    let mut picked = picked;
                    picked[0] = start;
                    if best.as_ref().is_none_or(|(c, _)| total < *c) {
                        best = Some((total, picked));
                    }
                }
                Err(i) => first_gap = first_gap.or(Some(i)),
            }
        }
        let (_, picked) = best.ok_or_else(|| gap(first_gap.unwrap_or(0)))?;
        let mut round: Vec<Calling> = (0..calls.len())
            .map(|i| options[i][picked[i]].out)
            .collect();
        round.push(round[0]);
        let mut one = leg(pieces, &mut runs.borrow_mut(), &round, None)?;
        // Round to the first again: it's called at once, at the start.
        one.stops.pop();
        return Ok(Route {
            legs: vec![one],
            looped,
            single_track: false,
        });
    }
    let picked = cheapest(
        &options,
        |_, a, b| cost(a.out, b.out, false) + cost(b.back, a.back, false),
        |c| cost(c.back, c.out, true),
        |c| cost(c.out, c.back, true),
    )
    .map_err(gap)?;
    let chosen: Vec<Choice> = (0..calls.len()).map(|i| options[i][picked[i]]).collect();
    let out: Vec<Calling> = chosen.iter().map(|c| c.out).collect();
    let back: Vec<Calling> = chosen.iter().rev().map(|c| c.back).collect();
    let mut runs = runs.into_inner();
    let legs = vec![
        leg(pieces, &mut runs, &out, Some(back[0]))?,
        leg(pieces, &mut runs, &back, Some(out[0]))?,
    ];
    Ok(Route {
        legs,
        looped,
        single_track: false,
    })
}

#[cfg(test)]
#[path = "road_route_tests.rs"]
mod tests;
