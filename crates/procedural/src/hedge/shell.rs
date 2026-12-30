//! A clipped hedge's shape: a box with its top's edges (and its ends'
//! upright edges) rounded, a little narrower at the top than the foot as
//! hedges are cut to shed snow and let light down their sides, and soft
//! bulges where it grew back unevenly since it was cut. The shell is that
//! surface as a grid on each of the box's faces but its bottom; the same
//! points carry the sprigs (`sprigs.rs`).

use glam::Vec3;

use super::{HedgeMesh, HedgeRecipe, LookShape};

/// How much narrower the top is than the foot (a share of the depth).
const BATTER: f32 = 0.05;
/// How deep a hollow sinks into the hedge, in sprig lengths.
const HOLLOW_DEPTH: f32 = 0.5;
/// The shell faces less up than this (the cosine of its slope) are its
/// sides, in shade under the top ([`super::side_material`]).
const SIDE_FROM: f32 = 0.45;
/// How deep a spiral's groove cuts in, as a share of the cone's radius: a
/// coil about as deep as it is tall (cut to the stem, five turns read as a
/// thin flange wound round it; at 0.8 over most of three turns, as one fat
/// twist).
const SPIRAL_DEPTH: f32 = 0.66;
/// How much of a turn the ribbon's round back takes up; the gap the rest.
const SPIRAL_RIBBON: f32 = 0.8;
/// How much larger the bulges are a season after a clip.
const GROWN_BULGE: f32 = 1.8;

/// One face of the box, by where it lies: a point on it is `origin + a *
/// along + b * up`, for `a` and `b` in their ranges (units, from the box's
/// middle).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    pub origin: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    pub a: (f32, f32),
    pub b: (f32, f32),
    /// Which way out it faces.
    pub out: Vec3,
    /// Its number, for the seeds of what stands on it.
    pub index: u64,
}

/// What the clipped surface is cut to inside its box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Solid {
    /// A hedge: the box with its top's edges rounded.
    Block,
    /// A ball (an ellipsoid filling the box).
    Ball,
    /// A cone, its shoulder at the foot and its tip rounded.
    Cone,
    /// A cone with a groove wound round it `turns` times, so what's left
    /// is a round-backed ribbon spiralling up a bare stem.
    Spiral { turns: f32 },
}

/// The shape a recipe gives a box.
pub(crate) struct Form {
    pub shape: LookShape,
    pub size: Vec3,
    /// How far its start and its end reach past a corner where they meet
    /// another run (`along.rs`), 0 at an open end. Such an end lies inside
    /// the other run: it is square, narrows toward the top as the other
    /// run's side does and only dents, so none of it shows through that
    /// side but in its hollows.
    pub corner_ends: (f32, f32),
    pub solid: Solid,
    half: Vec3,
    radius: f32,
    bulge: f32,
    seed: u32,
}

impl Form {
    pub(crate) fn new(recipe: &HedgeRecipe, size: Vec3) -> Form {
        let shape = recipe.look.shape();
        let half = size / 2.0;
        let radius = (recipe.round.clamp(0.0, 1.0) * half.y.min(half.z)).min(half.x) * 0.98;
        let bulge = shape.bulge * (1.0 + GROWN_BULGE * recipe.growth.clamp(0.0, 1.0));
        Form {
            shape,
            size,
            corner_ends: (0.0, 0.0),
            solid: Solid::Block,
            half,
            radius,
            bulge,
            seed: recipe.seed,
        }
    }

    /// The box's faces between `x0` and `x1` along its length; its ends'
    /// too when `first` and `last`. The bottom has none: it stands on the
    /// ground.
    pub(crate) fn faces(&self, (x0, x1, first, last): (f32, f32, bool, bool)) -> Vec<Face> {
        let h = self.half;
        if self.solid != Solid::Block {
            return self.solid_faces();
        }
        let mut faces = vec![
            Face {
                origin: Vec3::new(0.0, 0.0, h.z),
                along: Vec3::X,
                up: Vec3::Y,
                a: (x0, x1),
                b: (-h.y, h.y),
                out: Vec3::Z,
                index: 0,
            },
            Face {
                origin: Vec3::new(0.0, 0.0, -h.z),
                along: Vec3::X,
                up: Vec3::Y,
                a: (x0, x1),
                b: (-h.y, h.y),
                out: Vec3::NEG_Z,
                index: 1,
            },
            Face {
                origin: Vec3::new(0.0, h.y, 0.0),
                along: Vec3::X,
                up: Vec3::Z,
                a: (x0, x1),
                b: (-h.z, h.z),
                out: Vec3::Y,
                index: 2,
            },
        ];
        if first {
            faces.push(Face {
                origin: Vec3::new(-h.x, 0.0, 0.0),
                along: Vec3::Z,
                up: Vec3::Y,
                a: (-h.z, h.z),
                b: (-h.y, h.y),
                out: Vec3::NEG_X,
                index: 3,
            });
        }
        if last {
            faces.push(Face {
                origin: Vec3::new(h.x, 0.0, 0.0),
                along: Vec3::Z,
                up: Vec3::Y,
                a: (-h.z, h.z),
                b: (-h.y, h.y),
                out: Vec3::X,
                index: 4,
            });
        }
        faces
    }

    /// A topiary shape's faces: the box's four sides, and for a ball its
    /// top and its bottom too (a cone's sides reach its tip; it stands on
    /// the ground or in a pot).
    fn solid_faces(&self) -> Vec<Face> {
        let h = self.half;
        let side = |origin: Vec3, along: Vec3, a: f32, out: Vec3, index: u64| Face {
            origin,
            along,
            up: Vec3::Y,
            a: (-a, a),
            b: (-h.y, h.y),
            out,
            index,
        };
        let mut faces = vec![
            side(Vec3::new(0.0, 0.0, h.z), Vec3::X, h.x, Vec3::Z, 0),
            side(Vec3::new(0.0, 0.0, -h.z), Vec3::X, h.x, Vec3::NEG_Z, 1),
            side(Vec3::new(-h.x, 0.0, 0.0), Vec3::Z, h.z, Vec3::NEG_X, 3),
            side(Vec3::new(h.x, 0.0, 0.0), Vec3::Z, h.z, Vec3::X, 4),
        ];
        if self.solid == Solid::Ball {
            for (y, out, index) in [(h.y, Vec3::Y, 2), (-h.y, Vec3::NEG_Y, 5)] {
                faces.push(Face {
                    origin: Vec3::new(0.0, y, 0.0),
                    along: Vec3::X,
                    up: Vec3::Z,
                    a: (-h.x, h.x),
                    b: (-h.z, h.z),
                    out,
                    index,
                });
            }
        }
        faces
    }

    /// A cone's radius (a share of its foot's) a share `t` of the way up:
    /// straight sides from a rounded shoulder at the foot to a rounded tip.
    fn cone_radius(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let shoulder = 0.12;
        let r = if t > 0.9 {
            0.1 * (1.0 - ((t - 0.9) / 0.1).powi(2)).max(0.0).sqrt()
        } else {
            1.0 - t
        };
        if t < shoulder {
            let s = (shoulder - t) / shoulder;
            r * (0.8 + 0.2 * (1.0 - s * s).sqrt())
        } else {
            r
        }
    }

    /// How far out a cone or a spiral's surface is at the angle `theta`
    /// round its stem, at the height `y` (from the box's middle).
    fn solid_radius(&self, theta: f32, y: f32) -> f32 {
        let h = self.half;
        let t = (y + h.y) / (2.0 * h.y).max(1e-3);
        let r = h.x.min(h.z) * Self::cone_radius(t);
        match self.solid {
            Solid::Spiral { turns } => {
                // Where the point is along the winding groove: 0 on the
                // ribbon's back, 1 deep in the groove.
                let phase = (theta / std::f32::consts::TAU + t * turns).rem_euclid(1.0);
                let s = 2.0 * phase.min(1.0 - phase);
                // The ribbon round-backed; the groove shallower toward the
                // tip, where the last turn closes over.
                let depth = SPIRAL_DEPTH * (1.0 - smoothstep(0.78, 0.97, t));
                // Round over most of the turn, so the groove between two
                // turns is wide and deep enough to show the stem.
                let across = (s / SPIRAL_RIBBON).min(1.0);
                r * (1.0 - depth * (1.0 - (1.0 - across * across).sqrt()))
            }
            _ => r,
        }
    }

    /// A topiary shape's surface over the box point `q` (from the box's
    /// middle), as [`Form::rounded`]'s.
    fn solid_surface(&self, q: Vec3) -> (Vec3, Vec3) {
        let h = self.half;
        let lift = Vec3::new(0.0, h.y, 0.0);
        if self.solid == Solid::Ball {
            // Out from the middle to the ellipsoid.
            let d = q.normalize_or(Vec3::Y);
            let t = 1.0 / ((d / h).length()).max(1e-6);
            let p = d * t;
            let n = (p / (h * h)).normalize_or(d);
            return (p + lift, n);
        }
        // Out from the stem, level, to the cone.
        let theta = q.z.atan2(q.x);
        let at = |theta: f32, y: f32| {
            let r = self.solid_radius(theta, y);
            Vec3::new(r * theta.cos(), y, r * theta.sin())
        };
        let p = at(theta, q.y);
        let e = 0.01;
        let round = at(theta + e, q.y) - at(theta - e, q.y);
        let up = at(theta, q.y + e) - at(theta, q.y - e);
        let mut n = round
            .cross(up)
            .normalize_or(Vec3::new(theta.cos(), 0.0, theta.sin()));
        if n.dot(Vec3::new(theta.cos(), 0.0, theta.sin())) < 0.0 {
            n = -n;
        }
        (p + lift, n)
    }

    /// How much more (or less) surface a little square of `face` round its
    /// point (`a`, `b`) carries than its own area: the sprigs are spread
    /// by it, so a ball's are as dense as a hedge's.
    pub(crate) fn area_scale(&self, face: &Face, a: f32, b: f32) -> f32 {
        let e = 0.02;
        let at = |a: f32, b: f32| {
            self.rounded(face.origin + face.along * a + face.up * b, face.out)
                .0
        };
        let da = at(a + e, b) - at(a - e, b);
        let db = at(a, b + e) - at(a, b - e);
        da.cross(db).length() / (4.0 * e * e)
    }

    /// The hedge's surface over the box point `q` (from the box's middle):
    /// where it is (from the foot's middle) and which way it faces, before
    /// its bulges.
    pub(crate) fn rounded(&self, q: Vec3, out: Vec3) -> (Vec3, Vec3) {
        if self.solid != Solid::Block {
            return self.solid_surface(q);
        }
        let h = self.half;
        let r = self.radius;
        // Rounded along the top and the ends' upright edges, square where it
        // meets the ground.
        let (back, front) = self.corner_ends;
        let (low, high) = self.flat();
        let p = q.clamp(low, high);
        let d = q - p;
        let (point, normal) = if r > 1e-4 && d.length_squared() > 1e-10 {
            let n = d.normalize();
            (p + n * r, n)
        } else {
            (q, out)
        };
        // Narrower toward the top.
        let rise = (point.y + h.y) / (2.0 * h.y).max(1e-3);
        let narrow = 1.0 - BATTER * rise;
        // Past a corner the end narrows with the other run's side, which
        // meets this one's at the corner's outer point.
        let mut x = point.x;
        if front > 0.0 && x > h.x - front {
            x = h.x - front + (x - (h.x - front)) * narrow;
        }
        if back > 0.0 && x < back - h.x {
            x = back - h.x + (x - (back - h.x)) * narrow;
        }
        let point = Vec3::new(x, point.y + h.y, point.z * narrow);
        (point, normal)
    }

    /// The furthest the bulges push the surface out, in units.
    #[cfg(test)]
    pub(crate) fn most_bulge(&self) -> f32 {
        self.bulge
    }

    /// Whether `face` is an end that lies inside another run at a corner.
    pub(crate) fn at_corner(&self, face: &Face) -> bool {
        face.out.x < -0.5 && self.corner_ends.0 > 0.0
            || face.out.x > 0.5 && self.corner_ends.1 > 0.0
    }

    /// The box the rounded edges are rounded round: a box point outside it
    /// is on a rounded edge, `radius` from it.
    fn flat(&self) -> (Vec3, Vec3) {
        let (h, r) = (self.half, self.radius);
        let (back, front) = self.corner_ends;
        let start = if back > 0.0 { h.x } else { h.x - r };
        let end = if front > 0.0 { h.x } else { h.x - r };
        (
            Vec3::new(-start, -h.y, -h.z + r),
            Vec3::new(end, h.y - r, h.z - r),
        )
    }

    /// How deep a dent at the box point `q` may go: on a rounded edge no
    /// deeper than half its radius, or the surface, moved in along
    /// normals that turn round the edge, folds over itself (holes to the
    /// sky where it does).
    fn deepest_dent(&self, q: Vec3) -> f32 {
        if self.solid != Solid::Block {
            return 0.2 * self.half.x.min(self.half.z);
        }
        let (low, high) = self.flat();
        if q.clamp(low, high).distance_squared(q) > 1e-10 {
            0.5 * self.radius
        } else {
            f32::INFINITY
        }
    }

    /// How far out the bulges push the surface at `p`, in units.
    fn bulge_at(&self, p: Vec3) -> f32 {
        let s = self.shape.bulge_size;
        let big = noise3(p / s, self.seed) * 0.7 + noise3(p / (s * 0.45), self.seed + 17) * 0.3;
        // Less at the very foot, where the clipper's last stroke is.
        let foot = (p.y / 0.6).clamp(0.3, 1.0);
        (big * 2.0 - 1.0) * self.bulge * foot
    }

    /// The finished surface over the box point `q` on face `face`: where
    /// it is and which way it faces.
    pub(crate) fn point(&self, face: &Face, a: f32, b: f32) -> (Vec3, Vec3) {
        let at = |a: f32, b: f32| {
            let q = face.origin + face.along * a + face.up * b;
            let (p, n) = self.rounded(q, face.out);
            let bulge = if self.at_corner(face) {
                self.bulge_at(p).min(0.0)
            } else {
                self.bulge_at(p) - self.hollow(p) * self.shape.sprig * HOLLOW_DEPTH
            };
            p + n * bulge.max(-self.deepest_dent(q))
        };
        let p = at(a, b);
        let e = 0.05;
        let da = at(a + e, b) - at(a - e, b);
        let db = at(a, b + e) - at(a, b - e);
        let mut n = da.cross(db).normalize_or(face.out);
        let (_, smooth) = self.rounded(face.origin + face.along * a + face.up * b, face.out);
        if n.dot(smooth) < 0.0 {
            n = -n;
        }
        (p, n)
    }

    /// How far into a hollow the point `p` (on the shell, before its
    /// bulges) lies: 0 on the leaves, 1 in a hollow, between at its edge.
    pub(crate) fn hollow(&self, p: Vec3) -> f32 {
        let share = self.shape.hollows;
        if share <= 0.0 {
            return 0.0;
        }
        let s = self.shape.hollow_size;
        let n =
            noise3(p / s, self.seed + 31) * 0.65 + noise3(p / (s * 0.45), self.seed + 47) * 0.35;
        // Two octaves of value noise spread about 0.5, most within 0.25 of
        // it: the level that leaves `share` above it.
        let level = 0.5 + (0.5 - share) * 0.45;
        smoothstep(level - 0.06, level + 0.06, n)
    }

    /// Whether the point `p` (on the shell) is in one of the small gaps
    /// between the sprig clumps (the look's `gaps` of the face, about
    /// `gap_size` across), left bare so the inside's dark shows.
    pub(crate) fn gap(&self, p: Vec3) -> bool {
        let share = self.shape.gaps;
        if share <= 0.0 {
            return false;
        }
        let n = noise3(p / self.shape.gap_size, self.seed + 61);
        n < 0.5 - (0.5 - share) * 0.45
    }

    /// How deep in the hedge's shade a point at height `y` is: 1 at the
    /// top, darker toward the foot, where less light gets down its sides.
    pub(crate) fn openness(&self, y: f32) -> f32 {
        let t = (y / self.size.y.max(1e-3)).clamp(0.0, 1.0);
        0.55 + 0.45 * t.sqrt()
    }

    /// The shell between `span`'s ends as a grid `step` units apart. In
    /// the far copies (`far`) each grid square shows the inside tile once
    /// from its own place in the far atlas ([`FAR_REGIONS`]), the top's,
    /// the sides' or the hollows', so the whole copy is one material with
    /// its sprigs: the grid is then a whole number of tiles.
    pub(crate) fn mesh(&self, span: (f32, f32, bool, bool), step: f32, far: bool) -> HedgeMesh {
        let mut mesh = HedgeMesh::default();
        let tile = self.shape.tile;
        let step = if far {
            (step / tile).round().max(1.0) * tile
        } else {
            step
        };
        for face in self.faces(span) {
            let count = |length: f32| {
                let n = length / step;
                (if far { n.round() } else { n.ceil() }).max(1.0) as u32
            };
            let na = count(face.a.1 - face.a.0);
            let nb = count(face.b.1 - face.b.0);
            let mut grid = Vec::with_capacity(((na + 1) * (nb + 1)) as usize);
            for j in 0..=nb {
                for i in 0..=na {
                    let a = face.a.0 + (face.a.1 - face.a.0) * i as f32 / na as f32;
                    let b = face.b.0 + (face.b.1 - face.b.0) * j as f32 / nb as f32;
                    let (p, n) = self.point(&face, a, b);
                    let q = face.origin + face.along * a + face.up * b;
                    let (on, facing) = self.rounded(q, face.out);
                    // A little deeper in shade than its sprigs (the tile itself is
                    // leaves over darker leaves).
                    let open = self.openness(p.y) * 0.85;
                    grid.push(Corner {
                        p,
                        n,
                        uv: [a / tile, -b / tile],
                        color: [open, 0.0, 0.0, 0.5],
                        hollow: self.hollow(on),
                        smooth: facing,
                    });
                }
            }
            let first = mesh.positions.len() as u32;
            if !far {
                for c in &grid {
                    mesh.push(c.p, c.n, c.uv, c.color);
                }
            }
            let row = na + 1;
            for j in 0..nb {
                for i in 0..na {
                    let v = j * row + i;
                    let quad = [v, v + 1, v + row + 1, v + row];
                    // Where each corner is in its square, for the far atlas.
                    const IN_SQUARE: [[f32; 2]; 4] =
                        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
                    // Each triangle wound to face out by the smooth
                    // shape's normal, on its own: a bulge's or a hollow's
                    // steep side folds a square, so one of its triangles
                    // can face the other way from the square, and wound
                    // inward it is culled, a hole to the sky.
                    let p = |k: usize| grid[quad[k] as usize].p;
                    let n = grid[quad[0] as usize].smooth;
                    let triangles = [[0, 1, 2], [0, 2, 3]].map(|[a, b, c]| {
                        let facing = (p(b) - p(a)).cross(p(c) - p(a));
                        if facing.dot(n) >= 0.0 {
                            [a, b, c]
                        } else {
                            [a, c, b]
                        }
                    });
                    // Each triangle on its own, so a hollow's edge steps
                    // half as coarsely as the grid.
                    for triangle in triangles {
                        let corners = triangle.map(|k| &grid[quad[k] as usize]);
                        let depth: f32 = corners.iter().map(|c| c.hollow).sum();
                        let up = corners
                            .iter()
                            .map(|c| c.n.normalize_or(Vec3::Y).y)
                            .sum::<f32>()
                            / 3.0;
                        let kind = if depth > 1.5 {
                            Region::Deep
                        } else if up < SIDE_FROM {
                            Region::Side
                        } else {
                            Region::Top
                        };
                        let indices = if far {
                            let [u0, v0, u1, v1] = FAR_REGIONS[kind as usize];
                            triangle.map(|k| {
                                let c = &grid[quad[k] as usize];
                                let [s, t] = IN_SQUARE[k];
                                // The tile's up is the picture's up.
                                let uv = [u0 + (u1 - u0) * s, v1 - (v1 - v0) * t];
                                mesh.push(c.p, c.n, uv, c.color)
                            })
                        } else {
                            triangle.map(|k| first + quad[k])
                        };
                        let into = match (far, kind) {
                            (true, _) | (false, Region::Top) => &mut mesh.indices,
                            (false, Region::Side) => &mut mesh.sides,
                            (false, Region::Deep) => &mut mesh.deep,
                        };
                        into.extend(indices);
                    }
                }
            }
        }
        mesh
    }
}

/// A grid corner of the shell, before it's a vertex.
struct Corner {
    p: Vec3,
    n: Vec3,
    uv: [f32; 2],
    color: [f32; 4],
    hollow: f32,
    smooth: Vec3,
}

/// Which of the inside's looks a shell triangle has.
#[derive(Clone, Copy)]
enum Region {
    Top,
    Side,
    Deep,
}

/// Where the top's, the sides' and the hollows' tiles are in a look's far
/// atlas (`bake.py`'s `far_atlas`), as (u, v) from and to: one tile each
/// in the middle of a quarter of the atlas filled with it, so its edges'
/// mipmaps run on into more of it. The sprigs are the top left quarter.
pub(crate) const FAR_REGIONS: [[f32; 4]; 3] = [
    [0.625, 0.125, 0.875, 0.375],
    [0.125, 0.625, 0.375, 0.875],
    [0.625, 0.625, 0.875, 0.875],
];

/// Where a sprig atlas's (u, v) is in the far atlas: its four cells, each
/// shrunk into a quarter of the top left quarter with a clear border.
pub(crate) fn far_sprig_uv([u, v]: [f32; 2]) -> [f32; 2] {
    let cell = |x: f32| {
        let k = (x * 2.0).floor().clamp(0.0, 1.0);
        (k * 256.0 + 32.0 + (x * 2.0 - k) * 192.0) / 1024.0
    };
    [cell(u), cell(v)]
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth value noise from 0 to 1, one bump per unit, its own for each
/// `salt`.
pub(crate) fn noise3(p: Vec3, salt: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let c = |dx: i32, dy: i32, dz: i32| lattice(x + dx, y + dy, z + dz, salt);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(c(0, 0, 0), c(1, 0, 0), u.x);
    let x10 = lerp(c(0, 1, 0), c(1, 1, 0), u.x);
    let x01 = lerp(c(0, 0, 1), c(1, 0, 1), u.x);
    let x11 = lerp(c(0, 1, 1), c(1, 1, 1), u.x);
    lerp(lerp(x00, x10, u.y), lerp(x01, x11, u.y), u.z)
}

fn lattice(x: i32, y: i32, z: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ (z as u32).wrapping_mul(0xCB1A_B31F)
        ^ salt.wrapping_mul(0x9E37_79B9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}
