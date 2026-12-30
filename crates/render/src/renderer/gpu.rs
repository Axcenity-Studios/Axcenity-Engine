//! Scene pipelines, meshes, textures and materials on the GPU.
//!
//! A caller's mesh or texture is uploaded the first time it is drawn and
//! dropped after `KEEP_UNDRAWN_FRAMES` frames and `KEEP_UNDRAWN_SECONDS`
//! seconds without a draw, or, in a renderer keeping what's undrawn, only
//! to fit its budget (`undrawn.rs`). Color textures
//! are stored as bytes and sampled through an sRGB view.

use std::borrow::Cow;

use glam::Vec3;
use wgpu::util::DeviceExt;

use crate::draw_list::{MeshSource, TextureSource};
use crate::mesh::{self, MeshData, Vertex};

use super::skinning::{POSED_BINDING, Skinning};
use super::{
    Bounds, DEPTH_FORMAT, GpuBytes, GpuMaterial, GpuMesh, GpuTexture, InstanceRaw,
    MATERIAL_TEXTURES, MapsUniform, SHADING_SKIN, SHADING_TOON, TARGET_DRAW_FORMAT,
    TARGET_SHOW_FORMAT, Texels,
};

/// The shader for parts and models, and the shadow and sky passes: the
/// sky's colors, the fog, the clouds and the shared lighting, then
/// `shader.wgsl` and the standard material's `surface` function.
pub(super) const SCENE_SHADER: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../sway.wgsl"),
    include_str!("../shader.wgsl"),
    include_str!("../aging.wgsl"),
    include_str!("../skin.wgsl"),
    include_str!("../hair.wgsl"),
    include_str!("../cloth.wgsl"),
    include_str!("../surface.wgsl")
);
/// Grass layers' pipelines (renderer/grass.rs): the scene's shader, then
/// the grass layer's uniform and noise, then `grass.wgsl`.
pub(super) const GRASS_SHADER: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../sway.wgsl"),
    include_str!("../shader.wgsl"),
    include_str!("../aging.wgsl"),
    include_str!("../skin.wgsl"),
    include_str!("../hair.wgsl"),
    include_str!("../cloth.wgsl"),
    include_str!("../surface.wgsl"),
    include_str!("../grass_field.wgsl"),
    include_str!("../grass.wgsl")
);
/// Grass layers' placing pass (`grass_place.wgsl`).
pub(super) const GRASS_PLACE_SHADER: &str = concat!(
    include_str!("../grass_field.wgsl"),
    include_str!("../grass_place.wgsl")
);
/// Water's shader: the scene's, then water.wgsl, with nothing traced (see
/// renderer/water.rs).
pub(super) const WATER_SHADER: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../sway.wgsl"),
    include_str!("../shader.wgsl"),
    include_str!("../aging.wgsl"),
    include_str!("../skin.wgsl"),
    include_str!("../hair.wgsl"),
    include_str!("../cloth.wgsl"),
    include_str!("../surface.wgsl"),
    include_str!("../water.wgsl"),
    include_str!("../water_no_rays.wgsl")
);
/// Water's shader with ray traced reflections (LE5): ray queries turned on
/// first, and `water_rays.wgsl` in `water_no_rays.wgsl`'s place.
pub(super) const TRACED_WATER_SHADER: &str = concat!(
    "enable wgpu_ray_query;\n",
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../sway.wgsl"),
    include_str!("../shader.wgsl"),
    include_str!("../aging.wgsl"),
    include_str!("../skin.wgsl"),
    include_str!("../hair.wgsl"),
    include_str!("../cloth.wgsl"),
    include_str!("../surface.wgsl"),
    include_str!("../water.wgsl"),
    include_str!("../water_rays.wgsl")
);
/// [`SCENE_SHADER`] without its `surface` function: a material's surface
/// shader goes after it (`surface_shaders.rs`).
pub(super) const SCENE_TEMPLATE: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../sway.wgsl"),
    include_str!("../shader.wgsl"),
    include_str!("../aging.wgsl"),
    include_str!("../skin.wgsl"),
    include_str!("../hair.wgsl"),
    include_str!("../cloth.wgsl")
);
/// The shader for terrain chunks: the sky's colors, the fog, the
/// shared lighting and weathering (for painted parts), then `terrain.wgsl`.
pub(super) const TERRAIN_SHADER: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../aging.wgsl"),
    include_str!("../terrain.wgsl"),
    include_str!("../terrain_ripples.wgsl"),
    include_str!("../terrain_blend.wgsl")
);
/// Projected decals' shader: the sky's colors, the fog and the shared
/// lighting (for the frame's bindings), then `decal.wgsl`.
pub(super) const DECAL_SHADER: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../decal.wgsl")
);
/// The sprites' shader: the fog, then `sprite.wgsl`.
pub(super) const SPRITE_SHADER: &str =
    concat!(include_str!("../fog.wgsl"), include_str!("../sprite.wgsl"));
/// GPU particles' compute passes (`particles.wgsl`).
pub(super) const PARTICLE_SHADER: &str = include_str!("../particles.wgsl");
/// The volumetric fog's passes: the sky's colors, the fog and the shared
/// lighting (for the frame's bindings and shadows), then
/// `volumetric_fog.wgsl`.
pub(super) const VOLUMETRIC_FOG_SHADER: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../volumetric_fog.wgsl")
);
/// The traced clouds' passes (`cloud_trace.wgsl`, renderer/cloud_trace.rs):
/// the clouds with `cloud_fill` read from a texture, not cloud_fill.wgsl's.
pub(super) const CLOUD_TRACE_SHADER: &str = concat!(
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_trace.wgsl")
);
/// Sun rays' pass (`sun_rays.wgsl`, renderer/sun_rays.rs).
pub(super) const SUN_RAYS_SHADER: &str = include_str!("../sun_rays.wgsl");
/// Ray traced GI's pass (`ray_gi.wgsl`, renderer/ray_gi.rs): ray queries
/// turned on first, then the sky's colors, the fog and the shared lighting
/// (for the frame's bindings, its sky and its light probes).
pub(super) const RAY_GI_SHADER: &str = concat!(
    "enable wgpu_ray_query;\n",
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../ray_cut_outs.wgsl"),
    include_str!("../ray_gi_hardware.wgsl"),
    include_str!("../ray_gi.wgsl")
);
/// Ray traced reflections' pass (`ray_reflections.wgsl`,
/// renderer/ray_reflections.rs): ray queries turned on first, then the
/// sky's colors, the fog and the shared lighting (for the frame's bindings,
/// its sky and its probes), and cut-outs' holes.
pub(super) const RAY_REFLECTIONS_SHADER: &str = concat!(
    "enable wgpu_ray_query;\n",
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../ray_cut_outs.wgsl"),
    include_str!("../ray_reflections.wgsl")
);
/// Screen-space reflections' pass (`screen_reflections.wgsl`,
/// renderer/screen_reflections.rs), on its own.
pub(super) const SCREEN_REFLECTIONS_SHADER: &str = include_str!("../screen_reflections.wgsl");
/// Ray traced GI's pass traced in software (RL3, renderer/ray_soft.rs) on
/// a GPU without ray queries: the same, with its rays walking
/// `ray_soft.wgsl`'s BVHs.
pub(super) const RAY_GI_SOFTWARE_SHADER: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../ray_soft.wgsl"),
    include_str!("../ray_gi_software.wgsl"),
    include_str!("../ray_gi.wgsl")
);
/// The Path Traced view's pass (`path_tracer.wgsl`, renderer/path_tracer.rs):
/// ray queries turned on first, then the sky's colors, the fog and the
/// shared lighting (for the frame's uniform, lamps and sky), and cut-outs'
/// holes.
#[cfg(feature = "debug-views")]
pub(super) const PATH_TRACER_SHADER: &str = concat!(
    "enable wgpu_ray_query;\n",
    include_str!("../sky.wgsl"),
    include_str!("../fog.wgsl"),
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../lighting.wgsl"),
    include_str!("../ray_cut_outs.wgsl"),
    include_str!("../path_tracer.wgsl")
);
/// Bends swaying items' meshes for the ray traced scene
/// (`ray_sway.wgsl`, renderer/ray_sway.rs), with sway.wgsl's `swayed_at`
/// and the clouds' noise it rolls gusts with.
pub(super) const RAY_SWAY_SHADER: &str = concat!(
    include_str!("../clouds.wgsl"),
    include_str!("../cloud_fill.wgsl"),
    include_str!("../sway.wgsl"),
    include_str!("../ray_sway.wgsl")
);
/// Morphs and skins each animated item once a frame into the posed
/// corners every pass reads (`posing.wgsl`, renderer/posing.rs, CO8).
pub(super) const POSING_SHADER: &str = include_str!("../posing.wgsl");
/// Ray traced ambient occlusion's pass (`ray_ao.wgsl`, renderer/ray_ao.rs):
/// ray queries turned on first, then cut-outs' holes.
pub(super) const RAY_AO_SHADER: &str = concat!(
    "enable wgpu_ray_query;\n",
    include_str!("../ray_cut_outs.wgsl"),
    include_str!("../ray_ao.wgsl")
);
/// The shader that bakes the sky's environment maps: the sky's colors,
/// then `environment.wgsl`.
pub(super) const ENVIRONMENT_SHADER: &str = concat!(
    include_str!("../sky.wgsl"),
    include_str!("../environment.wgsl")
);

pub(super) fn shader_module(
    device: &wgpu::Device,
    label: &str,
    source: &'static str,
) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(for_this_device(source)),
    })
}

/// [`InstanceRaw`]'s fields, as `InstanceIn` in shader.wgsl reads them.
pub(super) const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 12] = wgpu::vertex_attr_array![
    2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4,
    6 => Float32x3, 7 => Float32x3, 8 => Float32x3,
    9 => Float32x4,
    10 => Float32x4,
    11 => Float32x4,
    14 => Uint32x2,
    15 => Float32x4,
];

/// How else a mesh's buffers are used: the editor's debug views read them
/// as storage buffers (renderer/debug_views.rs). Nothing else, without them.
#[cfg(feature = "debug-views")]
const MESH_READ: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE;
#[cfg(not(feature = "debug-views"))]
const MESH_READ: wgpu::BufferUsages = wgpu::BufferUsages::empty();

/// The line that starts a part of a shader a phone leaves out, followed by
/// the statement it puts there instead, and the line that ends the part
/// (see `lighting.wgsl`).
const PHONE_INSTEAD: &str = "// PHONE INSTEAD:";
const PHONE_END: &str = "// PHONE END";

/// Whether shaders get their phone cuts: on Android and iOS, and in a web
/// page, whose browser may be on a phone and compiles every shader through
/// its own checker (the web player starts with the smaller set; a desktop
/// browser's full set is for later, ADR-0068).
pub(super) const PHONE_SHADERS: bool = axcenity_render_types::PHONE || cfg!(target_arch = "wasm32");

/// `source` as this build's GPU compiles it: on Android, iOS and the web
/// ([`PHONE_SHADERS`]) with its phone cuts made ([`phone_version`]).
/// On a desktop, or for a source with no cuts, it's unchanged.
pub(super) fn for_this_device(source: &str) -> Cow<'_, str> {
    if PHONE_SHADERS && source.contains(PHONE_INSTEAD) {
        Cow::Owned(phone_version(source))
    } else {
        Cow::Borrowed(source)
    }
}

/// `source` with each part from a `// PHONE INSTEAD: <statement>` line to
/// the next `// PHONE END` line replaced by that statement. This takes the
/// code out of the text: a phone's driver still compiles code behind a
/// branch on a constant.
fn phone_version(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut cutting = false;
    for line in source.lines() {
        let trimmed = line.trim_start();
        if cutting {
            cutting = trimmed != PHONE_END;
        } else if let Some(instead) = trimmed.strip_prefix(PHONE_INSTEAD) {
            let indent = &line[..line.len() - trimmed.len()];
            out.push_str(indent);
            out.push_str(instead.trim());
            out.push('\n');
            cutting = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The line that starts one kind of lighting in shader.wgsl's
/// `lit_pixel`, followed by the kind's name ([`ShadingKind::name`]): what
/// follows, to the next such line or [`PHONE_END`], lights that kind.
///
/// [`ShadingKind::name`]: super::lit_pipelines::ShadingKind::name
const KIND_START: &str = "// KIND ";

/// `source` with only `kind`'s lighting left in `lit_pixel` (from its
/// [`KIND_START`] line to the next): every other kind's part is taken out,
/// so the standard lighting `lit_pixel` falls back on (and the unlit) is
/// all that's beside it. `None` keeps every kind.
pub(super) fn kind_version(source: &str, kind: Option<&str>) -> String {
    let Some(kind) = kind else {
        return source.to_owned();
    };
    let mut out = String::with_capacity(source.len());
    let mut keeping = true;
    for line in source.lines() {
        let trimmed = line.trim_start();
        if let Some(name) = trimmed.strip_prefix(KIND_START) {
            keeping = name.trim() == kind;
        } else if trimmed == PHONE_END {
            keeping = true;
        }
        if keeping {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Whether [`in_parallel`] runs its jobs one at a time: on Android and iOS,
/// and in a web page, which has no threads to start (`std::thread::scope`
/// panics there: a web game's start crashed when this was lost in a merge,
/// 2026-12-23). The scene's pipelines are eight builds of one big shader (each took
/// about 65 s on lavapipe), and a phone's driver building them all at once
/// grew a Pixel 10 Pro XL's game by 2.3 GB in 3 s and then lost the device
/// (PowerVR D-Series, 2026-12-22). One at a time keeps one compile's
/// memory; the first start is slower, and the pipeline cache makes the
/// next ones fast.
pub(super) const ONE_AT_A_TIME: bool = axcenity_render_types::PHONE || cfg!(target_arch = "wasm32");

// A web build that would start threads doesn't compile.
const _: () = assert!(!cfg!(target_arch = "wasm32") || ONE_AT_A_TIME);

/// Picks how many of [`in_parallel`]'s jobs run at once instead of
/// [`builds_at_once`]'s choice: a number, 1 or more.
pub const BUILDS_ENV: &str = "AXCENITY_PIPELINE_BUILDS";

/// The free memory a driver may take for each pipeline building at
/// once, and what's left for the game and everything else. With nothing
/// cached (the first start of every new version: its shaders' fingerprint
/// is new) Desert Homestead's start peaked at 3.4 GB building one at a
/// time, 4.3 GB two, 5.5 GB four and 7.6 to 8.2 GB eight, about 0.65 GB a
/// build, and its pipelines took 31, 26, 24 and 19 to 21 s (the PC, RADV,
/// 1440p Ultra, 2026-12-23). Warm, 0.2 s and 2.9 GB.
///
/// It counts the memory that's free, not all of it, and across the whole
/// program ([`with_build_slot`]): the editor's first open with nothing
/// cached went past 10 GB in 25 s on the same PC (2026-12-25), since its
/// Scene view and its pictures (thumbnails, the Assets panel, previews)
/// each start a renderer, and each built up to eight at once. With the
/// limit shared, the editor's cold first open of the one-part sample still
/// peaked at 12.0 to 12.5 GB building eight at once (44 s to its first
/// frame), 3.3 GB two at a time and 1.0 GB one at a time (both still
/// loading after 90 s): about 1.5 GB a build, so that's what each counts.
const BUILD_MEMORY: u64 = 3 << 29;
const MEMORY_KEPT: u64 = 4 << 30;

/// A software GPU (lavapipe, a cloud box's or test machine's) compiles
/// each pipeline into the computer's own memory, several gigabytes for the
/// scene's big shader: the one-part sample's cold start peaked at 13.6 GB
/// building eight at once on a 15 GB box (320 s) and 9.3 GB one at a time
/// (460 s), 2026-12-24. So it builds one at a time unless asked.
pub(super) fn is_software(device: &wgpu::Device) -> bool {
    device.adapter_info().device_type == wgpu::DeviceType::Cpu
}

/// How many of `jobs` pipelines to build at once: [`BUILDS_ENV`] if set,
/// else one for each [`BUILD_MEMORY`] of free memory past [`MEMORY_KEPT`]
/// (all eight from 16 GB free; 2 at 8 GB), 2 when the memory can't be
/// read, 1 on a `software` GPU ([`is_software`]), and always 1 on a phone.
/// It's read when each renderer starts, so one that starts while another
/// is building sees what that one has taken.
pub(super) fn builds_at_once(jobs: usize, software: bool) -> usize {
    if ONE_AT_A_TIME {
        return 1;
    }
    let asked = std::env::var(BUILDS_ENV)
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok());
    at_once(asked, (!software).then(free_memory), jobs)
}

/// [`builds_at_once`] from what was `asked` and the computer's `memory`
/// (`None` on a software GPU: one at a time), where it can be read.
fn at_once(asked: Option<usize>, memory: Option<Option<u64>>, jobs: usize) -> usize {
    let chosen = asked
        .filter(|&asked| asked > 0)
        .unwrap_or_else(|| match memory {
            None => 1,
            Some(memory) => memory.map_or(2, |memory| {
                (memory.saturating_sub(MEMORY_KEPT) / BUILD_MEMORY) as usize
            }),
        });
    chosen.clamp(1, jobs.max(1))
}

/// The memory free for programs to take now, in bytes, where it can be
/// read (Linux's MemAvailable: what can be had without swapping).
fn free_memory() -> Option<u64> {
    #[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
    {
        let mut system = sysinfo::System::new().ok()?;
        system.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
        Some(system.available_memory()).filter(|&bytes| bytes > 0)
    }
    #[cfg(any(target_os = "android", target_os = "ios", target_arch = "wasm32"))]
    {
        None
    }
}

/// Pipeline builds [`in_parallel`] is running now, in every renderer of
/// the program, and the signal that one has finished.
static BUILDING: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
static BUILD_DONE: std::sync::Condvar = std::sync::Condvar::new();

/// Pipeline builds asked of [`in_parallel`] so far, in every renderer of
/// the program, and how many of them have finished: what the editor's
/// loading screen counts while the shaders are set up.
static BUILDS_ASKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static BUILDS_FINISHED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many of the program's pipeline builds have finished, of how many
/// were asked for, while some are still to do; `None` when none are. On a
/// first start with nothing cached each takes seconds, so a count says the
/// wait is moving.
pub fn pipeline_builds() -> Option<(usize, usize)> {
    use std::sync::atomic::Ordering::Relaxed;
    let asked = BUILDS_ASKED.load(Relaxed);
    let finished = BUILDS_FINISHED.load(Relaxed).min(asked);
    (finished < asked).then_some((finished, asked))
}

/// Runs `job` once fewer than `most` pipeline builds are running in the
/// whole program, counting it among them while it runs. So two renderers
/// starting together share one limit instead of each taking its own; and
/// when they build the same pipeline, the second often finds it in the
/// driver's cache by its turn.
fn with_build_slot<T>(most: usize, job: impl FnOnce() -> T) -> T {
    let lock = || BUILDING.lock().unwrap_or_else(|poison| poison.into_inner());
    {
        let mut running = lock();
        while *running >= most.max(1) {
            running = BUILD_DONE
                .wait(running)
                .unwrap_or_else(|poison| poison.into_inner());
        }
        *running += 1;
    }
    // Let the slot go however the job ends, a panic included.
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) {
            let mut running = BUILDING.lock().unwrap_or_else(|poison| poison.into_inner());
            *running -= 1;
            BUILD_DONE.notify_all();
        }
    }
    let _slot = Slot;
    job()
}

/// Runs `job` (a pipeline build) once no other pipeline build is running
/// anywhere in the program, counted among them while it runs: for building
/// in the background without adding to a foreground build's memory or
/// taking its threads. Not counted in [`pipeline_builds`].
pub(super) fn build_quietly<T>(job: impl FnOnce() -> T) -> T {
    with_build_slot(1, job)
}

/// Runs each of `jobs` and gives back their results in the same order, on
/// [`builds_at_once`] threads of their own taking the next job as each
/// finishes, each job waiting for a slot ([`with_build_slot`]) so that
/// all the program's renderers together build no more at once. For GPU objects that take long to make, such as pipelines
/// (wgpu's `Device` can be used from any thread). A panic in a job carries
/// on in the caller.
///
/// `std::thread::scope` lets the jobs borrow from the caller, since every
/// thread it starts has finished before it returns. `software`: the
/// device is a software GPU ([`is_software`]).
pub(super) fn in_parallel<T: Send, const N: usize>(
    software: bool,
    jobs: [&(dyn Fn() -> T + Sync); N],
) -> [T; N] {
    let mut done = each_in_parallel(software, &jobs).into_iter();
    std::array::from_fn(|_| done.next().expect("one result a job"))
}

/// [`in_parallel`] for as many jobs as there are, known only as it runs.
pub(super) fn each_in_parallel<T: Send>(
    software: bool,
    jobs: &[&(dyn Fn() -> T + Sync)],
) -> Vec<T> {
    let n = jobs.len();
    BUILDS_ASKED.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
    // Each job counts as finished however it ends, a panic included. Only
    // these: a slot taken for anything else isn't one of the builds asked
    // for. Until 2026-12-26 every slot counted, so after a test took eight
    // slots of its own the count said none were left while one ran, and
    // the test of that waited for ever.
    struct Finished;
    impl Drop for Finished {
        fn drop(&mut self) {
            BUILDS_FINISHED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
    let counted = |job: &(dyn Fn() -> T + Sync)| {
        let _finished = Finished;
        job()
    };
    let threads = builds_at_once(n, software);
    if threads <= 1 {
        return jobs
            .iter()
            .map(|job| with_build_slot(1, || counted(*job)))
            .collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: Vec<std::sync::Mutex<Option<T>>> =
        (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    loop {
                        let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(job) = jobs.get(index) else {
                            break;
                        };
                        let result = with_build_slot(threads, || counted(*job));
                        *done[index]
                            .lock()
                            .unwrap_or_else(|poison| poison.into_inner()) = Some(result);
                    }
                })
            })
            .collect();
        for worker in workers {
            if let Err(panic) = worker.join() {
                std::panic::resume_unwind(panic);
            }
        }
    });
    done.into_iter()
        .map(|slot| {
            slot.into_inner()
                .unwrap_or_else(|poison| poison.into_inner())
                .expect("every job ran")
        })
        .collect()
}

#[cfg(test)]
mod builds_at_once_tests {
    use super::{at_once, in_parallel, pipeline_builds};

    const GIB: u64 = 1 << 30;

    #[test]
    fn pipelines_build_one_for_each_one_and_a_half_gigabytes_past_four_and_as_asked() {
        // All eight from 16 GB; fewer on a smaller computer, never none.
        assert_eq!(at_once(None, Some(Some(32 * GIB)), 8), 8);
        assert_eq!(at_once(None, Some(Some(16 * GIB)), 8), 8);
        assert_eq!(at_once(None, Some(Some(12 * GIB)), 8), 5);
        assert_eq!(at_once(None, Some(Some(8 * GIB)), 8), 2);
        assert_eq!(at_once(None, Some(Some(4 * GIB)), 8), 1);
        assert_eq!(at_once(None, Some(None), 8), 2);
        // A software GPU: one at a time, however much memory.
        assert_eq!(at_once(None, None, 8), 1);
        // Asked for: as many as asked, at most one a job; 0 is ignored.
        assert_eq!(at_once(Some(3), Some(Some(32 * GIB)), 8), 3);
        assert_eq!(at_once(Some(20), Some(None), 8), 8);
        assert_eq!(at_once(Some(4), None, 8), 4);
        assert_eq!(at_once(Some(0), Some(Some(8 * GIB)), 8), 2);
    }

    /// Two renderers building at once share one limit: with room for two,
    /// no more than two of their eight jobs ever run together.
    #[test]
    fn renderers_building_together_share_one_limit() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let running = AtomicUsize::new(0);
        let most = AtomicUsize::new(0);
        let job = || {
            super::with_build_slot(2, || {
                let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                most.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(20));
                running.fetch_sub(1, Ordering::SeqCst);
            })
        };
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    std::thread::scope(|inner| {
                        for _ in 0..4 {
                            inner.spawn(job);
                        }
                    })
                });
            }
        });
        // Other tests may hold a slot meanwhile, so fewer is fine; without
        // the shared limit all eight would run together.
        let most = most.load(Ordering::SeqCst);
        assert!((1..=2).contains(&most), "{most} ran at once");
    }

    /// While a build runs, the count says some are left (other tests may
    /// be building too, so only that).
    #[test]
    fn the_count_says_builds_are_left_while_one_runs() {
        let (started, has_started) = std::sync::mpsc::channel();
        let (go, can_go) = std::sync::mpsc::channel::<()>();
        let can_go = std::sync::Mutex::new(can_go);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let job = || {
                    started.send(()).unwrap();
                    can_go.lock().unwrap().recv().unwrap();
                };
                let jobs: [&(dyn Fn() + Sync); 1] = [&job];
                in_parallel(false, jobs);
            });
            has_started.recv().unwrap();
            let count = pipeline_builds();
            // Let the build finish before asserting, so a failure fails
            // rather than leaving the build waiting for ever.
            go.send(()).unwrap();
            let (finished, asked) = count.expect("one still building");
            assert!(finished < asked);
        });
    }

    #[test]
    fn jobs_give_their_results_in_order_however_many_run_at_once() {
        let jobs: [&(dyn Fn() -> usize + Sync); 5] = [&|| 10, &|| 11, &|| 12, &|| 13, &|| 14];
        assert_eq!(in_parallel(false, jobs), [10, 11, 12, 13, 14]);
        assert_eq!(in_parallel(true, jobs), [10, 11, 12, 13, 14]);
    }
}

/// A pipeline that draws meshes with their instances into the HDR scene:
/// solid items, see-through ones when `transparent` is true, or terrain
/// chunks, by `shader`'s `entry_points` (vertex, fragment). `layouts` are
/// its bind groups: the frame's, then the material's. `samples` per pixel
/// must match the scene's targets. `double_sided` draws back faces too.
pub(super) fn create_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    (vertex_entry, fragment_entry): (&str, &str),
    layouts: &[&wgpu::BindGroupLayout],
    (color_format, samples): (wgpu::TextureFormat, u32),
    (transparent, double_sided): (bool, bool),
) -> wgpu::RenderPipeline {
    create_pipeline_for(
        device,
        shader,
        (vertex_entry, fragment_entry),
        layouts,
        (color_format, samples),
        (transparent, double_sided),
        DepthUse::Plain,
    )
}

/// What a scene pipeline does with depth.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DepthUse {
    /// Tests against what's nearer, and writes unless it's see-through.
    Plain,
    /// Writes only depth, drawing no color: the cut-out surfaces' depth
    /// before the scene is lit.
    Fill,
    /// Draws only where depth equals what [`DepthUse::Fill`] left (or the
    /// scene's depth start kept from the prepass, `depth_start.wgsl`), and
    /// doesn't write it.
    Filled,
}

/// `layouts` as a pipeline layout takes them: every bind group used (wgpu
/// lets a pipeline leave a group out with `None`).
pub(super) fn some<'a>(
    layouts: &[&'a wgpu::BindGroupLayout],
) -> Vec<Option<&'a wgpu::BindGroupLayout>> {
    layouts.iter().copied().map(Some).collect()
}

/// [`create_pipeline`], with `depth` for what the pipeline does with depth.
pub(super) fn create_pipeline_for(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    (vertex_entry, fragment_entry): (&str, &str),
    layouts: &[&wgpu::BindGroupLayout],
    (color_format, samples): (wgpu::TextureFormat, u32),
    (transparent, double_sided): (bool, bool),
    depth: DepthUse,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("scene"),
        bind_group_layouts: &some(layouts),
        immediate_size: 0,
    });

    let vertex_layout = wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 12 => Float32x2, 13 => Float32x4
        ],
    };
    // Advances once per drawn shape instead of once per corner.
    let instance_layout = wgpu::VertexBufferLayout {
        array_stride: size_of::<InstanceRaw>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &INSTANCE_ATTRIBUTES,
    };

    let blend = if transparent {
        wgpu::BlendState {
            // Over what's already drawn, by the surface's opacity. The
            // shaders hand their color premultiplied: the light entering
            // the surface times its opacity, plus what it reflects whole
            // (`see_through_specular` in lighting.wgsl).
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            // Keep the window's own alpha at 1. Some desktops would otherwise
            // show what's behind the window through see-through parts.
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        }
    } else {
        wgpu::BlendState::REPLACE
    };

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if transparent {
            "transparent"
        } else {
            fragment_entry
        }),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex_entry),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout), Some(instance_layout)],
        },
        primitive: wgpu::PrimitiveState {
            // Counter-clockwise triangles face the camera; the backs are
            // skipped unless the material is double-sided.
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: (!double_sided).then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            // See-through items are hidden behind solid ones, but don't hide
            // other see-through items behind them.
            depth_write_enabled: Some(!transparent && depth != DepthUse::Filled),
            depth_compare: Some(if depth == DepthUse::Filled {
                wgpu::CompareFunction::Equal
            } else {
                super::NEARER
            }),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            // The depth fill's alpha is how much of the pixel it covers
            // (`fs_depth_coverage`).
            alpha_to_coverage_enabled: depth == DepthUse::Fill && samples > 1,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: color_format,
                blend: Some(blend),
                write_mask: if depth == DepthUse::Fill {
                    wgpu::ColorWrites::empty()
                } else {
                    wgpu::ColorWrites::ALL
                },
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::of(device).as_ref(),
    })
}

/// A square depth texture with one layer per shadow cascade, which the
/// sun's views are drawn into and the scene pass then reads: a view of the
/// whole array for reading, and one view per layer for drawing.
/// A `size`² depth array with `layers` layers: a view of all of them, for
/// the shader, and one of each, to draw into.
pub(super) fn create_shadow_views(
    device: &wgpu::Device,
    label: &str,
    size: u32,
    layers: u32,
) -> (wgpu::TextureView, Vec<wgpu::TextureView>) {
    let (_, array, layers) = create_shadow_layers(device, label, (size, layers), false);
    (array, layers)
}

/// [`create_shadow_views`]' texture with its views, and with `copies`
/// one whose layers can be copied to and from (a lamp's map and its kept
/// still casters, renderer/lamp_shadows.rs).
pub(super) fn create_shadow_layers(
    device: &wgpu::Device,
    label: &str,
    (size, layers): (u32, u32),
    copies: bool,
) -> (wgpu::Texture, wgpu::TextureView, Vec<wgpu::TextureView>) {
    let copy = if copies {
        wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST
    } else {
        wgpu::TextureUsages::empty()
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | copy,
        view_formats: &[],
    });
    let array = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some(label),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let layers = (0..layers)
        .map(|layer| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some(label),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..Default::default()
            })
        })
        .collect();
    (texture, array, layers)
}

/// The frame's bindings (group 0 in lighting.wgsl): its uniform, lights,
/// tiles, posed corners and light probes, the shadow maps, the ambient occlusion,
/// the environment and probe maps and the prepass's depth, with a sampler
/// for each kind of map, and the plants' foliage table (`foliage.rs`) for
/// a layout that has it (compute layouts don't).
pub(super) fn create_frame_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    foliage: Option<&wgpu::Buffer>,
    [
        frame_buffer,
        light_buffer,
        tile_buffer,
        posed_buffer,
        light_probe_buffer,
        ray_shadow_mask,
        ray_reflections,
        weather_field,
    ]: [&wgpu::Buffer; 8],
    [
        shadow_view,
        spot_shadow_view,
        occlusion_view,
        environment_view,
        sky_image_view,
        probe_view,
        point_shadow_view,
        prepass_depth_view,
    ]: [&wgpu::TextureView; 8],
    [shadow_sampler, occlusion_sampler, environment_sampler]: [&wgpu::Sampler; 3],
) -> wgpu::BindGroup {
    let mut entries = vec![
        wgpu::BindGroupEntry {
            binding: 0,
            resource: frame_buffer.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::TextureView(shadow_view),
        },
        wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::Sampler(shadow_sampler),
        },
        wgpu::BindGroupEntry {
            binding: 3,
            resource: light_buffer.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 4,
            resource: tile_buffer.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: POSED_BINDING,
            resource: posed_buffer.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 17,
            resource: ray_shadow_mask.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 18,
            resource: ray_reflections.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 19,
            resource: weather_field.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 6,
            resource: wgpu::BindingResource::TextureView(spot_shadow_view),
        },
        wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::TextureView(occlusion_view),
        },
        wgpu::BindGroupEntry {
            binding: 8,
            resource: wgpu::BindingResource::Sampler(occlusion_sampler),
        },
        wgpu::BindGroupEntry {
            binding: 10,
            resource: wgpu::BindingResource::TextureView(environment_view),
        },
        wgpu::BindGroupEntry {
            binding: 11,
            resource: wgpu::BindingResource::Sampler(environment_sampler),
        },
        wgpu::BindGroupEntry {
            binding: 12,
            resource: wgpu::BindingResource::TextureView(sky_image_view),
        },
        wgpu::BindGroupEntry {
            binding: 13,
            resource: wgpu::BindingResource::TextureView(probe_view),
        },
        wgpu::BindGroupEntry {
            binding: 14,
            resource: wgpu::BindingResource::TextureView(point_shadow_view),
        },
        wgpu::BindGroupEntry {
            binding: 15,
            resource: wgpu::BindingResource::TextureView(prepass_depth_view),
        },
        wgpu::BindGroupEntry {
            binding: 16,
            resource: light_probe_buffer.as_entire_binding(),
        },
    ];
    if let Some(foliage) = foliage {
        entries.push(wgpu::BindGroupEntry {
            binding: super::foliage::FOLIAGE_BINDING,
            resource: foliage.as_entire_binding(),
        });
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frame"),
        layout,
        entries: &entries,
    })
}

/// Sets a rectangle of a shadow map's layer back to "nothing there" (the
/// far depth, 1, as a pass's clear does) wherever the pass's scissor lets
/// it through: one triangle over the whole layer, depth written whatever
/// is there. A sun cascade redrawn only where a moving caster's shadow is
/// or was (`SunDraw::InPart`) clears that part with it first.
pub(super) fn create_shadow_clear_pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shadow clear"),
        source: wgpu::ShaderSource::Wgsl(
            "@vertex fn vs_clear(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
                let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
                let y = f32(index & 2u) * 2.0 - 1.0;
                return vec4<f32>(x, y, 1.0, 1.0);
            }"
            .into(),
        ),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shadow clear"),
        bind_group_layouts: &[],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shadow clear"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_clear"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: None,
        multiview_mask: None,
        cache: crate::pipeline_cache::of(device).as_ref(),
    })
}

/// Draws solid items' depth as the sun, a spot light or a point light's
/// face sees them. No color; with `cut_out` (the material layout), the
/// pipeline for cut-out casters, which reads each one's material to leave
/// its texture's holes out (`fs_shadow_cut_out`), else no materials.
pub(super) fn create_shadow_pipeline(
    device: &wgpu::Device,
    shadow_layout: &wgpu::BindGroupLayout,
    skinning: &Skinning,
    cut_out: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let shader = shader_module(device, "shadow", SCENE_SHADER);
    // No material (group 1) but a cut-out's, and group 2 is empty (posed
    // corners are the frame's binding 9).
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shadow"),
        bind_group_layouts: &[
            Some(shadow_layout),
            Some(cut_out.unwrap_or(&skinning.empty_layout)),
            Some(&skinning.layout),
        ],
        immediate_size: 0,
    });
    // Only the position, the model matrix, the skin and the sway matter
    // here; a cut-out's texture coordinates, tangent (a hair strand's
    // width), opacity and cutoff too.
    let vertex_attributes = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: std::mem::offset_of!(Vertex, position) as u64,
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: std::mem::offset_of!(Vertex, uv) as u64,
            shader_location: 12,
        },
        // A hair strand's corner is spread across the strand (hair.wgsl).
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(Vertex, tangent) as u64,
            shader_location: 13,
        },
    ];
    let vertex_layout = wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: if cut_out.is_some() {
            &vertex_attributes
        } else {
            &vertex_attributes[..1]
        },
    };
    let cut_out_attributes = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(InstanceRaw, base_color_opacity) as u64,
            shader_location: 9,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(InstanceRaw, surface) as u64,
            shader_location: 11,
        },
        // A caster's copy holds how much of its shadow it casts in the
        // fade's place.
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(InstanceRaw, emissive_fade) as u64,
            shader_location: 10,
        },
    ];
    let mut instance_attributes = vec![
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 2,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 16,
            shader_location: 3,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 32,
            shader_location: 4,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 48,
            shader_location: 5,
        },
        // The skin and the sway are last, past the attributes left out.
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Uint32x2,
            offset: std::mem::offset_of!(InstanceRaw, skin) as u64,
            shader_location: 14,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(InstanceRaw, sway) as u64,
            shader_location: 15,
        },
    ];
    if cut_out.is_some() {
        instance_attributes.extend(cut_out_attributes);
    }
    let instance_layout = wgpu::VertexBufferLayout {
        array_stride: size_of::<InstanceRaw>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &instance_attributes,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if cut_out.is_some() {
            "shadow cut-out"
        } else {
            "shadow"
        }),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some(if cut_out.is_some() {
                "vs_shadow_cut_out"
            } else {
                "vs_shadow"
            }),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout), Some(instance_layout)],
        },
        primitive: wgpu::PrimitiveState {
            front_face: wgpu::FrontFace::Ccw,
            // Both sides are drawn, so thin and open shapes still cast shadows.
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            // Pushes steep surfaces' depth back a little, so they don't
            // shadow themselves in stripes ("shadow acne").
            bias: wgpu::DepthBiasState {
                constant: 0,
                slope_scale: 1.5,
                clamp: 0.0,
            },
        }),
        multisample: Default::default(),
        // A cut-out's fragments are kept only where its texture isn't cut
        // out; they write depth alone.
        fragment: cut_out.map(|_| wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_shadow_cut_out"),
            compilation_options: Default::default(),
            targets: &[],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::of(device).as_ref(),
    })
}

/// The scene's depth, with `samples` per pixel like its color.
/// Bytes of a `width` × `height` × `layers` target of `format` with
/// `samples` per pixel and one mip level.
pub(super) fn target_bytes(
    (width, height, layers): (u32, u32, u32),
    format: wgpu::TextureFormat,
    samples: u32,
) -> u64 {
    let texel = format
        .block_copy_size(None)
        .or_else(|| format.block_copy_size(Some(wgpu::TextureAspect::DepthOnly)))
        .unwrap_or(4);
    u64::from(width) * u64::from(height) * u64::from(layers) * u64::from(texel * samples)
}

pub(super) fn create_depth_view(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    samples: u32,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            // Water's copy of the scene reads it (renderer/water.rs).
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// The texture a [`TextureRenderer`] draws into, with its two views: one to
/// draw through and one to show. Others can sample it (`TEXTURE_BINDING`),
/// and tests can copy it back (`COPY_SRC`).
///
/// The texture itself is plain `Rgba8Unorm`, which egui expects. Drawing goes
/// through an `Rgba8UnormSrgb` view of the same pixels, so the GPU encodes the
/// shader's linear colors as sRGB on the way in. (Sampling an sRGB view would
/// decode them back to linear, which egui would then show far too dark.)
pub(super) fn create_target_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_SHOW_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        // Views may reinterpret the pixels in these formats too.
        view_formats: &[TARGET_DRAW_FORMAT],
    });
    let draw_view = texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(TARGET_DRAW_FORMAT),
        ..Default::default()
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, draw_view, view)
}

pub(super) fn create_instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instances"),
        size: (capacity * size_of::<InstanceRaw>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(super) fn upload_mesh(
    device: &wgpu::Device,
    bytes: &GpuBytes,
    name: &str,
    mesh: &MeshData,
) -> GpuMesh {
    // The skirt uses the mesh's own corners, so its indices fit in 16 bits
    // as the mesh's do.
    let wide: Vec<u32> = mesh.indices.iter().map(|&index| u32::from(index)).collect();
    let skirt: Vec<u16> = super::snow_caps::skirt(&mesh.vertices, &wide)
        .into_iter()
        .map(|index| index as u16)
        .collect();
    let mut gpu = upload_buffers(
        device,
        bytes,
        name,
        &mesh.vertices,
        (
            bytemuck::cast_slice(&mesh.indices),
            bytemuck::cast_slice(&skirt),
        ),
        (mesh.indices.len(), skirt.len()),
        wgpu::IndexFormat::Uint16,
    );
    // The built-in shapes' ledges too: the snow on a Part leans in from
    // its edges and keeps to its top's width as on any model.
    add_ledges(
        device,
        bytes,
        &mut gpu,
        &super::snow_caps::ledges(&mesh.vertices, &wide, Vec3::ONE),
    );
    gpu
}

/// Uploads a caller's mesh, or `None` (with a warning) if its data doesn't
/// fit together, such as an index past the last corner.
pub(super) fn upload_custom_mesh(
    device: &wgpu::Device,
    bytes: &GpuBytes,
    skinning: &Skinning,
    source: &dyn MeshSource,
) -> Option<GpuMesh> {
    upload_custom_mesh_with(device, bytes, skinning, source, true)
}

/// [`upload_custom_mesh`], with its snow skirt (`snow_caps.rs`) only when
/// `with_skirt`: a renderer whose frames are shown makes it on a worker
/// instead ([`super::snow_caps::Skirts`]) and adds it when it's ready, as
/// for a mesh of 200,000 triangles it takes tens of milliseconds.
pub(super) fn upload_custom_mesh_with(
    device: &wgpu::Device,
    bytes: &GpuBytes,
    skinning: &Skinning,
    source: &dyn MeshSource,
    with_skirt: bool,
) -> Option<GpuMesh> {
    let vertices = custom_vertices(source)?;
    let indices = source.indices();
    let skirt = if with_skirt {
        super::snow_caps::skirt(&vertices, indices)
    } else {
        Vec::new()
    };
    let format = index_format_for(vertices.len());
    let mut mesh = upload_buffers(
        device,
        bytes,
        "mesh",
        &vertices,
        (&index_bytes(indices, format), &index_bytes(&skirt, format)),
        (indices.len(), skirt.len()),
        format,
    );
    mesh.version = source.version();
    mesh.skin = skinning.upload(source);
    if super::virtual_geometry::available(device) {
        mesh.clusters = super::virtual_geometry::upload(device, bytes, source, format);
    }
    if let Some((foliage, counted)) = super::foliage::upload(device, bytes, source) {
        mesh.foliage = Some(foliage);
        mesh._foliage_bytes = Some(counted);
    } else {
        let ledges = if with_skirt {
            super::snow_caps::ledges(&vertices, indices, Vec3::from(source.native_size()))
        } else {
            Vec::new()
        };
        // Where water gathers on it (a road's gutters) goes in beside them.
        match super::foliage::lowness_words(source) {
            Some(lows) if ledges.len() == lows.len() => {
                let both = super::foliage::interleave(&ledges, &lows);
                add_corner_words(
                    device,
                    bytes,
                    &mut mesh,
                    &both,
                    super::foliage::LEDGES_AND_LOWS,
                );
            }
            Some(lows) => add_corner_words(device, bytes, &mut mesh, &lows, super::foliage::LOWS),
            None => add_ledges(device, bytes, &mut mesh, &ledges),
        }
    }
    Some(mesh)
}

/// Gives `mesh` its corners' ledge widths (`snow_caps::ledges`), unless
/// there are none or it has foliage data, which takes their place.
pub(super) fn add_ledges(
    device: &wgpu::Device,
    bytes: &GpuBytes,
    mesh: &mut GpuMesh,
    words: &[u32],
) {
    add_corner_words(device, bytes, mesh, words, super::foliage::LEDGES);
}

/// Gives `mesh` its corners' words other than foliage (`mark` says what
/// they are: `foliage::LEDGES`, `LOWS` or `LEDGES_AND_LOWS`), unless there
/// are none or it already has foliage data or such words.
fn add_corner_words(
    device: &wgpu::Device,
    bytes: &GpuBytes,
    mesh: &mut GpuMesh,
    words: &[u32],
    mark: u32,
) {
    use wgpu::util::DeviceExt;
    if words.is_empty() || mesh.foliage.is_some() || mesh.ledges.is_some() {
        return;
    }
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("ledge corners"),
        contents: bytemuck::cast_slice(words),
        // Copied into the frame's foliage table.
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    });
    mesh._ledge_bytes = Some(bytes.count(buffer.size()));
    mesh.ledges = Some(buffer);
    mesh.ledges_mark = mark;
}

/// Brings `mesh` up to date with a new [`MeshSource::version`] of the same
/// mesh: its corners are written over the old ones, or, if their number
/// changed, the whole mesh is uploaded again. Broken data keeps the old.
pub(super) fn update_custom_mesh(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    (bytes, skinning): (&GpuBytes, &Skinning),
    mesh: &mut GpuMesh,
    source: &dyn MeshSource,
) {
    mesh.version = source.version();
    let Some(vertices) = custom_vertices(source) else {
        return;
    };
    let corners: &[u8] = bytemuck::cast_slice(&vertices);
    if corners.len() as u64 == mesh.vertices.size()
        && source.indices().len() == mesh.index_count as usize
    {
        queue.write_buffer(&mesh.vertices, 0, corners);
        mesh.bounds = vertex_bounds(&vertices);
    } else if let Some(fresh) = upload_custom_mesh(device, bytes, skinning, source) {
        *mesh = fresh;
    }
}

/// A caller's mesh as the GPU's corners, or `None` (with a warning) if
/// its data doesn't fit together. A mesh without triangles is `None`
/// too, with no warning: there is nothing of it to draw (a part of a
/// garment that lies wholly under another one has its corners left and
/// every triangle taken out).
pub(super) fn custom_vertices(source: &dyn MeshSource) -> Option<Vec<Vertex>> {
    let positions = source.positions();
    let normals = source.normals();
    let uvs = source.uvs();
    let tangents = source.tangents();
    let indices = source.indices();
    let count = positions.len();
    if indices.is_empty() {
        return None;
    }
    let fits = count > 0
        && normals.len() == count
        && (uvs.is_empty() || uvs.len() == count)
        && (tangents.is_empty() || tangents.len() == count)
        && !indices.is_empty()
        && indices.len().is_multiple_of(3)
        && indices.iter().all(|&index| (index as usize) < count);
    if !fits {
        log::warn!("mesh #{} has broken data, so it isn't drawn", source.key());
        return None;
    }
    Some(
        (0..count)
            .map(|i| Vertex {
                position: positions[i],
                normal: normals[i],
                uv: uvs.get(i).copied().unwrap_or_default(),
                tangent: tangents.get(i).copied().unwrap_or(mesh::NO_TANGENT),
            })
            .collect(),
    )
}

fn vertex_bounds(vertices: &[Vertex]) -> Bounds {
    Bounds::around(vertices.iter().map(|vertex| Vec3::from(vertex.position)))
}

/// The narrowest index format for a mesh of `corners` corners: 16-bit
/// while every index fits in 16 bits (up to 65,536 corners), as for the
/// built-in shapes, halving its indices' memory; 32-bit past that. Every
/// pass and ray tracing reads either ([`GpuMesh::index_format`]).
pub(super) fn index_format_for(corners: usize) -> wgpu::IndexFormat {
    if corners <= usize::from(u16::MAX) + 1 {
        wgpu::IndexFormat::Uint16
    } else {
        wgpu::IndexFormat::Uint32
    }
}

/// `indices` as an index buffer's bytes in `format`. For 16-bit, each must
/// be below 65,536, as [`index_format_for`] makes sure.
pub(super) fn index_bytes(indices: &[u32], format: wgpu::IndexFormat) -> Vec<u8> {
    match format {
        wgpu::IndexFormat::Uint16 => indices
            .iter()
            .flat_map(|&index| (index as u16).to_le_bytes())
            .collect(),
        wgpu::IndexFormat::Uint32 => bytemuck::cast_slice(indices).to_vec(),
    }
}

/// A mesh's index buffer, as every pass and ray tracing read it.
pub(super) fn index_buffer(device: &wgpu::Device, name: &str, indices: &[u8]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(name),
        contents: indices,
        usage: wgpu::BufferUsages::INDEX | MESH_READ | super::ray_tracing::blas_input(device),
    })
}

pub(super) fn upload_buffers(
    device: &wgpu::Device,
    bytes: &GpuBytes,
    name: &str,
    vertices: &[Vertex],
    (indices, skirt): (&[u8], &[u8]),
    (index_count, skirt_count): (usize, usize),
    index_format: wgpu::IndexFormat,
) -> GpuMesh {
    // The mesh's indices, then its skirt's (`snow_caps.rs`).
    let indices = [indices, skirt].concat();
    let indices = indices.as_slice();
    let corners = vertices;
    let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(name),
        contents: bytemuck::cast_slice(corners),
        // COPY_DST so a posed mesh's corners can be rewritten in place, and
        // COPY_SRC for the posing arena, which copies an animated mesh's
        // corners (renderer/posing.rs).
        usage: wgpu::BufferUsages::VERTEX
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC
            | MESH_READ
            | super::ray_tracing::blas_input(device),
    });
    let indices = index_buffer(device, name, indices);
    GpuMesh {
        bounds: vertex_bounds(corners),
        _bytes: bytes.count(vertices.size() + indices.size()),
        vertices,
        indices,
        index_count: index_count as u32,
        cap_index_count: (index_count + skirt_count) as u32,
        vertex_count: corners.len() as u32,
        index_format,
        version: 0,
        bent_at: None,
        skin: None,
        foliage: None,
        _foliage_bytes: None,
        ledges: None,
        ledges_mark: super::foliage::LEDGES,
        _ledge_bytes: None,
        clusters: None,
    }
}

/// Uploads a caller's texture without its `skipped_levels` largest mip
/// levels, or any wider or taller than `max_size`, and then without
/// `dropped` more (see [`create_texture`]), or `None` (with a warning) if
/// it has no pixels or the wrong number of them. A cooked texture
/// ([`TextureSource::bc7_levels`], or a normal map's
/// [`TextureSource::bc5_levels`]) goes up as its blocks when `blocks` is
/// `Some` and the GPU reads them. Levels its source left out
/// ([`TextureSource::levels_left_out`]) are left out on the GPU too, but
/// for those `blocks` holds: the left-out levels from its first number on,
/// read back ([`TextureSource::read_left_out`]); `Some((0, &[]))` when none
/// were.
pub(super) fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bytes: &GpuBytes,
    source: &dyn TextureSource,
    sizing: (u32, u32),
    dropped: u32,
    blocks: Option<(u32, &[Vec<u8>])>,
) -> Option<GpuTexture> {
    let (width, height) = source.size();
    let left_out = source.levels_left_out();
    if let Some(read) = blocks
        && device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
        && let Some(texture) = create_block_texture(
            device,
            queue,
            bytes,
            (
                width,
                height,
                &BlockLevels::of(left_out, source.bc7_levels(), read),
            ),
            sizing,
            dropped,
            Texels::Bc7,
        )
        .or_else(|| {
            create_block_texture(
                device,
                queue,
                bytes,
                (
                    width,
                    height,
                    &BlockLevels::of(left_out, source.bc5_levels(), read),
                ),
                sizing,
                dropped,
                Texels::Bc5,
            )
        })
    {
        return Some(texture);
    }
    let rgba = source.rgba();
    if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
        log::warn!(
            "texture #{} has broken data, so it isn't drawn",
            source.key()
        );
        return None;
    }
    Some(create_texture(
        device,
        queue,
        bytes,
        (width, height, rgba),
        sizing,
        dropped,
    ))
}

/// A cooked texture's levels in a block format, largest first, as the
/// renderer has them: the largest may be missing (left in their file and
/// not read back), the rest are there.
struct BlockLevels<'a> {
    /// Each level, `None` for one missing.
    levels: Vec<Option<&'a [u8]>>,
}

impl<'a> BlockLevels<'a> {
    /// The levels of a source holding `held` from level `left_out` down,
    /// with `read`'s from its first number on filled in.
    fn of(left_out: u32, held: &'a [Vec<u8>], (from, read): (u32, &'a [Vec<u8>])) -> Self {
        if held.is_empty() {
            return Self { levels: Vec::new() };
        }
        let levels = (0..left_out as usize + held.len())
            .map(|level| match level.checked_sub(left_out as usize) {
                Some(index) => Some(held[index].as_slice()),
                None => level
                    .checked_sub(from as usize)
                    .and_then(|index| read.get(index))
                    .map(Vec::as_slice),
            })
            .collect();
        Self { levels }
    }

    /// The first level from which every level is there.
    fn first_there(&self) -> u32 {
        self.levels
            .iter()
            .rposition(Option::is_none)
            .map_or(0, |missing| missing as u32 + 1)
    }
}

/// Uploads cooked `levels` in the block format `texels` (largest first, at
/// `width`×`height`, down to 1×1) as they are, sized like
/// [`create_texture`] and leaving out the missing ones, or `None` if there
/// are none, they don't match the size, or no level that fits starts with
/// whole 4×4 blocks (the RGBA path takes those).
fn create_block_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bytes: &GpuBytes,
    (width, height, levels): (u32, u32, &BlockLevels),
    (skipped_levels, max_size): (u32, u32),
    dropped: u32,
    texels: Texels,
) -> Option<GpuTexture> {
    let first_there = levels.first_there();
    let levels = &levels.levels;
    let full = (width, height, levels.len() as u32);
    let whole = width > 0
        && height > 0
        && first_there < full.2
        && levels.len() == mip_count(width, height) as usize
        && levels.iter().enumerate().all(|(level, data)| {
            let (width, height) = level_size(full, level as u32);
            data.is_none_or(|data| data.len() as u64 == texels.level_bytes(width, height))
        });
    if !whole {
        return None;
    }
    let max = max_size.min(device.limits().max_texture_dimension_2d);
    let fits = |level: u32| {
        let (width, height) = level_size(full, level);
        width <= max && height <= max
    };
    let smallest_skip = (0..full.2).find(|&level| fits(level))?;
    let wanted = smallest_skip.max(skipped_levels).min(full.2 - 1);
    // The largest level kept must be whole blocks: skip fewer if need be.
    let skipped = (smallest_skip..=wanted).rev().find(|&level| {
        let (width, height) = level_size(full, level);
        texels.can_start_at(width, height)
    })?;
    let (base_width, base_height) = level_size(full, skipped);
    let base = (base_width, base_height, full.2 - skipped);
    let dropped = dropped.min(texels.max_dropped(base));
    // Levels that aren't there go too: the first there starts whole
    // blocks (the source leaves out only down to one that does).
    let dropped = dropped.max(first_there.saturating_sub(skipped));
    let texture = empty_texture(device, texels, base, dropped);
    let kept = &levels[(skipped + dropped) as usize..];
    for (level, data) in kept.iter().enumerate() {
        let data = data.expect("every level from the first there is");
        let (width, height) = level_size(base, dropped + level as u32);
        let (width, height) = texels.stored_size(width, height);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width / 4 * 16),
                rows_per_image: Some(height / 4),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
    Some(finish_texture(texture, bytes, texels, base, dropped))
}

/// How many mip levels a `width`×`height` texture has, down to 1×1.
fn mip_count(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

/// Binds a material's `textures` (in [`MATERIAL_TEXTURES`] order) and
/// `maps` for the shader. Colors are read through sRGB views, the rest as
/// plain values. A toon ramp, in the specular map's place, is colors; a
/// skin's layer masks, in the emissive map's place, are values; a skin's
/// second colour map, in the occlusion map's place, is colors.
pub(super) fn create_material(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    samplers: &super::types::MaterialSamplers,
    textures: [&GpuTexture; MATERIAL_TEXTURES],
    mut maps: MapsUniform,
) -> GpuMaterial {
    // The levels the cut-out's alpha texture (its opacity map, or its base
    // colour) has left out, so `cut_out_blur` reads the level the hardware
    // does from the texture's full size.
    let alpha = if maps.settings[3] > 0.5 {
        textures[6]
    } else {
        textures[0]
    };
    maps.levels[0] = alpha.dropped as f32;
    let kind = super::lit_pipelines::ShadingKind::of(maps.shading);
    let ramp = maps.shading[0] == SHADING_TOON && maps.shading[1] == 0.0;
    // A skin's makeup and marking masks fill the emissive map's place:
    // values, not colours.
    let masks = maps.shading[0] == SHADING_SKIN && maps.specular[2] != 0.0;
    // A skin's second colour map fills the occlusion map's place: colours.
    let second_colour = maps.shading[0] == SHADING_SKIN && maps.uv_offset[2] > 0.0;
    let maps = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("material maps"),
        contents: bytemuck::bytes_of(&maps),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let [
        base,
        normal,
        metalness,
        roughness,
        occlusion,
        emissive,
        opacity,
        specular,
    ] = textures;
    let view = |binding, view| wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    };
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("material"),
        layout,
        entries: &[
            view(0, &base.srgb),
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&samplers.filtered),
            },
            wgpu::BindGroupEntry {
                binding: 10,
                resource: wgpu::BindingResource::Sampler(&samplers.cut_out),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: maps.as_entire_binding(),
            },
            view(3, &normal.linear),
            view(4, &metalness.linear),
            view(5, &roughness.linear),
            view(
                6,
                if second_colour {
                    &occlusion.srgb
                } else {
                    &occlusion.linear
                },
            ),
            view(
                7,
                if masks {
                    &emissive.linear
                } else {
                    &emissive.srgb
                },
            ),
            view(8, &opacity.linear),
            view(
                9,
                if ramp {
                    &specular.srgb
                } else {
                    &specular.linear
                },
            ),
        ],
    });
    // Every binding made gets a number of its own, never used again.
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    GpuMaterial {
        bind_group,
        _maps: maps,
        serial: MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        kind,
    }
}

/// Uploads RGBA pixels (width, height, pixels) with a full set of mipmaps
/// (smaller copies, so far away surfaces don't shimmer), with an sRGB and a
/// plain view. The `skipped_levels` largest are left out (the texture
/// quality), and so are any wider or taller than `max_size` (the GPU's
/// largest), so a huge texture still shows, just less sharp. What's left is
/// the texture's base size, and `dropped` more levels are left out for the
/// texture budget.
pub(super) fn create_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bytes: &GpuBytes,
    (width, height, rgba): (u32, u32, &[u8]),
    (skipped_levels, max_size): (u32, u32),
    dropped: u32,
) -> GpuTexture {
    let mut levels = mip_levels(width, height, rgba);
    let max = max_size.min(device.limits().max_texture_dimension_2d);
    let too_big = levels
        .iter()
        .take_while(|(width, height, _)| *width > max || *height > max)
        .count();
    // The last level is 1×1, so one is always left.
    let skipped = too_big.max(skipped_levels as usize).min(levels.len() - 1);
    levels.drain(..skipped);
    let base = (levels[0].0, levels[0].1, levels.len() as u32);
    let dropped = dropped.min(base.2 - 1);
    levels.drain(..dropped as usize);
    let texture = empty_texture(device, Texels::Rgba8, base, dropped);
    for (level, (width, height, pixels)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(*height),
            },
            wgpu::Extent3d {
                width: *width,
                height: *height,
                depth_or_array_layers: 1,
            },
        );
    }
    finish_texture(texture, bytes, Texels::Rgba8, base, dropped)
}

/// Records copying `old` without its `more` largest levels into a new
/// texture, for the texture budget: the smaller levels are already on the
/// GPU, so nothing is read from the caller. At least one level is kept.
pub(super) fn shrink_texture(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    bytes: &GpuBytes,
    old: &GpuTexture,
    more: u32,
) -> GpuTexture {
    let texels = old.texels;
    let dropped = (old.dropped + more).min(texels.max_dropped(old.base));
    let more = dropped - old.dropped;
    let texture = empty_texture(device, texels, old.base, dropped);
    let at = |texture, mip_level| wgpu::TexelCopyTextureInfo {
        texture,
        mip_level,
        origin: wgpu::Origin3d::ZERO,
        aspect: wgpu::TextureAspect::All,
    };
    for level in 0..texture.mip_level_count() {
        let (width, height) = level_size(old.base, dropped + level);
        let (width, height) = texels.stored_size(width, height);
        encoder.copy_texture_to_texture(
            at(&old.texture, level + more),
            at(&texture, level),
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
    finish_texture(texture, bytes, texels, old.base, dropped)
}

/// The width and height of mip `level` of a texture of `base` size (see
/// [`GpuTexture::base`]): each level is half the last, at least 1.
pub(super) fn level_size((width, height, _): (u32, u32, u32), level: u32) -> (u32, u32) {
    ((width >> level).max(1), (height >> level).max(1))
}

/// The bytes of a texture of `base` size without its `dropped` largest
/// levels (at least one is always kept).
pub(super) fn texture_bytes(texels: Texels, base: (u32, u32, u32), dropped: u32) -> u64 {
    (dropped.min(base.2 - 1)..base.2)
        .map(|level| {
            let (width, height) = level_size(base, level);
            texels.level_bytes(width, height)
        })
        .sum()
}

/// A material texture of `base` size without its `dropped` largest levels,
/// with nothing in it yet.
fn empty_texture(
    device: &wgpu::Device,
    texels: Texels,
    base: (u32, u32, u32),
    dropped: u32,
) -> wgpu::Texture {
    let (width, height) = level_size(base, dropped);
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("material texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: base.2 - dropped,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: texels.format(),
        // Copied from when the texture budget shrinks it.
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[texels.srgb_format()],
    })
}

/// Makes `texture`'s two views and counts its bytes.
fn finish_texture(
    texture: wgpu::Texture,
    bytes: &GpuBytes,
    texels: Texels,
    base: (u32, u32, u32),
    dropped: u32,
) -> GpuTexture {
    let linear = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let srgb = texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(texels.srgb_format()),
        ..Default::default()
    });
    GpuTexture {
        texture,
        srgb,
        linear,
        base,
        dropped,
        texels,
        bytes: bytes.count(texture_bytes(texels, base, dropped)),
    }
}

/// The image and each half-size copy of it, down to 1×1, as (width,
/// height, pixels). `Cow` lets the first be the caller's pixels, uncopied.
pub(super) fn mip_levels(width: u32, height: u32, rgba: &[u8]) -> Vec<(u32, u32, Cow<'_, [u8]>)> {
    let mut levels = vec![(width, height, Cow::Borrowed(rgba))];
    loop {
        let (width, height, pixels) = levels.last().expect("starts with one");
        if *width == 1 && *height == 1 {
            return levels;
        }
        let half = half_size(*width, *height, pixels);
        levels.push(half);
    }
}

/// An image at half the size (at least 1 pixel), each pixel the average of
/// the 2×2 it covers. Averaging the sRGB values rather than linear light is
/// slightly off, but not visibly for textures.
fn half_size(width: u32, height: u32, rgba: &[u8]) -> (u32, u32, Cow<'static, [u8]>) {
    let (half_width, half_height) = ((width / 2).max(1), (height / 2).max(1));
    let mut half = Vec::with_capacity(half_width as usize * half_height as usize * 4);
    for y in 0..half_height {
        for x in 0..half_width {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                // An odd last row or column is averaged with itself.
                let from_x = (x * 2 + dx).min(width - 1);
                let from_y = (y * 2 + dy).min(height - 1);
                let at = (from_y as usize * width as usize + from_x as usize) * 4;
                for (channel, total) in sum.iter_mut().enumerate() {
                    *total += u32::from(rgba[at + channel]);
                }
            }
            half.extend(sum.map(|total| ((total + 2) / 4) as u8));
        }
    }
    (half_width, half_height, Cow::Owned(half))
}

/// Returns the size to draw at, or `None` when the window has no area
/// (minimized windows report 0×0, and a GPU surface can't be zero-sized).
pub(super) fn drawable_size(width: u32, height: u32) -> Option<(u32, u32)> {
    (width > 0 && height > 0).then_some((width, height))
}

#[cfg(test)]
mod phone_tests {
    use super::*;

    /// The shaders as a phone builds them still parse and validate,
    /// although desktop tests only ever compile them whole, and the phone
    /// cuts are in all of them.
    #[test]
    fn the_phone_versions_of_the_lit_shaders_are_valid() {
        use wgpu::naga;
        for (source, cuts) in [
            (SCENE_SHADER, 10),
            (GRASS_SHADER, 10),
            (WATER_SHADER, 10),
            (TRACED_WATER_SHADER, 10),
            (TERRAIN_SHADER, 5),
        ] {
            assert_eq!(source.matches(PHONE_INSTEAD).count(), cuts);
            assert_eq!(source.matches(PHONE_END).count(), cuts);
            let phone = phone_version(source);
            assert!(!phone.contains(PHONE_INSTEAD) && phone.len() < source.len());
            let module = naga::front::wgsl::parse_str(&phone)
                .unwrap_or_else(|err| panic!("{}", err.emit_to_string(&phone)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|err| panic!("{}", err.emit_to_string(&phone)));
        }
    }

    #[test]
    fn a_phone_cut_puts_its_statement_in_place_of_the_part() {
        let source = "fn f() -> u32 {\n    // PHONE INSTEAD: return 0u;\n    let a = 1u;\n    return a;\n    // PHONE END\n}\n";
        assert_eq!(
            phone_version(source),
            "fn f() -> u32 {\n    return 0u;\n}\n"
        );
    }

    #[test]
    fn a_desktop_build_leaves_its_shaders_as_written() {
        if !axcenity_render_types::PHONE {
            assert!(matches!(for_this_device(SCENE_SHADER), Cow::Borrowed(_)));
        }
        assert!(matches!(for_this_device("fn f() {}"), Cow::Borrowed(_)));
    }
}
