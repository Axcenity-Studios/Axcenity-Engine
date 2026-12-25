//! A grown plant's triangles: its stems as thin tubes (as thick as what
//! they feed), each leaf a card on its stalk, folded along its midrib,
//! cut out of the ivy atlas (`assets/ivy/textures`), and two simpler
//! copies with fewer, bigger leaves and fewer stems.

use glam::Vec3;

use super::grow::{LIFT, Plant, STEP};
use super::{IvyLook, IvyMesh, IvyRecipe};
use crate::rng::Rng;

/// A stem's radius at its tip and how it grows with what it carries, in
/// units: a stem a metre from its tip is about 4 mm across; an old foot
/// feeding a whole wall about 1.5 cm.
const TIP_RADIUS: f32 = 0.0045;
const RADIUS_GAIN: f32 = 0.00055;
const MOST_RADIUS: f32 = 0.05;

/// A full-grown leaf's width, in units (about 7.5 cm).
pub const LEAF: f32 = 0.215;

/// The atlas: 4 by 4 cells, mature leaves in cells 0-7 and 15, young ones
/// in 8-14 (`assets/ivy/textures/bake.py`).
const CELLS: u32 = 4;
const MATURE: [u32; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 15];
const YOUNG: [u32; 7] = [8, 9, 10, 11, 12, 13, 14];

/// How many of a stem's last nodes bear young leaves.
const YOUNG_NODES: usize = 10;

/// A stem's radius where it carries `carried` nodes.
pub fn radius(carried: u32) -> f32 {
    (TIP_RADIUS + RADIUS_GAIN * (carried as f32).sqrt()).min(MOST_RADIUS)
}

/// One copy's stems and leaves.
pub struct Level {
    pub stems: IvyMesh,
    pub leaves: IvyMesh,
}

/// What one piece of the plant holds: stretches of stems, as (stem, first
/// node, last node), and leaves by index.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub stretches: Vec<(usize, usize, usize)>,
    pub leaves: Vec<usize>,
}

/// The whole plant as one part.
pub fn whole(plant: &Plant, leaves: &[Leaf]) -> Part {
    Part {
        stretches: plant
            .stems
            .iter()
            .enumerate()
            .filter(|(_, stem)| !stem.nodes.is_empty())
            .map(|(s, stem)| (s, 0, stem.nodes.len() - 1))
            .collect(),
        leaves: (0..leaves.len()).collect(),
    }
}

/// The plant cut into boxes `size` units across (counted from `origin`),
/// each drawn and simplified on its own, so a wall's far end is drawn with
/// its simpler copies while its near end is drawn whole. A stem crossing
/// from one box to the next is cut there, each stretch keeping the node
/// where it was cut so the tubes meet; a leaf goes with the node it grows
/// from. Boxes in order of their place, so the same plant cuts the same.
pub fn split(plant: &Plant, leaves: &[Leaf], origin: Vec3, size: f32) -> Vec<Part> {
    let key = |p: Vec3| {
        let c = ((p - origin) / size).floor();
        (c.x as i32, c.y as i32, c.z as i32)
    };
    let mut parts: std::collections::BTreeMap<(i32, i32, i32), Part> = Default::default();
    for (s, stem) in plant.stems.iter().enumerate() {
        let n = stem.nodes.len();
        if n == 0 {
            continue;
        }
        let mut first = 0;
        let mut here = key(stem.nodes[0].position);
        for i in 1..=n {
            let next = (i < n).then(|| key(stem.nodes[i].position));
            if next != Some(here) {
                // The stretch runs on to the next box's first node.
                let last = i.min(n - 1);
                parts
                    .entry(here)
                    .or_default()
                    .stretches
                    .push((s, first, last));
                if let Some(next) = next {
                    first = i;
                    here = next;
                }
            }
        }
    }
    for (index, leaf) in leaves.iter().enumerate() {
        parts.entry(key(leaf.node)).or_default().leaves.push(index);
    }
    parts.into_values().collect()
}

/// `part`'s full copy and two simpler ones.
pub fn levels(plant: &Plant, leaves: &[Leaf], part: &Part) -> Vec<Level> {
    (0..3)
        .map(|level| {
            let mut stems = IvyMesh::default();
            for &(s, first, last) in &part.stretches {
                tube(&mut stems, plant, s, first, last, stem_detail(level));
            }
            if level == 0 {
                for &index in &part.leaves {
                    stalk(&mut stems, &leaves[index]);
                }
            }
            let mut cards = IvyMesh::default();
            for &index in &part.leaves {
                let leaf = &leaves[index];
                // A third of the leaves, then an eighth, each bigger, so the
                // cover holds from far off.
                let keep = [1usize, 3, 8][level];
                if !(leaf.hash as usize).is_multiple_of(keep) {
                    continue;
                }
                let grow = [1.0, 1.6, 2.5][level];
                card(&mut cards, leaf, grow, level == 0);
            }
            Level {
                stems,
                leaves: cards,
            }
        })
        .collect()
}

/// A leaf to be drawn.
#[derive(Clone, Copy, Debug)]
pub struct Leaf {
    /// Where its stalk leaves the stem.
    pub node: Vec3,
    /// Where its stalk meets the blade.
    pub attach: Vec3,
    /// Which way the blade's front faces.
    pub facing: Vec3,
    /// From its stalk to its tip, along the blade.
    pub tip: Vec3,
    /// Its width (and length), in units.
    pub size: f32,
    /// Its atlas cell.
    pub cell: u32,
    /// A number for picking which leaves the simpler copies keep.
    pub hash: u32,
}

/// How many points round each copy's stems: (sides of a thick stem, of a
/// thin one, which nodes are kept (every Nth), the thinnest stem drawn).
fn stem_detail(level: usize) -> (usize, usize, usize, f32) {
    match level {
        0 => (4, 3, 3, 0.0),
        1 => (3, 3, 4, 0.006),
        _ => (3, 3, 8, 0.014),
    }
}

/// Where each leaf goes.
pub fn place_leaves(plant: &Plant, recipe: &IvyRecipe) -> Vec<Leaf> {
    let rate = match recipe.look {
        IvyLook::EnglishIvy => 0.92,
        IvyLook::DeadIvy => 0.22,
    };
    let scale = recipe.leaf_size.clamp(0.3, 3.0);
    let depth = recipe.depth.clamp(0.0, 1.0);
    let mut leaves = Vec::new();
    for (s, stem) in plant.stems.iter().enumerate() {
        let n = stem.nodes.len();
        // A branch's first node is its parent's: the parent has its leaf.
        let first = usize::from(stem.parent.is_some());
        for i in first..n {
            let node = stem.nodes[i];
            let mut rng = Rng::new(u64::from(recipe.seed), (s as u64) << 20 | i as u64);
            if rng.unit() > rate {
                continue;
            }
            let from_tip = n - 1 - i;
            let young = from_tip < YOUNG_NODES;
            let carried = stem.carried.get(i).copied().unwrap_or(1);
            let age = if young {
                0.4 + 0.6 * from_tip as f32 / YOUNG_NODES as f32
            } else {
                1.0 + 0.5 * (carried as f32 / 300.0).min(1.0)
            };
            let size = LEAF * scale * age * rng.range(0.78, 1.22);
            let cell = if young && rng.unit() < 0.8 {
                YOUNG[rng.below(YOUNG.len())]
            } else {
                MATURE[rng.below(MATURE.len())]
            };
            // Leaves alternate sides along the stem.
            let side_sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            let side = node.normal.cross(node.direction).normalize_or_zero() * side_sign;
            let stalk = size * rng.range(0.45, 1.0);
            let lift = if !node.attached {
                0.3
            } else if node.normal.y > 0.5 {
                0.25
            } else {
                0.75
            };
            let jitter = Vec3::new(
                rng.range(-1.0, 1.0),
                rng.range(-1.0, 1.0),
                rng.range(-1.0, 1.0),
            );
            // An old plant's cover stands off the wall in a bulging mat:
            // leaves heaped on leaves, in swells a metre or so across.
            let heap = depth * (0.35 + 0.65 * swell(recipe.seed, node.position)) * rng.unit();
            // On a wall's top the mat lies low rather than standing up.
            let heap = if node.normal.y > 0.5 {
                heap * 0.25
            } else {
                heap
            };
            let attach = node.position
                + side * stalk * 0.5
                + node.normal * (stalk * lift + radius(carried) * plant.thickness + heap)
                + node.direction * stalk * 0.15;
            // The blade hangs tip down from its stalk, a little to the side,
            // tilted out from the wall at its tip (never into it): row on
            // row they overlap like roof shingles. It faces out from the
            // wall and a little up to the sky.
            // On a sill or a wall's top there's no down along the face: the
            // blade lies out over it, to the side, nearly flat.
            let on_top = node.normal.y > 0.5;
            let want = if on_top {
                side + node.direction * 0.3 + jitter * 0.25
            } else {
                -Vec3::Y + side * 0.35 + node.direction * 0.1 + jitter * 0.18
            };
            let along = (want - node.normal * want.dot(node.normal))
                .try_normalize()
                .unwrap_or_else(|| side.try_normalize().unwrap_or(Vec3::X));
            let tip = (along + node.normal * if on_top { 0.12 } else { 0.4 }).normalize();
            let facing = node.normal + Vec3::Y * 0.3 + jitter * 0.12;
            let facing = (facing - tip * facing.dot(tip))
                .try_normalize()
                .unwrap_or(node.normal);
            leaves.push(Leaf {
                node: node.position + node.normal * radius(carried) * plant.thickness,
                attach,
                facing,
                tip,
                size,
                cell,
                hash: (rng.next() >> 32) as u32,
            });
        }
    }
    leaves
}

/// A smooth bump field over the wall, 0 to 1, in swells about 1.5 units
/// across (value noise on a lattice, the same for the same seed).
fn swell(seed: u32, p: Vec3) -> f32 {
    let q = p / 1.5;
    let base = q.floor();
    let f = q - base;
    let f = f * f * (Vec3::splat(3.0) - f * 2.0);
    let corner = |dx: i32, dy: i32, dz: i32| {
        let (x, y, z) = (base.x as i32 + dx, base.y as i32 + dy, base.z as i32 + dz);
        let key = (x as u32 as u64) << 42 ^ (y as u32 as u64) << 21 ^ z as u32 as u64;
        Rng::new(u64::from(seed) ^ 0x5e11, key).unit()
    };
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(corner(0, 0, 0), corner(1, 0, 0), f.x);
    let x10 = lerp(corner(0, 1, 0), corner(1, 1, 0), f.x);
    let x01 = lerp(corner(0, 0, 1), corner(1, 0, 1), f.x);
    let x11 = lerp(corner(0, 1, 1), corner(1, 1, 1), f.x);
    lerp(lerp(x00, x10, f.y), lerp(x01, x11, f.y), f.z)
}

/// Adds `leaf`'s card, `grow` times as big; folded along its midrib (and
/// its tip curled back) when `folded`, else flat.
fn card(mesh: &mut IvyMesh, leaf: &Leaf, grow: f32, folded: bool) {
    let size = leaf.size * grow;
    let right = leaf.tip.cross(leaf.facing).normalize_or_zero();
    let (col, row) = ((leaf.cell % CELLS) as f32, (leaf.cell / CELLS) as f32);
    let columns: &[f32] = if folded {
        &[-0.5, 0.0, 0.5]
    } else {
        &[-0.5, 0.5]
    };
    let base = mesh.positions.len() as u32;
    let rows = [0.0_f32, 1.0];
    for &v in &rows {
        for &u in columns {
            let fold = if folded {
                size * 0.12 * (u.abs() * 2.0)
            } else {
                0.0
            };
            let curl = if folded { size * 0.1 * v * v } else { 0.0 };
            let p = leaf.attach + leaf.tip * (size * v) + right * (size * u)
                - leaf.facing * (fold + curl);
            let tilt = if folded { u.signum() * 0.35 } else { 0.0 };
            let normal = (leaf.facing + right * tilt).normalize();
            mesh.positions.push(p.to_array());
            mesh.normals.push(normal.to_array());
            mesh.uvs.push([
                (col + 0.5 + u) / CELLS as f32,
                (row + 1.0 - v) / CELLS as f32,
            ]);
        }
    }
    let width = columns.len() as u32;
    for c in 0..width - 1 {
        let a = base + c;
        let b = a + 1;
        let d = a + width;
        let e = d + 1;
        mesh.indices.extend_from_slice(&[a, b, e, a, e, d]);
    }
}

/// A leaf's stalk: one thin sliver from the stem to the blade.
fn stalk(mesh: &mut IvyMesh, leaf: &Leaf) {
    let along = leaf.attach - leaf.node;
    if along.length_squared() < 1e-8 {
        return;
    }
    let across = along.cross(leaf.facing).normalize_or_zero() * 0.005;
    let base = mesh.positions.len() as u32;
    for p in [leaf.node - across, leaf.node + across, leaf.attach] {
        mesh.positions.push(p.to_array());
        mesh.normals.push(leaf.facing.to_array());
        mesh.uvs.push([0.0, 0.0]);
    }
    mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
}

/// Adds the tube of stem `s` from node `first` to `last` at `detail`.
fn tube(
    mesh: &mut IvyMesh,
    plant: &Plant,
    s: usize,
    first: usize,
    last: usize,
    detail: (usize, usize, usize, f32),
) {
    let stem = &plant.stems[s];
    let (thick_sides, thin_sides, every, thinnest) = detail;
    if last <= first || last >= stem.nodes.len() {
        return;
    }
    let widest = radius(stem.carried.first().copied().unwrap_or(1)) * plant.thickness;
    if widest < thinnest {
        return;
    }
    let sides = if widest > 0.016 {
        thick_sides
    } else {
        thin_sides
    };
    // A thin shoot bends little between nodes: fewer rings will do.
    let every = if widest < 0.008 { every.max(4) } else { every };
    // The nodes kept (on the same nodes whichever stretch they're in, so
    // cut stretches meet), always with the first and the last.
    let mut kept: Vec<usize> = std::iter::once(first)
        .chain((first + 1..last).filter(|i| i % every == 0))
        .collect();
    kept.push(last);
    let points: Vec<(Vec3, f32, Vec3)> = kept
        .iter()
        .map(|&i| {
            let node = stem.nodes[i];
            let r = radius(stem.carried[i]) * plant.thickness;
            // A clinging stem lies on the surface, not sunk into it.
            let lift = if node.attached {
                (r - LIFT).max(0.0)
            } else {
                0.0
            };
            (node.position + node.normal * lift, r, node.normal)
        })
        .collect();
    let base = mesh.positions.len() as u32;
    // The ring's first spoke, carried along the stem so it doesn't twist.
    let first_along = (points[1].0 - points[0].0).normalize_or_zero();
    let mut spoke = (points[0].2 - first_along * points[0].2.dot(first_along))
        .try_normalize()
        .unwrap_or_else(|| first_along.any_orthonormal_vector());
    let mut travelled = 0.0;
    for (k, &(p, r, _)) in points.iter().enumerate() {
        let along = if k + 1 < points.len() {
            (points[k + 1].0 - p).normalize_or_zero()
        } else {
            (p - points[k - 1].0).normalize_or_zero()
        };
        if k > 0 {
            travelled += p.distance(points[k - 1].0);
        }
        spoke = (spoke - along * spoke.dot(along))
            .try_normalize()
            .unwrap_or_else(|| along.any_orthonormal_vector());
        let other = along.cross(spoke);
        for j in 0..=sides {
            let angle = j as f32 / sides as f32 * std::f32::consts::TAU;
            let out = spoke * angle.cos() + other * angle.sin();
            mesh.positions.push((p + out * r).to_array());
            mesh.normals.push(out.to_array());
            mesh.uvs
                .push([j as f32 / sides as f32, travelled / (STEP * 8.0)]);
        }
    }
    let ring = sides as u32 + 1;
    for k in 0..points.len() as u32 - 1 {
        for j in 0..sides as u32 {
            let a = base + k * ring + j;
            let b = a + 1;
            let c = a + ring;
            let d = c + 1;
            mesh.indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
}
