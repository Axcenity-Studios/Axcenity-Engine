//! How long the GPU spends on a frame, and on each part of it, for the
//! editor's profiler and the benchmarks.
//!
//! Only devices opened with `Features::TIMESTAMP_QUERY` can be timed; the
//! player never asks for it, so it never times anything. An empty compute
//! pass writes a timestamp before each [`FramePass`] and one after the
//! last, so each part's time runs from its stamp to the next. (A part such
//! as the shadows or bloom is many render passes, so stamping between parts
//! times them whole.) The results are copied into one of a few buffers
//! ([`READBACKS`]), each read once the GPU is done with it, a frame or two
//! later, so measuring never makes the CPU wait for the GPU and every frame
//! is timed. (With one buffer only every other frame was, always of the
//! same parity: in a scene whose far cascades take turns, one run read only
//! the frames drawing cascade 3 and another only those drawing cascade 4,
//! 5 ms apart in Overgrown Street.)
//!
//! Within the depth prepass and the scene pass, which are one render pass
//! each, the time is also taken by what is drawn ([`DrawnPart`]): the
//! terrain, the items scattered over it, the other items, the sky. That
//! needs `Features::TIMESTAMP_QUERY_INSIDE_PASSES` too (every desktop
//! GPU), since the stamps are written between draws: one where the part
//! being drawn changes ([`GpuTimer::part`]). Solid items are sorted by
//! distance band and then by part, so that is a few dozen stamps a pass.
//!
//! Metal writes no stamp for a compute pass with nothing in it, nor
//! reliably at a pass's start, so every part read 0 ms on an iPhone (and
//! would on a Mac). There each stamp's pass runs one workgroup of a shader
//! that does nothing and stamps at its end ([`STAMPS_AT_END`]), as wgpu's
//! own Metal backend does for blits.

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

/// The parts of a frame the GPU is timed on, in the order they're drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FramePass {
    /// Animated characters morphed and skinned once (CO8), before every
    /// pass that draws or traces them.
    CharacterPosing,
    /// Hardware ray tracing's acceleration structures built, while
    /// something traces rays.
    AccelerationStructures,
    /// The sun's cascades and the spot lights' shadow maps.
    Shadows,
    /// Solid items' depth and normals, while ambient occlusion is on.
    Prepass,
    /// Ambient occlusion and its blur.
    AmbientOcclusion,
    /// Ray traced sun shadows' rays and smoothing, while they're on.
    RayTracedShadows,
    /// Ray traced GI's batch of light probes, while it's on.
    RayTracedGi,
    /// Ray traced reflections' rays, while they're on.
    RayTracedReflections,
    /// Screen-space reflections' rays, while they're on (and ray traced
    /// ones aren't).
    ScreenReflections,
    /// The volumetric fog's grid, while it's on (its light is added to the
    /// scene as part of `Scene`).
    VolumetricFog,
    /// GPU particles moved, sorted and written as sprites.
    Particles,
    /// The sky's clouds traced at half size, while they are (their shapes'
    /// texture too, on the frames that draw it).
    Clouds,
    /// The camera's reflection probe's face or faces, mirrored into its
    /// cube, and the cube filtered when whole, while it's drawn (RP5).
    CameraProbe,
    /// The sky, items, terrain and sprites, with MSAA resolved.
    Scene,
    /// Bloom, tone mapping and FXAA.
    PostProcessing,
    /// Turned text and the UI overlay.
    Ui,
}

impl FramePass {
    pub const COUNT: usize = 16;
    pub const ALL: [FramePass; Self::COUNT] = [
        FramePass::CharacterPosing,
        FramePass::AccelerationStructures,
        FramePass::Shadows,
        FramePass::Prepass,
        FramePass::AmbientOcclusion,
        FramePass::RayTracedShadows,
        FramePass::RayTracedGi,
        FramePass::RayTracedReflections,
        FramePass::ScreenReflections,
        FramePass::VolumetricFog,
        FramePass::Particles,
        FramePass::Clouds,
        FramePass::CameraProbe,
        FramePass::Scene,
        FramePass::PostProcessing,
        FramePass::Ui,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FramePass::CharacterPosing => "Character posing",
            FramePass::AccelerationStructures => "Acceleration structures",
            FramePass::Shadows => "Shadows",
            FramePass::Prepass => "Depth prepass",
            FramePass::AmbientOcclusion => "Ambient occlusion",
            FramePass::RayTracedShadows => "Ray traced shadows",
            FramePass::RayTracedGi => "Ray traced GI",
            FramePass::RayTracedReflections => "Ray traced reflections",
            FramePass::ScreenReflections => "Screen-space reflections",
            FramePass::VolumetricFog => "Volumetric fog",
            FramePass::Particles => "GPU particles",
            FramePass::Clouds => "Clouds",
            FramePass::CameraProbe => "Camera reflection probe",
            FramePass::Scene => "Scene",
            FramePass::PostProcessing => "Post-processing",
            FramePass::Ui => "UI",
        }
    }
}

/// The steps of building the ray traced scene, timed within the
/// acceleration structures pass while `AXCENITY_RAY_STEP_TIMES` is set
/// ([`GpuTimer::splits_ray_steps`]): each step is then a build of its own, so the
/// GPU can't overlap one step's BLASes with the next's, and the pass's
/// whole time with the switch is compared with its time without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RayStep {
    /// Swaying items bent by the wind into their copies (compute).
    Bending,
    /// New meshes' BLASes, and meshes built again for a new version.
    NewMeshes,
    /// Posed characters' and bent plants' BLASes, built each frame.
    Moving,
    /// Still groups' BLASes built again.
    Groups,
    /// The TLAS, while anything in it changed.
    Tlas,
}

impl RayStep {
    pub const COUNT: usize = 5;
    pub const ALL: [RayStep; Self::COUNT] = [
        RayStep::Bending,
        RayStep::NewMeshes,
        RayStep::Moving,
        RayStep::Groups,
        RayStep::Tlas,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RayStep::Bending => "Acceleration structures: bending",
            RayStep::NewMeshes => "Acceleration structures: new meshes",
            RayStep::Moving => "Acceleration structures: posed and bent",
            RayStep::Groups => "Acceleration structures: still groups",
            RayStep::Tlas => "Acceleration structures: TLAS",
        }
    }
}

/// The steps of ray traced shadows, timed within their pass while
/// `AXCENITY_RAY_STEP_TIMES` is set ([`GpuTimer::splits_ray_steps`]): the
/// fog's air is then traced in a pass of its own after the sun's and lamps'
/// rays (one pass binds the scene once otherwise), so the pass's whole time
/// with the switch is compared with its time without it. A step a frame
/// doesn't run (no fog, full resolution, hard shadows) has no time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RayShadowStep {
    /// The sun's rays from every traced pixel, and the lamps'.
    Rays,
    /// The volumetric fog's air, from every cell of its grid.
    Air,
    /// At half resolution, the pixels between the traced ones filled.
    Filling,
    /// Soft shadows smoothed across and down.
    Smoothing,
}

impl RayShadowStep {
    pub const COUNT: usize = 4;
    pub const ALL: [RayShadowStep; Self::COUNT] = [
        RayShadowStep::Rays,
        RayShadowStep::Air,
        RayShadowStep::Filling,
        RayShadowStep::Smoothing,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RayShadowStep::Rays => "Ray traced shadows: sun and lamp rays",
            RayShadowStep::Air => "Ray traced shadows: the fog's air",
            RayShadowStep::Filling => "Ray traced shadows: filling",
            RayShadowStep::Smoothing => "Ray traced shadows: smoothing",
        }
    }
}

/// What is drawn, within the depth prepass and within the scene pass.
/// Solid items are one of the first three, drawn in this order within each
/// distance band: the terrain last, so what stands on it hides it first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrawnPart {
    /// Solid items that are neither scattered nor terrain: models, parts,
    /// characters.
    Items,
    /// Solid items with a [`crate::DrawItem::cull_distance`]: the plants,
    /// stones and litter painted over a terrain.
    Scattered,
    /// Terrain.
    Terrain,
    /// Terrain grass layers (`renderer/grass.rs`), drawn on the GPU's own
    /// count.
    Grass,
    /// The cut-out surfaces' depth, drawn before the scene is lit (scene
    /// pass only).
    CutOutDepth,
    /// The sky, with its clouds (scene pass only).
    Sky,
    /// Projected decals, the grid and screen-space outlines, over the
    /// solid scene (scene pass only).
    Decals,
    /// See-through items and water (scene pass only).
    SeeThrough,
    /// Particles and other sprites (scene pass only).
    Sprites,
}

impl DrawnPart {
    pub const COUNT: usize = 9;
    pub const ALL: [DrawnPart; Self::COUNT] = [
        DrawnPart::Items,
        DrawnPart::Scattered,
        DrawnPart::Terrain,
        DrawnPart::Grass,
        DrawnPart::CutOutDepth,
        DrawnPart::Sky,
        DrawnPart::Decals,
        DrawnPart::SeeThrough,
        DrawnPart::Sprites,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DrawnPart::Items => "items",
            DrawnPart::Scattered => "scattered items",
            DrawnPart::Terrain => "terrain",
            DrawnPart::Grass => "grass",
            DrawnPart::CutOutDepth => "cut-outs' depth",
            DrawnPart::Sky => "sky",
            DrawnPart::Decals => "decals, grid and outlines",
            DrawnPart::SeeThrough => "see-through items",
            DrawnPart::Sprites => "sprites",
        }
    }
}

/// The passes timed by what is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartPass {
    Prepass,
    Scene,
}

impl PartPass {
    pub const COUNT: usize = 2;
    pub const ALL: [PartPass; Self::COUNT] = [PartPass::Prepass, PartPass::Scene];

    pub fn label(self) -> &'static str {
        match self {
            PartPass::Prepass => "Depth prepass",
            PartPass::Scene => "Scene",
        }
    }
}

/// `part` within `pass`, by name, for a table of both.
pub fn part_label(pass: PartPass, part: DrawnPart) -> &'static str {
    match (pass, part) {
        (PartPass::Prepass, DrawnPart::Items) => "Depth prepass: items",
        (PartPass::Prepass, DrawnPart::Scattered) => "Depth prepass: scattered items",
        (PartPass::Prepass, DrawnPart::Terrain) => "Depth prepass: terrain",
        (PartPass::Prepass, DrawnPart::Grass) => "Depth prepass: grass",
        (PartPass::Prepass, DrawnPart::CutOutDepth) => "Depth prepass: cut-outs' depth",
        (PartPass::Prepass, DrawnPart::Sky) => "Depth prepass: sky",
        (PartPass::Prepass, DrawnPart::Decals) => "Depth prepass: decals, grid and outlines",
        (PartPass::Prepass, DrawnPart::SeeThrough) => "Depth prepass: see-through items",
        (PartPass::Prepass, DrawnPart::Sprites) => "Depth prepass: sprites",
        (PartPass::Scene, DrawnPart::Items) => "Scene: items",
        (PartPass::Scene, DrawnPart::Scattered) => "Scene: scattered items",
        (PartPass::Scene, DrawnPart::Terrain) => "Scene: terrain",
        (PartPass::Scene, DrawnPart::Grass) => "Scene: grass",
        (PartPass::Scene, DrawnPart::CutOutDepth) => "Scene: cut-outs' depth",
        (PartPass::Scene, DrawnPart::Sky) => "Scene: sky",
        (PartPass::Scene, DrawnPart::Decals) => "Scene: decals, grid and outlines",
        (PartPass::Scene, DrawnPart::SeeThrough) => "Scene: see-through items",
        (PartPass::Scene, DrawnPart::Sprites) => "Scene: sprites",
    }
}

/// Each timed pass's time by what was drawn: `None` for what it didn't
/// draw.
pub type PartTimes = [[Option<Duration>; DrawnPart::COUNT]; PartPass::COUNT];

/// How many stamps a frame's parts can take: one each time the part being
/// drawn changes, and one where a pass's last part ends. A frame that
/// needs more gives no part times.
const PART_STAMPS: u32 = 512;

/// The sun's cascades, timed within the Shadows pass.
pub(super) const CASCADES: usize = super::types::SHADOW_CASCADES;

/// A stamp before each pass and one after the last, then one before each
/// cascade and one after the last cascade, then one before each ray
/// traced scene's step and one after the last, then one before each step
/// of ray traced shadows and one after the last.
const STAMPS: u32 = FramePass::COUNT as u32
    + 1
    + CASCADES as u32
    + 1
    + RayStep::COUNT as u32
    + 1
    + RayShadowStep::COUNT as u32
    + 1;
/// The stamp after the last pass.
const FRAME_END: u32 = FramePass::COUNT as u32;
/// The first cascade's stamp.
const CASCADE_STAMPS: u32 = FramePass::COUNT as u32 + 1;
/// The first ray traced scene step's stamp.
const RAY_STEP_STAMPS: u32 = CASCADE_STAMPS + CASCADES as u32 + 1;
/// The first ray traced shadows step's stamp.
const RAY_SHADOW_STAMPS: u32 = RAY_STEP_STAMPS + RayStep::COUNT as u32 + 1;
const RESULT_BYTES: u64 = STAMPS as u64 * size_of::<u64>() as u64;
const PART_BYTES: u64 = PART_STAMPS as u64 * size_of::<u64>() as u64;
/// Where the stamps between draws start in the buffers: queries resolve
/// at a multiple of 256 bytes.
const PART_OFFSET: u64 = RESULT_BYTES.next_multiple_of(wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT);

/// The stamps written between draws: what each one starts (`None` where
/// it only ends the part before it).
struct PartStamps {
    queries: wgpu::QuerySet,
    /// This frame's stamps so far, in the order written.
    written: RefCell<Vec<Option<(PartPass, DrawnPart)>>>,
    /// Whether this frame asked for more stamps than there are.
    overflowed: Cell<bool>,
}

/// How many frames' results can be on their way back at once: the GPU is
/// at most a frame or two behind, so this times every frame.
const READBACKS: usize = 4;

/// What became of the last request to read the results.
const PENDING: u8 = 0;
const MAPPED: u8 = 1;
const FAILED: u8 = 2;

/// A frame whose stamps are on their way back: which passes and cascades
/// it drew, whether it stamped the ray traced scene's steps, which steps of
/// ray traced shadows it stamped, and what each stamp between draws started.
struct Waiting {
    drawn: [bool; FramePass::COUNT],
    cascades: [bool; CASCADES],
    ray_steps: bool,
    ray_shadow_steps: [bool; RayShadowStep::COUNT],
    parts: Vec<Option<(PartPass, DrawnPart)>>,
}

/// A buffer the CPU reads one frame's results from.
struct Readback {
    /// A copy of the resolved queries the CPU can read.
    buffer: wgpu::Buffer,
    /// [`PENDING`], [`MAPPED`] or [`FAILED`]: set by the map callback, on
    /// whichever thread polls the device.
    mapped: Arc<AtomicU8>,
    /// While its frame is on its way back: which passes that frame drew.
    waiting: Option<Waiting>,
}

pub(super) struct GpuTimer {
    /// Written again each frame: the queue runs in order, so a frame's
    /// stamps are resolved before the next frame writes them.
    queries: wgpu::QuerySet,
    /// The stamps between draws, where the device can write them.
    parts: Option<PartStamps>,
    /// Where the queries are resolved on the GPU.
    resolve: wgpu::Buffer,
    /// [`READBACKS`] copies of `resolve`, used in turn: `in_flight` of
    /// them from `first` on wait to be read, oldest first.
    readbacks: Vec<Readback>,
    first: usize,
    in_flight: usize,
    /// Nanoseconds per timestamp tick.
    period: f64,
    /// The last frame measured, whole.
    last: Option<Duration>,
    /// Its passes, `None` for any it didn't draw.
    last_passes: [Option<Duration>; FramePass::COUNT],
    /// Its sun cascades, `None` for any it didn't draw (off, or kept from
    /// an earlier frame while the far cascades take turns).
    last_cascades: [Option<Duration>; CASCADES],
    /// Its ray traced scene's steps, where they were stamped.
    last_ray_steps: [Option<Duration>; RayStep::COUNT],
    /// Whether this frame stamped them so far.
    ray_steps_stamped: Cell<bool>,
    /// Its ray traced shadows' steps, where they were stamped.
    last_ray_shadow_steps: [Option<Duration>; RayShadowStep::COUNT],
    /// Which of them this frame stamped so far.
    ray_shadow_steps_stamped: Cell<[bool; RayShadowStep::COUNT]>,
    /// Whether the ray traced scene is built step by step to time each
    /// [`RayStep`] (`AXCENITY_RAY_STEP_TIMES`, a measuring switch).
    split_ray_steps: bool,
    /// Its prepass and scene pass by what was drawn.
    last_parts: PartTimes,
    /// How many measurements have been read, so a reader can tell a new
    /// one from the last one again.
    readings: u64,
    /// A shader that does nothing, run in each stamp's pass where an empty
    /// one isn't stamped ([`STAMPS_AT_END`]).
    nudge: Option<wgpu::ComputePipeline>,
}

/// Whether a stamp's pass must do some work and stamp at its end to be
/// stamped at all: on Metal (macOS and iOS).
const STAMPS_AT_END: bool = cfg!(any(target_os = "macos", target_os = "ios"));

impl GpuTimer {
    /// A timer, or `None` if `device` can't take timestamps.
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("frame timestamps"),
            ty: wgpu::QueryType::Timestamp,
            count: STAMPS,
        });
        // Stamps between draws, where the device has them (set
        // `AXCENITY_NO_PART_TIMES` to time a frame without them).
        let parts = (device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES)
            && std::env::var_os("AXCENITY_NO_PART_TIMES").is_none())
        .then(|| PartStamps {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("part timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: PART_STAMPS,
            }),
            written: RefCell::new(Vec::with_capacity(PART_STAMPS as usize)),
            overflowed: Cell::new(false),
        });
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: PART_OFFSET + PART_BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries,
            parts,
            resolve: buffer(
                "frame timestamps resolve",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            readbacks: (0..READBACKS)
                .map(|_| Readback {
                    buffer: buffer(
                        "frame timestamps readback",
                        wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    ),
                    mapped: Arc::new(AtomicU8::new(PENDING)),
                    waiting: None,
                })
                .collect(),
            first: 0,
            in_flight: 0,
            period: f64::from(queue.get_timestamp_period()),
            last: None,
            last_passes: [None; FramePass::COUNT],
            last_cascades: [None; CASCADES],
            last_ray_steps: [None; RayStep::COUNT],
            ray_steps_stamped: Cell::new(false),
            last_ray_shadow_steps: [None; RayShadowStep::COUNT],
            ray_shadow_steps_stamped: Cell::new([false; RayShadowStep::COUNT]),
            split_ray_steps: std::env::var_os("AXCENITY_RAY_STEP_TIMES").is_some(),
            last_parts: PartTimes::default(),
            readings: 0,
            nudge: STAMPS_AT_END.then(|| nudge_pipeline(device)),
        })
    }

    /// The GPU time of the last frame measured.
    pub(super) fn last(&self) -> Option<Duration> {
        self.last
    }

    /// The GPU time of each pass of the last frame measured, in
    /// [`FramePass::ALL`]'s order: `None` for a pass it didn't draw.
    pub(super) fn last_passes(&self) -> [Option<Duration>; FramePass::COUNT] {
        self.last_passes
    }

    /// The GPU time of each sun cascade of the last frame measured.
    pub(super) fn last_cascades(&self) -> [Option<Duration>; CASCADES] {
        self.last_cascades
    }

    /// The GPU time of each step of building the ray traced scene of the
    /// last frame measured, where they were timed apart.
    pub(super) fn last_ray_steps(&self) -> [Option<Duration>; RayStep::COUNT] {
        self.last_ray_steps
    }

    /// The GPU time of each step of ray traced shadows of the last frame
    /// measured, where they were timed apart.
    pub(super) fn last_ray_shadow_steps(&self) -> [Option<Duration>; RayShadowStep::COUNT] {
        self.last_ray_shadow_steps
    }

    /// Whether the ray traced scene is built a step at a time, each timed.
    pub(super) fn splits_ray_steps(&self) -> bool {
        self.split_ray_steps
    }

    /// Builds the ray traced scene a step at a time from now on, as
    /// `AXCENITY_RAY_STEP_TIMES` does.
    #[cfg(test)]
    pub(super) fn split_ray_steps(&mut self) {
        self.split_ray_steps = true;
    }

    /// The last frame measured's prepass and scene pass by what was drawn.
    pub(super) fn last_parts(&self) -> PartTimes {
        self.last_parts
    }

    /// How many measurements have been read so far.
    pub(super) fn readings(&self) -> u64 {
        self.readings
    }

    /// Reads the oldest measurement on its way back, if it's ready: one a
    /// frame, so a reader that looks each frame sees every frame's time.
    /// Returns true if this frame can be timed (call [`Self::mark`] before
    /// each pass, then [`Self::end`]).
    pub(super) fn collect(&mut self, device: &wgpu::Device) -> bool {
        if self.in_flight > 0 {
            // Runs the map callbacks of what the GPU has finished, without
            // waiting.
            let _ = device.poll(wgpu::PollType::Poll);
            let oldest = &mut self.readbacks[self.first];
            let state = oldest.mapped.swap(PENDING, Ordering::AcqRel);
            if state != PENDING {
                let waiting = oldest.waiting.take();
                // A lost device (`FAILED`) gives no reading.
                if state == MAPPED
                    && let Some(waiting) = waiting
                {
                    self.read(self.first, waiting);
                }
                self.first = (self.first + 1) % READBACKS;
                self.in_flight -= 1;
            }
        }
        self.in_flight < READBACKS
    }

    /// The readback the frame being timed is copied into.
    fn next_readback(&self) -> usize {
        (self.first + self.in_flight) % READBACKS
    }

    /// Takes the times out of mapped readback `index`, which holds the
    /// frame `waiting` describes.
    fn read(&mut self, index: usize, waiting: Waiting) {
        let Waiting {
            drawn,
            cascades,
            ray_steps,
            ray_shadow_steps,
            parts,
        } = waiting;
        let readback = &self.readbacks[index].buffer;
        let bytes = readback
            .slice(..)
            .get_mapped_range()
            .expect("the buffer is mapped");
        let stamps: [u64; STAMPS as usize] =
            bytemuck::pod_read_unaligned(&bytes[..RESULT_BYTES as usize]);
        let part_stamps: Vec<u64> = bytes[PART_OFFSET as usize..]
            .chunks_exact(size_of::<u64>())
            .take(parts.len())
            .map(bytemuck::pod_read_unaligned)
            .collect();
        drop(bytes);
        readback.unmap();
        let between = |start: u64, end: u64| {
            // A clock that went backwards (some drivers, across
            // power states) gives no reading rather than a wrong one.
            (end >= start)
                .then(|| Duration::from_nanos(((end - start) as f64 * self.period) as u64))
        };
        if let Some(whole) = between(stamps[0], stamps[FRAME_END as usize]) {
            self.last = Some(whole);
            self.readings += 1;
            for (index, time) in self.last_passes.iter_mut().enumerate() {
                *time = drawn[index]
                    .then(|| between(stamps[index], stamps[index + 1]))
                    .flatten();
            }
            // Each drawn cascade runs to the next drawn one's stamp,
            // or to the stamp after the last.
            let stamp = |cascade: usize| stamps[CASCADE_STAMPS as usize + cascade];
            for index in 0..CASCADES {
                let end = (index + 1..CASCADES)
                    .find(|&next| cascades[next])
                    .unwrap_or(CASCADES);
                self.last_cascades[index] = cascades[index]
                    .then(|| between(stamp(index), stamp(end)))
                    .flatten();
            }
            // The steps are stamped in order, each up to the next.
            let step = |index: usize| stamps[RAY_STEP_STAMPS as usize + index];
            for (index, time) in self.last_ray_steps.iter_mut().enumerate() {
                *time = ray_steps
                    .then(|| between(step(index), step(index + 1)))
                    .flatten();
            }
            // Each step of ray traced shadows that ran runs to the next
            // one that ran, or to the stamp after the last.
            let shadow_step = |index: usize| stamps[RAY_SHADOW_STAMPS as usize + index];
            for index in 0..RayShadowStep::COUNT {
                let end = (index + 1..RayShadowStep::COUNT)
                    .find(|&next| ray_shadow_steps[next])
                    .unwrap_or(RayShadowStep::COUNT);
                self.last_ray_shadow_steps[index] = ray_shadow_steps[index]
                    .then(|| between(shadow_step(index), shadow_step(end)))
                    .flatten();
            }
            // Each stamp between draws starts a part that runs to
            // the next stamp; a part drawn in several runs (once a
            // distance band) is their sum.
            self.last_parts = PartTimes::default();
            for (index, started) in parts.iter().enumerate() {
                let (Some((pass, part)), Some(&end)) = (*started, part_stamps.get(index + 1))
                else {
                    continue;
                };
                if let Some(time) = between(part_stamps[index], end) {
                    *self.last_parts[pass as usize][part as usize].get_or_insert(Duration::ZERO) +=
                        time;
                }
            }
        }
    }

    /// Writes the timestamp before `pass`.
    pub(super) fn mark(&self, encoder: &mut wgpu::CommandEncoder, pass: FramePass) {
        self.stamp(encoder, pass as u32);
    }

    /// Writes the timestamp before sun cascade `cascade`, or after the last
    /// cascade for `CASCADES`.
    pub(super) fn mark_cascade(&self, encoder: &mut wgpu::CommandEncoder, cascade: usize) {
        self.stamp(encoder, CASCADE_STAMPS + cascade as u32);
    }

    /// Writes the timestamp before the ray traced scene's step `step`, or
    /// after the last step for [`RayStep::COUNT`]. A frame that stamps one
    /// stamps them all, in order.
    pub(super) fn mark_ray_step(&self, encoder: &mut wgpu::CommandEncoder, step: usize) {
        self.ray_steps_stamped.set(true);
        self.stamp(encoder, RAY_STEP_STAMPS + step as u32);
    }

    /// Writes the timestamp before ray traced shadows' step `step`, or
    /// after the last step that ran for [`RayShadowStep::COUNT`] (written
    /// whenever any step was).
    pub(super) fn mark_ray_shadow_step(&self, encoder: &mut wgpu::CommandEncoder, step: usize) {
        if let Some(stamped) = self.ray_shadow_steps_stamped.get().get(step).copied() {
            let mut steps = self.ray_shadow_steps_stamped.get();
            steps[step] = true;
            debug_assert!(!stamped, "a step of ray traced shadows stamped twice");
            self.ray_shadow_steps_stamped.set(steps);
        }
        self.stamp(encoder, RAY_SHADOW_STAMPS + step as u32);
    }

    /// Writes a timestamp between `pass`'s draws: `started` is what the
    /// draws after it are (within `within`), or `None` where the part
    /// before it ends and nothing timed follows. Nothing on a device that
    /// can't stamp inside a pass.
    pub(super) fn part(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        within: PartPass,
        started: Option<DrawnPart>,
    ) {
        let Some(parts) = &self.parts else {
            return;
        };
        let mut written = parts.written.borrow_mut();
        if written.len() >= PART_STAMPS as usize {
            parts.overflowed.set(true);
            return;
        }
        pass.write_timestamp(&parts.queries, written.len() as u32);
        written.push(started.map(|part| (within, part)));
    }

    /// Writes the timestamp after the last pass, and copies them all where
    /// the CPU can read them.
    pub(super) fn end(&self, encoder: &mut wgpu::CommandEncoder) {
        self.stamp(encoder, FRAME_END);
        encoder.resolve_query_set(&self.queries, 0..STAMPS, &self.resolve, 0);
        if let Some(parts) = &self.parts {
            let written = parts.written.borrow().len() as u32;
            if written > 0 {
                encoder.resolve_query_set(&parts.queries, 0..written, &self.resolve, PART_OFFSET);
            }
        }
        encoder.copy_buffer_to_buffer(
            &self.resolve,
            0,
            &self.readbacks[self.next_readback()].buffer,
            0,
            PART_OFFSET + PART_BYTES,
        );
    }

    /// Asks to read the timestamps once the frame just submitted is done.
    /// `drawn` says which of its passes drew anything.
    pub(super) fn submitted(
        &mut self,
        drawn: [bool; FramePass::COUNT],
        cascades: [bool; CASCADES],
    ) {
        let index = self.next_readback();
        let mapped = self.readbacks[index].mapped.clone();
        crate::gpu_lock::map_async(
            self.readbacks[index].buffer.slice(..),
            wgpu::MapMode::Read,
            move |result| {
                let state = if result.is_ok() { MAPPED } else { FAILED };
                mapped.store(state, Ordering::Release);
            },
        );
        // A frame that ran out of stamps gives no part times: some of its
        // parts would be missing from their sums.
        let parts = self.parts.as_ref().map_or_else(Vec::new, |parts| {
            let written = std::mem::take(&mut *parts.written.borrow_mut());
            if parts.overflowed.replace(false) {
                Vec::new()
            } else {
                written
            }
        });
        self.readbacks[index].waiting = Some(Waiting {
            drawn,
            cascades,
            ray_steps: self.ray_steps_stamped.replace(false),
            ray_shadow_steps: self
                .ray_shadow_steps_stamped
                .replace([false; RayShadowStep::COUNT]),
            parts,
        });
        self.in_flight += 1;
    }

    /// A compute pass that only writes timestamp `index`: an empty one, or
    /// on Metal one running [`Self::nudge`] and stamped at its end.
    fn stamp(&self, encoder: &mut wgpu::CommandEncoder, index: u32) {
        let at_end = self.nudge.is_some();
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("frame timestamp"),
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &self.queries,
                beginning_of_pass_write_index: (!at_end).then_some(index),
                end_of_pass_write_index: at_end.then_some(index),
            }),
        });
        if let Some(nudge) = &self.nudge {
            pass.set_pipeline(nudge);
            pass.dispatch_workgroups(1, 1, 1);
        }
    }
}

/// [`GpuTimer::nudge`]'s pipeline: one invocation that does nothing.
fn nudge_pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("timestamp nudge"),
        source: wgpu::ShaderSource::Wgsl("@compute @workgroup_size(1) fn main() {}".into()),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("timestamp nudge"),
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    })
}
