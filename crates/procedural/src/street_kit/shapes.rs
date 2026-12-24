//! The solids street kit pieces are built of, in a piece's own space:
//! turned shapes ([`lathe`]) for poles, insulators and cans, boxes with
//! their edges cut off ([`bevel_box`]) for arms, cabinets and brackets,
//! and round tubes along a line ([`tube`]) for wires, cables and rails.
//! Each is a `Body` with the convex pieces it collides as (none for the
//! small parts nobody bumps into). [`Place`] carries a piece out into the
//! world.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

/// Units one copy of a texture covers on a kit piece.
const TILE: f64 = 4.0;

/// A piece's place in the world: its origin and its own X, Y and Z
/// there (unit length, square to each other).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub origin: DVec3,
    pub x: DVec3,
    pub y: DVec3,
    pub z: DVec3,
}

impl Place {
    /// Standing upright at `origin`, its X turned to `x` (flattened).
    pub fn upright(origin: DVec3, x: DVec3) -> Place {
        let x = DVec3::new(x.x, 0.0, x.z)
            .try_normalize()
            .unwrap_or(DVec3::X);
        Place {
            origin,
            x,
            y: DVec3::Y,
            z: x.cross(DVec3::Y),
        }
    }

    pub fn point(&self, p: DVec3) -> DVec3 {
        self.origin + self.x * p.x + self.y * p.y + self.z * p.z
    }

    pub fn direction(&self, d: DVec3) -> DVec3 {
        self.x * d.x + self.y * d.y + self.z * d.z
    }

    /// `body` carried from the piece's space into the world.
    pub fn body(&self, body: &Body) -> Body {
        let point = |p: &[f32; 3]| {
            let w = self.point(DVec3::from(p.map(f64::from)));
            [w.x as f32, w.y as f32, w.z as f32]
        };
        Body {
            positions: body.positions.iter().map(point).collect(),
            normals: body
                .normals
                .iter()
                .map(|n| {
                    let w = self.direction(DVec3::from(n.map(f64::from)));
                    [w.x as f32, w.y as f32, w.z as f32]
                })
                .collect(),
            uvs: body.uvs.clone(),
            indices: body.indices.clone(),
            pieces: body
                .pieces
                .iter()
                .map(|piece| piece.iter().map(point).collect())
                .collect(),
        }
    }
}

/// `part`'s triangles and pieces added to `into`.
pub fn add(into: &mut Body, part: Body) {
    let base = into.positions.len() as u32;
    into.positions.extend(part.positions);
    into.normals.extend(part.normals);
    into.uvs.extend(part.uvs);
    into.indices
        .extend(part.indices.into_iter().map(|i| i + base));
    into.pieces.extend(part.pieces);
}

fn push(body: &mut Body, p: DVec3, n: DVec3, uv: [f64; 2]) {
    body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
    body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
    body.uvs.push([uv[0] as f32, uv[1] as f32]);
}

/// A shape turned round an axis from `base` along `axis` (unit), through
/// `rings`: each (distance along the axis, radius), in order. `sides`
/// corners round. A ring of radius 0 closes the shape to a point there;
/// a first or last ring that isn't closes with a flat cap. Its smooth
/// sides break into hard edges where the outline turns sharply, so a
/// skirt's rim reads crisp. `collides`: one convex piece round the whole
/// (its widest ring at each end).
pub fn lathe(base: DVec3, axis: DVec3, rings: &[(f64, f64)], sides: usize, collides: bool) -> Body {
    let mut body = Body::default();
    if rings.len() < 2 || sides < 3 {
        return body;
    }
    let axis = axis.normalize();
    let (u, v) = across(axis);
    let around = |k: usize| {
        let a = std::f64::consts::TAU * k as f64 / sides as f64;
        u * a.cos() + v * a.sin()
    };
    // Each stretch of the outline gets its own corners, so the outline's
    // corners are hard; round the axis the normals are smooth.
    let mut walked = 0.0;
    for pair in rings.windows(2) {
        let ((h0, r0), (h1, r1)) = (pair[0], pair[1]);
        let rise = h1 - h0;
        let out = r1 - r0;
        let length = (rise * rise + out * out).sqrt();
        if length < 1e-9 {
            continue;
        }
        // The outline's normal: out from the axis, tipped by the slope.
        let (n_out, n_up) = (rise / length, -out / length);
        let start = body.positions.len() as u32;
        for k in 0..=sides {
            let dir = around(k % sides);
            let normal = (dir * n_out + axis * n_up).normalize_or_zero();
            let s = k as f64 / sides as f64;
            let girth = std::f64::consts::TAU * r0.max(r1).max(0.05);
            push(
                &mut body,
                base + axis * h0 + dir * r0,
                normal,
                [s * girth / TILE, walked / TILE],
            );
            push(
                &mut body,
                base + axis * h1 + dir * r1,
                normal,
                [s * girth / TILE, (walked + length) / TILE],
            );
        }
        for k in 0..sides as u32 {
            let a = start + 2 * k;
            let (a0, a1, b0, b1) = (a, a + 1, a + 2, a + 3);
            body.indices.extend([a0, b0, b1, a0, b1, a1]);
        }
        walked += length;
    }
    for (end, facing) in [(rings[0], -1.0), (rings[rings.len() - 1], 1.0)] {
        let (h, r) = end;
        if r < 1e-9 {
            continue;
        }
        let normal = axis * facing;
        let center = body.positions.len() as u32;
        push(&mut body, base + axis * h, normal, [0.0, 0.0]);
        for k in 0..sides {
            let dir = around(k);
            let p = base + axis * h + dir * r;
            push(
                &mut body,
                p,
                normal,
                [dir.dot(u) * r / TILE, dir.dot(v) * r / TILE],
            );
        }
        for k in 0..sides as u32 {
            let (a, b) = (center + 1 + k, center + 1 + (k + 1) % sides as u32);
            if facing > 0.0 {
                body.indices.extend([center, a, b]);
            } else {
                body.indices.extend([center, b, a]);
            }
        }
    }
    if collides {
        let (h0, h1) = (rings[0].0, rings[rings.len() - 1].0);
        let widest = rings.iter().map(|r| r.1).fold(0.0, f64::max);
        let mut corners = Vec::new();
        for (h, r) in [
            (h0, rings[0].1.max(widest * 0.5)),
            (h1, rings[rings.len() - 1].1.max(widest * 0.5)),
        ] {
            for k in 0..8 {
                let a = std::f64::consts::TAU * k as f64 / 8.0;
                let p = base + axis * h + (u * a.cos() + v * a.sin()) * r;
                corners.push([p.x as f32, p.y as f32, p.z as f32]);
            }
        }
        body.pieces.push(corners);
    }
    body
}

/// Two unit directions square to `axis` and to each other, so that
/// (first, second, axis) is right-handed.
fn across(axis: DVec3) -> (DVec3, DVec3) {
    let helper = if axis.y.abs() < 0.9 {
        DVec3::Y
    } else {
        DVec3::X
    };
    let u = helper.cross(axis).normalize();
    let v = axis.cross(u);
    (u, v)
}

/// A box at `center` with axes `axes` (unit, square, right-handed) and
/// half its size along each, its twelve edges cut back by `bevel` (a flat
/// chamfer, so it catches the light the way a sawn timber or a pressed
/// steel edge does). `collides`: one convex piece.
pub fn bevel_box(
    center: DVec3,
    axes: [DVec3; 3],
    half: [f64; 3],
    bevel: f64,
    collides: bool,
) -> Body {
    let b = bevel.clamp(0.0, half.iter().copied().fold(f64::MAX, f64::min) * 0.9);
    let mut body = Body::default();
    let world = |l: DVec3| center + axes[0] * l.x + axes[1] * l.y + axes[2] * l.z;
    let mut face = |corners: [DVec3; 4], normal: DVec3| {
        let n = (axes[0] * normal.x + axes[1] * normal.y + axes[2] * normal.z).normalize();
        let start = body.positions.len() as u32;
        // Texture across the face's two longest directions.
        let (e1, e2) = (corners[1] - corners[0], corners[3] - corners[0]);
        for c in corners {
            let d = c - corners[0];
            push(
                &mut body,
                world(c),
                n,
                [
                    d.dot(e1.normalize_or_zero()) / TILE,
                    d.dot(e2.normalize_or_zero()) / TILE,
                ],
            );
        }
        let p: Vec<DVec3> = corners.iter().map(|&c| world(c)).collect();
        // Wind anticlockwise seen from outside.
        if (p[1] - p[0]).cross(p[2] - p[0]).dot(n) >= 0.0 {
            body.indices
                .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        } else {
            body.indices
                .extend([start, start + 2, start + 1, start, start + 3, start + 2]);
        }
    };
    let [hx, hy, hz] = half;
    // The six faces, each inset by the bevel.
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
            let h = [hx, hy, hz];
            let mut corners = [DVec3::ZERO; 4];
            for (k, (a, c)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .into_iter()
                .enumerate()
            {
                let mut l = [0.0; 3];
                l[axis] = sign * h[axis];
                l[i] = a * (h[i] - b);
                l[j] = c * (h[j] - b);
                corners[k] = DVec3::from(l);
            }
            let mut n = [0.0; 3];
            n[axis] = sign;
            face(corners, DVec3::from(n));
        }
    }
    if b > 1e-9 {
        // The twelve chamfers: along each axis, at each of four edges.
        for axis in 0..3 {
            let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
            let h = [hx, hy, hz];
            for (si, sj) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let point = |along: f64, on_i: bool| {
                    let mut l = [0.0; 3];
                    l[axis] = along * (h[axis] - b);
                    if on_i {
                        l[i] = si * h[i];
                        l[j] = sj * (h[j] - b);
                    } else {
                        l[i] = si * (h[i] - b);
                        l[j] = sj * h[j];
                    }
                    DVec3::from(l)
                };
                let mut n = [0.0; 3];
                n[i] = si;
                n[j] = sj;
                face(
                    [
                        point(-1.0, true),
                        point(1.0, true),
                        point(1.0, false),
                        point(-1.0, false),
                    ],
                    DVec3::from(n),
                );
            }
        }
        // The eight corners, each a small triangle.
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    let s = [sx, sy, sz];
                    let corner = |axis: usize| {
                        let mut l = [0.0; 3];
                        for k in 0..3 {
                            l[k] = s[k] * (half[k] - b);
                        }
                        l[axis] = s[axis] * half[axis];
                        world(DVec3::from(l))
                    };
                    let (p0, p1, p2) = (corner(0), corner(1), corner(2));
                    let n = (axes[0] * sx + axes[1] * sy + axes[2] * sz).normalize();
                    let start = body.positions.len() as u32;
                    for p in [p0, p1, p2] {
                        push(&mut body, p, n, [0.0, 0.0]);
                    }
                    if (p1 - p0).cross(p2 - p0).dot(n) >= 0.0 {
                        body.indices.extend([start, start + 1, start + 2]);
                    } else {
                        body.indices.extend([start, start + 2, start + 1]);
                    }
                }
            }
        }
    }
    if collides {
        let mut corners = Vec::new();
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    let p = world(DVec3::new(sx * hx, sy * hy, sz * hz));
                    corners.push([p.x as f32, p.y as f32, p.z as f32]);
                }
            }
        }
        body.pieces.push(corners);
    }
    body
}

/// A box between the corners `a` and `b` (any two opposite ones), square
/// to the kit's axes, its edges bevelled by `bevel`.
pub fn block(a: DVec3, b: DVec3, bevel: f64, collides: bool) -> Body {
    let (min, max) = (a.min(b), a.max(b));
    let half = (max - min) / 2.0;
    bevel_box(
        (min + max) / 2.0,
        [DVec3::X, DVec3::Y, DVec3::Z],
        [half.x, half.y, half.z],
        bevel,
        collides,
    )
}

/// [`block`] between two corners given in metres.
pub fn mbox(a: [f64; 3], b: [f64; 3], bevel: f64, collides: bool) -> Body {
    block(
        DVec3::from(a) / 0.35,
        DVec3::from(b) / 0.35,
        super::m(bevel),
        collides,
    )
}

/// A smooth sheet over a grid of `rows` by `columns` steps, each corner
/// at `at(u, v)` for `u` and `v` from 0 to 1, facing the way
/// (d/du × d/dv) points. For ground-hugging shapes such as a speed hump,
/// and paint laid over one.
pub fn surface(rows: usize, columns: usize, at: impl Fn(f64, f64) -> DVec3) -> Body {
    let mut body = Body::default();
    let (rows, columns) = (rows.max(1), columns.max(1));
    let step = 1e-3;
    let normal = |u: f64, v: f64| {
        let du = at((u + step).min(1.0), v) - at((u - step).max(0.0), v);
        let dv = at(u, (v + step).min(1.0)) - at(u, (v - step).max(0.0));
        du.cross(dv).normalize_or_zero()
    };
    for i in 0..=rows {
        for j in 0..=columns {
            let (u, v) = (i as f64 / rows as f64, j as f64 / columns as f64);
            let p = at(u, v);
            // Where the sheet pinches to a point (a triangle's apex), its
            // way out is read from just inside.
            let mut n = normal(u, v);
            if n == DVec3::ZERO {
                n = normal(u.clamp(0.01, 0.99), v.clamp(0.01, 0.99));
            }
            push(&mut body, p, n, [p.x / TILE, p.z / TILE]);
        }
    }
    let width = columns as u32 + 1;
    for i in 0..rows as u32 {
        for j in 0..columns as u32 {
            let (a, b, c, d) = (
                i * width + j,
                (i + 1) * width + j,
                (i + 1) * width + j + 1,
                i * width + j + 1,
            );
            body.indices.extend([a, b, c, a, c, d]);
        }
    }
    body
}

/// A box from `a` to `b` (its length), `width` across and `depth` deep,
/// its width turned square to `up` as near as the line lets it.
pub fn bar(a: DVec3, b: DVec3, width: f64, depth: f64, up: DVec3, bevel: f64) -> Body {
    let along = (b - a).normalize_or_zero();
    if along == DVec3::ZERO {
        return Body::default();
    }
    let mut side = up.cross(along);
    if side.length_squared() < 1e-9 {
        side = across(along).0;
    }
    let side = side.normalize();
    let top = along.cross(side);
    bevel_box(
        (a + b) / 2.0,
        [side, top, along],
        [width / 2.0, depth / 2.0, (b - a).length() / 2.0],
        bevel,
        false,
    )
}

/// A round tube of `radius` through `points`, `sides` corners round, its
/// rings kept from twisting along the way (each turned from the last), its
/// ends capped. For wires and cables, which nothing collides with.
pub fn tube(points: &[DVec3], radius: f64, sides: usize) -> Body {
    let mut body = Body::default();
    let points: Vec<DVec3> = points
        .iter()
        .copied()
        .fold(Vec::new(), |mut kept: Vec<DVec3>, p| {
            if kept.last().is_none_or(|&q| q.distance(p) > 1e-6) {
                kept.push(p);
            }
            kept
        });
    if points.len() < 2 || sides < 3 {
        return body;
    }
    let n = points.len();
    let tangent = |i: usize| {
        let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)]);
        (b - a).normalize_or_zero()
    };
    let mut u = across(tangent(0)).0;
    let mut walked = 0.0;
    for i in 0..n {
        let t = tangent(i);
        // Turn the last ring's sideways direction square to this tangent.
        u = (u - t * u.dot(t))
            .try_normalize()
            .unwrap_or_else(|| across(t).0);
        let v = t.cross(u);
        if i > 0 {
            walked += points[i].distance(points[i - 1]);
        }
        for k in 0..=sides {
            let a = std::f64::consts::TAU * k as f64 / sides as f64;
            let dir = u * a.cos() + v * a.sin();
            push(
                &mut body,
                points[i] + dir * radius,
                dir,
                [k as f64 / sides as f64, walked / TILE],
            );
        }
    }
    let row = (sides + 1) as u32;
    for i in 0..(n - 1) as u32 {
        for k in 0..sides as u32 {
            let a = i * row + k;
            let (a0, a1, b0, b1) = (a, a + 1, a + row, a + row + 1);
            body.indices.extend([a0, a1, b1, a0, b1, b0]);
        }
    }
    // Caps, so a wire's end into an insulator isn't open.
    for (i, facing) in [(0usize, -1.0), (n - 1, 1.0)] {
        let t = tangent(i) * facing;
        let first = (i * (sides + 1)) as u32;
        let center = body.positions.len() as u32;
        push(&mut body, points[i], t, [0.0, 0.0]);
        for k in 0..sides as u32 {
            let p = DVec3::from(body.positions[(first + k) as usize].map(f64::from));
            push(&mut body, p, t, [0.0, 0.0]);
        }
        for k in 0..sides as u32 {
            let (a, b) = (center + 1 + k, center + 1 + (k + 1) % sides as u32);
            let [pa, pb, pc] =
                [center, a, b].map(|j| DVec3::from(body.positions[j as usize].map(f64::from)));
            if (pb - pa).cross(pc - pa).dot(t) >= 0.0 {
                body.indices.extend([center, a, b]);
            } else {
                body.indices.extend([center, b, a]);
            }
        }
    }
    body
}

/// The outline of a turned shape's skirts (for insulators): `count`
/// sheds of radius `shed` round a core of radius `core`, from height
/// `bottom` to `top`, each shed sloped down to a thin rim.
pub fn sheds(bottom: f64, top: f64, core: f64, shed: f64, count: usize) -> Vec<(f64, f64)> {
    let mut rings = vec![(bottom, core)];
    let step = (top - bottom) / count.max(1) as f64;
    for k in 0..count {
        let h = bottom + step * k as f64;
        rings.push((h + step * 0.15, core));
        rings.push((h + step * 0.2, shed));
        rings.push((h + step * 0.3, shed));
        rings.push((h + step * 0.75, core * 1.05));
    }
    rings.push((top, core));
    rings.push((top + core * 0.4, core * 0.6));
    rings.push((top + core * 0.5, 0.0));
    rings
}

/// A point on a flat outline, as a turned shape's (height, radius).
pub fn rings(outline: &[DVec2]) -> Vec<(f64, f64)> {
    outline.iter().map(|p| (p.y, p.x)).collect()
}
