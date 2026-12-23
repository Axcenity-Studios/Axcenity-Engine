//! Wood: sticks, branches and logs as tubes along wandering centre lines,
//! tapering, with knobbly bark, side limbs, and broken (splintered), sawn
//! (ringed) or pointed ends. Each tube's bark and each end is one chart of
//! the texture; simpler copies are the same tubes with fewer rings and
//! sides, so they share the texture.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::DebrisMesh;
use super::noise::{fbm, noise};
use super::recipe::{DebrisRecipe, Kind};
use crate::rng::Rng;

/// How a tube ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// Narrows to a point (a twig's tip).
    Tip,
    /// Snapped: a splintered, jagged face.
    Broken,
    /// Cut square across: a flat face showing the rings.
    Sawn,
    /// Starts inside the limb it grows from: no face.
    Hidden,
}

/// One limb: its centre line sampled densely, with the bark's frame and
/// radius at each sample.
#[derive(Clone, Debug)]
pub(super) struct Tube {
    pub points: Vec<Vec3>,
    /// Distance along the line at each point.
    pub along: Vec<f32>,
    /// Two directions across the line at each point, turning as little as
    /// they can along it.
    pub across: Vec<(Vec3, Vec3)>,
    pub radii: Vec<f32>,
    pub start: End,
    pub end: End,
    /// Its seed for bark bumps and splinters.
    pub seed: u64,
}

/// Samples along each centre line.
const LINE_SAMPLES: usize = 64;

impl Tube {
    pub(super) fn length(&self) -> f32 {
        *self.along.last().unwrap_or(&0.0)
    }

    /// The radius averaged along it.
    pub(super) fn mean_radius(&self) -> f32 {
        self.radii.iter().sum::<f32>() / self.radii.len().max(1) as f32
    }

    /// Its point, frame, radius and direction a share `t` (0 to 1) along.
    pub(super) fn at(&self, t: f32) -> (Vec3, (Vec3, Vec3), f32, Vec3) {
        let x = t.clamp(0.0, 1.0) * (self.points.len() - 1) as f32;
        let i = (x.floor() as usize).min(self.points.len() - 2);
        let f = x - i as f32;
        let p = self.points[i].lerp(self.points[i + 1], f);
        let (n0, b0) = self.across[i];
        let (n1, b1) = self.across[i + 1];
        let n = n0.lerp(n1, f).normalize_or(n0);
        let b = b0.lerp(b1, f).normalize_or(b0);
        let r = self.radii[i] + (self.radii[i + 1] - self.radii[i]) * f;
        let dir = (self.points[i + 1] - self.points[i]).normalize_or(Vec3::X);
        (p, (n, b), r, dir)
    }

    /// The bark's height off the line at share `t` along and angle `angle`
    /// round it, as a share of the radius: knobs and ridges.
    pub(super) fn bark_relief(&self, t: f32, angle: f32) -> f32 {
        let length = self.length().max(1e-4);
        let r = self.mean_radius().max(1e-4);
        let around = Vec3::new(angle.cos(), angle.sin(), 0.0) * 1.2;
        let along = t * length / (r * 6.0);
        let p = around + Vec3::new(0.0, 0.0, along);
        0.06 * fbm(p, self.seed, 3)
    }
}

/// The limbs `recipe` makes, lying along +X on the ground (+Y up).
pub(super) fn tubes(recipe: &DebrisRecipe) -> Vec<Tube> {
    let shape = &recipe.shape;
    let mut rng = Rng::new(recipe.seed, 0x51C4_0F0C);
    let length = recipe.size;
    let thick = shape.thickness;
    let (radius, taper, start, end) = match recipe.kind {
        Kind::Log => (
            length * (0.035 + 0.05 * thick),
            0.12,
            End::Sawn,
            End::Broken,
        ),
        Kind::Branch => (
            length * (0.012 + 0.016 * thick),
            0.75,
            End::Broken,
            End::Tip,
        ),
        _ => (
            length * (0.01 + 0.018 * thick),
            0.35,
            End::Broken,
            End::Broken,
        ),
    };
    let main = line(
        &mut rng,
        Vec3::ZERO,
        Vec3::X,
        length,
        radius,
        taper,
        shape.bend,
        (start, end),
    );
    let mut tubes = vec![main];
    let forks = shape.forks as usize;
    for k in 0..forks {
        let parent = tubes[0].clone();
        // Spread along the limb, each in its own stretch.
        let t = (0.15 + 0.7 * (k as f32 + rng.range(0.2, 0.8)) / forks as f32).min(0.9);
        let (p, _, r, dir) = parent.at(t);
        // Lying on the ground, a branch's limbs spread sideways, not up.
        let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let sideways = dir.cross(Vec3::Y).normalize_or(Vec3::Z) * side;
        let angle = rng.range(25.0f32, 55.0).to_radians();
        let lift = rng.range(-0.08, 0.15);
        let out = (dir * angle.cos() + sideways * angle.sin() + Vec3::Y * lift).normalize();
        let (fork_length, fork_radius, fork_end) = match recipe.kind {
            // A log's limbs are snapped-off stubs.
            Kind::Log => (
                r * rng.range(1.2, 2.6),
                r * rng.range(0.2, 0.35),
                End::Broken,
            ),
            // A stick's are short broken twigs.
            Kind::Stick => (
                length * rng.range(0.08, 0.2),
                r * rng.range(0.45, 0.6),
                End::Broken,
            ),
            _ => (
                length * rng.range(0.22, 0.5) * (1.0 - 0.5 * t),
                r * rng.range(0.55, 0.75),
                if rng.unit() < 0.7 {
                    End::Tip
                } else {
                    End::Broken
                },
            ),
        };
        // Starting just inside the parent, so no gap shows.
        let foot = p - out * r * 0.6;
        let fork = line(
            &mut rng,
            foot,
            out,
            fork_length,
            fork_radius,
            0.6,
            shape.bend,
            (End::Hidden, fork_end),
        );
        // A branch's longer limbs carry a twig or two.
        if recipe.kind == Kind::Branch && fork_length > length * 0.25 {
            let twigs = 1 + rng.below(2);
            for _ in 0..twigs {
                let t = rng.range(0.35, 0.75);
                let (p, _, r, dir) = fork.at(t);
                let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
                let sideways = dir.cross(Vec3::Y).normalize_or(Vec3::Z) * side;
                let out = (dir * 0.7 + sideways * 0.7 + Vec3::Y * 0.05).normalize();
                let twig_length = fork_length * rng.range(0.3, 0.5);
                let twig = line(
                    &mut rng,
                    p - out * r * 0.6,
                    out,
                    twig_length,
                    r * 0.6,
                    0.6,
                    shape.bend,
                    (End::Hidden, End::Tip),
                );
                tubes.push(twig);
            }
        }
        tubes.push(fork);
    }
    tubes
}

/// One limb from `foot` heading `heading`, wandering by `bend`.
#[allow(clippy::too_many_arguments)]
fn line(
    rng: &mut Rng,
    foot: Vec3,
    heading: Vec3,
    length: f32,
    radius: f32,
    taper: f32,
    bend: f32,
    (start, end): (End, End),
) -> Tube {
    let seed = rng.next();
    let mut points = Vec::with_capacity(LINE_SAMPLES);
    let mut along = Vec::with_capacity(LINE_SAMPLES);
    let mut radii = Vec::with_capacity(LINE_SAMPLES);
    let mut p = foot;
    let step = length / (LINE_SAMPLES - 1) as f32;
    let side = heading.cross(Vec3::Y).normalize_or(Vec3::Z);
    // Knots: a few swellings along it.
    let knots: Vec<(f32, f32)> = (0..rng.below(3) + 1)
        .map(|_| (rng.range(0.1, 0.9), rng.range(0.05, 0.18)))
        .collect();
    for k in 0..LINE_SAMPLES {
        let t = k as f32 / (LINE_SAMPLES - 1) as f32;
        points.push(p);
        along.push(step * k as f32);
        let mut r = radius * (1.0 - taper * t);
        for &(at, swell) in &knots {
            let d = (t - at) * length / (radius * 4.0).max(1e-4);
            r *= 1.0 + swell * (-d * d).exp();
        }
        radii.push(r.max(radius * 0.08));
        // The heading wanders sideways and dips a little up and down.
        let wander = Vec3::new(t * length / (radius * 30.0 + length * 0.25), 0.0, 0.0);
        let sway = noise(wander, seed) * bend * 0.9;
        let dip = noise(wander + Vec3::Y * 7.3, seed) * bend * 0.12;
        let dir = (heading + side * sway + Vec3::Y * dip).normalize();
        p += dir * step;
    }
    // Rotation-minimizing frames (each the last turned onto the next
    // direction).
    let mut across = Vec::with_capacity(LINE_SAMPLES);
    let first_dir = (points[1] - points[0]).normalize_or(heading);
    let mut n = Vec3::Y.reject_from_normalized(first_dir).normalize_or(side);
    for k in 0..LINE_SAMPLES {
        let dir = if k + 1 < LINE_SAMPLES {
            (points[k + 1] - points[k]).normalize_or(heading)
        } else {
            (points[k] - points[k - 1]).normalize_or(heading)
        };
        n = n.reject_from_normalized(dir).normalize_or(side);
        across.push((n, dir.cross(n)));
    }
    Tube {
        points,
        along,
        across,
        radii,
        start,
        end,
        seed,
    }
}

/// Where one chart is in the texture, in texels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chart {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Its first coordinate runs down the texture rather than across.
    pub turned: bool,
}

impl Chart {
    /// The texture place of chart point `(s, t)` (each 0 to 1), 0 to 1.
    pub(super) fn uv(&self, s: f32, t: f32, size: f32) -> [f32; 2] {
        let (x, y) = if self.turned {
            (self.x + t * self.w, self.y + s * self.h)
        } else {
            (self.x + s * self.w, self.y + t * self.h)
        };
        [x / size, y / size]
    }

    /// The chart point a texel at `(x, y)` (texels) shows, which may be
    /// beyond 0 to 1 in the gutter.
    pub(super) fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let (fx, fy) = ((x - self.x) / self.w, (y - self.y) / self.h);
        if self.turned { (fy, fx) } else { (fx, fy) }
    }
}

/// A tube's charts: its bark (`s` round it, `t` along it) and its two
/// ends' faces (`s`, `t` across the face).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TubeCharts {
    pub bark: Chart,
    pub start: Option<Chart>,
    pub end: Option<Chart>,
}

/// Every chart of the texture, which is `size` texels square.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Layout {
    pub size: u32,
    pub gutter: f32,
    pub tubes: Vec<TubeCharts>,
}

/// Packs the charts in rows, at about the detail's texels per unit, as
/// small a square as holds them.
pub(super) fn layout(recipe: &DebrisRecipe, tubes: &[Tube]) -> Layout {
    let face = |end: End| matches!(end, End::Broken | End::Sawn);
    // Each chart's size in units: (width, height), and which tube and part.
    let mut wanted: Vec<(usize, u8, Vec2)> = Vec::new();
    for (k, tube) in tubes.iter().enumerate() {
        let r = tube.mean_radius();
        wanted.push((k, 0, Vec2::new(TAU * r, tube.length())));
        if face(tube.start) {
            let r = tube.radii[0];
            wanted.push((k, 1, Vec2::splat(2.0 * r)));
        }
        if face(tube.end) {
            let r = *tube.radii.last().unwrap();
            wanted.push((k, 2, Vec2::splat(2.0 * r)));
        }
    }
    let area: f32 = wanted.iter().map(|(_, _, s)| s.x * s.y).sum();
    let tpu = recipe.detail.texels_per_unit();
    let side = ((area.sqrt() * tpu * 1.25 / 64.0).ceil() as u32 * 64).clamp(128, 2048);
    let gutter = (side as f32 / 128.0).max(2.0);
    let mut density = tpu;
    let mut packed = None;
    for _ in 0..40 {
        if let Some(charts) = shelf(&wanted, side as f32, gutter, density) {
            packed = Some(charts);
            break;
        }
        density *= 0.9;
    }
    let packed = packed.unwrap_or_else(|| {
        shelf(&wanted, side as f32, gutter, 1.0).expect("tiny charts always fit")
    });
    let mut out: Vec<TubeCharts> = tubes
        .iter()
        .map(|_| TubeCharts {
            bark: Chart {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
                turned: false,
            },
            start: None,
            end: None,
        })
        .collect();
    for ((tube, part, _), chart) in wanted.iter().zip(packed) {
        match part {
            0 => out[*tube].bark = chart,
            1 => out[*tube].start = Some(chart),
            _ => out[*tube].end = Some(chart),
        }
    }
    Layout {
        size: side,
        gutter,
        tubes: out,
    }
}

/// Rows of charts, tallest first, each turned to lie long side across;
/// none if they don't fit at `density` texels per unit.
fn shelf(wanted: &[(usize, u8, Vec2)], side: f32, gutter: f32, density: f32) -> Option<Vec<Chart>> {
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    let dims = |i: usize| {
        let s = wanted[i].2 * density;
        // Long side across.
        if s.y > s.x {
            (s.y, s.x, true)
        } else {
            (s.x, s.y, false)
        }
    };
    order.sort_by(|&a, &b| dims(b).1.total_cmp(&dims(a).1).then(a.cmp(&b)));
    let mut charts = vec![
        Chart {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            turned: false
        };
        wanted.len()
    ];
    let (mut x, mut y, mut row) = (0.0f32, 0.0f32, 0.0f32);
    for i in order {
        let (w, h, turned) = dims(i);
        let (cw, ch) = (w.max(4.0) + 2.0 * gutter, h.max(4.0) + 2.0 * gutter);
        if cw > side {
            return None;
        }
        if x + cw > side {
            x = 0.0;
            y += row;
            row = 0.0;
        }
        if y + ch > side {
            return None;
        }
        // A turned chart's first coordinate (round the tube) runs down,
        // its width along the tube.
        let (w_inner, h_inner) = (cw - 2.0 * gutter, ch - 2.0 * gutter);
        charts[i] = Chart {
            x: x + gutter,
            y: y + gutter,
            w: w_inner,
            h: h_inner,
            turned,
        };
        x += cw;
        row = row.max(ch);
    }
    Some(charts)
}

/// Rings along a tube and sides round it at `density` (1 coarsest).
fn rings_and_sides(tube: &Tube, density: f32) -> (usize, usize) {
    let r = tube.mean_radius().max(1e-4);
    let length = tube.length();
    let sides = ((TAU * r * 12.0 * density) + 4.0).round().clamp(4.0, 48.0) as usize;
    let rings = ((length / (r * 3.0).max(length / 64.0)) * 0.5 * density + 2.0 * density)
        .round()
        .clamp(3.0, 192.0) as usize;
    (rings, sides)
}

/// The mesh of `tubes` at `density` (1 coarsest; the full copy uses the
/// detail's), its texture places from `layout`.
pub(super) fn mesh(tubes: &[Tube], layout: &Layout, density: f32) -> DebrisMesh {
    let size = layout.size as f32;
    let mut mesh = DebrisMesh::default();
    for (tube, charts) in tubes.iter().zip(&layout.tubes) {
        let (rings, sides) = rings_and_sides(tube, density);
        let first = mesh.positions.len() as u32;
        for ring in 0..=rings {
            let t = ring as f32 / rings as f32;
            let (p, (n, b), r, _) = tube.at(t);
            // A tip narrows to a point over the last few rings.
            let tip = if tube.end == End::Tip {
                tip_shape(t)
            } else {
                1.0
            };
            for side in 0..=sides {
                let s = side as f32 / sides as f32;
                let angle = s * TAU;
                let radial = n * angle.cos() + b * angle.sin();
                let relief = 1.0 + tube.bark_relief(t, angle);
                mesh.positions
                    .push((p + radial * r * relief * tip).to_array());
                mesh.normals.push(radial.to_array());
                mesh.uvs.push(charts.bark.uv(s, t, size));
            }
        }
        let row = (sides + 1) as u32;
        for ring in 0..rings as u32 {
            for side in 0..sides as u32 {
                let a = first + ring * row + side;
                let (b, c, d) = (a + 1, a + row, a + row + 1);
                mesh.indices.extend([a, c, b, b, c, d]);
            }
        }
        // Smooth normals over the bark, from its triangles (so tapers and
        // knots shade right), seams kept together.
        smooth_normals(&mut mesh, first as usize, rings + 1, sides + 1);
        for (at_start, end, chart) in [
            (true, tube.start, charts.start),
            (false, tube.end, charts.end),
        ] {
            if let Some(chart) = chart {
                end_face(&mut mesh, tube, at_start, end, &chart, sides, size);
            }
        }
    }
    mesh
}

/// How much of its radius a tip keeps a share `t` along.
pub(super) fn tip_shape(t: f32) -> f32 {
    let from = 0.85;
    if t <= from {
        1.0
    } else {
        let u = (t - from) / (1.0 - from);
        (1.0 - u * u).max(0.02)
    }
}

fn smooth_normals(mesh: &mut DebrisMesh, first: usize, rings: usize, row: usize) {
    let count = rings * row;
    let mut sums = vec![Vec3::ZERO; count];
    let p = |i: usize| Vec3::from(mesh.positions[first + i]);
    for ring in 0..rings - 1 {
        for side in 0..row - 1 {
            let a = ring * row + side;
            let (b, c, d) = (a + 1, a + row, a + row + 1);
            for [i, j, k] in [[a, c, b], [b, c, d]] {
                let n = (p(j) - p(i)).cross(p(k) - p(i));
                sums[i] += n;
                sums[j] += n;
                sums[k] += n;
            }
        }
    }
    // The seam's two copies of each corner share their normal.
    for ring in 0..rings {
        let (a, b) = (ring * row, ring * row + row - 1);
        let both = sums[a] + sums[b];
        sums[a] = both;
        sums[b] = both;
    }
    for (i, sum) in sums.into_iter().enumerate() {
        if let Some(n) = sum.try_normalize() {
            mesh.normals[first + i] = n.to_array();
        }
    }
}

/// How far a broken end's face stands out along the limb at `(rho,
/// angle)` (rho 0 in the middle to 1 at the bark), as a share of the
/// radius: jagged splinters, longest in the middle.
pub(super) fn splinter(seed: u64, rho: f32, angle: f32) -> f32 {
    let around = Vec3::new(angle.cos() * 2.2, angle.sin() * 2.2, rho * 1.5);
    let jag = noise(around, seed ^ 0xB0).abs() * 1.6 + noise(around * 3.0, seed ^ 0xB1) * 0.35;
    (1.0 - rho * rho) * (0.25 + jag).max(0.0)
}

/// An end's face: rings from the bark in to the middle, flat when sawn,
/// splintered when broken.
fn end_face(
    mesh: &mut DebrisMesh,
    tube: &Tube,
    at_start: bool,
    end: End,
    chart: &Chart,
    sides: usize,
    size: f32,
) {
    let t = if at_start { 0.0 } else { 1.0 };
    let (p, (n, b), r, dir) = tube.at(t);
    let outward = if at_start { -dir } else { dir };
    let rings = 4usize;
    let first = mesh.positions.len() as u32;
    for ring in 0..=rings {
        let rho = 1.0 - ring as f32 / rings as f32;
        let count = if ring == rings { 1 } else { sides + 1 };
        for side in 0..count {
            let angle = side as f32 / sides as f32 * TAU;
            let radial = n * angle.cos() + b * angle.sin();
            let relief = if ring == 0 {
                1.0 + tube.bark_relief(t, angle)
            } else {
                1.0
            };
            let stand = match end {
                End::Broken => splinter(tube.seed ^ at_start as u64, rho, angle) * r * 1.4,
                _ => 0.0,
            };
            let point = p + radial * r * rho * relief + outward * stand;
            mesh.positions.push(point.to_array());
            mesh.normals.push(outward.to_array());
            // The face's chart: its middle at the chart's, the bark at its
            // edge.
            let s = 0.5 + 0.5 * rho * angle.cos();
            let tt = 0.5 + 0.5 * rho * angle.sin();
            mesh.uvs.push(chart.uv(s, tt, size));
        }
    }
    let row = (sides + 1) as u32;
    let centre = first + rings as u32 * row;
    for ring in 0..rings as u32 {
        for side in 0..sides as u32 {
            let a = first + ring * row + side;
            let b = a + 1;
            let mut tris: Vec<[u32; 3]> = Vec::new();
            if ring + 1 == rings as u32 {
                tris.push([a, b, centre]);
            } else {
                let (c, d) = (a + row, a + row + 1);
                tris.push([a, b, c]);
                tris.push([b, d, c]);
            }
            for mut tri in tris {
                // Facing out of the end.
                let [i, j, k] = tri.map(|i| Vec3::from(mesh.positions[i as usize]));
                if (j - i).cross(k - i).dot(outward) < 0.0 {
                    tri.swap(1, 2);
                }
                mesh.indices.extend(tri);
            }
        }
    }
    // A splintered face's normals from its own triangles.
    if end == End::Broken {
        let count = mesh.positions.len() - first as usize;
        let mut sums = vec![Vec3::ZERO; count];
        let triangles = rings * sides * 2 - sides;
        let start = mesh.indices.len() - triangles * 3;
        for tri in mesh.indices[start..].chunks_exact(3) {
            let [i, j, k] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
            let [a, bb, c] = [i, j, k].map(|i| Vec3::from(mesh.positions[i]));
            let face = (bb - a).cross(c - a);
            for v in [i, j, k] {
                sums[v - first as usize] += face;
            }
        }
        for (k, sum) in sums.into_iter().enumerate() {
            if let Some(normal) = sum.try_normalize() {
                mesh.normals[first as usize + k] = normal.to_array();
            }
        }
    }
}

/// How much finer than the coarsest the full copy of `recipe`'s wood is.
pub(super) fn density(recipe: &DebrisRecipe) -> f32 {
    recipe.detail.wood_density()
}
