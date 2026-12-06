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
// Both passes write their probes into `gi_traced`, which `ray_gi_scatter.wgsl`
// then writes over their places in the light probes' buffer.
//
// Compiled after `sky.wgsl`, `fog.wgsl`, `clouds.wgsl` and `lighting.wgsl`
// (for the frame's bindings, its sky, shadow maps and probes) and what
// traces its rays (`gi_trace`): the hardware's ray queries
// (`ray_cut_outs.wgsl` and `ray_gi_hardware.wgsl`, with
// `enable wgpu_ray_query;` put first) or, on a GPU without them, software
// (`ray_soft.wgsl` and `ray_gi_software.wgsl`, RL3; renderer/gpu.rs).

// Threads a probe's rays are shared between, one workgroup a probe.
const GI_THREADS: u32 = 64u;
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
// How far a hit reads the light probes off itself, toward the side it's
// lit from, in probe spacings (`probe_bias` in lighting.wgsl).
const GI_PROBE_BIAS: f32 = 0.5;
// How near an axis a ray must be (the cosine, about 32 degrees) to say how
// far its probe sees along that axis (`gi_add`).
const GI_SEES_AXIS: f32 = 0.85;
// As far as a probe sees with nothing in the way.
const GI_FAR: f32 = 1e9;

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
// bits of a u32, or `GI_NO_SLOT`).
@group(1) @binding(2) var<storage, read> gi_batch: array<vec4<f32>>;
// Two a TLAS slot (renderer/ray_tracing.rs `SurfaceRaw`): rgb its color
// (with its texture's average) and w 1 for a cut-out, then rgb its glow,
// both linear, and w how much light from behind it lets through.
@group(1) @binding(3) var<storage, read> gi_surfaces: array<vec4<f32>>;
// Four a probe of the batch: what's written over its place in
// `light_probes` once this pass is done (`ray_gi_scatter.wgsl`).
@group(1) @binding(4) var<storage, read_write> gi_traced: array<vec4<f32>>;
// What each kept probe's rays found when last traced, `gi.relight.z` a
// probe from its slot: first xyz where it stood (bits of f32s) and w the
// update it was traced in, then x its rays' turn (bits of an f32) and y 1;
// then one a ray (`gi_keep`).
@group(1) @binding(9) var<storage, read_write> gi_cache: array<vec4<u32>>;

// Each thread's sums of its rays (`GiSums`).
var<workgroup> gi_sums: array<GiSums, GI_THREADS>;
// Whether the probe a relighting workgroup has can be relit (1).
var<workgroup> gi_usable: u32;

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
    var h = bits.x * 73856093u ^ bits.y * 19349663u ^ bits.z * 83492791u;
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
    // The flat ambient light, and what the probes last found here, read
    // from the side the ray came from (`probe_bias`).
    probe_bias = n * GI_PROBE_BIAS;
    light += frame.ambient.rgb + surrounding_diffuse(position, n, frame.sky_top.w);
    probe_bias = vec3<f32>(0.0);
    if through <= 0.0 {
        return color * light;
    }
    probe_bias = -n * GI_PROBE_BIAS;
    var behind = frame.ambient.rgb + surrounding_diffuse(position, -n, frame.sky_top.w);
    probe_bias = vec3<f32>(0.0);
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
        // Inside something solid: no light. Its distance is kept, for how
        // far the probe sees (`gi_add`).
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
    *kept = gi_keep(hit.t, n, color.rgb, glow, flags, kept_lamps);
    let bounced = min(glow + gi_light_at(position, n, color.rgb, sun, lamps, through),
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

// A thread's sums of its rays (`gi_add`): the four bands of light, the
// rays that found the inside of something (4's x), then how far the probe
// sees along each axis, +x, +y, +z (5) and -x, -y, -z (6).
alias GiSums = array<vec3<f32>, 7>;

fn gi_new_sums() -> GiSums {
    var sums = GiSums();
    sums[5] = vec3<f32>(GI_FAR);
    sums[6] = vec3<f32>(GI_FAR);
    return sums;
}

// Adds what a ray along `d` found (`gi_ray_light`, what it `kept`) to a
// thread's sums. A ray near an axis (`GI_SEES_AXIS`) also says how far the
// probe sees that way: where it hit, along the axis. A miss sees on.
fn gi_add(sums: ptr<function, GiSums>, d: vec3<f32>, found: vec4<f32>, kept: vec4<u32>) {
    let light = max(found.rgb, vec3<f32>(0.0));
    (*sums)[0] += light * 0.282095;
    (*sums)[1] += light * (0.488603 * d.y);
    (*sums)[2] += light * (0.488603 * d.z);
    (*sums)[3] += light * (0.488603 * d.x);
    (*sums)[4].x += found.w;
    if ((kept.y >> 24u) & GI_FOUND) == 0u {
        return;
    }
    let along = unpack2x16float(kept.x & 0xffffu).x * d;
    let near_axis = abs(d) > vec3<f32>(GI_SEES_AXIS);
    let ahead = select(vec3<f32>(GI_FAR), along, near_axis & (d > vec3<f32>(0.0)));
    let behind = select(vec3<f32>(GI_FAR), -along, near_axis & (d < vec3<f32>(0.0)));
    (*sums)[5] = min((*sums)[5], ahead);
    (*sums)[6] = min((*sums)[6], behind);
}

// Three distances a probe sees (`GiSums` 5 or 6) in one float, as
// `probe_sees` in lighting.wgsl reads them back: each a 7-bit step of
// `PROBE_SEES_STEP` from `PROBE_SEES_NEAREST`, rounded up (so a surface
// never reads as nearer than it is), 127 for as far as it can say; 1 plus
// them, a whole number under 2^24 (exact in a float), so 0 is a probe
// whose distances aren't known (a bake's, real-time GI's).
fn gi_pack_sees(distances: vec3<f32>) -> f32 {
    let steps = ceil(log(max(distances, vec3<f32>(PROBE_SEES_NEAREST)) / PROBE_SEES_NEAREST)
        / log(PROBE_SEES_STEP));
    let codes = vec3<u32>(clamp(steps, vec3<f32>(0.0), vec3<f32>(127.0)));
    return f32(1u + codes.x + 128u * codes.y + 16384u * codes.z);
}

// Sums every thread's `sums` into `gi_sums[0]`; then thread 0 blends them
// over what probe `entry` of the batch had and writes it to `gi_traced`.
fn gi_finish(thread: u32, sums: GiSums, entry: u32, near: bool, rays: u32, relit: bool) {
    gi_sums[thread] = sums;
    workgroupBarrier();
    for (var stride = GI_THREADS / 2u; stride > 0u; stride = stride / 2u) {
        if thread < stride {
            for (var k = 0u; k < 5u; k++) {
                gi_sums[thread][k] += gi_sums[thread + stride][k];
            }
            for (var k = 5u; k < 7u; k++) {
                gi_sums[thread][k] = min(gi_sums[thread][k], gi_sums[thread + stride][k]);
            }
        }
        workgroupBarrier();
    }
    if thread != 0u {
        return;
    }
    // Each ray stands for 4 pi / rays of all directions, then the
    // cosine lobe's share of each band over pi: 1, then 2/3, as
    // light_probe_sum.wgsl stores them.
    let scale = 4.0 * PI / f32(max(rays, 1u));
    let place = 4u * bitcast<u32>(gi_batch[2u * entry].w);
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
    for (var k = 0u; k < 4u; k++) {
        let band = select(2.0 / 3.0, 1.0, k == 0u);
        let fresh = gi_sums[0][k] * scale * band;
        let old = light_probes[place + k];
        // The first's w: a probe baked inside a solid (1, R18.2) stays
        // so; otherwise 2 while its rays find it inside something. The
        // second's w marks it traced, so its sky light kept apart isn't
        // added again (R18.3). The third's and fourth's: how far it sees
        // along +x, +y, +z and -x, -y, -z (`probe_sees` in lighting.wgsl).
        let flag = select(select(0.0, 2.0, inside), 1.0, baked_inside);
        var flags = select(select(0.0, 1.0, k == 1u), flag, k == 0u);
        if k >= 2u {
            flags = gi_pack_sees(gi_sums[0][3u + k]);
        }
        gi_traced[4u * entry + k] = vec4<f32>(mix(fresh, old.rgb, keep), flags);
    }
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
    let origin = probe.xyz;
    let rays = gi.counts.y;
    let turn = gi_turn(origin);
    let base = slot * gi.relight.z;
    let keeps = slot != GI_NO_SLOT && base + 2u + rays <= arrayLength(&gi_cache);
    var sums = gi_new_sums();
    for (var i = thread; i < rays; i += GI_THREADS) {
        let d = gi_direction(i, rays, turn);
        var kept: vec4<u32>;
        let found = gi_ray_light(origin, d, &kept);
        gi_add(&sums, d, found, kept);
        if keeps {
            gi_cache[base + 2u + i] = kept;
        }
    }
    if keeps && thread == 0u {
        gi_cache[base] = vec4<u32>(bitcast<vec3<u32>>(origin), gi.counts.z);
        gi_cache[base + 1u] = vec4<u32>(bitcast<u32>(turn), 1u, 0u, 0u);
    }
    gi_finish(thread, sums, entry, entry < gi.counts.w, rays, false);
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
                gi_traced[4u * entry + k] = light_probes[place + k];
            }
        }
        return;
    }
    let header = gi_cache[base];
    let turn = bitcast<f32>(gi_cache[base + 1u].x);
    var sums = gi_new_sums();
    for (var i = thread; i < rays; i += GI_THREADS) {
        let d = gi_direction(i, rays, turn);
        let kept = gi_cache[base + 2u + i];
        gi_add(&sums, d, gi_kept_light(origin, d, kept, header.w), kept);
    }
    gi_finish(thread, sums, entry, group.x < gi.relight.y, rays, true);
}
