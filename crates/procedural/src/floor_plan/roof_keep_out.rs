//! Where a roof keeps out of what comes up through it: a chimney's stack
//! (`chimneys.rs`). Its slabs are cut round the stack, as round a
//! skylight's hole, and its eaves (the fascia, drip edge, gutters, soffit
//! and rafter tails) stop short at the stack's sides instead of running
//! on through the brick and out the other side.

use crate::building::{area, shrink};

use super::*;

/// How far the cuts are inside the stack's faces, so the cut ends of the
/// slabs and eaves are hidden in it rather than in one plane with its
/// faces (flicker) or a slot of daylight short of them.
const INTO: f32 = 0.02;

/// A run of eaves shorter than this between a stack and a corner or
/// another stack is left out.
const SHORTEST: f32 = 0.3;

/// The stacks of `plan`'s chimneys on the plan, anticlockwise, each a
/// hair inside its faces: what its roofs keep out of.
pub(super) fn keep_outs(plan: &Plan) -> Vec<Vec<Vec2>> {
    if plan.chimneys.is_empty() {
        return Vec::new();
    }
    let layout = Layout::of(plan);
    plan.chimneys
        .iter()
        .filter_map(|chimney| chimney_footprint(plan, &layout, chimney))
        .map(|(corners, _)| {
            let mut corners = corners.to_vec();
            if area(&corners) < 0.0 {
                corners.reverse();
            }
            shrink(&corners, INTO)
        })
        .filter(|corners| area(corners) > 1e-4)
        .collect()
}

/// Where along the segment from `a` to `b` (0 to 1) it's inside the
/// convex `hole` (anticlockwise), if anywhere.
fn clip(a: Vec2, b: Vec2, hole: &[Vec2]) -> Option<(f32, f32)> {
    let d = b - a;
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    let n = hole.len();
    for i in 0..n {
        let (p, q) = (hole[i], hole[(i + 1) % n]);
        // Anticlockwise, the inside is on each edge's left.
        let inward = (q - p).perp();
        let (at, way) = ((a - p).dot(inward), d.dot(inward));
        if way.abs() < 1e-9 {
            if at < 0.0 {
                return None;
            }
        } else if way > 0.0 {
            from = from.max(-at / way);
        } else {
            to = to.min(-at / way);
        }
    }
    (to - from > 1e-4).then_some((from, to))
}

/// Whether the segment from `a` to `b` passes through any of `holes`.
pub(super) fn crosses(a: Vec2, b: Vec2, holes: &[Vec<Vec2>]) -> bool {
    holes.iter().any(|hole| clip(a, b, hole).is_some())
}

/// The slab top `corners` pushed onto `tops`, cut round each of `holes`
/// it overlaps on the plan, each piece in the same plane and wound the
/// same way.
pub(super) fn cut_round(tops: &mut Vec<[Vec3; 3]>, corners: [Vec3; 3], holes: &[Vec<Vec2>]) {
    let flat = corners.map(|p| Vec2::new(p.x, p.z));
    let [a, b, c] = flat;
    let twice = (b - a).perp_dot(c - a);
    if holes.is_empty() || twice.abs() < 1e-6 {
        tops.push(corners);
        return;
    }
    let turned = twice < 0.0;
    let mut piece = flat.to_vec();
    if turned {
        piece.reverse();
    }
    let mut pieces = vec![piece];
    for hole in holes {
        pieces = pieces
            .into_iter()
            .flat_map(|piece| super::stairs::subtract(piece, hole))
            .collect();
    }
    let kept: f32 = pieces.iter().map(|piece| area(piece)).sum();
    if (kept - twice.abs()).abs() < 1e-4 {
        tops.push(corners);
        return;
    }
    // The height of the triangle's plane over a point on the plan.
    let height = |p: Vec2| {
        let u = (p - a).perp_dot(c - a) / twice;
        let v = (b - a).perp_dot(p - a) / twice;
        corners[0].y + u * (corners[1].y - corners[0].y) + v * (corners[2].y - corners[0].y)
    };
    let lift = |p: Vec2| Vec3::new(p.x, height(p), p.y);
    for piece in pieces {
        for i in 1..piece.len().saturating_sub(1) {
            let (p, q, r) = (piece[0], piece[i], piece[i + 1]);
            if (q - p).perp_dot(r - p).abs() < 1e-4 {
                continue;
            }
            tops.push(if turned {
                [lift(p), lift(r), lift(q)]
            } else {
                [lift(p), lift(q), lift(r)]
            });
        }
    }
}

/// A run of eaves `points` (round to the start if `closed`) cut where it
/// passes through any of `holes`: each piece left, open, with whether it
/// stops at a hole at its start and at its end. Unchanged, as one piece
/// with no stops, where it passes through none.
pub(super) fn split(
    points: &[Vec2],
    closed: bool,
    holes: &[Vec<Vec2>],
) -> Vec<(Vec<Vec2>, [bool; 2])> {
    let n = points.len();
    let stretches = if closed { n } else { n.saturating_sub(1) };
    let inside = |a: Vec2, b: Vec2| -> Vec<(f32, f32)> {
        let mut spans: Vec<(f32, f32)> = holes.iter().filter_map(|hole| clip(a, b, hole)).collect();
        spans.sort_by(|x, y| x.0.total_cmp(&y.0));
        spans
    };
    let first = (0..stretches).find_map(|k| {
        let (a, b) = (points[k], points[(k + 1) % n]);
        inside(a, b).first().map(|&(_, to)| (k, a.lerp(b, to)))
    });
    let Some((k, from)) = first else {
        return vec![(points.to_vec(), [false; 2])];
    };
    // Round a closed run: from the end of its first cut all the way round
    // to that point again, so every piece is open.
    let line: Vec<Vec2> = if closed {
        std::iter::once(from)
            .chain((1..=n).map(|step| points[(k + step) % n]))
            .chain(std::iter::once(from))
            .collect()
    } else {
        points.to_vec()
    };
    let mut pieces = Vec::new();
    let mut piece = vec![line[0]];
    let mut stopped = closed;
    let mut finish = |piece: Vec<Vec2>, stops: [bool; 2]| {
        let long: f32 = piece.windows(2).map(|w| w[0].distance(w[1])).sum();
        if piece.len() >= 2 && long >= SHORTEST {
            pieces.push((piece, stops));
        }
    };
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        for (from, to) in inside(a, b) {
            let (start, end) = (a.lerp(b, from), a.lerp(b, to));
            if piece.last().is_some_and(|last| last.distance(start) > 1e-4) {
                piece.push(start);
            }
            finish(std::mem::take(&mut piece), [stopped, true]);
            piece = vec![end];
            stopped = true;
        }
        if piece.last().is_some_and(|last| last.distance(b) > 1e-4) {
            piece.push(b);
        }
    }
    finish(piece, [stopped, closed]);
    pieces
}
