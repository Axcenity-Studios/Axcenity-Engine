//! The editor's debug views: the scene drawn unlit, as a wireframe, as its
//! normals, base color, metalness, roughness or ambient occlusion, as
//! overdraw, colored by level of detail, or as an architect's sketch
//! ([`TextureRenderer::set_debug_view`](super::TextureRenderer::set_debug_view)).
//! Only the `debug-views` feature builds this, which the editor turns on
//! (and the player, for its console's `wireframe`), and nothing here
//! exists while the lit view is shown.
//!
//! A debug view is drawn after the frame's own passes, over the finished
//! picture and under the UI, at the output's size, with a depth target of
//! its own. Every batch the scene drew is drawn again by `vs_debug` and
//! `fs_debug` (debug_views.wgsl), which read the mesh's corners from its
//! buffers rather than through a vertex layout, so the wireframe knows
//! each triangle's corners. Terrain chunks show their shape (wireframe,
//! normals, overdraw), with the plain white material in their layers'
//! place, and materials' own surface shaders are left out: their maps and
//! values are shown as the standard material reads them.

use std::collections::BTreeMap;

use bytemuck::{Pod, Zeroable};
use glam::Mat4;

use super::capture;
use super::gpu::{INSTANCE_ATTRIBUTES, shader_module};
use super::{Batch, DEPTH_FORMAT, Draw, InstanceRaw, MeshKey, ScenePipeline, terrain};

/// What the editor's viewport can show in place of the lit scene. The
/// order matches `DEBUG_*` in debug_views.wgsl.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DebugView {
    /// Each surface's color and glow, with no light or shadow.
    Unlit,
    /// Each triangle's edges, over its surface dimmed.
    Wireframe,
    /// The way each surface faces in the world, normal maps included: x,
    /// y and z as red, green and blue, from -1 (0) to 1 (255).
    Normals,
    /// Each surface's base color, its color map included, unlit.
    BaseColor,
    /// Metalness as grey, from 0 (black) to 1 (white).
    Metalness,
    /// Roughness as grey, from 0 (black) to 1 (white).
    Roughness,
    /// How much surrounding light reaches each surface, from its occlusion
    /// map and screen-space ambient occlusion: white is wholly open.
    AmbientOcclusion,
    /// How many surfaces are drawn over each pixel, hidden ones included:
    /// brighter the more.
    Overdraw,
    /// Each item's level of detail: green for its own mesh, then yellow,
    /// orange and red for its simpler copies. Grey has none.
    LodLevels,
    /// What the camera's rays hit in hardware ray tracing's scene: each
    /// item a color of its own, dimmer the farther away, and only items
    /// within the ray tracing distance. Needs a GPU with ray queries.
    RayHits,
    /// A reference picture made by path tracing: rays bouncing through
    /// hardware ray tracing's scene, one more path a pixel each frame,
    /// averaged while nothing changes (`renderer/path_tracer.rs`). Needs a
    /// GPU with ray queries.
    PathTraced,
    /// The light reaching each surface before its own color takes any
    /// (`surface_irradiance` in lighting.wgsl: sun, lamps, sky, probes and
    /// screen-space GI, with their shadows), in lux on a log scale, colored
    /// by the shared heat ramp ([`Illuminance`]).
    Illuminance,
    /// An architect's hand sketch: every surface white clay on paper, softly
    /// shaded and darkened in corners by ambient occlusion, with pen lines
    /// along its outlines and creases that run a few pixels past their
    /// ends (`renderer/sketch.rs`).
    Sketch,
}

impl DebugView {
    /// Every view, in menu order.
    pub const ALL: [DebugView; 13] = [
        DebugView::Sketch,
        DebugView::Unlit,
        DebugView::Wireframe,
        DebugView::Normals,
        DebugView::BaseColor,
        DebugView::Metalness,
        DebugView::Roughness,
        DebugView::AmbientOcclusion,
        DebugView::Illuminance,
        DebugView::Overdraw,
        DebugView::LodLevels,
        DebugView::RayHits,
        DebugView::PathTraced,
    ];
}

/// How the Illuminance view turns light into lux and colors it: the
/// renderer's light units are relative (a sun of 3 overhead), so the host
/// says what one is in lux (`core::photometry` in the engine).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Illuminance {
    /// Lux per unit of the renderer's light.
    pub lux_per_light_unit: f32,
    /// Lux at the ramp's ends, on a log scale.
    pub lowest: f32,
    pub highest: f32,
}

impl Default for Illuminance {
    /// The engine's: a sun of 3 is 100,000 lux, and the ramp runs from 1
    /// lux (a dim street at night) to 100,000 (full sun).
    fn default() -> Self {
        Illuminance {
            lux_per_light_unit: 100_000.0 / 3.0,
            lowest: 1.0,
            highest: 100_000.0,
        }
    }
}

impl Illuminance {
    /// Its ramp's scale, for a legend.
    pub fn scale(self) -> crate::heat_ramp::HeatScale {
        crate::heat_ramp::HeatScale {
            min: self.lowest,
            max: self.highest,
            log: true,
        }
    }
}

/// What `fs_debug` is told about one batch. Must match `Debug` in
/// debug_views.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DebugUniform {
    view_proj: [[f32; 4]; 4],
    /// The view, 1 for 16-bit indices, the batch's level of detail (-1 for
    /// none), then unused.
    settings: [f32; 4],
    /// The scene's size over the output's, then the Illuminance view's
    /// lux at the ramp's ends (log10).
    scale: [f32; 4],
    /// The way the camera looks, for the capture's depth; then unused.
    forward: [f32; 4],
    /// The Sketch view's clay and glass, linear (`SketchStyle`); w unused.
    sketch_clay: [f32; 4],
    sketch_glass: [f32; 4],
}

/// The Sketch view's albedo for a surface `color` (sRGB) where it's fully
/// lit: its clay light is about 0.9 there (`sketch_clay` in
/// debug_views.wgsl).
fn albedo(color: [f32; 3]) -> [f32; 4] {
    let [r, g, b] = super::sketch::srgb_to_linear(color).map(|channel| channel / 0.9);
    [r, g, b, 0.0]
}

/// The scene's shader with the debug views' entry points after it.
const DEBUG_SHADER: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../sway.wgsl"),
    include_str!("../shader.wgsl"),
    include_str!("../aging.wgsl"),
    include_str!("../skin.wgsl"),
    include_str!("../hair.wgsl"),
    include_str!("../cloth.wgsl"),
    include_str!("../surface.wgsl"),
    include_str!("../debug_views.wgsl")
);

/// The debug view shown, and what drawing it needs. Exists only while one is.
pub(super) struct DebugViews {
    pub(super) view: DebugView,
    layout: wgpu::BindGroupLayout,
    /// Depth tested, with back faces culled and (for double-sided
    /// materials) drawn.
    solid: [wgpu::RenderPipeline; 2],
    /// Added up, untested, the same two ways.
    overdraw: [wgpu::RenderPipeline; 2],
    /// One [`DebugUniform`] per batch, `stride` bytes apart.
    uniforms: wgpu::Buffer,
    stride: u64,
    capacity: usize,
    /// At the output's size.
    depth: Option<((u32, u32), wgpu::TextureView)>,
    /// The Ray Hits view's pass, made when first shown.
    ray_hits: Option<super::ray_tracing::RayHitsPass>,
    /// The Path Traced view's passes and sums, while it's shown.
    pub(super) path_tracer: Option<Box<super::path_tracer::PathTracer>>,
    /// How the Illuminance view reads lux.
    pub(super) illuminance: Illuminance,
    /// The capture's pipelines, back faces culled and drawn.
    capture_pipelines: [wgpu::RenderPipeline; 2],
    /// Each instance's capture label (binding 5), `labels_capacity` of them.
    labels: wgpu::Buffer,
    labels_capacity: usize,
    /// The capture's targets, made at the output's size when first asked.
    pub(super) capture: Option<capture::CaptureTargets>,
    /// Whether the next frame draws the capture too.
    pub(super) capture_wanted: bool,
    /// The labelled items' ids of the capture last drawn, until it's read.
    pub(super) captured_ids: Option<Vec<u64>>,
    /// The Sketch view's ink, made when first shown.
    sketch: Option<super::sketch::SketchPass>,
    /// The editor's grid drawn into the Sketch view's picture, made when
    /// first drawn there.
    sketch_grid: Option<wgpu::RenderPipeline>,
}

fn labels_buffer(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("capture labels"),
        size: (count.max(1) * 4) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl ScenePipeline {
    /// Shows `view` in place of the lit scene from the next frame, or the
    /// lit scene again for `None`, which frees everything the debug views use.
    pub(super) fn set_debug_view(&mut self, view: Option<DebugView>) {
        let path_traced = view == Some(DebugView::PathTraced);
        match (view, &mut self.debug_views) {
            (None, _) => self.debug_views = None,
            (Some(view), Some(debug)) => debug.view = view,
            (Some(view), None) => {
                self.debug_views = Some(Box::new(DebugViews::new(
                    &self.device,
                    [
                        &self.frame_layout,
                        &self.material_layout,
                        &self.skinning.layout,
                    ],
                    self.color_format,
                    view,
                )));
            }
        }
        // The Path Traced view reads the frame's bindings, so its pass is
        // made here, and its bindings with the frame's.
        if let Some(debug) = &mut self.debug_views {
            if !path_traced || !self.graphics.ray_queries {
                debug.path_tracer = None;
            } else if debug.path_tracer.is_none() && self.graphics.ray_queries {
                debug.path_tracer = Some(Box::new(super::path_tracer::PathTracer::new(
                    &self.device,
                    &self.frame_entries,
                    self.color_format,
                )));
                self.bind_frame();
            }
        }
    }
}

impl ScenePipeline {
    /// How the Illuminance view reads lux, while a debug view is shown (a
    /// new one starts from [`Illuminance::default`]).
    pub(super) fn set_illuminance(&mut self, illuminance: Illuminance) {
        if let Some(debug) = &mut self.debug_views {
            debug.illuminance = illuminance;
        }
    }
}

impl ScenePipeline {
    /// Makes the Path Traced view's bindings of the frame's, if it's shown
    /// (with the frame's own, in `bind_frame`).
    pub(super) fn bind_path_tracer(&mut self) {
        let Some(layout) = self
            .debug_views
            .as_ref()
            .and_then(|debug| debug.path_tracer.as_ref())
            .map(|tracer| &tracer.frame_layout)
        else {
            return;
        };
        let group = self.frame_subset(layout, &super::path_tracer::FRAME_BINDINGS);
        let Some(tracer) = self
            .debug_views
            .as_mut()
            .and_then(|debug| debug.path_tracer.as_mut())
        else {
            return;
        };
        tracer.frame_group = Some(group);
    }

    /// Paths a pixel the Path Traced view has averaged so far, 0 while it
    /// isn't shown.
    pub(super) fn path_traced_paths(&self) -> u32 {
        self.debug_views
            .as_ref()
            .and_then(|debug| debug.path_tracer.as_ref())
            .map_or(0, |tracer| tracer.paths)
    }
}

impl DebugViews {
    fn new(
        device: &wgpu::Device,
        [frame, material, skin]: [&wgpu::BindGroupLayout; 3],
        color_format: wgpu::TextureFormat,
        view: DebugView,
    ) -> Self {
        let read_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("debug view"),
            entries: &[
                read_entry(2),
                read_entry(3),
                read_entry(5),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(size_of::<DebugUniform>() as u64),
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("debug view"),
            bind_group_layouts: &[Some(frame), Some(material), Some(skin), Some(&layout)],
            immediate_size: 0,
        });
        let shader = shader_module(device, "debug view", DEBUG_SHADER);
        let pipeline = |overdraw: bool, double_sided: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if overdraw {
                    "debug view overdraw"
                } else {
                    "debug view"
                }),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_debug"),
                    compilation_options: Default::default(),
                    // Only the instances: the corners are read by hand.
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<InstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &INSTANCE_ATTRIBUTES,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: (!double_sided).then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(!overdraw),
                    depth_compare: Some(if overdraw {
                        wgpu::CompareFunction::Always
                    } else {
                        super::NEARER
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_debug"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: color_format,
                        blend: Some(if overdraw {
                            wgpu::BlendState {
                                color: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::One,
                                    dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Add,
                                },
                                alpha: wgpu::BlendComponent::REPLACE,
                            }
                        } else {
                            wgpu::BlendState::REPLACE
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            })
        };
        let capture_pipeline = |double_sided: bool| {
            let target = |format| {
                Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("capture"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_capture"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<InstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &INSTANCE_ATTRIBUTES,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: (!double_sided).then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(super::NEARER),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_capture"),
                    compilation_options: Default::default(),
                    targets: &[
                        target(capture::DEPTH_TARGET),
                        target(capture::NORMAL_TARGET),
                        target(capture::LABEL_TARGET),
                    ],
                }),
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            })
        };
        let stride = (size_of::<DebugUniform>() as u64).next_multiple_of(u64::from(
            device.limits().min_uniform_buffer_offset_alignment,
        ));
        let capacity = 64;
        Self {
            view,
            capture_pipelines: [capture_pipeline(false), capture_pipeline(true)],
            labels: labels_buffer(device, 1024),
            labels_capacity: 1024,
            capture: None,
            capture_wanted: false,
            captured_ids: None,
            solid: [pipeline(false, false), pipeline(false, true)],
            overdraw: [pipeline(true, false), pipeline(true, true)],
            uniforms: uniform_buffer(device, stride, capacity),
            layout,
            stride,
            capacity,
            depth: None,
            ray_hits: None,
            path_tracer: None,
            illuminance: Illuminance::default(),
            sketch: None,
            sketch_grid: None,
        }
    }

    /// Draws the view over `target`, which is `scene`'s output: each of
    /// `batches` (the frame's, at `draws`' levels of detail) as the camera
    /// sees it through `view_proj`. `lighting` stands for the frame's light,
    /// for the Path Traced view
    /// ([`lighting_key`](super::path_tracer::lighting_key)).
    pub(super) fn draw(
        &mut self,
        scene: &ScenePipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        (batches, draws, instance_draws): (&[Batch], &[Draw], &[u32]),
        (view_proj, lighting, forward): (Mat4, u64, glam::Vec3),
    ) {
        let device = &scene.device;
        let size = scene.output_size;
        if self.capture_wanted {
            // Each instance's label, by the item it draws.
            let mut ids = Vec::new();
            let labels = capture::labels_of(
                instance_draws
                    .iter()
                    .map(|&draw| draws.get(draw as usize).map_or(0, |draw| draw.item.id)),
                &mut ids,
            );
            if labels.len() > self.labels_capacity {
                self.labels_capacity = labels.len().next_power_of_two();
                self.labels = labels_buffer(device, self.labels_capacity);
            }
            if !labels.is_empty() {
                scene
                    .queue
                    .write_buffer(&self.labels, 0, bytemuck::cast_slice(&labels));
            }
            self.captured_ids = Some(ids);
        }
        if self.view == DebugView::RayHits {
            self.draw_ray_hits(scene, encoder, target, view_proj);
            return;
        }
        if self.view == DebugView::PathTraced {
            self.draw_path_traced(scene, encoder, target, (view_proj, lighting));
            return;
        }
        if self.depth.as_ref().map(|(at, _)| *at) != Some(size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("debug view depth"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.depth = Some((size, texture.create_view(&Default::default())));
        }
        if batches.len() > self.capacity {
            self.capacity = batches.len().next_power_of_two();
            self.uniforms = uniform_buffer(device, self.stride, self.capacity);
        }
        // Each level of detail is its own mesh.
        let levels: BTreeMap<MeshKey, usize> = draws
            .iter()
            .filter_map(|draw| Some((draw.mesh(), draw.level?)))
            .collect();
        let scene_size = scene.frame_targets.size;
        let lux = self.illuminance;
        let scale = [
            scene_size.0 as f32 / size.0.max(1) as f32,
            scene_size.1 as f32 / size.1.max(1) as f32,
            lux.lowest.max(1e-6).log10(),
            lux.highest.max(lux.lowest * 1.001).log10(),
        ];
        let mut bytes = vec![0; batches.len() * self.stride as usize];
        for (batch, slot) in batches
            .iter()
            .zip(bytes.chunks_exact_mut(self.stride as usize))
        {
            let sixteen = scene
                .gpu_mesh(batch.mesh)
                .is_some_and(|mesh| mesh.index_format == wgpu::IndexFormat::Uint16);
            let level = levels.get(&batch.mesh).map_or(-1.0, |&level| level as f32);
            let uniform = DebugUniform {
                view_proj: view_proj.to_cols_array_2d(),
                settings: [
                    self.view as u32 as f32,
                    f32::from(u8::from(sixteen)),
                    level,
                    lux.lux_per_light_unit,
                ],
                scale,
                forward: forward.normalize_or_zero().extend(0.0).to_array(),
                sketch_clay: albedo(scene.sketch_style.clay()),
                sketch_glass: albedo(scene.sketch_style.glass()),
            };
            slot[..size_of::<DebugUniform>()].copy_from_slice(bytemuck::bytes_of(&uniform));
        }
        if !bytes.is_empty() {
            scene.queue.write_buffer(&self.uniforms, 0, &bytes);
        }
        // One binding per mesh, made each frame: a mesh's buffers can be
        // remade between frames, and only the editor draws this.
        let mut groups: BTreeMap<MeshKey, wgpu::BindGroup> = BTreeMap::new();
        for batch in batches {
            let Some(mesh) = scene.gpu_mesh(batch.mesh) else {
                continue;
            };
            groups.entry(batch.mesh).or_insert_with(|| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("debug view mesh"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: mesh.vertices.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: mesh.indices.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: self.labels.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &self.uniforms,
                                offset: 0,
                                size: wgpu::BufferSize::new(size_of::<DebugUniform>() as u64),
                            }),
                        },
                    ],
                })
            });
        }

        let overdraw = self.view == DebugView::Overdraw;
        let sketch = self.view == DebugView::Sketch;
        let background = if overdraw {
            [0.0; 3]
        } else if sketch {
            super::sketch::srgb_to_linear(scene.sketch_style.paper)
        } else {
            [0.02; 3]
        };
        let Some((_, depth)) = &self.depth else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("debug view"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(background[0]),
                        g: f64::from(background[1]),
                        b: f64::from(background[2]),
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(super::DEPTH_CLEAR),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let pipelines = if overdraw {
            &self.overdraw
        } else {
            &self.solid
        };
        draw_batches(&mut pass, scene, (batches, &groups), pipelines, self.stride);
        // The measuring grid is drawn on the clay too in the Sketch view,
        // in the paper's ink (the editor gives its color), under the lines.
        if sketch && scene.grid_shown {
            let grid = self
                .sketch_grid
                .get_or_insert_with(|| scene.grid_pass.pipeline_for(device, scene.color_format));
            scene.grid_pass.draw_with(&mut pass, grid);
        }
        drop(pass);
        if sketch {
            // The ink's lines come from a capture of the same batches.
            self.draw_capture(scene, encoder, batches, &groups);
            if let Some(targets) = &self.capture {
                let ink = self.sketch.get_or_insert_with(|| {
                    super::sketch::SketchPass::new(device, scene.color_format)
                });
                ink.draw(
                    (device, &scene.queue),
                    encoder,
                    target,
                    targets,
                    &scene.sketch_style,
                );
            }
        }
        if self.capture_wanted {
            self.capture_wanted = false;
            if !sketch {
                self.draw_capture(scene, encoder, batches, &groups);
            }
            if let Some(targets) = &self.capture {
                targets.copy_out(encoder);
            }
        }
    }

    /// The capture's pass over the same batches, into its targets (made at
    /// the output's size).
    fn draw_capture(
        &mut self,
        scene: &ScenePipeline,
        encoder: &mut wgpu::CommandEncoder,
        batches: &[Batch],
        groups: &BTreeMap<MeshKey, wgpu::BindGroup>,
    ) {
        let size = scene.output_size;
        if self.capture.as_ref().map(|targets| targets.size) != Some(size) {
            self.capture = Some(capture::CaptureTargets::new(&scene.device, size));
        }
        let Some(targets) = &self.capture else {
            return;
        };
        let attachment = |view| {
            Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("capture"),
            color_attachments: &[
                attachment(&targets.depth),
                attachment(&targets.normal),
                attachment(&targets.label),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth_stencil,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(super::DEPTH_CLEAR),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        draw_batches(
            &mut pass,
            scene,
            (batches, groups),
            &self.capture_pipelines,
            self.stride,
        );
        drop(pass);
    }
}

/// Draws each of `batches` with its mesh's binding in `groups`, by
/// `pipelines` (back faces culled, then drawn), each batch's uniform
/// `stride` bytes after the one before.
fn draw_batches(
    pass: &mut wgpu::RenderPass<'_>,
    scene: &ScenePipeline,
    (batches, groups): (&[Batch], &BTreeMap<MeshKey, wgpu::BindGroup>),
    pipelines: &[wgpu::RenderPipeline; 2],
    stride: u64,
) {
    pass.set_bind_group(0, &scene.frame_bind_group, &[]);
    pass.set_vertex_buffer(0, scene.instance_buffer.slice(..));
    for (index, batch) in batches.iter().enumerate() {
        let (Some(mesh), Some(group)) = (scene.gpu_mesh(batch.mesh), groups.get(&batch.mesh))
        else {
            continue;
        };
        let material = if batch.material.terrain == terrain::TerrainKey::default() {
            scene
                .materials
                .get(&batch.material)
                .and_then(|cached| cached.gpu.as_ref())
                .unwrap_or(&scene.plain_material)
        } else {
            &scene.plain_material
        };
        pass.set_pipeline(&pipelines[usize::from(batch.double_sided)]);
        pass.set_bind_group(1, &material.bind_group, &[]);
        pass.set_bind_group(2, scene.skin_group(mesh), &[]);
        pass.set_bind_group(3, group, &[(index as u64 * stride) as u32]);
        pass.draw(0..mesh.index_count, batch.instances.clone());
    }
}

/// Clears `target` to a plain dark grey: a ray traced view on a GPU without
/// ray queries (the editor says why).
fn plain(encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ray traced view unsupported"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            depth_slice: None,
            view: target,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: 0.02,
                    g: 0.02,
                    b: 0.02,
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
}

impl DebugViews {
    /// The Path Traced view, or a plain dark picture on a GPU without ray
    /// queries.
    fn draw_path_traced(
        &mut self,
        scene: &ScenePipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        (view_proj, lighting): (Mat4, u64),
    ) {
        let (Some(rays), Some(tracer)) = (&scene.ray_scene, &mut self.path_tracer) else {
            plain(encoder, target);
            return;
        };
        let limit = scene.device.limits().max_storage_buffer_binding_size;
        tracer.draw(
            (&scene.device, &scene.queue),
            encoder,
            target,
            (rays, view_proj, scene.output_size, lighting),
            limit,
            |key| scene.gpu_mesh(key),
        );
    }

    /// The Ray Hits view, or a plain dark picture on a GPU without ray
    /// queries (the editor says why).
    fn draw_ray_hits(
        &mut self,
        scene: &ScenePipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        view_proj: Mat4,
    ) {
        let Some(rays) = &scene.ray_scene else {
            plain(encoder, target);
            return;
        };
        let pass = self.ray_hits.get_or_insert_with(|| {
            super::ray_tracing::RayHitsPass::new(&scene.device, scene.color_format)
        });
        pass.draw(
            (&scene.device, &scene.queue),
            encoder,
            target,
            (
                rays,
                view_proj,
                scene.output_size,
                scene.graphics.ray_tracing_distance,
            ),
        );
    }
}

fn uniform_buffer(device: &wgpu::Device, stride: u64, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("debug view batches"),
        size: stride * capacity as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
