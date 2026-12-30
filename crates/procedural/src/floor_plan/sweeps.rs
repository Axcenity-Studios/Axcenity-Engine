//! Floor plan pieces swept along a path with the sketch modelling's
//! profile kernel (`mesh_edit::profile::sweep`): handrails, and later the
//! mouldings and roof edge trims. One profile carried along a whole run
//! makes one solid, mitred where the run turns, so its joints don't show;
//! a rail is cut into pieces straight on the plan ([`straight_pieces`]),
//! mitred where they meet, so each collides as the rail it is.

use std::sync::Arc;

use axcenity_mesh_edit::profile::{self, Joins, Moulding, Sweep};
use glam::{DVec2, DVec3};

use super::*;
use crate::building::Swept;

/// Two path points closer than this are one.
const SAME: f32 = 0.01;

/// The profile of `moulding`, as [`swept`] takes it.
pub(super) fn profile_of(moulding: Moulding) -> Vec<DVec2> {
    profile::outline(&moulding.shape())
}

/// The convex hull of a profile's points, anticlockwise: a profile filled
/// in (a gutter's end cap is its hull, swept a little way).
pub(super) fn hull(outline: &[DVec2]) -> Vec<DVec2> {
    let mut points = outline.to_vec();
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if points.len() < 3 {
        return points;
    }
    let turns_left = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o) > 1e-12;
    // Andrew's monotone chain: the lower side left to right, then the
    // upper side back.
    let mut out: Vec<DVec2> = Vec::new();
    for pass in [false, true] {
        let start = out.len();
        let ordered: Box<dyn Iterator<Item = &DVec2>> = if pass {
            Box::new(points.iter().rev())
        } else {
            Box::new(points.iter())
        };
        for &p in ordered {
            while out.len() >= start + 2 && !turns_left(out[out.len() - 2], out[out.len() - 1], p) {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

/// An open path's sweep, mitred at its turns, the profile's Y up as near
/// as it can be.
pub(super) fn open() -> Sweep {
    Sweep {
        joins: Joins::Mitre,
        ..Sweep::default()
    }
}

/// `outline` (a profile, see `profile::sweep`) swept along `path` (on the
/// plan, its heights in Y) as `how` says, drawn as `look` says, as a
/// block named `name`. None when `look` isn't a plain part or the path
/// can't be swept.
pub(super) fn swept(
    name: &'static str,
    outline: &[DVec2],
    path: &[Vec3],
    how: &Sweep,
    look: &Look,
) -> Option<Block> {
    let Look::Part { variant, .. } = look else {
        return None;
    };
    let points: Vec<DVec3> = path.iter().map(|p| p.as_dvec3()).collect();
    let mut body = profile::sweep(outline, &points, how).ok()?;
    // A material file's grain runs up its maps; the sweep lays its maps
    // across the profile, so turn them to run along the path, along the
    // moulding or rail (a turn, not a flip, so the normal map stays
    // right-handed). Only here: a finish's relief, a roof's covering, a
    // column or a shaped opening lays its maps as the skin's already.
    if variant.is_some() {
        for uv in &mut body.uvs {
            *uv = [uv[1], -uv[0]];
        }
    }
    block_of(name, body, path, how.closed, look)
}

/// A block drawing `body` (made in place, its maps laid as it wants them)
/// as `look` says, `path` what it runs along (for its length), named
/// `name`. None when `look` isn't a plain part or `body` is empty.
pub(super) fn block_of(
    name: &'static str,
    mut body: profile::Body,
    path: &[Vec3],
    closed: bool,
    look: &Look,
) -> Option<Block> {
    let Look::Part {
        material,
        color,
        variant,
        ..
    } = look
    else {
        return None;
    };
    // Round its box's centre, as a MeshPart's model is.
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    if low.x > high.x {
        return None;
    }
    let center = (low + high) / 2.0;
    let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - center).into();
    body.positions.iter_mut().for_each(around);
    body.pieces.iter_mut().flatten().for_each(around);
    Some(Block {
        name,
        center,
        rotation: Quat::IDENTITY,
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: path.iter().map(|&p| p - center).collect(),
            closed,
            material: *material,
            color: *color,
            variant: variant.clone(),
            transparency: 0.0,
            wire: None,
            dull: false,
        })),
    })
}

/// `lines` (each from a point to a point) joined into runs where they
/// meet end to end: each run its points in order, and whether it closes
/// round to its start. Where three or more lines meet, runs end.
pub(super) fn runs(lines: &[(Vec3, Vec3)]) -> Vec<(Vec<Vec3>, bool)> {
    // The distinct points, and the lines at each.
    let mut points: Vec<Vec3> = Vec::new();
    let index =
        |p: Vec3, points: &mut Vec<Vec3>| match points.iter().position(|q| q.distance(p) < SAME) {
            Some(i) => i,
            None => {
                points.push(p);
                points.len() - 1
            }
        };
    let ends: Vec<(usize, usize)> = lines
        .iter()
        .map(|&(a, b)| (index(a, &mut points), index(b, &mut points)))
        .filter(|(a, b)| a != b)
        .collect();
    let degree = |i: usize| {
        ends.iter()
            .map(|&(a, b)| (a == i) as usize + (b == i) as usize)
            .sum::<usize>()
    };
    let mut used = vec![false; ends.len()];
    let mut out = Vec::new();
    // From `start` along unused lines, on through each point that has
    // just two.
    let walk = |start: usize, used: &mut Vec<bool>| {
        let mut run = vec![start];
        let mut at = start;
        loop {
            let next = (0..ends.len()).find(|&k| !used[k] && (ends[k].0 == at || ends[k].1 == at));
            let Some(k) = next else { break };
            used[k] = true;
            at = if ends[k].0 == at {
                ends[k].1
            } else {
                ends[k].0
            };
            run.push(at);
            if at == start || degree(at) != 2 {
                break;
            }
        }
        run
    };
    // Open runs start where a run ends (a point without two lines).
    for start in 0..points.len() {
        while degree(start) != 2
            && (0..ends.len()).any(|k| !used[k] && (ends[k].0 == start || ends[k].1 == start))
        {
            let run = walk(start, &mut used);
            out.push((run.iter().map(|&i| points[i]).collect(), false));
        }
    }
    // What's left goes round in loops.
    while let Some(k) = used.iter().position(|u| !u) {
        let run = walk(ends[k].0, &mut used);
        let closed = run.len() > 3 && run.first() == run.last();
        let mut run: Vec<Vec3> = run.iter().map(|&i| points[i]).collect();
        if closed {
            run.pop();
        }
        out.push((run, closed));
    }
    out
}

/// How far, on the plan, a piece of a swept rail may stray from the
/// straight line between its ends. A swept piece collides as its model's
/// hull, so a rail swept round a corner in one piece collided as a box
/// over everything inside the corner (people stood on a porch's bottom
/// rail); kept this straight, its hull is the rail.
pub(super) const STRAY: f32 = 0.1;

/// `path` (round to its start if `closed`) cut where it turns into
/// pieces each nearly straight on the plan (no point more than [`STRAY`]
/// off the line between its ends; a bend only up or down doesn't count),
/// each with its sweep: `how`, open, its ends cut on the mitre planes
/// where it meets its neighbours, so the pieces meet as the whole run's
/// sweep would, and square at the path's own ends.
pub(super) fn straight_pieces(path: &[Vec3], closed: bool, how: &Sweep) -> Vec<(Vec<Vec3>, Sweep)> {
    let mut points = path.to_vec();
    if closed && let Some(&first) = path.first() {
        points.push(first);
    }
    let n = points.len();
    if n < 3 {
        return vec![(
            points,
            Sweep {
                closed: false,
                ..*how
            },
        )];
    }
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let straight = |from: usize, to: usize| {
        let (a, b) = (flat(points[from]), flat(points[to]));
        let along = (b - a).normalize_or_zero();
        points[from..=to].iter().all(|&p| {
            let off = flat(p) - a;
            (off - along * off.dot(along)).length() <= STRAY
        })
    };
    let mut cuts = vec![0];
    let mut from = 0;
    while from < n - 1 {
        let mut to = from + 1;
        while to + 1 < n && straight(from, to + 1) {
            to += 1;
        }
        cuts.push(to);
        from = to;
    }
    if cuts.len() == 2 && !closed {
        return vec![(points, *how)];
    }
    let direction = |k: usize| (points[k + 1] - points[k]).as_dvec3().normalize_or_zero();
    // The mitre plane at point `k` of `points`, square to the way the run
    // goes on through it; or, at an open path's end, square to its stretch.
    let plane = |k: usize| -> DVec3 {
        match k {
            0 if closed => direction(n - 2) + direction(0),
            0 => direction(0),
            k if k == n - 1 && closed => direction(n - 2) + direction(0),
            k if k == n - 1 => direction(n - 2),
            k => direction(k - 1) + direction(k),
        }
    };
    cuts.windows(2)
        .map(|w| {
            let piece = points[w[0]..=w[1]].to_vec();
            let sweep = Sweep {
                closed: false,
                ends: Some([plane(w[0]), plane(w[1])]),
                ..*how
            };
            (piece, sweep)
        })
        .collect()
}
