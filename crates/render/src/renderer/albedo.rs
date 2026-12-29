//! What a draw item's material reflects on average: its albedo, linear,
//! the colour the ray traced scene takes for a hit there (`ray_tracing.rs`'s
//! `terrain_color` and `texture_color`), for a host that wants the colour
//! of the ground round the camera (`Sky::world_ground`) without tracing
//! rays.

use glam::Vec3;

use super::ray_tracing::{TextureAverages, terrain_color, texture_color};
use crate::draw_list::Material;

/// Each texture's average, worked out once on a thread of its own, so a
/// frame never waits for a big texture's pixels.
pub struct Albedos {
    averages: TextureAverages,
}

impl Default for Albedos {
    fn default() -> Self {
        let mut averages = TextureAverages::default();
        averages.in_background = true;
        Self { averages }
    }
}

impl std::fmt::Debug for Albedos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Albedos")
            .field("waiting", &self.averages.waiting())
            .finish()
    }
}

impl Albedos {
    /// The average linear albedo of `material`: its base colour times its
    /// base colour texture's average, or a terrain chunk's layers by their
    /// share of its weights. `None` while a texture of it is still being
    /// worked out: ask again in a later frame.
    pub fn of(&mut self, material: &Material) -> Option<Vec3> {
        self.averages.take_done();
        let mut waits = false;
        let color = material
            .terrain
            .as_ref()
            .and_then(|terrain| terrain_color(terrain, &mut self.averages, &mut waits))
            .unwrap_or_else(|| {
                let mut color = super::lighting::linear_color(material.base_color);
                if let Some(texture) = &material.base_color_texture {
                    color *= texture_color(texture, &mut self.averages, &mut waits);
                }
                color
            });
        (!waits).then_some(color)
    }

    /// Whether textures are still being worked out.
    pub fn waiting(&self) -> bool {
        self.averages.waiting() > 0
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    struct Plain(Vec<u8>);

    impl crate::TextureSource for Plain {
        fn key(&self) -> u64 {
            7
        }
        fn size(&self) -> (u32, u32) {
            (4, 4)
        }
        fn rgba(&self) -> &[u8] {
            &self.0
        }
    }

    /// A texture's average is worked out away from the frame: `None` until
    /// it is, then the colour times the texture's, in linear light.
    #[test]
    fn a_textured_materials_albedo_waits_for_its_texture_then_is_its_average() {
        let mut albedos = Albedos::default();
        let mut material = Material {
            base_color: [1.0, 1.0, 1.0],
            ..Default::default()
        };
        assert_eq!(albedos.of(&material), Some(Vec3::ONE));
        // Mid grey in sRGB is about 0.216 in linear light.
        let grey: Vec<u8> = [188, 188, 188, 255].repeat(16);
        material.base_color_texture = Some(Arc::new(Plain(grey)));
        let mut got = albedos.of(&material);
        for _ in 0..200 {
            if got.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            got = albedos.of(&material);
        }
        let got = got.expect("the texture's average is worked out");
        assert!((got.x - 0.5).abs() < 0.01, "{got}");
    }
}
