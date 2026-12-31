use super::*;
use crate::SURFACE_PARAMETERS;
use crate::graphics::{PointShadowMapSize, SpotShadowMapSize};
use glam::{Mat4, Vec3};
use rustc_hash::FxHashMap;
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The camera's depth is reversed: 1 at the near plane, 0 at the far one
/// (`lighting::view_matrices`). A float's steps are finest near 0, so this
/// puts them where distance makes depth's own steps coarsest: a step is
/// about 1.2e-7 of the distance, not 6e-7 × distance² as with 0 near
/// (17 mm at 100 m), which made surfaces a few millimetres apart flicker
/// far off. So the camera's depth is cleared to 0 (the far plane, the sky)
/// and a nearer surface has the greater depth. Shadow maps keep their
/// depth the usual way round (their own projections, `Less`, cleared to 1).
pub(super) const DEPTH_CLEAR: f32 = 0.0;
/// The camera's depth test for a surface nearer than what's drawn.
pub(super) const NEARER: wgpu::CompareFunction = wgpu::CompareFunction::Greater;
/// The camera's depth test for a surface as near or nearer.
pub(super) const NEARER_OR_SAME: wgpu::CompareFunction = wgpu::CompareFunction::GreaterEqual;
/// A [`TextureRenderer`]'s texture, as shown (see `create_target_texture`).
pub(super) const TARGET_SHOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// A [`TextureRenderer`]'s texture, as drawn into.
pub(super) const TARGET_DRAW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Textures are stored as plain bytes. Color textures are read through an
/// sRGB view of them ([`TEXTURE_SRGB_FORMAT`]), so sampling gives linear light.
pub(super) const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub(super) const TEXTURE_SRGB_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// How a material texture's texels are stored on the GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Texels {
    /// [`TEXTURE_FORMAT`]: 4 bytes a pixel, mips made on the CPU at upload.
    Rgba8,
    /// BC7 blocks from a cooked texture ([`TextureSource::bc7_levels`]):
    /// 16 bytes for each 4×4 pixels.
    Bc7,
    /// BC5 blocks from a cooked normal map ([`TextureSource::bc5_levels`]):
    /// red and green only, 16 bytes for each 4×4 pixels. Never a color, so
    /// its "sRGB" view is a plain one.
    Bc5,
}

impl Texels {
    pub(super) fn format(self) -> wgpu::TextureFormat {
        match self {
            Texels::Rgba8 => TEXTURE_FORMAT,
            Texels::Bc7 => wgpu::TextureFormat::Bc7RgbaUnorm,
            Texels::Bc5 => wgpu::TextureFormat::Bc5RgUnorm,
        }
    }

    /// The same texels read as sRGB, for colors.
    pub(super) fn srgb_format(self) -> wgpu::TextureFormat {
        match self {
            Texels::Rgba8 => TEXTURE_SRGB_FORMAT,
            Texels::Bc7 => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
            Texels::Bc5 => wgpu::TextureFormat::Bc5RgUnorm,
        }
    }

    /// The bytes of a `width`×`height` level.
    pub(super) fn level_bytes(self, width: u32, height: u32) -> u64 {
        let (width, height) = self.stored_size(width, height);
        match self {
            Texels::Rgba8 => u64::from(width) * u64::from(height) * 4,
            Texels::Bc7 | Texels::Bc5 => u64::from(width / 4) * u64::from(height / 4) * 16,
        }
    }

    /// The size a `width`×`height` level takes up: whole blocks for BC7,
    /// which is also the size to copy it by.
    pub(super) fn stored_size(self, width: u32, height: u32) -> (u32, u32) {
        match self {
            Texels::Rgba8 => (width, height),
            Texels::Bc7 | Texels::Bc5 => (width.next_multiple_of(4), height.next_multiple_of(4)),
        }
    }

    /// Whether a texture's largest level can be `width`×`height`: a BC7
    /// texture must start with whole blocks.
    pub(super) fn can_start_at(self, width: u32, height: u32) -> bool {
        match self {
            Texels::Rgba8 => true,
            Texels::Bc7 | Texels::Bc5 => width.is_multiple_of(4) && height.is_multiple_of(4),
        }
    }

    /// How many of the largest levels of a texture of `base` size (see
    /// [`GpuTexture::base`]) can be left out: all but one, and for BC7
    /// only while the largest left still starts with whole blocks.
    pub(super) fn max_dropped(self, (width, height, levels): (u32, u32, u32)) -> u32 {
        (1..levels)
            .take_while(|&level| {
                self.can_start_at((width >> level).max(1), (height >> level).max(1))
            })
            .count() as u32
    }
}

pub(super) const NEAR_PLANE: f32 = 0.1;
pub(super) const FAR_PLANE: f32 = 5000.0;
/// A caller's mesh or texture not drawn for this many frames is taken off
/// the GPU (about 10 seconds at 60 fps). Drawn again, it's uploaded again.
/// A renderer keeping what's undrawn (renderer/undrawn.rs) frees a mesh or
/// color texture this old only to fit its budget.
pub(super) const KEEP_UNDRAWN_FRAMES: u64 = 600;
/// ... and for at least this many seconds, however many frames that is: at
/// 144 fps, 600 frames is only four seconds, and what was turned away from
/// that long ago would be uploaded again, stalling a frame, on turning back.
pub(super) const KEEP_UNDRAWN_SECONDS: f32 = 10.0;

/// Per-frame values for the shader. Must match `Frame` in shader.wgsl.
/// Every field is 16 bytes or a multiple, which is what uniform buffers need.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct FrameUniform {
    pub(super) view_proj: [[f32; 4]; 4],
    pub(super) camera_position: [f32; 4],
    pub(super) sun_direction: [f32; 4],
    pub(super) sun_radiance: [f32; 4],
    pub(super) ambient: [f32; 4],
    /// Turns world space to the sun's view of each shadow cascade.
    pub(super) cascades: [[[f32; 4]; 4]; SHADOW_CASCADES],
    /// The world size of a shadow texel in each cascade.
    pub(super) cascade_texels: [f32; 4],
    /// How many units each cascade's depth range covers.
    pub(super) cascade_depths: [f32; 4],
    /// 1 if shadows are on, how wide the sun looks (for soft edges), how
    /// many cascades there are, and how far from the camera shadows reach.
    pub(super) shadow: [f32; 4],
    /// Turns clip space back to world space, to find the sky's direction.
    pub(super) inv_view_proj: [[f32; 4]; 4],
    /// The sky's colors in linear light. The top color's fourth number is
    /// the environment intensity.
    pub(super) sky_top: [f32; 4],
    pub(super) sky_horizon: [f32; 4],
    pub(super) sky_ground: [f32; 4],
    /// How many lights there are, the size of a light tile in pixels, how
    /// many tiles are across the screen and how many there are in all.
    pub(super) lights: [u32; 4],
    /// Turns world space to each shadow-casting spot light's view, one per
    /// layer of the spot shadow map (see [`LightRaw::shadow`]).
    pub(super) spot_shadows: [[[f32; 4]; 4]; MAX_SPOT_SHADOWS],
    /// Turns world space to the camera's (view space), for the prepass's
    /// normals.
    pub(super) view: [[f32; 4]; 4],
    /// How strongly screen-space ambient occlusion darkens ambient light (0
    /// while it's off), then 1 to shade with its bent normal and coloured
    /// bounce (0.75 bent normal only, `AXCENITY_NO_AO_BOUNCE`; 0 neither,
    /// `AXCENITY_NO_GROUNDING`), then 1 over the scene's
    /// width and height in pixels, to find a pixel's place in the occlusion
    /// texture.
    pub(super) ambient_occlusion: [f32; 4],
    /// 1 while the environment maps are on, the reflection cubemap's last
    /// mip level, 1 when the sky is an image, and the image's width.
    pub(super) environment: [f32; 4],
    /// The sky's diffuse light as spherical harmonics (see
    /// `environment::harmonics`), while the environment maps are on.
    pub(super) sky_light: [[f32; 4]; 9],
    /// How many reflection probes are drawn, then 1 while water reflects
    /// the screen and 1 while it sees through its copy of the scene
    /// (`water::WaterMode::flags`), then the water's level, as f32 bits
    /// (`water::WaterMode::level`).
    pub(super) reflection_probes: [u32; 4],
    /// The reflection probes drawn, smallest box first (see `probes.rs`).
    pub(super) probes: [probes::ProbeRaw; probes::MAX_PROBES],
    /// Turns world space to each face of each shadow-casting point light's
    /// view, six per light (+X, -X, +Y, -Y, +Z, -Z), one per layer of the
    /// point shadow map (see [`LightRaw::shadow`]).
    pub(super) point_shadows: [[[f32; 4]; 4]; MAX_POINT_SHADOW_VIEWS],
    /// 1 while contact shadows are drawn, how far toward a light they look
    /// in units, how thick what's on screen is taken to be, and 1 for the
    /// search packed near the surface with a thickness that grows (0 with
    /// `AXCENITY_NO_GROUNDING`: even steps, one thickness).
    pub(super) contact: [f32; 4],
    /// How many light probe volumes are drawn, then 1 to leave the sun's
    /// disc out of the sky (while baking light probes, whose sun lights
    /// surfaces directly), then unused.
    pub(super) light_probes: [u32; 4],
    /// The light probe volumes drawn, smallest box first (see
    /// `light_probes.rs`).
    pub(super) volumes: [light_probes::VolumeRaw; light_probes::MAX_VOLUMES],
    /// Seconds (`DrawList::time`), then the wind (`DrawList::wind`).
    pub(super) clock: [f32; 4],
    /// How bright the stars are, and 1 when the sky image is an
    /// atmosphere's (lighting.wgsl's `night`).
    pub(super) night: [f32; 4],
    /// What fades into the distance (fog.wgsl's `Fog`).
    pub(super) fog: fog::FogRaw,
    /// The layer of cloud in the sky (clouds.wgsl's `Clouds`).
    pub(super) clouds: clouds::CloudsRaw,
    /// x: how wet surfaces are, y: how much snow covers them, each from 0
    /// to 1, z: snow layer thickness in units, w: 1 while `weather_field` is
    /// populated for this frame (lighting.wgsl's `weathered`).
    pub(super) weather: [f32; 4],
    /// xy: world X and Z of `weather_field` cell (0, 0), z: cell size in units,
    /// w: grid side length in cells.
    pub(super) weather_bounds: [f32; 4],
    /// x: how hard rain falls now, y: how hard snow falls now, each from 0
    /// to 1 (`Weather::rain`, `Weather::snowfall`), z: how many of
    /// `weather_boxes` are drawn, w: how far the snow's prints have filled
    /// in (`WeatherPrints::fill`).
    pub(super) precipitation: [f32; 4],
    /// x: 1 while ray traced sun shadows are drawn, y: the scene's width in
    /// pixels (to find a pixel in the mask), z: how far they reach in units
    /// (lighting.wgsl's `ray_traced_sun`).
    pub(super) ray_shadows: [f32; 4],
    /// x: the roughness from which ray traced reflections aren't traced (0
    /// while off), y: how many scene pixels a traced one stands for each
    /// way, z: the traced width (lighting.wgsl's `traced_reflected`).
    pub(super) ray_reflections: [f32; 4],
    /// x: which of 64 frames this is while TAA is on (0 otherwise), so
    /// the shadow filters' per-pixel turn changes every frame and TAA
    /// averages it away (lighting.wgsl's `shading_noise`); y: 1 while TAA
    /// is on, so hair cards' alpha is hashed (hair.wgsl); z: the surface
    /// textures' mip bias while the scene is upscaled (shader.wgsl's
    /// `mip_bias`, `upscaling::mip_bias`), 0 otherwise.
    pub(super) noise: [f32; 4],
    /// How the sun's light comes through a leaf (realism pass RP8,
    /// `lighting::leaf_light`; shader.wgsl's `through_thin`): the share
    /// scattered forward, Henyey-Greenstein's g, the wrap, and the forward
    /// lobe's scale.
    pub(super) leaves: [f32; 4],
    /// The time of year (`DrawList::season`, `Season::uniform`): x how far
    /// leaves have turned, y the share of clusters fallen, z how dry low
    /// plants are, w how fresh leaves are (shader.wgsl's `seasoned_leaf`
    /// and `fallen_leaf`).
    pub(super) season: [f32; 4],
    /// The boxes that set the weather inside them (`DrawList::weather_boxes`),
    /// in the order they apply; `precipitation.z` of them are drawn
    /// (lighting.wgsl's `weather_sample`).
    pub(super) weather_boxes: [WeatherBoxRaw; crate::MAX_WEATHER_BOXES],
    /// The snow's print map (`WeatherField::prints`), kept in `weather_field`
    /// after the field's cells: xy: world X and Z of its cell (0, 0), z: its
    /// cells to a unit (0 while there is none), w: its side in cells. How far
    /// its prints have filled in is `precipitation.w` (lighting.wgsl's
    /// `weather_print`).
    pub(super) weather_prints: [f32; 4],
    /// The far weather field (`WeatherField::far`), kept in `weather_field`
    /// after the print map (or the field's cells without one): xy: world X
    /// and Z of its cell (0, 0), z: units a cell (0 while there is none), w:
    /// its side in cells (lighting.wgsl's `weather_far_sample`).
    pub(super) weather_far: [f32; 4],
    /// Screen-space GI: x how much of its bounce the scene adds (0 while
    /// it isn't gathered); y how strong the sun's bounce under plants'
    /// crowns is (lighting.wgsl's `canopy_bounce`; [`canopy_bounce_strength`](super::lighting::canopy_bounce_strength)),
    /// then unused.
    pub(super) screen_gi: [f32; 4],
    /// What a Climate sets: x the share of the snow's thickness lying in
    /// the open, y under a whole canopy (lighting.wgsl's
    /// `weather_open_shares`), z how thickly fallen leaves lie and w the
    /// share of them still bright (`leaf_litter`).
    pub(super) climate: [f32; 4],
    /// Shelter from the wind (`WeatherField::shelter`), kept in
    /// `weather_field` after the far field over the near field's cells, two
    /// to an entry: x its first entry, y 1 while there is one (lighting.wgsl's
    /// `wind_open`), then unused.
    pub(super) wind_shelter: [f32; 4],
    /// x: how many of `water_ripples` are drawn, then unused.
    pub(super) water_ripple_count: [f32; 4],
    /// The rings spreading on water (`DrawList::water_ripples`), two
    /// entries each: xyz where it started and w its age in seconds, then x
    /// its first crest's height and y its size (water.wgsl's
    /// `water_ripples`).
    pub(super) water_ripples: [[f32; 4]; 2 * crate::MAX_WATER_RIPPLES],
    /// x: how many of `water_wakes` are drawn, then unused.
    pub(super) water_wake_count: [f32; 4],
    /// Boats' wakes (`DrawList::water_wakes`), four entries each: x z its
    /// bow, then its heading's x z; its length, beam, speed and churn; the
    /// box round its trail and waves (min x z, max x z); and its first
    /// point in `water_wake_points` and how many (water.wgsl's
    /// `water_wakes`).
    pub(super) water_wakes: [[f32; 4]; 4 * crate::MAX_WATER_WAKES],
    /// Their trails' points: x z where the bow was, how many seconds ago,
    /// and how fast it went then.
    pub(super) water_wake_points: [[f32; 4]; crate::MAX_WATER_WAKE_POINTS],
    /// The section cutting the scene open (`DrawList::section`): x how
    /// many of `section_planes` there are (0: none), then unused.
    pub(super) section: [f32; 4],
    /// Each keeps the points where xyz · point <= w (lighting.wgsl's
    /// `sectioned_out`).
    pub(super) section_planes: [[f32; 4]; crate::MAX_SECTION_PLANES],
    /// x: how many of `plant_touches` are drawn, then unused.
    pub(super) plant_touch: [f32; 4],
    /// The box round every one of `plant_touches` (xyz: its least corner,
    /// then its greatest), so plants far from all of them skip them.
    pub(super) plant_touch_bounds: [[f32; 4]; 2],
    /// What pushes plants aside (`DrawList::plant_touches`), two entries
    /// each: xy where its line along the ground starts and zw where it
    /// ends (world X and Z), then its bottom, top, radius and strength,
    /// below 0 along a trail (lighting.wgsl's `plant_touch_at`).
    pub(super) plant_touches: [[f32; 4]; 2 * crate::MAX_PLANT_TOUCHES],
    /// The light the ground round the camera bounces up beyond what the
    /// environment maps' harmonics hold from `Sky::ground_color` (rgb, 0
    /// without `Sky::world_ground` or the maps; lighting.wgsl's
    /// `sky_diffuse`), then unused.
    pub(super) ground_bounce: [f32; 4],
    /// The light bounced round the rooms round the camera
    /// (`DrawList::room_light`), kept in the weather field's buffer after
    /// the shelter from the wind: its first entry (0 while there is none),
    /// its side in cells, and world X and Z of its cell (0, 0)
    /// (lighting.wgsl's `room_bounce`).
    pub(super) room_light: [f32; 4],
    /// Where the rooms lamps' light stays in (`DrawList::lamp_rooms`)
    /// start in the weather field's buffer, after everything else there
    /// (lighting.wgsl's `lamp_in_room`), then unused.
    pub(super) lamp_rooms: [f32; 4],
}

/// One weather box. Must match `WeatherBox` in lighting.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(super) struct WeatherBoxRaw {
    /// The rows of the world to the box's space.
    pub(super) rows: [[f32; 4]; 3],
    /// xyz: half its size, w: the units over which it fades across its
    /// faces.
    pub(super) extent: [f32; 4],
    /// x: the share of the world's wetness inside it, y: of its snow, each
    /// from 0 to 2. Then unused.
    pub(super) values: [f32; 4],
}

impl WeatherBoxRaw {
    /// `weather_box` for the shader, or `None` for one that can't be drawn
    /// (a number that isn't finite in where or how big it is), so none of
    /// those reach the shader. Its shares are held to 0 to 2 and its fade
    /// to 0 or more; a share that isn't a number counts as 0.
    pub(super) fn new(weather_box: &crate::WeatherBox) -> Option<Self> {
        let half_size = weather_box.half_size.abs();
        if !weather_box.to_box.is_finite() || !half_size.is_finite() {
            return None;
        }
        let share = |value: f32| if value > 0.0 { value.min(2.0) } else { 0.0 };
        let blend = if weather_box.blend.is_finite() {
            weather_box.blend.max(0.0)
        } else {
            0.0
        };
        let rows = weather_box.to_box.transpose();
        Some(Self {
            rows: [
                rows.x_axis.to_array(),
                rows.y_axis.to_array(),
                rows.z_axis.to_array(),
            ],
            extent: half_size.extend(blend).to_array(),
            values: [
                share(weather_box.wetness),
                share(weather_box.snow),
                0.0,
                0.0,
            ],
        })
    }
}

/// The most point and spot lights drawn at once.
pub(super) const MAX_LIGHTS: usize = 1024;
/// The most lights one cluster lists: a screen tile, between two distances
/// from the camera (one of its [`LIGHT_SLICES`]). Must match the shaders.
pub(super) const LIGHTS_PER_TILE: usize = 64;
/// How many slices of distance from the camera each screen tile's lights are
/// sorted into, so a tile looking down a long lit hall lists a far pixel's
/// lamps apart from the near ones in front of them. Must match
/// `LIGHT_SLICES` in lighting.wgsl and ray_shadows.wgsl.
pub(super) const LIGHT_SLICES: usize = 24;
/// How far the first slice reaches from the camera. Each slice after it
/// reaches √2 times as far as the one before (two to a doubling), so the
/// last starts at 4,096 units. Must match `LIGHT_SLICE_NEAR` in the shaders.
pub(super) const LIGHT_SLICE_NEAR: f32 = 2.0;
/// The most lamps all clusters list together, after the clusters' own
/// counts. Lamps are listed nearest first, so if they ever run out the
/// farthest go.
pub(super) const MAX_CLUSTER_LIGHTS: usize = 1 << 20;
/// Most screen tiles there can be. Tiles grow bigger on huge screens to stay under this.
pub(super) const MAX_TILES: usize = 9216;
pub(super) const MIN_TILE_SIZE: u32 = 64;
/// Turns a light's brightness into the shader's units, so a brightness of 1
/// is a modest lamp next to the sun's 3.
pub(super) const LIGHT_SCALE: f32 = 20.0;
/// The scene is drawn in high dynamic range, into a texture that can hold
/// light brighter than 1. Post-processing then brings it down to the screen.
pub(super) const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The finished, tone-mapped picture while FXAA is on, before FXAA smooths
/// it into the output. sRGB, so 8 bits keep dark shades from banding.
pub(super) const FXAA_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// The finished picture at the scene's size before it's upscaled, and the
/// upscaled one before it's sharpened, while the render scale is below 1.
/// Drawn into through an [`FXAA_FORMAT`] view and read through this plain
/// one, so the upscaling passes see sRGB-encoded values.
pub(super) const UPSCALE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The prepass's view-space normals, which ambient occlusion reads.
pub(super) const NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Ambient occlusion: r 1 in the open, toward 0 in corners; g and b the
/// way the open sky lies (the bent normal, see ssao.wgsl), a how little
/// that counts.
pub(super) const OCCLUSION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Screen-space GI's raw bounce, and both layers of the blurred occlusion
/// the scene reads while it's on (the occlusion, then the bounce): light,
/// which can be brighter than 1.
pub(super) const BOUNCE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The brightest a step of screen-space GI counts what it found as, in
/// the scene's linear light, so a glint or a lamp's bulb doesn't speckle
/// the bounce.
pub(super) const BOUNCE_PEAK: f32 = 4.0;
/// How far around a point ray traced (and classic screen-space) ambient
/// occlusion looks for what hides it, in units.
pub(super) const OCCLUSION_RADIUS: f32 = 1.5;
/// How far around a point horizon-based ambient occlusion looks for what
/// stands over it, in units: far enough that a building or a truck darkens
/// the ground beside it. Near the camera it covers less (ssao.wgsl's
/// `MAX_SCREEN_RADIUS`).
pub(super) const HORIZON_RADIUS: f32 = 4.0;

/// How many blur levels bloom uses at render scale 1, each half the size of
/// the one before. Whatever the scale, the last is this many halvings of the
/// output's size, so the glow spreads as far across the screen.
pub(super) const BLOOM_LEVELS: u32 = 5;

/// One point or spot light as the GPU reads it. Must match `Light` in shader.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct LightRaw {
    /// Position, and range in the fourth number.
    pub(super) position_range: [f32; 4],
    /// Linear color times brightness, and the cosine of the cone's edge in
    /// the fourth number (-2 for a point light, -3 for a rect light).
    pub(super) radiance_cone: [f32; 4],
    /// Where a spot light points (or a rect light faces), and the cosine
    /// where its edge starts to fade.
    pub(super) direction_inner: [f32; 4],
    /// A spot light's layer of the spot shadow map, or a point light's
    /// place in the point shadow map (its six layers start at six times
    /// it), or -1 for no shadows. Then the width of one of its shadow
    /// texels per unit from the light, where ray traced shadows start (0
    /// for none), and which surfaces show its highlight
    /// ([`crate::Highlights::code`]).
    pub(super) shadow: [f32; 4],
    /// A rect light's half width along its right (the first three, that
    /// long), and its half height in the fourth.
    pub(super) rect: [f32; 4],
    /// Where the room its light stays in starts among the lamps' rooms in
    /// the weather field's buffer, -1 for none (`lamp_in_room` in
    /// lighting.wgsl).
    pub(super) room: [f32; 4],
}

/// The most spot lights that cast shadows at once (Ultra's). The graphics
/// settings pick how many do (see [`crate::ShadowQuality::spot_map`]).
/// Must match the size of `spot_shadows` in lighting.wgsl.
pub(super) const MAX_SPOT_SHADOWS: usize = 8;
/// The widest a spot light's shadow map looks, in degrees. Past it, a wider
/// beam's outer edge is lit without shadows.
pub(super) const MAX_SPOT_SHADOW_DEGREES: f32 = 170.0;
/// The most point lights that cast shadows at once (Ultra's). The graphics
/// settings pick how many do (see [`crate::ShadowQuality::point_map`]).
/// Six times it must match the size of `point_shadows` in lighting.wgsl.
pub(super) const MAX_POINT_SHADOWS: usize = 4;
/// The most point light faces drawn at once: six per light.
pub(super) const MAX_POINT_SHADOW_VIEWS: usize = MAX_POINT_SHADOWS * POINT_SHADOW_FACES as usize;
/// Half the width of a point light's shadow face, as the tangent of half
/// its angle: a little over 90° wide, so filtering at a face's edge stays
/// inside it.
pub(super) const POINT_SHADOW_SPREAD: f32 = 1.05;
/// How far contact shadows look toward a light, in units: far enough to
/// reach the underside of a truck or a porch, with their steps packed
/// close to the surface (lighting.wgsl's `contact_visibility`).
pub(super) const CONTACT_SHADOW_LENGTH: f32 = 4.0;
/// How thick contact shadows take what's on screen to be at the surface, in
/// units: a step of the search behind a surface by more than this has
/// passed behind it, not into it. It grows along the search
/// (lighting.wgsl's `CONTACT_THICKENING`), as what's far out is mostly
/// something big.
pub(super) const CONTACT_SHADOW_THICKNESS: f32 = 0.5;
/// Contact shadows before RP1 (`AXCENITY_NO_GROUNDING`): 1 unit, 12 even
/// steps, the same thickness all along.
pub(super) const CLASSIC_CONTACT_SHADOW_LENGTH: f32 = 1.0;

/// Post-processing settings for the shader. Must match `Post` in post.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct PostUniform {
    /// Bloom threshold, bloom intensity and exposure.
    pub(super) values: [f32; 4],
    /// 1 if bloom is on, 1 if tone mapping is on, which curve
    /// ([`crate::ToneMapping`]), and 1 if local exposure is on (its grid
    /// made this frame, `renderer/auto_exposure.rs`).
    pub(super) flags: [f32; 4],
    /// Lens effects ([`super::lens::add_lens`]): chromatic aberration (how
    /// far red and blue part, per unit from the middle), sharpening, film
    /// grain's strength and its size in output pixels. 0 is off.
    pub(super) lens: [f32; 4],
    /// The vignette's strength (0 off) and where it starts, the output's
    /// aspect, and the grain's seed for this frame.
    pub(super) vignette: [f32; 4],
    /// The vignette's color (sRGB), then unused.
    pub(super) vignette_color: [f32; 4],
    /// The lens flare's ghosts' and halo's strength, then its dirt's, then
    /// unused ([`super::lens::add_lens`]). 0 is off.
    pub(super) flare: [f32; 4],
    /// A headset eye's shade ([`super::lens::add_shade`]), all 0 on a flat
    /// screen: where straight ahead is in the picture, from its middle (x
    /// right, y down, in pictures), how far the picture is faded to black,
    /// and where the vignette is whole (a share of the way from straight
    /// ahead to a corner; 0 is the corner, as a lens's vignette has it).
    pub(super) eye: [f32; 4],
    /// Automatic white balance's gains on red, green and blue
    /// (`renderer/auto_exposure.rs`), all 1 when off; then unused.
    pub(super) balance: [f32; 4],
}

/// The largest shadow cascade, in texels per side (Ultra's). The graphics
/// settings pick the size in use (see [`crate::ShadowQuality`]).
pub(super) const SHADOW_MAP_SIZE: u32 = 4096;
/// The most shadow cascades that cover the view, each further out and
/// coarser than the one before. The graphics settings pick how many are in
/// use. Must match the size of `cascades` in shader.wgsl.
pub(super) const SHADOW_CASCADES: usize = 4;
/// How the cascades' far ends are spread between even steps (0) and steps
/// that grow by the same factor each time (1). Mostly the second, so the
/// nearest cascade is small and sharp.
pub(super) const CASCADE_SPLIT_BLEND: f32 = 0.75;
/// [`CASCADE_SPLIT_BLEND`] in a VR headset: steps that all grow by the
/// same factor. A headset's view is so wide that the nearest cascade's
/// sphere, around its whole slice, gets large: at 0.75 its texels were
/// about the width of a finger, so the wearer's hands threw blurred blobs
/// (Paul's Quest check, 2026-12-24). Growing steps end it about 4 units
/// out, as far as the floor under the hands, at a fifth of the size.
pub(super) const HEADSET_CASCADE_SPLIT_BLEND: f32 = 1.0;
/// How far behind the visible area (toward the sun) things still cast shadows into it.
pub(super) const SHADOW_CASTER_RANGE: f32 = 500.0;
/// How wide the sun looks at `ShadowSoftness` 1: the width of a soft edge
/// per unit between the caster and the surface it shades.
pub(super) const MAX_SUN_SIZE: f32 = 0.1;
/// Uniform buffer offsets must be multiples of this (wgpu's default limit).
pub(super) const CASCADE_UNIFORM_STRIDE: u64 = 256;

/// A depth texture drawn from a light's views, one layer per view: the
/// sun's cascades ([`ShadowMapSize`]), shadow-casting spot lights
/// ([`SpotShadowMapSize`]) or point lights' faces ([`PointShadowMapSize`]).
pub(super) struct ShadowMap<S> {
    /// Its size and layers, from the effective graphics settings.
    pub(super) size: S,
    /// A clone of [`ScenePipeline::shadow_maps_alive`],
    /// `spot_shadow_maps_alive` or `point_shadow_maps_alive`, so maps still
    /// alive can be counted.
    pub(super) _alive: Arc<()>,
    /// Bytes of its depth texture.
    pub(super) bytes: u64,
    /// All the layers, for the shader to read.
    pub(super) array: wgpu::TextureView,
    /// One view per layer, to draw into.
    pub(super) layers: Vec<wgpu::TextureView>,
    /// The texture, which a lamp's layers are copied into.
    pub(super) texture: wgpu::Texture,
    /// For a lamp's map, each layer's still casters' fingerprint
    /// ([`super::lamp_shadows::fingerprint`]) while it holds only them:
    /// a layer whose view and casters haven't changed since is kept, not
    /// drawn again. `None` for one not drawn yet, or holding moving
    /// casters too.
    pub(super) drawn_from: Vec<Option<u64>>,
    /// For a lamp's map, its views' still casters drawn alone, layer by
    /// layer, made once a view has moving casters too
    /// ([`super::lamp_shadows::LampDraw::Over`]), with the fingerprint each
    /// kept layer was drawn from.
    pub(super) kept: Option<super::lamp_shadows::KeptLayers>,
}

/// One spot light's shadow view, planned for a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SpotShadow {
    /// Turns world space to the light's view (a perspective one).
    pub(super) view_proj: Mat4,
    /// A sphere around everything the beam reaches: casters outside it are
    /// skipped.
    pub(super) bounds: (Vec3, f32),
}

/// One point light's six shadow views, planned for a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PointShadow {
    /// Turns world space to each face's view: +X, -X, +Y, -Y, +Z, -Z.
    pub(super) faces: [Mat4; POINT_SHADOW_FACES as usize],
    /// The light's sphere of reach: casters outside it are skipped.
    pub(super) bounds: (Vec3, f32),
}

/// What the ambient occlusion passes read each frame. Must match `Occlusion`
/// in ssao.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct OcclusionUniform {
    /// Turns view space to clip space, and back.
    pub(super) projection: [[f32; 4]; 4],
    pub(super) inv_projection: [[f32; 4]; 4],
    /// Lines across the screen per pixel (classic occlusion: samples), the
    /// ray traced and classic radius, the horizons' radius (both in units),
    /// and steps along each half line.
    pub(super) settings: [f32; 4],
}

/// What screen-space GI's gathering reads each frame. Must match
/// `ScreenGi` in ssao.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct ScreenGiUniform {
    /// The camera's view space to last frame's clip space.
    pub(super) to_previous: [[f32; 4]; 4],
    /// 1 to gather (0 with no last frame to read), then [`BOUNCE_PEAK`],
    /// then unused.
    pub(super) settings: [f32; 4],
}

/// What the screen-space outline pass reads. Must match `Edges` in
/// edges.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct EdgeUniform {
    /// Turns clip space back to view space.
    pub(super) inv_projection: [[f32; 4]; 4],
    /// The lines' linear color, then unused.
    pub(super) color: [f32; 4],
    /// How far each pixel looks for an edge, in the scene's pixels, then
    /// unused.
    pub(super) settings: [f32; 4],
}

/// One draw item as the GPU reads it. Must match `InstanceIn` in shader.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct InstanceRaw {
    pub(super) model: [[f32; 4]; 4],
    /// Turns surface directions to world space. Unlike `model`, it keeps them
    /// perpendicular to the surface when a shape is stretched.
    pub(super) normal_matrix: [[f32; 3]; 3],
    pub(super) base_color_opacity: [f32; 4],
    /// Light given off, then how much of the item is drawn: 1 all of it, a
    /// fade in below 1 and a fade out above it (see [`super::lod`] and
    /// `dithered_out` in shader.wgsl).
    pub(super) emissive_fade: [f32; 4],
    /// Metalness, roughness, alpha cutoff, and units per texture repeat
    /// (0 keeps the mesh's own coordinates).
    pub(super) surface: [f32; 4],
    /// Where the item's posed corners start in the frame's posed buffer,
    /// and 1 if it's posed: `[0, 0]` draws it at rest (see `posing.rs`).
    pub(super) skin: [u32; 2],
    /// How the item sways in the wind (see `swayed` in shader.wgsl): the
    /// height of its ground, 1 over its height, its strength (0: still),
    /// then unused.
    pub(super) sway: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct UiVertex {
    pub(super) position: [f32; 2],
    pub(super) color: [f32; 4],
    pub(super) uv: [f32; 2],
    pub(super) size: [f32; 2],
    /// The top border's colour.
    pub(super) border_color: [f32; 4],
    /// The corner radius, and what's drawn: [`UI_BOX`], [`UI_SHADOW`] or
    /// [`UI_INSET_SHADOW`].
    pub(super) border: [f32; 2],
    pub(super) color_end: [f32; 4],
    /// Border widths: top, right, bottom, left.
    pub(super) border_widths: [f32; 4],
    pub(super) border_right: [f32; 4],
    pub(super) border_bottom: [f32; 4],
    pub(super) border_left: [f32; 4],
    /// A shadow's offset, blur and spread.
    pub(super) shadow: [f32; 4],
    /// The box it's cut to, in screen pixels (left, top, width, height):
    /// [`NO_CLIP`] when it isn't cut.
    pub(super) clip: [f32; 4],
    /// That box's corner radius, in pixels, and how far it's turned
    /// clockwise around its middle, in radians.
    pub(super) clip_shape: [f32; 2],
}

/// A clip box so big nothing on screen is outside it.
pub(super) const NO_CLIP: [f32; 4] = [-1.0e7, -1.0e7, 2.0e7, 2.0e7];

/// What a UI quad draws (`UiVertex::border[1]`, matched in `ui.wgsl`): a
/// filled, bordered box, a shadow behind one, or a shadow inside one.
pub(super) const UI_BOX: f32 = 0.0;
pub(super) const UI_SHADOW: f32 = 1.0;
pub(super) const UI_INSET_SHADOW: f32 = 2.0;

/// A running total of bytes on the GPU, shared by everything counted in it.
/// Cloning it shares the same total.
#[derive(Clone, Debug, Default)]
pub(super) struct GpuBytes(Arc<AtomicU64>);

impl GpuBytes {
    /// Adds `bytes` to the total until the returned [`Counted`] is dropped.
    pub(super) fn count(&self, bytes: u64) -> Counted {
        self.0.fetch_add(bytes, Ordering::Relaxed);
        Counted {
            bytes,
            total: self.0.clone(),
        }
    }

    pub(super) fn total(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

/// Bytes counted in a [`GpuBytes`] total while this lives. It's kept with
/// the GPU object it measures, so freeing that object takes its bytes off
/// the total (Rust runs `Drop::drop` when a value goes away).
#[derive(Debug)]
pub(super) struct Counted {
    bytes: u64,
    total: Arc<AtomicU64>,
}

impl Counted {
    pub(super) fn bytes(&self) -> u64 {
        self.bytes
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.total.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}

impl GpuMesh {
    /// How many of its indices to draw in a pass that lifts corners under
    /// snow: with its skirt while snow lies (`caps`), without otherwise.
    pub(super) fn drawn_indices(&self, caps: bool) -> u32 {
        if caps {
            self.cap_index_count
        } else {
            self.index_count
        }
    }
}

/// A mesh uploaded to the GPU.
/// Shadow casters with IDs as a frame placed them, by ID and mesh: their
/// instance's model, and the frame they last moved
/// (`ScenePipeline::caster_places`).
pub(super) type CasterPlaces = rustc_hash::FxHashMap<(u64, MeshKey), ([[f32; 4]; 4], Option<u64>)>;

pub(super) struct GpuMesh {
    pub(super) vertices: wgpu::Buffer,
    pub(super) indices: wgpu::Buffer,
    pub(super) index_count: u32,
    /// Its indices and, after them in the same buffer, its skirt's
    /// (`snow_caps.rs`): what the passes that lift corners under snow draw
    /// while snow lies. The same as `index_count` for a mesh without one.
    pub(super) cap_index_count: u32,
    /// Its corners, for [`RenderStats::vertices`](crate::RenderStats::vertices).
    pub(super) vertex_count: u32,
    /// 16-bit for the built-in shapes and for callers' meshes of up to
    /// 65,536 corners (`gpu::index_format_for`), 32-bit for larger ones.
    pub(super) index_format: wgpu::IndexFormat,
    /// The caller's [`MeshSource::version`] these vertices are of.
    pub(super) version: u64,
    /// The frame its corners were last written over with a new version
    /// (cloth, a rope: `gpu::update_custom_mesh`), `None` if never. Its
    /// casters count as moving for a while after (`lamp_shadows::BENT_FOR`).
    pub(super) bent_at: Option<u64>,
    /// The box its corners span, for culling.
    pub(super) bounds: Bounds,
    /// Its corners' joints and weights, for an animated mesh.
    pub(super) skin: Option<skinning::GpuSkin>,
    /// A plant's packed data, a word a corner (`foliage.rs`), and its size
    /// counted, for a mesh with [`crate::MeshSource::foliage`].
    pub(super) foliage: Option<wgpu::Buffer>,
    pub(super) _foliage_bytes: Option<Counted>,
    /// How wide the ledge each corner lies on is, a word a corner
    /// (`snow_caps::ledges`), and its size counted: for a mesh with faces
    /// snow lies on and no foliage data, once its skirt is made. Taken up
    /// into the foliage table the same way (`foliage.rs`).
    /// With a mesh's [`crate::MeshSource::lowness`] it holds that too, or
    /// that alone: what's in it is `ledges_mark` (`foliage::LEDGES`,
    /// `LOWS` or `LEDGES_AND_LOWS`).
    pub(super) ledges: Option<wgpu::Buffer>,
    pub(super) ledges_mark: u32,
    pub(super) _ledge_bytes: Option<Counted>,
    /// Its clusters, for a mesh with [`crate::MeshSource::clusters`] on a
    /// GPU that draws them (`virtual_geometry.rs`).
    pub(super) clusters: Option<super::virtual_geometry::GpuClusters>,
    /// Its buffers' size, in [`ScenePipeline::mesh_bytes`].
    pub(super) _bytes: Counted,
}

/// How a material's texture maps are read. Must match `Maps` in
/// shader.wgsl. Each field is 16 bytes, as uniform buffers need.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct MapsUniform {
    /// Which channel holds each map's value: 1 in that one, 0 in the others.
    pub(super) metalness: [f32; 4],
    pub(super) roughness: [f32; 4],
    pub(super) occlusion: [f32; 4],
    pub(super) opacity: [f32; 4],
    /// 1 to invert metalness, roughness, occlusion and opacity.
    pub(super) invert: [f32; 4],
    /// Normal map scale (0: none), green's sign, occlusion strength (0:
    /// none), and 1 if opacity has its own map.
    pub(super) settings: [f32; 4],
    /// 1 if there's a specular map, 1 if the normal map is BC5 (blue
    /// worked out from red and green), then unused.
    pub(super) specular: [f32; 4],
    /// Turns texture coordinates, read in the vertex shader: the columns of
    /// a 2×2 matrix (the material's rotation times its scale).
    pub(super) uv_matrix: [f32; 4],
    /// Added to the turned texture coordinates; then how much of a skin's
    /// second colour map shows (0: none; it is bound in the occlusion
    /// map's place, read as colour); then how many of its largest levels
    /// the texture holding a cut-out's alpha left out (the texture budget's
    /// and `texture_need.rs`'s), set by `create_material`.
    pub(super) uv_offset: [f32; 4],
    /// How it's lit: the model ([`SHADING_STANDARD`], [`SHADING_UNLIT`] or
    /// [`SHADING_TOON`]), then toon's bands (0 when its ramp is bound in the
    /// specular map's place), softness and highlight size.
    pub(super) shading: [f32; 4],
    /// Toon's rim light, then unused.
    pub(super) toon: [f32; 4],
    /// The outline's linear color, then its width (0: none) in pixels of a
    /// view 1080 pixels tall.
    pub(super) outline: [f32; 4],
    /// The surface shader's values ([`crate::Material::surface_parameters`]).
    pub(super) params: [[f32; 4]; SURFACE_PARAMETERS],
    /// Its Weathering's look ([`crate::Aging`], aging.wgsl): the shares of
    /// moss, damp, rust and peeling paint.
    pub(super) aging: [f32; 4],
    /// Then grime's share, the ground's height (below -1e8: the item's own
    /// bottom), how high damp rises, and what's under the paint (0
    /// plaster, 1 bare wood, 2 painted steel) plus the seed's fraction.
    pub(super) aging_place: [f32; 4],
    /// The levels the cut-out's alpha texture left out
    /// (`texture_need.rs`; set by `create_material`), a wire's radius
    /// ([`crate::Material::wire_radius`]; 0 for anything else), then how
    /// retroreflective it is (0 to 1, lighting.wgsl's `retroreflection`),
    /// and the way its Weathering's wood grain runs under the paint
    /// (`lighting::grain_code`; 0 for none).
    pub(super) levels: [f32; 4],
    /// What a leaf cut-out's opacity is scaled by at each of its alpha
    /// texture's levels, from its largest on the GPU, to keep the share
    /// its largest covers (`cut_out_levels.rs`; set by the scene's
    /// material loop, all 1 in keys and for everything else).
    pub(super) coverage: [[f32; 4]; 3],
    /// The inside of a mouth's shade ([`crate::MouthShade`]): its front,
    /// where it starts to darken behind it, over how far (0: none), and
    /// the darkest share of the light.
    pub(super) mouth: [f32; 4],
}

/// [`MapsUniform::shading`]'s models, as shader.wgsl names them.
pub(super) const SHADING_STANDARD: f32 = 0.0;
pub(super) const SHADING_UNLIT: f32 = 1.0;
pub(super) const SHADING_TOON: f32 = 2.0;
pub(super) const SHADING_SKIN: f32 = 3.0;
pub(super) const SHADING_HAIR: f32 = 4.0;
pub(super) const SHADING_CLOTH: f32 = 5.0;

/// A texture uploaded to the GPU, with a view for each way it's read.
pub(super) struct GpuTexture {
    /// Kept so it lives as long as the bind groups that use it, and read
    /// from when the texture budget shrinks it.
    pub(super) texture: wgpu::Texture,
    /// Converts sRGB to linear light, for colors.
    pub(super) srgb: wgpu::TextureView,
    /// Gives the bytes as they are (128 is 0.5), for values.
    pub(super) linear: wgpu::TextureView,
    /// The largest level's width and height, and the number of levels, at
    /// the texture quality's size, before the budget left any out.
    pub(super) base: (u32, u32, u32),
    /// How many of those largest levels the texture budget left out.
    pub(super) dropped: u32,
    /// How its texels are stored.
    pub(super) texels: Texels,
    /// Its size with every mip level, in [`ScenePipeline::texture_bytes`].
    pub(super) bytes: Counted,
}

/// A material's textures and [`MapsUniform`], bound together for the shader.
pub(super) struct GpuMaterial {
    pub(super) bind_group: wgpu::BindGroup,
    /// Kept so it lives as long as the bind group.
    pub(super) _maps: wgpu::Buffer,
    /// This binding's own number among every material binding made, so a
    /// lamp's kept shadow view can tell a cut-out's binding made again
    /// (its textures arrived or shrank) from the one it was drawn with.
    pub(super) serial: u64,
    /// Which of the scene's lit pipelines draw it (from its shading).
    pub(super) kind: super::lit_pipelines::ShadingKind,
}

/// The number of textures a material can have: base color, normal,
/// metalness, roughness, occlusion, emissive, opacity and specular.
pub(super) const MATERIAL_TEXTURES: usize = 8;

/// Which material binding an item uses: its textures' keys and its
/// [`MapsUniform`] (as bits, so it can be compared and sorted). Items with
/// the same key share one binding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct MaterialKey {
    pub(super) textures: [Option<u64>; MATERIAL_TEXTURES],
    pub(super) maps: [[u32; 4]; 19 + SURFACE_PARAMETERS],
    /// A terrain chunk's binding (see `terrain::TerrainKey`), all 0 for
    /// everything else.
    pub(super) terrain: terrain::TerrainKey,
}

/// Something of a caller's on the GPU, and the frame it was last drawn in.
/// `None` if its data was broken, so that's only reported once.
pub(super) struct Cached<T> {
    pub(super) gpu: Option<T>,
    pub(super) last_drawn: u64,
}

/// Which mesh a batch draws: a built-in shape, or a caller's by its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum MeshKey {
    Block,
    Sphere,
    Cylinder,
    Wedge,
    CornerWedge,
    Custom(u64),
}

impl MeshKey {
    pub(super) fn of(shape: &Shape) -> Self {
        match shape {
            Shape::Block => MeshKey::Block,
            Shape::Sphere => MeshKey::Sphere,
            Shape::Cylinder => MeshKey::Cylinder,
            Shape::Wedge => MeshKey::Wedge,
            Shape::CornerWedge => MeshKey::CornerWedge,
            Shape::Mesh(mesh) => MeshKey::Custom(mesh.key()),
        }
    }
}

/// What stands in for an item's mesh far away ([`crate::StandIn`]), by key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum StandInKey {
    #[default]
    Own,
    Mesh(MeshKey),
    /// Left out once this stand-in, which covers it, is on the GPU.
    Covered(MeshKey),
}

impl StandInKey {
    pub(super) fn of(shape: &Shape) -> Self {
        match shape {
            Shape::Mesh(mesh) => match mesh.stand_in() {
                crate::StandIn::Own => StandInKey::Own,
                crate::StandIn::Mesh(stand_in) => StandInKey::Mesh(MeshKey::Custom(stand_in.key())),
                crate::StandIn::Covered(by) => StandInKey::Covered(MeshKey::Custom(by.key())),
            },
            _ => StandInKey::Own,
        }
    }

    /// The mesh an item drawn at `level` (by the camera, or by its size in
    /// a shadow map) is traced or cast with, from `drawn`, the one it's
    /// drawn with: its stand-in from [`crate::STAND_IN_LEVEL`] when
    /// `uploaded` says the GPU has it, else `drawn`. `None` leaves it out
    /// (another mesh's stand-in covers it, and that's on the GPU).
    pub(super) fn mesh(
        self,
        level: usize,
        drawn: MeshKey,
        uploaded: impl Fn(MeshKey) -> bool,
    ) -> Option<MeshKey> {
        if level < crate::STAND_IN_LEVEL || stand_ins_off() {
            return Some(drawn);
        }
        match self {
            StandInKey::Own => Some(drawn),
            StandInKey::Mesh(mesh) => Some(if uploaded(mesh) { mesh } else { drawn }),
            StandInKey::Covered(by) => (!uploaded(by)).then_some(drawn),
        }
    }
}

/// `AXCENITY_NO_STAND_INS` set: far shadows and ray tracing use the meshes
/// drawn, never their stand-ins (to compare the two).
pub(super) fn stand_ins_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_STAND_INS").is_some())
}

/// `AXCENITY_NO_TERRAIN_COLOUR` set: terrain layers have no macro variation,
/// as before RP4 (to compare).
pub(super) fn terrain_colour_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_TERRAIN_COLOUR").is_some())
}

/// How many texels items' textures are filtered across where a surface is
/// seen at a glancing angle (RP10): the texture quality's
/// ([`TextureQuality::anisotropy`]; wgpu clamps it to the card's).
/// `AXCENITY_ANISOTROPY` sets another (1 to 16; 1 is none, as before RP10)
/// to compare against.
pub(super) fn anisotropy(quality: crate::TextureQuality) -> u16 {
    static CLAMP: std::sync::OnceLock<Option<u16>> = std::sync::OnceLock::new();
    CLAMP
        .get_or_init(|| {
            std::env::var("AXCENITY_ANISOTROPY")
                .ok()
                .and_then(|value| value.trim().parse::<u16>().ok())
                .map(|clamp| clamp.clamp(1, 16))
        })
        .unwrap_or_else(|| quality.anisotropy())
}

/// The samplers of items' textures (material bindings 1 and 10).
pub(super) struct MaterialSamplers {
    /// glTF's default (smooth, blending between mipmap levels, repeating
    /// past the edges), filtered across [`anisotropy`]'s texels at a
    /// glancing angle, so floors, roads and walls along the view stay sharp
    /// instead of blurring into their smaller mips.
    pub(super) filtered: wgpu::Sampler,
    /// The same with no anisotropic filtering, for every cut-out test
    /// (opacity, `cut_out_sampler` in shader.wgsl): cut-outs keep the
    /// coverage and cost they had before RP10. Filtering leaf cards seen
    /// edge-on cost 1.3 ms in Overgrown Street's canopy shadows; reading
    /// opacity at a level worked out by hand still cost 0.4 ms a pass there.
    pub(super) cut_out: wgpu::Sampler,
}

pub(super) fn material_samplers(
    device: &wgpu::Device,
    quality: crate::TextureQuality,
) -> MaterialSamplers {
    let sampler = |label, anisotropy_clamp| {
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some(label),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp,
            ..Default::default()
        })
    };
    MaterialSamplers {
        filtered: sampler("material textures", anisotropy(quality)),
        cut_out: sampler("material cut-outs", 1),
    }
}

/// `AXCENITY_NO_GROUNDING` set: ambient occlusion and contact shadows as
/// they were before RP1 (point-sampled occlusion over 1.5 units, no bent
/// normals or coloured bounce, 1-unit contact shadows), to compare the two.
pub(super) fn grounding_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_GROUNDING").is_some())
}

/// `AXCENITY_NO_AO_BOUNCE` set: RP1's ambient occlusion and contact shadows
/// without its coloured multi-bounce, to see what the bounce alone gives.
pub(super) fn ao_bounce_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_AO_BOUNCE").is_some())
}

/// One uploaded mesh per [`Shape`].
pub(super) struct Meshes {
    pub(super) block: GpuMesh,
    pub(super) sphere: GpuMesh,
    pub(super) cylinder: GpuMesh,
    pub(super) wedge: GpuMesh,
    pub(super) corner_wedge: GpuMesh,
}

impl Meshes {
    /// The built-in mesh for `key`, or `None` for a caller's mesh.
    pub(super) fn get(&self, key: MeshKey) -> Option<&GpuMesh> {
        match key {
            MeshKey::Block => Some(&self.block),
            MeshKey::Sphere => Some(&self.sphere),
            MeshKey::Cylinder => Some(&self.cylinder),
            MeshKey::Wedge => Some(&self.wedge),
            MeshKey::CornerWedge => Some(&self.corner_wedge),
            MeshKey::Custom(_) => None,
        }
    }
}

/// Consecutive instances with the same mesh, the same material textures
/// and the same kind of drawing (solid or see-through, one- or
/// double-sided), drawn with one draw call.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Batch {
    pub(super) mesh: MeshKey,
    pub(super) material: MaterialKey,
    pub(super) transparent: bool,
    /// Drawn without culling back faces ([`crate::Material::double_sided`]).
    pub(super) double_sided: bool,
    pub(super) casts_shadow: bool,
    /// Its material's surface shader's key, drawn with that shader's
    /// pipelines ([`surface_shaders::SurfaceShaders`]); `None` is the
    /// standard material.
    pub(super) shader: Option<u64>,
    /// Drawn as water ([`crate::Material::water`]), first among the
    /// see-through items (renderer/water.rs).
    pub(super) water: bool,
    /// Drawn again as its outline ([`crate::Material::outline`]) after the
    /// solid items. Only solid items have one.
    pub(super) outline: bool,
    /// A cut-out surface, whose depth is drawn before anything is lit
    /// ([`PrefillPipelines`]).
    pub(super) prefilled: bool,
    /// A solid batch with no holes in which some item is drawn in part:
    /// its level of detail is changing, or it is foliage near its cull
    /// distance (`dithered_out` in shader.wgsl). A batch with none draws
    /// every pixel it covers, so it is lit by a shader with no `discard`
    /// (`LitSlot::Whole`, renderer/lit_pipelines.rs). Always false for a cut-out, a
    /// see-through item, terrain or a surface shader's, whose pipeline
    /// doesn't depend on it.
    pub(super) fading: bool,
    /// What it is, for the GPU's time by what is drawn; solid items are
    /// sorted by it within a distance band.
    pub(super) part: gpu_timer::DrawnPart,
    pub(super) instances: Range<u32>,
    /// The camera's draws of its items' clusters, for a batch of a mesh
    /// with clusters (`virtual_geometry.rs`), or `None` to draw its mesh.
    pub(super) virtual_draws: Option<super::virtual_geometry::VirtualDraws>,
}

/// The bloom and tone mapping pipelines, which don't depend on the screen's size.
pub(super) struct PostPasses {
    pub(super) sampler: wgpu::Sampler,
    /// Texture, sampler and settings, for the bloom passes.
    pub(super) layout: wgpu::BindGroupLayout,
    /// The same plus the bloom texture, for the final pass.
    pub(super) composite_layout: wgpu::BindGroupLayout,
    pub(super) settings: wgpu::Buffer,
    pub(super) prefilter: wgpu::RenderPipeline,
    pub(super) downsample: wgpu::RenderPipeline,
    /// Adds to what's already in the level it draws into.
    pub(super) upsample: wgpu::RenderPipeline,
    /// Into what's drawn into (the window or texture), or into
    /// [`FXAA_FORMAT`] while FXAA is on.
    pub(super) composite: wgpu::RenderPipeline,
    pub(super) composite_for_fxaa: wgpu::RenderPipeline,
    pub(super) fxaa: wgpu::RenderPipeline,
    /// FXAA into [`UpscaleTarget::view`] rather than the output.
    pub(super) fxaa_for_upscale: wgpu::RenderPipeline,
    /// One texture, the linear sampler and [`PostPasses::upscale_settings`], for the
    /// upscaling passes (`upscale.wgsl`).
    pub(super) upscale_layout: wgpu::BindGroupLayout,
    /// The upscale's settings (`upscale.wgsl`'s `Upscale`): x how far below
    /// its strongest RCAS sharpens, in stops (the upscale sharpness
    /// setting); y how far the Light upscale pushes edges. Written each frame (`PostPasses::write_upscale`).
    pub(super) upscale_settings: wgpu::Buffer,
    /// The scene-sized picture to the output's size ([`UPSCALE_FORMAT`]).
    pub(super) easu: wgpu::RenderPipeline,
    /// The upscaled picture, sharpened, into the output.
    pub(super) rcas: wgpu::RenderPipeline,
    /// The scene-sized picture upscaled and sharpened in one pass into the
    /// output (the Light upscaler).
    pub(super) light: wgpu::RenderPipeline,
    /// Color grading's values and lookup table, for the composite pass.
    pub(super) grading: super::grading::GradingPass,
    /// Depth of field, drawn before bloom while the world has it.
    pub(super) depth_of_field: super::lens::DepthOfFieldPass,
}

/// The depth and normal prepass's and the ambient occlusion passes'
/// pipelines, which don't depend on the scene's size.
pub(super) struct OcclusionPasses {
    /// Solid items' depth and view-space normals, with back faces culled or
    /// (double-sided) drawn. Terrain's is [`terrain::TerrainPass`]'s.
    pub(super) prepass: wgpu::RenderPipeline,
    pub(super) double_sided_prepass: wgpu::RenderPipeline,
    /// Depth, a second texture and the uniform, for both passes below.
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) uniform: wgpu::Buffer,
    /// Tests the hemisphere around each pixel, at half the scene's size.
    pub(super) occlusion: wgpu::RenderPipeline,
    /// Blurs that, without blurring across a change in depth.
    pub(super) blur: wgpu::RenderPipeline,
    /// Last frame's picture, a sampler and the [`ScreenGiUniform`], which
    /// the occlusion passes bind second.
    pub(super) gi_layout: wgpu::BindGroupLayout,
    pub(super) gi_uniform: wgpu::Buffer,
    pub(super) gi_sampler: wgpu::Sampler,
    /// `occlusion` that also gathers screen-space GI's bounce.
    pub(super) occlusion_gi: wgpu::RenderPipeline,
    /// `blur` for the occlusion and the bounce, into both layers.
    pub(super) blur_gi: wgpu::RenderPipeline,
    /// `layout` with the raw bounce too, for `blur_gi`.
    pub(super) blur_gi_layout: wgpu::BindGroupLayout,
    /// The screen-space outlines' [`EdgeUniform`], read through `layout`
    /// with the prepass's depth and normals.
    pub(super) edge_uniform: wgpu::Buffer,
}

/// What the prepass draws into and ambient occlusion reads and writes,
/// while ambient occlusion is on.
pub(super) struct OcclusionTargets {
    /// Solid items' depth, at the scene's size, kept for reading.
    pub(super) depth_texture: wgpu::Texture,
    pub(super) depth_view: wgpu::TextureView,
    /// Their view-space normals, at the scene's size.
    pub(super) normal_view: wgpu::TextureView,
    /// Occlusion as tested, then blurred, at half the scene's size. The
    /// scene pass reads the blurred one, an array of one layer, or with
    /// screen-space GI two: the occlusion, then the bounce
    /// ([`BOUNCE_FORMAT`] both).
    pub(super) raw_view: wgpu::TextureView,
    pub(super) blurred_view: wgpu::TextureView,
    /// Each layer of the blurred one, drawn into by the blur.
    pub(super) blurred_layers: Vec<wgpu::TextureView>,
    /// Screen-space GI's bounce as gathered, while it's on.
    pub(super) raw_bounce_view: Option<wgpu::TextureView>,
    /// Last frame's picture and the GI uniform, which the occlusion pass
    /// binds second (read only while gathering).
    pub(super) gi_group: wgpu::BindGroup,
    /// Depth and normals, for the occlusion pass.
    pub(super) occlusion_group: wgpu::BindGroup,
    /// Depth and the raw occlusion, for the blur.
    pub(super) blur_group: wgpu::BindGroup,
    /// Depth and normals, for the screen-space outlines.
    pub(super) edge_group: wgpu::BindGroup,
    /// Bytes of its textures.
    pub(super) bytes: u64,
    /// A clone of [`TargetsAlive::occlusion`].
    pub(super) _alive: Arc<()>,
}

/// One more strong reference than there are of each kind of scene target
/// alive, so tests can tell that none leaked.
#[derive(Default)]
pub(super) struct TargetsAlive {
    /// Sets of [`FrameTargets`].
    pub(super) sets: Arc<()>,
    pub(super) msaa: Arc<()>,
    pub(super) fxaa: Arc<()>,
    pub(super) upscale: Arc<()>,
    /// Sets of [`OcclusionTargets`].
    pub(super) occlusion: Arc<()>,
    /// Sets of the volumetric fog's grids.
    pub(super) volumetric_fog: Arc<()>,
    /// Water's copies of the scene.
    pub(super) water: Arc<()>,
    /// Depth of field's blurred copies of the scene.
    pub(super) depth_of_field: Arc<()>,
    /// Sets of motion targets (`temporal::TemporalTargets`), and TAA's
    /// histories and motion blur's targets among them.
    pub(super) motion: Arc<()>,
    pub(super) taa: Arc<()>,
    pub(super) motion_blur: Arc<()>,
}

/// The multisampled color the scene is drawn into while MSAA is on. Its
/// samples are averaged ("resolved") into [`FrameTargets::hdr_view`] at the
/// end of the scene pass, and then thrown away.
pub(super) struct MsaaTarget {
    pub(super) view: wgpu::TextureView,
    /// A clone of [`TargetsAlive::msaa`].
    pub(super) _alive: Arc<()>,
}

/// The tone-mapped picture at the output's size while FXAA is on, and the
/// FXAA pass's binding of it.
pub(super) struct FxaaTarget {
    pub(super) view: wgpu::TextureView,
    pub(super) group: wgpu::BindGroup,
    /// A clone of [`TargetsAlive::fxaa`].
    pub(super) _alive: Arc<()>,
}

/// While the render scale is below 1: the finished picture at the scene's
/// size, which the composite pass (or FXAA) draws into, and the output-sized
/// one it's upscaled into before it's sharpened into the output.
pub(super) struct UpscaleTarget {
    /// Drawn into: [`FXAA_FORMAT`], encoding to sRGB. At the scene's size,
    /// or at the output's when TAA upscaled already.
    pub(super) view: wgpu::TextureView,
    /// `view`'s texture read as plain [`UPSCALE_FORMAT`].
    pub(super) source_group: wgpu::BindGroup,
    /// The upscaled picture, at the output's size, and its bind group:
    /// `None` when TAA upscaled already, and only the sharpen runs.
    pub(super) upscaled: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    /// A clone of [`TargetsAlive::upscale`].
    pub(super) _alive: Arc<()>,
}

/// Every target a frame draws into, at the scene's size (the output's times
/// the render scale) unless said otherwise: the scene's HDR color and depth,
/// the multisampled and FXAA targets, the prepass and ambient occlusion
/// targets, and the bloom levels. Each optional one exists only while the
/// effective graphics settings use it, and all are remade together.
pub(super) struct FrameTargets {
    /// The scene's size in pixels, and the output's it was made for.
    pub(super) size: (u32, u32),
    pub(super) output: (u32, u32),
    /// Samples per pixel of the scene's color and depth.
    pub(super) samples: u32,
    /// Whether the Light upscale takes the scene to the output's size in
    /// one pass (`EffectiveGraphics::light_upscaling`), so `upscale` holds no
    /// upscaled picture.
    pub(super) light_upscale: bool,
    /// Bytes of every texture here, those in `occlusion` included.
    pub(super) bytes: u64,
    /// A clone of [`TargetsAlive::sets`], so sets of targets still alive
    /// can be counted.
    pub(super) _alive: Arc<()>,
    /// Where the scene is drawn, or with MSAA where it's resolved.
    pub(super) hdr: wgpu::Texture,
    pub(super) hdr_view: wgpu::TextureView,
    /// Only while MSAA is on.
    pub(super) msaa: Option<MsaaTarget>,
    /// The scene's depth, with `samples` per pixel, thrown away after the
    /// scene pass.
    pub(super) depth_view: wgpu::TextureView,
    /// Only while FXAA is on.
    pub(super) fxaa: Option<FxaaTarget>,
    /// Only while the scene is smaller than the output (a render scale
    /// below 1).
    pub(super) upscale: Option<UpscaleTarget>,
    /// Only while ambient occlusion, contact shadows, volumetric fog,
    /// screen-space outlines or depth of field are on (all but the first
    /// read only what the prepass drew).
    pub(super) occlusion: Option<OcclusionTargets>,
    /// Only while depth of field is drawn: the blurred scene, which bloom
    /// and the composite pass read in `hdr_view`'s place.
    pub(super) depth_of_field: Option<super::lens::DepthOfFieldTarget>,
    /// Only while TAA is on or motion blur is drawn: the motion vectors,
    /// and TAA's history and motion blur's target (`renderer/temporal.rs`),
    /// which are copied over `hdr` before depth of field and bloom.
    pub(super) temporal: Option<super::temporal::TemporalTargets>,
    /// Bloom levels from half the scene's size down, each half the one before.
    pub(super) levels: Vec<wgpu::TextureView>,
    /// Scene to the first level.
    pub(super) prefilter_group: wgpu::BindGroup,
    /// Level `i` is made from level `i - 1` (the entry for level 0 is unused).
    pub(super) downsample_groups: Vec<wgpu::BindGroup>,
    /// Level `i` is added into level `i - 1`.
    pub(super) upsample_groups: Vec<wgpu::BindGroup>,
    pub(super) composite_group: wgpu::BindGroup,
}

/// The scene pass's pipelines for parts and models: solid or see-through,
/// each with back faces culled or, for double-sided materials, drawn.
pub(super) struct ItemPipelines {
    pub(super) opaque: wgpu::RenderPipeline,
    pub(super) transparent: wgpu::RenderPipeline,
    pub(super) double_sided: wgpu::RenderPipeline,
    pub(super) double_sided_transparent: wgpu::RenderPipeline,
    /// Solid one-sided items while a section cuts the scene open: drawn
    /// from both sides, their back faces filled flat where the cut shows
    /// their inside (shader.wgsl's `fs_capped`).
    pub(super) capped: wgpu::RenderPipeline,
}

impl ItemPipelines {
    /// The pipeline that draws `batch`, with a section cutting the scene
    /// open or not (`sectioned`).
    pub(super) fn of(&self, batch: &Batch, sectioned: bool) -> &wgpu::RenderPipeline {
        match (batch.transparent, batch.double_sided) {
            (false, false) if sectioned => &self.capped,
            (false, false) => &self.opaque,
            (true, false) => &self.transparent,
            (false, true) => &self.double_sided,
            (true, true) => &self.double_sided_transparent,
        }
    }
}

/// A sun cascade as it was last drawn, kept while it waits its turn to be
/// drawn again.
#[derive(Clone, Copy)]
pub(super) struct DrawnCascade {
    pub(super) matrix: [[f32; 4]; 4],
    pub(super) texel: f32,
    pub(super) depth: f32,
    /// Where the camera was.
    pub(super) camera: glam::Vec3,
}

/// What the sun's far cascades cost, as last drawn: a few big casters (a
/// 512-unit terrain at Ultra's 4096 texels) can cost more than thousands
/// of small ones, so the far cascades take turns by their cost as well as
/// by the caster count (2026-12-29: the owner's terrain project spent
/// 7.6 ms a frame of GPU in cascades 3 and 4 with 1,190 items). The GPU
/// time is used where it's measured (the editor, `--bench`, a shown fps);
/// the triangles always, as a game nobody is measuring times nothing.
#[derive(Clone, Copy, Default)]
pub(super) struct FarCascadeCost {
    /// Each cascade's GPU time when last measured drawn, in ms.
    pub(super) ms: [Option<f32>; SHADOW_CASCADES],
    /// Each cascade's shadow triangles when last drawn.
    pub(super) triangles: [u64; SHADOW_CASCADES],
    pub(super) costly: bool,
}

impl FarCascadeCost {
    /// Takes in the triangles each cascade drew this frame (0 for one not
    /// drawn, which keeps its last count).
    pub(super) fn drew(&mut self, triangles: [u64; SHADOW_CASCADES]) {
        for (kept, drawn) in self.triangles.iter_mut().zip(triangles) {
            if drawn > 0 {
                *kept = drawn;
            }
        }
    }

    /// Takes in the cascades the timer measured (`None` for those not
    /// drawn that frame, which keep their last time) and works out whether
    /// the two farthest of `cascades` are costly, with a gap between
    /// turning it on and off so it doesn't flicker.
    pub(super) fn update(
        &mut self,
        measured: [Option<std::time::Duration>; SHADOW_CASCADES],
        cascades: usize,
    ) -> bool {
        for (kept, measured) in self.ms.iter_mut().zip(measured) {
            if let Some(time) = measured {
                *kept = Some(time.as_secs_f32() * 1000.0);
            }
        }
        let cascades = cascades.min(SHADOW_CASCADES);
        if cascades < 3 {
            self.costly = false;
            return false;
        }
        let far = cascades - 2..cascades;
        let ms: f32 = self.ms[far.clone()]
            .iter()
            .map(|ms| ms.unwrap_or(0.0))
            .sum();
        let triangles: u64 = self.triangles[far].iter().sum();
        self.costly = if self.costly {
            ms > FAR_CASCADES_CHEAP_MS || triangles > FAR_CASCADES_CHEAP_TRIANGLES
        } else {
            ms > FAR_CASCADES_COSTLY_MS || triangles > FAR_CASCADES_COSTLY_TRIANGLES
        };
        self.costly
    }
}

/// The two farthest cascades taking more GPU time than this together, in
/// ms, or drawing more triangles, take turns ([`FarCascadeCost`]); they
/// stop once under both of the lower lines.
pub(super) const FAR_CASCADES_COSTLY_MS: f32 = 3.0;
pub(super) const FAR_CASCADES_CHEAP_MS: f32 = 1.5;
pub(super) const FAR_CASCADES_COSTLY_TRIANGLES: u64 = 2_000_000;
pub(super) const FAR_CASCADES_CHEAP_TRIANGLES: u64 = 1_000_000;

/// The pipelines that light solid items with no `discard`.
///
/// A shader that can `discard` and writes depth is tested against the
/// depth only after it has run (the GPU can't know before whether the
/// pixel will be there to write its depth), so what's hidden is lit all
/// the same and then thrown away. With no `discard` the GPU tests first.
///
/// Cut-out surfaces (leaves, fences) need their holes: their depth is
/// drawn first, with a shader that only reads the alpha, and they're then
/// lit with no `discard`, only where that depth is theirs. Solid items
/// with no holes and nothing fading draw every pixel they cover, so
/// they're lit by the same shader with the plain depth test. What's left
/// to `fs_main` and its `discard`: fading items, see-through ones (which
/// don't write depth, so the GPU tests first anyway) and surface shaders.
///
/// The lit ones are each kind of lighting's (`LitSlot::Prefilled` and
/// `LitSlot::Whole` in renderer/lit_pipelines.rs); the depth pass's are
/// here.
pub(super) struct PrefillPipelines {
    /// The depth pass's, by `double_sided`.
    pub(super) depth: [wgpu::RenderPipeline; 2],
}

/// The GPU objects for drawing a scene, whatever it's drawn into. Both
/// [`Renderer`] and [`TextureRenderer`] own one.
/// Which of a frame's views a draw is. A frame drawn once is `Whole`. A
/// headset's is drawn once an eye, and what doesn't depend on where the
/// eye is (the sun's and the lamps' shadow maps, the probes traced a few
/// a frame, the frame's count) is done for the `First` and kept for the
/// `Second`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum EyeTurn {
    #[default]
    Whole,
    First,
    Second,
}

pub(super) struct ScenePipeline {
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) sky_pipeline: wgpu::RenderPipeline,
    /// The lit pipelines for parts and models, each kind's built when it's
    /// first drawn with (renderer/lit_pipelines.rs).
    pub(super) lit_pipelines: super::lit_pipelines::LitPipelines,
    /// Builds lit pipelines and the grass's as a shown view does on a real
    /// GPU, in the background, whatever the GPU (tests on a software one).
    #[cfg(test)]
    pub(super) lit_pipelines_as_shown: bool,
    pub(super) prefill_pipelines: PrefillPipelines,
    /// The measuring switch for scattered items, while its variable is set
    /// (renderer/probe.rs).
    pub(super) plant_probe: Option<probe::PlantProbe>,
    /// Starts the scene pass's depth from the prepass's
    /// (renderer/depth_start.rs).
    pub(super) depth_start: depth_start::DepthStart,
    /// Meters the drawn scene for automatic exposure, where the device has
    /// compute shaders (renderer/auto_exposure.rs).
    pub(super) auto_exposure: Option<auto_exposure::AutoExposureMeter>,
    /// Whether solid items with nothing left out are lit by a shader with
    /// no `discard` (`LitSlot::Whole`, renderer/lit_pipelines.rs).
    pub(super) whole_solids: bool,
    /// Whether this frame's draw list has a section (`DrawList::section`):
    /// solid items are then lit by `fs_capped`, which cuts and fills.
    pub(super) sectioned: bool,
    /// How many of the sun's nearest cascades a cut-out casts through its
    /// holes in ([`lighting::cut_out_cascades`]); past them it casts its
    /// whole mesh.
    pub(super) cut_out_cascades: usize,
    /// Each sun cascade as last drawn, while the shadow map still holds it.
    pub(super) cascades_drawn: [Option<DrawnCascade>; SHADOW_CASCADES],
    /// Whether a sun cascade with nothing in it changed or moving keeps
    /// its layer (`lamp_shadows::sun_cascade_print`): on unless
    /// `AXCENITY_NO_SUN_SHADOW_KEEP` asks otherwise. Tests that count what
    /// the cascades draw frame by frame turn it off.
    pub(super) keep_still_cascades: bool,
    /// What each sun cascade's layer was last drawn from, while the map
    /// holds it (`lamp_shadows::plan_sun`).
    pub(super) sun_kept: [Option<super::lamp_shadows::SunKept>; SHADOW_CASCADES],
    /// Each sun cascade's view when it was last drawn, for
    /// `RenderStats::sun_cascades_moved`.
    pub(super) sun_matrices: [Option<glam::Mat4>; SHADOW_CASCADES],
    /// Each shadow caster with an ID as last frame placed it, by its ID and
    /// mesh, and the frame it last moved (`None` not since it came): one
    /// that moves (a car, a door, a falling crate) counts as moving for
    /// `lamp_shadows::BENT_FOR` frames after (`lighting::Movers::lately`).
    pub(super) caster_places: CasterPlaces,
    /// Sets a part of a shadow map's layer back to the far depth
    /// (`gpu::create_shadow_clear_pipeline`).
    pub(super) shadow_clear_pipeline: wgpu::RenderPipeline,
    /// How many shadow casters the last frame planned, whose far cascades
    /// take turns when it's many (see `ScenePipeline::schedule_cascades`).
    pub(super) casters_planned: usize,
    /// Each sun cascade's GPU time when last measured drawn, in ms, and
    /// whether the two farthest cost enough together that they take turns
    /// whatever the caster count ([`FarCascadeCost`]).
    pub(super) far_cascades: FarCascadeCost,
    /// Which of a frame's views the draw under way is: a headset's frame
    /// is two (`ScenePipeline::draw_eyes`).
    pub(super) eye: EyeTurn,
    /// The lamps' shadow views (spot lights', then each point light's
    /// faces) the first eye's draw planned, for the second to know its
    /// own are the same ones.
    pub(super) eye_lamps: Vec<Mat4>,
    /// The automatic exposure the first eye's draw was shown at, which
    /// the second is shown at too: two eyes at two exposures is hard to
    /// look at.
    pub(super) eye_exposure: f32,
    /// The white balance it was shown at, likewise.
    pub(super) eye_balance: [f32; 3],
    /// The shade over the eye being drawn ([`crate::EyeShade`]) and
    /// where straight ahead is in its picture, from the middle.
    pub(super) eye_shade: Option<(crate::EyeShade, [f32; 2])>,
    /// A headset's screen UI on a panel in the world: its picture and
    /// pipeline, made the first time one is shown (`eye_panel.rs`).
    pub(super) eye_panel: Option<Box<super::eye_panel::PanelPass>>,
    /// The panel both eyes of the frame being drawn show, if any.
    pub(super) eye_panel_shown: Option<crate::EyePanel>,
    /// Solid items' outlines, whatever their surface shader: their back
    /// faces, pushed out along their normals (`vs_outline`). Every face is
    /// drawn and the front ones left out by the shader.
    pub(super) outline_pipeline: wgpu::RenderPipeline,
    /// Screen-space outlines (`edges.wgsl`), drawn over the solid scene
    /// and the sky, before see-through items.
    pub(super) edge_pipeline: wgpu::RenderPipeline,
    /// Whether the last draw list asked for screen-space outlines, which
    /// keep the prepass's targets alive.
    pub(super) edges: bool,
    /// Whether the last draw list had projected decals the graphics
    /// settings draw, which keep the prepass's targets alive too.
    pub(super) decals: bool,
    /// Whether the last draw list had sun rays the graphics settings draw,
    /// which read the prepass's depth.
    pub(super) sun_rays: bool,
    /// Whether the last draw list had GPU particles that collide, which
    /// land on the prepass's depth (roadmap R17.4b).
    pub(super) particle_collisions: bool,
    /// Sun rays' pass, made the first time they're drawn.
    pub(super) sun_rays_pass: Option<Box<sun_rays::SunRaysPass>>,
    /// Whether the last draw list asked for depth of field, which (while
    /// its setting allows it) keeps the prepass's targets and its own alive.
    pub(super) depth_of_field: bool,
    /// Whether the last draw list asked for motion blur, which (while its
    /// setting allows it) keeps the prepass's and the motion targets alive.
    pub(super) motion_blur: bool,
    /// Motion vectors', TAA's and motion blur's pipelines and buffers.
    pub(super) temporal: super::temporal::TemporalPasses,
    /// What those keep from one frame to the next.
    pub(super) history: super::temporal::History,
    /// Pipelines for materials' own surface shaders.
    pub(super) surface_shaders: surface_shaders::SurfaceShaders,
    /// Camera-facing pictures, such as particles.
    pub(super) sprites: sprites::SpritePass,
    pub(super) decal_pass: decals::DecalPass,
    pub(super) grid_pass: grid::GridPass,
    /// Whether this frame's list has a grid (uploaded to `grid_pass`).
    pub(super) grid_shown: bool,
    pub(super) post: PostPasses,
    /// The scene's targets, remade when the scene's size, the
    /// anti-aliasing or the ambient occlusion changes.
    pub(super) frame_targets: FrameTargets,
    /// The prepass and ambient occlusion pipelines.
    pub(super) occlusion: OcclusionPasses,
    /// An atmosphere's sky, worked out when the air or the sun moves.
    pub(super) atmosphere: atmosphere_sky::AtmosphereSky,
    /// The sky's environment maps, baked when the sky changes.
    pub(super) environment: environment::Environment,
    /// Reflection probes' baked reflections, each filtered once.
    pub(super) probes: probes::Probes,
    /// Light probe volumes' baked light, each uploaded once.
    pub(super) light_probes: light_probes::LightProbes,
    /// Traces light probes again each frame while real-time GI is on and
    /// there are probes; `None` otherwise.
    pub(super) realtime_gi: Option<Box<realtime_gi::RealtimeGi>>,
    /// The sun's and lamps' light in height fog, while volumetric fog is
    /// on and the world has some; `None` otherwise.
    pub(super) volumetric_fog: Option<Box<fog::VolumetricFog>>,
    /// The list's GPU particle emitters, while it has some and the device
    /// runs compute shaders; `None` otherwise.
    pub(super) gpu_particles: Option<Box<gpu_particles::GpuParticles>>,
    /// Grass layers, placed and drawn on the GPU (renderer/grass.rs): made
    /// once the list has a terrain or grass, then kept with its pipelines
    /// (its fields go once they're no longer drawn).
    pub(super) grass: Option<Box<grass::GrassPass>>,
    /// The grass pass being made in the background, from the first frame
    /// with a terrain in it.
    pub(super) grass_warming: Option<grass::Warming>,
    pub(super) water: water::WaterPass,
    /// The frame bindings with water's copy of the scene in ambient
    /// occlusion's place, while there's a copy.
    pub(super) water_frame_bind_group: Option<wgpu::BindGroup>,
    /// How far the wind has carried the clouds.
    pub(super) cloud_drift: clouds::CloudDrift,
    /// The sky's clouds traced at half size (`renderer/cloud_trace.rs`).
    pub(super) cloud_trace: cloud_trace::CloudTrace,
    /// The frame's bindings, for making them seen by compute shaders too.
    pub(super) frame_entries: Vec<wgpu::BindGroupLayoutEntry>,
    /// Whether the sky draws the sun's disc: false only while baking light
    /// probes.
    pub(super) sun_disc: bool,
    /// The sky's average light in the last frame drawn
    /// (`Environment::sky_band0`, roadmap R18.3).
    pub(super) sky_band0: Vec3,
    /// The world's ground's albedo over `Sky::ground_color`'s, eased
    /// toward the draw list's `Sky::world_ground` (channel by channel),
    /// and the list's time when it last was.
    pub(super) ground_ratio: Option<(Vec3, f32)>,
    /// A 1×1 white texture, bound in place of the ambient occlusion while
    /// it's off, and the sampler the scene pass reads occlusion with.
    pub(super) no_occlusion_view: wgpu::TextureView,
    pub(super) occlusion_sampler: wgpu::Sampler,
    pub(super) targets_alive: TargetsAlive,
    /// The size of what's drawn into (the window or texture), in pixels.
    pub(super) output_size: (u32, u32),
    pub(super) light_buffer: wgpu::Buffer,
    pub(super) tile_buffer: wgpu::Buffer,
    pub(super) ui_pipeline: wgpu::RenderPipeline,
    pub(super) ui_image_pipeline: wgpu::RenderPipeline,
    /// Draws turned text from [`TurnedText`]'s sheet, whose colours are
    /// premultiplied by their alpha.
    pub(super) ui_sheet_pipeline: wgpu::RenderPipeline,
    pub(super) ui_image_layout: wgpu::BindGroupLayout,
    pub(super) ui_sampler: wgpu::Sampler,
    /// One bind group per UI image texture. Dropped with the texture.
    pub(super) ui_image_groups: FxHashMap<u64, wgpu::BindGroup>,
    pub(super) ui_buffer: wgpu::Buffer,
    pub(super) ui_capacity: usize,
    pub(super) font_system: FontSystem,
    /// The paths of the project fonts loaded into `font_system`, and the
    /// built-in ones (`fonts::built_in_key`).
    pub(super) loaded_fonts: HashSet<String>,
    /// [`axcenity_platform::streamed::generation`] when the built-in fonts
    /// were last looked over: in a web page they arrive after the start.
    pub(super) streamed_generation: u64,
    /// The size each `TextScaled` text was fitted at, by everything that
    /// changes it, so it isn't worked out again every frame.
    pub(super) fitted_sizes: HashMap<String, f32>,
    pub(super) swash_cache: SwashCache,
    pub(super) text_viewport: TextViewport,
    pub(super) text_atlas: TextAtlas,
    /// One per UI layer with text (see `ui_pass::ui_layers`), made as
    /// they're first needed and kept.
    pub(super) text_renderers: Vec<GlyphTextRenderer>,
    /// Turned text, drawn upright into a sheet first.
    pub(super) turned_text: TurnedText,
    /// The format of what's drawn into, which the sheet shares.
    pub(super) color_format: wgpu::TextureFormat,
    pub(super) frame_buffer: wgpu::Buffer,
    /// The frame bindings with the shadow maps alive, the ambient
    /// occlusion and the prepass's depth, and the empty 1×1 stand-in for
    /// each one that isn't. Remade when any of them changes.
    pub(super) frame_bind_group: wgpu::BindGroup,
    /// The same, with the stand-in for the prepass's depth, for the
    /// prepass itself (which draws into that depth, so can't also read it).
    pub(super) prepass_frame_bind_group: wgpu::BindGroup,
    pub(super) frame_layout: wgpu::BindGroupLayout,
    /// A 1×1 depth array, bound in place of a shadow map that isn't alive.
    pub(super) empty_shadow_view: wgpu::TextureView,
    /// A 1×1 depth texture, bound in place of the prepass's depth while
    /// contact shadows are off.
    pub(super) no_prepass_depth_view: wgpu::TextureView,
    pub(super) shadow_sampler: wgpu::Sampler,
    pub(super) shadow_pipeline: wgpu::RenderPipeline,
    /// The shadow pipeline for cut-out casters, which reads their
    /// materials to leave their texture's holes out.
    pub(super) shadow_cut_out_pipeline: wgpu::RenderPipeline,
    /// Each shadow view's matrix, [`CASCADE_UNIFORM_STRIDE`] apart: the sun's
    /// cascades, then the shadow-casting spot lights', then the point
    /// lights' faces.
    pub(super) cascade_buffer: wgpu::Buffer,
    /// Gives the shadow pass one view's matrix (it can't also bind the
    /// shadow map it's drawing into).
    pub(super) shadow_bind_group: wgpu::BindGroup,
    /// What `shadow_bind_group` is made with, remade with the joints.
    pub(super) shadow_layout: wgpu::BindGroupLayout,
    /// Animated meshes' bindings, and the frame's joints.
    pub(super) skinning: skinning::Skinning,
    /// Made when shadows are first turned on, and freed when turned off or
    /// when the graphics settings change its size.
    pub(super) shadow_map: Option<ShadowMap<ShadowMapSize>>,
    /// One more strong reference than there are shadow maps alive.
    pub(super) shadow_maps_alive: Arc<()>,
    /// Made while a spot light casts shadows and the graphics settings
    /// allow it, and freed when none does.
    pub(super) spot_shadow_map: Option<ShadowMap<SpotShadowMapSize>>,
    pub(super) spot_shadow_maps_alive: Arc<()>,
    /// Made while a point light casts shadows and the graphics settings
    /// allow it, and freed when none does: six layers per light.
    pub(super) point_shadow_map: Option<ShadowMap<PointShadowMapSize>>,
    pub(super) point_shadow_maps_alive: Arc<()>,
    /// What the device can do, read once.
    pub(super) capabilities: Capabilities,
    /// The graphics settings last asked for, and what's used of them.
    pub(super) settings: GraphicsSettings,
    pub(super) graphics: EffectiveGraphics,
    /// Whether the world was wet enough at the last frame for wet
    /// weather's reflections ([`GraphicsSettings::wet_reflections`]):
    /// `graphics` is then the settings' [`EffectiveGraphics::when_wet`].
    pub(super) wet: bool,
    pub(super) meshes: Meshes,
    pub(super) instance_buffer: wgpu::Buffer,
    /// How many instances fit in `instance_buffer` before it must grow.
    pub(super) instance_capacity: usize,
    pub(super) material_layout: wgpu::BindGroupLayout,
    pub(super) sampler: MaterialSamplers,
    /// One white pixel, for maps an item doesn't have: it changes nothing.
    pub(super) white_texture: GpuTexture,
    /// For items with no textures, such as every built-in shape.
    pub(super) plain_material: GpuMaterial,
    /// Callers' meshes and textures, by key, and the materials using them.
    /// `textures` are sized by the texture quality.
    pub(super) custom_meshes: FxHashMap<u64, Cached<GpuMesh>>,
    pub(super) textures: FxHashMap<u64, Cached<GpuTexture>>,
    /// Textures that keep their full size whatever the texture quality: UI
    /// images, and terrain weights (which say where each layer is painted).
    pub(super) full_textures: FxHashMap<u64, Cached<GpuTexture>>,
    /// The keys of `textures` that are [`TextureSource::exact`]: sized as
    /// they are, and left out of the texture budget.
    pub(super) exact_textures: rustc_hash::FxHashSet<u64>,
    pub(super) materials: FxHashMap<MaterialKey, Cached<GpuMaterial>>,
    /// Terrain chunks' pipeline, layer textures and bindings.
    pub(super) terrain: terrain::TerrainPass,
    /// How many frames have been drawn, to tell what wasn't drawn lately.
    pub(super) frame: u64,
    /// Only on devices that can take timestamps (the editor asks for them,
    /// and the player where the GPU has them).
    pub(super) gpu_timer: Option<gpu_timer::GpuTimer>,
    /// Whether frames are timed while there's a timer: on unless a host
    /// turns it off (the player times only while someone is looking).
    pub(super) time_gpu: bool,
    /// Dynamic resolution's controller while it's on (PI-4).
    pub(super) steer: Option<ResolutionSteer>,
    /// Times each frame to its finished picture, while a benchmark asks
    /// (renderer/latency.rs).
    pub(super) latency: Option<latency::LatencyWatch>,
    /// The last frame's time on the calling thread, section by section.
    pub(super) cpu_times: [Duration; CpuSection::COUNT],
    /// Whether a frame waits for the one before the last to finish on the
    /// GPU (`TextureRenderer::set_one_frame_ahead`).
    pub(super) one_frame_ahead: bool,
    /// Whether a frame is recorded into several encoders that are encoded
    /// side by side (renderer/encoders.rs).
    pub(super) frame_in_parts: bool,
    /// Whether motion history is worked out on one of the renderer's
    /// threads while the ray traced scene is prepared on the frame's
    /// (`AXCENITY_MOTION_BESIDE_RAYS`, `parallel::beside`).
    pub(super) motion_beside_rays: bool,
    /// The last frame's submission, for the next frame to wait for.
    pub(super) last_frame: Option<wgpu::SubmissionIndex>,
    /// How long the last frame waited for an earlier one's GPU work.
    pub(super) gpu_wait: Duration,
    /// What the last frame drew.
    pub(super) counts: FrameCounts,
    /// While set, items are culled as if seen from this camera, not the
    /// draw list's (see [`TextureRenderer::freeze_culling`]).
    pub(super) frozen_view: Option<crate::Camera>,
    /// Each item's bounds and whether it was drawn, kept while
    /// `frozen_view` is set.
    pub(super) culling_bounds: Vec<CullingBounds>,
    /// Each item's level of detail, kept between frames.
    pub(super) lods: LodStates,
    /// The camera's draws of meshes' clusters (`virtual_geometry.rs`).
    pub(super) virtual_geometry: super::virtual_geometry::VirtualGeometry,
    /// What each group of items is, worked out once (renderer/clusters.rs).
    pub(super) clusters: clusters::Clusters,
    /// Hardware ray tracing's acceleration structures, while something
    /// traces rays (renderer/ray_tracing.rs).
    pub(super) ray_scene: Option<Box<super::ray_tracing::RayScene>>,
    /// The ray traced scene kept, with its meshes' BLASes, through frames
    /// that trace nothing while a ray traced effect is still on (so water,
    /// the sun or a light probe volume coming back builds none of them
    /// again), and freed once every effect is off.
    pub(super) parked_ray_scene: Option<Box<super::ray_tracing::RayScene>>,
    /// The posing pass (CO8): every animated item morphed and skinned once
    /// a frame into the posed corners every pass reads.
    pub(super) posing: super::posing::Posing,
    /// `posing.generation` when the bindings holding its buffers were made.
    pub(super) posing_generation: u64,
    /// Plants' packed data per corner, as the frame's vertex shaders read
    /// it (foliage W3b, `foliage.rs`), and its `generation` when the
    /// bindings holding it were made.
    pub(super) foliage: super::foliage::FoliageTable,
    pub(super) foliage_generation: u64,
    /// Ray traced sun shadows' pass and mask, while drawn
    /// (renderer/ray_shadows.rs), and the 4-byte mask bound without them.
    pub(super) ray_shadows: Option<Box<super::ray_shadows::RayShadows>>,
    pub(super) no_ray_shadows: wgpu::Buffer,
    /// Ray traced ambient occlusion's pass, while drawn
    /// (renderer/ray_ao.rs).
    pub(super) ray_ao: Option<Box<super::ray_ao::RayAmbientOcclusion>>,
    /// Ray traced GI's pass, while it's drawn (renderer/ray_gi.rs).
    pub(super) ray_gi: Option<Box<super::ray_gi::RayGlobalIllumination>>,
    /// Ray traced reflections' pass, while drawn (renderer/ray_reflections.rs),
    /// and the one blank entry bound in its place otherwise.
    pub(super) ray_reflections: Option<Box<super::ray_reflections::RayReflections>>,
    /// Screen-space reflections' pass, while drawn
    /// (renderer/screen_reflections.rs), its buffer bound in the frame's
    /// place 18 while ray traced reflections aren't drawn.
    pub(super) screen_reflections: Option<Box<super::screen_reflections::ScreenReflections>>,
    /// Last frame's camera (without TAA's jitter) while screen-space GI
    /// was gathered and last frame was drawn into the targets it reads.
    pub(super) screen_gi_previous: Option<glam::Mat4>,
    /// The camera's reflection probe (RP5), while it's drawn.
    pub(super) camera_probe: Option<Box<super::camera_probe::CameraProbe>>,
    pub(super) no_ray_reflections: wgpu::Buffer,
    /// Storage buffer for `DrawList::weather_field` (sky-visibility roof
    /// heights, manual interior/exterior paint overrides, and snow footprint
    /// depths), bound at frame binding 19. Starts as 1 blank cell and grows
    /// on demand. The snow's print map (`WeatherField::prints`) follows the
    /// field's cells in it, four of its cells to an entry.
    pub(super) weather_field: wgpu::Buffer,
    pub(super) weather_field_capacity: usize,
    /// The print map `weather_field` holds: its key and version and the
    /// entry it starts at, so only the rows that changed since are written.
    pub(super) weather_prints_uploaded: Option<(u64, u64, usize)>,
    /// The far field `weather_field` holds: its key, version and first entry.
    pub(super) weather_far_uploaded: Option<(u64, u64, usize)>,
    /// Which shelter from the wind (key and version) is in the weather
    /// field buffer, and from which entry.
    pub(super) wind_shelter_uploaded: Option<(u64, u64, usize)>,
    /// Which room light (`RoomLight::key`, `version`) is in the weather
    /// field's buffer, and from which entry.
    pub(super) room_light_uploaded: Option<(u64, u64, usize)>,
    /// How many bytes of print map have been written to `weather_field`
    /// since the renderer was made (tests read it).
    pub(super) weather_print_bytes: u64,
    /// The scene GI's rays walk in software, while they're traced so
    /// (renderer/ray_soft.rs).
    pub(super) soft_scene: Option<Box<super::ray_soft::SoftScene>>,
    /// The editor's debug view, while one is shown (renderer/debug_views.rs).
    #[cfg(feature = "debug-views")]
    pub(super) debug_views: Option<Box<super::debug_views::DebugViews>>,
    /// The Sketch view's paper and ink, kept while it's off.
    #[cfg(feature = "debug-views")]
    pub(super) sketch_style: crate::SketchStyle,
    /// Bytes of textures and of meshes on the GPU.
    pub(super) texture_bytes: GpuBytes,
    pub(super) mesh_bytes: GpuBytes,
    /// Whether meshes and color textures that stop being drawn stay while
    /// they fit their budgets, rather than leaving by the clock
    /// (renderer/undrawn.rs).
    pub(super) keep_undrawn: bool,
    /// Each surface texture's levels no view can read (`texture_need.rs`).
    pub(super) texture_needs: super::texture_need::TextureNeeds,
    /// Textures' left-out levels being read back from their files, and
    /// those read and not yet uploaded (`texture_budget.rs`).
    pub(super) level_reads: super::texture_budget::LevelReads,
    /// What each leaf cut-out's texture levels keep of its coverage
    /// (`cut_out_levels.rs`).
    pub(super) cut_out_levels: super::cut_out_levels::CutOutLevels,
    /// How many meshes and textures were freed to fit their budgets since
    /// the graphics settings last changed, for
    /// [`RenderStats::freed_for_budget`](super::RenderStats).
    pub(super) freed_for_budget: u64,
    /// While streaming: the thread that uploads what comes into range.
    pub(super) uploader: Option<super::uploads::Uploader>,
    /// Meshes the next frame uploads itself all the same
    /// (`Renderer::upload_at_once`).
    pub(super) at_once: rustc_hash::FxHashSet<u64>,
    /// Snow skirts made on a worker while frames are shown
    /// (`one_frame_ahead`; `snow_caps.rs`).
    pub(super) skirts: super::snow_caps::Skirts,
    /// When the last few seconds' frames started, oldest first, so what
    /// was drawn lately is kept for [`KEEP_UNDRAWN_SECONDS`] however fast
    /// frames come.
    pub(super) frame_clock: std::collections::VecDeque<(u64, web_time::Instant)>,
}

/// What a frame drew, for [`RenderStats`].
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FrameCounts {
    /// Indexed draws, the shadow passes' and prepass's included.
    pub(super) draw_calls: u32,
    /// The command buffers the frame was submitted as.
    pub(super) command_buffers: u32,
    /// Triangles those draws sent, and their meshes' corners, counting
    /// every instance.
    pub(super) triangles: u64,
    pub(super) vertices: u64,
    pub(super) items_submitted: u32,
    /// Instances drawn in the scene pass.
    pub(super) items_drawn: u32,
    /// Instanced draws in the scene pass.
    pub(super) batches: u32,
    /// See [`RenderStats`]'s fields of these names.
    pub(super) prepass_draws: u32,
    pub(super) motion_draws: u32,
    pub(super) depth_fill_draws: u32,
    pub(super) scattered_batches: u32,
    pub(super) scattered_items: u32,
    pub(super) depth_from_prepass: bool,
    pub(super) exposure: f32,
    pub(super) exposure_adapting: bool,
    /// Items outside the camera's view.
    pub(super) items_culled: u32,
    /// Casters drawn into shadow views, and those left out of a view they
    /// couldn't reach, counted once per view.
    pub(super) shadow_casters_drawn: u32,
    pub(super) shadow_casters_culled: u32,
    pub(super) sprites_culled: u32,
    pub(super) decals_drawn: u32,
    pub(super) decals_left_out: u32,
    /// Items in view with levels of detail, by level.
    pub(super) lod_items: [u32; crate::LOD_LEVELS],
    /// Casters and triangles drawn into each sun cascade (0 for one kept
    /// from an earlier frame).
    pub(super) cascade_casters: [u32; SHADOW_CASCADES],
    pub(super) cascade_triangles: [u64; SHADOW_CASCADES],
    /// Draw calls into each sun cascade (0 for one kept).
    pub(super) cascade_draws: [u32; SHADOW_CASCADES],
    /// Draw calls into lamps' shadow views, and how many of those views
    /// were kept from an earlier frame (renderer/lamp_shadows.rs).
    pub(super) lamp_shadow_draws: u32,
    pub(super) lamp_views_kept: u32,
    pub(super) sun_cascades_kept: u32,
    pub(super) sun_cascades_in_part: u32,
    pub(super) sun_cascades_too_wide: u32,
    pub(super) sun_cascades_moved: u32,
    pub(super) sun_moving_percent: [u32; SHADOW_CASCADES],
}

/// Turned UI text: glyphon only draws text upright, so each turned text is
/// drawn upright into its own place on a sheet, which is then drawn as a
/// turned picture where the text goes.
pub(super) struct TurnedText {
    pub(super) renderer: GlyphTextRenderer,
    pub(super) viewport: TextViewport,
    /// The sheet, its view's bind group, and its size. Made when first
    /// needed and grown, never shrunk.
    pub(super) sheet: Option<(wgpu::Texture, wgpu::BindGroup, (u32, u32))>,
}
