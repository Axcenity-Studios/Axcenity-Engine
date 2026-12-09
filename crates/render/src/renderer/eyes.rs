//! Both eyes of a VR headset (VR play, VR1): each eye's view of a draw
//! list, drawn one after the other by the one scene pipeline, and one eye
//! shown in the desktop window, or copied out for a host whose windows
//! are another device's (the editor).
//!
//! The pictures drawn into are the headset runtime's own (`headset.rs`,
//! feature `openxr`); nothing here knows about OpenXR, so tests draw eyes
//! into plain textures.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3};
use wgpu::util::DeviceExt;

use super::types::{EyeTurn, ScenePipeline};
use crate::{Camera, DrawList, EyePanel, LensEffects, Projection, View};

/// One eye of a headset: where it is and how it's turned in the world, and
/// its picture's edges as angles from straight ahead in radians, as OpenXR
/// gives them (`left` and `down` are usually negative).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeView {
    pub position: Vec3,
    /// Looks down its own -Z with +Y up, as an OpenXR view pose does.
    pub orientation: Quat,
    pub left: f32,
    pub right: f32,
    pub up: f32,
    pub down: f32,
}

impl EyeView {
    /// The camera and view a draw list draws this eye with. The camera's
    /// field of view isn't used (the angles frame the picture), so the
    /// list's own is kept in `fov_y_degrees`.
    pub fn camera(&self, fov_y_degrees: f32) -> (Camera, View) {
        let forward = self.orientation * Vec3::NEG_Z;
        (
            Camera {
                position: self.position,
                look_at: self.position + forward,
                fov_y_degrees,
            },
            View {
                up: Some(self.orientation * Vec3::Y),
                projection: Projection::Angles {
                    left: self.left,
                    right: self.right,
                    up: self.up,
                    down: self.down,
                },
            },
        )
    }
}

impl EyeView {
    /// Where straight ahead is in this eye's picture, from the picture's
    /// middle: x to the right and y down, in pictures. An eye's picture
    /// reaches further to one side than the other, so it isn't the middle.
    pub(super) fn ahead(&self) -> [f32; 2] {
        let side = |near: f32, far: f32| {
            let (near, far) = (near.tan(), far.tan());
            let span = far - near;
            if span.is_finite() && span.abs() > 1e-6 {
                -near / span - 0.5
            } else {
                0.0
            }
        };
        [side(self.left, self.right), side(self.up, self.down)]
    }
}

/// What is laid over both eyes of a headset's frame for the wearer's
/// comfort ([`crate::Renderer::render_eyes`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EyeShade {
    /// How far a black vignette closes in round where each eye looks
    /// straight ahead: 0 none, 1 the most (the middle third stays clear).
    /// Narrowing the view while the world moves past is what keeps
    /// smooth movement comfortable.
    pub vignette: f32,
    /// How far the whole picture is faded to black: 0 not, 1 black.
    pub fade: f32,
}

impl ScenePipeline {
    /// Draws `list` once from each of `eyes` into its target, both
    /// `size`, the size last given to `new` or `resize`. The list's own
    /// camera isn't drawn. Its screen UI is drawn by itself and shown on
    /// `panel` in the world (in place it would sit at a different depth
    /// in each eye); without a panel it's left out, as are the effects of
    /// a camera's lens. `list` is given back as it came.
    pub(super) fn draw_eyes(
        &mut self,
        list: &mut DrawList,
        eyes: &[EyeView; 2],
        shade: EyeShade,
        panel: Option<&EyePanel>,
        targets: [&wgpu::TextureView; 2],
        size: (u32, u32),
    ) -> Result<()> {
        let flat = (list.camera, list.view);
        let ui = std::mem::take(&mut list.ui);
        // A panel with nothing on it isn't there.
        let panel = panel.filter(|panel| !ui.is_empty() && panel.opacity > 0.0);
        let mut drawn = match panel {
            Some(panel) => self.draw_panel_picture(&ui, &list.fonts, panel),
            None => Ok(()),
        };
        self.eye_panel_shown = panel.copied();
        let in_eyes = LensEffects {
            // Shafts of light are in the world, not the lens.
            sun_rays: list.lens.sun_rays,
            ..LensEffects::default()
        };
        let lens = std::mem::replace(&mut list.lens, in_eyes);
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        // What doesn't depend on where an eye is, the shadow maps above
        // all, is drawn for the first and kept for the second (`EyeTurn`).
        let turns = [EyeTurn::First, EyeTurn::Second];
        for ((eye, target), turn) in eyes.iter().zip(targets).zip(turns) {
            if drawn.is_err() {
                break;
            }
            (list.camera, list.view) = eye.camera(flat.0.fov_y_degrees);
            self.eye = turn;
            self.eye_shade = Some((shade, eye.ahead()));
            drawn = self.draw(list, target, aspect, size);
        }
        self.eye = EyeTurn::Whole;
        self.eye_shade = None;
        self.eye_panel_shown = None;
        (list.camera, list.view) = flat;
        list.ui = ui;
        list.lens = lens;
        drawn
    }
}

/// Must match `Fit` in mirror.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Fit {
    scale: [f32; 2],
    offset: [f32; 2],
}

/// The part of a `picture`-shaped picture that covers a `window`-shaped
/// window (each width over height): all of it one way, the middle of it
/// the other.
fn cover(picture: f32, window: f32) -> Fit {
    let scale = if window > picture {
        [1.0, picture / window]
    } else {
        [window / picture, 1.0]
    };
    Fit {
        scale,
        offset: [(1.0 - scale[0]) * 0.5, (1.0 - scale[1]) * 0.5],
    }
}

/// Draws one eye's picture into the desktop window.
pub(super) struct Mirror {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

impl Mirror {
    /// For a window whose surface is `format`.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("headset mirror"),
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
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("headset mirror"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../mirror.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("headset mirror"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("headset mirror"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_mirror"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_mirror"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("headset mirror"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            sampler,
        }
    }

    /// Records `eye` (`eye_size` pixels) drawn over all of `window`
    /// (`window_size` pixels), then hands `eye` back as a colour target,
    /// the state OpenXR wants a swapchain picture released in: sampling
    /// it left it as a texture being read.
    pub(super) fn draw(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        eye: &wgpu::TextureView,
        eye_size: (u32, u32),
        window: &wgpu::TextureView,
        window_size: (u32, u32),
    ) {
        let fit = cover(
            eye_size.0 as f32 / eye_size.1.max(1) as f32,
            window_size.0 as f32 / window_size.1.max(1) as f32,
        );
        let fit = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("headset mirror"),
            contents: bytemuck::bytes_of(&fit),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("headset mirror"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(eye),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: fit.as_entire_binding(),
                },
            ],
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("headset mirror"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: window,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        // A pass that draws nothing, keeping the picture: it ends with
        // the eye as a colour target again.
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("eye picture handed back"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: eye,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    }
}

/// One eye's picture, copied out of the headset's graphics device
/// ([`crate::Renderer::take_eye_copy`]).
#[derive(Clone, Debug, PartialEq)]
pub struct EyePicture {
    /// In pixels.
    pub size: (u32, u32),
    /// RGBA, sRGB encoded, rows from the top.
    pub pixels: Vec<u8>,
}

/// The format a copied eye is drawn in: what [`EyePicture`] holds.
const COPY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// A copy's buffer isn't read yet, can be, or couldn't be mapped.
const WAITING: u8 = 0;
const READY: u8 = 1;
const FAILED: u8 = 2;

/// One eye drawn small and read back, for a host with no window on the
/// headset's device. Nothing here waits for the GPU: a copy asked for is
/// drawn with the next frame and handed over some frames later.
pub(super) struct EyeCopy {
    mirror: Mirror,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: (u32, u32),
    buffer: wgpu::Buffer,
    /// Bytes a row takes in `buffer`: copies want a multiple of 256.
    row_bytes: u32,
    /// A copy is wanted of the next frame drawn.
    asked: bool,
    /// The copy on its way: set by the GPU once `buffer` can be read.
    reading: Option<Arc<AtomicU8>>,
}

impl EyeCopy {
    pub(super) fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let size = (size.0.max(1), size.1.max(1));
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("headset eye copy"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COPY_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let row_bytes = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("headset eye copy"),
            size: u64::from(row_bytes * size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            mirror: Mirror::new(device, COPY_FORMAT),
            texture,
            view,
            size,
            buffer,
            row_bytes,
            asked: false,
            reading: None,
        }
    }

    pub(super) fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Wants a copy of the next frame drawn. One already on its way
    /// comes first.
    pub(super) fn ask(&mut self) {
        self.asked = true;
    }

    /// With a copy asked for and none on its way: draws `eye` (`eye_size`
    /// pixels) into the copy and starts reading it back.
    pub(super) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        eye: &wgpu::TextureView,
        eye_size: (u32, u32),
    ) {
        if !self.asked || self.reading.is_some() {
            return;
        }
        self.asked = false;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("headset eye copy"),
        });
        self.mirror
            .draw(device, &mut encoder, eye, eye_size, &self.view, self.size);
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.row_bytes),
                    rows_per_image: None,
                },
            },
            self.texture.size(),
        );
        queue.submit([encoder.finish()]);
        let state = Arc::new(AtomicU8::new(WAITING));
        let mapped = state.clone();
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let now = if result.is_ok() { READY } else { FAILED };
                mapped.store(now, Ordering::Release);
            });
        self.reading = Some(state);
    }

    /// The copy on its way, if the GPU has finished it.
    pub(super) fn take(&mut self, device: &wgpu::Device) -> Option<EyePicture> {
        let state = self.reading.as_ref()?;
        // Lets the GPU's finished work call back; never waits.
        let _ = device.poll(wgpu::PollType::Poll);
        match state.load(Ordering::Acquire) {
            WAITING => return None,
            READY => {}
            _ => {
                self.reading = None;
                return None;
            }
        }
        self.reading = None;
        let row = (self.size.0 * 4) as usize;
        let pixels = self.buffer.slice(..).get_mapped_range().ok().map(|mapped| {
            mapped
                .chunks(self.row_bytes as usize)
                .flat_map(|padded| &padded[..row])
                .copied()
                .collect()
        });
        self.buffer.unmap();
        Some(EyePicture {
            size: self.size,
            pixels: pixels?,
        })
    }
}

/// A headset's pictures to draw into, and the window's copy of one eye.
pub(super) struct EyeTargets {
    /// Each picture's size in pixels: the scene pipeline's size.
    pub(super) size: (u32, u32),
    // Read when the swapchains' pictures are wrapped, which only a build
    // with OpenXR does.
    #[cfg_attr(not(feature = "openxr"), allow(dead_code))]
    pub(super) format: wgpu::TextureFormat,
    /// Each eye's swapchain pictures, in the swapchain's order. Empty
    /// until the host's session has made its swapchains.
    pub(super) views: [Vec<wgpu::TextureView>; 2],
    /// `None` when the window can't show a copy.
    pub(super) mirror: Option<Mirror>,
    /// A copy read back for a host with no window here, once it asked
    /// for one.
    pub(super) copy: Option<EyeCopy>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_eye_looks_down_its_own_minus_z_with_its_own_up() {
        // Head turned 90° to the left (about +Y), then nothing else.
        let eye = EyeView {
            position: Vec3::new(1.0, 2.0, 3.0),
            orientation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            left: -0.9,
            right: 0.7,
            up: 0.8,
            down: -0.85,
        };
        let (camera, view) = eye.camera(70.0);
        let forward = camera.look_at - camera.position;
        assert!((forward - Vec3::NEG_X).length() < 1e-5, "{forward}");
        assert!((view.up.unwrap() - Vec3::Y).length() < 1e-5);
        assert_eq!(
            view.projection,
            Projection::Angles {
                left: -0.9,
                right: 0.7,
                up: 0.8,
                down: -0.85
            }
        );
        // A head tilted onto its right shoulder rolls the picture.
        let tilted = EyeView {
            orientation: Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
            ..eye
        };
        let (_, view) = tilted.camera(70.0);
        assert!((view.up.unwrap() - Vec3::X).length() < 1e-5);
    }

    #[test]
    fn the_mirror_covers_the_window_and_cuts_the_rest_evenly() {
        // A squarish eye in a wide window: all its width, the middle of
        // its height.
        let wide = cover(1.0, 2.0);
        assert_eq!(wide.scale, [1.0, 0.5]);
        assert_eq!(wide.offset, [0.0, 0.25]);
        // The same eye in a tall window: the middle of its width.
        let tall = cover(1.0, 0.5);
        assert_eq!(tall.scale, [0.5, 1.0]);
        assert_eq!(tall.offset, [0.25, 0.0]);
        // The same shape: all of it.
        assert_eq!(cover(1.5, 1.5).scale, [1.0, 1.0]);
    }
}
