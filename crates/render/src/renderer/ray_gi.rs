//! Ray traced global illumination (RT2, `docs/rendering/ray-tracing.md`):
//! light probe volumes' probes traced with rays, a batch each frame, in
//! place of real-time GI's six drawn faces a probe (`realtime_gi.rs`).
//!
//! A compute pass (`ray_gi.wgsl`) traces each probe of the batch through
//! the ray traced scene (`ray_tracing.rs`, which keeps a color and glow for
//! each of its items while this is on), sums what the rays bring back into
//! the probe's spherical harmonics, blends them over what the probe had,
//! and writes them to a buffer of its own. A last small pass
//! (`ray_gi_scatter.wgsl`) writes those over the batch's places in the
//! light probes' buffer, which the frame's scene reads, so nothing comes
//! back to the CPU. Hits are lit by the probes as last updated, so light
//! bounces again with each update.
//!
//! Only a quarter of each batch is traced (RP2): the probes that have
//! moved or never been traced first, then each in turn. What each traced
//! ray found is kept (`cache`: a probe's place there is
//! `LightProbes::cache_slot`), and the rest of the batch is relit from it
//! with no rays at all, the sun by the shadow maps where they reach and the
//! lamps by what their rays found. So the light (sun, lamps, sky, bounce)
//! is as fresh as before for a quarter of the rays, and only moving things
//! wait for their probes' next trace. A lamp that has just come or moved
//! lights the probes with no shadow until it has stood still for half a
//! second (`LAMP_SETTLE_UPDATES`), so it doesn't flicker between traced and
//! relit probes.
//!
//! On a GPU without ray queries (or with Hardware ray tracing off) the
//! same pass traces its rays in software instead (RL3, `ray_soft.rs`): the
//! scene as BVHs in a storage buffer, walked by `ray_soft.wgsl`.
//!
//! Exists only while the setting is on and the GPU can run compute shaders
//! (`EffectiveGraphics::ray_traced_global_illumination`). The camera then
//! brings probes of its own (`light_probes.rs`), so it needs no light
//! probe volume; any drawn are traced too.

use std::num::NonZeroU64;

use glam::Vec3;

use crate::graphics::{EffectiveGraphics, RayTracedGlobalIllumination};

use super::LightRaw;
use super::light_probes::{CACHED_PROBES, LightProbes};
use super::ray_gi_budget::{Budget, budget};

/// The most probes in one batch: High's.
const MOST_PROBES: u32 = 512;

/// The most rays a probe has: High's. Must match `GI_MOST_RAYS` in
/// ray_gi.wgsl (checked by a test).
#[cfg(test)]
const MOST_RAYS: u32 = 256;

/// What's kept of each probe of a batch before it's written over its
/// place: its four coefficients, then its visibility (and where it was
/// moved). Must match
/// `GI_TRACED_ENTRIES` in ray_gi.wgsl and ray_gi_scatter.wgsl.
const TRACED_ENTRIES: u32 = 4 + super::light_probes::SEEN_ENTRIES;

/// The most of the frame's lamps a hit is lit by. Must match
/// `GI_MOST_LAMPS` in ray_gi.wgsl.
const MOST_LAMPS: usize = 16;

/// The lamps GI keeps apart, by what their shadows depend on: twice as many
/// as a hit is lit by, so lamps moving in and out of the nearest few keep
/// their places. One bit each of what a kept ray found.
const KEPT_LAMPS: usize = 32;

/// How many updates a lamp that has just come or moved lights the probes
/// with no shadow: the shader's `GI_LAMP_SETTLE`, which a test checks.
#[cfg(test)]
const LAMP_SETTLE_UPDATES: u32 = 30;

/// A batch entry's slot when it has no place in the cache. Must match
/// `GI_NO_SLOT` in ray_gi.wgsl.
const NO_SLOT: u32 = u32::MAX;

/// About how long, in seconds, a probe's light takes to settle after a
/// change (its blend over updates, as frames come at 60 a second).
const SETTLE_SECONDS: f32 = 0.5;

/// Must match `RayGi` in ray_gi.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct RayGiUniform {
    /// Probes traced in the batch, rays from each, this update's number,
    /// how many of the traced are near ones.
    counts: [u32; 4],
    /// How much of what a far probe had is kept, how far rays reach, how
    /// far shadow rays start off a hit, how much of what a near probe had
    /// is kept.
    settings: [f32; 4],
    /// Probes relit after the traced, how many of them are near ones, the
    /// cache's entries a probe, probes in the batch.
    relight: [u32; 4],
    /// Where the probes' visibility starts in the light probes' buffer, in
    /// its `vec4`s (0: none kept), then 1 if the rays move probes out of
    /// what they're inside; the rest unused.
    visibility: [u32; 4],
    /// Each of the frame's first lamps' places among the kept lamps.
    lamp_slots: [u32; MOST_LAMPS],
    /// The update from which that place has held that lamp as it is.
    lamp_since: [u32; MOST_LAMPS],
}

/// This frame's batch: its uniform, and the cache slots its traced probes
/// fill and where those stood (taken as kept once traced).
pub(super) struct Batch {
    uniform: RayGiUniform,
    filled: Vec<(u32, Vec3)>,
}

/// One of the lamps GI keeps apart (`KEPT_LAMPS`).
#[derive(Clone, Copy, Debug, Default)]
struct KeptLamp {
    /// What its shadows depend on (`lamp_key`); 0 for a free place.
    key: u64,
    /// The update it came in as it is.
    since: u32,
    /// The last update it was among the frame's lamps.
    seen: u32,
}

/// Where a cycle through the `len` probes from `start` is: the next to
/// trace, counted from `start`.
#[derive(Clone, Copy, Debug, Default)]
struct Cycle {
    next: u32,
}

impl Cycle {
    /// Up to `count` of the `len` numbers from `start` that `wanted` takes,
    /// going round from where it left off, looking at each at most once.
    /// The grids' own order is the cheapest to trace: neighbouring probes'
    /// rays share the card's caches, and spreading a frame's probes over the
    /// grid made software GI slower (`docs/rendering/ray-tracing.md`).
    fn take_where(
        &mut self,
        (start, len): (u32, u32),
        count: u32,
        mut wanted: impl FnMut(u32) -> bool,
    ) -> Vec<u32> {
        let mut taken = Vec::new();
        if len == 0 {
            return taken;
        }
        let mut at = self.next % len;
        for _ in 0..len {
            if taken.len() as u32 == count {
                break;
            }
            if wanted(start + at) {
                taken.push(start + at);
            }
            at = (at + 1) % len;
        }
        self.next = at;
        taken
    }
}

/// The scene a batch's rays are traced through: the hardware's TLAS (with
/// its items' colors and cut-outs' holes), or the software scene's buffer
/// (with its items' colors).
pub(super) enum GiScene<'a> {
    Hardware(
        &'a wgpu::Tlas,
        &'a wgpu::Buffer,
        &'a super::ray_cut_outs::CutOuts,
    ),
    Software(&'a wgpu::Buffer, &'a wgpu::Buffer),
}

/// The lamps GI keeps apart, as of update `updates`.
struct Lamps<'a> {
    lamps: &'a mut [KeptLamp; KEPT_LAMPS],
    updates: u32,
}

impl Lamps<'_> {
    /// Gives each of the frame's first lamps (`lights`) its place among
    /// the kept lamps, keeping the place of one that's as it was, and says
    /// for each its place and the update since which it's been there.
    fn keep(&mut self, lights: &[LightRaw]) -> ([u32; MOST_LAMPS], [u32; MOST_LAMPS]) {
        let mut slots = [0; MOST_LAMPS];
        let mut since = [self.updates; MOST_LAMPS];
        for (i, light) in lights.iter().take(MOST_LAMPS).enumerate() {
            let key = lamp_key(light);
            let place = match self.lamps.iter().position(|lamp| lamp.key == key) {
                Some(place) => place,
                None => {
                    // A free place, or the one seen longest ago, not one of
                    // this frame's.
                    let place = (0..KEPT_LAMPS)
                        .filter(|&place| !slots[..i].contains(&(place as u32)))
                        .min_by_key(|&place| {
                            let lamp = self.lamps[place];
                            (lamp.key != 0, lamp.seen)
                        })
                        .unwrap_or(0);
                    self.lamps[place] = KeptLamp {
                        key,
                        since: self.updates,
                        seen: self.updates,
                    };
                    place
                }
            };
            self.lamps[place].seen = self.updates;
            slots[i] = place as u32;
            since[i] = self.lamps[place].since;
        }
        (slots, since)
    }
}

/// The pass's pipeline and buffers.
pub(super) struct RayGlobalIllumination {
    /// Whether its rays are traced in software (RL3).
    pub(super) software: bool,
    /// The frame's bindings as a compute pass sees them, and their bind
    /// group (made again with the frame's).
    pub(super) frame_layout: wgpu::BindGroupLayout,
    pub(super) frame_group: Option<wgpu::BindGroup>,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
    /// Relighting from the cache, with no scene, and its bindings.
    relight_layout: wgpu::BindGroupLayout,
    relight: wgpu::ComputePipeline,
    /// Writing the batch over its places in the probes' buffer.
    scatter_layout: wgpu::BindGroupLayout,
    scatter: wgpu::ComputePipeline,
    uniform: wgpu::Buffer,
    /// Where each probe of the batch stands, its place and its slot.
    batch: wgpu::Buffer,
    /// What the pass found for each probe of the batch (its light, then its
    /// visibility), before it's written over its place.
    traced: wgpu::Buffer,
    /// What each kept probe's rays found when last traced, for so many rays
    /// a probe; made by `plan` for the setting's rays.
    cache: Option<(wgpu::Buffer, u32)>,
    /// Where each slot's probe stood when traced, as the cache holds it.
    kept: Vec<Option<Vec3>>,
    /// The lamps GI keeps apart.
    lamps: [KeptLamp; KEPT_LAMPS],
    /// The next near and far probes to trace and to relight.
    near: Cycle,
    far: Cycle,
    relight_near: Cycle,
    relight_far: Cycle,
    /// Batches so far, which dates what rays find.
    updates: u32,
    /// Probes traced and relit so far, for tests.
    pub(super) probes_traced: u64,
    pub(super) probes_relit: u64,
    /// The last batch's probes traced and relit, for `--bench`.
    last_batch: (u32, u32),
    /// The pass's GPU timing and what its batches cost
    /// (`ray_gi_budget.rs`): `None` until the first batch, then `None`
    /// inside on a device without timestamps.
    timing: Option<Option<Budget>>,
    /// A budget in milliseconds in place of the setting's, for tests.
    #[cfg(test)]
    pub(super) budget_ms: Option<f32>,
}

/// The frame's bindings the pass reads: its uniform, the sun's shadow maps,
/// its lamps, its sky, the light probes and the weather field (19, its
/// roofs keep the sky's light off what the rays hit under them: lighting.wgsl's
/// `surrounding_diffuse_roofed`). Only these: with all of the frame's
/// storage buffers, the pass's own and the cut-outs' would pass the default
/// limit of eight a stage. In software it has eight; with hardware rays
/// nine, so a device opened with ray queries asks for more
/// (`adapters::with_ray_queries`, `adapters::RAY_TRACED_STORAGE_BUFFERS`).
pub(super) const FRAME_BINDINGS: [u32; 9] = [0, 1, 2, 3, 10, 11, 12, 16, 19];

impl RayGlobalIllumination {
    /// `frame_entries` are the frame's bindings; those the pass reads
    /// ([`FRAME_BINDINGS`]) are made visible to it here. With `software`,
    /// its rays are traced in software (`ray_soft.rs`).
    pub(super) fn new(
        device: &wgpu::Device,
        frame_entries: &[wgpu::BindGroupLayoutEntry],
        software: bool,
    ) -> Self {
        let compute_entries: Vec<_> = frame_entries
            .iter()
            .filter(|entry| FRAME_BINDINGS.contains(&entry.binding))
            .map(|entry| wgpu::BindGroupLayoutEntry {
                visibility: entry.visibility | wgpu::ShaderStages::COMPUTE,
                ..*entry
            })
            .collect();
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame (ray traced GI)"),
            entries: &compute_entries,
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let storage = |read_only| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        // The scene: the TLAS, or the software scene's buffer.
        let scene = if software {
            entry(0, storage(true))
        } else {
            entry(
                0,
                wgpu::BindingType::AccelerationStructure {
                    vertex_return: false,
                },
            )
        };
        let mut entries = vec![
            scene,
            entry(
                1,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(size_of::<RayGiUniform>() as u64),
                },
            ),
            entry(2, storage(true)),
            entry(3, storage(true)),
            entry(4, storage(false)),
            entry(9, storage(false)),
        ];
        if !software {
            // Cut-outs' holes (LE7).
            entries.extend(super::ray_cut_outs::layout_entries(
                5,
                wgpu::ShaderStages::COMPUTE,
            ));
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ray traced GI"),
            entries: &entries,
        });
        let code = if software {
            super::gpu::RAY_GI_SOFTWARE_SHADER
        } else {
            super::gpu::RAY_GI_SHADER
        };
        let shader = super::gpu::shader_module(device, "ray traced GI", code);
        let compute = |label, layouts: &[Option<&wgpu::BindGroupLayout>], module, entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(
                    &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(label),
                        bind_group_layouts: layouts,
                        immediate_size: 0,
                    }),
                ),
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            })
        };
        let pipeline = compute(
            "ray traced GI",
            &[Some(&frame_layout), Some(&layout)],
            &shader,
            "cs_trace_probes",
        );
        let uniform_entry = |binding| {
            entry(
                binding,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )
        };
        let relight_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ray traced GI (relight)"),
            entries: &[
                uniform_entry(1),
                entry(2, storage(true)),
                entry(4, storage(false)),
                entry(9, storage(false)),
            ],
        });
        let relight = compute(
            "ray traced GI (relight)",
            &[Some(&frame_layout), Some(&relight_layout)],
            &shader,
            "cs_relight_probes",
        );
        let scatter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ray traced GI (scatter)"),
            entries: &[
                uniform_entry(0),
                entry(1, storage(true)),
                entry(2, storage(true)),
                entry(3, storage(false)),
            ],
        });
        let scatter_shader =
            device.create_shader_module(wgpu::include_wgsl!("../ray_gi_scatter.wgsl"));
        let scatter = compute(
            "ray traced GI (scatter)",
            &[Some(&scatter_layout)],
            &scatter_shader,
            "cs_scatter_probes",
        );
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            software,
            frame_layout,
            frame_group: None,
            layout,
            pipeline,
            relight_layout,
            relight,
            scatter_layout,
            scatter,
            uniform: buffer(
                "ray traced GI",
                size_of::<RayGiUniform>() as u64,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            ),
            batch: buffer(
                "ray traced GI batch",
                32 * u64::from(MOST_PROBES),
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            ),
            traced: buffer(
                "ray traced GI probes",
                16 * u64::from(TRACED_ENTRIES) * u64::from(MOST_PROBES),
                wgpu::BufferUsages::STORAGE,
            ),
            cache: None,
            kept: vec![None; CACHED_PROBES as usize],
            lamps: [KeptLamp::default(); KEPT_LAMPS],
            near: Cycle::default(),
            far: Cycle::default(),
            relight_near: Cycle::default(),
            relight_far: Cycle::default(),
            updates: 0,
            probes_traced: 0,
            probes_relit: 0,
            last_batch: (0, 0),
            timing: None,
            #[cfg(test)]
            budget_ms: None,
        }
    }

    /// The scale the last batch was given to fit its time budget (1:
    /// whole), for tests and [`crate::GiStats`].
    pub(super) fn last_scale(&self) -> f32 {
        self.timing
            .as_ref()
            .and_then(Option::as_ref)
            .map_or(1.0, |timing| timing.last_scale)
    }

    /// How much of the setting's batch to draw this frame: what fits its
    /// time budget by what batches have cost (`ray_gi_budget.rs`), or all
    /// of it where the pass can't be timed.
    fn scale(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        setting: RayTracedGlobalIllumination,
        (traced, relit): (u32, u32),
    ) -> f32 {
        let timing = self
            .timing
            .get_or_insert_with(|| Budget::new(device, queue));
        let Some(timing) = timing else {
            return 1.0;
        };
        timing.collect(device);
        let ms = budget(setting);
        #[cfg(test)]
        let ms = self.budget_ms.or(ms);
        let scale = ms.map_or(1.0, |ms| timing.costs.scale(ms, traced, relit));
        timing.last_scale = scale;
        scale
    }

    /// Picks this frame's batch of `probes` for `graphics`' setting, with
    /// `lights` the frame's lamps, and writes where they stand: `None` when
    /// there are none. A quarter of it is traced: first probes whose rays
    /// aren't kept for where they stand now (moved in, or never traced),
    /// then each in turn; the rest is relit from what their rays found.
    /// With far probes too, half of each is near ones, so the camera's
    /// finest grid and the bakes keep up while the coarser grids around
    /// them, which hold many more probes, are updated more slowly.
    pub(super) fn plan(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (probes, lights): (&LightProbes, &[LightRaw]),
        graphics: &EffectiveGraphics,
    ) -> Option<Batch> {
        let total = probes.count();
        let setting = graphics.ray_traced_global_illumination;
        let count = setting.probes_per_frame().min(total).min(MOST_PROBES);
        if count == 0 {
            return None;
        }
        let rays = setting.rays();
        if self.cache.as_ref().is_none_or(|&(_, kept)| kept != rays) {
            self.cache = Some((cache_buffer(device, rays), rays));
            self.kept.fill(None);
        }
        // Each probe with a place in the cache, and whether what's kept
        // there is for where it stands now.
        let mut slotted = Vec::new();
        probes.cached_probes(|index, point, slot| {
            let fresh = self.kept[slot as usize] == Some(point);
            slotted.push((index, point, slot, fresh));
        });
        // Fewer traced once none waits to be traced where it stands
        // (`probes_traced_at_rest`).
        let waiting = slotted.iter().any(|&(.., fresh)| !fresh);
        let whole_traced = if waiting || full_trace_at_rest() {
            setting.probes_traced_per_frame()
        } else {
            setting.probes_traced_at_rest()
        };
        // Held to the setting's time on the GPU: a costly part of the
        // scene makes the batch smaller rather than the frame longer.
        let whole_traced = whole_traced.clamp(1, count);
        let scale = self.scale(
            (device, queue),
            setting,
            (whole_traced, count - whole_traced),
        );
        let count = ((count as f32 * scale).ceil() as u32).clamp(1, count);
        self.updates = self.updates.wrapping_add(1);
        let (lamp_slots, lamp_since) = Lamps {
            lamps: &mut self.lamps,
            updates: self.updates,
        }
        .keep(lights);

        let near = probes.near_count().min(total);
        let far = total - near;
        let is_near = |index: u32| index < near;
        let trace_count = ((whole_traced as f32 * scale).ceil() as u32).clamp(1, count);
        let mut traced: Vec<u32> = slotted
            .iter()
            .filter(|&&(.., fresh)| !fresh)
            .map(|&(index, ..)| index)
            .take(trace_count as usize)
            .collect();
        let left = trace_count - traced.len() as u32;
        if left > 0 {
            let near_left = if far == 0 { left } else { left / 2 };
            let picked = |cycle: &mut Cycle, run, count, traced: &mut Vec<u32>| {
                let more = cycle.take_where(run, count, |index| !traced.contains(&index));
                traced.extend(more);
            };
            picked(&mut self.near, (0, near), near_left.min(near), &mut traced);
            let far_left = trace_count - traced.len() as u32;
            picked(&mut self.far, (near, far), far_left.min(far), &mut traced);
        }
        // Near ones first: the pass tells them apart by their place in it.
        traced.sort_by_key(|&index| !is_near(index));
        let near_traced = traced.iter().filter(|&&index| is_near(index)).count() as u32;

        // Relit: those kept for where they stand, not traced this frame.
        let traced_now: rustc_hash::FxHashSet<u32> = traced.iter().copied().collect();
        let relit_count = count - traced.len() as u32;
        let relightable: Vec<usize> = slotted
            .iter()
            .enumerate()
            .filter(|&(_, &(index, _, _, fresh))| fresh && !traced_now.contains(&index))
            .map(|(at, _)| at)
            .collect();
        let near_relightable = relightable
            .iter()
            .take_while(|&&at| is_near(slotted[at].0))
            .count() as u32;
        let far_relightable = relightable.len() as u32 - near_relightable;
        // Half the batch's updates go to near probes, as many relit as
        // weren't traced (while the trace fills far grids, the near ones
        // still come round as often).
        let near_relit = if far_relightable == 0 {
            relit_count
        } else {
            (count / 2).saturating_sub(near_traced).min(relit_count)
        }
        .min(near_relightable);
        let mut relit: Vec<usize> = self
            .relight_near
            .take_where((0, near_relightable), near_relit, |_| true)
            .into_iter()
            .map(|at| relightable[at as usize])
            .collect();
        let near_relit = relit.len() as u32;
        let far_relit = (relit_count - near_relit).min(far_relightable);
        relit.extend(
            self.relight_far
                .take_where((near_relightable, far_relightable), far_relit, |_| true)
                .into_iter()
                .map(|at| relightable[at as usize]),
        );

        // `slotted` is in the probes' order.
        let slot_of = |index: u32| {
            let at = slotted.binary_search_by_key(&index, |&(at, ..)| at).ok()?;
            let (_, point, slot, _) = slotted[at];
            Some((point, slot))
        };
        let mut standing = Vec::with_capacity(2 * (traced.len() + relit.len()));
        let mut filled = Vec::new();
        for &index in &traced {
            let (point, slot) = match slot_of(index) {
                Some((point, slot)) => {
                    filled.push((slot, point));
                    (point, slot)
                }
                None => (probes.point(index).unwrap_or_default(), NO_SLOT),
            };
            let spacing = probes.spacing(index).unwrap_or(1.0);
            standing.push([point.x, point.y, point.z, f32::from_bits(index)]);
            standing.push([f32::from_bits(slot), spacing, 0.0, 0.0]);
        }
        for &at in &relit {
            let (index, point, slot, _) = slotted[at];
            let spacing = probes.spacing(index).unwrap_or(1.0);
            standing.push([point.x, point.y, point.z, f32::from_bits(index)]);
            standing.push([f32::from_bits(slot), spacing, 0.0, 0.0]);
        }
        queue.write_buffer(&self.batch, 0, bytemuck::cast_slice(&standing));
        let updated = |traced: u32, relit: u32| traced + relit;
        let near_updates = updated(near_traced, near_relit);
        let far_updates = updated(
            traced.len() as u32 - near_traced,
            relit.len() as u32 - near_relit,
        );
        let batch = (traced.len() + relit.len()) as u32;
        let batch = Batch {
            uniform: RayGiUniform {
                counts: [traced.len() as u32, rays, self.updates, near_traced],
                settings: [
                    keep(far_updates, far),
                    graphics.ray_tracing_distance,
                    0.05,
                    keep(near_updates, near),
                ],
                relight: [relit.len() as u32, near_relit, rays + 2, batch],
                visibility: [
                    probes.visibility_first(),
                    u32::from(probes.relocates()),
                    0,
                    0,
                ],
                lamp_slots,
                lamp_since,
            },
            filled,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&batch.uniform));
        Some(batch)
    }

    /// Records tracing and relighting `batch` (`scene` is what its rays
    /// are traced through) and writing it over its places in `probes`'
    /// buffer, into `encoder`. Does nothing until the frame's bindings are
    /// made (`frame_group`), or with a scene of the other kind than the
    /// pass was made for.
    pub(super) fn trace(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        scene: GiScene,
        batch: &Batch,
        probes: &LightProbes,
    ) -> bool {
        let (Some(frame_group), Some((cache, _))) = (&self.frame_group, &self.cache) else {
            return false;
        };
        let (scene, surfaces, cut_outs) = match scene {
            GiScene::Hardware(tlas, surfaces, cut_outs) if !self.software => {
                (tlas.as_binding(), surfaces, Some(cut_outs))
            }
            GiScene::Software(scene, surfaces) if self.software => {
                (scene.as_entire_binding(), surfaces, None)
            }
            _ => return false,
        };
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let mut entries = vec![
            entry(0, scene),
            entry(1, self.uniform.as_entire_binding()),
            entry(2, self.batch.as_entire_binding()),
            entry(3, surfaces.as_entire_binding()),
            entry(4, self.traced.as_entire_binding()),
            entry(9, cache.as_entire_binding()),
        ];
        if let Some(cut_outs) = cut_outs {
            entries.extend(cut_outs.entries(5));
        }
        let group = |label, layout, entries: &[wgpu::BindGroupEntry]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries,
            })
        };
        let traced = batch.uniform.counts[0];
        let relit = batch.uniform.relight[0];
        let trace_group = group("ray traced GI", &self.layout, &entries);
        let relight_group = group(
            "ray traced GI (relight)",
            &self.relight_layout,
            &[
                entry(1, self.uniform.as_entire_binding()),
                entry(2, self.batch.as_entire_binding()),
                entry(4, self.traced.as_entire_binding()),
                entry(9, cache.as_entire_binding()),
            ],
        );
        let scatter_group = group(
            "ray traced GI (scatter)",
            &self.scatter_layout,
            &[
                entry(0, self.uniform.as_entire_binding()),
                entry(1, self.batch.as_entire_binding()),
                entry(2, self.traced.as_entire_binding()),
                entry(3, probes.buffer().as_entire_binding()),
            ],
        );
        // The trace and the relight in passes of their own, each timed
        // where the pass can be (`ray_gi_budget.rs`).
        let slot = self
            .timing
            .as_mut()
            .and_then(Option::as_mut)
            .and_then(|timing| timing.stamps(traced, relit));
        let timing = self.timing.as_ref().and_then(Option::as_ref);
        let writes = |which| Some(timing?.writes(slot?, which));
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("ray traced GI"),
                timestamp_writes: writes(0),
            });
            if traced > 0 {
                pass.set_bind_group(0, frame_group, &[]);
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(1, &trace_group, &[]);
                pass.dispatch_workgroups(traced, 1, 1);
            }
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("ray traced GI (relight)"),
                timestamp_writes: writes(1),
            });
            if relit > 0 {
                pass.set_bind_group(0, frame_group, &[]);
                pass.set_pipeline(&self.relight);
                pass.set_bind_group(1, &relight_group, &[]);
                pass.dispatch_workgroups(relit, 1, 1);
            }
        }
        if let (Some(Some(timing)), Some(slot)) = (&mut self.timing, slot) {
            timing.resolve(encoder, slot);
        }
        {
            // A pass of its own, once both have read the probes as they
            // were: it writes the buffer they read.
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("ray traced GI (scatter)"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.scatter);
            pass.set_bind_group(0, &scatter_group, &[]);
            pass.dispatch_workgroups(batch.uniform.relight[3].div_ceil(64), 1, 1);
        }
        for &(slot, point) in &batch.filled {
            self.kept[slot as usize] = Some(point);
        }
        self.probes_traced += u64::from(traced);
        self.probes_relit += u64::from(relit);
        self.last_batch = (traced, relit);
        true
    }

    /// The last batch and what the pass last measured, for
    /// [`crate::GiStats`]; the software scene's part is left as it is.
    pub(super) fn stats(&self, stats: &mut crate::GiStats) {
        let timing = self.timing.as_ref().and_then(Option::as_ref);
        let time = |ms: f32| {
            (ms.is_finite() && ms >= 0.0).then(|| std::time::Duration::from_secs_f32(ms / 1000.0))
        };
        (stats.traced, stats.relit) = self.last_batch;
        stats.scale = self.last_scale();
        if let Some((trace, relight)) = timing.and_then(|timing| timing.last_ms) {
            stats.trace_time = time(trace);
            stats.relight_time = time(relight);
        }
    }

    /// Bytes of its buffers.
    pub(super) fn bytes(&self) -> u64 {
        let cache = self.cache.as_ref().map_or(0, |(cache, _)| cache.size());
        self.batch.size() + self.traced.size() + self.uniform.size() + cache
    }
}

/// The cache of what kept probes' rays find, for `rays` rays a probe: a
/// probe's two entries of where it stood, then one a ray (ray_gi.wgsl's
/// `gi_cache`). High's is about 42 MB.
fn cache_buffer(device: &wgpu::Device, rays: u32) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ray traced GI cache"),
        size: 16 * u64::from(rays + 2) * u64::from(CACHED_PROBES),
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

/// What a lamp's shadows on the probes depend on, as one number: where it
/// stands, how far it reaches, which way it points, its cone and its
/// rectangle, and whether it casts shadows. Not its color or brightness, so
/// a flickering lamp keeps what its rays found. Never 0.
fn lamp_key(light: &LightRaw) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = rustc_hash::FxHasher::default();
    let casts = light.shadow[2] > 0.5;
    for value in light
        .position_range
        .iter()
        .chain(&light.direction_inner)
        .chain(&light.rect)
        .chain(&light.radiance_cone[3..])
    {
        value.to_bits().hash(&mut hasher);
    }
    casts.hash(&mut hasher);
    hasher.finish().max(1)
}

/// Whether `graphics` asks for ray traced GI (which it keeps only where
/// the GPU can trace rays, in hardware or in software).
pub(super) fn wanted(graphics: &EffectiveGraphics) -> bool {
    graphics.ray_traced_global_illumination != RayTracedGlobalIllumination::Off
}

/// Whether `AXCENITY_GI_FULL_TRACE_AT_REST=1` asks for as many probes
/// traced at rest as while they wait (64 at Medium, as before
/// 2026-12-30), read once: to compare.
fn full_trace_at_rest() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        std::env::var_os("AXCENITY_GI_FULL_TRACE_AT_REST").is_some_and(|v| v == "1")
    })
}

/// Whether ray traced GI is drawn with `graphics` for `probes` light probes.
pub(super) fn traced(graphics: &EffectiveGraphics, probes: u32) -> bool {
    wanted(graphics) && probes > 0
}

/// How much of what a probe had is kept when `count` of `total` probes are
/// traced each frame: each is traced every `total / count` frames, so it
/// keeps less the rarer that is, settling in about [`SETTLE_SECONDS`]
/// either way (and never keeping more than 92%, so it always moves).
fn keep(count: u32, total: u32) -> f32 {
    let frames_between = total as f32 / count.max(1) as f32;
    let updates_to_settle = (SETTLE_SECONDS * 60.0 / frames_between).max(1e-3);
    (-1.0 / updates_to_settle).exp().min(0.92)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_probe_traced_every_frame_keeps_most_of_its_light_and_a_rare_one_little() {
        let every_frame = keep(64, 64);
        assert!((0.9..=0.92).contains(&every_frame), "{every_frame}");
        // Traced once every 4 seconds: long settled by its next update.
        let rare = keep(32, 32 * 240);
        assert!(rare < 0.01, "{rare}");
        assert!(keep(32, 100) > keep(32, 1000));
    }

    #[test]
    fn a_cycle_goes_round_its_own_probes_taking_only_those_wanted() {
        let mut far = Cycle::default();
        let all = |_| true;
        assert_eq!(
            far.take_where((100, 10), 6, all),
            [100, 101, 102, 103, 104, 105]
        );
        assert_eq!(
            far.take_where((100, 10), 6, all),
            [106, 107, 108, 109, 100, 101]
        );
        let odd = |index: u32| index % 2 == 1;
        assert_eq!(far.take_where((100, 10), 3, odd), [103, 105, 107]);
        assert_eq!(
            far.take_where((100, 10), 20, odd),
            [109, 101, 103, 105, 107],
            "each looked at once"
        );
        assert!(far.take_where((100, 0), 6, all).is_empty(), "none to take");
    }

    #[test]
    fn a_lamp_keeps_its_place_while_it_stays_as_it_was() {
        let lamp = |x: f32| LightRaw {
            position_range: [x, 2.0, 0.0, 10.0],
            radiance_cone: [1.0, 1.0, 1.0, -2.0],
            direction_inner: [0.0; 4],
            shadow: [0.0, 0.1, 1.0, 0.0],
            rect: [0.0; 4],
        };
        let mut lamps = [KeptLamp::default(); KEPT_LAMPS];
        let mut updates = 1;
        let mut keep = |lights: &[LightRaw]| {
            let mut gi = Lamps {
                lamps: &mut lamps,
                updates,
            };
            updates += 1;
            gi.keep(lights)
        };
        let (slots, since) = keep(&[lamp(0.0), lamp(5.0)]);
        assert_ne!(slots[0], slots[1]);
        assert_eq!(&since[..2], &[1, 1]);
        // Brighter and the other way round in the frame's order: the same.
        let mut brighter = lamp(5.0);
        brighter.radiance_cone[0] = 9.0;
        let (again, since) = keep(&[brighter, lamp(0.0)]);
        assert_eq!([again[0], again[1]], [slots[1], slots[0]]);
        assert_eq!(&since[..2], &[1, 1], "still as they were");
        // Moved: a place of its own, from now.
        let (moved, since) = keep(&[lamp(0.0), lamp(6.0)]);
        assert_eq!(moved[0], slots[0]);
        assert!(moved[1] != slots[0] && moved[1] != slots[1]);
        assert_eq!(&since[..2], &[1, 3]);
    }

    /// The constants the shaders must match.
    #[test]
    fn the_shaders_agree_on_their_constants() {
        let shader = include_str!("../ray_gi.wgsl");
        assert!(shader.contains(&format!("GI_LAMP_SETTLE: u32 = {LAMP_SETTLE_UPDATES}u;")));
        assert!(shader.contains(&format!("GI_MOST_LAMPS: u32 = {MOST_LAMPS}u;")));
        assert!(shader.contains("GI_NO_SLOT: u32 = 0xffffffffu;") && NO_SLOT == u32::MAX);
        assert!(shader.contains(&format!("GI_MOST_RAYS: u32 = {MOST_RAYS}u;")));
        for setting in [
            RayTracedGlobalIllumination::Low,
            RayTracedGlobalIllumination::Medium,
            RayTracedGlobalIllumination::High,
        ] {
            assert!(setting.rays() <= MOST_RAYS, "{setting:?}");
        }
        let traced = format!("GI_TRACED_ENTRIES: u32 = {TRACED_ENTRIES}u;");
        assert!(shader.contains(&traced));
        assert!(include_str!("../ray_gi_scatter.wgsl").contains(&traced));
        let seen = super::super::light_probes::SEEN_ENTRIES;
        assert!(
            include_str!("../lighting.wgsl")
                .contains(&format!("PROBE_SEEN_ENTRIES: u32 = {seen}u;"))
        );
        assert!(
            include_str!("../ray_gi_scatter.wgsl")
                .contains(&format!("SEEN_ENTRIES: u32 = {seen}u;"))
        );
        assert_eq!(size_of::<RayGiUniform>(), 16 * 4 + 4 * 2 * MOST_LAMPS);
    }

    /// Both ways of tracing compile, with both passes, and the last step.
    #[test]
    fn the_passes_shaders_are_valid() {
        let shaders = [
            super::super::gpu::RAY_GI_SHADER,
            super::super::gpu::RAY_GI_SOFTWARE_SHADER,
            include_str!("../ray_gi_scatter.wgsl"),
        ];
        for source in shaders {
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
}
