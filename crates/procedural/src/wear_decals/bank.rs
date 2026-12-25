//! The low bank of silt and dirt a curb's gutter gathers, as a real mesh:
//! a height field over the part of the picture against the curb, lumpy
//! with clods, at its highest at the curb and thinning out into the road.
//! Its edges go on down under the ground, so where it meets the road there
//! is no rim. It's textured with its decal's own colour and normal map, so
//! it shows the very dirt, grit and leaves the decal paints round it.
//!
//! The painter ([`super::litter::curb_leaves`]) heaps the canvas's `heap`
//! (metres, pixel by pixel); [`levels`] makes the mesh of it, with curled
//! 3D leaves lying on it ([`super::leaf_cards`]), always the same size (so
//! a new look fits where the old one was).

use glam::{Vec2, Vec3};

use super::canvas::{Canvas, Pebble};
use super::leaf_cards::{self, Card, LEAF_CARD_COLOR, LEAF_CARD_NORMAL};
use super::{UNITS_A_METRE, WearDecalFiles, WearMaps};
use axcenity_assets::{AlphaMode, ModelMaterial, Primitive};
use axcenity_mesh_edit::MaterialMaps;

/// Metres its highest point stands above the ground.
pub(super) const TOP: f32 = 0.045;

/// Metres its edges reach down under the ground, so it has no rim.
pub(super) const SINK: f32 = 0.01;

/// How far out from the curb it reaches, as a share of the picture's
/// height (its top edge is the curb).
pub(super) const REACH: f32 = 0.6;

/// Metres its box reaches above the ground: [`TOP`] and room for the
/// curled leaves on it.
pub(super) const BOX_TOP: f32 = TOP + 0.035;

/// Units the loose leaves' tips shiver in a strong wind (the material's
/// flutter; each corner has its share).
pub(super) const LEAF_FLUTTER: f32 = 0.12;

/// Metres between its points, at each level of detail.
const STEPS: [f32; 3] = [0.01, 0.02, 0.04];

/// A mesh in units, in the decal's frame: X along its width (its box's
/// X), Y up off the ground, Z toward the curb (its picture's top edge).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WearMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Where it is on its pictures.
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Each corner's share (0 to 1) of its material's flutter in the
    /// wind; empty for what lies still.
    pub flutter: Vec<f32>,
}

/// One level of detail of the bank: the silt (on its decal's pictures)
/// and the curled leaves on it (on the leaves' shared picture), none at
/// the coarsest.
#[derive(Clone, Debug, PartialEq)]
pub struct BankLevel {
    pub silt: WearMesh,
    pub leaves: WearMesh,
    /// The silt's (or the repair's) material name.
    pub surface: &'static str,
}

/// What kind of height field a heap makes: how much of the picture it
/// covers, how its box reaches, and what its surface is called.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Field {
    /// The share of the picture's height it covers, from its top edge.
    pub reach: f32,
    /// Metres its box reaches above the ground.
    pub top: f32,
    /// Metres its edges reach down under the ground.
    pub sink: f32,
    /// Metres its highest point is lifted (or lowered) to at every level
    /// (a coarse level's means are lower); `None` keeps the heap's own
    /// metres (above `sink` under the ground).
    pub peak: Option<f32>,
    /// Its material's name.
    pub surface: &'static str,
    /// Whether it drops the corners no triangle uses.
    pub compact: bool,
    /// Metres between its points, at each level of detail.
    pub steps: [f32; 3],
}

/// A curb's bank of silt.
pub(super) const CURB_BANK: Field = Field {
    reach: REACH,
    top: BOX_TOP,
    sink: SINK,
    peak: Some(TOP),
    surface: "Silt",
    compact: false,
    steps: STEPS,
};

/// Metres a repair's box reaches above the road: room for a cold patch's
/// lumps.
pub(super) const PATCH_TOP: f32 = 0.025;

/// Metres a repair's edges reach down under the road: about its step, so
/// its edge is a short wall, not a ramp.
pub(super) const PATCH_SINK: f32 = 0.004;

/// A repair standing a few millimetres proud of the road: a patch of
/// newer asphalt or concrete, its edge a real step.
pub(super) const PATCH: Field = Field {
    reach: 1.0,
    top: PATCH_TOP,
    sink: PATCH_SINK,
    peak: None,
    surface: "Patch",
    compact: true,
    // Coarser than the bank's: a repair is flat but for its edge, where a
    // point's height is the mean over its cell, so a straight sawn edge
    // stays straight between points.
    steps: [0.015, 0.03, 0.06],
};

/// Loose stones lying on the ground: no heap, only the canvas's pebbles,
/// up to 4 cm high.
pub(super) const STONES: Field = Field {
    reach: 1.0,
    top: 0.04,
    sink: 0.006,
    peak: None,
    surface: "Stones",
    compact: false,
    steps: STEPS,
};

/// The canvas's pebbles as real stones, finest first: each a low lumpy
/// dome over the stone drawn there (so it's textured with the very stone
/// its decal paints), its foot a little under the ground. Every level's
/// box is the whole picture, from `field.sink` under the ground to
/// `field.top` above it, whatever the stones (so a new look fits where the
/// old one was).
pub(super) fn pebble_levels(canvas: &Canvas, field: Field) -> Vec<BankLevel> {
    if canvas.pebbles.is_empty() {
        return Vec::new();
    }
    let (w, h) = (canvas.width_m(), canvas.height_m());
    // Rings out from the middle and points round, at each level.
    [(4usize, 10usize), (2, 7), (1, 5)]
        .iter()
        .map(|&(rings, round)| {
            let mut mesh = WearMesh::default();
            for pebble in &canvas.pebbles {
                pebble_mesh(&mut mesh, pebble, (rings, round), field.sink, (w, h));
            }
            // Points at the box's corners, in triangles with no area.
            for (x, y, z) in [
                (0.0, -field.sink, 0.0),
                (w, -field.sink, h),
                (w / 2.0, field.top, h / 2.0),
            ] {
                let at = mesh.positions.len() as u32;
                mesh.positions
                    .push([w / 2.0 - x, y, h / 2.0 - z].map(|metres| metres * UNITS_A_METRE));
                mesh.normals.push([0.0, 1.0, 0.0]);
                mesh.uvs.push([x / w, z / h]);
                mesh.indices.extend_from_slice(&[at, at, at]);
            }
            BankLevel {
                silt: mesh,
                leaves: WearMesh::default(),
                surface: field.surface,
            }
        })
        .collect()
}

/// Adds one pebble to `mesh`: `rings` rings of `round` points from its
/// top out to its foot, `sink` metres under the ground, on a `w` by `h`
/// metre picture.
fn pebble_mesh(
    mesh: &mut WearMesh,
    pebble: &Pebble,
    (rings, round): (usize, usize),
    sink: f32,
    (w, h): (f32, f32),
) {
    let (sin, cos) = pebble.angle.sin_cos();
    let first = mesh.positions.len() as u32;
    let mut points: Vec<(Vec2, f32)> = vec![(pebble.centre, pebble.height)];
    for ring in 1..=rings {
        let t = ring as f32 / rings as f32;
        for k in 0..round {
            let a = k as f32 / round as f32 * std::f32::consts::TAU;
            // A little lumpy, the same at every level.
            let lump = 1.0
                + 0.12 * (3.0 * a + (pebble.seed % 97) as f32).sin()
                + 0.06 * (5.0 * a + (pebble.seed % 31) as f32).cos();
            let local = Vec2::new(a.cos() * pebble.stretch, a.sin()) * pebble.radius * t * lump;
            let at = pebble.centre
                + Vec2::new(local.x * cos - local.y * sin, local.x * sin + local.y * cos);
            // Rounded over the top, down to its foot under the ground.
            let y = if ring == rings {
                -sink
            } else {
                pebble.height * (1.0 - t * t).powf(0.6)
            };
            points.push((at, y));
        }
    }
    for &(at, y) in &points {
        mesh.positions
            .push([w / 2.0 - at.x, y, h / 2.0 - at.y].map(|metres| metres * UNITS_A_METRE));
        mesh.uvs.push([at.x / w, at.y / h]);
        mesh.normals.push([0.0, 0.0, 0.0]);
    }
    let index = |ring: usize, k: usize| -> u32 {
        if ring == 0 {
            first
        } else {
            first + 1 + ((ring - 1) * round + k % round) as u32
        }
    };
    let mut triangles = Vec::new();
    for k in 0..round {
        triangles.push([index(0, 0), index(1, k), index(1, k + 1)]);
        for ring in 1..rings {
            let (a, b) = (index(ring, k), index(ring, k + 1));
            let (c, d) = (index(ring + 1, k), index(ring + 1, k + 1));
            triangles.push([a, c, d]);
            triangles.push([a, d, b]);
        }
    }
    for mut triangle in triangles {
        let p = triangle.map(|i| Vec3::from_array(mesh.positions[i as usize]));
        let mut normal = (p[1] - p[0]).cross(p[2] - p[0]);
        // Facing out of the stone, up off the ground.
        if normal.y < 0.0 {
            triangle.swap(1, 2);
            normal = -normal;
        }
        for &i in &triangle {
            let n = Vec3::from_array(mesh.normals[i as usize]) + normal;
            mesh.normals[i as usize] = n.to_array();
        }
        mesh.indices.extend_from_slice(&triangle);
    }
    for n in &mut mesh.normals[first as usize..] {
        *n = Vec3::from_array(*n).normalize_or(Vec3::Y).to_array();
    }
}

/// The bank's levels of detail, finest first, from `canvas`'s heap (none
/// if nothing was heaped), with `cards` lying on it. Its box is the same
/// for every look: the picture's width, `field.reach` of its height from
/// the top edge, and from `field.sink` under the ground to `field.top`
/// above it.
pub(super) fn levels(canvas: &Canvas, cards: &[Card], field: Field) -> Vec<BankLevel> {
    if canvas.heap.iter().all(|&metres| metres <= 0.0) {
        return Vec::new();
    }
    let (w, h) = (canvas.width_m(), canvas.height_m());
    field
        .steps
        .iter()
        .enumerate()
        .map(|(index, &step)| {
            let (silt, scale) = level(canvas, step, field);
            let leaves = if index + 1 < field.steps.len() && !cards.is_empty() {
                leaf_cards::mesh(cards, w, h, h * field.reach, field.top, index == 0, |at| {
                    let under = mean(canvas, at, Vec2::splat(0.005));
                    (under * scale - field.sink).max(0.0)
                })
            } else {
                WearMesh::default()
            };
            BankLevel {
                silt,
                leaves,
                surface: field.surface,
            }
        })
        .collect()
}

/// The level `step` metres between points, and the scale from the heap
/// to metres above its bottom.
fn level(canvas: &Canvas, step: f32, field: Field) -> (WearMesh, f32) {
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let reach = h * field.reach;
    let nx = ((w / step).round() as usize).max(2);
    let ny = ((reach / step).round() as usize).max(2);
    let (dx, dy) = (w / nx as f32, reach / ny as f32);
    // Metres above the ground at each point, the heap averaged over the
    // point's own cell (so a coarse level isn't speckled); the edge all
    // the way down.
    let mut height = vec![0.0; (nx + 1) * (ny + 1)];
    let window = Vec2::new(dx, dy) / 2.0;
    for j in 1..ny {
        for i in 1..nx {
            let at = Vec2::new(i as f32 * dx, j as f32 * dy);
            height[j * (nx + 1) + i] = mean(canvas, at, window);
        }
    }
    // Its highest point at the peak, its bottom `sink` down (each level,
    // as the coarser ones' means are lower), or the heap's own metres.
    let scale = match field.peak {
        Some(peak) => {
            let highest = height.iter().copied().fold(0.0_f32, f32::max).max(1e-6);
            (peak + field.sink) / highest
        }
        None => 1.0,
    };
    for metres in &mut height {
        *metres = (*metres * scale - field.sink).min(field.top);
    }
    let at = |i: usize, j: usize| height[j.min(ny) * (nx + 1) + i.min(nx)];
    let mut positions = Vec::with_capacity(height.len());
    let mut normals = Vec::with_capacity(height.len());
    let mut uvs = Vec::with_capacity(height.len());
    for j in 0..=ny {
        for i in 0..=nx {
            let (x, y) = (i as f32 * dx, j as f32 * dy);
            positions
                .push([w / 2.0 - x, at(i, j), h / 2.0 - y].map(|metres| metres * UNITS_A_METRE));
            uvs.push([x / w, y / h]);
            // The slope across the picture (x right, y down) and so in the
            // mesh, whose X and Z run the other way.
            let slope_x = (at(i + 1, j) - at(i.saturating_sub(1), j))
                / (dx * (i + 1).min(nx).abs_diff(i.saturating_sub(1)) as f32);
            let slope_y = (at(i, j + 1) - at(i, j.saturating_sub(1)))
                / (dy * (j + 1).min(ny).abs_diff(j.saturating_sub(1)) as f32);
            normals.push(Vec3::new(slope_x, 1.0, slope_y).normalize().to_array());
        }
    }
    // Two triangles a cell, facing up, but for cells all under the ground
    // (bar the corners, which keep its box the same).
    let mut indices = Vec::new();
    let under = -field.sink + 1e-4;
    for j in 0..ny {
        for i in 0..nx {
            let corner = (i == 0 || i == nx - 1) && (j == 0 || j == ny - 1);
            let buried = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]
                .iter()
                .all(|&(i, j)| at(i, j) <= under);
            if buried && !corner {
                continue;
            }
            let a = (j * (nx + 1) + i) as u32;
            let b = a + 1;
            let c = a + (nx + 1) as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    // A point at the box's top, in a triangle with no area (never drawn),
    // so the box is the same whatever the heap does.
    let peak = positions.len() as u32;
    positions.push([0.0, field.top, h / 2.0 - reach / 2.0].map(|metres| metres * UNITS_A_METRE));
    normals.push([0.0, 1.0, 0.0]);
    uvs.push([0.5, field.reach / 2.0]);
    indices.extend_from_slice(&[peak, peak, peak]);
    let mut mesh = WearMesh {
        positions,
        normals,
        uvs,
        indices,
        flutter: Vec::new(),
    };
    if field.compact {
        mesh.compact();
    }
    (mesh, scale)
}

impl WearMesh {
    /// Drops the corners no triangle uses, keeping the rest in order.
    fn compact(&mut self) {
        let mut new = vec![u32::MAX; self.positions.len()];
        let mut kept = 0;
        for &index in &self.indices {
            if new[index as usize] == u32::MAX {
                new[index as usize] = 0;
            }
        }
        for slot in &mut new {
            if *slot == 0 {
                *slot = kept;
                kept += 1;
            }
        }
        // Generic over what each corner holds, so a fn rather than a closure.
        fn keep<T>(list: &mut Vec<T>, new: &[u32]) {
            let mut k = 0;
            list.retain(|_| {
                k += 1;
                new[k - 1] != u32::MAX
            });
        }
        keep(&mut self.positions, &new);
        keep(&mut self.normals, &new);
        keep(&mut self.uvs, &new);
        if !self.flutter.is_empty() {
            keep(&mut self.flutter, &new);
        }
        for index in &mut self.indices {
            *index = new[*index as usize];
        }
    }
}

/// The heap's mean over the box `window` either side of `at` (metres).
fn mean(canvas: &Canvas, at: Vec2, window: Vec2) -> f32 {
    let (x0, y0, x1, y1) = canvas.window(at, window);
    let (mut sum, mut count) = (0.0, 0);
    for y in y0..y1 {
        for x in x0..x1 {
            sum += canvas.heap[y * canvas.w + x];
            count += 1;
        }
    }
    if count == 0 { 0.0 } else { sum / count as f32 }
}

impl WearMaps {
    /// Its bank ([`WearMaps::bank`]) as a `.glb` (`Bank`, `Bank_LOD1`,
    /// `Bank_LOD2`), if it has one: textured with its own colour and
    /// normal map, as `files` names them (beside it, in the same folder).
    pub fn bank_glb(&self, files: &WearDecalFiles) -> Option<Vec<u8>> {
        (!self.bank.is_empty()).then(|| glb(&self.bank, files))
    }
}

fn glb(levels: &[BankLevel], files: &WearDecalFiles) -> Vec<u8> {
    // The silt or the repair: textured as its decal is.
    let surface = levels.first().map_or("Silt", |level| level.surface);
    let silt = ModelMaterial {
        name: surface.to_owned(),
        base_color: [1.0, 1.0, 1.0, 1.0],
        roughness: 0.9,
        metalness: 0.0,
        ..ModelMaterial::default()
    };
    let leaves = ModelMaterial {
        name: "Leaves".to_owned(),
        base_color: [1.0, 1.0, 1.0, 1.0],
        roughness: 0.7,
        metalness: 0.0,
        alpha_mode: AlphaMode::Mask { cutoff: 0.5 },
        double_sided: true,
        // The loose ones shiver in the wind (each corner's share in its
        // packed plant data), lit as before: dry leaves let no light
        // through, and the Season leaves fallen leaves be.
        flutter: LEAF_FLUTTER,
        translucency: 0.0,
        foliage_data: true,
        evergreen: true,
        ..ModelMaterial::default()
    };
    let primitive = |mesh: &WearMesh, material: &ModelMaterial| {
        let mut primitive = Primitive::new(
            mesh.positions.clone(),
            mesh.normals.clone(),
            mesh.uvs.clone(),
            mesh.indices.clone(),
            material.clone(),
        );
        // A plant's packed data a corner: open to the sky, no lean, its
        // share of the flutter, no shade mask.
        if material.foliage_data {
            primitive.colors = mesh
                .flutter
                .iter()
                .map(|&share| [1.0, 0.0, share, 0.0])
                .collect();
        }
        primitive
    };
    let objects: Vec<(String, Vec<Primitive>)> = levels
        .iter()
        .enumerate()
        .map(|(index, level)| {
            let name = match index {
                0 => "Bank".to_owned(),
                _ => format!("Bank_LOD{index}"),
            };
            let mut primitives = vec![primitive(&level.silt, &silt)];
            if !level.leaves.indices.is_empty() {
                primitives.push(primitive(&level.leaves, &leaves));
            }
            (name, primitives)
        })
        .collect();
    let file_name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_owned();
    let maps = [
        (
            surface.to_owned(),
            MaterialMaps {
                base_color: Some(file_name(&files.color)),
                normal: Some(file_name(&files.normal)),
                ..MaterialMaps::default()
            },
        ),
        (
            "Leaves".to_owned(),
            MaterialMaps {
                base_color: Some(file_name(LEAF_CARD_COLOR)),
                normal: Some(file_name(LEAF_CARD_NORMAL)),
                ..MaterialMaps::default()
            },
        ),
    ];
    axcenity_mesh_edit::write_objects_glb(&objects, &maps)
}
