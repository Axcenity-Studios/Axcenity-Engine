//! What ivy grows over: the triangles of the parts it was grown on, in a
//! grid of cells so the nearest point and a short ray are quick to find.

use std::collections::HashMap;

use glam::Vec3;

/// The grid's cell, in units: about the length of a few growth steps.
const CELL: f32 = 0.75;

#[derive(Clone, Copy, Debug)]
struct Tri {
    a: Vec3,
    b: Vec3,
    c: Vec3,
    normal: Vec3,
}

/// A point on the surface and which way the surface faces there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub point: Vec3,
    pub normal: Vec3,
    /// How far it is from where it was looked for.
    pub distance: f32,
}

/// The triangles ivy can grow on.
#[derive(Clone, Debug, Default)]
pub struct Surface {
    tris: Vec<Tri>,
    cells: HashMap<(i32, i32, i32), Vec<u32>>,
    min: Vec3,
    max: Vec3,
}

fn cell_of(p: Vec3) -> (i32, i32, i32) {
    let c = (p / CELL).floor();
    (c.x as i32, c.y as i32, c.z as i32)
}

impl Surface {
    /// The surface of `triangles` (corners in units, wound so their front
    /// faces out). Triangles with no area are left out.
    pub fn new(triangles: &[[Vec3; 3]]) -> Surface {
        let mut surface = Surface {
            min: Vec3::splat(f32::MAX),
            max: Vec3::splat(f32::MIN),
            ..Surface::default()
        };
        for &[a, b, c] in triangles {
            let cross = (b - a).cross(c - a);
            if !cross.is_finite() || cross.length_squared() < 1e-10 {
                continue;
            }
            let index = surface.tris.len() as u32;
            surface.tris.push(Tri {
                a,
                b,
                c,
                normal: cross.normalize(),
            });
            let low = a.min(b).min(c);
            let high = a.max(b).max(c);
            surface.min = surface.min.min(low);
            surface.max = surface.max.max(high);
            let (l, h) = (cell_of(low), cell_of(high));
            for x in l.0..=h.0 {
                for y in l.1..=h.1 {
                    for z in l.2..=h.2 {
                        // A cell the triangle's plane passes well clear of
                        // never needs it.
                        let middle = (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * CELL;
                        if (middle - a).dot(cross.normalize()).abs() > CELL {
                            continue;
                        }
                        surface.cells.entry((x, y, z)).or_default().push(index);
                    }
                }
            }
        }
        surface
    }

    /// Whether it has no triangles.
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// The box round every triangle.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.min, self.max)
    }

    /// Each triangle's corners and normal, in order.
    pub fn triangles(&self) -> impl Iterator<Item = ([Vec3; 3], Vec3)> + '_ {
        self.tris.iter().map(|t| ([t.a, t.b, t.c], t.normal))
    }

    /// The triangles in the cells within `reach` of `p`, each once, in
    /// order.
    fn near(&self, p: Vec3, reach: f32) -> Vec<u32> {
        let (l, h) = (cell_of(p - reach), cell_of(p + reach));
        let mut found = Vec::new();
        for x in l.0..=h.0 {
            for y in l.1..=h.1 {
                for z in l.2..=h.2 {
                    if let Some(list) = self.cells.get(&(x, y, z)) {
                        found.extend_from_slice(list);
                    }
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The nearest point of the surface to `p`, if one is within `reach`.
    /// Of two about as near (an edge), the one facing most along `prefer`.
    pub fn nearest(&self, p: Vec3, reach: f32, prefer: Vec3) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        for index in self.near(p, reach) {
            let t = self.tris[index as usize];
            let point = closest_on_triangle(p, t.a, t.b, t.c);
            let distance = point.distance(p);
            if distance > reach {
                continue;
            }
            let better = match best {
                None => true,
                Some(old) => {
                    if (distance - old.distance).abs() < 1e-4 {
                        t.normal.dot(prefer) > old.normal.dot(prefer)
                    } else {
                        distance < old.distance
                    }
                }
            };
            if better {
                best = Some(Hit {
                    point,
                    normal: t.normal,
                    distance,
                });
            }
        }
        best
    }

    /// The first front face the segment from `from`, `length` along `dir`
    /// (a unit vector), runs into: where it hits and the face's normal.
    /// It walks the grid's cells along the segment, so a long ray costs
    /// only the cells it passes.
    pub fn ray(&self, from: Vec3, dir: Vec3, length: f32) -> Option<Hit> {
        self.ray_faces(from, dir, length, false)
    }

    /// Whether `p` is inside the surface's solids: looking out level
    /// four ways, at least three first meet a face from behind (within
    /// `reach`). One way can tie on two faces where two parts meet, so
    /// three of four is enough.
    pub fn inside(&self, p: Vec3, reach: f32) -> bool {
        [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
            .iter()
            .filter(|&&dir| {
                self.ray_faces(p, dir, reach, true)
                    .is_some_and(|hit| hit.normal.dot(dir) > 0.0)
            })
            .count()
            >= 3
    }

    /// [`ray`](Self::ray), meeting faces from behind too when `backs`.
    fn ray_faces(&self, from: Vec3, dir: Vec3, length: f32, backs: bool) -> Option<Hit> {
        let mut cell = cell_of(from);
        let step = |d: f32| if d > 0.0 { 1 } else { -1 };
        let steps = (step(dir.x), step(dir.y), step(dir.z));
        let boundary = |c: i32, d: f32| {
            if d > 0.0 {
                (c + 1) as f32 * CELL
            } else {
                c as f32 * CELL
            }
        };
        let next = |c: i32, p: f32, d: f32| {
            if d.abs() < 1e-9 {
                f32::INFINITY
            } else {
                (boundary(c, d) - p) / d
            }
        };
        let mut t_max = Vec3::new(
            next(cell.0, from.x, dir.x),
            next(cell.1, from.y, dir.y),
            next(cell.2, from.z, dir.z),
        );
        let delta = Vec3::new(
            if dir.x.abs() < 1e-9 {
                f32::INFINITY
            } else {
                CELL / dir.x.abs()
            },
            if dir.y.abs() < 1e-9 {
                f32::INFINITY
            } else {
                CELL / dir.y.abs()
            },
            if dir.z.abs() < 1e-9 {
                f32::INFINITY
            } else {
                CELL / dir.z.abs()
            },
        );
        let mut entered = 0.0_f32;
        let mut best: Option<Hit> = None;
        while entered <= length {
            let leave = t_max.min_element().min(length);
            if let Some(list) = self.cells.get(&cell) {
                for &index in list {
                    let t = self.tris[index as usize];
                    // Only faces met from the front: ivy creeping along a
                    // face never runs into its own face's back.
                    if !backs && t.normal.dot(dir) >= -1e-4 {
                        continue;
                    }
                    if let Some(distance) = ray_triangle(from, dir, t.a, t.b, t.c)
                        && distance <= length
                        && best.is_none_or(|old| distance < old.distance)
                    {
                        best = Some(Hit {
                            point: from + dir * distance,
                            normal: t.normal,
                            distance,
                        });
                    }
                }
            }
            // A hit inside the cells walked so far can't be beaten further on.
            if best.is_some_and(|hit| hit.distance <= leave) {
                return best;
            }
            if t_max.x <= t_max.y && t_max.x <= t_max.z {
                cell.0 += steps.0;
                entered = t_max.x;
                t_max.x += delta.x;
            } else if t_max.y <= t_max.z {
                cell.1 += steps.1;
                entered = t_max.y;
                t_max.y += delta.y;
            } else {
                cell.2 += steps.2;
                entered = t_max.z;
                t_max.z += delta.z;
            }
        }
        best
    }

    /// Only the faces of `triangles` that look out into the open. A face
    /// is left out when it's inside another part (its way out meets a face
    /// from behind: the end of a wall buried in the wall it butts against),
    /// when it faces another face closer than [`NEAR`] (the sides of a
    /// narrow gap), or when every way out, straight and tilted four ways,
    /// meets a face within `reach` (a closed room's inside). A wall facing
    /// another building across a street keeps its face: the sky is open
    /// above the street.
    pub fn open_faces(triangles: &[[Vec3; 3]], reach: f32) -> Vec<[Vec3; 3]> {
        let all = Surface::new(triangles);
        triangles
            .iter()
            .copied()
            .filter(|&[a, b, c]| {
                let cross = (b - a).cross(c - a);
                if cross.length_squared() < 1e-10 {
                    return false;
                }
                let normal = cross.normalize();
                let from = (a + b + c) / 3.0 + normal * 0.02;
                match all.ray_faces(from, normal, reach, true) {
                    None => return true,
                    Some(hit) if hit.normal.dot(normal) > 0.0 || hit.distance < NEAR => {
                        return false;
                    }
                    Some(_) => {}
                }
                let side = normal.any_orthonormal_vector();
                let other = normal.cross(side);
                let tilted = [side, -side, other, -other].map(|t| (normal + t).normalize());
                tilted
                    .iter()
                    .any(|&dir| all.ray_faces(from, dir, reach, true).is_none())
            })
            .collect()
    }
}

/// Faces closer than this, face to face, are a gap ivy doesn't grow into
/// (in units, about 2.8 m).
pub const NEAR: f32 = 8.0;

/// The point of triangle `a b c` nearest `p` (Ericson, Real-Time Collision
/// Detection, 5.1.5).
pub fn closest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denominator = 1.0 / (va + vb + vc);
    a + ab * (vb * denominator) + ac * (vc * denominator)
}

/// How far along `dir` from `from` the ray meets triangle `a b c`
/// (Möller–Trumbore), if it does.
fn ray_triangle(from: Vec3, dir: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let e1 = b - a;
    let e2 = c - a;
    let h = dir.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-9 {
        return None;
    }
    let f = 1.0 / det;
    let s = from - a;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = f * dir.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = f * e2.dot(q);
    (t > 1e-5).then_some(t)
}
