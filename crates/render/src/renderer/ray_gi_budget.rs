//! Ray traced GI's time budget (`docs/rendering/ray-tracing.md`, "Time
//! budget"): the pass times itself on the GPU, and when tracing and
//! relighting its batch took longer than its setting allows, the next
//! batches are made smaller, so a costly part of the scene no longer makes
//! a costly frame.
//!
//! A probe's rays cost what the part of the scene they walk costs: in
//! software, Desert Homestead's porch had its GI pass go from 1.6 to 7.7 ms
//! and back every 32 frames, as the trace went round the camera's finest
//! grid (2026-12-01). Spreading a frame's probes over the grid took that
//! saw-tooth away but made every frame cost about its peak, since
//! neighbouring probes' rays share the card's caches. So the grid's order
//! stays, and the batch's size follows what it costs instead: each frame's
//! trace and relight are timed apart (two timestamps around each of their
//! compute passes, read back a frame or two later without waiting), each
//! one's cost is kept as moving averages, and the next batch is scaled to
//! what fits [`budget`]: never below an eighth of the setting's, so the
//! light still keeps up, only slower.
//!
//! A pass's time isn't always its probes' (PC, 2026-12-22): software GI in
//! Overgrown Street took about 7 ms with an eighth of its probes as with
//! all of them (a trace waits on its slowest rays), so scaling by the time
//! a probe took shrank the batch to an eighth for 2 ms of 9.6. Each pass's
//! times are fitted against its batches' sizes too (`Cost::parts`), and a
//! part that doesn't follow them comes off the budget first, the probes
//! keeping at least half of it.
//!
//! Only on a device with timestamps (`Features::TIMESTAMP_QUERY`, which the
//! renderer asks for where the GPU has it); otherwise every batch is the
//! setting's. `AXCENITY_GI_BUDGET_MS=<ms>` sets the budget, and 0 turns it
//! off, to compare.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::graphics::RayTracedGlobalIllumination;

/// Batches being timed at once: each is read a frame or two after it's
/// drawn, and a frame with none free goes untimed.
const SLOTS: usize = 3;

/// Timestamps a batch: before and after its trace, then its relight.
const STAMPS: u32 = 4;

/// A resolved batch's place in the resolve buffer: queries resolve to
/// 256-byte boundaries.
const RESOLVE_STRIDE: u64 = 256;

/// How much of each new measure a cost's moving average takes.
const BLEND: f32 = 0.3;

/// The least a batch is scaled to.
pub(super) const LEAST_SCALE: f32 = 0.125;

/// A slot's readback: not asked for yet, being mapped, mapped, or failed.
const IDLE: u8 = 0;
const MAPPING: u8 = 1;
const MAPPED: u8 = 2;
const FAILED: u8 = 3;

/// How long, in milliseconds, ray traced GI's pass may take a frame at
/// `setting`, or `None` when it isn't held to a budget (off, or
/// `AXCENITY_GI_BUDGET_MS=0`). High's is its share of the owner's 1.5 ms
/// rule for GI and what it needs besides (2026-11-29), plus half again.
pub(super) fn budget(setting: RayTracedGlobalIllumination) -> Option<f32> {
    static CHOSEN: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let chosen = *CHOSEN.get_or_init(|| {
        std::env::var("AXCENITY_GI_BUDGET_MS")
            .ok()
            .and_then(|ms| ms.trim().parse::<f32>().ok())
    });
    let ms = match chosen {
        Some(ms) => ms,
        None => match setting {
            RayTracedGlobalIllumination::Off => 0.0,
            RayTracedGlobalIllumination::Low => 0.5,
            RayTracedGlobalIllumination::Medium => 1.0,
            RayTracedGlobalIllumination::High => 2.0,
        },
    };
    (ms > 0.0 && setting != RayTracedGlobalIllumination::Off).then_some(ms)
}

/// How much of each new measure the fits of cost against count take:
/// slower than [`BLEND`], since one fit needs batches of a few sizes.
const FIT_BLEND: f32 = 0.1;

/// The least spread of the batch sizes a fit has seen (as a share of
/// their mean) for it to tell a pass's fixed part from its probes'.
const LEAST_SPREAD: f32 = 0.1;

/// How much of the budget a batch's probes may still take where the
/// pass's fixed part alone takes most of it: shrinking the batch further
/// would only update the probes less often, for little time.
const LEAST_SHARE: f32 = 0.5;

/// What one pass (trace or relight) has cost: as a cost a probe, and as a
/// part that doesn't follow how many probes it has plus a cost a probe, by
/// moving averages of its batches' sizes and times (a least-squares line).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Cost {
    /// Milliseconds a probe, the time over the count.
    pub(super) each: Option<f32>,
    /// The fit's averages: count, time, count², count × time.
    count: f32,
    ms: f32,
    count_squared: f32,
    count_ms: f32,
}

impl Cost {
    fn add(&mut self, count: u32, ms: f32) {
        if count == 0 || !ms.is_finite() || ms < 0.0 {
            return;
        }
        let n = count as f32;
        let each = ms / n;
        match self.each {
            None => {
                self.each = Some(each);
                (self.count, self.ms, self.count_squared, self.count_ms) = (n, ms, n * n, n * ms);
            }
            Some(old) => {
                self.each = Some(old + (each - old) * BLEND);
                let blend =
                    |average: &mut f32, value: f32| *average += (value - *average) * FIT_BLEND;
                blend(&mut self.count, n);
                blend(&mut self.ms, ms);
                blend(&mut self.count_squared, n * n);
                blend(&mut self.count_ms, n * ms);
            }
        }
    }

    /// Its fixed part and its cost a probe, in milliseconds: from the fit
    /// once it has seen batches of different sizes (neither below 0),
    /// otherwise none and `each`.
    pub(super) fn parts(&self) -> (f32, f32) {
        let Some(each) = self.each else {
            return (0.0, 0.0);
        };
        let spread = self.count_squared - self.count * self.count;
        if spread <= (LEAST_SPREAD * self.count).powi(2) {
            return (0.0, each);
        }
        let slope = ((self.count_ms - self.count * self.ms) / spread).max(0.0);
        let fixed = (self.ms - slope * self.count).clamp(0.0, self.ms.max(0.0));
        // What's left over the line's fixed part, a probe of the mean batch.
        let slope = if self.count > 0.0 {
            (self.ms - fixed) / self.count
        } else {
            slope
        };
        (fixed, slope)
    }
}

/// What a batch's two passes cost, traced and relit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Costs {
    pub(super) traced: Cost,
    pub(super) relit: Cost,
}

impl Costs {
    /// Takes in a batch of `traced` and `relit` probes measured at
    /// `traced_ms` and `relit_ms`.
    fn add(&mut self, (traced, traced_ms): (u32, f32), (relit, relit_ms): (u32, f32)) {
        self.traced.add(traced, traced_ms);
        self.relit.add(relit, relit_ms);
    }

    /// How much of a batch of `traced` and `relit` probes fits `budget`
    /// milliseconds: 1 while it all does (or nothing's measured yet), and
    /// never below [`LEAST_SCALE`]. The passes' fixed parts (a software
    /// trace waits on its slowest rays however few probes it has) come off
    /// the budget first, but the probes keep at least [`LEAST_SHARE`] of it.
    pub(super) fn scale(&self, budget: f32, traced: u32, relit: u32) -> f32 {
        let (traced_fixed, traced_each) = self.traced.parts();
        let (relit_fixed, relit_each) = self.relit.parts();
        let fixed = traced_fixed + relit_fixed;
        let probes = traced_each * traced as f32 + relit_each * relit as f32;
        if fixed + probes <= budget || probes <= 0.0 {
            return 1.0;
        }
        let left = (budget - fixed).max(LEAST_SHARE * budget);
        (left / probes).clamp(LEAST_SCALE, 1.0)
    }
}

/// One batch being timed.
struct Slot {
    /// Where its four timestamps come back to the CPU.
    readback: wgpu::Buffer,
    state: Arc<AtomicU8>,
    /// Its traced and relit probes, while it's on its way back.
    counts: Option<(u32, u32)>,
    /// Whether it was drawn but not yet asked to be mapped: it is the
    /// frame after, once the frame that drew it has gone to the GPU.
    drawn: bool,
}

/// The GPU timing of the pass and the costs it has found.
pub(super) struct Budget {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    slots: Vec<Slot>,
    /// Nanoseconds a timestamp tick.
    period: f32,
    pub(super) costs: Costs,
    /// The scale the last batch was given, for tests and `--bench`.
    pub(super) last_scale: f32,
    /// The last measured batch's trace and relight, in milliseconds, for
    /// `--bench`.
    pub(super) last_ms: Option<(f32, f32)>,
}

impl Budget {
    /// The pass's timing, or `None` on a device without timestamps.
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("ray traced GI timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: STAMPS * SLOTS as u32,
            }),
            resolve: buffer(
                "ray traced GI timestamps resolve",
                RESOLVE_STRIDE * SLOTS as u64,
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            slots: (0..SLOTS)
                .map(|_| Slot {
                    readback: buffer(
                        "ray traced GI timestamps readback",
                        8 * u64::from(STAMPS),
                        wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    ),
                    state: Arc::new(AtomicU8::new(IDLE)),
                    counts: None,
                    drawn: false,
                })
                .collect(),
            period: queue.get_timestamp_period(),
            costs: Costs::default(),
            last_scale: 1.0,
            last_ms: None,
        })
    }

    /// Asks for the last frame's batch to be mapped (its frame has gone to
    /// the GPU since), and takes in every batch whose times have come back,
    /// without waiting for the GPU. Call it once a frame, before planning.
    pub(super) fn collect(&mut self, device: &wgpu::Device) {
        let _ = device.poll(wgpu::PollType::Poll);
        for slot in &mut self.slots {
            if slot.drawn {
                slot.drawn = false;
                slot.state.store(MAPPING, Ordering::Release);
                let state = Arc::clone(&slot.state);
                crate::gpu_lock::map_async(
                    slot.readback.slice(..),
                    wgpu::MapMode::Read,
                    move |result| {
                        let done = if result.is_ok() { MAPPED } else { FAILED };
                        state.store(done, Ordering::Release);
                    },
                );
                continue;
            }
            match slot.state.load(Ordering::Acquire) {
                MAPPED => {
                    let ticks: Vec<u64> = {
                        match slot.readback.slice(..).get_mapped_range() {
                            Ok(range) => bytemuck::cast_slice(&range).to_vec(),
                            Err(_) => vec![0; STAMPS as usize],
                        }
                    };
                    slot.readback.unmap();
                    let ms = |from: u64, to: u64| {
                        (to.checked_sub(from))
                            .map_or(-1.0, |ticks| ticks as f32 * self.period / 1_000_000.0)
                    };
                    if let Some((traced, relit)) = slot.counts.take() {
                        let (trace_ms, relight_ms) =
                            (ms(ticks[0], ticks[1]), ms(ticks[2], ticks[3]));
                        self.costs.add((traced, trace_ms), (relit, relight_ms));
                        self.last_ms = Some((trace_ms, relight_ms));
                    }
                    slot.state.store(IDLE, Ordering::Release);
                }
                FAILED => {
                    slot.counts = None;
                    slot.state.store(IDLE, Ordering::Release);
                }
                _ => {}
            }
        }
    }

    /// A free slot for a batch of `traced` and `relit` probes drawn this
    /// frame, if there's one free (else it goes untimed): its passes take
    /// [`Self::writes`], then [`Self::resolve`] once they're recorded.
    pub(super) fn stamps(&mut self, traced: u32, relit: u32) -> Option<usize> {
        let free = self
            .slots
            .iter()
            .position(|slot| !slot.drawn && slot.state.load(Ordering::Acquire) == IDLE)?;
        self.slots[free].counts = Some((traced, relit));
        Some(free)
    }

    /// Slot `slot`'s timestamps for the trace's pass (`which` 0) or the
    /// relight's (1).
    pub(super) fn writes(&self, slot: usize, which: u32) -> wgpu::ComputePassTimestampWrites<'_> {
        let first = STAMPS * slot as u32 + 2 * which;
        wgpu::ComputePassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(first),
            end_of_pass_write_index: Some(first + 1),
        }
    }

    /// Records copying slot `slot`'s timestamps to where they're read.
    pub(super) fn resolve(&mut self, encoder: &mut wgpu::CommandEncoder, slot: usize) {
        let first = STAMPS * slot as u32;
        let at = RESOLVE_STRIDE * slot as u64;
        encoder.resolve_query_set(&self.queries, first..first + STAMPS, &self.resolve, at);
        let readback = &self.slots[slot].readback;
        encoder.copy_buffer_to_buffer(&self.resolve, at, readback, 0, readback.size());
        self.slots[slot].drawn = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_that_fits_its_budget_is_drawn_whole() {
        let mut costs = Costs::default();
        assert_eq!(costs.scale(1.0, 64, 192), 1.0, "nothing measured yet");
        // 64 traced in 0.32 ms, 192 relit in 0.38: 0.7 ms.
        costs.add((64, 0.32), (192, 0.384));
        assert_eq!(costs.scale(1.0, 64, 192), 1.0);
    }

    #[test]
    fn a_costly_batch_is_scaled_to_its_budget_but_not_below_an_eighth() {
        let mut costs = Costs::default();
        // The porch's slow run: 64 traced in 6 ms, 192 relit in 0.5.
        costs.add((64, 6.0), (192, 0.5));
        let scale = costs.scale(1.0, 64, 192);
        assert!((scale - 1.0 / 6.5).abs() < 1e-4, "{scale}");
        costs.add((64, 600.0), (192, 0.5));
        assert_eq!(costs.scale(1.0, 64, 192), LEAST_SCALE);
    }

    #[test]
    fn a_cost_follows_its_measures_smoothly_and_skips_empty_ones() {
        let mut costs = Costs::default();
        costs.add((10, 1.0), (0, 5.0));
        assert_eq!(costs.traced.each, Some(0.1));
        assert_eq!(costs.relit.each, None, "no probes relit: nothing learnt");
        costs.add((10, 2.0), (0, 0.0));
        let traced = costs.traced.each.unwrap();
        assert!((traced - (0.1 + 0.1 * BLEND)).abs() < 1e-6, "{traced}");
        costs.add((10, -1.0), (0, 0.0));
        assert_eq!(
            costs.traced.each,
            Some(traced),
            "a broken measure is left out"
        );
        // Batches all the same size: no fixed part can be told apart.
        assert_eq!(costs.traced.parts().0, 0.0);
    }

    /// Software GI in Overgrown Street (PC, 2026-12-22): the pass took
    /// about 7 ms however few probes it had, so scaling by the time a probe
    /// took the batch down to an eighth for 2 ms of 9.6. Once batches of a
    /// few sizes show it, the fixed part comes off and the probes keep half
    /// the budget.
    #[test]
    fn a_pass_whose_time_doesnt_follow_its_probes_isnt_shrunk_to_nothing() {
        let mut costs = Costs::default();
        for _ in 0..200 {
            for traced in [64, 32, 16, 8] {
                // 7 ms, plus 0.04 ms a probe.
                costs.add((traced, 7.0 + 0.04 * traced as f32), (0, 0.0));
            }
        }
        let (fixed, each) = costs.traced.parts();
        assert!(
            (fixed - 7.0).abs() < 0.05 && (each - 0.04).abs() < 0.002,
            "{fixed} {each}"
        );
        // Half the 1 ms budget over 64 probes at 0.04: about 0.2.
        let scale = costs.scale(1.0, 64, 0);
        assert!((scale - 0.5 / 2.56).abs() < 0.01, "{scale}");
        // A pass with no fixed part is still scaled by its probes' time.
        let mut plain = Costs::default();
        for _ in 0..200 {
            for traced in [64, 32] {
                plain.add((traced, 0.1 * traced as f32), (0, 0.0));
            }
        }
        assert!(plain.traced.parts().0 < 0.01);
        let scale = plain.scale(1.0, 64, 0);
        assert!((scale - 1.0 / 6.4).abs() < 0.01, "{scale}");
    }

    #[test]
    fn each_setting_has_a_budget_and_off_none() {
        assert_eq!(budget(RayTracedGlobalIllumination::Off), None);
        if std::env::var_os("AXCENITY_GI_BUDGET_MS").is_none() {
            assert_eq!(budget(RayTracedGlobalIllumination::Low), Some(0.5));
            assert_eq!(budget(RayTracedGlobalIllumination::Medium), Some(1.0));
            assert_eq!(budget(RayTracedGlobalIllumination::High), Some(2.0));
        }
    }
}
