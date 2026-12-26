//! FSR 3 upscaling (`Upscaler::Fsr3`): the upscaler of AMD FidelityFX Super
//! Resolution 3.1 ported to compute shaders (`fsr3.wgsl`, MIT, the notice in
//! `NOTICE`). It takes TAA's place while TAA upscales: it reads the same
//! jittered scene, prepass depth and motion vectors, writes TAA's two
//! output-sized history targets (colour and FSR's lock) and the upscaled
//! target bloom and the composite pass read, and the post pass's RCAS
//! sharpens after it as after the temporal upscaler. Behavior and what
//! differs from the SDK: `docs/rendering/upscaling.md`.
//!
//! Everything here exists only while FSR 3 upscales: the pipelines are made
//! the first time it's chosen ([`Fsr3Passes`], kept by `TemporalPasses`),
//! the targets with TAA's ([`Fsr3Targets`], in `TaaTargets`).

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use super::gpu::{shader_module, target_bytes};
use super::{FAR_PLANE, NEAR_PLANE};

/// FSR's single- and four-channel targets: every one that is read through
/// a sampler, or that holds a motion vector, is this (filterable, and a
/// storage format every WebGPU device writes).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The dilated depth, read only by loads.
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
/// The shading pyramid's levels: half the scene's size, a quarter and an
/// eighth (the SDK's three shading-change levels).
const PYRAMID_LEVELS: u32 = 3;
/// Each pass's work group, on each side (`@workgroup_size(8, 8)`).
const GROUP: u32 = 8;
/// FSR's defaults for its tuning (`ffxFsr3UpscalerContextCreate`).
const VELOCITY_FACTOR: f32 = 1.0;
const ACCUMULATION_ADDED_PER_FRAME: f32 = 1.0 / 3.0;
const MIN_DISOCCLUSION_ACCUMULATION: f32 = -1.0 / 3.0;
const REACTIVENESS_SCALE: f32 = 1.0;
/// The reactive mask made from the scene before see-through surfaces, as
/// FSR's samples make theirs (`ffxFsr3UpscalerContextGenerateReactiveMask`
/// with tonemapping, a threshold and the widest channel).
const REACTIVE_SCALE: f32 = 1.0;
const REACTIVE_THRESHOLD: f32 = 0.2;
const REACTIVE_VALUE: f32 = 0.9;
/// The engine's units are meters.
const VIEW_TO_METERS: f32 = 1.0;

/// What every pass reads. Must match `Fsr3` in fsr3.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Fsr3Uniform {
    render: [f32; 4],
    output: [f32; 4],
    jitter: [f32; 4],
    depth: [f32; 4],
    frame: [f32; 4],
    tuning: [f32; 4],
    reactive: [f32; 4],
}

/// One frame's values for the passes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fsr3Frame {
    /// The scene's size and the output's.
    pub(super) sizes: ((u32, u32), (u32, u32)),
    /// This frame's jitter and last frame's, in the scene's pixels.
    pub(super) jitter: (Vec2, Vec2),
    /// The composite pass's exposure: FSR blends and compares colours as
    /// they'll be seen.
    pub(super) exposure: f32,
    /// Whether last frame's targets hold last frame (false after a reset).
    pub(super) history: bool,
    /// The jitter's places ([`super::temporal::jitter_phases`]).
    pub(super) phases: u64,
}

/// The passes, in the order they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    PrepareInputs,
    ShadingPyramid,
    ShadingDownsample,
    ShadingChange,
    PrepareReactivity,
    LumaInstability,
    Accumulate,
}

impl Pass {
    const ALL: [Pass; 7] = [
        Pass::PrepareInputs,
        Pass::ShadingPyramid,
        Pass::ShadingDownsample,
        Pass::ShadingChange,
        Pass::PrepareReactivity,
        Pass::LumaInstability,
        Pass::Accumulate,
    ];

    fn entry_point(self) -> &'static str {
        match self {
            Pass::PrepareInputs => "cs_prepare_inputs",
            Pass::ShadingPyramid => "cs_shading_pyramid",
            Pass::ShadingDownsample => "cs_shading_downsample",
            Pass::ShadingChange => "cs_shading_change",
            Pass::PrepareReactivity => "cs_prepare_reactivity",
            Pass::LumaInstability => "cs_luma_instability",
            Pass::Accumulate => "cs_accumulate",
        }
    }

    /// The pass's bindings in group 1 (fsr3.wgsl's numbers).
    fn bindings(self) -> Vec<Binding> {
        use Binding::*;
        match self {
            Pass::PrepareInputs => vec![
                Sampled(2),
                Depth(3),
                Loaded(4),
                Storage(5, FORMAT),
                Storage(6, DEPTH_FORMAT),
                Storage(7, FORMAT),
                Buffer(8, false),
            ],
            Pass::ShadingPyramid => {
                vec![Sampled(9), Sampled(10), Sampled(11), Storage(12, FORMAT)]
            }
            Pass::ShadingDownsample => vec![Storage(12, FORMAT), Sampled(13)],
            Pass::ShadingChange => vec![Sampled(14), Storage(15, FORMAT)],
            Pass::PrepareReactivity => vec![
                Sampled(2),
                Sampled(9),
                Sampled(11),
                Loaded(16),
                Buffer(17, true),
                Sampled(18),
                Sampled(19),
                Storage(20, FORMAT),
                Storage(21, FORMAT),
                Buffer(22, false),
                Sampled(23),
            ],
            Pass::LumaInstability => vec![
                Sampled(9),
                Sampled(11),
                Sampled(24),
                Sampled(25),
                Storage(26, FORMAT),
                Storage(27, FORMAT),
            ],
            Pass::Accumulate => vec![
                Sampled(2),
                Sampled(11),
                Sampled(14),
                Buffer(22, false),
                Sampled(24),
                Sampled(28),
                Sampled(29),
                Storage(30, FORMAT),
                Storage(31, FORMAT),
            ],
        }
    }
}

/// A binding in a pass's group 1.
#[derive(Clone, Copy, Debug)]
enum Binding {
    /// A float texture that may be read through the sampler.
    Sampled(u32),
    /// A float texture read only by loads, which needn't be filterable.
    Loaded(u32),
    /// The prepass's depth.
    Depth(u32),
    /// A storage texture written.
    Storage(u32, wgpu::TextureFormat),
    /// A storage buffer, read only or not.
    Buffer(u32, bool),
}

impl Binding {
    fn layout_entry(self) -> wgpu::BindGroupLayoutEntry {
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        match self {
            Binding::Sampled(binding) => {
                texture(binding, wgpu::TextureSampleType::Float { filterable: true })
            }
            Binding::Loaded(binding) => texture(
                binding,
                wgpu::TextureSampleType::Float { filterable: false },
            ),
            Binding::Depth(binding) => texture(binding, wgpu::TextureSampleType::Depth),
            Binding::Storage(binding, format) => wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            },
            Binding::Buffer(binding, read_only) => wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        }
    }

    fn number(self) -> u32 {
        match self {
            Binding::Sampled(binding)
            | Binding::Loaded(binding)
            | Binding::Depth(binding)
            | Binding::Storage(binding, _)
            | Binding::Buffer(binding, _) => binding,
        }
    }
}

/// FSR 3's pipelines, uniform and sampler, which don't depend on the
/// scene's size.
pub(super) struct Fsr3Passes {
    uniform: wgpu::Buffer,
    shared: wgpu::BindGroup,
    layouts: Vec<wgpu::BindGroupLayout>,
    pipelines: Vec<wgpu::ComputePipeline>,
}

impl Fsr3Passes {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let shader = shader_module(device, "FSR 3 upscaling", include_str!("../fsr3.wgsl"));
        let shared_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("FSR 3"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("FSR 3"),
            size: std::mem::size_of::<Fsr3Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("FSR 3"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let shared = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("FSR 3"),
            layout: &shared_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let mut layouts = Vec::new();
        let mut pipelines = Vec::new();
        for pass in Pass::ALL {
            let entries: Vec<_> = pass
                .bindings()
                .into_iter()
                .map(Binding::layout_entry)
                .collect();
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(pass.entry_point()),
                entries: &entries,
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(pass.entry_point()),
                bind_group_layouts: &[Some(&shared_layout), Some(&layout)],
                immediate_size: 0,
            });
            pipelines.push(
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(pass.entry_point()),
                    layout: Some(&pipeline_layout),
                    module: &shader,
                    entry_point: Some(pass.entry_point()),
                    compilation_options: Default::default(),
                    cache: crate::pipeline_cache::of(device).as_ref(),
                }),
            );
            layouts.push(layout);
        }
        Self {
            uniform,
            shared,
            layouts,
            pipelines,
        }
    }

    fn layout(&self, pass: Pass) -> &wgpu::BindGroupLayout {
        &self.layouts[pass as usize]
    }

    fn pipeline(&self, pass: Pass) -> &wgpu::ComputePipeline {
        &self.pipelines[pass as usize]
    }

    /// Writes this frame's values.
    pub(super) fn prepare(&self, queue: &wgpu::Queue, frame: &Fsr3Frame) {
        let ((width, height), (output_width, output_height)) = frame.sizes;
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        let (output_width, output_height) =
            (output_width.max(1) as f32, output_height.max(1) as f32);
        let (jitter, previous) = frame.jitter;
        let exposure = if frame.exposure.is_finite() && frame.exposure > 0.0 {
            frame.exposure
        } else {
            1.0
        };
        let uniform = Fsr3Uniform {
            render: [width, height, 1.0 / width, 1.0 / height],
            output: [
                output_width,
                output_height,
                1.0 / output_width,
                1.0 / output_height,
            ],
            jitter: [jitter.x, jitter.y, previous.x, previous.y],
            // No mask of see-through surfaces yet (the last 0).
            depth: [NEAR_PLANE, FAR_PLANE, VIEW_TO_METERS, 0.0],
            frame: [
                exposure,
                f32::from(u8::from(frame.history)),
                frame.phases.max(1) as f32,
                0.0,
            ],
            tuning: [
                VELOCITY_FACTOR,
                ACCUMULATION_ADDED_PER_FRAME,
                MIN_DISOCCLUSION_ACCUMULATION,
                REACTIVENESS_SCALE,
            ],
            reactive: [REACTIVE_SCALE, REACTIVE_THRESHOLD, REACTIVE_VALUE, 0.0],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    /// Records the passes for the frame drawing into `parity`'s targets.
    pub(super) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        targets: &Fsr3Targets,
        parity: usize,
    ) {
        encoder.clear_buffer(&targets.reconstructed, 0, None);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("FSR 3 upscaling"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.shared, &[]);
        let groups = |(width, height): (u32, u32)| (width.div_ceil(GROUP), height.div_ceil(GROUP));
        let scene = groups(targets.size);
        let half = groups(targets.half);
        let mut dispatch = |pipeline: Pass, group: &wgpu::BindGroup, (x, y): (u32, u32)| {
            pass.set_pipeline(self.pipeline(pipeline));
            pass.set_bind_group(1, group, &[]);
            pass.dispatch_workgroups(x, y, 1);
        };
        let groups_of = &targets.groups[parity];
        dispatch(Pass::PrepareInputs, &groups_of.prepare_inputs, scene);
        dispatch(Pass::ShadingPyramid, &groups_of.shading_pyramid, half);
        for (level, group) in targets.downsample.iter().enumerate() {
            let size = level_size(targets.half, level as u32 + 1);
            dispatch(Pass::ShadingDownsample, group, groups(size));
        }
        dispatch(Pass::ShadingChange, &targets.shading_change, half);
        dispatch(
            Pass::PrepareReactivity,
            &groups_of.prepare_reactivity,
            scene,
        );
        dispatch(Pass::LumaInstability, &groups_of.luma_instability, scene);
        dispatch(
            Pass::Accumulate,
            &groups_of.accumulate,
            groups(targets.output),
        );
    }
}

/// The size of the shading pyramid's `level` (0 is half the scene's size).
fn level_size((width, height): (u32, u32), level: u32) -> (u32, u32) {
    ((width >> level).max(1), (height >> level).max(1))
}

/// One frame's bind groups (by which of each pair of targets it writes).
struct FrameGroups {
    prepare_inputs: wgpu::BindGroup,
    shading_pyramid: wgpu::BindGroup,
    prepare_reactivity: wgpu::BindGroup,
    luma_instability: wgpu::BindGroup,
    accumulate: wgpu::BindGroup,
}

/// What FSR 3 needs of the frame's other targets.
pub(super) struct Fsr3Inputs<'a> {
    /// The jittered scene (or depth of field's copy of it).
    pub(super) color: &'a wgpu::TextureView,
    pub(super) depth: &'a wgpu::TextureView,
    /// The motion targets, by parity.
    pub(super) motion: [&'a wgpu::TextureView; 2],
    /// TAA's output-sized history targets, by parity, which FSR 3 keeps
    /// its picture and locks in.
    pub(super) history: [&'a wgpu::TextureView; 2],
    /// The output-sized target bloom and the composite pass read.
    pub(super) upscaled: &'a wgpu::TextureView,
}

/// FSR 3's targets at the scene's size (and the output's for its locks),
/// with each frame's bind groups.
pub(super) struct Fsr3Targets {
    size: (u32, u32),
    half: (u32, u32),
    output: (u32, u32),
    /// Last frame's nearest depth, reconstructed (1 − depth, as `u32`s).
    reconstructed: wgpu::Buffer,
    groups: [FrameGroups; 2],
    downsample: Vec<wgpu::BindGroup>,
    shading_change: wgpu::BindGroup,
    /// Bytes of every texture and buffer here.
    pub(super) bytes: u64,
}

impl Fsr3Targets {
    pub(super) fn new(
        device: &wgpu::Device,
        passes: &Fsr3Passes,
        (size, output): ((u32, u32), (u32, u32)),
        inputs: Fsr3Inputs<'_>,
    ) -> Self {
        let size = (size.0.max(1), size.1.max(1));
        let output = (output.0.max(1), output.1.max(1));
        let half = ((size.0 / 2).max(1), (size.1 / 2).max(1));
        let mut bytes = 0;
        let mut texture = |label, (width, height): (u32, u32), format, levels| {
            bytes += (0..levels)
                .map(|level| target_bytes((width >> level, height >> level, 1), format, 1))
                .sum::<u64>();
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let motion = texture("FSR 3 dilated motion", size, FORMAT, 1);
        let depth = texture("FSR 3 dilated depth", size, DEPTH_FORMAT, 1);
        let luma = [0, 1].map(|_| texture("FSR 3 luma", size, FORMAT, 1));
        let pyramid = texture("FSR 3 shading pyramid", half, FORMAT, PYRAMID_LEVELS);
        let shading = texture("FSR 3 shading change", half, FORMAT, 1);
        let reactive = texture("FSR 3 reactive masks", size, FORMAT, 1);
        let accumulation = [0, 1].map(|_| texture("FSR 3 accumulation", size, FORMAT, 1));
        let luma_history = [0, 1].map(|_| texture("FSR 3 luma history", size, FORMAT, 1));
        let instability = texture("FSR 3 luma instability", size, FORMAT, 1);
        let mut buffer = |label, length: u64| {
            bytes += length;
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: length,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let reconstructed = buffer(
            "FSR 3 reconstructed depth",
            u64::from(size.0) * u64::from(size.1) * 4,
        );
        // Zeroed when made: no locks yet.
        let locks = buffer("FSR 3 locks", u64::from(output.0) * u64::from(output.1) * 4);

        let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
        let level = |level: u32| {
            pyramid.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let motion_view = view(&motion);
        let depth_view = view(&depth);
        let luma_views = luma.each_ref().map(view);
        let pyramid_view = view(&pyramid);
        let levels: Vec<_> = (0..PYRAMID_LEVELS).map(level).collect();
        let shading_view = view(&shading);
        let reactive_view = view(&reactive);
        let accumulation_views = accumulation.each_ref().map(view);
        let luma_history_views = luma_history.each_ref().map(view);
        let instability_view = view(&instability);

        enum Resource<'a> {
            View(&'a wgpu::TextureView),
            Buffer(&'a wgpu::Buffer),
        }
        let group = |pass: Pass, resources: &[Resource<'_>]| {
            let bindings = pass.bindings();
            assert_eq!(bindings.len(), resources.len(), "{pass:?}");
            let entries: Vec<_> = bindings
                .iter()
                .zip(resources)
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding: binding.number(),
                    resource: match resource {
                        Resource::View(view) => wgpu::BindingResource::TextureView(view),
                        Resource::Buffer(buffer) => buffer.as_entire_binding(),
                    },
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(pass.entry_point()),
                layout: passes.layout(pass),
                entries: &entries,
            })
        };
        use Resource::{Buffer as B, View as V};
        let groups = [0, 1].map(|parity| {
            let other = 1 - parity;
            FrameGroups {
                prepare_inputs: group(
                    Pass::PrepareInputs,
                    &[
                        V(inputs.color),
                        V(inputs.depth),
                        V(inputs.motion[parity]),
                        V(&motion_view),
                        V(&depth_view),
                        V(&luma_views[parity]),
                        B(&reconstructed),
                    ],
                ),
                shading_pyramid: group(
                    Pass::ShadingPyramid,
                    &[
                        V(&luma_views[parity]),
                        V(&luma_views[other]),
                        V(&motion_view),
                        V(&levels[0]),
                    ],
                ),
                prepare_reactivity: group(
                    Pass::PrepareReactivity,
                    &[
                        V(inputs.color),
                        V(&luma_views[parity]),
                        V(&motion_view),
                        V(&depth_view),
                        B(&reconstructed),
                        V(&shading_view),
                        V(&accumulation_views[other]),
                        V(&reactive_view),
                        V(&accumulation_views[parity]),
                        B(&locks),
                        // No copy of the scene before see-through surfaces
                        // yet: the shader leaves the mask out (`depth.w`).
                        V(inputs.color),
                    ],
                ),
                luma_instability: group(
                    Pass::LumaInstability,
                    &[
                        V(&luma_views[parity]),
                        V(&motion_view),
                        V(&reactive_view),
                        V(&luma_history_views[other]),
                        V(&luma_history_views[parity]),
                        V(&instability_view),
                    ],
                ),
                accumulate: group(
                    Pass::Accumulate,
                    &[
                        V(inputs.color),
                        V(&motion_view),
                        V(&pyramid_view),
                        B(&locks),
                        V(&reactive_view),
                        V(&instability_view),
                        V(inputs.history[other]),
                        V(inputs.history[parity]),
                        V(inputs.upscaled),
                    ],
                ),
            }
        });
        let downsample = (1..PYRAMID_LEVELS as usize)
            .map(|at| {
                group(
                    Pass::ShadingDownsample,
                    &[V(&levels[at]), V(&levels[at - 1])],
                )
            })
            .collect();
        let shading_change = group(Pass::ShadingChange, &[V(&pyramid_view), V(&shading_view)]);
        Self {
            size,
            half,
            output,
            reconstructed,
            groups,
            downsample,
            shading_change,
            bytes,
        }
    }
}

#[cfg(test)]
mod tests {
    //! FSR 3's passes on their own, fed made-up scenes: each frame is a
    //! picture worked out at the jittered sample places, so what FSR 3
    //! gathers can be compared with the picture it should converge to.
    //! They need no scene shader, so they run on a software GPU too.

    use super::*;
    use crate::renderer::temporal::jitter_phases;

    const SCENE: (u32, u32) = (32, 32);
    const OUTPUT: (u32, u32) = (64, 64);

    /// An `f32` as a half float's bits (normal numbers; tiny ones are 0).
    fn half(value: f32) -> u16 {
        let bits = value.to_bits();
        let sign = ((bits >> 16) & 0x8000) as u16;
        let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
        if value == 0.0 || exponent <= 0 {
            return sign;
        }
        if exponent >= 31 {
            return sign | 0x7bff;
        }
        let mantissa = (bits & 0x7f_ffff) + 0x1000;
        if mantissa & 0x80_0000 != 0 {
            return sign | (((exponent + 1) as u16) << 10);
        }
        sign | ((exponent as u16) << 10) | ((mantissa >> 13) as u16)
    }

    fn from_half(bits: u16) -> f32 {
        let exponent = i32::from((bits >> 10) & 0x1f);
        let mantissa = f32::from(bits & 0x3ff);
        let magnitude = if exponent == 0 {
            mantissa * 2f32.powi(-24)
        } else {
            2f32.powi(exponent - 15) * (1.0 + mantissa / 1024.0)
        };
        if bits & 0x8000 != 0 {
            -magnitude
        } else {
            magnitude
        }
    }

    struct Harness {
        device: wgpu::Device,
        queue: wgpu::Queue,
        passes: Fsr3Passes,
        targets: Fsr3Targets,
        color: wgpu::Texture,
        motion: [wgpu::Texture; 2],
        upscaled: wgpu::Texture,
        frame: u64,
    }

    impl Harness {
        fn new() -> Option<Self> {
            let (device, queue) = crate::renderer::tests::test_device()?;
            let texture = |label, (width, height): (u32, u32), format, usage| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width,
                        height,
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
            let input = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
            let written = wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC;
            let color = texture("color", SCENE, wgpu::TextureFormat::Rgba16Float, input);
            let depth = texture(
                "depth",
                SCENE,
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            );
            let motion =
                [0, 1].map(|_| texture("motion", SCENE, wgpu::TextureFormat::Rg32Float, input));
            let history = [0, 1]
                .map(|_| texture("history", OUTPUT, wgpu::TextureFormat::Rgba16Float, written));
            let upscaled = texture(
                "upscaled",
                OUTPUT,
                wgpu::TextureFormat::Rgba16Float,
                written,
            );
            let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
            let depth_view = view(&depth);
            // Everything 30 m off, the depth buffer's value there (reversed,
            // `DEPTH_CLEAR`).
            let distance = 30.0;
            let depth_value = NEAR_PLANE * (FAR_PLANE / distance - 1.0) / (FAR_PLANE - NEAR_PLANE);
            let mut encoder = device.create_command_encoder(&Default::default());
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(depth_value),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            crate::gpu_lock::submit(&queue, [encoder.finish()]);
            let passes = Fsr3Passes::new(&device);
            let (color_view, motion_views, history_views, upscaled_view) = (
                view(&color),
                motion.each_ref().map(view),
                history.each_ref().map(view),
                view(&upscaled),
            );
            let targets = Fsr3Targets::new(
                &device,
                &passes,
                (SCENE, OUTPUT),
                Fsr3Inputs {
                    color: &color_view,
                    depth: &depth_view,
                    motion: [&motion_views[0], &motion_views[1]],
                    history: [&history_views[0], &history_views[1]],
                    upscaled: &upscaled_view,
                },
            );
            Some(Self {
                device,
                queue,
                passes,
                targets,
                color,
                motion,
                upscaled,
                frame: 0,
            })
        }

        fn phases() -> u64 {
            jitter_phases(SCENE.0 as f32 / OUTPUT.0 as f32)
        }

        fn jitter_of(frame: u64) -> Vec2 {
            let index = frame % Self::phases() + 1;
            let halton = |mut index: u64, base: u64| {
                let (mut result, mut fraction) = (0.0, 1.0);
                while index > 0 {
                    fraction /= base as f32;
                    result += fraction * (index % base) as f32;
                    index /= base;
                }
                result
            };
            Vec2::new(halton(index, 2), halton(index, 3)) - 0.5
        }

        /// Draws a frame of `picture` (its colour at a place in texture
        /// coordinates, at this frame's time) moving by `motion` (texture
        /// coordinates a frame, the engine's sign), with `told` the motion
        /// the passes are given.
        fn frame(&mut self, picture: &dyn Fn(Vec2, f32) -> f32, told: Vec2) {
            let jitter = Self::jitter_of(self.frame);
            let time = self.frame as f32;
            let (width, height) = SCENE;
            let mut texels = Vec::new();
            for y in 0..height {
                for x in 0..width {
                    // The scene is moved by the jitter: a pixel sees the
                    // place half a pixel in, less the jitter.
                    let place = (Vec2::new(x as f32, y as f32) + 0.5 - jitter)
                        / Vec2::new(width as f32, height as f32);
                    let value = half(picture(place, time));
                    texels.extend([value, value, value, half(1.0)]);
                }
            }
            let parity = (self.frame % 2) as usize;
            let write = |texture: &wgpu::Texture, bytes: &[u8], texel: u32| {
                self.queue.write_texture(
                    texture.as_image_copy(),
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * texel),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
            };
            write(&self.color, bytemuck::cast_slice(&texels), 8);
            let motion: Vec<f32> = (0..width * height).flat_map(|_| [told.x, told.y]).collect();
            write(&self.motion[parity], bytemuck::cast_slice(&motion), 8);
            self.passes.prepare(
                &self.queue,
                &Fsr3Frame {
                    sizes: (SCENE, OUTPUT),
                    jitter: (
                        jitter,
                        self.frame
                            .checked_sub(1)
                            .map_or(Vec2::ZERO, Self::jitter_of),
                    ),
                    exposure: 1.0,
                    history: self.frame > 0,
                    phases: Self::phases(),
                },
            );
            let mut encoder = self.device.create_command_encoder(&Default::default());
            self.passes.encode(&mut encoder, &self.targets, parity);
            crate::gpu_lock::submit(&self.queue, [encoder.finish()]);
            self.frame += 1;
        }

        /// The upscaled picture's first channel, row by row.
        fn output(&self) -> Vec<f32> {
            let (width, height) = OUTPUT;
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(width * height * 8),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = self.device.create_command_encoder(&Default::default());
            encoder.copy_texture_to_buffer(
                self.upscaled.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * 8),
                        rows_per_image: None,
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            crate::gpu_lock::submit(&self.queue, [encoder.finish()]);
            crate::gpu_lock::map_async(buffer.slice(..), wgpu::MapMode::Read, |_| {});
            self.device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            let bytes = buffer.slice(..).get_mapped_range().unwrap().to_vec();
            let halves: &[u16] = bytemuck::cast_slice(&bytes);
            halves.chunks(4).map(|texel| from_half(texel[0])).collect()
        }
    }

    /// The mean difference between `picture` at time `time` at the output's
    /// pixel centres and `output`, leaving out a border of `border` pixels.
    fn error(output: &[f32], picture: &dyn Fn(Vec2, f32) -> f32, time: f32, border: u32) -> f32 {
        let (width, height) = OUTPUT;
        let mut sum = 0.0;
        let mut count = 0.0;
        for y in border..height - border {
            for x in border..width - border {
                let place =
                    (Vec2::new(x as f32, y as f32) + 0.5) / Vec2::new(width as f32, height as f32);
                sum += (output[(y * width + x) as usize] - picture(place, time)).abs();
                count += 1.0;
            }
        }
        sum / count
    }

    #[test]
    fn fsr3_upscales_in_taas_place_only_when_chosen() {
        use crate::graphics::{AntiAliasing, Capabilities, GraphicsSettings, Upscaler};
        let at = |upscaler| {
            let settings = GraphicsSettings {
                upscaler: Some(upscaler),
                render_scale: Some(0.5),
                anti_aliasing: Some(AntiAliasing::Taa),
                ..Default::default()
            };
            crate::renderer::temporal::TemporalUse::of(
                &settings.effective(&Capabilities::default()),
                false,
            )
        };
        let fsr3 = at(Upscaler::Fsr3);
        assert!(fsr3.taa && fsr3.upscale && fsr3.fsr3);
        let temporal = at(Upscaler::Temporal);
        assert!(temporal.upscale && !temporal.fsr3);
        assert!(!at(Upscaler::Fsr1).fsr3);
    }

    #[test]
    fn a_flat_colour_comes_through_fsr3_unchanged() {
        let Some(mut harness) = Harness::new() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let grey = |_: Vec2, _: f32| 0.5;
        for _ in 0..12 {
            harness.frame(&grey, Vec2::ZERO);
        }
        let output = harness.output();
        let worst = output
            .iter()
            .map(|value| (value - 0.5).abs())
            .fold(0.0, f32::max);
        assert!(worst < 0.01, "off by up to {worst}");
    }

    /// Stripes finer than the scene's pixels (3 output pixels apart, 1.5
    /// of the scene's), which only gathering the jittered frames brings
    /// back.
    fn stripes(place: Vec2, _: f32) -> f32 {
        0.5 + 0.35 * (std::f32::consts::TAU * place.x * OUTPUT.0 as f32 / 3.0).sin()
            + 0.1 * (std::f32::consts::TAU * place.y * OUTPUT.1 as f32 / 7.0).sin()
    }

    /// The error of a plain bilinear stretch of one frame of `picture`.
    fn stretched_error(picture: &dyn Fn(Vec2, f32) -> f32) -> f32 {
        let (width, height) = SCENE;
        let at = |x: i32, y: i32| {
            let (x, y) = (x.clamp(0, width as i32 - 1), y.clamp(0, height as i32 - 1));
            picture(
                (Vec2::new(x as f32, y as f32) + 0.5) / Vec2::new(width as f32, height as f32),
                0.0,
            )
        };
        let mut output = Vec::new();
        for y in 0..OUTPUT.1 {
            for x in 0..OUTPUT.0 {
                let place = (Vec2::new(x as f32, y as f32) + 0.5) * 0.5 - 0.5;
                let (base, f) = (place.floor(), place - place.floor());
                let (bx, by) = (base.x as i32, base.y as i32);
                let top = at(bx, by) * (1.0 - f.x) + at(bx + 1, by) * f.x;
                let bottom = at(bx, by + 1) * (1.0 - f.x) + at(bx + 1, by + 1) * f.x;
                output.push(top * (1.0 - f.y) + bottom * f.y);
            }
        }
        error(&output, picture, 0.0, 4)
    }

    #[test]
    fn fsr3_brings_back_detail_finer_than_the_scenes_pixels() {
        let Some(mut harness) = Harness::new() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let mut errors = Vec::new();
        for frame in 0..192 {
            harness.frame(&stripes, Vec2::ZERO);
            if frame % 32 == 31 {
                errors.push(error(&harness.output(), &stripes, 0.0, 4));
            }
        }
        let stretched = stretched_error(&stripes);
        eprintln!("FSR 3 error every 32 frames: {errors:?}; one frame stretched: {stretched}");
        let settled = *errors.last().unwrap();
        assert!(settled < stretched * 0.5, "{settled} against {stretched}");
    }

    /// How far the bars slide each frame: a scene pixel.
    const SLIDE: f32 = 1.0 / SCENE.0 as f32;

    /// Light and dark bars 8 scene pixels apart, sliding right a scene
    /// pixel a frame.
    fn sliding(place: Vec2, time: f32) -> f32 {
        let x = (place.x - time * SLIDE) * SCENE.0 as f32 / 8.0;
        if x.rem_euclid(1.0) < 0.5 { 0.8 } else { 0.2 }
    }

    #[test]
    fn fsr3_follows_the_motion_vectors() {
        // The engine's motion: this frame's place less last frame's.
        let motion = Vec2::new(SLIDE, 0.0);
        let error_told = |told: Vec2| {
            let mut harness = Harness::new()?;
            for _ in 0..40 {
                harness.frame(&sliding, told);
            }
            let time = (harness.frame - 1) as f32;
            Some(error(&harness.output(), &sliding, time, 6))
        };
        let Some(followed) = error_told(motion) else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let (still, backwards) = (
            error_told(Vec2::ZERO).unwrap(),
            error_told(-motion).unwrap(),
        );
        eprintln!(
            "moving stripes: told {followed}, told nothing {still}, told backwards {backwards}"
        );
        assert!(
            followed < still * 0.7 && followed < backwards * 0.7,
            "{followed}"
        );
    }
}
