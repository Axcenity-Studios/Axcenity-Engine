//! The ground under each WaterVolume's water, drawn (2026-12-20, Paul:
//! "depth-dependent wave behavior ... ensure visual water displacement and
//! physical water queries remain consistent"). `core::water::ground` bakes
//! a map of how deep each volume's water is from the Terrains and anchored
//! colliding parts under it, the same map physics reads; here each map is
//! handed to the volume's water surface as a texture
//! (`render::WaterGround`), so its waves calm at the shore by the ground
//! rather than by what the camera happens to see (`water.wgsl`
//! `water_ground_depth`).

use std::collections::HashMap;
use std::sync::Arc;

use axcenity_core::water::{GroundCache, GroundMap};
use axcenity_core::{InstanceId, World};
use axcenity_render::{DrawItem, Shape, TextureSource, WaterGround, water_surface};

/// The maps, and each as a texture.
#[derive(Default)]
pub(crate) struct WaterGrounds {
    cache: GroundCache,
    textures: HashMap<InstanceId, (u64, Arc<dyn TextureSource>)>,
}

/// A ground map's texels as a texture: the depth in red (and green and
/// blue), opaque.
pub(crate) struct GroundTexture {
    key: u64,
    size: (u32, u32),
    rgba: Vec<u8>,
}

impl GroundTexture {
    fn of(map: &GroundMap) -> Self {
        Self::new(map.key, (map.width, map.height), &map.texels)
    }

    /// From `texels` (rows along X, as [`GroundMap::texels`]), `size`
    /// texels across and along.
    pub(crate) fn new(key: u64, size: (u32, u32), texels: &[u8]) -> Self {
        let rgba = texels
            .iter()
            .flat_map(|&depth| [depth, depth, depth, 255])
            .collect();
        GroundTexture { key, size, rgba }
    }
}

impl TextureSource for GroundTexture {
    fn key(&self) -> u64 {
        self.key
    }
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    fn exact(&self) -> bool {
        true
    }
}

impl WaterGrounds {
    /// The WaterVolumes with ground under their water, as of the last
    /// [`attach`](Self::attach).
    pub(crate) fn volumes(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.cache.maps().map(|(id, _)| id)
    }

    /// Brings the maps up to date and gives each WaterVolume's water
    /// surface in `items` (drawn by `terrain_water::volume_item`, before
    /// it's cut into tiles) its ground.
    pub(crate) fn attach(&mut self, world: &World, items: &mut [DrawItem]) {
        if self.cache.update(world) {
            self.textures.clear();
        }
        let mut grounds = Vec::new();
        for (volume, map) in self.cache.maps() {
            let Some(transform) = world
                .get(volume)
                .and_then(crate::terrain_water::volume_transform)
            else {
                continue;
            };
            let (_, texture) = self
                .textures
                .entry(volume)
                .or_insert_with(|| (map.key, Arc::new(GroundTexture::of(map))));
            grounds.push((
                transform,
                WaterGround {
                    texture: texture.clone(),
                    min: map.min,
                    size: map.size,
                },
            ));
        }
        if grounds.is_empty() {
            return;
        }
        let grid = water_surface().key();
        for item in items {
            let surface = item.material.water.is_some()
                && matches!(&item.shape, Shape::Mesh(mesh) if mesh.key() == grid);
            if !surface {
                continue;
            }
            if let Some((_, ground)) = grounds
                .iter()
                .find(|(transform, _)| *transform == item.transform)
            {
                item.material.water_ground = Some(ground.clone());
            }
        }
    }
}

#[cfg(test)]
#[path = "water_ground_tests.rs"]
mod tests;
