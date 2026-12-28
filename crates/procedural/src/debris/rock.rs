//! Rocks: a shape described by its distance to the surface (an ellipsoid
//! cut by flat fracture faces with softened edges, roughened, cracked,
//! layered or pitted), sampled along rays out from its middle on a cube's
//! six grids (a "cube sphere"). Each grid is also one chart of the rock's
//! texture, so the texture follows the surface with no wasted space, and
//! every simpler copy is the same grid with every second or fourth point:
//! the copies share the texture exactly and their silhouettes nest.

use std::f32::consts::FRAC_PI_4;

use glam::Vec3;

use super::DebrisMesh;
use super::bake::cover_top;
use super::looks::{Cover, Look, MapSet};
use super::noise::{fbm, noise};
use super::recipe::{DebrisRecipe, Kind};
use crate::rng::Rng;

/// A cube face: the axis it looks out along, and its grid's two
/// directions (`u × v = axis`, so its triangles face out).
pub(super) const FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Z, Vec3::Y),
    (Vec3::NEG_X, Vec3::Z, Vec3::Y),
    (Vec3::Y, Vec3::X, Vec3::NEG_Z),
    (Vec3::NEG_Y, Vec3::X, Vec3::Z),
    (Vec3::Z, Vec3::X, Vec3::Y),
    (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
];

/// What the rock is made of, as a distance field.
#[derive(Clone, Debug)]
pub(super) struct RockShape {
    /// Half its length, height and width.
    radii: Vec3,
    /// Fracture faces: each plane's outward direction and its distance
    /// from the middle.
    cuts: Vec<(Vec3, f32)>,
    /// How far an edge between two faces is rounded off, in units.
    edge: f32,
    /// How far its body is a rounded box rather than an egg, 0 to 1.
    blocky: f32,
    /// How far the box's corners are rounded, in units.
    corner: f32,
    /// Where it's cut flat underneath (it sits in the ground).
    bottom: f32,
    /// Joints (a crag's): planes it's split along, each a cleft
    /// `joint_depth` deep and `joint_width` wide where it meets the
    /// surface.
    joints: Vec<(Vec3, f32)>,
    joint_depth: f32,
    joint_width: f32,
    /// Straight cracks (a crag's): planes it's cracked along, each a
    /// narrow groove that comes and goes along its length.
    splits: Vec<(Vec3, f32)>,
    bumps: f32,
    bump_scale: f32,
    octaves: u32,
    cracks: f32,
    crack_scale: f32,
    layers: f32,
    layer_scale: f32,
    pits: f32,
    pit_scale: f32,
    seed: u64,
    /// Beyond the farthest the surface can be from the middle.
    reach: f32,
    /// The smallest of the radii: the scale details are measured against.
    small: f32,
    /// Surface detail finer than the grid (chips, fine cracks, pits), in
    /// units: baked into the normal and height maps, not the mesh.
    fine: f32,
    /// Moss with thickness: how thick its cushions grow, in units (0 for
    /// no moss), and where ([`RockShape::moss_share`]).
    moss: f32,
    cover: Cover,
    recipe_cover: f32,
    recipe_seed: u64,
    size: f32,
}

impl RockShape {
    /// The shape `recipe` describes in `look`, for a grid of `cells` along
    /// each face (finer grids get finer bumps).
    pub(super) fn new(recipe: &DebrisRecipe, look: &Look, cells: usize) -> Self {
        let shape = &recipe.shape;
        let mut rng = Rng::new(recipe.seed, 0x5EED_0F0C);
        let half = recipe.size * 0.5;
        // Each seed its own proportions, within a fifth of the recipe's.
        let length = shape.length * rng.range(0.85, 1.15);
        let height = shape.height * rng.range(0.85, 1.15);
        let radii = Vec3::new(half, (half / length) * height, half / length).max(Vec3::splat(1e-3));
        let small = radii.min_element();
        let worn = (look.worn + (1.0 - shape.sharpness) * 0.6).clamp(0.0, 1.0);
        let sharp = (shape.sharpness * (1.0 - look.worn * 0.8)).clamp(0.0, 1.0);
        let support = |n: Vec3| (radii * n).length();
        let mut cuts = Vec::new();
        let count = match recipe.kind {
            Kind::Pebble => 2 + (sharp * 4.0) as usize,
            Kind::Stone => 4 + (sharp * 8.0) as usize,
            Kind::Outcrop => 8 + (sharp * 10.0) as usize,
            // A few big flat faces: a block, not a gem.
            Kind::Crag => 4 + (sharp * 3.0) as usize,
            // Broken rock: many flat faces meeting at edges, not a lump.
            _ => 6 + (sharp * 12.0) as usize,
        };
        for _ in 0..count {
            let n = match recipe.kind {
                // A slab's faces are mostly its sides; its top and bottom
                // are the wide flat layers.
                Kind::Slab => horizontal(&mut rng, 0.25),
                // An outcrop's are steep: a rock face, not a heap.
                Kind::Outcrop => horizontal(&mut rng, 0.45),
                // Upright faces, so its corners run straight up it.
                Kind::Crag => horizontal(&mut rng, 0.1),
                _ => sphere(&mut rng),
            };
            let depth = if recipe.kind == Kind::Crag {
                rng.range(0.03, 0.15)
            } else {
                rng.range(0.08, 0.18 + 0.4 * sharp)
            };
            cuts.push((n, support(n) * (1.0 - depth)));
        }
        if recipe.kind == Kind::Slab {
            for side in [1.0f32, -1.0] {
                let tilt = Vec3::new(rng.range(-0.12, 0.12), side, rng.range(-0.12, 0.12));
                let n = tilt.normalize();
                cuts.push((n, support(n) * rng.range(0.82, 0.92)));
            }
        }
        let mut joints = Vec::new();
        let mut splits = Vec::new();
        if recipe.kind == Kind::Crag {
            // Its long upright edges broken: a slanting face across a
            // corner, and a front leaning a little out of plumb.
            for _ in 0..3 {
                let mut sign = || if rng.range(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
                let (sx, sz) = (sign(), sign());
                let n = Vec3::new(sx * 0.7, rng.range(-0.1, 0.1), sz * 0.7).normalize();
                cuts.push((n, support(n) * (1.0 - rng.range(0.03, 0.07))));
            }
            let n = Vec3::new(rng.range(-0.15, 0.15), rng.range(-0.2, 0.2), -1.0).normalize();
            cuts.push((n, support(n) * (1.0 - rng.range(0.04, 0.12))));
            // Straight cracks, most of them slanting across its faces.
            for _ in 0..6 + (rng.range(0.0, 3.99) as usize) {
                let n = Vec3::new(
                    rng.range(-1.0, 1.0),
                    rng.range(-0.8, 0.8),
                    rng.range(-1.0, 1.0),
                )
                .normalize_or(Vec3::X);
                splits.push((n, rng.range(-0.7, 0.7) * support(n)));
            }
            // A top broken off at a slant, and joints: two or three
            // upright ones splitting it into columns across its width (a
            // little off plumb), and one slanting across it.
            let n = Vec3::new(rng.range(-0.25, 0.25), 1.0, rng.range(-0.2, 0.2)).normalize();
            cuts.push((n, support(n) * rng.range(0.85, 0.95)));
            for _ in 0..2 + (rng.range(0.0, 1.99) as usize) {
                let n = Vec3::new(1.0, rng.range(-0.25, 0.25), rng.range(-0.2, 0.2)).normalize();
                joints.push((n, rng.range(-0.6, 0.6) * radii.x));
            }
            let n = Vec3::new(
                rng.range(-1.0, 1.0),
                rng.range(0.5, 0.9),
                rng.range(-0.3, 0.3),
            )
            .normalize();
            joints.push((n, rng.range(-0.4, 0.4) * radii.y));
        }
        if recipe.kind == Kind::Outcrop {
            // A sloping top.
            let n = Vec3::new(rng.range(-0.6, 0.6), 1.0, rng.range(-0.6, 0.6)).normalize();
            cuts.push((n, support(n) * rng.range(0.75, 0.9)));
        }
        let edge = small * (0.02 + 0.45 * worn * worn);
        let roughness = shape.roughness * (1.0 - 0.75 * look.worn);
        // Bumps no finer than about three grid cells: finer ones would
        // alias on the grid, and the photograph's own relief covers them.
        let spacing = (std::f32::consts::FRAC_PI_2 * radii.max_element()) / cells.max(1) as f32;
        let bump_scale = 1.6 / small.max(1e-3);
        let finest = (bump_scale * spacing * 3.0).max(1e-6);
        let octaves = (1.0 / finest).log2().floor().clamp(1.0, 6.0) as u32;
        let layers = (shape.layers + look.layered).clamp(0.0, 1.0);
        let reach = radii.max_element() * 1.9 + small * 0.3;
        let moss = if look.cover.maps == Some(MapSet::Moss) {
            (recipe.size * 0.025).clamp(0.02, 0.16) * (recipe.cover * 2.0).min(1.5)
        } else {
            0.0
        };
        Self {
            // About a centimetre on a boulder, less on a worn pebble.
            fine: (small * 0.03).clamp(0.006, 0.05) * (0.4 + roughness) * (1.0 - 0.6 * look.worn),
            moss,
            cover: look.cover,
            recipe_cover: recipe.cover,
            recipe_seed: recipe.seed,
            size: recipe.size,
            radii,
            cuts,
            edge,
            blocky: match recipe.kind {
                Kind::Pebble => 0.0,
                // A rock face, not a cube.
                Kind::Outcrop => (sharp * 0.3).clamp(0.0, 0.3),
                // A block: flat sides, sharp corners.
                Kind::Crag => sharp.clamp(0.0, 1.0),
                _ => (sharp * 0.8).clamp(0.0, 0.8),
            },
            // A crag's corners are broken, not worn round.
            corner: small
                * if recipe.kind == Kind::Crag {
                    0.08
                } else {
                    0.35
                },
            bottom: -radii.y * (1.0 - 2.0 * shape.buried).clamp(0.05, 1.2),
            joints,
            splits,
            // Shallow for its width: the surface is found along rays from
            // the middle, and a V whose far side those rays can't see
            // stretches the grid across it (smeared streaks).
            joint_depth: small * 0.08,
            joint_width: small * 0.35,
            bumps: small * 0.09 * roughness,
            bump_scale,
            octaves,
            // (A crag's cracks are straight `splits`: the noise's wander
            // like melted swirls on its flat faces.)
            cracks: if recipe.kind == Kind::Crag {
                0.0
            } else {
                small * 0.05 * shape.cracks * (1.0 - look.worn)
            },
            crack_scale: 1.1 / small.max(1e-3),
            layers: small * 0.11 * layers,
            layer_scale: 5.0 / radii.y.max(1e-3),
            pits: small * 0.05 * look.pitted,
            pit_scale: 7.0 / small.max(1e-3),
            seed: recipe.seed.wrapping_mul(0x9E37_79B9).wrapping_add(17),
            reach,
            small,
        }
    }

    /// Roughly how far `p` is outside the surface (negative inside).
    pub(super) fn distance(&self, p: Vec3) -> f32 {
        let r = self.radii;
        let k0 = (p / r).length();
        let k1 = (p / (r * r)).length().max(1e-9);
        let round = k0 * (k0 - 1.0) / k1;
        // Part way to a box with rounded edges: rock breaks into blocks.
        let e = self.corner;
        let q = p.abs() - r * 0.9 + Vec3::splat(e);
        let boxy = q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - e;
        let mut d = round + (boxy - round) * self.blocky;
        for &(n, offset) in &self.cuts {
            d = smooth_max(d, n.dot(p) - offset, self.edge);
        }
        d = smooth_max(d, self.bottom - p.y, self.edge * 0.5);
        for &(n, offset) in &self.joints {
            // A V-shaped cleft along the joint.
            let off = (n.dot(p) - offset).abs();
            d += self.joint_depth * (1.0 - smoothstep(0.0, self.joint_width, off));
        }
        for (k, &(n, offset)) in self.splits.iter().enumerate() {
            // Narrow and shallow (see `joint_depth`), and only along
            // stretches of the plane, so it starts and stops.
            let off = (n.dot(p) - offset).abs();
            let width = self.small * 0.05;
            if off < width {
                let along = noise(
                    p * (0.6 / self.small.max(1e-3)) + Vec3::splat(k as f32 * 3.1),
                    self.seed ^ 23,
                );
                let open = smoothstep(-0.05, 0.2, along);
                d += self.small * 0.022 * open * (1.0 - smoothstep(0.0, width, off));
            }
        }
        if self.bumps > 0.0 {
            d += self.bumps * fbm(p * self.bump_scale, self.seed, self.octaves);
        }
        if self.cracks > 0.0 {
            // Narrow grooves where the noise crosses zero.
            // Off the noise's lattice (where it's always zero, which would
            // make a grid of dots), and two octaves so no point is zero in
            // both.
            let q = p * self.crack_scale + Vec3::new(0.31, 0.57, 0.73);
            let warp = Vec3::splat(noise(q * 0.5, self.seed ^ 3)) * 0.4;
            let c = fbm(q + warp, self.seed ^ 1, 2).abs();
            // Wide enough to read as a crack, not a black slit.
            let groove = 1.0 - smoothstep(0.0, 0.12, c);
            d += self.cracks * groove * groove;
        }
        if self.layers > 0.0 {
            // Ledges: each layer is set back by its own amount, so they
            // stack like a cliff's beds (some stand out, some are worn
            // back), turning over a narrow band at their tops.
            let wander = noise(p * self.layer_scale * 0.15, self.seed ^ 5) * 0.8;
            let s = p.y * self.layer_scale + wander;
            let bed = s.floor();
            let f = s - bed;
            let inset = |bed: f32| {
                let n = noise(Vec3::new(bed * 1.37 + 0.5, 0.31, 0.77), self.seed ^ 11);
                (0.5 + 0.7 * n).clamp(0.0, 1.0)
            };
            let turn = smoothstep(0.8, 1.0, f);
            let set_back = inset(bed) + (inset(bed + 1.0) - inset(bed)) * turn;
            // A shallow groove where two beds meet.
            let parting = 1.0 - smoothstep(0.0, 0.1, f.min(1.0 - f));
            d += self.layers * (set_back + 0.2 * parting);
        }
        if self.pits > 0.0 {
            let n = noise(
                p * self.pit_scale + Vec3::new(0.43, 0.19, 0.61),
                self.seed ^ 7,
            );
            d += self.pits * smoothstep(0.35, 0.7, n);
        }
        d
    }

    /// The surface detail finer than the grid at `p`, in units (negative in
    /// chips and cracks): weathered grain, a net of hairline fractures and
    /// pits, about 1 to 30 cm across.
    pub(super) fn fine_at(&self, p: Vec3) -> f32 {
        if self.fine <= 0.0 {
            return 0.0;
        }
        let q = p * 3.0 + Vec3::new(0.17, 0.41, 0.29);
        let grain = fbm(q * 2.0, self.seed ^ 0xF1, 3);
        // Hairline fractures where the noise crosses zero.
        let crack = (1.0 - noise(q * 1.3, self.seed ^ 0xF2).abs()).powi(8);
        let chips = smoothstep(0.25, 0.6, noise(q * 4.0, self.seed ^ 0xF3));
        let pits = smoothstep(0.45, 0.7, noise(q * 11.0, self.seed ^ 0xF4));
        self.fine * (0.6 * grain - 1.1 * crack - 0.5 * chips - 0.35 * pits)
    }

    /// How deep the fine detail's chips and cracks go, at most, in units.
    pub(super) fn fine_depth(&self) -> f32 {
        (self.fine * 1.5).max(1e-6)
    }

    /// Which way the fine detail tilts the surface facing `n` at `p`: the
    /// part of its slope along the surface.
    pub(super) fn fine_slope(&self, p: Vec3, n: Vec3) -> Vec3 {
        if self.fine <= 0.0 {
            return Vec3::ZERO;
        }
        let h = 0.004;
        let g = Vec3::new(
            self.fine_at(p + Vec3::X * h) - self.fine_at(p - Vec3::X * h),
            self.fine_at(p + Vec3::Y * h) - self.fine_at(p - Vec3::Y * h),
            self.fine_at(p + Vec3::Z * h) - self.fine_at(p - Vec3::Z * h),
        ) / (2.0 * h);
        g - n * g.dot(n)
    }

    /// How much moss covers the surface facing `n` at `p` (open to the sky
    /// by `occlusion`), 0 to 1: the cover's own rule, without the
    /// photographs' heights.
    pub(super) fn moss_share(&self, p: Vec3, n: Vec3, occlusion: f32) -> f32 {
        if self.moss <= 0.0 {
            return 0.0;
        }
        cover_top(
            &self.cover,
            self.recipe_cover,
            p,
            n.y,
            occlusion,
            self.recipe_seed,
            self.size,
        )
    }

    /// How far the moss stands out of the stone at `p`: its cushions, thin
    /// at their edges.
    fn moss_lift(&self, p: Vec3, n: Vec3, occlusion: f32) -> f32 {
        let share = self.moss_share(p, n, occlusion);
        if share <= 0.0 {
            return 0.0;
        }
        let cushion = 0.5 + 0.5 * fbm(p * 2.5, self.seed ^ 0x3055, 2);
        self.moss * smoothstep(0.35, 0.85, share) * (0.45 + 0.55 * cushion)
    }

    /// Where the ray out from the middle along `direction` (unit length)
    /// leaves the rock for the last time.
    pub(super) fn surface(&self, direction: Vec3) -> Vec3 {
        let step_floor = self.reach / 96.0;
        let mut outside = self.reach;
        let mut d = self.distance(direction * outside);
        let mut r = outside;
        while d > 0.0 {
            outside = r;
            r -= (d * 0.6).max(step_floor);
            if r <= 0.0 {
                return direction * self.small * 0.05;
            }
            d = self.distance(direction * r);
        }
        let (mut out, mut inside) = (outside, r);
        for _ in 0..14 {
            let middle = 0.5 * (out + inside);
            if self.distance(direction * middle) > 0.0 {
                out = middle;
            } else {
                inside = middle;
            }
        }
        direction * (0.5 * (out + inside))
    }

    /// The stone's surface point `p` facing `n` with its moss on: lifted
    /// by the cushions, and turned by their slopes. Neighbouring faces'
    /// shared edge points come out the same.
    fn mossed(&self, p: Vec3, n: Vec3, occlusion: f32) -> (Vec3, Vec3) {
        if self.moss <= 0.0 {
            return (p, n);
        }
        let lift = self.moss_lift(p, n, occlusion);
        let h = (self.small * 0.02).max(0.01);
        let g = Vec3::new(
            self.moss_lift(p + Vec3::X * h, n, occlusion)
                - self.moss_lift(p - Vec3::X * h, n, occlusion),
            self.moss_lift(p + Vec3::Y * h, n, occlusion)
                - self.moss_lift(p - Vec3::Y * h, n, occlusion),
            self.moss_lift(p + Vec3::Z * h, n, occlusion)
                - self.moss_lift(p - Vec3::Z * h, n, occlusion),
        ) / (2.0 * h);
        let slope = g - n * g.dot(n);
        (p + n * lift, (n - slope).normalize_or(n))
    }

    /// Which way the surface faces at `p`.
    pub(super) fn normal(&self, p: Vec3) -> Vec3 {
        let h = self.small * 0.004 + 1e-5;
        let dx = self.distance(p + Vec3::X * h) - self.distance(p - Vec3::X * h);
        let dy = self.distance(p + Vec3::Y * h) - self.distance(p - Vec3::Y * h);
        let dz = self.distance(p + Vec3::Z * h) - self.distance(p - Vec3::Z * h);
        let n = Vec3::new(dx, dy, dz);
        if n.length_squared() > 0.0 {
            n.normalize()
        } else {
            p.normalize_or(Vec3::Y)
        }
    }

    /// How open the surface at `p` (facing `n`) is to the sky around it, 0
    /// (deep in a crack) to 1: the field's own shadowing, plus a darkening
    /// where it meets the ground.
    pub(super) fn occlusion(&self, p: Vec3, n: Vec3) -> f32 {
        let step = self.small * 0.07;
        let mut hidden = 0.0;
        let mut weight = 1.0;
        for i in 1..=5 {
            let along = step * i as f32;
            let d = self.distance(p + n * along);
            hidden += weight * ((along - d) / along).max(0.0);
            weight *= 0.5;
        }
        let open = (1.0 - hidden * 0.55).clamp(0.0, 1.0);
        // Near the ground (the flat bottom), less light gets in.
        let above = (p.y - self.bottom) / (self.radii.y * 0.5).max(1e-4);
        let ground = 0.55 + 0.45 * smoothstep(0.0, 1.0, above);
        open * ground
    }
}

/// A direction uniformly over the sphere.
fn sphere(rng: &mut Rng) -> Vec3 {
    let z = rng.range(-1.0, 1.0);
    let angle = rng.range(0.0, std::f32::consts::TAU);
    let r = (1.0 - z * z).max(0.0).sqrt();
    Vec3::new(r * angle.cos(), z, r * angle.sin())
}

/// A direction near the horizontal (within `lean` of it, as a share).
fn horizontal(rng: &mut Rng, lean: f32) -> Vec3 {
    let angle = rng.range(0.0, std::f32::consts::TAU);
    Vec3::new(angle.cos(), rng.range(-lean, lean), angle.sin()).normalize()
}

/// The larger of `a` and `b`, the corner rounded over `k`.
fn smooth_max(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.max(b);
    }
    let h = (0.5 + 0.5 * (a - b) / k).clamp(0.0, 1.0);
    b + (a - b) * h + k * h * (1.0 - h)
}

pub(super) fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One point of a face's grid on the surface.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct GridPoint {
    pub position: Vec3,
    pub normal: Vec3,
    pub occlusion: f32,
    /// How much moss covers it, 0 to 1 (its cushions are in `position`).
    pub moss: f32,
}

/// The six faces' grids, with a margin of points beyond each face's edges
/// (on its neighbours' ground), so the texture's gutters show the real
/// surface over the edge.
#[derive(Clone, Debug)]
pub(super) struct Grid {
    /// Cells along a face (a multiple of four, for the simpler copies).
    pub cells: usize,
    pub margin: usize,
    /// Face by face, row (`b`) by row, `side()` points a row.
    pub points: Vec<GridPoint>,
}

impl Grid {
    pub(super) fn side(&self) -> usize {
        self.cells + 2 * self.margin + 1
    }

    /// Point `(i, j)` of `face`, counted from the margin's corner.
    pub(super) fn at(&self, face: usize, i: usize, j: usize) -> &GridPoint {
        let side = self.side();
        &self.points[face * side * side + j * side + i]
    }

    /// The surface at grid coordinates `(i, j)` (fractions allowed) of
    /// `face`, between its four nearest points.
    pub(super) fn sample(&self, face: usize, i: f32, j: f32) -> GridPoint {
        let last = (self.side() - 1) as f32;
        let (i, j) = (i.clamp(0.0, last), j.clamp(0.0, last));
        let (i0, j0) = (
            (i.floor() as usize).min(self.side() - 2),
            (j.floor() as usize).min(self.side() - 2),
        );
        let (fi, fj) = (i - i0 as f32, j - j0 as f32);
        let corners = [
            (self.at(face, i0, j0), (1.0 - fi) * (1.0 - fj)),
            (self.at(face, i0 + 1, j0), fi * (1.0 - fj)),
            (self.at(face, i0, j0 + 1), (1.0 - fi) * fj),
            (self.at(face, i0 + 1, j0 + 1), fi * fj),
        ];
        let mut out = GridPoint::default();
        for (point, w) in corners {
            out.position += point.position * w;
            out.normal += point.normal * w;
            out.occlusion += point.occlusion * w;
            out.moss += point.moss * w;
        }
        out.normal = out.normal.normalize_or(Vec3::Y);
        out
    }
}

/// The tangent of grid coordinate `k` of `cells` (from `-margin`): the
/// cube's faces are equal-angle, so cells cover alike angles. Exactly ±1
/// on the edges and the same for `k` and `cells - k`, so neighbouring
/// faces' edge points meet exactly.
fn tangent(k: i64, cells: i64) -> f32 {
    if k == 0 {
        return -1.0;
    }
    if k == cells {
        return 1.0;
    }
    if 2 * k == cells {
        return 0.0;
    }
    if 2 * k > cells {
        return -tangent(cells - k, cells);
    }
    let a = -1.0 + 2.0 * k as f64 / cells as f64;
    (a * std::f64::consts::FRAC_PI_4).tan() as f32
}

/// The direction out from the middle through grid point `(i, j)` of `face`
/// (counted from the edge, the margin's negative).
pub(super) fn direction(face: usize, i: i64, j: i64, cells: usize) -> Vec3 {
    let (axis, u, v) = FACES[face];
    let n = cells as i64;
    (axis + u * tangent(i, n) + v * tangent(j, n)).normalize()
}

/// Samples the grids, on all of the machine's cores.
pub(super) fn grid(shape: &RockShape, cells: usize, margin: usize) -> Grid {
    let side = cells + 2 * margin + 1;
    let total = 6 * side * side;
    let mut points = vec![GridPoint::default(); total];
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 16);
    let chunk = total.div_ceil(threads);
    std::thread::scope(|scope| {
        for (c, slice) in points.chunks_mut(chunk).enumerate() {
            scope.spawn(move || {
                for (k, point) in slice.iter_mut().enumerate() {
                    let index = c * chunk + k;
                    let face = index / (side * side);
                    let rest = index % (side * side);
                    let (j, i) = (rest / side, rest % side);
                    let dir = direction(
                        face,
                        i as i64 - margin as i64,
                        j as i64 - margin as i64,
                        cells,
                    );
                    let stone = shape.surface(dir);
                    let normal = shape.normal(stone);
                    let occlusion = shape.occlusion(stone, normal);
                    let moss = shape.moss_share(stone, normal, occlusion);
                    let (position, normal) = shape.mossed(stone, normal, occlusion);
                    *point = GridPoint {
                        position,
                        normal,
                        occlusion,
                        moss,
                    };
                }
            });
        }
    });
    Grid {
        cells,
        margin,
        points,
    }
}

/// Where a rock's six charts are in its texture: three across, two down,
/// each `chart` texels square with a `gutter` inside its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Charts {
    pub chart: u32,
    pub gutter: u32,
}

impl Charts {
    pub(super) fn size(&self) -> (u32, u32) {
        (self.chart * 3, self.chart * 2)
    }

    /// The texture place of face `face`'s point at angles `(a, b)` (-1 to
    /// 1 across the face), 0 to 1.
    pub(super) fn uv(&self, face: usize, a: f32, b: f32) -> [f32; 2] {
        let (w, h) = self.size();
        let (col, row) = ((face % 3) as f32, (face / 3) as f32);
        let c = self.chart as f32;
        let g = self.gutter as f32;
        let inner = c - 2.0 * g;
        let x = col * c + g + (a + 1.0) * 0.5 * inner;
        let y = row * c + g + (1.0 - b) * 0.5 * inner;
        [x / w as f32, y / h as f32]
    }

    /// The face and angles `(a, b)` a texel's middle shows.
    pub(super) fn angles(&self, x: u32, y: u32) -> (usize, f32, f32) {
        let c = self.chart;
        let (col, row) = (x / c, y / c);
        let face = (row * 3 + col) as usize;
        let g = self.gutter as f32;
        let inner = c as f32 - 2.0 * g;
        let lx = (x - col * c) as f32 + 0.5 - g;
        let ly = (y - row * c) as f32 + 0.5 - g;
        (face, lx / inner * 2.0 - 1.0, 1.0 - ly / inner * 2.0)
    }

    /// Grid points beyond a face's edge the gutter reaches, plus one.
    pub(super) fn margin(&self, cells: usize) -> usize {
        let inner = (self.chart - 2 * self.gutter).max(1) as f32;
        (cells as f32 * self.gutter as f32 / inner).ceil() as usize + 1
    }
}

/// The copy with every `step`th grid point (1 for the full one).
pub(super) fn mesh(grid: &Grid, charts: &Charts, step: usize) -> DebrisMesh {
    let n = grid.cells / step;
    let row = n + 1;
    let mut mesh = DebrisMesh::default();
    for face in 0..6 {
        let first = mesh.positions.len() as u32;
        for j in 0..=n {
            for i in 0..=n {
                let point = grid.at(face, grid.margin + i * step, grid.margin + j * step);
                mesh.positions.push(point.position.to_array());
                mesh.normals.push(point.normal.to_array());
                let a = -1.0 + 2.0 * i as f32 / n as f32;
                let b = -1.0 + 2.0 * j as f32 / n as f32;
                mesh.uvs.push(charts.uv(face, a, b));
            }
        }
        for j in 0..n {
            for i in 0..n {
                let c = |i: usize, j: usize| first + (j * row + i) as u32;
                let (p00, p10, p01, p11) = (c(i, j), c(i + 1, j), c(i, j + 1), c(i + 1, j + 1));
                // Split along the shorter diagonal: creases stay creases.
                let len = |a: u32, b: u32| {
                    (Vec3::from(mesh.positions[a as usize])
                        - Vec3::from(mesh.positions[b as usize]))
                    .length_squared()
                };
                if len(p00, p11) <= len(p10, p01) {
                    mesh.indices.extend([p00, p10, p11, p00, p11, p01]);
                } else {
                    mesh.indices.extend([p00, p10, p01, p10, p11, p01]);
                }
            }
        }
    }
    mesh
}

/// Grid cells a face of `recipe`'s rock gets at its detail: a multiple of
/// four, fewer for small kinds (they're small on screen).
pub(super) fn cells(recipe: &DebrisRecipe) -> usize {
    let share = match recipe.kind {
        Kind::Outcrop => 1.4,
        // Fine enough for its joints' clefts.
        Kind::Crag => 1.6,
        Kind::Boulder => 1.0,
        Kind::Slab => 0.9,
        Kind::Rock => 0.7,
        Kind::Stone => 0.45,
        Kind::Pebble => 0.3,
        _ => 1.0,
    };
    let cells = (recipe.detail.rock_cells() * share / 4.0).round().max(2.0) as usize * 4;
    cells.max(8)
}

/// The texture layout for `recipe`'s rock: about its detail's texels per
/// unit across each face, in multiples of 64 from 64 to 1024 a chart.
pub(super) fn charts(recipe: &DebrisRecipe) -> Charts {
    let face_width = FRAC_PI_4 * 2.0 * recipe.size * 0.5;
    let wanted = face_width * recipe.detail.texels_per_unit();
    // Even a pebble gets 128 texels a face: it's seen up close underfoot.
    let chart = ((wanted / 64.0).ceil() as u32 * 64).clamp(128, 1024);
    Charts {
        chart,
        gutter: (chart / 32).max(2),
    }
}
