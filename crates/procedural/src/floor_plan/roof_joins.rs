//! Where a plan's roofs meet (drawn roofs side by side, a wing's roof on
//! the house's, a porch roof on the house wall), so they join as one
//! roof's slopes do:
//!
//! - [`joined`]: an edge of a roof's outline with another roof of the same
//!   height beyond it (a wing's end on the house) carries the roof on into
//!   that one until it's under its slopes; an edge along a wall rising
//!   above it, with a higher roof beyond (a porch on the house wall) or
//!   that roof's gable wall (a wing on a gable end), stops at the wall's
//!   face and its slope rises to it ([`Roof::against`]);
//! - [`clip_tops`]: a roof's slab tops lose what's inside another roof, so
//!   the two surfaces meet in a valley, flashed on both sides;
//! - [`trim`]: whatever else it builds (eaves, gutters, boards, caps,
//!   gable ends) is cut away inside another roof;
//! - [`wall_flashing`]: flashing up the wall a roof rises against.
//!
//! "Inside another roof" is under its top, and either over its walls
//! (its building, its attic) or no lower than its underside (its eaves'
//! overhang), so what's under an eave stays.

use std::sync::Arc;

use super::roof_faces::FaceKind;
use super::roofs::{Roof, roof_base, straightened, velocity};
use super::*;
use crate::building::Swept;

/// How far apart two points may be and still be one, on the plan.
const SAME: f32 = 0.05;

/// How far under another roof's top a point must be to be inside it.
const DEEP: f32 = 0.02;

/// How wide a strip of valley flashing reaches up each slope.
const VALLEY: f32 = 0.35;

/// How far wall flashing runs up the wall, and out over the roof.
const WALL_FLASHING: (f32, f32) = (0.3, 0.25);

/// A height on the plan, `x` and `z` taken: `a x + b z + c`.
#[derive(Clone, Copy, Debug)]
struct Height(Vec3);

impl Height {
    /// The plane through three points (none when they stand upright).
    fn through([p, q, r]: [Vec3; 3]) -> Option<Self> {
        let n = (q - p).cross(r - p);
        // A sliver (its points nearly in a line) or a face nearly upright
        // gives no height worth having.
        if n.length() < 1e-4 || n.y.abs() < 0.05 * n.length() {
            return None;
        }
        let (a, b) = (-n.x / n.y, -n.z / n.y);
        Some(Self(Vec3::new(a, b, p.y - a * p.x - b * p.z)))
    }

    fn at(self, p: Vec2) -> f32 {
        self.0.x * p.x + self.0.y * p.y + self.0.z
    }

    /// Straight up out of it.
    fn normal(self) -> Vec3 {
        Vec3::new(-self.0.x, 1.0, -self.0.y).normalize()
    }

    /// How much further straight down its underside is than its top,
    /// `thick` square to it.
    fn under(self, thick: f32) -> f32 {
        thick * (1.0 + self.0.x * self.0.x + self.0.y * self.0.y).sqrt()
    }
}

/// A convex piece of one sloping or flat triangle of another roof's top,
/// either all over its walls or all out over an eave.
struct Face {
    corners: Vec<Vec2>,
    height: Height,
    /// How far its underside is below its top, straight down.
    under: f32,
    /// Over that roof's walls (its building and attic under it), not out
    /// over an eave.
    over_walls: bool,
    low: Vec2,
    high: Vec2,
}

/// Another roof of the plan, as what's inside it is worked out from.
pub(super) struct Other {
    faces: Vec<Face>,
    low: Vec2,
    high: Vec2,
}

/// A roof as it's built where it meets others: its outlines carried on
/// into roofs it runs into, and `roof` with [`Roof::against`] and its
/// gable ends set to match.
pub(super) struct Joined {
    pub outlines: Vec<Vec<Vec2>>,
    pub roof: Roof,
}

/// Out of the edge from `a` to `b` of an anticlockwise outline.
fn outward(a: Vec2, b: Vec2) -> Vec2 {
    -(b - a).normalize_or_zero().perp()
}

/// The roofs of `plan` other than `except`, each over its own outlines.
fn others_raw<'a>(
    plan: &'a Plan,
    layout: &Layout,
    except: InstanceId,
) -> Vec<(&'a Roof, Vec<Vec<Vec2>>)> {
    plan.roofs
        .iter()
        .filter(|r| r.id != except)
        .map(|r| (r, layout.roof_outlines(plan, r)))
        .collect()
}

/// Whether `p` is inside the anticlockwise `outline` (or another way
/// round).
fn within(outline: &[Vec2], p: Vec2) -> bool {
    inside(outline, p)
}

/// The height of the highest of `faces` over `p`, if any is.
fn top_at(faces: &[RoofFace], p: Vec2) -> Option<f32> {
    faces
        .iter()
        .filter(|f| f.kind != FaceKind::GableEnd)
        .filter_map(|f| {
            let corners = f.corners.map(|c| Vec2::new(c.x, c.z));
            covers(&corners, p).then(|| Height::through(f.corners).map(|h| h.at(p)))?
        })
        .reduce(f32::max)
}

/// Whether the convex `corners` covers `p`, its edges a hair wider.
fn covers(corners: &[Vec2], p: Vec2) -> bool {
    sides(corners).iter().all(|&half| value(half, p) >= -1e-4)
}

/// `outline` with each edge `i` moved out by `amounts[i]`.
fn moved(outline: &[Vec2], amounts: &[f32]) -> Vec<Vec2> {
    let n = outline.len();
    let normal = |i: usize| {
        (outline[(i + 1) % n] - outline[i])
            .normalize_or_zero()
            .perp()
    };
    (0..n)
        .map(|k| {
            let before = (k + n - 1) % n;
            outline[k] - velocity((normal(before), amounts[before]), (normal(k), amounts[k]))
        })
        .collect()
}

/// `roof` as it's built over `outlines` where it meets the plan's other
/// roofs (see the module's notes).
pub(super) fn joined(plan: &Plan, outlines: &[Vec<Vec2>], roof: &Roof) -> Joined {
    let layout = Layout::of(plan);
    let others = others_raw(plan, &layout, roof.id);
    let base = roof_base(plan, outlines, roof);
    let mut joined = roof.clone();
    joined.against.clear();
    if others.is_empty() {
        return Joined {
            outlines: outlines.to_vec(),
            roof: joined,
        };
    }
    // Its own top, to see where it's under another's.
    let faces = roof_faces(plan, outlines, roof);
    let mut carried = false;
    let mut new_outlines = Vec::new();
    let mut ends_at = Vec::new();
    for outline in outlines {
        let line = straightened(outline);
        let n = line.len();
        if n < 3 {
            new_outlines.push(outline.clone());
            continue;
        }
        let mut amounts = vec![0.0; n];
        for i in 0..n {
            let (a, b) = (line[i], line[(i + 1) % n]);
            let out = outward(a, b);
            // Another roof all along beyond the edge.
            let probes = [0.15, 0.5, 0.85].map(|t| a.lerp(b, t) + out * 0.3);
            let Some((other, theirs)) = others.iter().find(|(_, theirs)| {
                probes
                    .iter()
                    .all(|&p| theirs.iter().any(|o| within(&straightened(o), p)))
            }) else {
                continue;
            };
            let their_base = roof_base(plan, theirs, other);
            let their_faces = roof_faces(plan, theirs, other);
            // Its gable wall standing all along the edge (out to its
            // rakes at most): against it.
            let near = plan.settings.wall_thickness / 2.0 + other.overhang.max(0.0) + 0.3;
            let length = a.distance(b);
            let along = (b - a) / length.max(1e-6);
            let (from, to) = their_faces
                .iter()
                .filter(|f| f.kind == FaceKind::GableEnd)
                .filter(|f| {
                    f.corners
                        .iter()
                        .all(|c| (Vec2::new(c.x, c.z) - a).perp_dot(along).abs() < near)
                })
                .flat_map(|f| f.corners)
                .map(|c| (Vec2::new(c.x, c.z) - a).dot(along))
                .fold((f32::MAX, f32::MIN), |(lo, hi), t| (lo.min(t), hi.max(t)));
            if (their_base - base).abs() <= 0.3 && from <= 0.1 && to >= length - 0.1 {
                joined.against.push([a, b]);
                continue;
            }
            if their_base > base + 0.3 {
                // A higher roof's wall: rise to it, if it can climb all
                // the way across and stay under that roof's foot (else
                // it slopes down to the wall as it is).
                let across = line.iter().map(|&p| (a - p).dot(out)).fold(0.0, f32::max);
                let rise = if roof.height > 0.0 {
                    roof.height
                } else {
                    across * roof.pitch.tan()
                };
                if base + rise <= their_base + 0.05 {
                    joined.against.push([a, b]);
                }
                continue;
            }
            if their_base < base - 0.3 {
                continue;
            }
            // As high: carry on into it until under its slopes all
            // across, if it ever is.
            let depth = theirs
                .iter()
                .flatten()
                .map(|&p| (p - a).dot(out))
                .fold(0.0, f32::max)
                + other.overhang;
            // How high it reaches anywhere straight in from each point
            // along the edge (its ridge, across a hip's end too).
            let across = line.iter().map(|&p| (a - p).dot(out)).fold(0.0, f32::max);
            let samples: Vec<(Vec2, f32)> = (0..=8)
                .map(|k| a.lerp(b, 0.02 + 0.96 * k as f32 / 8.0))
                .map(|p| {
                    let steps = (across / 0.5).ceil() as usize;
                    let high = (0..=steps)
                        .filter_map(|t| top_at(&faces, p - out * (0.05 + t as f32 * 0.5)))
                        .fold(base, f32::max);
                    (p, high)
                })
                .collect();
            let mut d = 0.5;
            while d < depth {
                let under = samples.iter().all(|&(p, high)| {
                    top_at(&their_faces, p + out * d).is_some_and(|h| h >= high + 0.2)
                });
                if under {
                    amounts[i] = d + 0.5;
                    carried = true;
                    break;
                }
                d += 0.5;
            }
        }
        let new = if amounts.iter().any(|&d| d > 0.0) {
            moved(&line, &amounts)
        } else {
            line.clone()
        };
        // Its gable ends where they were, on the edges carried on.
        let ends = super::roof_shapes::gable_edges(roof, &line);
        for i in (0..n).filter(|&i| ends[i]) {
            ends_at.push((new[i] + new[(i + 1) % n]) / 2.0);
        }
        new_outlines.push(new);
    }
    if carried {
        if joined.base <= 0.0 {
            joined.base = base;
        }
        if super::roof_shapes::has_gable_feet(roof.shape) || roof.shape == RoofShape::DutchGable {
            joined.gable_points = Some(ends_at);
        }
        if joined.outline.is_empty() {
            // (Its outlines are given; the plan's don't come into it.)
        } else {
            joined.outline = new_outlines.first().cloned().unwrap_or_default();
        }
    }
    Joined {
        outlines: new_outlines,
        roof: joined,
    }
}

/// Which edges of the straightened `outline` run along a wall `roof`
/// rises against ([`Roof::against`]).
pub(super) fn against_edges(roof: &Roof, outline: &[Vec2]) -> Vec<bool> {
    let n = outline.len();
    (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            roof.against.iter().any(|&[p, q]| {
                let along = (q - p).normalize_or_zero();
                let off = |r: Vec2| (r - p).perp_dot(along).abs();
                let middle = ((a + b) / 2.0 - p).dot(along);
                off(a) < SAME && off(b) < SAME && middle > -SAME && middle < p.distance(q) + SAME
            })
        })
        .collect()
}

/// The plan's roofs other than `except`, as they're built.
pub(super) fn others(plan: &Plan, except: InstanceId) -> Vec<Other> {
    let layout = Layout::of(plan);
    others_raw(plan, &layout, except)
        .into_iter()
        .map(|(roof, outlines)| {
            let joined = joined(plan, &outlines, roof);
            let thick = roof.thickness.max(0.05);
            let walls: Vec<Vec<Vec2>> = joined
                .outlines
                .iter()
                .map(|o| {
                    shrink(
                        &straightened(o),
                        -(plan.settings.wall_thickness / 2.0 + 0.01),
                    )
                })
                .collect();
            // Its walls' outline in convex pieces, to split each face into
            // what's over the walls and what's out over an eave.
            let wall_pieces: Vec<Vec<Vec2>> = walls
                .iter()
                .flat_map(|w| triangulate(w))
                .map(|t| t.to_vec())
                .collect();
            let mut faces = Vec::new();
            for f in roof_faces(plan, &joined.outlines, &joined.roof) {
                if f.kind == FaceKind::GableEnd {
                    continue;
                }
                let Some(height) = Height::through(f.corners) else {
                    continue;
                };
                let triangle = f.corners.map(|c| Vec2::new(c.x, c.z)).to_vec();
                let mut face = |corners: Vec<Vec2>, over_walls: bool| {
                    if corners.len() < 3 || area_of(&corners).abs() <= 1e-5 {
                        return;
                    }
                    let low = corners.iter().fold(Vec2::splat(f32::MAX), |l, &c| l.min(c));
                    let high = corners.iter().fold(Vec2::splat(f32::MIN), |h, &c| h.max(c));
                    faces.push(Face {
                        corners,
                        height,
                        under: height.under(thick),
                        over_walls,
                        low,
                        high,
                    });
                };
                let mut out_over = vec![triangle.clone()];
                for piece in &wall_pieces {
                    let mut over = triangle.clone();
                    for half in sides(piece) {
                        over = clip(&over, half);
                    }
                    face(over, true);
                    out_over = out_over
                        .into_iter()
                        .flat_map(|rest| subtract(rest, &sides(piece)))
                        .collect();
                }
                for rest in out_over {
                    face(rest, false);
                }
            }
            let low = faces
                .iter()
                .fold(Vec2::splat(f32::MAX), |l, f| l.min(f.low));
            let high = faces
                .iter()
                .fold(Vec2::splat(f32::MIN), |h, f| h.max(f.high));
            Other { faces, low, high }
        })
        .filter(|o| !o.faces.is_empty())
        .collect()
}

/// Whether `p` (on the plan, its height in Y) is inside any of `others`.
fn inside_any(others: &[Other], p: Vec3) -> bool {
    let at = Vec2::new(p.x, p.z);
    others.iter().any(|o| {
        at.cmpge(o.low).all()
            && at.cmple(o.high).all()
            && o.faces.iter().any(|f| {
                if !covers(&f.corners, at) {
                    return false;
                }
                let h = f.height.at(at);
                p.y < h - DEEP && (f.over_walls || p.y > h - f.under)
            })
    })
}

/// A half of the plan: where `a x + b z + c >= 0`.
type Half = Vec3;

fn value(half: Half, p: Vec2) -> f32 {
    half.x * p.x + half.y * p.y + half.z
}

/// The convex `piece` cut to `half`.
fn clip(piece: &[Vec2], half: Half) -> Vec<Vec2> {
    let mut out = Vec::new();
    let n = piece.len();
    for i in 0..n {
        let (p, q) = (piece[i], piece[(i + 1) % n]);
        let (vp, vq) = (value(half, p), value(half, q));
        if vp >= 0.0 {
            out.push(p);
        }
        if (vp >= 0.0) != (vq >= 0.0) {
            out.push(p + (q - p) * (vp / (vp - vq)));
        }
    }
    out
}

fn area_of(piece: &[Vec2]) -> f32 {
    let n = piece.len();
    (0..n)
        .map(|i| piece[i].perp_dot(piece[(i + 1) % n]))
        .sum::<f32>()
        / 2.0
}

/// The convex `piece` without the convex region where all of `region`
/// holds: up to one convex piece for each of `region`'s halves.
fn subtract(piece: Vec<Vec2>, region: &[Half]) -> Vec<Vec<Vec2>> {
    // Nothing of it in the region: whole, not split along the region's
    // edges (seams).
    let mut common = piece.clone();
    for &half in region {
        common = clip(&common, half);
        if common.len() < 3 {
            break;
        }
    }
    if common.len() < 3 || area_of(&common).abs() <= 1e-5 {
        return vec![piece];
    }
    let mut out = Vec::new();
    let mut rest = piece;
    for &half in region {
        let beyond = clip(&rest, -half);
        if beyond.len() >= 3 && area_of(&beyond).abs() > 1e-5 {
            out.push(beyond);
        }
        rest = clip(&rest, half);
        if rest.len() < 3 || area_of(&rest).abs() <= 1e-5 {
            return out;
        }
    }
    // What's left is all in the region: gone.
    out
}

/// The halves inside the convex `corners`.
fn sides(corners: &[Vec2]) -> Vec<Half> {
    let n = corners.len();
    let turn = area_of(corners).signum();
    (0..n)
        .map(|i| {
            let (p, q) = (corners[i], corners[(i + 1) % n]);
            let d = q - p;
            Vec3::new(-d.y, d.x, d.y * p.x - d.x * p.y) * turn
        })
        .collect()
}

/// `tops` (the slab tops of `roof`, on the plan) without what's inside
/// the plan's other roofs, and flashing along each valley where one of
/// them meets another roof's top, its strip up this roof's side, in
/// `out`.
pub(super) fn clip_tops(tops: &mut Vec<[Vec3; 3]>, out: &mut Vec<Block>, plan: &Plan, roof: &Roof) {
    let others = others(plan, roof.id);
    if others.is_empty() {
        return;
    }
    let look = super::roof_creases::flashing_look(roof);
    let mut kept = Vec::new();
    for &top in tops.iter() {
        let Some(height) = Height::through(top) else {
            kept.push(top);
            continue;
        };
        let corners = top.map(|c| Vec2::new(c.x, c.z));
        let (low, high) = (
            corners[0].min(corners[1]).min(corners[2]),
            corners[0].max(corners[1]).max(corners[2]),
        );
        let mut pieces = vec![corners.to_vec()];
        let mut valleys = Vec::new();
        for face in others.iter().flat_map(|o| &o.faces) {
            if face.low.cmpgt(high).any() || face.high.cmplt(low).any() {
                continue;
            }
            // Over the face, how far its top is over this one's.
            let over = face.height.0 - height.0;
            let mut region = sides(&face.corners);
            region.push(over - Vec3::new(0.0, 0.0, DEEP));
            if !face.over_walls {
                // Out over its eave, only what's in its slab.
                region.push(-over + Vec3::new(0.0, 0.0, face.under));
            }
            pieces = pieces
                .into_iter()
                .flat_map(|piece| subtract(piece, &region))
                .collect();
            // Where the two tops cross, over both.
            let mut both = corners.to_vec();
            for half in sides(&face.corners) {
                both = clip(&both, half);
            }
            if both.len() >= 3
                && let Some(line) = crossing(&both, over)
            {
                valleys.push((line, -Vec2::new(over.x, over.y)));
            }
        }
        for piece in pieces {
            for i in 1..piece.len().saturating_sub(1) {
                let three = [piece[0], piece[i], piece[i + 1]];
                if area_of(&three).abs() < 1e-5 {
                    continue;
                }
                kept.push(three.map(|p| Vec3::new(p.x, height.at(p), p.y)));
            }
        }
        for ((a, b), up) in valleys {
            valley_strip(out, height, (a, b), up, &look);
        }
    }
    *tops = kept;
}

/// Where `over` (a height difference) is 0 across the convex `piece`, if
/// it crosses it.
fn crossing(piece: &[Vec2], over: Half) -> Option<(Vec2, Vec2)> {
    let n = piece.len();
    let mut points = Vec::new();
    for i in 0..n {
        let (p, q) = (piece[i], piece[(i + 1) % n]);
        let (vp, vq) = (value(over, p), value(over, q));
        if (vp > 0.0) != (vq > 0.0) && (vp - vq).abs() > 1e-9 {
            points.push(p + (q - p) * (vp / (vp - vq)));
        }
    }
    match points.as_slice() {
        [a, b, ..] if a.distance(*b) > 0.05 => Some((*a, *b)),
        _ => None,
    }
}

/// A strip of valley flashing on the slope `height` from `a` to `b`, up
/// the slope towards `up` (on the plan: where this roof is the higher).
fn valley_strip(out: &mut Vec<Block>, height: Height, (a, b): (Vec2, Vec2), up: Vec2, look: &Look) {
    let at = |p: Vec2| Vec3::new(p.x, height.at(p), p.y);
    let (p, q) = (at(a), at(b));
    let along = (q - p).normalize_or_zero();
    let normal = height.normal();
    let mut across = along.cross(normal);
    if across.x * up.x + across.z * up.y < 0.0 {
        across = -across;
    }
    let right = across.cross(normal) * -1.0;
    out.push(Block {
        name: "ValleyFlashing",
        center: (p + q) / 2.0 + across * (VALLEY / 2.0) + normal * 0.012,
        rotation: Quat::from_mat3(&glam::Mat3::from_cols(right, normal, across)),
        size: Vec3::new(p.distance(q), 0.02, VALLEY),
        look: look.clone(),
    });
}

/// `out` (the blocks of the roof `id`) without what's inside the plan's
/// other roofs: boards and gutters cut short, small pieces and gable ends
/// gone, swept trims cut. Its slabs ("Roof") are cut already
/// ([`clip_tops`]).
pub(super) fn trim(out: &mut Vec<Block>, plan: &Plan, id: InstanceId) {
    let others = others(plan, id);
    if others.is_empty() {
        return;
    }
    let mut kept = Vec::with_capacity(out.len());
    for block in out.drain(..) {
        // Its slabs are cut already, its flashing laid where it goes.
        if ["Roof", "ValleyFlashing", "WallFlashing"].contains(&block.name) {
            kept.push(block);
            continue;
        }
        match &block.look {
            Look::Swept(swept) => {
                if let Some(cut) = cut_swept(&block, swept, &others) {
                    kept.extend(cut);
                } else {
                    kept.push(block);
                }
            }
            Look::Part { wedge: false, .. } => kept.extend(cut_box(block, &others)),
            _ => {
                if !inside_any(&others, block.center) {
                    kept.push(block);
                }
            }
        }
    }
    *out = kept;
}

/// A box `block`, cut along its length where it's inside `others` if it's
/// long and thin, else gone if its middle is.
fn cut_box(block: Block, others: &[Other]) -> Vec<Block> {
    let size = block.size.to_array();
    let long = (0..3)
        .max_by(|&a, &b| size[a].total_cmp(&size[b]))
        .unwrap_or(0);
    let length = size[long];
    let thickest = (0..3)
        .filter(|&k| k != long)
        .map(|k| size[k])
        .fold(0.0, f32::max);
    if length < 0.5 || length < 3.0 * thickest {
        return if inside_any(others, block.center) {
            Vec::new()
        } else {
            vec![block]
        };
    }
    let axis = block.rotation * Vec3::AXES[long];
    let steps = ((length / 0.1).ceil() as usize).clamp(4, 2000);
    let step = length / steps as f32;
    let outside: Vec<bool> = (0..steps)
        .map(|k| {
            let t = -length / 2.0 + step * (k as f32 + 0.5);
            !inside_any(others, block.center + axis * t)
        })
        .collect();
    if outside.iter().all(|&o| o) {
        return vec![block];
    }
    let mut pieces = Vec::new();
    let mut k = 0;
    while k < steps {
        if !outside[k] {
            k += 1;
            continue;
        }
        let start = k;
        while k < steps && outside[k] {
            k += 1;
        }
        let (from, to) = (
            -length / 2.0 + step * start as f32,
            -length / 2.0 + step * k as f32,
        );
        if to - from < 0.05 {
            continue;
        }
        let mut size = block.size;
        size[long] = to - from;
        pieces.push(Block {
            center: block.center + axis * ((from + to) / 2.0),
            size,
            look: block.look.clone(),
            ..block
        });
    }
    pieces
}

/// The swept `block`'s solid without its triangles inside `others`, its
/// long ones split first so the cut follows them (none if nothing of it
/// is inside).
fn cut_swept(block: &Block, swept: &Swept, others: &[Other]) -> Option<Vec<Block>> {
    let body = &swept.body;
    let world = |p: [f32; 3]| block.center + block.rotation * Vec3::from(p);
    let half = block.size / 2.0;
    let corners = (0..8).map(|k| {
        let sign = Vec3::new(
            if k & 1 == 0 { -1.0 } else { 1.0 },
            if k & 2 == 0 { -1.0 } else { 1.0 },
            if k & 4 == 0 { -1.0 } else { 1.0 },
        );
        block.center + block.rotation * (half * sign)
    });
    // Nothing near another roof: as it is.
    let near = corners.chain([block.center]).any(|p| {
        let at = Vec2::new(p.x, p.z);
        others
            .iter()
            .any(|o| at.cmpge(o.low).all() && at.cmple(o.high).all())
    });
    if !near {
        return None;
    }
    // Nor anywhere along its path.
    let along: Vec<Vec3> = swept
        .path
        .windows(2)
        .flat_map(|pair| {
            let steps = ((pair[0].distance(pair[1]) / 0.25).ceil() as usize).max(1);
            (0..=steps).map(move |k| pair[0].lerp(pair[1], k as f32 / steps as f32))
        })
        .collect();
    if !along
        .iter()
        .any(|&p| inside_any(others, world(p.to_array())))
    {
        return None;
    }
    let mut cut = body.clone();
    let mut triangles: Vec<[u32; 3]> = body
        .indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    // Split any triangle longer than LONGEST at its longest edge.
    const LONGEST: f32 = 0.25;
    let mut done = Vec::new();
    while let Some(t) = triangles.pop() {
        let p = t.map(|i| Vec3::from(cut.positions[i as usize]));
        let lengths = [
            p[0].distance(p[1]),
            p[1].distance(p[2]),
            p[2].distance(p[0]),
        ];
        let (k, &longest) = lengths
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap_or((0, &0.0));
        if longest <= LONGEST || cut.positions.len() > 200_000 {
            done.push(t);
            continue;
        }
        let (i, j, other) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let middle = cut.positions.len() as u32;
        let mix3 = |v: &[[f32; 3]]| {
            ((Vec3::from(v[i as usize]) + Vec3::from(v[j as usize])) / 2.0).to_array()
        };
        let position = mix3(&cut.positions);
        let normal = Vec3::from(mix3(&cut.normals))
            .normalize_or_zero()
            .to_array();
        let uv =
            ((Vec2::from(cut.uvs[i as usize]) + Vec2::from(cut.uvs[j as usize])) / 2.0).to_array();
        cut.positions.push(position);
        cut.normals.push(normal);
        cut.uvs.push(uv);
        triangles.push([i, middle, other]);
        triangles.push([middle, j, other]);
    }
    let before = done.len();
    done.retain(|t| {
        let middle = t
            .iter()
            .map(|&i| Vec3::from(cut.positions[i as usize]))
            .sum::<Vec3>()
            / 3.0;
        !inside_any(others, world(middle.to_array()))
    });
    if done.len() == before && done.len() == body.indices.len() / 3 {
        return None;
    }
    if done.is_empty() {
        return Some(Vec::new());
    }
    cut.indices = done.into_iter().flatten().collect();
    cut.pieces.retain(|piece| {
        let middle = piece.iter().map(|&p| Vec3::from(p)).sum::<Vec3>() / piece.len().max(1) as f32;
        !inside_any(others, world(middle.to_array()))
    });
    Some(vec![Block {
        look: Look::Swept(Arc::new(Swept {
            body: cut,
            ..swept.clone()
        })),
        ..block.clone()
    }])
}

/// Flashing where `roof` (built over `outlines`) rises against a wall
/// ([`Roof::against`]): up the wall's face from the roof's top, and out
/// over the roof, along each such edge.
pub(super) fn wall_flashing(
    out: &mut Vec<Block>,
    plan: &Plan,
    outlines: &[Vec<Vec2>],
    roof: &Roof,
) {
    if roof.against.is_empty() {
        return;
    }
    let half = plan.settings.wall_thickness / 2.0;
    let faces = roof_faces(plan, outlines, roof);
    let look = super::roof_creases::flashing_look(roof);
    for &[a, b] in &roof.against {
        // Along the wall's face on this side.
        let inward = -outward(a, b);
        let (a, b) = (a + inward * half, b + inward * half);
        let steps = ((a.distance(b) / 0.5).ceil() as usize).max(1);
        let points: Vec<Option<Vec3>> = (0..=steps)
            .map(|k| {
                let p = a.lerp(b, k as f32 / steps as f32) + inward * 0.02;
                top_at(&faces, p).map(|h| Vec3::new(p.x, h, p.y))
            })
            .collect();
        let wall = Vec3::new(inward.x, 0.0, inward.y);
        for pair in points.windows(2) {
            let [Some(p), Some(q)] = [pair[0], pair[1]] else {
                continue;
            };
            let along = (q - p).normalize_or_zero();
            let length = p.distance(q);
            if length < 0.01 {
                continue;
            }
            let middle = (p + q) / 2.0;
            // Up the wall: square to `along`, in the wall's plane.
            let up = wall.cross(along).normalize_or_zero();
            let up = if up.y < 0.0 { -up } else { up };
            let (tall, over) = WALL_FLASHING;
            out.push(Block {
                name: "WallFlashing",
                center: middle + up * (tall / 2.0) + wall * 0.012,
                rotation: Quat::from_mat3(&glam::Mat3::from_cols(along, up, along.cross(up))),
                size: Vec3::new(length, tall, 0.02),
                look: look.clone(),
            });
            // Out over the roof, on its slope.
            let onto = middle + wall * over;
            let onto = Vec2::new(onto.x, onto.z);
            let Some(h) = top_at(&faces, onto) else {
                continue;
            };
            let down = Vec3::new(onto.x, h, onto.y) - middle;
            let flat = down.normalize_or_zero();
            let normal = along.cross(flat).normalize_or_zero();
            let normal = if normal.y < 0.0 { -normal } else { normal };
            out.push(Block {
                name: "WallFlashing",
                center: middle + down / 2.0 + normal * 0.012,
                rotation: Quat::from_mat3(&glam::Mat3::from_cols(
                    along,
                    normal,
                    along.cross(normal),
                )),
                size: Vec3::new(length, 0.02, down.length()),
                look: look.clone(),
            });
        }
    }
}

/// The low side of a shed roof over the straightened `outline`: across
/// from a wall it's against, so it rises to it (the farthest edge facing
/// the other way), else its longest edge.
pub(super) fn shed_low(roof: &Roof, outline: &[Vec2]) -> usize {
    let n = outline.len();
    let length = |i: usize| outline[(i + 1) % n].distance(outline[i]);
    let longest = (0..n)
        .max_by(|&a, &b| length(a).total_cmp(&length(b)))
        .unwrap_or(0);
    let against = against_edges(roof, outline);
    let Some(wall) = (0..n).find(|&i| against[i]) else {
        return longest;
    };
    let (a, b) = (outline[wall], outline[(wall + 1) % n]);
    let facing = outward(a, b);
    (0..n)
        .filter(|&i| outward(outline[i], outline[(i + 1) % n]).dot(facing) < -0.9)
        .max_by(|&i, &j| {
            let far = |k: usize| (a - outline[k]).dot(facing);
            far(i).total_cmp(&far(j))
        })
        .unwrap_or(longest)
}

/// A shed or flat roof's top over the straightened `outline`: out past
/// its walls' outer faces by `overhang`, but only to the face of a wall
/// it's `against`.
pub(super) fn over_eaves(
    outline: &[Vec2],
    against: &[bool],
    half: f32,
    overhang: f32,
) -> Vec<Vec2> {
    if !against.iter().any(|&a| a) {
        return shrink(outline, -(half + overhang));
    }
    let amounts: Vec<f32> = against
        .iter()
        .map(|&wall| if wall { -half } else { half + overhang })
        .collect();
    moved(outline, &amounts)
}
