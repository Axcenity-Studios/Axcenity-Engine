//! How a terrain's ground lies against its water, on the GPU, for its
//! layers' wet shores (`terrain_shore` in terrain.wgsl).
//!
//! A terrain's [`ShoreField`] goes up once as one small texture, a texel a
//! sample, with its mipmaps, and again only when its key changes (its
//! heights or water did). Red is the height above the water, squeezed so
//! the band round the waterline gets most of the steps (`SHORE_SCALE`):
//! `0.5 + 0.5 * tanh(height / SHORE_SCALE)`, so it blends smoothly between
//! samples across the waterline, to 16 bits: red its high byte and alpha
//! its low one (in 8 a step was 3 cm of height, a unit across a gentle
//! beach, and the swash's front, read from it, stepped from texel to
//! texel), which terrain.wgsl (`shore_sample`) puts together and blends
//! between samples itself. Green is how far off the water is, as a share
//! of the field's reach; blue the surf of that water.

use std::collections::HashMap;

use crate::draw_list::ShoreField;

use super::gpu::mip_levels;
use super::{Cached, Counted, GpuBytes};

/// Units of height the red channel's squeeze is measured in. Must match
/// `SHORE_SCALE` in terrain.wgsl.
pub(super) const SHORE_SCALE: f32 = 4.0;

/// One terrain's shore on the GPU.
pub(super) struct ShoreTexture {
    pub(super) key: u64,
    _texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    _bytes: Counted,
}

/// Every terrain's shore, by its [`crate::TerrainLayers::id`].
pub(super) struct ShoreTextures {
    shores: HashMap<u64, Cached<ShoreTexture>>,
    /// For terrains without one: far above any water.
    pub(super) none: wgpu::TextureView,
    _none: wgpu::Texture,
    bytes: GpuBytes,
}

impl ShoreTextures {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue, bytes: GpuBytes) -> Self {
        let (texture, view) = shore_texture(device, queue, 1, 1, &[255, 255, 0, 255]);
        Self {
            shores: HashMap::new(),
            none: view,
            _none: texture,
            bytes,
        }
    }

    /// Gets terrain `terrain`'s `field` ready to draw this frame.
    pub(super) fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        terrain: u64,
        field: Option<&ShoreField>,
        frame: u64,
    ) {
        let Some(field) = field else {
            self.shores.remove(&terrain);
            return;
        };
        let made = self
            .shores
            .get(&terrain)
            .and_then(|cached| cached.gpu.as_ref())
            .is_some_and(|shore| shore.key == field.key);
        if !made {
            let shore = make_shore(device, queue, &self.bytes, field);
            self.shores.insert(
                terrain,
                Cached {
                    gpu: shore,
                    last_drawn: frame,
                },
            );
        }
        if let Some(cached) = self.shores.get_mut(&terrain) {
            cached.last_drawn = frame;
        }
    }

    /// Terrain `terrain`'s shore, if it has one.
    pub(super) fn of(&self, terrain: u64) -> Option<&ShoreTexture> {
        self.shores.get(&terrain)?.gpu.as_ref()
    }

    /// Frees the shores of terrains not drawn lately.
    pub(super) fn forget(&mut self, frame: u64, keep: u64) {
        self.shores
            .retain(|_, cached| frame - cached.last_drawn < keep);
    }
}

/// The texels for `field`: red and alpha the squeezed height above its
/// water (high and low bytes), green how far off it is over the reach,
/// blue its surf.
pub(super) fn shore_texels(field: &ShoreField) -> Vec<u8> {
    let count = (field.samples_x * field.samples_z) as usize;
    let reach = field.reach.max(1e-3);
    let mut texels = vec![0u8; count * 4];
    for (texel, sample) in field.samples.iter().take(count).enumerate() {
        let [above, off, surf] = *sample;
        let squeezed = 0.5 + 0.5 * (above / SHORE_SCALE).tanh();
        let fine = (squeezed.clamp(0.0, 1.0) * 65535.0).round() as u16;
        let [high, low] = fine.to_be_bytes();
        texels[texel * 4] = high;
        texels[texel * 4 + 1] = ((off / reach).clamp(0.0, 1.0) * 255.0).round() as u8;
        texels[texel * 4 + 2] = (surf.clamp(0.0, 1.0) * 255.0).round() as u8;
        texels[texel * 4 + 3] = low;
    }
    texels
}

/// World X and Z to `field`'s texture coordinates (`u = x * place.x +
/// place.z`), or `None` when it holds no samples to make one of.
pub(super) fn shore_place(field: &ShoreField) -> Option<[f32; 4]> {
    let (width, height) = (field.samples_x, field.samples_z);
    if width == 0 || height == 0 || field.samples.len() < (width * height) as usize {
        return None;
    }
    // Texel (i, j) is sample (i, j): its middle at the sample.
    let span = [
        field.cell[0].max(1e-4) * width as f32,
        field.cell[1].max(1e-4) * height as f32,
    ];
    let scale = [1.0 / span[0], 1.0 / span[1]];
    Some([
        scale[0],
        scale[1],
        (0.5 * field.cell[0] - field.origin[0]) * scale[0],
        (0.5 * field.cell[1] - field.origin[1]) * scale[1],
    ])
}

fn make_shore(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bytes: &GpuBytes,
    field: &ShoreField,
) -> Option<ShoreTexture> {
    shore_place(field)?;
    let (width, height) = (field.samples_x, field.samples_z);
    let texels = shore_texels(field);
    let (texture, view) = shore_texture(device, queue, width, height, &texels);
    let levels: u64 = mip_levels(width, height, &texels)
        .iter()
        .map(|(w, h, _)| u64::from(*w) * u64::from(*h) * 4)
        .sum();
    Some(ShoreTexture {
        key: field.key,
        _texture: texture,
        view,
        _bytes: bytes.count(levels),
    })
}

/// An Rgba8 texture of `width` × `height` `texels` with its mipmaps.
fn shore_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    texels: &[u8],
) -> (wgpu::Texture, wgpu::TextureView) {
    let levels = mip_levels(width, height, texels);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("terrain shore"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, (w, h, pixels)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(*h),
            },
            wgpu::Extent3d {
                width: *w,
                height: *h,
                depth_or_array_layers: 1,
            },
        );
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_waterline_is_the_middle_and_distance_a_share_of_the_reach() {
        let field = ShoreField {
            key: 1,
            samples_x: 3,
            samples_z: 1,
            origin: [0.0, 0.0],
            cell: [1.0, 1.0],
            reach: 10.0,
            samples: vec![
                [0.0, 0.0, 1.0],
                [-2.0, 0.0, 0.5],
                [ShoreField::DRY, 10.0, 0.0],
            ],
        };
        let texels = shore_texels(&field);
        // The middle, 32768 of 65535: 128 and 0.
        assert_eq!(&texels[0..4], &[128, 0, 255, 0]);
        // 2 under: below the middle, and on the same curve as above.
        assert!(texels[4] < 128 && texels[4] > 30, "{}", texels[4]);
        assert_eq!(texels[6], 128, "half the surf");
        assert_eq!(&texels[8..12], &[255, 255, 0, 255]);
        // To 16 bits: a hundredth of a unit over the water is its own step.
        let fine = |above: f32| {
            let field = ShoreField {
                samples_x: 1,
                samples: vec![[above, 0.0, 0.0]],
                ..field.clone()
            };
            let texels = shore_texels(&field);
            u16::from_be_bytes([texels[0], texels[3]])
        };
        assert!(fine(0.01) > fine(0.0) + 10, "{} {}", fine(0.01), fine(0.0));
    }
}
