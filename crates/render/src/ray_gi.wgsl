// Ray traced global illumination (RT2, renderer/ray_gi.rs,
// docs/rendering/ray-tracing.md): a batch of light probe volumes' probes,
// each lit by rays in every direction, summed into the four spherical
// harmonics coefficients the scene reads (`surrounding_diffuse`) and
// blended over what the probe had, so the light settles over a few updates
// instead of flickering.
//
// A quarter of each batch is traced (`cs_trace_probes`) through the ray
// traced scene, and what each ray found is kept in `gi_cache` (RP2): how
// far along it hit, the color, glow and normal there, whether the sun and
// each lamp reached it. The rest are relit from that (`cs_relight_probes`)
// with no rays: the light changes (sun, lamps, sky, the probes' own bounce)
// are seen at once, and only moving things wait for the next trace.
//
// What a ray brings back: the sky (without the sun's disc) where it hits
// nothing; where it hits something, that item's glow plus its color times
// the light reaching it there: the sun (by the shadow maps where they
// cover the hit, otherwise with a ray toward it), the lamps in reach (each
// with a ray for its shadow), the flat ambient light, and the light probes
// themselves as last updated, so light bounces again each update (many
// bounces over a second or so).
//
// A probe whose rays mostly find the backs of solid things (more than
// `GI_INSIDE`) is inside a wall or the ground: it's marked unusable (the w
// of its first coefficient, 2) and the scene leaves it out, so it doesn't
// darken the rooms beside it. A probe so marked (or not traced yet: the
// camera's probes start at 2 too) takes its next update whole, with nothing
// kept. One a bake found inside a solid (w 1, R18.2) stays marked.
//
// Both also keep how far each probe's rays reach around each way of an
// octahedral map (`gi_visibility`: the mean distance and mean squared
// distance, capped at `PROBE_SEES_SPACINGS` of its grid's spacing; DDGI's
// depth moments), from what they found, so the scene doesn't take light
// from a probe behind a wall (lighting.wgsl's `probe_visibility`).
//
// A traced probe inside something is moved out of it (`gi_relocate`, as
// DDGI's probe relocation does), and one too near a surface away from it,
// up to `GI_MOST_MOVE` of its grid's spacing each way; kept after its
// visibility map (lighting.wgsl's `probe_moved`). Its rays start from
// there, so a probe whose grid point is in a wall or the ground lights the
// room or the floor beside it instead of being left out (a corridor whose
// probes all stood in its walls took its light from the coarser grid's
// probes outside, sunlit). Relit probes keep where they were.
//
// Both passes write their probes into `gi_traced`, which `ray_gi_scatter.wgsl`
// then writes over their places in the light probes' buffer.
//
// Compiled after `sky.wgsl`, `fog.wgsl`, `clouds.wgsl` and `lighting.wgsl`
// (for the frame's bindings, its sky, shadow maps and probes) and what
// traces its rays (`gi_trace`): the hardware's ray queries
// (`ray_cut_outs.wgsl` and `ray_gi_hardware.wgsl`, with
// `enable wgpu_ray_query;` put first) or, on a GPU without them, software
// (`ray_soft.wgsl` and `ray_gi_software.wgsl`, RL3; renderer/gpu.rs).

// Threads a probe's rays are shared between, one workgroup a probe; also
// one a texel of its visibility map (`PROBE_SEEN_SIZE`²).
const GI_THREADS: u32 = 64u;
// The most rays a probe has: High's. Must match `MOST_RAYS` in
// renderer/ray_gi.rs.
const GI_MOST_RAYS: u32 = 256u;
// How sharply a visibility texel takes the rays near its way, as DDGI's
// depth does: cos to this power.
const GI_SEEN_SHARPNESS: f32 = 50.0;
// What's kept of a probe in `gi_traced`: its four coefficients, then its
// visibility map and where it was moved (`PROBE_SEEN_ENTRIES`).
const GI_TRACED_ENTRIES: u32 = 37u;
// Moving probes (`gi_relocate`): the share of a probe's rays finding the
// backs of solid things past which it's moved out (DDGI's); how near a
// surface it may stand and the most it's moved along each axis, in its
// grid's spacings.
const GI_MOVE_BACKS: f32 = 0.25;
const GI_CLEARANCE: f32 = 0.1;
const GI_MOST_MOVE: f32 = 0.45;
// Instance masks (renderer/ray_tracing.rs): solid items, cut-outs and items
// that don't cast shadows, solid (8) or cut-out (16). See-through ones let
// light through.
const GI_MASK_SURFACES: u32 = 27u;
// Solid items and cut-outs: what casts shadows.
const GI_MASK_CASTERS: u32 = 3u;
// The most lamps one hit is lit by: the first so many of the frame's.
const GI_MOST_LAMPS: u32 = 16u;
// The share of a probe's rays finding the backs of solid things past which
// it's inside something. Hysteresis prevents probes near a surface from
// chattering between valid and invalid as ray rotations vary.
const GI_INSIDE_ENTER: f32 = 0.35;
const GI_INSIDE_EXIT: f32 = 0.20;
// Clamp extreme single-ray bounce radiance so one lucky ray can't flash a probe.
const GI_MAX_RADIANCE: f32 = 32.0;
// A batch entry's slot when it has no place in `gi_cache`: traced each
// time, never relit.
const GI_NO_SLOT: u32 = 0xffffffffu;
// How many updates a lamp that has just come (or moved) lights hits with no
// shadow, in both passes, so a moving lamp doesn't flicker between traced
// and relit probes. Must match `LAMP_SETTLE_UPDATES` in renderer/ray_gi.rs.
const GI_LAMP_SETTLE: u32 = 30u;
// What a kept ray found (`gi_cache`, its fourth word's top byte).
const GI_FOUND: u32 = 1u;
const GI_FOUND_INSIDE: u32 = 2u;
const GI_FOUND_SUN: u32 = 4u;
// The flags' top four bits: how much light from behind the hit lets
// through (a leaf's translucency, in fifteenths; `gi_light_at`).
const GI_THROUGH_SHIFT: u32 = 4u;
// What a thin surface lets through isn't also reflected: as much of its
// reflection is lost as lighting.wgsl's leaves lose (`LEAF_REFLECTION_LOSS`).
const GI_THROUGH_LOSS: f32 = 0.6;

// Must match `RayGiUniform` in renderer/ray_gi.rs.
struct RayGi {
    // x: probes traced in this batch, y: rays from each, z: this update's
    // number (dates what they find), w: how many of the
    // traced are near ones (traced more often).
    counts: vec4<u32>,
    // x: how much of what a far probe had is kept (0 to 1), y: how far rays
    // reach in units, z: how far a hit's shadow rays start off it, w: how
    // much of what a near probe had is kept.
    settings: vec4<f32>,
    // x: probes relit after the traced, y: how many of them are near ones,
    // z: `gi_cache`'s entries a probe (two, then one a ray), w: probes in
    // the batch, traced and relit.
    relight: vec4<u32>,
    // x: where the probes' visibility starts in `light_probes`, in its
    // vec4s (0: none kept); the rest unused.
    visibility: vec4<u32>,
    // Each of the frame's first lamps' places among the lamps GI keeps
    // (its bit in a kept ray's lamps), four a vec4.
    lamp_slots: array<vec4<u32>, 4>,
    // The update from which that place has held that lamp as it is now.
    lamp_since: array<vec4<u32>, 4>,
}

// What a ray found (`gi_trace`): whether it hit, how far along it, the
// TLAS slot it hit, whether that's the front of a triangle, and the hit
// normal (geometric in software, -direction in hardware).
struct GiHit {
    found: bool,
    t: f32,
    slot: u32,
    front_face: bool,
    normal: vec3<f32>,
}

// Binding 0 is the scene rays are traced through, and 5 to 8 cut-outs'
// holes with hardware rays (`gi_trace`'s file).
@group(1) @binding(1) var<uniform> gi: RayGi;
// Two a probe of the batch: xyz where it stands, w its place in
// `light_probes` (the bits of a u32), then x its slot in `gi_cache` (the
// bits of a u32, or `GI_NO_SLOT`) and y how far apart its grid's probes
// stand.
@group(1) @binding(2) var<storage, read> gi_batch: array<vec4<f32>>;
// Two a TLAS slot (renderer/ray_tracing.rs `SurfaceRaw`): rgb its color
// (with its texture's average) and w 1 for a cut-out, then rgb its glow,
// both linear, and w how much light from behind it lets through.
@group(1) @binding(3) var<storage, read> gi_surfaces: array<vec4<f32>>;
// `GI_TRACED_ENTRIES` a probe of the batch: what's written over its place
// in `light_probes` once this pass is done (`ray_gi_scatter.wgsl`), its four
// coefficients then its visibility (`gi_visibility`) and where it's moved.
@group(1) @binding(4) var<storage, read_write> gi_traced: array<vec4<f32>>;
// What each kept probe's rays found when last traced, `gi.relight.z` a
// probe from its slot: first xyz where it stood (bits of f32s) and w the
// update it was traced in, then x its rays' turn (bits of an f32), y 1 and
// zw how far it was moved off there (`gi_moved`, three f16s); then one a
// ray (`gi_keep`).
@group(1) @binding(9) var<storage, read_write> gi_cache: array<vec4<u32>>;

// Each thread's sums of its rays: the four coefficients, then (x) how many
// found the back of a solid thing.
var<workgroup> gi_sums: array<array<vec3<f32>, 5>, GI_THREADS>;
// Each of the probe's rays: its way and how far it reached (`gi_reach`),
// for its visibility (`gi_visibility`).
var<workgroup> gi_rays: array<vec4<f32>, GI_MOST_RAYS>;
// How far each of a traced probe's rays went (`gi_hit_distance`), for
// moving it (`gi_relocate`).
var<workgroup> gi_hits: array<f32, GI_MOST_RAYS>;
// Each texel of the probe's visibility map, as `gi_visibility` works it
// out, one a thread.
var<workgroup> gi_seen: array<vec2<f32>, GI_THREADS>;
// Whether the probe a relighting workgroup has can be relit (1).
var<workgroup> gi_usable: u32;
// How many of a traced probe's rays found the backs of solid things, and
// (w 1) where to trace it from again if they found it inside something
// and moved it out (`cs_trace_probes`).
var<workgroup> gi_backs: atomic<u32>;
var<workgroup> gi_again: vec4<f32>;

// Direction `i` of `count` spread evenly over the sphere (a spherical
// Fibonacci spiral), rotated azimuthally around Y by `turn` (`gi_turn`).
// Keeping the elevation `y` upright preserves an exact 50/50 upper/lower
// hemisphere balance for every probe, so sky vs. ground probes agree.
fn gi_direction(i: u32, count: u32, turn: f32) -> vec3<f32> {
    let golden = 2.39996323;
    let y = 1.0 - (f32(i) + 0.5) * 2.0 / f32(count);
    let r = sqrt(max(1.0 - y * y, 0.0));
    let a = f32(i) * golden + turn;
    return vec3<f32>(cos(a) * r, y, sin(a) * r);
}

// How far a probe at `origin` turns its rays: the same each time it's
// traced, so a still scene traces and relights it alike (no flicker), and
// different from its neighbours', so between them the scene sees many more
// directions than one probe's rays.
fn gi_turn(origin: vec3<f32>) -> f32 {
    let bits = bitcast<vec3<u32>>(origin);
    var h = (bits.x * 73856093u) ^ (bits.y * 19349663u) ^ (bits.z * 83492791u);
    h = h * 747796405u + 2891336453u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    h = (h >> 22u) ^ h;
    return f32(h & 0xffffu) / 65536.0 * 6.2831853;
}

// Whether anything casts a shadow between `origin` and `distance` along
// `direction`.
fn gi_blocked(origin: vec3<f32>, direction: vec3<f32>, distance: f32) -> bool {
    return gi_trace(origin, direction, distance, GI_MASK_CASTERS, true).found;
}

// How much of what a ray hit at `position` (facing `n`) lies under snow,
// 0 to 1 (2026-12-20, Paul's showcase review: snow's ambient light). The
// surfaces' colours (`gi_surfaces`) are the items' own, so a snowed-over
// yard bounced the dark ground's light and everything round the snow was
// lit as if there were none: at night the snow was bright and the walls
// and trunks by it black. As the scene lays snow (`snow_cap`'s slope, the
// cover's easing, the Climate's open share and the weather boxes), on
// what faces up and has open sky over it (one ray straight up, only when
// there's snow to find). With hardware rays `n` is the way back along the
// ray (they give no normals), so ground seen from above counts as facing
// up; walls and ceilings don't.
const GI_SNOW_UP: vec2<f32> = vec2<f32>(0.45, 0.8);
fn gi_snow(position: vec3<f32>, n: vec3<f32>, lift: vec3<f32>) -> f32 {
    let cover = frame.weather.y;
    if cover <= 0.0 {
        return 0.0;
    }
    let shares = weather_boxed(weather_open_shares(1.0, 0.0), position);
    let snow = smoothstep(GI_SNOW_UP.x, GI_SNOW_UP.y, n.y) * smoothstep(0.2, 0.9, cover)
        * clamp(shares.y, 0.0, 1.0);
    if snow <= 0.001 || gi_blocked(position + lift, vec3<f32>(0.0, 1.0, 0.0), 1e6) {
        return 0.0;
    }
    return snow;
}

// How much sunlight reaches `position` by the shadow maps (four filtered
// comparisons in the nearest cascade covering it, as `soft_sun_visibility`
// does), or -1 where they don't cover it (or fade out toward their reach).
fn gi_cascade_sun(position: vec3<f32>, n: vec3<f32>) -> f32 {
    if distance(frame.camera_position.xyz, position) > frame.shadow.w * 0.8 {
        return -1.0;
    }
    let spread = SOFT_SUN_FILTER_TEXELS / f32(textureDimensions(shadow_map).x);
    let count = u32(frame.shadow.z);
    for (var i = 0u; i < count; i++) {
        let texel = frame.cascade_texels[i];
        let light = frame.cascades[i] * vec4<f32>(position + n * (texel * 1.5), 1.0);
        let uv = vec2<f32>(light.x * 0.5 + 0.5, 0.5 - light.y * 0.5);
        let receiver = light.z;
        if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || receiver > 1.0 || receiver < 0.0 {
            continue;
        }
        let bias = 2.0 * texel / frame.cascade_depths[i];
        var sum = 0.0;
        for (var k = 0; k < 4; k++) {
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler,
                uv + POISSON[k * 4] * spread, i32(i), receiver - bias);
        }
        return sum / 4.0;
    }
    return -1.0;
}

// Whether lamp `i` of the frame lights hits with no shadow ray: it casts
// none, or it has only just come or moved (`GI_LAMP_SETTLE`).
fn gi_lamp_unshadowed(lamp: Light, i: u32) -> bool {
    let since = gi.lamp_since[i / 4u][i % 4u];
    return lamp.shadow.z <= 0.5 || gi.counts.z - since < GI_LAMP_SETTLE;
}

// Lamp `i`'s bit among the lamps GI keeps.
fn gi_lamp_bit(i: u32) -> u32 {
    return 1u << (gi.lamp_slots[i / 4u][i % 4u] & 31u);
}

// The light leaving a surface at `position` facing `n` of `color` (linear)
// toward where the ray came from, with `sun` of the sun reaching it (on
// whichever side faces the sun) and the lamps whose bits (by the frame's
// order) are in `lamps`. A thin surface that lets `through` of the light
// behind it through (a leaf) also gives what lights its far side, the sun
// and what the probes found there, tinted by its color: a forest's canopy
// seen from below glows green with the sky and sun over it, as the leaves
// drawn on the screen do (shader.wgsl's `through_thin`). Lit only from the
// side the ray met, a canopy was black from under it, and so was all the
// light under a forest's trees but the sky's grey reflection.
fn gi_light_at(position: vec3<f32>, n: vec3<f32>, color: vec3<f32>, sun: f32, lamps: u32,
    through: f32) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    let n_dot_l = dot(n, frame.sun_direction.xyz);
    if n_dot_l > 0.0 {
        light += frame.sun_radiance.rgb * (n_dot_l * sun / PI);
    }
    let count = min(frame.lights.x, GI_MOST_LAMPS);
    for (var i = 0u; i < count; i++) {
        if ((lamps >> i) & 1u) == 0u {
            continue;
        }
        let lamp = lights[i];
        let reach = lamp_reach(lamp, position);
        if reach.w <= 0.0 {
            continue;
        }
        let toward = reach.xyz / max(length(reach.xyz), 0.0001);
        let facing = dot(n, toward);
        if facing > 0.0 {
            light += lamp.radiance_cone.rgb * reach.w * facing / PI;
        }
    }
    // The flat ambient light, and what the probes last found here, with
    // the sky's share as open as the weather field's roofs say.
    let roofs = sky_open_traced(position, n);
    light += surrounding_diffuse_roofed(position, n, frame.sky_top.w, roofs);
    if through <= 0.0 {
        return color * light;
    }
    var behind = surrounding_diffuse_roofed(position, -n, frame.sky_top.w, roofs);
    let back_dot_l = -n_dot_l;
    if back_dot_l > 0.0 {
        behind += frame.sun_radiance.rgb * (back_dot_l * sun / PI);
    }
    return color * (light * (1.0 - GI_THROUGH_LOSS * through) + behind * through);
}

// The side of a hit facing `n` that the sun reaches: the other one for a
// thin surface (`through` above 0) seen from its shaded side.
fn gi_sun_side(n: vec3<f32>, through: f32) -> vec3<f32> {
    return select(n, -n, through > 0.0 && dot(n, frame.sun_direction.xyz) < 0.0);
}

fn gi_pack_through(through: f32) -> u32 {
    return u32(round(clamp(through, 0.0, 1.0) * 15.0)) << GI_THROUGH_SHIFT;
}

fn gi_unpack_through(flags: u32) -> f32 {
    return f32((flags >> GI_THROUGH_SHIFT) & 15u) / 15.0;
}

// What a probe looking along `direction` sees where its ray missed: the
// sky as drawn, without the sun's disc (the sun lights what rays hit). Not
// times the environment intensity: a probe's light stands in for the
// sky's on surfaces, as a bake's does.
fn gi_sky(direction: vec3<f32>) -> vec3<f32> {
    return sky_specular(direction, 0.2);
}

// `n` folded onto an octahedron, 8 bits each way.
fn gi_pack_normal(n: vec3<f32>) -> u32 {
    let a = n / (abs(n.x) + abs(n.y) + abs(n.z));
    var o = a.xz;
    if a.y < 0.0 {
        o = (1.0 - abs(a.zx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), a.xz >= vec2<f32>(0.0));
    }
    let q = vec2<u32>(round(clamp(o * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) * 255.0));
    return q.x | (q.y << 8u);
}

fn gi_unpack_normal(bits: u32) -> vec3<f32> {
    let o = vec2<f32>(f32(bits & 255u), f32((bits >> 8u) & 255u)) / 255.0 * 2.0 - 1.0;
    var n = vec3<f32>(o.x, 1.0 - abs(o.x) - abs(o.y), o.y);
    let t = max(-n.y, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.z += select(t, -t, n.z >= 0.0);
    return normalize(n);
}

// One ray's kept record: x its distance (16-bit float) and normal (above),
// y its color (8 bits a channel) and flags (`GI_FOUND`...), z its glow
// (8 bits a channel times the fourth's share of `GI_MAX_RADIANCE`), w the
// bits of the lamps that reached it (`gi_lamp_bit`).
fn gi_keep(t: f32, n: vec3<f32>, color: vec3<f32>, glow: vec3<f32>, flags: u32, lamps: u32) -> vec4<u32> {
    let distance = pack2x16float(vec2<f32>(t, 0.0)) & 0xffffu;
    let tint = pack4x8unorm(vec4<f32>(color, 0.0)) & 0xffffffu;
    let most = max(max(glow.r, glow.g), glow.b);
    let scale = ceil(clamp(most / GI_MAX_RADIANCE, 0.0, 1.0) * 255.0) / 255.0;
    let shine = glow / max(scale * GI_MAX_RADIANCE, 1e-6);
    return vec4<u32>(
        distance | (gi_pack_normal(n) << 16u),
        tint | (flags << 24u),
        pack4x8unorm(vec4<f32>(shine, scale)),
        lamps,
    );
}

// What a probe at `origin` sees looking along `direction` (rgb), and (w)
// 1 if that's the back of a solid thing, tracing a ray; what it found is
// put in `kept`.
fn gi_ray_light(origin: vec3<f32>, direction: vec3<f32>, kept: ptr<function, vec4<u32>>) -> vec4<f32> {
    *kept = vec4<u32>(0u);
    let hit = gi_trace(origin, direction, gi.settings.y, GI_MASK_SURFACES, false);
    if !hit.found {
        return vec4<f32>(gi_sky(direction), 0.0);
    }
    let surface = 2u * hit.slot;
    let color = gi_surfaces[surface];
    if !hit.front_face && color.w < 0.5 {
        // Inside something solid: no light.
        *kept = vec4<u32>(pack2x16float(vec2<f32>(hit.t, 0.0)) & 0xffffu,
            (GI_FOUND | GI_FOUND_INSIDE) << 24u, 0u, 0u);
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let glow = gi_surfaces[surface + 1u].rgb;
    let through = gi_unpack_through(gi_pack_through(gi_surfaces[surface + 1u].w));
    // Use the hit surface normal facing the ray (geometric normal in software
    // tracing; -direction in hardware where ray queries don't provide normals).
    let n = select(hit.normal, -hit.normal, dot(hit.normal, direction) > 0.0);
    let position = origin + direction * hit.t;
    let lift = n * gi.settings.z;
    // Lying snow is what the light bounces off there, not the ground under
    // it (kept with the hit, so relit rays see it too).
    let surface_color = mix(color.rgb, SNOW_COLOR, gi_snow(position, n, lift));
    // The sun, if it reaches: by the shadow maps where they cover the hit,
    // otherwise by a ray (tested only on the side it lights).
    let sun_n = gi_sun_side(n, through);
    var sun = 1.0;
    var flags = GI_FOUND | gi_pack_through(through);
    if frame.shadow.x > 0.5 {
        sun = gi_cascade_sun(position, sun_n);
        if sun < 0.0 {
            sun = 0.0;
            if dot(sun_n, frame.sun_direction.xyz) > 0.0
                && !gi_blocked(position + sun_n * gi.settings.z, frame.sun_direction.xyz, 1e6) {
                sun = 1.0;
            }
        }
    }
    if sun > 0.5 {
        flags |= GI_FOUND_SUN;
    }
    // The lamps in reach, each with a ray for its shadow.
    var lamps = 0u;
    var kept_lamps = 0u;
    let count = min(frame.lights.x, GI_MOST_LAMPS);
    for (var i = 0u; i < count; i++) {
        let lamp = lights[i];
        let reach = lamp_reach(lamp, position);
        if reach.w <= 0.0 {
            continue;
        }
        let distance = length(reach.xyz);
        let toward = reach.xyz / max(distance, 0.0001);
        if dot(n, toward) <= 0.0 {
            continue;
        }
        if !gi_lamp_unshadowed(lamp, i) && gi_blocked(position + lift, toward, max(distance - 0.05, 0.0)) {
            continue;
        }
        lamps |= 1u << i;
        kept_lamps |= gi_lamp_bit(i);
    }
    *kept = gi_keep(hit.t, n, surface_color, glow, flags, kept_lamps);
    let bounced = min(glow + gi_light_at(position, n, surface_color, sun, lamps, through),
        vec3<f32>(GI_MAX_RADIANCE));
    return vec4<f32>(bounced, 0.0);
}

// What a probe at `origin` traced in update `traced` sees along
// `direction`, from what its ray found then (`kept`), with no ray.
fn gi_kept_light(origin: vec3<f32>, direction: vec3<f32>, kept: vec4<u32>, traced: u32) -> vec4<f32> {
    let flags = kept.y >> 24u;
    if (flags & GI_FOUND) == 0u {
        return vec4<f32>(gi_sky(direction), 0.0);
    }
    if (flags & GI_FOUND_INSIDE) != 0u {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let t = unpack2x16float(kept.x & 0xffffu).x;
    let n = gi_unpack_normal(kept.x >> 16u);
    let color = unpack4x8unorm(kept.y).rgb;
    let shine = unpack4x8unorm(kept.z);
    let glow = shine.rgb * shine.a * GI_MAX_RADIANCE;
    let position = origin + direction * t;
    let through = gi_unpack_through(flags);
    // The sun by the shadow maps where they cover the hit now, otherwise as
    // its ray found it.
    var sun = 1.0;
    if frame.shadow.x > 0.5 {
        sun = gi_cascade_sun(position, gi_sun_side(n, through));
        if sun < 0.0 {
            sun = select(0.0, 1.0, (flags & GI_FOUND_SUN) != 0u);
        }
    }
    // A lamp as its ray found it, or with no shadow if it has come or
    // moved since (or only just).
    var lamps = 0u;
    let count = min(frame.lights.x, GI_MOST_LAMPS);
    for (var i = 0u; i < count; i++) {
        let since = gi.lamp_since[i / 4u][i % 4u];
        let open = gi_lamp_unshadowed(lights[i], i) || traced - since > 0x7fffffffu
            || (kept.w & gi_lamp_bit(i)) != 0u;
        lamps |= select(0u, 1u << i, open);
    }
    let bounced = min(glow + gi_light_at(position, n, color, sun, lamps, through),
        vec3<f32>(GI_MAX_RADIANCE));
    return vec4<f32>(bounced, 0.0);
}

// How far a kept ray (`gi_keep`) shows its probe sees, up to `cap`: all
// the way where it missed; a fifth of the way to the back of something
// solid it's inside, so the probe counts little past it (as DDGI does).
fn gi_reach(kept: vec4<u32>, cap: f32) -> f32 {
    let flags = kept.y >> 24u;
    if (flags & GI_FOUND) == 0u {
        return cap;
    }
    let t = unpack2x16float(kept.x & 0xffffu).x;
    return min(select(t, 0.2 * t, (flags & GI_FOUND_INSIDE) != 0u), cap);
}

// How far a kept ray (`gi_keep`) went: to what it hit, negative if that's
// the back of something solid; very far if it hit nothing.
fn gi_hit_distance(kept: vec4<u32>) -> f32 {
    let flags = kept.y >> 24u;
    if (flags & GI_FOUND) == 0u {
        return 1e30;
    }
    let t = unpack2x16float(kept.x & 0xffffu).x;
    return select(t, -t, (flags & GI_FOUND_INSIDE) != 0u);
}

// How far the rays have moved probe `index` of the light probes' buffer
// off its grid point (lighting.wgsl's `probe_moved`): none unless they move
// probes and it's been traced (its third coefficient's w).
fn gi_moved(index: u32) -> vec3<f32> {
    if gi.visibility.x == 0u || gi.visibility.y == 0u || light_probes[4u * index + 2u].w < 0.5 {
        return vec3<f32>(0.0);
    }
    return light_probes[gi.visibility.x + PROBE_SEEN_ENTRIES * index + PROBE_SEEN_MAP].xyz;
}

// Where a probe moved `moved` off its grid point (spaced `spacing`) goes
// from what its `rays` found (`gi_rays`' ways and `gi_hits`), as DDGI's
// probe relocation (Majercik et al. 2021) moves it: out through the
// nearest back it sees if it's inside something; away from a surface it's
// nearer than `GI_CLEARANCE`, toward where it sees furthest; back toward its
// grid point when it's well clear; never more than `GI_MOST_MOVE` along
// each axis. One thread works it out. w: 1 if it's moved out of something
// it was inside and that took no more than that (so it's likely out).
fn gi_relocate(moved: vec3<f32>, rays: u32, spacing: f32) -> vec4<f32> {
    let clearance = GI_CLEARANCE * spacing;
    var backs = 0u;
    var back = vec4<f32>(0.0, 0.0, 0.0, 1e30);
    var near = vec4<f32>(0.0, 0.0, 0.0, 1e30);
    var far = vec4<f32>(0.0);
    let count = min(rays, GI_MOST_RAYS);
    for (var i = 0u; i < count; i++) {
        let t = gi_hits[i];
        let d = gi_rays[i].xyz;
        if t < 0.0 {
            backs += 1u;
            if -t < back.w {
                back = vec4<f32>(d, -t);
            }
        } else {
            if t < near.w {
                near = vec4<f32>(d, t);
            }
            if t > far.w {
                far = vec4<f32>(d, t);
            }
        }
    }
    var to = moved;
    var out = 0.0;
    if f32(backs) > GI_MOVE_BACKS * f32(count) && back.w < 1e29 {
        to += back.xyz * (back.w + 0.5 * clearance);
        out = 1.0;
    } else if near.w < 0.5 * clearance {
        // Only if that doesn't take it toward the surface it's near.
        if dot(near.xyz, far.xyz) <= 0.0 {
            to += far.xyz * min(far.w, clearance);
        }
    } else if near.w > 1.5 * clearance && dot(moved, moved) > 1e-8 {
        to -= normalize(moved) * min(near.w - clearance, length(moved));
    }
    let most = vec3<f32>(GI_MOST_MOVE * spacing);
    let held = clamp(to, -most, most);
    return vec4<f32>(held, select(0.0, out, all(held == to)));
}

// Adds what a ray along `d` found (`gi_ray_light`) to a thread's sums.
fn gi_add(sums: ptr<function, array<vec3<f32>, 5>>, d: vec3<f32>, found: vec4<f32>) {
    let light = max(found.rgb, vec3<f32>(0.0));
    (*sums)[0] += light * 0.282095;
    (*sums)[1] += light * (0.488603 * d.y);
    (*sums)[2] += light * (0.488603 * d.z);
    (*sums)[3] += light * (0.488603 * d.x);
    (*sums)[4].x += found.w;
}

// Sums every thread's `sums` into `gi_sums[0]`; then thread 0 blends them
// over what probe `entry` of the batch had and writes it to `gi_traced`,
// after every thread has worked out a texel of its visibility from
// `gi_rays` (`gi_visibility`), with where it's moved: from `moved`, where its
// rays started, by what a trace found (`gi_relocate`).
fn gi_finish(thread: u32, sums: array<vec3<f32>, 5>, entry: u32, near: bool, rays: u32, relit: bool,
    moved: vec3<f32>) {
    gi_sums[thread] = sums;
    workgroupBarrier();
    for (var stride = GI_THREADS / 2u; stride > 0u; stride = stride / 2u) {
        if thread < stride {
            for (var k = 0u; k < 5u; k++) {
                gi_sums[thread][k] += gi_sums[thread + stride][k];
            }
        }
        workgroupBarrier();
    }
    let place = 4u * bitcast<u32>(gi_batch[2u * entry].w);
    if gi.visibility.x != 0u {
        // Kept as the light is, unless it had none or the probe was left
        // out (it takes its next update whole).
        let had = light_probes[place + 2u].w > 0.5 && light_probes[place].w < 0.5;
        let keep = select(0.0, select(gi.settings.x, gi.settings.w, near), had);
        gi_visibility(thread, entry, place / 4u, keep, rays);
    }
    if thread != 0u {
        return;
    }
    // Each ray stands for 4 pi / rays of all directions, then the
    // cosine lobe's share of each band over pi: 1, then 2/3, as
    // light_probe_sum.wgsl stores them.
    let scale = 4.0 * PI / f32(max(rays, 1u));
    let old0 = light_probes[place];
    let was_invalid = old0.w > 0.5;
    let inside_threshold = select(GI_INSIDE_ENTER, GI_INSIDE_EXIT, was_invalid);
    let inside = gi_sums[0][4].x > inside_threshold * f32(max(rays, 1u));
    // Adaptive hysteresis (DDGI-style): measure relative change across all
    // four SH bands. On a still scene (small Monte Carlo noise), hold
    // strongly (0.92) so probes never flicker; when the lighting genuinely
    // changes in brightness or direction, drop smoothly to `kept` so the
    // probe still settles quickly. Untraced / previously inside probes
    // take their first valid update whole.
    let kept = select(gi.settings.x, gi.settings.w, near);
    var diff_sq = 0.0;
    var base_sq = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let band = select(2.0 / 3.0, 1.0, k == 0u);
        let fresh_k = gi_sums[0][k] * scale * band;
        let old_k = light_probes[place + k].rgb;
        let d = fresh_k - old_k;
        diff_sq += dot(d, d);
        base_sq += dot(old_k, old_k);
    }
    let rel_change = sqrt(diff_sq) / max(sqrt(base_sq), 0.15);
    let change_blend = smoothstep(0.02, 0.08, rel_change);
    // A relit probe's rays are the same each time, with no noise to hold
    // against, so it just settles.
    let steady_keep = select(max(kept, 0.88), kept, relit);
    let adaptive_keep = mix(steady_keep, kept, change_blend);
    let keep = select(adaptive_keep, 0.0, was_invalid);
    let baked_inside = abs(old0.w - 1.0) < 0.5;
    let visibility = gi.visibility.x != 0u;
    if visibility {
        var to = moved;
        if !relit && gi.visibility.y != 0u {
            to = gi_relocate(moved, rays, gi_batch[2u * entry + 1u].y).xyz;
        }
        gi_traced[GI_TRACED_ENTRIES * entry + 4u + PROBE_SEEN_MAP] = vec4<f32>(to, 0.0);
    }
    for (var k = 0u; k < 4u; k++) {
        let band = select(2.0 / 3.0, 1.0, k == 0u);
        let fresh = gi_sums[0][k] * scale * band;
        let old = light_probes[place + k];
        // The first's w: a probe baked inside a solid (1, R18.2) stays
        // so; otherwise 2 while its rays find it inside something. The
        // second's w marks it traced, so its sky light kept apart isn't
        // added again (R18.3); the third's that its visibility is kept.
        let flag = select(select(0.0, 2.0, inside), 1.0, baked_inside);
        let flags = select(select(select(0.0, 1.0, visibility), 1.0, k == 1u), flag, k == 0u);
        gi_traced[GI_TRACED_ENTRIES * entry + k] = vec4<f32>(mix(fresh, old.rgb, keep), flags);
    }
}

// Works out texel `thread` of the visibility map of probe `entry` of the
// batch (probe `index` of the light probes' buffer) from its `rays` in
// `gi_rays`: the mean distance and mean squared distance they reached,
// each weighted by how near its way is to the texel's (cos to the
// `GI_SEEN_SHARPNESS`), blended over what it had (`keep` of it). Then
// writes the map into `gi_traced`, two texels a vec4 (lighting.wgsl's
// `probe_visibility`). Every thread of the workgroup calls it.
fn gi_visibility(thread: u32, entry: u32, index: u32, keep: f32, rays: u32) {
    let size = f32(PROBE_SEEN_SIZE);
    let texel = vec2<f32>(f32(thread % PROBE_SEEN_SIZE), f32(thread / PROBE_SEEN_SIZE));
    let way = probe_seen_way((texel + 0.5) / size);
    var sums = vec3<f32>(0.0);
    for (var i = 0u; i < min(rays, GI_MOST_RAYS); i++) {
        let ray = gi_rays[i];
        let weight = pow(max(dot(way, ray.xyz), 0.0), GI_SEEN_SHARPNESS);
        sums += weight * vec3<f32>(ray.w, ray.w * ray.w, 1.0);
    }
    let first = gi.visibility.x + PROBE_SEEN_ENTRIES * index;
    let pair = light_probes[first + thread / 2u];
    let old = select(pair.xy, pair.zw, (thread & 1u) != 0u);
    var fresh = old;
    if sums.z > 1e-6 {
        fresh = sums.xy / sums.z;
    }
    gi_seen[thread] = mix(fresh, old, keep);
    workgroupBarrier();
    if thread < PROBE_SEEN_MAP {
        gi_traced[GI_TRACED_ENTRIES * entry + 4u + thread] =
            vec4<f32>(gi_seen[2u * thread], gi_seen[2u * thread + 1u]);
    }
}

// Traces probe `entry` of the batch's rays from `moved` off its grid point
// (`probe`): its thread's share of them, their light summed (`gi_add`),
// each's way and reach (`gi_rays`, `gi_hits`) and, if `keeps`, what it found
// (`gi_cache` from `base`).
fn gi_trace_rays(thread: u32, entry: u32, probe: vec3<f32>, moved: vec3<f32>, turn: f32, base: u32,
    keeps: bool) -> array<vec3<f32>, 5> {
    let origin = probe + moved;
    let rays = gi.counts.y;
    let cap = PROBE_SEES_SPACINGS * gi_batch[2u * entry + 1u].y;
    var sums = array<vec3<f32>, 5>();
    for (var i = thread; i < rays; i += GI_THREADS) {
        let d = gi_direction(i, rays, turn);
        var kept: vec4<u32>;
        gi_add(&sums, d, gi_ray_light(origin, d, &kept));
        if i < GI_MOST_RAYS {
            gi_rays[i] = vec4<f32>(d, gi_reach(kept, cap));
            gi_hits[i] = gi_hit_distance(kept);
        }
        if keeps {
            gi_cache[base + 2u + i] = kept;
        }
    }
    return sums;
}

@compute @workgroup_size(64)
fn cs_trace_probes(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) thread: u32,
) {
    if group.x >= gi.counts.x {
        return;
    }
    let entry = group.x;
    let probe = gi_batch[2u * entry];
    let slot = bitcast<u32>(gi_batch[2u * entry + 1u].x);
    // Its rays start where they last moved it, turned as at its grid point
    // (`gi_cache` is kept by that).
    var moved = gi_moved(bitcast<u32>(probe.w));
    let rays = gi.counts.y;
    let turn = gi_turn(probe.xyz);
    let base = slot * gi.relight.z;
    let keeps = slot != GI_NO_SLOT && base + 2u + rays <= arrayLength(&gi_cache);
    var sums = gi_trace_rays(thread, entry, probe.xyz, moved, turn, base, keeps);
    if gi.visibility.x != 0u && gi.visibility.y != 0u {
        // Found inside something and moved out within reach: traced again
        // from there at once, so it lights what's round it from this
        // update on instead of its next trace's (a second or more later).
        if thread == 0u {
            atomicStore(&gi_backs, 0u);
        }
        workgroupBarrier();
        atomicAdd(&gi_backs, u32(sums[4].x));
        workgroupBarrier();
        if thread == 0u {
            var again = vec4<f32>(0.0);
            if f32(atomicLoad(&gi_backs)) > GI_INSIDE_ENTER * f32(max(rays, 1u)) {
                again = gi_relocate(moved, rays, gi_batch[2u * entry + 1u].y);
            }
            gi_again = again;
        }
        let again = workgroupUniformLoad(&gi_again);
        if again.w > 0.5 {
            moved = again.xyz;
            sums = gi_trace_rays(thread, entry, probe.xyz, moved, turn, base, keeps);
        }
    }
    if keeps && thread == 0u {
        gi_cache[base] = vec4<u32>(bitcast<vec3<u32>>(probe.xyz), gi.counts.z);
        gi_cache[base + 1u] = vec4<u32>(bitcast<u32>(turn), 1u, pack2x16float(moved.xy),
            pack2x16float(vec2<f32>(moved.z, 0.0)));
    }
    gi_finish(thread, sums, entry, entry < gi.counts.w, rays, false, moved);
}

@compute @workgroup_size(64)
fn cs_relight_probes(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) thread: u32,
) {
    if group.x >= gi.relight.x {
        return;
    }
    let entry = gi.counts.x + group.x;
    let probe = gi_batch[2u * entry];
    let slot = bitcast<u32>(gi_batch[2u * entry + 1u].x);
    let origin = probe.xyz;
    let rays = gi.counts.y;
    let base = slot * gi.relight.z;
    // Only what was traced where the probe stands now (the CPU picks only
    // such probes, but a trace it counted on may not have run). Read once
    // and shared, so every thread of the probe takes the same way.
    if thread == 0u {
        var usable = slot != GI_NO_SLOT && base + 2u + rays <= arrayLength(&gi_cache);
        if usable {
            let header = gi_cache[base];
            let more = gi_cache[base + 1u];
            usable = more.y == 1u && all(bitcast<vec3<f32>>(header.xyz) == origin);
        }
        gi_usable = select(0u, 1u, usable);
    }
    if workgroupUniformLoad(&gi_usable) == 0u {
        if thread == 0u {
            let place = 4u * bitcast<u32>(probe.w);
            for (var k = 0u; k < 4u; k++) {
                gi_traced[GI_TRACED_ENTRIES * entry + k] = light_probes[place + k];
            }
            if gi.visibility.x != 0u {
                let first = gi.visibility.x + PROBE_SEEN_ENTRIES * (place / 4u);
                for (var k = 0u; k < PROBE_SEEN_ENTRIES; k++) {
                    gi_traced[GI_TRACED_ENTRIES * entry + 4u + k] = light_probes[first + k];
                }
            }
        }
        return;
    }
    let header = gi_cache[base];
    let more = gi_cache[base + 1u];
    let turn = bitcast<f32>(more.x);
    // Its rays' hits are where they were from where they started.
    let moved = vec3<f32>(unpack2x16float(more.z), unpack2x16float(more.w).x);
    let start = origin + moved;
    let cap = PROBE_SEES_SPACINGS * gi_batch[2u * entry + 1u].y;
    var sums = array<vec3<f32>, 5>();
    for (var i = thread; i < rays; i += GI_THREADS) {
        let d = gi_direction(i, rays, turn);
        let kept = gi_cache[base + 2u + i];
        gi_add(&sums, d, gi_kept_light(start, d, kept, header.w));
        if i < GI_MOST_RAYS {
            gi_rays[i] = vec4<f32>(d, gi_reach(kept, cap));
        }
    }
    gi_finish(thread, sums, entry, group.x < gi.relight.y, rays, true, gi_moved(bitcast<u32>(probe.w)));
}
