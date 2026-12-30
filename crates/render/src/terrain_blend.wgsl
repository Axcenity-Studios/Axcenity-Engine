// Terrain blending: an item that stands in a terrain (a rock, a wall, a
// post, with a `TerrainBlend` height) drawn over itself where it meets the
// ground, in the terrain's own look, fading back to its own surface over
// that height with a ragged edge, so it seems to grow out of the ground
// rather than stand on it (renderer/terrain_blend.rs). Compiled after
// `terrain.wgsl`, whose layers and lighting it shares; drawn once for each
// chunk under the item, with that chunk's bindings and its heights.

// One draw's chunk and item. Must match `BlendUniform` in
// renderer/terrain_blend.rs.
struct TerrainBlend {
    // xy: the world X and Z of the chunk's first sample, zw: units between
    // samples along X and Z.
    ground: vec4<f32>,
    // xy: the chunk's samples along X and Z, z: how far up the item the
    // ground's look reaches, in units; w unused.
    size: vec4<f32>,
}

@group(2) @binding(0) var ground_heights: texture_2d<f32>;
@group(2) @binding(1) var<uniform> blend: TerrainBlend;

// How far toward the camera the blend is drawn, in clip-space depth, so it
// passes the depth test over the item it lies on (as `DECAL_DEPTH_BIAS`).
const TERRAIN_BLEND_BIAS: f32 = 1e-6;
// How ragged the blend's top edge is, as a share of its height, and how
// many units across its ins and outs are (a large and a small noise).
const TERRAIN_BLEND_RAGGED: f32 = 0.6;
const TERRAIN_BLEND_NOISE: vec2<f32> = vec2<f32>(0.8, 0.2);

// The item's corner, as the items' `InstanceIn` has it: only its model and
// normal matrices are used.
struct BlendItemIn {
    @location(2) model_0: vec4<f32>,
    @location(3) model_1: vec4<f32>,
    @location(4) model_2: vec4<f32>,
    @location(5) model_3: vec4<f32>,
    @location(6) normal_0: vec3<f32>,
    @location(7) normal_1: vec3<f32>,
    @location(8) normal_2: vec3<f32>,
}

struct BlendOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
}

@vertex
fn vs_terrain_blend(vertex: TerrainIn, item: BlendItemIn) -> BlendOut {
    let model = mat4x4<f32>(item.model_0, item.model_1, item.model_2, item.model_3);
    let normal_matrix = mat3x3<f32>(item.normal_0, item.normal_1, item.normal_2);
    let world_position = model * vec4<f32>(vertex.position, 1.0);
    var out: BlendOut;
    out.clip_position = frame.view_proj * world_position;
    // Toward the camera: the greater depth, reversed.
    out.clip_position.z += TERRAIN_BLEND_BIAS * out.clip_position.w;
    out.world_position = world_position.xyz;
    out.normal = normal_matrix * vertex.normal;
    return out;
}

// The chunk's ground height at sample `at` (clamped to the chunk), from 0
// to 1 (`terrain_ground_texel` in draw_list.rs: 24 bits, red highest).
fn ground_texel(at: vec2<i32>) -> f32 {
    let size = vec2<i32>(blend.size.xy);
    let texel = textureLoad(ground_heights, clamp(at, vec2<i32>(0), size - 1), 0);
    let bytes = round(texel.rgb * 255.0);
    return (bytes.r * 65536.0 + bytes.g * 256.0 + bytes.b) / 16777215.0;
}

// The ground's world Y at world X and Z `place`, between its samples as
// the chunk's mesh is (bilinear).
fn ground_y(place: vec2<f32>) -> f32 {
    let at = (place - blend.ground.xy) / max(blend.ground.zw, vec2<f32>(1e-4));
    let corner = vec2<i32>(floor(at));
    let f = at - floor(at);
    let h = mix(
        mix(ground_texel(corner), ground_texel(corner + vec2<i32>(1, 0)), f.x),
        mix(ground_texel(corner + vec2<i32>(0, 1)), ground_texel(corner + vec2<i32>(1, 1)), f.x),
        f.y);
    return terrain.info.z + h * (terrain.info.w - terrain.info.z);
}

// Which way the ground at `place` faces: from its heights a sample to
// either side, so it turns smoothly across cells as the mesh's normals do.
fn ground_normal(place: vec2<f32>) -> vec3<f32> {
    let cell = max(blend.ground.zw, vec2<f32>(1e-4));
    let dx = ground_y(place + vec2<f32>(cell.x, 0.0)) - ground_y(place - vec2<f32>(cell.x, 0.0));
    let dz = ground_y(place + vec2<f32>(0.0, cell.y)) - ground_y(place - vec2<f32>(0.0, cell.y));
    return normalize(vec3<f32>(-dx / (2.0 * cell.x), 1.0, -dz / (2.0 * cell.y)));
}

// How much of the ground's look covers a point `above` units over the
// ground at `place` (0 to 1), for a blend `reach` units high: all of it at
// the ground, none past the ragged top edge.
fn terrain_blend_amount(place: vec3<f32>, above: f32, reach: f32) -> f32 {
    let ragged = (value_noise(place.xz / TERRAIN_BLEND_NOISE.x + place.y * 0.37) * 0.7
        + value_noise(place.xz / TERRAIN_BLEND_NOISE.y - place.y * 1.3) * 0.3 - 0.5)
        * TERRAIN_BLEND_RAGGED;
    return 1.0 - smoothstep(0.0, 1.0, above / max(reach, 1e-3) + ragged);
}

@fragment
fn fs_terrain_blend(in: BlendOut) -> @location(0) vec4<f32> {
    // What needs the neighbouring pixels first, before anything branches.
    let texel_scale = exp2(frame.noise.z);
    let p = in.world_position;
    let dpx = dpdx(p) * texel_scale;
    let dpy = dpdy(p) * texel_scale;
    let size = blend.size.xy;
    let at = (p.xz - blend.ground.xy) / max(blend.ground.zw, vec2<f32>(1e-4));
    // Each pixel is blended by the one chunk under it: its cells, from its
    // first sample to its last (whose row and column are its neighbour's
    // first).
    if any(at < vec2<f32>(0.0)) || any(at >= size - 1.0) || sectioned_out(p) {
        discard;
    }
    var face = normalize(in.normal);
    if dot(face, frame.camera_position.xyz - p) < 0.0 {
        face = -face;
    }
    let up = ground_normal(p.xz);
    var ground = ground_y(p.xz);
    // Snow lifts the ground as `vs_terrain` lifts the chunk's corners, so
    // the blend starts at the snow's surface.
    if frame.weather.y > 0.0 && frame.weather.z > 0.0 {
        let snow = clamp(1.5 * frame.weather.y - 2.5 * (1.0 - up.y), 0.0, 1.0);
        let ground_point = vec3<f32>(p.x, ground, p.z);
        ground += snow * snow_ground_lift(ground_point,
            weather_sample_as(ground_point, true, true));
    }
    let amount = terrain_blend_amount(p, p.y - ground, blend.size.z);
    if amount <= 0.004 {
        discard;
    }
    // The ground's layers as the chunk under the item has them here, laid
    // on the item's face turned toward the ground's by how much of it
    // shows, so they meet the ground's own where the item meets it.
    let uv = (at + 0.5) / size;
    let low = textureSampleLevel(splat_low, splat_sampler, uv, 0.0);
    let high = textureSampleLevel(splat_high, splat_sampler, uv, 0.0);
    let weights = array<f32, 8>(low.r, low.g, low.b, low.a, high.r, high.g, high.b, high.a);
    let n = normalize(mix(face, up, amount));
    let distance_to_camera = distance(frame.camera_position.xyz, p);
    let mixing = value_noise(p.xz / 50.0) * 0.8 + smoothstep(60.0, 400.0, distance_to_camera) * 0.5;
    var mesh: MeshUv;
    var base_color = vec3<f32>(0.5);
    var shading_normal = n;
    var roughness = 0.9;
    var metalness = 0.0;
    var occlusion = 1.0;
    var height = 0.5;
    if u32(terrain.info.x) > 0u {
        // Seen from the side too, so a planar layer isn't drawn in streaks
        // up the item's sides.
        terrain_triplanar = true;
        let look = blended_layers(weights, p, dpx, dpy, n, p.xz, mixing, mesh);
        base_color = seasoned_ground(look.base_color, p.xz);
        roughness = look.roughness;
        metalness = look.metalness;
        occlusion = look.occlusion;
        height = look.height;
        if dot(look.normal, look.normal) > 1e-8 {
            shading_normal = normalize(look.normal);
        }
        // Wet by the water as the ground under it is.
        if terrain.shore_info.x > 0.5 {
            let shore = terrain_shore(weights, p, n, shading_normal, base_color, roughness,
                metalness, height);
            base_color = shore.base_color;
            roughness = shore.roughness;
            shading_normal = shore.normal;
        }
    }
    let cavity = saturate(max((TERRAIN_CAVITY.x - height) * TERRAIN_CAVITY.y,
        (1.0 - clamp(occlusion, 0.0, 1.0)) * TERRAIN_CAVITY.z));
    let color = light_ground(p, n, shading_normal, in.clip_position.xy, base_color,
        clamp(metalness, 0.0, 1.0), clamp(roughness, 0.04, 1.0),
        clamp(occlusion, 0.0, 1.0) * screen_occlusion(in.clip_position.xy), vec3<f32>(0.04),
        cavity);
    // Premultiplied, over the item (`create_pipeline_for`'s see-through blend).
    // As open to the sky as the terrain's own (`fs_terrain`).
    let fogged_color = fogged_open(frame.fog, frame.camera_position.xyz, p, color, haze_open());
    return vec4<f32>(fogged_color * amount, amount);
}
