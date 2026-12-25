//! The soil round a road's box culverts (`CulvertBackfill`) is drawn in
//! the terrain's own paint: Apply paints the ground round the culverts'
//! walls in one of the terrain's layers ([`soil_layer`]), and the soil's
//! material file (`procedural::structures::CULVERT_SOIL_MATERIAL`) is
//! written from that layer's maps, tint and tiling, so where the soil
//! carries the ground on to the walls it looks like the ground it meets.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use axcenity_assets::{Channel, MapFile, MaterialFile, MaterialMaps, material_json};
use axcenity_core::{ClassName, InstanceId, TextureChannel, Value, World};
use axcenity_procedural::PathSettings;
use axcenity_procedural::structures::{CULVERT_SOIL_LAYER, CULVERT_SOIL_MATERIAL};

use super::EditorApp;

/// The place among `terrain`'s layers (and the layer) Apply paints round
/// the culverts of a road with `settings`: the terrain's
/// [`CULVERT_SOIL_LAYER`], else the road's Shoulder Layer, else its Layer.
pub(super) fn soil_layer(
    world: &World,
    terrain: InstanceId,
    settings: &PathSettings,
) -> Option<(usize, InstanceId)> {
    let layers = axcenity_terrain::materials::layers(world, terrain);
    [
        CULVERT_SOIL_LAYER,
        &settings.shoulder_layer,
        &settings.layer,
    ]
    .into_iter()
    .filter(|name| !name.is_empty())
    .find_map(|name| {
        layers
            .iter()
            .position(|&layer| world.get(layer).is_some_and(|l| l.name() == name))
            .map(|place| (place, layers[place]))
    })
}

/// The material file that draws a surface as the TerrainLayer `layer`
/// draws the ground, for a surface whose texture coordinates are world X
/// and Z in units (the layer's maps repeat every `TileSize` units).
fn layer_material(world: &World, layer: InstanceId) -> Option<MaterialFile> {
    let layer = world.get(layer)?;
    let text = |name: &str| {
        layer
            .property(name)
            .and_then(Value::as_str)
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
    };
    let number = |name: &str, or: f64| {
        layer
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(or)
    };
    let channel = |name: &str| {
        Some(
            match layer
                .property(name)
                .and_then(Value::as_texture_channel)
                .unwrap_or(TextureChannel::Red)
            {
                TextureChannel::Red => Channel::Red,
                TextureChannel::Green => Channel::Green,
                TextureChannel::Blue => Channel::Blue,
                TextureChannel::Alpha => Channel::Alpha,
            },
        )
    };
    let color = layer.property("Color").and_then(Value::as_color3)?;
    let tile = number("TileSize", 8.0).max(0.01) as f32;
    let on = |name: &str| {
        layer
            .property(name)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    let strength = number("NormalStrength", 1.0) as f32;
    let rotation = number("TextureRotation", 0.0) as f32;
    Some(MaterialFile {
        color: Some([color.r, color.g, color.b]),
        metalness: Some(number("Metalness", 0.0) as f32),
        roughness: Some(number("Roughness", 0.9) as f32),
        maps: MaterialMaps {
            color: text("ColorMap").map(MapFile::of),
            normal: text("NormalMap").map(|path| MapFile {
                strength: (strength != 1.0).then_some(strength),
                direct_x: on("NormalMapDirectX").then_some(true),
                ..MapFile::of(path)
            }),
            roughness: text("RoughnessMap").map(|path| MapFile {
                channel: channel("RoughnessChannel"),
                invert: on("InvertRoughness").then_some(true),
                ..MapFile::of(path)
            }),
            metalness: text("MetalnessMap").map(|path| MapFile {
                channel: channel("MetalnessChannel"),
                ..MapFile::of(path)
            }),
            occlusion: text("AmbientOcclusionMap").map(|path| MapFile {
                channel: channel("AmbientOcclusionChannel"),
                ..MapFile::of(path)
            }),
            ..Default::default()
        },
        tiling: Some([1.0 / tile; 2]),
        rotation: (rotation != 0.0).then_some(rotation),
        hide_repeats: Some(0.6),
        ..Default::default()
    })
}

impl EditorApp {
    /// Writes the culverts' soil material file into the project, from the
    /// terrain layer Apply paints round them, if a road's culverts use it
    /// and it isn't there yet (a file the user changed stays theirs), at
    /// most once a second. Run after the generators.
    pub(super) fn install_used_culvert_soil(&mut self) {
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        {
            let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
            if last.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
                return;
            }
            *last = Some(Instant::now());
        }
        let Some(folder) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        let file = folder.join(CULVERT_SOIL_MATERIAL);
        if file.exists() {
            return;
        }
        let uses = |world: &World, path: InstanceId| {
            world.get(path).is_some_and(|road| {
                road.children().iter().any(|&child| {
                    world
                        .get(child)
                        .and_then(|part| part.property("MaterialVariant"))
                        .and_then(Value::as_str)
                        == Some(CULVERT_SOIL_MATERIAL)
                })
            })
        };
        let roads = self.world.all_below(self.world.workspace(), |class| {
            class == ClassName::TerrainPath
        });
        let Some(road) = roads.into_iter().find(|&path| uses(&self.world, path)) else {
            return;
        };
        let Some(settings) = self.world.get(road).and_then(PathSettings::of) else {
            return;
        };
        let material = self.terrains().into_iter().find_map(|(terrain, _)| {
            let (_, layer) = soil_layer(&self.world, terrain, &settings)?;
            layer_material(&self.world, layer)
        });
        let Some(material) = material else {
            return;
        };
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&file, material_json(&material)));
        match written {
            Ok(()) => self.assets.forget(CULVERT_SOIL_MATERIAL),
            Err(err) => self.output.error(format!(
                "Could not add the culverts' soil material to the project: {err}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_soil_is_drawn_in_the_terrain_layers_maps_and_tiling() {
        let mut world = World::new();
        let workspace = world.workspace();
        let terrain = world.create(ClassName::Terrain).unwrap();
        world.set_parent(terrain, Some(workspace)).unwrap();
        let layer = |world: &mut World, name: &str, map: &str| {
            let layer = world.create(ClassName::TerrainLayer).unwrap();
            world.set_name(layer, name).unwrap();
            world
                .set_property(layer, "ColorMap", Value::String(map.to_owned()))
                .unwrap();
            world.set_parent(layer, Some(terrain)).unwrap();
            layer
        };
        layer(&mut world, "Grass", "grass.jpg");
        let gravel = layer(&mut world, "Gravel", "gravel.jpg");
        // A Road (its shoulder painted Gravel).
        let road = world.create(ClassName::TerrainPath).unwrap();
        for (name, value) in axcenity_procedural::PathPreset::Road.properties() {
            world.set_property(road, name, value).unwrap();
        }
        let settings = PathSettings::of(world.get(road).unwrap()).unwrap();
        // Without Dirt, the road's shoulder (gravel).
        assert_eq!(soil_layer(&world, terrain, &settings), Some((1, gravel)));
        let dirt = layer(&mut world, "Dirt", "dirt.jpg");
        world
            .set_property(dirt, "TileSize", Value::Number(6.0))
            .unwrap();
        world
            .set_property(
                dirt,
                "RoughnessMap",
                Value::String("dirt_height_rough_ao.jpg".to_owned()),
            )
            .unwrap();
        world
            .set_property(
                dirt,
                "RoughnessChannel",
                Value::TextureChannel(TextureChannel::Green),
            )
            .unwrap();
        assert_eq!(soil_layer(&world, terrain, &settings), Some((2, dirt)));
        let material = layer_material(&world, dirt).unwrap();
        assert_eq!(
            material.maps.color.and_then(|m| m.path).as_deref(),
            Some("dirt.jpg")
        );
        let roughness = material.maps.roughness.unwrap();
        assert_eq!(roughness.channel, Some(Channel::Green));
        assert!(material.maps.normal.is_none());
        // A unit of the soil's texture coordinates is a unit of the
        // ground, which repeats its maps every 6.
        assert_eq!(material.tiling, Some([1.0 / 6.0; 2]));
    }
}
