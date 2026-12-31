// Terrain: up to eight material layers blended across each chunk by two
// weight ("splat") textures, then lit like everything else. Compiled after
// `lighting.wgsl`.
//
// Each layer's textures are one slice of three texture arrays: base color,
// normal map, and surface (R roughness, G metalness, B ambient occlusion,
// A height). Layers are placed in the world, not on the mesh, so they tile
// evenly however the ground is shaped: from above, or (triplanar) from
// above and both sides, so cliffs aren't stretched.

// One layer's settings. Must match `TerrainLayerRaw` in renderer/terrain.rs.
struct TerrainLayer {
    // Linear tint, and units one copy of the textures covers.
    tint_tile: vec4<f32>,
    // Metalness, roughness, normal map strength (0: none), 1 or -1 to flip green.
    surface: vec4<f32>,
    // Turn in radians, 1 for triplanar, anti-tiling (0 to 1), height blend (0 to 1).
    options: vec4<f32>,
    // Its wind ripples (terrain_ripples.wgsl): x their strength (0: none),
    // y units from crest to crest, zw the way the wind blew (a unit X, Z).
    ripples: vec4<f32>,
    // x their breakup (0 to 1), y the cosine of the steepest slope holding
    // any, w of the slope where they start to thin (10 degrees flatter),
    // z how many more sizes the texture quality draws (0 to 2).
    ripple_shape: vec4<f32>,
    // The layer's color in the Weights view.
    debug: vec4<f32>,
    // x: macro variation (0 to 1, RP4), y: parallax depth in units (0
    // flat), z: 1 to read the mesh's own texture coordinates (a painted
    // part's own look, `TerrainLayer::mesh_uv`) in place of placing it by
    // position; w: its Weathering's grime (`aged_by`'s `place.x`).
    variation: vec4<f32>,
    // Its Weathering's moss, damp, rust and peeling paint (a painted
    // part's; 0 on a terrain).
    aging: vec4<f32>,
    // x: its wet shore's band, in units above the water (0 none), yzw:
    // its colour under water (linear, white for none; `terrain_shore`).
    shore: vec4<f32>,
}

// A grass layer as the ground under it reads it. Must match `GrassFarRaw`
// in renderer/terrain_grass.rs.
struct GrassFar {
    // rgb: the grass's colour seen from afar (linear), w: how fast it
    // hides the ground as more of it grows.
    color: vec4<f32>,
    // x: the distance it starts to thin out at, y: where only its sparse
    // last tufts are left, z: the share of its colour the ground takes
    // nearer than x, w: the most of the ground it hides (it hides
    // w * (1 - exp(-color.w * cover)) where `cover` of it grows).
    reach: vec4<f32>,
}

// Must match `TerrainUniform` in renderer/terrain.rs.
struct Terrain {
    layers: array<TerrainLayer, 8>,
    // x: how many layers, y: the view (0 shaded, 1 height, 2 slope,
    // 3 weights, 4 grid), z and w: the world Y of heights 0 and 1.
    info: vec4<f32>,
    // xy: the world X and Z of the grid's corner, zw: units between samples.
    grid: vec4<f32>,
    // x: 1 for a painted part's layers (`TerrainLayers::on_mesh`):
    // placed in the mesh's own space, which the item's transform turns
    // and moves, so they go with the part and tile on each of its sides;
    // and no snow lifts its corners. 0 for a terrain's, placed in the world.
    place: vec4<f32>,
    // A painted part's Weathering's place (aging.wgsl's `aged_by`: x above
    // 0 when it ages, y the ground, z how high damp rises, w the seed and
    // what's under the paint). All 0 for none.
    aging_place: vec4<f32>,
    // Its grass layers (`under_grass`), all 0 for none, and the world X
    // and Z to `grass_cover`'s coordinates (u = x * xy.x + zw.x).
    grass: array<GrassFar, 4>,
    grass_place: vec4<f32>,
    // The world X and Z to `shore_field`'s coordinates (u = x * xy.x +
    // zw.x), and x: 1 with one, y: how far across the ground it looked for
    // water, in units.
    shore_place: vec4<f32>,
    shore_info: vec4<f32>,
}

@group(1) @binding(0) var splat_low: texture_2d<f32>;
@group(1) @binding(1) var splat_high: texture_2d<f32>;
@group(1) @binding(2) var splat_sampler: sampler;
@group(1) @binding(3) var layer_sampler: sampler;
@group(1) @binding(4) var albedo_layers: texture_2d_array<f32>;
@group(1) @binding(5) var normal_layers: texture_2d_array<f32>;
@group(1) @binding(6) var surface_layers: texture_2d_array<f32>;
@group(1) @binding(7) var<uniform> terrain: Terrain;
// How much of each grass layer grows at each sample, a channel a layer.
// With fewer than four layers the last channel is how much of a lawn the
// grass is mown to (as grass_field.wgsl's `grass_lawn`), and the fourth
// layer's `color.w` is `GRASS_LAWN_CHANNEL` to say so; then its `color.rgb`
// is the lawn's colour from afar and its `reach` its mowing stripes (x: 1
// with them; y: which way they run, radians from X toward Z).
@group(1) @binding(8) var grass_cover: texture_2d<f32>;
const GRASS_LAWN_CHANNEL: f32 = -1.0;
// How each sample lies against the terrain's water (renderer/terrain_shore.rs):
// r its height above it, squeezed (`SHORE_SCALE`), g how far off it is
// over `shore_info.y`.
@group(1) @binding(9) var shore_field: texture_2d<f32>;

struct TerrainIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(12) uv: vec2<f32>,
    // Its `w`: `TERRAIN_FINE` on a corner of a triangle split small over
    // trodden snow (scene `weather/trodden.rs`), 1 on the rest. On a
    // painted part's mesh, `xy` are its own texture coordinates, already
    // placed as its material places them (`TerrainLayer::mesh_uv`).
    @location(13) tangent: vec4<f32>,
}

// A split corner's tangent `w` (scene `trodden::FINE_MARK`) is above this.
const TERRAIN_FINE: f32 = 1.5;

// Per chunk. The same layout as the items' `InstanceIn`; only the model
// matrix is used.
struct ChunkIn {
    @location(2) model_0: vec4<f32>,
    @location(3) model_1: vec4<f32>,
    @location(4) model_2: vec4<f32>,
    @location(5) model_3: vec4<f32>,
}

struct TerrainOut {
    // Invariant, so the prepass and the scene pass put a corner at exactly
    // the same depth (the scene pass can draw only where they're equal).
    @builtin(position) @invariant clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // The corner in the mesh's own space, where a painted part's layers
    // are placed, and the item's turn (its transform's unit axes), which
    // takes that space's directions into the world's.
    @location(3) local_position: vec3<f32>,
    @location(4) axis_x: vec3<f32>,
    @location(5) axis_y: vec3<f32>,
    @location(6) axis_z: vec3<f32>,
    @location(7) mesh_uv: vec2<f32>,
}

@vertex
fn vs_terrain(vertex: TerrainIn, chunk: ChunkIn) -> TerrainOut {
    let model = mat4x4<f32>(chunk.model_0, chunk.model_1, chunk.model_2, chunk.model_3);
    var world_position = model * vec4<f32>(vertex.position, 1.0);
    // Snow lies on exposed ground as deep as its thickness (`SnowThickness`,
    // heaped into drifts by `snow_drift`), so what stands on the ground is
    // buried to that depth; it thins to nothing where shelter begins and is
    // pressed down by the average of what's printed in each of
    // `weather_field`'s cells, or, on corners split small over trodden snow,
    // by the print map itself.
    let cover = frame.weather.y;
    let thickness = frame.weather.z;
    if cover > 0.0 && thickness > 0.0 && terrain.place.x < 0.5 {
        let snow = clamp(1.5 * cover - 2.5 * (1.0 - vertex.normal.y), 0.0, 1.0);
        if snow > 0.0 {
            // z: the share of the world's snow here (none under shelter,
            // up to 2 in a weather box), y: how deep prints are on average.
            // w: how high it banks against what stands in it, in units.
            // (`snow_ground_lift`: in patches where only a share reaches,
            // pressed down only where trodden.)
            var sample = weather_sample_as(world_position.xyz, true, true);
            if vertex.tangent.w > TERRAIN_FINE {
                // A corner split small over trodden snow: pressed by the
                // print map itself, not its unit's average, so a footprint,
                // a trench and the rim pushed out round them are shape.
                let print = weather_print(world_position.xyz);
                sample.y *= 1.0 - print.w;
                let press = clamp(PRINT_PRESS * print.x, -PRINT_RIM, PRINT_PRESS) * print.w;
                world_position.y += snow * snow_ground_lift(world_position.xyz, sample)
                    * (1.0 - press);
            } else {
                world_position.y += snow * snow_ground_lift(world_position.xyz, sample);
            }
        }
    }
    var out: TerrainOut;
    out.clip_position = frame.view_proj * world_position;
    out.world_position = world_position.xyz;
    // Chunks are only ever moved; a painted part is turned too, but never
    // stretched (its mesh is made at its size).
    let axis_x = normalize(model[0].xyz);
    let axis_y = normalize(model[1].xyz);
    let axis_z = normalize(model[2].xyz);
    out.normal = normalize(axis_x * vertex.normal.x + axis_y * vertex.normal.y
        + axis_z * vertex.normal.z);
    out.uv = vertex.uv;
    out.local_position = vertex.position;
    out.axis_x = axis_x;
    out.axis_y = axis_y;
    out.axis_z = axis_z;
    out.mesh_uv = vertex.tangent.xy;
    return out;
}

// `p` turned by `angle` radians.
fn turn(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(p.x * c + p.y * s, -p.x * s + p.y * c);
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Smooth value noise from 0 to 1, one bump per unit.
fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y);
}

// `value_noise` summed over three octaves, from 0 to 1.
fn macro_noise(p: vec2<f32>) -> f32 {
    return value_noise(p) * 0.57 + value_noise(p * 2.03 + 17.1) * 0.29
        + value_noise(p * 4.01 + 41.7) * 0.14;
}

// How layer `index` drifts at `world` (XZ) with `amount` of macro
// variation (RP4): its colour's brightness and saturation, and its
// roughness, in patches about 90 and 25 units across, each layer its own,
// so a field isn't one flat tone. Darker patches come out a little
// smoother, as damp ground does. x: brightness, y: saturation, z:
// roughness, each a factor around 1. The noise is stretched to about ±1
// (a typical patch ±0.2), so at 1 brightness drifts about ±17 % and at
// most ±80 %.
fn macro_drift(world: vec2<f32>, index: u32, amount: f32) -> vec3<f32> {
    if amount <= 0.0 {
        return vec3<f32>(1.0);
    }
    let seed = f32(index) * vec2<f32>(37.3, 11.9);
    // Six value noises a layer, not nine: the 25-unit patches and the
    // saturation's 60-unit ones need fewer octaves than the 90-unit tone
    // (0.27 ms became the PC's cost in Desert Homestead's crane view, a
    // field of sand, with three octaves everywhere).
    let fine = world / 25.0 + seed.yx;
    let tone = clamp((macro_noise(world / 90.0 + seed) * 0.65 + value_noise(fine) * 0.35 - 0.5)
        * 2.2, -1.0, 1.0);
    let wide = world / 60.0 + seed + 5.3;
    let hue = clamp((value_noise(wide) * 0.67 + value_noise(wide * 2.03 + 17.1) * 0.33 - 0.5)
        * 2.2, -1.0, 1.0);
    return vec3<f32>(1.0 + amount * 0.8 * tone, 1.0 + amount * 0.6 * hue, 1.0 - amount * 0.3 * tone);
}

// One layer's textures at one projection.
struct Taps {
    albedo: vec3<f32>,
    // The normal map's direction in the texture's own frame (z up), scaled
    // by the layer's strength.
    normal: vec3<f32>,
    surface: vec4<f32>,
}

// Discrete 90-degree rotation (q in 0..3): preserves unit scale (1.0) and
// pixel-sharp texel alignment with zero stretching, warping, or trig cost.
fn turn_q(p: vec2<f32>, q: u32) -> vec2<f32> {
    if q == 1u {
        return vec2<f32>(p.y, -p.x);
    }
    if q == 2u {
        return vec2<f32>(-p.x, -p.y);
    }
    if q == 3u {
        return vec2<f32>(-p.y, p.x);
    }
    return p;
}

fn sample_hex_cell(
    index: u32,
    uv: vec2<f32>,
    ddx: vec2<f32>,
    ddy: vec2<f32>,
    cell: vec2<f32>,
    anti_tiling: f32,
    turned: bool,
) -> Taps {
    let layer = terrain.layers[index];
    let slice = i32(index);
    let seed = cell + vec2<f32>(f32(index) * 19.3, f32(index) * 7.1);
    let off = vec2<f32>(hash(seed + vec2<f32>(1.3, 7.1)), hash(seed + vec2<f32>(5.9, 2.7))) * anti_tiling;
    let q = select(0u, u32(floor(hash(seed + vec2<f32>(9.1, 3.7)) * 4.0)) & 3u,
        turned && anti_tiling >= 0.25);
    let inv_q = (4u - q) & 3u;
    let p_uv = turn_q(uv, q) + off;
    let p_ddx = turn_q(ddx, q);
    let p_ddy = turn_q(ddy, q);

    var out: Taps;
    out.albedo = textureSampleGrad(albedo_layers, layer_sampler, p_uv, slice, p_ddx, p_ddy).rgb;
    let packed = textureSampleGrad(normal_layers, layer_sampler, p_uv, slice, p_ddx, p_ddy).xyz * 2.0 - 1.0;
    let strength = layer.surface.z;
    // Un-rotate the tangent-space normal by the exact inverse 90-degree turn.
    let n_xy = turn_q(vec2<f32>(packed.x, packed.y * layer.surface.w), inv_q) * strength;
    out.normal = vec3<f32>(n_xy, max(packed.z, 0.001));
    out.surface = textureSampleGrad(surface_layers, layer_sampler, p_uv, slice, p_ddx, p_ddy);
    return out;
}

// Samples layer `index` at `uv`. Sampled with explicit derivatives (the
// rate `uv` changes across the screen), so it can be inside branches.
// With `anti_tiling`, each hexagon reads its own place of the maps, and
// `turned` also gives it its own quarter turn (seen from above only: a
// cliff's side keeps its texture upright, so strata stay level).
fn taps(
    index: u32, uv: vec2<f32>, ddx: vec2<f32>, ddy: vec2<f32>, anti_tiling: f32, turned: bool,
) -> Taps {
    let layer = terrain.layers[index];
    let slice = i32(index);
    if anti_tiling <= 0.0 {
        var out: Taps;
        out.albedo = textureSampleGrad(albedo_layers, layer_sampler, uv, slice, ddx, ddy).rgb;
        let packed = textureSampleGrad(normal_layers, layer_sampler, uv, slice, ddx, ddy).xyz * 2.0 - 1.0;
        let strength = layer.surface.z;
        out.normal = normalize(vec3<f32>(
            packed.x * strength, packed.y * layer.surface.w * strength, max(packed.z, 0.001)));
        out.surface = textureSampleGrad(surface_layers, layer_sampler, uv, slice, ddx, ddy);
        return out;
    }

    // Unit-scale Hex-Tiling (Mikkelsen): skew UV into an equilateral triangle
    // lattice so each broad, equal-sized hexagon gets its own random UV offset
    // and discrete 90-degree orientation at exact 1.0x scale (zero stretching,
    // zero contour-ring warping). Contrast-sharpened barycentric weights keep
    // hex cores crisp and skip negligible taps.
    // About one hexagon per copy of the textures, so no two copies side by
    // side are ever read from the same place (at 0.55 a hexagon held two).
    let p = uv * 1.1;
    let sp = vec2<f32>(p.x - p.y * 0.57735027, p.y * 1.15470054);
    let pi = floor(sp);
    let pf = fract(sp);
    var v1: vec2<f32>;
    var v2: vec2<f32>;
    var v3: vec2<f32>;
    var w: vec3<f32>;
    if pf.x + pf.y < 1.0 {
        v1 = pi;
        v2 = pi + vec2<f32>(1.0, 0.0);
        v3 = pi + vec2<f32>(0.0, 1.0);
        w = vec3<f32>(1.0 - pf.x - pf.y, pf.x, pf.y);
    } else {
        v1 = pi + vec2<f32>(1.0, 1.0);
        v2 = pi + vec2<f32>(0.0, 1.0);
        v3 = pi + vec2<f32>(1.0, 0.0);
        w = vec3<f32>(pf.x + pf.y - 1.0, 1.0 - pf.x, 1.0 - pf.y);
    }
    // Sharpen weights (pow 7) so hex interiors stay pure single-tap crisp while
    // edges blend cleanly without ghosting or seams.
    let w2 = w * w;
    let w4 = w2 * w2;
    let ws = w4 * w2 * w;
    let inv_sum = 1.0 / max(ws.x + ws.y + ws.z, 1e-6);
    let nw = ws * inv_sum;

    var albedo = vec3<f32>(0.0);
    var normal = vec3<f32>(0.0);
    var surface = vec4<f32>(0.0);
    if nw.x > 0.005 {
        let t1 = sample_hex_cell(index, uv, ddx, ddy, v1, anti_tiling, turned);
        albedo += t1.albedo * nw.x;
        normal += t1.normal * nw.x;
        surface += t1.surface * nw.x;
    }
    if nw.y > 0.005 {
        let t2 = sample_hex_cell(index, uv, ddx, ddy, v2, anti_tiling, turned);
        albedo += t2.albedo * nw.y;
        normal += t2.normal * nw.y;
        surface += t2.surface * nw.y;
    }
    if nw.z > 0.005 {
        let t3 = sample_hex_cell(index, uv, ddx, ddy, v3, anti_tiling, turned);
        albedo += t3.albedo * nw.z;
        normal += t3.normal * nw.z;
        surface += t3.surface * nw.z;
    }
    var out: Taps;
    out.albedo = albedo;
    out.normal = normalize(normal);
    out.surface = surface;
    return out;
}

// How far from the camera parallax occlusion mapping fades out (from x
// to y units), and its fewest and most steps (looking straight down, and
// along the ground).
const PARALLAX_FADE: vec2<f32> = vec2<f32>(20.0, 40.0);
const PARALLAX_STEPS: vec2<f32> = vec2<f32>(8.0, 24.0);

// Layer `index`'s top projection `uv` at `world`, on ground facing `n`,
// moved to where the view ray, going in under the surface, first meets
// the layer's height map (parallax occlusion mapping): its light is high,
// its dark `variation.y` units down. `uv` as it is for a flat layer and
// past `PARALLAX_FADE`. The layer is tiled every `tile` units, turned by
// `angle`, and `ddx`, `ddy` are how `uv` changes across the screen.
fn parallax_uv(
    index: u32, uv: vec2<f32>, ddx: vec2<f32>, ddy: vec2<f32>, world: vec3<f32>, n: vec3<f32>,
    angle: f32, tile: f32,
) -> vec2<f32> {
    // PHONE INSTEAD: return uv;
    let to_camera = frame.camera_position.xyz - world;
    let distance = length(to_camera);
    let reach = terrain.layers[index].variation.y
        * (1.0 - smoothstep(PARALLAX_FADE.x, PARALLAX_FADE.y, distance));
    if reach <= 0.001 {
        return uv;
    }
    let v = to_camera / max(distance, 1e-4);
    let facing = dot(v, n);
    if facing <= 0.0 {
        return uv;
    }
    // How far across the texture the ray goes while it goes all the way
    // down, held back at grazing angles, where it would cross many tiles.
    let across = v - n * facing;
    let drift = turn(-across.xz, angle) / tile * (reach / max(facing, 0.25));
    let steps = mix(PARALLAX_STEPS.y, PARALLAX_STEPS.x, facing);
    let step = 1.0 / steps;
    let slice = i32(index);
    // Depths from 0 at the surface to 1 at the map's darkest.
    var ray = 0.0;
    var below = 1.0 - textureSampleGrad(surface_layers, layer_sampler, uv, slice, ddx, ddy).a;
    var last_ray = 0.0;
    var last_below = below;
    for (var i = 0u; i < u32(PARALLAX_STEPS.y) && ray < below; i++) {
        last_ray = ray;
        last_below = below;
        ray += step;
        below = 1.0 - textureSampleGrad(surface_layers, layer_sampler, uv + drift * ray, slice,
            ddx, ddy).a;
    }
    // Between the last step above the map and the first under it, where
    // the two lines cross.
    let after = below - ray;
    let before = last_below - last_ray;
    let t = select(1.0, before / (before - after), before - after > 1e-5);
    return uv + drift * clamp(mix(last_ray, ray, t), 0.0, 1.0);
    // PHONE END
}

// A painted part's own texture coordinates at a pixel, and how they
// change across the screen.
struct MeshUv {
    uv: vec2<f32>,
    ddx: vec2<f32>,
    ddy: vec2<f32>,
}

struct LayerSample {
    albedo: vec3<f32>,
    // The shading normal in world space.
    normal: vec3<f32>,
    surface: vec4<f32>,
}

// Set to draw every layer triplanar, planar ones too: a terrain's look
// blended up what stands in it (terrain_blend.wgsl), whose sides a layer
// seen only from above would streak.
var<private> terrain_triplanar: bool = false;

// Layer `index` at `world`, on ground facing `n`. `dpx` and `dpy` are how
// `world` changes across the screen.
fn sample_layer(
    index: u32, world: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>, n: vec3<f32>, mixing: f32,
    mesh: MeshUv,
) -> LayerSample {
    let layer = terrain.layers[index];
    let tile = max(layer.tint_tile.w, 0.01);
    let angle = layer.options.x;
    // The layer's whole anti-tiling everywhere, a little more where
    // `mixing` is high (patches, and far off). Until 2026-12-23 it was
    // scaled by `mixing` alone, so across most of a field each hexagon
    // moved its copy by a few percent at most and a photographed ground's
    // repeats lined up in stripes (Paul's default grass from above).
    let anti = clamp(layer.options.z * (0.8 + 0.4 * mixing), 0.0, 1.0);
    var out: LayerSample;
    if layer.variation.z > 0.5 {
        // The mesh's own texture coordinates, as its material drew it: the
        // normal map tips a frame worked out from how the position and the
        // coordinates change across the screen (no tangents are kept).
        let taken = taps(index, mesh.uv, mesh.ddx, mesh.ddy, 0.0, false);
        let dp1_perp = cross(n, dpx);
        let dp2_perp = cross(dpy, n);
        let t = dp2_perp * mesh.ddx.x + dp1_perp * mesh.ddy.x;
        // The texture's V runs down: its up is toward smaller V.
        let b = -(dp2_perp * mesh.ddx.y + dp1_perp * mesh.ddy.y);
        let scale = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-20));
        out.albedo = taken.albedo;
        out.normal = normalize(t * scale * taken.normal.x + b * scale * taken.normal.y
            + n * taken.normal.z);
        out.surface = taken.surface;
        return out;
    }
    // From above: U along the turned X, the texture's up along the turned -Z.
    let along = vec3<f32>(cos(angle), 0.0, sin(angle));
    let up = vec3<f32>(sin(angle), 0.0, -cos(angle));
    let top_ddx = turn(dpx.xz, angle) / tile;
    let top_ddy = turn(dpy.xz, angle) / tile;
    let planar = layer.options.y < 0.5 && !terrain_triplanar;
    // Planar: from above only. Triplanar: from above and from each side,
    // by how much the ground faces each; a projection facing less than 1%
    // of the way isn't read at all, so flat ground pays for the top alone
    // and a cliff for its sides.
    var blend = vec3<f32>(0.0, 1.0, 0.0);
    if !planar {
        blend = pow(abs(n), vec3<f32>(4.0));
        blend = blend / max(blend.x + blend.y + blend.z, 0.0001);
        blend = select(blend, vec3<f32>(0.0), blend < vec3<f32>(0.01));
        blend = blend / max(blend.x + blend.y + blend.z, 0.0001);
    }
    // Every projection hides its repeats: each hexagon reads its own place
    // of the maps, and from above also takes its own quarter turn (the
    // sides stay upright, so cliff strata stay level). Until 2026-12-25
    // the sides read the maps as they are, so a steep slope's rock showed
    // the same stones in a grid up and along it (Paul, a road cut's walls).
    // One loop over the three, so the shader holds one copy of `taps`.
    var albedo = vec3<f32>(0.0);
    var surface = vec4<f32>(0.0);
    var tipped = vec3<f32>(0.0);
    var top_normal = vec3<f32>(0.0, 0.0, 1.0);
    for (var p = 0u; p < 3u; p++) {
        let w = blend[p];
        if w <= 0.0 {
            continue;
        }
        var uv: vec2<f32>;
        var ddx: vec2<f32>;
        var ddy: vec2<f32>;
        var axis_u: vec3<f32>;
        if p == 0u {
            uv = vec2<f32>(world.z, -world.y) / tile;
            ddx = vec2<f32>(dpx.z, -dpx.y) / tile;
            ddy = vec2<f32>(dpy.z, -dpy.y) / tile;
            axis_u = vec3<f32>(0.0, 0.0, 1.0);
        } else if p == 1u {
            uv = parallax_uv(index, turn(world.xz, angle) / tile, top_ddx, top_ddy, world, n,
                angle, tile);
            ddx = top_ddx;
            ddy = top_ddy;
            axis_u = along;
        } else {
            uv = vec2<f32>(world.x, -world.y) / tile;
            ddx = vec2<f32>(dpx.x, -dpx.y) / tile;
            ddy = vec2<f32>(dpy.x, -dpy.y) / tile;
            axis_u = vec3<f32>(1.0, 0.0, 0.0);
        }
        let axis_v = select(vec3<f32>(0.0, 1.0, 0.0), up, p == 1u);
        let t = taps(index, uv, ddx, ddy, anti, p == 1u);
        albedo += t.albedo * w;
        surface += t.surface * w;
        // Each projection tips the normal within its own plane (a "UDN" blend).
        tipped += (n + axis_u * t.normal.x + axis_v * t.normal.y) * w;
        if p == 1u {
            top_normal = t.normal;
        }
    }
    out.albedo = albedo;
    out.surface = surface;
    if planar {
        // The normal map tips the surface's own frame.
        let t = normalize(along - n * dot(n, along));
        let b = cross(n, t);
        out.normal = normalize(t * top_normal.x + b * top_normal.y + n * top_normal.z);
    } else {
        out.normal = normalize(tipped);
    }
    return out;
}

// `sample` with wind ripples (`layer_rippled`) on ground facing `n`: its
// normal tipped by their slope, its height map lifted on their crests (so
// where layers meet, a stone still shows in a trough before on a crest),
// and roughened where distance hides them.
fn rippled_sample(sample: LayerSample, rippled: Rippled, n: vec3<f32>) -> LayerSample {
    var out = sample;
    // Their slope as a surface gradient, along the ground.
    let slope = vec3<f32>(rippled.slope.x, 0.0, rippled.slope.y);
    out.normal = normalize(sample.normal - (slope - n * dot(n, slope)));
    out.albedo = sample.albedo * (1.0 + RIPPLE_TINT * rippled.height);
    out.surface.a = clamp(sample.surface.a + rippled.height * 0.35, 0.0, 1.0);
    out.surface.r = sample.surface.r + rippled.roughen;
    return out;
}

// Blue low, through green and yellow, to white high.
// The most of a grassy layer's colour the time of year's dryness
// (`frame.season.z`) takes toward straw, and spring's freshness (w) toward
// its light green; and straw's brightness against the grass's own.
const GROUND_SEASON: vec3<f32> = vec3<f32>(0.85, 0.3, 1.25);

// The ground's colour `color` at `place` at this time of year: only where
// it's green (grass, moss) does it change, so soil, sand, rock and roads
// keep theirs. It dries toward straw in autumn and winter, in drifts about
// 18 units across (some ahead, some still green), as the grass on it does
// (grass.wgsl's `seasoned_grass`), and comes in lighter in spring. All 0
// changes nothing.
fn seasoned_ground(color: vec3<f32>, place: vec2<f32>) -> vec3<f32> {
    let season = frame.season;
    if season.z <= 0.0 && season.w <= 0.0 {
        return color;
    }
    // How green: 0 where green is no stronger than red or blue, 1 where
    // it's a sixth stronger or more (a grass or moss texture's texels mostly
    // are; at a quarter, Overgrown Street's Lawn and Moss changed little).
    let green = saturate((color.g - max(color.r, color.b)) / max(color.g, 1e-4) * 6.0);
    let drifts = value_noise(place / 18.0) * 0.7 + value_noise(place / 5.0 + 31.7) * 0.3;
    let dry = saturate(season.z * (0.55 + 0.8 * drifts)) * GROUND_SEASON.x * green;
    let spring = mix(color, season_colour(SEASON_FRESH, color, SEASON_BRIGHTNESS.z),
        GROUND_SEASON.y * season.w * green);
    return mix(spring, season_colour(SEASON_STRAW, color, GROUND_SEASON.z), dry);
}

// The ground's colour `color` under the terrain's grass, `cover` (how much
// of each layer grows here) and `distance` from the camera: x the colour,
// y how much of the grass's it took. Grass is drawn only round the camera
// and thins out farther off (grass_place.wgsl), and its blades are darker
// and greener than most ground under them, so where it ended the ground
// went a step lighter, a dark patch with a hard edge that moved with the
// camera seen from up high (Overgrown Street, Paul 2026-12-24). So the
// ground takes on the grass's colour as the grass thins out, and past
// where it ends all of it: a field reads as grass at every distance. Near
// the camera it takes only a little, where the blades hide it anyway,
// unless the grass is mown to a lawn (`lawn`, 0 to 1): there the ground
// is the lawn, its green at every distance (`lawn_blades` draws its blades
// into it), right up to where the lawn ends, past which an uneven strip of
// bare soil and old cuttings shows (`place` is the world X and Z).
fn under_grass(color: vec3<f32>, cover: vec4<f32>, distance: f32, lawn: f32,
    place: vec2<f32>) -> vec4<f32> {
    var tint = vec3<f32>(0.0);
    var share = 0.0;
    // Where the lawn's edge is, between what grows fully and none.
    let ragged = 0.6 * value_noise(place / 0.9) + 0.4 * value_noise(place / 0.23 + 3.7);
    let edge_from = GRASS_LAWN_EDGE.x + GRASS_LAWN_EDGE.y * ragged;
    var kept = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let layer = terrain.grass[i];
        // A slot no layer fills (or the lawn's own) hides nothing.
        if layer.reach.w <= 0.0 {
            continue;
        }
        let far = smoothstep(layer.reach.x, layer.reach.y, distance);
        let hides = layer.reach.w * (1.0 - exp(-layer.color.w * cover[i]));
        let field = hides * mix(layer.reach.z, 1.0, far);
        let lawned = smoothstep(edge_from, edge_from + GRASS_LAWN_EDGE.z, cover[i]);
        kept = max(kept, lawned);
        let s = mix(field, lawned, lawn);
        tint += mix(layer.color.rgb, terrain.grass[3].color.rgb, lawn) * s;
        share += s;
    }
    if share > 1.0 {
        tint /= share;
        share = 1.0;
    }
    // Past a lawn's edge its own ground shows as bare soil and old
    // cuttings, whatever its layer is (and not where the grass only stops
    // being a lawn).
    let grey = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    let soil = grey * GRASS_LAWN_SOIL * (0.8 + 0.4 * value_noise(place / 0.15));
    let own = mix(color, soil, lawn * (1.0 - kept) * 0.75);
    return vec4<f32>(own * (1.0 - share) + tint, share);
}
// A lawn's edge: where it starts (the share that grows, x, and up to y
// more, raggedly) and how far it takes to be full (z). Below 0 it reaches
// right up to where none grows: in places there's no strip of soil at all.
const GRASS_LAWN_EDGE: vec3<f32> = vec3<f32>(-0.2, 0.5, 0.12);
// The colour bare soil with old cuttings past a lawn's edge takes, as a
// share of its ground's brightness.
const GRASS_LAWN_SOIL: vec3<f32> = vec3<f32>(1.05, 0.86, 0.62);

// A lawn's blades in its ground, near the camera: what shows from above
// and farther than its drawn blades reach is the ground. Short blades in
// every direction, each lighter toward its tip, over the dark between
// them; rounded across (their tilt, for the normal); faded to their
// average where they're finer than a pixel, so they never shimmer. A
// coarser speckle carries on a little farther, and soft patches a metre
// or two across a little lighter or darker, and mowing stripes, at every
// distance. `footprint` is how much ground a pixel spans, `view` the way
// from the camera to here.
struct LawnGround {
    shade: f32,
    tilt: vec2<f32>,
}
const LAWN_CELL: f32 = 0.05;
const LAWN_BLADES: u32 = 3u;
const LAWN_WIDTH: f32 = 0.012;
// The dark between blades, a blade's foot and its tip, and the average
// of them all over a lawn (worked out by sampling).
const LAWN_SHADES: vec4<f32> = vec4<f32>(0.45, 0.75, 1.3, 0.75);
const LAWN_PATCHES: f32 = 0.1;
const LAWN_STRIPES: f32 = 0.12;

fn lawn_pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn lawn_hash(cell: vec2<i32>, k: u32) -> vec4<f32> {
    var w = lawn_pcg(bitcast<u32>(cell.x) ^ lawn_pcg(bitcast<u32>(cell.y) ^ lawn_pcg(k + 911u)));
    var out = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        w = lawn_pcg(w);
        out[i] = f32(w >> 8u) / 16777216.0;
    }
    return out;
}

// Smooth value noise from 0 to 1, one bump per unit, that keeps its
// detail far from the world's middle (`value_noise`'s sine hash doesn't).
fn lawn_noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = lawn_hash(i, 40u).x;
    let b = lawn_hash(i + vec2<i32>(1, 0), 40u).x;
    let c = lawn_hash(i + vec2<i32>(0, 1), 40u).x;
    let d = lawn_hash(i + vec2<i32>(1, 1), 40u).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn lawn_blades(place: vec2<f32>, footprint: f32, view: vec2<f32>) -> LawnGround {
    var out: LawnGround;
    out.shade = 1.0;
    out.tilt = vec2<f32>(0.0);
    let fine = 1.0 - smoothstep(0.35 * LAWN_WIDTH, 1.1 * LAWN_WIDTH, footprint);
    if fine > 0.0 {
        let base = vec2<i32>(floor(place / LAWN_CELL));
        let aa = max(footprint, 1e-5);
        var value = LAWN_SHADES.x;
        var tilt = vec2<f32>(0.0);
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                let cell = base + vec2<i32>(dx, dy);
                for (var k = 0u; k < LAWN_BLADES; k++) {
                    let h = lawn_hash(cell, k);
                    let g = lawn_hash(cell, k + 16u);
                    let root = (vec2<f32>(cell) + h.xy) * LAWN_CELL;
                    let angle = h.z * 6.2831853;
                    let along = vec2<f32>(cos(angle), sin(angle));
                    let long = LAWN_CELL * (1.4 + 1.2 * h.w);
                    let rel = place - root;
                    let t = clamp(dot(rel, along) / long, 0.0, 1.0);
                    let across = rel - along * t * long;
                    let half = LAWN_WIDTH * (0.75 + 0.5 * g.x) * 0.5 * (1.0 - 0.6 * t);
                    let d = length(across);
                    let on = 1.0 - smoothstep(half - 0.5 * aa, half + 0.5 * aa, d);
                    if on > 0.0 {
                        let shade = mix(LAWN_SHADES.y, LAWN_SHADES.z, t) * (0.85 + 0.3 * g.y);
                        value = mix(value, shade, on);
                        let side = dot(rel, vec2<f32>(-along.y, along.x)) / max(half, 1e-5);
                        tilt = mix(tilt, vec2<f32>(-along.y, along.x) * clamp(side, -1.0, 1.0),
                            on);
                    }
                }
            }
        }
        out.shade = mix(1.0, value / LAWN_SHADES.w, fine);
        out.tilt = tilt * 0.45 * fine;
    }
    // Coarser speckles, the blades' tufting and the shade between, which
    // carry on farther.
    let speck = 1.0 - smoothstep(0.04, 0.12, footprint);
    if speck > 0.0 {
        out.shade *= 1.0 + 0.3 * speck * (lawn_noise(place / 0.06) - 0.5);
    }
    let tufting = 1.0 - smoothstep(0.12, 0.4, footprint);
    if tufting > 0.0 {
        out.shade *= 1.0 + 0.24 * tufting * (lawn_noise(place / 0.17 + 7.3) - 0.5);
    }
    // Soft patches a metre or two across.
    let drift = 0.6 * value_noise(place / 4.5 + 11.3) + 0.4 * value_noise(place / 1.8 + 5.1);
    out.shade *= 1.0 + LAWN_PATCHES * 2.0 * (drift - 0.5);
    // Mowing stripes: a pass whose blades lean away from the camera shows
    // their lit sides and is lighter, one leaning toward it darker.
    if terrain.grass[3].reach.x > 0.5 {
        let way = terrain.grass[3].reach.y;
        let runs = vec2<f32>(cos(way), sin(way));
        let across = dot(place, vec2<f32>(-runs.y, runs.x)) / GRASS_STRIPE_WIDTH;
        let way_back = clamp(sin(3.1415927 * across) * 6.0, -1.0, 1.0);
        let seen = dot(runs, view / max(length(view), 1e-4));
        out.shade *= 1.0 + LAWN_STRIPES * way_back * seen;
    }
    return out;
}
// A mower's pass's width. Must match grass_field.wgsl's.
const GRASS_STRIPE_WIDTH: f32 = 2.4;

fn height_ramp(t: f32) -> vec3<f32> {
    let low = mix(vec3<f32>(0.05, 0.15, 0.6), vec3<f32>(0.15, 0.6, 0.25), smoothstep(0.0, 0.35, t));
    let mid = mix(low, vec3<f32>(0.85, 0.75, 0.25), smoothstep(0.35, 0.7, t));
    return mix(mid, vec3<f32>(0.97, 0.97, 0.97), smoothstep(0.7, 1.0, t));
}

// The terrain's layers blended by `weights` (`count` of them, at least
// one) at `placed` (where they're placed), on ground facing `n_placed` in
// the layers' space; `place` is the world X and Z, for the patches that
// vary them. Its normal is in the layers' space, unnormalised (zero where
// nothing blended a normal), for the caller to turn into the world's.
struct GroundLook {
    base_color: vec3<f32>,
    normal: vec3<f32>,
    roughness: f32,
    metalness: f32,
    occlusion: f32,
    height: f32,
    // A painted part's Weathering and grime, blended as the layers are.
    aging: vec4<f32>,
    grime: f32,
}

fn blended_layers(
    weights: array<f32, 8>, placed: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>,
    n_placed: vec3<f32>, place: vec2<f32>, mixing: f32, mesh: MeshUv,
) -> GroundLook {
    let count = u32(terrain.info.x);
    // Indexed by a number only known as it runs, so held in a variable.
    var w = weights;
    var samples: array<LayerSample, 8>;
    var shares = array<f32, 8>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    var sharpness = 0.0;
    for (var i = 0u; i < count; i++) {
        if w[i] > 0.003 {
            samples[i] = sample_layer(i, placed, dpx, dpy, n_placed, mixing, mesh);
            if terrain.layers[i].ripples.x > 0.0 && terrain.layers[i].variation.z < 0.5 {
                samples[i] = rippled_sample(samples[i],
                    layer_rippled(i, placed, dpx, dpy, n_placed), n_placed);
            }
            // Where layers meet, the one standing higher (by its height
            // map) shows through: stones poking out of sand.
            let height_blend = terrain.layers[i].options.w;
            shares[i] = w[i] * exp2(height_blend * 8.0 * (samples[i].surface.a - 0.5));
            sharpness = max(sharpness, height_blend);
        }
    }
    var total = 0.0;
    for (var i = 0u; i < count; i++) {
        shares[i] = pow(shares[i], 1.0 + 3.0 * sharpness);
        total += shares[i];
    }
    if total <= 0.0 {
        samples[0] = sample_layer(0u, placed, dpx, dpy, n_placed, mixing, mesh);
        shares[0] = 1.0;
        total = 1.0;
    }
    var base_color = vec3<f32>(0.0);
    var blended_normal = vec3<f32>(0.0);
    var roughness = 0.0;
    var metalness = 0.0;
    var occlusion = 0.0;
    var height = 0.0;
    var aging = vec4<f32>(0.0);
    var grime = 0.0;
    for (var i = 0u; i < count; i++) {
        let share = shares[i] / total;
        if share <= 0.0 {
            continue;
        }
        let layer = terrain.layers[i];
        let s = samples[i];
        let drift = macro_drift(place, i, layer.variation.x);
        let tinted = s.albedo * layer.tint_tile.rgb * drift.x;
        let grey = dot(tinted, vec3<f32>(0.2126, 0.7152, 0.0722));
        base_color += share * max(mix(vec3<f32>(grey), tinted, drift.y), vec3<f32>(0.0));
        blended_normal += share * s.normal;
        metalness += share * s.surface.g * layer.surface.x;
        roughness += share * s.surface.r * layer.surface.y * drift.z;
        occlusion += share * s.surface.b;
        height += share * s.surface.a;
        aging += share * layer.aging;
        grime += share * layer.variation.w;
    }
    var look: GroundLook;
    look.base_color = base_color;
    look.normal = blended_normal;
    look.roughness = roughness;
    look.metalness = metalness;
    look.occlusion = occlusion;
    look.height = height;
    look.aging = aging;
    look.grime = grime;
    return look;
}

// Units of height `shore_field`'s red is squeezed by. Must match
// `SHORE_SCALE` in renderer/terrain_shore.rs.
const SHORE_SCALE: f32 = 4.0;
// A wet shore (`TerrainLayer.ShoreWetness`, W units): from W above the
// water down to `SHORE_SOAKED.x` of it the ground darkens as it soaks, as
// rain soaks it (lighting.wgsl's WET_DARKENING); below `SHORE_SOAKED.y` of
// it water stands between its grains and it goes glossy (wet mud, wet
// sand). The edges are uneven: the height is moved by up to
// `SHORE_RAGGED` of W by noise a few units across and finer, and by
// `SHORE_HOLLOWS` of W where the layer's height map is low (its hollows
// stay wet longer, its bumps dry first). Under water it takes its colour
// under water over `SHORE_DEPTH` units. Past `SHORE_FAR` of the field's
// reach across the ground it dries out to nothing at the reach.
// Soaked by 0.8 of W and gathered from half of it, so the wet strip along
// the water has a clear top edge and is clearly darker than the ground
// above it: from 0.4 and 0.22, a lake's wet bank faded into its dry mud
// and didn't read from across the water (2026-12-30).
const SHORE_SOAKED: vec2<f32> = vec2<f32>(0.8, 0.5);
// Below `SHORE_FILM` of W a film of water lies over the grains (see
// `terrain_shore`).
const SHORE_FILM: f32 = 0.12;
// How dark soaked ground is under water, against WET_DARKENING in air, and
// how deep under it it gets there (see `terrain_shore`).
const SHORE_SUBMERGED_DARKENING: f32 = 0.88;
const SHORE_SUBMERGED: f32 = 0.25;
// The caustics' cells (units across), how strong they are against the
// sun's light, how deep they reach before they've spread out, and how far
// off (units) they fade out (see `terrain_shore`).
const SHORE_CAUSTICS_CELL: f32 = 0.55;
const SHORE_CAUSTICS: f32 = 0.7;
const SHORE_CAUSTICS_DEEP: f32 = 4.0;
const SHORE_CAUSTICS_FAR: vec2<f32> = vec2<f32>(8.0, 32.0);
const SHORE_RAGGED: f32 = 0.55;
const SHORE_HOLLOWS: f32 = 0.5;
// On ground gentler than `SHORE_EVEN_SLOPE` (rise over run) the noise's
// share shrinks with the slope, down to `SHORE_EVEN_LEAST` on the level,
// so a beach's wet band follows its waterline (2026-12-25, the coast sheet).
const SHORE_EVEN_SLOPE: f32 = 0.35;
const SHORE_EVEN_LEAST: f32 = 0.35;
const SHORE_DEPTH: f32 = 1.2;
const SHORE_FAR: f32 = 0.6;
// The least band a layer with only a colour under water gets, so its edge
// at the waterline is soft.
const SHORE_LEAST: f32 = 0.08;
// The band, in units, that ground with no shore of its own takes from the
// terrain's wettest layer at most: enough to wet a bank's face down into
// the water, not to spread a mud's wide wet band over the grass above it.
const SHORE_FOLLOW: f32 = 0.15;
// How far under the water the wet gloss fades out, in units. Under the
// surface there's no film to catch the light (mud under water is as rough
// as it was): left glossy, it shone through the water with the sun's
// glints and the sky's reflection, edged as sharply as what it reflected.
const SHORE_GLOSS_DEPTH: f32 = 0.15;
// The swash (`shore_swash`): every `SURF_PERIOD` seconds a wave's water
// runs up the shore and draws back, in time with the water's surf line
// (`shore_surge_angle`). It runs up `SWASH_SHARE` of a shore's band, as
// far as its waves are big (the shore field's blue: none beside a calm
// pond, the whole of it from a terrain's default waves up), its front in
// tongues `SWASH_LOBES` of its run long; under it the sand is a sheet of
// water as smooth as `SWASH_ROUGHNESS`, its bumps `SWASH_LEVELS` hidden,
// and what it leaves drains into the sand over `SWASH_DRAIN` seconds.
const SWASH_SHARE: f32 = 0.35;
const SWASH_LOBES: f32 = 0.45;
const SWASH_ROUGHNESS: f32 = 0.16;
const SWASH_DRAIN: f32 = 2.5;
// How much of the sand's bumps the sheet hides, and how far under the
// water's level (units) it fades out.
const SWASH_LEVELS: f32 = 0.35;
const SWASH_UNDER: f32 = 0.12;
// How much darker the sand is under the sheet than wet: at noon a sheet
// that only mirrored the sky read as a flat grey film over the sand.
const SWASH_DARKENING: f32 = 0.9;
// On a shore with surf, how dark its soaked sand is (x, against
// WET_DARKENING) and where water stands on it or the swash has just left
// it (y, against WET_GATHERED_DARKENING), and from how far up its band
// (against SHORE_SOAKED.x) the damp fades out: darkened as a lake's bank
// is, the strip between the foam and the dry sand was a dark grey band
// with a hard top edge, where photos show wet sand only a little darker
// than dry (2026-12-31).
const SURF_WET: vec2<f32> = vec2<f32>(0.84, 0.86);
const SURF_SOAKED_FROM: f32 = 0.3;

// The swash's foam (`shore_swash`): a thin, broken line of bubbles rides
// its front up the sand, `SWASH_FOAM` of the run wide, and is left lying
// along the top of the run as it draws back, bursting over
// `SWASH_FOAM_LINGER` seconds; laced by noise `SWASH_FOAM_LACE` units
// across, gathered by a slower one.
const SWASH_FOAM: f32 = 0.06;
const SWASH_FOAM_LINGER: f32 = 1.4;
const SWASH_FOAM_LACE: f32 = 0.55;
// The foam's albedo.
const SWASH_FOAM_WHITE: f32 = 0.8;

// How much of the swash's water lies on ground `up` of the way up its run
// (0 at the water, 1 at its top) at `angle` in its coming and going
// (`shore_surge_angle`): x, the sheet under it, 1 while it's over the
// ground; y, the film it leaves, from 1 as it draws back past there to
// nothing as it drains; z, its foam's thin front line, and w, the
// bubbles trailing behind it. Sheet and film are 1 at the
// water and below: 2026-12-29's swash started above the waterline
// wherever its tongues fell short and left a dry strip along the water.
// Soft at its front, as the field's height is a texel a sample and a
// sharp front drew its steps.
fn shore_swash(up: f32, angle: f32) -> vec4<f32> {
    let come = 0.5 + 0.5 * sin(angle);
    let sheet = smoothstep(up - 0.1, up + 0.1, come);
    // When it last fell back past `up`, from the top of its run.
    let clamped = clamp(up, 0.0, 1.0);
    let back = 3.14159265 - asin(2.0 * clamped - 1.0);
    let since = fract((angle - back) / 6.2831853) * SURF_PERIOD;
    let film = exp(-since / SWASH_DRAIN) * (1.0 - smoothstep(0.95, 1.1, up));
    let at_water = 1.0 - smoothstep(0.0, 0.15, up);
    // Its foam: on its front while it runs up (and fading as it slows at
    // the top), then left at the top of its run as it draws back: a thin
    // line right at the front (z) and bubbles trailing behind it (w).
    let coming = smoothstep(-0.2, 0.5, cos(angle));
    let since_top = fract((angle - 1.5707963) / 6.2831853) * SURF_PERIOD;
    let lingering = exp(-since_top / SWASH_FOAM_LINGER);
    let front = (up - come) / SWASH_FOAM;
    let top = (up - 1.0) / SWASH_FOAM;
    let edge = max(exp(-9.0 * front * front) * coming, exp(-9.0 * top * top) * lingering);
    let trail = max(select(1.0, exp(-0.4 * front * front), front < 0.0) * smoothstep(-1.0, -0.2, -front) * coming,
        select(1.0, exp(-0.4 * top * top), top < 0.0) * smoothstep(-1.0, -0.2, -top) * lingering);
    let shown = smoothstep(0.05, 0.2, up);
    return vec4<f32>(max(sheet, at_water), max(max(film, sheet), at_water), edge * shown,
        trail * shown);
}

// `shore_field` at `uv`, blended between its four nearest texels here,
// with its red and alpha (the squeezed height's high and low bytes,
// renderer/terrain_shore.rs) put together into red. (The sampler's own
// blend of 8-bit texels gave the height in steps of 3 cm, a unit across a
// gentle beach, and edges read from it stepped from texel to texel.)
fn shore_sample(uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(shore_field, 0));
    let at = uv * vec2<f32>(size) - 0.5;
    let first = floor(at);
    let f = at - first;
    let last = size - 1;
    let a = clamp(vec2<i32>(first), vec2<i32>(0), last);
    let b = clamp(vec2<i32>(first) + 1, vec2<i32>(0), last);
    let t00 = textureLoad(shore_field, a, 0);
    let t10 = textureLoad(shore_field, vec2<i32>(b.x, a.y), 0);
    let t01 = textureLoad(shore_field, vec2<i32>(a.x, b.y), 0);
    let t11 = textureLoad(shore_field, b, 0);
    let mixed = mix(mix(t00, t10, f.x), mix(t01, t11, f.x), f.y);
    // Each texel's 16 bits are red * 255 * 256 + alpha * 255 of 65535; a
    // blend of them is the blend of each byte.
    let height = (mixed.r * 65280.0 + mixed.a * 255.0) / 65535.0;
    return vec4<f32>(height, mixed.g, mixed.b, 1.0);
}

struct ShoreLook {
    base_color: vec3<f32>,
    roughness: f32,
    normal: vec3<f32>,
}

// The ground at `world` (`n` its normal, `shading` its layers') as the
// terrain's water leaves it (`terrain.shore_*`), by its layers' `weights`
// and their bands. `height`: how high the layers' height maps stand here.
// Read from the samples and noise in the world, never the camera, so it
// stays put however it's seen.
fn terrain_shore(
    weights: array<f32, 8>, world: vec3<f32>, n: vec3<f32>, shading: vec3<f32>,
    base_color: vec3<f32>, roughness: f32, metalness: f32, height: f32,
) -> ShoreLook {
    var out = ShoreLook(base_color, roughness, shading);
    let count = u32(terrain.info.x);
    var w = weights;
    // The terrain's wettest layer: the ones with no shore of their own
    // (a band of 0 and no colour under water) take its colour under water
    // and its band up to `SHORE_FOLLOW`, as water soaks whatever ground
    // it's on. Left dry, a bank's steep
    // face or a patch of moss on it stood out pale against the wet mud
    // round it, edged as sharply as the layers meet.
    var wettest = vec4<f32>(0.0, 1.0, 1.0, 1.0);
    for (var i = 0u; i < count; i++) {
        let shore = terrain.layers[i].shore;
        let band = select(shore.x, max(shore.x, SHORE_LEAST),
            any(shore.yzw != vec3<f32>(1.0)));
        if band > wettest.x {
            wettest = vec4<f32>(band, shore.yzw);
        }
    }
    var width = 0.0;
    var under = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0u; i < count; i++) {
        let share = max(w[i], 0.0);
        let shore = terrain.layers[i].shore;
        let tinted = any(shore.yzw != vec3<f32>(1.0));
        let own = shore.x > 0.0 || tinted;
        let band = select(shore.x, max(shore.x, SHORE_LEAST), tinted);
        width += share * select(min(wettest.x, SHORE_FOLLOW), band, own);
        under += share * select(wettest.yzw, shore.yzw, own);
        total += share;
    }
    if total <= 0.0 {
        return out;
    }
    width /= total;
    under /= total;
    if width <= 0.0 {
        return out;
    }
    let uv = world.xz * terrain.shore_place.xy + terrain.shore_place.zw;
    let field = shore_sample(uv);
    let squeezed = clamp(2.0 * field.r - 1.0, -0.996, 0.996);
    let above = SHORE_SCALE * 0.5 * log((1.0 + squeezed) / (1.0 - squeezed));
    let away = field.g;
    let p = world.xz;
    // Its lattices turned off the rows of samples, and the slow one two
    // lattices turned apart, averaged: value noise's square lattice showed
    // through in the band's edge, which seen from the editor's height ran
    // in steps along the rows (2026-12-31).
    let turned = mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * p;
    let crossed = mat2x2<f32>(0.28, -0.96, 0.96, 0.28) * p;
    let slow = 0.5 + 1.4 * (0.5 * (value_noise(turned / 3.7 + vec2<f32>(17.0, 3.0))
        + value_noise(crossed / 3.7 + vec2<f32>(8.0, 29.0))) - 0.5);
    let ragged = 0.65 * slow + 0.35 * value_noise(crossed * 0.9 + vec2<f32>(5.0, 41.0)) - 0.5;
    // Moving the height by the noise moves the band's edge across the
    // ground by that over the slope: on a gentle beach far more than on a
    // bank, where it broke the band up into blotches like cloud shadows.
    let rise = length(n.xz) / max(n.y, 0.05);
    let even = clamp(rise / SHORE_EVEN_SLOPE, SHORE_EVEN_LEAST, 1.0);
    let level = above
        + width * (2.0 * SHORE_RAGGED * even * ragged + SHORE_HOLLOWS * (height - 0.5));
    let reached = 1.0 - smoothstep(SHORE_FAR, 1.0, away);
    // A shore with surf (the field's blue): its sand is wet only a little
    // darker than dry, and fades out up the beach (see `SURF_WET`).
    let beachy = smoothstep(0.0, 0.3, field.b) * reached;
    let soaked_from = mix(SHORE_SOAKED.x, SURF_SOAKED_FROM, beachy);
    let damp = (1.0 - smoothstep(soaked_from * width, width, level)) * reached;
    let wet = (1.0 - smoothstep(0.0, SHORE_SOAKED.y * width, level)) * reached;
    let filmed = (1.0 - smoothstep(0.0, SHORE_FILM * width, level)) * reached;
    if damp <= 0.0 {
        return out;
    }
    // Soaked as rain soaks it: porous ground darkens and deepens in colour.
    let porous = (1.0 - metalness) * mix(WET_SEALED, 1.0, smoothstep(0.25, 0.7, roughness));
    let soaked = damp * porous;
    // Water standing over the grains (the waterline's band, where a wave
    // has just drawn back) darkens it again, but not under the water: sand
    // under it is as dark as soaked sand, and darkened twice there it read
    // as dark as the deep a metre out (2026-12-29).
    let aired = 1.0 - smoothstep(0.0, SHORE_GLOSS_DEPTH, -above);
    // The swash, as big as the waves of the water here (the field's blue).
    // (Its front in tongues: on a gentle beach a hundredth of a unit of
    // the field's height is a unit across, and a plain front drew the
    // texels' steps.)
    let surf = field.b * reached;
    var swash = vec4<f32>(0.0);
    var foam = 0.0;
    if surf > 0.0 {
        let lobes = 0.7 * value_noise(p / 2.3 + vec2<f32>(3.0, 11.0))
            + 0.3 * value_noise(p * 1.1 + vec2<f32>(23.0, 7.0)) - 0.5;
        let run = SWASH_SHARE * width * (0.5 + 0.5 * surf) * (1.0 + 2.0 * SWASH_LOBES * lobes);
        swash = shore_swash(above / max(run, 1e-3), shore_surge_angle(p, frame.clock.x))
            * surf;
        // The sheet only over the sand, never under the water's surface:
        // there the water's own edge, faded in over its first units, shows
        // the sand under it, and that strip mirrored as a sheet read as a
        // grey ribbon along the shore, edged where each chunk's water
        // starts. The film the swash leaves fades out under it as the
        // still film does.
        swash.x *= smoothstep(-SWASH_UNDER, 0.0, above);
        swash.y *= aired;
        // The foam laced: thin threads round holes, gathered in places and
        // thin in others, never a solid band (the water's surf was soft
        // white bars with gaps, 2026-12-30).
        // (A pixel, roughly, from how far off it is.)
        let pixel = 0.0012 * distance(frame.camera_position.xyz, world);
        let threads = foam_lace(p / SWASH_FOAM_LACE + vec2<f32>(9.0, 2.0), pixel / SWASH_FOAM_LACE, 0.12);
        let fine = foam_lace(p / (0.35 * SWASH_FOAM_LACE) + vec2<f32>(1.0, 31.0),
            pixel / (0.35 * SWASH_FOAM_LACE), 0.12);
        let gathered = smoothstep(0.25, 0.75, value_noise(p / 4.1 + vec2<f32>(13.0, 5.0)));
        let lace = clamp(0.8 * threads + 0.45 * fine, 0.0, 1.0)
            * smoothstep(0.2, 0.6, gathered + 0.25 * fine);
        foam = clamp(swash.z * (0.55 + 0.45 * gathered) * (0.7 + 0.3 * fine) + swash.w * lace * 0.7,
            0.0, 1.0) * smoothstep(-0.02, 0.02, above);
    }
    // Under the water, the water round the grains takes the place of the
    // damp's film of it, and the sand is lit through the water as its own
    // colour: darkened as damp sand in air is, a beach's first metres under
    // clear water were grey where photos show pale sand (2026-12-31). It
    // eases to `SHORE_SUBMERGED_DARKENING` over its first `SHORE_SUBMERGED`
    // units down.
    let submerged = smoothstep(0.0, SHORE_SUBMERGED, -above) * reached;
    let soaked_darkening = mix(mix(WET_DARKENING, SURF_WET.x, beachy), SHORE_SUBMERGED_DARKENING,
        submerged);
    let gathered_darkening = mix(WET_GATHERED_DARKENING, SURF_WET.y, beachy);
    let darker = base_color * mix(1.0, soaked_darkening, soaked)
        * mix(1.0, gathered_darkening, max(wet * aired, swash.y) * porous)
        * mix(1.0, SWASH_DARKENING, swash.x * porous);
    let grey = dot(darker, vec3<f32>(0.2126, 0.7152, 0.0722));
    out.base_color = max(mix(vec3<f32>(grey), darker, 1.0 + WET_SATURATION * soaked), vec3<f32>(0.0));
    // Under water, its own colour there, more of it deeper.
    let sunk = smoothstep(0.0, SHORE_DEPTH, -above) * reached;
    out.base_color *= mix(vec3<f32>(1.0), under, sunk);
    // Under waves, the sunlight the waves gather into bright ripples on the
    // bed (caustics): two fine, soft webs drifting apart and wobbling as
    // the waves pass, brightest a hand's width down and fading out deeper
    // as the light they gather spreads, and with distance, about as bright
    // on average as without them. Only in the sun's own light
    // (`shore_caustics`, lighting.wgsl), so they're gone in shade and
    // under cloud. Only under water with waves (the field's blue): a calm
    // lake's or pond's bed is as it was. At 1.1 units and over all the
    // light they read as cracked tiles at eye height (2026-12-31).
    let wavy = smoothstep(0.0, 0.3, field.b) * reached;
    if wavy > 0.0 && above < 0.0 {
        let deep = -above;
        let off = distance(frame.camera_position.xyz, world);
        let shown = smoothstep(0.02, 0.25, deep) * (1.0 - smoothstep(0.3, SHORE_CAUSTICS_DEEP, deep))
            * (1.0 - smoothstep(SHORE_CAUSTICS_FAR.x, SHORE_CAUSTICS_FAR.y, off)) * wavy;
        if shown > 0.0 {
            let t = frame.clock.x;
            // Softer by a share of a cell as well as by the pixel.
            let seen = 0.0012 * off / SHORE_CAUSTICS_CELL + 0.06;
            let wobble = 0.18 * vec2<f32>(sin(1.7 * t + 2.1 * p.y), cos(1.3 * t + 1.9 * p.x));
            let q = (p + wobble) / SHORE_CAUSTICS_CELL;
            let a = foam_lace(q + vec2<f32>(0.37, 0.21) * t, seen, 0.07);
            let b = foam_lace(q / 0.73 - vec2<f32>(0.29, 0.41) * t + vec2<f32>(4.0, 9.0),
                seen / 0.73, 0.07);
            shore_caustics = shown * SHORE_CAUSTICS * (0.5 * (a + b) + 0.4 * a * b - 0.2);
        }
    }
    // A film over the wet grains at the water, a little smoother, and no
    // more: water standing between them, as a smooth, levelled surface,
    // mirrored the sky in blue patches and streaks along banks, glared in
    // the sun and speckled bumpy mud (2026-12-25, three terrain engine
    // checks). Pools are only ever placed water. Only above the water:
    // under it the mud keeps its own roughness. Only in the wet band, not
    // the damp one above it: damp soil is darker but still matte, and a
    // film over the whole band mirrored the sky at standing height, so a
    // wider wet bank read paler instead of darker (2026-12-30).
    out.roughness = mix(roughness, ground_film(roughness, 0.0), max(filmed * aired, swash.y));
    // Under the swash's sheet the sand is a level sheet of water: smooth,
    // and most of its bumps hidden.
    out.roughness = mix(out.roughness, min(out.roughness, SWASH_ROUGHNESS), swash.x);
    out.normal = normalize(mix(out.normal, n, SWASH_LEVELS * swash.x));
    // Its foam over all of that: white and matte, bubbles over the grains.
    out.base_color = mix(out.base_color, vec3<f32>(SWASH_FOAM_WHITE), foam);
    out.roughness = mix(out.roughness, 0.6, foam);
    out.normal = normalize(mix(out.normal, n, foam));
    shore_soaked = soaked;
    return out;
}

@fragment
fn fs_terrain(in: TerrainOut) -> @location(0) vec4<f32> {
    // Everything that needs the neighbouring pixels comes first, before
    // anything branches, as WGSL requires.
    let low = textureSample(splat_low, splat_sampler, in.uv);
    let high = textureSample(splat_high, splat_sampler, in.uv);
    var grassy = textureSample(grass_cover, splat_sampler,
        in.world_position.xz * terrain.grass_place.xy + terrain.grass_place.zw);
    var lawn = 0.0;
    if terrain.grass[3].color.w == GRASS_LAWN_CHANNEL {
        lawn = grassy.w;
        grassy.w = 0.0;
    }
    // Below 100% render scale, the layers' mips are the output's pixels'
    // (`mip_bias` in shader.wgsl): the rate across the screen shrinks by
    // the bias.
    let texel_scale = exp2(frame.noise.z);
    // Where the layers are placed: the world for a terrain, the mesh's own
    // space for a painted part (`place.x`).
    let placed = select(in.world_position, in.local_position, terrain.place.x > 0.5);
    let dpx = dpdx(placed) * texel_scale;
    let dpy = dpdy(placed) * texel_scale;
    var mesh: MeshUv;
    mesh.uv = in.mesh_uv;
    mesh.ddx = dpdx(in.mesh_uv) * texel_scale;
    mesh.ddy = dpdy(in.mesh_uv) * texel_scale;
    let grid = (in.world_position.xz - terrain.grid.xy) / max(terrain.grid.zw, vec2<f32>(0.001));
    let grid_width = fwidth(grid);
    // How much ground a pixel spans, for a lawn's blades (`lawn_blades`).
    let footprint = length(fwidth(in.world_position.xz)) * texel_scale;

    let n = normalize(in.normal);
    // The normal in the layers' space, and back: the same for a terrain,
    // whose chunks aren't turned.
    let n_placed = normalize(vec3<f32>(dot(in.axis_x, n), dot(in.axis_y, n), dot(in.axis_z, n)));
    let count = u32(terrain.info.x);
    let view = u32(terrain.info.y);
    var weights = array<f32, 8>(low.r, low.g, low.b, low.a, high.r, high.g, high.b, high.a);
    let distance_to_camera = distance(frame.camera_position.xyz, in.world_position);
    // Far away, more of the large copy shows, so repeats fade out with distance.
    let mixing = value_noise(in.world_position.xz / 50.0) * 0.8
        + smoothstep(60.0, 400.0, distance_to_camera) * 0.5;

    var base_color = vec3<f32>(0.5);
    var shading_normal = n;
    var roughness = 0.9;
    var metalness = 0.0;
    var occlusion = 1.0;
    // How high the layers' height maps stand here (0.5 with none blended).
    var height = 0.5;
    // A painted part's Weathering, blended as its layers are.
    var aging = vec4<f32>(0.0);
    var grime = 0.0;
    if count > 0u {
        let look = blended_layers(weights, placed, dpx, dpy, n_placed, in.world_position.xz,
            mixing, mesh);
        base_color = look.base_color;
        roughness = look.roughness;
        metalness = look.metalness;
        occlusion = look.occlusion;
        height = look.height;
        aging = look.aging;
        grime = look.grime;
        if dot(look.normal, look.normal) > 1e-8 {
            let b = normalize(look.normal);
            shading_normal = normalize(in.axis_x * b.x + in.axis_y * b.y + in.axis_z * b.z);
        }
        base_color = seasoned_ground(base_color, in.world_position.xz);
        // Under grass, its colour from afar; flatter and rougher with it,
        // as grass seen from afar is.
        let grassed = under_grass(base_color, grassy, distance_to_camera, lawn,
            in.world_position.xz);
        base_color = grassed.rgb;
        shading_normal = normalize(mix(shading_normal, n, grassed.w));
        roughness = mix(roughness, 0.9, grassed.w);
        if lawn > 0.0 {
            let blades = lawn_blades(in.world_position.xz, footprint,
                in.world_position.xz - frame.camera_position.xz);
            let on = lawn * grassed.w;
            base_color *= mix(1.0, blades.shade, on);
            shading_normal = normalize(shading_normal
                + (in.axis_x * blades.tilt.x + in.axis_z * blades.tilt.y) * on);
        }
        // Damp, then wet, then under water near the terrain's water.
        if terrain.shore_info.x > 0.5 && view != 3u {
            let shore = terrain_shore(weights, in.world_position, n, shading_normal, base_color,
                roughness, metalness, height);
            base_color = shore.base_color;
            roughness = shore.roughness;
            shading_normal = shore.normal;
        }
        if view == 3u {
            var debug = vec3<f32>(0.0);
            for (var i = 0u; i < count; i++) {
                debug += weights[i] * terrain.layers[i].debug.rgb;
            }
            base_color = debug;
            shading_normal = n;
        }
    }
    if view == 1u {
        let range = max(terrain.info.w - terrain.info.z, 0.001);
        base_color = height_ramp(clamp((in.world_position.y - terrain.info.z) / range, 0.0, 1.0));
        shading_normal = n;
        roughness = 0.9;
        metalness = 0.0;
    } else if view == 2u {
        let slope = acos(clamp(n.y, -1.0, 1.0)) / 1.5707963;
        base_color = mix(vec3<f32>(0.2, 0.65, 0.25),
            mix(vec3<f32>(0.9, 0.8, 0.2), vec3<f32>(0.85, 0.2, 0.15), smoothstep(0.4, 0.7, slope)),
            smoothstep(0.15, 0.4, slope));
        shading_normal = n;
        roughness = 0.9;
        metalness = 0.0;
    }

    // Water gathers first where the layers' height maps are low (cracks,
    // the hollows between stones) or their occlusion is dark.
    let cavity = saturate(max((TERRAIN_CAVITY.x - height) * TERRAIN_CAVITY.y,
        (1.0 - clamp(occlusion, 0.0, 1.0)) * TERRAIN_CAVITY.z));
    // A painted part ages as its Weathering says, each layer by its own
    // material (moss on brick, rust on metal), before the light and the
    // weather. Its ground is always known (scene `aging.rs`).
    if terrain.aging_place.x > 0.0 && view == 0u {
        let place = vec4<f32>(max(grime, 1.0e-6), terrain.aging_place.yzw);
        let surface = aged_by(aging, place, in.world_position, n, shading_normal, base_color,
            metalness, roughness, cavity, terrain.aging_place.y, 0.0,
            vec3<f32>(0.0));
        base_color = surface.base_color;
        metalness = surface.metalness;
        roughness = surface.roughness;
        shading_normal = surface.normal;
    }
    var color = light_ground(in.world_position, n, shading_normal, in.clip_position.xy,
        base_color, clamp(metalness, 0.0, 1.0), clamp(roughness, 0.04, 1.0),
        clamp(occlusion, 0.0, 1.0) * screen_occlusion(in.clip_position.xy), vec3<f32>(0.04),
        cavity);
    if view == 4u {
        // Lines along the grid of samples, the same width on screen.
        let to_line = abs(fract(grid - 0.5) - 0.5) / max(grid_width, vec2<f32>(0.0001));
        let line = 1.0 - clamp(min(to_line.x, to_line.y), 0.0, 1.0);
        color = mix(color, vec3<f32>(0.02, 0.02, 0.03), line * 0.6);
    }
    if sectioned_out(in.world_position) {
        discard;
    }
    // The air's fog and haze as open as the sky is over it (`haze_open`),
    // as for every other surface: a painted part in a room (a floor plan's
    // painted walls) is drawn here too, and until 2026-12-30 glowed with
    // the open air's light indoors (renderer test
    // `a_painted_wall_in_a_sealed_room_takes_none_of_the_open_airs_fog`).
    return vec4<f32>(fogged_open(frame.fog, frame.camera_position.xyz, in.world_position, color,
        haze_open()), 1.0);
}

// A layer's height under x counts as low for water to gather in, by y for
// each step lower, and its occlusion map's darkness times z.
const TERRAIN_CAVITY: vec3<f32> = vec3<f32>(0.62, 2.2, 1.6);

// How smooth the water on the ground must be for ray traced reflections to
// trace it: about half of it under a puddle.
const TERRAIN_MIRRORS: f32 = 0.35;

// The depth and normal prepass, for ambient occlusion.
@fragment
fn fs_terrain_prepass(in: TerrainOut) -> @location(0) vec4<f32> {
    // Marked rough (1 plus the roughness, as `fs_prepass` does), so ray
    // traced reflections (ray_reflections.wgsl) leave terrain to the probes,
    // but for its puddles, which mirror what stands over them.
    let weather = weathered_prepass_on(in.world_position, normalize(in.normal), 0.999, true);
    var normal = prepass_normal(weather.normal);
    // A film of water leaves the ground too rough to trace; a puddle doesn't.
    normal.w = 1.0 + select(0.999, weather.roughness, weather.roughness < TERRAIN_MIRRORS);
    if sectioned_out(in.world_position) {
        discard;
    }
    return normal;
}
