//! Terrains' GrassLayers as the renderer's [`GrassField`]s (foliage plan
//! G1): each layer's look from its properties, and where it grows as a
//! grid of samples over its terrain (the ground's height, and how much
//! grows there by the layer's TerrainLayer, slope and water rules and, for a
//! layer with a `PaintSlot`, by the Grass brush's paint; less where it was
//! thinned by hand; nothing over holes).
//!
//! The grid is kept between frames and only the chunks whose heights,
//! paint, painted water or painted grass changed are worked out again (each chunk counts
//! its edits, see `core::TerrainData`), so sculpting stays quick; anything
//! else about the rules or the terrain makes it again whole.
//!
//! Nothing grows under an anchored, colliding part lying on the ground,
//! such as a floor plan's floor (`procedural::obstacles`): its blades
//! would poke up through it.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Instance, InstanceId, TerrainData, Value, World};
use axcenity_procedural::obstacles::{Obstacle, Obstacles};
use axcenity_render::glam::Vec2;
use axcenity_render::{GrassField, GrassGround, GrassLook};
use axcenity_terrain::Placement;
use axcenity_terrain::materials::{self, MaterialRules};

mod pieces;

/// A new number for each grid sent, so the renderer sends it again.
static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

/// What a layer's grid was worked out from, besides each chunk's edits.
#[derive(Clone, Debug, PartialEq)]
struct Rules {
    uid: u64,
    samples: (usize, usize),
    placement: (axcenity_render::glam::Vec3, axcenity_render::glam::Vec3),
    materials: u64,
    layer: Option<usize>,
    threshold: f32,
    max_slope: f32,
    slope_fade: f32,
    underwater: bool,
    water: Option<f32>,
    /// The painted grass slot (0-based) it grows by, if it's painted.
    slot: Option<usize>,
}

/// One layer's kept grid.
struct Kept {
    rules: Rules,
    /// Each chunk's (heights, paint, water, grass) versions it was made from.
    versions: Vec<(u64, u64, u64, u64, u64)>,
    ground: Arc<GrassGround>,
    /// `ground` with nothing growing under parts, and what it was made
    /// from (the parts' and `ground`'s keys, and the blades' height).
    covered: Option<(u64, Arc<GrassGround>)>,
}

/// GrassLayers' grids, kept between frames, by layer.
#[derive(Default)]
pub struct GrassCache {
    kept: HashMap<InstanceId, Kept>,
    parts: Obstacles,
    /// Generated parts that cover the grass by their own pieces.
    pieces: pieces::PieceCovers,
}

fn number(instance: &Instance, name: &str, default: f32) -> f32 {
    instance
        .property(name)
        .and_then(Value::as_number)
        .map_or(default, |value| value as f32)
}

fn color(instance: &Instance, name: &str, default: [f32; 3]) -> [f32; 3] {
    instance
        .property(name)
        .and_then(Value::as_color3)
        .map_or(default, |c| [c.r, c.g, c.b])
}

/// A GrassLayer's look from its properties.
pub fn grass_look(instance: &Instance) -> GrassLook {
    let d = GrassLook::default();
    GrassLook {
        blade_height: number(instance, "BladeHeight", d.blade_height).max(0.01),
        blade_width: number(instance, "BladeWidth", d.blade_width).max(0.002),
        density: number(instance, "Density", d.density).clamp(0.05, 64.0),
        clumping: number(instance, "Clumping", d.clumping),
        clump_size: number(instance, "ClumpSize", d.clump_size),
        lean: number(instance, "Lean", d.lean),
        curvature: number(instance, "Curvature", d.curvature),
        wind_response: number(instance, "WindResponse", d.wind_response),
        root_color: color(instance, "RootColor", d.root_color),
        tip_color: color(instance, "TipColor", d.tip_color),
        dry_color: color(instance, "DryColor", d.dry_color),
        saturation: number(instance, "Saturation", d.saturation).clamp(0.0, 2.0),
        brightness: number(instance, "Brightness", d.brightness).clamp(0.0, 4.0),
        color_variation: number(instance, "ColorVariation", d.color_variation),
        dryness: number(instance, "Dryness", d.dryness),
        translucency: number(instance, "Translucency", d.translucency),
        weeds: number(instance, "Weeds", d.weeds),
        flowers: number(instance, "Flowers", d.flowers),
        seed_heads: number(instance, "SeedHeads", d.seed_heads),
        dead_brush: number(instance, "DeadBrush", d.dead_brush),
        flower_color: color(instance, "FlowerColor", d.flower_color),
        lawn: number(instance, "Lawn", d.lawn).clamp(0.0, 1.0),
        mowing_stripes: instance
            .property("MowingStripes")
            .and_then(Value::as_bool)
            .unwrap_or(d.mowing_stripes),
        stripe_angle: number(instance, "StripeAngle", d.stripe_angle),
        max_distance: number(instance, "MaxDistance", d.max_distance).clamp(1.0, 2000.0),
        seed: number(instance, "Seed", 1.0).max(0.0) as u32,
    }
}

/// How much of a layer grows at a sample: 0 to 1.
fn cover(
    data: &TerrainData,
    placement: &Placement,
    materials_rules: &MaterialRules,
    rules: &Rules,
    (x, z): (usize, usize),
) -> f32 {
    let painted = match rules.slot {
        Some(slot) => data.grass_at(x, z, slot),
        None => 1.0,
    };
    if painted <= 0.0 {
        return 0.0;
    }
    let height = data.height(x as isize, z as isize);
    let y = placement.world_y(height);
    if !rules.underwater {
        // Painted levels are in the heights' units, like the samples.
        let painted = data.water_at(x, z).map(|level| placement.world_y(level));
        let level = match (rules.water, painted) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        if level.is_some_and(|level| y < level) {
            return 0.0;
        }
    }
    let slope = placement.slope_degrees(data, x, z);
    let mut fit = 1.0 - ((slope - rules.max_slope) / rules.slope_fade.max(0.01)).clamp(0.0, 1.0);
    if fit <= 0.0 {
        return 0.0;
    }
    if let Some(layer) = rules.layer {
        let weights = materials::sample_weights(data, placement, materials_rules, x, z);
        let weight = weights.get(layer).copied().unwrap_or(0.0);
        // Thinning out over the 0.2 below its threshold.
        fit *= ((weight - (rules.threshold - 0.2)) / 0.2).clamp(0.0, 1.0);
    }
    // Grass taken away by hand (Remove and Thin grass, the Grass brush's
    // erase) goes from every layer.
    fit * painted * (1.0 - data.thinned_at(x, z))
}

/// The sample at (`x`, `z`): its ground's world Y and how much grows,
/// written as -1 minus that over a hole.
fn sample(
    data: &TerrainData,
    placement: &Placement,
    materials_rules: &MaterialRules,
    rules: &Rules,
    at: (usize, usize),
) -> [f32; 2] {
    let y = placement.world_y(data.height(at.0 as isize, at.1 as isize));
    let grows = cover(data, placement, materials_rules, rules, at);
    if data.is_hole(at.0, at.1) {
        [y, -1.0 - grows]
    } else {
        [y, grows]
    }
}

/// The painted grass slot (0-based) a GrassLayer grows by: its `PaintSlot`
/// less one, or `None` for 0 (it grows over the whole terrain). A slot past
/// the last grows nowhere, as a painted slot with nothing in it does.
pub fn paint_slot(layer: &Instance) -> Option<usize> {
    let slot = number(layer, "PaintSlot", 0.0).round();
    (slot >= 1.0).then(|| slot as usize - 1)
}

fn layer_id(id: InstanceId) -> u64 {
    let mut hasher = DefaultHasher::new();
    "grass layer".hash(&mut hasher);
    id.hash(&mut hasher);
    hasher.finish()
}

impl GrassCache {
    /// The fields of every enabled GrassLayer in `terrain` (whose landscape
    /// is `data`, placed by `placement`), added to `fields`.
    pub(crate) fn add_terrain(
        &mut self,
        world: &World,
        (terrain, instance): (InstanceId, &Instance),
        data: &Arc<TerrainData>,
        // Where it is, and the models of the parts on it (for their own
        // pieces; `None` in tests without any).
        (placement, assets): (Placement, Option<&Assets>),
        seen: &mut HashSet<InstanceId>,
        fields: &mut Vec<GrassField>,
    ) {
        let layers: Vec<InstanceId> = instance
            .children()
            .iter()
            .copied()
            .filter(|&child| {
                world.get(child).is_some_and(|layer| {
                    layer.class() == ClassName::GrassLayer
                        && layer.property("Enabled") != Some(&Value::Bool(false))
                })
            })
            .collect();
        if layers.is_empty() {
            return;
        }
        let (size_x, size_z) = data.size();
        if size_x < 2 || size_z < 2 {
            return;
        }
        let mut materials_rules = MaterialRules::of(world, terrain);
        materials_rules.measure_water(data, &placement, materials::flood_of(instance));
        let layer_names: Vec<String> = materials::layers(world, terrain)
            .into_iter()
            .map(|id| {
                world
                    .get(id)
                    .map(|i| i.name().to_owned())
                    .unwrap_or_default()
            })
            .collect();
        let water = (instance.property("Water") == Some(&Value::Bool(true)))
            .then(|| number(instance, "WaterLevel", 0.0));
        // The parts over this terrain.
        let corner = placement.to_world_xz(data, axcenity_render::glam::Vec2::ZERO);
        let far = corner + axcenity_render::glam::Vec2::new(placement.size.x, placement.size.z);
        // Those with pieces of their own cover the grass by them, not by
        // their box (a road's chunk; see `pieces`).
        let pieces: Vec<Arc<pieces::PartPieces>> = assets
            .map(|assets| self.pieces.update(world, assets))
            .unwrap_or_default()
            .into_iter()
            .filter(|part| {
                part.outlines.iter().any(|o| {
                    o.max.x >= corner.x
                        && o.max.y >= corner.y
                        && o.min.x <= far.x
                        && o.min.y <= far.y
                })
            })
            .collect();
        let by_pieces: HashSet<u64> = pieces.iter().map(|part| part.box_hash).collect();
        let over: Vec<Obstacle> = self
            .parts
            .update(world)
            .iter()
            .filter(|part| part.overlaps(corner, far, 0.0) && !by_pieces.contains(&part.hash))
            .cloned()
            .collect();
        for id in layers {
            let Some(layer) = world.get(id) else {
                continue;
            };
            seen.insert(id);
            let layer_name = layer
                .property("Layer")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let layer_index = (!layer_name.is_empty())
                .then(|| layer_names.iter().position(|name| name == layer_name))
                // A layer named but not found: none of the ground is it.
                .map(|found| found.unwrap_or(usize::MAX));
            let rules = Rules {
                uid: data.uid(),
                samples: (size_x, size_z),
                placement: (placement.position, placement.size),
                materials: if layer_index.is_some() {
                    materials_rules.key()
                } else {
                    0
                },
                layer: layer_index,
                threshold: number(layer, "LayerThreshold", 0.3),
                max_slope: number(layer, "MaxSlope", 40.0),
                slope_fade: number(layer, "SlopeFade", 8.0),
                underwater: layer.property("Underwater") == Some(&Value::Bool(true)),
                water,
                slot: paint_slot(layer),
            };
            let look = grass_look(layer);
            let ground = self.ground(id, data, &placement, &materials_rules, rules);
            let ground = self.uncovered(id, ground, (&over, &pieces), look.blade_height);
            fields.push(GrassField {
                id: layer_id(id),
                terrain: crate::terrain::layers_id(terrain),
                ground,
                look,
            });
        }
    }

    /// Layer `id`'s `ground` with nothing growing where a part in `parts`
    /// lies on it, as high as a blade (`blade_height`) or lower: kept until
    /// the parts or the ground change.
    fn uncovered(
        &mut self,
        id: InstanceId,
        ground: Arc<GrassGround>,
        (parts, pieces): (&[Obstacle], &[Arc<pieces::PartPieces>]),
        blade_height: f32,
    ) -> Arc<GrassGround> {
        if parts.is_empty() && pieces.is_empty() {
            return ground;
        }
        let mut hasher = DefaultHasher::new();
        ground.key.hash(&mut hasher);
        blade_height.to_bits().hash(&mut hasher);
        for part in parts {
            part.hash.hash(&mut hasher);
        }
        for part in pieces {
            part.hash.hash(&mut hasher);
        }
        let key = hasher.finish();
        let Some(kept) = self.kept.get_mut(&id) else {
            return ground;
        };
        if let Some((made_from, covered)) = &kept.covered
            && *made_from == key
        {
            return covered.clone();
        }
        let covered = Arc::new(without_parts(&ground, parts, pieces, blade_height));
        kept.covered = Some((key, covered.clone()));
        covered
    }

    /// Forgets the layers not in `seen`.
    pub(crate) fn keep_only(&mut self, seen: &HashSet<InstanceId>) {
        self.kept.retain(|id, _| seen.contains(id));
    }

    /// Layer `id`'s grid by `rules`, made again where it changed.
    fn ground(
        &mut self,
        id: InstanceId,
        data: &TerrainData,
        placement: &Placement,
        materials_rules: &MaterialRules,
        rules: Rules,
    ) -> Arc<GrassGround> {
        let (size_x, size_z) = data.size();
        let (chunks_x, chunks_z) = data.chunk_counts();
        let versions: Vec<(u64, u64, u64, u64, u64)> = (0..chunks_z)
            .flat_map(|cz| (0..chunks_x).map(move |cx| (cx, cz)))
            .map(|(cx, cz)| {
                (
                    data.chunk_height_version(cx, cz),
                    data.chunk_paint_version(cx, cz),
                    data.chunk_water_version(cx, cz),
                    data.chunk_grass_version(cx, cz),
                    // How far from water, while a layer's rule asks.
                    if rules.layer.is_some() {
                        materials_rules.water_key(data, cx, cz)
                    } else {
                        0
                    },
                )
            })
            .collect();
        let whole = self.kept.get(&id).is_none_or(|kept| kept.rules != rules);
        if whole {
            let mut samples = Vec::with_capacity(size_x * size_z);
            for z in 0..size_z {
                for x in 0..size_x {
                    samples.push(sample(data, placement, materials_rules, &rules, (x, z)));
                }
            }
            let ground = Arc::new(make_ground(data, placement, samples));
            self.kept.insert(
                id,
                Kept {
                    rules,
                    versions,
                    ground: ground.clone(),
                    covered: None,
                },
            );
            return ground;
        }
        let kept = self.kept.get_mut(&id).expect("checked above");
        if kept.versions == versions {
            return kept.ground.clone();
        }
        let changed: Vec<usize> = (0..versions.len())
            .filter(|&i| kept.versions[i] != versions[i])
            .collect();
        let ground = Arc::make_mut(&mut kept.ground);
        for i in changed {
            let rect = data.chunk_rect(i % chunks_x, i / chunks_x);
            for z in rect.z0..rect.z1 {
                for x in rect.x0..rect.x1 {
                    ground.samples[z * size_x + x] =
                        sample(data, placement, materials_rules, &kept.rules, (x, z));
                }
            }
        }
        // How far it's mown counts as grass for the versions: copied
        // whole, it's a byte a sample.
        ground.mown.clear();
        ground.mown.extend_from_slice(data.mown());
        let [low, high] = height_range(&ground.samples);
        ground.height_range = [low, high];
        ground.key = NEXT_KEY.fetch_add(1, Ordering::Relaxed);
        kept.versions = versions;
        kept.ground.clone()
    }
}

/// Units under the ground a part may reach down to and still cover the
/// grass: a floor laid with its top level with the ground does, give or
/// take rounding in the saved heights, but a baseplate sunk under the
/// terrain doesn't.
const UNDER: f32 = 0.25;

/// About how far apart (units) the spots of a ground's edge are
/// ([`GrassGround::edge`]): each of its samples' cells is split into as
/// many as come nearest (up to [`EDGE_MOST_SPLIT`] a side), so a corner or
/// a part smaller than a sample's cell is drawn nearly as it is.
const EDGE_SPOT: f32 = 0.5;
const EDGE_MOST_SPLIT: usize = 4;

/// The most spots a ground's edge has; a terrain with more samples splits
/// its cells into fewer.
const EDGE_MOST_SPOTS: usize = 1025 * 1025;

/// How far round a part, in spots, [`without_parts`] measures the ground's
/// distance from it: far enough that the four spots round any place near
/// its edge are all measured.
const EDGE_REACH: f32 = 2.0;

/// How far (units) over a part's own edge distance the edge read between
/// the spots may be under it, at the places [`without_parts`] checks: with
/// the blades' own 0.01 (`GRASS_EDGE_FOOT`), a blade's foot is never more
/// than a centimetre in under a part's edge.
const EDGE_TOLERANCE: f32 = 0.02;

/// How near (units) a part a spot counts as under it: pieces laid side by
/// side are rounded a hair apart.
const EDGE_SEAM: f32 = 0.005;

/// Places a side of a spot's cell that [`without_parts`] checks.
const EDGE_CHECKS: usize = 8;

/// One part or collision piece that keeps grass off, seen from above.
#[derive(Clone, Copy)]
enum Keeper<'a> {
    Part(&'a Obstacle),
    Piece(&'a pieces::Outline),
}

impl Keeper<'_> {
    fn bounds(self) -> (Vec2, Vec2) {
        match self {
            Keeper::Part(part) => (part.min, part.max),
            Keeper::Piece(outline) => (outline.min, outline.max),
        }
    }

    fn covers(self, at: Vec2, heights: (f32, f32), margin: f32) -> bool {
        match self {
            Keeper::Part(part) => part.covers(at, heights, margin),
            Keeper::Piece(outline) => outline.covers(at, heights, margin),
        }
    }

    /// How far `at` is from it seen from above: 0 under it.
    fn distance(self, at: Vec2) -> f32 {
        match self {
            Keeper::Part(part) => part.distance_from_above(at),
            Keeper::Piece(outline) => outline.distance(at),
        }
    }

    /// How far `at` is from its edge seen from above, below 0 under it.
    fn edge(self, at: Vec2) -> f32 {
        match self {
            Keeper::Part(part) => part.edge_from_above(at),
            Keeper::Piece(outline) => outline.edge(at),
        }
    }
}

/// `ground` with the [`GrassGround::edge`] of the parts in `parts` that
/// cover it, from just under the ground ([`UNDER`]) to `blade_height`
/// above it, and of the pieces of the parts in `pieces`. How much grows
/// is left as painted: under a part the ground can't be seen, and at its
/// edge the lawn's turf runs on up to it rather than showing a strip of
/// bare soil (where the grass stopped a sample short of a path's slab,
/// 2026-12-29). A part (or piece) is looked at only over the spots near
/// its box.
fn without_parts(
    ground: &GrassGround,
    parts: &[Obstacle],
    pieces: &[Arc<pieces::PartPieces>],
    blade_height: f32,
) -> GrassGround {
    let mut out = ground.clone();
    out.key = NEXT_KEY.fetch_add(1, Ordering::Relaxed);
    out.edge.clear();
    out.edge_split = 1;
    let (size_x, size_z) = (out.samples_x as usize, out.samples_z as usize);
    let [ox, oz] = out.origin;
    let [cx, cz] = out.cell;
    if size_x < 2 || size_z < 2 || cx <= 0.0 || cz <= 0.0 || out.samples.len() < size_x * size_z {
        return out;
    }
    let keepers: Vec<Keeper> = parts
        .iter()
        .map(Keeper::Part)
        .chain(
            pieces
                .iter()
                .flat_map(|part| &part.outlines)
                .map(Keeper::Piece),
        )
        .collect();
    if keepers.is_empty() {
        return out;
    }
    // The spots: each sample's cell split into `split` a side.
    let mut split = ((cx.max(cz) / EDGE_SPOT).round() as usize).clamp(1, EDGE_MOST_SPLIT);
    while split > 1 && ((size_x - 1) * split + 1) * ((size_z - 1) * split + 1) > EDGE_MOST_SPOTS {
        split -= 1;
    }
    let (nx, nz) = ((size_x - 1) * split + 1, (size_z - 1) * split + 1);
    let (sx, sz) = (cx / split as f32, cz / split as f32);
    let spot = sx.max(sz);
    // Far enough out, too, for a field's tufts (kept half a sample out).
    let reach = (EDGE_REACH * spot).max(0.5 * cx.max(cz) + spot);
    let place = |x: usize, z: usize| Vec2::new(ox + x as f32 * sx, oz + z as f32 * sz);
    // The ground's height at a spot, between the samples.
    let height = |x: usize, z: usize| {
        let (i, fx) = (
            (x / split).min(size_x - 2),
            (x as f32 / split as f32) - (x / split).min(size_x - 2) as f32,
        );
        let (j, fz) = (
            (z / split).min(size_z - 2),
            (z as f32 / split as f32) - (z / split).min(size_z - 2) as f32,
        );
        let y = |i: usize, j: usize| out.samples[j * size_x + i][0];
        let near = y(i, j) + (y(i + 1, j) - y(i, j)) * fx;
        let far = y(i, j + 1) + (y(i + 1, j + 1) - y(i, j + 1)) * fx;
        near + (far - near) * fz
    };
    // First how far each spot is from the parts seen from above, 0 under
    // one (exact for any number of parts and pieces together), and which
    // is nearest.
    const NONE: u32 = u32::MAX;
    let mut away = vec![reach; nx * nz];
    let mut nearest = vec![NONE; nx * nz];
    let index = |at: f32, origin: f32, cell: f32, size: usize| {
        ((at - origin) / cell).clamp(0.0, (size - 1) as f32)
    };
    let (mut low, mut high) = ((nx, nz), (0, 0));
    for (k, keeper) in keepers.iter().enumerate() {
        let (min, max) = keeper.bounds();
        let x0 = index(min.x - reach, ox, sx, nx).floor() as usize;
        let x1 = index(max.x + reach, ox, sx, nx).ceil() as usize;
        let z0 = index(min.y - reach, oz, sz, nz).floor() as usize;
        let z1 = index(max.y + reach, oz, sz, nz).ceil() as usize;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let i = z * nx + x;
                let at = place(x, z);
                let y = height(x, z);
                if !keeper.covers(at, (y - UNDER, y + blade_height), reach) {
                    continue;
                }
                // A hair's breadth between two pieces (rounding where a
                // wall is cut round a window) is under them both.
                let distance = Some(keeper.distance(at))
                    .filter(|&d| d > EDGE_SEAM)
                    .unwrap_or(0.0);
                if distance < away[i] {
                    away[i] = distance;
                    nearest[i] = k as u32;
                    low = (low.0.min(x), low.1.min(z));
                    high = (high.0.max(x), high.1.max(z));
                }
            }
        }
    }
    if low.0 > high.0 {
        return out;
    }
    // Then under a part how far in from its edge: from the spots round it
    // that aren't under one, how far it is to them less how far they are
    // from the edge. Never less than the real depth, so read between
    // spots a straight edge falls where it is.
    let around_x = (reach / sx).ceil() as isize;
    let around_z = (reach / sz).ceil() as isize;
    let mut edge = away.clone();
    for z in low.1..=high.1 {
        for x in low.0..=high.0 {
            if away[z * nx + x] > 0.0 {
                continue;
            }
            let mut depth = reach;
            for dz in -around_z..=around_z {
                for dx in -around_x..=around_x {
                    let (qx, qz) = (x as isize + dx, z as isize + dz);
                    if qx < 0 || qz < 0 || qx >= nx as isize || qz >= nz as isize {
                        continue;
                    }
                    let out_by = away[qz as usize * nx + qx as usize];
                    if out_by > 0.0 {
                        let apart = Vec2::new(dx as f32 * sx, dz as f32 * sz).length();
                        depth = depth.min(apart - out_by);
                    }
                }
            }
            edge[z * nx + x] = -depth.max(0.0);
        }
    }
    // Read between the spots, a corner (or a part smaller than a spot's
    // cell) isn't a straight edge: there the edge can read above 0 over
    // the part. Each cell a part reaches into is checked at places across
    // it against the parts nearest its corners, and where it reads more
    // than `EDGE_TOLERANCE` over how far in from their edge a place is,
    // all four are lowered until it doesn't (the grass then stops a
    // little short of a corner rather than growing through it).
    let within = spot * std::f32::consts::FRAC_1_SQRT_2;
    for _ in 0..4 {
        let mut lowered = false;
        for z in low.1..high.1.min(nz - 2) + 1 {
            for x in low.0..high.0.min(nx - 2) + 1 {
                let corners = [
                    z * nx + x,
                    z * nx + x + 1,
                    (z + 1) * nx + x,
                    (z + 1) * nx + x + 1,
                ];
                // No part in it, or all of it well under one (no blade
                // grows where it reads below 0).
                if corners.iter().all(|&i| away[i] > within)
                    || corners.iter().all(|&i| edge[i] < -EDGE_TOLERANCE)
                {
                    continue;
                }
                let mut near: Vec<u32> = corners.iter().map(|&i| nearest[i]).collect();
                near.sort_unstable();
                near.dedup();
                near.retain(|&k| k != NONE);
                let [a, b, c, d] = corners.map(|i| edge[i]);
                let mut worst = 0.0f32;
                for j in 0..EDGE_CHECKS {
                    for i in 0..EDGE_CHECKS {
                        let f = Vec2::new(
                            (i as f32 + 0.5) / EDGE_CHECKS as f32,
                            (j as f32 + 0.5) / EDGE_CHECKS as f32,
                        );
                        let read = (a + (b - a) * f.x) * (1.0 - f.y) + (c + (d - c) * f.x) * f.y;
                        if read <= -EDGE_TOLERANCE {
                            continue;
                        }
                        let at = place(x, z) + f * Vec2::new(sx, sz);
                        let real = near
                            .iter()
                            .map(|&k| keepers[k as usize].edge(at))
                            .fold(f32::INFINITY, f32::min);
                        if real < 0.0 {
                            worst = worst.max(read - real - EDGE_TOLERANCE);
                        }
                    }
                }
                if worst > 0.0 {
                    for i in corners {
                        edge[i] -= worst;
                    }
                    lowered = true;
                }
            }
        }
        if !lowered {
            break;
        }
    }
    out.edge = edge;
    out.edge_split = split as u32;
    out
}

fn height_range(samples: &[[f32; 2]]) -> [f32; 2] {
    samples
        .iter()
        .fold([f32::INFINITY, f32::NEG_INFINITY], |[low, high], s| {
            [low.min(s[0]), high.max(s[0])]
        })
}

fn make_ground(data: &TerrainData, placement: &Placement, samples: Vec<[f32; 2]>) -> GrassGround {
    let (size_x, size_z) = data.size();
    let corner = placement.to_world_xz(data, axcenity_render::glam::Vec2::ZERO);
    let cell = placement.cell_size(data);
    GrassGround {
        key: NEXT_KEY.fetch_add(1, Ordering::Relaxed),
        samples_x: size_x as u32,
        samples_z: size_z as u32,
        origin: [corner.x, corner.y],
        cell: [cell.x, cell.y],
        height_range: height_range(&samples),
        samples,
        mown: data.mown().to_vec(),
        edge: Vec::new(),
        edge_split: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::Vector3;

    fn terrain_world() -> (World, InstanceId) {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        world.set_parent(terrain, Some(world.workspace())).unwrap();
        world
            .set_property(
                terrain,
                "Size",
                Value::Vector3(Vector3::new(64.0, 20.0, 64.0)),
            )
            .unwrap();
        (world, terrain)
    }

    fn fields(world: &World, terrain: InstanceId, cache: &mut GrassCache) -> Vec<GrassField> {
        let instance = world.get(terrain).unwrap();
        let data = world.terrain(terrain).unwrap().clone();
        let placement = Placement::of(instance).unwrap();
        let mut fields = Vec::new();
        cache.add_terrain(
            world,
            (terrain, instance),
            &data,
            (placement, None),
            &mut HashSet::new(),
            &mut fields,
        );
        fields
    }

    #[test]
    fn a_grass_layer_in_a_terrain_is_drawn_and_a_disabled_one_is_not() {
        let (mut world, terrain) = terrain_world();
        let mut cache = GrassCache::default();
        assert!(fields(&world, terrain, &mut cache).is_empty());
        let layer = world.create(ClassName::GrassLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        let drawn = fields(&world, terrain, &mut cache);
        assert_eq!(drawn.len(), 1);
        let ground = &drawn[0].ground;
        let data = world.terrain(terrain).unwrap();
        assert_eq!(
            (ground.samples_x as usize, ground.samples_z as usize),
            data.size()
        );
        // Flat dry ground with no layer named: it grows everywhere.
        assert!(ground.samples.iter().all(|s| s[1] == 1.0));
        world
            .set_property(layer, "Enabled", Value::Bool(false))
            .unwrap();
        assert!(fields(&world, terrain, &mut cache).is_empty());
    }

    #[test]
    fn no_grass_grows_under_a_floor_lying_on_the_ground_until_it_moves() {
        let (mut world, terrain) = terrain_world();
        let layer = world.create(ClassName::GrassLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        let mut cache = GrassCache::default();
        let before = fields(&world, terrain, &mut cache)[0].ground.clone();
        let ground_y = before.samples[0][0];
        // A floor whose top is level with the ground, over the middle.
        let floor = world.create(ClassName::Part).unwrap();
        world.set_parent(floor, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            ("Size", Value::Vector3(Vector3::new(10.0, 0.5, 10.0))),
            (
                "Position",
                Value::Vector3(Vector3::new(0.0, ground_y - 0.25, 0.0)),
            ),
        ] {
            world.set_property(floor, name, value).unwrap();
        }
        // Under a part its edge is below 0 (none grows), beside it above.
        let grows_at = |ground: &GrassGround, x: f32, z: f32| {
            let i = ((x - ground.origin[0]) / ground.cell[0]).round() as usize;
            let j = ((z - ground.origin[1]) / ground.cell[1]).round() as usize;
            let k = j * ground.samples_x as usize + i;
            let split = ground.edge_split as usize;
            let row = (ground.samples_x as usize - 1) * split + 1;
            let spot = j * split * row + i * split;
            let under = ground.edge.get(spot).is_some_and(|&edge| edge <= 0.0);
            if under { 0.0 } else { ground.samples[k][1] }
        };
        let covered = fields(&world, terrain, &mut cache)[0].ground.clone();
        assert_ne!(covered.key, before.key, "sent again");
        assert_eq!(grows_at(&covered, 0.0, 0.0), 0.0, "under the floor");
        assert_eq!(grows_at(&covered, 3.0, -2.0), 0.0, "under the floor");
        assert_eq!(grows_at(&covered, 20.0, 0.0), 1.0, "beside it");
        // What's painted is left as it is, so the ground's lawn runs on
        // up to the floor.
        assert!(covered.samples.iter().all(|s| s[1] == 1.0));
        let again = fields(&world, terrain, &mut cache)[0].ground.key;
        assert_eq!(again, covered.key, "kept while nothing changed");
        // Raised well above the blades, the grass grows under it again.
        world
            .set_property(
                floor,
                "Position",
                Value::Vector3(Vector3::new(0.0, ground_y + 8.0, 0.0)),
            )
            .unwrap();
        let raised = fields(&world, terrain, &mut cache)[0].ground.clone();
        assert_eq!(grows_at(&raised, 0.0, 0.0), 1.0, "under a roof");
    }

    #[test]
    fn the_grid_is_kept_until_the_ground_changes() {
        let (mut world, terrain) = terrain_world();
        let layer = world.create(ClassName::GrassLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        let mut cache = GrassCache::default();
        let first = fields(&world, terrain, &mut cache)[0].ground.key;
        let again = fields(&world, terrain, &mut cache)[0].ground.key;
        assert_eq!(first, again, "nothing changed");
        // Its look isn't the grid's business.
        world
            .set_property(
                layer,
                "TipColor",
                Value::Color3(axcenity_core::Color3::new(1.0, 0.0, 0.0)),
            )
            .unwrap();
        assert_eq!(fields(&world, terrain, &mut cache)[0].ground.key, first);
        // Water over the whole terrain: nothing grows under it.
        world
            .set_property(terrain, "Water", Value::Bool(true))
            .unwrap();
        world
            .set_property(terrain, "WaterLevel", Value::Number(1000.0))
            .unwrap();
        let drowned = fields(&world, terrain, &mut cache);
        assert_ne!(drowned[0].ground.key, first);
        assert!(drowned[0].ground.samples.iter().all(|s| s[1] == 0.0));
    }

    #[test]
    fn no_grass_grows_under_painted_water_unless_it_may() {
        let (mut world, terrain) = terrain_world();
        // Up in the air, so heights and world heights differ.
        world
            .set_property(
                terrain,
                "Position",
                Value::Vector3(Vector3::new(0.0, 30.0, 0.0)),
            )
            .unwrap();
        let layer = world.create(ClassName::GrassLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        let size_x = world.terrain(terrain).unwrap().size().0;
        {
            let data = world.terrain_mut(terrain).unwrap();
            // A little above the flat ground, in the heights' units.
            let level = data.height(10, 10) + 0.01;
            let rect = axcenity_core::SampleRect::new(10, 10, 11, 11);
            data.water_mut_in(rect)[10 * size_x + 10] = level;
        }
        let mut cache = GrassCache::default();
        let wet = fields(&world, terrain, &mut cache);
        let samples = &wet[0].ground.samples;
        assert_eq!(samples[10 * size_x + 10][1], 0.0, "under the pond");
        assert_eq!(samples.iter().filter(|s| s[1] == 0.0).count(), 1);
        world
            .set_property(layer, "Underwater", Value::Bool(true))
            .unwrap();
        let reeds = fields(&world, terrain, &mut cache);
        assert!(reeds[0].ground.samples.iter().all(|s| s[1] == 1.0));
    }

    #[test]
    fn mown_grass_goes_to_the_renderer_beside_its_cover_and_none_means_none() {
        let (mut world, terrain) = terrain_world();
        let layer = world.create(ClassName::GrassLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        let mut cache = GrassCache::default();
        // Nothing mown sends nothing: it grows its full height, as before.
        let full = fields(&world, terrain, &mut cache);
        assert!(full[0].ground.mown.is_empty());
        let size_x = world.terrain(terrain).unwrap().size().0;
        {
            let data = world.terrain_mut(terrain).unwrap();
            let rect = axcenity_core::SampleRect::new(10, 10, 11, 11);
            data.mown_mut_in(rect)[10 * size_x + 10] = 170;
        }
        let mown = fields(&world, terrain, &mut cache);
        assert_ne!(mown[0].ground.key, full[0].ground.key, "sent again");
        assert_eq!(mown[0].ground.mown.len(), mown[0].ground.samples.len());
        assert_eq!(mown[0].ground.mown[10 * size_x + 10], 170);
        // Its cover is untouched: mown grass still grows there.
        assert_eq!(mown[0].ground.samples[10 * size_x + 10][1], 1.0);
    }

    #[test]
    fn thinned_grass_grows_less_of_every_layer_where_it_was_thinned() {
        let (mut world, terrain) = terrain_world();
        let layer = world.create(ClassName::GrassLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        let mut cache = GrassCache::default();
        let full = fields(&world, terrain, &mut cache);
        let size_x = world.terrain(terrain).unwrap().size().0;
        let (half, gone) = (10 * size_x + 10, 10 * size_x + 11);
        assert_eq!(full[0].ground.samples[gone][1], 1.0);
        {
            let data = world.terrain_mut(terrain).unwrap();
            let thinned = data.thinned_mut_in(axcenity_core::SampleRect::new(10, 10, 12, 11));
            thinned[half] = 128;
            thinned[gone] = 255;
        }
        let thinned = fields(&world, terrain, &mut cache);
        assert_ne!(thinned[0].ground.key, full[0].ground.key, "sent again");
        let samples = &thinned[0].ground.samples;
        assert!((samples[half][1] - 127.0 / 255.0).abs() < 1e-4);
        assert_eq!(samples[gone][1], 0.0);
        assert_eq!(samples[10 * size_x + 14][1], 1.0, "beside it grows");
    }

    #[test]
    fn a_painted_layer_grows_only_where_its_slot_is_painted() {
        let (mut world, terrain) = terrain_world();
        let layer = world.create(ClassName::GrassLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        world
            .set_property(layer, "PaintSlot", Value::Number(3.0))
            .unwrap();
        let mut cache = GrassCache::default();
        let bare = fields(&world, terrain, &mut cache);
        assert!(bare[0].ground.samples.iter().all(|s| s[1] == 0.0));
        let size_x = world.terrain(terrain).unwrap().size().0;
        {
            let data = world.terrain_mut(terrain).unwrap();
            let rect = axcenity_core::SampleRect::new(10, 10, 12, 11);
            let grass = data.grass_mut_in(rect);
            grass[10 * size_x + 10][2] = 255;
            grass[10 * size_x + 11][2] = 51;
            // Another slot's paint isn't this layer's.
            grass[10 * size_x + 11][0] = 200;
        }
        let painted = fields(&world, terrain, &mut cache);
        assert_ne!(painted[0].ground.key, bare[0].ground.key);
        let samples = &painted[0].ground.samples;
        assert_eq!(samples[10 * size_x + 10][1], 1.0);
        assert!((samples[10 * size_x + 11][1] - 0.2).abs() < 1e-6);
        let grown = samples.iter().filter(|s| s[1] > 0.0).count();
        assert_eq!(grown, 2);
        // Back to the whole terrain: it grows everywhere again.
        world
            .set_property(layer, "PaintSlot", Value::Number(0.0))
            .unwrap();
        let whole = fields(&world, terrain, &mut cache);
        assert!(whole[0].ground.samples.iter().all(|s| s[1] == 1.0));
    }

    #[test]
    fn a_layer_named_but_missing_grows_nowhere() {
        let (mut world, terrain) = terrain_world();
        let layer = world.create(ClassName::GrassLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        world
            .set_property(layer, "Layer", Value::String("Meadow".into()))
            .unwrap();
        let mut cache = GrassCache::default();
        let drawn = fields(&world, terrain, &mut cache);
        assert!(drawn[0].ground.samples.iter().all(|s| s[1] == 0.0));
    }

    #[test]
    fn its_look_comes_from_its_properties() {
        let mut world = World::new();
        let layer = world.create(ClassName::GrassLayer).unwrap();
        world
            .set_property(layer, "BladeHeight", Value::Number(2.5))
            .unwrap();
        world
            .set_property(layer, "Weeds", Value::Number(0.3))
            .unwrap();
        let look = grass_look(world.get(layer).unwrap());
        assert_eq!(look.blade_height, 2.5);
        assert_eq!(look.weeds, 0.3);
        assert_eq!(look.density, GrassLook::default().density);
    }
}
