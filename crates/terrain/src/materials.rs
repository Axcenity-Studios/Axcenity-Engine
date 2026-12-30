//! Which material layers cover the ground where, from the layers' automatic
//! rules and the hand-painted weights.
//!
//! Three things are kept apart, so changing the rules never loses paint:
//!
//! - **Automatic weights** come from each TerrainLayer's rule ([`LayerRule`]):
//!   the first layer covers everything, and each later layer whose rule holds
//!   covers the layers before it (so later layers win), with soft edges and
//!   noise to break them up. They're worked out again whenever the heights
//!   or the rules change, and never saved.
//! - **Paint** is saved with the terrain (`TerrainData::paint`): up to 255
//!   in all per sample. Whatever paint doesn't claim is left to the rules.
//! - **The final weights** ([`blend`]) mix the two and add up to 1. They're
//!   what the renderer draws.
//!
//! A rule can keep to the terrain's water or away from it, by how far
//! across the ground a sample is from its flood or painted water
//! ([`crate::shore::WaterDistances`]): mud along a lake's bank, rock kept
//! back from it.
//!
//! A terrain's Biomes ([`crate::biomes`]) lay their ground layers down
//! first, under every layer's own rule: the first layer covers whatever no
//! biome does.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use axcenity_core::{
    ClassName, InstanceId, MAX_TERRAIN_LAYERS, PaintWeights, TerrainData, Value, World,
};
use glam::Vec2;

use crate::Placement;
use crate::biomes::{self, BiomeRule, MAX_BIOMES, auto_biome_weights, blend_biomes};
use crate::noise::{Noise, smoothstep};
use crate::shore::{FAR_FROM_WATER, WaterDistances};

/// A rule's highest height and its furthest distance from water by
/// default: no limit.
pub const NO_LIMIT: f32 = 10000.0;

/// How many times its own noise's size the stretches of a bank are, bare
/// or wide ([`LayerRule::stretch`]): some 28 units for Bank Mud's 7.
pub const SHORE_STRETCHES: f32 = 4.0;

/// One layer's automatic rule: "where the height is between these and the
/// slope between those, cover the layers before with this one".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerRule {
    /// Units above the terrain's bottom.
    pub min_height: f32,
    pub max_height: f32,
    /// Units over which each height edge fades.
    pub height_fade: f32,
    /// Degrees from flat.
    pub min_slope: f32,
    pub max_slope: f32,
    pub slope_fade: f32,
    /// 0 to 1: how fully it covers.
    pub strength: f32,
    /// 0 to 1: how much noise moves its edges.
    pub noise: f32,
    /// Units across one bump of that noise.
    pub noise_scale: f32,
    /// Units from the terrain's water across the ground (0 in it): it
    /// covers between these, fading over `water_fade`. 0 and [`NO_LIMIT`]
    /// cover anywhere, with or without water.
    pub min_water: f32,
    pub max_water: f32,
    pub water_fade: f32,
}

impl Default for LayerRule {
    fn default() -> Self {
        Self {
            min_height: 0.0,
            max_height: 10000.0,
            height_fade: 4.0,
            min_slope: 0.0,
            max_slope: 90.0,
            slope_fade: 5.0,
            strength: 1.0,
            noise: 0.3,
            noise_scale: 24.0,
            min_water: 0.0,
            max_water: NO_LIMIT,
            water_fade: 2.0,
        }
    }
}

impl LayerRule {
    /// A TerrainLayer's rule, or `None` if its `AutoEnabled` is off.
    pub fn of(layer: &axcenity_core::Instance) -> Option<LayerRule> {
        if layer.property("AutoEnabled").and_then(Value::as_bool) != Some(true) {
            return None;
        }
        let number = |name, default: f32| {
            layer
                .property(name)
                .and_then(Value::as_number)
                .map_or(default, |n| n as f32)
        };
        let defaults = LayerRule::default();
        Some(LayerRule {
            min_height: number("MinHeight", defaults.min_height),
            max_height: number("MaxHeight", defaults.max_height),
            height_fade: number("HeightFade", defaults.height_fade).max(0.0),
            min_slope: number("MinSlope", defaults.min_slope),
            max_slope: number("MaxSlope", defaults.max_slope),
            slope_fade: number("SlopeFade", defaults.slope_fade).max(0.0),
            strength: number("RuleStrength", defaults.strength).clamp(0.0, 1.0),
            noise: number("RuleNoise", defaults.noise).clamp(0.0, 1.0),
            noise_scale: number("NoiseScale", defaults.noise_scale).max(0.1),
            min_water: number("MinWaterDistance", defaults.min_water).max(0.0),
            max_water: number("MaxWaterDistance", defaults.max_water).max(0.0),
            water_fade: number("WaterDistanceFade", defaults.water_fade).max(0.0),
        })
    }

    /// Whether how far it is from water counts.
    pub fn by_water(&self) -> bool {
        self.min_water > 0.0 || self.max_water < NO_LIMIT
    }

    /// The furthest from water it needs to know how far water is, in units
    /// (0 when that doesn't count): past its edges and their fade, and as
    /// far again as its noise moves them.
    pub fn water_reach(&self) -> f32 {
        if !self.by_water() {
            return 0.0;
        }
        let edge = if self.max_water < NO_LIMIT {
            // Twice as wide on its widest stretches.
            let widest = if self.noise > 0.0 { 2.0 } else { 1.0 };
            (self.max_water * widest).max(self.min_water)
        } else {
            self.min_water
        };
        edge + self.water_fade / 2.0 + self.water_noise_reach() + 1.0
    }

    /// The most units its noise moves a water edge.
    fn water_noise_reach(&self) -> f32 {
        self.noise * 2.0 * self.water_fade.max(1.0)
    }

    /// For a rule that keeps to the water, with noise: how much of the
    /// shore at `at` it may cover at all (0 on a bare stretch, where the
    /// grass comes right down to the water), and how much wider than
    /// `max_water` it reaches there (up to twice, a tongue of mud), from
    /// a second noise [`SHORE_STRETCHES`] times as large as its own. About
    /// `RuleNoise × 0.4` of the shore is bare: a third at 0.8. `None` for
    /// any other rule.
    fn stretch(&self, index: usize, at: Vec2) -> Option<(f32, f32)> {
        if self.noise <= 0.0 || self.max_water >= NO_LIMIT {
            return None;
        }
        let scale = self.noise_scale * SHORE_STRETCHES;
        let big = Noise::new(0xba4c ^ index as u64).fbm(at.x / scale, at.y / scale, 2, 0.5, 2.0);
        // The noise is near normal with a spread of about 0.23: this puts
        // the share bare below it.
        let bare = (self.noise * 0.4 - 0.5) * 0.6;
        let open = smoothstep(bare - 0.03, bare + 0.03, big);
        let wide = 1.0 + smoothstep(0.1, 0.35, big);
        Some((open, wide))
    }

    /// How much it covers at `height` units and `slope` degrees, `water`
    /// units from the terrain's water ([`FAR_FROM_WATER`] for none near),
    /// before noise: 0 to `strength`.
    pub fn coverage(&self, height: f32, slope: f32, water: f32) -> f32 {
        // Ground is never flatter than flat, steeper than a wall or below
        // the terrain's bottom, so an edge there only half covers dead-flat
        // ground (and its noise uncovers some). A rule by water, new on
        // 2026-12-30, leaves such edges open; older rules keep them, so
        // saved terrains look as they did.
        let open = self.by_water();
        let by_height = inside(
            height,
            (!open || self.min_height > 0.0).then_some(self.min_height),
            (!open || self.max_height < NO_LIMIT).then_some(self.max_height),
            self.height_fade,
        );
        let by_slope = inside(
            slope,
            (!open || self.min_slope > 0.0).then_some(self.min_slope),
            (!open || self.max_slope < 90.0).then_some(self.max_slope),
            self.slope_fade,
        );
        let by_water = inside(
            water,
            (self.min_water > 0.0).then_some(self.min_water),
            (self.max_water < NO_LIMIT).then_some(self.max_water),
            self.water_fade,
        );
        by_height * by_slope * by_water * self.strength
    }
}

/// 0 to 1: how far inside `low` to `high` `value` is, each edge fading
/// over `fade` units across it; an edge that's `None` is open.
fn inside(value: f32, low: Option<f32>, high: Option<f32>, fade: f32) -> f32 {
    let half = fade / 2.0;
    let above = low.map_or(1.0, |low| smoothstep(low - half, low + half, value));
    let below = high.map_or(1.0, |high| {
        1.0 - smoothstep(high - half, high + half, value)
    });
    above * below
}

/// The TerrainLayers a terrain blends: its first [`MAX_TERRAIN_LAYERS`]
/// TerrainLayer children, in order.
pub fn layers(world: &World, terrain: InstanceId) -> Vec<InstanceId> {
    world
        .get(terrain)
        .map(|instance| instance.children())
        .unwrap_or_default()
        .iter()
        .copied()
        .filter(|&child| {
            world
                .get(child)
                .is_some_and(|instance| instance.class() == ClassName::TerrainLayer)
        })
        .take(MAX_TERRAIN_LAYERS)
        .collect()
}

/// Every layer's rule (`None` where it has none), and every biome's
/// (`None` where it's switched off), with how far the ground is from the
/// terrain's water while a rule asks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialRules {
    pub rules: Vec<Option<LayerRule>>,
    pub biomes: Vec<Option<BiomeRule>>,
    /// While a rule keeps to the water or away from it and the terrain
    /// has water (see [`LayerRule::by_water`]).
    pub water: Option<Arc<WaterDistances>>,
}

impl MaterialRules {
    /// The rules of `terrain`'s layers and biomes.
    pub fn of(world: &World, terrain: InstanceId) -> Self {
        let layers = layers(world, terrain);
        let names: Vec<String> = layers
            .iter()
            .map(|&layer| {
                world
                    .get(layer)
                    .map_or_else(String::new, |i| i.name().to_owned())
            })
            .collect();
        let rules: Vec<Option<LayerRule>> = layers
            .into_iter()
            .map(|layer| world.get(layer).and_then(LayerRule::of))
            .collect();
        let biomes = biomes::biomes(world, terrain)
            .into_iter()
            .map(|biome| world.get(biome).and_then(|i| BiomeRule::of(i, &names)))
            .collect();
        let mut made = Self {
            rules,
            biomes,
            water: None,
        };
        if let (Some(instance), Some(data)) = (world.get(terrain), world.terrain(terrain))
            && let Some(placement) = Placement::of(instance)
        {
            made.measure_water(data, &placement, flood_of(instance));
        }
        made
    }

    /// Finds how far `data`'s ground is from its water again, for its
    /// rules that ask (with none, none), `flood` its flood's surface
    /// (world Y) while its `Water` is on: for a landscape drawn in place of
    /// the terrain's own, such as a preview.
    pub fn measure_water(&mut self, data: &TerrainData, placement: &Placement, flood: Option<f32>) {
        let reach = self
            .rules
            .iter()
            .flatten()
            .map(LayerRule::water_reach)
            .fold(0.0, f32::max);
        self.water = if reach > 0.0 {
            WaterDistances::of(data, placement, flood, reach)
        } else {
            None
        };
    }

    /// Changes whenever how far the ground in chunk (`cx`, `cz`) is from
    /// water does, while a rule asks; 0 otherwise. Kept apart from
    /// [`Self::key`] so painting water makes again only the chunks near it.
    pub fn water_key(&self, data: &TerrainData, cx: usize, cz: usize) -> u64 {
        self.water
            .as_ref()
            .map_or(0, |water| water.key_in(data.chunk_rect(cx, cz)))
    }

    /// How far sample (`x`, `z`) is from the water, in units, for the rules.
    pub fn water_at(&self, x: usize, z: usize) -> f32 {
        self.water
            .as_ref()
            .map_or(FAR_FROM_WATER, |water| water.at(x, z))
    }

    pub fn layer_count(&self) -> usize {
        self.rules.len()
    }

    /// Changes whenever a rule (or the number of layers) does.
    pub fn key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.rules.len().hash(&mut hasher);
        for rule in &self.rules {
            match rule {
                None => 0u8.hash(&mut hasher),
                Some(rule) => {
                    1u8.hash(&mut hasher);
                    for value in [
                        rule.min_height,
                        rule.max_height,
                        rule.height_fade,
                        rule.min_slope,
                        rule.max_slope,
                        rule.slope_fade,
                        rule.strength,
                        rule.noise,
                        rule.noise_scale,
                        rule.min_water,
                        rule.max_water,
                        rule.water_fade,
                    ] {
                        value.to_bits().hash(&mut hasher);
                    }
                }
            }
        }
        self.biomes.len().hash(&mut hasher);
        for biome in &self.biomes {
            match biome {
                None => 0u8.hash(&mut hasher),
                Some(biome) => {
                    1u8.hash(&mut hasher);
                    biome.hash_into(&mut hasher);
                }
            }
        }
        hasher.finish()
    }

    /// Each biome's automatic weight at a point (see [`Self::auto_weights`]).
    pub fn auto_biome_weights(&self, height: f32, slope: f32, at: Vec2) -> [f32; MAX_BIOMES] {
        auto_biome_weights(&self.biomes, height, slope, at)
    }

    /// The automatic weights at a point `height` units above the terrain's
    /// bottom, `slope` degrees steep, `water` units from the terrain's
    /// water ([`FAR_FROM_WATER`] for none near), `at` units (X, Z) from the
    /// terrain's corner (so moving the terrain doesn't move the noise). The
    /// first layer is underneath everything.
    pub fn auto_weights(
        &self,
        height: f32,
        slope: f32,
        water: f32,
        at: Vec2,
    ) -> [f32; MAX_TERRAIN_LAYERS] {
        let mut weights = [0.0; MAX_TERRAIN_LAYERS];
        if self.rules.is_empty() {
            return weights;
        }
        weights[0] = 1.0;
        // The biomes' ground first, where no layer's paint is.
        if self
            .biomes
            .iter()
            .any(|b| b.is_some_and(|b| b.ground.is_some()))
        {
            let covers = self.auto_biome_weights(height, slope, at);
            for (index, (biome, cover)) in self.biomes.iter().zip(covers).enumerate() {
                let Some(biome) = biome else {
                    continue;
                };
                if let Some(ground) = biome.ground
                    && ground < self.rules.len()
                    && cover > 0.0
                {
                    // Its patches take their share of its ground.
                    let patched = match biome.patch {
                        Some(patch) if patch < self.rules.len() => {
                            cover * biome.patch_cover(index, at)
                        }
                        _ => 0.0,
                    };
                    weights[0] -= cover;
                    weights[ground] += cover - patched;
                    if let Some(patch) = biome.patch.filter(|_| patched > 0.0) {
                        weights[patch] += patched;
                    }
                }
            }
            weights[0] = weights[0].max(0.0);
        }
        for (index, rule) in self.rules.iter().enumerate().skip(1) {
            let Some(rule) = rule else {
                continue;
            };
            let (mut height, mut slope, mut water) = (height, slope, water);
            if rule.noise > 0.0 {
                let noise = Noise::new(0x5eed ^ index as u64);
                let n = noise.fbm(
                    at.x / rule.noise_scale,
                    at.y / rule.noise_scale,
                    3,
                    0.5,
                    2.0,
                );
                // Moves the edges by up to twice their fade (at least a little).
                height += n * rule.noise * 2.0 * rule.height_fade.max(2.0);
                slope += n * rule.noise * 2.0 * rule.slope_fade.max(3.0);
                // A bank's edge wanders as far, but never into the water.
                if water < FAR_FROM_WATER {
                    water = (water + n * rule.water_noise_reach()).max(0.0);
                }
            }
            let mut cover = 1.0;
            if water < FAR_FROM_WATER
                && let Some((open, wide)) = rule.stretch(index, at)
            {
                water /= wide;
                cover = open;
            }
            let cover = cover * rule.coverage(height, slope, water);
            if cover <= 0.0 {
                continue;
            }
            for weight in &mut weights {
                *weight *= 1.0 - cover;
            }
            weights[index] += cover;
        }
        weights
    }
}

/// A Terrain's flood surface (world Y) while its `Water` is on.
pub fn flood_of(terrain: &axcenity_core::Instance) -> Option<f32> {
    if terrain.property("Water").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let level = terrain
        .property("WaterLevel")
        .and_then(Value::as_number)
        .map_or(0.0, |level| level as f32);
    Some(if level.is_finite() { level } else { 0.0 })
}

/// The final weights: paint where it's painted, the automatic weights in
/// what it leaves, adding up to 1 over the first `layer_count` layers.
/// Paint for a layer that's gone is ignored. With no layers, all 0.
pub fn blend(
    auto: [f32; MAX_TERRAIN_LAYERS],
    paint: PaintWeights,
    layer_count: usize,
) -> [f32; MAX_TERRAIN_LAYERS] {
    let mut weights = [0.0; MAX_TERRAIN_LAYERS];
    if layer_count == 0 {
        return weights;
    }
    let painted: f32 = paint
        .iter()
        .map(|&w| w as f32 / 255.0)
        .sum::<f32>()
        .min(1.0);
    for layer in 0..layer_count.min(MAX_TERRAIN_LAYERS) {
        weights[layer] = auto[layer] * (1.0 - painted) + paint[layer] as f32 / 255.0;
    }
    let total: f32 = weights.iter().sum();
    if total <= 1e-6 {
        weights[0] = 1.0;
        return weights;
    }
    weights.map(|w| w / total)
}

/// The final weights at sample (`x`, `z`).
pub fn sample_weights(
    data: &TerrainData,
    placement: &Placement,
    rules: &MaterialRules,
    x: usize,
    z: usize,
) -> [f32; MAX_TERRAIN_LAYERS] {
    let height = data.height(x as isize, z as isize) * placement.size.y;
    let slope = placement.slope_degrees(data, x, z);
    let at = Vec2::new(x as f32, z as f32) * placement.cell_size(data);
    let auto = rules.auto_weights(height, slope, rules.water_at(x, z), at);
    blend(auto, data.paint()[data.index(x, z)], rules.layer_count())
}

/// Each biome's final weight at sample (`x`, `z`), 0 to 1 (see
/// [`crate::biomes`]). All 0 with no biomes.
pub fn biome_weights(
    data: &TerrainData,
    placement: &Placement,
    rules: &MaterialRules,
    x: usize,
    z: usize,
) -> [f32; MAX_BIOMES] {
    if rules.biomes.is_empty() {
        return [0.0; MAX_BIOMES];
    }
    let height = data.height(x as isize, z as isize) * placement.size.y;
    let slope = placement.slope_degrees(data, x, z);
    let at = Vec2::new(x as f32, z as f32) * placement.cell_size(data);
    let auto = rules.auto_biome_weights(height, slope, at);
    blend_biomes(&rules.biomes, auto, data.paint()[data.index(x, z)])
}

/// The layer that covers the most at the sample nearest world (`x`, `z`),
/// for picking a layer from the ground. `None` off the terrain or with no layers.
pub fn dominant_layer(
    data: &TerrainData,
    placement: &Placement,
    rules: &MaterialRules,
    x: f32,
    z: f32,
) -> Option<usize> {
    if rules.layer_count() == 0 {
        return None;
    }
    let grid = placement.to_grid(data, x, z).round();
    let (size_x, size_z) = data.size();
    if grid.x < 0.0 || grid.y < 0.0 || grid.x >= size_x as f32 || grid.y >= size_z as f32 {
        return None;
    }
    let weights = sample_weights(data, placement, rules, grid.x as usize, grid.y as usize);
    weights
        .iter()
        .enumerate()
        .take(rules.layer_count())
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::Vector3;

    fn quiet(rule: LayerRule) -> Option<LayerRule> {
        Some(LayerRule { noise: 0.0, ..rule })
    }

    /// Grass underneath, rock on slopes over 35°, snow over 80 units.
    fn alpine() -> MaterialRules {
        MaterialRules {
            biomes: Vec::new(),
            water: None,
            rules: vec![
                None,
                quiet(LayerRule {
                    min_slope: 35.0,
                    ..LayerRule::default()
                }),
                quiet(LayerRule {
                    min_height: 80.0,
                    ..LayerRule::default()
                }),
            ],
        }
    }

    #[test]
    fn later_layers_cover_earlier_ones_where_their_rules_hold() {
        let rules = alpine();
        let at = Vec2::ZERO;
        let grass = rules.auto_weights(10.0, 5.0, FAR_FROM_WATER, at);
        assert_eq!(&grass[..3], &[1.0, 0.0, 0.0]);
        let rock = rules.auto_weights(10.0, 60.0, FAR_FROM_WATER, at);
        assert_eq!(&rock[..3], &[0.0, 1.0, 0.0]);
        let snow = rules.auto_weights(120.0, 60.0, FAR_FROM_WATER, at);
        assert_eq!(&snow[..3], &[0.0, 0.0, 1.0]);
        // At the edge, half and half.
        let edge = rules.auto_weights(80.0, 5.0, FAR_FROM_WATER, at);
        assert!((edge[0] - 0.5).abs() < 1e-5 && (edge[2] - 0.5).abs() < 1e-5);
        for weights in [grass, rock, snow, edge] {
            assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn about_a_third_of_a_noisy_banks_shore_is_bare_and_some_is_wide() {
        let bank = LayerRule {
            max_water: 2.5,
            noise: 0.8,
            noise_scale: 7.0,
            ..LayerRule::default()
        };
        let along: Vec<(f32, f32)> = (0..8000)
            .map(|i| bank.stretch(3, Vec2::new(i as f32 * 0.5, 40.0)).unwrap())
            .collect();
        let share = |f: &dyn Fn(&(f32, f32)) -> bool| {
            along.iter().filter(|s| f(s)).count() as f32 / along.len() as f32
        };
        let bare = share(&|&(open, _)| open < 0.5);
        assert!((0.2..0.45).contains(&bare), "{bare}");
        let wide = share(&|&(_, wide)| wide > 1.5);
        assert!((0.05..0.35).contains(&wide), "{wide}");
        // Bare stretches run on for several units, not a speckle.
        let changes = along
            .windows(2)
            .filter(|w| (w[0].0 < 0.5) != (w[1].0 < 0.5))
            .count();
        assert!(changes < 400, "{changes}");
        // A rule without noise, or not by water, has no stretches.
        assert!(
            LayerRule { noise: 0.0, ..bank }
                .stretch(3, Vec2::ZERO)
                .is_none()
        );
        assert!(LayerRule::default().stretch(3, Vec2::ZERO).is_none());
    }

    #[test]
    fn only_a_rule_by_water_covers_dead_flat_ground_fully() {
        // As saved terrains always drew it: MinSlope 0 is an edge.
        let old = LayerRule {
            max_slope: 10.0,
            ..LayerRule::default()
        };
        assert_eq!(old.coverage(20.0, 0.0, FAR_FROM_WATER), 0.5);
        let bank = LayerRule {
            max_water: 3.0,
            ..LayerRule::default()
        };
        assert_eq!(bank.coverage(20.0, 0.0, 1.0), 1.0);
        assert_eq!(bank.coverage(0.0, 0.0, 1.0), 1.0);
    }

    #[test]
    fn noise_moves_the_edges_the_same_way_every_time() {
        let mut rules = alpine();
        rules.rules[2] = Some(LayerRule {
            min_height: 80.0,
            noise: 1.0,
            ..LayerRule::default()
        });
        let a = rules.auto_weights(80.0, 5.0, FAR_FROM_WATER, Vec2::new(13.0, 7.0));
        let b = rules.auto_weights(80.0, 5.0, FAR_FROM_WATER, Vec2::new(13.0, 7.0));
        let c = rules.auto_weights(80.0, 5.0, FAR_FROM_WATER, Vec2::new(40.0, -21.0));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn paint_wins_where_painted_and_the_rules_fill_the_rest() {
        let auto = [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        // Nothing painted: all automatic.
        assert_eq!(blend(auto, [0; 8], 3)[1], 1.0);
        // Fully painted grass: all grass, whatever the rules say.
        let painted = blend(auto, [255, 0, 0, 0, 0, 0, 0, 0], 3);
        assert_eq!(&painted[..2], &[1.0, 0.0]);
        // Half painted.
        let half = blend(auto, [0, 0, 51, 0, 0, 0, 0, 0], 3);
        assert!((half[1] - 0.8).abs() < 1e-5 && (half[2] - 0.2).abs() < 1e-5);
        // Paint for a layer that was removed is ignored, and the weights
        // still add up to 1.
        let gone = blend(auto, [0, 0, 0, 0, 0, 255, 0, 0], 3);
        assert!((gone.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert_eq!(gone[5], 0.0);
        assert_eq!(blend(auto, [0; 8], 0), [0.0; 8]);
    }

    #[test]
    fn rules_come_from_the_terrains_layers_and_their_key_follows_them() {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        let grass = world.create(ClassName::TerrainLayer).unwrap();
        world.set_parent(grass, Some(terrain)).unwrap();
        let rock = world.create(ClassName::TerrainLayer).unwrap();
        world.set_parent(rock, Some(terrain)).unwrap();
        world
            .set_property(rock, "AutoEnabled", Value::Bool(true))
            .unwrap();
        world
            .set_property(rock, "MinSlope", Value::Number(40.0))
            .unwrap();
        let rules = MaterialRules::of(&world, terrain);
        assert_eq!(rules.layer_count(), 2);
        assert!(rules.rules[0].is_none());
        assert_eq!(rules.rules[1].unwrap().min_slope, 40.0);
        let key = rules.key();
        world
            .set_property(rock, "MinSlope", Value::Number(30.0))
            .unwrap();
        assert_ne!(MaterialRules::of(&world, terrain).key(), key);

        // Steep ground picks rock.
        let data = world.terrain(terrain).unwrap().clone();
        let mut data = (*data).clone();
        let all = data.bounds();
        let (size_x, _) = data.size();
        for (index, height) in data.heights_mut_in(all).iter_mut().enumerate() {
            *height = (index % size_x) as f32 / size_x as f32;
        }
        world
            .set_property(
                terrain,
                "Size",
                Value::Vector3(Vector3::new(256.0, 512.0, 256.0)),
            )
            .unwrap();
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        let rules = MaterialRules::of(&world, terrain);
        assert_eq!(dominant_layer(&data, &placement, &rules, 0.0, 0.0), Some(1));
        assert_eq!(dominant_layer(&data, &placement, &rules, 9999.0, 0.0), None);
    }

    /// Grass underneath, rock kept 6 units back from the water, mud
    /// within 3 of it (no noise), on a flat terrain with a square pond of
    /// painted water in the middle (`None`: no pond).
    fn pond(cells: Option<usize>) -> (World, InstanceId) {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        // A unit a cell.
        let (size_x, size_z) = world.terrain(terrain).unwrap().size();
        world
            .set_property(
                terrain,
                "Size",
                Value::Vector3(Vector3::new(size_x as f32 - 1.0, 64.0, size_z as f32 - 1.0)),
            )
            .unwrap();
        let layer = |world: &mut World, pairs: &[(&str, f64)]| {
            let layer = world.create(ClassName::TerrainLayer).unwrap();
            world.set_parent(layer, Some(terrain)).unwrap();
            if !pairs.is_empty() {
                world
                    .set_property(layer, "AutoEnabled", Value::Bool(true))
                    .unwrap();
            }
            for &(name, value) in pairs {
                world
                    .set_property(layer, name, Value::Number(value))
                    .unwrap();
            }
        };
        layer(&mut world, &[]);
        layer(
            &mut world,
            &[
                ("MinWaterDistance", 6.0),
                ("WaterDistanceFade", 1.0),
                ("RuleNoise", 0.0),
            ],
        );
        layer(
            &mut world,
            &[
                ("MaxWaterDistance", 3.0),
                ("WaterDistanceFade", 1.0),
                ("RuleNoise", 0.0),
            ],
        );
        // Half way up, clear of the height rules' bottom edge.
        let data = world.terrain_mut(terrain).unwrap();
        let all = data.bounds();
        data.heights_mut_in(all).fill(0.5);
        if let Some(cells) = cells {
            let data = world.terrain_mut(terrain).unwrap();
            let (size_x, size_z) = data.size();
            let (mid_x, mid_z) = (size_x / 2, size_z / 2);
            let rect = axcenity_core::SampleRect::new(
                mid_x - cells / 2,
                mid_z - cells / 2,
                mid_x + cells / 2,
                mid_z + cells / 2,
            );
            fill_water(data, rect);
        }
        (world, terrain)
    }

    /// Paints water over `rect`'s cells.
    fn fill_water(data: &mut TerrainData, rect: axcenity_core::SampleRect) {
        let (size_x, _) = data.size();
        let water = data.water_mut_in(rect);
        for z in rect.z0..rect.z1 {
            for x in rect.x0..rect.x1 {
                water[z * size_x + x] = 0.9;
            }
        }
    }

    /// The weights `units` (X) from the pond's east edge, along its middle.
    fn from_pond(world: &World, terrain: InstanceId, units: f32) -> [f32; MAX_TERRAIN_LAYERS] {
        let data = world.terrain(terrain).unwrap();
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        let rules = MaterialRules::of(world, terrain);
        let (size_x, size_z) = data.size();
        // The pond's cells reach to sample mid + 2 (its last cell's far side).
        let edge = size_x / 2 + 2;
        let step = placement.cell_size(data).x;
        let x = edge + (units / step).round() as usize;
        sample_weights(data, &placement, &rules, x, size_z / 2)
    }

    #[test]
    fn a_bank_keeps_to_the_water_and_rock_keeps_back_from_it() {
        let (world, terrain) = pond(Some(4));
        let rules = MaterialRules::of(&world, terrain);
        assert!(rules.water.is_some(), "its rules ask how far water is");
        // In the water and just out of it: mud.
        assert!(from_pond(&world, terrain, -1.0)[2] > 0.99);
        assert!(from_pond(&world, terrain, 2.0)[2] > 0.99);
        // Between the bank and where rock may start: the grass.
        let between = from_pond(&world, terrain, 4.5);
        assert!(between[0] > 0.9, "{between:?}");
        // Well away: rock.
        assert!(from_pond(&world, terrain, 12.0)[1] > 0.99);
        // With no water at all, no bank anywhere, and rock all over.
        let (dry, terrain) = pond(None);
        assert!(MaterialRules::of(&dry, terrain).water.is_none());
        let far = from_pond(&dry, terrain, 0.0);
        assert!(far[1] > 0.99 && far[2] == 0.0, "{far:?}");
    }

    #[test]
    fn paint_on_a_bank_stays_as_painted() {
        let (mut world, terrain) = pond(Some(4));
        let data = world.terrain_mut(terrain).unwrap();
        let (size_x, size_z) = data.size();
        let at = (size_x / 2 + 3, size_z / 2);
        let rect = axcenity_core::SampleRect::new(at.0, at.1, at.0 + 1, at.1 + 1);
        data.paint_mut_in(rect)[at.1 * size_x + at.0] = [255, 0, 0, 0, 0, 0, 0, 0];
        let data = world.terrain(terrain).unwrap();
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        let rules = MaterialRules::of(&world, terrain);
        let painted = sample_weights(data, &placement, &rules, at.0, at.1);
        assert_eq!(painted[0], 1.0, "{painted:?}");
        let beside = sample_weights(data, &placement, &rules, at.0 - 1, at.1);
        assert!(beside[2] > 0.99, "{beside:?}");
    }

    #[test]
    fn water_changes_only_the_chunks_near_it() {
        let (mut world, terrain) = pond(Some(4));
        let before = MaterialRules::of(&world, terrain);
        let data = world.terrain_mut(terrain).unwrap();
        let (chunks_x, chunks_z) = data.chunk_counts();
        let (size_x, size_z) = data.size();
        let corner = axcenity_core::SampleRect::new(1, 1, 3, 3);
        fill_water(data, corner);
        let after = MaterialRules::of(&world, terrain);
        let data = world.terrain(terrain).unwrap();
        assert_ne!(before.water_key(data, 0, 0), after.water_key(data, 0, 0));
        let (far_x, far_z) = (chunks_x - 1, chunks_z - 1);
        assert!(far_x > 0 && size_x > 8 && size_z > 8);
        assert_eq!(
            before.water_key(data, far_x, far_z),
            after.water_key(data, far_x, far_z)
        );
        // The rules themselves are as they were.
        assert_eq!(before.key(), after.key());
    }
}
