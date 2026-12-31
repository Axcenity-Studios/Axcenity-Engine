//! What a Terrain's ScatterRules place (procedural worlds PW1): plants,
//! props and models spread over the ground by height, slope, material
//! layer, clumping noise and water, each rule keeping clear of what the
//! rules before it placed.
//!
//! Placement is a **hash grid**. A rule cuts the terrain (from its corner,
//! in units) into cells `Spacing` units across. Each cell has one candidate
//! spot, and whether it's used, where exactly, which model, its turn and
//! its scale come from the rule's seed and the cell's coordinates only
//! ([`Rng`], drawn in that order). So the result in one chunk never
//! depends on another chunk's result, the same rule gives the same layout
//! on every device, and "is anything of an earlier rule within
//! `AvoidRadius`?" means looking at that rule's few cells nearby.
//!
//! A rule inside a Biome (PW2) places only where that biome covers the
//! ground, thinning out with the biome's weight at its soft edges. No rule
//! places inside a TerrainPath's strip (PW4, [`KeepOff`]); a chunk is made
//! again when a strip that reaches it moves.
//!
//! To answer that near a chunk's edge, the earlier rules are worked out a
//! little past it: rule *k* over the chunk grown by how far the rules after
//! it that look at it (`AvoidRule`, `GatherRule`) reach ([`margin`]).

use std::collections::HashMap;

use axcenity_core::{
    ClassName, FoliageInstance, FoliageSource, Instance, InstanceId, MAX_TERRAIN_LAYERS,
    RemovedPlant, TerrainData, Value, World,
};
use axcenity_terrain::Placement;
use axcenity_terrain::biomes::MAX_BIOMES;
use axcenity_terrain::materials::{LayerRule, MaterialRules, biome_weights, sample_weights};
use axcenity_terrain::noise::{Noise, smoothstep};
use glam::Vec2;

use crate::obstacles::{Obstacle, Obstacles};
use crate::paths::{KeepOff, keep_offs};
use crate::rng::Rng;

/// The rules one terrain reads, at most (later ones are left out).
pub const MAX_RULES: usize = 16;
/// The closest a rule's cells can be, in units.
pub const MIN_SPACING: f32 = 1.0;
/// The farthest a rule keeps from earlier rules' spots, in units.
pub const MAX_AVOID_RADIUS: f32 = 32.0;
/// The deepest a rule sinks what it places, in units.
pub const MAX_SINK: f32 = 50.0;
/// The widest `ShoreWidth`, in units.
pub const MAX_SHORE_WIDTH: f32 = 16.0;
/// What one chunk can hold, at most, over all its rules.
pub const MAX_PER_CHUNK: usize = 4096;
/// How far a candidate moves from its cell's middle, as a share of the
/// cell, by default (`Randomness`): below 1, so two spots are always at
/// least a fifth of `Spacing` apart and the layout looks even rather than
/// clustered. A rule filling most of its cells shows the grid as rows
/// through it, though; at 1 (a spot anywhere in its cell) there's none, as
/// a forest wants (showcase shoot, 2026-12-21).
pub const JITTER: f32 = 0.8;

/// One ScatterRule's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    /// Its name, which a later rule's `AvoidRule` or `GatherRule` names.
    pub name: String,
    pub sources: Vec<FoliageSource>,
    pub seed: u64,
    pub spacing: f32,
    pub density: f32,
    /// The height and slope windows, as a TerrainLayer's rule (strength 1,
    /// no noise).
    pub window: LayerRule,
    /// The TerrainLayer (by its place among the terrain's layers) it grows
    /// on, and the least of it the ground must have.
    pub layer: Option<usize>,
    pub layer_threshold: f32,
    pub clumping: f32,
    pub clump_size: f32,
    /// How far each spot strays from its cell's middle, as a share of the
    /// cell (`Randomness`): [`JITTER`] by default.
    pub jitter: f32,
    pub avoid_radius: f32,
    /// Units round what the rules before it placed that it keeps within
    /// (`GatherRadius`): pebbles at the foot of a tuft. 0 for anywhere.
    pub gather_radius: f32,
    /// The earlier rule (by name) `avoid_radius` keeps clear of
    /// (`AvoidRule`), or `None` for every rule before it.
    pub avoid_rule: Option<String>,
    /// The earlier rule (by name) `gather_radius` keeps round
    /// (`GatherRule`), or `None` for every rule before it: moss and
    /// needles round the trunks of one rule's trees, not round the cones.
    pub gather_rule: Option<String>,
    pub underwater: bool,
    /// Whether it floats (`Floats`): it places only on water, the
    /// terrain's or painted, lying on the surface (duckweed, lily pads).
    pub floats: bool,
    /// Units from a water's edge, on either side, it keeps within
    /// (`ShoreWidth`); 0 for anywhere.
    pub shore: f32,
    /// Whether only painted water counts for it (`PaintedWaterOnly`):
    /// ponds, lakes and rivers, not the terrain's own water (a sea). It
    /// keeps off ground under the terrain's water, and its shore is a
    /// painted water's, so a pond's reeds don't line a sea made later.
    pub painted_only: bool,
    pub rotation: Vec2,
    pub scale: Vec2,
    pub collide: bool,
    /// Whether what it places casts a shadow (its `CastShadow`).
    pub shadow: bool,
    /// The Biome (by its place among the terrain's biomes) it's inside, if any.
    pub biome: Option<usize>,
    /// 0 to 1: how far what it places leans with the slope (PW5).
    pub lean: f32,
    /// Units what it places sinks into the ground at scale 1.
    pub sink: f32,
    /// With `AvoidParts`, the units it keeps from anchored parts.
    pub part_margin: Option<f32>,
}

impl Rule {
    /// A ScatterRule's settings, or `None` when it's switched off, places
    /// nothing (no usable `Models`, or a `Density` of 0), or names a
    /// `Layer` the terrain doesn't have. `layers` are the names of the
    /// terrain's TerrainLayers, in order.
    pub fn of(instance: &Instance, layers: &[String]) -> Option<Rule> {
        if instance.class() != ClassName::ScatterRule
            || instance.property("Enabled") != Some(&Value::Bool(true))
        {
            return None;
        }
        let number = |name, default: f32| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let pair = |name, default: Vec2| {
            instance
                .property(name)
                .and_then(Value::as_vector2)
                .map(|v| Vec2::new(v.x, v.y))
                .filter(|v| v.is_finite())
                .unwrap_or(default)
        };
        let text = |name| {
            instance
                .property(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let models = text("Models");
        let sources: Vec<FoliageSource> = models.split(';').filter_map(source).collect();
        let density = number("Density", 1.0).max(0.0);
        if sources.is_empty() || density <= 0.0 {
            return None;
        }
        let layer_name = text("Layer");
        let layer = if layer_name.is_empty() {
            None
        } else {
            Some(layers.iter().position(|name| *name == layer_name)?)
        };
        let seed = number("Seed", 1.0) as i64 as u64;
        let named = |name| Some(text(name)).filter(|rule: &String| !rule.is_empty());
        Some(Rule {
            name: instance.name().to_owned(),
            // Two rules with the same seed but different models don't
            // share their spots.
            seed: seed ^ fnv(models.as_bytes()),
            sources,
            spacing: number("Spacing", 8.0).max(MIN_SPACING),
            density,
            window: LayerRule {
                min_height: number("MinHeight", 0.0),
                max_height: number("MaxHeight", 10000.0),
                height_fade: number("HeightFade", 4.0).max(0.0),
                min_slope: number("MinSlope", 0.0),
                max_slope: number("MaxSlope", 35.0),
                slope_fade: number("SlopeFade", 5.0).max(0.0),
                strength: 1.0,
                noise: 0.0,
                noise_scale: 1.0,
                ..LayerRule::default()
            },
            layer,
            layer_threshold: number("LayerThreshold", 0.5).clamp(0.0, 1.0),
            clumping: number("Clumping", 0.0).clamp(0.0, 1.0),
            clump_size: number("ClumpSize", 48.0).max(1.0),
            jitter: number("Randomness", JITTER).clamp(0.0, 1.0),
            avoid_radius: number("AvoidRadius", 0.0).clamp(0.0, MAX_AVOID_RADIUS),
            gather_radius: number("GatherRadius", 0.0).clamp(0.0, MAX_AVOID_RADIUS),
            avoid_rule: named("AvoidRule"),
            gather_rule: named("GatherRule"),
            underwater: instance.property("Underwater") == Some(&Value::Bool(true)),
            floats: instance.property("Floats") == Some(&Value::Bool(true)),
            shore: number("ShoreWidth", 0.0).clamp(0.0, MAX_SHORE_WIDTH),
            painted_only: instance.property("PaintedWaterOnly") == Some(&Value::Bool(true)),
            rotation: pair("RotationRange", Vec2::new(0.0, 360.0)),
            scale: pair("ScaleRange", Vec2::new(0.85, 1.15)),
            collide: instance.property("CanCollide") == Some(&Value::Bool(true)),
            shadow: instance.property("CastShadow") != Some(&Value::Bool(false)),
            biome: None,
            lean: number("AlignToSlope", 0.0).clamp(0.0, 1.0),
            sink: number("SinkDepth", 0.0).clamp(0.0, MAX_SINK),
            part_margin: (instance.property("AvoidParts") == Some(&Value::Bool(true)))
                .then(|| number("PartMargin", 1.0).clamp(0.0, MAX_AVOID_RADIUS)),
        })
    }
}

/// One entry of a rule's `Models`: `plant:<name>` and `prop:<name>` for the
/// built-in ones, anything else a model file. `None` for an empty entry or
/// an unknown built-in.
pub fn source(entry: &str) -> Option<FoliageSource> {
    FoliageSource::from_entry(entry)
}

/// How a source is written in a rule's `Models` (the reverse of [`source`]).
pub fn entry(source: &FoliageSource) -> String {
    source.entry()
}

/// The ScatterRules a terrain uses, at most [`MAX_RULES`], in order: its
/// ScatterRule children, and those inside its Biomes where each Biome
/// stands among them, leaving out rules that are off or place nothing
/// and Biomes that are off.
pub fn rules_of(world: &World, terrain: InstanceId) -> Vec<Rule> {
    let layers: Vec<String> = axcenity_terrain::materials::layers(world, terrain)
        .into_iter()
        .filter_map(|layer| world.get(layer).map(|i| i.name().to_owned()))
        .collect();
    let biomes = axcenity_terrain::biomes::biomes(world, terrain);
    let children = world
        .get(terrain)
        .map(Instance::children)
        .unwrap_or_default();
    let mut rules = Vec::new();
    for (&id, child) in children
        .iter()
        .filter_map(|id| world.get(*id).map(|child| (id, child)))
    {
        match child.class() {
            ClassName::ScatterRule => rules.extend(Rule::of(child, &layers)),
            ClassName::Biome => {
                let Some(index) = biomes.iter().position(|&b| b == id) else {
                    continue;
                };
                if child.property("Enabled") != Some(&Value::Bool(true)) {
                    continue;
                }
                let inside = child
                    .children()
                    .iter()
                    .filter_map(|&rule| world.get(rule))
                    .filter_map(|rule| Rule::of(rule, &layers))
                    .map(|rule| Rule {
                        biome: Some(index),
                        ..rule
                    });
                rules.extend(inside);
            }
            _ => {}
        }
    }
    rules.truncate(MAX_RULES);
    rules
}

/// What the rules stand on: the terrain, where it is, its material rules
/// (for `Layer`), its water level (world Y), if it has water, the strips
/// they keep off and the parts rules with `AvoidParts` keep off.
pub struct Ground<'a> {
    pub data: &'a TerrainData,
    pub placement: Placement,
    pub materials: &'a MaterialRules,
    pub water: Option<f32>,
    pub keep_off: &'a [KeepOff],
    pub obstacles: &'a [Obstacle],
}

impl Ground<'_> {
    /// The terrain's corner (world X and Z), where rules measure from.
    fn corner(&self) -> Vec2 {
        self.placement.to_world_xz(self.data, Vec2::ZERO)
    }

    /// The strips that reach the box from `min` to `max` (units from the
    /// terrain's corner).
    fn strips_in(&self, min: Vec2, max: Vec2) -> Vec<&KeepOff> {
        let corner = self.corner();
        self.keep_off
            .iter()
            .filter(|strip| strip.overlaps(min + corner, max + corner))
            .collect()
    }

    /// The parts within `margin` of the box from `min` to `max` (units
    /// from the terrain's corner).
    fn parts_in(&self, min: Vec2, max: Vec2, margin: f32) -> Vec<&Obstacle> {
        let corner = self.corner();
        self.obstacles
            .iter()
            .filter(|part| part.overlaps(min + corner, max + corner, margin))
            .collect()
    }
}

/// The most units any of `rules` keeps from parts, or `None` when none
/// avoids them.
fn part_reach(rules: &[Rule]) -> Option<f32> {
    rules
        .iter()
        .filter_map(|rule| rule.part_margin)
        .reduce(f32::max)
}

/// Units past a chunk's edge each of `rules` has to be worked out to, so
/// the rules after it that keep clear of it (or gather round it) can tell
/// near the edge: the most, over the later rules that look at it (every
/// later rule with no `AvoidRule` or `GatherRule`, or the ones naming
/// it), of how far that rule looks plus how far that rule itself is
/// worked out. The last rule's is 0.
fn grows(rules: &[Rule]) -> Vec<f32> {
    let mut grows = vec![0.0f32; rules.len()];
    for k in (0..rules.len()).rev() {
        for j in k + 1..rules.len() {
            let later = &rules[j];
            let looks =
                |only: &Option<String>| only.as_ref().is_none_or(|name| *name == rules[k].name);
            let mut radius = 0.0f32;
            if looks(&later.avoid_rule) {
                radius = radius.max(later.avoid_radius);
            }
            if looks(&later.gather_rule) {
                radius = radius.max(later.gather_radius);
            }
            if radius > 0.0 {
                grows[k] = grows[k].max(radius + grows[j]);
            }
        }
    }
    grows
}

/// Units past a chunk's edge that rules have to be worked out to, so the
/// rules after them can keep clear (or gather round them) near the edge:
/// the most any of them needs ([`grows`]).
pub fn margin(rules: &[Rule]) -> f32 {
    grows(rules).into_iter().fold(0.0, f32::max)
}

/// Units past a chunk's edge whose ground and water its rules read: the
/// [`margin`], and the widest `ShoreWidth` (a shore is found by looking
/// that far for the water's edge).
fn ground_reach(rules: &[Rule]) -> f32 {
    margin(rules) + rules.iter().map(|rule| rule.shore).fold(0.0, f32::max)
}

/// Everything `rules` place in chunk (`cx`, `cz`) of `ground`, rule by
/// rule, cell by cell (so always in the same order).
pub fn chunk(rules: &[Rule], ground: &Ground, cx: usize, cz: usize) -> Vec<FoliageInstance> {
    let data = ground.data;
    let (size_x, size_z) = data.size();
    let rect = data.chunk_rect(cx, cz);
    let (chunks_x, chunks_z) = data.chunk_counts();
    let cell = ground.placement.cell_size(data);
    // The chunk's own samples: up to the next chunk's first, or the edge.
    let own_min = Vec2::new(rect.x0 as f32 * cell.x, rect.z0 as f32 * cell.y);
    let end = |chunk: usize, chunks: usize, first: usize, size: usize| {
        if chunk + 1 == chunks {
            size as f32
        } else {
            first as f32
        }
    };
    let own_max = Vec2::new(
        end(cx, chunks_x, rect.x1 - 1, size_x) * cell.x,
        end(cz, chunks_z, rect.z1 - 1, size_z) * cell.y,
    );
    let mut placed: Vec<Spots> = Vec::with_capacity(rules.len());
    let mut out = Vec::new();
    let all = Vec2::splat(margin(rules));
    let strips = ground.strips_in(own_min - all, own_max + all);
    let parts = part_reach(rules).map_or_else(Vec::new, |reach| {
        ground.parts_in(own_min - all, own_max + all, reach)
    });
    let grows = grows(rules);
    // The spots in this chunk whose plants were deleted or moved by hand.
    let removed: Vec<&RemovedPlant> = data
        .removed_plants()
        .iter()
        .filter(|spot| {
            spot.x >= rect.x0 as f32 - 1.0
                && spot.x <= rect.x1 as f32
                && spot.z >= rect.z0 as f32 - 1.0
                && spot.z <= rect.z1 as f32
        })
        .collect();
    for (index, rule) in rules.iter().enumerate() {
        let grow = Vec2::splat(grows[index]);
        // The earlier rules it keeps clear of and gathers round: all of
        // them, or the ones of the name it gives (none if no earlier rule
        // has it, so it gathers round nothing).
        let of = |only: &Option<String>| -> Vec<&Spots> {
            placed
                .iter()
                .zip(rules)
                .filter(|(_, earlier)| only.as_ref().is_none_or(|name| *name == earlier.name))
                .map(|(spots, _)| spots)
                .collect()
        };
        let spots = Spots::of(
            rule,
            ground,
            (own_min - grow, own_max + grow),
            (&of(&rule.avoid_rule), &of(&rule.gather_rule)),
            (&strips, &parts),
        );
        for spot in &spots.spots {
            let at = spot.at;
            if at.x >= own_min.x && at.y >= own_min.y && at.x < own_max.x && at.y < own_max.y {
                if out.len() >= MAX_PER_CHUNK {
                    return out;
                }
                let instance = FoliageInstance {
                    source: rule.sources[spot.source].clone(),
                    x: at.x / cell.x,
                    z: at.y / cell.y,
                    yaw: spot.yaw,
                    scale: spot.scale,
                    collide: rule.collide,
                    shadow: rule.shadow,
                    lean: if rule.floats { 0.0 } else { rule.lean },
                    // A floating spot is lifted (a negative sink) to the
                    // water's surface.
                    sink: if rule.floats {
                        -water_depth(ground, at / cell, true).unwrap_or(0.0)
                    } else {
                        rule.sink * spot.scale
                    },
                };
                // Left out, but still kept clear of and gathered round by
                // later rules, so taking a tree away leaves its
                // undergrowth as it was.
                if !removed.iter().any(|spot| instance.is_at(spot)) {
                    out.push(instance);
                }
            }
        }
        placed.push(spots);
    }
    out
}

/// One used candidate: where (units from the terrain's corner), which of
/// the rule's sources, its turn (radians) and its scale.
#[derive(Clone, Copy, Debug)]
struct Spot {
    at: Vec2,
    source: usize,
    yaw: f32,
    scale: f32,
}

/// A rule's used spots over a box, findable by cell.
struct Spots {
    spacing: f32,
    /// The first cell (X, Z) and how many cells across.
    first: (i64, i64),
    width: i64,
    depth: i64,
    /// Per cell, row by row: its spot's index in `spots`.
    cells: Vec<Option<u32>>,
    spots: Vec<Spot>,
}

impl Spots {
    /// The spots `rule` uses with candidates between `min` and `max`
    /// (units from the terrain's corner), keeping `AvoidRadius` from the
    /// spots in `avoid` and within `GatherRadius` of those in `gather`,
    /// out of `strips` and, with `AvoidParts`, away from `parts`.
    fn of(
        rule: &Rule,
        ground: &Ground,
        (min, max): (Vec2, Vec2),
        (avoid, gather): (&[&Spots], &[&Spots]),
        (strips, parts): (&[&KeepOff], &[&Obstacle]),
    ) -> Spots {
        let corner = ground.corner();
        let cell_size = ground.placement.cell_size(ground.data);
        let s = rule.spacing;
        let first = ((min.x / s).floor() as i64, (min.y / s).floor() as i64);
        let last = ((max.x / s).floor() as i64, (max.y / s).floor() as i64);
        let width = last.0 - first.0 + 1;
        let depth = last.1 - first.1 + 1;
        let mut spots = Spots {
            spacing: s,
            first,
            width,
            depth,
            cells: vec![None; (width * depth).max(0) as usize],
            spots: Vec::new(),
        };
        let clumps = Noise::new(rule.seed).offset(0xC1u64);
        let base = (rule.density * s * s / 100.0).min(1.0);
        for j in first.1..=last.1 {
            for i in first.0..=last.0 {
                let mut rng = Rng::new(rule.seed, cell_index(i, j));
                let at = Vec2::new(
                    (i as f32 + 0.5 + (rng.unit() - 0.5) * rule.jitter) * s,
                    (j as f32 + 0.5 + (rng.unit() - 0.5) * rule.jitter) * s,
                );
                let roll = rng.unit();
                if at.x < min.x || at.y < min.y || at.x >= max.x || at.y >= max.y {
                    continue;
                }
                if strips.iter().any(|strip| strip.clears(at + corner)) {
                    continue;
                }
                if let Some(margin) = rule.part_margin
                    && !parts.is_empty()
                {
                    let grid = at / cell_size;
                    let y = ground
                        .placement
                        .world_y(ground.data.height_at(grid.x, grid.y));
                    if parts.iter().any(|part| part.blocks(at + corner, y, margin)) {
                        continue;
                    }
                }
                let chance = base * suitability(rule, ground, at, &clumps);
                if roll >= chance {
                    continue;
                }
                if rule.avoid_radius > 0.0
                    && avoid
                        .iter()
                        .any(|other| other.any_within(at, rule.avoid_radius))
                {
                    continue;
                }
                if rule.gather_radius > 0.0
                    && !gather
                        .iter()
                        .any(|other| other.any_within(at, rule.gather_radius))
                {
                    continue;
                }
                let source = rng.below(rule.sources.len());
                let yaw = rng.range(rule.rotation.x, rule.rotation.y).to_radians();
                let scale = rng.range(rule.scale.x, rule.scale.y).max(0.01);
                let cell = ((j - first.1) * width + (i - first.0)) as usize;
                spots.cells[cell] = Some(spots.spots.len() as u32);
                spots.spots.push(Spot {
                    at,
                    source,
                    yaw,
                    scale,
                });
            }
        }
        spots
    }

    /// Whether any spot is within `radius` units of `at`.
    fn any_within(&self, at: Vec2, radius: f32) -> bool {
        let s = self.spacing;
        let low = (
            ((at.x - radius) / s).floor() as i64,
            ((at.y - radius) / s).floor() as i64,
        );
        let high = (
            ((at.x + radius) / s).floor() as i64,
            ((at.y + radius) / s).floor() as i64,
        );
        for j in low.1.max(self.first.1)..=high.1.min(self.first.1 + self.depth - 1) {
            for i in low.0.max(self.first.0)..=high.0.min(self.first.0 + self.width - 1) {
                let cell = ((j - self.first.1) * self.width + (i - self.first.0)) as usize;
                if let Some(index) = self.cells[cell]
                    && self.spots[index as usize].at.distance_squared(at) < radius * radius
                {
                    return true;
                }
            }
        }
        false
    }
}

/// Units of water over the ground at `grid` (samples from the terrain's
/// corner), the deeper of the terrain's own and the cell's painted water,
/// or `None` if it's dry; only the painted water's without `flood`.
fn water_depth(ground: &Ground, grid: Vec2, flood: bool) -> Option<f32> {
    let data = ground.data;
    let placement = &ground.placement;
    let floor = placement.world_y(data.height_at(grid.x, grid.y));
    let painted = data
        .water_at(grid.x.max(0.0) as usize, grid.y.max(0.0) as usize)
        .map(|level| placement.world_y(level));
    let top = match (ground.water.filter(|_| flood), painted) {
        (Some(a), Some(b)) => a.max(b),
        (a, b) => a.or(b)?,
    };
    (top > floor).then_some(top - floor)
}

/// 0 to 1: how well `rule` likes the ground at `at` (units from the
/// terrain's corner): 0 off the terrain, over a hole, under water it may
/// not stand in,
/// outside its height and slope windows, or off its layer; less away from
/// its clumps.
fn suitability(rule: &Rule, ground: &Ground, at: Vec2, clumps: &Noise) -> f32 {
    let data = ground.data;
    let placement = &ground.placement;
    let cell = placement.cell_size(data);
    let (size_x, size_z) = data.size();
    let grid = at / cell;
    if grid.x < 0.0 || grid.y < 0.0 || grid.x > (size_x - 1) as f32 || grid.y > (size_z - 1) as f32
    {
        return 0.0;
    }
    // Nothing stands over a hole (PW7).
    if data.hole_at(grid.x, grid.y) {
        return 0.0;
    }
    let height = data.height_at(grid.x, grid.y);
    // A rule of painted water only keeps off the terrain's own (a sea).
    let flooded = ground
        .water
        .is_some_and(|level| level > placement.world_y(data.height_at(grid.x, grid.y)));
    if rule.painted_only && flooded {
        return 0.0;
    }
    let wet = water_depth(ground, grid, !rule.painted_only).is_some();
    if (rule.floats && !wet) || (wet && !rule.underwater && !rule.floats) {
        return 0.0;
    }
    let (nx, nz) = (
        (grid.x.round() as usize).min(size_x - 1),
        (grid.y.round() as usize).min(size_z - 1),
    );
    let slope = placement.slope_degrees(data, nx, nz);
    let mut fit = window(&rule.window, height * placement.size.y, slope);
    if fit <= 0.0 {
        return 0.0;
    }
    if let Some(layer) = rule.layer {
        if layer >= MAX_TERRAIN_LAYERS {
            return 0.0;
        }
        let weights = sample_weights(data, placement, ground.materials, nx, nz);
        if weights[layer] < rule.layer_threshold {
            return 0.0;
        }
    }
    if let Some(biome) = rule.biome {
        if biome >= MAX_BIOMES {
            return 0.0;
        }
        fit *= biome_weights(data, placement, ground.materials, nx, nz)[biome];
        if fit <= 0.0 {
            return 0.0;
        }
    }
    if rule.clumping > 0.0 {
        let n = clumps.fbm(at.x / rule.clump_size, at.y / rule.clump_size, 3, 0.5, 2.0);
        let inside = smoothstep(-0.15, 0.25, n);
        fit *= 1.0 - rule.clumping * (1.0 - inside);
    }
    // Last, as it's the dearest: the edge of the water within ShoreWidth.
    if rule.shore > 0.0 && fit > 0.0 {
        fit *= shore_fit(ground, grid, wet, rule.shore, !rule.painted_only);
    }
    fit
}

/// 1 at a water's edge, thinning to 0 at `width` units from it, on either
/// side: the distance from `grid` to the nearest sample whose wetness
/// differs from `wet`, found ring by ring outwards so a spot near the
/// edge stops early. The terrain's own water counts only with `flood`.
fn shore_fit(ground: &Ground, grid: Vec2, wet: bool, width: f32, flood: bool) -> f32 {
    let (size_x, size_z) = ground.data.size();
    let cell = ground.placement.cell_size(ground.data);
    let reach = (width / cell.min_element()).ceil() as i64;
    let (gx, gz) = (grid.x.round() as i64, grid.y.round() as i64);
    let mut nearest = f32::INFINITY;
    for ring in 0..=reach {
        for dz in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs().max(dz.abs()) != ring {
                    continue;
                }
                let (x, z) = (gx + dx, gz + dz);
                if x < 0 || z < 0 || x >= size_x as i64 || z >= size_z as i64 {
                    continue;
                }
                let sample = Vec2::new(x as f32, z as f32);
                if water_depth(ground, sample, flood).is_some() != wet {
                    nearest = nearest.min(((sample - grid) * cell).length());
                }
            }
        }
        // Every sample not yet looked at is at least ring + 1 cells away.
        if nearest <= (ring + 1) as f32 * cell.min_element() {
            break;
        }
    }
    1.0 - smoothstep(width * 0.4, width, nearest)
}

/// 0 to 1: how far inside its height and slope windows a spot is. Unlike
/// a TerrainLayer's rule, an edge at the very bottom (0 units, flat) or the
/// very top (90 degrees, or no top) is open, so a rule from 0 degrees
/// covers flat ground fully.
fn window(window: &LayerRule, height: f32, slope: f32) -> f32 {
    let edge = |value: f32, low: f32, high: f32, fade: f32, bottom: f32, top: f32| {
        let half = fade / 2.0;
        let above = if low <= bottom {
            1.0
        } else {
            smoothstep(low - half, low + half, value)
        };
        let below = if high >= top {
            1.0
        } else {
            1.0 - smoothstep(high - half, high + half, value)
        };
        above * below
    };
    edge(
        height,
        window.min_height,
        window.max_height,
        window.height_fade,
        0.0,
        f32::MAX,
    ) * edge(
        slope,
        window.min_slope,
        window.max_slope,
        window.slope_fade,
        0.0,
        90.0,
    )
}

/// A cell's number for its generator: both coordinates, mixed by `Rng`.
fn cell_index(i: i64, j: i64) -> u64 {
    (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (j as u64).rotate_left(32)
}

/// The 64-bit FNV-1a hash, the same in every build.
pub(crate) fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Keeps every terrain's generated foliage up to date. One per world, kept
/// by [`Generators`](crate::Generators).
#[derive(Default)]
pub struct TerrainScatter {
    /// Per terrain: a fingerprint of everything its foliage was last
    /// checked against, so an unchanged terrain costs one pass over its
    /// chunk versions.
    seen: HashMap<InstanceId, u64>,
    obstacles: Obstacles,
}

impl TerrainScatter {
    /// Makes again the generated foliage of every terrain chunk whose
    /// inputs changed (its own and nearby heights and paint, the terrain's
    /// rules, layers, place and water), and clears it from terrains
    /// without rules. Returns how many chunks were made. Nothing it does
    /// is an edit: the result isn't saved, and every device makes the same.
    pub fn update(&mut self, world: &mut World) -> usize {
        let terrains = world.all_below(world.root(), |class| class == ClassName::Terrain);
        self.seen.retain(|id, _| terrains.contains(id));
        let mut made = 0;
        let mut strips = None;
        for terrain in terrains {
            made += self.update_terrain(world, terrain, &mut strips);
        }
        made
    }

    /// `strips` is every TerrainPath's keep-off strip, worked out by the
    /// first terrain with rules.
    fn update_terrain(
        &mut self,
        world: &mut World,
        terrain: InstanceId,
        strips: &mut Option<Vec<KeepOff>>,
    ) -> usize {
        let Some(placement) = world.get(terrain).and_then(Placement::of) else {
            return 0;
        };
        let Some(data) = world.terrain(terrain) else {
            return 0;
        };
        let rules = rules_of(world, terrain);
        let (chunks_x, chunks_z) = data.chunk_counts();
        if rules.is_empty() {
            self.seen.remove(&terrain);
            let any =
                (0..chunks_z).any(|cz| (0..chunks_x).any(|cx| data.generated_key(cx, cz) != 0));
            if any && let Some(data) = world.terrain_generated_mut(terrain) {
                data.clear_generated();
            }
            return 0;
        }
        let strips: &[KeepOff] = strips.get_or_insert_with(|| keep_offs(world));
        let part_reach = part_reach(&rules);
        let obstacles: &[Obstacle] = if part_reach.is_some() {
            self.obstacles.update(world)
        } else {
            &[]
        };
        let materials = MaterialRules::of(world, terrain);
        let water = world
            .get(terrain)
            .filter(|i| i.property("Water") == Some(&Value::Bool(true)))
            .and_then(|i| i.property("WaterLevel"))
            .and_then(Value::as_number)
            .map(|level| level as f32);
        let signature = {
            let mut text = format!("{rules:?}|{placement:?}|{water:?}|{:?}", data.size());
            if rules
                .iter()
                .any(|rule| rule.layer.is_some() || rule.biome.is_some())
            {
                text.push_str(&format!("|{}", materials.key()));
            }
            fnv(text.as_bytes())
        };
        let strips_key = strips
            .iter()
            .map(|strip| strip.hash)
            .chain(obstacles.iter().map(|part| part.hash))
            .fold(signature, mix_in);
        let mut fingerprint = mix_in(strips_key, data.generated_version());
        fingerprint = mix_in(fingerprint, data.removed_version());
        for cz in 0..chunks_z {
            for cx in 0..chunks_x {
                fingerprint = mix_in(fingerprint, data.chunk_height_version(cx, cz));
                fingerprint = mix_in(fingerprint, data.chunk_paint_version(cx, cz));
                fingerprint = mix_in(fingerprint, data.chunk_water_version(cx, cz));
            }
        }
        if self.seen.get(&terrain) == Some(&fingerprint) {
            return 0;
        }
        // The chunks around each one whose ground its rules look at.
        let cell = placement.cell_size(data);
        let chunk_studs = CHUNK_STUDS_CELLS * cell.x.min(cell.y);
        let ring = (ground_reach(&rules) / chunk_studs.max(f32::EPSILON)).ceil() as usize;
        // Each chunk's key starts with the strips and parts that reach its
        // rules: each one's box, grown by how far the rules look, mixed
        // into the chunks it covers (in a set order).
        let corner = placement.to_world_xz(data, Vec2::ZERO);
        let reach = margin(&rules) + cell.max_element();
        let mut keys = vec![signature; chunks_x * chunks_z];
        let chunk_at = |p: Vec2| {
            let grid = (p - corner) / cell / CHUNK_STUDS_CELLS;
            (
                (grid.x.floor().max(0.0) as usize).min(chunks_x - 1),
                (grid.y.floor().max(0.0) as usize).min(chunks_z - 1),
            )
        };
        let boxes = strips
            .iter()
            .map(|strip| (strip.min, strip.max, strip.hash, reach))
            .chain(obstacles.iter().map(|part| {
                let grow = reach + part_reach.unwrap_or(0.0);
                (part.min, part.max, part.hash, grow)
            }));
        for (min, max, hash, grow) in boxes {
            let (low, high) = (
                chunk_at(min - Vec2::splat(grow)),
                chunk_at(max + Vec2::splat(grow)),
            );
            if max.x + grow < corner.x
                || max.y + grow < corner.y
                || min.x - grow > corner.x + placement.size.x
                || min.y - grow > corner.y + placement.size.z
            {
                continue;
            }
            for z in low.1..=high.1 {
                for x in low.0..=high.0 {
                    keys[z * chunks_x + x] = mix_in(keys[z * chunks_x + x], hash);
                }
            }
        }
        // A chunk's spots taken away by hand are in its key too.
        for spot in data.removed_plants() {
            let (x, z) = removed_chunk(data, spot);
            let slot = &mut keys[z * chunks_x + x];
            *slot = mix_in(
                mix_in(*slot, u64::from(spot.x.to_bits())),
                u64::from(spot.z.to_bits()),
            );
        }
        let mut dirty = Vec::new();
        for cz in 0..chunks_z {
            for cx in 0..chunks_x {
                let mut key = keys[cz * chunks_x + cx];
                for z in cz.saturating_sub(ring)..=(cz + ring).min(chunks_z - 1) {
                    for x in cx.saturating_sub(ring)..=(cx + ring).min(chunks_x - 1) {
                        key = mix_in(key, data.chunk_height_version(x, z));
                        key = mix_in(key, data.chunk_paint_version(x, z));
                        key = mix_in(key, data.chunk_water_version(x, z));
                    }
                }
                let key = key.max(1);
                if data.generated_key(cx, cz) != key {
                    dirty.push((cx, cz, key));
                }
            }
        }
        let count = dirty.len();
        if !dirty.is_empty() {
            let ground = Ground {
                data,
                placement,
                materials: &materials,
                water,
                keep_off: strips,
                obstacles,
            };
            let results = make_chunks(&rules, &ground, &dirty);
            if let Some(data) = world.terrain_generated_mut(terrain) {
                for ((cx, cz, key), instances) in dirty.into_iter().zip(results) {
                    data.set_generated(cx, cz, key, instances);
                }
            }
        }
        // Setting chunks moved the generated version on: remember the new one.
        if let Some(data) = world.terrain(terrain) {
            let mut fingerprint = mix_in(strips_key, data.generated_version());
            fingerprint = mix_in(fingerprint, data.removed_version());
            for cz in 0..chunks_z {
                for cx in 0..chunks_x {
                    fingerprint = mix_in(fingerprint, data.chunk_height_version(cx, cz));
                    fingerprint = mix_in(fingerprint, data.chunk_paint_version(cx, cz));
                    fingerprint = mix_in(fingerprint, data.chunk_water_version(cx, cz));
                }
            }
            self.seen.insert(terrain, fingerprint);
        }
        count
    }
}

/// The chunk (X, Z) a removed spot's sample is one of the own samples of.
fn removed_chunk(data: &TerrainData, spot: &RemovedPlant) -> (usize, usize) {
    let (chunks_x, chunks_z) = data.chunk_counts();
    let chunk = |at: f32, chunks: usize| {
        ((at.max(0.0) / axcenity_core::CHUNK_CELLS as f32).floor() as usize).min(chunks - 1)
    };
    (chunk(spot.x, chunks_x), chunk(spot.z, chunks_z))
}

/// `hash` with `value` mixed in (FNV-1a over its bytes).
fn mix_in(hash: u64, value: u64) -> u64 {
    value.to_le_bytes().iter().fold(hash, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Cells across a chunk (`core::CHUNK_CELLS`), as units per cell scale it.
const CHUNK_STUDS_CELLS: f32 = axcenity_core::CHUNK_CELLS as f32;

/// Each chunk's foliage, in the order asked, on several threads when
/// there are many (each chunk's result is its own, so the order of work
/// doesn't matter).
fn make_chunks(
    rules: &[Rule],
    ground: &Ground,
    chunks: &[(usize, usize, u64)],
) -> Vec<Vec<FoliageInstance>> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8);
    if chunks.len() < 8 || threads < 2 {
        return chunks
            .iter()
            .map(|&(cx, cz, _)| chunk(rules, ground, cx, cz))
            .collect();
    }
    let per = chunks.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let workers: Vec<_> = chunks
            .chunks(per)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|&(cx, cz, _)| chunk(rules, ground, cx, cz))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a scatter worker doesn't panic"))
            .collect()
    })
}
