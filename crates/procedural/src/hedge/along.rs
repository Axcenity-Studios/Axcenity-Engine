//! A hedge along a curve: a Hedge in a Spline. The curve is cut at its
//! sharp corners into runs; each run is grown as a straight hedge
//! ([`super::generate`]'s shell and sprigs) and bent onto its stretch of
//! the curve, its foot on the ground under it. At a corner both runs carry
//! on past it far enough to fill its outer point, so the corner is full
//! and closed, as two clipped hedges meeting are. The ends are capped.

use axcenity_core::spline::SplineCurve;
use glam::{Vec2, Vec3};

use super::{HedgeMesh, HedgePiece, HedgeRecipe, LEVELS, PIECE_SIZE, shell, sprigs};
use crate::v3;

/// A turn sharper than this (in degrees) at a point is a corner: the runs
/// either side are grown apart and meet there.
const CORNER: f32 = 20.0;

/// How far apart the ground is read along a run, in units.
const GROUND_STEP: f32 = 1.0;

/// The longest a run carries on past a corner, in widths: a corner turned
/// nearly back on itself would otherwise reach out a long way.
const MOST_PAST: f32 = 1.2;

/// One piece of the hedge: its copies, placed from `origin` (in the
/// world's units, the curve's own space).
pub struct PlacedPiece {
    pub piece: HedgePiece,
    pub origin: Vec3,
}

/// A stretch of the curve between corners (or its ends).
struct Run {
    /// Where it starts and ends along the curve.
    start: f32,
    end: f32,
    /// How far it carries on past each end, straight on: past a corner,
    /// to fill it; nothing at an open end.
    before: f32,
    after: f32,
    /// Whether each end is capped (false only round a closed curve with no
    /// corners, where the run meets itself).
    caps: (bool, bool),
}

/// `recipe` grown `height` by `width` units along `curve`, in pieces
/// about [`PIECE_SIZE`] long. `ground` is the height of the ground under a
/// point, if there is any: the foot follows it, else the curve.
pub fn along(
    curve: &SplineCurve,
    recipe: &HedgeRecipe,
    height: f32,
    width: f32,
    ground: &dyn Fn(Vec3) -> Option<f32>,
) -> Vec<PlacedPiece> {
    let height = height.max(0.2);
    let width = width.max(0.2);
    let mut pieces = Vec::new();
    for run in runs(curve, width) {
        let length = run.end - run.start + run.before + run.after;
        if length < 0.05 {
            continue;
        }
        let path = Path::new(curve, &run, width, ground);
        let size = Vec3::new(length.max(0.2), height, width);
        let mut form = shell::Form::new(recipe, size);
        form.corner_ends = (run.before, run.after);
        let count = (size.x / PIECE_SIZE).ceil().max(1.0) as usize;
        let along = size.x / count as f32;
        for k in 0..count {
            let x0 = -size.x / 2.0 + along * k as f32;
            let span = (
                x0,
                x0 + along,
                k == 0 && run.caps.0,
                k + 1 == count && run.caps.1,
            );
            let shell_span = super::overlapped(span, size.x);
            // The piece's middle, on the ground, is its origin.
            let middle = x0 + along / 2.0 + size.x / 2.0;
            let origin = path.place(middle, Vec3::ZERO);
            let levels = LEVELS
                .iter()
                .enumerate()
                .map(|(level, &(step, share, grow))| {
                    let mut inside = form.mesh(shell_span, step, level > 0);
                    let mut leaves = sprigs::place(&form, recipe, span, level as u64, share, grow);
                    for mesh in [&mut inside, &mut leaves] {
                        path.bend(mesh, size.x / 2.0, origin);
                    }
                    (inside, leaves)
                })
                .collect();
            pieces.push(PlacedPiece {
                piece: HedgePiece { levels, stem: None },
                origin,
            });
        }
    }
    pieces
}

/// The curve's runs between its corners.
fn runs(curve: &SplineCurve, width: f32) -> Vec<Run> {
    let total = curve.length();
    if total <= 0.0 {
        return Vec::new();
    }
    let closed = curve.closed();
    let starts = curve.stretch_starts();
    // The points where the curve turns sharply, and how far past them the
    // runs either side carry on.
    let mut corners: Vec<(f32, f32)> = Vec::new();
    let count = starts.len();
    for (i, &at) in starts.iter().enumerate() {
        let end = i == 0 || i + 1 == count;
        if end && !closed || closed && i + 1 == count {
            continue;
        }
        let into = heading(curve, if at < 0.05 { total - 0.05 } else { at - 0.05 });
        let out = heading(curve, (at + 0.05).min(total));
        let turn = into.dot(out).clamp(-1.0, 1.0).acos();
        if turn.to_degrees() > CORNER {
            // To the outer point, where the two runs' sides meet: no
            // further, or this run's end would stand out of the other's side.
            let past = (width / 2.0 * (turn / 2.0).tan()).min(width * MOST_PAST);
            corners.push((at, past));
        }
    }
    if corners.is_empty() {
        return vec![Run {
            start: 0.0,
            end: total,
            before: 0.0,
            after: 0.0,
            caps: (!closed, !closed),
        }];
    }
    let mut runs = Vec::new();
    if closed {
        // Round from each corner to the next, the last back to the first.
        for (i, &(at, past)) in corners.iter().enumerate() {
            let (next, next_past) = corners[(i + 1) % corners.len()];
            let end = if next > at { next } else { next + total };
            runs.push(Run {
                start: at,
                end,
                before: past,
                after: next_past,
                caps: (true, true),
            });
        }
    } else {
        let mut start = (0.0, 0.0);
        for &(at, past) in &corners {
            runs.push(Run {
                start: start.0,
                end: at,
                before: start.1,
                after: past,
                caps: (true, true),
            });
            start = (at, past);
        }
        runs.push(Run {
            start: start.0,
            end: total,
            before: start.1,
            after: 0.0,
            caps: (true, true),
        });
    }
    runs
}

/// Which way the curve heads `distance` along it, on the level.
fn heading(curve: &SplineCurve, distance: f32) -> Vec3 {
    let d = v3(curve.direction_at_distance(distance));
    Vec3::new(d.x, 0.0, d.z)
        .try_normalize()
        .unwrap_or(Vec3::NEG_Z)
}

/// A run's line on the ground: where a point along its straight hedge is.
struct Path<'a> {
    curve: &'a SplineCurve,
    /// The run's ends on the curve, and the way it heads there.
    start: (f32, Vec3, Vec3),
    end: (f32, Vec3, Vec3),
    /// Where along the curve the straight hedge's start is.
    from: f32,
    /// The ground's height every `step` from `from`.
    heights: Vec<f32>,
    step: f32,
}

impl<'a> Path<'a> {
    fn new(
        curve: &'a SplineCurve,
        run: &Run,
        width: f32,
        ground: &dyn Fn(Vec3) -> Option<f32>,
    ) -> Path<'a> {
        let end = |at: f32, inward: f32| {
            let point = v3(curve.position_at_distance(at));
            (at, point, heading(curve, at + inward))
        };
        let length = run.end - run.start + run.before + run.after;
        let steps = (length / GROUND_STEP).ceil().max(1.0) as usize;
        let mut path = Path {
            curve,
            start: end(run.start, 0.02),
            end: end(run.end, -0.02),
            from: run.start - run.before,
            heights: Vec::new(),
            step: length / steps as f32,
        };
        let raw: Vec<f32> = (0..=steps)
            .map(|i| {
                let (point, right) = path.line(path.from + path.step * i as f32);
                // The lowest of the ground under its middle and both sides,
                // so its foot never stands off the ground on a cross slope.
                [-0.45, 0.0, 0.45]
                    .into_iter()
                    .filter_map(|side| ground(point + right * side * width))
                    .reduce(f32::min)
                    .unwrap_or(point.y)
            })
            .collect();
        // Smoothed a little, so a bump under one reading doesn't kink it.
        path.heights = (0..raw.len())
            .map(|i| {
                let before = raw[i.saturating_sub(1)];
                let after = raw[(i + 1).min(raw.len() - 1)];
                (before + 2.0 * raw[i] + after) / 4.0
            })
            .collect();
        path
    }

    /// The curve's point `distance` along it and its right on the level,
    /// carried straight on past the run's ends.
    fn line(&self, distance: f32) -> (Vec3, Vec3) {
        let (point, forward) = if distance < self.start.0 {
            let (at, point, forward) = self.start;
            (point + forward * (distance - at), forward)
        } else if distance > self.end.0 {
            let (at, point, forward) = self.end;
            (point + forward * (distance - at), forward)
        } else {
            let point = v3(self.curve.position_at_distance(distance));
            (point, heading(self.curve, distance))
        };
        (point, forward.cross(Vec3::Y).normalize_or(Vec3::X))
    }

    /// The ground's height `along` the straight hedge from its start, and
    /// how steeply it climbs there (up per unit along).
    fn ground_at(&self, along: f32) -> (f32, f32) {
        let last = self.heights.len() - 1;
        let at = (along / self.step).clamp(0.0, last as f32);
        let i = (at.floor() as usize).min(last.saturating_sub(1));
        let (a, b) = (self.heights[i], self.heights[(i + 1).min(last)]);
        let t = at - i as f32;
        (a + (b - a) * t, (b - a) / self.step)
    }

    /// Where the straight hedge's point `along` from its start, `local`
    /// up (Y) and across (Z, to the right of the line) from there, stands.
    fn place(&self, along: f32, local: Vec3) -> Vec3 {
        self.place_facing(along, local, Vec3::Y).0
    }

    /// [`Path::place`], and which way a surface facing `normal` on the
    /// straight hedge faces there.
    fn place_facing(&self, along: f32, local: Vec3, normal: Vec3) -> (Vec3, Vec3) {
        let (point, right) = self.line(self.from + along);
        let forward = Vec3::Y.cross(right);
        let (foot, climb) = self.ground_at(along);
        let at = Vec3::new(point.x, foot, point.z) + right * local.z + Vec3::Y * local.y;
        // The hedge leans with the ground along it: a sheared normal.
        let n = Vec2::new(normal.x - climb * normal.y, normal.y);
        let facing = forward * n.x + Vec3::Y * n.y + right * normal.z;
        (at, facing.normalize_or(Vec3::Y))
    }

    /// `mesh`, made as a straight hedge whose middle is `half` along it
    /// from its start, bent onto the line and placed from `origin`.
    fn bend(&self, mesh: &mut HedgeMesh, half: f32, origin: Vec3) {
        for (position, normal) in mesh.positions.iter_mut().zip(&mut mesh.normals) {
            let p = Vec3::from(*position);
            let along = p.x + half;
            let (at, facing) =
                self.place_facing(along, Vec3::new(0.0, p.y, p.z), Vec3::from(*normal));
            *position = (at - origin).to_array();
            *normal = facing.to_array();
        }
    }
}
