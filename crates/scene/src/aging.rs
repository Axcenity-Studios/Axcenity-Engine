//! Weathering on draw items (`docs/rendering/weathering.md`): each part's
//! items get the look of the Weathering that ages it
//! (`axcenity_core::weathering::governing`), as [`axcenity_render::Aging`]
//! on their materials, by what the part's Material takes of it.
//!
//! Damp and splashed dirt rise from the bottom of what a Weathering is in
//! (a house's foundations, not each upper storey's wall foot), so each
//! Weathering's scope keeps that height. Kept draw items depend on all of
//! it: [`AgingCache::signature`] goes into the draw cache's key, so a
//! change to any Weathering, its scope's bottom or the Climate makes every
//! item again once (a Weathering is rare and rarely edited; a script that
//! moves `Age` on every frame remakes every item every frame).

use std::hash::{Hash, Hasher};

use axcenity_core::weathering::{
    self, ClimateGrowth, MODEL_TAKES, Takes, Underlayer, Weathering, world_climate_growth,
};
use axcenity_core::{ClassName, Instance, InstanceId, Material, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Aging, DrawItem};
use rustc_hash::{FxHashMap, FxHasher};

/// How often (in frames) a scope's bottom is measured again when nothing
/// else about the Weatherings changed: a house moved up or down takes at
/// most this long to bring its damp along.
const REMEASURE_FRAMES: u32 = 30;

/// A scope's bottom is kept to this step (units), so a part nudged by a
/// hair doesn't remake every item.
const GROUND_STEP: f32 = 0.05;

/// What one Weathering does.
#[derive(Clone, Copy, Debug)]
struct Scope {
    weathering: Weathering,
    /// The bottom of what it's in; `None` for the whole world.
    ground: Option<f32>,
}

/// Every Weathering in the world, by the parent it ages.
#[derive(Default)]
pub(crate) struct AgingScopes {
    /// The first Weathering among each parent's children.
    by_parent: FxHashMap<InstanceId, Scope>,
    climate: Option<ClimateGrowth>,
    signature: u64,
}

impl AgingScopes {
    /// The world's Weatherings as they are now.
    pub(crate) fn of(world: &World) -> Self {
        let mut by_parent = FxHashMap::default();
        let mut hasher = FxHasher::default();
        for id in world.all_of(ClassName::Weathering) {
            let Some(parent) = world.get(id).and_then(Instance::parent) else {
                continue;
            };
            if by_parent.contains_key(&parent)
                || weathering::weathering_in(world, parent) != Some(id)
            {
                continue;
            }
            let Some(instance) = world.get(id) else {
                continue;
            };
            let ground = if parent == world.lighting() || parent == world.workspace() {
                None
            } else {
                bottom_of(world, parent).map(|y| (y / GROUND_STEP).round() * GROUND_STEP)
            };
            (id, instance.revision(), parent, ground.map(f32::to_bits)).hash(&mut hasher);
            by_parent.insert(
                parent,
                Scope {
                    weathering: Weathering::read(instance),
                    ground,
                },
            );
        }
        let climate = (!by_parent.is_empty()).then(|| world_climate_growth(world));
        if let Some(growth) = climate {
            [growth.moss, growth.damp, growth.rust]
                .map(f64::to_bits)
                .hash(&mut hasher);
        }
        AgingScopes {
            by_parent,
            climate,
            signature: hasher.finish(),
        }
    }

    /// Whether any Weathering ages anything.
    pub(crate) fn any(&self) -> bool {
        !self.by_parent.is_empty()
    }

    /// Changes whenever what it gives any item changes.
    pub(crate) fn signature(&self) -> u64 {
        self.signature
    }

    /// The scope that ages `id`, as `weathering::governing` finds it.
    fn scope_of(&self, world: &World, id: InstanceId) -> Option<&Scope> {
        let mut at = Some(id);
        while let Some(current) = at {
            if let Some(scope) = self.by_parent.get(&current) {
                return Some(scope);
            }
            if current == world.workspace() {
                break;
            }
            at = world.get(current).and_then(Instance::parent);
        }
        self.by_parent.get(&world.lighting())
    }

    /// Puts the aging of what ages `instance` (a part) on its `items`. A
    /// painted item (`surface_paint::paint_part`, whose layers' materials
    /// are `painted`: `None` for the part's own look) ages layer by layer,
    /// each by what its own material takes.
    pub(crate) fn apply(
        &self,
        world: &World,
        id: InstanceId,
        instance: &Instance,
        made_of: Option<Material>,
        items: &mut [DrawItem],
        painted: Option<&[Option<Material>]>,
    ) {
        if items.is_empty() || !self.any() || !instance.class().is_base_part() {
            return;
        }
        let Some(scope) = self.scope_of(world, id) else {
            return;
        };
        let climate = self.climate.unwrap_or(ClimateGrowth::NONE);
        let own = takes_of(instance, made_of);
        let aging_of = |takes: &Takes, ground: Option<f32>| {
            weathering::aging(&scope.weathering, takes, climate).map(|aging| Aging {
                moss: aging.moss as f32,
                damp: aging.damp as f32,
                rust: aging.rust as f32,
                peel: aging.peel as f32,
                grime: aging.grime as f32,
                ground,
                damp_height: aging.damp_height as f32,
                indoors: aging.indoors as f32,
                seed: aging.seed as f32,
                wood_under: aging.under == Underlayer::Wood,
                steel_under: aging.under == Underlayer::Steel,
                grain: None,
            })
        };
        let aging = aging_of(&own, scope.ground);
        // The terrain pipeline has no item bottom of its own to rise from.
        let layered = painted.map(|painted| {
            let ground = scope.ground.or_else(|| bottom_of(world, id));
            painted
                .iter()
                .map(|kind| {
                    let takes = kind.map_or(own, weathering::takes);
                    aging_of(&takes, ground).unwrap_or(Aging {
                        ground,
                        ..Aging::default()
                    })
                })
                .collect::<Vec<Aging>>()
        });
        for item in items {
            if let (Some(surface), Some(layered)) = (&mut item.material.terrain, &layered)
                && surface.layers.on_mesh
            {
                if layered.iter().all(Aging::is_none) {
                    continue;
                }
                let layers = std::sync::Arc::make_mut(&mut surface.layers);
                let mut hasher = FxHasher::default();
                layers.key.hash(&mut hasher);
                format!("{layered:?}").hash(&mut hasher);
                layers.key = hasher.finish();
                layers.aging = layered.clone();
                continue;
            }
            item.material.aging = aging.map(|aging| Aging {
                grain: aging.wood_under.then(|| grain_of(instance, item)).flatten(),
                ..aging
            });
        }
    }
}

/// The way a wooden piece's grain runs: along its longest side (a picket
/// up, a rail along the fence), in the world as its item is placed, as
/// long as half that side.
fn grain_of(instance: &Instance, item: &DrawItem) -> Option<[f32; 3]> {
    let Some(Value::Vector3(size)) = instance.property("Size") else {
        return None;
    };
    let sides = [size.x, size.y, size.z];
    let longest = (0..3).max_by(|&a, &b| sides[a].total_cmp(&sides[b]))?;
    let way = item.transform.col(longest).truncate().normalize_or_zero();
    (way != Vec3::ZERO).then(|| (way * 0.5 * sides[longest]).to_array())
}

/// What a part takes of a Weathering: by its Material; for a MeshPart left
/// at Plastic, by the built-in Material its model's pieces all name
/// (`made_of`: a roof covering's ridge tiles age as the tiles beside them),
/// else a little of everything (its model's own materials could be
/// anything). Its `UnderPaint` attribute, if any, says what shows where
/// its paint peels (`weathering::UNDER_PAINT`: a painted fence's wood).
fn takes_of(instance: &Instance, made_of: Option<Material>) -> Takes {
    let takes = takes_by_material(instance, made_of);
    match Underlayer::named_on(instance) {
        Some(under) => takes.under_paint(under),
        None => takes,
    }
}

fn takes_by_material(instance: &Instance, made_of: Option<Material>) -> Takes {
    let material = instance
        .property("Material")
        .and_then(Value::as_material)
        .unwrap_or(Material::Plastic);
    if material == Material::Plastic && axcenity_core::csg::uses_model(instance) {
        return made_of.map_or(MODEL_TAKES, weathering::takes);
    }
    weathering::takes(material)
}

/// The lowest point of the parts in and under `id`.
fn bottom_of(world: &World, id: InstanceId) -> Option<f32> {
    let mut lowest: Option<f32> = None;
    let mut note = |instance: &Instance| {
        if let Some((_, transform)) = crate::draw_list::part_placement(instance) {
            for corner in 0..8 {
                let local = Vec3::new(
                    if corner & 1 == 0 { -0.5 } else { 0.5 },
                    if corner & 2 == 0 { -0.5 } else { 0.5 },
                    if corner & 4 == 0 { -0.5 } else { 0.5 },
                );
                let y = transform.transform_point3(local).y;
                if y.is_finite() {
                    lowest = Some(lowest.map_or(y, |low| low.min(y)));
                }
            }
        }
    };
    if let Some(instance) = world.get(id) {
        note(instance);
    }
    for descendant in world.descendants_iter(id) {
        if let Some(instance) = world.get(descendant) {
            note(instance);
        }
    }
    lowest
}

/// [`AgingScopes`] kept between frames.
#[derive(Default)]
pub(crate) struct AgingCache {
    scopes: AgingScopes,
    /// The Weatherings' and Climate's IDs, revisions and parents when
    /// `scopes` was made, and whether it was made at all.
    made_from: Option<u64>,
    frames: u32,
}

impl AgingCache {
    /// Brings the scopes up to date with `world` and returns them.
    pub(crate) fn refresh(&mut self, world: &World) -> &AgingScopes {
        let from = Self::made_from(world);
        self.frames = self.frames.saturating_add(1);
        let stale =
            self.made_from != Some(from) || (self.scopes.any() && self.frames >= REMEASURE_FRAMES);
        if stale {
            self.scopes = AgingScopes::of(world);
            self.made_from = Some(from);
            self.frames = 0;
        }
        &self.scopes
    }

    /// What the scopes are made from, besides the parts' places.
    fn made_from(world: &World) -> u64 {
        let mut hasher = FxHasher::default();
        world.identity().hash(&mut hasher);
        for id in world.all_of(ClassName::Weathering) {
            let instance = world.get(id);
            (
                id,
                instance.map(Instance::revision),
                instance.and_then(Instance::parent),
            )
                .hash(&mut hasher);
        }
        for class in [ClassName::Climate, ClassName::ClimateSeason] {
            for id in world.all_of(class) {
                (id, world.get(id).map(Instance::revision)).hash(&mut hasher);
            }
        }
        hasher.finish()
    }
}

#[cfg(test)]
#[path = "aging_tests.rs"]
mod tests;
