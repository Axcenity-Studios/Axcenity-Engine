//! Axcenity renderer.
//!
//! Callers describe a frame as a [`DrawList`] and hand it to
//! [`Renderer::render`]. This crate never sees Instances, scripts or windows:
//! anything that can provide a window handle (such as a `winit` window) can be
//! drawn into with [`Renderer`], and [`TextureRenderer`] draws into a texture
//! on a GPU device someone else set up (the editor's viewport).

pub mod adapters;
mod allocations;
mod atmosphere;
mod decal;
mod draw_list;
mod fonts;
mod gpu_lock;
mod graphics;
mod hardware;
#[cfg(feature = "openxr")]
pub mod headset;
mod mesh;
mod overdraw;
mod pacing;
pub mod pipeline_cache;
mod renderer;
mod sketch_style;
mod tone_mapping;
pub mod video_memory;
mod water;

pub use atmosphere::Atmosphere;
pub use mesh::{MeshData, Vertex};

/// The triangles of a built-in shape, in the 1×1×1 cube round the origin
/// (as drawn before its item's transform), or `None` for a caller's mesh.
/// For a caller that needs a shape's corners, such as a painted part.
pub fn built_in_mesh(shape: &Shape) -> Option<MeshData> {
    Some(match shape {
        Shape::Block => mesh::block(),
        Shape::Sphere => mesh::sphere(),
        Shape::Cylinder => mesh::cylinder(),
        Shape::Wedge => mesh::wedge(),
        Shape::CornerWedge => mesh::corner_wedge(),
        Shape::Mesh(_) => return None,
    })
}
pub use axcenity_render_types::{Camera, Projection, View, clusters, heat_ramp};
pub use decal::{Decal, DecalRole, DecalSurface, decal_quad};
pub use draw_list::GRID_CUTS;
pub use draw_list::ShoreField;
pub use draw_list::terrain_ground_texel;
pub use draw_list::{
    Aging, AmbientLight, AutoExposure, CURVE_ENTRIES, Channel, ChannelMap, ClothShading, Clouds,
    ColorGrading, ColorLookup, Cone, DEFAULT_SNOW_SHARES, DEFAULT_SNOW_THICKNESS, DepthOfField,
    DetailMap, DrawItem, DrawList, Dust, DustBoxes, Edges, FilmGrain, Flipbook, FlipbookFrame,
    FlipbookMode, Fog, GrassField, GrassGround, GrassLook, GridPlane, GridTint, HairShading,
    Highlights, ItemChunk, LensEffects, LensFlare, Light, LightProbeGrid, LightProbeVolume,
    MAX_DUST_BOXES, MAX_PALETTE_COLORS, MAX_WATER_RIPPLES, MAX_WATER_WAKE_POINTS, MAX_WATER_WAKES,
    MAX_WEATHER_BOXES, Makeup, Material, MeshSource, MorphView, NormalMap, Outline,
    ParticleCollision, ParticleCurves, ParticleEmitter, ParticleLook, PointShadows, PostProcessing,
    ProbeImage, ProbeSky, RectArea, ReflectionProbe, Ripples, SKIN_MAKEUP_LAYERS, STAND_IN_LEVEL,
    SURFACE_PARAMETERS, Season, Shading, Shadows, Shape, ShapeInOut, Skin, SkinLayers, SkinShading,
    Sky, SkyImage, SpawnKind, SpawnShape, SpotShadows, Spots, Sprite, StandIn, Sun, SunRays, Sway,
    TerrainGround, TerrainLayer, TerrainLayers, TerrainSurface, TerrainView, TextAlign, TextShadow,
    TextSpan, TextStroke, TextureMaps, TextureSource, Toon, UiBorderSide, UiClip, UiDrawItem,
    UiImage, UiRectangle, UiShadow, UiSlice, UiText, Variety, VerticalAlign, Vignette,
    WATER_RIPPLE_LIFE, WATER_WAKE_LIFE, WEATHER_FIELD_SIZE, WakePoint, WaterRipple, WaterWake,
    Weather, WeatherBox, WeatherField, curve_at, is_turned, turn_point, turned_bounds,
};
pub use draw_list::{
    LampOpening, LampRoom, MAX_ROOM_CORNERS, MAX_ROOM_OPENINGS, MAX_ROOMS_KEPT_OUT,
};
pub use draw_list::{MAX_PLANT_TOUCHES, PlantTouch, TOUCH_REACH};
pub use draw_list::{MAX_SECTION_PLANES, Section, SectionPlane};
pub use draw_list::{MouthShade, NO_ANCHOR, is_strands, without_strands};
pub use draw_list::{WRINKLE_REGIONS, Wrinkles};
pub use draw_list::{
    WEATHER_PRINT_CELLS_PER_STUD, WEATHER_PRINT_LEVELS, WEATHER_PRINT_MOST, WEATHER_PRINT_SIZE,
    RoomLight, WeatherFar, WeatherPrintCells, WeatherPrints, WeatherSurface, WindShelter,
};
pub use fonts::{
    BUILT_IN_FONTS, BuiltInFont, UiFont, font_families, web_streamed_files as streamed_font_files,
};
pub use gpu_lock::hold_queue;
pub use graphics::{
    AmbientOcclusion, AntiAliasing, Capabilities, CloudQuality, DecalLimits, DepthOfFieldQuality,
    EffectiveGraphics, EnvironmentMapSize, GraphicsSettings, GrassDetail, GrassReach,
    MotionBlurQuality, POINT_SHADOW_FACES, PointShadowMapSize, Quality, RAY_TRACING_DISTANCE_RANGE,
    RENDER_SCALE_RANGE, RayShadowResolution, RayTracedAmbientOcclusion,
    RayTracedGlobalIllumination, RayTracedReflections, RayTracedShadows, RealtimeGiTier,
    ReflectionQuality, SOFTWARE_GI_CAP, ShadowMapSize, ShadowQuality, SpotShadowMapSize,
    TEXTURE_BUDGET_RANGE, TextureQuality, read_capabilities,
};
pub use graphics::{
    DEFAULT_UPSCALE_SHARPNESS, UPSCALE_SHARPNESS_RANGE, Upscaler, UpscalingMode, texture_mip_bias,
};
pub use graphics::{DynamicResolution, ResolutionSteer, SCALE_STEP, Steering, TARGET_FPS_RANGE};
pub use graphics::{MESH_BUDGET_SHARE, texture_budget_for, whole_gib};
pub use hardware::gpu_report;
pub use overdraw::{MAX_LAYERS, OVERDRAW_BANDS, OVERDRAW_STEP, OverdrawStats, layers_of};
pub use pacing::{FramePacer, PacedFrame};
#[cfg(feature = "debug-views")]
pub use renderer::PATH_TRACED_MOST_PATHS;
pub use renderer::{
    Albedos, BakedProbe, CpuSection, CullingBounds, DrawnPart, EyePanel, EyePicture, EyeShade,
    EyeView, FramePass, GiStats, LIGHT_PROBE_BAKE_SIZE, LOD_LEVELS, LOD_SCREEN_SIZES,
    LightProbeBaker, MAX_GPU_PARTICLES, PROBE_BAKE_SIZE, PartPass, PartTimes, PosingStats,
    RayCpuStep, RayShadowStep, RayStep, RayTracingStats, RenderStats, Renderer,
    SHADOW_CASCADE_COUNT, ShaderError, SurfaceShader, TargetBytes, TextureRenderer, WindowSurface,
    part_label, pipeline_builds,
};
#[cfg(feature = "debug-views")]
pub use renderer::{Capture, DebugView, Illuminance};
pub use sketch_style::SketchStyle;
pub use tone_mapping::ToneMapping;
pub use water::{
    DEFAULT_WAVE_VARIATION, WATER_GRID, Water, WaterGround, water_surface, water_tile,
};

/// Re-exported so callers build transforms with the same `glam` version.
pub use glam;
/// Re-exported so callers that pass in GPU devices use the same `wgpu` version.
pub use wgpu;
