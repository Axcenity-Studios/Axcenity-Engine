// Lighting shared by every scene shader: the frame's bindings (group 0),
// the sun and its shadows, point and spot lights, and the sky that lights
// and reflects. Compiled after `sky.wgsl`, `fog.wgsl` and `clouds.wgsl`. `shader.wgsl` (parts and models)
// and `terrain.wgsl` are each compiled after this file, and both light
// their surfaces with `light_surface`.
// Colors here are linear light, and can be brighter than 1 (stage 5 maps them down).

// Phones' drivers can't compile the whole of this lighting (a Pixel 10 Pro
// XL's PowerVR driver lost its device on it, 2026-12-22), so in a phone's
// build `renderer::gpu::for_this_device` cuts the code from a comment
// line `PHONE INSTEAD: <statement>` to the next `PHONE END` out of the
// text, with the statement in its place: parallax (`shader.wgsl`,
// `terrain.wgsl`) and the weather lying on surfaces. Branching on a
// constant isn't enough: the driver still compiles what's behind it.

struct Frame {
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    // Normalized direction toward the sun.
    sun_direction: vec4<f32>,
    // Sun color times intensity.
    sun_radiance: vec4<f32>,
    // Ambient color times intensity.
    ambient: vec4<f32>,
    // Turns world space to the sun's view of each shadow cascade (one layer
    // of the shadow map each, nearest the camera first).
    cascades: array<mat4x4<f32>, 4>,
    // The world size of one shadow map texel in each cascade.
    cascade_texels: vec4<f32>,
    // How many units a cascade's depth range (0 to 1) covers.
    cascade_depths: vec4<f32>,
    // x: 1 if shadows are on, y: how wide the sun looks (penumbra width per
    // unit between caster and receiver), z: how many cascades, w: how far
    // from the camera shadows reach.
    shadow: vec4<f32>,
    // Turns clip space back to world space, to find the sky's direction.
    inv_view_proj: mat4x4<f32>,
    // The sky's colors. The top color's w is the environment intensity.
    sky_top: vec4<f32>,
    sky_horizon: vec4<f32>,
    sky_ground: vec4<f32>,
    // x: how many lights there are, y: the size of a light tile in pixels,
    // z: how many tiles across, w: how many tiles in all.
    lights: vec4<u32>,
    // Turns world space to each shadow-casting spot light's view, by its
    // layer of `spot_shadow_map`.
    spot_shadows: array<mat4x4<f32>, 8>,
    // Turns world space to the camera's view space.
    view: mat4x4<f32>,
    // x: how strongly screen-space ambient occlusion darkens ambient light
    // (0 while it's off), y: 1 to shade with its bent normal and coloured
    // bounce, 0.75 the bent normal only, 0 neither, zw: 1 over the scene's
    // width and height in pixels.
    ambient_occlusion: vec4<f32>,
    // x: 1 when the environment maps light and are reflected (otherwise
    // the gradient is worked out per pixel), y: the reflection cubemap's
    // last mip level (the roughest), z: 1 when the sky is `sky_image`,
    // w: the sky image's width in pixels.
    environment: vec4<f32>,
    // The sky's diffuse light while the environment maps are on: spherical
    // harmonics (rgb each), already blurred over the hemisphere and divided
    // by pi, so `sky_irradiance` gives what a white matte surface returns.
    sky_light: array<vec4<f32>, 9>,
    // x: how many of `probes` are drawn, y: 1 while water reflects the
    // screen, z: 1 while it sees through its copy of the scene (water.wgsl),
    // w: the level the copy keeps its distances from, as f32 bits.
    reflection_probes: vec4<u32>,
    // The reflection probes drawn, smallest box first.
    probes: array<Probe, MAX_PROBES>,
    // Turns world space to each face of each shadow-casting point light's
    // view, six per light (+X, -X, +Y, -Y, +Z, -Z), by its layer of
    // `point_shadow_map`.
    point_shadows: array<mat4x4<f32>, 24>,
    // x: 1 while contact shadows are drawn, y: how far toward a light they
    // look in units, z: how thick what's on screen is taken to be at the
    // surface, w: 1 for steps packed near the surface and a thickness that
    // grows along the search (0: even steps, one thickness).
    contact: vec4<f32>,
    // x: how many of `volumes` are drawn, y: 1 to leave the sun's disc out
    // of the sky (while baking light probes: the sun lights surfaces
    // directly, so a disc seen by a probe would count it twice), z: where
    // the probes' visibility starts in `light_probes` (0: none kept;
    // `probe_visibility`).
    light_probes: vec4<u32>,
    // The light probe volumes drawn, smallest box first.
    volumes: array<Volume, MAX_VOLUMES>,
    // x: seconds (`DrawList::time`), for surface shaders that move. yzw:
    // the wind in units a second (`DrawList::wind`), for swaying plants.
    clock: vec4<f32>,
    // x: how bright the stars are (0 by day), y: 1 when the sky image is an
    // atmosphere's, so the sun or moon and the stars are drawn over it, z:
    // how much of its light a creator's sky image gives (dimmer at night;
    // 1 otherwise), also scaling the environment maps made from it.
    night: vec4<f32>,
    // What fades into the distance (fog.wgsl).
    fog: Fog,
    // The layer of cloud in the sky (clouds.wgsl).
    clouds: Clouds,
    // x: how wet surfaces are, y: how much snow covers them, each from 0
    // to 1, z: snow layer thickness in units, w: 1 while `weather_field` is
    // populated for this frame (`weathered`).
    weather: vec4<f32>,
    // xy: world X and Z of `weather_field` cell (0, 0), z: cell size in units,
    // w: grid side length in cells.
    weather_bounds: vec4<f32>,
    // x: how hard rain falls now, y: how hard snow falls now, each from 0
    // to 1 (`rain_dimples`, `snow_surface`), z: how many of `weather_boxes`
    // are drawn, w: how far the snow's prints have filled in (`weather_print`).
    precipitation: vec4<f32>,
    // x: 1 while ray traced sun shadows are drawn, y: the scene's width in
    // pixels, z: how far they reach in units (`ray_traced_sun`), w: where
    // the lamps' half of `ray_shadow_mask` starts, or 0 while lamps aren't
    // traced (`ray_traced_lamp`).
    ray_shadows: vec4<f32>,
    // Ray traced reflections (RL4, `traced_reflected`): x the roughness
    // from which they aren't traced (0 while off), y how many scene pixels
    // a traced one stands for each way, z the traced width in pixels, w
    // unused.
    ray_reflections: vec4<f32>,
    // x: which of 64 frames this is while TAA is on, 0 otherwise
    // (`shading_noise`); y: 1 while TAA is on (hair cards' hashed alpha,
    // hair.wgsl); z: the surface textures' mip bias while the scene is
    // upscaled (shader.wgsl's `mip_bias`), 0 otherwise; w: how often
    // lightning flashes (`lightning`).
    noise: vec4<f32>,
    // How the sun's light comes through a leaf (realism pass RP8,
    // `through_thin`): x the share of it scattered forward, the rest spread
    // evenly; y how far forward (Henyey-Greenstein's g); z how far round
    // onto the leaf's sunny side it still comes through (wrap); w the
    // forward lobe's scale, so that it passes as much light as the even
    // spread (worked out from y on the CPU, `leaf_light`).
    leaves: vec4<f32>,
    // The time of year (`DrawList::season`), each 0 to 1: x how far a
    // deciduous tree's leaves have turned, y the share of its leaf clusters
    // fallen, z how dry low plants are, w how fresh leaves are
    // (shader.wgsl's `seasoned_leaf` and `fallen_leaf`). All 0 changes
    // nothing.
    season: vec4<f32>,
    // The boxes that set the weather inside them by hand (WeatherVolumes),
    // in the order they apply (`weather_sample`).
    weather_boxes: array<WeatherBox, MAX_WEATHER_BOXES>,
    // The snow's print map, kept in `weather_field` after the field's cells:
    // xy: world X and Z of its cell (0, 0), z: its cells to a unit (0 while
    // there is none), w: its side in cells (`weather_print`).
    weather_prints: vec4<f32>,
    // The far weather field, kept in `weather_field` after the print map
    // (or after the field's cells without one): xy: world X and Z of its
    // cell (0, 0), z: units a cell (0 while there is none), w: its side in
    // cells (`weather_far_sample`).
    weather_far: vec4<f32>,
    // Screen-space GI (ssao.wgsl's `fs_occlusion_gi`, `screen_bounce`): x
    // how much of its bounce is added, 0 while it isn't gathered; y how
    // strong the sun's bounce under plants' crowns is (`canopy_bounce`, 0:
    // none).
    screen_gi: vec4<f32>,
    // What a Climate sets: x the share of the snow's thickness lying in
    // the open, y under a whole canopy (`weather_open_shares`), z how
    // thickly fallen leaves lie and w the share of them still bright
    // (`leaf_litter`).
    climate: vec4<f32>,
    // Shelter from the wind, kept in `weather_field` after the far field
    // over the near field's cells, two to an entry: x its first entry, y 1
    // while there is one (`wind_open`).
    wind_shelter: vec4<f32>,
    // x: how many of `water_ripples` are drawn.
    water_ripple_count: vec4<f32>,
    // Rings spreading on water, two entries each: xyz where it started, w
    // its age in seconds; then x its first crest's height, y its size
    // (water.wgsl's `water_ripples`).
    water_ripples: array<vec4<f32>, 96>,
    // x: how many of `water_wakes` are drawn.
    water_wake_count: vec4<f32>,
    // Boats' wakes, four entries each: xy its bow's x z, zw its heading;
    // its length, beam, speed and churn; the box round its trail (min x z,
    // max x z); x its first entry in `water_wake_points`, y how many
    // (water.wgsl's `water_wakes`).
    water_wakes: array<vec4<f32>, 16>,
    // Its trail's points: xy where the bow was, z how many seconds ago,
    // w how fast it went then.
    water_wake_points: array<vec4<f32>, 128>,
    // The section cutting the scene open (`DrawList::section`): x how many
    // of `section_planes` there are (0: none), then unused.
    section: vec4<f32>,
    // Each keeps the points where dot(xyz, point) <= w (`sectioned_out`).
    section_planes: array<vec4<f32>, 6>,
    // x: how many of `plant_touches` there are (`plant_touch_at`).
    plant_touch: vec4<f32>,
    // The box round all of them: its least corner, then its greatest.
    plant_touch_bounds: array<vec4<f32>, 2>,
    // What pushes plants aside, two entries each: xy where its line along
    // the ground starts and zw where it ends (world X and Z), then its
    // bottom, top, radius and strength (below 0 along a trail).
    plant_touches: array<vec4<f32>, 64>,
    // rgb: the light the ground round the camera bounces up beyond what
    // `sky_light`'s harmonics hold of the sky's fixed ground
    // (`Sky::world_ground`, `sky_diffuse`).
    ground_bounce: vec4<f32>,
    // The light bounced round the rooms round the camera, kept in
    // `weather_field` after the shelter from the wind: x its first entry
    // (0 while there is none), y its side in cells, zw world X and Z of
    // its cell (0, 0) (`room_bounce`).
    room_light: vec4<f32>,
    // x: where the rooms lamps' light stays in start in `weather_field`
    // (`lamp_in_room`).
    lamp_rooms: vec4<f32>,
}

// The most things pushing plants aside drawn at once (`Frame::plant_touches`
// holds two entries each). Must match `MAX_PLANT_TOUCHES` in draw_list.rs.
const MAX_PLANT_TOUCHES: u32 = 32u;

// The most rings on water drawn at once (`Frame::water_ripples` holds two
// entries each). Must match `MAX_WATER_RIPPLES` in draw_list.rs.
const MAX_WATER_RIPPLES: u32 = 48u;
// Must match `MAX_WATER_WAKES` and `MAX_WATER_WAKE_POINTS` in draw_list.rs.
const MAX_WATER_WAKES: u32 = 4u;
const MAX_WATER_WAKE_POINTS: u32 = 128u;

// The most weather boxes drawn at once. Must match `MAX_WEATHER_BOXES` in
// draw_list.rs.
const MAX_WEATHER_BOXES: u32 = 8u;

// A box that sets the weather inside it. Must match `WeatherBoxRaw` in
// renderer/types.rs.
struct WeatherBox {
    // The rows of the world to the box's own space (units, its middle at 0).
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
    // xyz: half its size, w: the units over which it fades across its faces.
    extent: vec4<f32>,
    // x: the share of the world's wetness inside it, y: of its snow, each
    // from 0 to 2.
    values: vec4<f32>,
}

// The most light probe volumes drawn at once. Must match `MAX_VOLUMES` in
// renderer/light_probes.rs.
const MAX_VOLUMES: u32 = 8u;

// A box of the world lit by its grid of baked light probes in place of the
// sky's diffuse light. Must match `VolumeRaw` in renderer/light_probes.rs.
struct Volume {
    // Turns world space to the box's own, one row each (as `Probe.to_box`).
    to_box: array<vec4<f32>, 3>,
    // xyz: half the box's size, w: how far inside its faces it fades in.
    extent: vec4<f32>,
    // xyz: how many probes stand along the box's own axes, each in the
    // middle of its cell, w: its first probe in `light_probes`.
    grid: vec4<u32>,
    // xyz: how much of its probes' sky light to add, per channel (the sky
    // drawn now over the one it was baked with, minus one), w: 1 to add it
    // (roadmap R18.3).
    sky: vec4<f32>,
    // x: where its first probe's sky light is in `light_probes`.
    sky_first: vec4<u32>,
}

// The most reflection probes drawn at once. Must match `MAX_PROBES` in
// renderer/probes.rs.
const MAX_PROBES: u32 = 8u;

// A box of the world that reflects its bake in place of the sky. Must
// match `ProbeRaw` in renderer/probes.rs.
struct Probe {
    // Turns world space to the box's own (its middle at 0, its sides along
    // the axes), one row each. Each row's xyz is also one of the box's axes
    // in world space.
    to_box: array<vec4<f32>, 3>,
    // xyz: half the box's size, w: how far inside its faces it fades in.
    extent: vec4<f32>,
    // x: its layer of `probe_maps`, y: 1 for the camera's own probe
    // (renderer/camera_probe.rs), whose reflection is evened out by the
    // light around the surface (`reflected_open`).
    layer: vec4<u32>,
}

// A point, spot or rect light. Must match `LightRaw` in renderer.rs.
struct Light {
    // xyz: position, w: range.
    position_range: vec4<f32>,
    // rgb: color times brightness, w: cosine of the cone's edge, or -2 for
    // a point light, -3 for a rect light.
    radiance_cone: vec4<f32>,
    // xyz: the direction a spot light points (a rect light faces), w:
    // cosine where its edge starts to fade.
    direction_inner: vec4<f32>,
    // x: a spot light's layer of `spot_shadow_map`, or a point light's place
    // in `point_shadow_map` (its six layers start at six times it), or -1
    // if it casts no shadows, y: the width of one shadow texel per unit
    // from the light, z: 0 if it casts no shadows at all, otherwise 1 plus
    // how far from it ray traced shadows start, w: which surfaces show its
    // highlight (`Highlights` in draw_list.rs): 0 every one, 1 not
    // mirror-like ones (`lamp_off_mirrors`), 2 only those
    // (`lamp_mirrors_only`).
    shadow: vec4<f32>,
    // A rect light's right, as long as half its width, and w: half its
    // height.
    rect: vec4<f32>,
    // x: where the room its light stays in starts among the lamps' rooms
    // in `weather_field` (`lamp_in_room`), -1 for none.
    room: vec4<f32>,
}

// The most lights one cluster lists. Must match `LIGHTS_PER_TILE` in
// renderer/types.rs.
const LIGHTS_PER_TILE: u32 = 64u;
// How many slices of distance from the camera each screen tile's lights are
// sorted into, and how far the first reaches; each after it reaches √2
// times as far. Must match `LIGHT_SLICES` and `LIGHT_SLICE_NEAR` in
// renderer/types.rs and ray_shadows.wgsl.
const LIGHT_SLICES: u32 = 24u;
const LIGHT_SLICE_NEAR: f32 = 2.0;

@group(0) @binding(0) var<uniform> frame: Frame;

// Whether the section (`frame.section`) cuts `point` away: it's past one
// of its planes. False with no section.
fn sectioned_out(point: vec3<f32>) -> bool {
    let count = u32(frame.section.x);
    for (var i = 0u; i < count; i = i + 1u) {
        let plane = frame.section_planes[i];
        if dot(plane.xyz, point) > plane.w {
            return true;
        }
    }
    return false;
}

// Box `i` of the frame's dust, for fog.wgsl: read straight from the uniform,
// so only that box is loaded (see the note at the top of fog.wgsl).
fn fog_dust(i: u32) -> DustBox {
    return frame.fog.dust[i];
}
// The distance haze's light toward eighth `i` of the way round, read from
// the uniform, not from a copy of `Fog` (see `fog_dust`).
fn fog_air(i: u32) -> vec3<f32> {
    return frame.fog.air[i].rgb;
}
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(0) @binding(3) var<storage, read> lights: array<Light>;
// The lights' clusters: for each of the `LIGHT_SLICES` (nearest first) and
// each screen tile (`frame.lights.w` of them), where its list starts here (above 8 bits) and how many
// lights it lists (the low 8 bits); then the lists, indexes in `lights`.
@group(0) @binding(4) var<storage, read> tile_lights: array<u32>;
// One layer per shadow-casting spot light: its depth as the light sees it.
// (Binding 5 is the shadow pass's own, in shader.wgsl.)
@group(0) @binding(6) var spot_shadow_map: texture_depth_2d_array;
// Screen-space ambient occlusion at half the scene's size (ssao.wgsl): 1
// in the open, toward 0 in corners. White while it's off. Layer 1 holds
// screen-space GI's bounce while `frame.screen_gi.x` isn't 0.
@group(0) @binding(7) var screen_occlusion_map: texture_2d_array<f32>;
@group(0) @binding(8) var screen_occlusion_sampler: sampler;
// (Binding 9 is the frame's joints, in shader.wgsl.)
// The sky as surfaces reflect it, blurrier at each mip level: level
// `roughness * frame.environment.y` for a surface of that roughness.
// A blank 1×1 cube while the environment maps are off.
@group(0) @binding(10) var environment_map: texture_cube<f32>;
@group(0) @binding(11) var environment_sampler: sampler;
// The sky image (see `equirect_uv`), or a blank 1×1 texture without one.
@group(0) @binding(12) var sky_image: texture_2d<f32>;
// Each reflection probe's bake, blurred like `environment_map`, one cube
// per probe (its `layer`). A blank 1×1 cube while none are drawn.
@group(0) @binding(13) var probe_maps: texture_cube_array<f32>;
// Six layers per shadow-casting point light, one for each way along each
// axis: its depth as the light sees it that way.
@group(0) @binding(14) var point_shadow_map: texture_depth_2d_array;
// The prepass's depth (solid items only), for contact shadows. A 1×1
// stand-in while they're off.
@group(0) @binding(15) var prepass_depth: texture_depth_2d;
// Every light probe of the volumes drawn, four entries each: its light as
// spherical harmonics (constant, then along y, z and x; rgb), blurred over
// the hemisphere and divided by pi, like `Frame.sky_light`. Probes run x
// first, then y, then z. One blank probe while there are none.
@group(0) @binding(16) var<storage, read> light_probes: array<vec4<f32>>;
// Ray traced sun shadows (ray_shadows.wgsl), a u32 per scene pixel: the
// surface's distance from the camera in the top 24 bits, how much sunlight
// reaches it in the low 8. One blank entry while they're off. Then, from
// `frame.ray_shadows.w` while lamps are traced, a u32 per pixel for its
// lamps: 4 bits each (0 in shadow, 15 lit), in the order its tile lists
// the lamps that cast shadows, at most `TRACED_LAMPS`.
@group(0) @binding(17) var<storage, read> ray_shadow_mask: array<u32>;
// Ray traced reflections (ray_reflections.wgsl), two u32s a traced pixel:
// rg, then b and how much it counts, as half floats. One blank entry while
// they're off.
@group(0) @binding(18) var<storage, read> ray_reflections: array<vec2<u32>>;
// World-space 2D weather field around the camera: per cell (z * size + x),
// x = highest sky-occluding roof Y (-1e9 if open sky), y = manual surface
// mask (-1 interior, 0 auto, +1 exterior), z = snow footprint depth (0..1,
// the average over the cell), w = how high the snow banks there. After the
// field's cells, while `frame.weather_prints.z` isn't 0, the snow's print
// map: four of its cells to an entry, row by row (`print_cell`).
@group(0) @binding(19) var<storage, read> weather_field: array<vec4<f32>>;

// The most lamps a pixel has ray traced shadows for. Must match
// `TRACED_LAMPS` in ray_shadows.wgsl.
const TRACED_LAMPS: u32 = 8u;

// Points spread evenly over a disc of radius 1 (a Poisson disc), for
// sampling the shadow map around a point. `private` so it can be indexed
// in a loop.
var<private> POISSON: array<vec2<f32>, 16> = array<vec2<f32>, 16>(
    vec2<f32>(-0.94201624, -0.39906216), vec2<f32>(0.94558609, -0.76890725),
    vec2<f32>(-0.09418410, -0.92938870), vec2<f32>(0.34495938, 0.29387760),
    vec2<f32>(-0.91588581, 0.45771432), vec2<f32>(-0.81544232, -0.87912464),
    vec2<f32>(-0.38277543, 0.27676845), vec2<f32>(0.97484398, 0.75648379),
    vec2<f32>(0.44323325, -0.97511554), vec2<f32>(0.53742981, -0.47373420),
    vec2<f32>(-0.26496911, -0.41893023), vec2<f32>(0.79197514, 0.19090188),
    vec2<f32>(-0.24188840, 0.99706507), vec2<f32>(-0.81409955, 0.91437590),
    vec2<f32>(0.19984126, 0.78641367), vec2<f32>(0.14383161, -0.14100790),
);
// The widest a shadow's soft edge is blurred, in shadow map texels.
const MAX_FILTER_TEXELS: f32 = 32.0;
// How far from a receiver blockers are looked for, in units.
const BLOCKER_SEARCH_STUDS: f32 = 30.0;

// A number from 0 to 1 that changes from pixel to pixel without a visible
// pattern (interleaved gradient noise). It turns the sample pattern per
// pixel, so blurred edges show fine grain instead of banding.
fn pixel_noise(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

// `pixel_noise` for the shadow filters and contact shadows, moved on each
// frame while TAA is on (`frame.noise.x`), so TAA averages their
// per-pixel turn into a smooth edge instead of keeping one fixed pattern,
// which shows as stipple and diagonal hatching. 5.588238 is Jimenez's
// step for interleaved gradient noise over frames.
//
// Without TAA (`frame.noise.y` 0: MSAA, FXAA or none, as a VR headset
// draws) nothing averages it, and a fixed per-pixel pattern is what
// shows: the soft edge of a shadow and the contact shadows under a hand
// or along a hem came out as bright and dark single pixels on skin
// (Paul's Quest run, 2026-12-23: "the hand shadow looks pixelated").
// So every pixel takes the same turn and step instead, which leaves the
// filters' own smooth falloff.
fn shading_noise(pixel: vec2<f32>) -> f32 {
    if frame.noise.y < 0.5 {
        return SHADING_NOISE_EVEN;
    }
    return pixel_noise(pixel + 5.588238 * frame.noise.x);
}

// `shading_noise` without TAA: the middle of its range, so contact
// shadows step half way into each of their steps.
const SHADING_NOISE_EVEN: f32 = 0.5;

// Sunlight reaching `world_position` as seen by cascade `index`: x is 1 in
// the open and 0 in shadow, y how far toward the cascade's edge the point
// is (0 inside, rising to 1 at the edge), or -1 if the cascade doesn't
// cover the point.
//
// Soft shadows the way real ones are (percentage-closer soft shadows):
// first the map is searched for what blocks the sun, and the further the
// blocker is from the surface, the wider the blur. So a shadow is crisp
// where a part touches the ground and softens further away.
fn cascade_visibility(
    index: u32,
    world_position: vec3<f32>,
    normal: vec3<f32>,
    rotation: mat2x2<f32>,
    slope: f32,
) -> vec2<f32> {
    let texel = frame.cascade_texels[index];
    // Pushed off the surface so it doesn't shadow itself.
    let shifted = world_position + normal * (texel * 1.5);
    let light = frame.cascades[index] * vec4<f32>(shifted, 1.0);
    let uv = vec2<f32>(light.x * 0.5 + 0.5, 0.5 - light.y * 0.5);
    let receiver = light.z;
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || receiver > 1.0 || receiver < 0.0 {
        return vec2<f32>(1.0, -1.0);
    }
    let edge = smoothstep(0.8, 1.0, max(abs(light.x), abs(light.y)));
    let size = f32(textureDimensions(shadow_map).x);
    let depth_range = frame.cascade_depths[index];
    let sun_size = frame.shadow.y;
    let layer = i32(index);
    // One texel of depth, as the map stores it.
    let texel_depth = texel / depth_range;
    // PHONE INSTEAD: return vec2<f32>(phone_sun_visibility(uv, size, layer, receiver - texel_depth * (1.0 + 0.75 * slope), rotation), edge);

    // Without TAA (`frame.noise.y` 0: MSAA, FXAA or none, as Character
    // Studio's preview, thumbnails and a VR headset draw) the samples'
    // turn stands still (`shading_noise`), and 16 samples standing still
    // drew a wide soft edge as 16 faint copies of the caster's outline,
    // with a sawtooth beside it where the blocker search's samples crossed
    // the caster's texels one by one (Paul, 2026-12-23: "shadows are
    // looking strange", beside a character's legs). So there the search
    // takes how much of each sample is blocked, filtered between four
    // texels, rather than whether its nearest texel is, and the shadow
    // fades in as that grows; and the edge is averaged over
    // `STILL_FILTER_SAMPLES` samples on a spiral, so the copies, a third as
    // strong, run together. With TAA nothing changes.
    let still = frame.noise.y < 0.5;

    // 1. Blockers: how far, on average, the things shading this point are.
    let search = clamp(sun_size * BLOCKER_SEARCH_STUDS / texel, 1.0, MAX_FILTER_TEXELS);
    let search_bias = texel_depth * (1.0 + slope);
    let last = i32(size) - 1;
    // How many samples are blocked (with TAA, each 0 or 1), and the
    // blockers' depths summed by how much they count.
    var blockers = 0.0;
    var blocker_depth = 0.0;
    var depth_weight = 0.0;
    for (var k = 0; k < 16; k++) {
        let offset = rotation * POISSON[k] * search;
        let coord = clamp(vec2<i32>(uv * size + offset), vec2<i32>(0), vec2<i32>(last));
        let depth = textureLoad(shadow_map, coord, layer, 0);
        let nearest = select(0.0, 1.0, depth < receiver - search_bias);
        var blocked = nearest;
        if still {
            blocked = 1.0 - textureSampleCompareLevel(shadow_map, shadow_sampler,
                uv + offset / size, layer, receiver - search_bias);
        }
        blockers += blocked;
        blocker_depth += depth * nearest * blocked;
        depth_weight += nearest * blocked;
    }
    if blockers <= 0.0 {
        return vec2<f32>(1.0, edge);
    }
    // Blocked only between texels: as near as the bias allows.
    blocker_depth = select(receiver - search_bias, blocker_depth / depth_weight, depth_weight > 0.0);

    // 2. The soft edge's width, from how far light travels past the blocker.
    let penumbra = (receiver - blocker_depth) * depth_range * sun_size;
    let radius = clamp(penumbra / texel, select(1.0, STILL_FILTER_MIN_TEXELS, still),
        MAX_FILTER_TEXELS);

    // 3. Averages comparisons over that width. Each comparison is itself
    // filtered between four texels, so even radius 1 has smooth edges.
    // Without TAA, on a spiral: each sample a golden angle round from the
    // last (a turn of `golden`), at radius sqrt of its share.
    let bias = texel_depth * (1.0 + 0.5 * radius * slope);
    let count = select(16u, STILL_FILTER_SAMPLES, still);
    let golden = mat2x2<f32>(GOLDEN_COS, GOLDEN_SIN, -GOLDEN_SIN, GOLDEN_COS);
    var way = vec2<f32>(1.0, 0.0);
    var lit = 0.0;
    for (var k = 0u; k < count; k++) {
        var disc = rotation * POISSON[k & 15u];
        if still {
            disc = way * sqrt((f32(k) + 0.5) / f32(count));
            way = golden * way;
        }
        lit += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + disc * (radius / size),
            layer, receiver - bias);
    }
    lit /= f32(count);
    if still {
        lit = mix(1.0, lit, smoothstep(0.0, 1.0, blockers));
    }
    return vec2<f32>(lit, edge);
    // PHONE END
}

// A phone's soft shadow edge (`cascade_visibility`'s phone cut): four
// comparisons `PHONE_SHADOW_TEXELS` round the point, each filtered between
// four texels by the comparison sampler and turned per pixel by
// `rotation`, in place of the blocker search and the 32 to 64 comparisons
// that follow it. Shadows don't soften with distance from their caster
// there. On a software GPU the full filter was a third of a lit pixel's
// cost without TAA (2026-12-25), and phones paid it on every pixel.
const PHONE_SHADOW_TEXELS: f32 = 1.5;
fn phone_sun_visibility(uv: vec2<f32>, size: f32, layer: i32, compare: f32,
    rotation: mat2x2<f32>) -> f32 {
    var lit = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let disc = rotation * POISSON[k * 4u] * PHONE_SHADOW_TEXELS;
        lit += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + disc / size, layer,
            compare);
    }
    return lit * 0.25;
}

// How many samples a soft sun shadow's edge is averaged over without TAA
// (`cascade_visibility`).
const STILL_FILTER_SAMPLES: u32 = 48u;
// The narrowest a sun shadow's soft edge is averaged over without TAA, in
// shadow map texels. Where a caster is close to what it shades (a rail's
// cap over the rail below, a sill, a foot) the edge is sharper than a
// texel, and filtered over one texel each texel of the caster's outline
// showed as a scallop when the camera came within a few units: at Medium,
// whose nearest texel is about 3 cm, a saw-tooth along a railing's cap
// (railings thread, 2026-12-25). With TAA the samples turn from frame to
// frame and smooth it out.
const STILL_FILTER_MIN_TEXELS: f32 = 2.0;
// The golden angle's cosine and sine: samples turned by it one after
// another, at radius sqrt of their share, cover a disc evenly for any
// count of them (a Vogel spiral).
const GOLDEN_COS: f32 = -0.73736888;
const GOLDEN_SIN: f32 = 0.67549029;

// Ray traced sunlight at `pixel` (`frame.ray_shadows`), if the mask was
// traced from this very surface: from 0 in shadow to 1 in the open, or -1
// where it has nothing for it (see-through surfaces, the edge of something
// in front, past the reach, or while ray traced shadows are off).
fn ray_traced_sun(world_position: vec3<f32>, pixel: vec2<f32>) -> f32 {
    if !(ray_traced_distance(world_position, pixel) > 0.0) {
        return -1.0;
    }
    return f32(ray_shadow_mask[ray_traced_at(pixel)] & 255u) / 255.0;
}

// Where `pixel` is in the ray traced shadows' mask.
fn ray_traced_at(pixel: vec2<f32>) -> u32 {
    let at = vec2<u32>(pixel);
    return at.y * u32(frame.ray_shadows.y) + at.x;
}

// How far from the camera the ray traced shadows have `pixel`'s surface,
// or -1 where they have nothing for `world_position` there: they're off,
// or their surface isn't this one (it's in front, behind, or the sky).
fn ray_traced_distance(world_position: vec3<f32>, pixel: vec2<f32>) -> f32 {
    if frame.ray_shadows.x == 0.0 {
        return -1.0;
    }
    let index = ray_traced_at(pixel);
    if index >= arrayLength(&ray_shadow_mask) {
        return -1.0;
    }
    let traced = bitcast<f32>(ray_shadow_mask[index] & 0xFFFFFF00u);
    let here = distance(frame.camera_position.xyz, world_position);
    if !(traced > 0.0) || abs(traced - here) > 0.02 * here + 0.05 {
        return -1.0;
    }
    return traced;
}

// How much of the lamp in `slot` (of the pixel's lamps that cast shadows,
// in its tile's order) reaches `world_position`, ray traced: from 0 to 1,
// or -1 where the mask has nothing for it (as `ray_traced_sun`, or a lamp
// past the first `TRACED_LAMPS`).
fn ray_traced_lamp(slot: u32, world_position: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let first = u32(frame.ray_shadows.w);
    if first == 0u || slot >= TRACED_LAMPS || ray_traced_sun(world_position, pixel) < 0.0 {
        return -1.0;
    }
    let at = vec2<u32>(pixel);
    let index = first + at.y * u32(frame.ray_shadows.y) + at.x;
    if index >= arrayLength(&ray_shadow_mask) {
        return -1.0;
    }
    return f32((ray_shadow_mask[index] >> (slot * 4u)) & 15u) / 15.0;
}

// How much sunlight reaches `world_position`: 1 in the open, 0 in shadow.
// Ray traced where `ray_traced_sun` has it, fading into the shadow maps
// toward its reach; otherwise the shadow maps (`cascade_sun_visibility`).
fn sun_visibility(world_position: vec3<f32>, normal: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let traced = ray_traced_sun(world_position, pixel);
    if traced < 0.0 {
        return cascade_sun_visibility(world_position, normal, pixel);
    }
    let reach = frame.ray_shadows.z;
    let away = distance(frame.camera_position.xyz, world_position);
    let blend = smoothstep(reach * 0.85, reach, away);
    if blend <= 0.0 {
        return traced;
    }
    return mix(traced, cascade_sun_visibility(world_position, normal, pixel), blend);
}

// How much sunlight reaches `world_position` by the shadow maps: 1 in the
// open, 0 in shadow. `normal` is the surface's own (unmapped) normal, used to push the point
// off the surface so it doesn't shadow itself, and `pixel` where it is on
// screen. The nearest cascade covering the point is used, blended into the
// next one near its edge so the change in sharpness doesn't show.
fn cascade_sun_visibility(world_position: vec3<f32>, normal: vec3<f32>, pixel: vec2<f32>) -> f32 {
    if frame.shadow.x == 0.0 {
        return 1.0;
    }
    let angle = shading_noise(pixel) * 6.2831853;
    let rotation = mat2x2<f32>(cos(angle), sin(angle), -sin(angle), cos(angle));
    // How steeply the surface faces away from the sun (the tangent of the
    // angle), for depth bias: tilted surfaces need more.
    let n_dot_l = clamp(dot(normal, frame.sun_direction.xyz), 0.05, 1.0);
    let slope = min(sqrt(1.0 - n_dot_l * n_dot_l) / n_dot_l, 3.0);

    let count = u32(frame.shadow.z);
    var lit = 1.0;
    for (var i = 0u; i < count; i++) {
        let here = cascade_visibility(i, world_position, normal, rotation, slope);
        if here.y < 0.0 {
            continue;
        }
        lit = here.x;
        if here.y > 0.0 && i + 1u < count {
            let next = cascade_visibility(i + 1u, world_position, normal, rotation, slope);
            if next.y >= 0.0 {
                lit = mix(here.x, next.x, here.y);
            }
        }
        break;
    }
    // Shadows fade out toward their distance limit instead of ending sharply.
    let reach = frame.shadow.w;
    let fade = 1.0 - smoothstep(reach * 0.8, reach, distance(frame.camera_position.xyz, world_position));
    return mix(1.0, lit, fade);
}

// The width of `soft_sun_visibility`'s filter, in texels of the shadow map.
const SOFT_SUN_FILTER_TEXELS: f32 = 3.0;

// `sun_visibility`, cheaply: four filtered comparisons in the nearest
// cascade covering the point, with no search for what blocks it. For light
// that has already scattered on its way through something (a leaf), whose
// shadow is soft whatever casts it. Costs a tenth of the full lookup.
fn soft_sun_visibility(world_position: vec3<f32>, normal: vec3<f32>, pixel: vec2<f32>) -> f32 {
    if frame.shadow.x == 0.0 {
        return 1.0;
    }
    let angle = shading_noise(pixel) * 6.2831853;
    let rotation = mat2x2<f32>(cos(angle), sin(angle), -sin(angle), cos(angle));
    let spread = SOFT_SUN_FILTER_TEXELS / f32(textureDimensions(shadow_map).x);
    let count = u32(frame.shadow.z);
    var lit = 1.0;
    for (var i = 0u; i < count; i++) {
        let texel = frame.cascade_texels[i];
        let light = frame.cascades[i] * vec4<f32>(world_position + normal * (texel * 1.5), 1.0);
        let uv = vec2<f32>(light.x * 0.5 + 0.5, 0.5 - light.y * 0.5);
        let receiver = light.z;
        if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || receiver > 1.0 || receiver < 0.0 {
            continue;
        }
        let bias = 2.0 * texel / frame.cascade_depths[i];
        var sum = 0.0;
        for (var k = 0; k < 4; k++) {
            let offset = rotation * POISSON[k * 4] * spread;
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + offset, i32(i),
                receiver - bias);
        }
        lit = sum / 4.0;
        break;
    }
    let reach = frame.shadow.w;
    let fade = 1.0 - smoothstep(reach * 0.8, reach, distance(frame.camera_position.xyz, world_position));
    return mix(1.0, lit, fade);
}

// How much of a lamp's light reaches `point`, by layer `layer` of `map`,
// drawn through `view`: 1 in the open, 0 in its shadow, and 1 outside the
// view. Four comparisons around the point, each filtered between four
// texels like the sun's, are averaged.
fn lamp_shadow(
    map: texture_depth_2d_array,
    view: mat4x4<f32>,
    layer: i32,
    point: vec3<f32>,
    rotation: mat2x2<f32>,
) -> f32 {
    let clip = view * vec4<f32>(point, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0 || ndc.z < 0.0 {
        return 1.0;
    }
    let size = f32(textureDimensions(map).x);
    var lit = 0.0;
    for (var k = 0; k < 4; k++) {
        let corner = vec2<f32>(f32(k & 1), f32(k >> 1u)) * 2.0 - 1.0;
        let offset = rotation * corner * (0.75 / size);
        lit += textureSampleCompareLevel(map, shadow_sampler, uv + offset, layer, ndc.z);
    }
    return lit / 4.0;
}

// How far past a room's floor, ceiling and walls' middles a point still
// counts as in it (units): the floor and walls' own faces are in it.
const ROOM_EDGE: f32 = 0.25;
// The narrowest soft edge an opening's wedge of light has (units, on the
// opening): a lamp with no bulb size still doesn't cut a hard line.
const OPENING_SOFTEST: f32 = 0.08;
// How far short of an opening's plane (units, on the lamp's side) a point
// still counts as in the opening.
const OPENING_DEPTH: f32 = 0.3;

// Whether `point` (x, z) is inside the outline of `corners` corners,
// two to an entry of `weather_field` from `first`.
fn inside_outline(first: i32, corners: i32, point: vec2<f32>) -> bool {
    var inside = false;
    var last = vec2<f32>(0.0);
    let pair = weather_field[first + (corners - 1) / 2];
    if (corners - 1) % 2 == 0 {
        last = pair.xy;
    } else {
        last = pair.zw;
    }
    for (var k = 0; k < corners; k++) {
        let entry = weather_field[first + k / 2];
        let corner = select(entry.zw, entry.xy, k % 2 == 0);
        if (corner.y > point.y) != (last.y > point.y) {
            let x = corner.x + (point.y - corner.y) * (last.x - corner.x) / (last.y - corner.y);
            if point.x < x {
                inside = !inside;
            }
        }
        last = corner;
    }
    return inside;
}

// Whether `point` is in the lamp room whose entries start at `first` of
// `weather_field` (`LampRoom` in draw_list.rs): inside its walls' middle
// lines and between its floor and ceiling (within `ROOM_EDGE`).
fn in_lamp_room(first: i32, point: vec3<f32>) -> bool {
    let room = weather_field[first];
    return point.y > room.x - ROOM_EDGE && point.y < room.y + ROOM_EDGE
        && inside_outline(first + 1, i32(room.z), point.xz);
}

// How much of `light` reaches `point` through the openings of the lamp
// room whose entries start at `first` (a door as far as it stands open, a
// window, a stairwell, the gap over a low wall): where the way from the
// lamp to the point crosses an opening's plane inside it, with a soft
// edge as wide as the lamp's bulb makes it there (as a shadow's from the
// opening's edge). The same from inside the room out and from outside in.
fn through_lamp_room(first: i32, light: Light, point: vec3<f32>) -> f32 {
    let room = weather_field[first];
    let corners = i32(room.z);
    let lamp = light.position_range.xyz;
    let way = point - lamp;
    // A bulb's radius, or a rect light's panel's half size.
    var bulb = light.rect.w;
    if light.radiance_cone.w < -2.5 {
        bulb = max(bulb, length(light.rect.xyz));
    }
    let openings = first + 1 + (corners + 1) / 2;
    var through = 0.0;
    for (var k = 0; k < i32(room.w); k++) {
        let place = weather_field[openings + k * 3];
        let along = weather_field[openings + k * 3 + 1].xyz;
        let up = weather_field[openings + k * 3 + 2].xyz;
        let facing = cross(along, up);
        let toward = dot(way, facing);
        if abs(toward) < 1e-6 {
            continue;
        }
        // Where along the way it crosses the opening's plane. A point on
        // the plane or just short of it (a door's or window's glass, its
        // leaf, which stand on the wall's middle line that the room's
        // outline follows) counts by where it is on the opening: its glass
        // kept no highlight of the room's own lamps.
        let t = dot(place.xyz - lamp, facing) / toward;
        if t <= 0.0 || (t - 1.0) * length(way) > OPENING_DEPTH {
            continue;
        }
        let on = lamp + way * min(t, 1.0) - place.xyz;
        let width = length(along);
        let height = length(up);
        let s = dot(on, along) / max(width, 1e-4);
        let r = dot(on, up) / max(height, 1e-4);
        // How far inside the opening's nearest edge it crosses.
        let inside = min(min(s, width - s), min(r, height - r));
        // A bulb's shadow edge on the opening's plane, seen from the
        // point: wider the farther past the opening the point is.
        let soft = max(OPENING_SOFTEST, bulb * (1.0 - t));
        through = max(through, smoothstep(-soft, soft, inside) * place.w);
    }
    return through;
}

// How much of a lamp's light reaches `point` past its room (`LampRoom` in
// draw_list.rs). A lamp in a room lights all of the room, and outside it
// only what comes through the room's openings (`through_lamp_room`). A lamp
// outdoors near a house keeps out of the rooms listed for it (an entry
// whose third number is minus how many, then their places four to an
// entry): inside one it lights only what comes in through that room's
// openings. 1 for a lamp with neither. Rooms keep lamps with no shadow map
// (most, below Ultra; all on Low) from lighting the rooms round theirs, and
// porch and garden lamps from lighting the house through its walls.
fn lamp_in_room(light: Light, point: vec3<f32>) -> f32 {
    let at = i32(light.room.x);
    if at < 0 {
        return 1.0;
    }
    let rooms = i32(frame.lamp_rooms.x);
    let first = rooms + at;
    let head = weather_field[first];
    if head.z < 0.0 {
        for (var k = 0; k < i32(-head.z); k++) {
            let room = rooms + i32(weather_field[first + 1 + k / 4][k % 4]);
            if in_lamp_room(room, point) {
                return through_lamp_room(room, light, point);
            }
        }
        return 1.0;
    }
    if in_lamp_room(first, point) {
        return 1.0;
    }
    return through_lamp_room(first, light, point);
}

// How much of a spot or point light reaches `world_position`: 1 in the
// open, 0 in its shadow. `to_light` is the way to the light, `normal` the
// surface's own (unmapped) normal. The point is pushed off the surface and
// toward the light by amounts that grow with its distance from the light,
// as the map's texels do, so it doesn't shadow itself. A point light's is
// looked up in the face of its six that looks the way the point is: the
// one along its longest axis from the light.
fn lamp_visibility(
    light: Light,
    world_position: vec3<f32>,
    normal: vec3<f32>,
    to_light: vec3<f32>,
    rotation: mat2x2<f32>,
) -> f32 {
    let room = lamp_in_room(light, world_position);
    if room <= 0.0 {
        return 0.0;
    }
    let index = i32(light.shadow.x);
    if index < 0 {
        return room;
    }
    let texel = length(to_light) * light.shadow.y;
    let shifted = world_position + normal * (texel * 1.5) + normalize(to_light) * (texel * 2.0);
    if light.radiance_cone.w > -1.5 {
        return room * lamp_shadow(spot_shadow_map, frame.spot_shadows[index], index, shifted,
            rotation);
    }
    let away = shifted - light.position_range.xyz;
    let size = abs(away);
    var face = select(5, 4, away.z > 0.0);
    if size.x >= size.y && size.x >= size.z {
        face = select(1, 0, away.x > 0.0);
    } else if size.y >= size.z {
        face = select(3, 2, away.y > 0.0);
    }
    let layer = index * 6 + face;
    return room * lamp_shadow(point_shadow_map, frame.point_shadows[layer], layer, shifted,
        rotation);
}

// How many steps contact shadows take toward a light: before RP1, evenly
// spaced; since, packed toward the surface.
const CONTACT_STEPS_CLASSIC: u32 = 12u;
const CONTACT_STEPS: u32 = 16u;
// How much thicker than `frame.contact.z` something on screen is taken to
// be per unit along the search: what a step a long way out passes behind is
// mostly something big (a truck's body, a porch roof), deeper than half a
// unit. Kept small, since a thin post is taken to be as thick: at 0.5 one
// threw a fan of streaks.
const CONTACT_THICKENING: f32 = 0.15;
// The farthest contact shadows search without TAA, in units: about 10 cm
// on a character, as far as the gaps the shadow maps miss (a foot on the
// floor, a chin over the neck). At 1 unit, the still steps drew a stair of
// bands on a shoulder under the neck, each step its own copy of the
// neck's outline (Paul's Character Studio Face view, 2026-12-24), where
// the shadow maps already shade it.
const STILL_CONTACT_REACH: f32 = 0.3;

// How much light from the way `toward` (normalized) reaches the solid
// surface at `world_position`, by contact shadows: a march toward the light
// through the prepass's depth, for the gaps the shadow maps are too coarse
// to see. A step that's behind what's on screen there (by less than its
// thickness) is blocked. The steps are packed close to the surface, where
// the shadow maps miss the most, and reach `reach` units, far enough to
// find the underside of a truck. Darkest where the blocker is nearest,
// fading to 1 at `reach`. 1 while they're off.
fn contact_visibility(
    world_position: vec3<f32>,
    normal: vec3<f32>,
    toward: vec3<f32>,
    reach: f32,
    pixel: vec2<f32>,
) -> f32 {
    if frame.contact.x == 0.0 || reach <= 0.0 || dot(normal, toward) <= 0.0 {
        return 1.0;
    }
    let size = vec2<i32>(textureDimensions(prepass_depth));
    let camera = frame.camera_position.xyz;
    // Off the surface, by more the further away it is as depth gets coarser.
    let bias = 0.01 + distance(camera, world_position) * 0.002;
    let start = world_position + normal * bias;
    let packed = frame.contact.w > 0.5;
    let steps = select(CONTACT_STEPS_CLASSIC, CONTACT_STEPS, packed);
    let jitter = shading_noise(pixel);
    // Without TAA (`frame.noise.y` 0) every pixel's steps stand at the same
    // shares of the search (`shading_noise`), so where something on screen
    // starts and stops blocking them shows: each step far out draws its own
    // copy of the blocker's outline, and a leg's contact shadow on the floor
    // came out as a sawtooth beside its sun shadow (Paul, Character Studio,
    // 2026-12-23). The steps there are kept close, where contact shadows
    // matter, and the shadow maps draw the rest.
    let still = frame.noise.y < 0.5;
    let far = select(reach, min(reach, STILL_CONTACT_REACH), still);
    var lit = 1.0;
    for (var i = 0u; i < steps; i++) {
        // How far along the search, 0 to 1: squared, so most steps are
        // near the surface.
        let k = (f32(i) + jitter) / f32(steps);
        let share = select(k, k * k, packed);
        let p = start + toward * (far * share);
        let clip = frame.view_proj * vec4<f32>(p, 1.0);
        if clip.w <= 0.0 {
            break;
        }
        let ndc = clip.xyz / clip.w;
        if any(abs(ndc.xy) >= vec2<f32>(1.0)) {
            break;
        }
        let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let thickness = frame.contact.z
            + select(0.0, CONTACT_THICKENING * far * share, packed);
        // As dark as the whole search would have it at this distance;
        // without TAA, fading out toward its nearer end, so that end
        // doesn't draw an outline of its own.
        let away = far * share / reach;
        let dark = select(away, sqrt(away), packed);
        if still {
            // How much of the step is behind what's on screen, between the
            // four texels round it: the prepass's depth has one sample a
            // pixel, so a blocker's outline in it is a staircase, and with
            // the steps standing still its contact shadow's edge copied
            // each stair as a row of small teeth beside a leg. Weighed
            // between them, the edge moves smoothly across the pixel.
            let at = uv * vec2<f32>(size) - vec2<f32>(0.5);
            let low = vec2<i32>(floor(at));
            let f = at - floor(at);
            let blocked = mix(
                mix(
                    contact_blocked(low, size, ndc.xy, p, camera, bias, thickness),
                    contact_blocked(low + vec2<i32>(1, 0), size, ndc.xy, p, camera, bias, thickness),
                    f.x,
                ),
                mix(
                    contact_blocked(low + vec2<i32>(0, 1), size, ndc.xy, p, camera, bias, thickness),
                    contact_blocked(low + vec2<i32>(1, 1), size, ndc.xy, p, camera, bias, thickness),
                    f.x,
                ),
                f.y,
            );
            let faded = mix(dark, 1.0, smoothstep(0.6, 1.0, share) * select(0.0, 1.0, far < reach));
            lit = min(lit, mix(1.0, faded, blocked));
            if blocked >= 1.0 {
                return lit;
            }
            continue;
        }
        let texel = min(vec2<i32>(uv * vec2<f32>(size)), size - vec2<i32>(1));
        let depth = textureLoad(prepass_depth, texel, 0);
        if depth <= 0.0 {
            continue;
        }
        // What's on screen there, back in world space.
        let seen = frame.inv_view_proj * vec4<f32>(ndc.xy, depth, 1.0);
        let behind = distance(camera, p) - distance(camera, seen.xyz / seen.w);
        if behind > bias && behind < thickness {
            return dark;
        }
    }
    return lit;
}

// How much the contact shadow step at `p` is blocked by what the prepass
// holds at `texel`, 0 to 1: 1 from `bias` and a ramp behind it to well
// within `thickness`, fading to 0 at `thickness`; 0 off the screen or on
// the sky. `ndc` is the step's place on the screen.
fn contact_blocked(
    texel: vec2<i32>,
    size: vec2<i32>,
    ndc: vec2<f32>,
    p: vec3<f32>,
    camera: vec3<f32>,
    bias: f32,
    thickness: f32,
) -> f32 {
    if any(texel < vec2<i32>(0)) || any(texel >= size) {
        return 0.0;
    }
    let depth = textureLoad(prepass_depth, texel, 0);
    if depth <= 0.0 {
        return 0.0;
    }
    let seen = frame.inv_view_proj * vec4<f32>(ndc, depth, 1.0);
    let behind = distance(camera, p) - distance(camera, seen.xyz / seen.w);
    // Ramped in past the bias and out before the thickness rather than all
    // at once: with the steps standing still, where a step passes from in
    // front of the blocker to behind it, or from behind it to beyond its
    // taken thickness, changes from pixel to pixel, and a hard cut there
    // came out as dark specks along a leg's shadow (Paul's Character
    // Studio, after PR 1358). A step only just past either counts little.
    let ramp = max(bias, STILL_CONTACT_RAMP);
    let into = smoothstep(bias, bias + ramp, behind);
    let within = 1.0 - smoothstep(thickness * (1.0 - STILL_CONTACT_FADE), thickness, behind);
    return into * within;
}

// The share of a still contact shadow step's thickness over which its
// blocking fades out toward the far end.
const STILL_CONTACT_FADE: f32 = 0.4;

// Over how much depth past the bias a still contact shadow step's blocking
// ramps in, in units.
const STILL_CONTACT_RAMP: f32 = 0.05;

// How much ambient and sky light reaches the solid surface drawn at
// `pixel`, by screen-space ambient occlusion: 1 in the open, less in
// corners, raised to the world's strength. 1 while it's off. See-through
// surfaces aren't in the prepass, so they mustn't use this.
fn screen_occlusion(pixel: vec2<f32>) -> f32 {
    let uv = pixel * frame.ambient_occlusion.zw;
    let open = textureSampleLevel(screen_occlusion_map, screen_occlusion_sampler, uv, 0, 0.0).r;
    return exp2(frame.ambient_occlusion.x * log2(max(open, 0.001)));
}

// The light that bounces onto the solid surface drawn at `pixel` off what
// stands near it on the screen (screen-space GI, ssao.wgsl's
// `fs_occlusion_gi`), to multiply by its diffuse colour: what the sky and
// probes give the share of it that occlusion hides. Scaled as the world's
// occlusion strength scales what's hidden. None while it's off.
fn screen_bounce(pixel: vec2<f32>) -> vec3<f32> {
    if frame.screen_gi.x <= 0.0 || frame.ambient_occlusion.x <= 0.0 {
        return vec3<f32>(0.0);
    }
    let uv = pixel * frame.ambient_occlusion.zw;
    let open = textureSampleLevel(screen_occlusion_map, screen_occlusion_sampler, uv, 0, 0.0).r;
    let bounce = textureSampleLevel(screen_occlusion_map, screen_occlusion_sampler, uv, 1, 0.0).rgb;
    // At strength 1 all of it; otherwise as much as the strength hides.
    let hidden = 1.0 - open;
    let hidden_here = 1.0 - exp2(frame.ambient_occlusion.x * log2(max(open, 0.001)));
    let scale = select(1.0, hidden_here / hidden, hidden > 0.001);
    return max(bounce, vec3<f32>(0.0)) * scale * frame.screen_gi.x;
}

// A direction folded onto an octahedron (0 to 1, ssao.wgsl's
// `octahedral`), unfolded.
fn unfold_octahedral(folded: vec2<f32>) -> vec3<f32> {
    let p = folded * 2.0 - 1.0;
    var n = vec3<f32>(p, 1.0 - abs(p.x) - abs(p.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}

// The way to take sky light from on the solid surface drawn at `pixel`,
// facing `n` with `geometric` its face's normal (world space): `n` turned
// as screen-space ambient occlusion's bent normal turns from the face, so
// a wall's foot takes its light from the open sky above and away from the
// wall, not from the wall. `n` while it's off, and on cut-outs.
fn screen_bent_normal(pixel: vec2<f32>, n: vec3<f32>, geometric: vec3<f32>) -> vec3<f32> {
    if frame.ambient_occlusion.y < 0.5 || frame.ambient_occlusion.x <= 0.0 {
        return n;
    }
    let uv = pixel * frame.ambient_occlusion.zw;
    let texel = textureSampleLevel(screen_occlusion_map, screen_occlusion_sampler, uv, 0, 0.0);
    let weight = 1.0 - texel.a;
    if weight <= 0.01 {
        return n;
    }
    // View space to world: the view's turn, undone (its transpose).
    let turn = mat3x3<f32>(frame.view[0].xyz, frame.view[1].xyz, frame.view[2].xyz);
    let bent = transpose(turn) * unfold_octahedral(texel.gb);
    let turned = n + (bent - geometric) * min(weight * frame.ambient_occlusion.x, 1.0);
    return select(n, normalize(turned), dot(turned, turned) > 1e-4);
}

// What reaches a surface of `albedo` (its diffuse color) that sees
// `visibility` of the sky, once light that bounces about in the corner it
// sits in is counted (Jimenez et al. 2016's fit): a dark surface keeps
// almost all of its occlusion; a light one, which sends much of what it
// gets back into the corner, brightens and takes on its own color, so a
// sand-colored corner doesn't go grey. 1 stays 1.
fn multi_bounce(visibility: f32, albedo: vec3<f32>) -> vec3<f32> {
    let a = 2.0404 * albedo - 0.3324;
    let b = -4.7951 * albedo + 0.6417;
    let c = 2.7552 * albedo + 0.6903;
    let x = vec3<f32>(visibility);
    return max(x, ((x * a + b) * x + c) * x);
}

// What the depth and normal prepass writes for a surface facing `normal`
// (world space): that direction in view space, and 1 (a character's items
// write 0.5 there, for projected decals; the sky stays 0).
fn prepass_normal(normal: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(normalize((frame.view * vec4<f32>(normal, 0.0)).xyz), 1.0);
}

// How many microfacets point along `h` (GGX / Trowbridge-Reitz).
fn distribution_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

// How much microfacets shadow each other (Smith with Schlick-GGX).
fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = r * r / 8.0;
    let g_v = n_dot_v / (n_dot_v * (1.0 - k) + k);
    let g_l = n_dot_l / (n_dot_l * (1.0 - k) + k);
    return g_v * g_l;
}

// How much light reflects instead of entering the surface, by angle.
fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (1.0 - f0) * pow(1.0 - cos_theta, 5.0);
}

// The sky's color looking along `dir`: ground below the horizon, then a
// gradient up to the top of the sky.
fn sky_gradient(dir: vec3<f32>) -> vec3<f32> {
    return gradient_sky(dir, frame.sky_top.rgb, frame.sky_horizon.rgb, frame.sky_ground.rgb);
}

// What's drawn as the sky looking along `dir`, where one pixel covers
// `spread` radians of it: the sky image, or the gradient, plus the sun (or
// the moon at night: whichever lights the scene) and the stars. The disc is
// far brighter than 1, so it blooms. A creator's sky image has its own sun
// (or none), so nothing is drawn over it; an atmosphere's has none.
fn sky_radiance(dir: vec3<f32>, spread: f32) -> vec3<f32> {
    var sky: vec3<f32>;
    if frame.environment.z > 0.5 {
        // The image's level whose pixels are about the size of the screen's,
        // so its detail doesn't shimmer. Toward straight up and down its
        // columns crowd together, so a blurrier level is read there (at
        // most 4 levels blurrier, so the very top isn't the whole image's
        // average).
        let across = max(sqrt(max(1.0 - dir.y * dir.y, 0.0)), 0.0625);
        let level = log2(max(spread * frame.environment.w / (2.0 * PI) / across, 1.0));
        sky = textureSampleLevel(sky_image, environment_sampler, equirect_uv(dir), level).rgb
            * frame.night.z;
        if frame.night.y < 0.5 {
            return sky;
        }
    } else {
        sky = sky_gradient(dir);
    }
    if frame.light_probes.y != 0u {
        return sky;
    }
    let toward_sun = dot(dir, frame.sun_direction.xyz);
    // Hidden by the ground once it sets.
    let above = smoothstep(-0.004, 0.004, dir.y);
    let disc = smoothstep(0.99965, 0.99985, toward_sun) * above;
    let glow = pow(max(toward_sun, 0.0), 200.0) * 0.4;
    return sky + frame.sun_radiance.rgb * (glow + disc * 8.0) + stars(dir, spread) * frame.night.x;
}

// A number from 0 to 1 for each whole-numbered point (a hash).
fn cell_hash(cell: vec3<f32>) -> vec4<f32> {
    var p = fract(cell * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    let q = fract((p.xxy + p.yzz) * p.zyx);
    return vec4<f32>(q, fract(dot(q, vec3<f32>(17.13, 31.71, 11.37))));
}

// The stars' light looking along `dir`: a few of the cells of a grid around
// the viewer hold a star, at a point of their own and of its own
// brightness, fading out toward the horizon.
//
// Each is a point: its light falls on the pixel it's in and a little on
// the ones round it (a bell `STAR_WIDTH` of a pixel, `spread`, wide).
// Most are at the edge of seeing, from `STAR_LIGHT.x` to `.y` (by the
// square of their own number), and the top `STAR_BRIGHT` share of them
// bright, up to `STAR_LIGHT.z` more. Until 2026-12-19 each was a cone 1.2
// pixels in radius, so 2 or 3 pixels across, and two thirds of them were
// half as bright as the brightest or more: at 800 pixels across, a night
// over Paul's pier read as falling snow, not stars. Low near the horizon
// they fade (`STAR_HORIZON`, the air's haze and the lights below), and the
// clouds and fog drawn over the sky hide them (`fs_sky`).
const STAR_GRID: f32 = 220.0;
// The share of the grid's cells that hold a star.
const STAR_FILL: f32 = 0.011;
const STAR_WIDTH: f32 = 0.75;
const STAR_LIGHT: vec3<f32> = vec3<f32>(0.015, 0.095, 2.2);
const STAR_BRIGHT: f32 = 0.1;
// The height of the direction (its y) they fade in over, from the horizon.
const STAR_HORIZON: f32 = 0.3;
fn stars(dir: vec3<f32>, spread: f32) -> vec3<f32> {
    if dir.y <= 0.0 {
        return vec3<f32>(0.0);
    }
    let cell = floor(dir * STAR_GRID);
    let hash = cell_hash(cell);
    if hash.w < 1.0 - STAR_FILL {
        return vec3<f32>(0.0);
    }
    // Kept clear of the cell's sides, so a star isn't cut off by the next
    // cell's at a low resolution.
    let star = normalize(cell + 0.3 + hash.xyz * 0.4);
    let width = max(spread, 0.0002) * STAR_WIDTH;
    let off = acos(clamp(dot(dir, star), -1.0, 1.0)) / width;
    let near = exp(-2.0 * off * off);
    let own = (hash.w - (1.0 - STAR_FILL)) / STAR_FILL;
    let bright = max(own - (1.0 - STAR_BRIGHT), 0.0) / STAR_BRIGHT;
    let brightness = mix(STAR_LIGHT.x, STAR_LIGHT.y, own * own) + STAR_LIGHT.z * bright * bright;
    let tint = mix(vec3<f32>(0.75, 0.85, 1.0), vec3<f32>(1.0, 0.9, 0.75), hash.x);
    return tint * near * brightness * smoothstep(0.0, STAR_HORIZON, dir.y);
}

// Light from the whole sky that reaches a surface facing `n`: a smooth
// blend from the ground's color to the sky's average.
fn environment_diffuse(n: vec3<f32>) -> vec3<f32> {
    let sky = mix(frame.sky_horizon.rgb, frame.sky_top.rgb, 0.5);
    return mix(frame.sky_ground.rgb, sky, smoothstep(-0.7, 0.7, n.y));
}

// What a surface reflects looking along `dir`: the sharp sky when smooth,
// blurring toward its smooth average as roughness grows.
fn environment_specular(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    return mix(sky_gradient(dir), environment_diffuse(dir), smoothstep(0.1, 0.9, roughness));
}

// The sky's light reaching a surface facing `n`, from its spherical
// harmonics. Never below 0, which a few coefficients can ring under.
fn sky_irradiance(n: vec3<f32>) -> vec3<f32> {
    let light = frame.sky_light[0].rgb * 0.282095
        + frame.sky_light[1].rgb * (0.488603 * n.y)
        + frame.sky_light[2].rgb * (0.488603 * n.z)
        + frame.sky_light[3].rgb * (0.488603 * n.x)
        + frame.sky_light[4].rgb * (1.092548 * n.x * n.y)
        + frame.sky_light[5].rgb * (1.092548 * n.y * n.z)
        + frame.sky_light[6].rgb * (0.315392 * (3.0 * n.z * n.z - 1.0))
        + frame.sky_light[7].rgb * (1.092548 * n.x * n.z)
        + frame.sky_light[8].rgb * (0.546274 * (n.x * n.x - n.y * n.y));
    return max(light, vec3<f32>(0.0));
}

// The sky's light as it arrives under the clouds. The environment maps
// hold the clear sky (clouds aren't in them), so under an
// overcast everything was still lit, and every puddle mirrored, a clear
// blue sky the clouds hid. From broken cloud on (`OVERCAST_FROM`: none at
// the first cover, all of it from the second) the sky's light turns the
// grey of its own brightness, tinted half-way to the clouds' color, and a
// thick layer keeps `OVERCAST_LIGHT` of it. A thin veil (little `Density`)
// changes nothing.
const OVERCAST_FROM: vec2<f32> = vec2<f32>(0.4, 0.9);
const OVERCAST_LIGHT: f32 = 0.8;
// How far the light under them goes toward the clouds' own color.
const OVERCAST_TINT: f32 = 0.5;
//
// The diffuse light read from the harmonics already has the clouds laid
// over it on the CPU (`Environment::light`, 2026-12-29), so this leaves it
// as it is; the gradient's at Low, and reflections (`sky_specular`), still
// turn grey here.
fn under_clouds(light: vec3<f32>) -> vec3<f32> {
    if frame.environment.x > 0.5 {
        return light;
    }
    return under_clouds_tinted(light, OVERCAST_TINT);
}

// `under_clouds`, going `tint` of the way to the clouds' color.
fn under_clouds_tinted(light: vec3<f32>, tint: f32) -> vec3<f32> {
    let clouds = frame.clouds;
    if clouds.color.w == 0.0 {
        return light;
    }
    // How much of the layer's light is scattered on its way down.
    let thick = 1.0 - exp(-clouds.shape.y * (clouds.shape.w - clouds.shape.z) * 0.25);
    let share = smoothstep(OVERCAST_FROM.x, OVERCAST_FROM.y, clouds.shape.x) * thick;
    if share <= 0.0 {
        return light;
    }
    let grey = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
    let overcast = grey * mix(vec3<f32>(1.0), clouds.color.rgb, tint) * mix(1.0, OVERCAST_LIGHT, thick);
    return mix(light, overcast, share);
}

// The sky's diffuse light on a surface facing `n`: from the environment
// maps' harmonics while they're on, otherwise from the gradient, as it
// arrives under the clouds.
fn sky_diffuse(n: vec3<f32>) -> vec3<f32> {
    if frame.environment.x > 0.5 {
        // The ground under the horizon lights the share of the half a
        // surface faces that's below it: (1 - n.y) / 2 of it.
        let ground = frame.ground_bounce.rgb * (0.5 - 0.5 * n.y);
        return under_clouds(max(sky_irradiance(n) + ground, vec3<f32>(0.0))) * falling_fill();
    }
    return under_clouds(environment_diffuse(n)) * falling_fill();
}

// How much brighter the sky's soft light is under the clouds rain or snow
// falls from: they're closed and thick (`Clouds::under_falling`), and what
// of the sun's light they no longer let through comes down scattered, from
// all round, so under them it's as bright as the sky's own light (the
// clouds' `OVERCAST_LIGHT` made up). Only the diffuse light: what a smooth
// surface mirrors is the clouds as drawn (`sky_mirrored`). Until 2026-12-25
// (round 2) the rain clouds dimmed it, with the sun gone too, and Paul's
// wet forest came out 40% darker than dry.
fn falling_fill() -> f32 {
    let clouds = frame.clouds;
    let falling = saturate(max(frame.precipitation.x, frame.precipitation.y));
    if clouds.color.w == 0.0 || falling <= 0.0 {
        return 1.0;
    }
    let thick = 1.0 - exp(-clouds.shape.y * (clouds.shape.w - clouds.shape.z) * 0.25);
    let share = smoothstep(OVERCAST_FROM.x, OVERCAST_FROM.y, clouds.shape.x) * thick;
    let dimmed = mix(1.0, OVERCAST_LIGHT, thick);
    return mix(1.0, 1.0 / dimmed, share * falling);
}

// What a surface of `roughness` reflects looking along `dir`: the
// reflection cubemap's level for that roughness while the maps are on,
// otherwise the gradient.
fn sky_specular(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    if frame.environment.x > 0.5 {
        let level = roughness * frame.environment.y;
        return under_clouds_tinted(textureSampleLevel(environment_map, environment_sampler, dir, level).rgb
            * frame.night.z, OVERCAST_TINT);
    }
    return under_clouds(environment_specular(dir, roughness));
}

// The sky as a surface of `roughness` mirrors it along `dir`. A smooth one
// shows the clouds themselves, and the cloud pass draws their undersides
// in their whole color, so a storm's dark clouds are mirrored dark: with
// `sky_specular`'s half-way tint, which is right for the light that
// arrives under them, puddles and wet roofs under a storm mirrored a sky
// nearly twice as bright as the one drawn overhead and read as snow
// (found shooting the showcase's street in rain at Medium, 2026-12-14).
// A rough one gathers its light from all over, as its diffuse light does,
// and keeps `sky_specular`'s. White clouds are the same either way.
fn sky_mirrored(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    let tint = mix(1.0, OVERCAST_TINT, smoothstep(0.1, 0.9, roughness));
    if frame.environment.x > 0.5 {
        let level = roughness * frame.environment.y;
        return under_clouds_tinted(textureSampleLevel(environment_map, environment_sampler, dir, level).rgb
            * frame.night.z, tint);
    }
    return under_clouds_tinted(environment_specular(dir, roughness), tint);
}

// The diffuse light reaching a surface at `position` facing `n` from all
// around: each light probe volume whose box it's inside, from the eight
// probes around it (blended by how near each is), fading in over the
// volume's blend distance from its faces. Smaller boxes come first, and
// the bigger ones and then the sky (times the environment intensity) fill
// what they leave. A probe marked unusable (the w of its first coefficient
// over a half: 1 when baked inside a solid, 2 when ray traced GI found it
// inside something or hasn't traced it yet; ray_gi.wgsl) is left out and
// the others share its part; where all eight are, the volume gives way.
// The flat ambient light (`frame.ambient`) fills only what the sky does
// (`open_ambient`).
fn surrounding_diffuse(position: vec3<f32>, n: vec3<f32>, environment: f32) -> vec3<f32> {
    let parts = surrounding_parts(position, n, n);
    return parts.facing + parts.left * (environment * sky_diffuse(n) + frame.ambient.rgb);
}

// The flat ambient light (Lighting's, `frame.ambient`) that reaches a
// surface `left` of whose light is the sky's (what the light probe
// volumes leave, `ProbeLight`; 1 where none covers it). It stands in for
// the light bouncing about in the open that the sky's own leaves out, so
// where probes (baked, or ray traced GI's) say what lights a surface, they
// already hold it. Added everywhere, it lit a closed room's walls a flat
// blue that no light in it gave, and ray traced GI's rays added it again at
// each bounce, so it built up in the room's probes.
fn open_ambient(left: f32) -> vec3<f32> {
    return frame.ambient.rgb * left;
}

// `surrounding_diffuse`'s light from the light probe volumes on a surface
// facing `n` and on one facing `d` (the same probes read once), and the
// share they leave to the sky (1 where none covers `position`).
struct ProbeLight {
    facing: vec3<f32>,
    toward: vec3<f32>,
    left: f32,
    // The share the volumes gave up where too few of their probes see the
    // surface to say what lights it (`PROBES_SEEN_TRUSTED`): not the sky's,
    // unless the weather field's roofs say it's open (`sky_open`).
    doubted: f32,
}

// How far apart a volume's probes stand, along the axis they're closest
// on (renderer/light_probes.rs `grid_spacing`, which ray traced GI's rays
// are capped by).
fn probe_spacing(volume: Volume) -> f32 {
    let spacings = 2.0 * volume.extent.xyz / vec3<f32>(max(volume.grid.xyz, vec3<u32>(1u)));
    return min(min(spacings.x, spacings.y), spacings.z);
}

// Probe visibility (ray traced GI's, `gi_visibility` in ray_gi.wgsl;
// DDGI's, Majercik et al. 2019): how much the probe at `probe` (in its
// box's own space, `spacing` apart) is to count for a surface at `local`
// facing `n` (both in the box's space too, `to_world` turning that space's
// ways back to the world's, in which the rays kept them), where `vis` is
// its first visibility entry in `light_probes`. Its rays kept the mean
// distance and mean squared distance they reached around each of
// `PROBE_SEEN_SIZE`² ways (an octahedral map, two texels a vec4), capped
// at `PROBE_SEES_SPACINGS` spacings. A surface further than most of them
// reached its way is behind what they hit (a wall), so the probe's light
// can't reach it: Chebyshev's bound on how likely it is the rays got that
// far, cubed as DDGI does, read filtered so the weight has no edge. A
// probe behind the surface (the way to it against `n`) counts less too.
// Without this a probe outside a sunlit wall lit the floor inside.
const PROBE_SEEN_SIZE: u32 = 8u;
// A probe's vec4s of visibility in `light_probes`: the map, two texels
// each, then where its rays moved it (`probe_moved`). Must match
// `SEEN_ENTRIES` in renderer/light_probes.rs.
const PROBE_SEEN_ENTRIES: u32 = 33u;
// The map's vec4s, before where the probe was moved.
const PROBE_SEEN_MAP: u32 = PROBE_SEEN_SIZE * PROBE_SEEN_SIZE / 2u;
const PROBE_SEES_SPACINGS: f32 = 2.0;
const PROBE_NORMAL_BIAS: f32 = 0.25;

// `d` (a unit way) on the octahedral map, 0 to 1 each way.
fn probe_seen_uv(d: vec3<f32>) -> vec2<f32> {
    var p = d.xy / (abs(d.x) + abs(d.y) + abs(d.z));
    if d.z < 0.0 {
        p = (1.0 - abs(p.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    }
    return p * 0.5 + 0.5;
}

// The unit way at `uv` (0 to 1) of the octahedral map.
fn probe_seen_way(uv: vec2<f32>) -> vec3<f32> {
    let o = uv * 2.0 - 1.0;
    var d = vec3<f32>(o, 1.0 - abs(o.x) - abs(o.y));
    if d.z < 0.0 {
        d = vec3<f32>((1.0 - abs(d.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), d.xy >= vec2<f32>(0.0)), d.z);
    }
    return normalize(d);
}

// Texel `x` of row `y` of the visibility map starting at `vis`.
fn probe_seen_texel(vis: u32, x: u32, y: u32) -> vec2<f32> {
    let texel = y * PROBE_SEEN_SIZE + x;
    let pair = light_probes[vis + texel / 2u];
    return select(pair.xy, pair.zw, (texel & 1u) != 0u);
}

// How far ray traced GI's rays moved the probe whose visibility starts at
// `vis` off its grid point, in the world (`ray_gi.wgsl`'s `gi_relocate`): out
// of a wall or the ground it stood in, so it lights the room beside it
// instead of being left out. It's lit and sees from there.
fn probe_moved(vis: u32) -> vec3<f32> {
    return light_probes[vis + PROBE_SEEN_MAP].xyz;
}

fn probe_visibility(probe: vec3<f32>, local: vec3<f32>, n: vec3<f32>, spacing: f32,
    to_world: mat3x3<f32>, vis: u32) -> vec2<f32> {
    let biased = local + n * (PROBE_NORMAL_BIAS * spacing);
    let offset = biased - probe;
    let distance = max(length(offset), 1e-4);
    // The way back to the probe against the surface's facing, smooth.
    let facing = (dot(-offset / distance, n) + 1.0) * 0.5;
    var weight = facing * facing + 0.2;
    // The moments around the way to the surface, filtered between the
    // four nearest texels (held at the map's edges).
    let size = f32(PROBE_SEEN_SIZE);
    let at = clamp(probe_seen_uv(to_world * (offset / distance)) * size - 0.5,
        vec2<f32>(0.0), vec2<f32>(size - 1.0));
    let low = vec2<u32>(floor(at));
    let high = min(low + 1u, vec2<u32>(PROBE_SEEN_SIZE - 1u));
    let f = at - floor(at);
    let moments = mix(
        mix(probe_seen_texel(vis, low.x, low.y), probe_seen_texel(vis, high.x, low.y), f.x),
        mix(probe_seen_texel(vis, low.x, high.y), probe_seen_texel(vis, high.x, high.y), f.x),
        f.y);
    let reach = min(distance, PROBE_SEES_SPACINGS * spacing);
    var sees = 1.0;
    if reach > moments.x {
        let variance = max(moments.y - moments.x * moments.x, 1e-4 * spacing * spacing);
        let beyond = reach - moments.x;
        let seen = variance / (variance + beyond * beyond);
        sees = max(seen * seen * seen, 0.0);
        weight *= sees;
    }
    // Crush tiny weights (as DDGI does), so a hidden probe's light doesn't
    // leave a faint glow once the others are scaled up to make one.
    if weight < 0.2 {
        weight *= weight * weight / 0.04;
    }
    return vec2<f32>(weight, sees);
}

// Where hardly any of a volume's probes around a surface can see it (by
// their shares, `probe_visibility`'s `sees`), what they hold is light from
// somewhere else: a room narrower than their spacing, its probes all
// outside its walls in the sunlit yard. Scaling the few that are left up
// to make one (the `valid` share) turned the yard's sky into the room's
// light, so a closed room's far wall, lit by the camera's coarser probes,
// glowed blue from across the room and went dark up close, under the
// finest ones. Below the first share the volume gives nothing (and leaves
// nothing to the volumes and sky after it), fading in to all of it by the
// second.
const PROBES_SEEN_TRUSTED: vec2<f32> = vec2<f32>(0.05, 0.25);

fn surrounding_parts(position: vec3<f32>, n: vec3<f32>, d: vec3<f32>) -> ProbeLight {
    return surrounding_parts_seen(position, n, d, true);
}

// `surrounding_diffuse` at a ray traced GI ray's hit, with the sky's
// share kept off what's under a roof as on the screen (`surroundings`,
// `sky_open`'s `roofs`, read once for both sides of a thin hit): the
// share the probes leave and the share they doubted, as open as the
// weather field says. Without it the probes inside a closed room took
// the sky's light from every wall their rays met wherever the probes
// round it left a share to the sky, and lit the room (Paul's closed room
// test, 2026-12-24).
fn surrounding_diffuse_roofed(position: vec3<f32>, n: vec3<f32>, environment: f32,
    roofs: vec2<f32>) -> vec3<f32> {
    let parts = surrounding_parts(position, n, n);
    let open = parts.left * roofs.x + parts.doubted * roofs.y;
    return parts.facing + open * (environment * sky_diffuse(n) + frame.ambient.rgb);
}

// `surrounding_diffuse` without the probes' visibility (`probe_visibility`),
// where it costs more than it gives: the light reaching a thin leaf from
// behind (its front's already weighed which probes see it; leaves are most
// of a forest's pixels, and that second weighing cost about half a
// millisecond a frame at 1440p in Overgrown Street) and the air's.
fn surrounding_diffuse_unseen(position: vec3<f32>, n: vec3<f32>, environment: f32) -> vec3<f32> {
    let parts = surrounding_parts_seen(position, n, n, false);
    return parts.facing + parts.left * environment * sky_diffuse(n);
}

// `surrounding_diffuse_unseen` with the sky's share kept off what's under
// a roof (`roofs`, `sky_open`'s): the light reaching a thin leaf from
// behind. Without it a leaf in a room took the whole sky's light through
// its far side while the walls round it took what the windows let in, and
// ivy and plants indoors glowed green in a dark room (Paul, 2026-12-25,
// Overgrown Street).
fn surrounding_diffuse_unseen_roofed(position: vec3<f32>, n: vec3<f32>, environment: f32,
    roofs: vec2<f32>) -> vec3<f32> {
    let parts = surrounding_parts_seen(position, n, n, false);
    return parts.facing + (parts.left * roofs.x + parts.doubted * roofs.y) * environment
        * sky_diffuse(n);
}

// Probes further apart than this (in units) are too coarse to tell a wall
// under an eave or a room under a roof from the open beside it: the weather
// field's cells (1 unit near, 2 far) can. Ray traced GI's camera brings a
// 3-unit grid near it and 12, 48 and 192-unit grids past 24 units
// (light_probes.rs `CAMERA_SPACINGS`); a street's baked volume is often as
// coarse.
const PROBES_FIELD_FINER: f32 = 4.0;

// What the last `surrounding_parts_seen` took from volumes coarser than
// `PROBES_FIELD_FINER`, facing `n` and `d`, and their share of its light.
// `surroundings` holds that light to what the field lets in. Private, so
// the struct the traced hits read stays as it is.
var<private> coarse_facing: vec3<f32> = vec3<f32>(0.0);
var<private> coarse_toward: vec3<f32> = vec3<f32>(0.0);
var<private> coarse_share: f32 = 0.0;
// Which way most of the last `surrounding_parts_seen`'s light comes from:
// its probes' first band, by brightness, summed as their light is (not
// normalized; zero where no probe gave any). `surroundings` takes it for
// the way to the open sky (`sky_cone_share`).
var<private> probes_bent: vec3<f32> = vec3<f32>(0.0);

// How open to the sky the surface `surroundings` is lighting stands, by
// the weather field (`sky_open`'s y), for the baked probes around it
// (`probe_agrees`); below 0 where that isn't known (no field, or a traced
// hit's light).
var<private> probe_point_open: f32 = -1.0;

// How open to the sky the weather field says `p` is, by the one cell it's
// in (the near field's, else the far field's): below 0 where neither
// knows. One read, not `weather_exposure_at`'s blend: it's asked for each
// of a volume's eight probes round a pixel, and a second blend in the
// scene shader ran lavapipe's compiler out of memory. A probe in a wall's
// cell (walls are thinner than a cell) may stand on either side of it, so
// it's judged by the most open cell beside it: a street's probe in a
// house's outside wall is the street's, one in a wall between two rooms
// theirs. One over the wall's top is in the open. A rise in the ground
// (a bank, a hillside) is a wall's cell to the field too: the yard
// beside Overgrown Street's HouseFarWest is, and the street's brightest
// probe there stood a little over it. Until 2026-12-25 a probe in a wall's cell was trusted whatever
// it saw, and the brightest of the street's probes round the back wall of
// Overgrown Street's HouseFarWest stood in one (the PC's probe readout,
// `which_probes_light_a_point`).
fn field_cell_open(p: vec3<f32>) -> f32 {
    let size = i32(frame.weather_bounds.w);
    let grid = floor((p.xz - frame.weather_bounds.xy) / frame.weather_bounds.z);
    if all(grid >= vec2<f32>(0.0)) && all(grid < vec2<f32>(f32(size))) {
        return field_open_or_beside(0u, vec2<i32>(grid), size, p.y);
    }
    let far = frame.weather_far;
    if far.z <= 0.0 || far.w <= 0.0 {
        return -1.0;
    }
    let far_size = i32(far.w);
    let far_grid = floor((p.xz - far.xy) / far.z);
    if any(far_grid < vec2<f32>(0.0)) || any(far_grid >= vec2<f32>(f32(far_size))) {
        return -1.0;
    }
    return field_open_or_beside(weather_far_first(), vec2<i32>(far_grid), far_size, p.y);
}

// `field_cell_open` in one field (its cells from `first`, `size` across):
// cell `at`'s openness `y` high, or for a wall's cell the most open of the
// four beside it that aren't walls (below 0 if all are).
fn field_open_or_beside(first: u32, at: vec2<i32>, size: i32, y: f32) -> f32 {
    let cell = weather_field[first + u32(clamp(at.y, 0, size - 1) * size + clamp(at.x, 0, size - 1))];
    if !weather_cell_solid(cell) {
        return weather_cell_open(cell, y);
    }
    // Over the wall's top (or a bank's: the field takes a slope standing
    // over the ground round it for a wall), the sky.
    let over = smoothstep(cell.x - 0.6, cell.x - 0.1, y);
    var most = select(-1.0, over, over > 0.0);
    for (var side = 0; side < 4; side++) {
        let way = select(vec2<i32>(select(-1, 1, side == 1), 0), vec2<i32>(0, select(-1, 1, side == 3)), side >= 2);
        let beside = clamp(at + way, vec2<i32>(0), vec2<i32>(size - 1));
        let next = weather_field[first + u32(beside.y * size + beside.x)];
        if !weather_cell_solid(next) {
            most = max(most, weather_cell_open(next, y));
        }
    }
    return most;
}

// How far a baked probe at `probe` (world space) can be trusted to light
// the surface `surroundings` is lighting, 0 to 1, by the weather field: a
// probe out in the open can't see a room under a roof beside it, nor one
// in a room the street outside. A baked probe knows nothing of what it
// sees (ray traced GI's do, `probe_visibility`), and a street's volume is
// baked with probes every few units through its houses: Overgrown Street's
// rooms were lit as the street outside them, five times as bright as
// without the volume, and as ray traced GI lit them (PC walk into a house,
// 2026-12-25). What it can't be trusted for is doubted, and goes to the
// sky the field lets in, as a hidden probe's does.
const PROBES_FIELD_AGREE: vec2<f32> = vec2<f32>(0.25, 0.75);
fn probe_agrees(probe: vec3<f32>) -> f32 {
    if probe_point_open < 0.0 {
        return 1.0;
    }
    let open = field_cell_open(probe);
    if open < 0.0 {
        return 1.0;
    }
    return 1.0 - smoothstep(PROBES_FIELD_AGREE.x, PROBES_FIELD_AGREE.y,
        abs(open - probe_point_open));
}

// `surrounding_parts`, weighing each probe by its visibility only if
// `seen` (and ray traced GI keeps it).
fn surrounding_parts_seen(position: vec3<f32>, n: vec3<f32>, d: vec3<f32>, seen: bool) -> ProbeLight {
    var color = vec3<f32>(0.0);
    var toward = vec3<f32>(0.0);
    var left = 1.0;
    var doubted = 0.0;
    coarse_facing = vec3<f32>(0.0);
    coarse_toward = vec3<f32>(0.0);
    coarse_share = 0.0;
    probes_bent = vec3<f32>(0.0);
    let count = min(frame.light_probes.x, MAX_VOLUMES);
    let visibility = select(0u, frame.light_probes.z, seen);
    for (var i = 0u; i < count; i++) {
        let volume = frame.volumes[i];
        let p = vec4<f32>(position, 1.0);
        let local = vec3<f32>(dot(volume.to_box[0], p), dot(volume.to_box[1], p), dot(volume.to_box[2], p));
        let half_size = volume.extent.xyz;
        let inside = min(min(half_size.x - abs(local.x), half_size.y - abs(local.y)), half_size.z - abs(local.z));
        if inside <= 0.0 {
            continue;
        }
        // Where it is in the grid, in probes: between the two probes nearest
        // it along each axis, held at the outermost ones near the faces.
        let counts = vec3<f32>(volume.grid.xyz);
        let cell = clamp((local / (2.0 * half_size) + 0.5) * counts - 0.5, vec3<f32>(0.0), counts - 1.0);
        let low = vec3<u32>(floor(cell));
        let high = min(low + 1u, volume.grid.xyz - 1u);
        let t = cell - floor(cell);
        // The surface's facing in the box's own space, and its probes'
        // spacing, for their visibility.
        let local_n = vec3<f32>(dot(volume.to_box[0].xyz, n), dot(volume.to_box[1].xyz, n),
            dot(volume.to_box[2].xyz, n));
        let spacing = probe_spacing(volume);
        let to_world = mat3x3<f32>(volume.to_box[0].xyz, volume.to_box[1].xyz, volume.to_box[2].xyz);
        var c0 = vec3<f32>(0.0);
        var c1 = vec3<f32>(0.0);
        var c2 = vec3<f32>(0.0);
        var c3 = vec3<f32>(0.0);
        // A probe left out (its first w over a half: 1 for one baked
        // inside a solid, R18.2; 2 for one inside something by ray traced
        // GI's rays, or not traced yet) gives its share to the others.
        var valid = 0.0;
        // How much of the probes around it (by their shares) can see it,
        // and their shares in all (`PROBES_SEEN_TRUSTED`).
        var seen_share = 0.0;
        var whole_share = 0.0;
        for (var corner = 0u; corner < 8u; corner++) {
            let far = vec3<bool>((corner & 1u) != 0u, (corner & 2u) != 0u, (corner & 4u) != 0u);
            let at = select(low, high, far);
            let shares = select(1.0 - t, t, far);
            let index = at.x + volume.grid.x * (at.y + volume.grid.y * at.z);
            let probe = 4u * (volume.grid.w + index);
            let first = light_probes[probe];
            let second = light_probes[probe + 1u];
            let third = light_probes[probe + 2u];
            let usable = shares.x * shares.y * shares.z * select(1.0, 0.0, first.w > 0.5);
            var share = usable;
            whole_share += usable;
            var sees = 1.0;
            // Ray traced GI's rays found how far it sees (its third w is 1).
            if share > 0.0 && visibility != 0u && third.w > 0.5 {
                let vis = visibility + PROBE_SEEN_ENTRIES * (volume.grid.w + index);
                let moved = probe_moved(vis);
                let local_moved = vec3<f32>(dot(volume.to_box[0].xyz, moved),
                    dot(volume.to_box[1].xyz, moved), dot(volume.to_box[2].xyz, moved));
                let at_probe = ((vec3<f32>(at) + 0.5) / counts - 0.5) * 2.0 * half_size + local_moved;
                let weighed = probe_visibility(at_probe, local, local_n, spacing, to_world, vis);
                share *= weighed.x;
                sees = weighed.y;
            } else if share > 0.0 && probe_point_open >= 0.0 {
                // A baked probe (or one GI hasn't traced): by the field.
                let at_probe = ((vec3<f32>(at) + 0.5) / counts - 0.5) * 2.0 * half_size;
                let offset = vec3<f32>(volume.to_box[0].w, volume.to_box[1].w, volume.to_box[2].w);
                let agrees = probe_agrees(to_world * (at_probe - offset));
                share *= agrees;
                sees = agrees;
            }
            seen_share += usable * sees;
            valid += share;
            c0 += share * first.rgb;
            c1 += share * second.rgb;
            c2 += share * third.rgb;
            c3 += share * light_probes[probe + 3u].rgb;
            // The sky's share follows the sky drawn now, unless real-time
            // or ray traced GI traced the probe again (its second w is 1).
            if volume.sky.w > 0.5 && second.w < 0.5 {
                let sky = 4u * (volume.sky_first.x + index);
                let scaled = share * volume.sky.xyz;
                c0 += scaled * light_probes[sky].rgb;
                c1 += scaled * light_probes[sky + 1u].rgb;
                c2 += scaled * light_probes[sky + 2u].rgb;
                c3 += scaled * light_probes[sky + 3u].rgb;
            }
        }
        // All eight left out: what's around the volume lights it. (All
        // eight hidden from it by what they see is another matter: that
        // light can't reach it, `PROBES_SEEN_TRUSTED`.)
        if whole_share <= 0.0001 {
            continue;
        }
        let weight = left * smoothstep(0.0, 1.0, inside / max(volume.extent.w, 0.001));
        let trusted = smoothstep(PROBES_SEEN_TRUSTED.x, PROBES_SEEN_TRUSTED.y,
            seen_share / whole_share);
        if valid > 1e-6 {
            let light = (c0 * 0.282095 + (c1 * n.y + c2 * n.z + c3 * n.x) * 0.488603) / valid;
            color += weight * trusted * max(light, vec3<f32>(0.0));
            let along = (c0 * 0.282095 + (c1 * d.y + c2 * d.z + c3 * d.x) * 0.488603) / valid;
            toward += weight * trusted * max(along, vec3<f32>(0.0));
            let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
            probes_bent += weight * trusted
                * vec3<f32>(dot(c3, luma), dot(c1, luma), dot(c2, luma)) / valid;
            doubted += weight * (1.0 - trusted);
            if spacing > PROBES_FIELD_FINER {
                coarse_facing += weight * trusted * max(light, vec3<f32>(0.0));
                coarse_toward += weight * trusted * max(along, vec3<f32>(0.0));
                coarse_share += weight * trusted;
            }
        } else {
            doubted += weight;
        }
        left -= weight;
        if left <= 0.001 {
            break;
        }
    }
    return ProbeLight(color, toward, left, doubted);
}

// The diffuse light around a surface, and how much of the open sky's
// light reaches it from the way it reflects. The sky's image and the
// camera's reflection probe don't know what stands over a surface (a
// forest's canopy: painted trees aren't in the camera's probe), but the
// light probes do (ray traced GI's, or baked ones): where they say a
// surface gets a tenth of the open sky's light from about the way it
// reflects, it sees about a tenth of the sky in its reflection too.
// Without that, a shaded forest floor or leaf took more of the grey sky in
// its reflection than its own color in diffuse light, and the shade went
// colorless. (Reflections evened out by the light around, as Lagarde and
// Zanuttini 2012 normalize local cubemaps.) The probes' light is soft, so
// it counts fully only from `SKY_SEEN_ROUGHNESS.y` on: a smooth surface's
// sharp reflection is left to the rays, the screen and the probes' boxes.
const SKY_SEEN_ROUGHNESS: vec2<f32> = vec2<f32>(0.15, 0.45);
struct Surroundings {
    // What `surrounding_diffuse` gives (the flat ambient light included).
    light: vec3<f32>,
    // The flat ambient light reaching it (`open_ambient`), for what it
    // reflects.
    ambient: vec3<f32>,
    // By brightness, how much of the open sky's light reaches it from
    // about the way it reflects (0 to 1); 1 where no light probe covers it.
    sky_seen: f32,
    // About the way it reflects (`dominant`).
    toward: vec3<f32>,
    // The light probes' light from there, and 1 where they give any.
    toward_light: vec3<f32>,
    probed: f32,
}

// The middle of the light a surface facing `n` of `roughness` reflects
// along `r`: the mirror's way when smooth, leaning to `n` as it roughens
// (Lagarde and de Rousiers 2014).
fn dominant(n: vec3<f32>, r: vec3<f32>, roughness: f32) -> vec3<f32> {
    let a = roughness * roughness;
    return normalize(mix(n, r, (1.0 - a) * (sqrt(1.0 - a) + a)));
}

// What lights a surface at `position` facing `n` (`light`) and how much of
// the sky it sees reflecting along `r` at `roughness`.
fn surroundings(position: vec3<f32>, n: vec3<f32>, r: vec3<f32>, roughness: f32,
    environment: f32) -> Surroundings {
    let toward = dominant(n, r, roughness);
    // The sky's share, less what a roof over it hides, and what the probes
    // doubted where nothing is over it (`sky_open`); read first, for the
    // baked probes to be weighed by (`probe_agrees`).
    let roofs = sky_open(position, n);
    probe_point_open = select(-1.0, roofs.y, weather_field_on());
    let parts = surrounding_parts(position, n, toward);
    probe_point_open = -1.0;
    surface_sky_open = select(1.0, roofs.y, weather_field_on());
    surface_roofs = roofs;
    let open = parts.left * roofs.x + parts.doubted * roofs.y;
    let ambient = open_ambient(open);
    // Coarse probes give no more than the open sky the field lets in
    // would, for their share: one stood in the open beside a wall under an
    // eave lit it as the open, and with ray traced GI the house's shaded
    // walls brightened by a quarter from 24 units out, where the camera's
    // 12-unit grid takes over (player test
    // `a_shaded_wall_keeps_its_brightness_from_near_to_far`). Light they
    // already darkened (a probe that is under the roof) is kept: each
    // light is taken away once. Where there's no field, as they give it.
    let held = select(0.0, coarse_share, weather_field_on());
    let sky_facing = environment * sky_diffuse(n);
    let facing = parts.facing - max(select(vec3<f32>(0.0), coarse_facing, held > 0.0)
        - held * (roofs.y * sky_facing + frame.ambient.rgb), vec3<f32>(0.0));
    // Where no probe says what lights it, the sun's light bounced in under
    // the crowns round it, as open to the sky as it is (none in a room).
    let under_crowns = parts.left * roofs.y * canopy_bounce(position, n, exposure_canopy);
    // And the light bounced round the room it's in, where no probe says.
    let in_room = parts.left * room_bounce(position, n, environment);
    let light = facing + open * sky_facing + ambient + under_crowns + in_room;
    if parts.left >= 0.999 {
        return Surroundings(light, ambient, open, toward, vec3<f32>(0.0), 0.0);
    }
    let sky = environment * sky_diffuse(toward);
    let toward_parts = parts.toward - max(select(vec3<f32>(0.0), coarse_toward, held > 0.0)
        - held * (roofs.y * sky + frame.ambient.rgb), vec3<f32>(0.0));
    let toward_light = toward_parts + open * sky;
    let counts = smoothstep(SKY_SEEN_ROUGHNESS.x, SKY_SEEN_ROUGHNESS.y, roughness);
    // The probes' light from about the way it reflects is what a whole
    // hemisphere round that way takes in, wider than a reflection's lobe:
    // no more than the lobe sees of the open sky by cones
    // (`sky_cone_share`), the way to the sky being where the probes' light
    // comes from, and the sky's share of the light facing `n` how wide it
    // is.
    let bent = probes_bent + open * environment * sky_first_band();
    let visible = seen_share(facing + open * sky_facing, sky_facing);
    let cone = sky_cone_share(bent, visible, roughness, toward, n);
    // A smooth surface's reflection is too sharp for the probes, so under a
    // roof it sees the sky the roofs let in (`sky_open`): until 2026-12-24
    // all of it, and glossy walls in a closed room mirrored a blue sky.
    let seen = mix(roofs.x, min(seen_share(toward_light, sky), cone), counts);
    return Surroundings(light, ambient, seen, toward, toward_light, counts);
}

// Which way the sky's light comes from most: its first band, by
// brightness, as x, y and z (`sky_irradiance`'s order is y, z, x).
fn sky_first_band() -> vec3<f32> {
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    return vec3<f32>(dot(frame.sky_light[3].rgb, luma), dot(frame.sky_light[1].rgb, luma),
        dot(frame.sky_light[2].rgb, luma));
}

// How much of the open sky a reflection of `roughness` about `toward` sees
// from a surface facing `n` that sees `visible` of the sky's light, most
// of it from about the way `bent` (unnormalized): the overlap of two cones,
// the open sky's round `bent` (as wide as `visible` makes it, the cosine
// weighted share of a cone being the square of its half angle's sine) and
// the reflection's lobe round `toward` (narrower as it's smoother), over
// what of the lobe the whole sky over `n` would leave it (Jimenez et al.
// 2016, "Practical Real-Time Strategies for Accurate Indirect Occlusion",
// specular occlusion; the cones' overlap after Oat and Sander 2007,
// "Ambient Aperture Lighting"). A rough floor under a roof, 3.5 units in
// from its edge, reflected 0.38 of the sky's light with ray traced GI's
// probes, all of it from the light they'd have from the whole hemisphere
// round the way it reflects (the 3-unit probes can't hold more than that
// in their first band); its lobe, toward the roof's middle, sees about
// 0.18 (a Monte Carlo estimate of the scene), the cones about 0.17. That
// shows mostly where a hidden probe's light used to darken it: before the
// probes' visibility (2026-12-22), the floor's took half its light from
// the probes under it (renderer/tests/screen_reflections.rs
// `light_probes_shade_the_sky_a_roof_hides_in_reflections`). It only ever
// takes light away (`surroundings` takes the smaller), so no wall lets
// more through.
fn sky_cone_share(bent: vec3<f32>, visible: f32, roughness: f32, toward: vec3<f32>,
    n: vec3<f32>) -> f32 {
    let length_bent = length(bent);
    if length_bent <= 1e-6 || visible >= 1.0 {
        return 1.0;
    }
    let open_cos = sqrt(saturate(1.0 - visible));
    let lobe_cos = exp2(-3.321928 * roughness * roughness);
    let whole = cones_overlap(0.0, lobe_cos, dot(n, toward));
    if whole <= 1e-5 {
        return 1.0;
    }
    return saturate(cones_overlap(open_cos, lobe_cos, dot(bent / length_bent, toward)) / whole);
}

// How much two cones round the sphere share, as `1 - cos` of a cone that
// size (a cone's solid angle over 2 pi): of half angles whose cosines are
// `a` and `b`, their middles `between` (cosine) apart. Where one is
// inside the other, the smaller; where they meet, smoothly less to none
// (Oat and Sander 2007).
fn cones_overlap(a: f32, b: f32, between: f32) -> f32 {
    let wide_a = acos(clamp(a, -1.0, 1.0));
    let wide_b = acos(clamp(b, -1.0, 1.0));
    let apart = acos(clamp(between, -1.0, 1.0));
    let smaller = 1.0 - max(a, b);
    if min(wide_a, wide_b) <= max(wide_a, wide_b) - apart {
        return smaller;
    }
    if wide_a + wide_b <= apart {
        return 0.0;
    }
    let differ = abs(wide_a - wide_b);
    let x = 1.0 - saturate((apart - differ) / max(wide_a + wide_b - differ, 1e-4));
    return x * x * (3.0 - 2.0 * x) * smaller;
}

// The sun's light that reaches a surface facing `n` under plants' crowns
// (`canopy`, the field's share of the ground under them round it) by
// bouncing off the sunlit ground between them and through their leaves,
// divided by pi as `surroundings` gives light (2026-12-25, Taiga's forest
// with ray traced GI off: the shade under the pines took only the sky's
// blue light and screen-space GI's short reach, a cool blue-grey at
// 20/26/34 where a real forest floor's shade is lit warmer by the sunlit
// floor round it). Nothing carried that light in without ray traced GI or
// baked probes, so `surroundings` adds it only where neither does
// (`ProbeLight::left`), and as open to the sky as the field says (0
// in a roofed room or a cave beside the trees).
//
// The ground's share in the sun is what the crowns leave, `1 - canopy`; it
// gives back `CANOPY_LITTER` (needle and leaf litter) of the sun on it,
// through the clouds over the surface, which a surface sees mostly from
// below and the side (a trunk, a wall), and a floor facing up from the
// crowns' undersides (`CANOPY_FLOOR_SHARE`). The crowns scatter
// `CANOPY_THROUGH` of the sun on them down, green (what their leaves let
// through and what they reflect toward the ground: a leaf passes and
// reflects about a tenth each), from above; under a dense canopy this is
// most of the lift, as in a real forest's green-shifted shade. All of it times
// `frame.screen_gi.y` (renderer/lighting.rs `canopy_bounce_strength`; 0
// turns it off) and fading in with the canopy, so it has no edge at a
// crown's rim, a probe volume's or the field's. It follows the sun: none
// once it's set, little under a heavy cloud, as warm as the sun's light
// at sunset. It's light from past screen-space GI's reach: that one adds
// what the surface's own occlusion hides, which this light is darkened by
// like the sky's.
const CANOPY_LITTER: vec3<f32> = vec3<f32>(0.17, 0.13, 0.09);
const CANOPY_FLOOR_SHARE: f32 = 0.3;
const CANOPY_THROUGH: vec3<f32> = vec3<f32>(0.08, 0.12, 0.05);
fn canopy_bounce(position: vec3<f32>, n: vec3<f32>, canopy: f32) -> vec3<f32> {
    let sun = frame.sun_direction.xyz;
    let strength = frame.screen_gi.y;
    if canopy <= 0.001 || strength <= 0.0 || sun.y <= 0.0 {
        return vec3<f32>(0.0);
    }
    let on_ground = frame.sun_radiance.rgb * sun.y * cloud_shadow(frame.clouds, position, sun);
    let from_below = max(0.5 - 0.5 * n.y, CANOPY_FLOOR_SHARE);
    let bounced = on_ground * CANOPY_LITTER * (1.0 - canopy) * from_below;
    let through = on_ground * CANOPY_THROUGH * canopy * (0.5 + 0.5 * n.y);
    return strength * smoothstep(0.0, 0.25, canopy) * (bounced + through) / PI;
}

// The daylight and lamplight bounced round the room a surface at
// `position` facing `n` is in (`Frame::room_light`, `DrawList::room_light`;
// scene's room_light.rs works it out), divided by pi as `surroundings`
// gives light. Each cell of the field holds what its room's surfaces take
// of the sky's light on open ground (times `sky_diffuse` straight up and
// `environment`, as the sky's own light), of the sun's square to it
// (through the clouds over the surface) and the lamps' light, and the
// room's floor and ceiling. It's read a little way out from the surface
// (`ROOM_LOOK_OUT`), where the air it faces is: the outside face of a
// wall reads the cell outside (no room), its inside face the room's, a
// ceiling the room under it and the floor over it the storey above
// (none, past the room's ceiling). Between cells it's blended, the cells
// in no room giving none, so it falls off toward walls and has no edge
// at a doorway. Where ray traced GI or light probes say what lights a
// surface, `surroundings` takes theirs in its place.
const ROOM_LOOK_OUT: f32 = 0.75;
fn room_bounce(position: vec3<f32>, n: vec3<f32>, environment: f32) -> vec3<f32> {
    let first = frame.room_light.x;
    if first < 0.5 {
        return vec3<f32>(0.0);
    }
    let size = frame.room_light.y;
    let q = position + n * ROOM_LOOK_OUT;
    let at = vec2<f32>(q.x - frame.room_light.z, q.z - frame.room_light.w) - 0.5;
    let base = floor(at);
    let f = at - base;
    var sky = vec3<f32>(0.0);
    var sun = vec3<f32>(0.0);
    var lamps = vec3<f32>(0.0);
    var found = false;
    for (var corner = 0u; corner < 4u; corner++) {
        let c = base + vec2<f32>(f32(corner & 1u), f32(corner >> 1u));
        if c.x < 0.0 || c.y < 0.0 || c.x >= size || c.y >= size {
            continue;
        }
        let index = u32(first) + 3u * u32(c.y * size + c.x);
        let a = weather_field[index];
        if a.w > 1.0e8 {
            continue;
        }
        let b = weather_field[index + 1u];
        let inside = smoothstep(a.w - 0.4, a.w - 0.1, q.y)
            * (1.0 - smoothstep(b.w + 0.1, b.w + 0.4, q.y));
        let w = select(1.0 - f.x, f.x, (corner & 1u) == 1u)
            * select(1.0 - f.y, f.y, (corner >> 1u) == 1u) * inside;
        if w <= 0.0 {
            continue;
        }
        found = true;
        sky += w * a.rgb;
        sun += w * b.rgb;
        lamps += w * weather_field[index + 2u].rgb;
    }
    if !found {
        return vec3<f32>(0.0);
    }
    let toward_sun = frame.sun_direction.xyz;
    var sunlight = vec3<f32>(0.0);
    if toward_sun.y > 0.0 {
        sunlight = frame.sun_radiance.rgb * cloud_shadow(frame.clouds, position, toward_sun);
    }
    let from_sky = environment * sky_diffuse(vec3<f32>(0.0, 1.0, 0.0)) * PI;
    return (sky * from_sky + sun * sunlight + lamps) / PI;
}

// Surroundings that change nothing: all the sky seen, no probes.
fn open_surroundings() -> Surroundings {
    return Surroundings(vec3<f32>(0.0), frame.ambient.rgb, 1.0, vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(0.0), 0.0);
}

// How much of `whole` light `light` is, by brightness, 0 to 1 (1 when
// `whole` is dark).
fn seen_share(light: vec3<f32>, whole: vec3<f32>) -> f32 {
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    let most = dot(whole, luma);
    if most <= 1e-6 {
        return 1.0;
    }
    return saturate(dot(light, luma) / most);
}

// What a surface at `position` of `roughness` reflects looking along
// `dir`: each reflection probe whose box it's inside, read where the
// reflection leaves the box (so near walls line up with the real ones:
// parallax-corrected), fading in over the probe's blend distance from its
// faces. Smaller boxes come first and the bigger ones and then the sky
// (times the environment intensity) fill what they leave.
fn reflected(position: vec3<f32>, dir: vec3<f32>, roughness: f32, environment: f32) -> vec3<f32> {
    return reflected_open(position, dir, roughness, environment, 1.0, open_surroundings());
}

// `reflected`, with only `open` of the sky's share seen (`sky_open_along`),
// and no more than the light probes say reaches the surface
// (`around.sky_seen`): the rest is something standing in the way, which
// gives back what a dark surface lit by the light around does
// (`SKY_BLOCKED_ALBEDO`). Each reflection probe is evened out the same
// way, by the light around against its own blurriest level there: the
// camera's own, which leaves out painted plants, and a baked one, which
// saw only what its middle sees (a room inside a street's probe isn't in
// its bake).
fn reflected_open(position: vec3<f32>, dir: vec3<f32>, roughness: f32, environment: f32,
    open: f32, around: Surroundings) -> vec3<f32> {
    var color = vec3<f32>(0.0);
    var left = 1.0;
    let count = min(frame.reflection_probes.x, MAX_PROBES);
    for (var i = 0u; i < count; i++) {
        let probe = frame.probes[i];
        let p = vec4<f32>(position, 1.0);
        let local = vec3<f32>(dot(probe.to_box[0], p), dot(probe.to_box[1], p), dot(probe.to_box[2], p));
        let half_size = probe.extent.xyz;
        let inside = min(min(half_size.x - abs(local.x), half_size.y - abs(local.y)), half_size.z - abs(local.z));
        if inside <= 0.0 {
            continue;
        }
        let weight = left * smoothstep(0.0, 1.0, inside / max(probe.extent.w, 0.001));
        // The reflection in the box's own space, and how far along it each
        // pair of faces is: the nearer face it's heading for leaves first.
        let d = vec3<f32>(
            dot(probe.to_box[0].xyz, dir),
            dot(probe.to_box[1].xyz, dir),
            dot(probe.to_box[2].xyz, dir),
        );
        let safe = select(d, vec3<f32>(1e-6), abs(d) < vec3<f32>(1e-6));
        let exits = (sign(safe) * half_size - local) / safe;
        let hit = local + d * min(min(exits.x, exits.y), exits.z);
        // From the box's middle, where it was baked, back in world space.
        let toward = probe.to_box[0].xyz * hit.x + probe.to_box[1].xyz * hit.y + probe.to_box[2].xyz * hit.z;
        let level = roughness * frame.environment.y;
        var seen = textureSampleLevel(probe_maps, environment_sampler, toward, i32(probe.layer.x), level).rgb;
        // Evened out by the light around (the camera's own probe, and a
        // baked one: a street's probe holding whole houses would make
        // every room inside them reflect the street).
        if around.probed > 0.0 {
            let captured = textureSampleLevel(probe_maps, environment_sampler, around.toward,
                i32(probe.layer.x), frame.environment.y).rgb;
            seen *= mix(1.0, seen_share(around.toward_light, captured), around.probed);
        }
        color += weight * seen;
        left -= weight;
        if left <= 0.001 {
            break;
        }
    }
    let sky = environment * sky_mirrored(dir, roughness);
    let sky_open = min(open, around.sky_seen);
    if sky_open >= 1.0 {
        return color + left * sky;
    }
    // What's over it, lit by the sky (where a roof hides the sky, by what
    // of it gets in: `sky_seen`).
    var lit_by = environment * sky_diffuse(vec3<f32>(0.0, 1.0, 0.0)) * around.sky_seen;
    if around.probed > 0.0 {
        lit_by = around.toward_light;
    }
    let blocked = SKY_BLOCKED_ALBEDO * (around.ambient + lit_by);
    return color + left * mix(blocked, sky, sky_open);
}

// What stands over a reflection and hides the sky from it (a canopy, an
// eave) is taken to be this dark: leaves and undersides, lit by the sky.
const SKY_BLOCKED_ALBEDO: f32 = 0.12;
// How far along a reflection (units) the shadow maps are asked whether
// something stands over it, and how much of the sky a way that's under
// something all along loses.
const SKY_OPEN_STEPS: vec4<f32> = vec4<f32>(1.5, 4.0, 9.0, 20.0);
// What each point counts for: the nearest most, since what stands right
// over a surface hides the most of its sky, and further points may have
// passed out from under it, or through it.
const SKY_OPEN_WEIGHTS: vec4<f32> = vec4<f32>(0.35, 0.3, 0.2, 0.15);
const SKY_OPEN_SHADE: f32 = 0.9;

// How open the sky over `p` is by the shadow maps: 0 where something stands
// close over it on the way toward the sun (a canopy, an eave: nearer than
// SKY_BLOCKER.x units along that way), 1 where nothing does or what does
// is SKY_BLOCKER.y units or more away (a tree whose long shadow falls on
// open ground hides the sun from it, not the sky), and 1 where no cascade
// reaches. One read of the nearest cascade covering it.
const SKY_BLOCKER: vec2<f32> = vec2<f32>(10.0, 35.0);
fn sky_over(p: vec3<f32>) -> f32 {
    let count = u32(frame.shadow.z);
    for (var i = 0u; i < count; i++) {
        let light = frame.cascades[i] * vec4<f32>(p, 1.0);
        let uv = vec2<f32>(light.x * 0.5 + 0.5, 0.5 - light.y * 0.5);
        if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || light.z > 1.0 || light.z < 0.0 {
            continue;
        }
        let size = textureDimensions(shadow_map).x;
        let texel = min(vec2<u32>(uv * f32(size)), vec2<u32>(size - 1u));
        let stored = textureLoad(shadow_map, texel, i32(i), 0);
        // How far toward the sun what stands over it is.
        let over = (light.z - stored) * frame.cascade_depths[i];
        if over <= 2.0 * frame.cascade_texels[i] {
            return 1.0;
        }
        return smoothstep(SKY_BLOCKER.x, SKY_BLOCKER.y, over);
    }
    return 1.0;
}

// How much of the sky a reflection leaving `world_position` along `dir`
// sees (specular occlusion by sky visibility): the sun's shadow maps are
// asked at four points along it whether something stands close over them
// (`sky_over`; the nearest point counting most, `SKY_OPEN_WEIGHTS`), and
// a way that stays under a canopy or an eave sees little of the sky. A way
// heading down sees the ground's part of the sky anyway, and with no
// shadow maps all of it is seen. Only while screen-space reflections are
// drawn (`frame.ray_reflections.w`).
fn sky_open_along(world_position: vec3<f32>, dir: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let upward = smoothstep(0.0, 0.15, dir.y);
    if frame.shadow.x == 0.0 || upward <= 0.0 {
        return 1.0;
    }
    let jitter = 0.75 + 0.5 * shading_noise(pixel);
    var lit = 0.0;
    for (var k = 0; k < 4; k++) {
        lit += SKY_OPEN_WEIGHTS[k] * sky_over(world_position + dir * (SKY_OPEN_STEPS[k] * jitter));
    }
    // Shadows fade out toward their reach, and so does this.
    let reach = frame.shadow.w;
    let fade = 1.0 - smoothstep(reach * 0.8, reach, distance(frame.camera_position.xyz, world_position));
    return 1.0 - SKY_OPEN_SHADE * upward * fade * (1.0 - lit);
}

// How much of the sky a surface among trees sees mirrored along `dir`,
// by the weather field's canopy (the share of each cell under a plant's
// crown, `weather_field_sample`). A smooth surface's mirror is narrow: it
// sees what's along the way it looks, so the canopy is read at the surface
// and at two points along the way across the ground, the nearest counting
// most. A rough one's spreads over most of the sky above it, so what's
// over the surface itself decides (one read). Where the screen's
// reflection found nothing (past the screen's edge, a grazing ray between
// trunks) and no light probe stands (a forest has none), the reflection
// fell back to the open sky: in rain the standing water among the trees of
// Paul's Overgrown Street shone white in the middle distance (2026-12-18),
// and until 2026-12-25 everything rougher than a mirror still did, wet
// leaves, ground, a fallen log's top, in a pale grey sheen (2026-12-25:
// "everything is appearing white off in the distance"). What the crowns
// hide is a canopy's underside, lit as `reflected_open`'s blocked sky is.
// `crown_sky_share` is how much of that a leaf of a crown itself takes
// (`lit_leaf`): a crown's outer leaves are what's over the rest, and see
// the sky. Only with a weather field.
const CANOPY_MIRROR_STEPS: vec3<f32> = vec3<f32>(0.0, 5.0, 14.0);
const CANOPY_MIRROR_WEIGHTS: vec3<f32> = vec3<f32>(0.4, 0.35, 0.25);
const CANOPY_MIRROR_SHADE: f32 = 0.6;
var<private> crown_sky_share: f32 = 1.0;
// How much of the sky the crowns hide from a rough surface under them: a
// canopy has gaps, so `CANOPY_MIRROR_SHADE` (0.9 until 2026-12-25 round 2,
// when the wet forest floor came out 40% darker than dry). A smooth one's
// (standing water) is `CANOPY_MIRROR_SHADE_SMOOTH`, by how glossy it is:
// water among the trees mirroring the gaps' sky shone white. A leaf
// (`lit_leaf`) sets its own, `LEAF_MIRROR_SHADE`: wet leaves mirroring the
// gaps' sky were the pale leaves.
const CANOPY_MIRROR_SHADE_SMOOTH: f32 = 0.9;
var<private> canopy_mirror_shade: f32 = CANOPY_MIRROR_SHADE;
fn sky_open_under_crowns(world_position: vec3<f32>, dir: vec3<f32>, roughness: f32) -> f32 {
    if frame.weather.w <= 0.5 || crown_sky_share <= 0.0 {
        return 1.0;
    }
    let glossy = 1.0 - smoothstep(SKY_SEEN_ROUGHNESS.x, SKY_SEEN_ROUGHNESS.y, roughness);
    var crowns = saturate(weather_field_sample(world_position, true).w);
    if glossy > 0.0 {
        var along = CANOPY_MIRROR_WEIGHTS[0] * crowns;
        for (var k = 1; k < 3; k++) {
            let at = world_position + dir * CANOPY_MIRROR_STEPS[k];
            along += CANOPY_MIRROR_WEIGHTS[k] * saturate(weather_field_sample(at, true).w);
        }
        crowns = mix(crowns, along, glossy);
    }
    let shade = mix(canopy_mirror_shade, max(canopy_mirror_shade, CANOPY_MIRROR_SHADE_SMOOTH), glossy);
    return 1.0 - shade * crowns * crown_sky_share;
}

// The low 16 bits of `bits` as a half float, positive and finite (as
// ray_reflections.wgsl writes them). By hand: `unpack2x16float` needs a
// capability the scene shader doesn't ask every GPU for.
fn half_float(bits: u32) -> f32 {
    let exponent = (bits >> 10u) & 0x1fu;
    let mantissa = bits & 0x3ffu;
    if exponent == 0u {
        return f32(mantissa) * exp2(-24.0);
    }
    return bitcast<f32>(((exponent + 112u) << 23u) | (mantissa << 13u));
}

// What a surface at `world_position` sees reflected along `dir`: the ray
// traced reflection at its `pixel` (RL4) where one was traced for a `solid`
// surface smoother than the cutoff, fading into the reflection probes and
// the sky (`reflected`) toward the cutoff and where it counts less.
fn traced_reflected(
    world_position: vec3<f32>,
    dir: vec3<f32>,
    roughness: f32,
    environment: f32,
    pixel: vec2<f32>,
    solid: bool,
    around: Surroundings,
) -> vec3<f32> {
    // Found on the screen (`frame.ray_reflections.w`): what's off it falls
    // back to the probes and the sky, shaded where something stands over
    // the way the reflection leaves.
    let screen = frame.ray_reflections.w > 0.5;
    var open = 1.0;
    if screen && solid {
        open = sky_open_along(world_position, dir, pixel);
    }
    open = min(open, sky_open_under_crowns(world_position, dir, roughness));
    let probes = reflected_open(world_position, dir, roughness, environment, open, around);
    let cutoff = frame.ray_reflections.x;
    if !solid || roughness >= cutoff {
        return probes;
    }
    let scale = max(u32(frame.ray_reflections.y), 1u);
    let at = vec2<u32>(max(pixel, vec2<f32>(0.0))) / scale;
    let index = at.y * u32(frame.ray_reflections.z) + at.x;
    if index >= arrayLength(&ray_reflections) {
        return probes;
    }
    let packed = ray_reflections[index];
    let rg = vec2<f32>(half_float(packed.x), half_float(packed.x >> 16u));
    let b_weight = vec2<f32>(half_float(packed.y), half_float(packed.y >> 16u));
    // Rays are traced along the mirror's way: they fade into the probes'
    // blur by (1 - roughness / cutoff)². On the screen there's no blur to
    // fade into but the sky's, so they're whole up to over half the cutoff.
    var fade = 1.0 - roughness / cutoff;
    fade *= fade;
    if screen {
        fade = 1.0 - smoothstep(cutoff * 0.55, cutoff, roughness);
    }
    let weight = clamp(b_weight.y, 0.0, 1.0) * fade;
    return mix(probes, vec3<f32>(rg, b_weight.x), weight);
}

// Average specular reflection of light arriving from every direction
// (Karis' analytic approximation). Multiplies the environment's color to
// give what a surface reflects of it.
fn ambient_specular(f0: vec3<f32>, roughness: f32, n_dot_v: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * n_dot_v)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + ab.y;
}

// `ambient_specular` with the light lost between microfacets given back,
// as `specular_energy_at` does for lamps and the sun, but measured by this
// fit's own albedo for a white f0 (ab.x + ab.y): so a white metal of any
// roughness reflects all of an even sky, as it should (a white furnace).
// The Standard model's.
// How much of the sky's and probes' reflection a point with ambient
// `occlusion` keeps (RP3; Lagarde and de Rousiers, "Moving Frostbite to
// PBR", 2014): a smooth surface's reflection is a narrow cone, mostly
// blocked only where the point is deeply occluded or seen edge-on, so it
// keeps more than its diffuse light; a rough one's is as wide as its
// diffuse light and keeps as much.
fn specular_occlusion(n_dot_v: f32, occlusion: f32, roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    return saturate(pow(n_dot_v + occlusion, exp2(-16.0 * alpha - 1.0)) - 1.0 + occlusion);
}

fn ambient_specular_whole(f0: vec3<f32>, roughness: f32, n_dot_v: f32) -> vec3<f32> {
    let albedo = clamp(1.0 - 0.55 * roughness, 0.05, 1.0);
    return ambient_specular(f0, roughness, n_dot_v) * (1.0 + f0 * (1.0 / albedo - 1.0));
}

// GGX with one bounce off the microfacets loses the light that bounces
// between them before it leaves, so rough surfaces, rough metals most,
// came out darker than they are: a white roughness-1 metal seen head-on
// reflected under a third of the light reaching it. Scaling the specular
// lobe by 1 + f0 (1 / E - 1), where E is the lobe's single-scattering
// albedo for a white f0, gives that light back (Fdez-Agüera 2019, as
// Filament has it, and as Unity HDRP does); smooth surfaces (E near 1)
// are left as they were. E is `SPECULAR_ALBEDO`: GGX with Smith's
// height-correlated masking, by the cosine to the viewer (columns, 0 to
// 1) and roughness (rows, 0 to 1), integrated over the hemisphere. The
// render test `the_specular_albedo_table_is_ggx_integrated` recomputes it
// and prints it again if it is wrong. The Standard model's sun and lamps
// (`shade`); its sky reflection is made whole by `ambient_specular_whole`,
// and skin, hair, cloth and water keep their own.
const SPECULAR_COLUMNS: u32 = 16u;
const SPECULAR_ROWS: u32 = 8u;
const SPECULAR_ALBEDO: array<f32, 128> = array<f32, 128>(
    1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000, 1.0000,
    0.8821, 0.9473, 0.9841, 0.9927, 0.9958, 0.9972, 0.9981, 0.9985, 0.9990, 0.9991, 0.9992, 0.9995, 0.9999, 0.9999, 1.0000, 1.0000,
    0.9340, 0.8837, 0.8923, 0.9218, 0.9454, 0.9611, 0.9713, 0.9780, 0.9826, 0.9857, 0.9879, 0.9893, 0.9899, 0.9905, 0.9917, 0.9918,
    0.9537, 0.9113, 0.8762, 0.8655, 0.8688, 0.8783, 0.8894, 0.9012, 0.9134, 0.9235, 0.9315, 0.9384, 0.9442, 0.9491, 0.9531, 0.9564,
    0.9564, 0.9156, 0.8685, 0.8342, 0.8129, 0.8046, 0.8011, 0.8021, 0.8061, 0.8120, 0.8189, 0.8262, 0.8337, 0.8411, 0.8481, 0.8547,
    0.9504, 0.8960, 0.8312, 0.7870, 0.7546, 0.7301, 0.7116, 0.6978, 0.6879, 0.6810, 0.6766, 0.6742, 0.6734, 0.6739, 0.6754, 0.6778,
    0.9387, 0.8607, 0.7775, 0.7200, 0.6751, 0.6388, 0.6087, 0.5834, 0.5620, 0.5437, 0.5279, 0.5143, 0.5025, 0.4923, 0.4835, 0.4758,
    0.9229, 0.8161, 0.7148, 0.6416, 0.5845, 0.5379, 0.4989, 0.4656, 0.4368, 0.4115, 0.3891, 0.3692, 0.3513, 0.3350, 0.3203, 0.3069,
);

// 1 + f0 (1 / E - 1) for a lobe of `roughness` seen at `n_dot_v` (the
// table, read between its entries).
fn specular_energy_at(f0: vec3<f32>, roughness: f32, n_dot_v: f32) -> vec3<f32> {
    let x = clamp(n_dot_v, 0.0, 1.0) * f32(SPECULAR_COLUMNS - 1u);
    let y = clamp(roughness, 0.0, 1.0) * f32(SPECULAR_ROWS - 1u);
    let x0 = min(u32(x), SPECULAR_COLUMNS - 2u);
    let y0 = min(u32(y), SPECULAR_ROWS - 2u);
    let fx = x - f32(x0);
    let fy = y - f32(y0);
    let at = y0 * SPECULAR_COLUMNS + x0;
    let top = mix(SPECULAR_ALBEDO[at], SPECULAR_ALBEDO[at + 1u], fx);
    let bottom = mix(SPECULAR_ALBEDO[at + SPECULAR_COLUMNS],
        SPECULAR_ALBEDO[at + SPECULAR_COLUMNS + 1u], fx);
    let albedo = clamp(mix(top, bottom, fy), 0.05, 1.0);
    return 1.0 + f0 * (1.0 / albedo - 1.0);
}

// How a surface reflects light arriving from direction `l`: the diffuse and
// specular parts together, times the cosine of the angle of arrival, the
// specular part with the light lost between microfacets given back
// (`specular_energy`). Multiply by the light's color to get what the
// surface gives back.
fn shade(
    n: vec3<f32>, v: vec3<f32>, l: vec3<f32>,
    base_color: vec3<f32>, metalness: f32, roughness: f32, f0: vec3<f32>,
) -> vec3<f32> {
    let energy = specular_energy_at(f0, roughness, max(dot(n, v), 0.0001));
    let lit = shade_lobes(n, v, l, base_color, metalness, roughness, f0, energy);
    if snow_sheen_share <= 0.0 {
        return lit;
    }
    let slant = 1.0 - saturate(dot(n, v));
    return lit + shade_specular(n, v, l, SNOW_SHEEN_ROUGHNESS, vec3<f32>(SNOW_SHEEN))
        * (snow_sheen_share * slant * slant);
}

// How much of the surface being lit is snow, for its broad second lobe
// (`SNOW_SHEEN`), which `shade` adds to each light's: set by
// `light_surface_low` and `light_ground` round their `shade_surface`, 0
// everywhere else.
var<private> snow_sheen_share: f32 = 0.0;

// `shade` without its energy compensation, as the cloth model has it, so
// garments draw as they were fitted.
fn shade_single(
    n: vec3<f32>, v: vec3<f32>, l: vec3<f32>,
    base_color: vec3<f32>, metalness: f32, roughness: f32, f0: vec3<f32>,
) -> vec3<f32> {
    return shade_lobes(n, v, l, base_color, metalness, roughness, f0, vec3<f32>(1.0));
}

// `shade`, its specular part scaled by `energy`.
fn shade_lobes(
    n: vec3<f32>, v: vec3<f32>, l: vec3<f32>,
    base_color: vec3<f32>, metalness: f32, roughness: f32, f0: vec3<f32>, energy: vec3<f32>,
) -> vec3<f32> {
    let h = normalize(v + l);
    let n_dot_l = max(dot(n, l), 0.0);
    let n_dot_v = max(dot(n, v), 0.0001);
    let n_dot_h = max(dot(n, h), 0.0);
    let v_dot_h = max(dot(v, h), 0.0);
    let fresnel = fresnel_schlick(v_dot_h, f0);
    let specular = distribution_ggx(n_dot_h, roughness) * geometry_smith(n_dot_v, n_dot_l, roughness)
        * fresnel / (4.0 * n_dot_v * n_dot_l + 0.0001) * energy;
    // Light that isn't reflected enters the surface and scatters (metals absorb it).
    let diffuse = (1.0 - fresnel) * (1.0 - metalness) * base_color / PI;
    return (diffuse + specular) * n_dot_l;
}

// The specular part of `shade` alone, times the cosine of the angle of
// arrival: what a see-through surface reflects (`see_through_specular`).
fn shade_specular(
    n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, roughness: f32, f0: vec3<f32>,
) -> vec3<f32> {
    let h = normalize(v + l);
    let n_dot_l = max(dot(n, l), 0.0);
    let n_dot_v = max(dot(n, v), 0.0001);
    return distribution_ggx(max(dot(n, h), 0.0), roughness)
        * geometry_smith(n_dot_v, n_dot_l, roughness)
        * fresnel_schlick(max(dot(v, h), 0.0), f0) / (4.0 * n_dot_v * n_dot_l + 0.0001)
        * specular_energy_at(f0, roughness, n_dot_v) * n_dot_l;
}

// What a see-through surface reflects: the sun's and lamps' highlights
// and the sky's reflection, as `shade_surface` lights them. Its opacity
// fades only the light that enters it, not what bounces off it, so glass
// mostly see-through still shows the sky and the sun's glint, as glass
// does (Unity HDRP's "preserve specular lighting"); `lit_pixel` blends
// this in whole. Worked out apart from `shade_surface`, only for
// see-through pixels, so solid ones pay nothing for it.
fn see_through_specular(
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    n: vec3<f32>,
    pixel: vec2<f32>,
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    occlusion: f32,
    dielectric: vec3<f32>,
) -> vec3<f32> {
    let v = normalize(frame.camera_position.xyz - world_position);
    let n_dot_v = max(dot(n, v), 0.0001);
    let f0 = mix(dielectric, base_color, metalness);
    let sun_light = sun_arrival_parts(world_position, geometric, pixel, false).arrival;
    var reflected = shade_specular(n, v, sun_light.l, roughness, f0) * sun_light.radiance
        * sun_light.visible;
    let lamps = tile_lamps(pixel, world_position);
    var slot = 0u;
    for (var i = 0u; i < lamps.count; i++) {
        let lamp = lamp_arrival(lamps, i, slot, world_position, geometric, pixel, false);
        slot += lamp_slots(lamps, i);
        let light = tile_light(lamps, i);
        if lamp_mirrors_only(light) {
            reflected += catchlight(light, world_position, n, v, roughness, f0);
            continue;
        }
        if lamp.visible <= 0.0 {
            continue;
        }
        if lamp_is_sized(light) {
            // Glass shows a window's or a softbox's reflection where it is.
            let lobes = lamp_lobes(light, lamp_reach(light, world_position), world_position, n, v,
                roughness);
            reflected += shade_specular(n, v, lobes.specular_l, roughness, f0)
                * light.radiance_cone.rgb * (lobes.specular * lamp.visible);
        } else {
            reflected += shade_specular(n, v, lamp.l, roughness, f0) * lamp.radiance * lamp.visible;
        }
    }
    let environment = frame.sky_top.w;
    let reflectance = ambient_specular_whole(f0, roughness, n_dot_v);
    let around = surroundings(world_position, n, reflect(-v, n), roughness, environment);
    return reflected + specular_occlusion(n_dot_v, occlusion, roughness) * reflectance
        * (around.ambient
        + traced_reflected(world_position, reflect(-v, n), roughness, environment, pixel, false,
        around));
}

// The light a surface point gives back toward the camera: the sun (with
// its shadow), the point and spot lights listed for the point's screen
// tile, and the sky. `n` is the shading normal (tipped by any normal map),
// `geometric` the surface's own, `pixel` where it is on screen,
// `occlusion` how much ambient and sky light reaches it (texture maps and
// screen-space ambient occlusion together), `dielectric` how much a
// non-metal reflects head-on (usually 4%), and `solid` whether it's in the
// prepass (see-through surfaces aren't), so contact shadows can fall on it.
// `bumped` says `n` comes from a normal map, so the bumps shadow each other
// as the light grazes them (`bump_shadowing`); a shading normal leaned any
// other way (a leaf's crown, a surface shader's) is lit as it says.
// The weather changes the surface first (`weathered`).
fn light_surface(
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    n: vec3<f32>,
    pixel: vec2<f32>,
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    occlusion: f32,
    dielectric: vec3<f32>,
    solid: bool,
    bumped: bool,
) -> vec3<f32> {
    return light_surface_low(world_position, geometric, n, pixel, base_color, metalness, roughness,
        occlusion, dielectric, solid, bumped, -1.0, true);
}

// `light_surface` for a surface whose own maps say how low it lies here
// (`cavity`, 0 raised to 1 the deepest; below 0 not known), where water
// gathers first when it's wet (`wet_gathered`), if it `pools` at all
// (paint laid over a surface, a projected decal, has only a film: what's
// under it gathers the water).
fn light_surface_low(
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    n: vec3<f32>,
    pixel: vec2<f32>,
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    occlusion: f32,
    dielectric: vec3<f32>,
    solid: bool,
    bumped: bool,
    cavity: f32,
    pools: bool,
) -> vec3<f32> {
    let weather = weathered_lying(world_position, geometric, pools, false, false, cavity, n,
        base_color, metalness, roughness);
    return light_weathered(weather, world_position, geometric, pixel, occlusion, dielectric, solid,
        bumped);
}

// `light_surface_low`'s light, for a surface the weather already changed
// (`weather`, from `weathered_lying`): for what needs to know how much
// snow lies on it too.
fn light_weathered(
    weather: Weathered,
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    pixel: vec2<f32>,
    occlusion: f32,
    dielectric: vec3<f32>,
    solid: bool,
    bumped: bool,
) -> vec3<f32> {
    micro_open = filled_occlusion(micro_open, weather.filled);
    snow_sheen_share = weather.snow;
    let lit = shade_surface(world_position, geometric, weather.normal, pixel, weather.base_color,
        weather.metalness, weather.roughness, filled_occlusion(occlusion, weather.filled),
        dielectric, solid, bumped)
        + snow_glow(weather.snow);
    snow_sheen_share = 0.0;
    return lit;
}

// Light goes into snow, is scattered about inside it and comes out again
// somewhere else, the blue of it going furthest: so snow in shadow isn't
// the grey of a shaded wall, but glows a cold blue with the sky's light
// that fell on the snow around it. `snow` is how much of the surface snow
// covers; this is that light, to add to what the surface reflects. (In the
// sun it's a few parts in a hundred of what the snow gives back.)
const SNOW_GLOW: f32 = 0.12;
const SNOW_GLOW_COLOR: vec3<f32> = vec3<f32>(0.45, 0.7, 1.0);
fn snow_glow(snow: f32) -> vec3<f32> {
    // PHONE INSTEAD: return vec3<f32>(0.0);
    if snow <= 0.0 {
        return vec3<f32>(0.0);
    }
    return snow * SNOW_GLOW * SNOW_GLOW_COLOR * SNOW_COLOR
        * (sky_diffuse(vec3<f32>(0.0, 1.0, 0.0)) * frame.sky_top.w + frame.ambient.rgb);
    // PHONE END
}

// How much darker a soaked porous surface is: water fills its pores, so
// less light scatters back out of it. Smooth, sealed surfaces (paint, glass,
// glazed clay) have no pores to fill and keep WET_SEALED of that change.
const WET_DARKENING: f32 = 0.62;
const WET_SEALED: f32 = 0.4;
// How much deeper a soaked surface's colors are (its saturation, added).
const WET_SATURATION: f32 = 0.45;
// A leaf's waxy skin takes in no water: a wet leaf keeps this share of
// the darkening (`WET_DARKENING`) and is deeper green, not dark.
const WET_LEAF_SOAKS: f32 = 0.35;
// How rough standing water is: a puddle is smooth.
const WET_ROUGHNESS: f32 = 0.08;
// Out of a puddle, a soaked surface keeps this share of its own roughness
// (a film of water fills only its finest bumps), and is never smoother
// than WET_FILM_ROUGHNESS for being wet. Smooth as a puddle everywhere,
// walls, hillsides and bumpy ground mirrored the sky at every glancing
// angle and came out paler wet than dry.
const WET_FILM: f32 = 0.45;
const WET_FILM_ROUGHNESS: f32 = 0.2;
// A coarse surface (bare ground, rough plaster) keeps this share instead:
// the water sinks into it and stands between its grains, and at a glancing
// angle it's the grains that are seen. With the smooth film's share the
// open ground mirrored the whole sky and a wet yard looked iced over.
const WET_FILM_COARSE: f32 = 0.9;
const WET_FILM_COARSE_FROM: vec2<f32> = vec2<f32>(0.45, 0.8);
// The film's shine is seen out to the first distance (units from the
// camera) and gone by the second: a far hillside is rough at the size of
// a pixel however wet its stones are, and shining it drew every ridge and
// gully of a mountain range as a bright line at dusk.
const WET_SHEEN_REACH: vec2<f32> = vec2<f32>(250.0, 900.0);
// The ground is never smoother than this for a film of water. Packed earth
// is smooth enough dry for the film to make a mirror of it, and the sky
// that mirrors comes from the sky's image, which nothing stands in front
// of: a yard shone pale right up to the foot of the house that should
// have darkened it. Its puddles are what mirror.
const WET_FILM_GROUND: f32 = 0.38;
// How deep gathered water must be (its share, `wet_gathered`) to level
// its surface's bumps (the normal map's) altogether, as a puddle does: a
// half-levelled film over the grains glittered pale.
const WET_GATHERED_LEVEL: f32 = 0.5;

// How rough a film of water leaves a surface `roughness` rough, `away`
// units from the camera.
fn weather_film(place: vec2<f32>, up: f32, roughness: f32, away: f32) -> f32 {
    let keep = mix(WET_FILM, WET_FILM_COARSE, smoothstep(WET_FILM_COARSE_FROM.x, WET_FILM_COARSE_FROM.y, roughness));
    var film = min(roughness, max(roughness * keep, WET_FILM_ROUGHNESS));
    // Damp, not glossy, in patches of the level ground (`film_damp`).
    let damp = film_damp(place) * smoothstep(0.6, 0.9, up);
    film = mix(film, max(film, min(roughness, WET_DAMP_ROUGHNESS)), damp);
    return mix(film, roughness, smoothstep(WET_SHEEN_REACH.x, WET_SHEEN_REACH.y, away));
}
// Level ground isn't wet alike all over: the water drains off its crowns
// and stands in its dips, so in patches a few metres across (two octaves
// of the clouds' noise over the world's x and z, so they stay put) its film
// is only damp, as rough as `WET_DAMP_ROUGHNESS` (or its own, if smoother),
// between the glossy wet ground and the puddles. Until 2026-12-19 the
// film was alike everywhere, and a rained-on street mirrored the lamps
// down its whole length like a sheet of glass (Paul, on Midnight Avenue).
// `WET_DAMP` is where in the noise the patches start and are whole.
const WET_DAMP_ROUGHNESS: f32 = 0.65;
const WET_DAMP: vec2<f32> = vec2<f32>(0.42, 0.62);
fn film_damp(place: vec2<f32>) -> f32 {
    let n = 0.65 * cloud_noise2(place * 0.11 + vec2<f32>(17.0, -9.0))
        + 0.35 * cloud_noise2(place * 0.37 + vec2<f32>(-3.0, 23.0));
    return smoothstep(WET_DAMP.x, WET_DAMP.y, n);
}
// Water runs down walls in streaks: between them a wall is this much as wet.
const WET_WALL_DRY: f32 = 0.5;
// Rain is blown in under an eave: a wall is as wet as the open ground this
// many units out from it, times this share. A porch deeper than that keeps
// its wall dry, and so does a room (out from an inside wall is still inside).
const WET_BLOWN: vec2<f32> = vec2<f32>(3.0, 0.85);

// Rain runs down the trunk and stems of a plant from its crown (stemflow):
// a steep surface under a canopy is as wet as it would be in the open,
// though the crown keeps some rain off the level ground under it. `share`
// is the wetness share with the canopy counted (`canopy`), `up` the
// surface's normal's height.
fn stemflow(world_position: vec3<f32>, up: f32, share: f32, ground: bool, canopy: bool) -> f32 {
    if !canopy || abs(up) > 0.6 || frame.weather.x <= 0.0 || share >= 0.99 {
        return share;
    }
    let open = weather_sample_as(world_position, ground, false).x;
    return max(share, open * (1.0 - smoothstep(0.35, 0.6, abs(up))));
}

// The share of the world's wetness at `world_position` on a surface facing
// `n`, given the `share` straight above decides: a wall takes the rain
// blown in from in front of it (`WET_BLOWN`).
fn weather_blown(world_position: vec3<f32>, n: vec3<f32>, share: f32) -> f32 {
    let level = length(n.xz);
    if frame.weather.x <= 0.0 || level < 0.5 || share >= 0.99 {
        return share;
    }
    let out_there = world_position + vec3<f32>(n.x, 0.0, n.z) / level * WET_BLOWN.x;
    let blown = min(weather_sample(out_there).x, 1.0) * WET_BLOWN.y * smoothstep(0.5, 0.8, level);
    return max(share, blown);
}
// The share of level ground under puddles when soaked, and how wet it must
// be for the first of them.
const PUDDLE_COVER: f32 = 0.4;
const PUDDLE_START: f32 = 0.35;
// Far off a puddle is smaller than a pixel, and one that mirrors the sky
// beside one that doesn't only glitters. So from the first distance (units
// from the camera) to the second their edges blur, by up to `PUDDLE_BLUR`
// of what decides them (`weather_puddle_blur`), and their finest ragged
// noise fades: past that the ground holds as much water on average, in a
// blur, not a glitter. They thin out only as the film's shine does
// (`WET_SHEEN_REACH`), hundreds of units off. Until 2026-12-25 they faded
// out from 80 to 150 units, an edge round the camera that moved with it:
// from high up or zoomed out the water stopped in a ring (Paul: "at
// certain angles it can be noticed if the camera is zoomed out").
const PUDDLE_REACH: vec2<f32> = vec2<f32>(40.0, 220.0);
const PUDDLE_BLUR: f32 = 0.12;
// How blurred the puddles are here, from 0 to 1 (`PUDDLE_REACH`): set by
// `weather_wet` before it asks where they lie.
var<private> weather_puddle_blur: f32 = 0.0;
// Raindrops ring the water where they land. Rings are drawn out to the
// first distance (units from the camera) and gone by the second, where
// each is smaller than a pixel.
const DIMPLE_REACH: vec2<f32> = vec2<f32>(28.0, 70.0);
// How far a ring tips the water's surface at most (the tangent of its
// slope), and how much of that shows in a film of water out of a puddle.
const DIMPLE_SLOPE: f32 = 0.55;
const DIMPLE_FILM: f32 = 0.3;

// How much of a puddle lies at `place` (level, in units) at `wetness`:
// water gathers in patches a few units across, which spread and join as
// it gets wetter. None below PUDDLE_START.
fn puddle_at(place: vec2<f32>, wetness: f32) -> f32 {
    return puddle_at_cover(place, wetness, PUDDLE_COVER);
}
// `puddle_at` with `cover` of the ground under them when soaked.
fn puddle_at_cover(place: vec2<f32>, wetness: f32, cover: f32) -> f32 {
    let level = cover * smoothstep(PUDDLE_START, 1.0, wetness);
    if level <= 0.0 {
        return 0.0;
    }
    let lows = 0.65 * cloud_noise2(place * 0.09) + 0.35 * cloud_noise2(place * 0.31 + 17.0);
    // (Blurred about the same middle, so as much is under water.)
    let edge = 0.025 + PUDDLE_BLUR * weather_puddle_blur;
    return 1.0 - smoothstep(level - 0.025 - edge, level - 0.025 + edge, lows);
}

// How much of a puddle lies at `place` on the ground at `wetness`, where
// the ground lies in a hollow `hollow` units deep (`weather_hollows`; below
// 0 for not known, which takes `puddle_at`'s noise patches): water stands
// in the deepest hollows first, PUDDLE_HOLLOW.x deep at the first puddle,
// and in ones down to .y deep when soaked, with ragged edges.
const PUDDLE_HOLLOW: vec2<f32> = vec2<f32>(0.3, 0.05);
fn puddle_in(place: vec2<f32>, wetness: f32, hollow: f32) -> f32 {
    if hollow < 0.0 {
        return puddle_at(place, wetness);
    }
    let rising = smoothstep(PUDDLE_START, 1.0, wetness);
    if rising <= 0.0 {
        return 0.0;
    }
    let needed = mix(PUDDLE_HOLLOW.x, PUDDLE_HOLLOW.y, rising);
    let edge = 0.012 + 0.5 * PUDDLE_BLUR * weather_puddle_blur;
    return smoothstep(needed - edge, needed + edge, puddle_depth(place, hollow));
}
// A hollow's depth with ragged edges: noise a few units and a fraction of
// one across, up to 0.05 units.
fn puddle_depth(place: vec2<f32>, hollow: f32) -> f32 {
    // (The finest octave fades as they blur: past a pixel it only glitters.)
    return hollow + 0.07 * (cloud_noise2(place * 1.7 + 5.0) - 0.5)
        + 0.03 * (1.0 - weather_puddle_blur) * (cloud_noise2(place * 5.3 + 29.0) - 0.5);
}

// Two numbers from 0 to 1 for a cell, the same each time.
fn weather_hash2(cell: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(cloud_hash2(cell), cloud_hash2(cell.yx + vec2<f32>(19.19, 7.31)));
}

// The rings of one sheet of raindrops at `place` (units, level): the ground
// is cut into squares `size` units across, and in each a drop lands `rate`
// times a second, somewhere new each time, as often as `rain` (0 to 1) says.
// Its ring spreads and dies away inside its square. Returns how the ring
// tips the water's surface (x and z, as the tangent of the slope).
fn dimple_sheet(place: vec2<f32>, time: f32, size: f32, rate: f32, seed: f32, rain: f32) -> vec2<f32> {
    let p = place / size + vec2<f32>(seed * 13.7, seed * 5.3);
    let cell = floor(p);
    let within = fract(p) - 0.5;
    // Each square keeps its own beat, so neighbours don't land together.
    let beat = time * rate + cloud_hash2(cell + seed) * 9.0;
    let drop = floor(beat);
    let age = fract(beat);
    let chance = weather_hash2(cell + drop * 0.61 + seed * 3.1);
    if chance.x > rain {
        return vec2<f32>(0.0);
    }
    let centre = (weather_hash2(cell * 1.7 + drop * 0.37 + seed) - 0.5) * 0.4;
    let outward = within - centre;
    let away = length(outward);
    // The ring reaches 0.3 of the square, so it never crosses its edge.
    let across = (away - age * 0.3) / (0.02 + 0.035 * age);
    // The slope of a ridge: up its inside, down its outside.
    let slope = across * exp(-across * across) * (1.0 - age) * (1.0 - age);
    return outward / max(away, 1e-4) * slope * (0.6 + 0.8 * chance.y);
}

// How falling rain (`rain`, 0 to 1) tips level water at `place`: three
// sheets of rings of different sizes and beats, so no grid shows.
fn rain_dimples(place: vec2<f32>, rain: f32) -> vec2<f32> {
    let time = frame.clock.x;
    return (dimple_sheet(place, time, 1.1, 1.7, 1.0, rain)
        + dimple_sheet(place, time, 0.7, 2.3, 2.0, rain)
        + dimple_sheet(place, time, 0.45, 3.1, 3.0, rain * 0.8)) * DIMPLE_SLOPE;
}

// Snow's color (linear) and roughness, lying and trodden.
const SNOW_COLOR: vec3<f32> = vec3<f32>(0.86, 0.88, 0.92);
const SNOW_COMPACTED_COLOR: vec3<f32> = vec3<f32>(0.62, 0.68, 0.78);
const SNOW_ROUGHNESS: f32 = 0.72;
// How ragged the snow's edge is: how much of the cover the noise adds or
// takes at the thin edge of it. Whole cover on level ground has no gaps.
const SNOW_RAGGED: f32 = 0.9;
// How far the grain of the snow's surface tips it (the tangent of the
// slope), and the distances (units from the camera) it fades out between.
const SNOW_GRAIN: f32 = 0.11;
const SNOW_GRAIN_REACH: vec2<f32> = vec2<f32>(18.0, 55.0);
// The share of the snow's grains that glint, how smooth a glinting grain
// is, and the distances its glints fade out between.
// Until 2026-12-20 a glinting grain was as smooth as 0.1 and gone by 90
// units: from a street lamp the snow on Paul's night street sparkled
// hardly at all. (More of them, one in 17, tipped some slabs' tops darker
// than snow.)
const SNOW_GLINTS: f32 = 0.035;
const SNOW_GLINT_ROUGHNESS: f32 = 0.16;
const SNOW_GLINT_REACH: vec2<f32> = vec2<f32>(45.0, 140.0);
// Snow's second, broad lobe: a soft sheen round each light's mirror
// image, of this roughness and share of a lamp's or the sun's light
// (`shade`). Light enters snow, scatters among the grains and comes out
// mostly onward, so snow seen at a slant shines softly toward a light
// beyond it, a glow the grains' matte lobe alone (`SNOW_ROUGHNESS`)
// doesn't give: all of it seen edge-on, none seen from straight above
// (by the square of 1 - n·v), where snow doesn't shine back.
const SNOW_SHEEN_ROUGHNESS: f32 = 0.42;
const SNOW_SHEEN: f32 = 0.07;
// The wind's broad swells in lying snow: their two sizes (units across),
// how far they tip it (the tangent of the slope, at a thickness of 1),
// the distances (units) they come in over, and the distance by which
// they've faded to `SNOW_SWELL_FAR` of that. Unlike the grain they show
// however far off, so snow on a street isn't a flat sheet past the
// grain's reach; up close the grain and prints are the snow's shape (a
// print's floor stays lumpier than the snow round it).
const SNOW_SWELL_SIZE: vec2<f32> = vec2<f32>(9.0, 3.2);
const SNOW_SWELL: f32 = 0.14;
const SNOW_SWELL_NEAR: vec2<f32> = vec2<f32>(6.0, 20.0);
const SNOW_SWELL_REACH: f32 = 400.0;
const SNOW_SWELL_FAR: f32 = 0.5;
// How much darker the ground is under the thin, melting edge of snow.
const SNOW_EDGE_DAMP: f32 = 0.6;
// The cover over which the first snow comes in (`snow_lying`).
const SNOW_FIRST: f32 = 0.1;

// The height of the snow's grain at `place`, from 0 to 1: small lumps and
// the wind's finer marks on them.
fn snow_grain(place: vec2<f32>) -> f32 {
    return 0.5 * cloud_noise2(place * 1.3) + 0.3 * cloud_noise2(place * 4.3 + 9.0)
        + 0.2 * cloud_noise2(place * 13.0 + 5.0);
}

// The height of the wind's swells in lying snow at `place`, about 0 to 1
// (`SNOW_SWELL_SIZE`).
fn snow_swell(place: vec2<f32>) -> f32 {
    return 0.65 * cloud_noise2(place / SNOW_SWELL_SIZE.x + 17.0)
        + 0.35 * cloud_noise2(place / SNOW_SWELL_SIZE.y + 29.0);
}

// How the swells tip lying snow at `place` `away` units from the camera:
// the slope of their height, a tangent each way, at a thickness of 1.
fn snow_swell_tilt(place: vec2<f32>, away: f32) -> vec2<f32> {
    let apart = 0.4;
    let here = snow_swell(place);
    let slope = vec2<f32>(here - snow_swell(place + vec2<f32>(apart, 0.0)),
        here - snow_swell(place + vec2<f32>(0.0, apart))) / apart;
    // Height 1 over half the larger swell's size is a slope of about 0.2 at
    // its steepest: scaled so the steepest tip is about `SNOW_SWELL`.
    let shown = mix(1.0, SNOW_SWELL_FAR, smoothstep(0.0, SNOW_SWELL_REACH, away))
        * smoothstep(SNOW_SWELL_NEAR.x, SNOW_SWELL_NEAR.y, away);
    return slope * (SNOW_SWELL * SNOW_SWELL_SIZE.x * 0.5) * shown;
}

// How deep snow lies at `place` compared with its thickness: the wind
// heaps it in long drifts, from 0.7 to 1.3 of it.
fn snow_drift(place: vec2<f32>) -> f32 {
    return 0.7 + 0.6 * cloud_noise2(place * 0.045 + 3.0);
}

// How much snow lies (0 to 1) at `place` on a surface facing `up` (its
// normal's height) under `cover`: full on a flat top from two thirds
// cover, and at full cover down to about 37 degrees of slope; nothing
// steeper than about 66 degrees. Thin cover lies in patches.
fn snow_lying(place: vec2<f32>, up: f32, cover: f32) -> f32 {
    let ragged = 0.6 * cloud_noise2(place * 0.7 + 31.0) + 0.4 * cloud_noise2(place * 2.9);
    let thin = 1.0 - smoothstep(0.55, 1.0, cover);
    // None at all without cover: the ragged edge alone isn't snow. Before
    // 2026-11-26 it was, wherever any weather was on (a little wetness with
    // `SnowCover` 0 lay white blotches over level ground), and it comes in
    // over the first tenth of cover so nothing pops.
    let some = smoothstep(0.0, SNOW_FIRST, cover);
    return clamp(1.5 * cover - 2.5 * (1.0 - up) + (ragged - 0.5) * SNOW_RAGGED * (0.35 + 0.65 * thin),
        0.0, 1.0) * some;
}

// How much a surface lying along `lie` holds snow in the wind, as the
// height of a normal: the wind (`Frame::clock.yzw`) drives snow onto what
// faces it, so a slope or a wall on the windward side counts as flatter (by
// up to `SNOW_DRIVEN.x` of the way to level in a gale: none in air stiller
// than `SNOW_DRIVEN.y` units a second, all of it from `SNOW_DRIVEN.z`), and
// one in the lee as a little steeper. Still air leaves the normal's height.
const SNOW_DRIVEN: vec3<f32> = vec3<f32>(0.55, 0.5, 14.0);
fn snow_driven(lie: vec3<f32>) -> f32 {
    let wind = frame.clock.yzw;
    let speed = length(wind.xz);
    if speed <= SNOW_DRIVEN.y {
        return lie.y;
    }
    let drive = SNOW_DRIVEN.x * smoothstep(SNOW_DRIVEN.y, SNOW_DRIVEN.z, speed);
    let facing = -dot(lie.xz, wind.xz) / speed;
    let steep = 1.0 - clamp(lie.y, 0.0, 1.0);
    return lie.y + drive * steep * select(0.35 * facing, facing, facing > 0.0);
}

// A surface as the weather leaves it.
struct Weathered {
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    normal: vec3<f32>,
    // How much of it snow covers, from 0 to 1.
    snow: f32,
    // How much of it water has gathered in and levelled, from 0 to 1: its
    // cracks are filled, so their occlusion no longer darkens what the
    // water's top reflects (`WET_FILLED_OPEN`).
    filled: f32,
}

// How much of the occlusion a surface's cracks had is gone where water
// has filled them.
const WET_FILLED_OPEN: f32 = 0.6;
fn filled_occlusion(occlusion: f32, filled: f32) -> f32 {
    return mix(occlusion, 1.0, WET_FILLED_OPEN * filled);
}

// Samples one cell of `weather_field`, clamped to the grid.
fn weather_cell(ix: i32, iz: i32, size: i32) -> vec4<f32> {
    let cx = clamp(ix, 0, size - 1);
    let cz = clamp(iz, 0, size - 1);
    return weather_field[u32(cz * size + cx)];
}

// A cell's channel z: the prints' depth (0 to 1), and over it in
// `WEATHER_SKY_STEP`s the share of the sky's light reaching the floor under
// its roof: the square root of it in `WEATHER_SKY_LEVELS`ths, for fine
// steps where little comes in (scene's weather.rs `SKY_STEP`, roof_drift.rs
// `SKY_LEVELS` and `sky_code`: the rays slanting up from the floor, each
// ring for its band of the sky, and the daylight carried in through
// openings).
const WEATHER_SKY_STEP: f32 = 2.0;
const WEATHER_SKY_LEVELS: f32 = 15.0;
fn weather_cell_pressed(cell: vec4<f32>) -> f32 {
    return cell.z - WEATHER_SKY_STEP * floor(cell.z / WEATHER_SKY_STEP);
}
// The share of the sky's light under a cell's roof for a surface facing
// `weather_sky_facing`: the floor's share (the code's first 4 bits, the
// square root in fifteenths) for what faces up or down, and for what faces
// a side, the share of the sky on that side (3 bits a side over those, east
// +x, west, south +z, north, the square root in sevenths; scene's
// roof_drift.rs `SIDES`), blended by how much it faces each. A wall under an
// eave sees the sky in front of it, not the floor's, half of which the wall
// itself hides: until 2026-12-25 it took the floor's and lost that half
// twice, on top of facing away from it (Paul's new house in Play).
var<private> weather_sky_facing: vec3<f32> = vec3<f32>(0.0, 1.0, 0.0);
fn weather_cell_sky(cell: vec4<f32>) -> f32 {
    let code = floor(max(cell.z, 0.0) / WEATHER_SKY_STEP);
    let sides = floor(code / 16.0);
    let up = (code - 16.0 * sides) / WEATHER_SKY_LEVELS;
    let n = weather_sky_facing;
    let toward = vec4<f32>(max(n.x, 0.0), max(-n.x, 0.0), max(n.z, 0.0), max(-n.z, 0.0));
    let across = dot(toward, vec4<f32>(1.0));
    let flat = abs(n.y);
    if across < 1e-3 {
        return up * up;
    }
    let packed = vec4<f32>(sides, floor(sides / 8.0), floor(sides / 64.0), floor(sides / 512.0));
    let side = (packed - 8.0 * floor(packed / 8.0)) / 7.0;
    return (flat * up * up + dot(toward, side * side)) / (flat + across);
}

// How open to the sky's light one `weather_field` cell is at `world_y`
// (`sky_open`): 1 over its top, and under it the share its floor's rays
// found (0 in a closed room, most of it under an open-sided canopy); a
// painted cell is what it's painted. The snow's `weather_cell_exposure`
// takes the drift instead, which comes mostly from straight up: read as
// the sky's light, it left the floor under a low, open-sided slab with a
// fourteenth of the sky in its middle (Paul's headset check, 2026-12-24).
fn weather_cell_open(cell: vec4<f32>, world_y: f32) -> f32 {
    if cell.y < -0.5 {
        return 0.0;
    }
    if cell.y > 0.5 || cell.x <= -1.0e8 {
        return 1.0;
    }
    return max(smoothstep(cell.x - 0.6, cell.x - 0.1, world_y), weather_cell_sky(cell));
}

// Exterior exposure (0 = sheltered interior, 1 = exposed to sky) for one
// `weather_field` cell at `world_y`.
fn weather_cell_exposure(cell: vec4<f32>, world_y: f32, ground: bool) -> f32 {
    if cell.y < -0.5 {
        return 0.0;
    }
    if cell.y > 0.5 {
        return 1.0;
    }
    if cell.x <= -1.0e8 {
        return 1.0;
    }
    // Under a roof's edge, the snow that slants in on the wind lies on
    // the floor (`weather_cell_drift`).
    let open = max(smoothstep(cell.x - 0.6, cell.x - 0.1, world_y), weather_cell_drift(cell));
    if !ground {
        return open;
    }
    // The ground under something low (a bench, a barrow, a rock that
    // overhangs) isn't sheltered by it: snow drifts in under it and round
    // its foot. Only what stands well over the ground keeps it bare.
    return max(open, 1.0 - smoothstep(SHELTER_LOW.x, SHELTER_LOW.y, cell.x - world_y));
}

// How far over the ground (units) what's above it starts to shelter it, and
// from where it shelters it wholly (`weather_cell_exposure`).
const SHELTER_LOW: vec2<f32> = vec2<f32>(2.5, 4.5);
// Snow drifts against what stands in it: the ground's snow is heaped by
// this share of how far the thing stands over the ground around it (the
// field's `bank`, at most 3 units), up to this share of the snow's thickness.
const SNOW_BANK: vec2<f32> = vec2<f32>(0.4, 0.65);

// How much of what falls the plants' crowns over a `weather_field` cell
// catch, from 0 to 1. It's carried in the cell's channel 1 (y) in Auto
// cells, from 0 to `CANOPY_CODE`; a painted cell (-1 or +1) has none. Must
// match `CANOPY_CODE` in scene/src/weather.rs.
const CANOPY_CODE: f32 = 0.45;
fn weather_cell_canopy(cell: vec4<f32>) -> f32 {
    if abs(cell.y) > 0.5 {
        return 0.0;
    }
    return saturate(cell.y / CANOPY_CODE);
}

// A cell's channel 3 holds two numbers (scene's `pack_ground`): how high
// the snow banks there, in 64ths of a unit (up to 3 units), and how deep a
// hollow in the ground it lies in, in 63rds of `HOLLOW_MOST` units.
const HOLLOW_MOST: f32 = 1.0;
fn weather_cell_bank(cell: vec4<f32>) -> f32 {
    let w = max(cell.w, 0.0);
    return (w - 256.0 * floor(w / 256.0)) / 64.0;
}
fn weather_cell_hollow(cell: vec4<f32>) -> f32 {
    let steps = floor(max(cell.w, 0.0) / 256.0);
    return (steps - 64.0 * floor(steps / 64.0)) / 63.0 * HOLLOW_MOST;
}
// What's under a cell's top, over the tread in 1048576s (the scene's
// `weather/roof_drift.rs`): 0 to 14, the share of the snow (in 14ths) that
// slants in under a roof's edge to the floor there; 15, something solid
// (a wall, a post) with no room under it.
const WEATHER_DRIFT_STEP: f32 = 1048576.0;
fn weather_cell_shelter(cell: vec4<f32>) -> f32 {
    return floor(max(cell.w, 0.0) / WEATHER_DRIFT_STEP);
}
fn weather_cell_solid(cell: vec4<f32>) -> bool {
    return weather_cell_shelter(cell) > 14.5;
}
fn weather_cell_drift(cell: vec4<f32>) -> f32 {
    let code = weather_cell_shelter(cell);
    return select(code / 14.0, 0.0, code > 14.5);
}
// Which way a boot's tread runs in the snow's prints in a field cell
// (level, a unit long), or nothing: one of TREAD_WAYS ways round, over the
// bank and the hollow in 16384s (the scene's prints' `tread_code`).
const TREAD_WAYS: f32 = 63.0;
fn weather_cell_tread(cell: vec4<f32>) -> vec2<f32> {
    let steps = floor(max(cell.w, 0.0) / 16384.0);
    let code = steps - 64.0 * floor(steps / 64.0);
    if code < 0.5 {
        return vec2<f32>(0.0);
    }
    let turn = (code - 1.0) / TREAD_WAYS * 6.2831853;
    return vec2<f32>(cos(turn), sin(turn));
}
// The tread's way in the field cell `world_position` lies in.
fn weather_tread(world_position: vec3<f32>) -> vec2<f32> {
    if frame.weather_bounds.w <= 0.0 || frame.weather_bounds.z <= 0.0 {
        return vec2<f32>(0.0);
    }
    let size = i32(frame.weather_bounds.w);
    let grid = floor((world_position.xz - frame.weather_bounds.xy) / frame.weather_bounds.z);
    if grid.x < 0.0 || grid.y < 0.0 || grid.x >= f32(size) || grid.y >= f32(size) {
        return vec2<f32>(0.0);
    }
    return weather_cell_tread(weather_cell(i32(grid.x), i32(grid.y), size));
}

// How deep the hollow in the ground at `world_position` is, in units (the
// ground around is that much higher on average), where water gathers
// first: x the far field's (below 0 outside it or with none), y how much
// it counts against `puddle_at`'s noise patches (fading toward the far
// field's edge over its last `HOLLOW_HANDOVER` cells, past which
// `puddle_at`'s noise patches take over, by then blurred: `PUDDLE_REACH`).
// The two never agree where a puddle lies, and they cover the ground
// differently (a flat yard has few hollows), so the handover is long: over
// the far field's last 12 cells, as snow fades, the change from one to the
// other would show from high up as a square a little under 200 units round
// the camera.
//
// Only the far field's: its cells are anchored to the world, so a spot
// has the same hollow wherever the camera stands. Until 2026-12-24 the
// near field's hollows (1-unit cells averaged over 5 units round the
// camera) were taken where it reached and blended into the far field's
// (2-unit cells over 10) over its last 6 cells; the two disagreed by a
// fifth of the water on Overgrown Street's road, so the puddles and wet
// patches ended in a straight band 26 to 32 units out that moved with the
// camera, and the road past it looked plain (Paul, again: "This edge next
// to the manhole cover moves when I move"). The far field is read a
// little to one side by noise a few units across (`HOLLOW_WARP`), so a
// puddle's edge isn't drawn along its 2-unit cells.
const HOLLOW_WARP: f32 = 0.9;
const HOLLOW_HANDOVER: f32 = 48.0;
fn weather_hollows(world_position: vec3<f32>) -> vec2<f32> {
    if frame.weather.w <= 0.5 {
        return vec2<f32>(-1.0, 0.0);
    }
    let place = world_position.xz;
    let aside = vec2<f32>(cloud_noise2(place * 0.37 + 13.0), cloud_noise2(place * 0.37 + 71.0))
        - 0.5;
    let at = world_position + vec3<f32>(aside.x, 0.0, aside.y) * (2.0 * HOLLOW_WARP);
    let c = weather_far_corners(at);
    if c.fade <= 0.0 {
        return vec2<f32>(-1.0, 0.0);
    }
    return vec2<f32>(weather_far_mix(c, vec4<f32>(weather_cell_hollow(c.c00),
        weather_cell_hollow(c.c10), weather_cell_hollow(c.c01), weather_cell_hollow(c.c11))),
        smoothstep(0.0, HOLLOW_HANDOVER, c.edge));
}

// Rain and snow fall partly through a plant's crown: under a whole canopy
// the ground has this much less of the world's wetness (x) and of its snow
// (y). Snow is caught on the leaves more than rain is. (The snow's share is
// `frame.climate`'s now, whose default keeps the same 0.65 off; y stays
// for the record.)
const CANOPY_KEEPS: vec2<f32> = vec2<f32>(0.4, 0.65);

// The far weather field (2026-12-06): the near field's cells (roof
// height, canopy, bank and hollow) at a coarser step over a wider square,
// so the snow drifts against a house and thins under a tree however far
// off it is, not only once the near field reaches it (scene's
// `weather/far.rs`). Its first entry in `weather_field`: after the near
// field's cells and the print map, four print cells to an entry.
fn weather_far_first() -> u32 {
    let prints = select(0u, u32(frame.weather_prints.w * frame.weather_prints.w) / 4u,
        frame.weather_prints.z > 0.0);
    return u32(frame.weather_bounds.w * frame.weather_bounds.w) + prints;
}

// A far field cell, clamped to it.
fn weather_far_cell(ix: i32, iz: i32, size: i32, first: u32) -> vec4<f32> {
    let cx = clamp(ix, 0, size - 1);
    let cz = clamp(iz, 0, size - 1);
    return weather_field[first + u32(cz * size + cx)];
}

// How many of the far field's cells from its edge it fades out over, to
// the open snow past it.
const WEATHER_FAR_FADE: f32 = 12.0;

// The four far cells round `world_position` and where it lies between
// them: `fade` is 0 outside the far field (or with none) and 1 well inside.
struct WeatherFarCorners {
    c00: vec4<f32>,
    c10: vec4<f32>,
    c01: vec4<f32>,
    c11: vec4<f32>,
    f: vec2<f32>,
    fade: f32,
    // How many cells in from the far field's edge it lies (0 outside).
    edge: f32,
}
fn weather_far_corners(world_position: vec3<f32>) -> WeatherFarCorners {
    return weather_far_corners_known(world_position, frame.weather.w > 0.5);
}

// `weather_far_corners`, read only if `wanted` (the weather's on, or sky
// occlusion reads the field in clear weather: `sky_open`).
fn weather_far_corners_known(world_position: vec3<f32>, wanted: bool) -> WeatherFarCorners {
    var out: WeatherFarCorners;
    out.fade = 0.0;
    let far = frame.weather_far;
    if !wanted || far.z <= 0.0 || far.w <= 0.0 {
        return out;
    }
    let size = i32(far.w);
    let grid = (world_position.xz - far.xy) / far.z - 0.5;
    let edge = min(min(grid.x, grid.y), min(f32(size) - 1.0 - grid.x, f32(size) - 1.0 - grid.y));
    if edge <= 0.0 {
        return out;
    }
    let first = weather_far_first();
    let x0 = i32(floor(grid.x));
    let z0 = i32(floor(grid.y));
    out.c00 = weather_far_cell(x0, z0, size, first);
    out.c10 = weather_far_cell(x0 + 1, z0, size, first);
    out.c01 = weather_far_cell(x0, z0 + 1, size, first);
    out.c11 = weather_far_cell(x0 + 1, z0 + 1, size, first);
    out.f = fract(grid);
    out.fade = clamp(edge / WEATHER_FAR_FADE, 0.0, 1.0);
    out.edge = edge;
    return out;
}

fn weather_far_mix(c: WeatherFarCorners, v: vec4<f32>) -> f32 {
    return mix(mix(v.x, v.y, c.f.x), mix(v.z, v.w, c.f.x), c.f.y);
}

// `weather_field_sample` from the far field alone: (exposure, 0, bank,
// canopy), fading to the open snow (1, 0, 0, 0) toward its edge.
fn weather_far_sample(world_position: vec3<f32>, ground: bool) -> vec4<f32> {
    let c = weather_far_corners(world_position);
    if c.fade <= 0.0 {
        return vec4<f32>(1.0, 0.0, 0.0, 0.0);
    }
    let y = world_position.y;
    let exposure = weather_far_mix(c, vec4<f32>(weather_cell_exposure(c.c00, y, ground),
        weather_cell_exposure(c.c10, y, ground), weather_cell_exposure(c.c01, y, ground),
        weather_cell_exposure(c.c11, y, ground)));
    let bank = weather_far_mix(c, vec4<f32>(weather_cell_bank(c.c00), weather_cell_bank(c.c10),
        weather_cell_bank(c.c01), weather_cell_bank(c.c11)));
    let canopy = weather_far_mix(c, vec4<f32>(weather_cell_canopy(c.c00),
        weather_cell_canopy(c.c10), weather_cell_canopy(c.c01), weather_cell_canopy(c.c11)));
    return vec4<f32>(mix(1.0, exposure, c.fade), 0.0, max(bank, 0.0) * c.fade, canopy * c.fade);
}

// Shelter from the wind (climate stage 4, 2026-12-06; scene's
// `weather/shelter.rs`). One near field cell's: how much of the wind it's
// out of at height `y`, whole up to the height its shelter reaches (half a
// unit under it) and gone two units over it.
fn wind_shelter_cell(ix: i32, iz: i32, size: i32, y: f32) -> f32 {
    let cx = clamp(ix, 0, size - 1);
    let cz = clamp(iz, 0, size - 1);
    let index = u32(cz * size + cx);
    let entry = weather_field[u32(frame.wind_shelter.x) + index / 2u];
    let cell = select(entry.xy, entry.zw, (index & 1u) == 1u);
    return cell.x * (1.0 - smoothstep(cell.y - 0.5, cell.y + 2.0, y));
}

// How much of the wind blows at `world_position`, 0 (none: right behind a
// wall upwind of it) to 1 (all of it): what plants and grass sway by
// (`swayed`, `vs_grass`). Spread smoothly between cells, and all of it
// past the near field, which the shelter fades into over its last cells.
const WIND_SHELTER_EDGE: f32 = 4.0;
fn wind_open(world_position: vec3<f32>) -> f32 {
    if frame.wind_shelter.y <= 0.5 || frame.weather_bounds.w <= 0.0
        || frame.weather_bounds.z <= 0.0 {
        return 1.0;
    }
    let size = i32(frame.weather_bounds.w);
    let grid = (world_position.xz - frame.weather_bounds.xy) / frame.weather_bounds.z - 0.5;
    let edge = min(min(grid.x, grid.y), f32(size - 1) - max(grid.x, grid.y));
    let fade = saturate(edge / WIND_SHELTER_EDGE);
    if fade <= 0.0 {
        return 1.0;
    }
    let base = floor(grid);
    let t = grid - base;
    let x0 = i32(base.x);
    let z0 = i32(base.y);
    let y = world_position.y;
    let s0 = mix(wind_shelter_cell(x0, z0, size, y), wind_shelter_cell(x0 + 1, z0, size, y), t.x);
    let s1 = mix(wind_shelter_cell(x0, z0 + 1, size, y), wind_shelter_cell(x0 + 1, z0 + 1, size, y),
        t.x);
    return 1.0 - saturate(mix(s0, s1, t.y)) * fade;
}

// Plants pushed aside (vegetation touch, docs/rendering/wind.md): how what
// stands or moves among them (`Frame::plant_touches`: characters, crates, a
// car's wheels, and the trails they leave) bends what grows at `place`
// (world X and Z) between world heights `low` and `high` (a blade from its
// root to its tip, or a swaying plant's corner). `soft` is how far past a
// touch's radius it still reaches (a blade's tip leans in from beside a
// foot). xy: which way it's pushed along the ground, as long as z, how
// hard (0 to 1: 1 pressed right over); w: how many units inside the
// nearest touch's reach it is, so a corner moved that far aside is clear
// of it. All 0 with nothing near.
//
// Each touch is an upright capsule round its line. Within its radius and
// out over `soft` it presses, all of it within half its radius; it presses
// less the higher its bottom is over `low` (a body stepping over a blade
// only brushes its tip). It pushes away from its line, and along a trail
// it left (a negative strength) over the way it went too, so trodden grass
// lies along a path. Right on its line, a way from `place` itself.
fn plant_touch_at(place: vec2<f32>, low: f32, high: f32, soft: f32) -> vec4<f32> {
    let count = min(u32(frame.plant_touch.x), MAX_PLANT_TOUCHES);
    if count == 0u {
        return vec4<f32>(0.0);
    }
    let least = frame.plant_touch_bounds[0].xyz;
    let most = frame.plant_touch_bounds[1].xyz;
    if place.x < least.x - soft || place.y < least.z - soft || place.x > most.x + soft
        || place.y > most.z + soft || high < least.y || low > most.y {
        return vec4<f32>(0.0);
    }
    let tall = max(high - low, 0.01);
    var push = vec2<f32>(0.0);
    var press = 0.0;
    var into = 0.0;
    for (var i = 0u; i < count; i += 1u) {
        let line = frame.plant_touches[2u * i];
        let body = frame.plant_touches[2u * i + 1u];
        if high < body.x || low > body.y {
            continue;
        }
        let start = line.xy;
        let along = line.zw - start;
        let length2 = dot(along, along);
        let t = select(0.0, clamp(dot(place - start, along) / max(length2, 1e-8), 0.0, 1.0),
            length2 > 1e-6);
        let off = place - (start + along * t);
        let d = length(off);
        let edge = body.z + soft;
        if d >= edge {
            continue;
        }
        let over = 1.0 - smoothstep(0.35, 1.0, (body.x - low) / tall);
        let strength = abs(body.w) * over;
        let amount = strength * (1.0 - smoothstep(0.5 * body.z, edge, d));
        if amount <= 0.0 {
            continue;
        }
        var away: vec2<f32>;
        if d > 1e-3 {
            away = off / d;
        } else {
            let turn = fract(sin(dot(place, vec2<f32>(12.9898, 78.233))) * 43758.5453) * 6.2831853;
            away = vec2<f32>(cos(turn), sin(turn));
        }
        if body.w < 0.0 && length2 > 1e-6 {
            away = normalize(away + along * inverseSqrt(length2) * 0.8);
        }
        push += away * amount;
        press = max(press, amount);
        into = max(into, (edge - d) * strength);
    }
    let size = length(push);
    if size <= 1e-5 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(push / size * press, press, into);
}

// (exposure, footprint depth, bank, canopy) at `world_position` from
// `weather_field`, and past it from the far field (`weather_far_sample`):
// 1, 0, 0 and 0 outside both or while there is none.
fn weather_field_sample(world_position: vec3<f32>, ground: bool) -> vec4<f32> {
    if frame.weather.w <= 0.5 || frame.weather_bounds.w <= 0.0 || frame.weather_bounds.z <= 0.0 {
        return vec4<f32>(1.0, 0.0, 0.0, 0.0);
    }
    let size = i32(frame.weather_bounds.w);
    let grid = (world_position.xz - frame.weather_bounds.xy) / frame.weather_bounds.z - 0.5;
    if grid.x < -0.5 || grid.y < -0.5 || grid.x > f32(size) - 0.5 || grid.y > f32(size) - 0.5 {
        return weather_far_sample(world_position, ground);
    }
    let x0 = i32(floor(grid.x));
    let z0 = i32(floor(grid.y));
    let f = fract(grid);
    let c00 = weather_cell(x0, z0, size);
    let c10 = weather_cell(x0 + 1, z0, size);
    let c01 = weather_cell(x0, z0 + 1, size);
    let c11 = weather_cell(x0 + 1, z0 + 1, size);
    let e00 = weather_cell_exposure(c00, world_position.y, ground);
    let e10 = weather_cell_exposure(c10, world_position.y, ground);
    let e01 = weather_cell_exposure(c01, world_position.y, ground);
    let e11 = weather_cell_exposure(c11, world_position.y, ground);
    // A solid cell (a wall, a post: `weather_cell_solid`) is left out of
    // the blend: what's beside it is open or sheltered by itself, and
    // before 2026-12-06 the wall's cell, sheltered from its top down, left
    // the ground along its foot bare for half a unit.
    let solid = vec4<f32>(select(1.0, 0.0, weather_cell_solid(c00)),
        select(1.0, 0.0, weather_cell_solid(c10)), select(1.0, 0.0, weather_cell_solid(c01)),
        select(1.0, 0.0, weather_cell_solid(c11)));
    let corners = vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y,
        f.x * f.y);
    let kept = corners * solid;
    let weights = select(corners, kept / max(dot(kept, vec4<f32>(1.0)), 1e-6),
        dot(kept, vec4<f32>(1.0)) > 1e-4);
    let exposure = dot(weights, vec4<f32>(e00, e10, e01, e11));
    // Blending into the far field toward the field's edge, so a drift
    // doesn't end in a step where the field does (before 2026-12-06 it
    // faded to none, and past the field the snow was an even sheet).
    let edge = min(min(grid.x, grid.y), min(f32(size) - 1.0 - grid.x, f32(size) - 1.0 - grid.y));
    let fade = clamp(edge / 6.0, 0.0, 1.0);
    let canopy = mix(mix(weather_cell_canopy(c00), weather_cell_canopy(c10), f.x),
        mix(weather_cell_canopy(c01), weather_cell_canopy(c11), f.x), f.y);
    let near = vec4<f32>(exposure,
        clamp(mix(mix(weather_cell_pressed(c00), weather_cell_pressed(c10), f.x),
            mix(weather_cell_pressed(c01), weather_cell_pressed(c11), f.x), f.y), 0.0, 1.0),
        max(mix(mix(weather_cell_bank(c00), weather_cell_bank(c10), f.x),
            mix(weather_cell_bank(c01), weather_cell_bank(c11), f.x), f.y), 0.0),
        canopy);
    if fade >= 1.0 {
        return near;
    }
    let far = weather_far_sample(world_position, ground);
    return vec4<f32>(mix(far.x, near.x, fade), near.y, mix(far.z, near.z, fade),
        mix(far.w, near.w, fade));
}

// Sky occlusion (2026-12-23, Paul: "the engine seems to brighten rooms
// quite a bit instead of how they would be lit realistically"): how much of
// the sky's light reaches a surface at `position` facing `n`, by the
// weather field's roofs (the highest solid thing over each cell, found by
// rays straight down; kept in clear weather too) and what the rays slanting
// up from the floor under each roof see of the sky (the field's drift,
// `roof_drift.rs`, as for the snow). 1 in the open, what those rays see
// under a roof (0 in a closed room, more under a porch toward its edge),
// and 1 where the field doesn't reach. Without it, and with no light
// probes over a room (ray traced GI is off at every preset), a room took
// the whole sky's light, as if it had no ceiling. The point read is
// `SKY_OPEN_OUT` off the surface, so a ceiling or a room's walls read the
// room under the roof, and a house's outside walls the open ground beside
// it (an eave wider than that shades them too). Rooms still take light
// through their windows from lamps, the sun, light probes and ray traced
// GI; this is only the sky's own. A cell painted Interior or Exterior (the
// Weather's `SurfaceMask`) is that, whatever is over it. Until 2026-12-24
// a flat 15% of the sky came in under any roof, walls or none, and a
// closed room or attic glowed sky blue with GI off; the far field, which
// doesn't look under roofs, gives none now (Paul's closed room test).
const SKY_OPEN_OUT: f32 = 1.0;
//
// x is the sky's share `SkyOcclusion` keeps (its strength is
// `frame.ambient.w`: off, all of it). y is how much of the share the
// light probes doubted (`ProbeLight::doubted`) is the sky's: as open as the
// field says, whether `SkyOcclusion` is on or off (the field is made in
// any case), and none without the field (none yet). Too few of a volume's
// probes see a surface next to a wall thinner than their spacing: in a
// closed hallway they're outside it, in the sunlit yard, and their light
// can't reach it (`PROBES_SEEN_TRUSTED`). But in a small open room most of
// them stand in its walls and outside, and its shaded wall went nearly
// black under the open sky (Paul, 2026-12-23; with `SkyOcclusion` off too
// until 2026-12-24). One read of the field gives both: WGSL inlines every
// call, and a second `weather_exposure_at` in the same shader ran
// lavapipe's compiler out of memory.
fn sky_open(position: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    return sky_open_seen(position, n, true);
}

// `sky_open`, and with `seen` (a surface on the screen) a point read in a
// wall's cell is moved up to `SKY_OPEN_OUT` toward the camera first. Trim,
// a sill or a window's frame stands in the cell of the wall it's on, which
// the blend leaves out (`weather_cell_solid`), so a sill's top or a frame
// facing up read only the cells on the wall's other side: under a floor
// plan roof, the room's, and the outside window trim drew near black
// (Paul's new house, 2026-12-25). What the camera sees of a wall's cell is
// on the camera's side of it. Not for traced hits (ray traced GI's and
// reflections'), which may be seen from inside a closed room.
fn sky_open_seen(position: vec3<f32>, n: vec3<f32>, seen: bool) -> vec2<f32> {
    if frame.weather_bounds.w <= 0.0 || frame.weather_bounds.z <= 0.0 {
        return vec2<f32>(1.0, 0.0);
    }
    var at = position + n * SKY_OPEN_OUT;
    let size = i32(frame.weather_bounds.w);
    let cell = floor((at.xz - frame.weather_bounds.xy) / frame.weather_bounds.z);
    if seen && all(cell >= vec2<f32>(0.0)) && all(cell < vec2<f32>(f32(size)))
        && weather_cell_solid(weather_cell(i32(cell.x), i32(cell.y), size)) {
        let toward = frame.camera_position.xz - at.xz;
        let reach = length(toward);
        if reach > 1e-3 {
            at = vec3<f32>(at.x, at.y, at.z) + vec3<f32>(toward.x, 0.0, toward.y)
                * (min(reach, SKY_OPEN_OUT) / reach);
        }
    }
    weather_sky_facing = n;
    let open = weather_exposure_at(at);
    weather_sky_facing = vec3<f32>(0.0, 1.0, 0.0);
    return vec2<f32>(mix(1.0, open, frame.ambient.w), open);
}

// `sky_open` where a traced ray (ray traced GI's, a reflection's) hits:
// the field's roofs keep the sky off what's under them whatever
// `SkyOcclusion` says. That setting is the screen's stand-in for what GI
// traces; turned off, GI's hits on a closed room's inner walls took the
// whole sky's light and its probes carried it into the room (Paul's
// ablation matrix, 2026-12-24: 40 of 765 in the cloud, 8 of 255 on the PC).
fn sky_open_traced(position: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    let roofs = sky_open_seen(position, n, false);
    return vec2<f32>(select(1.0, roofs.y, weather_field_on()), roofs.y);
}

// How open to the sky the surface `surroundings` last lit is (`sky_open`'s
// y, whatever Lighting's `SkyOcclusion` says), for its distance haze
// (`haze_open`): 1 until a pixel's surface has been lit, and where there's
// no field.
var<private> surface_sky_open: f32 = 1.0;

// `sky_open` at the surface `surroundings` last lit, for the light that
// reaches it from behind (shader.wgsl's `through_thin`): its own read of
// the field would be a second `weather_exposure_at` in the scene shader,
// which ran lavapipe's compiler out of memory. All of the sky until a
// pixel's surface has been lit.
var<private> surface_roofs: vec2<f32> = vec2<f32>(1.0, 0.0);

// How much of the light the air scatters toward the eye reaches a pixel
// whose surface `surroundings` lit (`fogged_open`): the haze between the
// camera and what it sees is the sky's and the sun's light scattered by
// the air, which neither reaches inside a closed room. Seen from under a
// roof (the field's cell the camera stands in), only what's out in the
// open is hazed; seen from the open,
// all of it, the air on the way being mostly out there too. Until
// 2026-12-24 a closed room's walls were hazed in the sky's colors as if
// they stood out in it, and an attic with auto exposure glowed teal (Paul's
// ablation audit). The camera's own cell only, read once, not the blended
// `weather_exposure_at`: a second of those in the scene shader ran
// lavapipe's compiler out of memory. Not `SkyOcclusion`'s to turn off: that
// is the sky's light on surfaces, and with it off a closed room still
// glowed in its haze (Paul's ablation matrix, 2026-12-24).
fn haze_open() -> f32 {
    if !weather_field_on() {
        return 1.0;
    }
    let size = i32(frame.weather_bounds.w);
    let eye = frame.camera_position.xyz;
    let grid = floor((eye.xz - frame.weather_bounds.xy) / frame.weather_bounds.z);
    if any(grid < vec2<f32>(0.0)) || any(grid >= vec2<f32>(f32(size))) {
        return 1.0;
    }
    let cell = weather_cell(i32(grid.x), i32(grid.y), size);
    return max(weather_cell_open(cell, eye.y), surface_sky_open);
}

// Whether the weather field is sent up this frame.
fn weather_field_on() -> bool {
    return frame.weather_bounds.w > 0.0 && frame.weather_bounds.z > 0.0;
}

// How open to the sky `p` is by the near weather field's roofs, blended
// into the far field's toward its edge (as `weather_field_sample`'s
// exposure, in any weather), and 1 past both.
fn weather_exposure_at(p: vec3<f32>) -> f32 {
    let size = i32(frame.weather_bounds.w);
    let grid = (p.xz - frame.weather_bounds.xy) / frame.weather_bounds.z - 0.5;
    let edge = min(min(grid.x, grid.y), min(f32(size) - 1.0 - grid.x, f32(size) - 1.0 - grid.y));
    var near = 1.0;
    var near_canopy = 0.0;
    let fade = clamp(edge / 6.0, 0.0, 1.0);
    exposure_canopy = 0.0;
    if edge > -0.5 {
        let x0 = i32(floor(grid.x));
        let z0 = i32(floor(grid.y));
        let f = fract(grid);
        let c00 = weather_cell(x0, z0, size);
        let c10 = weather_cell(x0 + 1, z0, size);
        let c01 = weather_cell(x0, z0 + 1, size);
        let c11 = weather_cell(x0 + 1, z0 + 1, size);
        // A solid cell (a wall) is left out, as for the snow: what's on
        // either side of it says.
        let solid = vec4<f32>(select(1.0, 0.0, weather_cell_solid(c00)),
            select(1.0, 0.0, weather_cell_solid(c10)), select(1.0, 0.0, weather_cell_solid(c01)),
            select(1.0, 0.0, weather_cell_solid(c11)));
        let corners = vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y,
            f.x * f.y);
        let kept = corners * solid;
        let weights = select(corners, kept / max(dot(kept, vec4<f32>(1.0)), 1e-6),
            dot(kept, vec4<f32>(1.0)) > 1e-4);
        near = dot(weights, vec4<f32>(weather_cell_open(c00, p.y), weather_cell_open(c10, p.y),
            weather_cell_open(c01, p.y), weather_cell_open(c11, p.y)));
        // The crowns over it, from the same cells (`canopy_bounce`).
        near_canopy = mix(mix(weather_cell_canopy(c00), weather_cell_canopy(c10), f.x),
            mix(weather_cell_canopy(c01), weather_cell_canopy(c11), f.x), f.y);
        if fade >= 1.0 {
            exposure_canopy = near_canopy;
            return near;
        }
    }
    var far = 1.0;
    var far_canopy = 0.0;
    let c = weather_far_corners_known(p, true);
    if c.fade > 0.0 {
        far = mix(1.0, weather_far_mix(c, vec4<f32>(weather_cell_open(c.c00, p.y),
            weather_cell_open(c.c10, p.y), weather_cell_open(c.c01, p.y),
            weather_cell_open(c.c11, p.y))), c.fade);
        far_canopy = c.fade * weather_far_mix(c, vec4<f32>(weather_cell_canopy(c.c00),
            weather_cell_canopy(c.c10), weather_cell_canopy(c.c01), weather_cell_canopy(c.c11)));
    }
    exposure_canopy = mix(far_canopy, near_canopy, fade);
    return mix(far, near, fade);
}

// The share of the ground under plants' crowns where `weather_exposure_at`
// last read the field (the field's canopy, spread past each crown's rim),
// 0 where there's no field: `canopy_bounce` reads it with the sky's share,
// so the field is read once.
var<private> exposure_canopy: f32 = 0.0;

// The shares (x wetness, y snow) that an exposure of `open` under a canopy
// of `canopy` leaves: the crowns keep `CANOPY_KEEPS.x` of the wet off, and
// the snow lies between its share in the open and under a whole canopy
// (`frame.climate`: 1 and 0.35 unless a Climate's snow depths say).
fn weather_open_shares(open: f32, canopy: f32) -> vec2<f32> {
    let snow = mix(frame.climate.x, frame.climate.y, canopy);
    return open * vec2<f32>(1.0 - CANOPY_KEEPS.x * canopy, snow);
}

// Where a share of the world's snow or wetness is between none and whole
// (where shelter begins, under a crown, across a weather box's faces) it
// lies in patches that are whole or none, with ragged edges `edge` wide,
// and not as a thin, even coat: the share is how much of the ground the
// patches cover. Snow drifts into some places and not others, and wet
// ground dries in blotches; an even fade read as a grey film. Shares of
// 0 and from 1 are left as they are.
fn weather_patches(place: vec2<f32>, share: f32, edge: f32) -> f32 {
    if share <= 0.0 || share >= 1.0 {
        return max(share, 0.0);
    }
    let n = 0.5 * cloud_noise2(place * 0.37 + 17.0) + 0.3 * cloud_noise2(place * 1.1 + 3.0)
        + 0.2 * cloud_noise2(place * 3.7 + 9.0);
    // Spread over 0 to 1 more evenly than the sum of octaves is, so the
    // patches cover about the share of the ground the share says.
    let spread = saturate((n - 0.5) * 2.2 + 0.5);
    let s = share * (1.0 + 2.0 * edge) - edge;
    return smoothstep(spread - edge, spread + edge, s);
}

// How much of a plant's crown is over the place `weather_sample_as` (or
// `weather_snow_depth`) last sampled, 0 to 1: patches are for under a
// crown (`snow_patches`, `wet_patches`). The shaders sample a place's
// weather just before they ask how its share lies.
var<private> weather_crown: f32 = 0.0;

// How soaked the ground being shaded already is by its terrain's wet shore
// (terrain.wgsl's `terrain_shore`), 0 to 1: rain darkens it only by the
// rest, so it isn't soaked twice.
var<private> shore_soaked: f32 = 0.0;

// Where water gathers on the surface being shaded, from its corners
// (shader.wgsl's `corner_lows`, a road's own marks): how low it lies (x, 0
// on the crown to 1 at a curb's foot or round a manhole) and how worn by
// wheels (y); below 0 not known. The scene and prepass pixels set it before
// they ask about the weather.
var<private> weather_lows: vec2<f32> = vec2<f32>(-1.0);

// How deep a hollow the lowest corner (`weather_lows.x` 1) counts as for
// its puddles (`water_on_lows`): deeper than `PUDDLE_HOLLOW.x`, so a gutter
// holds the first water, and a wheel path's 0.3 holds some in its deepest
// stretches once the road is soaked, the crown none.
const LOWS_DEEPEST: f32 = 0.4;
// From how much crown a partial share lies in patches, and from how much
// wholly (`weather_crown`).
const CROWN_PATCHES: vec2<f32> = vec2<f32>(0.05, 0.3);
// A partial share out from under a crown (`snow_patches`): the snow is
// whole from a share of `y`, gone below one of `x`, its edge ragged by
// `z` of a share in grains `w` units across (and a third of that). With
// grains 0.3 across and whole only from 0.3, the thin snow blown far in
// under a porch roof lay in white blobs with the floor between.
const SNOW_EVEN: vec4<f32> = vec4<f32>(0.08, 0.22, 0.16, 0.12);

// How much of `place` a partial `share` of the world's snow covers. Under
// a crown it lies in patches (`weather_patches`): the snow falls through
// the gaps in the leaves. Out from under one (where a roof's shelter
// begins, at the foot of a step or a wall the sky is partly hidden from,
// in a weather box of less snow) it's one layer, thinner where the share
// is less (`snow_patch_depth`), whole down to a share of 0.3 and thinning
// to a ragged edge, as snow blown in under a porch roof lies. Until
// 2026-12-15 that was in patches too, metres across, wherever the share
// was partial, with bare mud between: brown blotches in the snow at the
// foot of Paul's porch steps and along its roof's edge.
fn snow_patches(place: vec2<f32>, share: f32) -> f32 {
    if share <= 0.0 || share >= 1.0 {
        return max(share, 0.0);
    }
    let grain = 0.65 * cloud_noise2(place / SNOW_EVEN.w + 23.0)
        + 0.35 * cloud_noise2(place * 3.0 / SNOW_EVEN.w + 5.0) - 0.5;
    let even = smoothstep(SNOW_EVEN.x, SNOW_EVEN.y, share + grain * SNOW_EVEN.z);
    return mix(even, weather_patches(place, share, SNOW_PATCH_EDGE),
        smoothstep(CROWN_PATCHES.x, CROWN_PATCHES.y, weather_crown));
}

// How wet a partial `share` of the world's wetness leaves `place`: in
// blotches under a crown (`weather_patches`), where the drops come
// through the leaves; out from under one, evenly by the share, wetter
// toward the open, as rain blown in under a porch roof wets it. Until
// 2026-12-15 that dried in blotches too, dark wet patches across a
// sheltered porch (Paul: the rain preset should take the snow's fixes).
fn wet_patches(place: vec2<f32>, share: f32) -> f32 {
    if share <= 0.0 || share >= 1.0 {
        return max(share, 0.0);
    }
    return mix(share, weather_patches(place, share, WET_PATCH_EDGE),
        smoothstep(CROWN_PATCHES.x, CROWN_PATCHES.y, weather_crown));
}
// Bare ground among winter snow (`weathered_lying`): wet mud, dead
// leaves, how much of the ground's own color they take, and the mud's
// roughness (wet, half-frozen: a dull sheen).
const WINTER_MUD: vec3<f32> = vec3<f32>(0.05, 0.043, 0.035);
const WINTER_LITTER: vec3<f32> = vec3<f32>(0.15, 0.09, 0.045);
const WINTER_GROUND: f32 = 0.85;
const WINTER_MUD_ROUGHNESS: f32 = 0.55;
// How ragged those patches' edges are (a share of the share; 0.1 until
// 2026-12-14, when the patches blown in onto a porch's steps had hard edges).
const SNOW_PATCH_EDGE: f32 = 0.2;
const WET_PATCH_EDGE: f32 = 0.18;

// How far inside weather box `b` `p` is: whole inside, fading to none
// across its faces (half its fade outside them, half inside, as
// `dust_inside`).
fn weather_box_inside(b: WeatherBox, p: vec3<f32>) -> f32 {
    let q = vec4<f32>(p, 1.0);
    let local = vec3<f32>(dot(b.x, q), dot(b.y, q), dot(b.z, q));
    let half_size = b.extent.xyz;
    let inside = min(min(half_size.x - abs(local.x), half_size.y - abs(local.y)), half_size.z - abs(local.z));
    if b.extent.w <= 0.0 {
        return select(0.0, 1.0, inside > 0.0);
    }
    return saturate(inside / b.extent.w + 0.5);
}

// `shares` (x of the world's wetness, y of its snow) at `world_position`
// with the weather boxes over them: each in turn takes its own shares'
// place by how far inside it the point is, so the last one there wins.
fn weather_boxed(shares: vec2<f32>, world_position: vec3<f32>) -> vec2<f32> {
    var out = shares;
    let count = min(u32(frame.precipitation.z), MAX_WEATHER_BOXES);
    for (var i = 0u; i < count; i++) {
        let b = frame.weather_boxes[i];
        let weight = weather_box_inside(b, world_position);
        if weight > 0.0 {
            out = mix(out, b.values.xy, weight);
        }
    }
    return out;
}

// How much of the pixel being drawn is the snow slab lying on its item
// (`snow_cap_cover`, set by shader.wgsl's `pixel_surface_with`): the snow
// lying there is at least that (`weathered_lying`), so the damp ring at the
// edge of a dusting's patches isn't drawn over a slab. Until 2026-12-14 a
// slab under a porch roof was veined with dark lines where the patches of
// its partial share ended (Paul's porch steps).
var<private> slab_snow: f32 = 0.0;

// The `WeatherSurface` of the item being drawn (`DrawItem::weather`):
// set by shader.wgsl's `item_vertex` and `pixel_surface_with` from the
// item's code (`item_weather`), and 0 for anything else (the ground,
// grass), which takes the weather as the field says.
var<private> item_weather_code: f32 = 0.0;
const WEATHER_INTERIOR: f32 = 1.0;
const WEATHER_EXTERIOR: f32 = 2.0;
// Whether the item being drawn is a character's (`DrawItem::decal_role`):
// set beside `item_weather_code`. A character takes the rain but no snow
// (`weather_sample_as`): until 2026-12-14 snow settled on a walking
// character's hat, shoulders, back and legs (Paul's showcase video).
var<private> item_is_character: bool = false;

// `weather_field_sample` as the item being drawn is painted
// (`item_weather_code`): one painted Interior is as under a roof wherever
// it is, one painted Exterior as in the open, and neither has a crown
// over it.
fn weather_field_painted(world_position: vec3<f32>, ground: bool) -> vec4<f32> {
    var field = weather_field_sample(world_position, ground);
    if item_weather_code == WEATHER_INTERIOR {
        field.x = 0.0;
        field.w = 0.0;
    } else if item_weather_code == WEATHER_EXTERIOR {
        field.x = 1.0;
        field.w = 0.0;
    }
    return field;
}

// The weather at `world_position`: x the share of the world's wetness it
// has, y how deep a footprint is pressed there, z the share of the world's
// snow. The shares start as how exposed to the sky the place is (0 under a
// roof, in an Interior GraphicsVolume or a cell painted Interior, 1 in the
// open: `weather_field`), and each weather box (a WeatherVolume) there
// sets its own in their place, from 0 to 2.
fn weather_sample(world_position: vec3<f32>) -> vec3<f32> {
    return weather_sample_as(world_position, false, true).xyz;
}

// `weather_sample` for the ground (`ground`), which what's low doesn't
// shelter (`weather_cell_exposure`), with w how high the snow banks there
// against what stands in it, in units (0 for anything but the ground).
// Under `canopy` (false for a plant's own leaves, which are the crown)
// the plants' crowns keep some of the rain and snow off.
fn weather_sample_as(world_position: vec3<f32>, ground: bool, canopy: bool) -> vec4<f32> {
    var exposure = 1.0;
    let dust_count = min(frame.fog.dust_count.x, MAX_DUST);
    for (var i = 0u; i < dust_count; i++) {
        let b = fog_dust(i);
        if b.color.w > 0.5 {
            exposure *= 1.0 - dust_inside(b, world_position);
        }
    }
    let field = weather_field_painted(world_position, ground);
    var shares = weather_boxed(weather_open_shares(exposure * field.x, select(0.0, field.w, canopy)),
        world_position);
    if item_is_character {
        shares.y = 0.0;
    }
    let thickness = select(0.35, frame.weather.z, frame.weather.z > 0.0);
    let bank = select(0.0, min(field.z * SNOW_BANK.x, SNOW_BANK.y * thickness) * min(shares.y, 1.0), ground);
    // A plant's own leaves are the crown.
    weather_crown = select(1.0, field.w, canopy);
    return vec4<f32>(shares.x, field.y, shares.y, bank);
}

// Snow with a thickness lies on a solid item as a slab: its corners that
// face up are lifted (shader.wgsl's `item_vertex`), and the mesh's skirt
// (renderer/snow_caps.rs) is the slab's sides. How steep a face still holds
// it (its normal's height: none below the first, all of it from the
// second), the share of the ground's thickness that stays on things, and
// the lift in units by which a lifted pixel is all snow.
const SNOW_CAP_SLOPE: vec2<f32> = vec2<f32>(0.45, 0.8);
const SNOW_CAP_DEPTH: f32 = 0.7;
const SNOW_CAP_WHOLE: f32 = 0.04;
// The most the slab rises on an item, as a share of how wide the item is
// across the ground at its narrowest (shader.wgsl's `item_vertex`). (0.6
// until 2026-12-14: a stool's or a chair seat's slab stood as a block.)
const SNOW_CAP_ROOM: f32 = 0.45;
// The most the slab rises on a ledge of a bigger thing (a windowsill, a
// rail, a step on a house drawn as one model), as a share of how wide the
// ledge is at its narrowest (renderer/snow_caps.rs's `ledges`): a thin
// cap, as snow on a sill slides off what it can't hold.
const SNOW_LEDGE_ROOM: f32 = 0.35;
// A slab's sides lean in: its top is drawn in from the ledge's edge by this
// share of how far the snow rose there (a bank a little over 50 degrees off
// upright, about as steep as loose snow lies), and by no more than this
// share of the ledge's narrower width from each side (shader.wgsl's
// `item_vertex`). Upright sides read as a block cut from a sheet, not as
// snow that settled; at 0.85 of the rise a kerb-high pavement still carried
// a sharp-sided block, and at 0.42 of the width a crate's and a chair's top
// were drawn into a tent's ridge (both tried on Paul's scenes, 2026-12-14).
const SNOW_CAP_LEAN: vec2<f32> = vec2<f32>(1.3, 0.2);
// The snow on a ledge made of many faces (a car's roof and bonnet, a
// sculpted ledge) is rounded over its edge as a cushion (shader.wgsl's
// `item_vertex`, renderer/snow_caps.rs's `ledges`): the band it rounds over
// is at most this share of the ledge's narrower width and this many times
// the slab's depth (x, y); its rim rises this share of the depth (z); and
// its top leans out at most this steeply (w, rise over run). A crate's or a
// step's top, all edge, keeps its whole depth to the rim. Until 2026-12-18
// a finely made car carried a block its whole depth to the rim, sides sheer.
const SNOW_PILLOW: vec4<f32> = vec4<f32>(0.25, 1.5, 0.35, 2.5);
// How far a slab's sides are lit as if they faced up: the skirt's normals
// run from the top's to the thing's side's, which lit the foot of a bank as
// a wall. At 0.8 the crease between a crate's or a kerb's top and its slab's
// side read as a cut edge.
const SNOW_CAP_BANK: f32 = 2.0;
// How far the grain of a slab's surface tips it (as `SNOW_GRAIN`), and how
// many grains a unit (world space, so a slab's sides are as fine as its top).
const SNOW_SLAB_GRAIN: vec2<f32> = vec2<f32>(0.18, 3.1);
// The least and most of that depth a place holds (`snow_cap_uneven`).
// (0.6 to 1.15 until 2026-12-18, two fifths of it in lumps a third of a
// unit across: on a car the slab's top was a row of humps.)
const SNOW_CAP_UNEVEN: vec2<f32> = vec2<f32>(0.6, 1.15);
// How far, in radians, a slab's side has turned by its foot: past straight
// out, so the foot droops over the thing's edge as settled snow does.
const SNOW_SLAB_TURN: f32 = 1.75;
// How uneven the foot of a slab's side is: it stands up to this share of
// the slab's depth off the thing's edge, in waves this many units long,
// and blends into the thing's side over this many units. (Tongues 0.45
// units across and up to 0.18 of the depth until 2026-12-15, 0.55 while the
// sides stood upright: along a porch step's edge they read as jagged, and
// the thing's side showed between them stretched up the slab. Paul: "the
// snow is not it looks jagged".)
const SNOW_CAP_FOOT: vec3<f32> = vec3<f32>(0.04, 1.6, 0.03);

// The share of the slab's depth that lies over `place`: deeper here and
// shallower there, by the place alone (so corners that meet still rise
// together). A slab of one depth on every chair, pot and sill looked cut
// from a sheet.
fn snow_cap_uneven(place: vec2<f32>) -> f32 {
    return mix(SNOW_CAP_UNEVEN.x, SNOW_CAP_UNEVEN.y,
        0.6 * cloud_noise2(place * 0.9 + 11.0) + 0.4 * cloud_noise2(place.yx * 2.7));
}

// The way the snow lying on a thing faces at a point of its slab whose
// mesh normal is `n`, `rise` units up a slab `top` units deep: a slab's
// top faces up, and its side (the skirt) turns over from the top's way to
// straight out down its height as a quarter round, the way snow settled on
// a step's or a deck's edge is rounded. Until 2026-12-14 a side was lit as
// one flat face leaning in (`SNOW_CAP_BANK`), and a step's snow read as a
// slab with a chamfered edge (Paul: "snow is smooth, not flat or chamfered
// like an angle").
//
// The turn eases in from the top and out at the foot, so the side meets
// the top with no crease and the foot droops out over the thing's edge, a
// cushion's; and a face of the mesh that is part side and part top (the
// segments of a rounded edge, shaded smooth) goes over from the one to the
// other as its normal does, not at once. Until 2026-12-15 the turn began
// at the side's top at full speed and a face bent less than a third of the
// way out was lit as the top: a dark seam ran along each of Paul's porch
// steps where their snow's top met its side.
fn snow_slab_rounded(n: vec3<f32>, rise: f32, top: f32) -> vec3<f32> {
    let flat = normalize(n + vec3<f32>(0.0, SNOW_CAP_BANK, 0.0));
    let out = vec3<f32>(n.x, 0.0, n.z);
    let side = length(out);
    if side < 0.05 || top <= 1e-3 {
        return flat;
    }
    // From the top's edge (whole rise: facing up) to the foot (out, and a
    // little down).
    let down = smoothstep(0.0, 1.0, 1.0 - saturate(rise / top));
    let turn = down * SNOW_SLAB_TURN;
    let rounded = normalize(vec3<f32>(0.0, cos(turn), 0.0) + out / side * sin(turn));
    return normalize(mix(flat, rounded, smoothstep(0.1, 0.45, side)));
}

// The color of the snow lying on a thing at `p`: a little lighter and
// darker grain by grain, in world space.
fn snow_slab_color(p: vec3<f32>) -> vec3<f32> {
    return SNOW_COLOR * (0.95 + 0.08 * cloud_noise3(p * SNOW_SLAB_GRAIN.y + 7.0));
}

// The normal of the snow lying on a thing at `p` on a face facing `slab`:
// tipped by the grain of a noise in world space (the gradient of
// `cloud_noise3`, across the face), so it is the same however the thing's
// texture lies, and fades out with distance as the ground's does.
fn snow_slab_normal(p: vec3<f32>, slab: vec3<f32>) -> vec3<f32> {
    let q = p * SNOW_SLAB_GRAIN.y;
    let h = 0.35;
    let here = cloud_noise3(q);
    let grad = vec3<f32>(cloud_noise3(q + vec3<f32>(h, 0.0, 0.0)) - here,
        cloud_noise3(q + vec3<f32>(0.0, h, 0.0)) - here,
        cloud_noise3(q + vec3<f32>(0.0, 0.0, h)) - here) / h;
    let across = grad - slab * dot(grad, slab);
    let reach = 1.0 - smoothstep(SNOW_GRAIN_REACH.x, SNOW_GRAIN_REACH.y,
        distance(frame.camera_position.xyz, p));
    return normalize(slab - across * SNOW_SLAB_GRAIN.x * reach);
}

// How much of a point the snow lifted by `rise` units of a slab `top` units
// deep is snow (shader.wgsl's `pixel_surface`): all of the slab's top; its
// side from a softly waving line just off the thing's edge up; and none
// where there's no snow at this very point (under a roof or in a weather box
// that a big thing's corners are outside of).
fn snow_cap_cover(world_position: vec3<f32>, rise: f32, top: f32) -> f32 {
    if rise <= 0.0 {
        return 0.0;
    }
    let here = min(weather_sample(world_position).z, 1.0);
    let wave = cloud_noise2(world_position.xz / SNOW_CAP_FOOT.y + 5.0);
    let foot = SNOW_CAP_FOOT.x * top * wave;
    // A partial share (under a crown, where shelter begins) lies in the
    // same patches as on what isn't lifted (`weather_patches`) only while
    // it's a dusting: a slab that has risen is snow all over, thinner where
    // the share is less (`snow_cap` lifts by the share). Until 2026-12-14
    // the slab under a porch roof rose by the drift's share and was white
    // only in patches, the thing's flat average color between them (Paul:
    // "discoloration" on the porch's steps).
    // (How high the slab stands at this very point: `top` is blended
    // between the item's corners, and a big thing's corners can be out in
    // the open while this point is under a roof or a crown.)
    let settled = max(snow_patches(world_position.xz, here),
        smoothstep(SNOW_CAP_WHOLE, 2.0 * SNOW_CAP_WHOLE, min(top, snow_cap(world_position, 1.0))));
    return smoothstep(foot, foot + SNOW_CAP_FOOT.z, rise) * settled;
}

// How far, in units, the snow lifts a corner at `world_position` whose
// normal's height is `up`: nothing without cover or thickness, on a steep
// face, or under shelter, and up to twice as far in a weather box whose
// snow is deeper. It depends on nothing else, so corners in one place that
// face one way rise together.
fn snow_cap(world_position: vec3<f32>, up: f32) -> f32 {
    let cover = frame.weather.y;
    let thickness = frame.weather.z;
    if cover <= 0.0 || thickness <= 0.0 || up <= SNOW_CAP_SLOPE.x {
        return 0.0;
    }
    // Thin cover is a dusting; it has its whole depth by full cover, as
    // the ground's has (terrain.wgsl).
    return smoothstep(SNOW_CAP_SLOPE.x, SNOW_CAP_SLOPE.y, up) * smoothstep(0.2, 0.9, cover)
        * thickness * SNOW_CAP_DEPTH * snow_cap_uneven(world_position.xz)
        * weather_sample(world_position).z;
}

// How deep the snow lies at `world_position`, as a share of its thickness:
// what `weather_field` and the weather boxes leave of it. (Interior
// GraphicsVolumes aren't counted: the snow's normal doesn't bank at their
// faces. Nor are prints: their shape is in the print map, `weather_print`.)
fn weather_snow_depth(world_position: vec3<f32>, ground: bool) -> f32 {
    let field = weather_field_painted(world_position, ground);
    let share = weather_boxed(weather_open_shares(field.x, field.w), world_position).y;
    weather_crown = field.w;
    let thickness = select(0.35, frame.weather.z, frame.weather.z > 0.0);
    // The drift against what stands in it, as a share of the thickness.
    let bank = select(0.0, min(field.z * SNOW_BANK.x, SNOW_BANK.y * thickness) / thickness
        * min(share, 1.0), ground);
    return snow_patch_depth(world_position.xz, share) + bank;
}

// The ground's height under `world_position` from `weather_field`'s
// roof heights (the sky-visibility rays pass plants' crowns and land on
// the ground under them; nothing that's drawn only, as grass is, stops
// them), or -1e9 outside the field, without one, or where a cell saw open
// sky.
fn weather_ground_y(world_position: vec3<f32>) -> f32 {
    if frame.weather.w <= 0.5 || frame.weather_bounds.w <= 0.0 || frame.weather_bounds.z <= 0.0 {
        return -1.0e9;
    }
    let size = i32(frame.weather_bounds.w);
    let grid = (world_position.xz - frame.weather_bounds.xy) / frame.weather_bounds.z - 0.5;
    if grid.x < 0.0 || grid.y < 0.0 || grid.x > f32(size) - 1.0 || grid.y > f32(size) - 1.0 {
        // Past the near field, the far field's (coarser) roofs.
        let c = weather_far_corners(world_position);
        let far = vec4<f32>(c.c00.x, c.c10.x, c.c01.x, c.c11.x);
        if c.fade <= 0.0 || min(min(far.x, far.y), min(far.z, far.w)) <= -1.0e8 {
            return -1.0e9;
        }
        return weather_far_mix(c, far);
    }
    let x0 = i32(floor(grid.x));
    let z0 = i32(floor(grid.y));
    let f = fract(grid);
    let roofs = vec4<f32>(weather_cell(x0, z0, size).x, weather_cell(x0 + 1, z0, size).x,
        weather_cell(x0, z0 + 1, size).x, weather_cell(x0 + 1, z0 + 1, size).x);
    if min(min(roofs.x, roofs.y), min(roofs.z, roofs.w)) <= -1.0e8 {
        return -1.0e9;
    }
    return mix(mix(roofs.x, roofs.y, f.x), mix(roofs.z, roofs.w, f.x), f.y);
}

// How deep a patch of snow is (a share of the whole depth) where only a
// `share` of the world's snow reaches (under a crown, where shelter
// begins): thinner than in the open, and none between the patches.
fn snow_patch_depth(place: vec2<f32>, share: f32) -> f32 {
    if share <= 0.0 || share >= 1.0 {
        return max(share, 0.0);
    }
    return snow_patches(place, share) * (0.4 + 0.6 * share);
}

// How far the snow lifts level ground at `world_position`, in units, from
// its `weather_sample_as` (ground) `sample`: the whole thickness heaped into
// drifts, in patches where only a share reaches (as they're colored,
// `weathered_lying`), pressed down where it's trodden, and banked against
// what stands in it. Thin cover is a dusting; it has its whole depth by
// full cover. Only trodden ground (most of a unit pressed) sinks: a lone
// footprint is a fraction of a unit, and its shape is the shading's
// (`weather_print`).
fn snow_ground_lift(world_position: vec3<f32>, sample: vec4<f32>) -> f32 {
    let trodden = smoothstep(0.3, 0.9, sample.y);
    return smoothstep(0.2, 0.9, frame.weather.y) * (frame.weather.z
        * snow_drift(world_position.xz) * snow_patch_depth(world_position.xz, sample.z)
        * (1.0 - trodden * 0.85) + sample.w);
}

// How much snow has settled on a plant's leaf or blade at `world_position`
// near the ground, 0 to 1: between the blades of grass and round the stems
// up to the snow's surface, and raggedly a little over it, so the snow's
// edge isn't a line drawn across the grass. None on a plant that stands
// under a roof (its ground is the roof's top, above it). The clumps reach
// over the surface by this share of the depth plus up to this much more
// (by noise), and 0.03 units.
const SNOW_AMONG_BLADES: vec2<f32> = vec2<f32>(0.08, 0.3);
fn snow_among_blades(world_position: vec3<f32>) -> f32 {
    if frame.weather.y <= 0.0 || frame.weather.z <= 0.0 {
        return 0.0;
    }
    return snow_among_blades_over(world_position, weather_ground_y(world_position));
}

// `snow_among_blades` for a plant whose ground's height (`ground`, world Y)
// is known, as a grass tuft's root is: anywhere, not only inside
// `weather_field`, where the ground is found from the sky rays.
fn snow_among_blades_over(world_position: vec3<f32>, ground: f32) -> f32 {
    if frame.weather.y <= 0.0 || frame.weather.z <= 0.0 {
        return 0.0;
    }
    let over = world_position.y - ground;
    if over < -0.1 || over > 2.5 * frame.weather.z + 0.5 {
        return 0.0;
    }
    let at = vec3<f32>(world_position.x, ground + 0.05, world_position.z);
    let depth = snow_ground_lift(at, weather_sample_as(at, true, true));
    if depth <= 0.005 {
        return 0.0;
    }
    let ragged = 0.6 * cloud_noise2(world_position.xz * 5.3 + 11.0)
        + 0.4 * cloud_noise2(world_position.xz * 17.0 + world_position.y * 9.0);
    let reach = depth * (1.0 + SNOW_AMONG_BLADES.x + SNOW_AMONG_BLADES.y * ragged) + 0.03;
    return 1.0 - smoothstep(reach - 0.06 - 0.1 * depth, reach, over);
}

// How the depth of the snow changes over the ground at `world_position`
// (x and z, a share of its thickness a unit): it banks up to nothing where
// shelter begins and steps where a weather box's snow does.
fn weather_snow_gradient(world_position: vec3<f32>, ground: bool) -> vec2<f32> {
    let field = frame.weather.w > 0.5 && frame.weather_bounds.w > 0.0 && frame.weather_bounds.z > 0.0;
    if !field && frame.precipitation.z < 0.5 {
        return vec2<f32>(0.0);
    }
    // Half a cell of the field, or half a unit without one.
    let reach = select(0.5, 0.5 * frame.weather_bounds.z, field);
    let depth = vec4<f32>(weather_snow_depth(world_position + vec3<f32>(reach, 0.0, 0.0), ground),
        weather_snow_depth(world_position - vec3<f32>(reach, 0.0, 0.0), ground),
        weather_snow_depth(world_position + vec3<f32>(0.0, 0.0, reach), ground),
        weather_snow_depth(world_position - vec3<f32>(0.0, 0.0, reach), ground));
    return vec2<f32>(depth.x - depth.y, depth.z - depth.w) / (2.0 * reach);
}

// The snow's print map. How many levels a cell's numbers have to one whole
// depth (must match `WEATHER_PRINT_LEVELS` in draw_list.rs), how far a print
// presses the snow down at most (a share of its depth: trodden snow is
// packed, not gone), how high the rim pushed out round a deep print stands
// (a share of the snow's depth), and the units from the map's edge over
// which prints fade out.
const PRINT_LEVELS: f32 = 1024.0;
const PRINT_PRESS: f32 = 0.85;
const PRINT_RIM: f32 = 0.2;
const PRINT_FADE: f32 = 4.0;
// How strongly a print's walls tip the snow's normal (1 is the true slope),
// the steepest they tip it (the tangent of the slope), how much darker its
// walls are for the sky they don't see, and its floor at the snow's whole
// depth.
const PRINT_RELIEF: f32 = 1.25;
const PRINT_STEEPEST: f32 = 2.6;
const PRINT_WALL_SHADE: f32 = 0.2;
const PRINT_FLOOR_SHADE: f32 = 0.1;
// How far a print's floor takes the packed snow's color at its whole depth.
const PRINT_PACKED: f32 = 0.7;
// A print's outline is read up to this many units to either side (by
// noise), so its edge crumbles, and a print is from `PRINT_VARY.x` to `.y`
// as deep along its length, by noise about a unit across.
const PRINT_RAGGED: f32 = 0.07;
const PRINT_VARY: vec2<f32> = vec2<f32>(0.75, 1.15);
// A print's detail is drawn out to the first distance (units from the
// camera) and gone by the second: lumps (how high, in units for snow a
// unit thick, on its floor, walls and rim), clumps (the share of cells
// of `PRINT_CLUMP_CELLS` to a unit with one, in its floor and on its rim,
// and how steep their sides are) and a boot's tread (lugs `.x` to a unit
// along the sole, zig-zagging `.y` times a unit across it, `.z` units
// high, drawn out to `PRINT_TREAD_REACH`, and how much their grooves are
// shaded).
const PRINT_DETAIL_REACH: vec2<f32> = vec2<f32>(14.0, 30.0);
const PRINT_LUMPS: vec3<f32> = vec3<f32>(0.05, 0.09, 0.1);
const PRINT_CLUMPS: vec2<f32> = vec2<f32>(0.28, 0.5);
const PRINT_CLUMP_CELLS: f32 = 6.0;
const PRINT_CLUMP_SLOPE: f32 = 4.0;
const PRINT_TREAD: vec3<f32> = vec3<f32>(11.0, 3.5, 0.006);
const PRINT_TREAD_REACH: vec2<f32> = vec2<f32>(6.0, 12.0);
const PRINT_TREAD_SHADE: f32 = 0.15;

// How lumpy snow tips the normal at `place` for lumps a unit high: the
// slope of noise a few print cells across.
fn print_lumps(place: vec2<f32>) -> vec2<f32> {
    let p = place * 6.5;
    let here = cloud_noise2(p) + 0.5 * cloud_noise2(p * 2.3 + 9.0);
    let apart = 0.04;
    let q = (place + vec2<f32>(apart, 0.0)) * 6.5;
    let r = (place + vec2<f32>(0.0, apart)) * 6.5;
    return vec2<f32>(here - cloud_noise2(q) - 0.5 * cloud_noise2(q * 2.3 + 9.0),
        here - cloud_noise2(r) - 0.5 * cloud_noise2(r * 2.3 + 9.0)) / apart;
}

// How far the snow is pressed down in print cell (`ix`, `iz`), as a share
// of its depth: positive in a print, negative on the rim round one. `first`
// is the map's first entry in `weather_field` and `fill` how far prints
// have filled in since they were stamped.
fn print_cell(ix: i32, iz: i32, size: i32, first: u32, fill: f32) -> f32 {
    let index = u32(clamp(iz, 0, size - 1) * size + clamp(ix, 0, size - 1));
    // Two 12-bit numbers in one whole f32: the press, then the rim.
    let packed = u32(weather_field[first + index / 4u][index % 4u]);
    let press = max(f32(packed & 0xFFFu) / PRINT_LEVELS - fill, 0.0);
    let rim = max(f32(packed >> 12u) / PRINT_LEVELS - fill, 0.0);
    return press - PRINT_RIM * rim * (1.0 - saturate(press * 8.0));
}

// The snow's prints at `world_position`: x how far it's pressed down there
// (a share of its depth: positive in a print, negative on a rim), yz how
// that changes over the ground along x and z (a unit), w how much the map
// counts there (1 inside it, fading to 0 at its edge and with no map).
// Read through a smooth 3 by 3 kernel (a quadratic B-spline), so a print's
// walls have no facets a cell wide.
fn weather_print(world_position: vec3<f32>) -> vec4<f32> {
    let cells = frame.weather_prints.z;
    if frame.weather.w <= 0.5 || cells <= 0.0 || frame.weather_prints.w <= 0.0 {
        return vec4<f32>(0.0);
    }
    let size = i32(frame.weather_prints.w);
    let at = (world_position.xz - frame.weather_prints.xy) * cells;
    let edge = min(min(at.x, at.y), min(f32(size) - at.x, f32(size) - at.y)) / cells;
    if edge <= 0.0 {
        return vec4<f32>(0.0);
    }
    let first = u32(frame.weather_bounds.w * frame.weather_bounds.w);
    let fill = frame.precipitation.w;
    // The nearest cell's middle, and how far from it, from -0.5 to 0.5.
    let grid = at - 0.5;
    let near = round(grid);
    let t = grid - near;
    let x0 = i32(near.x);
    let z0 = i32(near.y);
    // Each axis's three weights, and how they change.
    let wx = vec3<f32>(0.5 * (0.5 - t.x) * (0.5 - t.x), 0.75 - t.x * t.x, 0.5 * (0.5 + t.x) * (0.5 + t.x));
    let wz = vec3<f32>(0.5 * (0.5 - t.y) * (0.5 - t.y), 0.75 - t.y * t.y, 0.5 * (0.5 + t.y) * (0.5 + t.y));
    let dx = vec3<f32>(t.x - 0.5, -2.0 * t.x, t.x + 0.5);
    let dz = vec3<f32>(t.y - 0.5, -2.0 * t.y, t.y + 0.5);
    var pressed = 0.0;
    var slope = vec2<f32>(0.0);
    for (var j = 0; j < 3; j++) {
        for (var i = 0; i < 3; i++) {
            let here = print_cell(x0 + i - 1, z0 + j - 1, size, first, fill);
            pressed += wx[i] * wz[j] * here;
            slope += vec2<f32>(dx[i] * wz[j], wx[i] * dz[j]) * here;
        }
    }
    return vec4<f32>(pressed, slope * cells, saturate(edge / PRINT_FADE));
}

// How wet (x) and how pooled under a puddle (y) a surface at
// `world_position` facing `up` (its normal's height) is, each from 0 to 1,
// given the share of the world's wetness it has (`weather_sample`'s x: how
// exposed to the sky it is, or what a weather box sets, where above 1 it's
// wetter than the open, up to soaked). Water runs off undersides and down
// walls in streaks, and stands only on level ground (`pools`), in puddles.
fn weather_wet(world_position: vec3<f32>, up: f32, share: f32, pools: bool, ground: bool,
    cavity: f32) -> vec3<f32> {
    if frame.weather.x <= 0.0 || share <= 0.001 {
        return vec3<f32>(0.0);
    }
    let wetness = min(frame.weather.x * max(share, 1.0), 1.0);
    let exposure = min(share, 1.0);
    let place = world_position.xz;
    let wall = 1.0 - smoothstep(0.3, 0.7, abs(up));
    let streaks = cloud_noise2(vec2<f32>(dot(place, vec2<f32>(2.9, 2.3)), world_position.y * 0.35));
    let run = mix(1.0, mix(WET_WALL_DRY, 1.0, smoothstep(0.3, 0.7, streaks)), wall);
    let wet = wetness * exposure * smoothstep(-1.0, -0.2, up) * run;
    if !pools {
        return vec3<f32>(wet, 0.0, 0.0);
    }
    let away = distance(frame.camera_position.xyz, world_position);
    weather_puddle_blur = smoothstep(PUDDLE_REACH.x, PUDDLE_REACH.y, away);
    let near = 1.0 - smoothstep(WET_SHEEN_REACH.x, WET_SHEEN_REACH.y, away);
    // On the ground, water stands in the hollows the far field knows
    // (`weather_hollows`, the same at every distance); elsewhere, and past
    // it, in noise patches.
    var water = water_standing(place, up, wetness, cavity, -1.0, ground);
    // A road that marks its low spots holds water there, not in noise
    // patches over its crown (`water_on_lows`).
    if !ground && weather_lows.x >= 0.0 {
        water = water_on_lows(place, up, wetness, weather_lows.x);
    }
    if ground {
        let hollows = weather_hollows(world_position);
        if hollows.y > 0.0 {
            water = mix(water, water_standing(place, up, wetness, cavity, hollows.x, ground), hollows.y);
        }
    }
    let shown = exposure * near;
    return vec3<f32>(wet, water.x * shown, water.y * min(exposure, 1.0) * near);
}

// The water on a road that marks how low it lies (`weather_lows.x`, 0 on
// the crown to 1 at a curb's foot), as `water_standing` gives it. Marks
// change only across the road, so a plain threshold on them would draw
// straight edges the length of it. Instead noise anchored to the world
// (so it stays put as you move) breaks the low spots up: along the road
// into pools a few units long with damp road between them
// (`LOWS_POOLED`: how many units a stretch runs, and the least share a
// gap keeps), and at their edges by up to `LOWS_RAGGED` of the marks
// either way. The film of gathered water thins gradually from a pool to
// the crown (`LOWS_FILM`: the lowness it starts at and is thickest at, and
// how thick it gets there, short of standing water), and a pool's mirror
// edge is feathered over `LOWS_FEATHER` units of depth, inside a narrow band
// of thicker film (`LOWS_SHORE`, units of depth) where it thins out, so no
// pool ends at a crisp line. A pool needs a low spot `LOWS_STANDING` deep:
// .x at the first puddles, .y when soaked through (deeper than a plain
// hollow's `PUDDLE_HOLLOW.y`, so even then about a third of a lane is
// under water, along the curbs and in the ruts, and the rest stays damp).
const LOWS_POOLED: vec2<f32> = vec2<f32>(5.0, 0.2);
const LOWS_RAGGED: f32 = 0.16;
const LOWS_FILM: vec3<f32> = vec3<f32>(0.04, 0.4, 0.45);
const LOWS_SHORE: f32 = 0.05;
const LOWS_STANDING: vec2<f32> = vec2<f32>(0.3, 0.1);
const LOWS_FEATHER: f32 = 0.035;
fn water_on_lows(place: vec2<f32>, up: f32, wetness: f32, lows: f32) -> vec2<f32> {
    let rising = smoothstep(WET_GATHER.x, WET_GATHER.y, wetness);
    let level = smoothstep(0.75, 0.95, up);
    if rising <= 0.0 || level <= 0.0 {
        return vec2<f32>(0.0);
    }
    // Stretched along x and z alike: a road may run any way.
    let stretch = 0.7 * cloud_noise2(place / LOWS_POOLED.x + 61.0)
        + 0.3 * cloud_noise2(place / (0.4 * LOWS_POOLED.x) + 23.0);
    let pooled = mix(LOWS_POOLED.y, 1.35, smoothstep(0.3, 0.7, stretch));
    let ragged = 0.6 * cloud_noise2(place * 0.8 + 13.0)
        + 0.4 * mix(cloud_noise2(place * 2.6 + 71.0), 0.5, weather_puddle_blur) - 0.5;
    let low = max(lows * pooled + 2.0 * LOWS_RAGGED * ragged * smoothstep(0.0, 0.15, lows), 0.0);
    let film = level * rising * LOWS_FILM.z * smoothstep(LOWS_FILM.x, LOWS_FILM.y, low);
    let needed = mix(LOWS_STANDING.x, LOWS_STANDING.y, smoothstep(PUDDLE_START, 1.0, wetness));
    let depth = puddle_depth(place, LOWS_DEEPEST * low);
    let wet_enough = smoothstep(PUDDLE_START, 0.5, wetness);
    let feather = LOWS_FEATHER + 0.5 * PUDDLE_BLUR * weather_puddle_blur;
    let standing = smoothstep(0.93, 0.995, up) * wet_enough
        * smoothstep(needed - feather, needed + feather, depth);
    // (Only round a low spot: never over the crown, whatever its noise.)
    let shore = level * wet_enough * smoothstep(LOWS_FILM.x, LOWS_FILM.y, low)
        * smoothstep(needed - LOWS_FEATHER - LOWS_SHORE, needed - LOWS_FEATHER, depth);
    return vec2<f32>(standing, max(max(film, mix(film, 1.0, 0.45 * shore)), standing));
}

// The water standing on a surface at `place` facing `up`, for the ground's
// hollow there (below 0 not known): x how much is in puddles, y how much
// gathered in its low spots. A coarse part (bark, rough stone: roughness
// `WET_GATHER_ROUGH`) holds only `1 - WET_PUDDLE_COARSE` of the puddles a
// smooth one does: the water soaks in and runs off between its grains,
// where soaked, the top of Overgrown Street's fallen log stood in noise
// puddles that mirrored the sky (Paul, 2026-12-25: "looks like plastic").
// The ground (terrain) keeps its own: its hollows say where water stands.
const WET_PUDDLE_COARSE: f32 = 1.0;
// The ground where its hollows aren't known (past where the far field
// hands over to noise, `weather_hollows`) holds puddles over this share
// of it when soaked, and gathers water as far as `WET_GATHER_GROUND_NOISE`
// spreads it: about what a road's or a yard's hollows hold. With a part's
// share (`PUDDLE_COVER` 0.4, and half the rest under gathered water)
// until 2026-12-25, Overgrown Street's road shone as a sheet of sky from
// some 100 units off, past the hollows, where the road nearer the camera
// held its few pools along the curbs (101 of 255 against 64 dry, seen
// from high up; Paul: "everything is appearing white off in the
// distance", and the water "super reflective like a mirror").
const PUDDLE_GROUND_COVER: f32 = 0.15;
const WET_GATHER_GROUND_NOISE: f32 = 0.25;
fn water_standing(place: vec2<f32>, up: f32, wetness: f32, cavity: f32, hollow: f32,
    ground: bool) -> vec2<f32> {
    let coarse = smoothstep(WET_GATHER_ROUGH.x, WET_GATHER_ROUGH.y, gathering_roughness);
    let held = select(1.0 - WET_PUDDLE_COARSE * coarse, 1.0, ground);
    var pooled = puddle_in(place, wetness, hollow);
    if ground && hollow < 0.0 {
        pooled = puddle_at_cover(place, wetness, PUDDLE_GROUND_COVER);
    }
    return vec2<f32>(held * smoothstep(0.93, 0.995, up) * pooled,
        wet_gathered(place, up, wetness, cavity, hollow, ground));
}

// Water gathers first where a surface lies low: in its own cracks, seams
// and hollows (`cavity`, from its height or ambient occlusion map: 0
// raised, 1 the deepest, below 0 not known) and in the world's broad low
// spots (smooth noise over x and z, so they stay put), and only on what's
// nearly level. As it gets wetter the water spreads out of the cracks into
// the hollows around them. How much of the surface at `place` facing `up`
// is under gathered water at `wetness`, from 0 to 1, with soft edges.
// `WET_GATHER` is the wetness it starts at and where the low spots alone
// (with no cavity) would be full; `WET_GATHER_CAVITY` is how much the
// surface's own cavities count against the broad low spots.
const WET_GATHER: vec2<f32> = vec2<f32>(0.12, 1.0);
const WET_GATHER_CAVITY: f32 = 0.55;
const WET_GATHER_EDGE: f32 = 0.09;
// How much of a level surface that isn't the ground gathers water when
// soaked: a smooth one (a table, a flat roof) most of it, a rough, porous
// one (bark, rough stone) only its deepest cracks, as it soaks the water up
// and its bumps shed it (`WET_GATHER_SPREAD`, from smooth to rough, over
// the roughnesses `WET_GATHER_ROUGH`). Until 2026-12-25 every level top
// was all but covered in falling rain: a fallen log in Paul's forest wore
// a smooth, pale sheet over its bark. `gathering_roughness` is the
// surface's own (set by `weathered_lying` before it asks).
const WET_GATHER_SPREAD: vec2<f32> = vec2<f32>(0.85, 0.2);
const WET_GATHER_ROUGH: vec2<f32> = vec2<f32>(0.35, 0.7);
var<private> gathering_roughness: f32 = 0.0;
fn wet_gathered(place: vec2<f32>, up: f32, wetness: f32, cavity: f32, hollow: f32,
    ground: bool) -> f32 {
    let level = smoothstep(0.75, 0.95, up);
    let rising = smoothstep(WET_GATHER.x, WET_GATHER.y, wetness);
    if level <= 0.0 || rising <= 0.0 {
        return 0.0;
    }
    let lows = 1.0 - (0.6 * cloud_noise2(place * 0.06 + 3.1) + 0.4 * cloud_noise2(place * 0.21 + 47.0));
    var score = lows;
    // Soaked ground isn't one sheet of water: it gathers in the low half.
    let coarse = smoothstep(WET_GATHER_ROUGH.x, WET_GATHER_ROUGH.y, gathering_roughness);
    var spread = select(mix(WET_GATHER_SPREAD.x, WET_GATHER_SPREAD.y, coarse),
        select(0.55, WET_GATHER_GROUND_NOISE, hollow < 0.0), ground);
    if hollow >= 0.0 {
        // The ground's own hollows (`weather_hollows`) decide.
        score = mix(saturate(hollow / WET_GATHER_HOLLOW), lows, 0.3);
    }
    if cavity >= 0.0 {
        score = mix(score, saturate(cavity), WET_GATHER_CAVITY);
    }
    let threshold = 0.98 - spread * rising;
    return level * smoothstep(threshold - WET_GATHER_EDGE, threshold + WET_GATHER_EDGE, score);
}
// Water on the ground (`weathered_lying` with `ground`): the mud round
// it and how much of the ground's color the mud takes where water has
// gathered; the murky water of a puddle and how much of its color is the
// silt's; the roughest a puddle's surface gets in its rougher patches;
// how much of a puddle floats with bits of leaf and grass (a threshold on
// noise from 0 to 1: higher, fewer) and how rough they are.
const WET_MUD: vec3<f32> = vec3<f32>(0.075, 0.058, 0.04);
const WET_MUD_SHARE: f32 = 0.45;
const MURKY_WATER: vec3<f32> = vec3<f32>(0.05, 0.042, 0.03);
const MURKY_SHARE: f32 = 0.55;
const PUDDLE_ROUGHEST: f32 = 0.2;
// How smooth a puddle's calmest water is, and where it thins out at its
// edge, how rough it gets, up to `PUDDLE_SHALLOW`, over the shallowest
// `PUDDLE_SHALLOW_SHARE` of it. Until 2026-12-25 a puddle was as smooth as
// `WET_ROUGHNESS` edge to edge, and only the scene pass knew its rough
// patches, so screen-space and traced reflections stood in it as in a
// mirror (Paul: "super reflective like a mirror ... might need to be
// toned down a bit"); now they blur with them, and the wind ripples it
// (`puddle_ripple`). A rougher calm (0.13) spread a sun high overhead into
// a white glare over the whole puddle.
const PUDDLE_STILLEST: f32 = 0.08;
const PUDDLE_SHALLOW: f32 = 0.32;
const PUDDLE_SHALLOW_SHARE: f32 = 0.6;
const PUDDLE_RAINED: f32 = 0.3;

// How rough the water standing on a surface of `roughness` is at `place`,
// where `pooled` (0 to 1) of it is under water: a puddle is no pane of
// glass. On the ground breaths of wind and silt roughen it in patches up
// to `PUDDLE_ROUGHEST`, and anywhere it's rougher where it thins out at
// its edge. The prepass marks the same, so screen-space and traced
// reflections blur with it.
fn puddle_roughness(place: vec2<f32>, roughness: f32, ground: bool, pooled: f32) -> f32 {
    var still = min(roughness, PUDDLE_STILLEST);
    if ground {
        still = mix(PUDDLE_STILLEST, PUDDLE_ROUGHEST,
            smoothstep(0.35, 0.75, cloud_noise2(place * 0.8 + 61.0)));
    }
    // Falling rain rings the water, and its rings are drawn only near
    // (`weather_dimples`, `DIMPLE_REACH`); further off, smaller than a
    // pixel, they roughen it instead, as the puddles blur
    // (`weather_puddle_blur`), up to `PUDDLE_RAINED`: a far puddle in the
    // rain mirrored the sky as smoothly as a still one.
    let rained = saturate(frame.precipitation.x) * weather_puddle_blur;
    still = mix(still, max(still, min(roughness, PUDDLE_RAINED)), rained);
    return mix(max(still, min(roughness, PUDDLE_SHALLOW)), still,
        smoothstep(0.0, PUDDLE_SHALLOW_SHARE, pooled));
}
const PUDDLE_DEBRIS: f32 = 0.74;
const PUDDLE_DEBRIS_ROUGHNESS: f32 = 0.8;
// How deep a hollow in the ground is (units) where gathered water is
// surest (`wet_gathered`).
const WET_GATHER_HOLLOW: f32 = 0.12;

// How rough gathered water leaves a surface: from WET_GATHERED_ROUGHNESS.y
// at its thin edge to .x where it's deepest (a film over the grains, then
// standing water). Darker still where it stands (`WET_GATHERED_DARKENING`
// of the soaked colour on a porous surface).
const WET_GATHERED_ROUGHNESS: vec2<f32> = vec2<f32>(0.05, 0.25);
const WET_GATHERED_DARKENING: f32 = 0.5;

// Seconds between a shore's swashes, out of step along it: the water's
// surf line (water.wgsl's `water_shore_surf`) and the sheet and film it
// leaves on the sand (terrain.wgsl's `shore_swash`) keep the same time.
const SURF_PERIOD: f32 = 9.0;
// Where the swash at `rest` (world X and Z) is in its coming and going at
// `time`, in radians: `0.5 + 0.5 * sin` of it is how far it has come in,
// 1 at the top of its run.
fn shore_surge_angle(rest: vec2<f32>, time: f32) -> f32 {
    let phase = 6.2832 * cloud_noise2(rest * 0.012 + vec2<f32>(-4.1, 2.2));
    return 6.2832 * time / SURF_PERIOD + 3.0 * phase;
}
fn gathered_roughness(roughness: f32, film: f32, gathered: f32) -> f32 {
    let standing = mix(WET_GATHERED_ROUGHNESS.y, WET_GATHERED_ROUGHNESS.x, gathered);
    return mix(film, min(roughness, standing), smoothstep(0.0, 0.35, gathered));
}

// The ground's film of water (`weathered_lying` with `ground`): its own
// roughness drawn toward WET_FILM_GROUND, never smoother than that for a
// film (only gathered water and puddles are). Drawing toward one value
// evens out a texture's rough and smooth patches, where `weather_film`'s
// share of each kept them apart: the smooth patches of the asphalt's map
// shone as pale blotches.
const WET_FILM_GROUND_SHARE: f32 = 0.15;
fn ground_film(roughness: f32, away: f32) -> f32 {
    let film = min(roughness, mix(roughness, WET_FILM_GROUND, WET_FILM_GROUND_SHARE));
    return mix(film, roughness, smoothstep(WET_SHEEN_REACH.x, WET_SHEEN_REACH.y, away));
}

// How falling rain and the wind tip the water on a surface at
// `world_position` facing `up`, `wet` and `pooled` as `weather_wet` gives
// them (x and z, the tangent of the slope). Nothing on slopes; the rain's
// rings only while it falls and near (`DIMPLE_REACH`), the wind's ripple
// on standing water (`puddle_ripple`) whatever the weather.
fn weather_dimples(world_position: vec3<f32>, up: f32, wet: f32, pooled: f32) -> vec2<f32> {
    if wet <= 0.0 || up < 0.6 {
        return vec2<f32>(0.0);
    }
    let away = distance(frame.camera_position.xyz, world_position);
    let level = smoothstep(0.6, 0.9, up) * wet;
    let ripple = puddle_ripple(world_position.xz, away) * level * pooled;
    let rain = frame.precipitation.x;
    if rain <= 0.0 || away >= DIMPLE_REACH.y {
        return ripple;
    }
    let shown = level * mix(DIMPLE_FILM, 1.0, pooled)
        * (1.0 - smoothstep(DIMPLE_REACH.x, DIMPLE_REACH.y, away));
    return ripple + rain_dimples(world_position.xz, rain) * shown;
}

// The wind on standing water: ripples a unit or so across drifting with
// it, tipping the water by up to about `PUDDLE_RIPPLE` (the tangent of the
// slope) in a wind of `PUDDLE_RIPPLE_WIND` units a second or more (the
// Workspace's `GlobalWind`, `Frame::clock.yzw`), less in a lighter one,
// so what a puddle reflects wavers instead of standing in it as in a
// mirror. They fade out between `PUDDLE_RIPPLE_REACH` units from the
// camera, where they'd be a pixel or two and only shimmer; past that the
// puddle's roughness stands for them. Until 2026-12-25 a puddle was still
// in any wind. With no wind it still is.
const PUDDLE_RIPPLE: f32 = 0.03;
const PUDDLE_RIPPLE_WIND: f32 = 6.0;
const PUDDLE_RIPPLE_REACH: vec2<f32> = vec2<f32>(25.0, 70.0);
fn puddle_ripple(place: vec2<f32>, away: f32) -> vec2<f32> {
    let wind = frame.clock.yzw.xz;
    let shown = (1.0 - smoothstep(PUDDLE_RIPPLE_REACH.x, PUDDLE_RIPPLE_REACH.y, away))
        * smoothstep(0.0, PUDDLE_RIPPLE_WIND, length(wind));
    if shown <= 0.0 {
        return vec2<f32>(0.0);
    }
    let time = frame.clock.x;
    let a = place * 1.4 - wind * (0.07 * time);
    let b = place * 3.3 - vec2<f32>(wind.x - 0.4 * wind.y, wind.y + 0.4 * wind.x) * (0.12 * time);
    let nudge = 0.15;
    let here = cloud_noise2(a) + 0.5 * cloud_noise2(b);
    let east = cloud_noise2(a + vec2<f32>(nudge, 0.0)) + 0.5 * cloud_noise2(b + vec2<f32>(nudge, 0.0));
    let north = cloud_noise2(a + vec2<f32>(0.0, nudge)) + 0.5 * cloud_noise2(b + vec2<f32>(0.0, nudge));
    // The noise's slope over `nudge` of its own units, about 1 at most.
    return vec2<f32>(east - here, north - here) / nudge * PUDDLE_RIPPLE * shown;
}

// What the depth and normal prepass keeps of a weathered surface, for ray
// traced reflections: how rough the water on it leaves it, and its normal
// with the rain's rings on it. `weathered` makes the same of both.
struct WeatheredPrepass {
    roughness: f32,
    normal: vec3<f32>,
}

// The surface's own cavities aren't known here (no maps are read), so
// it's taken as deep as can be: the roughness kept is the least the scene
// pass can find for it, and what's traced or marched on the screen is
// faded by the roughness that pass finds (`traced_reflected`).
fn weathered_prepass(world_position: vec3<f32>, geometric: vec3<f32>, roughness: f32) -> WeatheredPrepass {
    return weathered_prepass_on(world_position, geometric, roughness, false);
}

// `weathered_prepass` for the ground (`ground`: the terrain's film).
fn weathered_prepass_on(world_position: vec3<f32>, geometric: vec3<f32>, roughness: f32,
    ground: bool) -> WeatheredPrepass {
    var out = WeatheredPrepass(roughness, geometric);
    if frame.weather.x <= 0.0 {
        return out;
    }
    let sample = weather_sample(world_position);
    let up = geometric.y;
    let crowned = weather_crown;
    let blown = weather_blown(world_position, geometric, stemflow(world_position, geometric.y,
        sample.x, ground, true));
    weather_crown = crowned;
    gathering_roughness = roughness;
    let water = weather_wet(world_position, up, wet_patches(world_position.xz + 41.0, blown), true,
        ground, 1.0);
    if water.x <= 0.0 {
        return out;
    }
    // Snow over it is matte again.
    let snow = snow_lying(world_position.xz, up, frame.weather.y)
        * snow_patches(world_position.xz, min(sample.z, 1.0));
    let away = distance(frame.camera_position.xyz, world_position);
    var film = weather_film(world_position.xz, up, roughness, away);
    if ground {
        film = ground_film(roughness, away);
    }
    film = gathered_roughness(roughness, film, water.z);
    let soaked = mix(film, puddle_roughness(world_position.xz, roughness, ground, water.y), water.y);
    out.roughness = mix(mix(roughness, soaked, water.x), max(roughness, SNOW_ROUGHNESS), snow);
    let tilt = weather_dimples(world_position, up, water.x, water.y) * (1.0 - snow);
    out.normal = normalize(geometric + vec3<f32>(tilt.x, 0.0, tilt.y));
    return out;
}

// The weather on a surface (`frame.weather`): wet surfaces are darker,
// deeper in color and glossier, undersides less so, and falling rain rings
// the water on them; snow covers surfaces facing up, the deeper it is the
// further down their slopes, and never walls. Sheltered surfaces under
// roofs, inside Interior volumes, or painted Interior stay dry and bare,
// and a weather box (a WeatherVolume) sets how wet and snowy what's in it is.
// What's pressed into the snow shows as it's shaped (`weather_print`): a
// hollow with a packed, bluer floor and walls that catch the light. Dry and
// bare, the surface is left as it is.
fn weathered(
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    n: vec3<f32>,
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
) -> Weathered {
    return weathered_lying(world_position, geometric, true, false, false, -1.0, n, base_color,
        metalness, roughness);
}

// Fallen leaves (`frame.climate.z`, a Climate's or a Season's LeafLitter):
// the colours they lie in, bright (yellow, orange, red) while fresh and
// `WINTER_LITTER` brown once old, how rough they are, and the distance over
// which the single leaves blend into their average so far ground doesn't
// shimmer. They lie in three scatterings (`LITTER_LAYERS`: how far a cell of
// each is across, in units, and the way its cells are turned), a leaf at
// most `LITTER_LONG` of a cell from its middle to its tip.
// (Ochre, rust and a dull red, as leaves are once they've lain a day: until
// 2026-12-14 they were paint-bright, and a strewn road read as confetti.)
const LITTER_YELLOW: vec3<f32> = vec3<f32>(0.44, 0.32, 0.085);
const LITTER_ORANGE: vec3<f32> = vec3<f32>(0.42, 0.2, 0.05);
const LITTER_RED: vec3<f32> = vec3<f32>(0.3, 0.09, 0.04);
const LITTER_ROUGHNESS: f32 = 0.75;
const LITTER_BLEND: vec2<f32> = vec2<f32>(15.0, 50.0);
const LITTER_LONG: f32 = 0.5;
const LITTER_EDGE: f32 = 0.18;
// Of fresh litter, the share of leaves that have their colour still: the
// rest have gone brown already, as some of any fall have.
const LITTER_BRIGHT: f32 = 0.85;
// How much of a leaf's colour is its neighbourhood's (the tree it fell
// from) and not its own, by a noise some units across.
const LITTER_KIN: f32 = 0.25;
// Leaves lie in heaps: the least and most of its place's share a leaf's
// chance is, by a noise a little over half a unit across.
const LITTER_HEAPED: vec2<f32> = vec2<f32>(0.4, 1.6);
// The share of a cell a leaf covers, on average over the sizes and shapes
// `litter_layer` gives them: what far ground, which draws no single leaves,
// takes the litter to cover, so it's as thick there as near.
const LITTER_LEAF_AREA: f32 = 0.2;

// Four numbers from 0 to 1 for each cell (a hash).
fn litter_hash(cell: vec2<f32>) -> vec4<f32> {
    var p = fract(cell.xyxy * vec4<f32>(0.1031, 0.1030, 0.0973, 0.1099));
    p += dot(p, p.wzxy + 33.33);
    return fract((p.xxyz + p.yzzw) * p.zywx);
}

// The leaf on top at a point: how much of the point it covers, how strongly
// it claims the point over the leaves under it, the two numbers its colour
// is picked by, how bright it is there, and how far the point has gone
// brown (its edge, its spots).
struct LitterLeaf {
    cover: f32,
    claim: f32,
    tint: vec2<f32>,
    shade: f32,
    worn: f32,
}

// One scattering of leaves laid over `under`: cells `across` units wide,
// turned by `turn`, a leaf in each with a chance of `share`. A leaf lies
// anywhere in its cell, any way round, in its own size and width, so no two
// cells look alike and no rows show: until 2026-12-14 every leaf was the
// same oval within 0.15 of the middle of a cell of one square grid, and a
// road strewn with them was a sheet of dotted paper. A leaf reaches into the
// cells beside its own, so the four cells nearest the point are looked at.
fn litter_layer(place: vec2<f32>, across: f32, turn: f32, share: f32, under: LitterLeaf)
    -> LitterLeaf {
    var out = under;
    let c = cos(turn);
    let s = sin(turn);
    let cells = vec2<f32>(c * place.x + s * place.y, c * place.y - s * place.x) / across
        + turn * 17.0;
    let first = floor(cells - 0.5);
    for (var i = 0; i < 4; i++) {
        let cell = first + vec2<f32>(f32(i & 1), f32(i >> 1u));
        let a = litter_hash(cell + turn * 7.0);
        if a.x >= share * LITTER_HEAPED.y {
            continue;
        }
        // Leaves lie in small heaps, a few together and a gap: a leaf's
        // chance is by where its own middle lies, so it's whole or not there.
        let middle = cell + a.yz;
        let lies = (middle - turn * 17.0) * across;
        let heap = cloud_noise2(vec2<f32>(c * lies.x - s * lies.y, c * lies.y + s * lies.x)
            * 1.7 + 23.0);
        let there = smoothstep(0.0, 0.012,
            share * mix(LITTER_HEAPED.x, LITTER_HEAPED.y, heap) - a.x);
        if there <= 0.0 {
            continue;
        }
        let b = litter_hash(cell + 61.0 + turn * 3.0);
        let off_middle = cells - middle;
        let way = a.w * 6.2831853;
        let along = vec2<f32>(cos(way) * off_middle.x + sin(way) * off_middle.y,
            cos(way) * off_middle.y - sin(way) * off_middle.x);
        // From half the longest to the longest, small leaves the commoner.
        let half_long = LITTER_LONG * (0.55 + 0.45 * b.x * b.x);
        let half_wide = half_long * (0.45 + 0.4 * b.y);
        // Two arcs that meet in a point at each end, the edge between them
        // toothed, a few teeth or many by the leaf, and the leaf a little
        // fuller toward its stem than its tip.
        let reach = along.x / half_long;
        let off = abs(along.y) / half_wide * (1.0 + 0.25 * reach * (b.z - 0.3));
        let teeth = 0.09 * (0.5 + 0.5 * sin(reach * (5.0 + 9.0 * b.w) + a.w * 40.0))
            * (1.0 - reach * reach);
        let out_to = off + reach * reach + teeth;
        let cover = there * (1.0 - smoothstep(1.0 - LITTER_EDGE, 1.0, out_to));
        let claim = cover * (0.5 + b.z);
        if claim > out.claim {
            // Darker along its midrib and, fainter, along the veins that
            // leave it toward the tip; lighter and darker in blotches; one
            // half tipped a little to the light, as a leaf that has curled.
            let rib = 1.0 - 0.2 * (1.0 - smoothstep(0.0, 0.12, off));
            let vein = abs(fract((reach * 0.5 + 0.5) * 4.0 - off * 1.3) - 0.5);
            let veins = 1.0 - 0.1 * (1.0 - smoothstep(0.0, 0.09, vein)) * (1.0 - off);
            let blotch = cloud_noise2(along / half_long * 2.3 + a.yz * 31.0);
            out.claim = claim;
            out.tint = vec2<f32>(b.w, fract(a.x * 37.0 + b.x * 11.0));
            out.shade = (0.92 + 0.3 * b.z) * rib * veins * (0.86 + 0.28 * blotch)
                * (1.0 + 0.1 * (b.y - 0.5) * along.y / half_wide);
            // Brown from the edge in, further on some leaves than others,
            // and in spots.
            out.worn = saturate(smoothstep(1.0 - 0.75 * a.z, 1.0, out_to)
                + smoothstep(0.62, 0.8, blotch) * a.y);
        }
        out.cover = max(out.cover, cover);
    }
    return out;
}

// The ground's colour (rgb) and roughness (w) with the fallen leaves on it:
// single leaves, each its own way round, size and colour, gathered thicker in
// drifts and under crowns (the weather field's canopy) and none under a
// roof. Only on ground facing up (`up`, its normal's height); the weather
// after it wets them and the snow covers them.
fn leaf_litter(world_position: vec3<f32>, up: f32, base_color: vec3<f32>, roughness: f32)
    -> vec4<f32> {
    let amount = frame.climate.z;
    if amount <= 0.0 || up < 0.5 {
        return vec4<f32>(base_color, roughness);
    }
    let field = weather_field_sample(world_position, true);
    let place = world_position.xz;
    let drift = cloud_noise2(place * 0.3 + 5.0);
    let here = amount * saturate(field.x * 4.0) * (0.6 + 0.8 * field.w) * (0.5 + drift)
        * smoothstep(0.5, 0.8, up);
    if here <= 0.001 {
        return vec4<f32>(base_color, roughness);
    }
    let share = saturate(here * 2.1);
    // Thick litter is a carpet: the gaps between leaves are leaves too.
    let carpet = smoothstep(0.55, 1.0, share) * 0.85;
    let away = distance(frame.camera_position.xyz, world_position);
    let far = smoothstep(LITTER_BLEND.x, LITTER_BLEND.y, away);
    let fresh = frame.climate.w;
    let average = mix(WINTER_LITTER, (LITTER_YELLOW + LITTER_ORANGE + LITTER_RED) / 3.0,
        fresh * LITTER_BRIGHT * 0.85);
    // What the three scatterings cover between them, leaves lying over leaves.
    let each = 1.0 - share * LITTER_LEAF_AREA;
    let spread = 1.0 - each * each * each;
    var cover = spread + (1.0 - spread) * carpet;
    var colour = average;
    if far < 1.0 {
        var leaf = LitterLeaf(0.0, 0.0, vec2<f32>(0.5), 1.0, 0.0);
        leaf = litter_layer(place, 0.44, 0.52, share, leaf);
        leaf = litter_layer(place, 0.36, 1.83, share, leaf);
        leaf = litter_layer(place, 0.29, 2.9, share, leaf);
        // Its colour: bright by the share still fresh, else brown.
        // Leaves near each other fell from the same tree: their colour is
        // partly the neighbourhood's.
        let kin = cloud_noise2(place * 0.11 + 71.0);
        let hue = saturate(mix(leaf.tint.x, kin * 1.3 - 0.15, LITTER_KIN));
        let bright = select(mix(LITTER_ORANGE, LITTER_RED, hue * 2.0 - 1.0),
            mix(LITTER_YELLOW, LITTER_ORANGE, hue * 2.0), hue < 0.5);
        let brown = WINTER_LITTER * (0.75 + 0.5 * leaf.tint.x);
        let own = select(brown, mix(bright, brown * 1.15, leaf.worn * 0.55),
            leaf.tint.y < fresh * LITTER_BRIGHT) * leaf.shade;
        // Under the single leaves the carpet is the leaves' average, a little
        // darker for lying under them.
        let near = max(leaf.cover, carpet);
        let lying = mix(average * 0.8, own, saturate(leaf.cover / max(near, 0.001)));
        colour = mix(lying, average, far);
        cover = mix(near, cover, far);
    }
    return vec4<f32>(mix(base_color, colour, cover), mix(roughness, LITTER_ROUGHNESS, cover));
}

// `light_surface` for the ground (the terrain): snow lies on it under what's
// low and banks against what stands in it (`weather_sample_as`).
fn light_ground(
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    n: vec3<f32>,
    pixel: vec2<f32>,
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    occlusion: f32,
    dielectric: vec3<f32>,
    cavity: f32,
) -> vec3<f32> {
    let littered = leaf_litter(world_position, geometric.y, base_color, roughness);
    let weather = weathered_lying(world_position, geometric, true, true, false, cavity, n,
        littered.rgb, metalness, littered.w);
    micro_open = filled_occlusion(micro_open, weather.filled);
    snow_sheen_share = weather.snow;
    let lit = shade_surface(world_position, geometric, weather.normal, pixel, weather.base_color,
        weather.metalness, weather.roughness, filled_occlusion(occlusion, weather.filled), dielectric,
        true, false)
        + snow_glow(weather.snow);
    snow_sheen_share = 0.0;
    return lit;
}

// `weathered` for a surface on which rain and snow lie as on one facing
// `lie`: its own normal for most, and for a leaf the way its place in its
// plant's crown faces, since snow lies on a bush and not on each card of
// it. `pools` is whether water can stand on it in puddles and gather in
// its low spots, `crown` whether it's a plant's own leaves (the crown that
// keeps some rain and snow off what's under it, not under it itself),
// `cavity` how low the surface lies here by its own maps (`wet_gathered`;
// below 0 not known).
fn weathered_lying(
    world_position: vec3<f32>,
    lie: vec3<f32>,
    pools: bool,
    ground: bool,
    crown: bool,
    cavity: f32,
    n: vec3<f32>,
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
) -> Weathered {
    var out = Weathered(base_color, metalness, roughness, n, 0.0, 0.0);
    // PHONE INSTEAD: return out;
    let wetness = frame.weather.x;
    let cover = frame.weather.y;
    if wetness <= 0.0 && cover <= 0.0 {
        return out;
    }
    let sample = weather_sample_as(world_position, ground, !crown);
    // The shares of the world's wetness and snow here: how exposed to the
    // sky it is, or what a weather box sets (up to 2), lying in patches
    // where they're partial.
    // (`weather_blown` samples the weather a little way out from a wall.)
    let crowned = weather_crown;
    let blown = weather_blown(world_position, lie, stemflow(world_position, lie.y, sample.x, ground,
        !crown));
    weather_crown = crowned;
    let wet_share = wet_patches(world_position.xz + 41.0, blown);
    let snow_share = sample.z;
    if wet_share <= 0.001 && snow_share <= 0.001 {
        return out;
    }
    // What's pressed into the snow here. The field's cell says whether
    // anything is near (its average, which also stands in for the print
    // map outside it and without one), so untrodden snow reads nothing more.
    var print = vec4<f32>(0.0);
    if sample.y > 0.0005 && cover > 0.0 {
        // Its edge crumbles: read a little to one side or the other, by
        // noise a few cells across (`PRINT_RAGGED`), so no outline is a
        // clean line. And its walls are steeper and gentler along its
        // length, where the snow under it gave more or less (`PRINT_VARY`).
        let at = world_position.xz;
        let aside = vec2<f32>(cloud_noise2(at * 7.0 + 11.0), cloud_noise2(at * 7.0 + 53.0)) - 0.5;
        print = weather_print(world_position + vec3<f32>(aside.x, 0.0, aside.y) * PRINT_RAGGED);
        let vary = mix(PRINT_VARY.x, PRINT_VARY.y, cloud_noise2(at * 0.9 + 71.0));
        print = vec4<f32>(print.x, print.yz * vary, print.w);
    }
    let footprint = mix(sample.y, saturate(print.x), print.w);
    let thickness = select(0.35, frame.weather.z, frame.weather.z > 0.0);
    let up = lie.y;
    let place = world_position.xz;
    let away = distance(frame.camera_position.xyz, world_position);

    // Snow first, since what it covers shows through only at its edge.
    // No whiter than whole: a deeper share only lifts it (`snow_cap`,
    // terrain.wgsl).
    let lying = max(snow_lying(place, snow_driven(lie), cover)
        * snow_patches(place, min(snow_share, 1.0)), slab_snow);
    // Deep footprints thin the snow slightly on thin layers so ground peeks through.
    let snow_thin = footprint * clamp(0.45 - 0.15 * thickness, 0.1, 0.45);
    let snow = clamp(lying * (1.0 - snow_thin), 0.0, 1.0);

    // Wet: rain, and meltwater under the thin edge of snow.
    gathering_roughness = roughness;
    let water = weather_wet(world_position, up, wet_share, pools, ground, cavity);
    // (None without snow: the ragged edge's noise alone isn't snow melting.)
    let melt = smoothstep(0.0, 0.25, lying) * (1.0 - smoothstep(0.5, 0.95, lying)) * SNOW_EDGE_DAMP
        * step(0.0005, cover);
    let wet = max(water.x, melt);
    let pooled = water.y;
    let porous = (1.0 - metalness) * mix(WET_SEALED, 1.0, smoothstep(0.25, 0.7, roughness));
    // Ground a wet shore has soaked already (`shore_soaked`) darkens no
    // further for rain where it's soaked through.
    let soaked = wet * porous * (1.0 - shore_soaked);
    let darker = base_color * mix(1.0, WET_DARKENING, soaked * select(1.0, WET_LEAF_SOAKS, crown))
        * mix(1.0, WET_GATHERED_DARKENING, water.z * porous);
    let grey = dot(darker, vec3<f32>(0.2126, 0.7152, 0.0722));
    out.base_color = max(mix(vec3<f32>(grey), darker, 1.0 + WET_SATURATION * soaked), vec3<f32>(0.0));
    // Water stands only on level ground, in puddles; elsewhere it's a film.
    var film = weather_film(place, up, roughness, away);
    if ground {
        film = ground_film(roughness, away);
    }
    // A road that marks its low spots is damp, not glossy, away from its
    // water (`weather_lows`): darker, but as rough as it is dry. A film
    // between the pools (even one as rough as `WET_DAMP_ROUGHNESS`) mirrored
    // the bright sky low over the street, so the damp road looked lighter
    // than the dry road, where wet asphalt is darker.
    if !ground && weather_lows.x >= 0.0 {
        film = mix(roughness, film, smoothstep(0.0, 0.3, water.z));
    }
    // Gathered water in the low spots, then puddles.
    film = gathered_roughness(roughness, film, water.z);
    var still = puddle_roughness(place, roughness, ground, pooled);
    var debris = 0.0;
    if ground && (pooled > 0.0 || water.z > 0.0) {
        // The ground round the water is churned to mud, and the water in a
        // puddle is murky with it: darker and browner than the ground.
        out.base_color = mix(out.base_color, WET_MUD, water.z * WET_MUD_SHARE * (1.0 - pooled));
        out.base_color = mix(out.base_color, MURKY_WATER, pooled * MURKY_SHARE);
        // Bits of leaf and grass float on a puddle.
        let bits = 0.7 * cloud_noise2(place * 3.1 + 13.0) + 0.3 * cloud_noise2(place * 12.0 + 3.0);
        // (Fading as the puddles blur far off, where bits smaller than a
        // pixel only glitter.)
        debris = smoothstep(PUDDLE_DEBRIS, PUDDLE_DEBRIS + 0.06, bits) * pooled
            * (1.0 - weather_puddle_blur);
        out.base_color = mix(out.base_color,
            WINTER_LITTER * (0.6 + 0.8 * cloud_noise2(place * 12.0 + 8.0)), debris);
    }
    let slick = mix(film, still, pooled);
    out.roughness = mix(mix(roughness, slick, water.x), PUDDLE_DEBRIS_ROUGHNESS, debris);
    // A puddle's top is level whatever lies under it, but for the rings
    // falling drops leave on it; water standing in the cracks levels them.
    let dimples = weather_dimples(world_position, up, water.x, max(pooled, water.z))
        * (1.0 - debris);
    let level = max(pooled, smoothstep(0.0, WET_GATHERED_LEVEL, water.z)) * (1.0 - debris);
    out.filled = level * water.x;
    out.normal = normalize(mix(n, lie, level * water.x) + vec3<f32>(dimples.x, 0.0, dimples.y));
    // Winter ground: where only part of the snow reaches (under a crown,
    // where shelter begins), the ground between its patches is dark, wet,
    // half-frozen mud strewn with dead leaves, not the summer's green.
    if ground && cover > 0.0 {
        // Only under a crown, whose leaves fall there: out from under one
        // the snow thins evenly to its edge (`snow_patches`) and the ground
        // past it keeps its own color, damp at the snow's edge. Until
        // 2026-12-15 mud and dead leaves lay wherever the share was partial,
        // brown blotches under Paul's porch roof and at its steps' foot.
        let muddy = smoothstep(0.0, 0.15, snow_share) * saturate((1.0 - snow_share) * 3.0)
            * smoothstep(0.1, 0.6, cover) * (1.0 - smoothstep(0.1, 0.5, lying))
            * smoothstep(CROWN_PATCHES.x, CROWN_PATCHES.y, crowned);
        if muddy > 0.0 {
            let fine = cloud_noise2(place * 9.0 + 3.0);
            let leaves = smoothstep(0.6, 0.8, cloud_noise2(place * 2.3 + 7.0) + 0.25 * fine)
                * (0.5 + 0.5 * fine);
            let mud = mix(out.base_color * 0.4, WINTER_MUD * (0.8 + 0.4 * fine), 0.7);
            let litter = WINTER_LITTER * (0.65 + 0.7 * fine);
            out.base_color = mix(out.base_color, mix(mud, litter, leaves), muddy * WINTER_GROUND);
            out.roughness = mix(out.roughness, WINTER_MUD_ROUGHNESS, muddy * (1.0 - leaves));
        }
    }
    if snow <= 0.0 {
        return out;
    }

    // Its surface: grain that tips it, a few grains that glint, and a
    // darker, bluer cast in the hollows of the grain and where it's trodden.
    var tilt = vec2<f32>(0.0);
    var hollow = 0.0;
    var snow_rough = mix(SNOW_ROUGHNESS, 0.45, footprint * 0.6);
    // The wind's broad swells, past the nearest few units (`snow_swell_tilt`);
    // none on a slab capping a thing, too small to hold one.
    if slab_snow <= 0.0 {
        tilt += snow_swell_tilt(place, away) * clamp(thickness, 0.3, 1.5);
    }
    let grain_shown = 1.0 - smoothstep(SNOW_GRAIN_REACH.x, SNOW_GRAIN_REACH.y, away);
    if grain_shown > 0.0 {
        let here = snow_grain(place);
        let apart = 0.08;
        tilt = vec2<f32>(here - snow_grain(place + vec2<f32>(apart, 0.0)),
            here - snow_grain(place + vec2<f32>(0.0, apart))) / apart * SNOW_GRAIN * grain_shown;
        hollow = (1.0 - here) * grain_shown;
    }
    let glint_shown = 1.0 - smoothstep(SNOW_GLINT_REACH.x, SNOW_GLINT_REACH.y, away);
    if glint_shown > 0.0 {
        // Grains a few pixels across however far away: twice as large for
        // each doubling of the distance.
        let fine = exp2(-floor(log2(max(away, 1.0)))) * 96.0;
        let grain = world_position * fine;
        let cell = floor(grain);
        let chance = cloud_hash3(cell);
        let within = fract(grain) - 0.5;
        if chance < SNOW_GLINTS && dot(within, within) < 0.12 {
            // A flat crystal lying its own way.
            let facing = vec2<f32>(cloud_hash3(cell + 17.0), cloud_hash3(cell + 43.0)) - 0.5;
            tilt += facing * 1.6 * glint_shown;
            snow_rough = mix(snow_rough, SNOW_GLINT_ROUGHNESS, glint_shown);
        }
    }
    // Banked up to nothing where shelter begins, stepping where a weather
    // box's snow is deeper,
    // and, on the ground, rising in a drift against what stands in it.
    if abs(snow_share - 1.0) > 0.005 || sample.w > 0.001 {
        tilt -= weather_snow_gradient(world_position, ground) * clamp(thickness, 0.15, 2.0) * 1.6;
    }
    // And dipping into what's pressed into it, by the print map's own
    // slope: the terrain's corners are a unit apart, so it's the normal
    // that shows a print's shape, as a hollow with a lit and a shaded wall.
    var wall = 0.0;
    if print.w > 0.0 {
        var dip = print.yz * (PRINT_PRESS * clamp(thickness, 0.15, 2.0) * min(snow_share, 2.0)
            * PRINT_RELIEF * print.w);
        let steep = length(dip);
        if steep > PRINT_STEEPEST {
            dip *= PRINT_STEEPEST / steep;
        }
        tilt += dip;
        wall = saturate(steep / PRINT_STEEPEST);
    }
    // Snow that's been trodden isn't moulded: a print's floor is packed
    // unevenly where the snow collapsed under it, its walls crumble, loose
    // clumps fall into it, the snow pushed out lies in lumps round it, and
    // a boot's sole leaves its tread (`print_detail`).
    var loose = 0.0;
    var tread_shade = 0.0;
    let detail_shown = (1.0 - smoothstep(PRINT_DETAIL_REACH.x, PRINT_DETAIL_REACH.y, away))
        * print.w;
    if detail_shown > 0.0 && abs(print.x) > 0.02 {
        let size = clamp(thickness, 0.3, 1.5);
        let inside = smoothstep(0.15, 0.5, print.x);
        let rimmed = smoothstep(0.0, 0.04, -print.x);
        // Lumps a few cells across: the floor's, the walls' and the rim's.
        let bumps = PRINT_LUMPS.x * inside + PRINT_LUMPS.y * wall + PRINT_LUMPS.z * rimmed;
        tilt += print_lumps(place) * bumps * size * detail_shown;
        // Clumps: loose snow in the floor, and the spilled snow on the rim.
        let clump_chance = PRINT_CLUMPS.x * inside + PRINT_CLUMPS.y * rimmed;
        let grid = place * PRINT_CLUMP_CELLS;
        let cell = floor(grid);
        if cloud_hash2(cell) < clump_chance {
            let off = vec2<f32>(cloud_hash2(cell + 7.1), cloud_hash2(cell + 13.3)) - 0.5;
            let within = fract(grid) - 0.5 - off * 0.4;
            let dome = saturate(1.0 - dot(within, within) / 0.12);
            tilt += within * PRINT_CLUMP_SLOPE * dome * detail_shown;
            loose = dome * max(inside, rimmed) * detail_shown;
        }
        // A boot's tread: lugs in a herringbone across the floor, by the
        // way its sole pointed (`weather_tread`).
        let tread_shown = (1.0 - smoothstep(PRINT_TREAD_REACH.x, PRINT_TREAD_REACH.y, away))
            * smoothstep(0.35, 0.7, print.x) * detail_shown;
        if tread_shown > 0.0 {
            let ahead = weather_tread(world_position);
            if dot(ahead, ahead) > 0.5 {
                let side = vec2<f32>(-ahead.y, ahead.x);
                let across = dot(place, side) * PRINT_TREAD.y;
                let zig = fract(across) - 0.5;
                let phase = dot(place, ahead) * PRINT_TREAD.x + abs(zig) * 2.0;
                let wave = 6.2831853 * phase;
                // The slope of the lugs' height, `PRINT_TREAD.z` units.
                let rise = ahead * PRINT_TREAD.x + side * sign(zig) * 2.0 * PRINT_TREAD.y;
                tilt -= rise * (6.2831853 * cos(wave) * PRINT_TREAD.z * tread_shown);
                tread_shade = (0.5 - 0.5 * sin(wave)) * tread_shown;
            }
        }
    }
    let fresh = frame.precipitation.y;
    let lit = SNOW_COLOR * (1.0 + 0.04 * fresh) * (1.0 - 0.1 * hollow);
    // Packed and bluer in a print's floor, and a little shaded where its
    // walls and its depth hide the sky.
    // Loose clumps are fresh snow, not packed; a tread's grooves are shaded.
    let snow_albedo = mix(lit, SNOW_COMPACTED_COLOR, footprint * PRINT_PACKED * (1.0 - loose))
        * (1.0 - PRINT_WALL_SHADE * wall - PRINT_FLOOR_SHADE * footprint * saturate(thickness)
        - PRINT_TREAD_SHADE * tread_shade);
    // Thin snow is see-through: the ground shows until it's a few grains deep.
    let hidden = smoothstep(0.2, 0.8, snow);
    out.base_color = mix(out.base_color, snow_albedo, hidden);
    out.metalness = mix(metalness, 0.0, hidden);
    out.roughness = mix(out.roughness, snow_rough, hidden);
    let flatten = clamp(snow * (0.75 + 0.25 * clamp(thickness, 0.0, 1.5)), 0.0, 1.0);
    let rest = normalize(mix(out.normal, lie, flatten));
    out.normal = normalize(rest + vec3<f32>(tilt.x, 0.0, tilt.y) * hidden);
    out.snow = hidden;
    return out;
    // PHONE END
}

// Light arriving at a surface point from one light: its direction `l`
// (toward the light), its color and strength there, and how much of it
// isn't shadowed.
struct Arrival {
    l: vec3<f32>,
    radiance: vec3<f32>,
    visible: f32,
}

// An `Arrival` with its visibility in parts, for skin (skin.wgsl), which
// reddens only a shadow's soft edge: `shadow` the shadow map's or the
// rays', whose edge is a penumbra, and `veil` what clouds and contact
// shadows let through, which stays grey. `arrival.visible` is the
// product, worked out as `Arrival`s always were.
struct ArrivalParts {
    arrival: Arrival,
    shadow: f32,
    veil: f32,
}

// The sun at `world_position`: its shadow, the clouds' and, for `solid`
// surfaces (in the prepass) without ray traced shadows, contact shadows.
fn sun_arrival(world_position: vec3<f32>, geometric: vec3<f32>, pixel: vec2<f32>, solid: bool)
    -> Arrival {
    return sun_arrival_parts(world_position, geometric, pixel, solid).arrival;
}

// The share of the sun that reaches the pixel being lit through cover
// neither the shadow maps nor the rays see: a grass layer's own blades,
// set by `fs_grass` for its pixel (grass.wgsl, `grass_cover_light`). 1 for
// everything else.
var<private> sun_through_cover: f32 = 1.0;
// How much of a plant's own shade toward its foot and deep in its crown
// `lit_leaf` takes (1, or 0 for a grass layer's blades, set by `fs_grass`:
// how far down in the grass a blade's point is already darkens it, by
// `grass_cover_light`, and counted twice a meadow's blades went a dull
// grey-blue, lit by little but the sky).
var<private> leaf_self_shade: f32 = 1.0;
// How much of a leaf's light is as it faces, not bent toward the outside
// of its plant (`CANOPY_BEND`): 0 but for a blade of grass's upper part
// (`fs_grass`, `GRASS_TIP_UP`), lit as the open ground faces. Bent toward
// its tuft's rounded side, a tip turned up still faced sideways.
var<private> leaf_as_it_faces: f32 = 0.0;

// The share of the sunlight coming through a layer of leaves that goes on
// through the next: a leaf passes about a fifth of what reaches it, and the
// cards have holes. Leaves deeper in a crown than its sunward layer, which
// the shadow maps see as in shade, glow by it seen against the sun
// (`crown_sun_through`), and grass will share it (2026-12-29).
const LEAF_PASS_ON: f32 = 0.15;

// `sun_arrival`, with its visibility in parts.
fn sun_arrival_parts(world_position: vec3<f32>, geometric: vec3<f32>, pixel: vec2<f32>,
    solid: bool) -> ArrivalParts {
    let shadow = sun_visibility(world_position, geometric, pixel) * sun_through_cover;
    let clouds = cloud_shadow(frame.clouds, world_position, frame.sun_direction.xyz);
    var contact = 1.0;
    // Not where rays traced the sun: they find what contact shadows look
    // for, and their fixed per-pixel steps only add a speckle.
    if solid && ray_traced_sun(world_position, pixel) < 0.0 {
        contact = contact_visibility(world_position, geometric, frame.sun_direction.xyz,
            frame.contact.y, pixel);
    }
    // (In this order, as `sun_arrival` always multiplied them.)
    let visible = shadow * clouds * contact;
    return ArrivalParts(Arrival(frame.sun_direction.xyz, frame.sun_radiance.rgb, visible),
        shadow, clouds * contact);
}

// Lightning (Lighting's `Weather.Lightning`, `Frame::noise.w`: the chance
// of a flash in each `LIGHTNING_BEAT` seconds, 0 for none). A flash is a
// stroke that dies away in a tenth of a second, a second one after it and
// sometimes a third. xz: where in the cloud it is, as a level offset from
// straight along the sun's way (-1 to 1 each), w: how bright it is now (0
// between flashes). Worked out from the clock alone, so every pixel and
// every pass sees the same flash.
const LIGHTNING_BEAT: f32 = 2.6;
const LIGHTNING_COLOR: vec3<f32> = vec3<f32>(0.64, 0.77, 1.0);
// How bright a whole flash is on what faces it (the sun's intensity is 3),
// the share of that which comes from the whole cloud overhead and not from
// the stroke, and how bright the cloud round the stroke is.
const LIGHTNING_LIGHT: f32 = 3.4;
const LIGHTNING_FILL: f32 = 0.3;
const LIGHTNING_SKY: f32 = 1.8;
// A stroke is near the viewer: its light is whole out to the first distance
// from the camera, in units, and down to `LIGHTNING_FAR` of itself by the
// second, so a flash doesn't light a far mountain range like the yard.
const LIGHTNING_REACH: vec2<f32> = vec2<f32>(250.0, 2200.0);
const LIGHTNING_FAR: f32 = 0.22;
// The share of the cloud's light that reaches what's under a roof.
const LIGHTNING_INDOORS: f32 = 0.1;
fn lightning() -> vec4<f32> {
    let rate = frame.noise.w;
    var flash = vec4<f32>(0.0);
    if rate <= 0.0 {
        return flash;
    }
    let time = frame.clock.x;
    // This beat's flash, and the last one's if it's still dying away.
    for (var back = 0.0; back < 2.0; back += 1.0) {
        let beat = floor(time / LIGHTNING_BEAT) - back;
        if cloud_hash2(vec2<f32>(beat, 71.3)) >= rate {
            continue;
        }
        let age = time - (beat + 0.85 * cloud_hash2(vec2<f32>(beat, 13.7))) * LIGHTNING_BEAT;
        if age < 0.0 || age > 1.5 {
            continue;
        }
        let again = cloud_hash2(vec2<f32>(beat, 29.1));
        let third = 0.24 + 0.22 * again;
        var glow = exp(-age * 15.0);
        glow += 0.75 * step(0.1, age) * exp(-(age - 0.1) * 19.0);
        glow += again * step(third, age) * exp(-(age - third) * 8.0);
        let strength = (0.55 + 0.45 * cloud_hash2(vec2<f32>(beat, 47.9))) * glow;
        if strength > flash.w {
            flash = vec4<f32>(2.0 * cloud_hash2(vec2<f32>(beat, 5.3)) - 1.0, 0.0,
                2.0 * cloud_hash2(vec2<f32>(beat, 91.7)) - 1.0, strength);
        }
    }
    return flash;
}

// A flash's own light at `world_position`, as an `Arrival` every kind of
// surface lights itself by as it does by a lamp. The stroke's light comes
// the sun's (or the moon's) way, `toward`, and is shadowed as the sun is
// (`shadow`: the shadow maps' or the rays' share, without the clouds'), so
// a flash throws the hard shadows the overcast hid, and comes in through
// windows; nothing here could shadow light from any other side. Nothing
// arrives between flashes (`visible` 0 and no radiance).
fn lightning_arrival(world_position: vec3<f32>, toward: vec3<f32>, shadow: f32) -> Arrival {
    let flash = lightning();
    if flash.w <= 0.0 {
        return Arrival(toward, vec3<f32>(0.0), 0.0);
    }
    let away = distance(frame.camera_position.xyz, world_position);
    let reach = mix(1.0, LIGHTNING_FAR, smoothstep(LIGHTNING_REACH.x, LIGHTNING_REACH.y, away));
    return Arrival(toward,
        LIGHTNING_COLOR * (LIGHTNING_LIGHT * flash.w * reach * (1.0 - LIGHTNING_FILL)), shadow);
}

// The rest of a flash on a matte surface of `color` facing `n`: the light
// of the whole lit cloud overhead, unshadowed, and only `LIGHTNING_INDOORS`
// of it under a roof or in an interior (the weather's own shelter:
// `weather_field`'s roof heights and Interior volumes). `stroke` is the
// flash's `lightning_arrival` there.
fn lightning_fill(world_position: vec3<f32>, n: vec3<f32>, color: vec3<f32>, stroke: Arrival)
    -> vec3<f32> {
    var open = weather_field_sample(world_position, false).x;
    let dust_count = min(frame.fog.dust_count.x, MAX_DUST);
    for (var i = 0u; i < dust_count; i++) {
        let b = fog_dust(i);
        if b.color.w > 0.5 {
            open *= 1.0 - dust_inside(b, world_position);
        }
    }
    return stroke.radiance * (LIGHTNING_FILL / (1.0 - LIGHTNING_FILL))
        * color * ((0.5 + 0.5 * n.y) / PI * mix(LIGHTNING_INDOORS, 1.0, open));
}

// A flash's light inside the clouds, looking along `dir` from `eye`: the
// cloud glows round where the stroke is and, faintly, all over.
fn lightning_sky(eye: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    let clouds = frame.clouds;
    if clouds.color.w == 0.0 || dir.y <= 0.01 {
        return vec3<f32>(0.0);
    }
    let flash = lightning();
    if flash.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    let level = max(clouds.shape.z + 0.3 * (clouds.shape.w - clouds.shape.z) - eye.y, 1.0);
    let seen = eye.xz + dir.xz * (level / dir.y);
    let sun = frame.sun_direction.xyz;
    let stroke = eye.xz + sun.xz * (level / max(sun.y, 0.3)) + flash.xz * 1400.0;
    let cloud = cloud_cover(clouds, seen);
    let near = exp(-distance(seen, stroke) / 700.0);
    return LIGHTNING_COLOR * (LIGHTNING_SKY * flash.w * (0.12 + 0.88 * near) * (0.2 + 0.8 * cloud)
        * smoothstep(0.01, 0.12, dir.y));
}

// The point and spot lights listed for `pixel`'s cluster at
// `world_position`: where they start in `tile_lights`, how many there are,
// and a turn for their shadow filters, by the pixel's noise.
struct TileLamps {
    first: u32,
    count: u32,
    rotation: mat2x2<f32>,
}

fn tile_lamps(pixel: vec2<f32>, world_position: vec3<f32>) -> TileLamps {
    let angle = shading_noise(pixel) * 6.2831853;
    let rotation = mat2x2<f32>(cos(angle), sin(angle), -sin(angle), cos(angle));
    var lamps = TileLamps(0u, 0u, rotation);
    if frame.lights.x > 0u {
        let listed = cluster_lamps(pixel, lamps_distance(world_position, pixel));
        lamps.first = listed.x;
        lamps.count = listed.y;
    }
    return lamps;
}

// Where the lights of `pixel`'s cluster `distance` from the camera start in
// `tile_lights` (x), and how many there are (y). Volumetric fog shares it.
fn cluster_lamps(pixel: vec2<f32>, distance: f32) -> vec2<u32> {
    let tile = vec2<u32>(pixel) / max(frame.lights.y, 1u);
    let header = tile_lights[light_slice(distance) * frame.lights.w
        + tile.y * frame.lights.z + tile.x];
    return vec2<u32>(header >> 8u, min(header & 255u, LIGHTS_PER_TILE));
}

// Which of the `LIGHT_SLICES` `distance` from the camera is in. As
// `light_slice` in renderer/lighting.rs and ray_shadows.wgsl.
fn light_slice(distance: f32) -> u32 {
    if !(distance > LIGHT_SLICE_NEAR) {
        return 0u;
    }
    return min(u32(floor(2.0 * log2(distance / LIGHT_SLICE_NEAR))) + 1u, LIGHT_SLICES - 1u);
}

// How far `world_position` is from the camera, for picking its cluster:
// where the ray traced shadows have the pixel, their own distance, so the
// two pick the same cluster and agree which lamp is in which slot of the
// lamps' mask.
fn lamps_distance(world_position: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let traced = ray_traced_distance(world_position, pixel);
    return select(distance(frame.camera_position.xyz, world_position), traced, traced > 0.0);
}

// How `light` reaches `world_position`: xyz the way to where its light
// comes from (the light, or the nearest point of a rect light), w how
// strong it is there, 0 beyond its range, outside its cone or behind a rect
// light. Surfaces and volumetric fog share it, so they always agree.
fn lamp_reach(light: Light, world_position: vec3<f32>) -> vec4<f32> {
    let reach = lamp_reach_open(light, world_position);
    // A catchlight lights nothing; only `catchlight` shows it.
    return vec4<f32>(reach.xyz, select(reach.w, 0.0, lamp_mirrors_only(light)));
}

// The roughness below which a surface is mirror-like (an eye's is 0.08),
// for `Highlights`: its highlight fades between the two.
const MIRROR_ROUGHNESS: vec2<f32> = vec2<f32>(0.12, 0.25);

// How much of a lamp's highlight a surface of `roughness` shows where the
// lamp keeps off mirror-like surfaces: none on a mirror, all on skin.
fn mirror_kept(roughness: f32) -> f32 {
    return smoothstep(MIRROR_ROUGHNESS.x, MIRROR_ROUGHNESS.y, roughness);
}

// Whether `light` keeps its highlight off mirror-like surfaces (a
// portrait's softbox, kept out of the eyes).
fn lamp_off_mirrors(light: Light) -> bool {
    return light.shadow.w > 0.5 && light.shadow.w < 1.5;
}

// Whether `light` is a catchlight: only a highlight on mirror-like
// surfaces, and no light.
fn lamp_mirrors_only(light: Light) -> bool {
    return light.shadow.w > 1.5;
}

// What a mirror-like surface reflects of a catchlight (`light`, see
// `lamp_mirrors_only`), lit as a sized lamp's highlight and gone on
// rougher surfaces.
fn catchlight(light: Light, world_position: vec3<f32>, n: vec3<f32>, v: vec3<f32>,
    roughness: f32, f0: vec3<f32>) -> vec3<f32> {
    let kept = 1.0 - mirror_kept(roughness);
    if kept <= 0.0 {
        return vec3<f32>(0.0);
    }
    let reach = lamp_reach_open(light, world_position);
    if reach.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    let lobes = lamp_lobes(light, reach, world_position, n, v, roughness);
    return shade_specular(n, v, lobes.specular_l, roughness, f0) * light.radiance_cone.rgb
        * (lobes.specular * kept);
}

// `lamp_reach` for every lamp, catchlights too.
fn lamp_reach_open(light: Light, world_position: vec3<f32>) -> vec4<f32> {
    let to_center = light.position_range.xyz - world_position;
    let center_squared = dot(to_center, to_center);
    let range = light.position_range.w;
    if center_squared >= range * range {
        return vec4<f32>(to_center, 0.0);
    }
    // Fades to exactly 0 at the range, measured from the middle, as the
    // screen tiles that list the light are.
    let edge = clamp(1.0 - pow(sqrt(center_squared) / range, 4.0), 0.0, 1.0);
    var to_light = to_center;
    var facing = 1.0;
    if light.radiance_cone.w < -2.5 {
        // A rect light shines from the nearest point of its rectangle,
        // out of its front, weaker at a slant (as a softbox does).
        let normal = light.direction_inner.xyz;
        let from_center = -to_center;
        if dot(from_center, normal) <= 0.0 {
            return vec4<f32>(to_center, 0.0);
        }
        let half_width = length(light.rect.xyz);
        let right = light.rect.xyz / max(half_width, 0.0001);
        let up = cross(normal, right);
        let nearest = light.position_range.xyz
            + right * clamp(dot(from_center, right), -half_width, half_width)
            + up * clamp(dot(from_center, up), -light.rect.w, light.rect.w);
        to_light = nearest - world_position;
        facing = clamp(dot(normalize(-to_light + normal * 0.0001), normal), 0.0, 1.0);
    }
    let distance_squared = dot(to_light, to_light);
    // Inverse-square falloff.
    var strength = edge * edge * facing / (distance_squared + 1.0);
    if light.radiance_cone.w > -1.5 {
        let l = to_light / max(sqrt(distance_squared), 0.0001);
        strength *= smoothstep(light.radiance_cone.w, light.direction_inner.w,
            dot(-l, light.direction_inner.xyz));
    }
    return vec4<f32>(to_light, strength);
}

// How a lamp with a size lights a surface: a RectLight's whole rectangle,
// or a point or spot light's round bulb (`SourceRadius`, held in
// `rect.w`). Its diffuse and specular parts each come from their own way
// (`diffuse_l`, `specular_l`) and take their own share of the lamp's
// color times brightness (`diffuse`, `specular`), in place of the single
// way and strength of `lamp_reach`. A lamp with no size has none
// (`lamp_is_sized`) and is lit from one point as it always was.
struct LampLobes {
    diffuse_l: vec3<f32>,
    // Irradiance: what a white matte surface facing it takes, the cosine of
    // its angle included.
    diffuse: f32,
    specular_l: vec3<f32>,
    // What arrives from `specular_l`, before the cosine, with the
    // highlight's spread over the lamp's size given back (`area_spread`).
    specular: f32,
}

// Whether `light` has a size: a rect light, or a point or spot light with
// a radius.
fn lamp_is_sized(light: Light) -> bool {
    // A lamp that keeps its highlight off mirrors needs its specular apart.
    return light.radiance_cone.w < -2.5 || light.rect.w > 0.0 || lamp_off_mirrors(light);
}

// The integral of the cosine over the arc from `a` to `b` (both
// normalized, as seen from the surface), as the vector form factor's edge
// term (Heitz, Dupuy, Hill and Neubelt 2016): their cross product times
// the angle between them over its sine, over 2π, the ratio fitted by a rational
// curve (Hill and Heitz 2016) so it costs no acos and holds up as the two
// near each other or point apart.
fn area_edge(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    let x = dot(a, b);
    let y = abs(x);
    let fit = (0.8543985 + (0.4965155 + 0.0145206 * y) * y)
        / (3.4175940 + (4.1616724 + y) * y);
    let theta_over_sine = select(0.5 * inverseSqrt(max(1.0 - x * x, 1e-7)) - fit, fit, x > 0.0);
    return cross(a, b) * theta_over_sine;
}

// How much a GGX highlight of `roughness` widens toward a light `radius`
// units across, `distance` away (Karis 2013): returns how much of the
// highlight's peak is kept, (alpha / widened alpha)², so a big lamp's
// highlight is as wide as the lamp's reflection and no brighter in all.
fn area_spread(roughness: f32, radius: f32, distance: f32) -> f32 {
    let alpha = max(roughness * roughness, 0.002);
    let widened = saturate(alpha + radius / (2.0 * max(distance, 0.0001)));
    let kept = alpha / max(widened, alpha);
    return kept * kept;
}

// A rect light's lobes at `world_position` on a surface facing `n` seen
// from `v`, `fade` its range's fade (and the factors `lamp_reach` shares).
// Diffuse: the rectangle cut to the part above the surface's horizon and
// integrated exactly, edge by edge (Lambert's polygon formula), its
// radiance the brightness over its area, so from afar it is as bright as a
// point light of the same brightness, and up close it fills the view as a
// window does and never grows without bound. Specular: the point of the
// rectangle the mirror reflection is nearest to (Karis 2013's
// representative point), so a shiny floor shows the panel where it is
// reflected, not a dot under the light, widened by its size.
fn rect_lobes(light: Light, world_position: vec3<f32>, n: vec3<f32>, v: vec3<f32>,
    roughness: f32, fade: f32) -> LampLobes {
    var lobes = LampLobes(n, 0.0, n, 0.0);
    let normal = light.direction_inner.xyz;
    let center = light.position_range.xyz;
    let half_width = length(light.rect.xyz);
    let right = light.rect.xyz / max(half_width, 0.0001);
    let up = cross(normal, right);
    let half_height = light.rect.w;
    let area = 4.0 * half_width * half_height;
    let to_center = center - world_position;
    if dot(-to_center, normal) <= 0.0 || area < 1e-6 {
        return lobes;
    }
    // Diffuse: the corners as seen from the surface, cut to its horizon.
    let w = right * half_width;
    let h = up * half_height;
    var corners = array<vec3<f32>, 4>(to_center - w - h, to_center + w - h, to_center + w + h,
        to_center - w + h);
    var cut: array<vec3<f32>, 5>;
    var count = 0u;
    for (var i = 0u; i < 4u; i++) {
        let a = corners[i];
        let b = corners[(i + 1u) % 4u];
        let height_a = dot(a, n);
        let height_b = dot(b, n);
        if height_a > 0.0 && count < 5u {
            cut[count] = a;
            count += 1u;
        }
        if (height_a > 0.0) != (height_b > 0.0) && count < 5u {
            cut[count] = a + (b - a) * (height_a / (height_a - height_b));
            count += 1u;
        }
    }
    if count >= 3u {
        var sum = vec3<f32>(0.0);
        for (var i = 0u; i < count; i++) {
            sum += area_edge(normalize(cut[i]), normalize(cut[(i + 1u) % count]));
        }
        // `sum` is the form factor's vector; the irradiance from a radiance
        // of brightness / area is π times its part along `n`.
        let facing = abs(dot(sum, n));
        lobes.diffuse = fade * PI * facing / area;
        let length_sum = length(sum);
        lobes.diffuse_l = select(n, sum * sign(dot(sum, n)) / length_sum, length_sum > 1e-6);
    }
    // Specular: where the reflection meets the rectangle's plane, held to it.
    let reflection = reflect(-v, n);
    let toward = dot(reflection, normal);
    var along = length(to_center);
    if toward < -1e-4 {
        along = dot(to_center, normal) / toward;
    }
    let met = world_position + reflection * max(along, 0.0) - center;
    let nearest = center + right * clamp(dot(met, right), -half_width, half_width)
        + up * clamp(dot(met, up), -half_height, half_height);
    let to_point = nearest - world_position;
    let l = normalize(to_point);
    let emitted = saturate(dot(-l, normal));
    let distance_squared = dot(to_center, to_center);
    lobes.specular_l = l;
    lobes.specular = fade * emitted / (distance_squared + area / PI)
        * area_spread(roughness, sqrt(area / PI), length(to_point));
    return lobes;
}

// A point or spot light's lobes when its bulb has a radius (`rect.w`):
// diffuse from its middle, the cosine wrapped round past the horizon as a
// round lamp's light is (the sphere's form factor fitted, Hill 2016), so a
// lamp near a wall lights it a little beyond where a point would; specular
// from the point of the bulb nearest the reflection, widened by its size.
// `strength` is `lamp_reach`'s, from its middle.
fn bulb_lobes(light: Light, world_position: vec3<f32>, n: vec3<f32>, v: vec3<f32>,
    roughness: f32, strength: f32) -> LampLobes {
    let radius = light.rect.w;
    let to_center = light.position_range.xyz - world_position;
    let distance = max(length(to_center), 0.0001);
    let l = to_center / distance;
    // The bulb's share of the sky, as a form factor: (r / d)², at most 1.
    let spread = min(radius * radius / (distance * distance), 1.0);
    let wrapped = max((spread + dot(n, l)) / (spread + 1.0), 0.0);
    let reflection = reflect(-v, n);
    let closest = to_center - reflection * dot(to_center, reflection);
    let to_point = to_center - closest * saturate(radius / max(length(closest), 0.0001));
    return LampLobes(l, strength * wrapped, normalize(to_point),
        strength * area_spread(roughness, radius, distance));
}

// `light`'s lobes at `world_position` (see `LampLobes`); `reach` is its
// `lamp_reach` there.
fn lamp_lobes(light: Light, reach: vec4<f32>, world_position: vec3<f32>, n: vec3<f32>,
    v: vec3<f32>, roughness: f32) -> LampLobes {
    var lobes: LampLobes;
    if light.radiance_cone.w < -2.5 {
        let range = light.position_range.w;
        let to_center = light.position_range.xyz - world_position;
        let edge = clamp(1.0 - pow(length(to_center) / range, 4.0), 0.0, 1.0);
        lobes = rect_lobes(light, world_position, n, v, roughness, edge * edge);
    } else {
        lobes = bulb_lobes(light, world_position, n, v, roughness, reach.w);
    }
    if lamp_off_mirrors(light) {
        lobes.specular *= mirror_kept(roughness);
    }
    return lobes;
}

// What a surface gives back of a sized lamp's `lobes` (times the lamp's
// color times brightness): `shade`, its diffuse part lit from
// `diffuse_l` and its specular part from `specular_l`.
fn shade_lobes_apart(
    n: vec3<f32>, v: vec3<f32>, lobes: LampLobes,
    base_color: vec3<f32>, metalness: f32, roughness: f32, f0: vec3<f32>,
) -> vec3<f32> {
    let n_dot_v = max(dot(n, v), 0.0001);
    let energy = specular_energy_at(f0, roughness, n_dot_v);
    let h = normalize(v + lobes.diffuse_l);
    let diffuse = (1.0 - fresnel_schlick(max(dot(v, h), 0.0), f0)) * (1.0 - metalness)
        * base_color / PI * lobes.diffuse;
    let l = lobes.specular_l;
    let h_s = normalize(v + l);
    let n_dot_l = max(dot(n, l), 0.0);
    let specular = distribution_ggx(max(dot(n, h_s), 0.0), roughness)
        * geometry_smith(n_dot_v, n_dot_l, roughness)
        * fresnel_schlick(max(dot(v, h_s), 0.0), f0) / (4.0 * n_dot_v * n_dot_l + 0.0001)
        * energy * n_dot_l * lobes.specular;
    var lit = diffuse + specular;
    if snow_sheen_share > 0.0 {
        let slant = 1.0 - saturate(dot(n, v));
        lit += shade_specular(n, v, l, SNOW_SHEEN_ROUGHNESS, vec3<f32>(SNOW_SHEEN))
            * lobes.specular * (snow_sheen_share * slant * slant);
    }
    return lit;
}

// The `i`th of `lamps`.
fn tile_light(lamps: TileLamps, i: u32) -> Light {
    return lights[tile_lights[lamps.first + i]];
}

// Whether the `i`th of `lamps` casts shadows, and so takes a slot of the
// pixel's ray traced lamps: 1 if it does.
fn lamp_slots(lamps: TileLamps, i: u32) -> u32 {
    return select(0u, 1u, lights[tile_lights[lamps.first + i]].shadow.z > 0.0);
}

// The `i`th of `lamps` at `world_position`, `slot` of those casting
// shadows before it (for its ray traced shadow). Beyond its range or
// outside its cone, nothing arrives (`visible` 0).
fn lamp_arrival(lamps: TileLamps, i: u32, slot: u32, world_position: vec3<f32>,
    geometric: vec3<f32>, pixel: vec2<f32>, solid: bool) -> Arrival {
    return lamp_arrival_parts(lamps, i, slot, world_position, geometric, pixel, solid).arrival;
}

// `lamp_arrival`, with its visibility in parts (`veil` is its contact
// shadow's).
fn lamp_arrival_parts(lamps: TileLamps, i: u32, slot: u32, world_position: vec3<f32>,
    geometric: vec3<f32>, pixel: vec2<f32>, solid: bool) -> ArrivalParts {
    var arrival = Arrival(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0), 0.0);
    let light = lights[tile_lights[lamps.first + i]];
    let reach = lamp_reach(light, world_position);
    let strength = reach.w;
    if strength <= 0.0 {
        return ArrivalParts(arrival, 0.0, 1.0);
    }
    let to_light = reach.xyz;
    let dist = length(to_light);
    let l = to_light / max(dist, 0.0001);
    // Shadow maps are drawn from the light's middle.
    let to_middle = light.position_range.xyz - world_position;
    var visible = 1.0;
    var traced = -1.0;
    if light.shadow.z > 0.0 {
        traced = ray_traced_lamp(slot, world_position, pixel);
    }
    if traced >= 0.0 {
        // Ray traced (LE1), fading into its map toward the reach.
        let away = distance(frame.camera_position.xyz, world_position);
        let blend = smoothstep(frame.ray_shadows.z * 0.85, frame.ray_shadows.z, away);
        visible = traced;
        if blend > 0.0 {
            visible = mix(traced,
                lamp_visibility(light, world_position, geometric, to_middle, lamps.rotation), blend);
        }
    } else {
        visible = lamp_visibility(light, world_position, geometric, to_middle, lamps.rotation);
    }
    // Contact shadows for lamps that cast shadows by maps, up to the lamp.
    var contact = 1.0;
    if solid && light.shadow.x >= 0.0 && traced < 0.0 {
        contact = contact_visibility(world_position, geometric, l, min(frame.contact.y, dist),
            pixel);
    }
    arrival.l = l;
    arrival.radiance = light.radiance_cone.rgb * strength;
    arrival.visible = visible * contact;
    return ArrivalParts(arrival, visible, contact);
}

// `light_surface` for a surface the weather has already changed.
// How much of a light toward `l` a normal-mapped surface keeps where its
// mapped normal `n` leans away from its own `geometric` one: the bumps
// shadow each other as the light grazes the surface (Conty Estevez, Lecocq
// and Stein, "A Microfacet-Based Shadowing Function to Solve the Bump
// Terminator Problem", Ray Tracing Gems, 2019), and nothing is lit where
// the surface itself faces away. Without it each bump's own n·l decides
// alone, and the line where light ends breaks up into lit and unlit
// speckles. Only for a normal map's normal (`shade_surface`'s `bumped`):
// it would darken any other leaned normal, such as a leaf's crown's.
fn bump_shadowing(geometric: vec3<f32>, n: vec3<f32>, l: vec3<f32>) -> f32 {
    let cos_i = dot(geometric, l);
    if cos_i <= 0.0 {
        return 0.0;
    }
    let cos_d = min(abs(dot(geometric, n)), 1.0);
    if cos_d >= 1.0 {
        return 1.0;
    }
    // The bumps' slope as a microfacet roughness (alpha squared): the
    // spread of normals whose mean leans `cos_d` off the surface.
    let tan2_d = (1.0 - cos_d * cos_d) / max(cos_d * cos_d, 1e-6);
    let alpha2 = clamp(0.125 * tan2_d, 0.0, 1.0);
    let cos2_i = max(cos_i * cos_i, 1e-6);
    let tan2_i = (1.0 - cos2_i) / cos2_i;
    return 2.0 / (1.0 + sqrt(1.0 + alpha2 * tan2_i));
}

// `bump_shadowing` for a normal map's normal (`bumped`), 1 for any other.
fn bumps(bumped: bool, geometric: vec3<f32>, n: vec3<f32>, l: vec3<f32>) -> f32 {
    if !bumped {
        return 1.0;
    }
    return bump_shadowing(geometric, n, l);
}

// How open the surface being lit is by its own maps (an ambient occlusion
// map; a terrain's layers' occlusion and height), for micro-shadowing: 1
// (the default, for every surface that sets nothing) is open. Never
// screen-space occlusion, which isn't about the surface's own relief. Set
// by `fs_main` and `fs_terrain` before they light a pixel, and filled
// with water and snow as occlusion is (`filled_occlusion`).
var<private> micro_open: f32 = 1.0;

// Micro-shadowing: in a surface's cracks and pits (where its maps say it
// is closed in), direct light coming in at a slant is shaded by the
// relief around, which the normal map's bumps alone don't do. The cone of
// directions a pit is open to narrows with its occlusion, and light from
// outside it is cut, softly (Chan 2018, "Material Advances in Call of
// Duty: WWII", as Filament's `computeMicroShadowing`). 1 where it's open.
fn micro_shadow(n_dot_l: f32) -> f32 {
    if micro_open >= 0.999 {
        return direct_open;
    }
    let aperture = inverseSqrt(1.0 - min(micro_open, 0.9999));
    let lit = saturate(n_dot_l * aperture);
    return lit * lit * direct_open;
}

// The share of the sun's and lamps' light a surface lets in besides
// `micro_shadow`'s: 1 (the default) everywhere but deep in a mouth, which
// shader.wgsl's `lit_pixel` sets to its mouth shade.
var<private> direct_open: f32 = 1.0;

// A clear coat over the surface (car paint, lacquered wood): x how much of
// one, 0 to 1, y its roughness. The item shader sets it for a standard
// material that has one (`maps.toon.xw`); 0 everywhere else.
var<private> clear_coat: vec2<f32> = vec2<f32>(0.0, 0.05);

// A coat reflects as glass or varnish does: 4% head-on.
const COAT_F0: f32 = 0.04;

// What a clear coat does to light arriving from `l`, on a surface whose
// coat faces `n` (its own smooth normal: the normal map bumps only what's
// under it): x what the coat reflects, times the cosine of the angle of
// arrival (white: a coat has no color of its own); y the share it lets
// through to the surface under it, all it doesn't reflect (Filament's
// clear coat model, as glTF's KHR_materials_clearcoat has it).
fn coat_lobe(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec2<f32> {
    let h = normalize(v + l);
    let n_dot_l = max(dot(n, l), 0.0);
    let n_dot_v = max(dot(n, v), 0.0001);
    let roughness = clear_coat.y;
    let fresnel = clear_coat.x * fresnel_schlick(max(dot(v, h), 0.0), vec3<f32>(COAT_F0)).x;
    let specular = distribution_ggx(max(dot(n, h), 0.0), roughness)
        * geometry_smith(n_dot_v, n_dot_l, roughness) * fresnel / (4.0 * n_dot_v * n_dot_l + 0.0001);
    return vec2<f32>(specular * n_dot_l, 1.0 - fresnel);
}

// `color`, the light a surface gives back of one arriving from `l` with
// `radiance` (times how much of it is `visible`), with its clear coat on
// top, when it has one.
fn coated(color: vec3<f32>, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, radiance: vec3<f32>)
    -> vec3<f32> {
    if clear_coat.x <= 0.0 {
        return color;
    }
    let coat = coat_lobe(n, v, l);
    return color * coat.y + coat.x * radiance;
}

// How retroreflective the surface being lit is, 0 to 1: sign sheeting,
// lane studs and reflectors, whose glass beads or prisms send light back
// the way it came. The item shader sets it for a standard material that
// is (`maps.levels.z`); 0 everywhere else.
var<private> retroreflection: f32 = 0.0;

// How many times brighter than a white matte surface a fully
// retroreflective one looks from right beside the light (high-intensity
// sheeting is hundreds of times at a fraction of a degree; this is the
// game's view, a camera a little behind and above the headlights).
const RETRO_GAIN: f32 = 120.0;
// The angle between the light and the eye, seen from the surface, at
// which it's dimmed to a third (exp(-1)): about 3 degrees, in radians.
const RETRO_SPREAD: f32 = 0.052;
// The sun's share of it. The sun is rarely right behind the eye, and a
// sign blazing in daylight when it is looks wrong in a game, so by day
// sheeting looks almost ordinary.
const RETRO_SUN: f32 = 0.1;

// How much of a light arriving from `l` a retroreflective surface facing
// `n` sends back to the eye at `v`, as a factor of a white matte
// surface's (times its colour, its radiance and n·l, as `shade` takes
// them): a narrow lobe straight back along `l`, fading as the light
// comes in more slanting (sheeting works to about 40-50 degrees).
fn retro_lobe(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> f32 {
    if retroreflection <= 0.0 {
        return 0.0;
    }
    let back = dot(v, l);
    // Past four spreads it's nothing.
    if back < 0.978 {
        return 0.0;
    }
    // The angle between them, small: sqrt(2 (1 - cos)).
    let apart = sqrt(max(2.0 * (1.0 - back), 0.0)) / RETRO_SPREAD;
    let entrance = max(dot(n, l), 0.0);
    return retroreflection * RETRO_GAIN * exp(-apart * apart) * sqrt(entrance) / PI;
}

// The light a retroreflective surface of `base_color` sends back to the
// eye of one arriving from `l` with `radiance` (times how much of it is
// `visible`): nothing on any other surface.
fn retroreflected(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, base_color: vec3<f32>,
    radiance: vec3<f32>) -> vec3<f32> {
    let lobe = retro_lobe(n, v, l);
    if lobe <= 0.0 {
        return vec3<f32>(0.0);
    }
    return base_color * radiance * lobe;
}

fn shade_surface(
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    n: vec3<f32>,
    pixel: vec2<f32>,
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    occlusion: f32,
    dielectric: vec3<f32>,
    solid: bool,
    bumped: bool,
) -> vec3<f32> {
    let v = normalize(frame.camera_position.xyz - world_position);
    let n_dot_v = max(dot(n, v), 0.0001);
    // Metals reflect in their own color.
    let f0 = mix(dielectric, base_color, metalness);

    let sun_parts = sun_arrival_parts(world_position, geometric, pixel, solid);
    let sun_light = sun_parts.arrival;
    let sun = coated(shade(n, v, sun_light.l, base_color, metalness, roughness, f0)
        * sun_light.radiance * sun_light.visible * bumps(bumped, geometric, n, sun_light.l)
        * micro_shadow(dot(n, sun_light.l)), geometric, v, sun_light.l,
        sun_light.radiance * sun_light.visible)
        + RETRO_SUN * retroreflected(geometric, v, sun_light.l, base_color,
        sun_light.radiance * sun_light.visible);

    // Point and spot lights: only the ones listed for this pixel's tile.
    var lit = vec3<f32>(0.0);
    let lamps = tile_lamps(pixel, world_position);
    var slot = 0u;
    for (var i = 0u; i < lamps.count; i++) {
        let lamp = lamp_arrival(lamps, i, slot, world_position, geometric, pixel, solid);
        slot += lamp_slots(lamps, i);
        let light = tile_light(lamps, i);
        if lamp_mirrors_only(light) {
            // An eye's catchlight (`Highlights::MirrorsOnly`).
            lit += catchlight(light, world_position, n, v, roughness, f0);
            continue;
        }
        if lamp.visible <= 0.0 {
            continue;
        }
        if lamp_is_sized(light) {
            // Lit over its rectangle or bulb, not from one point.
            let lobes = lamp_lobes(light, lamp_reach(light, world_position), world_position, n, v,
                roughness);
            let color = light.radiance_cone.rgb * lamp.visible;
            lit += coated(shade_lobes_apart(n, v, lobes, base_color, metalness, roughness, f0)
                * color * bumps(bumped, geometric, n, lobes.diffuse_l)
                * micro_shadow(dot(n, lobes.diffuse_l)), geometric, v, lobes.specular_l,
                color * lobes.specular);
        } else {
            lit += coated(shade(n, v, lamp.l, base_color, metalness, roughness, f0)
                * lamp.radiance * lamp.visible * bumps(bumped, geometric, n, lamp.l)
                * micro_shadow(dot(n, lamp.l)), geometric, v, lamp.l, lamp.radiance * lamp.visible);
        }
        // Sheeting sends a lamp by the eye (a car's headlights) back to it.
        lit += retroreflected(geometric, v, lamp.l, base_color, lamp.radiance * lamp.visible);
    }
    let flash = lightning_arrival(world_position, sun_light.l, sun_parts.shadow);
    if flash.radiance.b > 0.0 {
        // A stroke is a long way across: no mirror-sharp highlight of it.
        lit += shade(n, v, flash.l, base_color, metalness, max(roughness, 0.4), f0)
            * flash.radiance * flash.visible
            + lightning_fill(world_position, n, base_color * (1.0 - metalness), flash);
    }

    // Light from the sky, and a little flat ambient light on top. A solid
    // surface takes the sky's diffuse light the way the open sky lies
    // (`screen_bent_normal`), and its occlusion brightens by the light
    // bouncing about the corner it's in (`multi_bounce`).
    let reflection = reflect(-v, n);
    let environment = frame.sky_top.w;
    let reflectance = ambient_specular_whole(f0, roughness, n_dot_v);
    let diffuse_color = base_color * (1.0 - metalness);
    let grounding = frame.ambient_occlusion.y > 0.5;
    let sky_n = select(n, screen_bent_normal(pixel, n, geometric), solid && grounding);
    // With screen-space GI, what's near lights the corner with the light
    // it really gave off (`screen_bounce`), which `multi_bounce` stood in
    // for.
    let gathered = solid && frame.screen_gi.x > 0.0;
    let bounce = frame.ambient_occlusion.y > 0.9 && !gathered;
    let diffuse_open = select(vec3<f32>(occlusion), multi_bounce(occlusion, diffuse_color),
        bounce);
    let around = surroundings(world_position, sky_n, reflection, roughness, environment);
    let near_light = select(vec3<f32>(0.0), screen_bounce(pixel), gathered);
    let ambient = diffuse_open * diffuse_color * around.light
        + near_light * diffuse_color
        + specular_occlusion(n_dot_v, occlusion, roughness) * reflectance * (around.ambient
        + traced_reflected(world_position, reflection, roughness, environment, pixel, solid,
        around));
    return sun + lit + coated_ambient(ambient, world_position, geometric, v, pixel, occlusion,
        environment, solid);
}

// The light reaching a surface facing `n` at `world_position`, before its
// own colour takes any: its illuminance, in the renderer's light units
// (the Illuminance debug view, debug_views.wgsl, turns it into lux). The
// sun's and each lamp's light times their shadow and n·l, as
// `shade_surface` lights a surface, then the sky's, the light probes' and
// the flat ambient light (`surroundings`, which gives them divided by pi,
// as a white surface gives them back) and screen-space GI's bounce where
// it's on. `pixel` is at the scene's size. Lightning is left out.
fn surface_irradiance(world_position: vec3<f32>, geometric: vec3<f32>, n: vec3<f32>,
    pixel: vec2<f32>, solid: bool) -> vec3<f32> {
    let sun = sun_arrival_parts(world_position, geometric, pixel, solid).arrival;
    var direct = sun.radiance * sun.visible * max(dot(n, sun.l), 0.0);
    let lamps = tile_lamps(pixel, world_position);
    var slot = 0u;
    for (var i = 0u; i < lamps.count; i++) {
        let lamp = lamp_arrival(lamps, i, slot, world_position, geometric, pixel, solid);
        slot += lamp_slots(lamps, i);
        direct += lamp.radiance * lamp.visible * max(dot(n, lamp.l), 0.0);
    }
    let around = surroundings(world_position, n, n, 1.0, frame.sky_top.w);
    let gathered = solid && frame.screen_gi.x > 0.0;
    let near_light = select(vec3<f32>(0.0), screen_bounce(pixel), gathered);
    return direct + PI * (around.light + near_light);
}

// `ambient`, the sky's and the probes' light a surface gives back, with
// its clear coat's reflection of them on top, when it has one: on the
// coat's own smooth normal `n`, so a bumpy base still shows a clean
// reflection. What the coat reflects doesn't reach the surface under it.
fn coated_ambient(ambient: vec3<f32>, world_position: vec3<f32>, n: vec3<f32>, v: vec3<f32>,
    pixel: vec2<f32>, occlusion: f32, environment: f32, solid: bool) -> vec3<f32> {
    if clear_coat.x <= 0.0 {
        return ambient;
    }
    let roughness = clear_coat.y;
    let n_dot_v = max(dot(n, v), 0.0001);
    let reflection = reflect(-v, n);
    let reflectance = clear_coat.x * ambient_specular_whole(vec3<f32>(COAT_F0), roughness, n_dot_v);
    let around = surroundings(world_position, n, reflection, roughness, environment);
    let coat = specular_occlusion(n_dot_v, occlusion, roughness) * reflectance * (around.ambient
        + traced_reflected(world_position, reflection, roughness, environment, pixel, solid,
        around));
    return ambient * (1.0 - reflectance.x) + coat;
}

// The time of year (`Frame::season`, seasons S3): autumn's colours, linear,
// a tree picking its place between yellow, orange and red; the brown of a
// dead leaf, which the last leaves hanging on in winter are; spring's light
// yellow-green; and the straw a low plant dries to. Each takes the leaf's
// own brightness, times its `SEASON_BRIGHTNESS` (autumn leaves reflect more
// than summer's dark green), so a dark wood stays dark. Leaves use them
// (shader.wgsl's `seasoned_leaf`), and so do grass (`seasoned_grass`) and
// the ground (terrain.wgsl's `seasoned_ground`).
const SEASON_YELLOW: vec3<f32> = vec3<f32>(0.62, 0.42, 0.035);
const SEASON_ORANGE: vec3<f32> = vec3<f32>(0.64, 0.22, 0.03);
const SEASON_RED: vec3<f32> = vec3<f32>(0.5, 0.07, 0.04);
const SEASON_BROWN: vec3<f32> = vec3<f32>(0.3, 0.17, 0.07);
const SEASON_FRESH: vec3<f32> = vec3<f32>(0.42, 0.6, 0.1);
const SEASON_STRAW: vec3<f32> = vec3<f32>(0.42, 0.33, 0.15);
// x autumn's colours, y dead brown, z spring's green, w straw.
const SEASON_BRIGHTNESS: vec4<f32> = vec4<f32>(1.7, 1.1, 1.3, 1.4);

// `color` scaled to `brightness` times `like`'s luminance.
fn season_colour(color: vec3<f32>, like: vec3<f32>, brightness: f32) -> vec3<f32> {
    let weights = vec3<f32>(0.2126, 0.7152, 0.0722);
    return color * (dot(like, weights) * brightness / max(dot(color, weights), 1e-4));
}

// A meadow's colour patches at `place` (world X and Z), the same for the
// grass's blades (grass.wgsl's `tuft_tint`, its dead blades) and for the
// ground under and past them (terrain.wgsl's `under_grass`), so a field
// reads the same near, where its blades are drawn, and far, where only its
// ground is. A real meadow is no one green: it drifts between yellow-green
// and a deeper green in patches a few metres across, lighter and darker,
// with smaller soft patches of straw and dry blades among them, more in
// some stretches of a hillside than others. x: yellow-green (1) to deep
// green (-1); y: how much of its grass is dead straw, 0 to 1; z: a lighter
// (up to 0.5) or darker (down to -0.5) tone. A layer's `ColorVariation`
// says how much of each it takes (`meadow_tint`, `MEADOW_DEAD`).
fn meadow_patches(place: vec2<f32>) -> vec3<f32> {
    let hue = meadow_noise(place / 15.0, 1u) * 0.7 + meadow_noise(place / 5.5, 2u) * 0.3;
    let stretch = meadow_noise(place / 70.0, 3u);
    let dry = meadow_noise(place / 7.0, 4u) * 0.65 + meadow_noise(place / 2.6, 5u) * 0.35;
    let tone = meadow_noise(place / 9.0, 6u) * 0.7 + meadow_noise(place / 3.2, 7u) * 0.3;
    return vec3<f32>(
        smoothstep(0.2, 0.8, hue) * 2.0 - 1.0,
        smoothstep(0.58, 0.85, dry) * (0.3 + 1.0 * stretch),
        tone - 0.5,
    );
}

// A blade's (or the grass's from afar) colour `color` in meadow patch
// `meadow` (`meadow_patches`) by `variation` (its layer's `ColorVariation`,
// 0 to 1): yellower or deeper and lighter or darker. Even over a field, so
// its colour from afar (renderer/terrain_grass.rs's `far_color`) holds.
fn meadow_tint(color: vec3<f32>, meadow: vec3<f32>, variation: f32) -> vec3<f32> {
    let hue = MEADOW_HUE * meadow.x * variation;
    return color * (vec3<f32>(1.0) + hue) * (1.0 + MEADOW_TONE * meadow.z * variation);
}
// How far yellow-green (+) or deep green (-) a patch's grass goes, and
// lighter or darker, at `ColorVariation` 1.
const MEADOW_HUE: vec3<f32> = vec3<f32>(0.22, 0.06, -0.45);
const MEADOW_TONE: f32 = 0.6;
// The share of a patch's grass that's dead straw where `meadow_patches`'s
// y is 1, at `ColorVariation` 1.
const MEADOW_DEAD: f32 = 0.5;

// A lawn's look at `place` (its blades' and its ground's alike): x, y, z
// what its colour is multiplied by, w how dry it is there (its blade tips
// go toward `LAWN_STRAW`). The meadow's patches, smaller (about 9 and 3.5
// units across, `LAWN_PATCH_SCALE`), drier and yellower or damper and
// darker (`LAWN_DRY`, `LAWN_DAMP`); clover in patches about 5 units
// across (`LAWN_CLOVER`); and a fine grain at 0.45 and 1.3 units, which a
// photographed lawn has 12 to 27 grey levels of (it read as one flat sheet
// past 10 m without it), faded from 0.3 to 1.2 times its size by
// `footprint`, the ground a pixel spans (the geometric mean of its sides,
// so the grain stays round rather than smearing into streaks at a grazing
// view; 0 for the blades, which take it a tuft at a time). The road assets
// thread's lawn round 2, 2026-12-29, the coordinator's look target.
fn lawn_look(place: vec2<f32>, footprint: f32) -> vec4<f32> {
    let meadow = meadow_patches(place / LAWN_PATCH_SCALE);
    let dry = max(meadow.x, 0.0);
    let damp = max(-meadow.x, 0.0);
    let clover = smoothstep(0.66, 0.78, meadow_noise(place / 5.0, 11u));
    let fine = 1.0 - smoothstep(0.3 * 0.45, 1.2 * 0.45, footprint);
    let coarse = 1.0 - smoothstep(0.3 * 1.3, 1.2 * 1.3, footprint);
    let grain = 1.0 + 0.35 * fine * (meadow_noise(place / 0.45, 12u) - 0.5)
        + 0.25 * coarse * (meadow_noise(place / 1.3, 13u) - 0.5);
    let tint = mix(vec3<f32>(1.0), LAWN_DRY, dry) * mix(vec3<f32>(1.0), LAWN_DAMP, damp)
        * mix(vec3<f32>(1.0), LAWN_CLOVER, clover) * grain;
    return vec4<f32>(tint, dry * (1.0 - clover));
}
const LAWN_PATCH_SCALE: f32 = 0.6;
const LAWN_DRY: vec3<f32> = vec3<f32>(1.1, 1.03, 0.8);
const LAWN_DAMP: vec3<f32> = vec3<f32>(0.84, 0.9, 0.88);
const LAWN_CLOVER: vec3<f32> = vec3<f32>(0.8, 0.92, 0.95);
// The straw a lawn's tips go toward where it's dry (linear) and how far
// (x); and how far its ground goes toward `LAWN_GROUND_STRAW` times its
// colour (y).
const LAWN_STRAW: vec3<f32> = vec3<f32>(0.34, 0.27, 0.095);
const LAWN_STRAW_SHARE: vec2<f32> = vec2<f32>(0.25, 0.125);
const LAWN_GROUND_STRAW: vec3<f32> = vec3<f32>(1.12, 1.0, 0.72);

// Smooth value noise from 0 to 1, one bump per unit, its own for each
// `salt`; it keeps its detail far from the world's middle.
fn meadow_noise(p: vec2<f32>, salt: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = meadow_unit(i, salt);
    let b = meadow_unit(i + vec2<i32>(1, 0), salt);
    let c = meadow_unit(i + vec2<i32>(0, 1), salt);
    let d = meadow_unit(i + vec2<i32>(1, 1), salt);
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn meadow_unit(cell: vec2<i32>, salt: u32) -> f32 {
    return f32(meadow_pcg(bitcast<u32>(cell.x) ^ meadow_pcg(bitcast<u32>(cell.y)
        ^ meadow_pcg(salt + 6151u))) >> 8u) / 16777216.0;
}

fn meadow_pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}
