//! Automatic exposure (`Lighting.AutoExposure`): the picture brightened in
//! the dark and darkened in bright light, as an eye or a camera does.
//!
//! The GPU meters the drawn scene before exposure (`auto_exposure.wgsl`):
//! a histogram of its log brightness, the middle of the picture counting
//! more, and the mean between its darkest and brightest shares. The CPU
//! reads that number back two or three frames later (it never waits for
//! it) and eases the exposure toward the one that makes it the key value,
//! held between the world's limits, at the world's speed; the exposure goes
//! to the composite pass as `Exposure` does. Easing in stops makes a step
//! up as smooth as a step down, and as the CPU knows how far it still has
//! to go, the renderer can say it is still adapting
//! ([`crate::RenderStats::exposure_adapting`]), so a viewport that draws only
//! while something changes keeps drawing until it settles.
//!
//! A world that is still loading isn't a change of light: while textures
//! are on their way (drawn white until they come), and after a camera cut
//! ([`AutoExposureMeter::forget`]), each metering is taken at once, and so
//! is the first one of the loaded scene, so the picture doesn't start too
//! dark and ease into the light for seconds.
//!
//! Local exposure (`Lighting.LocalExposure`) evens out the picture's bright
//! and dark areas on top: the same samples go into a coarse bilateral grid
//! (`auto_exposure.wgsl`'s `cs_grid`), made, blurred and turned into stops
//! on the GPU in the same frame, and the composite pass moves each pixel by
//! its place's and brightness's stops ([`LOCAL_GRID`]).
//!
//! A device without compute shaders (WebGL 2) keeps the manual exposure.

use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use bytemuck::{Pod, Zeroable};

use crate::AutoExposure as Settings;

/// Local exposure's stops, as the composite pass reads them
/// (`GradingPass`'s grid).
pub(super) const LOCAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The scene brightness (its mean log2, as metered) that automatic
/// exposure makes neither brighter nor darker: what the Ground and
/// Empty templates meter at under their midday sky (-1.27 and -1.40,
/// measured 2026-11-28), so turning it on there keeps the picture as it
/// was (`docs/rendering/post.md`, "Automatic
/// exposure").
const KEY_LOG2: f32 = -1.35;
/// The darkest log2 brightness the histogram tells apart, and its span.
const LOWEST_LOG2: f32 = -12.0;
const SPAN_STOPS: f32 = 20.0;
const BINS: u32 = 64;
/// The darkest and brightest shares of the metered pixels left out.
const DARKEST: f32 = 0.10;
const BRIGHTEST: f32 = 0.05;
/// Pixels between samples: about 57,000 samples at 2560 × 1440.
const STEP: u32 = 8;
/// Local exposure's grid (`auto_exposure.wgsl`): places across and down
/// the picture, and brightness levels over the histogram's range.
pub(super) const LOCAL_GRID: [u32; 3] = [32, 18, 10];
/// The most stops local exposure moves a pixel either way.
const LOCAL_MOST_STOPS: f32 = 4.0;
/// The most automatic white balance moves red or blue, in stops.
const BALANCE_MOST_STOPS: f32 = 1.5;
/// The way a grey's colour moves under warmer light (auto_exposure.wgsl's
/// `WARM`), in log2 of red over green and of blue over green: only the
/// light's warmth is taken out, never a green or a magenta, so a room
/// painted green stays green.
const WARM: [f32; 2] = [0.5, -0.866];
/// How clear a cast must be (its warmth along [`WARM`], in stops) before
/// the white balance takes any of it out, and from where it takes its whole
/// share, rising smoothly between. A daylit room metered 0.42 warm (its
/// wood floor and ceiling, cream walls) and overcast 0.19, and taking half
/// of that out turned the white wall between two windows blue-grey at
/// noon (the coordinator's review of 2183, 2026-12-30); the same room by
/// its 2,700 K lamps at 19:30 metered 2.25, and a lone 2,700 K light on a
/// grey about 1.
const BALANCE_CLEAR: [f32; 2] = [0.5, 1.0];

/// The log2 gains on red and blue that take `strength` of a cast `warmth`
/// warm out, times `indoors`, once the cast is clear ([`BALANCE_CLEAR`]),
/// at most [`BALANCE_MOST_STOPS`] either way.
fn balance_target(warmth: f32, strength: f32, indoors: f32) -> [f32; 2] {
    let [from, whole] = BALANCE_CLEAR;
    let t = ((warmth.abs() - from) / (whole - from)).clamp(0.0, 1.0);
    let clear = t * t * (3.0 - 2.0 * t);
    WARM.map(|c| {
        (-c * warmth * clear * strength * indoors).clamp(-BALANCE_MOST_STOPS, BALANCE_MOST_STOPS)
    })
}

/// Gains on red, green and blue from log2 gains on red and blue, scaled
/// so that a colour keeps its brightness (Rec. 709).
fn balance_gains([red, blue]: [f32; 2]) -> [f32; 3] {
    let gains = [2f32.powf(red), 1.0, 2f32.powf(blue)];
    let brightness = 0.2126 * gains[0] + 0.7152 * gains[1] + 0.0722 * gains[2];
    gains.map(|gain| gain / brightness)
}

/// A change of exposure smaller than this, in stops, is done adapting.
const SETTLED_STOPS: f32 = 0.02;
/// The longest step of time one frame eases by, in seconds, so a hitch
/// or a paused game doesn't jump the exposure.
const LONGEST_STEP: f32 = 0.25;

/// Must match `Meter` in auto_exposure.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeterUniform {
    size: [u32; 4],
    range: [f32; 4],
    local: [f32; 4],
}

const IDLE: u8 = 0;
const WAITING: u8 = 1;
const MAPPED: u8 = 2;
const FAILED: u8 = 3;

struct Readback {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
    /// The frame (`AutoExposureMeter::frame`) metered into it.
    frame: u64,
}

pub(super) struct AutoExposureMeter {
    histogram_pipeline: wgpu::ComputePipeline,
    reduce_pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    histogram: wgpu::Buffer,
    result: wgpu::Buffer,
    /// Automatic white balance's sums (auto_exposure.wgsl's `balance`).
    balance_sums: wgpu::Buffer,
    grid_pipeline: wgpu::ComputePipeline,
    /// Local exposure's grid of sums and counts.
    grid: wgpu::Buffer,
    readbacks: Vec<Readback>,
    /// The readback the frame being recorded copies into, if one was free.
    copying: Option<usize>,
    /// The exposure in use, in stops (log2 of the multiplier), once the
    /// first metering came back.
    current: Option<f32>,
    /// The last metered mean log2 brightness.
    metered: Option<f32>,
    /// The last metered light's colour: log2 of red over green and of
    /// blue over green among the near-grey samples.
    metered_tint: Option<[f32; 2]>,
    /// The white balance in use: log2 of red's and blue's gains.
    balance: Option<[f32; 2]>,
    /// The time [`exposure`](Self::exposure) last eased by, in seconds.
    last_step: f32,
    /// Whether that frame took its metering at once (the first, or after
    /// loading or a cut).
    jumped: bool,
    /// The draw list's time at the last frame.
    last_time: Option<f32>,
    adapting: bool,
    /// The frames metered so far: the next one recorded is this one.
    frame: u64,
    /// After loading or a cut, the first frame whose metering is of the
    /// scene as it stays: meterings of earlier frames, and that one, are
    /// taken at once instead of eased into.
    jump_from: Option<u64>,
}

/// The exposure, in stops, that a scene metered at `metered` (mean log2
/// brightness) eases toward: the one that brings it to the key, less the
/// share of a dark scene's darkness the world keeps (`dark_keep`), held
/// between the world's limits, plus its compensation.
fn target_stops(settings: &Settings, metered: f32) -> f32 {
    let mut gap = KEY_LOG2 - metered;
    if gap > 0.0 {
        gap *= 1.0 - settings.dark_keep.clamp(0.0, 1.0);
    }
    gap.clamp(settings.min_stops, settings.max_stops) + settings.compensation
}

/// How fast the exposure eases from `current` toward `target` (stops):
/// `brighten_speed` when it brightens (if set), otherwise `speed`.
fn easing_speed(settings: &Settings, current: f32, target: f32) -> f32 {
    let speed = if target > current && settings.brighten_speed > 0.0 {
        settings.brighten_speed
    } else {
        settings.speed
    };
    speed.max(0.0)
}

impl AutoExposureMeter {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("automatic exposure"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../auto_exposure.wgsl"))),
        });
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("automatic exposure"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                storage(2),
                storage(3),
                storage(4),
                storage(6),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: LOCAL_FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("automatic exposure"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            })
        };
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let readbacks = (0..3)
            .map(|_| Readback {
                buffer: buffer(
                    "automatic exposure read back",
                    16,
                    wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                ),
                state: Arc::new(AtomicU8::new(IDLE)),
                frame: 0,
            })
            .collect();
        Self {
            histogram_pipeline: pipeline("cs_histogram"),
            reduce_pipeline: pipeline("cs_reduce"),
            grid_pipeline: pipeline("cs_grid"),
            grid: buffer(
                "local exposure grid",
                u64::from(LOCAL_GRID[0] * LOCAL_GRID[1] * LOCAL_GRID[2]) * 8,
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            ),
            layout,
            uniform: buffer(
                "automatic exposure",
                size_of::<MeterUniform>() as u64,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            ),
            histogram: buffer(
                "automatic exposure histogram",
                u64::from(BINS) * 4,
                wgpu::BufferUsages::STORAGE,
            ),
            result: buffer(
                "automatic exposure result",
                16,
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            ),
            balance_sums: buffer(
                "automatic white balance sums",
                16,
                wgpu::BufferUsages::STORAGE,
            ),
            readbacks,
            copying: None,
            current: None,
            metered: None,
            metered_tint: None,
            balance: None,
            last_step: 0.0,
            jumped: false,
            last_time: None,
            adapting: false,
            frame: 0,
            jump_from: None,
        }
    }

    /// The exposure multiplier for this frame of a world that asks for
    /// automatic exposure (`settings`), at draw-list `time`, from the
    /// newest metering back from the GPU. Until the first comes back, the
    /// world's compensation alone. While `loading` (textures still on their
    /// way), the exposure follows the metering at once.
    pub(super) fn exposure(&mut self, settings: &Settings, time: f32, loading: bool) -> f32 {
        if loading {
            // This frame is drawn with stand-ins: only the next one's
            // metering is of the scene as it will stay.
            self.jump_from = Some(self.frame + 1);
        }
        let mut jump = false;
        let mut newest = None;
        for readback in &self.readbacks {
            match readback.state.load(Ordering::Acquire) {
                MAPPED => {
                    let value =
                        readback
                            .buffer
                            .slice(..)
                            .get_mapped_range()
                            .ok()
                            .and_then(|bytes| {
                                let words: &[f32] = bytemuck::cast_slice(&bytes);
                                (words[1] > 0.5).then_some((words[0], [words[2], words[3]]))
                            });
                    readback.buffer.unmap();
                    readback.state.store(IDLE, Ordering::Release);
                    if let Some((value, tint)) = value.filter(|(value, tint)| {
                        value.is_finite() && tint.iter().all(|c| c.is_finite())
                    }) && newest.is_none_or(|frame| readback.frame > frame)
                    {
                        newest = Some(readback.frame);
                        self.metered = Some(value);
                        self.metered_tint = Some(tint);
                    }
                }
                FAILED => readback.state.store(IDLE, Ordering::Release),
                _ => {}
            }
        }
        if let (Some(frame), Some(from)) = (newest, self.jump_from) {
            jump = true;
            if frame >= from {
                self.jump_from = None;
            }
        }
        let step = match self.last_time {
            Some(last) if time.is_finite() => (time - last).clamp(0.0, LONGEST_STEP),
            _ => 0.0,
        };
        if time.is_finite() {
            self.last_time = Some(time);
        }
        self.last_step = step;
        self.jumped = jump || self.current.is_none();
        let compensation = settings.compensation;
        let Some(metered) = self.metered else {
            self.adapting = true;
            return 2f32.powf(compensation);
        };
        let target = target_stops(settings, metered);
        let current = match self.current {
            // The first measurement, or one of a scene still loading or
            // just cut to: no easing in from what was before.
            None => target,
            Some(_) if jump => target,
            Some(current) => {
                let eased = 1.0 - (-easing_speed(settings, current, target) * step).exp();
                current + (target - current) * eased
            }
        };
        self.current = Some(current);
        self.adapting = (target - current).abs() > SETTLED_STOPS;
        2f32.powf(current)
    }

    /// The white balance for this frame, as gains on red, green and blue
    /// that keep a colour's brightness, after [`exposure`](Self::exposure):
    /// `strength` (0 to 1) of the way from the light's metered warmth to
    /// daylight's white, times `indoors` (0 to 1: how much the camera is in
    /// a room), only for a clear cast ([`balance_target`]), eased at the
    /// exposure's speed. 0 (off) is the light as drawn, and forgets.
    pub(super) fn white_balance(&mut self, settings: &Settings, indoors: f32) -> [f32; 3] {
        let strength = if settings.white_balance.is_finite() {
            settings.white_balance.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let Some(tint) = self.metered_tint.filter(|_| strength > 0.0) else {
            self.balance = None;
            return [1.0; 3];
        };
        let indoors = if indoors.is_finite() {
            indoors.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let warmth = tint[0] * WARM[0] + tint[1] * WARM[1];
        let target = balance_target(warmth, strength, indoors);
        let balance = match self.balance {
            Some(_) if self.jumped => target,
            None => target,
            Some(now) => {
                let eased = 1.0 - (-settings.speed.max(0.0) * self.last_step).exp();
                [0, 1].map(|c| now[c] + (target[c] - now[c]) * eased)
            }
        };
        self.balance = Some(balance);
        balance_gains(balance)
    }

    /// The exposure it last drew with, as a multiplier, once it has
    /// metered the scene.
    pub(super) fn current(&self) -> Option<f32> {
        self.current.map(|stops| 2f32.powf(stops))
    }

    /// Whether the exposure is still on its way to the metered one.
    pub(super) fn adapting(&self) -> bool {
        self.adapting
    }

    /// Forgets the exposure, for a world that turned automatic exposure
    /// off: turned on again, it starts from the scene as it then is.
    pub(super) fn reset(&mut self) {
        self.current = None;
        self.metered = None;
        self.metered_tint = None;
        self.balance = None;
        self.last_time = None;
        self.adapting = false;
        self.jump_from = None;
    }

    /// A cut: the next metering of the new view is taken at once, not
    /// eased into from the old view's exposure.
    pub(super) fn forget(&mut self) {
        self.jump_from = Some(self.frame);
    }

    /// Records the metering of `scene` (the drawn scene before exposure,
    /// `size` pixels) and, if `read_back`, its copy to a free readback.
    /// With `local` above 0 (`LocalExposure`) it also writes local
    /// exposure's stops into `grid` for this frame's composite pass.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        size: (u32, u32),
        (grid, local): (&wgpu::TextureView, f32),
        read_back: bool,
        balance: bool,
    ) {
        let frame = self.frame;
        if read_back {
            self.frame += 1;
            self.copying = self
                .readbacks
                .iter()
                .position(|readback| readback.state.load(Ordering::Acquire) == IDLE);
        }
        let index = self.copying.filter(|_| read_back);
        let local = if local.is_finite() {
            local.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if index.is_none() && local <= 0.0 {
            // Every readback is still on its way (or none is wanted), and
            // nothing else needs the metering: this frame isn't metered.
            return;
        }
        let uniform = MeterUniform {
            size: [size.0, size.1, STEP, 0],
            range: [LOWEST_LOG2, BINS as f32 / SPAN_STOPS, DARKEST, BRIGHTEST],
            local: [
                local,
                if local > 0.0 { 1.0 } else { 0.0 },
                LOCAL_MOST_STOPS,
                if balance { 1.0 } else { 0.0 },
            ],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("automatic exposure"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(scene),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.histogram.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.result.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.grid.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(grid),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: self.balance_sums.as_entire_binding(),
                },
            ],
        });
        if local > 0.0 {
            encoder.clear_buffer(&self.grid, 0, None);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("automatic exposure"),
                timestamp_writes: None,
            });
            pass.set_bind_group(0, &group, &[]);
            pass.set_pipeline(&self.histogram_pipeline);
            let samples = (size.0.div_ceil(STEP), size.1.div_ceil(STEP));
            pass.dispatch_workgroups(samples.0.div_ceil(16), samples.1.div_ceil(16), 1);
            pass.set_pipeline(&self.reduce_pipeline);
            pass.dispatch_workgroups(1, 1, 1);
            if local > 0.0 {
                pass.set_pipeline(&self.grid_pipeline);
                pass.dispatch_workgroups(
                    LOCAL_GRID[0].div_ceil(8),
                    LOCAL_GRID[1].div_ceil(8),
                    LOCAL_GRID[2].div_ceil(4),
                );
            }
        }
        if let Some(index) = index {
            encoder.copy_buffer_to_buffer(&self.result, 0, &self.readbacks[index].buffer, 0, 16);
            self.readbacks[index].frame = frame;
        }
    }

    /// Asks to read the metering of the frame just submitted, once the GPU
    /// is done with it.
    pub(super) fn submitted(&mut self) {
        let Some(index) = self.copying.take() else {
            return;
        };
        let readback = &self.readbacks[index];
        readback.state.store(WAITING, Ordering::Release);
        let state = readback.state.clone();
        crate::gpu_lock::map_async(
            readback.buffer.slice(..),
            wgpu::MapMode::Read,
            move |result| {
                state.store(
                    if result.is_ok() { MAPPED } else { FAILED },
                    Ordering::Release,
                );
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{KEY_LOG2, Settings, balance_target, easing_speed, target_stops};

    fn settings() -> Settings {
        Settings {
            max_stops: 5.0,
            ..Settings::default()
        }
    }

    #[test]
    fn a_dark_scene_keeps_its_share_of_the_dark() {
        let dark = KEY_LOG2 - 4.0;
        // As before: brought all the way to the key.
        assert_eq!(target_stops(&settings(), dark), 4.0);
        let half = Settings {
            dark_keep: 0.5,
            ..settings()
        };
        assert_eq!(target_stops(&half, dark), 2.0);
        // A bright scene is still darkened all the way, within the limit.
        assert_eq!(target_stops(&half, KEY_LOG2 + 1.0), -1.0);
        // Out of range is held to 0 to 1.
        let all = Settings {
            dark_keep: 3.0,
            ..settings()
        };
        assert_eq!(target_stops(&all, dark), 0.0);
    }

    /// A room near neutral (a daylit room's 0.42 warm, overcast 0.19) is
    /// left as it is; a clear cast, warm or cool, loses its share; and
    /// between the two the share rises smoothly.
    #[test]
    fn white_balance_leaves_a_near_neutral_room_alone() {
        for warmth in [0.0, 0.19, 0.42, -0.42] {
            assert_eq!(balance_target(warmth, 0.5, 1.0), [0.0, 0.0], "{warmth}");
        }
        // The 2,700 K room at 19:30: half of it out, red down and blue up.
        let evening = balance_target(2.25, 0.5, 1.0);
        assert!((evening[0] + 0.5 * 2.25 * 0.5).abs() < 1e-5, "{evening:?}");
        assert!(
            (evening[1] - 0.866 * 2.25 * 0.5).abs() < 1e-5,
            "{evening:?}"
        );
        // A cool lamp's cast is warmed the same way round.
        let cool = balance_target(-1.2, 0.5, 1.0);
        assert!(cool[0] > 0.0 && cool[1] < 0.0, "{cool:?}");
        // Outdoors, none.
        assert_eq!(balance_target(2.25, 0.5, 0.0), [0.0, 0.0]);
        // Smoothly, never past the whole share.
        let mut last = 0.0;
        for step in 0..=40 {
            let warmth = step as f32 * 0.05;
            let blue = balance_target(warmth, 1.0, 1.0)[1];
            assert!(
                blue >= last && blue <= 0.866 * warmth + 1e-5,
                "{warmth}: {blue}"
            );
            last = blue;
        }
    }

    #[test]
    fn it_brightens_at_its_own_speed_and_darkens_at_the_other() {
        let slow = Settings {
            speed: 2.0,
            brighten_speed: 0.5,
            ..Settings::default()
        };
        assert_eq!(easing_speed(&slow, 0.0, 1.0), 0.5);
        assert_eq!(easing_speed(&slow, 1.0, 0.0), 2.0);
        // Unset, both ways at `speed`.
        let same = Settings {
            speed: 2.0,
            ..Settings::default()
        };
        assert_eq!(easing_speed(&same, 0.0, 1.0), 2.0);
    }
}
