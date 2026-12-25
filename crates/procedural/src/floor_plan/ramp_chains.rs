//! Ramps that join up (world building; Paul 2026-12-25: "continue a
//! ramp with landings", as the road tool continues a road).
//!
//! A PlanRamp whose `Start` is where another's `End` is carries on from
//! it: its foot is that one's top (its own `Base` is left alone), and the
//! two share a level landing round the point where they meet. The landing
//! is at least `LandingLength` long each way it's walked, as a building
//! code asks of a turn (60 by 60 inches), and reaches past the point far
//! enough to fill the corner (a mitre; square past a right angle). A short
//! piece between two turns, too short to climb, is all landing: a
//! switchback's turn.
//!
//! The railings follow the whole run's sides, one path a side through
//! every stretch and landing, open only at its foot and its top. Where
//! two runs lie side by side, the rail between them is the higher run's
//! alone: one shared middle, not two.

use super::railings::{POST, Rails};
use super::*;

/// Units a railing's line keeps in from a ramp's edges and from the ends
/// of its run: half a post and its base trim, so each post stands wholly
/// on the ramp (the railings thread's `railings::INSET`).
const RAIL_INSET: f32 = 0.25;

/// What a ramp is in its run: how high its foot is, what it climbs, and
/// its stretches, landings it shares with the ramps on either side
/// included.
#[derive(Clone, Debug, PartialEq)]
pub struct RampPiece {
    /// Its place in the plan's ramps.
    pub index: usize,
    /// The ramp it carries on from, and the one that carries on from it
    /// (places in the plan's ramps).
    pub before: Option<usize>,
    pub after: Option<usize>,
    /// How high on the plan its foot is, and how much it climbs.
    pub foot: f32,
    pub climb: f32,
    /// Units the shared landings reach past its Start and its End.
    pub past_start: f32,
    pub past_end: f32,
    /// Its stretches, from its foot (`low` and `high` above `foot`); the
    /// shared landings' run from before its Start and on past its End.
    pub stretches: Vec<Stretch>,
    /// How many ramps back its run begins.
    pub depth: usize,
}

impl RampPiece {
    /// How high its top is on the plan.
    pub fn top(&self) -> f32 {
        self.foot + self.climb
    }

    /// What it covers on the plan, its shared landings' reach included,
    /// anticlockwise.
    pub fn outline(&self, ramp: &Ramp) -> Vec<Vec2> {
        let d = ramp.direction();
        let side = d.perp() * ramp.width / 2.0;
        let (a, b) = (
            ramp.start - d * self.past_start,
            ramp.end + d * self.past_end,
        );
        let mut corners = vec![a - side, b - side, b + side, a + side];
        if area(&corners) < 0.0 {
            corners.reverse();
        }
        corners
    }
}

/// The angle between the ways along `a` and `b`, 0 to pi.
fn turn_angle(a: Vec2, b: Vec2) -> f32 {
    a.dot(b).clamp(-1.0, 1.0).acos()
}

/// Units each ramp keeps level by a joint turning `angle`, and how far
/// their landing reaches past the point: half a landing each straight on,
/// a whole landing's walk each way at a right angle or more.
fn joint(angle: f32, width: f32, landing: f32) -> (f32, f32) {
    let past = (width / 2.0 * (angle / 2.0).tan()).clamp(0.0, width / 2.0);
    let turned = (angle / std::f32::consts::FRAC_PI_2).min(1.0);
    let level = landing / 2.0 * (1.0 - turned) + (landing - past).max(landing / 2.0) * turned;
    (level.max(past), past)
}

/// Each of `ramps`' place in its run, in the same order.
pub fn ramp_pieces(ramps: &[Ramp]) -> Vec<RampPiece> {
    let n = ramps.len();
    // Which ramp each carries on from: the first whose End is its Start,
    // never round in a loop.
    let mut before: Vec<Option<usize>> = vec![None; n];
    for j in 0..n {
        for i in 0..n {
            if i == j || ramps[i].end.distance(ramps[j].start) > JOIN {
                continue;
            }
            let mut back = Some(i);
            let mut looped = false;
            for _ in 0..n {
                match back {
                    Some(k) if k == j => {
                        looped = true;
                        break;
                    }
                    Some(k) => back = before[k],
                    None => break,
                }
            }
            if !looped {
                before[j] = Some(i);
                break;
            }
        }
    }
    let after: Vec<Option<usize>> = (0..n)
        .map(|i| (0..n).find(|&j| before[j] == Some(i)))
        .collect();
    // Worked out from each run's foot on.
    let mut pieces: Vec<Option<RampPiece>> = vec![None; n];
    let mut order: Vec<usize> = (0..n).filter(|&i| before[i].is_none()).collect();
    let mut k = 0;
    while k < order.len() {
        let i = order[k];
        k += 1;
        order.extend((0..n).filter(|&j| before[j] == Some(i)));
        let ramp = &ramps[i];
        let length = ramp.length();
        let d = ramp.direction();
        let shared = |other: usize, other_d: Vec2| {
            let o = &ramps[other];
            joint(
                turn_angle(d, other_d),
                ramp.width.max(o.width),
                ramp.landing.max(o.landing),
            )
        };
        let (start_level, past_start) =
            before[i].map_or((0.0, 0.0), |b| shared(b, ramps[b].direction()));
        let (end_level, past_end) =
            after[i].map_or((0.0, 0.0), |a| shared(a, ramps[a].direction()));
        let (foot, depth) = match before[i].and_then(|b| pieces[b].as_ref()) {
            Some(b) => (b.top(), b.depth + 1),
            None => (ramp.base, 0),
        };
        let (from, to) = (start_level, length - end_level);
        let climb = if to - from > 0.1 {
            ramp.rise.min(ramp.fits(to - from)).max(0.0)
        } else {
            0.0
        };
        let mut stretches = Vec::new();
        let joined = before[i].is_some() || after[i].is_some();
        if climb >= 0.01 {
            if before[i].is_some() {
                stretches.push(Stretch {
                    from: -past_start,
                    to: from,
                    low: 0.0,
                    high: 0.0,
                });
            }
            stretches.extend(ramp.stretches_along((from, to), climb));
            if after[i].is_some() {
                stretches.push(Stretch {
                    from: to,
                    to: length + past_end,
                    low: climb,
                    high: climb,
                });
            }
        } else if joined && length > 0.01 {
            // Too short to climb, or asked to climb nothing: all landing.
            stretches.push(Stretch {
                from: -past_start,
                to: length + past_end,
                low: 0.0,
                high: 0.0,
            });
        }
        pieces[i] = Some(RampPiece {
            index: i,
            before: before[i],
            after: after[i],
            foot,
            climb: if stretches.is_empty() { 0.0 } else { climb },
            past_start,
            past_end,
            stretches,
            depth,
        });
    }
    pieces
        .into_iter()
        .enumerate()
        .map(|(i, piece)| {
            piece.unwrap_or(RampPiece {
                index: i,
                before: None,
                after: None,
                foot: ramps[i].base,
                climb: 0.0,
                past_start: 0.0,
                past_end: 0.0,
                stretches: Vec::new(),
                depth: 0,
            })
        })
        .collect()
}

/// The ramps of the run `index` is in, from its foot to its top (places
/// in the plan's ramps).
pub fn ramp_run(pieces: &[RampPiece], index: usize) -> Vec<usize> {
    let mut head = index;
    for _ in 0..pieces.len() {
        match pieces[head].before {
            Some(b) => head = b,
            None => break,
        }
    }
    let mut run = vec![head];
    for _ in 0..pieces.len() {
        match pieces[*run.last().unwrap_or(&head)].after {
            Some(a) if !run.contains(&a) => run.push(a),
            _ => break,
        }
    }
    run
}

/// The ramps whose railings `index` stands: those of a run it's the foot
/// of (or a branch off another run it starts).
pub(super) fn railed_run(pieces: &[RampPiece], index: usize) -> Option<Vec<usize>> {
    let piece = &pieces[index];
    if let Some(b) = piece.before
        && pieces[b].after == Some(index)
    {
        return None;
    }
    let mut run = vec![index];
    for _ in 0..pieces.len() {
        match pieces[*run.last()?].after {
            Some(a) if !run.contains(&a) => run.push(a),
            _ => break,
        }
    }
    Some(run)
}

/// Where the rail along `left` side (seen walking up) meets the turn from
/// `a` onto `b`, `inset` in from each one's edge, at `floor`: one point,
/// or two where the corner's cut.
fn corner(a: (&Ramp, &RampPiece), b: (&Ramp, &RampPiece), left: bool, floor: f32) -> Vec<Vec3> {
    let (ramp_a, piece_a) = a;
    let (ramp_b, _) = b;
    let at = ramp_a.end;
    let (da, db) = (ramp_a.direction(), ramp_b.direction());
    let off = |ramp: &Ramp, d: Vec2| {
        let toward = if left { -d.perp() } else { d.perp() };
        toward * (ramp.width / 2.0 - RAIL_INSET)
    };
    let (off_a, off_b) = (off(ramp_a, da), off(ramp_b, db));
    let lift = |p: Vec2| Vec3::new(p.x, floor, p.y);
    let past = piece_a.past_end;
    let level = piece_a
        .stretches
        .last()
        .map_or(0.0, |s| ramp_a.length() - s.from);
    let cross = da.perp_dot(db);
    if cross.abs() < 1e-3 {
        if da.dot(db) > 0.0 {
            return vec![lift(at + off_a)];
        }
        // Straight back the way it came: round the end.
        return vec![lift(at + da * past + off_a), lift(at + da * past + off_b)];
    }
    let s = (off_b - off_a).perp_dot(db) / cross;
    if s > past + 1e-3 {
        vec![lift(at + da * past + off_a), lift(at - db * past + off_b)]
    } else if s < -level {
        vec![lift(at - da * level + off_a), lift(at + db * level + off_b)]
    } else {
        vec![lift(at + off_a + da * s)]
    }
}

/// How high `piece`'s floor is `t` units along its line, over its foot.
fn height_at(piece: &RampPiece, t: f32) -> f32 {
    piece
        .stretches
        .iter()
        .find(|s| t >= s.from - 1e-4 && t <= s.to + 1e-4)
        .map_or(0.0, |s| {
            let k = ((t - s.from) / (s.to - s.from).max(1e-4)).clamp(0.0, 1.0);
            s.low + (s.high - s.low) * k
        })
}

/// The railing paths along a run's sides: each point on the plan with
/// the floor's height under it in Y, a path ending where the run's ends
/// or a ramp without a railing on that side leave a gap.
pub fn side_paths(ramps: &[Ramp], pieces: &[RampPiece], run: &[usize]) -> Vec<Vec<Vec3>> {
    let mut paths = Vec::new();
    for left in [true, false] {
        let mut path: Vec<Vec3> = Vec::new();
        for (k, &i) in run.iter().enumerate() {
            let (ramp, piece) = (&ramps[i], &pieces[i]);
            if !ramp.railing.has(left) || piece.stretches.is_empty() {
                paths.push(std::mem::take(&mut path));
                continue;
            }
            let d = ramp.direction();
            let toward = if left { -d.perp() } else { d.perp() };
            let off = toward * (ramp.width / 2.0 - RAIL_INSET);
            let at = |t: f32, up: f32| {
                let p = ramp.start + d * t + off;
                Vec3::new(p.x, piece.foot + up, p.y)
            };
            let joined_before = k > 0;
            let joined_after = k + 1 < run.len();
            if path.is_empty() {
                if joined_before {
                    let b = run[k - 1];
                    path.extend(corner(
                        (&ramps[b], &pieces[b]),
                        (ramp, piece),
                        left,
                        piece.foot,
                    ));
                } else {
                    path.push(at(RAIL_INSET, height_at(piece, RAIL_INSET)));
                }
            }
            let count = piece.stretches.len();
            for (n, s) in piece.stretches.iter().enumerate() {
                if n + 1 == count && joined_after {
                    break;
                }
                if n + 1 == count {
                    // The run's top, pulled in.
                    let end = s.to - RAIL_INSET;
                    path.push(at(end, height_at(piece, end)));
                } else {
                    path.push(at(s.to, s.high));
                }
            }
            if joined_after {
                let a = run[k + 1];
                path.extend(corner(
                    (ramp, piece),
                    (&ramps[a], &pieces[a]),
                    left,
                    piece.top(),
                ));
            }
        }
        paths.push(path);
    }
    paths
        .into_iter()
        .map(|mut path| {
            path.dedup_by(|b, a| a.distance(*b) < 0.02);
            path
        })
        .filter(|path| path.len() >= 2)
        .collect()
}

/// How close (units, across) two rails along one line have to be to be
/// one shared rail: side by side runs' rails are a post apart.
const SHARED: f32 = POST * 1.5;

/// `paths` with the stretches of rail that run along another, higher
/// one taken out (runs side by side share the higher run's rail).
pub fn share_rails(paths: &[Vec<Vec3>]) -> Vec<Vec<Vec3>> {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    // Every stretch of every path: (path, a, b).
    let segments: Vec<(usize, Vec3, Vec3)> = paths
        .iter()
        .enumerate()
        .flat_map(|(n, path)| path.windows(2).map(move |w| (n, w[0], w[1])))
        .collect();
    // Where along `a`-`b` another stretch lies along it, if it does:
    // the spans (0 to 1) it covers.
    let along = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| -> Option<(f32, f32)> {
        let (a, b, c, d) = (flat(a), flat(b), flat(c), flat(d));
        let line = b - a;
        let length = line.length();
        let other = d - c;
        if length < 0.05 || other.length() < 0.05 {
            return None;
        }
        let dir = line / length;
        if dir.perp_dot(other.normalize()).abs() > 0.05 {
            return None;
        }
        if dir.perp_dot(c - a).abs() > SHARED || dir.perp_dot(d - a).abs() > SHARED {
            return None;
        }
        let (t0, t1) = ((c - a).dot(dir) / length, (d - a).dot(dir) / length);
        let (lo, hi) = (t0.min(t1).max(0.0), t0.max(t1).min(1.0));
        (hi - lo > 0.02).then_some((lo, hi))
    };
    let mut kept: Vec<Vec<Vec3>> = Vec::new();
    // Which of `segments` is being looked at.
    let mut mine = 0;
    for (path_index, path) in paths.iter().enumerate() {
        let mut current: Vec<Vec3> = Vec::new();
        for w in path.windows(2) {
            let (a, b) = (w[0], w[1]);
            mine += 1;
            let mine = mine - 1;
            // Cut where other stretches along it begin and end.
            let mut cuts = vec![0.0, 1.0];
            for &(other_path, c, d) in &segments {
                if (c, d) == (a, b) && other_path == path_index {
                    continue;
                }
                if let Some((lo, hi)) = along(a, b, c, d) {
                    cuts.extend([lo, hi]);
                }
            }
            cuts.sort_by(f32::total_cmp);
            cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-3);
            for span in cuts.windows(2) {
                let (p, q) = (a.lerp(b, span[0]), a.lerp(b, span[1]));
                let middle = p.lerp(q, 0.5);
                // Taken out where a higher rail runs along it (the later
                // one's where they're as high: round a shared landing,
                // the run going on).
                let under = segments.iter().enumerate().any(|(k, &(_, c, d))| {
                    if k == mine {
                        return false;
                    }
                    let Some((lo, hi)) = along(p, q, c, d) else {
                        return false;
                    };
                    if hi - lo < 0.5 {
                        return false;
                    }
                    let line = flat(d) - flat(c);
                    let t = ((flat(middle) - flat(c)).dot(line) / line.length_squared())
                        .clamp(0.0, 1.0);
                    let there = c.lerp(d, t).y;
                    there > middle.y + 0.01 || ((there - middle.y).abs() <= 0.01 && k > mine)
                });
                if under {
                    if current.len() >= 2 {
                        kept.push(std::mem::take(&mut current));
                    }
                    current.clear();
                    continue;
                }
                if current.last().is_none_or(|last| last.distance(p) > 0.02) {
                    if current.len() >= 2 {
                        kept.push(std::mem::take(&mut current));
                    }
                    current = vec![p];
                }
                current.push(q);
            }
        }
        if current.len() >= 2 {
            kept.push(current);
        }
    }
    // A stub left where a rail was taken out (the bit across a
    // switchback's turn to the shared rail) would stand two posts side by
    // side: it starts at the next post instead.
    for path in &mut kept {
        let flat = |p: Vec3| Vec2::new(p.x, p.z);
        while path.len() > 2 && flat(path[0]).distance(flat(path[1])) < STUB {
            path.remove(0);
        }
        while path.len() > 2
            && flat(path[path.len() - 1]).distance(flat(path[path.len() - 2])) < STUB
        {
            path.pop();
        }
    }
    kept
}

/// The shortest stretch at a rail's end worth a post of its own.
const STUB: f32 = POST * 2.5;

/// The most units between a long railing's posts.
const POST_SPACING: f32 = 7.0;

/// A railing along `path` (points on the plan, the floor under them in
/// Y): a post at each end and where it turns on the plan, and on long
/// straight stretches, none where only the slope changes.
pub(super) fn edge_railing(rails: &mut Rails, path: &[Vec3]) {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    for w in path.windows(2) {
        rails.sloped(flat(w[0]), flat(w[1]), (w[0].y, w[1].y));
    }
    // Where it turns on the plan, its ends included.
    let turns: Vec<usize> = (0..path.len())
        .filter(|&n| {
            n == 0
                || n + 1 == path.len()
                || (flat(path[n]) - flat(path[n - 1]))
                    .normalize_or_zero()
                    .dot((flat(path[n + 1]) - flat(path[n])).normalize_or_zero())
                    < 0.985
        })
        .collect();
    for pair in turns.windows(2) {
        let (first, last) = (pair[0], pair[1]);
        rails.post(flat(path[first]), path[first].y);
        // Evenly between, on a long straight run.
        let lengths: Vec<f32> = (first..last)
            .map(|n| flat(path[n]).distance(flat(path[n + 1])))
            .collect();
        let total: f32 = lengths.iter().sum();
        let gaps = (total / POST_SPACING).ceil().max(1.0) as usize;
        for k in 1..gaps {
            let mut at = total * k as f32 / gaps as f32;
            for (n, &length) in lengths.iter().enumerate() {
                if at <= length && length > 0.0 {
                    let p = path[first + n].lerp(path[first + n + 1], at / length);
                    rails.post(flat(p), p.y);
                    break;
                }
                at -= length;
            }
        }
    }
    if let Some(&end) = path.last() {
        rails.post(flat(end), end.y);
    }
}

/// A ramp about to be drawn on a plan: what it's asked to climb, what it
/// climbs, and how high its whole run climbs with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub rise: f32,
    pub climb: f32,
    /// Units along for each unit up on its sloped stretches.
    pub along: f32,
    /// What its whole run climbs, it included.
    pub total: f32,
}

/// A new ramp from `start` to `end` on `plan`, standing on `base` unless
/// it carries on from one ending at `start` (then shaped as that one is),
/// its `Rise` set to climb as much as fits at its slope, but no higher
/// than the plan's floor when it climbs up from below it: it stops level
/// with the floor (and a door in the walls). `id` stands in for the new
/// ramp's (any id not one of the plan's ramps).
pub fn draw_on(plan: &Plan, id: InstanceId, start: Vec2, end: Vec2, base: f32) -> Drawn {
    let mut ramps = plan.ramps.clone();
    let mut new = ramps
        .iter()
        .find(|r| r.end.distance(start) <= JOIN)
        .cloned()
        .unwrap_or_else(|| Ramp::standard(id));
    new.id = id;
    new.start = start;
    new.end = end;
    new.base = base;
    new.rise = f32::MAX;
    ramps.push(new);
    let last = ramps.len() - 1;
    let pieces = ramp_pieces(&ramps);
    let piece = &pieces[last];
    let rise = if piece.foot < -0.01 {
        piece.climb.min(-piece.foot)
    } else {
        piece.climb
    };
    ramps[last].rise = rise;
    let pieces = ramp_pieces(&ramps);
    let piece = &pieces[last];
    let run = ramp_run(&pieces, last);
    let total = piece.top() - pieces[run[0]].foot;
    let sloped: f32 = piece
        .stretches
        .iter()
        .filter(|s| s.high > s.low)
        .map(|s| s.to - s.from)
        .sum();
    Drawn {
        rise,
        climb: piece.climb,
        along: if piece.climb > 0.0 {
            sloped / piece.climb
        } else {
            0.0
        },
        total,
    }
}
