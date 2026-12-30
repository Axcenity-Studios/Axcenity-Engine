//! Ray traced sun shadows (RT1, `docs/rendering/ray-tracing.md`): a compute
//! pass traces rays toward the sun from each solid pixel of the prepass
//! through the ray traced scene (`ray_tracing.rs`), and for soft shadows
//! smooths the result across and down (`ray_shadows.wgsl`). The scene pass
//! reads the mask in `sun_visibility` (lighting.wgsl, frame binding 17), and
//! keeps the shadow maps where the mask has nothing: see-through surfaces,
//! past the reach, and a pixel whose surface isn't the one the prepass drew.
//!
//! Exists only while the setting is on, the GPU can ray trace, the world
//! wants shadows and the prepass is drawn; otherwise the frame binds a
//! 4-byte stand-in.

use glam::{Mat4, Vec3};

use crate::draw_list::DrawList;
use crate::graphics::{EffectiveGraphics, RayShadowResolution, RayTracedShadows};

use super::MAX_SUN_SIZE;
use super::gpu_timer::{GpuTimer, RayShadowStep};
use super::ray_tracing::RayScene;
use super::types::OcclusionTargets;

/// Must match `RayShadows` in ray_shadows.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct RayShadowUniform {
    inv_view_proj: [[f32; 4]; 4],
    view_to_world: [[f32; 4]; 4],
    /// xyz: the camera, w: how far ray traced shadows reach.
    camera: [f32; 4],
    /// xyz: toward the sun, w: how wide the sun looks (0: hard shadows).
    sun: [f32; 4],
    /// Rays per pixel, a number changing each frame under TAA, a pixel's
    /// size per unit away, and how far the fog's grid reaches while its
    /// air is traced (0 while not).
    settings: [f32; 4],
    /// The scene's width and height in pixels.
    size: [u32; 4],
    /// 1 to trace lamps' shadows, the light tiles' size in pixels, how many
    /// there are across and how many in all.
    lamps: [u32; 4],
    /// How wide a lamp's bulb is in units (0: hard shadows), rays per lamp
    /// for soft shadows, the volumetric fog's turn (`Fog.dust_count.z`),
    /// which shifts the points its air is traced from, and the share of a
    /// deciduous tree's leaves fallen (`DrawList::season`), which their
    /// cut-outs leave out of their shadow (`casts_on_this_ray`).
    lamp: [f32; 4],
    /// The fog's air (`cs_air`): 1 to leave out rays behind the surfaces
    /// the camera sees, and how far away a cell must start to trace one
    /// of its points a frame, in turn (0: none do). See [`AirRays`].
    air: [f32; 4],
}

/// How `cs_air` spends its rays, as a renderer starts: rays behind the
/// surfaces the camera sees are left out unless
/// `AXCENITY_FOG_AIR_HIDDEN=0`, and cells starting farther than
/// `AXCENITY_FOG_AIR_TURNS_FROM` units (none unless it's set) trace one of
/// their points a frame, in turn, rather than all of them, for the fog's
/// history to average. Switches to measure what each saves and shows
/// (`docs/rendering/ray-tracing.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AirRays {
    pub(super) skip_hidden: bool,
    pub(super) turns_from: f32,
}

impl AirRays {
    fn asked() -> Self {
        static ASKED: std::sync::OnceLock<AirRays> = std::sync::OnceLock::new();
        *ASKED.get_or_init(|| {
            Self::from_env(
                std::env::var("AXCENITY_FOG_AIR_HIDDEN").ok().as_deref(),
                std::env::var("AXCENITY_FOG_AIR_TURNS_FROM").ok().as_deref(),
            )
        })
    }

    fn from_env(hidden: Option<&str>, turns_from: Option<&str>) -> Self {
        Self {
            skip_hidden: hidden.is_none_or(|value| value.trim() != "0"),
            turns_from: turns_from
                .and_then(|value| value.trim().parse::<f32>().ok())
                .filter(|units| units.is_finite() && *units > 0.0)
                .unwrap_or(0.0),
        }
    }
}

/// How wide a lamp's bulb is taken to be, in units, at the world's
/// `ShadowSoftness` of 1: its shadows' soft edge per unit between caster and
/// receiver, over the distance to the light. A rect light's soft shadows
/// spread over its own rectangle instead.
pub(super) const MAX_LAMP_SIZE: f32 = 1.0;

/// The volumetric fog's grid, whose cells' sunlight is traced (LE3).
const AIR_GRID: [u32; 3] = super::fog::GRID;
const AIR_CELLS: u64 = AIR_GRID[0] as u64 * AIR_GRID[1] as u64 * AIR_GRID[2] as u64;

/// What a `RayShadows`' buffers are made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shape {
    /// The soft passes' buffers.
    pub(super) soft: bool,
    /// Traced from one pixel of each 2 × 2 and filled (`cs_fill`), which
    /// needs the soft passes' buffers too.
    pub(super) half: bool,
    /// The lamps' part of the mask (LE1).
    pub(super) lamps: bool,
    /// The volumetric fog's air's part of the mask (LE3).
    pub(super) air: bool,
}

/// How the world's shadows are ray traced this frame, if they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RayShadowPlan {
    /// How far from the camera, in units: the ray tracing distance, or the
    /// world's `ShadowDistance` if that's nearer.
    pub(super) reach: f32,
    /// How wide the sun looks (a soft edge's width per unit between caster
    /// and receiver), from the world's `ShadowSoftness`: 0 for hard.
    pub(super) sun_size: f32,
    /// Rays per pixel: one for hard shadows.
    pub(super) rays: u32,
    /// Whether lamps' shadows are traced too: some lamp drawn casts
    /// shadows (LE1).
    pub(super) lamps: bool,
    /// Whether the volumetric fog's air is traced too (LE3): its grid is
    /// drawn. The scene sets it.
    pub(super) air: bool,
    /// Whether rays are traced from one pixel of each 2 × 2 only
    /// ([`RayShadowResolution::Half`]).
    pub(super) half: bool,
}

impl RayShadowPlan {
    /// The plan for `list` with `graphics`, or `None` while ray traced
    /// shadows are off, the GPU can't trace rays or the world's shadows
    /// are off.
    pub(super) fn of(list: &DrawList, graphics: &EffectiveGraphics) -> Option<Self> {
        let world = list.shadows;
        // A distance that isn't a number counts as no shadows.
        let has_distance = world.distance > 0.0;
        if graphics.ray_traced_shadows == RayTracedShadows::Off
            || !graphics.ray_queries
            || !world.enabled
            || !has_distance
        {
            return None;
        }
        let softness = if world.softness.is_finite() {
            world.softness.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let sun_size = softness * MAX_SUN_SIZE;
        Some(Self {
            reach: graphics.ray_tracing_distance.min(world.distance),
            sun_size,
            rays: if sun_size > 0.0 {
                graphics.ray_traced_shadows.rays()
            } else {
                1
            },
            lamps: list.lights.iter().any(casts_shadows),
            air: false,
            half: graphics.ray_traced_shadow_resolution == RayShadowResolution::Half,
        })
    }

    pub(super) fn soft(&self) -> bool {
        self.sun_size > 0.0
    }

    /// What the buffers are sized for: the soft passes, and lamps.
    pub(super) fn shape(&self) -> Shape {
        Shape {
            soft: self.soft(),
            half: self.half,
            lamps: self.lamps,
            air: self.air,
        }
    }
}

/// Whether `light` casts shadows (a light's `Shadows`): a spot light's
/// beam, or a point or rect light's.
pub(super) fn casts_shadows(light: &crate::draw_list::Light) -> bool {
    light
        .cone
        .map_or(light.point_shadows.is_some(), |cone| cone.shadows.is_some())
}

/// For `LightRaw::shadow`'s third number: 0 for a light that casts no
/// shadows, otherwise 1 plus how far from it ray traced shadows start (the
/// farthest its own part reaches, so a lamp doesn't shade its own light).
pub(super) fn traced_start(light: &crate::draw_list::Light) -> f32 {
    let near = match light.cone {
        Some(cone) => cone.shadows.map(|shadows| shadows.near),
        None => light
            .point_shadows
            .map(|shadows| shadows.near.into_iter().fold(0.0, f32::max)),
    };
    near.map_or(0.0, |near| {
        1.0 + if near.is_finite() { near.max(0.0) } else { 0.0 }
    })
}

/// The pass's pipelines and buffers, at one scene size.
pub(super) struct RayShadows {
    layout: wgpu::BindGroupLayout,
    /// What the smoothing passes bind: [`smoothing_entries`].
    smoothing_layout: wgpu::BindGroupLayout,
    trace: wgpu::ComputePipeline,
    blur_across: wgpu::ComputePipeline,
    blur_down: wgpu::ComputePipeline,
    /// Fills the pixels a half-resolution trace left (`cs_fill`), through
    /// `fill_layout`: the smoothing passes' bindings and the lamps' mask.
    fill: wgpu::ComputePipeline,
    fill_layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    /// The scene's size the buffers are for, whether the soft passes'
    /// two buffers exist, and whether the mask has the lamps' half.
    size: (u32, u32),
    soft: bool,
    half: bool,
    lamps: bool,
    /// What the scene reads: a u32 per pixel for the sun (see
    /// ray_shadows.wgsl), then, from `lamp_offset` bytes, one per pixel
    /// for its lamps.
    pub(super) mask: wgpu::Buffer,
    lamp_offset: u64,
    /// Where the air's part starts (LE3), in bytes, while traced.
    air_offset: Option<u64>,
    /// The soft passes' rays, then rays smoothed across (and while `half`,
    /// rays as traced, then filled).
    soft_buffers: Option<[wgpu::Buffer; 2]>,
    /// Bound where a pass reads nothing.
    nothing: wgpu::Buffer,
    /// Bound for the lamps' half while lamps aren't traced (written by
    /// nothing; apart from `nothing`, which is bound read-only).
    no_lamps: wgpu::Buffer,
    /// Bound for the air's part while the air isn't traced.
    no_air: wgpu::Buffer,
    /// Traces the air's sunlight (`cs_air`).
    air: wgpu::ComputePipeline,
}

impl RayShadows {
    pub(super) fn new(
        device: &wgpu::Device,
        (
            size,
            Shape {
                soft,
                half,
                lamps,
                air,
            },
        ): ((u32, u32), Shape),
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ray traced shadows"),
            entries: &tracing_entries(),
        });
        let smoothing_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ray traced shadows (smoothing)"),
            entries: &smoothing_entries(),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ray traced shadows"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let smoothing_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ray traced shadows (smoothing)"),
                bind_group_layouts: &[Some(&smoothing_layout)],
                immediate_size: 0,
            });
        let fill_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ray traced shadows (filling)"),
            entries: &fill_entries(),
        });
        let fill_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ray traced shadows (filling)"),
            bind_group_layouts: &[Some(&fill_layout)],
            immediate_size: 0,
        });
        let shader = super::gpu::shader_module(
            device,
            "ray traced shadows",
            include_str!("../ray_shadows.wgsl"),
        );
        let pipeline = |entry, layout: &wgpu::PipelineLayout| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                module: &shader,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            })
        };
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ray traced shadows"),
            size: size_of::<RayShadowUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pixels = u64::from(size.0.max(1)) * u64::from(size.1.max(1)) * 4;
        // Where the lamps' half starts: storage bindings start on 256 bytes.
        let lamp_offset = pixels.next_multiple_of(256);
        let lamps_end = if lamps { lamp_offset + pixels } else { pixels };
        // Then the air's, a u32 per cell of the fog's grid.
        let air_offset = air.then(|| lamps_end.next_multiple_of(256));
        let mask = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ray traced shadow mask"),
            size: air_offset.map_or(lamps_end, |offset| offset + AIR_CELLS * 4),
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        Self {
            trace: pipeline("cs_trace", &pipeline_layout),
            blur_across: pipeline("cs_blur_across", &smoothing_pipeline_layout),
            blur_down: pipeline("cs_blur_down", &smoothing_pipeline_layout),
            fill: pipeline("cs_fill", &fill_pipeline_layout),
            air: pipeline("cs_air", &pipeline_layout),
            fill_layout,
            layout,
            smoothing_layout,
            uniform,
            size,
            soft,
            half,
            lamps,
            mask,
            lamp_offset,
            air_offset,
            soft_buffers: (soft || half).then(|| {
                [
                    pixel_buffer(device, "ray traced shadow rays", size),
                    pixel_buffer(device, "ray traced shadow rays (smoothed across)", size),
                ]
            }),
            nothing: stand_in(device),
            no_lamps: stand_in(device),
            no_air: stand_in(device),
        }
    }

    /// Whether these buffers are for a scene of `size` drawn with this
    /// `shape` (soft or not, lamps or not).
    pub(super) fn fits(&self, size: (u32, u32), shape: Shape) -> bool {
        self.size == size
            && self.soft == shape.soft
            && self.half == shape.half
            && self.lamps == shape.lamps
            && self.air_offset.is_some() == shape.air
    }

    /// The sun's half of the mask.
    fn sun_mask(&self) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.mask,
            offset: 0,
            size: wgpu::BufferSize::new(
                u64::from(self.size.0.max(1)) * u64::from(self.size.1.max(1)) * 4,
            ),
        })
    }

    /// Where the lamps' half of the mask starts, in u32s (for the frame's
    /// `ray_shadows.w`), or 0 without one.
    pub(super) fn lamp_words(&self) -> u32 {
        if self.lamps {
            (self.lamp_offset / 4) as u32
        } else {
            0
        }
    }

    /// Where the air's part of the mask starts, in u32s (for the fog's
    /// `dust_count.y`), or 0 while the air isn't traced.
    pub(super) fn air_words(&self) -> u32 {
        self.air_offset.map_or(0, |offset| (offset / 4) as u32)
    }

    /// Bytes of its buffers.
    pub(super) fn bytes(&self) -> u64 {
        self.mask.size()
            + self
                .soft_buffers
                .as_ref()
                .map_or(0, |[a, b]| a.size() + b.size())
    }

    /// Records the pass: rays from what `prepass` drew through `scene`'s
    /// TLAS (and its cut-outs' holes), as `uniform` says, into the mask.
    pub(super) fn draw(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        (scene, prepass): (&RayScene, &OcclusionTargets),
        (lights, tiles): (&wgpu::Buffer, &wgpu::Buffer),
        uniform: &RayShadowUniform,
        timer: Option<&GpuTimer>,
    ) {
        // Each step stamped before it, with the fog's air in a pass of its
        // own, while the steps are timed apart (`RayShadowStep`).
        let step = |encoder: &mut wgpu::CommandEncoder, step: RayShadowStep| {
            if let Some(timer) = timer {
                timer.mark_ray_shadow_step(encoder, step as usize);
            }
        };
        let tlas = scene.tlas();
        let cut_outs = &scene.cut_outs;
        let lamp_mask = if self.lamps {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.mask,
                offset: self.lamp_offset,
                size: None,
            })
        } else {
            self.no_lamps.as_entire_binding()
        };
        let air_mask = match self.air_offset {
            Some(offset) => wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.mask,
                offset,
                size: wgpu::BufferSize::new(AIR_CELLS * 4),
            }),
            None => self.no_air.as_entire_binding(),
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(uniform));
        let group = |source: &wgpu::Buffer, destination: wgpu::BindingResource| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ray traced shadows"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: tlas.as_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&prepass.depth_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&prepass.normal_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: source.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: destination,
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: cut_outs.info.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: cut_outs.uvs.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: wgpu::BindingResource::TextureView(&cut_outs.alpha_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 9,
                        resource: wgpu::BindingResource::Sampler(&cut_outs.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 10,
                        resource: lights.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 11,
                        resource: tiles.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 12,
                        resource: lamp_mask.clone(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 13,
                        resource: air_mask.clone(),
                    },
                ],
            })
        };
        // What a smoothing pass binds: the prepass, the settings, and what
        // it reads and writes. Not the ray traced scene: wgpu checks every
        // instance of a scene each time a pass binds it (two passes fewer
        // took 0.5 ms off Desert Homestead's submit).
        let smoothing = |source: &wgpu::Buffer, destination: wgpu::BindingResource| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ray traced shadows (smoothing)"),
                layout: &self.smoothing_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&prepass.depth_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&prepass.normal_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: source.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: destination,
                    },
                ],
            })
        };
        let groups = (self.size.0.div_ceil(8), self.size.1.div_ceil(8));
        // At half resolution a thread traces one pixel of each 2 × 2.
        let traced_groups = if self.half {
            (
                self.size.0.div_ceil(2).div_ceil(8),
                self.size.1.div_ceil(2).div_ceil(8),
            )
        } else {
            groups
        };
        // The rays: the sun's from every pixel (or each 2 × 2), then the
        // air's from every cell of the fog's grid, in one pass that binds
        // the scene once.
        {
            let traced = match &self.soft_buffers {
                None => group(&self.nothing, self.sun_mask()),
                Some([rays, _]) => group(&self.nothing, rays.as_entire_binding()),
            };
            step(encoder, RayShadowStep::Rays);
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("ray traced shadows"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.trace);
            pass.set_bind_group(0, &traced, &[]);
            pass.dispatch_workgroups(traced_groups.0, traced_groups.1, 1);
            if self.air_offset.is_some() {
                if timer.is_some() {
                    drop(pass);
                    step(encoder, RayShadowStep::Air);
                    pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("ray traced shadows (air)"),
                        timestamp_writes: None,
                    });
                    pass.set_bind_group(0, &traced, &[]);
                }
                pass.set_pipeline(&self.air);
                let [x, y, z] = AIR_GRID;
                pass.dispatch_workgroups(x.div_ceil(4), y.div_ceil(4), z.div_ceil(4));
            }
        }
        // At half resolution, the pixels left filled from those traced, by
        // depth and normal: into the second buffer for soft shadows (whose
        // smoothing then reads it), or the mask for hard ones.
        if self.half
            && let Some([rays, across]) = &self.soft_buffers
        {
            let destination = if self.soft {
                across.as_entire_binding()
            } else {
                self.sun_mask()
            };
            let filling = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ray traced shadows (filling)"),
                layout: &self.fill_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&prepass.depth_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&prepass.normal_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: rays.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: destination,
                    },
                    wgpu::BindGroupEntry {
                        binding: 12,
                        resource: lamp_mask.clone(),
                    },
                ],
            });
            step(encoder, RayShadowStep::Filling);
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("ray traced shadows (filling)"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.fill);
            pass.set_bind_group(0, &filling, &[]);
            pass.dispatch_workgroups(groups.0, groups.1, 1);
        }
        // Soft shadows' rays smoothed across, then down into the mask (at
        // half resolution from the filled buffer, by way of the first).
        if self.soft
            && let Some([rays, across]) = &self.soft_buffers
        {
            let (first, second) = if self.half {
                (across, rays)
            } else {
                (rays, across)
            };
            let steps = [
                (
                    &self.blur_across,
                    smoothing(first, second.as_entire_binding()),
                ),
                (&self.blur_down, smoothing(second, self.sun_mask())),
            ];
            step(encoder, RayShadowStep::Smoothing);
            for (pipeline, bind_group) in &steps {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("ray traced shadows (smoothing)"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bind_group, &[]);
                pass.dispatch_workgroups(groups.0, groups.1, 1);
            }
        }
        if let Some(timer) = timer {
            timer.mark_ray_shadow_step(encoder, RayShadowStep::COUNT);
        }
    }
}

/// The bindings of the passes that trace (`cs_trace`, `cs_air`), in
/// ray_shadows.wgsl's order.
fn tracing_entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut entries = vec![wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::AccelerationStructure {
            vertex_return: false,
        },
        count: None,
    }];
    entries.extend(smoothing_entries());
    entries.extend([
        // Cut-outs' holes (ray_cut_outs.rs).
        buffer_entry(6, wgpu::BufferBindingType::Storage { read_only: true }),
        buffer_entry(7, wgpu::BufferBindingType::Storage { read_only: true }),
        wgpu::BindGroupLayoutEntry {
            binding: 8,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 9,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
        // Lamps (LE1): the frame's lights, their tiles, and the lamps'
        // half of the mask.
        buffer_entry(10, wgpu::BufferBindingType::Storage { read_only: true }),
        buffer_entry(11, wgpu::BufferBindingType::Storage { read_only: true }),
        buffer_entry(12, wgpu::BufferBindingType::Storage { read_only: false }),
        // The volumetric fog's air (LE3): its part of the mask.
        buffer_entry(13, wgpu::BufferBindingType::Storage { read_only: false }),
    ]);
    entries
}

/// The bindings of the passes that smooth soft shadows (`cs_blur_across`,
/// `cs_blur_down`), which every pass has: the prepass's depth and normals,
/// the settings, and what a pass reads and writes. They leave the ray
/// traced scene out, which those passes never read.
fn smoothing_entries() -> Vec<wgpu::BindGroupLayoutEntry> {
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
    vec![
        texture(1, wgpu::TextureSampleType::Depth),
        texture(2, wgpu::TextureSampleType::Float { filterable: false }),
        buffer_entry(3, wgpu::BufferBindingType::Uniform),
        buffer_entry(4, wgpu::BufferBindingType::Storage { read_only: true }),
        buffer_entry(5, wgpu::BufferBindingType::Storage { read_only: false }),
    ]
}

/// The bindings of the pass that fills a half-resolution trace (`cs_fill`):
/// the smoothing passes' and the lamps' mask, whose untraced pixels it
/// fills too. Not the ray traced scene.
fn fill_entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut entries = smoothing_entries();
    entries.push(buffer_entry(
        12,
        wgpu::BufferBindingType::Storage { read_only: false },
    ));
    entries
}

fn buffer_entry(binding: u32, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// What the pass reads this frame: `plan` for `list`, drawn through
/// `inv_view_proj` (the prepass's, with TAA's jitter) from `view`, at
/// `size`, its lamps clustered in `lamps` (tile size, tiles across, tiles
/// in all). `turn`
/// changes each frame under TAA (0 without).
pub(super) fn ray_shadow_uniform(
    list: &DrawList,
    plan: &RayShadowPlan,
    (inv_view_proj, view): (Mat4, Mat4),
    (size, lamps): ((u32, u32), (u32, u32, u32)),
    (turn, air_turn): (f32, u32),
) -> RayShadowUniform {
    let sun = list.sun.direction.normalize_or(Vec3::Y);
    let (tan_half, _) = super::lighting::half_extent(list, 1.0);
    RayShadowUniform {
        inv_view_proj: inv_view_proj.to_cols_array_2d(),
        view_to_world: view.inverse().to_cols_array_2d(),
        camera: list.camera.position.extend(plan.reach).to_array(),
        sun: sun.extend(plan.sun_size).to_array(),
        settings: [
            plan.rays as f32,
            turn,
            2.0 * tan_half / size.1.max(1) as f32,
            if plan.air {
                super::fog::VOLUMETRIC_REACH
            } else {
                0.0
            },
        ],
        // z: 1 traced at half resolution, w: which pixel of each 2 × 2 is
        // traced this frame (0 to 3), turning with TAA's rays.
        size: [size.0, size.1, u32::from(plan.half), (turn as u32) % 4],
        lamps: [
            u32::from(plan.lamps && lamps.1 > 0),
            lamps.0.max(1),
            lamps.1,
            lamps.2,
        ],
        lamp: [
            plan.sun_size / MAX_SUN_SIZE * MAX_LAMP_SIZE,
            plan.rays as f32,
            air_turn as f32,
            list.season.uniform(list.weather.snow)[1],
        ],
        air: {
            let air = AirRays::asked();
            [
                f32::from(u8::from(air.skip_hidden)),
                air.turns_from,
                0.0,
                0.0,
            ]
        },
    }
}

/// A u32 per pixel of a scene of `size`.
fn pixel_buffer(device: &wgpu::Device, label: &str, (width, height): (u32, u32)) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: u64::from(width.max(1)) * u64::from(height.max(1)) * 4,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

/// The 4-byte mask bound while there's none (the scene never reads it).
pub(super) fn stand_in(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("no ray traced shadows"),
        size: 4,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fogs_air_skips_hidden_rays_and_takes_turns_only_as_asked() {
        let default = AirRays::from_env(None, None);
        assert_eq!(
            default,
            AirRays {
                skip_hidden: true,
                turns_from: 0.0
            }
        );
        assert!(!AirRays::from_env(Some(" 0"), None).skip_hidden);
        assert!(AirRays::from_env(Some("1"), None).skip_hidden);
        assert_eq!(AirRays::from_env(None, Some("25")).turns_from, 25.0);
        for wrong in ["", "far", "-3", "0", "inf"] {
            assert_eq!(
                AirRays::from_env(None, Some(wrong)).turns_from,
                0.0,
                "{wrong}"
            );
        }
    }

    fn binds_the_scene(entries: &[wgpu::BindGroupLayoutEntry]) -> bool {
        entries
            .iter()
            .any(|entry| matches!(entry.ty, wgpu::BindingType::AccelerationStructure { .. }))
    }

    #[test]
    fn only_the_passes_that_trace_bind_the_ray_traced_scene() {
        // wgpu walks every instance of a scene for each pass that binds
        // it, so the two smoothing passes mustn't.
        assert!(binds_the_scene(&tracing_entries()));
        assert!(!binds_the_scene(&smoothing_entries()));
        assert!(!binds_the_scene(&fill_entries()));
        for entry in fill_entries() {
            assert!(
                tracing_entries().contains(&entry),
                "binding {}",
                entry.binding
            );
        }
        // What smoothing binds, the tracing passes bind at the same
        // places: one shader module declares them all.
        let tracing = tracing_entries();
        for entry in smoothing_entries() {
            assert!(tracing.contains(&entry), "binding {}", entry.binding);
        }
        let mut bindings: Vec<u32> = tracing.iter().map(|entry| entry.binding).collect();
        bindings.sort_unstable();
        assert_eq!(bindings, (0..=13).collect::<Vec<u32>>());
    }
}
