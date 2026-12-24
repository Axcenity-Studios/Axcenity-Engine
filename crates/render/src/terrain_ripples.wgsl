// Wind ripples on a terrain layer (`Ripples` in draw_list.rs), drawn over
// the layer's own maps: the small crests wind leaves across sand, snow or
// a beach. Compiled after terrain.wgsl, whose `blended_layers` bends each
// layer's sample by `layer_rippled`.
//
// Each size of ripple is a crest every `scale` units across the wind, its
// profile gentle on the side the wind came from and steeper on the side it
// went to (as real ripples and the landscape generator's dunes are). To
// keep them from reading as ruled stripes they are:
// - bent: a slow noise and a quicker, smaller one move their phase, so
//   crests wander and wave;
// - forked: in patches a copy half a crest along takes over, so crests
//   end, split and join where the two meet (the "defects" of real ripple
//   fields);
// - broken: in larger patches they fade nearly away;
// - turned by the ground: the phase also climbs with the ground's height,
//   so crests swing round a dune's flanks rather than cutting straight
//   across them;
// - thinned on steep faces (gone past `max_slope_degrees`) and on lee
//   faces, sheltered from the wind.
// Up to three sizes ride on one another (the main ripples, fine ones on
// them, broad swells under them), as many as the texture quality allows.
// Each fades out as its crests shrink to a few pixels apart, so nothing
// shimmers far off; what it hid becomes a little roughness instead.
// Everything is worked out from the position alone: the same ground looks
// the same every frame, on every machine.

// The share of a ripple's width its gentle, windward side takes.
const RIPPLE_STOSS: f32 = 0.68;
// How sharp a ripple's crest is, 0 (rounded) to 1 (an edge).
const RIPPLE_SHARP: f32 = 0.6;
// A crest's height above its trough at strength 1, in its own widths.
const RIPPLE_HEIGHT: f32 = 0.17;
// How much lighter a crest is than its trough at strength 1, either way
// of the ground's own colour: wind sorts the grains, the coarser and
// paler ones left on the crests and the finer, darker ones in the
// troughs, so ripples show even with the sun high, where their slopes
// barely shade (the round 10 shots at noon read as flat sand).
const RIPPLE_TINT: f32 = 0.24;
// How many crest widths the phase climbs per crest width of the ground's
// rise: how far crests swing round a slope. At 1 the round 10 low-sun
// shots showed the crests tracing a dune's height lines like a contour map.
const RIPPLE_FOLLOW: f32 = 0.3;
// Pixels-per-crest: fully drawn while a crest is wider than x of a pixel's
// footprint across the ground, gone once it's narrower than y.
const RIPPLE_FADE: vec2<f32> = vec2<f32>(0.1, 0.3);
// How much faded ripples roughen the ground, at strength 1 with every size
// gone.
const RIPPLE_ROUGHEN: f32 = 0.12;

// One ripple field's height and how it changes: x the height (-0.5 in a
// trough to 0.5 on a crest, times how much shows), yz its rise per unit of
// the layer's X and Z, in crest heights.
struct RippleField {
    height: f32,
    slope: vec2<f32>,
}

// How a layer's ripples change its sample: the slope they give the
// ground (units up per unit along the layer's X and Z), their height (-0.5
// to 0.5, times strength and how much shows) and the roughness they add.
struct Rippled {
    slope: vec2<f32>,
    height: f32,
    roughen: f32,
}

// A well mixed number from 0 to 1 for integer cell `i` (by integers, so far
// cells don't repeat as `hash`'s sine does when it runs out of precision).
fn ripple_hash(i: vec2<f32>, seed: u32) -> f32 {
    let q = bitcast<vec2<u32>>(vec2<i32>(i));
    var h = (q.x * 0x8da6b343u) ^ (q.y * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h ^= h >> 15u;
    h *= 0x2c1b3c6du;
    h ^= h >> 12u;
    h *= 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h) * (1.0 / 4294967295.0);
}

// Smooth value noise from 0 to 1, one bump per unit, and its rise per
// unit along x and y (yz).
fn ripple_noise(p: vec2<f32>, seed: u32) -> vec3<f32> {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = ripple_hash(i, seed);
    let b = ripple_hash(i + vec2<f32>(1.0, 0.0), seed);
    let c = ripple_hash(i + vec2<f32>(0.0, 1.0), seed);
    let d = ripple_hash(i + vec2<f32>(1.0, 1.0), seed);
    let k = a - b - c + d;
    return vec3<f32>(
        a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y,
        du.x * ((b - a) + k * u.y),
        du.y * ((c - a) + k * u.x));
}

// A ripple's profile at `phase` (one ripple per 1), from 0 in the trough to
// 1 on the crest, and its rise per unit of phase: up the windward side over
// `RIPPLE_STOSS` of it, down the steeper lee side over the rest. Rounded in
// the trough, and `RIPPLE_SHARP` of the way from rounded to a sharp edge on
// the crest, as wind-blown sand's are.
fn ripple_profile(phase: f32) -> vec2<f32> {
    let t = fract(phase);
    if t < RIPPLE_STOSS {
        let x = t / RIPPLE_STOSS;
        return vec2<f32>(mix(x * x * (3.0 - 2.0 * x), x * x, RIPPLE_SHARP),
            mix(6.0 * x * (1.0 - x), 2.0 * x, RIPPLE_SHARP) / RIPPLE_STOSS);
    }
    let y = (t - RIPPLE_STOSS) / (1.0 - RIPPLE_STOSS);
    let rest = 1.0 - y;
    return vec2<f32>(mix(1.0 - y * y * (3.0 - 2.0 * y), rest * rest, RIPPLE_SHARP),
        -mix(6.0 * y * rest, 2.0 * rest, RIPPLE_SHARP) / (1.0 - RIPPLE_STOSS));
}

// One size of ripples, `scale` units from crest to crest, across `wind` (a
// unit vector in the layer's X and Z), at `p` (the layer's X and Z) on
// ground standing `y` high and rising `rise` per unit, with `breakup` (0 to
// 1). `seed` keeps each size's patches its own.
fn ripple_field(
    p: vec2<f32>, y: f32, rise: vec2<f32>, wind: vec2<f32>, scale: f32, breakup: f32, seed: u32,
) -> RippleField {
    let q = p / scale;
    // Bent: the phase wanders by up to about a crest over seven crests.
    let bend = ripple_noise(q / 7.0, seed);
    let bend_amount = 1.4 * breakup;
    // And wave: a quicker, smaller wander, so no crest runs straight for
    // long (even rows read as corduroy in a low sun).
    let wave = ripple_noise(q / 2.3 + 31.1, seed + 3u);
    let wave_amount = 0.5 * breakup;
    let phase = dot(q, wind) + RIPPLE_FOLLOW * y / scale + (bend.x - 0.5) * bend_amount
        + (wave.x - 0.5) * wave_amount;
    let phase_rise = wind + RIPPLE_FOLLOW * rise + bend.yz * (bend_amount / 7.0)
        + wave.yz * (wave_amount / 2.3);
    // Forked: in patches about five crests across, the copy half a crest
    // along takes over.
    let fork = ripple_noise(q / 4.6 + 13.7, seed + 1u);
    let forking = min(breakup * 1.6, 1.0);
    let t = saturate((fork.x - 0.38) / 0.24);
    let fork_share = t * t * (3.0 - 2.0 * t) * forking;
    let fork_rise = (6.0 * t * (1.0 - t) / 0.24 * forking / 4.6) * fork.yz;
    let a = ripple_profile(phase);
    let b = ripple_profile(phase + 0.5);
    let h = mix(a.x, b.x, fork_share);
    let dh = mix(a.y, b.y, fork_share) * phase_rise + (b.x - a.x) * fork_rise;
    // Broken: in patches about twenty crests across they fade nearly away.
    let patches = ripple_noise(q / 23.0 + 5.3, seed + 2u).x;
    let shown = 1.0 - 0.8 * breakup * smoothstep(0.3, 0.75, patches);
    var out: RippleField;
    out.height = (h - 0.5) * shown;
    // `dh` is per unit of `q`; per unit of `p` it's 1 / scale of that, and
    // a crest is `scale` units wide: in crest heights per unit it's `dh`.
    out.slope = dh * shown;
    return out;
}

// How layer `index`'s ripples change it at `placed` (where the layers are
// placed), on ground facing `n` there, with `dpx` and `dpy` how `placed`
// changes across the screen. All 0 where it has none.
fn layer_rippled(index: u32, placed: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>, n: vec3<f32>)
    -> Rippled {
    var out: Rippled;
    out.slope = vec2<f32>(0.0);
    out.height = 0.0;
    out.roughen = 0.0;
    // PHONE INSTEAD: return out;
    let ripples = terrain.layers[index].ripples;
    let shape = terrain.layers[index].ripple_shape;
    let strength = ripples.x;
    if strength <= 0.0 || n.y <= 0.0 {
        return out;
    }
    let scale = max(ripples.y, 0.001);
    let wind = ripples.zw;
    let breakup = shape.x;
    let detail = shape.z;
    // Steep faces hold none (a slip face's sand slides), nor do faces in
    // the lee, turned away from the wind and sheltered from it.
    let steep = smoothstep(shape.y, shape.w, n.y);
    let lee = smoothstep(0.08, 0.35, dot(n.xz, wind));
    let held = steep * (1.0 - 0.85 * lee);
    // The ground's rise per unit along X and Z, from its normal.
    let rise = -n.xz / max(n.y, 0.05);
    // A pixel's footprint across the ground, in units.
    let footprint = max(length(dpx), length(dpy));
    // Each size: its width, its share of the slope (each the same steepness
    // for its width, so the broad swells rise highest), its turn from the
    // wind, and how much of it the texture quality draws.
    var slope = vec2<f32>(0.0);
    var height = 0.0;
    var lost = 0.0;
    var total = 0.0;
    for (var size = 0u; size < 3u; size++) {
        var width = scale;
        var weight = 1.0;
        var turn_by = 0.0;
        if size == 1u {
            width = scale * 0.29;
            weight = 0.35;
            turn_by = 0.3;
        } else if size == 2u {
            width = scale * 6.5;
            weight = 0.45;
            turn_by = -0.16;
        }
        total += weight;
        let drawn = select(0.0, 1.0, f32(size) <= detail + 0.5);
        let shows = drawn * held
            * (1.0 - smoothstep(RIPPLE_FADE.x * width, RIPPLE_FADE.y * width, footprint));
        lost += weight * (1.0 - shows);
        if shows <= 0.001 {
            continue;
        }
        let c = cos(turn_by);
        let s = sin(turn_by);
        let along = vec2<f32>(wind.x * c - wind.y * s, wind.x * s + wind.y * c);
        let field = ripple_field(placed.xz, placed.y, rise, along, width, breakup, size * 3u);
        slope += field.slope * (weight * shows);
        // Heights in units: a crest stands `RIPPLE_HEIGHT` of its width.
        height += field.height * weight * shows;
    }
    // A crest `RIPPLE_HEIGHT * strength` of its width high over a profile
    // whose rise is `slope` crest heights per width: that many units per unit.
    out.slope = slope * (RIPPLE_HEIGHT * strength);
    out.height = height / total * strength;
    out.roughen = RIPPLE_ROUGHEN * strength * held * lost / total;
    return out;
    // PHONE END
}
