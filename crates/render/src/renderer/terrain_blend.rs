//! Terrain blending (`terrain_blend.wgsl`): what stands in a terrain with a
//! [`Material::terrain_blend`](crate::Material::terrain_blend) height is
//! drawn again over itself, after the solid items, in the terrain's look
//! where it meets the ground, fading back to its own surface over that
//! height.
//!
//! Each such item in view is drawn once for each terrain chunk in view
//! under it ([`plan`](TerrainBlendPass::plan)), with the chunk's terrain
//! bindings (its weights and layers, group 1) and its heights and this
//! draw's values (group 2, one uniform buffer at a dynamic offset a draw);
//! the shader leaves out the pixels outside that chunk, so each pixel is
//! blended once. The item's corners are placed by its transform alone, so
//! only a still, unposed item of the standard material blends, and the
//! blend is drawn a hair toward the camera to pass the depth test over it.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::draw_list::TerrainGround;

use super::gpu::{DepthUse, create_pipeline_for, shader_module};
use super::terrain::TerrainKey;
use super::{Cached, GpuMesh, GpuTexture, MeshKey};

/// The most blend draws a frame (an item over each chunk under it): the
/// draws' uniform buffer is made this big once, so the bind groups that
/// hold it never go stale. Past it, the farthest planned are left out.
pub(super) const MOST_BLEND_DRAWS: usize = 1024;
/// Each draw's values' place in the buffer: dynamic offsets go in steps of
/// the device's `min_uniform_buffer_offset_alignment`, at most 256.
const BLEND_STRIDE: u64 = 256;
/// Bind groups of chunks' heights not drawn for this many frames are
/// dropped (as the terrain's own, `KEEP_TERRAIN_GROUPS`).
const KEEP_GROUND_GROUPS: u64 = 60;

/// One draw's values. Must match `TerrainBlend` in terrain_blend.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct BlendUniform {
    /// The world X and Z of the chunk's first sample, and the units
    /// between samples.
    ground: [f32; 4],
    /// The chunk's samples along X and Z, then the blend's height.
    size: [f32; 4],
}

/// An item in the camera's view that blends into the terrain under it.
#[derive(Clone, Copy, Debug)]
pub(super) struct BlendItem {
    /// Its instance among the scene pass's.
    pub(super) instance: u32,
    pub(super) mesh: MeshKey,
    /// Its bounding sphere.
    pub(super) center: Vec3,
    pub(super) radius: f32,
    /// How far up it the ground's look reaches, in units.
    pub(super) height: f32,
}

/// A terrain chunk in the camera's view with a ground to blend into.
#[derive(Clone, Debug)]
pub(super) struct GroundChunk {
    /// Its terrain bind group's key.
    pub(super) terrain: TerrainKey,
    pub(super) ground: TerrainGround,
}

impl GroundChunk {
    /// Its samples along X and Z.
    fn samples(&self) -> [u32; 2] {
        let (x, z) = self.ground.heights.size();
        [x, z]
    }

    /// The world X and Z box of the cells it blends: from its first sample
    /// to its last.
    fn area(&self) -> ([f32; 2], [f32; 2]) {
        let [x, z] = self.samples();
        let [x0, z0] = self.ground.origin;
        let [cx, cz] = self.ground.cell;
        (
            [x0, z0],
            [
                x0 + x.saturating_sub(1) as f32 * cx,
                z0 + z.saturating_sub(1) as f32 * cz,
            ],
        )
    }
}

/// Whether a sphere at `center` with `radius` reaches over the world X and
/// Z box from `min` to `max`.
fn reaches_over(center: Vec3, radius: f32, (min, max): ([f32; 2], [f32; 2])) -> bool {
    let dx = (min[0] - center.x).max(0.0).max(center.x - max[0]);
    let dz = (min[1] - center.z).max(0.0).max(center.z - max[1]);
    dx * dx + dz * dz <= radius * radius
}

/// One planned draw: an item over one chunk.
struct BlendDraw {
    mesh: MeshKey,
    instance: u32,
    terrain: TerrainKey,
    /// The chunk's heights texture's key, which its group 2 is kept by.
    heights: u64,
}

/// The blend's pipeline, its draws' values and the chunks' heights.
pub(super) struct TerrainBlendPass {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    /// Each chunk's heights and the draws' buffer, by the heights' key.
    groups: HashMap<u64, Cached<wgpu::BindGroup>>,
    draws: Vec<BlendDraw>,
    /// Whether the last frame planned anything that blends: only then are
    /// chunks' heights uploaded (`prepare_ground`), so a world without
    /// blending keeps none on the GPU.
    pub(super) wanted: bool,
}

impl TerrainBlendPass {
    pub(super) fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        terrain_layout: &wgpu::BindGroupLayout,
        samples: u32,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain blend"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(size_of::<BlendUniform>() as u64),
                    },
                    count: None,
                },
            ],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain blend draws"),
            size: BLEND_STRIDE * MOST_BLEND_DRAWS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipeline = blend_pipeline(device, [frame_layout, terrain_layout, &layout], samples);
        Self {
            layout,
            pipeline,
            buffer,
            groups: HashMap::new(),
            draws: Vec::new(),
            wanted: false,
        }
    }

    /// Remakes the pipeline for drawing with `samples` per pixel.
    pub(super) fn set_samples(
        &mut self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        terrain_layout: &wgpu::BindGroupLayout,
        samples: u32,
    ) {
        self.pipeline = blend_pipeline(
            device,
            [frame_layout, terrain_layout, &self.layout],
            samples,
        );
    }

    /// Gets `ground`'s bind group ready (its `heights`, already uploaded),
    /// or marks it drawn this frame.
    pub(super) fn prepare_ground(
        &mut self,
        device: &wgpu::Device,
        ground: &TerrainGround,
        heights: Option<&GpuTexture>,
        frame: u64,
    ) {
        let key = ground.heights.key();
        if let Some(cached) = self.groups.get_mut(&key) {
            cached.last_drawn = frame;
            return;
        }
        let Some(heights) = heights else {
            return;
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain blend ground"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&heights.linear),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(size_of::<BlendUniform>() as u64),
                    }),
                },
            ],
        });
        self.groups.insert(
            key,
            Cached {
                gpu: Some(group),
                last_drawn: frame,
            },
        );
    }

    /// Plans this frame's draws: each of `items` over each of `chunks` it
    /// reaches over, nearest the camera (`eye`) first, up to
    /// [`MOST_BLEND_DRAWS`], and writes their values.
    pub(super) fn plan(
        &mut self,
        queue: &wgpu::Queue,
        items: &[BlendItem],
        chunks: &[GroundChunk],
        eye: Vec3,
    ) {
        self.draws.clear();
        self.wanted = !items.is_empty();
        if items.is_empty() || chunks.is_empty() {
            return;
        }
        let mut items: Vec<&BlendItem> = items.iter().collect();
        items.sort_by(|a, b| {
            let near =
                |item: &BlendItem| item.center.distance_squared(eye) - item.radius * item.radius;
            near(a).total_cmp(&near(b))
        });
        let areas: Vec<_> = chunks.iter().map(GroundChunk::area).collect();
        let mut values = Vec::new();
        'items: for item in items {
            for (chunk, &area) in chunks.iter().zip(&areas) {
                if !reaches_over(item.center, item.radius, area) {
                    continue;
                }
                if self.draws.len() == MOST_BLEND_DRAWS {
                    break 'items;
                }
                let [x, z] = chunk.samples();
                let [x0, z0] = chunk.ground.origin;
                let [cx, cz] = chunk.ground.cell;
                let uniform = BlendUniform {
                    ground: [x0, z0, cx, cz],
                    size: [x as f32, z as f32, item.height, 0.0],
                };
                let at = values.len();
                values.resize(at + BLEND_STRIDE as usize, 0);
                values[at..at + size_of::<BlendUniform>()]
                    .copy_from_slice(bytemuck::bytes_of(&uniform));
                self.draws.push(BlendDraw {
                    mesh: item.mesh,
                    instance: item.instance,
                    terrain: chunk.terrain,
                    heights: chunk.ground.heights.key(),
                });
            }
        }
        if !values.is_empty() {
            queue.write_buffer(&self.buffer, 0, &values);
        }
    }

    /// Whether any draws are planned.
    pub(super) fn has_draws(&self) -> bool {
        !self.draws.is_empty()
    }

    /// Draws what [`plan`](Self::plan) planned into `pass`, whose frame
    /// bindings (group 0) and instances (vertex buffer 1) are bound, with
    /// each item's mesh from `mesh` and each chunk's terrain bindings from
    /// `terrain`. Returns how many draws it made.
    pub(super) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'_>,
        mesh: impl Fn(MeshKey) -> Option<&'a GpuMesh>,
        terrain: impl Fn(&TerrainKey) -> Option<&'a wgpu::BindGroup>,
    ) -> u32 {
        pass.set_pipeline(&self.pipeline);
        let mut drawn = 0;
        let mut bound_mesh = None;
        for (at, draw) in self.draws.iter().enumerate() {
            let (Some(gpu), Some(terrain), Some(ground)) = (
                mesh(draw.mesh),
                terrain(&draw.terrain),
                self.groups
                    .get(&draw.heights)
                    .and_then(|cached| cached.gpu.as_ref()),
            ) else {
                continue;
            };
            pass.set_bind_group(1, terrain, &[]);
            pass.set_bind_group(2, ground, &[(at as u64 * BLEND_STRIDE) as u32]);
            if bound_mesh != Some(draw.mesh) {
                bound_mesh = Some(draw.mesh);
                pass.set_vertex_buffer(0, gpu.vertices.slice(..));
                pass.set_index_buffer(gpu.indices.slice(..), gpu.index_format);
            }
            pass.draw_indexed(0..gpu.index_count, 0, draw.instance..draw.instance + 1);
            drawn += 1;
        }
        drawn
    }

    /// Frees chunks' bindings not drawn lately.
    pub(super) fn forget(&mut self, frame: u64) {
        self.groups
            .retain(|_, cached| frame - cached.last_drawn < KEEP_GROUND_GROUPS);
    }
}

/// The blend's pipeline, over the solid scene with `samples` per pixel.
fn blend_pipeline(
    device: &wgpu::Device,
    [frame, terrain, blend]: [&wgpu::BindGroupLayout; 3],
    samples: u32,
) -> wgpu::RenderPipeline {
    let shader = shader_module(device, "terrain blend", super::gpu::TERRAIN_SHADER);
    create_pipeline_for(
        device,
        &shader,
        ("vs_terrain_blend", "fs_terrain_blend"),
        &[frame, terrain, blend],
        (super::HDR_FORMAT, samples),
        (true, false),
        DepthUse::Plain,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_reaches_over_a_chunk_its_sphere_overlaps_across_the_ground() {
        let area = ([0.0, 0.0], [10.0, 10.0]);
        assert!(reaches_over(Vec3::new(5.0, 50.0, 5.0), 1.0, area));
        assert!(reaches_over(Vec3::new(10.5, 0.0, 5.0), 1.0, area));
        assert!(!reaches_over(Vec3::new(11.5, 0.0, 5.0), 1.0, area));
        assert!(!reaches_over(Vec3::new(10.8, 0.0, 10.8), 1.0, area));
    }
}
