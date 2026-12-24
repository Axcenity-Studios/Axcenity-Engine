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

use super::canvas::Canvas;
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
}

/// The bank's levels of detail, finest first, from `canvas`'s heap (none
/// if nothing was heaped), with `cards` lying on it. Its box is the same
/// for every look: the picture's width, [`REACH`] of its height from the
/// curb, and from [`SINK`] under the ground to [`BOX_TOP`] above it.
pub(super) fn levels(canvas: &Canvas, cards: &[Card]) -> Vec<BankLevel> {
    if canvas.heap.iter().all(|&metres| metres <= 0.0) {
        return Vec::new();
    }
    let (w, h) = (canvas.width_m(), canvas.height_m());
    STEPS
        .iter()
        .enumerate()
        .map(|(index, &step)| {
            let (silt, scale) = level(canvas, step);
            let leaves = if index + 1 < STEPS.len() {
                leaf_cards::mesh(cards, w, h, h * REACH, BOX_TOP, index == 0, |at| {
                    let under = mean(canvas, at, Vec2::splat(0.005));
                    (under * scale - SINK).max(0.0)
                })
            } else {
                WearMesh::default()
            };
            BankLevel { silt, leaves }
        })
        .collect()
}

/// The level `step` metres between points, and the scale from the heap
/// to metres above its bottom.
fn level(canvas: &Canvas, step: f32) -> (WearMesh, f32) {
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let reach = h * REACH;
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
    // Its highest point at TOP, its bottom SINK down (each level, as the
    // coarser ones' means are lower).
    let highest = height.iter().copied().fold(0.0_f32, f32::max).max(1e-6);
    let scale = (TOP + SINK) / highest;
    for metres in &mut height {
        *metres = *metres * scale - SINK;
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
    let under = -SINK + 1e-4;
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
    // so the box is the same whatever the leaves do.
    let peak = positions.len() as u32;
    positions.push([0.0, BOX_TOP, h / 2.0 - reach / 2.0].map(|metres| metres * UNITS_A_METRE));
    normals.push([0.0, 1.0, 0.0]);
    uvs.push([0.5, REACH / 2.0]);
    indices.extend_from_slice(&[peak, peak, peak]);
    (
        WearMesh {
            positions,
            normals,
            uvs,
            indices,
            flutter: Vec::new(),
        },
        scale,
    )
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
    let silt = ModelMaterial {
        name: "Silt".to_owned(),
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
            "Silt".to_owned(),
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
