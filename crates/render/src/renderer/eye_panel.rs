//! A headset's screen UI: drawn by itself into a picture of its own, once
//! a frame, and shown in each eye on a flat panel standing in the world
//! (`eye_panel.wgsl`). Drawn in place it would sit at a different depth
//! in each eye.
//!
//! The panel is laid over each eye's finished picture, so it's as bright
//! in the dark as in the sun and nothing in the world's light changes its
//! colors, and it's left out where something within reach is in front of
//! it: the wearer's hands pass before it, and a wall across the room
//! doesn't cut it in two.

use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};

use crate::draw_list::UiDrawItem;

use super::types::ScenePipeline;

/// Where a headset's frame shows its screen UI
/// ([`crate::Renderer::render_eyes`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyePanel {
    /// The panel's middle in the world.
    pub centre: Vec3,
    /// How it's turned: its right is +X, its up +Y, and it's read from
    /// its +Z side.
    pub orientation: Quat,
    /// Its width and height in the world's units.
    pub size: [f32; 2],
    /// The size in pixels the list's UI is laid out for: its top left is
    /// the panel's.
    pub pixels: (u32, u32),
    /// A pointer's dot, in those pixels from the top left.
    pub pointer: Option<[f32; 2]>,
    /// Something in front of the panel hides it when it's nearer the eye
    /// than this, in units: a hand does, a far wall doesn't.
    pub within_reach: f32,
    /// How solid the panel is, 0 to 1.
    pub opacity: f32,
}

impl EyePanel {
    /// Where on the panel a ray from `origin` along `direction` lands, in
    /// the panel's pixels from its top left, and how far along the ray.
    /// `None` when it points away, runs along it or lands off it.
    pub fn hit(&self, origin: Vec3, direction: Vec3) -> Option<([f32; 2], f32)> {
        let normal = self.orientation * Vec3::Z;
        let towards = direction.dot(normal);
        // Read from its +Z side only.
        if !towards.is_finite() || towards > -1e-6 {
            return None;
        }
        let along = (self.centre - origin).dot(normal) / towards;
        if !along.is_finite() || along <= 0.0 {
            return None;
        }
        let at = origin + direction * along - self.centre;
        let across = at.dot(self.orientation * Vec3::X) / self.size[0].max(1e-6) + 0.5;
        let down = 0.5 - at.dot(self.orientation * Vec3::Y) / self.size[1].max(1e-6);
        ((0.0..=1.0).contains(&across) && (0.0..=1.0).contains(&down)).then_some((
            [across * self.pixels.0 as f32, down * self.pixels.1 as f32],
            along,
        ))
    }

    /// A point of the panel in the world, from its pixels.
    pub fn place(&self, pixel: [f32; 2]) -> Vec3 {
        let across = pixel[0] / (self.pixels.0.max(1) as f32) - 0.5;
        let up = 0.5 - pixel[1] / (self.pixels.1.max(1) as f32);
        self.centre + self.orientation * Vec3::new(across * self.size[0], up * self.size[1], 0.0)
    }
}

/// The pointer dot's radius, as a share of the panel's height.
const CURSOR: f32 = 0.011;

/// Must match `Panel` in eye_panel.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct PanelUniform {
    view_proj: [[f32; 4]; 4],
    centre: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    depth: [f32; 4],
    cursor: [f32; 4],
    shape: [f32; 4],
}

/// The UI's own picture and what shows it in the eyes.
pub(super) struct PanelPass {
    /// The picture the UI is drawn into, and its size.
    picture: wgpu::TextureView,
    pixels: (u32, u32),
    /// Kept so tests can read the picture back.
    #[cfg(test)]
    pub(super) texture: wgpu::Texture,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    /// The scene's samples a pixel the layout and pipeline read.
    samples: u32,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
}

fn layout(device: &wgpu::Device, samples: u32) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("eye panel"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: samples > 1,
                },
                count: None,
            },
        ],
    })
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    // The same shader, reading every sample of a multisampled depth.
    let source = include_str!("../eye_panel.wgsl");
    let source = if samples > 1 {
        source
            .replace(
                "var scene_depth: texture_depth_2d;",
                "var scene_depth: texture_depth_multisampled_2d;",
            )
            .replace(
                "const SAMPLES: i32 = 1;",
                &format!("const SAMPLES: i32 = {samples};"),
            )
    } else {
        source.to_owned()
    };
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("eye panel"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("eye panel"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("eye panel"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_panel"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            // Read from its front only.
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_panel"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                // Colors come multiplied by how solid they are.
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::of(device).as_ref(),
    })
}

/// A picture `pixels` in size the UI is drawn into and the panel reads.
fn picture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    pixels: (u32, u32),
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("eye panel"),
        size: wgpu::Extent3d {
            width: pixels.0,
            height: pixels.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

impl PanelPass {
    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        pixels: (u32, u32),
        samples: u32,
    ) -> Self {
        let layout = layout(device, samples);
        let (texture, view) = picture(device, format, pixels);
        #[cfg(not(test))]
        drop(texture);
        Self {
            picture: view,
            pixels,
            #[cfg(test)]
            texture,
            pipeline: pipeline(device, &layout, format, samples),
            layout,
            samples,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("eye panel"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("eye panel"),
                size: size_of::<PanelUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }
}

/// A picture is never smaller than this or larger than the GPU takes.
fn fitted(pixels: (u32, u32), largest: u32) -> (u32, u32) {
    let largest = largest.max(16);
    (pixels.0.clamp(16, largest), pixels.1.clamp(16, largest))
}

impl ScenePipeline {
    /// Draws `ui` by itself into the panel's picture, made or remade for
    /// `panel`'s pixels: once a frame, before the eyes.
    pub(super) fn draw_panel_picture(
        &mut self,
        ui: &[UiDrawItem],
        fonts: &[crate::UiFont],
        panel: &EyePanel,
    ) -> Result<()> {
        let pixels = fitted(panel.pixels, self.capabilities.max_texture_size);
        let samples = self.frame_targets.samples;
        let format = self.color_format;
        match &mut self.eye_panel {
            Some(pass) => {
                if pass.samples != samples {
                    pass.layout = layout(&self.device, samples);
                    pass.pipeline = pipeline(&self.device, &pass.layout, format, samples);
                    pass.samples = samples;
                }
                if pass.pixels != pixels {
                    let (texture, view) = picture(&self.device, format, pixels);
                    #[cfg(test)]
                    {
                        pass.texture = texture;
                    }
                    #[cfg(not(test))]
                    drop(texture);
                    pass.picture = view;
                    pass.pixels = pixels;
                }
            }
            None => {
                self.eye_panel = Some(Box::new(PanelPass::new(
                    &self.device,
                    format,
                    pixels,
                    samples,
                )));
            }
        }
        // The UI's images are loaded as a frame's are, and kept while
        // they're drawn.
        let frame = self.frame;
        for item in ui {
            if let UiDrawItem::Image(image) = item
                && let Some(source) = &image.texture
            {
                self.note_texture(source, frame, true);
            }
        }
        let prep = self.prepare_ui(ui, fonts, pixels)?;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("eye panel"),
            });
        let pass = self.eye_panel.as_ref().expect("made above");
        self.encode_ui(&mut encoder, &pass.picture, &prep, true)?;
        crate::gpu_lock::submit(&self.queue, [encoder.finish()]);
        Ok(())
    }

    /// Records the panel shown this frame, if one is, over the eye's
    /// finished picture `view` (`output` pixels), seen through
    /// `view_proj` from `eye`, which looks along `ahead`. The scene's
    /// depth must have been kept ([`ScenePipeline::keeps_depth`]).
    pub(super) fn encode_eye_panel(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        output: (u32, u32),
        view_proj: Mat4,
        (eye, ahead): (Vec3, Vec3),
    ) {
        let Some(panel) = self.eye_panel_shown else {
            return;
        };
        // Made for the scene's samples a pixel when its picture was
        // drawn; a frame that changes them between the two goes without.
        let Some(pass) = self
            .eye_panel
            .as_ref()
            .filter(|pass| pass.samples == self.frame_targets.samples)
        else {
            return;
        };
        // The depth of a point straight ahead at the end of reach: what
        // is further never hides the panel.
        let reach = view_proj * (eye + ahead.normalize_or_zero() * panel.within_reach).extend(1.0);
        // (Reversed depth: past it is less; with no such point, the near
        // plane's 1, so nothing hides the panel.)
        let reach = if reach.w > 1e-6 {
            reach.z / reach.w
        } else {
            1.0
        };
        let scene = self.frame_targets.size;
        let half = Vec3::new(panel.size[0] * 0.5, panel.size[1] * 0.5, 0.0);
        let pixels = (panel.pixels.0.max(1) as f32, panel.pixels.1.max(1) as f32);
        let cursor = panel
            .pointer
            .map_or([0.0; 4], |[x, y]| [x / pixels.0, y / pixels.1, CURSOR, 1.0]);
        let uniform = PanelUniform {
            view_proj: view_proj.to_cols_array_2d(),
            centre: panel.centre.extend(1.0).to_array(),
            right: (panel.orientation * Vec3::X * half.x)
                .extend(0.0)
                .to_array(),
            up: (panel.orientation * Vec3::Y * half.y)
                .extend(0.0)
                .to_array(),
            depth: [
                scene.0 as f32 / output.0.max(1) as f32,
                scene.1 as f32 / output.1.max(1) as f32,
                reach,
                0.0,
            ],
            cursor,
            shape: [
                panel.size[0] / panel.size[1].max(1e-6),
                panel.opacity.clamp(0.0, 1.0),
                0.0,
                0.0,
            ],
        };
        self.queue
            .write_buffer(&pass.uniform, 0, bytemuck::bytes_of(&uniform));
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("eye panel"),
            layout: &pass.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: pass.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&pass.picture),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&pass.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.frame_targets.depth_view),
                },
            ],
        });
        let mut drawing = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("eye panel"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            ..Default::default()
        });
        drawing.set_pipeline(&pass.pipeline);
        drawing.set_bind_group(0, &group, &[]);
        drawing.draw(0..4, 0..1);
    }

    /// Whether the scene pass's depth is read after it: by a headset's
    /// panel, which hands pass in front of.
    pub(super) fn keeps_depth(&self) -> bool {
        self.eye_panel_shown.is_some()
    }
}
