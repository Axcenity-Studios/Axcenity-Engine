//! Fungi on dead wood: bracket fungi in shelves stacked up a stump's side
//! or along a log's flank, and small capped mushrooms on top of a log or
//! in the ground round a stump's foot. They're part of the wood's mesh and
//! share three charts of its texture: the shelves' banded tops, the pale
//! undersides (pores, gills and stems) and the mushrooms' caps.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::Vec3;

use super::DebrisMesh;
use super::noise::noise;
use super::recipe::{DebrisRecipe, Kind};
use super::wood::{Chart, Layout, Tube};
use crate::rng::Rng;

/// What grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// A half-round shelf out of the wood's side, flat on top.
    Shelf,
    /// A stem and a domed cap.
    Mushroom,
}

/// One fungus.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fungus {
    pub form: Form,
    /// A shelf: the middle of its straight back edge, inside the wood. A
    /// mushroom: the foot of its stem.
    pub root: Vec3,
    /// A shelf: which way it reaches out (level).
    pub out: Vec3,
    /// A shelf's reach or a cap's radius, in units.
    pub reach: f32,
    /// How thick a shelf is at its back, or how tall a cap's dome is.
    pub thick: f32,
    /// A mushroom's stem height.
    pub stem: f32,
    pub seed: u64,
}

/// The fungi on `tubes` (grown from `recipe`): none unless the wood is a
/// log or stump in an environment where fungi grow.
pub(super) fn grow(recipe: &DebrisRecipe, tubes: &[Tube]) -> Vec<Fungus> {
    let look = recipe.environment.look();
    let amount = look.fungi * recipe.fungi * 2.0;
    if amount <= 0.01 || !matches!(recipe.kind, Kind::Log | Kind::Stump) {
        return Vec::new();
    }
    let Some(trunk) = tubes.first() else {
        return Vec::new();
    };
    let mut rng = Rng::new(recipe.seed, 0xF0_6615);
    let mut fungi = Vec::new();
    let r = trunk.mean_radius();
    // A stump stands on the ground at 0 (its roots half sunk in it); a log
    // lies on it.
    let ground = if recipe.kind == Kind::Stump {
        0.0
    } else {
        tubes
            .iter()
            .flat_map(|tube| tube.points.iter().zip(&tube.radii).map(|(p, r)| p.y - r))
            .fold(f32::MAX, f32::min)
    };
    let clusters = (amount * if recipe.kind == Kind::Stump { 2.0 } else { 2.5 }).round() as usize;
    // A stump's shaded, damp side, where its brackets crowd.
    let shade = rng.range(0.0, TAU);
    for _ in 0..clusters.max(1) {
        let t = rng.range(0.2, 0.8);
        let (p, (n, b), radius, dir) = trunk.at(t);
        // A level way out of the wood: round a standing trunk's shaded
        // side, a flank of a lying one.
        let angle = if recipe.kind == Kind::Stump {
            shade + rng.range(-0.9, 0.9)
        } else {
            // The angle round the log whose direction is most level.
            let side = if rng.unit() < 0.5 {
                0.0
            } else {
                std::f32::consts::PI
            };
            let level = (n.y).atan2(-b.y);
            level + side + rng.range(-0.3, 0.3)
        };
        let radial = n * angle.cos() + b * angle.sin();
        let out = Vec3::new(radial.x, 0.0, radial.z).normalize_or(Vec3::X);
        let stump = recipe.kind == Kind::Stump;
        // On a stump they're bigger and stand out on a bark ridge in a
        // column, where they read from a distance.
        let shelves = rng.range(2.0, 4.0 + amount + f32::from(stump)).round() as usize;
        let mut reach = radius
            * if stump {
                rng.range(0.4, 0.55)
            } else {
                rng.range(0.3, 0.42)
            };
        let mut at = p + radial * radius * if stump { 1.03 } else { 0.98 };
        let aside = if stump { 0.15 } else { 0.4 };
        let step_up = if recipe.kind == Kind::Stump {
            dir
        } else {
            Vec3::Y
        };
        for _ in 0..shelves {
            fungi.push(Fungus {
                form: Form::Shelf,
                root: trunk.settle(at - out * reach * 0.35),
                out,
                reach,
                thick: reach * rng.range(0.2, 0.3),
                stem: 0.0,
                seed: rng.next(),
            });
            // The next one a little higher and smaller, a little aside.
            at += step_up * reach * rng.range(0.45, 0.7)
                + out.cross(Vec3::Y) * reach * rng.range(-aside, aside);
            reach *= rng.range(0.7, 0.95);
        }
    }
    // Mushrooms: round a stump's foot, along the top of a log.
    // None round a perched stump's foot: it stands up on its mound.
    let perched = recipe.kind == Kind::Stump && trunk.points[0].y > r * 0.3;
    let mushrooms = if perched {
        0
    } else {
        (amount * 3.0).round() as usize
    };
    for _ in 0..mushrooms {
        let cap = r * rng.range(0.1, 0.18);
        let root = if recipe.kind == Kind::Stump {
            let angle = rng.range(0.0, TAU);
            let away = r * rng.range(1.25, 1.8);
            Vec3::new(angle.cos() * away, ground + cap * 0.1, angle.sin() * away)
        } else {
            let (p, _, radius, _) = trunk.at(rng.range(0.15, 0.85));
            p + Vec3::Y * radius * 0.92
        };
        fungi.push(Fungus {
            form: Form::Mushroom,
            root,
            out: Vec3::X,
            reach: cap,
            thick: cap * rng.range(0.45, 0.7),
            stem: cap * rng.range(1.0, 1.8),
            seed: rng.next(),
        });
    }
    fungi
}

/// The size in units of each fungus chart's square: the widest fungus.
pub(super) fn chart_size(fungi: &[Fungus]) -> f32 {
    fungi
        .iter()
        .map(|f| 2.0 * f.reach)
        .fold(0.0, f32::max)
        .max(0.05)
}

/// Which chart a texture point of a fungus is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// A shelf's banded top.
    Top,
    /// Pores, gills and stems.
    Under,
    /// A mushroom's cap.
    Cap,
}

impl Part {
    pub(super) const ALL: [Part; 3] = [Part::Top, Part::Under, Part::Cap];
}

/// The shelf's outline radius a share `a` (-1 to 1) round it.
fn edge(fungus: &Fungus, a: f32) -> f32 {
    1.0 + 0.12 * noise(Vec3::new(a * 3.0, 0.3, 0.7), fungus.seed)
        + 0.05 * noise(Vec3::new(a * 11.0, 0.1, 0.4), fungus.seed ^ 7)
}

/// A shelf's top (`top`) or underside point `u` out (0 at its back, 1 at
/// its rim) and `a` round (-1 to 1, the back's two ends).
fn shelf_point(fungus: &Fungus, u: f32, a: f32, top: bool) -> Vec3 {
    let side = fungus.out.cross(Vec3::Y);
    let angle = a * FRAC_PI_2;
    let reach = fungus.reach * edge(fungus, a);
    // Narrower across than out, so the back stays in the wood.
    let across = fungus.out * angle.cos() + side * angle.sin() * 0.8;
    let rim = u * u;
    let height = if top {
        fungus.thick * (1.0 - rim) * 0.9 + fungus.thick * 0.1
    } else {
        -fungus.thick * 0.35 * (1.0 - u) + fungus.thick * 0.1 * rim
    };
    // The rim curls down a little.
    let curl = -fungus.thick * 0.25 * smooth(0.75, 1.0, u);
    fungus.root + across * reach * u + Vec3::Y * (height + curl)
}

/// A mushroom's cap top (`top`) or gill point `u` out from its middle and
/// `a` round (0 to 1).
fn cap_point(fungus: &Fungus, u: f32, a: f32, top: bool) -> Vec3 {
    let angle = a * TAU;
    let wobble = 1.0 + 0.08 * noise(Vec3::new(angle.cos(), angle.sin(), 0.5) * 2.0, fungus.seed);
    let r = fungus.reach * wobble;
    let crown = fungus.root + Vec3::Y * fungus.stem;
    let round = Vec3::new(angle.cos(), 0.0, angle.sin());
    let y = if top {
        fungus.thick * (1.0 - u * u).max(0.0).sqrt() - fungus.thick * 0.15 * u
    } else {
        -fungus.thick * 0.15 * u
    };
    crown + round * r * u + Vec3::Y * y
}

/// A mushroom's stem point `v` up (0 to 1) and `a` round (0 to 1).
fn stem_point(fungus: &Fungus, v: f32, a: f32) -> Vec3 {
    let angle = a * TAU;
    let r = fungus.reach * (0.22 - 0.06 * v);
    // Leaning a little.
    let lean = Vec3::new(
        noise(Vec3::splat(0.3), fungus.seed),
        0.0,
        noise(Vec3::splat(0.7), fungus.seed),
    ) * fungus.stem
        * 0.25
        * v
        * v;
    fungus.root + Vec3::new(angle.cos() * r, v * fungus.stem, angle.sin() * r) + lean
}

/// Adds a grid of `rows` by `columns` cells to `mesh`: `point(u, a)` its
/// places, `uv(u, a)` its texture places (0 to 1 on `chart`), facing
/// `outward` (+1 the way `up` hints at the middle, -1 away).
#[allow(clippy::too_many_arguments)]
fn grid(
    mesh: &mut DebrisMesh,
    rows: usize,
    columns: usize,
    chart: &Chart,
    size: f32,
    point: &dyn Fn(f32, f32) -> Vec3,
    uv: &dyn Fn(f32, f32) -> (f32, f32),
    facing: &dyn Fn(Vec3, f32, f32) -> Vec3,
) {
    let first = mesh.positions.len() as u32;
    let e = 1e-3;
    for i in 0..=rows {
        let u = i as f32 / rows as f32;
        for j in 0..=columns {
            let a = j as f32 / columns as f32;
            let p = point(u, a);
            let du = point((u + e).min(1.0), a) - point((u - e).max(0.0), a);
            let da = point(u, (a + e).min(1.0)) - point(u, (a - e).max(0.0));
            let mut n = du.cross(da).normalize_or(Vec3::Y);
            let hint = facing(p, u, a);
            if n.dot(hint) < 0.0 {
                n = -n;
            }
            if !n.is_finite() || n.length_squared() < 0.5 {
                n = hint.normalize_or(Vec3::Y);
            }
            let (s, t) = uv(u, a);
            mesh.positions.push(p.to_array());
            mesh.normals.push(n.to_array());
            mesh.uvs.push(chart.uv(s, t, size));
        }
    }
    let width = columns as u32 + 1;
    for i in 0..rows as u32 {
        for j in 0..columns as u32 {
            let a = first + i * width + j;
            let (b, c, d) = (a + 1, a + width, a + width + 1);
            for [x, y, z] in [[a, c, b], [b, c, d]] {
                let p = |k: u32| Vec3::from(mesh.positions[k as usize]);
                let n = |k: u32| Vec3::from(mesh.normals[k as usize]);
                let face = (p(y) - p(x)).cross(p(z) - p(x));
                if face.dot(n(x) + n(y) + n(z)) < 0.0 {
                    mesh.indices.extend([x, z, y]);
                } else {
                    mesh.indices.extend([x, y, z]);
                }
            }
        }
    }
}

/// A disc's texture place: `u` out from the middle (0 to 1), `a` round
/// (0 to 1).
fn disc(u: f32, a: f32) -> (f32, f32) {
    let angle = a * TAU;
    (0.5 + 0.48 * u * angle.cos(), 0.5 + 0.48 * u * angle.sin())
}

/// Adds `fungi` to `mesh` at `density` (1 coarsest), on `layout`'s fungus
/// charts.
pub(super) fn mesh_into(fungi: &[Fungus], layout: &Layout, density: f32, mesh: &mut DebrisMesh) {
    let Some(charts) = &layout.fungi else {
        return;
    };
    let size = layout.size as f32;
    let rows = ((2.0 + 1.5 * density).round() as usize).clamp(2, 8);
    let columns = ((4.0 + 4.0 * density).round() as usize).clamp(4, 20);
    let [top, under, cap] = charts;
    for fungus in fungi {
        match fungus.form {
            Form::Shelf => {
                // `a` 0 to 1 here is -1 to 1 round the half-round.
                let half = |u: f32, a: f32| {
                    let angle = (a * 2.0 - 1.0) * FRAC_PI_2;
                    (0.5 + 0.48 * u * angle.sin(), 0.5 - 0.48 * u * angle.cos())
                };
                let f = *fungus;
                grid(
                    mesh,
                    rows,
                    columns,
                    top,
                    size,
                    &|u, a| shelf_point(&f, u, a * 2.0 - 1.0, true),
                    &half,
                    &|_, _, _| Vec3::Y,
                );
                grid(
                    mesh,
                    rows,
                    columns,
                    under,
                    size,
                    &|u, a| shelf_point(&f, u, a * 2.0 - 1.0, false),
                    &half,
                    &|_, _, _| -Vec3::Y,
                );
            }
            Form::Mushroom => {
                let f = *fungus;
                let middle = f.root + Vec3::Y * f.stem;
                grid(
                    mesh,
                    rows,
                    columns,
                    cap,
                    size,
                    &|u, a| cap_point(&f, u, a, true),
                    &disc,
                    &|p, _, _| (p - middle + Vec3::Y * f.thick).normalize_or(Vec3::Y),
                );
                grid(
                    mesh,
                    rows,
                    columns,
                    under,
                    size,
                    &|u, a| cap_point(&f, u, a, false),
                    &disc,
                    &|_, _, _| -Vec3::Y,
                );
                let sides = (columns / 2).max(4);
                grid(
                    mesh,
                    2,
                    sides,
                    under,
                    size,
                    &|v, a| stem_point(&f, v, a),
                    &|v, a| disc(0.3 + 0.6 * v, a),
                    &|p, v, _| {
                        let axis = stem_point(&f, v, 0.0).lerp(stem_point(&f, v, 0.5), 0.5);
                        (p - axis).normalize_or(Vec3::X)
                    },
                );
            }
        }
    }
}

/// One fungus texel's colour (linear), height (0 to 1) and roughness, on
/// chart `part` at disc point `rho` out (0 to 1) and `angle` round.
pub(super) fn paint(part: Part, rho: f32, angle: f32, seed: u64) -> (Vec3, f32, f32) {
    let fuzz = noise(Vec3::new(angle.cos(), angle.sin(), rho) * 40.0, seed ^ 0xF5);
    match part {
        Part::Top => {
            // Bands of brown, tan and grey round from the back, a pale rim.
            let wobble = 0.15 * noise(Vec3::new(angle * 2.0, rho, 0.0), seed);
            let band = ((rho * 7.0 + wobble * 3.0) * TAU).sin() * 0.5 + 0.5;
            let dark = Vec3::new(0.06, 0.035, 0.018);
            let tan = Vec3::new(0.2, 0.11, 0.045);
            let grey = Vec3::new(0.16, 0.14, 0.12);
            let rim = Vec3::new(0.36, 0.28, 0.17);
            let mut color = dark.lerp(tan, band);
            color = color.lerp(grey, 0.35 * smooth(0.3, 0.7, rho) * (1.0 - band));
            color = color.lerp(rim, smooth(0.82, 0.95, rho));
            color *= 0.9 + 0.15 * fuzz;
            (color, 0.5 + 0.15 * band + 0.05 * fuzz, 0.85)
        }
        Part::Under => {
            // Cream pores or gills.
            let pores = noise(
                Vec3::new(angle.cos(), angle.sin(), rho) * 120.0,
                seed ^ 0xB0,
            );
            let color = Vec3::new(0.42, 0.36, 0.26) * (0.85 + 0.15 * pores + 0.05 * fuzz);
            (color, 0.5 + 0.1 * pores, 0.9)
        }
        Part::Cap => {
            // Brown, darker in the middle, a little speckled.
            let middle = Vec3::new(0.12, 0.06, 0.025);
            let edge = Vec3::new(0.3, 0.18, 0.08);
            let speck = smooth(
                0.55,
                0.7,
                noise(Vec3::new(angle.cos(), angle.sin(), rho) * 18.0, seed ^ 0x5C),
            );
            let color = middle.lerp(edge, smooth(0.0, 0.9, rho)) * (0.92 + 0.1 * fuzz)
                + Vec3::splat(0.06) * speck;
            (color, 0.5 + 0.05 * fuzz, 0.55)
        }
    }
}

fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Fungi on a scanned surface's `points` (place and normal, in units):
/// clusters of shelves on its steep sides above the ground, mushrooms on
/// its top. `amount` 1 is a damp forest's.
pub(super) fn grow_on(points: &[(Vec3, Vec3)], amount: f32, seed: u64, stump: bool) -> Vec<Fungus> {
    if amount <= 0.01 || points.is_empty() {
        return Vec::new();
    }
    let (low, high) = points.iter().fold((f32::MAX, f32::MIN), |(l, h), (p, _)| {
        (l.min(p.y), h.max(p.y))
    });
    let tall = (high - low).max(1e-3);
    let mut rng = Rng::new(seed, 0xF0_6616);
    let sides: Vec<&(Vec3, Vec3)> = points
        .iter()
        .filter(|(p, n)| n.y.abs() < 0.3 && p.y > low + tall * 0.25 && p.y < high - tall * 0.1)
        .collect();
    let tops: Vec<&(Vec3, Vec3)> = points.iter().filter(|(_, n)| n.y > 0.85).collect();
    let mut fungi = Vec::new();
    let mut taken: Vec<Vec3> = Vec::new();
    let clusters = (amount * if stump { 3.0 } else { 4.0 }).round() as usize;
    let reach_scale = if stump { tall * 0.09 } else { tall * 0.16 };
    for _ in 0..clusters * 8 {
        if taken.len() >= clusters || sides.is_empty() {
            break;
        }
        let (p, n) = *sides[rng.below(sides.len())];
        if taken.iter().any(|q| q.distance(p) < reach_scale * 4.0) {
            continue;
        }
        taken.push(p);
        let out = Vec3::new(n.x, 0.0, n.z).normalize_or(Vec3::X);
        let mut reach = reach_scale * rng.range(0.7, 1.2);
        let mut at = p;
        let shelves = rng.range(2.0, 3.5 + amount).round() as usize;
        for _ in 0..shelves {
            fungi.push(Fungus {
                form: Form::Shelf,
                root: at - out * reach * 0.35,
                out,
                reach,
                thick: reach * rng.range(0.2, 0.3),
                stem: 0.0,
                seed: rng.next(),
            });
            at += Vec3::Y * reach * rng.range(0.45, 0.7)
                + out.cross(Vec3::Y) * reach * rng.range(-0.5, 0.5);
            reach *= rng.range(0.7, 0.95);
        }
    }
    if !tops.is_empty() {
        for _ in 0..(amount * 3.0).round() as usize {
            let (p, _) = *tops[rng.below(tops.len())];
            let cap = reach_scale * rng.range(0.3, 0.5);
            fungi.push(Fungus {
                form: Form::Mushroom,
                root: p - Vec3::Y * cap * 0.1,
                out: Vec3::X,
                reach: cap,
                thick: cap * rng.range(0.45, 0.7),
                stem: cap * rng.range(1.0, 1.8),
                seed: rng.next(),
            });
        }
    }
    fungi
}

/// `fungi` as a piece of their own: the mesh and its maps (three charts
/// in a small texture).
pub(super) fn piece(fungi: &[Fungus]) -> (DebrisMesh, super::bake::Baked) {
    const SIZE: u32 = 256;
    let half = SIZE as f32 / 2.0;
    let chart = |x: f32, y: f32| Chart {
        x: x + 4.0,
        y: y + 4.0,
        w: half - 8.0,
        h: half - 8.0,
        turned: false,
    };
    let charts = [chart(0.0, 0.0), chart(half, 0.0), chart(0.0, half)];
    let layout = Layout {
        size: SIZE,
        gutter: 4.0,
        tubes: Vec::new(),
        fungi: Some(charts),
    };
    let mut mesh = DebrisMesh::default();
    mesh_into(fungi, &layout, 3.0, &mut mesh);
    let count = (SIZE * SIZE) as usize;
    let mut baked = super::bake::Baked {
        width: SIZE,
        height: SIZE,
        color: vec![[90, 70, 50]; count],
        normal: vec![[128, 128, 255]; count],
        orm: vec![[255, 220, 0]; count],
    };
    let seed = fungi[0].seed;
    for (part, c) in Part::ALL.into_iter().zip(&charts) {
        for y in (c.y - 4.0) as u32..(c.y + c.h + 4.0) as u32 {
            for x in (c.x - 4.0) as u32..(c.x + c.w + 4.0) as u32 {
                let (s, t) = c.point(x as f32 + 0.5, y as f32 + 0.5);
                let (dx, dy) = ((s - 0.5) / 0.48, (t - 0.5) / 0.48);
                let rho = (dx * dx + dy * dy).sqrt().min(1.2);
                let (color, _, roughness) = paint(part, rho, dy.atan2(dx), seed);
                let index = (y * SIZE + x) as usize;
                baked.color[index] = super::bake::encode_color(color);
                baked.orm[index] = [255, (roughness * 255.0) as u8, 0];
            }
        }
    }
    (mesh, baked)
}
