//! The wgpu side: GPU setup, the window surface, buffers and drawing.
//!
//! `renderer.rs` owns the GPU types and draws a frame. `lighting.rs` plans
//! uniforms, tiles, shadows and batches. `post.rs` blooms, tone-maps and runs FXAA.
//! `ui_pass.rs` builds screen-space quads and the UI and sky pipelines.
//! `gpu.rs` uploads meshes, textures and materials. `sprites.rs` draws particles.
//! `terrain.rs` draws terrain chunks with their blended layers.
//! `occlusion.rs` draws the depth and normal prepass and ambient occlusion.
//! `environment.rs` bakes the sky into environment maps for reflections and
//! sky light.
//! `skinning.rs` uploads animated meshes' joints and weights, and each
//! frame's joints, so the vertex shader poses them.
//! `realtime_gi.rs` traces light probes again a few each frame, while
//! real-time GI is on.
//! `fog.rs` packs the frame's fog and, while volumetric fog is on, works
//! out the sun's and lamps' light in it.
//! `clouds.rs` packs the frame's clouds and keeps how far the wind has
//! carried them.
//! `culling.rs` tests bounds against each view, so what a view can't see
//! isn't drawn.
//! `gpu_timer.rs` measures the GPU's time per frame and per pass, for the
//! editor's profiler and the benchmarks.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::time::Duration;

use crate::draw_list::{
    DrawList, Shape, Skin, TextureSource, UiDrawItem, UiRectangle, UiText, is_turned,
};
use crate::graphics::{
    Capabilities, EffectiveGraphics, FrameReading, GraphicsSettings, POINT_SHADOW_FACES,
    ResolutionSteer, ShadowMapSize, Steering, read_capabilities,
};
use crate::mesh::{self};
pub use albedo::Albedos;
use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
#[cfg(feature = "debug-views")]
pub use capture::Capture;
pub use cpu_timer::CpuSection;
pub use culling::CullingBounds;
#[cfg(feature = "debug-views")]
pub use debug_views::{DebugView, Illuminance};
use glyphon::{
    Buffer, Cache as GlyphCache, FontSystem, Resolution, SwashCache, TextArea, TextAtlas,
    TextBounds, TextRenderer as GlyphTextRenderer, Viewport as TextViewport,
};
pub use gpu::pipeline_builds;
pub use gpu_particles::MAX_GPU_PARTICLES;
pub use gpu_timer::{
    DrawnPart, FramePass, PartPass, PartTimes, RayShadowStep, RayStep, part_label,
};
#[cfg(feature = "debug-views")]
pub use path_tracer::MOST_PATHS as PATH_TRACED_MOST_PATHS;
pub use posing::PosingStats;
pub use probe_bake::{BakedProbe, LIGHT_PROBE_BAKE_SIZE, LightProbeBaker, PROBE_BAKE_SIZE};
pub use ray_tracing::{RayCpuStep, RayTracingStats};
pub use surface_shaders::{ShaderError, SurfaceShader};

mod albedo;
mod atmosphere_sky;
mod auto_exposure;
mod camera_probe;
#[cfg(feature = "debug-views")]
mod capture;
mod cloud_trace;
mod clouds;
mod cluster_culling;
mod clusters;
mod cpu_timer;
mod culling;
mod cut_out_levels;
#[cfg(feature = "debug-views")]
mod debug_views;
mod decals;
mod depth_start;
mod encoders;
mod environment;
mod eye_panel;
mod eyes;
mod fog;
mod foliage;
mod frame_shots;
mod fsr3;
mod gpu;
mod gpu_particles;
mod gpu_timer;
mod grading;
mod grass;
mod grid;
mod lamp_shadows;
mod latency;
mod lens;
mod light_probes;
mod lighting;
mod lit_pipelines;
mod lod;
mod occlusion;
mod occlusion_probe;
mod parallel;
#[cfg(feature = "debug-views")]
mod path_tracer;
mod posing;
mod post;
mod probe;
mod probe_bake;
mod probes;
mod ray_ao;
mod ray_cut_outs;
mod ray_gi;
mod ray_gi_budget;
mod ray_groups;
mod ray_reflections;
mod ray_shadows;
mod ray_soft;
mod ray_still_cache;
mod ray_sway;
mod ray_tracing;
mod realtime_gi;
mod screen_reflections;
#[cfg(feature = "debug-views")]
mod sketch;
mod skinning;
mod snow_caps;
mod sprites;
mod sun_rays;
mod surface_shaders;
mod temporal;
mod terrain;
mod terrain_blend;
mod terrain_grass;
mod terrain_shore;
pub(crate) mod text;
mod texture_budget;
mod texture_jobs;
mod texture_need;
mod ui_pass;
mod undrawn;
mod uploads;
mod upscaling;
mod virtual_geometry;
mod water;

#[cfg(test)]
use crate::draw_list::{ChannelMap, MeshSource};
use culling::{Bounds, Frustum, Reach, ShadowView};
pub use eye_panel::EyePanel;
pub use eyes::{EyePicture, EyeShade, EyeView};
#[cfg(test)]
use glam::Vec3;
#[cfg(test)]
use gpu::mip_levels;
use gpu::{
    DepthUse, create_frame_bind_group, create_instance_buffer, create_material, create_pipeline,
    create_pipeline_for, create_shadow_layers, create_shadow_pipeline, create_shadow_views,
    create_target_texture, create_texture, drawable_size, index_buffer, index_bytes, shader_module,
    target_bytes, update_custom_mesh, upload_custom_mesh_with, upload_mesh, upload_texture,
};
use lighting::{
    DrawPlan, FarCascadeLods, FrameUses, camera_view_projection, casters_in_views, frame_uniform,
    linear_color, maps_uniform_of, material_textures, plan_draws, plan_lights, post_drawn,
    post_uniform, shadows_drawn, sun_reach, view_projection,
};
#[cfg(test)]
use lighting::{cascade_ends, light_raw, material_key, uv_matrix};
use lod::{Draw, LodStates, Resolved};
use occlusion::{create_edge_pipeline, edge_uniform, occlusion_uniform};
use parallel::write_pieces;
use skinning::Skinning;
use std::sync::Arc;

mod scene;
mod turned_text;
mod types;
mod ui_frame;

use text::TextLine;
use turned_text::{SHEET_KEY, ShapedText};
use types::*;
#[cfg(test)]
use ui_pass::ui_layers;
use ui_pass::{
    create_sky_pipeline, create_ui_image_pipeline, create_ui_pipeline, glyph_color, image_quad,
    ui_vertices,
};

/// Draws a scene into a window. The player uses this.
pub struct Renderer {
    /// The window's surface, `None` between [`Renderer::release_surface`]
    /// and [`Renderer::attach_surface`] (a mobile app in the background).
    surface: Option<wgpu::Surface<'static>>,
    /// Kept to make a surface for a new window ([`Renderer::attach_surface`]).
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    config: wgpu::SurfaceConfiguration,
    /// True while the window is minimized (zero-sized), when there's nothing to draw.
    minimized: bool,
    /// Whether the last frame wasn't drawn because the window can't show
    /// one ([`Renderer::hidden`]).
    hidden: bool,
    scene: ScenePipeline,
    /// How long the last frame was blocked getting its picture from the
    /// window and handing it back (vertical sync, or the GPU behind).
    present_wait: Duration,
    /// The card drawing, for performance reports.
    gpu: axcenity_perf_report::Gpu,
    /// The driver's compiled pipelines kept on disk, where the card offers
    /// it (Vulkan; `pipeline_cache.rs`), saved once the startup pipelines
    /// are built and again after the first frames.
    pipeline_cache: Option<crate::pipeline_cache::DiskPipelineCache>,
    /// How long the startup pipelines took to build.
    pipelines_ms: f64,
    frames_drawn: u32,
    /// `AXCENITY_FRAME_SHOTS`: two shown frames saved for a check.
    frame_shots: Option<frame_shots::FrameShots>,
    /// Only a renderer made for a VR headset ([`Renderer::on_headset`]):
    /// the headset's pictures. The scene is then drawn at their size, by
    /// [`Renderer::render_eyes`], and the window shows a copy of one eye.
    eyes: Option<eyes::EyeTargets>,
}

/// The frames after which the window's renderer saves its pipeline cache:
/// the first frame builds the scene's own pipelines, and a few seconds in
/// most materials have been seen. It's saved too after any later frame
/// that built lit pipelines for a kind of material first drawn then.
const SAVE_PIPELINES_AFTER: [u32; 2] = [1, 300];

/// Draws a scene into a texture instead of a window, using a GPU device that
/// someone else set up. The editor uses this for its viewport: egui owns the
/// window and shows the texture as an image.
pub struct TextureRenderer {
    scene: ScenePipeline,
    texture: wgpu::Texture,
    /// The texture seen as sRGB, so drawing converts linear light to sRGB
    /// the same way a window surface does.
    draw_view: wgpu::TextureView,
    /// The same texture seen as plain bytes, for others to show.
    view: wgpu::TextureView,
}

/// How many levels of detail an item can be drawn at, its own mesh included
/// (see [`RenderStats::lod_items`]).
pub const LOD_LEVELS: usize = lod::LOD_SCREEN_SIZES.len() + 1;

/// The most cascades the sun's shadows are drawn in (Ultra's four).
pub const SHADOW_CASCADE_COUNT: usize = gpu_timer::CASCADES;

/// Below these sizes on screen (the share of the view's height an item's
/// bounding sphere covers), an item draws its first, then second, simpler
/// copy; it switches back once 15% past the threshold.
pub const LOD_SCREEN_SIZES: [f32; LOD_LEVELS - 1] = lod::LOD_SCREEN_SIZES;

/// What the last frame drawn cost, for the editor's profiler.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderStats {
    /// Indexed draws, including the shadow passes'.
    pub draw_calls: u32,
    /// The command buffers the frame was submitted as: the parts it was
    /// recorded in (`TextureRenderer::set_frame_in_parts`).
    pub command_buffers: u32,
    /// Triangles those draws sent, counting every instance.
    pub triangles: u64,
    /// The corners of the meshes those draws sent, counting every instance.
    pub vertices: u64,
    /// The GPU's time for a recent frame (a frame or two behind), or `None`
    /// before the first reading or when it can't be measured.
    pub gpu_time: Option<Duration>,
    /// The last frame's work on the thread that drew it, in
    /// [`CpuSection::ALL`]'s order (see [`RenderStats::cpu_time`]).
    pub cpu_times: [Duration; CpuSection::COUNT],
    /// How long drawing the last frame was blocked waiting for an earlier
    /// frame's GPU work (`TextureRenderer::set_one_frame_ahead`): time
    /// the CPU spent waiting, not working.
    pub gpu_wait: Duration,
    /// False when the device can't take timestamps, so `gpu_time` and
    /// `pass_times` stay `None`.
    pub gpu_timing: bool,
    /// How many GPU measurements have come back so far: a reader that keeps
    /// every frame's time (`--bench`) takes `gpu_time` only when this grows.
    pub gpu_readings: u64,
    /// The GPU's time for each of the sun's shadow cascades (nearest
    /// first), within the Shadows pass: `None` for one that frame didn't
    /// draw (off, or kept from an earlier frame while the far cascades take
    /// turns).
    pub cascade_times: [Option<Duration>; SHADOW_CASCADE_COUNT],
    /// The GPU's time for each step of building the ray traced scene, in
    /// [`RayStep::ALL`]'s order, while `AXCENITY_RAY_STEP_TIMES` times
    /// them apart (`None` otherwise).
    pub ray_step_times: [Option<Duration>; RayStep::COUNT],
    /// The GPU's time for each step of ray traced shadows, in
    /// [`RayShadowStep::ALL`]'s order, while `AXCENITY_RAY_STEP_TIMES`
    /// times them apart (`None` otherwise, and for a step not run).
    pub ray_shadow_step_times: [Option<Duration>; RayShadowStep::COUNT],
    /// The frame's thread's time for each step of preparing the ray traced
    /// scene, in [`RayCpuStep::ALL`]'s order, while
    /// `AXCENITY_RAY_STEP_TIMES` is set (`None` otherwise, and while
    /// nothing traces rays): the "Ray traced scene" section, step by step.
    pub ray_cpu_times: [Option<Duration>; RayCpuStep::COUNT],
    /// Casters and triangles drawn into each cascade this frame.
    pub cascade_casters: [u32; SHADOW_CASCADE_COUNT],
    pub cascade_triangles: [u64; SHADOW_CASCADE_COUNT],
    /// Draw calls into each cascade this frame.
    pub cascade_draws: [u32; SHADOW_CASCADE_COUNT],
    /// Draw calls into the shadow views of spot and point lights this
    /// frame, and how many of those views (a spot light's, or one face of
    /// a point light's) were kept from an earlier frame because nothing
    /// they're drawn from changed.
    pub lamp_shadow_draws: u32,
    pub lamp_views_kept: u32,
    /// Sun cascades due to be drawn this frame that kept their layer
    /// instead, because nothing they're drawn from changed or moved.
    pub sun_cascades_kept: u32,
    /// Sun cascades drawn again only in part this frame: where their
    /// moving casters' shadows are or were (a walking character's), the
    /// rest kept.
    pub sun_cascades_in_part: u32,
    /// Sun cascades drawn whole this frame although only their moving
    /// casters changed, because those needed more than
    /// `IN_PART_MOST` (40%) of the layer (a windy forest's swaying plants).
    pub sun_cascades_too_wide: u32,
    /// Sun cascades drawn this frame whose view (the camera's, or the
    /// sun's) moved since they were last drawn: those can't be kept.
    pub sun_cascades_moved: u32,
    /// For each sun cascade whose still casters were unchanged this frame,
    /// the share of its layer its moving casters' shadows are or were in,
    /// in percent rounded up (0 if none moved or it wasn't compared).
    pub sun_moving_percent: [u32; SHADOW_CASCADE_COUNT],
    /// The GPU's time for each pass of the frame `gpu_time` measured, in
    /// [`FramePass::ALL`]'s order: `None` for a pass that frame didn't draw
    /// (see [`RenderStats::pass_time`]).
    pub pass_times: [Option<Duration>; FramePass::COUNT],
    /// The depth prepass's and the scene pass's GPU time by what was drawn
    /// (terrain, scattered items, other items, the sky), for the frame
    /// `gpu_time` measured: `None` for what it didn't draw, and all `None`
    /// on a device that can't stamp inside a pass (see
    /// [`RenderStats::part_time`]).
    pub part_times: PartTimes,
    /// Items in the draw list.
    pub items_submitted: u32,
    /// Items the scene pass drew: those submitted in the camera's view,
    /// less any whose mesh couldn't be uploaded.
    pub items_drawn: u32,
    /// Instanced draws in the scene pass, one per mesh and material.
    pub batches: u32,
    /// Of the frame's draw calls: the prepass's, the motion vectors' pass's
    /// and those drawing the cut-out surfaces' depth before the scene is
    /// lit. The scene pass's are `batches`; the rest are the shadow views'.
    pub prepass_draws: u32,
    pub motion_draws: u32,
    pub depth_fill_draws: u32,
    /// Whether the scene pass's depth started from the prepass's, not
    /// from the far plane (renderer/depth_start.rs).
    pub depth_from_prepass: bool,
    /// The exposure the picture was drawn with: the world's `Exposure`, or
    /// automatic exposure's while the world asks for it.
    pub exposure: f32,
    /// Whether automatic exposure is still easing toward the scene's
    /// brightness: a viewport that draws only when something changes
    /// should draw again until it isn't.
    pub exposure_adapting: bool,
    /// Of the solid batches in view, those of scattered items (a
    /// terrain's painted plants, stones and litter), and the items in
    /// them: a draw each in the prepass and in the scene pass.
    pub scattered_batches: u32,
    pub scattered_items: u32,
    /// Items outside the camera's view, so not drawn by the scene pass.
    pub items_culled: u32,
    /// Casters drawn into the shadow views (each cascade and shadowing spot
    /// light), counted once per view.
    pub shadow_casters_drawn: u32,
    /// Casters left out of a shadow view they couldn't reach, counted once
    /// per view.
    pub shadow_casters_culled: u32,
    /// Sprites (particles) outside the camera's view.
    pub sprites_culled: u32,
    /// Projected decals drawn, and those left out: outside the view, past
    /// the graphics settings' count or distance, or all of them at Low.
    pub decals_drawn: u32,
    pub decals_left_out: u32,
    /// Items in the camera's view whose mesh has levels of detail, by the
    /// level they're drawn at: 0 is the mesh itself, then its simpler
    /// copies. An item cross-fading between two counts at the one coming in.
    pub lod_items: [u32; LOD_LEVELS],
    /// Items the camera drew as clusters of their mesh (virtual geometry,
    /// `docs/rendering/virtual-geometry.md`), the clusters it picked for
    /// them, and the indirect draws those came to (a run of clusters next
    /// to one another in the mesh is one).
    pub cluster_items: u32,
    pub clusters_drawn: u32,
    pub cluster_draws: u32,
    /// Clusters the shadow views drew of casters with clusters, every
    /// view's (VG4).
    pub shadow_clusters_drawn: u32,
    /// Items the camera drew from their mesh's page of coarse clusters,
    /// its full mesh not on the GPU (VG5).
    pub cluster_page_items: u32,
    /// Materials' surface shaders compiled into pipelines, and those that
    /// don't compile (drawn in the error color).
    pub surface_shaders: u32,
    pub broken_shaders: u32,
    /// Particles kept on the GPU: every GPU particle emitter's capacity
    /// (alive or not, as nothing is read back).
    pub gpu_particles: u32,
    /// Bytes of textures on the GPU, every mip level included, counted when
    /// uploaded and when freed.
    pub texture_bytes: u64,
    /// Bytes of mesh vertices and indices on the GPU, counted the same way.
    pub mesh_bytes: u64,
    /// What `texture_bytes` would be with no level left out to fit the
    /// texture memory budget: more than the budget when a scene's
    /// textures don't fit it ([`RenderStats::memory_warnings`]).
    pub texture_bytes_wanted: u64,
    /// Surface textures on the GPU without the levels no view can read
    /// (`texture_need.rs`), and those levels' bytes: what reading textures
    /// by need saves.
    pub textures_at_need: u32,
    pub texture_bytes_unneeded: u64,
    /// Textures whose larger levels are being read back from their files
    /// for a view that wants them (`TextureSource::levels_left_out`).
    pub texture_reads_waiting: u32,
    /// How many meshes and textures have been freed to fit the memory
    /// budgets since the renderer was made or its graphics settings last
    /// changed, in a renderer that keeps what stops being drawn
    /// (`set_keep_undrawn`).
    pub freed_for_budget: u64,
    /// Bytes of the frame's own targets: HDR, depth, MSAA, bloom, FXAA,
    /// prepass and ambient occlusion targets, the shadow maps, the sky's
    /// environment maps and sky image, and the turned-text sheet: the sum
    /// of `targets`.
    pub target_bytes: u64,
    /// `target_bytes` by what they're for (RP11).
    pub targets: TargetBytes,
    /// Bytes of buffers: instances, lights, tiles, uniforms, UI vertices
    /// and GPU particles.
    pub buffer_bytes: u64,
    /// Hardware ray tracing's acceleration structures this frame: all zero
    /// while nothing traces rays.
    pub ray_tracing: RayTracingStats,
    /// Ray traced GI's batch this frame and, traced in software, the scene
    /// its rays walk: all zero while it's off.
    pub gi: GiStats,
    /// Skinned and morphed items posed once this frame by the posing pass
    /// (CO8), which every pass then reads.
    pub posing: PosingStats,
}

/// Ray traced GI's batch of light probes this frame, what the pass last
/// measured them at (its time budget's own timestamps,
/// `ray_gi_budget.rs`), and, while its rays are traced in software, what
/// their scene holds (`ray_soft.rs`), for `--bench`
/// (`docs/rendering/ray-tracing.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GiStats {
    /// Probes traced with rays, and relit from what their rays last found.
    pub traced: u32,
    pub relit: u32,
    /// The share of the setting's batch drawn, to fit the time budget (1:
    /// all of it).
    pub scale: f32,
    /// The trace's and the relight's GPU time for the last batch measured
    /// (a frame or two behind), `None` before one is, or with no timestamps.
    pub trace_time: Option<Duration>,
    pub relight_time: Option<Duration>,
    /// The software scene's items, the meshes they share (with a BVH
    /// each) and those meshes' triangles; meshes still being built.
    pub items: u32,
    pub meshes: u32,
    pub triangles: u64,
    pub meshes_waiting: u32,
    /// Of `items`: terrain chunks and items scattered over it, each with
    /// the triangles of its own mesh (an item at a time, so a mesh shared
    /// by many counts many times).
    pub terrain_items: u32,
    pub terrain_triangles: u64,
    pub scattered_items: u32,
    pub scattered_triangles: u64,
    /// Plants within reach the software scene left out (too small, or
    /// past the plants' reach).
    pub small_plants: u32,
}

/// The bytes of a renderer's own targets by what they're for
/// ([`RenderStats::targets`]), to see where video memory goes (realism pass
/// RP11). Each is counted from its textures' sizes and formats, as
/// [`RenderStats::target_bytes`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TargetBytes {
    /// The scene's HDR color and depth, MSAA, FXAA, upscaling, bloom and
    /// depth of field.
    pub scene: u64,
    /// The depth and normal prepass and ambient occlusion's targets.
    pub prepass: u64,
    /// Motion vectors, TAA's history and motion blur's target.
    pub temporal: u64,
    /// The sun's cascaded shadow maps.
    pub sun_shadows: u64,
    /// Spot and point lights' shadow maps, with the copies of their still
    /// casters kept between frames.
    pub lamp_shadows: u64,
    /// The sky's environment maps and image, and the traced clouds.
    pub sky: u64,
    /// Reflection probes' cubemaps, with the camera's own probe.
    pub reflection_probes: u64,
    /// Real-time and ray traced GI, and software ray tracing's scene.
    pub global_illumination: u64,
    /// Screen-space and ray traced reflections, and water's copy of the
    /// scene.
    pub reflections: u64,
    /// The volumetric fog's grids.
    pub volumetric_fog: u64,
    /// Foliage's per-corner wind data.
    pub foliage: u64,
    /// The sheet turned text is drawn onto.
    pub text_sheet: u64,
}

impl TargetBytes {
    /// Every kind added up.
    pub fn total(&self) -> u64 {
        self.kinds().iter().map(|(_, bytes)| bytes).sum()
    }

    /// Each kind with a name to show it by, largest share first in a
    /// typical scene.
    pub fn kinds(&self) -> [(&'static str, u64); 12] {
        [
            ("scene", self.scene),
            ("prepass", self.prepass),
            ("temporal", self.temporal),
            ("sun shadows", self.sun_shadows),
            ("lamp shadows", self.lamp_shadows),
            ("sky", self.sky),
            ("reflection probes", self.reflection_probes),
            ("GI", self.global_illumination),
            ("reflections", self.reflections),
            ("volumetric fog", self.volumetric_fog),
            ("foliage", self.foliage),
            ("text sheet", self.text_sheet),
        ]
    }
}

impl RenderStats {
    /// The GPU memory this renderer counts, by kind, in MB, for a
    /// performance report's notes and the console (RP11): textures, meshes,
    /// buffers, then each kind of target that has any.
    pub fn memory_note(&self) -> String {
        let mb = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
        let targets: Vec<String> = self
            .targets
            .kinds()
            .iter()
            .filter(|(_, bytes)| *bytes > 0)
            .map(|(name, bytes)| format!("{name} {:.0}", mb(*bytes)))
            .collect();
        format!(
            "GPU memory {:.0} MB: textures {:.0}, meshes {:.0}, buffers {:.0}, targets {:.0} ({})",
            mb(self.texture_bytes + self.mesh_bytes + self.target_bytes + self.buffer_bytes),
            mb(self.texture_bytes),
            mb(self.mesh_bytes),
            mb(self.buffer_bytes),
            mb(self.target_bytes),
            targets.join(", ")
        )
    }

    /// The last frame's time in `section` on the thread that drew it.
    pub fn cpu_time(&self, section: CpuSection) -> Duration {
        self.cpu_times[section as usize]
    }

    /// The GPU's time for `pass`, if it was measured and drawn.
    pub fn pass_time(&self, pass: FramePass) -> Option<Duration> {
        self.pass_times[pass as usize]
    }

    /// The GPU's time for `part` within `pass`, if it was measured and
    /// drawn.
    pub fn part_time(&self, pass: PartPass, part: DrawnPart) -> Option<Duration> {
        self.part_times[pass as usize][part as usize]
    }
}

/// A window's drawing surface and the graphics instance it was made with:
/// the part of [`Renderer::new`] that must be done on the window's own
/// thread (macOS and iOS make a window's layer only there). The rest,
/// [`Renderer::on_surface`], can be done on another thread, so the
/// window keeps answering while shaders compile.
pub struct WindowSurface {
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    made: web_time::Instant,
}

impl WindowSurface {
    /// Makes the drawing surface for `target`, which is usually a window.
    pub fn new(target: impl Into<wgpu::SurfaceTarget<'static>>) -> Result<Self> {
        // DirectX 12 on Windows, Metal on macOS, Vulkan on Linux
        // (`adapters`).
        let made = web_time::Instant::now();
        let instance = crate::adapters::instance();
        log::debug!(
            "graphics instance made in {} ms",
            made.elapsed().as_millis()
        );
        let surface = instance
            .create_surface(target)
            .context("could not create a drawing surface for the window")?;
        Ok(Self {
            instance,
            surface,
            made,
        })
    }
}

/// An open graphics device and what it was opened from.
struct Opened {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// What a renderer's device is opened with on `adapter`'s card.
fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    let mut descriptor = wgpu::DeviceDescriptor {
        label: Some("axcenity device"),
        // Cooked textures go up as BC7 where the GPU reads it
        // (every desktop GPU); otherwise they're decoded. Timestamps
        // are asked for where the GPU has them, for the frame-rate
        // readout and `--bench`; frames are only timed while
        // `set_gpu_timing` is on.
        required_features: adapter.features()
            & (wgpu::Features::TEXTURE_COMPRESSION_BC
                | wgpu::Features::TIMESTAMP_QUERY
                | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES),
        ..Default::default()
    };
    // Hardware ray tracing where the GPU has it, for the optional ray
    // traced effects.
    crate::adapters::with_ray_queries(adapter, &mut descriptor);
    crate::pipeline_cache::with_pipeline_cache(adapter, &mut descriptor);
    descriptor
}

impl Renderer {
    /// Sets up the GPU to draw into `target`, which is usually a window.
    /// `width` and `height` are the target's size in physical pixels.
    pub async fn new(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self> {
        Self::on_surface(WindowSurface::new(target)?, width, height, |_| {
            GraphicsSettings::default()
        })
        .await
    }

    /// Sets up the GPU to draw into `window`'s surface: opens the device
    /// and makes every pipeline, which can take many seconds on a small
    /// card the first time. Can run on any thread. `settings` gives the
    /// settings to start with once the device's capabilities are known:
    /// the pipelines are made for them, so setting them after
    /// (`set_graphics`) doesn't make the pipelines again.
    pub async fn on_surface(
        window: WindowSurface,
        width: u32,
        height: u32,
        settings: impl FnOnce(&Capabilities) -> GraphicsSettings,
    ) -> Result<Self> {
        let WindowSurface {
            instance,
            surface,
            made: starting,
        } = window;
        let adapter = crate::adapters::adapter(&instance, Some(&surface))
            .await
            .context("no compatible graphics card found")?;
        log::info!(
            "using graphics adapter: {:?} ({} ms since the instance)",
            adapter.get_info(),
            starting.elapsed().as_millis()
        );
        let descriptor = device_descriptor(&adapter);
        let (device, queue) = adapter
            .request_device(&descriptor)
            .await
            .context("could not open the graphics device")?;
        crate::adapters::watch_device(&device, "renderer");
        log::debug!(
            "graphics device open {} ms since the instance",
            starting.elapsed().as_millis()
        );
        Self::with_device(
            Opened {
                instance,
                adapter,
                device,
                queue,
            },
            Some(surface),
            (width, height),
            None,
            settings,
        )
    }

    /// Sets up the GPU to draw into a VR headset: opens the graphics
    /// device the headset's OpenXR runtime asks for (`xr` and `system`
    /// are the host's instance and headset), starts a session on it,
    /// and makes every pipeline for pictures of `eye_size` pixels an eye.
    /// `mirror` (a window, and its size in physical pixels) shows a copy
    /// of the left eye, when the headset's graphics card can draw to it;
    /// a host with no window on this device passes `None`. `settings` picks the settings to start with, drawn as
    /// [`GraphicsSettings::for_headset`] makes them.
    ///
    /// The host makes each eye's swapchain on the session it gets back
    /// (in [`HeadsetLink::format`], `eye_size`, one layer, usable as a
    /// colour target and sampled) and hands them to
    /// [`Renderer::set_eye_pictures`]; each frame it then calls
    /// [`Renderer::render_eyes`]. Can run on any thread on Windows and
    /// Linux, and can take as long as [`Renderer::on_surface`].
    ///
    /// [`HeadsetLink::format`]: crate::headset::HeadsetLink::format
    #[cfg(feature = "openxr")]
    pub fn on_headset(
        mirror: Option<(wgpu::SurfaceTarget<'static>, (u32, u32))>,
        xr: &openxr::Instance,
        system: openxr::SystemId,
        eye_size: (u32, u32),
        settings: impl FnOnce(&Capabilities) -> GraphicsSettings,
    ) -> Result<(Self, crate::headset::HeadsetLink)> {
        let starting = web_time::Instant::now();
        let crate::headset::HeadsetGraphics {
            instance,
            adapter,
            device,
            queue,
            link,
            format,
        } = crate::headset::open(xr, system, device_descriptor)?;
        crate::adapters::watch_device(&device, "renderer");
        log::info!(
            "using the headset's graphics adapter: {:?} ({} ms)",
            adapter.get_info(),
            starting.elapsed().as_millis()
        );
        // The window's copy is a nicety: a card that can't draw to the
        // window (a headset on a second card) still plays.
        let (target, (width, height)) = match mirror {
            Some((target, size)) => (Some(target), size),
            // No window of this device's to copy to (the editor): sized
            // as an eye, for whoever reads the copy back.
            None => (None, eye_size),
        };
        let surface = target.and_then(|target| match instance.create_surface(target) {
            Ok(surface) if adapter.is_surface_supported(&surface) => Some(surface),
            Ok(_) => {
                log::warn!("the headset's graphics card can't draw to the window: no mirror");
                None
            }
            Err(err) => {
                log::warn!("no drawing surface for the window ({err}): no mirror");
                None
            }
        });
        let renderer = Self::with_device(
            Opened {
                instance,
                adapter,
                device,
                queue,
            },
            surface,
            (width, height),
            Some((format, eye_size)),
            |capabilities| settings(capabilities).for_headset(),
        )?;
        Ok((renderer, link))
    }

    /// The rest of setting up, on an open device: the window's surface
    /// (`None` for a headset with no mirror) and every pipeline. `eyes` is
    /// a headset's picture format and size, which the scene is then drawn
    /// in; else it's drawn in the surface's.
    fn with_device(
        opened: Opened,
        surface: Option<wgpu::Surface<'static>>,
        (width, height): (u32, u32),
        eyes: Option<(wgpu::TextureFormat, (u32, u32))>,
        settings: impl FnOnce(&Capabilities) -> GraphicsSettings,
    ) -> Result<Self> {
        let Opened {
            instance,
            adapter,
            device,
            queue,
        } = opened;
        let (width, height) = drawable_size(width, height).unwrap_or((1, 1));
        let mut config = match &surface {
            Some(surface) => surface
                .get_default_config(&adapter, width, height)
                .context("the graphics card cannot draw to this window")?,
            // Never configured: there's no surface to draw to.
            None => wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: wgpu::TextureFormat::Bgra8UnormSrgb,
                color_space: wgpu::SurfaceColorSpace::default(),
                width,
                height,
                present_mode: wgpu::PresentMode::AutoNoVsync,
                desired_maximum_frame_latency: 2,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: Vec::new(),
            },
        };
        if let Some(surface) = &surface {
            // An sRGB surface converts the shader's linear colors for the screen.
            let formats = surface.get_capabilities(&adapter).formats;
            match formats.iter().find(|format| format.is_srgb()) {
                Some(&format) => config.format = format,
                // A web page's canvas (WebGPU) offers no sRGB format, but
                // lets the frame be viewed as one: the same conversion.
                None if config.format.add_srgb_suffix() != config.format => {
                    config.view_formats = vec![config.format.add_srgb_suffix()];
                }
                None => log::warn!(
                    "no sRGB surface format available ({formats:?}); colors will look too dark"
                ),
            }
            // `AXCENITY_VSYNC=off` draws as fast as the GPU can (no wait for the
            // display), for benchmarks such as the cross-engine XB10k scene. A
            // headset's frames are paced by its runtime: waiting for the
            // monitor too would hold them to the monitor's rate.
            if eyes.is_some() || vsync_off(std::env::var("AXCENITY_VSYNC").ok().as_deref()) {
                config.present_mode = wgpu::PresentMode::AutoNoVsync;
            }
        }
        // `AXCENITY_FRAME_SHOTS`: the frames must be copyable, set before configuring.
        let frame_shots = surface.as_ref().and_then(|surface| {
            let supported = surface.get_capabilities(&adapter).usages;
            frame_shots::FrameShots::asked(supported, &mut config.usage)
        });
        if let Some(surface) = &surface {
            surface.configure(&device, &config);
        }
        let capabilities = read_capabilities(&device, Some(&adapter.get_info()));
        let gpu = crate::gpu_report(&adapter);
        let mut pipeline_cache =
            crate::pipeline_cache::DiskPipelineCache::open(&device, &adapter.get_info());
        let building = web_time::Instant::now();
        let settings = settings(&capabilities);
        let (scene_format, (scene_width, scene_height)) =
            eyes.unwrap_or((drawn_format(&config), (width, height)));
        let eyes = eyes.map(|(format, size)| eyes::EyeTargets {
            size,
            format,
            views: [Vec::new(), Vec::new()],
            mirror: surface
                .is_some()
                .then(|| eyes::Mirror::new(&device, drawn_format(&config))),
            copy: None,
        });
        let mut scene = ScenePipeline::new(
            device,
            queue,
            scene_format,
            scene_width,
            scene_height,
            capabilities,
            settings,
        );
        scene.time_gpu = false;
        // A window's frames are shown: never more than one waiting behind
        // the one the GPU draws (`TextureRenderer::set_one_frame_ahead`).
        // A headset's runtime paces its frames itself.
        scene.one_frame_ahead = eyes.is_none();
        // Its first frame lights parts with the standard kind's pipelines:
        // built here, behind the loading screen (renderer/lit_pipelines.rs).
        scene.prepare_lit_pipelines();
        let pipelines_ms = building.elapsed().as_secs_f64() * 1000.0;
        log::info!("graphics pipelines ready in {pipelines_ms:.0} ms");
        // Saved at once, not only after the first frames: a phone app can be
        // closed, or its screen off, before it draws one (a Quest 3 started
        // asleep lost its 15 s of pipelines, 2026-12-22).
        if let Some(cache) = &mut pipeline_cache {
            cache.save();
        }

        Ok(Self {
            surface,
            instance,
            adapter,
            minimized: false,
            hidden: false,
            scene,
            config,
            present_wait: Duration::ZERO,
            gpu,
            pipeline_cache,
            pipelines_ms,
            frames_drawn: 0,
            frame_shots,
            eyes,
        })
    }

    /// The card drawing and what it can do, for performance reports and
    /// the hardware report.
    pub fn gpu_report(&self) -> &axcenity_perf_report::Gpu {
        &self.gpu
    }

    /// How long the startup pipelines took to build, in milliseconds.
    pub fn pipelines_ms(&self) -> f64 {
        self.pipelines_ms
    }

    /// What the disk pipeline cache found and wrote; `None` where there's
    /// none (not Vulkan, or `AXCENITY_PIPELINE_CACHE=off`).
    pub fn pipeline_cache_stats(&self) -> Option<crate::pipeline_cache::CacheStats> {
        self.pipeline_cache.as_ref().map(|cache| cache.stats())
    }

    /// The startup pipelines' build time and what the disk pipeline cache
    /// found, for a performance report's notes: a cold start and a warm one
    /// are told apart by it.
    pub fn pipelines_note(&self) -> String {
        let cache = match self.pipeline_cache_stats() {
            Some(stats) => format!(
                "pipeline cache {} ({:.1} MB)",
                stats.found.label(),
                stats.loaded_bytes as f64 / 1e6
            ),
            None => "no pipeline cache (not Vulkan, or turned off)".to_owned(),
        };
        format!(
            "startup pipelines built in {:.0} ms, {cache}",
            self.pipelines_ms
        )
    }

    /// What wgpu's memory allocator holds, by name, for a performance
    /// report's notes: acceleration structures and the rest the renderer's
    /// own memory counts leave out, and memory taken from the driver but
    /// not in use (`allocations.rs`). `None` where the backend doesn't say.
    pub fn allocations_note(&self) -> Option<String> {
        crate::allocations::note(&self.scene.device)
    }

    /// Saves the pipeline cache now (on a thread) if pipelines were added,
    /// for example after a level loads or when a phone app goes to the
    /// background. It's also saved once the startup pipelines are built,
    /// after the first frames and when the renderer closes.
    pub fn save_pipeline_cache(&mut self) {
        if let Some(cache) = &mut self.pipeline_cache {
            cache.save();
        }
    }

    /// Times the GPU's frame and passes (in [`Renderer::stats`]) while on,
    /// where the GPU can take timestamps. Off at first: a timed frame
    /// costs a few tiny GPU passes and a readback.
    pub fn set_gpu_timing(&mut self, on: bool) {
        self.scene.time_gpu = on || self.scene.steer.is_some();
    }

    /// Dynamic resolution (PI-4, `GraphicsSettings::dynamic_resolution`):
    /// call once a frame after [`render`](Self::render), with the frame's
    /// CPU work (not its waits for the GPU or the display) where the host
    /// knows it. Moves the render scale for the next frame and returns
    /// it, or `None` while dynamic resolution is off. The GPU is timed
    /// while it's on.
    pub fn steer_resolution(&mut self, cpu_work: Option<Duration>) -> Option<f32> {
        self.scene.steer_resolution(cpu_work)
    }

    /// Dynamic resolution's scale now, why it last stayed or moved, and
    /// the average scale since [`reset_resolution_average`](Self::reset_resolution_average),
    /// or `None` while it's off.
    pub fn resolution_steering(&self) -> Option<(f32, Steering, f32)> {
        self.scene
            .steer
            .as_ref()
            .map(|steer| (steer.scale(), steer.steering(), steer.average_scale()))
    }

    /// Starts dynamic resolution's average scale again (a benchmark's
    /// measured frames start).
    pub fn reset_resolution_average(&mut self) {
        if let Some(steer) = &mut self.scene.steer {
            steer.reset_average();
        }
    }

    /// Whether the GPU can be timed at all.
    pub fn can_time_gpu(&self) -> bool {
        self.scene.gpu_timer.is_some()
    }

    /// Waits for the display's refresh before showing each frame (on, the
    /// default), or shows frames as soon as they're drawn. `--bench` turns
    /// it off so frame times are the engine's, not the display's.
    pub fn set_vsync(&mut self, on: bool) {
        // A headset's runtime paces its frames; the window's copy never
        // waits for the monitor.
        let on = on && self.eyes.is_none();
        let mode = if on {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        if self.config.present_mode != mode {
            self.config.present_mode = mode;
            if !self.minimized
                && let Some(surface) = &self.surface
            {
                surface.configure(&self.scene.device, &self.config);
            }
        }
    }

    /// What the last frame drawn cost: counts, memory and, while
    /// [`Renderer::set_gpu_timing`] is on, the GPU's times.
    pub fn stats(&self) -> RenderStats {
        self.scene.stats()
    }

    /// Whether the last frame wasn't drawn because the window can't show
    /// one: it's minimized, or the system said it's covered or handed no
    /// picture over in time. Nothing paces such frames (no picture is
    /// presented), so a host should space them out itself.
    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// How long the last frame was blocked on the window: getting a picture
    /// to draw into and presenting it. Vertical sync, or a GPU frames
    /// behind, shows up here rather than as work.
    pub fn present_wait(&self) -> Duration {
        self.present_wait
    }

    /// Times each frame from its start to its picture being finished on
    /// the GPU, while `on`: the part of input latency the engine decides
    /// (`docs/benchmarks.md`). It keeps a thread looking at the GPU, so
    /// only benchmarks turn it on.
    pub fn watch_latency(&mut self, on: bool) {
        self.scene.watch_latency(on);
    }

    /// The next frame drawn started at `at`: when its host read the input
    /// it shows. Only matters while [`Self::watch_latency`] is on.
    pub fn frame_started(&mut self, at: web_time::Instant) {
        self.scene.frame_started(at);
    }

    /// The watched frames' times since last asked, oldest first.
    pub fn take_latencies(&self) -> Vec<Duration> {
        self.scene.take_latencies()
    }

    /// Whether a frame waits for the frame before the last to finish on
    /// the GPU (on for a window's renderer; see
    /// [`TextureRenderer::set_one_frame_ahead`]). Off lets frames queue as
    /// deep as the swapchain, to measure what the limit is worth.
    pub fn set_one_frame_ahead(&mut self, on: bool) {
        self.scene.one_frame_ahead = on;
    }

    /// The part of [`Renderer::present_wait`] the last frame spent waiting
    /// for the frame before the one before it to finish on the GPU: a
    /// window's renderer is always one frame ahead
    /// (`TextureRenderer::set_one_frame_ahead`), so more than nothing here
    /// means the GPU is the slower side.
    pub fn gpu_wait(&self) -> Duration {
        self.scene.gpu_wait
    }

    /// The size frames are drawn at, in physical pixels: the window's as
    /// it really is, which may be smaller than a host asked for.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Call when the window changes size. Sizes are in physical pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        let Some((width, height)) = drawable_size(width, height) else {
            self.minimized = true;
            return;
        };
        self.minimized = false;
        self.config.width = width;
        self.config.height = height;
        if let Some(surface) = &self.surface {
            surface.configure(&self.scene.device, &self.config);
        }
        // A headset's scene is its eyes' size, whatever the window's.
        if self.eyes.is_none() {
            self.scene.resize(width, height);
        }
    }

    /// Lets go of the window's surface, keeping the device, pipelines and
    /// everything uploaded: what a mobile app does when it goes to the
    /// background, where the OS takes the window's surface away. Waits for
    /// the GPU first, so nothing drawn is still using it. Frames aren't
    /// drawn ([`Renderer::render`] returns at once, as when minimized)
    /// until [`Renderer::attach_surface`].
    pub fn release_surface(&mut self) {
        if self.surface.is_none() {
            return;
        }
        // A lost device shows up on the next submit.
        let _ = self.scene.device.poll(wgpu::PollType::wait_indefinitely());
        self.surface = None;
    }

    /// Draws into `target` from now on: a new surface for the same GPU
    /// (the window back from the background, or a new one), at `width` ×
    /// `height` physical pixels. Fails, keeping no surface, if the GPU
    /// can't show this renderer's picture format there.
    pub fn attach_surface(
        &mut self,
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<()> {
        self.release_surface();
        let surface = self
            .instance
            .create_surface(target)
            .context("could not create a drawing surface for the window")?;
        if !self.adapter.is_surface_supported(&surface) {
            anyhow::bail!("this graphics card can't draw to the new window");
        }
        // The pipelines were built for the first surface's format.
        let formats = surface.get_capabilities(&self.adapter).formats;
        if !formats.contains(&self.config.format) {
            anyhow::bail!(
                "the new window can't show {:?} (it offers {formats:?})",
                self.config.format
            );
        }
        self.surface = Some(surface);
        self.resize(width, height);
        Ok(())
    }

    /// Whether there's a surface to draw into (see
    /// [`Renderer::release_surface`]).
    pub fn has_surface(&self) -> bool {
        self.surface.is_some()
    }

    /// How many frames have been shown since the renderer was made.
    pub fn frames_drawn(&self) -> u32 {
        self.frames_drawn
    }

    /// What the GPU can do, which the graphics settings are lowered to fit.
    pub fn capabilities(&self) -> &Capabilities {
        &self.scene.capabilities
    }

    /// Uses `settings` from the next frame (see [`GraphicsSettings::effective`]),
    /// as [`GraphicsSettings::for_headset`] makes them in a headset's
    /// renderer.
    pub fn set_graphics(&mut self, settings: &GraphicsSettings) {
        if self.eyes.is_some() {
            self.scene.set_graphics(&settings.for_headset());
        } else {
            self.scene.set_graphics(settings);
        }
    }

    /// While on (world streaming, Phase 80), meshes and color textures not
    /// yet on the GPU are uploaded on a thread of their own, and appear a
    /// few frames later, instead of stalling the frame that first draws
    /// them. Off by default.
    pub fn set_background_uploads(&mut self, on: bool) {
        self.scene.set_background_uploads(on);
    }

    /// Meshes (by [`MeshSource::key`]) the next frame uploads in the frame
    /// that draws them, even while background uploads are on: those an
    /// edit made (a host's scene says which). The item they replace stays
    /// on screen until they're drawn, where left to the upload thread it
    /// showed nothing for a few frames. A frame spends at most about 8 ms
    /// on them; what's left goes to the thread as before.
    pub fn upload_at_once(&mut self, keys: &[u64]) {
        self.scene.upload_at_once(keys);
    }

    /// While on, meshes and color textures that stop being drawn stay on
    /// the GPU as long as they fit `EffectiveGraphics::mesh_budget` and
    /// `texture_budget`, the least recently drawn leaving first past them;
    /// off (the default), they leave after ten seconds undrawn. For a
    /// renderer that shows a world to someone: looking back at what was
    /// left a while ago then uploads nothing, so the frame doesn't stall.
    pub fn set_keep_undrawn(&mut self, on: bool) {
        self.scene.keep_undrawn = on;
    }

    /// Whether the sky's clouds are traced in a pass of their own at half
    /// size (on by default, `renderer/cloud_trace.rs`) or worked out by the
    /// sky pass in each of its pixels, as they are wherever they can't be
    /// traced. For comparing the two.
    pub fn set_trace_clouds(&mut self, on: bool) {
        self.scene.cloud_trace.enabled = on;
    }

    /// Whether the scene pass's depth starts a step behind the prepass's
    /// in place of the far plane, so that what is hidden is never lit
    /// (renderer/depth_start.rs): one sample per pixel only (not under
    /// MSAA), and only while the prepass is drawn. The picture is the
    /// same either way. For comparing the two
    /// (`docs/rendering/performance.md`).
    pub fn set_depth_from_prepass(&mut self, on: bool) {
        self.scene.depth_start.enabled = on;
    }

    /// The automatic exposure the last frame was drawn with, as the
    /// multiplier `PostProcessing::exposure` takes, once the scene has been
    /// metered; `None` while the world's exposure is fixed. A picture drawn
    /// in several views (a panorama's six) can then be held at the
    /// exposure the person sees.
    pub fn auto_exposure_now(&self) -> Option<f32> {
        self.scene.auto_exposure_now()
    }

    /// How many background uploads are still on their way.
    pub fn pending_uploads(&self) -> usize {
        self.scene.pending_uploads()
    }

    /// The graphics values in use, and why any were lowered.
    pub fn graphics(&self) -> &EffectiveGraphics {
        &self.scene.graphics
    }

    /// Shows `view` in place of the lit scene from the next frame, or the
    /// lit scene for `None`: the player's console `wireframe` (Phase 71).
    /// Built with the `debug-views` feature, as on [`TextureRenderer`].
    #[cfg(feature = "debug-views")]
    pub fn set_debug_view(&mut self, view: Option<DebugView>) {
        self.scene.set_debug_view(view);
    }

    /// The Sketch view's paper and ink, from the next frame it's shown.
    #[cfg(feature = "debug-views")]
    pub fn set_sketch_style(&mut self, style: crate::SketchStyle) {
        self.scene.sketch_style = style;
    }

    /// The materials' surface shaders that didn't compile since the last
    /// call, each once. Their items draw in glowing magenta checks.
    pub fn take_shader_errors(&mut self) -> Vec<ShaderError> {
        self.scene.surface_shaders.take_errors()
    }

    /// Draws one frame. `before_present` runs just before the frame is shown;
    /// windowing libraries use that moment to pace frames (for example
    /// `winit`'s `Window::pre_present_notify`).
    pub fn render(&mut self, list: &DrawList, before_present: impl FnOnce()) -> Result<()> {
        self.hidden = true;
        // A headset's renderer draws eyes (`render_eyes`): its pipelines
        // are for their pictures, not the window's.
        if self.eyes.is_some() {
            self.present_wait = Duration::ZERO;
            return Ok(());
        }
        let Some(surface) = self.surface.as_ref().filter(|_| !self.minimized) else {
            self.present_wait = Duration::ZERO;
            return Ok(());
        };

        let acquiring = web_time::Instant::now();
        let acquired = surface.get_current_texture();
        self.present_wait = acquiring.elapsed();
        let frame = match acquired {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            // The surface no longer matches the window (for example, it moved
            // to another monitor). Reconfigure and draw on the next frame.
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configure(&self.scene.device, &self.config);
                // Not hidden: the next frame draws.
                self.hidden = false;
                return Ok(());
            }
            // Still drawable, though no longer an exact match for the window
            // (wgpu 25 handed these over as `Ok` too). A resize reconfigures.
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            // The GPU took too long to hand over a frame, or the window is
            // hidden. Skip this one.
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                anyhow::bail!("could not get the next frame to draw into (validation error)")
            }
        };

        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(drawn_format(&self.config)),
            ..Default::default()
        });
        let aspect = self.config.width as f32 / self.config.height as f32;
        self.scene
            .draw(list, &view, aspect, (self.config.width, self.config.height))?;
        // Blocked on the frame before the last, not working.
        self.present_wait += self.scene.gpu_wait;
        before_present();
        let finished = self.scene.lit_pipelines.take_finished();
        let stood_in = self.scene.lit_pipelines.take_stood_in();
        if let Some(shots) = &mut self.frame_shots
            && let Some(name) = shots.due(stood_in, finished)
        {
            let scene = &self.scene;
            shots.save(
                &scene.device,
                &scene.queue,
                &frame.texture,
                name,
                self.frames_drawn + 1,
            );
        }
        let presenting = web_time::Instant::now();
        self.scene.queue.present(frame);
        self.present_wait += presenting.elapsed();
        self.hidden = false;
        self.frames_drawn = self.frames_drawn.saturating_add(1);
        // A kind of material first drawn later builds its lit pipelines then
        // (renderer/lit_pipelines.rs): kept too.
        let built = self.scene.lit_pipelines.take_built();
        if SAVE_PIPELINES_AFTER.contains(&self.frames_drawn) || built && self.frames_drawn > 1 {
            self.save_pipeline_cache();
        }
        Ok(())
    }
}

impl Renderer {
    /// Whether this renderer draws into a VR headset
    /// ([`Renderer::on_headset`]).
    pub fn for_headset(&self) -> bool {
        self.eyes.is_some()
    }

    /// The size of each eye's picture in pixels, for a headset's renderer.
    pub fn eye_size(&self) -> Option<(u32, u32)> {
        self.eyes.as_ref().map(|eyes| eyes.size)
    }

    /// The pictures of each eye's swapchain (left, then right), made by
    /// the host on the session [`Renderer::on_headset`] gave it, in that
    /// link's format and at the eye size asked for there: what
    /// [`Renderer::render_eyes`] draws into. Call
    /// [`Renderer::forget_eye_pictures`] before the swapchains go.
    #[cfg(feature = "openxr")]
    pub fn set_eye_pictures(
        &mut self,
        swapchains: [&openxr::Swapchain<openxr::Vulkan>; 2],
    ) -> Result<()> {
        let eyes = self
            .eyes
            .as_mut()
            .context("this renderer wasn't made for a headset")?;
        for (views, swapchain) in eyes.views.iter_mut().zip(swapchains) {
            *views = crate::headset::eye_textures(
                &self.scene.device,
                swapchain,
                eyes.format,
                eyes.size,
            )?
            .iter()
            .map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()))
            .collect();
        }
        Ok(())
    }

    /// Lets go of the headset's pictures, once the GPU has finished with
    /// them: before the host ends the session or its swapchains.
    pub fn forget_eye_pictures(&mut self) {
        if let Some(eyes) = &mut self.eyes {
            let _ = self.scene.device.poll(wgpu::PollType::wait_indefinitely());
            eyes.views = [Vec::new(), Vec::new()];
            let _ = self.scene.device.poll(wgpu::PollType::wait_indefinitely());
        }
    }

    /// Draws one frame into a headset: `list` from each of `eyes` (left,
    /// then right) into picture `pictures[eye]` of that eye's swapchain,
    /// which the host has acquired and waited for, and a copy of the left
    /// eye into the window, with `shade` over both (the comfort vignette
    /// and the fade to black). The list's screen UI is shown on `panel`,
    /// standing in the world, or left out without one. The list's own
    /// camera and its lens effects aren't drawn (`list` is given back as
    /// it came). The work is on its way to the GPU when this returns, so
    /// the host can release the pictures and end the headset's frame.
    pub fn render_eyes(
        &mut self,
        list: &mut DrawList,
        eyes: &[EyeView; 2],
        shade: EyeShade,
        panel: Option<&EyePanel>,
        pictures: [usize; 2],
    ) -> Result<()> {
        self.hidden = true;
        self.present_wait = Duration::ZERO;
        let targets = self
            .eyes
            .as_ref()
            .context("this renderer wasn't made for a headset")?;
        let (Some(left), Some(right)) = (
            targets.views[0].get(pictures[0]),
            targets.views[1].get(pictures[1]),
        ) else {
            anyhow::bail!("the headset handed out a picture the renderer wasn't given");
        };
        self.scene
            .draw_eyes(list, eyes, shade, panel, [left, right], targets.size)?;
        self.hidden = false;
        self.frames_drawn = self.frames_drawn.saturating_add(1);
        // A kind of material first drawn later builds its lit pipelines then
        // (renderer/lit_pipelines.rs): kept too.
        let built = self.scene.lit_pipelines.take_built();
        if SAVE_PIPELINES_AFTER.contains(&self.frames_drawn) || built && self.frames_drawn > 1 {
            self.save_pipeline_cache();
        }
        self.mirror(pictures[0]);
        if let Some(targets) = &mut self.eyes
            && let (Some(copy), Some(eye)) = (&mut targets.copy, targets.views[0].get(pictures[0]))
        {
            copy.draw(&self.scene.device, &self.scene.queue, eye, targets.size);
        }
        Ok(())
    }

    /// For a host with no window on the headset's graphics device (the
    /// editor, whose windows are another device's): asks for a copy of
    /// the left eye of the next frame [`Renderer::render_eyes`] draws,
    /// scaled to cover `width` × `height` pixels. Nothing waits for it:
    /// [`Renderer::take_eye_copy`] hands it over some frames later, and
    /// asking again before then changes nothing.
    pub fn ask_eye_copy(&mut self, width: u32, height: u32) {
        let Some(targets) = &mut self.eyes else {
            return;
        };
        let size = (width.max(1), height.max(1));
        if targets.copy.as_ref().is_none_or(|copy| copy.size() != size) {
            targets.copy = Some(eyes::EyeCopy::new(&self.scene.device, size));
        }
        if let Some(copy) = &mut targets.copy {
            copy.ask();
        }
    }

    /// The eye copy asked for with [`Renderer::ask_eye_copy`], once the
    /// GPU has drawn and handed it back. Never waits.
    pub fn take_eye_copy(&mut self) -> Option<EyePicture> {
        self.eyes.as_mut()?.copy.as_mut()?.take(&self.scene.device)
    }

    /// Shows the left eye's `picture` in the window, when there is one to
    /// show it in. A frame the window can't take is skipped: the headset's
    /// frames never wait for the desktop's.
    fn mirror(&mut self, picture: usize) {
        let Some(targets) = &self.eyes else {
            return;
        };
        let (Some(mirror), Some(surface), Some(eye)) = (
            &targets.mirror,
            self.surface.as_ref().filter(|_| !self.minimized),
            targets.views[0].get(picture),
        ) else {
            return;
        };
        let acquiring = web_time::Instant::now();
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configure(&self.scene.device, &self.config);
                return;
            }
            _ => return,
        };
        let window = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(drawn_format(&self.config)),
            ..Default::default()
        });
        let mut encoder =
            self.scene
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("headset mirror"),
                });
        mirror.draw(
            &self.scene.device,
            &mut encoder,
            eye,
            targets.size,
            &window,
            (self.config.width, self.config.height),
        );
        crate::gpu_lock::submit(&self.scene.queue, [encoder.finish()]);
        self.scene.queue.present(frame);
        self.present_wait = acquiring.elapsed();
    }
}

/// The format the frame is drawn in: the surface's, or the sRGB view of it
/// a web page's canvas allows (`with_device`).
fn drawn_format(config: &wgpu::SurfaceConfiguration) -> wgpu::TextureFormat {
    config
        .view_formats
        .first()
        .copied()
        .unwrap_or(config.format)
}

impl TextureRenderer {
    /// Sets up drawing into a `width` × `height` texture on an existing
    /// device. Sizes of zero are treated as 1, since a texture can't be empty.
    ///
    /// `wgpu::Device` and `wgpu::Queue` are cheap handles to shared GPU
    /// objects, so cloning them here doesn't copy anything big.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, width: u32, height: u32) -> Self {
        Self::with_graphics(
            device,
            queue,
            (width, height),
            // MSAA 4× until a host says otherwise: an offline renderer often
            // draws a frame once (a thumbnail, a still), and TAA, the High
            // preset's since 2026-12-06, needs frames of history.
            GraphicsSettings {
                anti_aliasing: Some(crate::AntiAliasing::Msaa4),
                ..GraphicsSettings::default()
            },
        )
    }

    /// A renderer drawing into a texture of `width` × `height` with
    /// `settings` from the start, so its pipelines are built once rather
    /// than again by a [`TextureRenderer::set_graphics`] after
    /// [`TextureRenderer::new`].
    pub fn with_graphics(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (width, height): (u32, u32),
        settings: GraphicsSettings,
    ) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let scene = ScenePipeline::new(
            device.clone(),
            queue.clone(),
            TARGET_DRAW_FORMAT,
            width,
            height,
            read_capabilities(device, None),
            settings,
        );
        let (texture, draw_view, view) = create_target_texture(device, width, height);
        Self {
            scene,
            texture,
            draw_view,
            view,
        }
    }

    /// The texture's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.texture.width(), self.texture.height())
    }

    /// Replaces the texture with one of a new size, unless it's already that
    /// size. The old texture view stops being updated, so anything showing it
    /// (such as an egui image) must switch to [`TextureRenderer::view`] again.
    pub fn resize(&mut self, width: u32, height: u32) {
        let (width, height) = (width.max(1), height.max(1));
        if self.size() == (width, height) {
            return;
        }
        (self.texture, self.draw_view, self.view) =
            create_target_texture(&self.scene.device, width, height);
        self.scene.resize(width, height);
    }

    /// The finished picture, for showing it (for example as an egui image).
    ///
    /// Its format is `Rgba8Unorm` holding sRGB-encoded colors, the same as
    /// egui's own textures: sampling it gives the colors as they'd appear on
    /// screen, not linear light.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Draws one frame into the texture. The GPU runs it in order with
    /// anything submitted afterward, such as egui drawing the texture.
    pub fn render(&mut self, list: &DrawList) -> Result<()> {
        let (width, height) = self.size();
        self.scene.draw(
            list,
            &self.draw_view,
            width as f32 / height as f32,
            (width, height),
        )
    }

    /// Times each frame from its start to its picture being finished on
    /// the GPU, while `on`: the part of input latency the engine decides
    /// (`docs/benchmarks.md`). It keeps a thread looking at the GPU, so
    /// only benchmarks turn it on.
    pub fn watch_latency(&mut self, on: bool) {
        self.scene.watch_latency(on);
    }

    /// The next frame drawn started at `at`: when its host read the input
    /// it shows. Only matters while [`Self::watch_latency`] is on.
    pub fn frame_started(&mut self, at: web_time::Instant) {
        self.scene.frame_started(at);
    }

    /// The watched frames' times since last asked, oldest first.
    pub fn take_latencies(&self) -> Vec<Duration> {
        self.scene.take_latencies()
    }

    /// Whether each frame waits for the frame before the last to finish on
    /// the GPU before it returns (off for a new renderer). A host that
    /// shows its frames and starts each as the last is handed over turns
    /// it on: the GPU always has a frame to go on with, and input is one
    /// frame of GPU work from the picture instead of as many as the
    /// swapchain will queue. The wait is in [`RenderStats::gpu_wait`].
    /// Leave it off for drawing that's read back or timed on the CPU.
    pub fn set_one_frame_ahead(&mut self, on: bool) {
        self.scene.one_frame_ahead = on;
    }

    /// Builds the pipelines that light standard materials now, for a view
    /// whose frames are shown: call it where waiting doesn't show, such as
    /// on the thread that makes the renderer while a project loads. Its
    /// first frame then needn't build them; other kinds of material (skin,
    /// hair, cloth, toon, leaves) are built in the background in a shown
    /// view ([`TextureRenderer::set_one_frame_ahead`]) on a real GPU, lit
    /// as standard meanwhile. A renderer that only draws pictures needn't
    /// call it: each frame builds what it draws with before drawing.
    pub fn prepare_pipelines(&mut self) {
        self.scene.prepare_lit_pipelines();
    }

    /// Whether a frame is recorded into several command encoders, encoded
    /// on the renderer's threads together and submitted in order (on,
    /// unless `AXCENITY_FRAME_ENCODERS=one`). Off records one encoder on
    /// the calling thread; the picture is the same either way.
    pub fn set_frame_in_parts(&mut self, on: bool) {
        self.scene.frame_in_parts = on;
    }

    /// What the last frame drawn cost, for the editor's profiler.
    pub fn stats(&self) -> RenderStats {
        self.scene.stats()
    }

    /// Forgets what's kept from earlier frames to draw the next one: TAA's
    /// picture, the motion vectors' last view and transforms, and the
    /// volumetric fog's grid; automatic exposure takes the new view's
    /// brightness at once instead of easing into it, and each item's level
    /// of detail switches at once instead of cross-fading (as it does by
    /// itself when the camera jumps far or turns sharply between frames).
    /// The next frame starts afresh, as the first one did. For a camera
    /// cut in a rendered movie (the editor's Render Movie), where the frame
    /// before shows somewhere else: without it that frame ghosts into the
    /// first ones after the cut, and motion blur streaks the whole picture
    /// by the jump.
    pub fn forget_history(&mut self) {
        self.scene.forget_history();
    }

    /// What the GPU can do, which the graphics settings are lowered to fit.
    pub fn capabilities(&self) -> &Capabilities {
        &self.scene.capabilities
    }

    /// The sky's average light in the last frame drawn (linear red, green
    /// and blue; the first of its spherical harmonics): what a light probe
    /// bake's [`ProbeSky::band0`](crate::ProbeSky::band0) is measured as.
    pub fn sky_band0(&self) -> [f32; 3] {
        self.scene.sky_band0.to_array()
    }

    /// Uses `settings` from the next frame (see [`GraphicsSettings::effective`]).
    pub fn set_graphics(&mut self, settings: &GraphicsSettings) {
        self.scene.set_graphics(settings);
    }

    /// See [`Renderer::set_background_uploads`].
    pub fn set_background_uploads(&mut self, on: bool) {
        self.scene.set_background_uploads(on);
    }

    /// See [`Renderer::upload_at_once`].
    pub fn upload_at_once(&mut self, keys: &[u64]) {
        self.scene.upload_at_once(keys);
    }

    /// See [`Renderer::steer_resolution`].
    pub fn steer_resolution(&mut self, cpu_work: Option<Duration>) -> Option<f32> {
        self.scene.steer_resolution(cpu_work)
    }

    /// See [`Renderer::resolution_steering`].
    pub fn resolution_steering(&self) -> Option<(f32, Steering, f32)> {
        self.scene
            .steer
            .as_ref()
            .map(|steer| (steer.scale(), steer.steering(), steer.average_scale()))
    }

    /// See [`Renderer::set_keep_undrawn`].
    pub fn set_keep_undrawn(&mut self, on: bool) {
        self.scene.keep_undrawn = on;
    }

    /// See [`Renderer::set_trace_clouds`].
    pub fn set_trace_clouds(&mut self, on: bool) {
        self.scene.cloud_trace.enabled = on;
    }

    /// See [`Renderer::set_depth_from_prepass`].
    pub fn set_depth_from_prepass(&mut self, on: bool) {
        self.scene.depth_start.enabled = on;
    }

    /// See [`Renderer::auto_exposure_now`].
    pub fn auto_exposure_now(&self) -> Option<f32> {
        self.scene.auto_exposure_now()
    }

    /// See [`Renderer::pending_uploads`].
    pub fn pending_uploads(&self) -> usize {
        self.scene.pending_uploads()
    }

    /// Asks for every mesh (with its levels of detail) and color texture of
    /// `list`'s items to be uploaded, seen or not, so that looking around
    /// later doesn't wait for them: the editor does this behind its loading
    /// screen. Does nothing unless background uploads are on
    /// ([`set_background_uploads`](Self::set_background_uploads)); count
    /// them with [`pending_uploads`](Self::pending_uploads).
    pub fn preload(&mut self, list: &DrawList) {
        self.scene.preload(list);
    }

    /// For the editor's culling overlay: while `camera` is set, items and
    /// sprites are culled as if seen from it (at this texture's aspect)
    /// rather than from the draw list's camera, and each item's bounds are
    /// kept for [`culling_bounds`](Self::culling_bounds). Moving the real
    /// camera away then shows what culling left out. `None` culls normally.
    pub fn freeze_culling(&mut self, camera: Option<crate::Camera>) {
        self.scene.frozen_view = camera;
        if camera.is_none() {
            self.scene.culling_bounds = Vec::new();
        }
    }

    /// The editor's LOD preview: draws the item with this
    /// [`crate::DrawItem::id`] (`scene::item_id`) at this level whatever its
    /// size, or every item as usual for `None`. Only what's drawn changes.
    pub fn preview_lod(&mut self, item: Option<(u64, usize)>) {
        self.scene.lods.forced = item;
    }

    /// The level of detail the item with this [`crate::DrawItem::id`] was
    /// last drawn at, if its mesh has levels and it was drawn lately.
    pub fn lod_level_of(&self, id: u64) -> Option<usize> {
        self.scene.lods.level_of(id)
    }

    /// Shows `view` in place of the lit scene from the next frame, or the
    /// lit scene for `None` (see [`DebugView`]). Editor only: built with
    /// the `debug-views` feature. Nothing is kept for the debug views while
    /// the lit scene is shown.
    #[cfg(feature = "debug-views")]
    pub fn set_debug_view(&mut self, view: Option<DebugView>) {
        self.scene.set_debug_view(view);
    }

    /// The Sketch view's paper and ink, from the next frame it's shown.
    #[cfg(feature = "debug-views")]
    pub fn set_sketch_style(&mut self, style: crate::SketchStyle) {
        self.scene.sketch_style = style;
    }

    /// Draws `list` once more for its ground truth (see [`Capture`]): each
    /// pixel's depth, world normal and item, lined up with the picture
    /// [`render`](Self::render) gives for the same list. What the texture
    /// then holds is a debug view's picture, so read the picture first.
    /// The debug view shown before is kept.
    #[cfg(feature = "debug-views")]
    pub fn render_capture(&mut self, list: &DrawList) -> Result<Capture> {
        let shown = self.scene.debug_views.as_ref().map(|debug| debug.view);
        // The capture draws with the debug views' batches, after a view of
        // its own kind (one that draws batches).
        let drawing =
            // The Sketch view's capture has no normal maps in it.
            shown.filter(|view| {
                !matches!(
                    view,
                    DebugView::RayHits | DebugView::PathTraced | DebugView::Sketch
                )
            });
        self.scene
            .set_debug_view(Some(drawing.unwrap_or(DebugView::Unlit)));
        if let Some(debug) = &mut self.scene.debug_views {
            debug.capture_wanted = true;
            debug.captured_ids = None;
        }
        let drawn = self.render(list);
        let read = self.scene.debug_views.as_mut().and_then(|debug| {
            let ids = debug.captured_ids.take()?;
            Some(debug.capture.as_ref()?.read(&self.scene.device, ids))
        });
        if drawing != shown || shown.is_none() {
            self.scene.set_debug_view(shown);
        }
        drawn?;
        read.ok_or_else(|| anyhow::anyhow!("the capture wasn't drawn"))
    }

    /// How the Illuminance view turns the renderer's light into lux and
    /// colors it, while a debug view is shown: call it each frame the view
    /// is.
    #[cfg(feature = "debug-views")]
    pub fn set_illuminance(&mut self, illuminance: Illuminance) {
        self.scene.set_illuminance(illuminance);
    }

    /// Whether anything is kept for a debug view: only while one is shown.
    #[cfg(all(test, feature = "debug-views"))]
    pub(crate) fn debug_view_alive(&self) -> bool {
        self.scene.debug_views.is_some()
    }

    /// Each item's bounding sphere in the last frame, and whether it was
    /// drawn, while culling is frozen (see [`freeze_culling`](Self::freeze_culling)).
    /// Empty otherwise.
    pub fn culling_bounds(&self) -> &[CullingBounds] {
        &self.scene.culling_bounds
    }

    /// Draws as if the GPU could do no more than `limits` (each value the
    /// lower of the two, so nothing is raised), with the settings lowered
    /// to fit and noted: for checking fallbacks on a GPU that can do more.
    pub fn limit_capabilities(&mut self, limits: &Capabilities) {
        self.scene.limit_capabilities(limits);
    }

    /// The graphics values in use, and why any were lowered.
    pub fn graphics(&self) -> &EffectiveGraphics {
        &self.scene.graphics
    }

    /// The materials' surface shaders that didn't compile since the last
    /// call, each once. Their items draw in glowing magenta checks.
    pub fn take_shader_errors(&mut self) -> Vec<ShaderError> {
        self.scene.surface_shaders.take_errors()
    }

    /// Reads the texture back to the CPU as rows of RGBA bytes. Slow: for
    /// tests and screenshots.
    pub fn read_pixels(&self) -> Vec<u8> {
        let (width, height) = self.size();
        let device = &self.scene.device;
        // Each copied row must be a multiple of 256 bytes long.
        let row_bytes = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: u64::from(row_bytes * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: None,
                },
            },
            self.texture.size(),
        );
        crate::gpu_lock::submit(&self.scene.queue, [encoder.finish()]);
        crate::gpu_lock::map_async(buffer.slice(..), wgpu::MapMode::Read, |result| {
            result.expect("could not read the texture back");
        });
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let mapped = buffer
            .slice(..)
            .get_mapped_range()
            .expect("the buffer is mapped");
        mapped
            .chunks(row_bytes as usize)
            .flat_map(|row| &row[..(width * 4) as usize])
            .copied()
            .collect()
    }
}

#[cfg(test)]
mod tests;

/// Whether `AXCENITY_VSYNC`'s value asks for no vsync.
fn vsync_off(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.eq_ignore_ascii_case("off") || v == "0")
}

#[cfg(test)]
mod vsync_tests {
    use super::vsync_off;

    #[test]
    fn only_off_or_zero_turns_vsync_off() {
        assert!(vsync_off(Some("off")));
        assert!(vsync_off(Some("OFF")));
        assert!(vsync_off(Some("0")));
        assert!(!vsync_off(Some("on")));
        assert!(!vsync_off(None));
    }
}
