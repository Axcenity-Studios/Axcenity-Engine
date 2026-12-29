//! The solids structures are built of: sections lofted along a road
//! ([`loft`]), boxes between two points ([`member`]) and upright prisms
//! ([`prism`]), each a `Body` with the convex pieces it collides as.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

/// Units one copy of a texture covers on a structure.
pub(crate) const TILE: f64 = 6.0;
/// How many of a loft's stretches one collision piece covers.
const PIECE_RUN: usize = 4;

/// A place along a road's line: its point, the way the road runs there
/// and its right (both flat and unit length), and how far along the line
/// it is, seen from above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub at: DVec3,
    pub way: DVec3,
    pub right: DVec3,
    pub along: f64,
}

impl Frame {
    /// The same frame `by` units further along its way (back if negative).
    pub fn moved(self, by: f64) -> Frame {
        Frame {
            at: self.at + self.way * by,
            along: self.along + by,
            ..self
        }
    }

    /// The world point `x` units to the right of it and `y` above its
    /// point.
    pub fn point(&self, x: f64, y: f64) -> DVec3 {
        self.at + self.right * x + DVec3::Y * y
    }
}

/// The right of a way along the ground: a sweep's X.
pub(crate) fn right_of(way: DVec3) -> DVec3 {
    DVec3::new(-way.z, 0.0, way.x)
}

/// A frame at every point of `line` (open).
pub(crate) fn frames(line: &[DVec3]) -> Vec<Frame> {
    let n = line.len();
    let mut along = 0.0;
    (0..n)
        .map(|i| {
            if i > 0 {
                along += flat(line[i - 1], line[i]);
            }
            let (before, after) = (line[i.saturating_sub(1)], line[(i + 1).min(n - 1)]);
            let way = DVec3::new(after.x - before.x, 0.0, after.z - before.z)
                .try_normalize()
                .unwrap_or(DVec3::X);
            Frame {
                at: line[i],
                way,
                right: right_of(way),
                along,
            }
        })
        .collect()
}

/// Units between two points seen from above.
pub(crate) fn flat(a: DVec3, b: DVec3) -> f64 {
    DVec2::new(b.x - a.x, b.z - a.z).length()
}

/// The frame `along` units along `frames` (in order), between its frames;
/// past either end, carried on straight.
pub(crate) fn frame_at(frames: &[Frame], along: f64) -> Frame {
    let first = frames[0];
    if along <= first.along || frames.len() == 1 {
        return first.moved(along - first.along);
    }
    let k = frames.partition_point(|f| f.along < along);
    if k >= frames.len() {
        let last = frames[frames.len() - 1];
        return last.moved(along - last.along);
    }
    let (a, b) = (frames[k - 1], frames[k]);
    let t = if b.along > a.along {
        (along - a.along) / (b.along - a.along)
    } else {
        0.0
    };
    let way = a.way.lerp(b.way, t).try_normalize().unwrap_or(a.way);
    Frame {
        at: a.at.lerp(b.at, t),
        way,
        right: right_of(way),
        along,
    }
}

/// Frames from `from` to `to` units along `frames`, about `spacing`
/// apart, with one exactly at each of `stops` between them.
pub(crate) fn resample(
    frames: &[Frame],
    from: f64,
    to: f64,
    spacing: f64,
    stops: &[f64],
) -> Vec<Frame> {
    let steps = ((to - from) / spacing).ceil().max(1.0) as usize;
    let mut at: Vec<f64> = (0..=steps)
        .map(|k| from + (to - from) * k as f64 / steps as f64)
        .chain(stops.iter().copied().filter(|&s| s > from && s < to))
        .collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    at.into_iter().map(|a| frame_at(frames, a)).collect()
}

fn push(body: &mut Body, p: DVec3, normal: DVec3, uv: [f64; 2]) {
    body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
    body.normals
        .push([normal.x as f32, normal.y as f32, normal.z as f32]);
    body.uvs.push([uv[0] as f32, uv[1] as f32]);
}

/// Adds the flat polygon `points` (convex, in order either way round),
/// facing away from `inside`.
fn face(body: &mut Body, points: &[DVec3], inside: DVec3, uv: impl Fn(DVec3) -> [f64; 2]) {
    if points.len() < 3 {
        return;
    }
    let mut normal = DVec3::ZERO;
    for k in 1..points.len() - 1 {
        normal += (points[k] - points[0]).cross(points[k + 1] - points[0]);
    }
    if normal.length_squared() < 1e-14 {
        return;
    }
    let middle = points.iter().copied().sum::<DVec3>() / points.len() as f64;
    let flip = normal.dot(middle - inside) < 0.0;
    let normal = if flip { -normal } else { normal }.normalize();
    let base = body.positions.len() as u32;
    for &p in points {
        push(body, p, normal, uv(p));
    }
    let n = points.len() as u32;
    for k in 1..n - 1 {
        let tri = if flip {
            [base, base + k + 1, base + k]
        } else {
            [base, base + k, base + k + 1]
        };
        body.indices.extend(tri);
    }
}

/// A solid of six four-cornered faces: `ends[0]` and `ends[1]` are its
/// two end faces (corners in the same order round each), joined side by
/// side, colliding as one convex piece. Each face's picture is laid
/// square to the axis it faces most nearly, as a cut stone's is.
pub(crate) fn hexahedron(ends: [[DVec3; 4]; 2]) -> Body {
    let mut body = Body::default();
    let middle = ends.iter().flatten().copied().sum::<DVec3>() / 8.0;
    let mut quads = vec![ends[0].to_vec(), ends[1].to_vec()];
    for k in 0..4 {
        let j = (k + 1) % 4;
        quads.push(vec![ends[0][k], ends[0][j], ends[1][j], ends[1][k]]);
    }
    for quad in quads {
        let normal = (quad[2] - quad[0]).cross(quad[3] - quad[1]).abs();
        let uv = move |w: DVec3| {
            if normal.x >= normal.y && normal.x >= normal.z {
                [w.z / TILE, -w.y / TILE]
            } else if normal.z >= normal.y {
                [w.x / TILE, -w.y / TILE]
            } else {
                [w.x / TILE, w.z / TILE]
            }
        };
        face(&mut body, &quad, middle, uv);
    }
    body.pieces.push(
        ends.iter()
            .flatten()
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
    );
    body
}

/// Adds the flat polygon `points` (convex, in order either way round),
/// facing up.
pub(crate) fn upward(body: &mut Body, points: &[DVec3]) {
    let middle = points.iter().copied().sum::<DVec3>() / points.len().max(1) as f64;
    face(body, points, middle - DVec3::Y, |w| {
        [w.x / TILE, w.z / TILE]
    });
}

/// `points` (a convex polygon, in order) as one face, toward `toward`.
pub(crate) fn facing(body: &mut Body, points: &[DVec3], toward: DVec3) {
    let middle = points.iter().copied().sum::<DVec3>() / points.len().max(1) as f64;
    face(body, points, middle - toward, |w| [w.x / TILE, w.z / TILE]);
}

/// Moves `p` by up to `amount` in each direction, by a hash of where it
/// is, so the same point always moves the same way: rough stone that
/// stays closed where its faces meet.
fn jittered(p: DVec3, amount: f64) -> DVec3 {
    if amount <= 0.0 {
        return p;
    }
    let key = |v: f64| (v * 8.0).round() as i64 as u64;
    let mut h = key(p.x).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ key(p.y).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ key(p.z).wrapping_mul(0x1656_67B1_9E37_79F9);
    let mut unit = || {
        h ^= h >> 31;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 29;
        (h >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    };
    let (x, y, z) = (unit(), unit(), unit());
    p + DVec3::new(x * 0.6, y, z * 0.6) * amount
}

/// A solid through `sections`, one for each of `frames`: each a convex
/// outline across the road (X right of the frame's point, Y up from it),
/// all with as many corners, joined by flat faces and closed at both
/// ends. `rough` moves every corner by up to that many units (stone).
pub(crate) fn loft(frames: &[Frame], sections: &[Vec<DVec2>], rough: f64) -> Body {
    let mut body = Body::default();
    let n = frames.len().min(sections.len());
    if n < 2 {
        return body;
    }
    let m = sections[0].len();
    if m < 3 || sections[..n].iter().any(|s| s.len() != m) {
        return body;
    }
    let world: Vec<Vec<DVec3>> = (0..n)
        .map(|k| {
            sections[k]
                .iter()
                .map(|s| jittered(frames[k].point(s.x, s.y), rough))
                .collect()
        })
        .collect();
    let middles: Vec<DVec3> = world
        .iter()
        .map(|ring| ring.iter().copied().sum::<DVec3>() / m as f64)
        .collect();
    // Round each section, U along the road and V round the outline (as
    // the first section measures it). Each side's V is pinned at its
    // higher end and runs its own length down from there at each frame,
    // so where a section changes (a wall whose foot steps down onto a
    // pier) its texture neither slides nor stretches.
    let mut starts = Vec::with_capacity(m);
    let mut v = 0.0;
    for j in 0..m {
        let side = sections[0][j].distance(sections[0][(j + 1) % m]);
        starts.push((v, side, sections[0][j].y >= sections[0][(j + 1) % m].y));
        v += side;
    }
    let side_v = |k: usize, j: usize| {
        let (start, first, high_first) = starts[j];
        let side = sections[k][j].distance(sections[k][(j + 1) % m]);
        if high_first {
            (start / TILE, (start + side) / TILE)
        } else {
            ((start + first - side) / TILE, (start + first) / TILE)
        }
    };
    // Each side's U runs as far as its pinned (higher) corner travels, so
    // a side that climbs steeply between frames (an arch's soffit near its
    // springing, the face where a wall's foot steps down onto a pier) has
    // its texture its true length instead of streaked across it; a side
    // whose higher corner runs level keeps U along the road.
    let mut along = vec![vec![frames[0].along; m]; n];
    for j in 0..m {
        let pinned = if starts[j].2 { j } else { (j + 1) % m };
        for k in 1..n {
            let at = |k: usize| frames[k].point(sections[k][pinned].x, sections[k][pinned].y);
            let step = at(k).distance(at(k - 1));
            along[k][j] = along[k - 1][j] + step.max(frames[k].along - frames[k - 1].along);
        }
    }
    for k in 0..n - 1 {
        let inside = (middles[k] + middles[k + 1]) / 2.0;
        for j in 0..m {
            let j2 = (j + 1) % m;
            let quad = [world[k][j], world[k][j2], world[k + 1][j2], world[k + 1][j]];
            let (u0, u1) = (along[k][j] / TILE, along[k + 1][j] / TILE);
            let ((v0, v1), (w0, w1)) = (side_v(k, j), side_v(k + 1, j));
            let mut normal = (quad[1] - quad[0]).cross(quad[2] - quad[0])
                + (quad[2] - quad[0]).cross(quad[3] - quad[0]);
            if normal.length_squared() < 1e-14 {
                continue;
            }
            let middle = quad.iter().copied().sum::<DVec3>() / 4.0;
            let flip = normal.dot(middle - inside) < 0.0;
            if flip {
                normal = -normal;
            }
            let normal = normal.normalize();
            let base = body.positions.len() as u32;
            for (p, uv) in quad.iter().zip([[u0, v0], [u0, v1], [u1, w1], [u1, w0]]) {
                push(&mut body, *p, normal, uv);
            }
            let tris = if flip {
                [0, 2, 1, 0, 3, 2]
            } else {
                [0, 1, 2, 0, 2, 3]
            };
            body.indices.extend(tris.map(|i| base + i));
        }
    }
    // The two ends.
    for (k, other) in [(0, 1), (n - 1, n - 2)] {
        let (right, up) = (frames[k].right, DVec3::Y);
        let origin = frames[k].at;
        face(&mut body, &world[k], middles[other], |p| {
            let d = p - origin;
            [d.dot(right) / TILE, d.dot(up) / TILE]
        });
    }
    // Collision: a few stretches at a time, each a convex hull.
    let mut k = 0;
    while k < n - 1 {
        let end = (k + PIECE_RUN).min(n - 1);
        let hull: Vec<[f32; 3]> = world[k..=end]
            .iter()
            .flatten()
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect();
        body.pieces.push(hull);
        k = end;
    }
    body
}

/// A square box `width` across and `depth` deep from `a` to `b`, its
/// depth as near upright as its way lets it be: a steel member, a cable
/// or a hanger.
pub(crate) fn member(a: DVec3, b: DVec3, width: f64, depth: f64) -> Body {
    let length = a.distance(b);
    if length < 1e-6 {
        return Body::default();
    }
    let along = (b - a) / length;
    let reference = if along.y.abs() > 0.95 {
        DVec3::X
    } else {
        DVec3::Y
    };
    let up = (reference - along * along.dot(reference)).normalize();
    let side = up.cross(along);
    crate::road_props::cuboid(
        (a + b) / 2.0,
        [side, up, along],
        [width / 2.0, depth / 2.0, length / 2.0],
    )
}

/// A box at `center` square to a road with `right` across it: X across,
/// Y up and Z along it, `half` its half size along each.
pub(crate) fn block(center: DVec3, right: DVec3, half: [f64; 3]) -> Body {
    let along = right.cross(DVec3::Y).normalize_or_zero();
    crate::road_props::cuboid(center, [right, DVec3::Y, along], half)
}

/// An upright prism: `outline` (convex, world X and Z) from `bottom` up to
/// `top`.
pub(crate) fn prism(outline: &[DVec2], bottom: f64, top: f64) -> Body {
    let mut body = Body::default();
    let n = outline.len();
    if n < 3 || top <= bottom {
        return body;
    }
    let at = |p: DVec2, y: f64| DVec3::new(p.x, y, p.y);
    let middle = outline.iter().copied().sum::<DVec2>() / n as f64;
    let inside = at(middle, (bottom + top) / 2.0);
    let mut v = 0.0;
    for j in 0..n {
        let (p, q) = (outline[j], outline[(j + 1) % n]);
        let side = p.distance(q);
        let quad = [at(p, bottom), at(q, bottom), at(q, top), at(p, top)];
        let (v0, v1) = (v, v + side);
        v += side;
        face(&mut body, &quad, inside, |w| {
            let along = if w.x == p.x && w.z == p.y { v0 } else { v1 };
            [along / TILE, w.y / TILE]
        });
    }
    let bottoms: Vec<DVec3> = outline.iter().map(|&p| at(p, bottom)).collect();
    let tops: Vec<DVec3> = outline.iter().map(|&p| at(p, top)).collect();
    face(&mut body, &bottoms, inside, |w| [w.x / TILE, w.z / TILE]);
    face(&mut body, &tops, inside, |w| [w.x / TILE, w.z / TILE]);
    body.pieces.push(
        bottoms
            .iter()
            .chain(&tops)
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
    );
    body
}

/// An upright round column of `radius` round `center` (world X, Z) from
/// `bottom` up to `top`: its side shaded smooth (each edge's normal points
/// straight out from the middle), so it reads round rather than as facets,
/// with flat caps. It collides as a 16-sided prism.
pub(crate) fn cylinder(center: DVec2, radius: f64, bottom: f64, top: f64) -> Body {
    const SIDES: usize = 32;
    let mut body = Body::default();
    if top <= bottom || radius <= 0.0 {
        return body;
    }
    let at = |p: DVec2, y: f64| DVec3::new(p.x, y, p.y);
    let ring = |k: usize| {
        let a = std::f64::consts::TAU * k as f64 / SIDES as f64;
        DVec2::new(a.cos(), a.sin())
    };
    let base = body.positions.len() as u32;
    for k in 0..=SIDES {
        let out = ring(k);
        let p = center + out * radius;
        let u = std::f64::consts::TAU * radius * k as f64 / SIDES as f64 / TILE;
        let normal = DVec3::new(out.x, 0.0, out.y);
        push(&mut body, at(p, bottom), normal, [u, bottom / TILE]);
        push(&mut body, at(p, top), normal, [u, top / TILE]);
    }
    for k in 0..SIDES as u32 {
        let (b0, t0, b1, t1) = (
            base + 2 * k,
            base + 2 * k + 1,
            base + 2 * k + 2,
            base + 2 * k + 3,
        );
        // Outward-facing, counter-clockwise seen from outside.
        body.indices.extend([b0, t0, b1, b1, t0, t1]);
    }
    let outline: Vec<DVec2> = (0..SIDES).map(|k| center + ring(k) * radius).collect();
    let inside = at(center, (bottom + top) / 2.0);
    let bottoms: Vec<DVec3> = outline.iter().map(|&p| at(p, bottom)).collect();
    let tops: Vec<DVec3> = outline.iter().map(|&p| at(p, top)).collect();
    face(&mut body, &bottoms, inside, |w| [w.x / TILE, w.z / TILE]);
    face(&mut body, &tops, inside, |w| [w.x / TILE, w.z / TILE]);
    let hull = round(center, radius, 16);
    body.pieces.push(
        hull.iter()
            .flat_map(|&p| [at(p, bottom), at(p, top)])
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
    );
    body
}

/// A regular `sides`-gon of `radius` round `center` (world X, Z).
pub(crate) fn round(center: DVec2, radius: f64, sides: usize) -> Vec<DVec2> {
    (0..sides)
        .map(|k| {
            let a = std::f64::consts::TAU * (k as f64 + 0.5) / sides as f64;
            center + DVec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// A rectangle across a road: X from `left` to `right`, Y from `bottom`
/// to `top`.
pub(crate) fn rect(left: f64, right: f64, bottom: f64, top: f64) -> Vec<DVec2> {
    vec![
        DVec2::new(left, bottom),
        DVec2::new(right, bottom),
        DVec2::new(right, top),
        DVec2::new(left, top),
    ]
}

/// `section` mirrored to the road's left.
pub(crate) fn mirrored(section: &[DVec2]) -> Vec<DVec2> {
    section
        .iter()
        .rev()
        .map(|p| DVec2::new(-p.x, p.y))
        .collect()
}

/// Adds `part` to `into`.
pub(crate) fn add(into: &mut Body, part: Body) {
    let base = into.positions.len() as u32;
    into.positions.extend(part.positions);
    into.normals.extend(part.normals);
    into.uvs.extend(part.uvs);
    into.indices
        .extend(part.indices.into_iter().map(|i| i + base));
    into.pieces.extend(part.pieces);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cylinder_is_shaded_round_and_faces_out() {
        let center = DVec2::new(3.0, -2.0);
        let body = cylinder(center, 1.5, 0.0, 10.0);
        let mut side_normals = Vec::new();
        for (p, n) in body.positions.iter().zip(&body.normals) {
            if n[1].abs() > 0.5 {
                continue;
            }
            // Each side normal points straight out from the axis.
            let out =
                DVec2::new(f64::from(p[0]) - center.x, f64::from(p[2]) - center.y).normalize();
            let n = DVec2::new(f64::from(n[0]), f64::from(n[2]));
            assert!(out.dot(n) > 0.999, "{out} {n}");
            side_normals.push(n);
        }
        // Far more directions than a 16-gon's flat faces would give.
        side_normals.sort_by(|a, b| a.x.total_cmp(&b.x));
        side_normals.dedup_by(|a, b| a.distance(*b) < 1e-4);
        assert!(side_normals.len() >= 32, "{}", side_normals.len());
        // Every triangle winds to face away from the axis or the caps' middle.
        let at = |i: u32| {
            let p = body.positions[i as usize];
            DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]))
        };
        let middle = DVec3::new(center.x, 5.0, center.y);
        for tri in body.indices.chunks(3) {
            let (a, b, c) = (at(tri[0]), at(tri[1]), at(tri[2]));
            let facing = (b - a).cross(c - a);
            assert!(facing.dot((a + b + c) / 3.0 - middle) > 0.0);
        }
        assert_eq!(body.pieces.len(), 1);
    }

    #[test]
    fn a_wall_whose_foot_steps_down_keeps_its_texture_still_and_unstretched() {
        // A wall along X whose foot drops from 5 under its top to 30 under
        // it in one step, as an arch's spandrel meets a pier.
        let frames = frames(&[DVec3::ZERO, DVec3::new(2.0, 0.0, 0.0)]);
        let sections = [rect(-1.0, 1.0, -5.0, 0.0), rect(-1.0, 1.0, -30.0, 0.0)];
        let body = loft(&frames, &sections, 0.0);
        // Each side face's corners: (height, V) at the near and far frame.
        let mut sides = Vec::new();
        for quad in body.positions.chunks(4).zip(body.uvs.chunks(4)) {
            let (p, uv) = quad;
            if p.len() < 4 || (p[0][2] - p[1][2]).abs() > 1e-4 {
                continue;
            }
            sides.push((p.to_vec(), uv.to_vec()));
        }
        assert!(!sides.is_empty());
        for (p, uv) in sides {
            // V spans each edge's own height at each frame, and the top's V
            // is the same at both frames.
            for (a, b) in [(0, 1), (3, 2)] {
                let dv = (uv[a][1] - uv[b][1]).abs() * TILE as f32;
                let dy = (p[a][1] - p[b][1]).abs();
                assert!((dv - dy).abs() < 1e-3, "{dv} {dy}");
            }
            let top = |a: usize, b: usize| {
                if p[a][1] > p[b][1] {
                    uv[a][1]
                } else {
                    uv[b][1]
                }
            };
            assert!((top(0, 1) - top(3, 2)).abs() < 1e-4, "{uv:?}");
        }
    }
}
