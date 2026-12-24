//! Virtual geometry's occlusion culling (VG3, docs/rendering/virtual-geometry.md):
//! the clusters the CPU's cut picks (`virtual_geometry.rs`) are tested on
//! the GPU against a depth pyramid of the prepass, in two phases
//! (`cluster_culling.wgsl`, `depth_pyramid.wgsl`):
//!
//! 1. Before the prepass, each cluster's sphere is tested against last
//!    frame's pyramid, from last frame's camera; the prepass draws the
//!    clusters it keeps ([`ClusterCulling::first`]) with everything else.
//! 2. The pyramid is made again from that depth, the clusters phase 1 left
//!    out are tested against it from this frame's camera, and a second
//!    prepass draws the ones it shows ([`ClusterCulling::second`]).
//!
//! The scene pass draws both. A cluster phase 1 hid by mistake (coming out
//! from behind something, or new this frame) is drawn in phase 2, so
//! nothing pops; what's culled is only what this frame's depth hides.
//! Every cluster keeps its own draw, with no instances where it's culled,
//! so no count buffer is needed (`MULTI_DRAW_INDIRECT_COUNT` isn't on
//! Metal). Off unless `AXCENITY_CLUSTER_CULLING` is set: on the owner's
//! desktop (2026-12-22) it cost 0.2 to 0.3 ms of GPU a frame and saved
//! nothing measurable, in dense fields of rocks and in Desert Homestead
//! (`docs/rendering/virtual-geometry.md`).

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::util::DrawIndexedIndirectArgs;

/// Set (to anything) to cull clusters on the GPU; otherwise every cluster
/// the cut picks is drawn.
pub(super) const ON_VARIABLE: &str = "AXCENITY_CLUSTER_CULLING";

const CULLING_SHADER: &str = include_str!("../cluster_culling.wgsl");
const PYRAMID_SHADER: &str = include_str!("../depth_pyramid.wgsl");

/// Matches `Culling` in cluster_culling.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CullingUniform {
    view: [[f32; 4]; 4],
    projection: [[f32; 4]; 4],
    last_view: [[f32; 4]; 4],
    last_projection: [[f32; 4]; 4],
    pyramid: [f32; 2],
    levels: u32,
    count: u32,
    last_valid: u32,
    near: f32,
    _pad: [u32; 2],
}

/// The bytes of one indirect indexed draw.
const ARGS_BYTES: u64 = std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;

/// The per-cluster buffers, grown to fit.
struct Buffers {
    spheres: wgpu::Buffer,
    base: wgpu::Buffer,
    first: wgpu::Buffer,
    second: wgpu::Buffer,
    capacity: u64,
}

/// The depth pyramid: level 0 the largest power of two at most the depth's
/// size each way, then each level half the last down to 1 × 1.
struct Pyramid {
    /// The depth's size it's for.
    source: (u32, u32),
    view: wgpu::TextureView,
    levels: u32,
    /// Level 0's size.
    size: (u32, u32),
    /// Each level's storage view.
    level_views: Vec<wgpu::TextureView>,
    /// Level `n + 1`'s groups, reading level `n`.
    down_groups: Vec<wgpu::BindGroup>,
}

pub(super) struct ClusterCulling {
    cull_layout: wgpu::BindGroupLayout,
    cull_first: wgpu::ComputePipeline,
    cull_second: wgpu::ComputePipeline,
    pyramid_first: wgpu::ComputePipeline,
    pyramid_down: wgpu::ComputePipeline,
    uniform: wgpu::Buffer,
    buffers: Option<Buffers>,
    pyramid: Option<Pyramid>,
    /// The culling passes' group, made for this frame's buffers and pyramid.
    group: Option<wgpu::BindGroup>,
    count: u32,
    /// The camera the pyramid was made from, and the frame.
    made_from: Option<(Mat4, Mat4, u64)>,
    /// This frame's camera.
    camera: (Mat4, Mat4),
}

/// Whether `device` can cull clusters.
pub(super) fn available(device: &wgpu::Device) -> bool {
    let limits = device.limits();
    limits.max_storage_buffers_per_shader_stage >= 4
        && limits.max_storage_textures_per_shader_stage >= 1
}

/// Whether culling was asked for ([`ON_VARIABLE`]).
pub(super) fn chosen() -> bool {
    std::env::var_os(ON_VARIABLE).is_some()
}

impl ClusterCulling {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let culling = super::gpu::shader_module(device, "cluster culling", CULLING_SHADER);
        let pyramid = super::gpu::shader_module(device, "depth pyramid", PYRAMID_SHADER);
        // Both culling phases bind the same group.
        let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let cull_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cluster culling"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                storage(1, true),
                storage(2, true),
                storage(3, false),
                storage(4, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let cull_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cluster culling"),
            bind_group_layouts: &[Some(&cull_layout)],
            immediate_size: 0,
        });
        let pipeline = |module: &wgpu::ShaderModule, entry_point, layout| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout,
                module,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            })
        };
        Self {
            cull_first: pipeline(&culling, "cull_first", Some(&cull_pipeline_layout)),
            cull_second: pipeline(&culling, "cull_second", Some(&cull_pipeline_layout)),
            pyramid_first: pipeline(&pyramid, "pyramid_first", None),
            pyramid_down: pipeline(&pyramid, "pyramid_down", None),
            cull_layout,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cluster culling"),
                size: std::mem::size_of::<CullingUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            buffers: None,
            pyramid: None,
            group: None,
            count: 0,
            made_from: None,
            camera: (Mat4::IDENTITY, Mat4::IDENTITY),
        }
    }

    /// The draws phase 1 keeps, and those phase 2 adds: the same places
    /// as the cut's draws.
    pub(super) fn first(&self) -> Option<&wgpu::Buffer> {
        self.buffers.as_ref().map(|buffers| &buffers.first)
    }
    pub(super) fn second(&self) -> Option<&wgpu::Buffer> {
        self.buffers.as_ref().map(|buffers| &buffers.second)
    }

    /// Takes this frame's clusters: `args` as the cut drew them and each
    /// one's world-space sphere, for the camera `(view, projection)` at a
    /// prepass of `depth_size`, in frame `frame`.
    pub(super) fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (args, spheres): (&[DrawIndexedIndirectArgs], &[[f32; 4]]),
        camera: (Mat4, Mat4),
        (depth_size, frame): ((u32, u32), u64),
    ) {
        self.count = args.len() as u32;
        self.camera = camera;
        if args.is_empty() {
            return;
        }
        let grown = self.fit(device, args.len() as u64);
        let pyramid_remade = self.fit_pyramid(device, depth_size);
        if grown || pyramid_remade || self.group.is_none() {
            self.group = Some(self.cull_group(device));
        }
        let (Some(buffers), Some(pyramid)) = (&self.buffers, &self.pyramid) else {
            return;
        };
        let bytes: Vec<u8> = args
            .iter()
            .flat_map(|args| args.as_bytes().iter().copied())
            .collect();
        queue.write_buffer(&buffers.base, 0, &bytes);
        queue.write_buffer(&buffers.spheres, 0, bytemuck::cast_slice(spheres));
        // Last frame's pyramid is read only if it was made last frame, at
        // this size: otherwise phase 1 keeps everything.
        let last = self
            .made_from
            .filter(|&(_, _, made)| made + 1 == frame && !pyramid_remade);
        let (last_view, last_projection) =
            last.map_or(camera, |(view, projection, _)| (view, projection));
        let uniform = CullingUniform {
            view: camera.0.to_cols_array_2d(),
            projection: camera.1.to_cols_array_2d(),
            last_view: last_view.to_cols_array_2d(),
            last_projection: last_projection.to_cols_array_2d(),
            pyramid: [pyramid.size.0 as f32, pyramid.size.1 as f32],
            levels: pyramid.levels,
            count: self.count,
            last_valid: u32::from(last.is_some()),
            near: super::types::NEAR_PLANE,
            _pad: [0; 2],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    /// Phase 1, before the prepass.
    pub(super) fn cull_first(&self, encoder: &mut wgpu::CommandEncoder) {
        self.cull(encoder, &self.cull_first, "clusters seen last frame");
    }

    /// Makes the pyramid from the prepass's `depth`, then runs phase 2.
    /// The pyramid is next frame's phase 1's too, seen from this frame's
    /// camera.
    pub(super) fn cull_second(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        (depth, frame): (&wgpu::TextureView, u64),
    ) {
        if self.count == 0 {
            return;
        }
        let Some(pyramid) = &self.pyramid else {
            return;
        };
        let first_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("depth pyramid level 0"),
            layout: &self.pyramid_first.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&pyramid.level_views[0]),
                },
            ],
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("depth pyramid"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pyramid_first);
            pass.set_bind_group(0, &first_group, &[]);
            let (mut width, mut height) = pyramid.size;
            pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
            pass.set_pipeline(&self.pyramid_down);
            for group in &pyramid.down_groups {
                (width, height) = ((width / 2).max(1), (height / 2).max(1));
                pass.set_bind_group(0, group, &[]);
                pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
            }
        }
        self.cull(encoder, &self.cull_second, "clusters this frame shows");
        self.made_from = Some((self.camera.0, self.camera.1, frame));
    }

    fn cull(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::ComputePipeline,
        label: &str,
    ) {
        let Some(group) = self.group.as_ref().filter(|_| self.count > 0) else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(label),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(self.count.div_ceil(64), 1, 1);
    }

    /// Grows the buffers to hold `count` clusters; true if they were made.
    fn fit(&mut self, device: &wgpu::Device, count: u64) -> bool {
        if self
            .buffers
            .as_ref()
            .is_some_and(|buffers| buffers.capacity >= count)
        {
            return false;
        }
        let capacity = count.next_power_of_two().max(1024);
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let storage = wgpu::BufferUsages::STORAGE;
        // Copied from by the tests, which read what was kept.
        let draws = storage | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_SRC;
        self.buffers = Some(Buffers {
            spheres: buffer(
                "cluster spheres",
                capacity * 16,
                storage | wgpu::BufferUsages::COPY_DST,
            ),
            base: buffer(
                "cluster draws as cut",
                capacity * ARGS_BYTES,
                storage | wgpu::BufferUsages::COPY_DST,
            ),
            first: buffer("cluster draws, phase 1", capacity * ARGS_BYTES, draws),
            second: buffer("cluster draws, phase 2", capacity * ARGS_BYTES, draws),
            capacity,
        });
        true
    }

    /// Makes the pyramid for a depth of `source` texels if it isn't; true
    /// if it was made (so it holds nothing yet).
    fn fit_pyramid(&mut self, device: &wgpu::Device, source: (u32, u32)) -> bool {
        if self
            .pyramid
            .as_ref()
            .is_some_and(|pyramid| pyramid.source == source)
        {
            return false;
        }
        let floor_power = |value: u32| 1u32 << (31 - value.max(1).leading_zeros());
        let size = (floor_power(source.0), floor_power(source.1));
        let levels = 32 - size.0.max(size.1).leading_zeros();
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth pyramid"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let level_view = |level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let level_views: Vec<wgpu::TextureView> = (0..levels).map(level_view).collect();
        let layout = self.pyramid_down.get_bind_group_layout(0);
        let down_groups = (1..levels as usize)
            .map(|level| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("depth pyramid level"),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&level_views[level]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&level_views[level - 1]),
                        },
                    ],
                })
            })
            .collect();
        self.pyramid = Some(Pyramid {
            source,
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            levels,
            size,
            level_views,
            down_groups,
        });
        self.made_from = None;
        true
    }

    fn cull_group(&self, device: &wgpu::Device) -> wgpu::BindGroup {
        let (buffers, pyramid) = (
            self.buffers.as_ref().expect("buffers fitted"),
            self.pyramid.as_ref().expect("pyramid fitted"),
        );
        // Both phases read and write the same bindings.
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cluster culling"),
            layout: &self.cull_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: buffers.spheres.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: buffers.base.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: buffers.first.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: buffers.second.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&pyramid.view),
                },
            ],
        })
    }

    /// How many clusters phase 1 kept and phase 2 added last frame, read
    /// back from the GPU (for tests).
    #[cfg(test)]
    pub(super) fn kept(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> (u32, u32) {
        let Some(buffers) = &self.buffers else {
            return (0, 0);
        };
        let bytes = u64::from(self.count) * ARGS_BYTES;
        if bytes == 0 {
            return (0, 0);
        }
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cluster draws read back"),
            size: bytes * 2,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&buffers.first, 0, &read, 0, bytes);
        encoder.copy_buffer_to_buffer(&buffers.second, 0, &read, bytes, bytes);
        crate::gpu_lock::submit(queue, [encoder.finish()]);
        crate::gpu_lock::map_async(read.slice(..), wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let words: Vec<u32> =
            bytemuck::cast_slice(&read.slice(..).get_mapped_range().unwrap()).to_vec();
        // Each draw's instance count is its second word.
        let kept = |half: &[u32]| half.chunks(5).filter(|args| args[1] != 0).count() as u32;
        let (first, second) = words.split_at(words.len() / 2);
        (kept(first), kept(second))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaders_are_valid() {
        for source in [CULLING_SHADER, PYRAMID_SHADER] {
            use wgpu::naga;
            let module = naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|err| panic!("{}", err.emit_to_string(source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|err| panic!("{}", err.emit_to_string(source)));
        }
    }

    #[test]
    fn the_uniform_is_as_long_as_the_shader_s() {
        // Four matrices, then 8 words.
        assert_eq!(std::mem::size_of::<CullingUniform>(), 4 * 64 + 32);
    }
}
