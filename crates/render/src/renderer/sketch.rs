//! The Sketch debug view's ink: an architect's hand sketch of the scene
//! ([`DebugView::Sketch`](super::DebugView::Sketch)). The view draws every
//! item as white clay (`fs_debug` in debug_views.wgsl, shaded by a soft
//! light from over the camera's shoulder and the frame's ambient
//! occlusion) over plain paper, then three full-screen passes here
//! (`sketch.wgsl`) ink its lines: `fs_lines` finds outlines and creases in
//! a depth and normal capture of the same batches (the capture's targets,
//! `capture.rs`, drawn with the faces' own normals rather than their
//! normal maps), one pixel wide, into a mask, `fs_specks` drops the bits
//! of line that run on only a few pixels, and `fs_ink` draws the rest as
//! pen lines that run a few pixels past their ends.
//!
//! Like every debug view, nothing here exists unless the view is shown:
//! it's made when first drawn and dropped with the debug views.

use bytemuck::{Pod, Zeroable};

/// The line mask's format: how strongly each pixel is on a line.
const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// The ink's color, sRGB: a soft graphite.
const INK: [f32; 3] = [0.13, 0.13, 0.15];
/// How dark the ink is drawn at most.
const INK_STRENGTH: f32 = 0.95;
/// The paper's color, sRGB: the view's background.
pub(super) const PAPER: [f32; 3] = [0.965, 0.96, 0.945];

/// What the two passes read. Must match `Sketch` in sketch.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub(super) struct SketchUniform {
    /// The lines' half width in pixels, how many steps they run past their
    /// ends, how many steps a line must run straight to be carried on, and
    /// a step's length in pixels.
    settings: [f32; 4],
    /// The ink's linear color and strength.
    ink: [f32; 4],
}

/// How the lines are drawn at an output `height` pixels tall: sized for
/// 1080 lines (about a pixel and a half wide, running seven pixels past their
/// ends), and as much bigger on a bigger picture, so a 4K still looks like
/// the same sketch. Never thinner than at 1080.
pub(super) fn sketch_uniform(height: u32) -> SketchUniform {
    let scale = (height as f32 / 1080.0).max(1.0);
    let ink = srgb_to_linear(INK);
    SketchUniform {
        settings: [0.85 * scale, 7.0, 10.0, scale],
        ink: [ink[0], ink[1], ink[2], INK_STRENGTH],
    }
}

/// `color` (sRGB, 0 to 1) in linear light.
pub(super) fn srgb_to_linear(color: [f32; 3]) -> [f32; 3] {
    color.map(|channel| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// The three passes and the masks between them, at one output size.
pub(super) struct SketchPass {
    capture_layout: wgpu::BindGroupLayout,
    mask_layout: wgpu::BindGroupLayout,
    lines: wgpu::RenderPipeline,
    specks: wgpu::RenderPipeline,
    ink: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    /// The masks at the output's size, the capture's binding (group 0) and
    /// the masks' (group 1), remade with the capture's targets.
    targets: Option<SketchTargets>,
}

struct SketchTargets {
    size: (u32, u32),
    /// The lines pass's mask, and the same without its specks.
    lines: Mask,
    kept: Mask,
    capture_group: wgpu::BindGroup,
}

/// One line mask and its binding (group 1) for the pass that reads it.
struct Mask {
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

fn texture_entry(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl SketchPass {
    pub(super) fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let capture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sketch capture"),
            entries: &[
                texture_entry(0, false),
                texture_entry(1, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(size_of::<SketchUniform>() as u64),
                    },
                    count: None,
                },
            ],
        });
        let mask_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sketch mask"),
            entries: &[
                texture_entry(0, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("../sketch.wgsl"));
        let pipeline = |entry: &str, groups: &[Option<&wgpu::BindGroupLayout>], format, blend| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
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
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            })
        };
        Self {
            // The lines pass draws into the mask, so it doesn't bind it.
            lines: pipeline("fs_lines", &[Some(&capture_layout)], MASK_FORMAT, None),
            specks: pipeline(
                "fs_specks",
                &[Some(&capture_layout), Some(&mask_layout)],
                MASK_FORMAT,
                None,
            ),
            ink: pipeline(
                "fs_ink",
                &[Some(&capture_layout), Some(&mask_layout)],
                color_format,
                Some(wgpu::BlendState::ALPHA_BLENDING),
            ),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("sketch mask"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sketch"),
                size: size_of::<SketchUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            capture_layout,
            mask_layout,
            targets: None,
        }
    }

    /// Inks `target` (the clay picture, at the capture's size) from the
    /// capture's depth and normals.
    pub(super) fn draw(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        capture: &super::capture::CaptureTargets,
    ) {
        let size = capture.size;
        if self.targets.as_ref().map(|targets| targets.size) != Some(size) {
            self.targets = Some(self.targets_for(device, capture));
        }
        let Some(targets) = &self.targets else {
            return;
        };
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&sketch_uniform(size.1)),
        );
        let into_mask = |view| {
            [Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })]
        };
        let mut lines = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sketch lines"),
            color_attachments: &into_mask(&targets.lines.view),
            ..Default::default()
        });
        lines.set_pipeline(&self.lines);
        lines.set_bind_group(0, &targets.capture_group, &[]);
        lines.draw(0..3, 0..1);
        drop(lines);
        let mut specks = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sketch specks"),
            color_attachments: &into_mask(&targets.kept.view),
            ..Default::default()
        });
        specks.set_pipeline(&self.specks);
        specks.set_bind_group(0, &targets.capture_group, &[]);
        specks.set_bind_group(1, &targets.lines.group, &[]);
        specks.draw(0..3, 0..1);
        drop(specks);
        let mut ink = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sketch ink"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        ink.set_pipeline(&self.ink);
        ink.set_bind_group(0, &targets.capture_group, &[]);
        ink.set_bind_group(1, &targets.kept.group, &[]);
        ink.draw(0..3, 0..1);
    }

    /// The masks and all bindings for `capture`'s targets.
    fn targets_for(
        &self,
        device: &wgpu::Device,
        capture: &super::capture::CaptureTargets,
    ) -> SketchTargets {
        let size = capture.size;
        let capture_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sketch capture"),
            layout: &self.capture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&capture.depth),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&capture.normal),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.uniform.as_entire_binding(),
                },
            ],
        });
        SketchTargets {
            size,
            lines: self.mask(device, size, "sketch lines"),
            kept: self.mask(device, size, "sketch kept lines"),
            capture_group,
        }
    }

    fn mask(&self, device: &wgpu::Device, size: (u32, u32), label: &str) -> Mask {
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size.0.max(1),
                    height: size.1.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: MASK_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.mask_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        Mask { view, group }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_their_look_on_bigger_pictures_and_never_thin_below_1080() {
        let at = |height| sketch_uniform(height).settings;
        assert_eq!(at(1080), [0.85, 7.0, 10.0, 1.0]);
        assert_eq!(at(540), at(1080));
        // A 4K picture's lines are twice as wide and run twice as far.
        let big = at(2160);
        assert_eq!(big[0], 1.7);
        assert_eq!(big[3], 2.0);
    }

    #[test]
    fn paper_and_ink_are_light_and_dark() {
        let paper = srgb_to_linear(PAPER);
        let ink = srgb_to_linear(INK);
        assert!(paper.iter().all(|&channel| channel > 0.85), "{paper:?}");
        assert!(ink.iter().all(|&channel| channel < 0.03), "{ink:?}");
    }
}
