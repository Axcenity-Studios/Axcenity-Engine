//! What the ground is underfoot or under a wheel: a part's or a Terrain
//! layer's [`Surface`] (footstep sounds, the dust and spray wheels throw
//! up). A part says it by its `FootstepSurface` attribute, its
//! `MaterialVariant`, its SurfaceAppearance's colour map, its model's file
//! name or its `Material`; a Terrain by its layers' weights where it's hit.

use axcenity_core::sound::footsteps::Surface;
use axcenity_core::{ClassName, Instance, InstanceId, Value, Vector3, World};

use crate::Placement;
use crate::materials::{self, MaterialRules};

/// What the ground a ray found at `point` on `hit` is, as shares of
/// surfaces: a Terrain's layers there by their weights, else the part's
/// one surface.
pub fn ground_surfaces(world: &World, hit: InstanceId, point: Vector3) -> Vec<(Surface, f32)> {
    let Some(instance) = world.get(hit) else {
        return vec![(Surface::Concrete, 1.0)];
    };
    if instance.class() == ClassName::Terrain {
        return terrain_surfaces(world, hit, point);
    }
    vec![(part_surface(world, instance), 1.0)]
}

/// What a part sounds like underfoot: its (or its Model's)
/// `FootstepSurface` attribute, else what its `MaterialVariant`, its
/// SurfaceAppearance's colour map or its model file is named, else its
/// `Material`.
pub fn part_surface(world: &World, part: &Instance) -> Surface {
    let named = |instance: &Instance| {
        instance
            .attribute("FootstepSurface")
            .and_then(Value::as_str)
            .and_then(Surface::from_name)
    };
    let model = part
        .parent()
        .and_then(|parent| world.get(parent))
        .filter(|parent| parent.class() == ClassName::Model);
    if let Some(surface) = named(part).or_else(|| model.and_then(named)) {
        return surface;
    }
    let text = |name| {
        part.property(name)
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
    };
    if let Some(surface) = text("MaterialVariant").and_then(Surface::from_name) {
        return surface;
    }
    let appearance = part.children().iter().find_map(|&child| {
        let child = world.get(child)?;
        (child.class() == ClassName::SurfaceAppearance)
            .then(|| child.property("ColorMap")?.as_str().map(file_stem))
            .flatten()
            .and_then(Surface::from_name)
    });
    if let Some(surface) = appearance {
        return surface;
    }
    if let Some(surface) = text("MeshId").map(file_stem).and_then(Surface::from_name) {
        return surface;
    }
    match part.property("Material") {
        Some(Value::Material(material)) => Surface::of_material(*material),
        _ => Surface::Concrete,
    }
}

/// A Terrain's layers at `point`, each by its weight there.
fn terrain_surfaces(world: &World, terrain: InstanceId, point: Vector3) -> Vec<(Surface, f32)> {
    let fallback = vec![(Surface::Grass, 1.0)];
    let (Some(data), Some(placement)) = (
        world.terrain(terrain),
        world.get(terrain).and_then(Placement::of),
    ) else {
        return fallback;
    };
    let rules = MaterialRules::of(world, terrain);
    let layers = materials::layers(world, terrain);
    if layers.is_empty() {
        return fallback;
    }
    let grid = placement.to_grid(data, point.x, point.z).round();
    let (size_x, size_z) = data.size();
    if !(grid.x >= 0.0 && grid.y >= 0.0 && grid.x < size_x as f32 && grid.y < size_z as f32) {
        return fallback;
    }
    let weights =
        materials::sample_weights(data, &placement, &rules, grid.x as usize, grid.y as usize);
    let found: Vec<(Surface, f32)> = layers
        .iter()
        .zip(weights)
        .filter(|(_, weight)| *weight > 0.05)
        .filter_map(|(&layer, weight)| Some((layer_surface(world.get(layer)?), weight)))
        .collect();
    if found.is_empty() { fallback } else { found }
}

/// What a TerrainLayer sounds like: its `FootstepSurface` attribute, else
/// what its name or colour map says, else its colour (green is grass,
/// white snow, anything else dirt).
fn layer_surface(layer: &Instance) -> Surface {
    if let Some(surface) = layer
        .attribute("FootstepSurface")
        .and_then(Value::as_str)
        .and_then(Surface::from_name)
    {
        return surface;
    }
    let map = layer
        .property("ColorMap")
        .and_then(Value::as_str)
        .map(file_stem);
    if let Some(surface) =
        Surface::from_name(layer.name()).or_else(|| map.and_then(Surface::from_name))
    {
        return surface;
    }
    match layer.property("Color") {
        Some(Value::Color3(c)) if c.r > 0.8 && c.g > 0.8 && c.b > 0.8 => Surface::Snow,
        Some(Value::Color3(c)) if c.g > c.r && c.g > c.b => Surface::Grass,
        _ => Surface::Dirt,
    }
}

/// A path's file name without its folders or extension.
fn file_stem(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let name = name.split('#').next().unwrap_or(name);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}
