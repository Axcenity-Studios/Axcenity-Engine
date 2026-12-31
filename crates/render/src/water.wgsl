// Water (graphics Phase 29): a material's `water` drawn on the water grid
// (water.rs). Compiled after shader.wgsl, whose vertex, instance and
// material bindings it shares; see docs/rendering/water.md.
//
// Waves are Gerstner waves: each moves the surface's corners round in
// circles, so crests sharpen and troughs flatten. The pixel shader works
// out the surface's normal from the same waves plus smaller ripples, then
// mixes what the surface reflects (the sun, lamps, sky, reflection probes
// and, at High, the screen) with what's under it, seen through the water
// by a copy of the solid scene taken before see-through items
// (`scene_copy`), tinted and darkened by how deep it is, with foam where
// it's shallow.

// Gravity, in units a second squared, for how fast waves of a length roll
// (about real gravity, at 0.28 m a unit).
const WATER_GRAVITY: f32 = 35.0;
// How rough the surface itself is: waves give it its shape.
const WATER_ROUGHNESS: f32 = 0.04;
// How much light water reflects head-on.
const WATER_F0: f32 = 0.02;
// How far the sky's reflection's normal leans toward the eye at the most,
// seen edge-on, and from how steep a view it starts to (`fs_water`).
const WATER_FACING_TILT: f32 = 0.3;
const WATER_FACING_FROM: f32 = 0.4;
// The most a pixel's own turning of the normal (`fs_water`, `turned`) adds
// to the squared roughness: enough to soften a glint on a crest, not so much
// that rough water turns matte.
const WATER_SPREAD_MOST: f32 = 0.18;
// How rough water under WATER_SHALLOW_DEPTH units deep is at least, at
// its edge (none from that depth down): a spring's mirror-calm pool caught
// the sun in a blinding white spot (2026-12-25, the second terrain engine
// check).
const WATER_SHALLOW_ROUGHNESS: f32 = 0.3;
const WATER_SHALLOW_DEPTH: f32 = 0.6;
// Waves (units high) from which water's shallows are rippled by them, not
// the bed: none of that roughness from the second on.
const WATER_SHALLOW_WAVES: vec2<f32> = vec2<f32>(0.05, 0.15);
// How many cells across the water grid is. Must match `WATER_GRID` in water.rs.
const WATER_GRID_CELLS: f32 = 64.0;
// A water tile's tangent.w is 2 + its cells across (`render::water_tile`);
// anything above this marks one.
const WATER_TILE_MARK: f32 = 2.5;
// How far a water tile reaches from the camera, in its own cells
// (`scene` `water_lod::TILE_REACH`), and where in that reach it starts to
// slide into the next coarser tile's grid.
const WATER_TILE_REACH: f32 = 96.0;
const WATER_TILE_MORPH: f32 = 0.85;
// The waves the corners move by, and those the pixels' normals add to them.
const CORNER_WAVES: u32 = 8u;
const ALL_WAVES: u32 = 11u;
// How many waves the corners' pinch is shared among: as many as there were
// before the corners moved by eight (2026-12-20), so calm, even water
// (WaveVariation 0, which the four new ones leave alone) is as it was.
const PINCH_WAVES: f32 = 7.0;
// The short-crested waves the fragment shader adds to the normal with
// variation (`water_waves`).
const SPECTRUM_WAVES: u32 = 22u;
// How many steps a screen-space reflection takes, each longer than the last.
const REFLECTION_STEPS: u32 = 24u;
// A screen-space reflection that finds something also looks up and down
// from its ray, up to this many radians for each radian its pixel's normal
// turns across it (`turned`) and for the surface's roughness, from
// `REFLECTION_SOFT_LEAST` to `REFLECTION_SOFT_MOST`, in
// `REFLECTION_LOOKS` steps each way: where one wave reflects the bank and
// the next one the sky over it, the bank's reflection fades out toward
// the sky instead of breaking off (`screen_reflection`).
const REFLECTION_SOFT: f32 = 0.6;
const REFLECTION_SOFT_LEAST: f32 = 0.06;
const REFLECTION_SOFT_MOST: f32 = 0.15;
const REFLECTION_LOOKS: u32 = 2u;
// Where the normal turns from `REFLECTION_CALM_FROM` to
// `REFLECTION_CALM_TO` across a pixel (the square root of `turned`), the
// screen-space reflection's ray follows a normal up to
// `REFLECTION_CALM_MOST` of the way to straight up (`fs_water`).
const REFLECTION_CALM_FROM: f32 = 0.01;
const REFLECTION_CALM_TO: f32 = 0.06;
const REFLECTION_CALM_MOST: f32 = 0.95;
// A depth that keeps the waves whole, for water whose depth isn't known.
const WATER_DEEP: f32 = 1e6;

// A water material's values: `WaterRaw` in renderer/water.rs, in the
// material's `params`.
struct WaterLook {
    // Linear light.
    deep: vec3<f32>,
    clarity: f32,
    height: f32,
    length: f32,
    speed: f32,
    // Radians, from +X toward +Z.
    direction: f32,
    foam: f32,
    refraction: f32,
    // 0 to 1: how much the waves differ from place to place.
    variation: f32,
    // How fast the water flows along X and Z, units a second.
    current: vec2<f32>,
    // The long swell under the waves (`water_swell`): how high its biggest
    // rises, how long it is, and which way it rolls (radians, from +X
    // toward +Z). 0 high is none.
    swell_height: f32,
    swell_length: f32,
    swell_direction: f32,
    // What's held in the water (`water_through`): its colour (linear) and
    // how much, 0 to 1.
    held: vec3<f32>,
    turbidity: f32,
    // 0 to 1: how much what's seen through it takes its colour with depth.
    depth_tint: f32,
    // 0 to 1: how often small rings spread here and there (`water_stirs`).
    disturbance: f32,
}

fn water_look() -> WaterLook {
    let a = maps.params[0];
    let b = maps.params[1];
    let c = maps.params[2];
    let d = maps.params[3];
    // params[4] and [5] are the ground map's (`water_ground_depth`).
    let e = maps.params[6];
    let f = maps.params[7];
    return WaterLook(a.xyz, max(a.w, 0.01), max(b.x, 0.0), max(b.y, 0.1), b.z, b.w, max(c.x, 0.0),
        c.y, clamp(c.w, 0.0, 1.0), d.xy, max(e.x, 0.0), max(e.y, 1.0), e.z, max(f.xyz, vec3<f32>(0.0)),
        clamp(f.w, 0.0, 1.0), clamp(d.z, 0.0, 1.0), clamp(d.w, 0.0, 1.0));
}

// How light crosses water (`WaterLook`): how fast it's soaked up, each of
// red, green and blue, and how fast what's held scatters it, both per
// unit. Clear water soaks the three up alike at one over its clarity; its
// depth tint soaks up fastest the ones its colour has least of (by how
// much less, out of `WATER_TINT_SPREAD`), keeping the average, so it
// doesn't get darker on the whole. Turbidity 1 scatters `WATER_HELD`
// per unit: about a third of what's under shows through a quarter of a
// unit (some 9 cm). Never less than pure water soaks (`WATER_PURE`).
const WATER_TINT_SPREAD: f32 = 0.25;
const WATER_HELD: f32 = 4.0;
// The least water itself soaks up per unit, red, green and blue, whatever's
// in it: pure water's absorption, about 0.35, 0.06 and 0.015 per metre at
// 650, 550 and 450 nm, a unit 0.35 m. Red goes first, so clear water over
// pale sand turns from nearly unseen at the edge through light turquoise to
// blue with depth, by physics rather than a tint. Murkier water (the
// lakes', rivers', ponds' and harbours' looks, and any water less clear
// than about 8 units) soaks more than this in every channel and is
// unchanged by it.
const WATER_PURE: vec3<f32> = vec3<f32>(0.12, 0.021, 0.005);
// Water's index of refraction, for how steeply a view bends going in.
const WATER_IOR: f32 = 1.33;
struct Crossing {
    soaked: vec3<f32>,
    scattered: f32,
}
fn water_crossing(look: WaterLook) -> Crossing {
    let lum = dot(look.deep, vec3<f32>(0.2126, 0.7152, 0.0722));
    let hue = look.deep / max(lum, 1e-4);
    let rate = 1.0 / (hue + WATER_TINT_SPREAD);
    let tinted = rate / max(dot(rate, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-4);
    let soaked = max(mix(vec3<f32>(1.0), tinted, look.depth_tint) / look.clarity, WATER_PURE);
    return Crossing(soaked, look.turbidity * WATER_HELD);
}

// What `depth` units of water let through of what's under it (rgb, the
// rest of each is the water's own light) and the light the water sends
// back toward the eye in its place, lit by `lit`: its own colour where it
// soaks light up, and what it holds where that scatters. With no
// turbidity and no depth tint, `exp(-depth / clarity)` and the deep
// colour, as it was before either.
struct Through {
    kept: vec3<f32>,
    own: vec3<f32>,
}
fn water_through(look: WaterLook, depth: f32, lit: vec3<f32>) -> Through {
    let crossing = water_crossing(look);
    let total = crossing.soaked + vec3<f32>(crossing.scattered);
    let kept = exp(-depth * total);
    let share_held = crossing.scattered / max(total, vec3<f32>(1e-5));
    let own = mix(look.deep, look.held, share_held) * lit * (1.0 - kept);
    return Through(kept, own);
}

// Where the waves move a point of the surface resting at `rest` (over the
// ground), and the surface's normal there.
struct Waves {
    offset: vec3<f32>,
    normal: vec3<f32>,
    // The slopes of the waves too small to draw there (their variance,
    // summed): they still spread the shine, as roughness
    // (`water_roughness`), so water far off, where a pixel spans many
    // ripples, turns from rippled to rough instead of flat.
    unseen: f32,
    // How hard the wind blows on the water there (`water_wind`): 1 on
    // average, less in a calm slick, more in a gust.
    wind: f32,
    // The swell's share of `offset` (`water_swell`): the shore calms it on
    // its own (`water_swell_shore`).
    swell: vec3<f32>,
}

// A number from -1 to 1 for each corner of the noise lattice.
fn water_hash(corner: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(corner.x) * 0x8da6b343u) ^ (bitcast<u32>(corner.y) * 0xd8163841u);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h) * (2.0 / 4294967295.0) - 1.0;
}

// Smooth value noise at `p`: x its value (-1 to 1), yz how fast it changes
// along x and y, so the waves it shapes keep exact normals.
fn water_noise(p: vec2<f32>) -> vec3<f32> {
    let cell = floor(p);
    let f = p - cell;
    let corner = vec2<i32>(cell);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let a = water_hash(corner);
    let b = water_hash(corner + vec2<i32>(1, 0));
    let c = water_hash(corner + vec2<i32>(0, 1));
    let d = water_hash(corner + vec2<i32>(1, 1));
    let k1 = b - a;
    let k2 = c - a;
    let k4 = a - b - c + d;
    return vec3<f32>(a + k1 * u.x + k2 * u.y + k4 * u.x * u.y,
        du * vec2<f32>(k1 + k4 * u.y, k2 + k4 * u.x));
}

// The wind on the water at `rest`, `t` seconds of the waves' own time in
// (time by speed): x how hard it blows there (1 on average), y how far it
// turns from the waves' direction (radians). `swells`: the noise the
// corners' waves rise and calm by there, which the wind follows partly, so
// where the swell calms the chop on it calms too and the water lies
// glassy, and where it rises the chop roughens with it. With variation it gathers
// into wide patches eight of the biggest waves across, gusts in them three
// across and cat's paws one across, each drifting downwind faster than the
// last, and its direction wanders by up to about 35°. So one
// stretch of water lies glassy while the next is ruffled and its chop
// leans another way: the variety that open water has and a sum of waves
// alone doesn't (2026-12-20, Paul on Lumen Pier: "a regularly displaced
// surface ... waves similar in width, height and spacing").
fn water_wind(rest: vec2<f32>, t: f32, look: WaterLook, swells: f32) -> vec2<f32> {
    let variation = clamp(look.variation, 0.0, 1.0);
    if variation <= 0.0 {
        return vec2<f32>(1.0, 0.0);
    }
    let along = vec2<f32>(cos(look.direction), sin(look.direction));
    let size = look.length;
    // Read turned, so the patches line up with neither the world's axes
    // nor the waves.
    let turn = mat2x2<f32>(0.857, 0.515, -0.515, 0.857);
    let wide = water_noise(turn * (rest - along * (0.3 * size * t)) / (size * 8.0) + vec2<f32>(3.7, -8.2));
    let gusts = water_noise(turn * (rest - along * (0.45 * size * t)) / (size * 3.0) + vec2<f32>(-12.4, 5.1));
    let paws = water_noise(turn * (rest - along * (0.7 * size * t)) / size + vec2<f32>(7.9, 19.6));
    let veer = water_noise(turn * (rest - along * (0.2 * size * t)) / (size * 12.0) + vec2<f32>(-21.3, -4.4));
    let gust = wide.x * 0.4 + gusts.x * 0.35 + paws.x * 0.25 + swells * 0.45;
    // Exponential, so the slicks are as much calmer as the gusts are rougher.
    let strength = clamp(exp(2.8 * variation * gust), 0.05, 2.5);
    return vec2<f32>(strength, 0.6 * variation * veer.x);
}

// How much a wave that answers the wind's strength `wind` to the power
// `p` rises there: that power, scaled so its square is 1 on average over
// the water (the wind's strength is about log-normal and capped at 2.5, so
// the root mean square of its power is about e^((0.2 p + 0.185 p²)
// variation²), measured over a wide sea): gusts and slicks move the chop's
// slopes about without making the sea as a whole rougher or calmer.
fn water_gusted(wind: f32, p: f32, variation: f32) -> f32 {
    return pow(wind, p) * exp(-(0.2 * p + 0.185 * p * p) * variation * variation);
}

// The sea's wide shapes at `rest` (`water_waves`, below), seen from high
// up: a bend and two regions. They change over hundreds of units, so the
// vertex shader works them out and the pixel shader takes them as drawn
// between its corners (`WaterOut`), four noise reads a pixel fewer.
struct WaterWide {
    // How far each wave is shifted along x and z, and how that changes
    // along x (`bend_dx`) and along z (`bend_dz`).
    bend: vec2<f32>,
    bend_dx: vec2<f32>,
    bend_dz: vec2<f32>,
    // Two wide noises (value, then slopes along x and z).
    region_a: vec3<f32>,
    region_b: vec3<f32>,
}

// Seen from high up, hundreds of crests at once (2026-12-20, Paul: "waves
// remain too uniform, particularly when viewed from elevated cameras"):
// each wave's own patches (`water_waves_with`) are a few crests across, so far off they average
// out and every wave runs straight across the whole sea. Wider noise,
// about 27 of the biggest waves across, drifting slowly, does two
// things there. It bends every wave (`bend`, a shift along each wave of
// up to about four of the biggest waves, so a crest turns by about ten
// degrees and its spacing stretches and shrinks by a sixth over a few
// dozen crests, as a swell bends over a sea floor or a current), and it
// splits the sea into regions where each wave rises or calms on its own
// (`region_a`, `region_b`, read at each wave's own angle): one stretch
// is ruled by the swell from one way, the next by another.
fn water_wide(rest: vec2<f32>, time: f32, look: WaterLook) -> WaterWide {
    let variation = clamp(look.variation, 0.0, 1.0);
    let scale = 1.0 / (look.length * 3.0);
    let main_dir = vec2<f32>(cos(look.direction), sin(look.direction));
    let perp_dir = vec2<f32>(-main_dir.y, main_dir.x);
    let t = time * look.speed;
    let wide = scale / 9.0;
    let drift_w = (main_dir * 0.006 + perp_dir * 0.004) * t;
    let region_a = water_noise(rest * wide + drift_w + vec2<f32>(41.3, -17.6));
    let region_b = water_noise(rest * (wide * 1.21) - drift_w + vec2<f32>(-23.8, 37.1));
    let bend_a = water_noise(rest * (wide * 1.3) + drift_w * 0.5 + vec2<f32>(8.6, 52.4));
    let bend_b = water_noise(rest * (wide * 1.3) + drift_w * 0.5 + vec2<f32>(-47.2, -11.9));
    let bend_reach = 4.0 * look.length * variation;
    let bend = vec2<f32>(bend_a.x, bend_b.x) * bend_reach;
    // How the bend changes along x and z: rows are d(bend)/dx, d(bend)/dz.
    let bend_dx = vec2<f32>(bend_a.y, bend_b.y) * (bend_reach * wide * 1.3);
    let bend_dz = vec2<f32>(bend_a.z, bend_b.z) * (bend_reach * wide * 1.3);
    return WaterWide(bend, bend_dx, bend_dz, region_a, region_b);
}

// The first `count` waves at `rest`, `time` seconds in, with the sea's
// wide shapes there worked out here (`water_waves_with` takes them drawn).
// How much of a wave `wave_length` long is drawn where the grid's spacing,
// or a pixel's span, is `cell` (0 for none). The corners (`pixels` false)
// keep waves to two cells and more, fading them out between four and two,
// as the CPU's waves do (`core::water::waves`). A pixel shows a wave's
// slope cleanly only over several pixels: until 2026-12-21 the pixel-only
// waves faded between four and two pixels too, and far off a pixel-wide
// ripple's slope flipped from one pixel to the next and one frame to the
// next, so the sea there sparkled like noise (Paul, draft 6: "they look
// like a noise filter and pixelated"). In the fragment shader they fade
// out between ten pixels and four (`cell` there is the geometric mean of
// a pixel's two spans, `fs_water`), and their slopes go to `unseen`.
fn water_fade(wave_length: f32, cell: f32, pixels: bool) -> f32 {
    let across = wave_length / max(cell, 1e-6);
    if pixels {
        return smoothstep(4.0, 10.0, across);
    }
    return clamp((across - 2.0) * 0.5, 0.0, 1.0);
}

// The long swell under the waves: three Gerstner waves of nearly one
// length, from nearly one way, which a storm far off sent (a WaterVolume's
// or Terrain's SwellHeight, SwellLength and SwellDirection). Real swell
// comes in sets: the three are about a fifth and two fifths shorter than
// the biggest and turned a little from it, so they beat, rising together
// into a few big crests and then lying low for a while, and their crests
// run long but not ruler-straight. They're gentle (rounded, barely
// pinched) and long enough for the coarsest tile the camera sees, so
// from the Aerial the sea has a shape under its chop, as real open water
// does (Paul, draft 6, Lumen Pier: "waves still do not look realistic").
// Their offset and the slopes of their height (x and z): the corners move
// by them and the normal follows them, and `core::water::waves` mirrors
// them so floats ride them.
struct Swell {
    offset: vec3<f32>,
    slope: vec3<f32>,
}

fn water_swell(rest: vec2<f32>, time: f32, look: WaterLook, cell: f32) -> Swell {
    var out = Swell(vec3<f32>(0.0), vec3<f32>(0.0));
    if look.swell_height <= 1e-6 {
        return out;
    }
    var lengths = array<f32, 3>(1.0, 0.79, 0.61);
    var heights = array<f32, 3>(0.62, 0.48, 0.34);
    var turns = array<f32, 3>(0.0, 0.21, -0.33);
    var phases = array<f32, 3>(0.0, 2.3, 4.1);
    for (var i = 0u; i < 3u; i++) {
        let angle = look.swell_direction + turns[i];
        let direction = vec2<f32>(cos(angle), sin(angle));
        let wave_length = look.swell_length * lengths[i];
        let height = look.swell_height * heights[i] * water_fade(wave_length, cell, false);
        let k = 6.2831853 / wave_length;
        let speed = sqrt(WATER_GRAVITY * k) * look.speed;
        let phase = k * dot(direction, rest) - speed * time + phases[i];
        // Rounded: a quarter of the pinch that would make the crest a cusp.
        let pinch = 0.25 / max(k * look.swell_height * 1.44, 1.0);
        let c = cos(phase);
        let s = sin(phase);
        out.offset += vec3<f32>(direction.x * pinch * height * c, height * s, direction.y * pinch * height * c);
        out.slope += vec3<f32>(height * c * k * direction.x, pinch * k * height * s, height * c * k * direction.y);
    }
    return out;
}

fn water_waves(rest: vec2<f32>, time: f32, look: WaterLook, count: u32, cell: f32) -> Waves {
    return water_waves_with(rest, time, look, count, cell, water_wide(rest, time, look));
}

// The first `count` waves at `rest`, `time` seconds in. Each smaller wave
// is shorter, lower and turned from the one before, so they don't line up.
// Waves shorter than four `cell`s (the grid's spacing, or the span of a
// pixel; 0 for none) fade out, since the corners are too far apart, or
// the pixels too big, to show them.
//
// With variation, slow noise a few of the biggest waves across breaks the
// sameness: each wave rises and calms in patches of its own (two noises
// mixed at a different angle per wave), and is pushed back and forth
// along itself by two more (a domain warp, also mixed per wave), so its
// crests bend, and differently from the others', instead of running dead
// straight and lining up into a lattice. The patches drift with the
// waves. All of it is smooth and its slopes go into the normal, so the
// lighting follows the shape.
fn water_waves_with(rest: vec2<f32>, time: f32, look: WaterLook, count: u32, cell: f32, sea_wide: WaterWide) -> Waves {
    // Variation moves the waves from an even set (0: one wave rules, each
    // next shorter and lower by about the golden ratio, every crest alike,
    // only four of the corners' eight moving) to a spread one (1), in which
    // no wave rules the others: the eight the corners move by are of
    // comparable height (together as rough as the even four, root mean
    // square), so no single crest runs across the water in parallel
    // stripes; their lengths step down from the biggest to a third of it in
    // ratios far from any small fraction (no two meet again within many
    // crests); they fan out over about ±65° of the direction, and the
    // fourth is a cross swell 75° off it. The three pixel-only waves are
    // chop from wider still.
    // Eight corner waves, then three pixel-only ones. The corners' last four
    // are 0 high in the even set, so they come in only with variation.
    var even_turns = array<f32, 11>(0.0, 0.58, -0.87, 1.34, -0.29, 0.83, -1.12, 0.21, -1.93, 2.47, 0.94);
    var even_lengths = array<f32, 11>(1.0, 0.618, 0.407, 0.263, 0.527, 0.443, 0.377, 0.318, 0.131, 0.082, 0.051);
    var even_heights = array<f32, 11>(1.0, 0.54, 0.31, 0.19, 0.0, 0.0, 0.0, 0.0, 0.085, 0.052, 0.032);
    var spread_turns = array<f32, 11>(0.0, 0.47, -0.61, 1.31, -0.29, 0.83, -1.12, 0.21, -1.07, 2.21, -2.63);
    var spread_lengths = array<f32, 11>(1.0, 0.853, 0.719, 0.613, 0.527, 0.443, 0.377, 0.318, 0.229, 0.157, 0.089);
    var spread_heights = array<f32, 11>(0.62, 0.55, 0.48, 0.42, 0.36, 0.31, 0.27, 0.23, 0.13, 0.075, 0.042);
    var mixes = array<f32, 11>(0.0, 2.13, 4.07, 1.17, 5.81, 2.71, 3.67, 1.93, 5.23, 3.11, 0.67);
    // The angle each wave reads the wide regions at (`region_a`, `region_b`).
    var regions = array<f32, 11>(0.0, 2.51, 4.4, 1.26, 5.65, 3.46, 0.63, 2.83, 1.88, 4.08, 5.03);

    let long_swell = water_swell(rest, time, look, cell);
    if look.height <= 1e-6 {
        return Waves(long_swell.offset, normalize(vec3<f32>(-long_swell.slope.x, 1.0 - long_swell.slope.y, -long_swell.slope.z)), 0.0, 1.0, long_swell.offset);
    }
    let pixels = count == ALL_WAVES;

    let variation = clamp(look.variation, 0.0, 1.0);
    var turns: array<f32, 11>;
    var lengths: array<f32, 11>;
    var heights: array<f32, 11>;
    for (var i = 0u; i < ALL_WAVES; i++) {
        turns[i] = mix(even_turns[i], spread_turns[i], variation);
        lengths[i] = mix(even_lengths[i], spread_lengths[i], variation);
        heights[i] = mix(even_heights[i], spread_heights[i], variation);
    }
    // Noise per unit: patches about three of the biggest waves across.
    let scale = 1.0 / (look.length * 3.0);
    let main_dir = vec2<f32>(cos(look.direction), sin(look.direction));
    let perp_dir = vec2<f32>(-main_dir.y, main_dir.x);
    let t = time * look.speed;
    // Counter-drifting, wind-relative patch velocities so wave groups swell,
    // interfere, and dissipate organically instead of scrolling rigidly.
    let drift_a = (main_dir * 0.021 + perp_dir * 0.013) * t;
    let drift_b = (main_dir * 0.014 - perp_dir * 0.017) * t;
    let drift_c = (-main_dir * 0.009 + perp_dir * 0.019) * t;
    let p_a = rest * scale + drift_a;
    let p_b = rest * (scale * 1.37) + drift_b + vec2<f32>(17.3, -9.1);
    let swell_a = water_noise(p_a);
    let swell_b = water_noise(p_b);
    let warp_a = water_noise(rest * (scale * 0.8) + drift_a * 0.85 + vec2<f32>(-31.7, 5.9));
    let warp_b = water_noise(rest * (scale * 0.8) + drift_b * 0.9 + vec2<f32>(11.2, 43.5));
    // Secondary higher-frequency meander bends wave crests non-linearly.
    let meander = water_noise(rest * (scale * 1.93) + drift_c + vec2<f32>(-7.4, 23.1));
    // Shared wind-gust envelope gathers waves into distinct rougher and calmer
    // patches while individual waves still vary independently inside them.
    let gust_env = clamp(1.0 + 1.25 * variation * (swell_a.x * 0.8 + swell_b.x * 0.2), 0.08, 2.0);
    let wide = scale / 9.0;
    let bend = sea_wide.bend;
    let bend_dx = sea_wide.bend_dx;
    let bend_dz = sea_wide.bend_dz;
    let region_a = sea_wide.region_a;
    let region_b = sea_wide.region_b;
    let regional = 0.55 * variation;
    // The pixel-only waves and ripples ride on the water's current
    // (`look.current`, a WaterVolume's WaterCurrent): a river's ripples
    // run downstream. The corners' waves don't, so floats, which ride
    // those (`core::water::waves`), keep matching them.
    let flowing = rest - look.current * time;
    var wind = vec2<f32>(1.0, 0.0);
    if count == ALL_WAVES {
        wind = water_wind(flowing, t, look, swell_a.x * 0.8 + swell_b.x * 0.2);
    }
    // How much each wave's height swings around itself (a patch can calm
    // it to a sixth), and how far the warp pushes, in units.
    let swing = 1.6 * variation;
    let lowest = 0.1;
    let highest = (1.0 + swing + 0.78 * variation) * 1.1;
    let push = 0.9 * look.length * variation;
    let meander_push = 0.22 * look.length * variation;

    var unseen = 0.0;

    var offset = vec3<f32>(0.0);
    var normal = vec3<f32>(0.0, 1.0, 0.0);
    // Track normalized primary swell height so shorter chop non-linearly
    // steepens on swell crests and relaxes in troughs.
    var swell_lift = 0.0;
    for (var i = 0u; i < count; i++) {
        let angle = look.direction + turns[i];
        let direction = vec2<f32>(cos(angle), sin(angle));
        let wave_length = look.length * lengths[i];
        // The pixel-only three are wind chop, so they rise and calm with
        // the wind's patches (in step with it); the corners' four are
        // swell, which came from far off and doesn't.
        let gusted = select(1.0, water_gusted(wind.x, 1.0, variation), i >= CORNER_WAVES);
        let fade = water_fade(wave_length, cell, pixels);
        let base = look.height * heights[i] * gusted * fade;
        let k = 6.2831853 / wave_length;
        unseen += 0.5 * pow(k * look.height * heights[i] * gusted, 2.0) * (1.0 - fade);
        let speed = sqrt(WATER_GRAVITY * k) * look.speed;
        // Each wave mixes the noises at an angle of its own, so they rise,
        // calm and bend in different places.
        let m = vec2<f32>(cos(mixes[i]), sin(mixes[i]));
        let swell = swell_a * m.x + swell_b * vec3<f32>(m.y, m.y * 1.37, m.y * 1.37);
        // The warp, turned: how far along the wave this point is pushed,
        // plus a secondary meander so crests curve organically.
        let warp = (warp_a * m.x - warp_b * m.y) * direction.x + (warp_a * m.y + warp_b * m.x) * direction.y;
        let m_sign = select(-1.0, 1.0, (i & 1u) == 0u);
        let pushed = push * warp.x + meander_push * m_sign * meander.x;
        let pushed_slope = push * scale * 0.8 * warp.yz + meander_push * m_sign * scale * 1.93 * meander.yz;
        // Non-linear phase and amplitude coupling from primary swells to chop.
        let couple = select(0.0, 0.22 * variation * clamp(swell_lift, -1.0, 1.0), i >= 2u);
        let bent = dot(direction, bend);
        let bent_slope = vec2<f32>(dot(direction, bend_dx), dot(direction, bend_dz));
        let phase = k * (dot(direction, rest) + pushed + bent) - speed * time + f32(i) * 1.7 + couple * 0.6;
        let along = k * (direction + pushed_slope + bent_slope);
        // This wave's own region: how much it rises or calms there.
        let r = vec2<f32>(cos(regions[i]), sin(regions[i]));
        let region = regional * (region_a.x * r.x + region_b.x * r.y);
        let region_slope = regional * (region_a.yz * (wide * r.x) + region_b.yz * (wide * 1.21 * r.y));
        // The swell, kept above `lowest` (flat there).
        let raw = (1.0 + swing * swell.x * 0.7071 + region) * gust_env * (1.0 + couple);
        let amount = max(raw, lowest);
        let amount_slope = select(vec2<f32>(0.0), (swing * swell.yz * 0.7071 * scale + region_slope) * gust_env * (1.0 + couple), raw > lowest);
        let height = base * amount;
        let kh = k * height;
        // How far the corners circle along the wave, as a share of its
        // height: sharp crests, but never so sharp, even with every wave
        // at its crest and highest swing, that the surface loops over itself.
        let pinch = min(0.6 / max(k * base * highest * PINCH_WAVES, 1e-6), 1.0);
        let c = cos(phase);
        let s = sin(phase);
        offset += vec3<f32>(direction.x * pinch * height * c, height * s, direction.y * pinch * height * c);
        if i < 2u {
            swell_lift += s * heights[i];
        }
        // The height's slope: the wave's, plus its swing's.
        let slope = height * c * along + base * s * amount_slope;
        normal -= vec3<f32>(slope.x, pinch * kh * s, slope.y);
    }

    // A sea of short crests (2026-12-19, Paul on Lumen Pier: "the water looks
    // way too symmetrical, like an image"; 2026-12-20: "waves similar in
    // width, height and spacing ... repeating parallel patterns"). Seven
    // waves, however warped, add up to a few long straight crests, and
    // seen across open water those read as one ruled pattern. Real water is
    // a spectrum: many waves of every length, from a broad fan of
    // directions, so no crest runs far before others cross it. In the
    // fragment shader, with variation, add SPECTRUM_WAVES more to the
    // normal only (the corners and the physics keep the first four). They
    // come in pairs: each pair has its own length, spread evenly on a log
    // scale from 1.2 of the biggest down to a thirtieth and jittered in its
    // step, so no two are in a simple ratio, and its own direction, most
    // within about ±50° of the wind, shorter ones wider, one pair in five a
    // cross sea; its two waves cross at about ±20° of that, each with its
    // own phase, so their crests break up. Each is about as steep as
    // the next (a sea's slopes spread evenly over its lengths), and its
    // height follows the wind where it is: lower where it runs across or
    // against the wind's local direction, so as the wind veers other waves
    // lead; and with the wind's strength, the shorter it is the more (in
    // step with it for the longest, as its square for the shortest), so a
    // slick lies glassy and a gust is ruffled. Waves shorter than a few pixels
    // fade, and their slopes go to `unseen`, so they spread the shine.
    if count == ALL_WAVES && variation > 0.0 {
        let steep = min(look.height / max(look.length, 0.5), 0.12) * 6.2831853 * 0.65 * variation
            * sqrt(14.0 / f32(SPECTRUM_WAVES));
        let pairs = SPECTRUM_WAVES / 2u;
        for (var j = 0u; j < SPECTRUM_WAVES; j++) {
            let fj = f32(j);
            // Two waves of each length, either side of the length's own
            // direction: alone, each runs in straight crests as far as it
            // goes, which a glitter path shows as stripes; crossed, they
            // break each other's crests into short ones a length or two long.
            let pair = i32(j / 2u);
            let h_length = water_hash(vec2<i32>(pair, 31));
            let h_turn = water_hash(vec2<i32>(pair, 57));
            let h_phase = water_hash(vec2<i32>(i32(j), 83));
            let u = (f32(pair) + 0.5 + 0.45 * h_length) / f32(pairs);
            // A pair's two waves differ in length by up to a sixth and
            // cross a little unevenly: of one length and at mirrored angles
            // their crests meet in a lattice of diamonds that repeats across
            // the whole sea, which from high up reads as a woven pattern.
            let h_own = water_hash(vec2<i32>(i32(j), 109));
            let wave_length = look.length * 1.2 * exp2(-4.9 * u) * (1.0 + 0.08 * h_own * variation);
            let side = select(-1.0, 1.0, j % 2u == 0u) * 0.35 * mix(0.7, 1.3, u) * (1.0 + 0.3 * h_own * variation);
            var turn = h_turn * (0.55 + 0.45 * h_turn * h_turn) * mix(0.9, 1.5, u) * mix(0.6, 1.0, variation) + side;
            if pair % 5 == 3 {
                turn += select(-1.4, 1.4, h_turn >= 0.0);
            }
            let aligned = max(cos(turn - wind.y), 0.0);
            let across = 0.2 + 0.8 * aligned * aligned;
            let gusted = water_gusted(wind.x, mix(1.0, 2.0, u), variation);
            // A little of each wave's own rise and fall, from the slow
            // patches mixed at its own angle.
            let m = vec2<f32>(cos(fj * 1.13 + 0.4), sin(fj * 1.13 + 0.4));
            let own = max(1.0 + 0.6 * variation * (swell_a.x * m.x + swell_b.x * m.y), 0.2);
            // 1.6: the share the spread directions take back on average.
            let amount = steep * 1.6 * across * gusted * own;
            let fade = water_fade(wave_length, cell, true);
            unseen += 0.5 * amount * amount * (1.0 - fade);
            if fade <= 0.0 {
                continue;
            }
            let angle = look.direction + turn;
            let direction = vec2<f32>(cos(angle), sin(angle));
            let k = 6.2831853 / wave_length;
            let omega = sqrt(WATER_GRAVITY * k) * look.speed;
            let warp = (warp_a * m.x - warp_b * m.y) * direction.x + (warp_a * m.y + warp_b * m.x) * direction.y;
            let pushed = push * 0.35 * warp.x;
            let phase = k * (dot(direction, flowing) + pushed + dot(direction, bend)) - omega * time + 3.1415927 * h_phase;
            let slope = amount * fade * cos(phase);
            // Bent with the corners' waves, its crests turn as theirs do.
            let along = direction + vec2<f32>(dot(direction, bend_dx), dot(direction, bend_dz));
            normal -= vec3<f32>(along.x * slope, 0.0, along.y * slope);
        }
    }

    // In the fragment shader, layer two counter-drifting domain-warped organic
    // capillary ripple fields (with analytic slopes, faded by pixel footprint)
    // that follow the wind's strength squared, so calm slicks stay glassy
    // while gusts and cat's paws carry rich micro-ripples.
    if count == ALL_WAVES && variation > 0.0 {
        let cap_len_a = look.length * 0.115;
        let cap_len_b = look.length * 0.063;
        let fade_a = water_fade(cap_len_a, cell, true);
        let fade_b = water_fade(cap_len_b, cell, true);
        let cap_strength = min(look.height / max(look.length, 0.5), 0.18) * variation
            * min(water_gusted(wind.x, 2.0, variation), 2.5);
        unseen += 0.5 * pow(cap_strength * 0.55, 2.0) * (1.0 - fade_a)
            + 0.5 * pow(cap_strength * 0.35, 2.0) * (1.0 - fade_b);
        // Each layer reads its noise turned (37° and -65° from the world's
        // axes), so neither lines up with the lattice, the waves or the
        // other; its slopes are turned back.
        let turn_a = mat2x2<f32>(0.799, 0.602, -0.602, 0.799);
        let turn_b = mat2x2<f32>(0.423, -0.906, 0.906, 0.423);
        if fade_a > 0.0 && cap_strength > 0.0 {
            let freq_a = 1.0 / cap_len_a;
            let uv_a = turn_a * (flowing * freq_a) + (main_dir * 0.42 + perp_dir * 0.27) * t
                + vec2<f32>(warp_a.x, warp_b.x) * 0.45;
            let r_a = water_noise(uv_a);
            let s_a = transpose(turn_a) * r_a.yz * (cap_strength * 0.55 * fade_a);
            normal -= vec3<f32>(s_a.x, 0.0, s_a.y);
        }
        if fade_b > 0.0 && cap_strength > 0.0 {
            let freq_b = 1.0 / cap_len_b;
            let uv_b = turn_b * (flowing * freq_b) + (main_dir * 0.31 - perp_dir * 0.49) * t
                + vec2<f32>(warp_b.x, -warp_a.x) * 0.35 + vec2<f32>(29.3, -14.7);
            let r_b = water_noise(uv_b);
            let s_b = transpose(turn_b) * r_b.yz * (cap_strength * 0.35 * fade_b);
            normal -= vec3<f32>(s_b.x, 0.0, s_b.y);
        }
    }

    offset += long_swell.offset;
    normal -= long_swell.slope;
    return Waves(offset, normalize(normal), unseen, wind.x, long_swell.offset);
}

struct WaterOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    // Where the point rests when the water is still, over the ground.
    @location(1) rest: vec2<f32>,
    // The surface's own normal, still.
    @location(2) up: vec3<f32>,
    // The item's color (what's under is tinted by it) and opacity.
    @location(3) tint: vec4<f32>,
    @location(4) @interpolate(flat) fade: f32,
    // Soft edge mask for painted water borders (1.0 for standard water meshes).
    @location(5) edge_mask: f32,
    // The sea's wide shapes there (`WaterWide`): bend and bend_dx, then
    // bend_dz and region_a.xy, then region_a.z and region_b.
    @location(6) wide_0: vec4<f32>,
    @location(7) wide_1: vec4<f32>,
    @location(8) wide_2: vec4<f32>,
}

@vertex
fn vs_water(vertex: VertexIn, instance: InstanceIn) -> WaterOut {
    let model = mat4x4<f32>(instance.model_0, instance.model_1, instance.model_2, instance.model_3);
    let normal_matrix = mat3x3<f32>(instance.normal_0, instance.normal_1, instance.normal_2);
    var rest = (model * vec4<f32>(vertex.position, 1.0)).xyz;
    // Painted terrain water encodes an edge mask in tangent.w in [-2, -1];
    // standard meshes (tangent.w = ±1 or 0) clamp to 1.0, and so do tiles.
    let edge_mask = clamp(2.0 + vertex.tangent.w, 0.0, 1.0);
    // The grid's spacing in units, the coarser way.
    var cell = max(length(model[0].xyz), length(model[2].xyz)) / WATER_GRID_CELLS;
    if vertex.tangent.w > WATER_TILE_MARK {
        // A tile of big water (`render::water_tile`, scene's `water_lod`):
        // tangent.w is 2 + its cells across, its UV each corner's cell.
        // A tile reaches WATER_TILE_REACH of its cells from the camera,
        // beyond which the next tile is twice as coarse. Over the last
        // part of that reach its odd corners slide onto their even
        // neighbours and its waves fade as the coarser tile's do, so where
        // the two meet they are the same surface: no crack, no pop.
        cell = length(model[0].xyz) / (vertex.tangent.w - 2.0);
        let reach = WATER_TILE_REACH * cell;
        let morph = smoothstep(WATER_TILE_MORPH * reach, reach, distance(rest, frame.camera_position.xyz));
        if morph > 0.0 {
            let odd = fract(vertex.uv * 0.5) * 2.0;
            let across = vertex.tangent.w - 2.0;
            let slid = vertex.position.xz - odd * morph * vec2<f32>(1.0 / across, length(model[0].xyz) / max(length(model[2].xyz), 1e-6) / across);
            rest = (model * vec4<f32>(slid.x, vertex.position.y, slid.y, 1.0)).xyz;
            cell *= 1.0 + morph;
        }
    }
    let look = water_look();
    let wide = water_wide(rest.xz, frame.clock.x, look);
    let waves = water_waves_with(rest.xz, frame.clock.x, look, CORNER_WAVES, cell, wide);
    // Where it's shallow the waves calm to nothing at the shore, rather
    // than rising over the banks.
    let up = normalize(normal_matrix * vertex.normal);
    let depth = water_depth_at(rest.xz, rest, up);
    let calm = water_shore(depth, look);
    let world = rest + ((waves.offset - waves.swell) * calm + waves.swell * water_swell_shore(depth, look)) * edge_mask;
    var out: WaterOut;
    out.clip_position = frame.view_proj * vec4<f32>(world, 1.0);
    out.world_position = world;
    out.rest = rest.xz;
    out.up = normal_matrix * vertex.normal;
    out.tint = instance.base_color;
    out.fade = instance.emissive_fade.w;
    out.edge_mask = edge_mask;
    out.wide_0 = vec4<f32>(wide.bend, wide.bend_dx);
    out.wide_1 = vec4<f32>(wide.bend_dz, wide.region_a.xy);
    out.wide_2 = vec4<f32>(wide.region_a.z, wide.region_b);
    return out;
}

// The copy of the solid scene at `uv` (0 to 1 across the scene), where
// the camera sees `toward` (any point it sees there): rgb its light, a how
// far it is from the camera in units (`SCENE_COPY_SKY` for the sky). It's
// bound in ambient occlusion's place, which see-through surfaces never
// read (renderer/water.rs). The copy keeps the distance as how much
// farther it is than the water's level along the same ray (water_copy.wgsl),
// which this adds back.
fn scene_copy(uv: vec2<f32>, toward: vec3<f32>) -> vec4<f32> {
    let copy = textureSampleLevel(screen_occlusion_map, screen_occlusion_sampler, uv, 0, 0.0);
    return vec4<f32>(copy.rgb, copy.a + scene_copy_level(toward));
}

// `copy_level_distance` in water_copy.wgsl, along the camera's ray through
// `toward`: how far from the camera it meets the water's level
// (`reflection_probes.w`, its bits), or 0 if it never does.
fn scene_copy_level(toward: vec3<f32>) -> f32 {
    let eye = frame.camera_position.xyz;
    let ray = toward - eye;
    let length_ = length(ray);
    if abs(ray.y) < 1e-5 * length_ {
        return 0.0;
    }
    let t = (bitcast<f32>(frame.reflection_probes.w) - eye.y) / ray.y * length_;
    // (65000: `SCENE_COPY_SKY`, water_copy.wgsl.)
    return select(0.0, min(t, 65000.0), t > 0.0);
}

// Where `world` is on the screen (0 to 1 across, down), and how far in
// front of the camera (z, at most 0 when behind it).
fn screen_point(world: vec3<f32>) -> vec3<f32> {
    let clip = frame.view_proj * vec4<f32>(world, 1.0);
    if clip.w <= 1e-4 {
        return vec3<f32>(-1.0, -1.0, 0.0);
    }
    let ndc = clip.xy / clip.w;
    return vec3<f32>(ndc * vec2<f32>(0.5, -0.5) + 0.5, clip.w);
}

// How deep the water is straight down from `point` on its surface (`up`
// its still normal), in units, from the copy of the solid scene: how far
// the ground behind it on the screen is past it, along the view, leaned
// by the view's slope (as foam reads it). `WATER_DEEP` where that isn't
// known: without the copy (Low), or with something in front of the point.
// A point off the screen reads the screen's nearest edge.
fn water_depth_under(point: vec3<f32>, up: vec3<f32>) -> f32 {
    if frame.reflection_probes.z == 0u {
        return WATER_DEEP;
    }
    let at = screen_point(point);
    if at.z <= 0.0 {
        return WATER_DEEP;
    }
    let eye = frame.camera_position.xyz;
    let dist = distance(eye, point);
    let behind = scene_copy(clamp(at.xy, vec2<f32>(0.0), vec2<f32>(1.0)), point).a;
    if behind < dist - 0.05 {
        return WATER_DEEP;
    }
    let v = (eye - point) / max(dist, 1e-4);
    return (behind - dist) * max(abs(dot(v, up)), 0.05);
}

// Ground maps keep depth as 1 - e^(-depth / WATER_GROUND_SCALE) (the
// shallows get most of the steps), and a texel past WATER_GROUND_UNKNOWN
// found no ground (`core::water::ground`).
const WATER_GROUND_SCALE: f32 = 4.0;
// How far across the ground (units) the waterline's feather takes, where
// the ground map knows the ground: the same soft edge all along a shore,
// steep or flat. (By depth, as the screen's feather goes, a flat shore's
// edge was a blur many units wide and a steeper one's a hard line, so a
// lake's edge widened and narrowed along its bank, 2026-12-29 review.)
const SHORE_EDGE: f32 = 1.2;
// The gentlest slope the feather counts (depth per unit across), so flat
// ground's feather stays a few units wide at most.
const SHORE_FLATTEST: f32 = 0.02;
// How deep (units, by the screen) the water must be to show at all, where
// the ground map's smooth curve lies outside the terrain's own facets: the
// facet's edge then fades in over this, not cut hard by the depth test
// with a bright line of the surf's edge along it.
const SHORE_CUT: f32 = 0.03;
// How far across the ground (units) the shore's surf reaches at most: a
// sea beach (1 in 12 or steeper under the water) keeps its whole `foam`
// (at 2.5 its swash line thinned to nothing, the coast check, 2026-12-29),
// while over a nearly flat plain it's a band this wide, not tens of units.
const SURF_ACROSS: f32 = 12.0;
const WATER_GROUND_UNKNOWN: f32 = 254.5 / 255.0;

// How deep the water is over world `xz` by the item's ground map
// (`render::WaterGround`, in the roughness map's place, placed by
// `maps.params[4]`), or -1 where it doesn't know: no map, off it, or no
// ground found there. The texels are blended before they're decoded, as
// the CPU reads them (`GroundMap::depth_at`), so the waves calm in the
// same place for what floats, and wherever the camera is.
fn water_ground_depth(xz: vec2<f32>) -> f32 {
    let place = maps.params[4];
    if maps.params[5].x < 0.5 {
        return -1.0;
    }
    let uv = (xz - place.xy) * place.zw;
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return -1.0;
    }
    let half = 0.5 / vec2<f32>(textureDimensions(roughness_texture, 0));
    let kept = textureSampleLevel(roughness_texture, material_sampler, clamp(uv, half, 1.0 - half), 0.0).r;
    if kept > WATER_GROUND_UNKNOWN {
        return -1.0;
    }
    return -WATER_GROUND_SCALE * log(1.0 - kept);
}

// Catmull-Rom weights for the four texels round a point `f` of the way
// from the second to the third (`weights`), and their slopes per texel
// (`slopes`).
struct WaterCubic {
    weights: vec4<f32>,
    slopes: vec4<f32>,
}

fn water_cubic(f: f32) -> WaterCubic {
    let f2 = f * f;
    let f3 = f2 * f;
    return WaterCubic(
        vec4<f32>(
            -0.5 * f3 + f2 - 0.5 * f,
            1.5 * f3 - 2.5 * f2 + 1.0,
            -1.5 * f3 + 2.0 * f2 + 0.5 * f,
            0.5 * f3 - 0.5 * f2,
        ),
        vec4<f32>(
            -1.5 * f2 + 2.0 * f - 0.5,
            4.5 * f2 - 5.0 * f,
            -4.5 * f2 + 4.0 * f + 0.5,
            1.5 * f2 - f,
        ),
    );
}

// The ground map's depth over world `xz` read smoothly (Catmull-Rom over
// the 4 by 4 texels round it, each decoded first), and how fast it
// changes along world X and Z: x the depth, yz its slope. x is -1 where
// the map doesn't know (no map, off it, or no ground found near).
//
// The texels are one a terrain sample's corner, so read straight (as
// `water_ground_depth` does) the shore is the terrain's own flat
// triangles: one straight piece every cell, the waterline a chain of
// facets. Read this way it's a smooth curve through the same corners
// (2026-12-29: the shore looked faceted from the bank).
fn water_ground_smooth(xz: vec2<f32>) -> vec3<f32> {
    let place = maps.params[4];
    if maps.params[5].x < 0.5 {
        return vec3<f32>(-1.0, 0.0, 0.0);
    }
    let uv = (xz - place.xy) * place.zw;
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return vec3<f32>(-1.0, 0.0, 0.0);
    }
    let dims = vec2<i32>(textureDimensions(roughness_texture, 0));
    let at = uv * vec2<f32>(dims) - 0.5;
    let first = vec2<i32>(floor(at)) - vec2<i32>(1);
    let f = at - floor(at);
    let wx = water_cubic(f.x);
    let wz = water_cubic(f.y);
    var depth = 0.0;
    var along_x = 0.0;
    var along_z = 0.0;
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            let texel = clamp(first + vec2<i32>(i, j), vec2<i32>(0), dims - vec2<i32>(1));
            let kept = textureLoad(roughness_texture, texel, 0).r;
            if kept > WATER_GROUND_UNKNOWN {
                return vec3<f32>(-1.0, 0.0, 0.0);
            }
            let d = -WATER_GROUND_SCALE * log(1.0 - kept);
            depth += wx.weights[i] * wz.weights[j] * d;
            along_x += wx.slopes[i] * wz.weights[j] * d;
            along_z += wx.weights[i] * wz.slopes[j] * d;
        }
    }
    // Per texel to per unit.
    let per_unit = vec2<f32>(dims) * place.zw;
    return vec3<f32>(max(depth, 0.0), along_x * per_unit.x, along_z * per_unit.y);
}

// How deep the water is under `point` on its surface (resting over
// `rest`, `up` its still normal): the ground map's depth where it knows,
// else what's on the screen says (`water_depth_under`).
fn water_depth_at(rest: vec2<f32>, point: vec3<f32>, up: vec3<f32>) -> f32 {
    let mapped = water_ground_depth(rest);
    if mapped >= 0.0 {
        return mapped;
    }
    return water_depth_under(point, up);
}

// How much of the waves' height water `depth` units deep keeps: none at the
// shore, all from about four times the waves' height down (waves feel the
// bottom and flatten as they reach the shallows).
fn water_shore(depth: f32, look: WaterLook) -> f32 {
    return smoothstep(0.0, max(look.height * 4.0, 0.2), depth);
}

// How much of the swell water `depth` deep keeps: none at the shore, all
// from about four times its height down. The waves keep their own calm
// (`water_shore`), so a swell doesn't flatten the chop over the shallows.
fn water_swell_shore(depth: f32, look: WaterLook) -> f32 {
    return smoothstep(0.0, max(look.swell_height * 4.0, 0.2), depth);
}

// What's seen reflected from `origin` along `dir` among what's on the
// screen: rgb its light, a how sure the hit is (0 for none). The ray
// steps out, each step longer than the last, until it passes behind what
// the screen shows there; then it's narrowed down to the surface it
// crossed. A ray that comes out far behind it (it went under something),
// or leaves the screen, finds nothing; one a little behind it is less
// sure, and so is one whose looks up to `soft` radians over or under it
// soon find nothing there. The hit also fades near the screen's edges
// and the ray's end.
fn screen_reflection(origin: vec3<f32>, dir: vec3<f32>, soft: f32) -> vec4<f32> {
    let eye = frame.camera_position.xyz;
    var stride = 0.4;
    var near = 0.0;
    var far = stride;
    for (var i = 0u; i < REFLECTION_STEPS; i++) {
        let at = screen_point(origin + dir * far);
        if at.z <= 0.0 || any(at.xy < vec2<f32>(0.0)) || any(at.xy > vec2<f32>(1.0)) {
            break;
        }
        if distance(eye, origin + dir * far) > scene_copy(at.xy, origin + dir * far).a {
            for (var j = 0u; j < 5u; j++) {
                let middle = 0.5 * (near + far);
                let point = origin + dir * middle;
                if distance(eye, point) > scene_copy(screen_point(point).xy, point).a {
                    far = middle;
                } else {
                    near = middle;
                }
            }
            let point = origin + dir * far;
            let hit = screen_point(point);
            let scene = scene_copy(hit.xy, point);
            // A ray that went behind what it found (a thin post, a reed, a
            // bank's top edge seen from below) found nothing: it fades out
            // over a second thickness instead of switching to the sky at
            // once. Until 2026-12-30 it switched at once, and with no looks
            // to the sides (below) a bank's reflection on waves broke into
            // hard-edged patches beside the sky's.
            let thick = max(stride * 1.5, 0.5);
            let solid = 1.0 - smoothstep(thick, 2.0 * thick, distance(eye, point) - scene.a);
            if solid <= 0.0 {
                return vec4<f32>(0.0);
            }
            // Looks up and down from the ray, as far out, at each
            // REFLECTION_LOOKS-th of `soft` radians off it: each finds
            // something if the screen shows something there no farther off
            // than the look is off the ray (or nearer), not the sky or the
            // far hill past a bank's top. The find is as sure as
            // the nearer of the two ways keeps finding, so it fades to
            // nothing toward the bank's top edge instead of breaking off.
            let side = normalize(cross(dir, select(vec3<f32>(0.0, 1.0, 0.0),
                vec3<f32>(1.0, 0.0, 0.0), abs(dir.y) > 0.99)));
            let over = cross(side, dir);
            var sure = solid;
            for (var way = -1.0; way < 2.0; way += 2.0) {
                var keeps = 1.0;
                var kept = 0.0;
                for (var k = 1u; k <= REFLECTION_LOOKS; k++) {
                    let tilt = over * (way * soft * f32(k) / f32(REFLECTION_LOOKS));
                    let aside = origin + normalize(dir + tilt) * far;
                    let behind = distance(eye, aside) - scene_copy(screen_point(aside).xy, aside).a;
                    // As near as the look is off the ray: a far off ray's
                    // steps are many units long, too loose a test here.
                    let off = far * length(tilt) + 0.25;
                    keeps *= smoothstep(-2.0 * off, -off, behind);
                    kept += keeps;
                }
                sure = min(sure, (kept + 0.5) / (f32(REFLECTION_LOOKS) + 0.5));
            }
            let edge = 1.0 - smoothstep(0.7, 1.0, max(abs(hit.x * 2.0 - 1.0), abs(hit.y * 2.0 - 1.0)));
            let end = 1.0 - smoothstep(0.75, 1.0, f32(i) / f32(REFLECTION_STEPS));
            return vec4<f32>(scene.rgb, sure * edge * end);
        }
        near = far;
        stride *= 1.3;
        far += stride;
    }
    return vec4<f32>(0.0);
}

// How fast a ring on water spreads (units a second) for one made by
// something of `size` units at the waterline: small rings crawl, a boat's
// wake rolls out faster.
fn ripple_speed(size: f32) -> f32 {
    return 1.4 + 0.45 * size;
}

// The rings spreading on the water at `rest` (`Frame::water_ripples`,
// from what moves through the surface: scene's particles/splashes.rs): xy
// the slope they add to the surface along X and Z, z how much foam they
// leave there. Each is a short packet of waves round a front that spreads
// out at `ripple_speed`, widening and lowering as it goes (its height
// shared over a longer ring) and dying out over `WATER_RIPPLE_LIFE`. Its
// waves are longer for something wider, and fade where a pixel spans
// several (`footprint`), as the waves' own do. A young, high ring foams
// at its crest: the white of a wake.
const WATER_RIPPLE_LIFE: f32 = 3.0;
fn water_ripples(rest: vec2<f32>, footprint: f32) -> vec3<f32> {
    var out = vec3<f32>(0.0);
    let count = min(u32(frame.water_ripple_count.x), MAX_WATER_RIPPLES);
    for (var i = 0u; i < count; i++) {
        let at = frame.water_ripples[2u * i];
        let look = frame.water_ripples[2u * i + 1u];
        let age = at.w;
        let size = max(look.y, 0.05);
        let width = 0.3 + 0.25 * size + 0.3 * age;
        let front = ripple_speed(size) * age;
        let offset = rest - at.xz;
        let d = length(offset);
        let s = d - front;
        if abs(s) > 3.0 * width || age >= WATER_RIPPLE_LIFE {
            continue;
        }
        let wavelength = 0.45 + 0.35 * size;
        let fine = smoothstep(1.5 * footprint, 4.0 * footprint, wavelength);
        let k = 6.2831853 / wavelength;
        // Its height spreads round a longer ring as it grows.
        let height = look.x * exp(-1.2 * age) * (1.0 - age / WATER_RIPPLE_LIFE)
            * inverseSqrt(1.0 + front / size);
        let envelope = exp(-(s * s) / (width * width));
        let wave = cos(k * s);
        let slope = height * envelope * (-2.0 * s / (width * width) * wave - k * sin(k * s));
        out += vec3<f32>(offset / max(d, 1e-3) * slope * fine, 0.0);
        out.z += clamp(height * envelope * max(wave, 0.0) * 9.0 * exp(-2.5 * age), 0.0, 1.0);
    }
    return vec3<f32>(out.xy, min(out.z, 1.0));
}

// Boats' wakes at `rest` (`Frame::water_wakes`, from scene's
// particles/wakes.rs, a ferry's for one): xy the slope they add to the
// surface along X and Z, z how much foam they leave there, w how much
// churned (aerated, green-blue) water. From where a hull's bow has been:
// - its bow wave, white along both sides of the hull, and the waves it
//   sends out in a V behind it, a third as far to each side as it went
//   (the Kelvin wake's 19.5°), that lengthen, widen and lower as they go;
// - behind its stern, the band of white and churned water its propellers
//   leave, its beam wide and slowly widening, white just behind the
//   stern, laced further back, fading over ten lengths and more (a photo
//   of a ferry's wake, 2026-12-29), and two thin lines of foam from the
//   bow's breaking crests down the arms;
// - the waves it pulls along behind it across the V (as long as the
//   speed it went makes them: 2π v² / g);
// - stirred water round its stern while it speeds up, slows or holds
//   against a slip (`churn`).
// All fade with how long ago the bow passed, and with how fast it went
// then (each trail point's w), so a ferry stopping at a slip leaves the
// wake it made out at sea.
const WAKE_AERATED: vec3<f32> = vec3<f32>(0.32, 0.72, 0.64);
const WAKE_GRAVITY: f32 = 28.0; // 9.81 m/s² in units
const WAKE_ANGLE: f32 = 0.354; // tan(19.47°)
fn water_wakes(rest: vec2<f32>, footprint: f32, time: f32) -> vec4<f32> {
    var out = vec4<f32>(0.0);
    let count = min(u32(frame.water_wake_count.x), MAX_WATER_WAKES);
    for (var k = 0u; k < count; k++) {
        let head = frame.water_wakes[4u * k];
        let hull = frame.water_wakes[4u * k + 1u];
        let bounds = frame.water_wakes[4u * k + 2u];
        let range = frame.water_wakes[4u * k + 3u];
        if any(rest < bounds.xy) || any(rest > bounds.zw) {
            continue;
        }
        let bow = head.xy;
        let heading = head.zw;
        let hull_length = max(hull.x, 1.0);
        let beam = max(hull.y, 0.5);
        let speed = hull.z;
        let churn = hull.w;
        // The nearest point of its trail, from the bow back: how far to
        // the side, how far behind the bow along the trail, how long ago
        // the bow was there and how fast it went then.
        let first = u32(range.x);
        let n = min(u32(range.y), MAX_WATER_WAKE_POINTS - first);
        var a = vec4<f32>(bow, 0.0, speed);
        var walked = 0.0;
        var best = length(rest - bow);
        var behind = 0.0;
        var age = 0.0;
        var went = speed;
        var side = rest - bow;
        for (var i = 0u; i < n; i++) {
            let b = frame.water_wake_points[first + i];
            let ab = b.xy - a.xy;
            let span = length(ab);
            var t = 0.0;
            if span > 1e-3 {
                t = clamp(dot(rest - a.xy, ab) / (span * span), 0.0, 1.0);
            }
            let c = a.xy + ab * t;
            let d = length(rest - c);
            if d < best {
                best = d;
                behind = walked + span * t;
                age = mix(a.z, b.z, t);
                went = mix(a.w, b.w, t);
                side = rest - c;
            }
            walked += span;
            a = b;
        }
        let d = best;
        let across = side / max(d, 1e-3);
        // Fast enough to leave a wake at all, then.
        let moving = smoothstep(1.0, 8.0, went);
        // Ahead of the bow there's only a short cushion of water.
        let ahead = max(dot(rest - bow, heading), 0.0);
        let before = exp(-(ahead * ahead) / (0.09 * beam * beam));
        let fine = smoothstep(1.5 * footprint, 4.0 * footprint, 6.0);

        // The V: its arms a third as far out as they're behind the bow.
        let reach = 0.5 * beam + WAKE_ANGLE * behind;
        let s = d - reach;
        let arm_width = 0.08 * beam + 0.035 * behind;
        let wave_length = clamp(0.5 * 6.2831853 * went * went / WAKE_GRAVITY, 4.0, 60.0);
        let waves = exp(-(s * s) / (9.0 * arm_width * arm_width)) * before;
        let lowering = moving * exp(-age / 40.0) * inverseSqrt(1.0 + behind / hull_length);
        // Its crests lie slantwise across the arm, short ones one behind
        // the other (as a hull's diverging waves do), not one long line.
        let arm_slope = 0.035 * min(went / 15.0, 1.5) * lowering * waves
            * sin(6.2831853 * (0.8 * s + 0.6 * behind) / wave_length);
        out.x += across.x * arm_slope * fine;
        out.y += across.y * arm_slope * fine;

        // Across the V, the waves it pulls along.
        let inside = 1.0 - smoothstep(0.6 * reach, reach, d);
        let pulled_length = clamp(6.2831853 * went * went / WAKE_GRAVITY, 8.0, 120.0);
        let pulled = 0.025 * moving * exp(-age / 30.0) * inside * before
            * sin(6.2831853 * behind / pulled_length);
        let back = -heading;
        out.x += back.x * pulled * fine;
        out.y += back.y * pulled * fine;

        // Foam's texture at three sizes: patches, the threads laced round
        // them, and a coarse breaking-up that a far pixel still sees, so
        // from a distance the wake keeps a ragged, broken edge and holes
        // instead of turning into a soft white smear. Each finer one gives
        // way to the coarse one as it grows too small for the pixel.
        let drift = vec2<f32>(0.013, 0.009) * time;
        // Far off, foam lies in streaks along the trail and gathers in
        // clumps and gaps of every size, not in even blobs: its noise is
        // read stretched along the heading and bent by a slower one, and
        // a slower one still thins it in places and thickens it in others.
        let streak = vec2<f32>(0.45 * dot(rest, heading), dot(rest, vec2<f32>(-heading.y, heading.x)));
        let clump = water_foam_noise(streak * 0.009 + 0.1 * drift, footprint * 0.009);
        let bend = vec2<f32>(
            clump - 0.5,
            water_foam_noise(streak * 0.013 + vec2<f32>(3.1, -1.7), footprint * 0.013) - 0.5,
        ) * 40.0;
        let near_shown = 1.0 - smoothstep(FOAM_FLECKS_SHOWN.x, FOAM_FLECKS_SHOWN.y, footprint * 0.12);
        let lace_shown = 1.0 - smoothstep(FOAM_FLECKS_SHOWN.x, FOAM_FLECKS_SHOWN.y, footprint * 0.35);
        let coarse = clamp(
            water_foam_noise((streak + bend) * 0.025 + 0.3 * drift, footprint * 0.025) + 0.35 * (clump - 0.5),
            0.0,
            1.0,
        );
        let coarse_lace = water_foam_noise(rest * 0.05 - 0.3 * drift, footprint * 0.05);
        let near = water_foam_noise((streak + 0.5 * bend) * 0.12 + drift, footprint * 0.12);
        let patches = clamp(mix(coarse, near, near_shown) + 0.3 * (clump - 0.5), 0.0, 1.0);
        let threads = water_foam_noise(rest * 0.35 - drift, footprint * 0.35);
        // Thinned where the clumps are thin, so it doesn't draw the same
        // rings everywhere.
        let lace = mix(
            smoothstep(0.6, 0.9, 1.0 - abs(2.0 * coarse_lace - 1.0)),
            smoothstep(0.7, 0.92, 1.0 - abs(2.0 * threads - 1.0)),
            lace_shown,
        ) * smoothstep(0.2, 0.65, clump + 0.15);

        // Behind the stern, the band of white and churned water: its beam
        // wide, slowly widening, its edge torn by the coarse noise, white
        // and dense just behind the stern, broken into lace further back,
        // and fading out over ten lengths and more (a ferry's at 12 knots:
        // foam for about two minutes, the colour for longer).
        let past_stern = smoothstep(0.8 * hull_length, 1.1 * hull_length, behind);
        let after = max(behind - hull_length, 0.0);
        let band = (0.55 * beam + 0.03 * after) * (0.75 + 0.5 * coarse);
        let in_band = exp(-(d * d) / (band * band));
        let band_foam = in_band * past_stern * moving * exp(-age / 60.0);
        let broken = smoothstep(0.3, 0.7, patches + 0.4 * band_foam - 0.05);
        // Close behind the stern it's nearly all white, for a length or two.
        let wash = in_band * past_stern * moving * exp(-after / (1.5 * hull_length)) * exp(-age / 30.0);
        var foam = band_foam * (0.5 * broken + 0.7 * lace * (0.35 + 0.65 * broken))
            + wash * (0.4 + 0.6 * smoothstep(0.25, 0.6, patches + 0.3 * lace));

        // The bow wave's white: it breaks against the bow and runs back
        // along the hull's sides, then peels away from the shoulder and
        // runs out down the arms of the V as two lines of breaking crests,
        // outside the band, wandering a little, broken, fading over most
        // of a minute. Along the hull it lies against it, as wide as the
        // wave piled there, so it never stands apart from the ship.
        let peel = smoothstep(0.1 * hull_length, 0.75 * hull_length, behind);
        let wander = (coarse_lace - 0.5) * (0.25 * beam + 0.03 * behind) * peel;
        let crest = d - (0.52 * beam + WAKE_ANGLE * behind * peel) + wander;
        let line_width = mix(0.12 * beam, 0.04 * beam, peel) + 0.01 * behind;
        let line = exp(-(crest * crest) / (line_width * line_width)) * before
            // Up against the hull, all the way in to its side.
            + (1.0 - peel) * smoothstep(0.0, -0.1 * beam, crest) * smoothstep(0.3 * beam, 0.45 * beam, d) * before;
        let bow_white = min(line, 1.0) * moving * (0.85 * exp(-behind / (0.35 * hull_length)) + 0.03 * exp(-age / 20.0));
        let arm_foam = min(line, 1.0) * peel * moving * exp(-age / 45.0)
            * inverseSqrt(1.0 + behind / (2.0 * hull_length))
            * smoothstep(0.2, 0.55, patches + 0.1) * (0.55 + 0.45 * lace);
        foam += bow_white * smoothstep(0.25, 0.65, patches + 0.25) + 0.8 * arm_foam;
        var aerated = in_band * past_stern * moving * exp(-age / 100.0) * (0.7 + 0.3 * coarse);

        // Its propellers stirring the water round its ends: a double-ended
        // ferry has them at both, and works them hardest setting off from
        // a slip and coming in to one. The stern's wash streams out behind
        // it; the bow's boils round where it is.
        if churn > 0.0 {
            let across = vec2<f32>(-heading.y, heading.x);
            let r = beam * (0.45 + 0.6 * churn);
            let boil = water_foam_noise(rest * 0.25 + vec2<f32>(0.0, 0.07) * time, footprint * 0.25);
            var stir = 0.0;
            for (var end = 0u; end < 2u; end = end + 1u) {
                let at = select(bow, bow - heading * hull_length, end == 0u);
                let outward = select(heading, back, end == 0u);
                let off = rest - at;
                let out_along = dot(off, outward);
                let out_side = dot(off, across);
                let stretch = select(0.35, select(1.0, 1.8, end == 0u), out_along > 0.0);
                let q = (out_along * out_along) / (r * r * stretch * stretch) + (out_side * out_side) / (r * r);
                stir += churn * select(0.7, 1.0, end == 0u) * exp(-q);
            }
            stir = min(stir, 1.0);
            foam += stir * smoothstep(0.15, 0.55, boil + 0.5 * stir);
            aerated += 1.3 * stir;
        }
        out.z += foam;
        out.w += aerated;
    }
    return vec4<f32>(out.xy, clamp(out.z, 0.0, 1.0), clamp(out.w, 0.0, 1.0));
}

// Small rings that spread now and then here and there on the water
// (`WaterLook::disturbance`): an insect landing, a bubble rising, a drip
// from a plant. The surface is cut into cells `WATER_STIR_CELL` units
// across; each cell may start a ring once every `WATER_STIR_EVERY` seconds
// (a little more or less, by its own hash), at a place and a moment of its
// own, as often as the disturbance says: all from the world's place and
// the clock, so they're the same from any camera. Each ring lives
// `WATER_STIR_LIFE` seconds, its front spreading at `WATER_STIR_SPEED`
// units a second, a short packet of ripples `WATER_STIR_WAVE` long that
// lowers as it widens. A ring reaches into the next cells, so the nine
// round a point are read. Too small to see more than a few pixels across,
// they fade out (`footprint`), and cost nothing past that.
const WATER_STIR_CELL: f32 = 3.0;
const WATER_STIR_EVERY: f32 = 5.0;
const WATER_STIR_LIFE: f32 = 2.4;
const WATER_STIR_SPEED: f32 = 0.55;
const WATER_STIR_WAVE: f32 = 0.16;
// A ring a second old tilts the surface by about 0.07 (its slope): at
// 0.004, faded by the square of its life, they tilted it by 0.03 and
// barely showed (the PC run, 2026-12-24: 59 pixels of 102,400 changed);
// at 0.009 they caught the sun in glints all over the swamp's water.
const WATER_STIR_HEIGHT: f32 = 0.006;
// `water_hash` from 0 to 1.
fn stir_hash(cell: vec2<i32>) -> f32 {
    return 0.5 + 0.5 * water_hash(cell);
}
fn water_stirs(rest: vec2<f32>, time: f32, look: WaterLook, footprint: f32) -> vec2<f32> {
    // Gone before a ripple is only a few pixels long: drawn down to 1.5
    // footprints, their crests flickered between pixels as sun glints over
    // the swamp's mid-ground (the round 10 shots).
    let fine = smoothstep(3.0 * footprint, 8.0 * footprint, WATER_STIR_WAVE);
    if look.disturbance <= 0.0 || fine <= 0.0 {
        return vec2<f32>(0.0);
    }
    let home = floor(rest / WATER_STIR_CELL);
    let k = 6.2831853 / WATER_STIR_WAVE;
    var slope = vec2<f32>(0.0);
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let cell = home + vec2<f32>(f32(i), f32(j));
            let every = WATER_STIR_EVERY * (0.7 + 0.6 * stir_hash(vec2<i32>(cell) + vec2<i32>(17, 3)));
            let shift = every * stir_hash(vec2<i32>(cell) + vec2<i32>(5, 41));
            let round_ = floor((time + shift) / every);
            let age = time + shift - round_ * every;
            let seed = vec2<i32>(cell) * 7 + vec2<i32>(i32(round_) * 13, i32(round_) * 29);
            // Only so many of the cells' turns start a ring.
            if stir_hash(seed + vec2<i32>(3, 7)) > look.disturbance || age >= WATER_STIR_LIFE {
                continue;
            }
            let at = (cell + vec2<f32>(stir_hash(seed), stir_hash(seed + vec2<i32>(11, 1))))
                * WATER_STIR_CELL;
            let offset = rest - at;
            let d = length(offset);
            let s = d - WATER_STIR_SPEED * age;
            let width = 0.08 + 0.12 * age;
            if abs(s) > 3.0 * width {
                continue;
            }
            let life = 1.0 - age / WATER_STIR_LIFE;
            // Rising over its first third of a second: born at full
            // height, a ring's tight first crests were steep enough to
            // catch the sun in a patch of sparkles (the round 10 swamp).
            let height = WATER_STIR_HEIGHT * life * smoothstep(0.0, 0.35, age)
                * inverseSqrt(1.0 + WATER_STIR_SPEED * age / WATER_STIR_WAVE);
            let envelope = exp(-(s * s) / (width * width));
            let along = height * envelope
                * (-2.0 * s / (width * width) * cos(k * s) - k * sin(k * s));
            slope += offset / max(d, 1e-3) * along;
        }
    }
    return slope * fine;
}

// How rough the surface looks at a point with waves `sea`: a calm
// surface's own (rougher as the wind there picks up, for the ripples
// smaller than any wave drawn), spread by the slopes of the waves too
// small to see there (`Waves::unseen`, half of it: the waves' slopes as
// summed overstate what the fine ones spread, judged by eye on a sun's
// glitter path): GGX's alpha squared is about twice a surface's slope
// variance along each way, so adding it widens
// the sun's glitter path and blurs the sky with distance and in rough
// patches, while slicks stay a mirror. `calm`: how much of the waves the
// shore leaves.
fn water_roughness(sea: Waves, calm: f32, turned: f32) -> f32 {
    let still = clamp(WATER_ROUGHNESS * sqrt(sea.wind), WATER_ROUGHNESS * 0.75, WATER_ROUGHNESS * 2.5);
    let alpha = sqrt(pow(still, 4.0) + 0.5 * sea.unseen * calm + turned);
    return clamp(sqrt(alpha), WATER_ROUGHNESS * 0.75, 0.35);
}

// Two turned layers of smooth noise, 0 to 1 and about 0.5 on average: the
// foam's breakup, round-edged at every angle (the clouds' value noise it
// used before showed its square cells along the shore). `spread` is how
// far one pixel reaches in `p`: a layer whose cells are only a pixel or two
// across fades to its average (`FOAM_FLECKS_SHOWN`), as the waves' own
// detail does, since flecks that small only speckle. Until 2026-12-22 they
// were drawn however small, and from Lumen Pier's aerial the shore's foam
// band was a speckle of single pixels.
const FOAM_FLECKS_SHOWN: vec2<f32> = vec2<f32>(0.2, 0.5);
fn water_foam_noise(p: vec2<f32>, spread: f32) -> f32 {
    let shown_a = 1.0 - smoothstep(FOAM_FLECKS_SHOWN.x, FOAM_FLECKS_SHOWN.y, spread);
    let shown_b = 1.0 - smoothstep(FOAM_FLECKS_SHOWN.x, FOAM_FLECKS_SHOWN.y, spread * 2.17);
    let a = water_noise(mat2x2<f32>(0.799, 0.602, -0.602, 0.799) * p).x * shown_a;
    let b = water_noise(mat2x2<f32>(0.423, -0.906, 0.906, 0.423) * p * 2.17 + vec2<f32>(5.3, -2.9)).x
        * shown_b;
    return clamp(0.5 + 0.65 * (0.7 * a + 0.3 * b), 0.0, 1.0);
}

// How much surf whitens the water `depth` deep straight down, at `rest`,
// where it meets a shore or a pile: `look.foam` is how deep it reaches, and
// `spread` how much `depth` changes across the pixel.
// A broken, lacy line along each wave where its swash runs up, coming in
// and drawing back every few seconds (`SURF_PERIOD` in lighting.wgsl, out
// of step along the shore): sharp on its shoreward side, its bubbles
// trailing out to sea behind it, made of threads round holes and gathered
// in places but running the whole length of the wave; and a see-through
// lace of threads left behind it and thinning out to sea, gathered in
// places and gone in others (as the ferry wake's is). Its noise is drawn
// out along the waves' crests, as foam lies along the wave that leaves
// it. Never
// solid white: until 2026-12-29 it was one band, white over the
// shallowest part of `look.foam`, broken by holes a unit across with hard
// edges, which read as spilt paint beside photographs of surf; until
// 2026-12-30 its line was solid white torn into pieces by a coarse noise,
// soft white bars with gaps that read as painted dashes.
fn water_shore_surf(
    rest: vec2<f32>,
    depth: f32,
    spread: f32,
    time: f32,
    look: WaterLook,
    footprint: f32,
    reach: f32,
) -> f32 {
    let drift = vec2<f32>(0.15, 0.11) * time * look.speed + look.current * time;
    // Along the wave and across it: the noise twice as long along the
    // waves' crests, which roll in to the shore. (By the waves' own way,
    // the same over all the water: turned by the ground's slope from pixel
    // to pixel, the world's coordinates swung round and drew whorls.)
    let across = vec2<f32>(cos(look.direction), sin(look.direction));
    let along = vec2<f32>(-across.y, across.x);
    let drawn = vec2<f32>(0.5 * dot(rest, along), dot(rest, across));
    // Each stretch of shore surges in its own time.
    let clump = water_foam_noise(rest * 0.04 + vec2<f32>(7.3, 1.9), footprint * 0.04);
    let surge = 0.5 + 0.5 * sin(shore_surge_angle(rest, time));
    // The swash's front: from near the waterline (drawn back) out to a
    // third of the reach (run up).
    let front = reach * (0.06 + 0.3 * (1.0 - surge));
    // (A pixel and a bit at the least, up to a fifth of the reach:
    // thinner, far off it was gone.)
    let wide = max(reach * (0.05 + 0.04 * clump), min(1.2 * spread, reach * 0.2));
    let coarse = water_foam_noise(drawn * 0.35 - 0.3 * drift, footprint * 0.35);
    // Thinner in places, thicker in others, but never gone: gaps all the
    // way through it made dashes.
    let gathered = smoothstep(0.3, 0.65, coarse + 0.3 * (clump - 0.5));
    // Its front edge wanders a little in and out along the wave.
    let wobble = water_foam_noise(drawn * 1.7 - 0.5 * drift + vec2<f32>(3.3, 7.1), footprint * 1.7);
    let off = (depth - front) / wide + 1.4 * (wobble - 0.5);
    // The line itself: nearly solid, sharp toward the shore, as thick as
    // the wave gathered it. (Lace through all of it left only the walls
    // across the thin line standing, a row of white ticks.)
    // Its edges are two pixels soft at the least: sharper, seen from high
    // up they stepped from pixel to pixel along the shore.
    let thick = 0.35 + 0.65 * gathered;
    let pixel = 2.0 * spread / wide;
    let band = smoothstep(-1.0 - pixel, -0.65 + pixel, off)
        * (1.0 - smoothstep(0.1 - pixel, 0.4 + thick + pixel, off));
    // Behind it, out to sea, the foam it leaves: broad patches with round
    // holes in them, torn apart and fewer the further out, open water
    // between them (a thin web of cracks all the way, it read as a web of
    // straight cracks beside photographs, 2026-12-31). The walls keep one
    // thickness: thinned toward the sea, each wall tapered along itself
    // and the foam bristled with spikes. Cells a unit across and a third
    // of one, half again as long along the wave (drawn out as far as the
    // noise, their walls ran in long spikes).
    let behind_line = max(off - 0.2, 0.0);
    let trailing = smoothstep(-0.3, 0.3, off) * exp(-behind_line / (1.5 + 2.0 * gathered));
    let celled = vec2<f32>(1.5, 1.0) * drawn;
    let fresh = smoothstep(0.1, 0.9, trailing);
    let wide_cells = foam_lace(celled * 1.1 - drift, footprint * 1.1, 0.34);
    let small_cells = foam_lace(celled * 3.2 - drift + vec2<f32>(2.1, 8.4), footprint * 3.2, 0.3);
    let torn_noise = 0.7 * water_foam_noise(drawn * 0.45 - drift, footprint * 0.45)
        + 0.3 * water_foam_noise(drawn * 1.3 - drift + vec2<f32>(7.7, 1.9), footprint * 1.3);
    // (Its edges softer by the pixel's footprint: far off, hard edges
    // speckled.)
    let torn_soft = 0.06 + 0.5 * footprint;
    let torn = smoothstep(0.68 - 0.4 * fresh - torn_soft, 0.68 - 0.4 * fresh + torn_soft, torn_noise);
    let trail_lace = wide_cells * (0.6 + 0.4 * small_cells) * torn;
    // Lace: thin walls round holes (`foam_lace`), in patches with open
    // water between them (all over, it read as an even net).
    let patches = smoothstep(0.4, 0.62, coarse + 0.5 * (clump - 0.5));
    let lace = foam_lace(celled * 0.8 - 0.6 * drift + vec2<f32>(5.0, 1.0), footprint * 0.8, 0.12)
        * patches;
    // Left behind the front, between it and the waterline, and spreading
    // out past it, thinner the further out and as the swash draws back.
    let behind = 1.0 - smoothstep(front, front + reach * 0.35, depth);
    let left = behind * (0.45 + 0.35 * surge) * smoothstep(0.25, 0.7, clump + 0.2);
    // Right at the waterline, a faint edge where the water laps.
    let lap = (1.0 - smoothstep(0.0, reach * 0.06, depth)) * smoothstep(0.0, 0.02, depth);
    let foam = band * (0.5 + 0.3 * gathered) * (0.75 + 0.25 * small_cells)
        + smoothstep(0.0, 0.15, trailing) * (0.5 + 0.5 * trailing) * trail_lace * 0.8 + left * lace * 0.4 + lap * 0.25 * (0.5 + lace);
    return clamp(foam, 0.0, 0.85);
}

// How much a whitecap covers the water at `rest`: a steep sea (high waves
// for their length) breaks where its crests ride high in a gust, in
// patches that drift downwind and are torn into streaks along it. Gentle
// water never does, whatever its height, and none without foam.
fn water_whitecaps(rest: vec2<f32>, time: f32, look: WaterLook, sea: Waves, footprint: f32)
    -> f32 {
    let steepness = look.height / max(look.length, 0.5);
    let sea_state = smoothstep(0.028, 0.06, steepness) * min(look.foam * 2.0, 1.0);
    if sea_state <= 0.0 {
        return 0.0;
    }
    let crest = smoothstep(0.7, 1.5, sea.offset.y / max(look.height, 1e-3));
    let gust = smoothstep(0.9, 1.6, sea.wind);
    let along = vec2<f32>(cos(look.direction), sin(look.direction));
    let across = vec2<f32>(-along.y, along.x);
    // Streaked: stretched three times along the wind.
    let at = rest - look.current * time - along * (look.length * 0.3 * time * look.speed);
    let scale = 2.5 / max(look.length, 0.5);
    let p = vec2<f32>(dot(at, along) * 0.33, dot(at, across)) * scale;
    let broken = smoothstep(0.45, 0.75, water_foam_noise(p, footprint * scale));
    return clamp(sea_state * crest * gust * broken * 1.4, 0.0, 0.85);
}

@fragment
fn fs_water(in: WaterOut) -> @location(0) vec4<f32> {
    let pixel = in.clip_position.xy;
    // How much of the surface one pixel spans, before anything branches:
    // ripples shorter than a few pixels would only sparkle, so they fade.
    let footprint = length(fwidth(in.rest));
    // The waves' measure of it: the geometric mean of the pixel's two
    // spans. Seen at a slant a pixel is long toward the horizon and narrow
    // across, and the longer span alone (or both summed) faded the chop
    // a few units off a beach as if it were far away.
    let wave_footprint = sqrt(length(dpdx(in.rest)) * length(dpdy(in.rest)));
    let straight = scene_copy(pixel * frame.ambient_occlusion.zw, in.world_position);
    // How steep what the copy shows under the pixel is, by how the point it
    // shows moves across the pixel's neighbours: 1 for a wall or a pile, 0
    // for a beach or a floor. The depth along the view is how far below the
    // surface that point is only for something lying flat; for a pile it's
    // a few units below where the view meets it, however deep the water is
    // round it. Until 2026-12-22 a pile seen from low down was taken for a
    // beach a few units across: Lumen Pier's piles stood in a pale box of
    // foam and see-through water down to where the view met them.
    let to_surface = in.world_position - frame.camera_position.xyz;
    let seen_at = frame.camera_position.xyz
        + to_surface * (straight.a / max(length(to_surface), 1e-4));
    let seen_normal = cross(dpdx(seen_at), dpdy(seen_at));
    let seen_length = length(seen_normal);
    let steep = select(0.0, 1.0 - smoothstep(0.35, 0.7, abs(seen_normal.y) / seen_length),
        seen_length > 1e-8);
    let look = water_look();
    let time = frame.clock.x;
    let up = normalize(in.up);
    let wide = WaterWide(in.wide_0.xy, in.wide_0.zw, in.wide_1.xy, vec3<f32>(in.wide_1.zw, in.wide_2.x), in.wide_2.yzw);
    let sea = water_waves_with(in.rest, time, look, ALL_WAVES, wave_footprint, wide);
    let waves = sea.normal;
    let eye = frame.camera_position.xyz;
    let dist = length(eye - in.world_position);
    // How much the depth along the view changes across the pixel, for the
    // surf's line to stay a pixel or so wide far off (before the discard
    // below: derivatives need every pixel of the quad).
    let depth_spread = fwidth(straight.a - dist);
    // The surface's slopes calm with its corners at the shore (a little
    // ripple stays). Far off, the ripples too small for a pixel already
    // went into the roughness, so the waves left only ease a little.
    let bed_depth = water_depth_at(in.rest, in.world_position, up);
    let calm = max(water_shore(bed_depth, look), 0.25);
    let far = 1.0 - 0.15 * smoothstep(look.length * 6.0, look.length * 40.0, dist);
    // Rings spreading from what moves through the water ride on its waves.
    let wake = water_wakes(in.rest, footprint, time);
    let rings = water_ripples(in.rest, footprint)
        + vec3<f32>(water_stirs(in.rest, time, look, footprint), 0.0) + wake.xyz;
    let n = normalize(mix(up, waves, calm * far) - vec3<f32>(rings.x, 0.0, rings.y));
    // How much the normal turns across the pixel: what's drawn of the waves
    // (not what faded into `unseen`) still bends within a pixel at sharp
    // crests and ripples, and a narrow glint caught on that bend lit one
    // pixel and not the next, a sparkle that flickered as the waves moved
    // (the PC's Lumen Pier close-up with PR 972, 2026-12-21: "single-pixel
    // white sparkles on highlight edges"). That spread widens the shine as
    // roughness does (specular anti-aliasing, Kaplanyan and Hoffman 2016),
    // so a glint spans the pixels its crest does. Before the discard below:
    // derivatives need every pixel of the quad.
    let dn_x = dpdx(n);
    let dn_y = dpdy(n);
    let turned = min(0.5 * (dot(dn_x, dn_x) + dot(dn_y, dn_y)), WATER_SPREAD_MOST);
    if dithered_out(in.fade, pixel) {
        discard;
    }
    let v = (eye - in.world_position) / max(dist, 1e-4);
    let f0 = vec3<f32>(WATER_F0);
    // Very shallow water (a spring's pool, a ford) is rippled by the bed
    // under it: its sun glint spreads and dims, not one blinding spot.
    // (Only still water's: a beach's shallows have their waves' own
    // ripples, and roughened as well they were a grey film over the sand.)
    let still_shallows = 1.0 - smoothstep(WATER_SHALLOW_WAVES.x, WATER_SHALLOW_WAVES.y, look.height);
    let roughness = max(water_roughness(sea, calm, turned), WATER_SHALLOW_ROUGHNESS
        * (1.0 - smoothstep(0.0, WATER_SHALLOW_DEPTH, bed_depth)) * still_shallows);
    // Seen at a slant, the faces of the waves turned toward the eye are the
    // ones seen, and the ones turned away hide behind the crests: the sky's
    // reflection is off those, steeper to the view than the pixel's
    // average normal, so less of a mirror and reflecting the sky higher
    // up, bluer than the haze along the horizon. Off the average, the sea a
    // few hundred units out was a near white mirror of that haze, where
    // photos show it deep blue (2026-12-31). Tilted toward the eye by up
    // to `WATER_FACING_TILT` as the view lowers toward edge-on, more where
    // the waves are high.
    let toward = v - up * dot(v, up);
    let edge_on = 1.0 - smoothstep(0.0, WATER_FACING_FROM, dot(n, v));
    let rough_sea = clamp(look.height / 0.3, 0.25, 1.0);
    let facing = normalize(n + toward * (WATER_FACING_TILT * edge_on * rough_sea));
    let reflectance = ambient_specular(f0, roughness, max(dot(facing, v), 1e-4));
    let environment = frame.sky_top.w;

    // What the surface reflects: the sun's and lamps' glints, the sky and
    // the reflection probes, and at High what's on the screen, and with
    // ray tracing what rays find where the screen has nothing (LE5).
    var color = shade_surface(in.world_position, up, facing, pixel, vec3<f32>(0.0), 0.0,
        roughness, 1.0, f0, false, false);
    // Seen at a slant, a wave's far face turns many reflections down into
    // the water, where they'd find what's under it (or the next wave). Real
    // water there reflects what stands just over the horizon, so those are
    // lifted to skim it: the pier, its posts and the wheel's lights stretch
    // down the water in streaks instead of breaking off.
    var r = reflect(-v, n);
    let rise = dot(r, up);
    if rise < 0.03 {
        r = normalize(r + up * (0.03 - rise));
    }
    if frame.reflection_probes.y != 0u {
        let soft = clamp(REFLECTION_SOFT * (sqrt(turned) + roughness * roughness),
            REFLECTION_SOFT_LEAST, REFLECTION_SOFT_MOST);
        // Waves only a few pixels across (far off, or fine ripples) turned
        // one pixel's ray over a bank's top and the next one's into it, so
        // the bank's reflection broke into specks that flickered as the
        // ripples moved. There the ray follows a calmer normal, as a
        // pixel's ripples average out, so what it finds comes in whole
        // bands, and `soft` fades each band's edge into the sky.
        let calm_ray = smoothstep(REFLECTION_CALM_FROM, REFLECTION_CALM_TO, sqrt(turned));
        var ray = reflect(-v, normalize(mix(n, up, calm_ray * REFLECTION_CALM_MOST)));
        let ray_rise = dot(ray, up);
        if ray_rise < 0.03 {
            ray = normalize(ray + up * (0.03 - ray_rise));
        }
        let hit = screen_reflection(in.world_position, ray, soft);
        var traced = vec4<f32>(0.0);
        if hit.w < 0.999 {
            traced = traced_reflection(in.world_position + up * 0.05, r);
        }
        if hit.w > 0.0 || traced.w > 0.0 {
            // What's found takes the place of what the surface already
            // reflects: the probes and the sky along its own reflection, not
            // the lifted one. A far face's reflection points down, where the
            // probes show the ground; taking the sky by the horizon out of
            // that (until 2026-12-22) drove its blue and green below zero, so
            // the Aquatic sample's wave pool showed red and yellow blotches
            // wherever it reflected its walls. Never below black either way.
            let shown = reflected(in.world_position, reflect(-v, facing), roughness, environment);
            let found = mix(mix(shown, traced.rgb, traced.w), hit.rgb, hit.w);
            color = max(color + reflectance * (found - shown), vec3<f32>(0.0));
        }
    }

    // Light the water scatters back from inside, lit as a matte surface
    // facing up would be, and the foam likewise.
    let lit = frame.sun_radiance.rgb * max(dot(up, frame.sun_direction.xyz), 0.0)
        * sun_visibility(in.world_position, up, pixel)
        * cloud_shadow(frame.clouds, in.world_position, frame.sun_direction.xyz) / PI
        + surrounding_diffuse(in.world_position, up, environment);
    let scattered = look.deep * lit;
    let through = 1.0 - reflectance.x;

    let edge_fade = smoothstep(0.0, 1.0, clamp(in.edge_mask, 0.0, 1.0));
    let whitecaps = water_whitecaps(in.rest, time, look, sea, footprint) * calm;
    var alpha = 1.0;
    if frame.reflection_probes.z != 0u {
        // What's under, bent by the waves (less where it's shallow or near
        // a feathered painted border), unless the bent point shows something
        // in front of the water.
        // (Against a pile, fully: its foot below the surface wobbles as
        // the waves pass, as the floor does.)
        let shallow = max(clamp(straight.a - dist, 0.0, 1.0), steep);
        let bend = (n - up) * look.refraction * shallow * edge_fade;
        let bent = in.world_position + vec3<f32>(bend.x, 0.0, bend.z);
        var under = scene_copy(screen_point(bent).xy, bent);
        if under.a < dist {
            under = straight;
        }
        let depth = max(under.a - dist, 0.0);
        // How deep it is right here, for the shore's feather and foam: by
        // the copy straight under the pixel, not where the waves bend the
        // view, which a ripple a pixel across moves up and down a sloping
        // beach, so the waterline and the foam's edge were grainy (until
        // 2026-12-22).
        let along = max(straight.a - dist, 0.0);
        // Against something steep (`steep`), how far along the view it is:
        // a band round a pile as wide as the foam reaches.
        let vertical_depth = mix(along * max(dot(v, up), 0.05), along, steep);
        // Smooth shoreline feather over the shallowest 0.14 units so water
        // blends seamlessly into terrain without a harsh or flickering seam.
        // Where the ground map knows the ground, the feather is its smooth
        // read instead, over `SHORE_EDGE` across the ground from where it
        // meets the water: the waterline a curve rather than the terrain's
        // facets, and as soft on a flat shore as on a steep one. Against
        // something steep the screen's still rules.
        let ground = water_ground_smooth(in.rest);
        var shore_fade = smoothstep(0.0, 0.14, vertical_depth);
        if ground.x >= 0.0 {
            let across = ground.x / max(length(ground.yz), SHORE_FLATTEST);
            shore_fade = min(mix(smoothstep(0.0, SHORE_EDGE, across), shore_fade, steep),
                smoothstep(0.0, SHORE_CUT, vertical_depth));
        }
        // How far the light from what's under goes through the water to
        // the eye: down the view bent at the surface (water's index 1.33),
        // so never more than 1.5 times the depth straight down. The
        // straight line along the view, used before, is many times the
        // depth at a beach's low angles, so the first metre over the sand
        // was as dark as the deep (2026-12-29, beside photos of a beach's
        // pale shallows). Against a pile, along the view as before.
        let cos_in = max(dot(v, up), 0.0);
        let cos_bent = sqrt(1.0 - (1.0 - cos_in * cos_in) / (WATER_IOR * WATER_IOR));
        let path = mix(depth * max(cos_in, 0.05) / cos_bent, depth, steep);
        let crossed = water_through(look, path, lit);
        // And the sunlight lighting what's under came down through as much
        // water first, bent the same way (the copy of the scene has it lit
        // in air): without it a sandy bed three metres down was as bright
        // as one a hand's width under, and the sea never deepened in colour
        // (2026-12-31). Not against a pile or a wall, lit from the side.
        let sun_cos = max(dot(up, frame.sun_direction.xyz), 0.1);
        let sun_bent = sqrt(1.0 - (1.0 - sun_cos * sun_cos) / (WATER_IOR * WATER_IOR));
        let crossing = water_crossing(look);
        let down = depth * max(cos_in, 0.05) / sun_bent * (1.0 - steep);
        let lit_under = exp(-down * (crossing.soaked + vec3<f32>(crossing.scattered)));
        var water = color + through * (under.rgb * in.tint.rgb * crossed.kept * lit_under + crossed.own);
        if look.foam > 0.0 {
            // Depth straight down, from depth along the view (or the
            // distance to a pile).
            // (Not against a pile or a wall, where the depth jumps from
            // pixel to pixel at its sides: the line spread over the water
            // in front of it.)
            let spread = depth_spread * max(dot(v, up), 0.05) * (1.0 - steep);
            // On gentle ground the surf reaches no further across it than
            // `SURF_ACROSS`: by depth alone, water a few tenths of a unit
            // deep over a plain or a flat bank was all foam, a wide white
            // rim like snow round a calm lake (2026-12-29). Against
            // something steep it reaches as far as it did.
            var reach = look.foam;
            if ground.x >= 0.0 {
                let across = length(ground.yz) * SURF_ACROSS;
                reach = mix(min(reach, across), reach, steep);
            }
            let surf = water_shore_surf(in.rest, vertical_depth, spread, time, look, footprint,
                reach);
            water = mix(water, vec3<f32>(0.9) * lit, surf);
        }
        water = mix(water, vec3<f32>(0.9) * lit, whitecaps);
        // Churned water behind a boat: lighter and greener with the air in
        // it, before its white.
        water = mix(water, WAKE_AERATED * lit, wake.w * 0.5);
        if rings.z > 0.0 {
            // A wake's white, broken up as the shore's is.
            let broken = smoothstep(0.2, 0.8, water_foam_noise(in.rest * 2.3 + vec2<f32>(0.0, time), footprint * 2.3) + rings.z - 0.4);
            water = mix(water, vec3<f32>(0.9) * lit, rings.z * broken * 0.8);
        }
        // A see-through part's water, shallow shorelines, and painted water
        // borders fade smoothly over what's behind them.
        color = mix(straight.rgb, water, clamp(in.tint.a * shore_fade * edge_fade, 0.0, 1.0));
    } else {
        // Low: no copy of the scene, so the water is blended over it.
        // What it holds lightens it as it would a few units deep.
        let held = water_through(look, 4.0, lit);
        let own = mix(scattered, held.own / max(1.0 - held.kept, vec3<f32>(1e-4)),
            look.turbidity);
        color += through * own + (rings.z * 0.5 + whitecaps) * vec3<f32>(0.9) * lit
            + (wake.w * 0.4 * WAKE_AERATED + wake.z * 0.35 * vec3<f32>(0.9)) * lit;
        alpha = clamp(in.tint.a * edge_fade * mix(0.75, 1.0, reflectance.x), 0.0, 1.0);
    }
    // Premultiplied, as every see-through scene pipeline blends
    // (`create_pipeline_for`); the refracted path's alpha is 1.
    return vec4<f32>(fogged(frame.fog, eye, in.world_position, color) * alpha, alpha);
}
