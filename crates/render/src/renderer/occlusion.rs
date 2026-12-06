//! The depth and normal prepass and screen-space ambient occlusion
//! (`ssao.wgsl`).
//!
//! While ambient occlusion is on, solid items' depth and view-space normals
//! are drawn first (the prepass, at the scene's size). The occlusion pass
//! reads them at half that size and the blur smooths its result, which the
//! scene pass multiplies into ambient and sky light, taking sky light the
//! way the result's bent normal says the open sky lies. Screen-space outlines
//! (`edges.wgsl`) read the same prepass.
//!
//! Screen-space GI is gathered in the same horizon search: while it's on,
//! the occlusion pass also writes the light bounced off what stands over
//! each pixel, read from last frame's picture, and the blur writes the
//! occlusion and the bounce into two layers of one texture, which the
//! scene reads in the occlusion's place.

use std::sync::Arc;

use crate::draw_list::{DrawList, Edges};
use crate::graphics::AmbientOcclusion;

use super::gpu::{create_pipeline, shader_module, target_bytes};
use super::lighting::{linear_color, list_matrices};
use super::post::fullscreen_pass;
use super::{
    BOUNCE_FORMAT, BOUNCE_PEAK, DEPTH_FORMAT, EdgeUniform, HDR_FORMAT, HORIZON_RADIUS,
    NORMAL_FORMAT, OCCLUSION_FORMAT, OCCLUSION_RADIUS, OcclusionPasses, OcclusionTargets,
    OcclusionUniform, ScreenGiUniform,
};

impl OcclusionPasses {
    /// The prepass pipelines bind the frame, a material and a skin like the
    /// scene pass's (`item_layouts`), so they draw items the same way.
    pub(super) fn new(device: &wgpu::Device, item_layouts: [&wgpu::BindGroupLayout; 3]) -> Self {
        let scene_shader = shader_module(device, "prepass", super::gpu::SCENE_SHADER);
        let prepass = |double_sided| {
            create_pipeline(
                device,
                &scene_shader,
                ("vs_main", "fs_prepass_standard"),
                &item_layouts,
                (NORMAL_FORMAT, 1),
                (false, double_sided),
            )
        };
        // Both passes read the prepass's depth and one other texture by
        // pixel (`textureLoad`), so nothing here is filtered.
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let uniform_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ambient occlusion"),
            entries: &[
                texture(0, wgpu::TextureSampleType::Depth),
                texture(1, wgpu::TextureSampleType::Float { filterable: false }),
                uniform_entry(2),
            ],
        });
        let blur_gi_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ambient occlusion and screen-space GI blur"),
            entries: &[
                texture(0, wgpu::TextureSampleType::Depth),
                texture(1, wgpu::TextureSampleType::Float { filterable: false }),
                uniform_entry(2),
                texture(3, wgpu::TextureSampleType::Float { filterable: false }),
            ],
        });
        // Last frame's picture is read between its pixels.
        let gi_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen-space GI"),
            entries: &[
                texture(0, wgpu::TextureSampleType::Float { filterable: true }),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform_entry(2),
            ],
        });
        let gi_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen-space GI"),
            size: size_of::<ScreenGiUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let gi_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("screen-space GI"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ambient occlusion"),
            size: size_of::<OcclusionUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let edge_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen-space outlines"),
            size: size_of::<EdgeUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("../ssao.wgsl"));
        let pipeline_layout = |layouts: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ambient occlusion"),
                bind_group_layouts: layouts,
                immediate_size: 0,
            })
        };
        // The horizon search reads last frame's picture while it gathers
        // the bounce, so its passes bind that second.
        let occlusion_layout = pipeline_layout(&[Some(&layout), Some(&gi_layout)]);
        let blur_layout = pipeline_layout(&[Some(&layout)]);
        let blur_gi_pipeline_layout = pipeline_layout(&[Some(&blur_gi_layout)]);
        let fullscreen = |label, layout: &wgpu::PipelineLayout, entry, formats: &[_]| {
            let targets: Vec<_> = formats
                .iter()
                .map(|format: &wgpu::TextureFormat| Some((*format).into()))
                .collect();
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            })
        };
        Self {
            prepass: prepass(false),
            double_sided_prepass: prepass(true),
            occlusion: fullscreen(
                "ambient occlusion",
                &occlusion_layout,
                if super::grounding_off() {
                    "fs_occlusion_classic"
                } else {
                    "fs_occlusion"
                },
                &[OCCLUSION_FORMAT],
            ),
            blur: fullscreen(
                "ambient occlusion blur",
                &blur_layout,
                "fs_blur",
                &[OCCLUSION_FORMAT],
            ),
            occlusion_gi: fullscreen(
                "ambient occlusion and screen-space GI",
                &occlusion_layout,
                "fs_occlusion_gi",
                &[OCCLUSION_FORMAT, BOUNCE_FORMAT],
            ),
            blur_gi: fullscreen(
                "ambient occlusion and screen-space GI blur",
                &blur_gi_pipeline_layout,
                "fs_blur_gi",
                &[BOUNCE_FORMAT, BOUNCE_FORMAT],
            ),
            layout,
            uniform,
            edge_uniform,
            gi_layout,
            gi_uniform,
            gi_sampler,
            blur_gi_layout,
        }
    }

    /// Tests the occlusion of what the prepass drew into `targets`, from
    /// the screen alone, into its raw target.
    /// While screen-space GI is on, also gathers its bounce.
    pub(super) fn draw_raw(&self, encoder: &mut wgpu::CommandEncoder, targets: &OcclusionTargets) {
        let groups = [&targets.occlusion_group, &targets.gi_group];
        let Some(bounce) = &targets.raw_bounce_view else {
            fullscreen_pass(
                encoder,
                "ambient occlusion",
                &targets.raw_view,
                wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                &self.occlusion,
                &groups,
            );
            return;
        };
        occlusion_and_bounce_pass(
            encoder,
            "ambient occlusion and screen-space GI",
            [&targets.raw_view, bounce],
            &self.occlusion_gi,
            &groups,
        );
    }

    /// Blurs the raw occlusion (screen-space, ray traced or both) into
    /// what the scene reads.
    /// With screen-space GI, the bounce too, into the second layer.
    pub(super) fn blur(&self, encoder: &mut wgpu::CommandEncoder, targets: &OcclusionTargets) {
        let [occlusion, rest @ ..] = targets.blurred_layers.as_slice() else {
            return;
        };
        let Some(bounce) = rest.first() else {
            fullscreen_pass(
                encoder,
                "ambient occlusion blur",
                occlusion,
                wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                &self.blur,
                &[&targets.blur_group],
            );
            return;
        };
        occlusion_and_bounce_pass(
            encoder,
            "ambient occlusion and screen-space GI blur",
            [occlusion, bounce],
            &self.blur_gi,
            &[&targets.blur_group],
        );
    }
}

/// Binds `view` at `binding`.
fn texture_entry(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}

/// A full-screen pass of `pipeline` into an occlusion target (cleared to
/// open) and a bounce target (cleared to none).
fn occlusion_and_bounce_pass(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    [occlusion, bounce]: [&wgpu::TextureView; 2],
    pipeline: &wgpu::RenderPipeline,
    bind_groups: &[&wgpu::BindGroup],
) {
    let attachment = |view, color| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(color),
                store: wgpu::StoreOp::Store,
            },
        })
    };
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[
            attachment(occlusion, wgpu::Color::WHITE),
            attachment(bounce, wgpu::Color::TRANSPARENT),
        ],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    for (index, group) in bind_groups.iter().enumerate() {
        pass.set_bind_group(index as u32, *group, &[]);
    }
    pass.draw(0..3, 0..1);
}

impl OcclusionTargets {
    /// The prepass's targets for a scene of `size` pixels and the occlusion
    /// targets at half of it, holding a clone of `alive`. With `gi`,
    /// screen-space GI's too. Its gathering reads last frame's picture,
    /// `previous_scene`.
    pub(super) fn new(
        device: &wgpu::Device,
        passes: &OcclusionPasses,
        ((width, height), gi): ((u32, u32), bool),
        previous_scene: &wgpu::TextureView,
        alive: &Arc<()>,
    ) -> Self {
        let bytes = std::cell::Cell::new(0);
        let layered = |label, (width, height): (u32, u32), layers, format, usage| {
            let (width, height) = (width.max(1), height.max(1));
            bytes.set(bytes.get() + target_bytes((width, height, layers), format, 1));
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | usage,
                view_formats: &[],
            })
        };
        let texture = |label, size, format, usage| layered(label, size, 1, format, usage);
        let view = |label, size, format| {
            texture(label, size, format, wgpu::TextureUsages::empty())
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let half = (width.div_ceil(2), height.div_ceil(2));
        // Copied from only by the occlusion probe (`occlusion_probe.rs`).
        let depth_texture = texture(
            "prepass depth",
            (width, height),
            DEPTH_FORMAT,
            wgpu::TextureUsages::COPY_SRC,
        );
        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let normal_view = view("prepass normals", (width, height), NORMAL_FORMAT);
        let raw_view = view("ambient occlusion", half, OCCLUSION_FORMAT);
        let raw_bounce_view = gi.then(|| view("screen-space GI", half, BOUNCE_FORMAT));
        // The scene reads the blurred occlusion as an array: one layer, or
        // the bounce in a second.
        let (layers, blurred_format) = if gi {
            (2, BOUNCE_FORMAT)
        } else {
            (1, OCCLUSION_FORMAT)
        };
        let blurred = layered(
            "ambient occlusion (blurred)",
            half,
            layers,
            blurred_format,
            wgpu::TextureUsages::empty(),
        );
        let blurred_view = blurred.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let blurred_layers = (0..layers)
            .map(|layer| {
                blurred.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let group = |source: &wgpu::TextureView, uniform: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ambient occlusion"),
                layout: &passes.layout,
                entries: &[
                    texture_entry(0, &depth_view),
                    texture_entry(1, source),
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform.as_entire_binding(),
                    },
                ],
            })
        };
        let blur_group = match &raw_bounce_view {
            Some(bounce) => device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ambient occlusion and screen-space GI blur"),
                layout: &passes.blur_gi_layout,
                entries: &[
                    texture_entry(0, &depth_view),
                    texture_entry(1, &raw_view),
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: passes.uniform.as_entire_binding(),
                    },
                    texture_entry(3, bounce),
                ],
            }),
            None => group(&raw_view, &passes.uniform),
        };
        let gi_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen-space GI"),
            layout: &passes.gi_layout,
            entries: &[
                texture_entry(0, previous_scene),
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&passes.gi_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: passes.gi_uniform.as_entire_binding(),
                },
            ],
        });
        Self {
            occlusion_group: group(&normal_view, &passes.uniform),
            blur_group,
            edge_group: group(&normal_view, &passes.edge_uniform),
            gi_group,
            depth_texture,
            depth_view,
            normal_view,
            raw_view,
            raw_bounce_view,
            blurred_view,
            blurred_layers,
            bytes: bytes.get(),
            _alive: alive.clone(),
        }
    }
}

/// Whether screen-space GI is gathered with `graphics`: on (which needs
/// screen-space ambient occlusion), and the horizon search it rides on
/// isn't turned off for the classic occlusion (`AXCENITY_NO_GROUNDING`).
pub(super) fn gathers_gi(graphics: &crate::graphics::EffectiveGraphics) -> bool {
    graphics.screen_space_gi
        && graphics.ambient_occlusion != AmbientOcclusion::Off
        && !super::grounding_off()
}

/// How many lines across the screen horizon-based occlusion searches per
/// pixel at `quality`, and how many steps along each half of one: 12 depth
/// reads a pixel at Low, 24 at High.
pub(super) fn horizon_search(quality: AmbientOcclusion) -> (u32, u32) {
    match quality {
        AmbientOcclusion::Off => (0, 0),
        AmbientOcclusion::Low => (2, 3),
        AmbientOcclusion::High => (3, 4),
    }
}

/// What the occlusion passes read for drawing `list` at `aspect` with
/// `quality`.
pub(super) fn occlusion_uniform(
    list: &DrawList,
    aspect: f32,
    quality: AmbientOcclusion,
) -> OcclusionUniform {
    let (_, projection) = list_matrices(list, aspect);
    let (lines, steps) = horizon_search(quality);
    let first = if super::grounding_off() {
        quality.samples()
    } else {
        lines
    };
    OcclusionUniform {
        projection: projection.to_cols_array_2d(),
        inv_projection: projection.inverse().to_cols_array_2d(),
        settings: [first as f32, OCCLUSION_RADIUS, HORIZON_RADIUS, steps as f32],
    }
}

/// What screen-space GI's gathering reads for a camera with `view` (world
/// to view space), where last frame was drawn through `previous` (world to
/// its clip space, without TAA's jitter), or `None` with no last frame.
pub(super) fn screen_gi_uniform(view: glam::Mat4, previous: Option<glam::Mat4>) -> ScreenGiUniform {
    let (to_previous, gather) = match previous {
        Some(previous) => (previous * view.inverse(), 1.0),
        None => (glam::Mat4::IDENTITY, 0.0),
    };
    ScreenGiUniform {
        to_previous: to_previous.to_cols_array_2d(),
        settings: [gather, BOUNCE_PEAK, 0.0, 0.0],
    }
}

/// What the screen-space outline pass reads for drawing `edges` over a
/// scene of `size` pixels seen as `list`'s camera at `aspect` sees it.
pub(super) fn edge_uniform(
    list: &DrawList,
    edges: &Edges,
    aspect: f32,
    (_, height): (u32, u32),
) -> EdgeUniform {
    let (_, projection) = list_matrices(list, aspect);
    let thickness = if edges.thickness.is_finite() {
        edges.thickness.max(0.0)
    } else {
        1.0
    };
    EdgeUniform {
        inv_projection: projection.inverse().to_cols_array_2d(),
        color: linear_color(edges.color).extend(0.0).to_array(),
        settings: [thickness * height as f32 / 1080.0, 0.0, 0.0, 0.0],
    }
}

/// The pipeline that draws screen-space outlines into the scene pass, with
/// `samples` per pixel, reading the prepass through `layout`.
pub(super) fn create_edge_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    samples: u32,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("../edges.wgsl"));
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("screen-space outlines"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("screen-space outlines"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        // Over everything drawn so far, leaving the depth alone.
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_edges"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::SrcAlpha,
                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::Zero,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::of(device).as_ref(),
    })
}
