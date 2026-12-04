//! Terrains' GrassLayers as the renderer's [`GrassField`]s (foliage plan
//! G1): each layer's look from its properties, and where it grows as a
//! grid of samples over its terrain (the ground's height, and how much
//! grows there by the layer's TerrainLayer, slope and water rules and, for a
//! layer with a `PaintSlot`, by the Grass brush's paint; nothing over holes).
//!
//! The grid is kept between frames and only the chunks whose heights,
//! paint, painted water or painted grass changed are worked out again (each chunk counts
//! its edits, see `core::TerrainData`), so sculpting stays quick; anything
//! else about the rules or the terrain makes it again whole.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_core::{ClassName, Instance, InstanceId, TerrainData, Value, World};
use axcenity_render::{GrassField, GrassGround, GrassLook};
use axcenity_terrain::Placement;
use axcenity_terrain::materials::{self, MaterialRules};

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
    versions: Vec<(u64, u64, u64, u64)>,
    ground: Arc<GrassGround>,
}

/// GrassLayers' grids, kept between frames, by layer.
#[derive(Default)]
pub struct GrassCache {
    kept: HashMap<InstanceId, Kept>,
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
        let painted = data.water_at(x, z);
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
    fit * painted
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
        placement: Placement,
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
        let materials_rules = MaterialRules::of(world, terrain);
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
            let ground = self.ground(id, data, &placement, &materials_rules, rules);
            fields.push(GrassField {
                id: layer_id(id),
                ground,
                look: grass_look(layer),
            });
        }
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
        let versions: Vec<(u64, u64, u64, u64)> = (0..chunks_z)
            .flat_map(|cz| (0..chunks_x).map(move |cx| (cx, cz)))
            .map(|(cx, cz)| {
                (
                    data.chunk_height_version(cx, cz),
                    data.chunk_paint_version(cx, cz),
                    data.chunk_water_version(cx, cz),
                    data.chunk_grass_version(cx, cz),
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
        let [low, high] = height_range(&ground.samples);
        ground.height_range = [low, high];
        ground.key = NEXT_KEY.fetch_add(1, Ordering::Relaxed);
        kept.versions = versions;
        kept.ground.clone()
    }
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
            placement,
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
