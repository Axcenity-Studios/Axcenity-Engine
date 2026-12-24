//! Ground-truth passes for synthetic data (engineering toolkit M8): a
//! frame's depth, world normals and which item each pixel shows, read back
//! as numbers ([`TextureRenderer::render_capture`](super::TextureRenderer::render_capture)).
//!
//! They draw with the debug views' batches (`fs_capture` in
//! debug_views.wgsl, after `fs_debug`), so they're built only with the
//! `debug-views` feature, at the output's size, with the camera's view
//! without TAA's jitter: every pixel lines up with the picture. Each of
//! the frame's instances gets a label (its index in [`Capture::ids`] plus
//! one; 0 is the sky), written to a storage buffer the vertex shader reads
//! by `instance_index`. Cut-out holes and faded copies are left out as the
//! picture leaves them out. See-through items count as solid.

use super::DEPTH_FORMAT;

/// The depth target's format: units along the camera's view.
pub(super) const DEPTH_TARGET: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
/// The normals': x, y, z and 1 where something was drawn.
pub(super) const NORMAL_TARGET: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The labels'.
pub(super) const LABEL_TARGET: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;

/// A frame's ground truth, row by row from the top left.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Capture {
    pub width: u32,
    pub height: u32,
    /// Units from the camera along the way it looks; infinite where
    /// nothing was drawn (the sky).
    pub depth: Vec<f32>,
    /// The world-space way each pixel's surface faces, normal maps
    /// included; zero where nothing was drawn.
    pub normals: Vec<[f32; 3]>,
    /// Which item each pixel shows: 0 for none, else one more than its
    /// place in `ids`.
    pub labels: Vec<u32>,
    /// The `DrawItem::id` of each label (the host maps them to Instances).
    pub ids: Vec<u64>,
}

impl Capture {
    /// The `DrawItem::id` the pixel at `x`, `y` shows, if any.
    pub fn id_at(&self, x: u32, y: u32) -> Option<u64> {
        let label = *self.labels.get((y * self.width + x) as usize)?;
        label
            .checked_sub(1)
            .and_then(|at| self.ids.get(at as usize).copied())
    }
}

/// The capture's targets at one size, and the buffers they're read into.
pub(super) struct CaptureTargets {
    pub(super) size: (u32, u32),
    depth_texture: wgpu::Texture,
    normal_texture: wgpu::Texture,
    label_texture: wgpu::Texture,
    pub(super) depth: wgpu::TextureView,
    pub(super) normal: wgpu::TextureView,
    pub(super) label: wgpu::TextureView,
    pub(super) depth_stencil: wgpu::TextureView,
    /// One per target, each row padded to 256 bytes.
    reads: [wgpu::Buffer; 3],
}

/// Bytes a texel of each target, in order: depth, normal, label.
const TEXEL_BYTES: [u32; 3] = [4, 8, 4];

fn row_bytes(width: u32, texel: u32) -> u32 {
    (width * texel).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

impl CaptureTargets {
    pub(super) fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let texture = |label, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size.0.max(1),
                    height: size.1.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        // Read back, and read by the Sketch view's ink (`sketch.rs`).
        let read_usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING;
        let depth_texture = texture("capture depth", DEPTH_TARGET, read_usage);
        let normal_texture = texture("capture normals", NORMAL_TARGET, read_usage);
        let label_texture = texture("capture labels", LABEL_TARGET, read_usage);
        let depth_stencil = texture(
            "capture depth test",
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&Default::default());
        let reads = TEXEL_BYTES.map(|texel| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("capture read back"),
                size: u64::from(row_bytes(size.0.max(1), texel) * size.1.max(1)),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        Self {
            size,
            depth: depth_texture.create_view(&Default::default()),
            normal: normal_texture.create_view(&Default::default()),
            label: label_texture.create_view(&Default::default()),
            depth_texture,
            normal_texture,
            label_texture,
            depth_stencil,
            reads,
        }
    }

    /// Copies the targets into the read-back buffers (after the pass).
    pub(super) fn copy_out(&self, encoder: &mut wgpu::CommandEncoder) {
        for ((texture, buffer), texel) in [
            &self.depth_texture,
            &self.normal_texture,
            &self.label_texture,
        ]
        .into_iter()
        .zip(&self.reads)
        .zip(TEXEL_BYTES)
        {
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row_bytes(self.size.0.max(1), texel)),
                        rows_per_image: None,
                    },
                },
                texture.size(),
            );
        }
    }

    /// The copied targets as numbers, once the frame that drew them has
    /// been submitted. Waits for the GPU.
    pub(super) fn read(&self, device: &wgpu::Device, ids: Vec<u64>) -> Capture {
        let (width, height) = (self.size.0.max(1), self.size.1.max(1));
        for buffer in &self.reads {
            crate::gpu_lock::map_async(buffer.slice(..), wgpu::MapMode::Read, |result| {
                result.expect("could not read the capture back");
            });
        }
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let rows = |at: usize| -> Vec<u8> {
            let texel = TEXEL_BYTES[at];
            let mapped = self.reads[at]
                .slice(..)
                .get_mapped_range()
                .expect("the buffer is mapped");
            let bytes = mapped
                .chunks(row_bytes(width, texel) as usize)
                .flat_map(|row| &row[..(width * texel) as usize])
                .copied()
                .collect();
            drop(mapped);
            self.reads[at].unmap();
            bytes
        };
        let (depth_bytes, normal_bytes, label_bytes) = (rows(0), rows(1), rows(2));
        let normals: Vec<[f32; 4]> = normal_bytes
            .chunks_exact(8)
            .map(|texel| {
                std::array::from_fn(|i| {
                    half_to_f32(u16::from_le_bytes([texel[i * 2], texel[i * 2 + 1]]))
                })
            })
            .collect();
        let depth: Vec<f32> = depth_bytes
            .chunks_exact(4)
            .zip(&normals)
            .map(|(bytes, normal)| {
                if normal[3] > 0.5 {
                    f32::from_le_bytes(bytes.try_into().unwrap())
                } else {
                    f32::INFINITY
                }
            })
            .collect();
        Capture {
            width,
            height,
            depth,
            normals: normals.iter().map(|n| [n[0], n[1], n[2]]).collect(),
            labels: label_bytes
                .chunks_exact(4)
                .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
                .collect(),
            ids,
        }
    }
}

/// A 16-bit float's value.
pub(super) fn half_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff);
    match exponent {
        0 => sign * fraction * 2f32.powi(-24),
        31 if fraction == 0.0 => sign * f32::INFINITY,
        31 => f32::NAN,
        _ => sign * (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    }
}

/// The frame's instances' labels (`ids` gets each new item's id) from the
/// item each instance draws: `draw_ids` by instance, in the instance
/// buffer's order.
pub(super) fn labels_of(draw_ids: impl Iterator<Item = u64>, ids: &mut Vec<u64>) -> Vec<u32> {
    let mut seen = std::collections::HashMap::new();
    draw_ids
        .map(|id| {
            *seen.entry(id).or_insert_with(|| {
                ids.push(id);
                ids.len() as u32
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_read_back_and_labels_count_each_item_once() {
        assert_eq!(half_to_f32(0x3c00), 1.0);
        assert_eq!(half_to_f32(0xbc00), -1.0);
        assert_eq!(half_to_f32(0x3800), 0.5);
        assert_eq!(half_to_f32(0x0000), 0.0);
        assert!((half_to_f32(0x3555) - 0.333_25).abs() < 1e-4);
        let mut ids = Vec::new();
        let labels = labels_of([7, 9, 7, 3].into_iter(), &mut ids);
        assert_eq!(labels, [1, 2, 1, 3]);
        assert_eq!(ids, [7, 9, 3]);
        let capture = Capture {
            width: 2,
            height: 1,
            labels: vec![0, 2],
            ids: vec![7, 9],
            ..Capture::default()
        };
        assert_eq!(capture.id_at(0, 0), None);
        assert_eq!(capture.id_at(1, 0), Some(9));
    }
}
