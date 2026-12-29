//! A pitched roof's slabs, mitred where two slopes meet.
//!
//! A slab is its slope's triangle on top, `thickness` deep square to it.
//! Left square at every edge, two slopes' slabs cross where they meet: on
//! a roof steeper than 45° the far one's underside comes up through the
//! near slope along the whole ridge (or hip, or valley), a fin standing
//! proud of it. So at a crease, an edge two slopes share, each slab ends
//! on the plane halfway between the two slopes instead (upright where
//! both have one pitch, as at a ridge or hip), and the two meet there at
//! any pitch; at its other edges (eaves, rakes, a skylight's hole) it still
//! ends square, as the trim along them expects.
//!
//! A triangle none of whose corners moves stays a wedge pair, as roofs
//! always were; one that touches a crease is drawn as a small model of its
//! own (its textures laid by `roofing::lay_all`, lined by
//! `roof_edges::line_undersides`).

use std::collections::HashMap;
use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;

use super::*;
use crate::building::Swept;

/// Units two corners may be apart and still be one.
const SAME: f32 = 1e-3;
/// How far a plumb-cut eave's foot leans out past its top.
const PLUMB_LEAN: f32 = 0.006;

/// The slabs under the triangles `tops` (on the roof's top), `thickness`
/// thick square to their slopes and drawn with `look`, named "Roof", in
/// `out`.
pub(super) fn mitred_slabs(out: &mut Vec<Block>, tops: &[[Vec3; 3]], thickness: f32, look: &Look) {
    let thickness = Thickness {
        all: thickness,
        thicker: &[],
    };
    slabs(out, tops, thickness, look, false);
}

/// How thick slabs are: `all` of them, but the slopes in `thicker` (each
/// its upward normal, offset and thickness).
#[derive(Clone, Copy)]
pub(super) struct Thickness<'a> {
    pub all: f32,
    pub thicker: &'a [(Vec3, f32, f32)],
}

impl Thickness<'_> {
    /// The thickness of a slope on the plane `(normal, offset)`.
    fn of(&self, (normal, offset): (Vec3, f32)) -> f32 {
        self.thicker
            .iter()
            .find(|&&(m, d, _)| m.dot(normal) > 0.9999 && (d - offset).abs() < 0.01)
            .map_or(self.all, |&(_, _, t)| t.max(self.all))
    }
}

/// [`mitred_slabs`], each slope as thick as `thickness` says; with
/// `plumb`, each slab's level open edges (eaves with no overhang) cut
/// plumb, flush with the wall's face under them, so the slab's underside
/// comes down onto the wall's top outer edge rather than its square end
/// leaving a slot over the wall's top (Paul's "underside hole where the
/// top trim is").
pub(super) fn slabs(
    out: &mut Vec<Block>,
    tops: &[[Vec3; 3]],
    thickness: Thickness,
    look: &Look,
    plumb: bool,
) {
    let tops = &split_at_corners(tops);
    let planes: Vec<(Vec3, f32)> = tops.iter().map(|&t| plane_of(t)).collect();
    let thick: Vec<f32> = planes.iter().map(|&plane| thickness.of(plane)).collect();
    let same_plane = |i: usize, j: usize| {
        let ((n, d), (m, e)) = (planes[i], planes[j]);
        n.dot(m) > 0.9999 && (d - e).abs() < 0.01
    };
    // Each edge of each triangle (edge `k` runs from corner `k` to the
    // next): inside its slope (along an edge of another in its plane), a
    // crease (along one in another plane) or open. Along, not equal: a
    // slope cut round a skylight meets its neighbour's one long ridge edge
    // in several short ones.
    let kinds: Vec<[Edge; 3]> = (0..tops.len())
        .map(|i| {
            [0, 1, 2].map(|k| {
                let (a, b) = (tops[i][k], tops[i][(k + 1) % 3]);
                let along = |j: usize| {
                    j != i && (0..3).any(|m| overlaps((a, b), (tops[j][m], tops[j][(m + 1) % 3])))
                };
                if (0..tops.len()).any(|j| along(j) && same_plane(i, j)) {
                    Edge::Inside
                } else if let Some(j) = (0..tops.len()).find(|&j| along(j)) {
                    Edge::Crease(planes[j].0)
                } else {
                    Edge::Open
                }
            })
        })
        .collect();
    let key = |p: Vec3| (p / SAME).round().as_ivec3();
    // Where the underside is under each corner of each slope, so every
    // triangle of a slope shares its neighbours' and their insides meet.
    let mut unders: HashMap<(usize, _), Vec3> = HashMap::new();
    let slope_of = |i: usize| (0..i).find(|&j| same_plane(i, j)).unwrap_or(i);
    let mut under = |i: usize, k: usize| -> Vec3 {
        let corner = tops[i][k];
        let slope = slope_of(i);
        *unders.entry((slope, key(corner))).or_insert_with(|| {
            // The slope's edges at this corner that bound it.
            let mut sides = Vec::new();
            for (j, t) in tops.iter().enumerate().filter(|(j, _)| same_plane(*j, i)) {
                for m in 0..3 {
                    if key(t[m]) != key(corner) {
                        continue;
                    }
                    for (other, edge) in [
                        (t[(m + 1) % 3], kinds[j][m]),
                        (t[(m + 2) % 3], kinds[j][(m + 2) % 3]),
                    ] {
                        if edge != Edge::Inside {
                            sides.push((other - corner, edge));
                        }
                    }
                }
            }
            corner_under(corner, planes[i].0, thick[slope], &sides, plumb)
        })
    };
    let wedge = look.as_wedge();
    for (i, &top) in tops.iter().enumerate() {
        let n = planes[i].0;
        let thickness = thick[i];
        let bottom = [0, 1, 2].map(|k| under(i, k));
        let square = (0..3).all(|k| bottom[k].distance(top[k] - n * thickness) < 1e-4);
        if square {
            let middle = top.map(|p| p - n * thickness / 2.0);
            for (center, rotation, size) in
                triangle_wedges(middle[0], middle[1], middle[2], thickness)
            {
                out.push(Block {
                    name: "Roof",
                    center,
                    rotation,
                    size,
                    look: wedge.clone(),
                });
            }
        } else if let Some(block) = slab_model(top, bottom, n, look) {
            out.push(block);
        }
    }
}

/// The triangles, each split where another's corner sits partway along one
/// of its edges (as round a skylight's hole), so neighbours always share
/// whole edges and an underside moved at a corner moves alike in every
/// triangle that has it.
fn split_at_corners(tops: &[[Vec3; 3]]) -> Vec<[Vec3; 3]> {
    let corners: Vec<Vec3> = tops.iter().flatten().copied().collect();
    let partway = |a: Vec3, b: Vec3| {
        let length = a.distance(b);
        let dir = (b - a) / length.max(f32::EPSILON);
        corners.iter().copied().find(|&p| {
            let s = (p - a).dot(dir);
            s > SAME && s < length - SAME && (p - a).cross(dir).length() < SAME
        })
    };
    let mut done = Vec::new();
    let mut todo: Vec<[Vec3; 3]> = tops.iter().rev().copied().collect();
    while let Some(t) = todo.pop() {
        let split = (0..3).find_map(|k| partway(t[k], t[(k + 1) % 3]).map(|p| (k, p)));
        match split {
            // The two halves, the first worked on first.
            Some((k, p)) => {
                let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                todo.push([p, b, c]);
                todo.push([a, p, c]);
            }
            None => done.push(t),
        }
    }
    done
}

/// Whether two segments run along the same line and share some length.
fn overlaps((a, b): (Vec3, Vec3), (p, q): (Vec3, Vec3)) -> bool {
    let along = q - p;
    let length = along.length();
    if length < SAME {
        return false;
    }
    let dir = along / length;
    let off = |x: Vec3| (x - p).cross(dir).length();
    if off(a) > SAME || off(b) > SAME {
        return false;
    }
    let (s, t) = ((a - p).dot(dir), (b - p).dot(dir));
    s.max(t).min(length) - s.min(t).max(0.0) > SAME
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edge {
    Inside,
    /// Shared with a slope facing this way.
    Crease(Vec3),
    Open,
}

/// A triangle's upward normal.
#[cfg(test)]
pub(crate) fn upward(triangle: [Vec3; 3]) -> Vec3 {
    plane_of(triangle).0
}

/// A triangle's upward normal and its plane's offset (`normal · p`).
fn plane_of([a, b, c]: [Vec3; 3]) -> (Vec3, f32) {
    let mut n = (b - a).cross(c - a).normalize_or_zero();
    if n.y < 0.0 {
        n = -n;
    }
    (n, n.dot(a))
}

/// Where a slab's underside is under `corner` of a slope facing `normal`,
/// `thickness` thick: on the plane square to the slope through each side
/// (`sides`, each its way out from the corner and what it is) that's open,
/// the one halfway to the next slope through each that's a crease.
fn corner_under(
    corner: Vec3,
    normal: Vec3,
    thickness: f32,
    sides: &[(Vec3, Edge)],
    plumb: bool,
) -> Vec3 {
    let square = corner - normal * thickness;
    // The planes the sides end on, by their normals, through the corner.
    // A crease's halves both end on the plane halfway between their
    // slopes (upright where two of one pitch meet, at a ridge, hip or
    // valley), so they meet on it at any pitch.
    let side_plane = |(along, edge): (Vec3, Edge)| {
        let up = match edge {
            Edge::Crease(other) => normal + other,
            // A level open edge (an eave) cut plumb.
            Edge::Open if plumb && along.y.abs() < 1e-4 * along.length() => Vec3::Y,
            _ => normal,
        };
        along.cross(up).normalize_or_zero()
    };
    // Each side's plane and its offset. A plumb cut's foot leans a hair
    // out (the way the slope falls), so its face isn't in the plane of
    // the wall's face under it where the slab comes down past the wall's
    // top (a pyramid's faster edges are thinner upright).
    let offset = |p: Vec3, (along, edge): (Vec3, Edge)| {
        let plumbed = plumb && edge == Edge::Open && along.y.abs() < 1e-4 * along.length();
        p.dot(corner)
            + if plumbed {
                PLUMB_LEAN * p.dot(normal).signum()
            } else {
                0.0
            }
    };
    let planes: Vec<(Vec3, f32)> = sides
        .iter()
        .map(|&side| (side_plane(side), side))
        .filter(|(p, _)| *p != Vec3::ZERO)
        .map(|(p, side)| (p, offset(p, side)))
        .collect();
    // Two that aren't one: where they cross the underside.
    let bottom = (normal, normal.dot(square));
    for (i, &(p, d)) in planes.iter().enumerate() {
        for &(q, e) in &planes[i + 1..] {
            if p.cross(q).length() > 1e-3
                && let Some(at) = meet(bottom, (p, d), (q, e))
            {
                return at;
            }
        }
    }
    // A straight run through the corner (or one side): its plane, and the
    // one square to it through the corner.
    if let Some(&(along, edge)) = sides
        .iter()
        .find(|(_, edge)| matches!(edge, Edge::Crease(_)))
        && let p = side_plane((along, edge))
        && p != Vec3::ZERO
    {
        let across = along.normalize_or_zero();
        if let Some(at) = meet(bottom, (p, p.dot(corner)), (across, across.dot(corner))) {
            return at;
        }
    }
    square
}

/// Where three planes (each a normal and its offset) meet.
fn meet((a, i): (Vec3, f32), (b, j): (Vec3, f32), (c, k): (Vec3, f32)) -> Option<Vec3> {
    let det = a.dot(b.cross(c));
    if det.abs() < 1e-6 {
        return None;
    }
    Some((b.cross(c) * i + c.cross(a) * j + a.cross(b) * k) / det)
}

/// A slab as a model: `top` over `bottom`, its slope facing `normal`.
fn slab_model(top: [Vec3; 3], bottom: [Vec3; 3], normal: Vec3, look: &Look) -> Option<Block> {
    let Look::Part {
        material,
        color,
        variant,
        ..
    } = look
    else {
        return None;
    };
    let corners: Vec<Vec3> = top.iter().chain(&bottom).copied().collect();
    let middle = corners.iter().copied().sum::<Vec3>() / 6.0;
    let mut body = Body::default();
    let mut face = |points: &[Vec3]| {
        // Facing out from the slab's middle, flat shaded.
        let n = (points[1] - points[0]).cross(points[2] - points[0]);
        let n = if n.length_squared() < 1e-12 {
            let q = points[3.min(points.len() - 1)];
            (points[2] - points[0]).cross(q - points[0])
        } else {
            n
        };
        if n.length_squared() < 1e-12 {
            return false;
        }
        let centre = points.iter().copied().sum::<Vec3>() / points.len() as f32;
        let mut points = points.to_vec();
        let mut n = n.normalize();
        if n.dot(centre - middle) < 0.0 {
            points.reverse();
            n = -n;
        }
        // A side that isn't flat (one end moved to the upright plane, the
        // other square) is split on its shorter diagonal, so the two slabs
        // sharing it split it alike and meet. (Its corners can differ by a
        // rounding between the two, so this goes by lengths, not by which
        // corner is which.)
        if points.len() == 4 {
            let (one, other) = (points[0].distance(points[2]), points[1].distance(points[3]));
            if other + 1e-4 < one {
                points.rotate_left(1);
            }
        }
        let first = body.positions.len() as u32;
        for p in &points {
            body.positions.push(p.to_array());
            body.normals.push(n.to_array());
            body.uvs.push([0.0, 0.0]);
        }
        for k in 1..points.len() as u32 - 1 {
            body.indices.extend([first, first + k, first + k + 1]);
        }
        true
    };
    // Top first, then the underside: `model_faces` finds them so.
    if !(face(&top) && face(&bottom)) {
        return None;
    }
    for k in 0..3 {
        let m = (k + 1) % 3;
        face(&[top[k], top[m], bottom[m], bottom[k]]);
    }
    if body.indices.is_empty() || normal == Vec3::ZERO {
        return None;
    }
    let (low, high) = corners.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p), high.max(p)),
    );
    let center = (low + high) / 2.0;
    for p in &mut body.positions {
        *p = (Vec3::from(*p) - center).to_array();
    }
    body.pieces = vec![corners.iter().map(|p| (*p - center).to_array()).collect()];
    Some(Block {
        name: "Roof",
        center,
        rotation: Quat::IDENTITY,
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: vec![low - center, high - center],
            closed: false,
            material: *material,
            color: *color,
            variant: variant.clone(),
            transparency: 0.0,
            wire: None,
            dull: false,
        })),
    })
}

/// The top face's upward normal of a slab drawn as a model, and its
/// underside's corners (in the world), for laying its textures and lining
/// it.
pub(crate) fn model_slab(block: &Block) -> Option<(Vec3, [Vec3; 3])> {
    let (normal, _, under) = model_faces(block)?;
    Some((normal, under))
}

/// A slab model's top normal, its top's corners (each with its texture's
/// place) and its underside's.
type ModelFaces = (Vec3, [(Vec3, Vec2); 3], [Vec3; 3]);

/// A slab model's [`ModelFaces`].
fn model_faces(block: &Block) -> Option<ModelFaces> {
    let Look::Swept(swept) = &block.look else {
        return None;
    };
    if block.name != "Roof" {
        return None;
    }
    let body = &swept.body;
    let normal = |i: usize| Vec3::from(body.normals[body.indices[i * 3] as usize]);
    // Its top first, then its underside (`slab_model`).
    if body.indices.len() < 6 {
        return None;
    }
    let (top, bottom) = (0, 1);
    let corner = |t: usize, k: usize| {
        let i = body.indices[t * 3 + k] as usize;
        (
            block.center + block.rotation * Vec3::from(body.positions[i]),
            Vec2::from(body.uvs[i]),
        )
    };
    Some((
        normal(top),
        [0, 1, 2].map(|k| corner(top, k)),
        [0, 1, 2].map(|k| corner(bottom, k).0),
    ))
}

/// A slab model's top corners and where its textures are at `p` on it
/// (for tests that check how a roof's covering is laid).
#[cfg(test)]
pub(crate) fn model_top(block: &Block, p: Vec3) -> Option<([Vec3; 3], Vec2)> {
    let (_, top, _) = model_faces(block)?;
    let [(a, ua), (b, ub), (c, uc)] = top;
    let (v0, v1, v2) = (b - a, c - a, p - a);
    let (d00, d01, d11) = (v0.dot(v0), v0.dot(v1), v1.dot(v1));
    let (d20, d21) = (v2.dot(v0), v2.dot(v1));
    let den = d00 * d11 - d01 * d01;
    if den.abs() < 1e-9 {
        return None;
    }
    let v = (d11 * d20 - d01 * d21) / den;
    let w = (d00 * d21 - d01 * d20) / den;
    Some(([a, b, c], ua * (1.0 - v - w) + ub * v + uc * w))
}

/// How much a slab holds: a wedge's half its box, a block's its box, a
#[cfg(test)]
pub(crate) fn volume(block: &Block) -> f32 {
    match &block.look {
        Look::Swept(swept) => {
            let body = &swept.body;
            body.indices
                .chunks(3)
                .map(|t| {
                    let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(body.positions[t[k] as usize]));
                    a.dot(b.cross(c)) / 6.0
                })
                .sum::<f32>()
                .abs()
        }
        Look::Part { wedge: true, .. } => block.size.x * block.size.y * block.size.z / 2.0,
        _ => block.size.x * block.size.y * block.size.z,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gable's two slopes at `pitch` over a ridge along Z at x 0, y 0,
    /// each 4 across and 6 along, as two triangles each.
    fn gable(pitch: f32) -> Vec<[Vec3; 3]> {
        let (run, fall) = (4.0 * pitch.cos(), 4.0 * pitch.sin());
        let r = |x: f32, z: f32| Vec3::new(x, 0.0, z);
        let e = |x: f32, z: f32| Vec3::new(x, -fall, z);
        vec![
            [r(0.0, 0.0), e(-run, 0.0), e(-run, 6.0)],
            [r(0.0, 0.0), e(-run, 6.0), r(0.0, 6.0)],
            [r(0.0, 0.0), r(0.0, 6.0), e(run, 6.0)],
            [r(0.0, 0.0), e(run, 6.0), e(run, 0.0)],
        ]
    }

    fn look() -> Look {
        Look::Part {
            wedge: false,
            material: Material::Slate,
            color: Color3::new(0.5, 0.5, 0.5),
            transparency: 0.0,
            place: None,
            variant: None,
        }
    }

    /// Every corner of the blocks in `out` (models' and wedges' boxes).
    fn reach(out: &[Block]) -> Vec<Vec3> {
        out.iter()
            .flat_map(|block| match &block.look {
                Look::Swept(swept) => swept
                    .body
                    .positions
                    .iter()
                    .map(|p| block.center + block.rotation * Vec3::from(*p))
                    .collect::<Vec<_>>(),
                _ => {
                    let h = block.size / 2.0;
                    [-1.0, 1.0]
                        .into_iter()
                        .flat_map(|x| {
                            [-1.0, 1.0]
                                .into_iter()
                                .flat_map(move |y| [-1.0, 1.0].map(|z| Vec3::new(x, y, z)))
                        })
                        .map(|s| block.center + block.rotation * (s * h))
                        .collect()
                }
            })
            .collect()
    }

    #[test]
    fn a_steep_ridges_slabs_meet_upright_and_neither_comes_up_through_the_other() {
        for degrees in [25.0f32, 45.0, 55.0, 65.0] {
            let pitch = degrees.to_radians();
            let mut out = Vec::new();
            mitred_slabs(&mut out, &gable(pitch), 0.5, &look());
            // The two ridge triangles' slabs are models; the others wedges.
            let models = out
                .iter()
                .filter(|b| matches!(b.look, Look::Swept(_)))
                .count();
            assert!(models >= 2, "{degrees}: {models}");
            for block in &out {
                let side = if block.center.x < 0.0 { -1.0 } else { 1.0 };
                // Nothing of a slope's slab past the ridge's upright plane,
                // nor above its own slope.
                for p in reach(std::slice::from_ref(block)) {
                    if matches!(block.look, Look::Swept(_)) {
                        assert!(p.x * side > -1e-4, "{degrees}: {p} in {}", block.center);
                        assert!(p.y < -p.x.abs() * pitch.tan() + 1e-3, "{degrees}: {p}");
                    }
                }
            }
            // And the two meet on that plane, down to the underside's line
            // under the ridge.
            let deepest = -0.5 / pitch.cos();
            let meeting: Vec<Vec3> = reach(&out)
                .into_iter()
                .filter(|p| p.x.abs() < 1e-4 && (p.y - deepest).abs() < 1e-3)
                .collect();
            assert!(meeting.len() >= 4, "{degrees}: {meeting:?}");
        }
    }

    #[test]
    fn a_slab_square_to_its_slope_at_open_edges_keeps_its_eaves_and_rakes() {
        let pitch = 65f32.to_radians();
        let mut out = Vec::new();
        mitred_slabs(&mut out, &gable(pitch), 0.5, &look());
        let n = Vec3::new(-pitch.sin(), pitch.cos(), 0.0);
        let eave = Vec3::new(-4.0 * pitch.cos(), -4.0 * pitch.sin(), 0.0);
        // The eave's corner on the left: its underside square under it.
        assert!(
            reach(&out)
                .iter()
                .any(|p| p.distance(eave - n * 0.5) < 1e-3),
            "{:?}",
            reach(&out)
        );
        // The ridge's end at the gable: on the upright plane, square to the
        // rake (the gable end, z 0).
        let under = Vec3::new(0.0, -0.5 / pitch.cos(), 0.0);
        assert!(reach(&out).iter().any(|p| p.distance(under) < 1e-3));
    }

    #[test]
    fn a_slope_alone_stays_wedge_pairs() {
        let mut out = Vec::new();
        mitred_slabs(&mut out, &gable(0.6)[..2], 0.5, &look());
        assert_eq!(out.len(), 4);
        assert!(
            out.iter()
                .all(|b| matches!(b.look, Look::Part { wedge: true, .. }))
        );
    }
}
