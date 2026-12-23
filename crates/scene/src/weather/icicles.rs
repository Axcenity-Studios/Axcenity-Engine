//! Icicles along the eaves (weathering stage 2): where the sky grid shows a
//! roof's top standing well over the ground beside it, the roof's edge is
//! found exactly with a few rays down (a binary search between the two
//! cells' middles), and icicles hang from it, as long as the Weather's
//! `Icicles` says (a Climate grows them in sunny frost). In a thaw they
//! drip. Works on any roof that collides: parts, a floor plan's roofs, a
//! house drawn as one baked model.
//!
//! Only generated draw items: nothing is added to the world, so each
//! device grows its own from the same Weather.

use std::sync::{Arc, OnceLock};

use axcenity_core::Vector3;
use axcenity_render::glam::{Mat4, Quat, Vec3};
use axcenity_render::{DrawItem, Material, MeshSource, Shape, WeatherSurface};
use rustc_hash::{FxHashMap, FxHashSet};

use super::{FIELD_SIZE, OPEN_SKY_Y, SkyGrid};
use crate::particles::Surfaces;

/// A roof's top must stand this many units over the next cell's for its
/// edge to carry icicles (as rain drips off it, `DRIP_LEDGE`).
pub(super) const EAVE_DROP: f32 = 1.5;
/// Only a roof the plants' crowns leave this open carries snow to melt.
const OPEN_ENOUGH: f32 = 0.3;
/// Edges are looked for and icicles drawn this far from the camera.
pub(super) const ICICLE_REACH: f32 = 30.0;
/// How many edges between two cells are measured an update.
const EDGES_AN_UPDATE: usize = 12;
/// Where along each unit of edge an icicle may hang, across it.
const ALONG: [f32; 6] = [
    -5.0 / 12.0,
    -0.25,
    -1.0 / 12.0,
    1.0 / 12.0,
    0.25,
    5.0 / 12.0,
];
/// Halvings of the step between the cells' middles: the edge is found to
/// within 1/32 of a unit.
const HALVINGS: usize = 5;
/// An edge measured from tops that have since moved more than this is
/// measured again.
const TOPS_MOVED: f32 = 0.1;
/// The longest an icicle gets at `Icicles` 1, in units, and the most of
/// the clear drop under the edge it may fill.
const LONGEST: f32 = 1.4;
const MOST_OF_DROP: f32 = 0.8;
/// How thick an icicle is at its root for its length, held between these.
const THICKNESS: f32 = 0.14;
const THINNEST: f32 = 0.03;
const THICKEST: f32 = 0.12;
/// The share of places along an edge that carry no icicle.
const GAPS: f32 = 0.25;
/// An icicle's top sits this far under the roof's top at its edge, its
/// middle this far in from the edge, so its root is in the fascia.
const ROOT_DOWN: f32 = 0.06;
const ROOT_IN: f32 = 0.02;
/// How many drops a second fall from each icicle in a full thaw.
pub(super) const DRIPS_A_SECOND: f32 = 0.6;

/// One edge between two cells: the higher's place in the world and the
/// way (one of four) the lower lies from it.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct EdgeKey {
    cell: [i32; 2],
    way: [i8; 2],
}

/// What was found along an edge, and the tops it was measured from.
#[derive(Clone, Debug)]
struct Edge {
    high: f32,
    low: f32,
    hangs: Vec<Hang>,
}

/// A place an icicle may hang from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hang {
    /// The root's middle, at the roof's top there.
    pub(super) at: Vec3,
    /// How far down it's clear under the edge.
    pub(super) clear: f32,
    /// The same for the same place, for its length and turn.
    pub(super) seed: u32,
}

/// Where the drops falling from one edge land: the middle of the line,
/// the way along it and the way out from under the roof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DripLine {
    pub(super) middle: Vec3,
    pub(super) along: Vec3,
    pub(super) out: Vec3,
}

/// The eaves round the camera and the icicles that hang from them.
#[derive(Debug, Default)]
pub(super) struct Eaves {
    edges: FxHashMap<EdgeKey, Edge>,
}

impl Eaves {
    pub(super) fn clear(&mut self) {
        self.edges.clear();
    }

    /// Finds the edges `grid` shows near `camera` (forgetting ones it no
    /// longer shows or whose tops moved) and measures up to
    /// [`EDGES_AN_UPDATE`] of the ones not yet measured, nearest first.
    pub(super) fn update(&mut self, grid: &SkyGrid, surfaces: &mut Surfaces, camera: Vec3) {
        let size = FIELD_SIZE as i32;
        let mut seen = FxHashSet::default();
        let mut wanted = Vec::new();
        for z in 0..size {
            for x in 0..size {
                let here = (z * size + x) as usize;
                let top = grid.roof_y[here];
                if !grid.sampled[here] || top <= OPEN_SKY_Y * 0.5 || grid.canopy[here] > OPEN_ENOUGH
                {
                    continue;
                }
                let middle = Vec3::new(
                    (grid.origin[0] + x) as f32 + 0.5,
                    top,
                    (grid.origin[1] + z) as f32 + 0.5,
                );
                if Vec3::new(middle.x - camera.x, 0.0, middle.z - camera.z).length() > ICICLE_REACH
                {
                    continue;
                }
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < 0 || nz < 0 || nx >= size || nz >= size {
                        continue;
                    }
                    let next = (nz * size + nx) as usize;
                    let low = grid.roof_y[next];
                    if !grid.sampled[next] || low <= OPEN_SKY_Y * 0.5 || top - low < EAVE_DROP {
                        continue;
                    }
                    let key = EdgeKey {
                        cell: [grid.origin[0] + x, grid.origin[1] + z],
                        way: [dx as i8, dz as i8],
                    };
                    seen.insert(key);
                    let fresh = self.edges.get(&key).is_some_and(|edge| {
                        (edge.high - top).abs() <= TOPS_MOVED
                            && (edge.low - low).abs() <= TOPS_MOVED
                    });
                    if !fresh {
                        let away = middle - camera;
                        wanted.push((away.x * away.x + away.z * away.z, key, top, low));
                    }
                }
            }
        }
        self.edges.retain(|key, _| seen.contains(key));
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, key, high, low) in wanted.iter().take(EDGES_AN_UPDATE) {
            let hangs = measure(key, high, low, surfaces);
            self.edges.insert(key, Edge { high, low, hangs });
        }
    }

    /// Every place an icicle may hang, measured so far.
    pub(super) fn hangs(&self) -> impl Iterator<Item = &Hang> {
        self.edges.values().flat_map(|edge| edge.hangs.iter())
    }

    /// Where the drops from each measured edge land ([`DripLine`]), in
    /// the same order whatever the map's: under the edge, on what's
    /// below it.
    pub(super) fn drip_lines(&self) -> Vec<DripLine> {
        let mut lines: Vec<(EdgeKey, DripLine)> = self
            .edges
            .iter()
            .filter(|(_, edge)| !edge.hangs.is_empty())
            .map(|(key, edge)| {
                let count = edge.hangs.len() as f32;
                let middle = edge
                    .hangs
                    .iter()
                    .map(|hang| hang.at - Vec3::Y * hang.clear)
                    .sum::<Vec3>()
                    / count;
                let out = Vec3::new(f32::from(key.way[0]), 0.0, f32::from(key.way[1]));
                let along = Vec3::new(-out.z, 0.0, out.x);
                (*key, DripLine { middle, along, out })
            })
            .collect();
        lines.sort_by_key(|(key, _)| (key.cell, key.way));
        lines.into_iter().map(|(_, line)| line).collect()
    }

    /// The icicles `icicles` (0 to 1) long hanging within reach of
    /// `camera`, as draw items.
    pub(super) fn draw(&self, icicles: f32, camera: Vec3) -> Vec<DrawItem> {
        if icicles <= 0.0 {
            return Vec::new();
        }
        let mut items = Vec::new();
        let mut hangs: Vec<&Hang> = self.hangs().collect();
        // The same order whatever the map's, so the picture is the same.
        hangs.sort_by_key(|hang| hang.seed);
        for hang in hangs {
            let Some(icicle) = icicle(hang, icicles) else {
                continue;
            };
            let away = hang.at - camera;
            if Vec3::new(away.x, 0.0, away.z).length() > ICICLE_REACH {
                continue;
            }
            items.push(icicle.item());
        }
        items
    }
}

/// Finds where the roof's edge is between the cell `key` names (its top
/// `high`) and the next one its way (its top `low`), at each of the
/// [`ALONG`] places across the edge: a ray down at each guess, halving the
/// step [`HALVINGS`] times. Then how far it's clear under the edge.
fn measure(key: EdgeKey, high: f32, low: f32, surfaces: &mut Surfaces) -> Vec<Hang> {
    let way = Vec3::new(key.way[0] as f32, 0.0, key.way[1] as f32);
    let across = Vec3::new(-way.z, 0.0, way.x);
    let middle = Vec3::new(key.cell[0] as f32 + 0.5, 0.0, key.cell[1] as f32 + 0.5);
    let split = (high + low) * 0.5;
    let from_y = high + 1.0;
    let to_y = low - 0.5;
    let down = |place: Vec3| {
        (
            Vector3::new(place.x, from_y, place.z),
            Vector3::new(place.x, to_y, place.z),
        )
    };
    let places: Vec<Vec3> = ALONG.iter().map(|&along| middle + across * along).collect();
    // Each place's step out: (inside, outside, the roof's top inside).
    let mut steps: Vec<Option<(f32, f32, f32)>> = vec![None; places.len()];
    // The roof must be there at the cell's middle, and the ground at the
    // next's.
    let mut paths: Vec<_> = places.iter().map(|&place| down(place)).collect();
    paths.extend(places.iter().map(|&place| down(place + way)));
    let hits = surfaces(None, &paths);
    for (index, step) in steps.iter_mut().enumerate() {
        let roof = hits[index].filter(|hit| hit.position.y > split);
        let ground = hits[index + places.len()].is_none_or(|hit| hit.position.y <= split);
        if let (Some(roof), true) = (roof, ground) {
            *step = Some((0.0, 1.0, roof.position.y));
        }
    }
    for _ in 0..HALVINGS {
        let guesses: Vec<(usize, f32)> = steps
            .iter()
            .enumerate()
            .filter_map(|(index, step)| {
                step.map(|(inside, outside, _)| (index, (inside + outside) * 0.5))
            })
            .collect();
        if guesses.is_empty() {
            return Vec::new();
        }
        let paths: Vec<_> = guesses
            .iter()
            .map(|&(index, t)| down(places[index] + way * t))
            .collect();
        let hits = surfaces(None, &paths);
        for (&(index, t), hit) in guesses.iter().zip(hits) {
            let Some((inside, outside, top)) = steps[index] else {
                continue;
            };
            steps[index] = Some(match hit.filter(|hit| hit.position.y > split) {
                Some(hit) => (t, outside, hit.position.y),
                None => (inside, t, top),
            });
        }
    }
    // How far it's clear under each edge: a ray down from just under the
    // roof's top, just outside it.
    let found: Vec<(usize, Vec3, f32)> = steps
        .iter()
        .enumerate()
        .filter_map(|(index, step)| {
            step.map(|(inside, _, top)| (index, places[index] + way * inside, top))
        })
        .collect();
    let paths: Vec<_> = found
        .iter()
        .map(|&(_, edge, top)| {
            let out = edge + way * 0.05;
            (
                Vector3::new(out.x, top - 0.02, out.z),
                Vector3::new(out.x, to_y, out.z),
            )
        })
        .collect();
    let hits = surfaces(None, &paths);
    found
        .into_iter()
        .zip(hits)
        .filter_map(|((index, edge, top), hit)| {
            let floor = hit.map_or(low, |hit| hit.position.y);
            let clear = top - floor;
            (clear > 0.3).then(|| Hang {
                at: Vec3::new(edge.x, top, edge.z) - way * ROOT_IN,
                clear,
                seed: seed_of(key, index),
            })
        })
        .collect()
}

fn seed_of(key: EdgeKey, index: usize) -> u32 {
    let mut seed = (key.cell[0] as u32).wrapping_mul(0x9E37_79B9)
        ^ (key.cell[1] as u32).wrapping_mul(0x85EB_CA6B)
        ^ ((key.way[0] as u32) << 3 ^ (key.way[1] as u32) << 5 ^ index as u32)
            .wrapping_mul(0xC2B2_AE35);
    seed ^= seed >> 15;
    seed = seed.wrapping_mul(0x2C1B_3C6D);
    seed ^ (seed >> 12)
}

/// A number from 0 to 1 from `seed` and `salt`.
fn unit(seed: u32, salt: u32) -> f32 {
    let mut value = seed ^ salt.wrapping_mul(0x27D4_EB2F);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    (value >> 8) as f32 / (1u32 << 24) as f32
}

/// One icicle: its root's middle, length and thickness, and turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Icicle {
    pub(super) root: Vec3,
    pub(super) length: f32,
    pub(super) thickness: f32,
    turn: f32,
}

/// The icicle hanging at `hang` at `icicles` (0 to 1), if any: most are
/// short and a few long, a quarter of places have none, and none fills
/// more than [`MOST_OF_DROP`] of the drop under it.
pub(super) fn icicle(hang: &Hang, icicles: f32) -> Option<Icicle> {
    if unit(hang.seed, 1) < GAPS {
        return None;
    }
    let share = unit(hang.seed, 2);
    let length = (icicles.clamp(0.0, 1.0) * LONGEST * (0.15 + 0.85 * share * share))
        .min(hang.clear * MOST_OF_DROP);
    if length < 0.05 {
        return None;
    }
    // A little off the even spacing, so they don't stand in a row.
    let jitter = Vec3::new(unit(hang.seed, 3) - 0.5, 0.0, unit(hang.seed, 4) - 0.5) * 0.08;
    Some(Icicle {
        root: hang.at + jitter - Vec3::Y * ROOT_DOWN,
        length,
        thickness: (length * THICKNESS).clamp(THINNEST, THICKEST),
        turn: unit(hang.seed, 5) * std::f32::consts::TAU,
    })
}

impl Icicle {
    /// Its tip, where a thaw's drops fall from.
    pub(super) fn tip(&self) -> Vec3 {
        self.root - Vec3::Y * self.length
    }

    fn item(&self) -> DrawItem {
        let transform = Mat4::from_scale_rotation_translation(
            Vec3::new(self.thickness, self.length, self.thickness),
            Quat::from_rotation_y(self.turn),
            self.root - Vec3::Y * (self.length * 0.5),
        );
        DrawItem {
            shape: Shape::Mesh(icicle_mesh()),
            transform,
            material: ice(),
            uv_tile: 0.0,
            casts_shadow: false,
            id: 0,
            cull_distance: ICICLE_REACH,
            lod_bias: 1.0,
            skin: None,
            sway: None,
            decal_role: Default::default(),
            // Ice takes no snow: rain and snow don't settle on it.
            weather: WeatherSurface::Interior,
        }
    }
}

/// Clear, glossy ice, a little blue.
fn ice() -> Material {
    Material {
        base_color: [0.72, 0.84, 0.92],
        roughness: 0.06,
        metalness: 0.0,
        clear_coat: 1.0,
        clear_coat_roughness: 0.03,
        ..Material::default()
    }
}

/// How many sides an icicle has round, and rings down it.
const SIDES: usize = 7;
const RINGS: usize = 6;

/// One icicle in the unit cube: its root a ring 1 across at the top, its
/// tip a point at the bottom, narrowing faster near the root and wavy
/// down its length where the water froze in turns.
struct IcicleMesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

fn icicle_mesh() -> Arc<dyn MeshSource> {
    static MESH: OnceLock<Arc<dyn MeshSource>> = OnceLock::new();
    MESH.get_or_init(|| Arc::new(IcicleMesh::new())).clone()
}

impl IcicleMesh {
    fn new() -> Self {
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut indices = Vec::new();
        // Radius at height share `t` down (0 the root, 1 the tip).
        let radius = |t: f32| {
            let taper = (1.0 - t).powf(1.6);
            let ripple = 1.0 + 0.12 * (t * 19.0).sin() * (1.0 - t);
            0.5 * taper * ripple
        };
        for ring in 0..RINGS {
            let t = ring as f32 / RINGS as f32;
            let r = radius(t);
            // The slope of the side, for the normals.
            let dr = (radius((t + 0.01).min(1.0)) - r) / 0.01;
            for side in 0..SIDES {
                let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
                let (sin, cos) = angle.sin_cos();
                positions.push([cos * r, 0.5 - t, sin * r]);
                let normal = Vec3::new(cos, -dr, sin).normalize();
                normals.push(normal.to_array());
            }
        }
        let tip = positions.len() as u32;
        positions.push([0.0, -0.5, 0.0]);
        normals.push([0.0, -1.0, 0.0]);
        let root = positions.len() as u32;
        positions.push([0.0, 0.5, 0.0]);
        normals.push([0.0, 1.0, 0.0]);
        let at = |ring: usize, side: usize| (ring * SIDES + side % SIDES) as u32;
        for ring in 0..RINGS - 1 {
            for side in 0..SIDES {
                let (a, b) = (at(ring, side), at(ring, side + 1));
                let (c, d) = (at(ring + 1, side), at(ring + 1, side + 1));
                indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
        for side in 0..SIDES {
            let last = RINGS - 1;
            indices.extend_from_slice(&[at(last, side), at(last, side + 1), tip]);
            indices.extend_from_slice(&[root, at(0, side + 1), at(0, side)]);
        }
        IcicleMesh {
            positions,
            normals,
            indices,
        }
    }
}

impl MeshSource for IcicleMesh {
    fn key(&self) -> u64 {
        0x1C1C_1E00_0000_0001
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
}

#[cfg(test)]
#[path = "icicles_tests.rs"]
mod tests;
