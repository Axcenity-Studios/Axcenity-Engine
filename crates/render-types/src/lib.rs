//! The renderer's plain data: what scripts, the network code and the
//! dedicated server share with `render` without linking a GPU library
//! (roadmap M8). `render` re-exports all of it, so the types have one name
//! everywhere: `axcenity_render::GraphicsSettings` is
//! `axcenity_render_types::GraphicsSettings`.

mod camera;
pub mod clusters;
mod dynamic_resolution;
mod graphics;
pub mod heat_ramp;
mod upscaling;

pub use camera::{Camera, Projection, View};
pub use dynamic_resolution::{
    DynamicResolution, FrameReading, ResolutionSteer, SCALE_STEP, Steering, TARGET_FPS_RANGE,
};
pub use graphics::{
    AmbientOcclusion, AntiAliasing, Capabilities, CloudQuality, DecalLimits, DepthOfFieldQuality,
    EffectiveGraphics, EnvironmentMapSize, GraphicsSettings, GrassDetail, GrassReach,
    MotionBlurQuality, PHONE, POINT_SHADOW_FACES, PointShadowMapSize, Quality,
    RAY_TRACING_DISTANCE_RANGE, RENDER_SCALE_RANGE, RayShadowResolution, RayTracedAmbientOcclusion,
    RayTracedGlobalIllumination, RayTracedReflections, RayTracedShadows, RealtimeGiTier,
    ReflectionQuality, ShadowMapSize, ShadowQuality, SpotShadowMapSize, TEXTURE_BUDGET_RANGE,
    TextureQuality,
};
pub use graphics::{
    DENSE_SCREEN_PIXELS_PER_POINT, MESH_BUDGET_SHARE, SOFTWARE_GI_CAP, texture_budget_for,
    whole_gib,
};
pub use upscaling::{
    DEFAULT_UPSCALE_SHARPNESS, TEMPORAL_EXTRA_MIP_BIAS, UPSCALE_SHARPNESS_RANGE, Upscaler,
    UpscalingMode, light_edge_sharpness, sharpness_stops, texture_mip_bias,
};
