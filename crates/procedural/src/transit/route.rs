//! The way a rail line runs between its stops, found over the railways
//! that join end to end (their ends within [`JOIN`] of each other, seen
//! from above and near in height).
//!
//! Each railway is an edge between the places its two ends are; a run
//! from one stop to the next goes along the stop's own railway to one of
//! its ends, over whole railways, and along the next stop's railway to
//! it, the shortest way that never doubles back at a join (a turn of more
//! than [`SHARPEST_JOIN`] between one railway and the next). Two stops on
//! the same railway go straight along it.
//!
//! Trains keep right: on a railway of two or more tracks a train runs on
//! the rightmost track the way it's going, so a line that turns back runs
//! out on one track and back on the other, crossing over between them
//! past each end's platforms. On one track it runs both ways on it.

use glam::DVec3;

use crate::rail::crossovers::{Crossover, ease};

/// How near two railways' ends must be to join, units (about 1 m).
pub const JOIN: f64 = 1.0 / 0.35;
/// How much higher or lower one end may be than the other and still join,
/// units.
const JOIN_RISE: f64 = 2.0 / 0.35;
/// The most a line may turn where one railway joins the next, radians.
pub const SHARPEST_JOIN: f64 = std::f64::consts::FRAC_PI_4;
/// How long a crossover from one track to the next is, units (a scissors
/// crossover at a terminus is about this long).
pub const CROSSOVER: f64 = 40.0 / 0.35;
/// How far past a terminus's platform end a crossover starts, units.
const CROSSOVER_CLEAR: f64 = 10.0 / 0.35;
/// The shortest a crossover gets where the next station is near, units.
const CROSSOVER_SHORTEST: f64 = 15.0 / 0.35;
/// The most a crossover's tracks tilt across ([`LEVEL_ACROSS`]).
const CROSSOVER_TILT: f64 = crate::rail::crossovers::LEVEL_ACROSS;
/// How far on a crossover is looked for at a time, units, where the
/// tracks tilt past the platform's end.
const CROSSOVER_STEP: f64 = 2.0 / 0.35;

/// One railway as a route reads it.
#[derive(Clone, Debug)]
pub struct RailPiece {
    /// The middle of the railway, units, every few units along it.
    pub line: Vec<DVec3>,
    /// Each track's middle, units right of the line (seen going from its
    /// first point to its last).
    pub middles: Vec<f64>,
    /// How far over the line its rails' tops are, units.
    pub rail_top: f64,
    /// How far its tracks tilt across at each point of `line` on a curve
    /// (`rail::line_tilts`; empty: level all along).
    pub tilts: Vec<f64>,
}

impl RailPiece {
    fn alongs(&self) -> Vec<f64> {
        alongs_of(&self.line)
    }

    fn length(&self) -> f64 {
        self.alongs().last().copied().unwrap_or(0.0)
    }

    /// Its middle at its first and its last end, and the way it leaves
    /// each (into the railway).
    fn ends(&self) -> [(DVec3, DVec3); 2] {
        let n = self.line.len();
        let first = self.line[0];
        let last = self.line[n - 1];
        [
            (first, flat_way(first, self.line[1])),
            (last, flat_way(last, self.line[n - 2])),
        ]
    }
}

/// Where a stop is on the railways: which one, how far along its line
/// (flat units from its first point), and where its platforms are, seen
/// from the railway's first point: beside the tracks on its left, its
/// right, or between them (an island).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct StopOn {
    pub railway: usize,
    pub along: f64,
    pub left: bool,
    pub right: bool,
    pub island: bool,
    /// Half its platforms' length, units (none: 0): a crossover from it
    /// starts past their end.
    pub half: f64,
}

/// One stop on a leg of a [`Route`].
#[derive(Clone, Debug, PartialEq)]
pub struct RouteStop {
    /// Flat units from the leg's first point to where the train's middle
    /// stops.
    pub along: f64,
    /// Which stop of the line it is (its place in the line's stops).
    pub stop: usize,
    /// Which doors open there, seen the way the train is going.
    pub left_doors: bool,
    pub right_doors: bool,
}

/// One run of a line in one direction: a train goes along its `line` from
/// its first point to its last, stopping at each of its `stops`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Leg {
    /// The rails' top over the middle of the track it runs on, units,
    /// every few units, in the way it runs.
    pub line: Vec<DVec3>,
    /// Flat units of each point of `line` from its first.
    pub alongs: Vec<f64>,
    /// Its stops in order: on a turn-back line the first is at its start
    /// and the last at its end (a bus line's last is before its end,
    /// which is where the next leg's first is, across the road).
    pub stops: Vec<RouteStop>,
    /// Flat units along `line` where it turns round on the spot (a bus at
    /// a dead end, or where the roads give no way round): it's out of
    /// sight there.
    pub turns: Vec<f64>,
    /// From and to (flat units along `line`) where a train crosses over to
    /// the other track after turning back at the leg's first stop. The
    /// Transit panel draws it as a turn-back, so the route line jumping
    /// tracks between stations doesn't read as a mistake (2026-12-30).
    pub crossovers: Vec<(f64, f64)>,
    /// The same crossovers on the railways (each one's place in the
    /// pieces), whose rails those railways lay ([`rail::crossovers`](crate::rail::crossovers)).
    pub rail_crossovers: Vec<(usize, Crossover)>,
    /// Where roads cross its line at level crossings: units along `line`
    /// to the road's middle, and how far either way of there a train is
    /// on the road ([`level_crossings_along`](crate::rail_crossings::level_crossings_along)).
    /// A train standing at a stop just before one waits there until the
    /// crossing's gates are down (its [`timetable`](super::timetable)).
    pub level_crossings: Vec<(f64, f64)>,
}

/// The way a train runs a whole line: its legs one after another, then
/// the first again, for good. Between two legs it waits at the stop where
/// one ends and the next begins, and turns back (its other cab leads). A
/// line that loops has one leg, whose line comes round to its start.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Route {
    pub legs: Vec<Leg>,
    /// Whether it loops: the one leg's last point meets its first and the
    /// train goes straight on round, without turning back.
    pub looped: bool,
    /// Whether its legs share one track both ways (only one train can run
    /// it without meeting another).
    pub single_track: bool,
}

impl Route {
    /// Flat units a train runs going once round the whole line.
    pub fn length(&self) -> f64 {
        self.legs
            .iter()
            .map(|leg| leg.alongs.last().copied().unwrap_or(0.0))
            .sum()
    }
}

/// Why a line has no route, or not a whole one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gap {
    /// It has fewer than two stops.
    TooFewStops,
    /// Nothing joins stop `from` to the stop after it (`to`).
    NotJoined { from: usize, to: usize },
}

/// Each point's flat distance from the first.
pub fn alongs_of(line: &[DVec3]) -> Vec<f64> {
    let mut alongs = Vec::with_capacity(line.len());
    let mut total = 0.0;
    for (k, &p) in line.iter().enumerate() {
        if k > 0 {
            total += flat(line[k - 1], p);
        }
        alongs.push(total);
    }
    alongs
}

fn flat(a: DVec3, b: DVec3) -> f64 {
    DVec3::new(b.x - a.x, 0.0, b.z - a.z).length()
}

fn flat_way(from: DVec3, to: DVec3) -> DVec3 {
    DVec3::new(to.x - from.x, 0.0, to.z - from.z).normalize_or_zero()
}

/// The point `along` (flat units) along `line`, by its `alongs`.
pub fn point_at(line: &[DVec3], alongs: &[f64], along: f64) -> DVec3 {
    let along = along.clamp(0.0, alongs.last().copied().unwrap_or(0.0));
    let k = alongs
        .partition_point(|&a| a < along)
        .clamp(1, line.len() - 1);
    let span = (alongs[k] - alongs[k - 1]).max(1e-9);
    line[k - 1].lerp(line[k], ((along - alongs[k - 1]) / span).clamp(0.0, 1.0))
}

/// The stretch of `piece`'s line from `from` to `to` (flat units along
/// it; backward when `to` is less): each point's place on the line and
/// the way right of it, seen from the railway's first point (as its
/// tracks' `middles` are).
fn stretch(piece: &RailPiece, from: f64, to: f64) -> Vec<(DVec3, DVec3)> {
    let alongs = piece.alongs();
    let end = alongs.last().copied().unwrap_or(0.0);
    let (lo, hi) = (from.min(to), from.max(to));
    let mut points = vec![from];
    let inner = alongs
        .iter()
        .copied()
        .filter(|&a| a > lo + 1e-6 && a < hi - 1e-6);
    if to >= from {
        points.extend(inner);
    } else {
        points.extend(inner.rev());
    }
    points.push(to);
    points
        .into_iter()
        .map(|along| {
            let at = point_at(&piece.line, &alongs, along);
            let ahead = point_at(&piece.line, &alongs, (along + 1.0).min(end));
            let behind = point_at(&piece.line, &alongs, (along - 1.0).max(0.0));
            let way = flat_way(behind, ahead);
            (at, DVec3::new(-way.z, 0.0, way.x))
        })
        .collect()
}

/// The track a train keeps to on `piece` going forward (from its first
/// point toward its last) or not: the rightmost the way it goes.
fn keep_right(piece: &RailPiece, forward: bool) -> f64 {
    let pick = piece.middles.iter().copied();
    let picked = if forward {
        pick.fold(f64::MIN, f64::max)
    } else {
        pick.fold(f64::MAX, f64::min)
    };
    if picked.is_finite() { picked } else { 0.0 }
}

/// One railway gone over by a run: which, from where to where along it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    railway: usize,
    from: f64,
    to: f64,
}

/// Whether a railway's end at `a` meets another's at `b`: within [`JOIN`]
/// seen from above and [`JOIN_RISE`] up or down. A line's trains run on
/// from one into the other there, and neither lays a buffer stop
/// ([`crate::rail_crossings::Crossed::joined`]).
pub(crate) fn ends_meet(a: DVec3, b: DVec3) -> bool {
    flat(a, b) <= JOIN && (a.y - b.y).abs() <= JOIN_RISE
}

/// The ends that meet: for each railway's two ends, the others' ends (and
/// which end of them) within [`JOIN`].
fn joins(pieces: &[RailPiece]) -> Vec<[Vec<(usize, usize)>; 2]> {
    let ends: Vec<[(DVec3, DVec3); 2]> = pieces.iter().map(RailPiece::ends).collect();
    let mut joined = vec![[Vec::new(), Vec::new()]; pieces.len()];
    for (a, a_ends) in ends.iter().enumerate() {
        for (ea, &(pa, _)) in a_ends.iter().enumerate() {
            for (b, b_ends) in ends.iter().enumerate() {
                for (eb, &(pb, _)) in b_ends.iter().enumerate() {
                    // A railway meets itself only end to end (a ring).
                    if a == b && ea == eb {
                        continue;
                    }
                    if ends_meet(pa, pb) {
                        joined[a][ea].push((b, eb));
                    }
                }
            }
        }
    }
    joined
}

/// The best run found so far to a stop: its length, the railway end it
/// came into the stop's railway from (none when it stays on one
/// railway), and the end of the stop's railway it came in by.
type Best = (f64, Option<(usize, usize)>, usize);

/// The shortest run from `a` to `b` over the railways, or `None` when
/// nothing joins them. `facing` is the way (along `a`'s railway, forward
/// or not) a train must leave `a`, when it must keep going the way it
/// came.
fn run(
    pieces: &[RailPiece],
    joined: &[[Vec<(usize, usize)>; 2]],
    a: StopOn,
    b: StopOn,
    facing: Option<bool>,
) -> Option<Vec<Span>> {
    let lengths: Vec<f64> = pieces.iter().map(RailPiece::length).collect();
    let ends: Vec<[(DVec3, DVec3); 2]> = pieces.iter().map(RailPiece::ends).collect();
    // The best run found to `b`: its length, and the railway end it came
    // into `b`'s railway from (none when it stays on `a`'s).
    let mut found: Option<Best> = None;
    if a.railway == b.railway {
        let forward = b.along >= a.along;
        if facing.is_none_or(|f| f == forward) {
            found = Some(((b.along - a.along).abs(), None, 0));
        }
    }
    // Dijkstra over (railway, the end a train comes out of it at): the
    // distance run so far, and the railway end before it.
    let n = pieces.len();
    let mut best = vec![[f64::INFINITY; 2]; n];
    let mut came: Vec<[Option<(usize, usize)>; 2]> = vec![[None; 2]; n];
    let mut open: Vec<(f64, usize, usize)> = Vec::new();
    for (end, forward) in [(1usize, true), (0usize, false)] {
        if facing.is_some_and(|f| f != forward) {
            continue;
        }
        let d = if forward {
            lengths[a.railway] - a.along
        } else {
            a.along
        };
        best[a.railway][end] = d;
        open.push((d, a.railway, end));
    }
    while let Some(k) = (0..open.len()).min_by(|&i, &j| open[i].0.total_cmp(&open[j].0)) {
        let (d, railway, end) = open.swap_remove(k);
        if d > best[railway][end] {
            continue;
        }
        if found.is_some_and(|(f, ..)| f <= d) {
            break;
        }
        // The way a train is going as it comes out of this end.
        let out_way = -ends[railway][end].1;
        for &(next, next_end) in &joined[railway][end] {
            let in_way = ends[next][next_end].1;
            if out_way.dot(in_way) < SHARPEST_JOIN.cos() {
                continue;
            }
            if next == b.railway {
                let to_b = if next_end == 0 {
                    b.along
                } else {
                    lengths[next] - b.along
                };
                if found.is_none_or(|(f, ..)| d + to_b < f) {
                    found = Some((d + to_b, Some((railway, end)), next_end));
                }
            }
            let out = 1 - next_end;
            let total = d + lengths[next];
            if total < best[next][out] {
                best[next][out] = total;
                came[next][out] = Some((railway, end));
                open.push((total, next, out));
            }
        }
    }
    let (_, before, into) = found?;
    let Some(mut at) = before else {
        return Some(vec![Span {
            railway: a.railway,
            from: a.along,
            to: b.along,
        }]);
    };
    let mut spans = vec![Span {
        railway: b.railway,
        from: if into == 0 { 0.0 } else { lengths[b.railway] },
        to: b.along,
    }];
    loop {
        let (railway, end) = at;
        let out_at = if end == 1 { lengths[railway] } else { 0.0 };
        match came[railway][end] {
            Some(previous) => {
                spans.push(Span {
                    railway,
                    from: lengths[railway] - out_at,
                    to: out_at,
                });
                at = previous;
            }
            None => {
                spans.push(Span {
                    railway,
                    from: a.along,
                    to: out_at,
                });
                break;
            }
        }
    }
    spans.reverse();
    Some(spans)
}

/// Which doors open at `stop` for a train on the track `offset` units
/// right of its railway's line, going `forward` along it: (left, right)
/// seen the way the train goes.
fn doors(stop: &StopOn, offset: f64, forward: bool) -> (bool, bool) {
    // Seen from the railway's first point.
    let mut left = stop.left;
    let mut right = stop.right;
    if stop.island {
        // The island is on the line's side of the track.
        if offset > 1e-6 {
            left = true;
        } else if offset < -1e-6 {
            right = true;
        }
    } else if left && right {
        // Side platforms both sides of a double track: a train reaches
        // only the one beside its own track; the other is across the
        // other track. The rider walk (2026-12-30) heard "Doors open on
        // both sides" on side platforms.
        if offset > 1e-6 {
            left = false;
        } else if offset < -1e-6 {
            right = false;
        }
    }
    if forward {
        (left, right)
    } else {
        (right, left)
    }
}

/// Whether a run ends going forward along the railway it ends on.
fn arrives_forward(spans: &[Span]) -> bool {
    spans.last().is_some_and(|s| s.to >= s.from)
}

/// The first of `clear`, then every [`CROSSOVER_STEP`] on up to `latest`
/// (units along `span` from its start), where a crossover `length` long
/// would have its tracks level enough across ([`CROSSOVER_TILT`]); none
/// level: where they tilt least (the first of those).
fn level_from(piece: &RailPiece, span: &Span, clear: f64, latest: f64, length: f64) -> f64 {
    if piece.tilts.is_empty() {
        return clear;
    }
    let alongs = piece.alongs();
    let way = if span.to >= span.from { 1.0 } else { -1.0 };
    // The most its tracks tilt across a crossover starting `gone` along.
    let tilt = |gone: f64| {
        let (a, b) = (span.from + way * gone, span.from + way * (gone + length));
        let (lo, hi) = (a.min(b) - CROSSOVER_STEP, a.max(b) + CROSSOVER_STEP);
        alongs
            .iter()
            .zip(&piece.tilts)
            .filter(|&(&at, _)| at >= lo && at <= hi)
            .fold(0.0_f64, |most, (_, tilt)| most.max(tilt.abs()))
    };
    let (mut best, mut least) = (clear, tilt(clear));
    let mut gone = clear;
    while gone <= latest && least > CROSSOVER_TILT {
        let here = tilt(gone);
        if here < least - 1e-9 {
            (best, least) = (gone, here);
        }
        gone += CROSSOVER_STEP;
    }
    best
}

/// One leg through `order` (indices into `stops`), each run after the
/// first keeping on the way the train came, the first leaving `facing`
/// when given; and whether it ends going forward along its last railway,
/// and on which track. `start_track` is the track the train stands on at
/// the leg's start (where the last leg ended), which it crosses over
/// from once clear of the platform.
fn leg(
    pieces: &[RailPiece],
    joined: &[[Vec<(usize, usize)>; 2]],
    stops: &[StopOn],
    order: &[usize],
    facing: Option<bool>,
    start_track: Option<f64>,
) -> Result<(Leg, bool, f64), Gap> {
    let mut runs: Vec<Vec<Span>> = Vec::new();
    let mut facing = facing;
    for pair in order.windows(2) {
        let (a, b) = (stops[pair[0]], stops[pair[1]]);
        let spans = run(pieces, joined, a, b, facing).ok_or(Gap::NotJoined {
            from: pair[0],
            to: pair[1],
        })?;
        facing = Some(arrives_forward(&spans));
        runs.push(spans);
    }
    // A crossover off the track the train stood on starts past the first
    // stop's platform end and is done before the next stop's platforms,
    // so it never weaves through a station: shorter between near ones
    // (2026-12-29 walk: it began 10 m from the platform's middle).
    let clear = CROSSOVER_CLEAR + stops[order[0]].half;
    let crossover = runs.first().map_or(CROSSOVER, |spans| {
        let run: f64 = spans.iter().map(|s| (s.to - s.from).abs()).sum();
        let next = order.get(1).map_or(0.0, |&k| stops[k].half);
        (run - clear - next - CROSSOVER_CLEAR).clamp(CROSSOVER_SHORTEST, CROSSOVER)
    });
    // On from there to where its tracks are level across, if they are
    // before the next stop's platforms (a crossover on a canted curve
    // would cross rails tilted unlike its own).
    let clear = runs
        .first()
        .and_then(|spans| spans.first())
        .map_or(clear, |span| {
            let next = order.get(1).map_or(0.0, |&k| stops[k].half);
            let run: f64 = runs[0].iter().map(|s| (s.to - s.from).abs()).sum();
            let latest =
                (run - next - CROSSOVER_CLEAR).min((span.to - span.from).abs()) - crossover;
            level_from(&pieces[span.railway], span, clear, latest, crossover)
        });
    let mut line: Vec<DVec3> = Vec::new();
    // Where on `line` each stop is (an index into it), with its doors.
    let mut at_stops: Vec<(usize, usize, bool, bool)> = Vec::new();
    let mut gone = 0.0;
    let mut track = 0.0;
    let mut crosses = false;
    for (r, spans) in runs.iter().enumerate() {
        for (k, span) in spans.iter().enumerate() {
            let piece = &pieces[span.railway];
            let forward = span.to >= span.from;
            track = keep_right(piece, forward);
            let first = r == 0 && k == 0;
            if first {
                // The doors of the track it stands on there: a train that
                // turned back stands on the one it came in on, and
                // crosses over after (2026-12-30 walk: it opened them on
                // the other track's side, away from its platform).
                let stood = start_track.unwrap_or(track);
                let (left, right) = doors(&stops[order[0]], stood, forward);
                at_stops.push((order[0], 0, left, right));
            }
            let from_track = if first {
                start_track.unwrap_or(track)
            } else {
                track
            };
            if first {
                crosses = (from_track - track).abs() > 1e-6;
            }
            let mut previous: Option<DVec3> = None;
            for (at, right) in stretch(piece, span.from, span.to) {
                if let Some(p) = previous {
                    gone += flat(p, at);
                }
                previous = Some(at);
                // Crossing over from the track it stood on, past the
                // platform's end.
                let t = ease((gone - clear) / crossover);
                let o = from_track + (track - from_track) * t;
                let point = at + right * o + DVec3::Y * piece.rail_top;
                if line.last().is_none_or(|q| q.distance(point) >= 1e-3) {
                    line.push(point);
                }
            }
        }
        let last = spans.last().expect("a run has a span");
        let (left, right) = doors(&stops[order[r + 1]], track, last.to >= last.from);
        at_stops.push((order[r + 1], line.len() - 1, left, right));
    }
    let alongs = alongs_of(&line);
    let stops = at_stops
        .into_iter()
        .map(|(stop, index, left_doors, right_doors)| RouteStop {
            along: alongs[index],
            stop,
            left_doors,
            right_doors,
        })
        .collect();
    let forward = runs.last().is_none_or(|spans| arrives_forward(spans));
    let length = alongs.last().copied().unwrap_or(0.0);
    let crossovers = if crosses {
        vec![(clear.min(length), (clear + crossover).min(length))]
    } else {
        Vec::new()
    };
    // On the railway it leaves the first stop along, where the whole of
    // it is on that one.
    let rail_crossovers = match runs.first().and_then(|spans| spans.first()) {
        Some(span) if crosses && (span.to - span.from).abs() >= clear + crossover => {
            let way = if span.to >= span.from { 1.0 } else { -1.0 };
            vec![(
                span.railway,
                Crossover {
                    start: span.from + way * clear,
                    end: span.from + way * (clear + crossover),
                    from: start_track.unwrap_or(0.0),
                    to: keep_right(&pieces[span.railway], way > 0.0),
                },
            )]
        }
        _ => Vec::new(),
    };
    Ok((
        Leg {
            line,
            alongs,
            stops,
            turns: Vec::new(),
            crossovers,
            rail_crossovers,
            level_crossings: Vec::new(),
        },
        forward,
        track,
    ))
}

/// The route of a line through `stops` in order over `pieces`, turning
/// back at each end or, `looped`, going on from the last stop round to
/// the first.
pub fn build(pieces: &[RailPiece], stops: &[StopOn], looped: bool) -> Result<Route, Gap> {
    if stops.len() < 2 {
        return Err(Gap::TooFewStops);
    }
    let joined = joins(pieces);
    let single_track = stops.iter().all(|s| pieces[s.railway].middles.len() <= 1);
    let order: Vec<usize> = (0..stops.len()).collect();
    if looped {
        let mut round = order.clone();
        round.push(0);
        let (leg, ..) = leg(pieces, &joined, stops, &round, None, None)?;
        let mut leg = leg;
        // The last stop is the first again: the train goes straight on.
        leg.stops.pop();
        return Ok(Route {
            legs: vec![leg],
            looped: true,
            single_track,
        });
    }
    let (_, arrives_forward, out_track) = leg(pieces, &joined, stops, &order, None, None)?;
    let back_order: Vec<usize> = order.iter().rev().copied().collect();
    let (back, _, back_track) = leg(
        pieces,
        &joined,
        stops,
        &back_order,
        Some(!arrives_forward),
        Some(out_track),
    )?;
    // The out leg leaves from the track the back leg came in on.
    let (out, ..) = leg(pieces, &joined, stops, &order, None, Some(back_track))?;
    Ok(Route {
        legs: vec![out, back],
        looped: false,
        single_track,
    })
}
