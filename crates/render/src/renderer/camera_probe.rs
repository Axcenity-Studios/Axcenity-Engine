//! The camera's reflection probe (RP5): a reflection probe that follows the
//! camera, drawn inside the frame with the frame's own meshes, textures,
//! pipelines, shadow maps and bindings (no second renderer or copy of the
//! scene). One face of its cube is drawn each frame from where the camera
//! was when the cube began (all six on the first frame, or when its layer
//! is new, and filtered into its layer at once). Once its sixth face is
//! drawn, the cube is filtered over the next six frames, a face a frame,
//! from a second cube while the next is drawn, into a cube of its own,
//! copied whole into its layer of the reflection probes' array when done:
//! filtering all six in one frame cost 2.3 ms on an RX 9070 XT at Ultra, a
//! spike every sixth frame. It's reflected from its box
//! ([`CAMERA_PROBE_HALF_SIZE`] around where it was drawn) wherever no
//! reflection probe's box is. A canopy, an eave or a building then hides
//! the sky in reflections, where the sky's own image showed it white.
//!
//! A face sees what the camera's frame lights with: the sun and its shadow
//! maps, the sky, light probes, fog and the sky's clouds traced per pixel.
//! It leaves out what's worked out on the camera's screen (ambient
//! occlusion, contact shadows, ray traced shadows and reflections,
//! screen-space reflections, water's screen) and what the camera's screen
//! tiles list (point and spot lights), and draws only solid items that
//! aren't posed, painted plants or too small to show at its size.

use std::ops::Range;

use glam::{Quat, Vec3};

use super::culling::{Bounds, Frustum};
use super::gpu::{shader_module, target_bytes};
use super::lighting::{camera_matrices, order_solid, plan_view};
use super::lod::Draw;
use super::probe_bake::face_camera;
use super::probes::{ProbeRaw, box_raw};
use super::scene::BatchPass;
use super::{
    Batch, DEPTH_FORMAT, DrawPlan, FrameUniform, FrameUses, HDR_FORMAT, MeshKey, ScenePipeline,
};
use crate::DecalRole;
use crate::draw_list::{DrawList, Skin};

/// Each face's width and height in pixels.
pub(super) const CAMERA_PROBE_SIZE: u32 = 128;
/// Half the size of the box it's reflected in, around where its cube was
/// drawn: what's reflected is taken to stand on the box's faces (box
/// projection), and surfaces outside it reflect the sky.
pub(super) const CAMERA_PROBE_HALF_SIZE: Vec3 = Vec3::new(100.0, 50.0, 100.0);
/// How far inside the box's faces it fades in, in units.
pub(super) const CAMERA_PROBE_BLEND: f32 = 25.0;
/// The most GGX samples a texel its blur takes (the reflection quality's,
/// up to this): Medium's. Its source is only [`CAMERA_PROBE_SIZE`] wide and
/// the blur reads it filtered by each sample's cone, so more add little;
/// Ultra's 128 made a face's blur 0.38 ms on an RX 9070 XT.
pub(super) const CAMERA_PROBE_FILTER_SAMPLES: u32 = 32;
/// While the camera and the sun stay still and the cube shown was drawn
/// from where the camera is, a face is drawn (and a face of the last whole
/// cube filtered) only every this many frames, not every frame: the cube
/// shown is already this spot's, and what changes in it without the camera
/// moving (the sky's clouds, moving items, lights) still comes through,
/// slower. It cost 0.4 ms a frame at Desert Homestead's hero view on an
/// RX 9070 XT at 1440p, every frame, with nothing to show for it.
pub(super) const CAMERA_PROBE_REST_EVERY: u32 = 6;
/// How far the camera may be from where it was the frame before, and from
/// where the cube shown was drawn, to rest, in units.
pub(super) const CAMERA_PROBE_REST_DISTANCE: f32 = 0.01;
/// The smallest an item is drawn in a face: its bounding sphere's radius
/// over its distance (about a pixel across at its size).
pub(super) const CAMERA_PROBE_SMALLEST: f32 = 0.012;

/// The faces drawn this frame (see [`Schedule::plan`]).
#[derive(Debug, PartialEq)]
pub(super) struct FacePlan {
    pub(super) faces: Range<u32>,
    /// Where the cube is drawn from.
    pub(super) center: Vec3,
    /// Which of the two cubes the faces are drawn into.
    pub(super) cube: usize,
    /// Whether the cube is whole after these faces: its levels are drawn.
    pub(super) completes: bool,
    /// Whether it's then filtered into `layer` at once, all six faces
    /// (a layer with no cube yet).
    pub(super) at_once: bool,
    /// The face of the other cube, the last whole one, filtered this frame
    /// into the filtered cube.
    pub(super) filter_face: Option<u32>,
    /// Whether the filtered cube is whole after this frame's face, and
    /// copied into `layer`.
    pub(super) publish: bool,
    pub(super) layer: u32,
}

/// A face's draws, planned for [`ScenePipeline::draw_camera_probe`].
pub(super) struct FaceDraws {
    pub(super) face: u32,
    pub(super) batches: Vec<Batch>,
}

pub(super) struct CameraProbe {
    /// The samples a pixel the scene's pipelines draw with.
    pub(super) samples: u32,
    /// The face drawn as a camera sees it, then mirrored into `source`.
    face: wgpu::TextureView,
    /// Its multisampled copy, while the scene draws with MSAA.
    msaa: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    /// The two cubes the faces go into, with the levels the filter blurs
    /// down: one is drawn while the other, the last whole one, is filtered.
    sources: [wgpu::Texture; 2],
    /// Each source's largest level, face by face.
    source_faces: [Vec<wgpu::TextureView>; 2],
    /// The last whole cube filtered a face a frame, at the probes' array's
    /// size and levels, then copied into its layer; made at the first
    /// frame that filters, again when the array's size changes.
    filtered: Option<wgpu::Texture>,
    mirror: wgpu::RenderPipeline,
    mirror_group: wgpu::BindGroup,
    /// Each face's frame uniform.
    pub(super) uniforms: Vec<wgpu::Buffer>,
    /// Each face's frame bindings ([`ScenePipeline::bind_frame`]): the
    /// frame's, with its uniform in the frame uniform's place.
    pub(super) groups: Vec<wgpu::BindGroup>,
    pub(super) schedule: Schedule,
    /// Bytes of its textures on the GPU.
    pub(super) bytes: u64,
}

/// Which faces are drawn when, and the cube shown.
#[derive(Default)]
pub(super) struct Schedule {
    /// The next face to draw, 0 to 5.
    next_face: u32,
    /// Where the cube being drawn is drawn from.
    cube_center: Vec3,
    /// Which of the two cubes is being drawn.
    drawing: usize,
    /// Where the other cube, the last whole one, was drawn from while it's
    /// waiting to be filtered.
    whole: Option<Vec3>,
    /// The layer of the probes' array holding a whole cube, and where that
    /// cube was drawn from.
    shown: Option<(u32, Vec3)>,
    /// Where the camera was the frame before, and the sun's direction.
    last: Option<(Vec3, Vec3)>,
    /// Frames rested in a row ([`CAMERA_PROBE_REST_EVERY`]).
    rested: u32,
}

impl CameraProbe {
    pub(super) fn new(device: &wgpu::Device, samples: u32) -> Self {
        let size = wgpu::Extent3d {
            width: CAMERA_PROBE_SIZE,
            height: CAMERA_PROBE_SIZE,
            depth_or_array_layers: 1,
        };
        let target = |label, format, samples, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let face = target(
            "camera probe face",
            HDR_FORMAT,
            1,
            attachment | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let msaa = (samples > 1)
            .then(|| target("camera probe face (MSAA)", HDR_FORMAT, samples, attachment));
        let depth = target("camera probe depth", DEPTH_FORMAT, samples, attachment);
        let levels = CAMERA_PROBE_SIZE.ilog2() + 1;
        let source = || {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("camera probe cube"),
                size: wgpu::Extent3d {
                    depth_or_array_layers: 6,
                    ..size
                },
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR_FORMAT,
                usage: attachment | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let sources = [source(), source()];
        let faces_of = |source: &wgpu::Texture| {
            (0..6)
                .map(|layer| {
                    source.create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_mip_level: 0,
                        mip_level_count: Some(1),
                        base_array_layer: layer,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect()
        };
        let source_faces = [faces_of(&sources[0]), faces_of(&sources[1])];
        let square = (CAMERA_PROBE_SIZE, CAMERA_PROBE_SIZE, 1);
        let mut bytes =
            target_bytes(square, HDR_FORMAT, 1) + target_bytes(square, DEPTH_FORMAT, samples);
        if samples > 1 {
            bytes += target_bytes(square, HDR_FORMAT, samples);
        }
        bytes += 2 * cube_bytes(CAMERA_PROBE_SIZE, levels);
        let face_view = face.create_view(&Default::default());
        let (mirror, mirror_group) = mirror_pass(device, &face_view);
        let uniforms = (0..6)
            .map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("camera probe frame"),
                    size: size_of::<FrameUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        Self {
            samples,
            face: face_view,
            msaa: msaa.map(|msaa| msaa.create_view(&Default::default())),
            depth: depth.create_view(&Default::default()),
            sources,
            source_faces,
            filtered: None,
            mirror,
            mirror_group,
            uniforms,
            groups: Vec::new(),
            schedule: Schedule::default(),
            bytes,
        }
    }
}

impl CameraProbe {
    /// Makes the cube the last whole cube is filtered into, a face a frame,
    /// at `array`'s size and levels, unless it's there already.
    pub(super) fn keep_filtered_like(&mut self, device: &wgpu::Device, array: &wgpu::Texture) {
        let (size, levels) = (array.width(), array.mip_level_count());
        if self
            .filtered
            .as_ref()
            .is_some_and(|held| held.width() == size && held.mip_level_count() == levels)
        {
            return;
        }
        if let Some(old) = self.filtered.take() {
            self.bytes -= cube_bytes(old.width(), old.mip_level_count());
        }
        self.filtered = Some(device.create_texture(&wgpu::TextureDescriptor {
            label: Some("camera probe filtered cube"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: array.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        }));
        self.bytes += cube_bytes(size, levels);
    }
}

/// Bytes of a cube of `size` with `levels` levels, 8 bytes a texel.
fn cube_bytes(size: u32, levels: u32) -> u64 {
    (0..levels)
        .map(|level| u64::from((size >> level).max(1)).pow(2) * 6 * 8)
        .sum()
}

impl Schedule {
    /// Which faces to draw this frame with the camera at `camera`, given
    /// the probe's `layer` in the probes' array and whether it was given
    /// that layer this frame ([`super::probes::Probes::camera_layer`]):
    /// the next face of the cube being drawn (a new cube begins at the
    /// camera after the sixth), or all six when the layer holds no cube,
    /// filtered at once. Meanwhile the last whole cube is filtered a face
    /// a frame, the same face as is drawn, and shown once its sixth is.
    /// `None` without a layer, and on the frames it rests: while the camera
    /// and the sun (`sun`, its direction) stay still and both the cube
    /// shown and the one being drawn are from where the camera is, it goes
    /// on only every [`CAMERA_PROBE_REST_EVERY`] frames.
    pub(super) fn plan(
        &mut self,
        camera: Vec3,
        sun: Vec3,
        layer: Option<(u32, bool)>,
    ) -> Option<FacePlan> {
        let near = |a: Vec3, b: Vec3| a.distance(b) <= CAMERA_PROBE_REST_DISTANCE;
        let still = self
            .last
            .replace((camera, sun))
            .is_some_and(|(was, sun_was)| near(was, camera) && sun_was == sun);
        let Some((layer, fresh)) = layer else {
            self.shown = None;
            self.whole = None;
            self.next_face = 0;
            self.rested = 0;
            return None;
        };
        if fresh || self.shown.is_some_and(|(held, _)| held != layer) {
            self.shown = None;
            self.whole = None;
        }
        let cube = self.drawing;
        if self.shown.is_none() {
            self.cube_center = camera;
            self.next_face = 0;
            self.shown = Some((layer, camera));
            return Some(FacePlan {
                faces: 0..6,
                center: camera,
                cube,
                completes: true,
                at_once: true,
                filter_face: None,
                publish: false,
                layer,
            });
        }
        let caught_up = self.shown.is_some_and(|(_, center)| near(center, camera))
            && near(self.cube_center, camera);
        if still && caught_up {
            self.rested += 1;
            if !self.rested.is_multiple_of(CAMERA_PROBE_REST_EVERY) {
                return None;
            }
        } else {
            self.rested = 0;
        }
        let face = self.next_face;
        if face == 0 {
            self.cube_center = camera;
        }
        let filter_face = self.whole.map(|_| face);
        let publish = face == 5 && self.whole.is_some();
        if publish {
            self.shown = self.whole.map(|center| (layer, center));
        }
        let completes = face == 5;
        if completes {
            // The cube just finished waits to be filtered, in the next six
            // frames, while the next is drawn into the other.
            self.whole = Some(self.cube_center);
            self.drawing = 1 - self.drawing;
        }
        self.next_face = (face + 1) % 6;
        Some(FacePlan {
            faces: face..face + 1,
            center: self.cube_center,
            cube,
            completes,
            at_once: false,
            filter_face,
            publish,
            layer,
        })
    }

    /// The probe as the shaders read it, once a whole cube is in its layer,
    /// marked as the camera's (lighting.wgsl's `reflected_open` evens its
    /// reflection out by the light around a surface: painted plants aren't
    /// drawn in it, so it doesn't know a forest's canopy).
    pub(super) fn raw(&self) -> Option<ProbeRaw> {
        self.shown.map(|(layer, center)| {
            box_raw(
                (center, Quat::IDENTITY),
                CAMERA_PROBE_HALF_SIZE,
                CAMERA_PROBE_BLEND,
                layer,
            )
            .camera()
        })
    }
}

/// The frame's uniform, `base`, as face `face` of a cube at `center` sees
/// it: its camera, with what's worked out on the camera's screen left out.
pub(super) fn face_uniform(base: &FrameUniform, center: Vec3, face: u32) -> FrameUniform {
    let (view, projection) = camera_matrices(&face_camera(center, face), 1.0);
    let view_proj = projection * view;
    let mut uniform = *base;
    uniform.view_proj = view_proj.to_cols_array_2d();
    uniform.inv_view_proj = view_proj.inverse().to_cols_array_2d();
    uniform.view = view.to_cols_array_2d();
    uniform.camera_position = center.extend(base.camera_position[3]).to_array();
    // Point and spot lights are listed by the camera's screen tiles.
    uniform.lights[0] = 0;
    // Ambient occlusion and screen-space GI, contact shadows, ray traced
    // shadows and reflections, screen-space reflections and water's screen
    // are the camera's screen's.
    uniform.ambient_occlusion = [
        0.0,
        0.0,
        1.0 / CAMERA_PROBE_SIZE as f32,
        1.0 / CAMERA_PROBE_SIZE as f32,
    ];
    uniform.screen_gi = [0.0; 4];
    uniform.contact[0] = 0.0;
    uniform.ray_shadows = [0.0; 4];
    uniform.ray_reflections = [0.0; 4];
    uniform.reflection_probes[1] = 0;
    uniform.reflection_probes[2] = 0;
    // The fog's height light is the surfaces' own, not the volumetric
    // grid's (the camera's), and the ray traced air isn't read.
    uniform.fog.distance[3] = 0.0;
    uniform.fog.dust_count[1] = 0;
    // The sky's clouds are traced per pixel: their traced texture is the
    // camera's screen.
    uniform.clouds.quality[3] = 0.0;
    // No TAA to average the noise or hair's hashed alpha.
    uniform.noise = [0.0; 4];
    uniform
}

/// The draws a face of the probe may draw, as indices into `draws`: solid
/// items that aren't posed or painted plants, big enough from `center` to
/// show ([`CAMERA_PROBE_SMALLEST`]).
pub(super) fn probe_draws(
    draws: &[Draw],
    center: Vec3,
    bounds: impl Fn(MeshKey, Option<&Skin>) -> Bounds,
) -> Vec<u32> {
    let mut last: Option<(MeshKey, Bounds)> = None;
    let mut wanted = Vec::new();
    for (index, draw) in draws.iter().enumerate() {
        let item = draw.item;
        let material = &item.material;
        if item.skin.is_some()
            || item.cull_distance > 0.0
            || material.opacity < 1.0
            || material.water.is_some()
            || item.decal_role == DecalRole::Decal
        {
            continue;
        }
        let mesh = draw.mesh();
        let shape = match last {
            Some((key, shape)) if key == mesh => shape,
            _ => {
                let shape = bounds(mesh, None);
                last = Some((mesh, shape));
                shape
            }
        };
        let (middle, radius) = shape.sphere(item.transform);
        let distance = middle.distance(center);
        if radius >= distance * CAMERA_PROBE_SMALLEST {
            wanted.push(index as u32);
        }
    }
    wanted
}

/// Plans each of `faces` of a cube at `center`: the `wanted` draws (from
/// [`probe_draws`]) each face's view touches.
pub(super) fn plan_faces(
    (list, draws, uses): (&DrawList, &[Draw], &FrameUses),
    faces: Range<u32>,
    center: Vec3,
    wanted: &[u32],
    bounds: impl Fn(MeshKey, Option<&Skin>) -> Bounds + Sync,
) -> Vec<(u32, DrawPlan)> {
    let ordered = order_solid(list, draws, uses, wanted);
    faces
        .map(|face| {
            let (view, projection) = camera_matrices(&face_camera(center, face), 1.0);
            let frustum = Frustum::of(projection * view);
            (face, plan_view(&ordered, draws, uses, &frustum, &bounds))
        })
        .collect()
}

impl ScenePipeline {
    /// Draws `plan`'s faces of the camera's reflection probe into its cube,
    /// and filters as `plan` says: the whole cube into the probes' array
    /// at once, or a face of the last whole cube, copied into the array
    /// once its sixth is filtered.
    /// The frame's instances hold each face's batches' instances already.
    pub(super) fn draw_camera_probe(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        plan: &FacePlan,
        faces: &[FaceDraws],
        snow_caps: bool,
    ) {
        let Some(probe) = &self.camera_probe else {
            return;
        };
        for face in faces {
            let Some(group) = probe.groups.get(face.face as usize) else {
                continue;
            };
            {
                let color = match &probe.msaa {
                    Some(msaa) => wgpu::RenderPassColorAttachment {
                        depth_slice: None,
                        view: msaa,
                        resolve_target: Some(&probe.face),
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Discard,
                        },
                    },
                    None => wgpu::RenderPassColorAttachment {
                        depth_slice: None,
                        view: &probe.face,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    },
                };
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("camera probe face"),
                    color_attachments: &[Some(color)],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &probe.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(super::DEPTH_CLEAR),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_bind_group(0, group, &[]);
                pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
                // The cut-outs' depth first, as in the scene pass.
                for batch in face.batches.iter().filter(|batch| batch.prefilled) {
                    if let Some(mesh) = self.bind_batch(&mut pass, batch, BatchPass::DepthFill) {
                        pass.draw_indexed(
                            0..mesh.drawn_indices(snow_caps),
                            0,
                            batch.instances.clone(),
                        );
                    }
                }
                for batch in &face.batches {
                    if let Some(mesh) = self.bind_batch(&mut pass, batch, BatchPass::Scene) {
                        pass.draw_indexed(
                            0..mesh.drawn_indices(snow_caps),
                            0,
                            batch.instances.clone(),
                        );
                    }
                }
                pass.set_pipeline(&self.sky_pipeline);
                pass.set_bind_group(2, self.cloud_trace.sky_group(), &[]);
                pass.draw(0..3, 0..1);
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("camera probe mirror"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    depth_slice: None,
                    view: &probe.source_faces[plan.cube][face.face as usize],
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            pass.set_pipeline(&probe.mirror);
            pass.set_bind_group(0, &probe.mirror_group, &[]);
            pass.draw(0..3, 0..1);
        }
        let Some((array, samples)) = self.probes.array(self.graphics.reflection_quality) else {
            return;
        };
        let samples = samples.min(CAMERA_PROBE_FILTER_SAMPLES);
        let drawn = &probe.sources[plan.cube];
        if plan.completes && plan.at_once {
            self.environment.filter_in(
                (&self.device, &self.queue),
                encoder,
                drawn,
                (array, plan.layer * 6),
                samples,
            );
        } else if plan.completes {
            self.environment.downsample_in(&self.device, encoder, drawn);
        }
        let Some(filtered) = &probe.filtered else {
            return;
        };
        if let Some(face) = plan.filter_face {
            self.environment.prefilter_face_in(
                (&self.device, &self.queue),
                encoder,
                &probe.sources[1 - plan.cube],
                (filtered, 0, face),
                samples,
            );
        }
        if plan.publish {
            for level in 0..filtered.mip_level_count() {
                let side = (filtered.width() >> level).max(1);
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: filtered,
                        mip_level: level,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyTextureInfo {
                        texture: array,
                        mip_level: level,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: plan.layer * 6,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 6,
                    },
                );
            }
        }
    }
}

/// The pass that copies a face into its cubemap face, mirrored, reading
/// `face`.
fn mirror_pass(
    device: &wgpu::Device,
    face: &wgpu::TextureView,
) -> (wgpu::RenderPipeline, wgpu::BindGroup) {
    let shader = shader_module(
        device,
        "camera probe mirror",
        include_str!("../camera_probe.wgsl"),
    );
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("camera probe mirror"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("camera probe mirror"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("camera probe mirror"),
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
            entry_point: Some("fs_mirror"),
            compilation_options: Default::default(),
            targets: &[Some(HDR_FORMAT.into())],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::of(device).as_ref(),
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("camera probe mirror"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(face),
        }],
    });
    (pipeline, group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_layer_draws_the_whole_cube_then_one_face_a_frame() {
        let mut probe = Schedule::default();
        let first = probe.plan(Vec3::ZERO, Vec3::Y, Some((3, true))).unwrap();
        assert_eq!(
            (first.faces, first.completes, first.at_once),
            (0..6, true, true)
        );
        assert_eq!(
            (first.filter_face, first.publish, first.layer),
            (None, false, 3)
        );
        assert!(probe.raw().is_some());
        // One face a frame, each from where the cube began. Nothing waits
        // to be filtered yet: the whole cube was filtered at once.
        for face in 0..6 {
            // (The sun moves, so the probe never rests.)
            let at = Vec3::new(face as f32, 0.0, 0.0);
            let sun = Vec3::new(1.0, face as f32, 0.0);
            let plan = probe.plan(at, sun, Some((3, false))).unwrap();
            assert_eq!(plan.faces, face..face + 1);
            assert_eq!(plan.center, Vec3::ZERO, "face {face}");
            assert_eq!((plan.cube, plan.at_once), (0, false));
            assert_eq!(plan.completes, face == 5);
            assert_eq!((plan.filter_face, plan.publish), (None, false));
        }
        // The next cube begins where the camera is, in the other cube,
        // while the last whole one is filtered a face a frame and shown
        // once its sixth is.
        for face in 0..6 {
            let plan = probe
                .plan(Vec3::X * 9.0, Vec3::Y, Some((3, false)))
                .unwrap();
            assert_eq!((plan.faces, plan.center), (face..face + 1, Vec3::X * 9.0));
            assert_eq!((plan.cube, plan.filter_face), (1, Some(face)));
            assert_eq!(plan.publish, face == 5);
            // The cube shown is still the one drawn at zero (filtered at
            // once, then again from the same place).
            assert_eq!(probe.shown, Some((3, Vec3::ZERO)), "face {face}");
        }
        let plan = probe
            .plan(Vec3::Y * 4.0, Vec3::Y, Some((3, false)))
            .unwrap();
        assert_eq!((plan.cube, plan.filter_face), (0, Some(0)));
        for _ in 1..6 {
            probe.plan(Vec3::Y * 4.0, Vec3::Y, Some((3, false)));
        }
        assert_eq!(probe.shown, Some((3, Vec3::X * 9.0)));
        // A layer given afresh (its cube is gone) is drawn whole again, and
        // the cube waiting to be filtered is dropped.
        let again = probe.plan(Vec3::Y, Vec3::Y, Some((1, true))).unwrap();
        assert_eq!((again.faces, again.center, again.layer), (0..6, Vec3::Y, 1));
        let next = probe
            .plan(Vec3::Y * 2.0, Vec3::Y, Some((1, false)))
            .unwrap();
        assert_eq!(next.filter_face, None);
        assert!(probe.plan(Vec3::Y, Vec3::Y, None).is_none());
        assert!(probe.shown.is_none());
    }

    #[test]
    fn a_still_camera_goes_on_only_every_few_frames_once_its_cube_is_shown() {
        let mut probe = Schedule::default();
        let at = Vec3::new(3.0, 1.0, 2.0);
        let plan = |probe: &mut Schedule, camera, sun| probe.plan(camera, sun, Some((0, false)));
        assert_eq!(
            probe.plan(at, Vec3::Y, Some((0, true))).unwrap().faces,
            0..6
        );
        // The whole cube is this spot's: of the next frames only every
        // sixth goes on, a face each.
        let drawn: Vec<_> = (0..12)
            .map(|_| plan(&mut probe, at, Vec3::Y).map(|plan| plan.faces))
            .collect();
        let mut expected = vec![None; 12];
        expected[5] = Some(0..1);
        expected[11] = Some(1..2);
        assert_eq!(drawn, expected);
        // The sun moving, or the camera, goes on every frame.
        assert_eq!(plan(&mut probe, at, Vec3::X).unwrap().faces, 2..3);
        assert_eq!(plan(&mut probe, at, Vec3::X).map(|plan| plan.faces), None);
        let away = at + Vec3::X * 5.0;
        for face in 3..6 {
            assert_eq!(
                plan(&mut probe, away, Vec3::X).unwrap().faces,
                face..face + 1
            );
        }
        // Once still, it catches up at a face a frame (the cube drawn and
        // the one shown are from where the camera was), then rests.
        let mut frames = 0;
        while plan(&mut probe, away, Vec3::X).is_some() {
            frames += 1;
            assert!(frames < 20, "never rested");
        }
        assert_eq!(probe.shown, Some((0, away)));
        // A fresh layer draws the whole cube whatever the camera does.
        assert_eq!(
            probe.plan(away, Vec3::X, Some((0, true))).unwrap().faces,
            0..6
        );
    }
}
