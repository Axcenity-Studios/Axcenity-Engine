//! Lens effects (`DrawList::lens`): depth of field, vignette, film grain,
//! chromatic aberration and sharpening.
//!
//! Depth of field is its own pass (`depth_of_field.wgsl`). It blurs the
//! scene by the prepass's depth into a target that TAA (or without it,
//! bloom and the composite pass) then reads in the scene's place, and that
//! target exists only while it's drawn. With auto focus, a one-thread
//! compute pass first eases the focus toward what's in the middle of the
//! view (`auto_focus.wgsl`), kept on the GPU from frame to frame. The
//! other four are worked out in the composite pass (`post.wgsl`) from
//! [`PostUniform`]'s lens values, so they need no target, and while they're
//! off the shader skips them.

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};

use crate::draw_list::{DrawList, LensEffects};
use crate::graphics::{DepthOfFieldQuality, EffectiveGraphics};

use super::lighting::list_matrices;
use super::post::fullscreen_pass;
use super::{HDR_FORMAT, PostUniform};

/// Depth of field's widest blur, as a share of the scene's height (15
/// pixels across at 1080).
pub(super) const MAX_BLUR: f32 = 1.0 / 72.0;

/// What the depth of field pass reads. Must match `DepthOfField` in
/// depth_of_field.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct DepthOfFieldUniform {
    /// Turns clip space back to view space.
    inv_projection: [[f32; 4]; 4],
    /// Focus distance and in-focus radius in units, then near and far
    /// intensity.
    focus: [f32; 4],
    /// The widest blur in the scene's pixels, samples per pixel, the
    /// aperture's blade count (0 round) and their turn in radians.
    settings: [f32; 4],
    /// x: how far the sampling pattern's per-pixel turn moves this frame
    /// (the frame's index of 64 while TAA, which comes after, averages it;
    /// otherwise 0, so a still picture stays still). y: a physical lens's
    /// blur radius in pixels per `|d − s| / d` (0 uses the in-focus range).
    noise: [f32; 4],
}

/// How long auto focus takes to go most of the way (63%) to a new
/// distance, in seconds: a quick pull, as a camera's focus motor makes.
pub(super) const AUTO_FOCUS_SECONDS: f32 = 0.15;

/// The nearest auto focus focuses, in units: a camera's closest focus.
const AUTO_FOCUS_NEAREST: f32 = 0.3;

/// This frame's share of the way to auto focus's new distance, `elapsed`
/// seconds after the last: 1 - e^(-elapsed / AUTO_FOCUS_SECONDS), so the
/// pull takes as long at any frame rate. A first frame (`None`) snaps.
pub(super) fn auto_focus_share(elapsed: Option<f32>) -> f32 {
    match elapsed {
        Some(seconds) if seconds.is_finite() => {
            1.0 - (-seconds.clamp(0.0, 1.0) / AUTO_FOCUS_SECONDS).exp()
        }
        _ => 1.0,
    }
}

/// The blade count depth of field's shader draws with: 0 (round) below
/// 3, at most 12, past which a polygon is as good as round.
pub(super) fn aperture_blades(blades: u32) -> u32 {
    if blades < 3 { 0 } else { blades.min(12) }
}

/// The depth of field pass's pipeline and uniform, which don't depend on
/// the scene's size, and auto focus's pass and the focus it keeps.
pub(super) struct DepthOfFieldPass {
    pub(super) layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    /// Where auto focus settled (`AutoFocus` in auto_focus.wgsl): the
    /// focus distance, then 1 once it's set. Its distance is copied into
    /// the uniform's focus distance before depth of field is drawn.
    focus: wgpu::Buffer,
    focus_layout: wgpu::BindGroupLayout,
    focus_pipeline: wgpu::ComputePipeline,
    /// Whether this frame focuses by itself, and the draw list's time the
    /// last frame that did was drawn at (`None` until one is, and again
    /// after a frame that doesn't, so it starts by snapping).
    auto: Mutex<(bool, Option<f32>)>,
}

/// The blurred scene, at the scene's size, while depth of field is drawn,
/// and the passes' bindings of what they read.
pub(super) struct DepthOfFieldTarget {
    pub(super) view: wgpu::TextureView,
    group: wgpu::BindGroup,
    focus_group: wgpu::BindGroup,
    /// A clone of [`super::TargetsAlive::depth_of_field`].
    pub(super) _alive: Arc<()>,
}

impl DepthOfFieldPass {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("depth of field"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: fragment,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fragment,
                    ty: wgpu::BindingType::Texture {
                        // Read pixel by pixel, never filtered.
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fragment,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("depth of field"),
            size: size_of::<DepthOfFieldUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let focus = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("auto focus"),
            size: 16,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let compute = wgpu::ShaderStages::COMPUTE;
        let focus_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("auto focus"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: compute,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: compute,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: compute,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let focus_shader = device.create_shader_module(wgpu::include_wgsl!("../auto_focus.wgsl"));
        let focus_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("auto focus"),
                bind_group_layouts: &[Some(&focus_layout)],
                immediate_size: 0,
            });
        let focus_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("auto focus"),
            layout: Some(&focus_pipeline_layout),
            module: &focus_shader,
            entry_point: Some("cs_auto_focus"),
            compilation_options: Default::default(),
            cache: crate::pipeline_cache::of(device).as_ref(),
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("../depth_of_field.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("depth of field"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("depth of field"),
            layout: Some(&pipeline_layout),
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
                entry_point: Some("fs_depth_of_field"),
                compilation_options: Default::default(),
                targets: &[Some(HDR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        });
        Self {
            layout,
            pipeline,
            uniform,
            focus,
            focus_layout,
            focus_pipeline,
            auto: Mutex::new((false, None)),
        }
    }

    /// Writes what this frame's pass reads: `list`'s depth of field, seen as
    /// its camera at `aspect` sees it, over a scene `height` pixels tall.
    pub(super) fn prepare(
        &self,
        queue: &wgpu::Queue,
        list: &DrawList,
        aspect: f32,
        height: u32,
        quality: DepthOfFieldQuality,
        turn: f32,
    ) {
        let mut auto = self
            .auto
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(blur) = &list.lens.depth_of_field else {
            *auto = (false, None);
            return;
        };
        // Auto focus eases by the time since the last frame that focused,
        // and snaps on its first (or when the clock went back).
        let share = if blur.auto_focus {
            let elapsed = auto
                .1
                .replace(list.time)
                .map(|before| list.time - before)
                .filter(|elapsed| *elapsed >= 0.0);
            auto_focus_share(elapsed)
        } else {
            auto.1 = None;
            1.0
        };
        auto.0 = blur.auto_focus;
        drop(auto);
        let (_, projection) = list_matrices(list, aspect);
        let number = |value: f32| if value.is_finite() { value } else { 0.0 };
        let mut uniform = DepthOfFieldUniform {
            inv_projection: projection.inverse().to_cols_array_2d(),
            focus: [
                number(blur.focus_distance).max(0.0),
                number(blur.in_focus_radius).max(0.0),
                number(blur.near_intensity).clamp(0.0, 1.0),
                number(blur.far_intensity).clamp(0.0, 1.0),
            ],
            settings: [
                height as f32 * MAX_BLUR,
                quality.samples() as f32,
                aperture_blades(blur.blades) as f32,
                number(blur.blade_rotation).to_radians(),
            ],
            // A physical lens's blur radius in pixels per |d − s| / d.
            noise: [
                turn,
                blur.lens
                    .map_or(0.0, |k| number(k).max(0.0) * height as f32 / 2.0),
                0.0,
                0.0,
            ],
        };
        // For auto focus (auto_focus.wgsl): this frame's share of the way to
        // its new distance (1 snaps to it), and the nearest it focuses.
        uniform.noise[2] = share;
        uniform.noise[3] = AUTO_FOCUS_NEAREST;
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    /// Blurs the scene into `target`, after auto focus finds its distance
    /// if it's on.
    pub(super) fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &DepthOfFieldTarget) {
        let auto = self.auto.lock().is_ok_and(|auto| auto.0);
        if auto {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("auto focus"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.focus_pipeline);
            pass.set_bind_group(0, &target.focus_group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
            drop(pass);
            // The settled distance becomes the focus distance (`focus.x`,
            // the uniform's first number after its matrix).
            let focus_at = std::mem::offset_of!(DepthOfFieldUniform, focus) as u64;
            encoder.copy_buffer_to_buffer(&self.focus, 0, &self.uniform, focus_at, 4);
        }
        fullscreen_pass(
            encoder,
            "depth of field",
            &target.view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &self.pipeline,
            &[&target.group],
        );
    }
}

impl DepthOfFieldTarget {
    /// Blurs `scene` by `depth` (the prepass's) into `view`, holding a clone
    /// of `alive`.
    pub(super) fn new(
        device: &wgpu::Device,
        pass: &DepthOfFieldPass,
        (scene, depth): (&wgpu::TextureView, &wgpu::TextureView),
        view: wgpu::TextureView,
        alive: &Arc<()>,
    ) -> Self {
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("depth of field"),
            layout: &pass.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(scene),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: pass.uniform.as_entire_binding(),
                },
            ],
        });
        let focus_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("auto focus"),
            layout: &pass.focus_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: pass.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: pass.focus.as_entire_binding(),
                },
            ],
        });
        Self {
            view,
            group,
            focus_group,
            _alive: alive.clone(),
        }
    }
}

/// Whether `lens` has depth of field that blurs anything.
pub(super) fn wants_depth_of_field(lens: &LensEffects) -> bool {
    lens.depth_of_field.is_some_and(|blur| {
        let blurs = |intensity: f32| intensity.is_finite() && intensity > 0.0;
        blurs(blur.near_intensity) || blurs(blur.far_intensity)
    })
}

/// Fills in `uniform`'s lens values: `lens`'s vignette, film grain,
/// chromatic aberration, sharpening and lens flare, each only if `graphics` allows it,
/// for an output `height` pixels tall at `aspect`, on frame `frame` (the
/// grain moves each frame).
pub(super) fn add_lens(
    uniform: &mut PostUniform,
    lens: &LensEffects,
    graphics: &EffectiveGraphics,
    (aspect, height): (f32, u32),
    frame: u64,
) {
    let amount = |value: f32| {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let aberration = lens
        .chromatic_aberration
        .filter(|_| graphics.chromatic_aberration)
        .map_or(0.0, |intensity| {
            // 1 parts red and blue by 1% of the width at the side edges,
            // where the screen's coordinates are half a width from the middle.
            if intensity.is_finite() {
                intensity.max(0.0) * 0.02
            } else {
                0.0
            }
        });
    let sharpen = lens
        .sharpen
        .filter(|_| graphics.sharpen)
        .map_or(0.0, amount);
    let grain = lens.film_grain.filter(|_| graphics.film_grain);
    let (grain_intensity, grain_size) = grain.map_or((0.0, 1.0), |grain| {
        let size = if grain.size.is_finite() {
            grain.size.max(0.0)
        } else {
            1.0
        };
        (
            amount(grain.intensity),
            (size * height as f32 / 1080.0).max(1.0),
        )
    });
    uniform.lens = [aberration, sharpen, grain_intensity, grain_size];
    let vignette = lens.vignette.filter(|_| graphics.vignette);
    let (intensity, size, color) = vignette.map_or((0.0, 0.0, [0.0; 3]), |vignette| {
        (
            amount(vignette.intensity),
            amount(vignette.size).min(0.99),
            vignette.color.map(amount),
        )
    });
    // The grain's pattern changes each frame, without growing too big for
    // an f32 to hold exactly.
    let seed = (frame % 4096) as f32;
    uniform.vignette = [intensity, size, aspect, seed];
    uniform.vignette_color = [color[0], color[1], color[2], 0.0];
    // The flare is drawn from the bloom, which the composite pass reads
    // only while bloom is on (post.wgsl's `lens_flare`).
    let flare = lens.lens_flare.filter(|_| graphics.lens_flare);
    let (ghosts, dirt) = flare.map_or((0.0, 0.0), |flare| {
        (amount(flare.intensity), amount(flare.dirt))
    });
    uniform.flare = [ghosts, dirt, 0.0, 0.0];
}

/// How far out from straight ahead a headset's comfort vignette starts
/// when it's closed in the most, as a share of the way to a corner.
const SHADE_CLOSED: f32 = 0.32;
/// How wide the vignette's soft edge is, in the same terms.
const SHADE_EDGE: f32 = 0.22;

/// Shades a headset eye's picture (`uniform` after [`add_lens`], which
/// leaves a headset no vignette of its own): `shade`'s comfort vignette,
/// black closing in round straight ahead, which is `ahead` from the
/// picture's middle, and its fade to black.
pub(super) fn add_shade(
    uniform: &mut PostUniform,
    shade: crate::EyeShade,
    ahead: [f32; 2],
    aspect: f32,
) {
    let amount = |value: f32| {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let (closed, fade) = (amount(shade.vignette), amount(shade.fade));
    let mut whole = 0.0;
    if closed > 0.0 {
        // Open, the vignette starts past the corners; closed, well inside.
        let start = 1.0 + SHADE_EDGE - closed * (1.0 + SHADE_EDGE - SHADE_CLOSED);
        whole = start + SHADE_EDGE;
        uniform.vignette = [1.0, start, aspect, uniform.vignette[3]];
        uniform.vignette_color = [0.0; 4];
    }
    uniform.eye = [ahead[0], ahead[1], fade, whole];
}
