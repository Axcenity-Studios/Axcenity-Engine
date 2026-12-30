// Post-processing (rendering stage 5): bloom, then tone mapping from the
// high dynamic range scene to the screen, then lens effects and color
// grading. Colors are linear light, except while a vignette, grain or
// grading changes them.

// Must match PostUniform in renderer/types.rs.
struct Post {
    // x: bloom threshold, y: bloom intensity, z: exposure.
    values: vec4<f32>,
    // x: 1 if bloom is on, y: 1 if tone mapping is on, z: the curve (0
    // Classic, 1 Neutral, 2 Filmic, 3 AgX), w: 1 if local exposure is on.
    flags: vec4<f32>,
    // Lens effects, 0 when off. x: chromatic aberration (how far red and
    // blue part, per unit from the middle), y: sharpening, z: film grain's
    // strength, w: a grain's size in pixels.
    lens: vec4<f32>,
    // x: the vignette's strength (0 off), y: where it starts (a share of the
    // way from the middle to a corner), z: the output's aspect, w: the
    // grain's seed for this frame.
    vignette: vec4<f32>,
    // rgb: the vignette's color (sRGB).
    vignette_color: vec4<f32>,
    // Lens flare (`lens_flare`), 0 when off. x: the ghosts' and halo's
    // strength, y: the lens dirt's.
    flare: vec4<f32>,
    // A headset eye's shade, all 0 on a flat screen. xy: where straight
    // ahead is in the picture, from its middle; z: how far the picture is
    // faded to black; w: where the vignette is whole (0: at the corners).
    eye: vec4<f32>,
    // rgb: automatic white balance's gains (all 1 when off).
    balance: vec4<f32>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> post: Post;
// The blurred bright parts, for the composite pass only.
@group(0) @binding(3) var bloom: texture_2d<f32>;

// Color grading, for the composite pass only. Must match GradingUniform in
// renderer/grading.rs.
struct Grading {
    // x: brightness, y: contrast, z: saturation, w: posterize levels (0 none).
    values: vec4<f32>,
    // rgb: the tint (sRGB), w: 1 if grading is on.
    tint: vec4<f32>,
    // x: the lookup table's size (0 none), y: how many palette colors.
    counts: vec4<f32>,
    // Split toning. rgb: the shadow tint scaled to white's brightness, w:
    // the balance (-1 to 1, above 0 more of the picture is highlights).
    shadows: vec4<f32>,
    // rgb: the highlight tint scaled likewise, w: 1 if split toning is on.
    highlights: vec4<f32>,
    // x: the S-curve's power (0: no curve), y: the shade it turns about.
    curve: vec4<f32>,
    // sRGB.
    palette: array<vec4<f32>, 64>,
}

@group(1) @binding(0) var lookup: texture_3d<f32>;
@group(1) @binding(1) var<uniform> grading: Grading;
// Local exposure's stops by place and brightness (auto_exposure.wgsl's
// `cs_grid`): x the stops times y how sure it is.
@group(1) @binding(2) var local_exposure: texture_3d<f32>;
// The brightness range its levels span: the metering's histogram's (must
// match LOWEST_LOG2 and SPAN_STOPS in renderer/auto_exposure.rs).
const LOCAL_LOWEST_LOG2: f32 = -12.0;
const LOCAL_SPAN_STOPS: f32 = 20.0;

// How much local exposure brightens or darkens `color` (the scene before
// exposure) at `uv`: by the stops of its place at its own brightness,
// blended from the grid's nearest cells, and fading out where the grid saw
// little of that brightness there.
fn local_exposure_at(uv: vec2<f32>, color: vec3<f32>) -> f32 {
    let light = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    if !(light > 0.0) {
        return 1.0;
    }
    let level = clamp((log2(light) - LOCAL_LOWEST_LOG2) / LOCAL_SPAN_STOPS, 0.0, 1.0);
    let found = textureSampleLevel(local_exposure, linear_sampler, vec3<f32>(uv, level), 0.0);
    return exp2(found.x / max(found.y, 0.25));
}

struct VertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// One triangle that covers the whole screen.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    let xy = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: VertexOut;
    out.clip_position = vec4<f32>(xy * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(xy.x, 1.0 - xy.y);
    return out;
}

// The most light a 16-bit float holds (the scene's and bloom's format).
const MOST_LIGHT: f32 = 65504.0;
// The most light one pixel gives bloom. Far above anything a world draws on
// purpose (a sun disc is tens), it keeps bloom's levels, which add up, from
// passing MOST_LIGHT.
const MOST_BLOOM: f32 = 2048.0;

// `color` as the post passes read it: a pixel that isn't a number (0 / 0 or
// infinity × 0 upstream) is black, and one brighter than 16 bits hold (or
// infinite) is the most they hold. Without this, one such pixel turns into
// a square as bloom blurs it level by level. NaN is found from its bits
// (all exponent bits set, some mantissa bits set): a `color != color` test
// can be optimized away.
fn finite_light(color: vec3<f32>, most: f32) -> vec3<f32> {
    let bits = bitcast<vec3<u32>>(color) & vec3<u32>(0x7fffffffu);
    let not_a_number = bits > vec3<u32>(0x7f800000u);
    return select(clamp(color, vec3<f32>(0.0), vec3<f32>(most)), vec3<f32>(0.0), not_a_number);
}

// The average of a 4x4 block of pixels around `uv` (four bilinear samples).
fn blur_4x4(uv: vec2<f32>, offset: f32) -> array<vec3<f32>, 4> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    var taps: array<vec3<f32>, 4>;
    taps[0] = textureSampleLevel(source, linear_sampler, uv + texel * vec2<f32>(-offset, -offset), 0.0).rgb;
    taps[1] = textureSampleLevel(source, linear_sampler, uv + texel * vec2<f32>(offset, -offset), 0.0).rgb;
    taps[2] = textureSampleLevel(source, linear_sampler, uv + texel * vec2<f32>(-offset, offset), 0.0).rgb;
    taps[3] = textureSampleLevel(source, linear_sampler, uv + texel * vec2<f32>(offset, offset), 0.0).rgb;
    return taps;
}

// Keeps only the light brighter than the threshold, in its own color, at
// most MOST_BLOOM.
fn bright_part(input: vec3<f32>) -> vec3<f32> {
    let color = finite_light(input, MOST_LIGHT);
    let peak = max(color.r, max(color.g, color.b));
    let bright = max(peak - post.values.x, 0.0);
    return color * (min(bright, MOST_BLOOM) / max(peak, 0.0001));
}

// Scene to the first, half-size bloom level, keeping the bright parts.
@fragment
fn fs_prefilter(in: VertexOut) -> @location(0) vec4<f32> {
    let taps = blur_4x4(in.uv, 1.0);
    let sum = bright_part(taps[0]) + bright_part(taps[1]) + bright_part(taps[2]) + bright_part(taps[3]);
    return vec4<f32>(sum * 0.25, 1.0);
}

// One bloom level to the next, smaller and blurrier.
@fragment
fn fs_downsample(in: VertexOut) -> @location(0) vec4<f32> {
    let taps = blur_4x4(in.uv, 1.0);
    return vec4<f32>(finite_light((taps[0] + taps[1] + taps[2] + taps[3]) * 0.25, MOST_LIGHT), 1.0);
}

// How much of each smaller, blurrier level is added to the one above it.
// Below 1, the glow is mostly the tight levels: a lamp keeps a crisp core
// and a soft skirt that dies away, not a wide haze over what stands near
// it. Until 2026-12-19 every level counted the same (1), so the widest,
// 32 times blurrier than the first, gave as much as the first and a night
// street's neon and string lights washed the walls round them.
const BLOOM_SCATTER: f32 = 0.6;
// `BLOOM_LEVELS` (renderer/types.rs) levels at their weights add up to as
// much light as the same levels at 1 each, as before: the glow is as
// bright in all, only tighter.
const BLOOM_KEPT: f32 = 5.0 / (1.0 + BLOOM_SCATTER + BLOOM_SCATTER * BLOOM_SCATTER
    + BLOOM_SCATTER * BLOOM_SCATTER * BLOOM_SCATTER
    + BLOOM_SCATTER * BLOOM_SCATTER * BLOOM_SCATTER * BLOOM_SCATTER);

// A bloom level, blown up and added to the bigger one (the pipeline adds),
// at `BLOOM_SCATTER` of its light.
@fragment
fn fs_upsample(in: VertexOut) -> @location(0) vec4<f32> {
    let taps = blur_4x4(in.uv, 0.5);
    let blurred = (taps[0] + taps[1] + taps[2] + taps[3]) * (0.25 * BLOOM_SCATTER);
    return vec4<f32>(finite_light(blurred, MOST_LIGHT), 1.0);
}

// The tone mapping curves. Each must match its copy in tone_mapping.rs.

// Classic: light up to the knee passes unchanged, so ordinary scenes look
// as they would without tone mapping. Above it each channel rolls off
// toward 1 instead of clipping.
fn tone_map_classic(color: vec3<f32>) -> vec3<f32> {
    let knee = 0.6;
    let over = max(color - knee, vec3<f32>(0.0));
    let rolled = knee + (1.0 - knee) * (1.0 - exp(-over / (1.0 - knee)));
    return select(rolled, color, color <= vec3<f32>(knee));
}

// Khronos PBR Neutral: takes off the 4% a non-metal reflects, so lit colors
// come out as picked, then compresses highlights without changing hue.
fn tone_map_neutral(input: vec3<f32>) -> vec3<f32> {
    let start = 0.8 - 0.04;
    let lowest = min(input.r, min(input.g, input.b));
    var offset = vec3<f32>(0.04);
    if lowest < 0.08 {
        // In the darkest colors, taken off each channel by its share of
        // the light, fading to the same off each by 0.08 (tone_mapping.rs
        // `neutral`): the same off each took a blue-sky shade's red to
        // nothing and drew it teal.
        let light = max(dot(input, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-6);
        let even = lowest / 0.08;
        offset = (lowest - 6.25 * lowest * lowest) * mix(input / light, vec3<f32>(1.0), even);
    }
    let color = input - offset;
    let peak = max(color.r, max(color.g, color.b));
    if peak < start {
        return color;
    }
    let d = 1.0 - start;
    let new_peak = 1.0 - d * d / (peak + d - start);
    let blend = 1.0 - 1.0 / (0.15 * (peak - new_peak) + 1.0);
    return mix(color * (new_peak / peak), vec3<f32>(new_peak), blend);
}

// Filmic: Stephen Hill's ACES fit, after scaling light up by 1 / 0.6 so a
// mid-grey stays about as bright, with a soft toe under 0.02 (2026-12-01).
// WGSL matrices are built from columns, so these are the rows of the usual
// matrices, transposed.
fn tone_map_filmic(color: vec3<f32>) -> vec3<f32> {
    let aces_input = mat3x3<f32>(
        vec3<f32>(0.59719, 0.07600, 0.02840),
        vec3<f32>(0.35458, 0.90834, 0.13383),
        vec3<f32>(0.04823, 0.01566, 0.83777),
    );
    let aces_output = mat3x3<f32>(
        vec3<f32>(1.60475, -0.10208, -0.00327),
        vec3<f32>(-0.53108, 1.10813, -0.07276),
        vec3<f32>(-0.07367, -0.00605, 1.07602),
    );
    let v = aces_input * (color / 0.6);
    let fit = (v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.432951) + 0.238081);
    // The fit falls below 0 under 0.00325, so the darkest light all came
    // out pure black. Under 0.02 a power curve takes its place, meeting it
    // there with the same value and slope (tone_mapping.rs `filmic_toe`).
    let toe = 0.0032413 * pow(max(v, vec3<f32>(0.0)) / 0.02, vec3<f32>(1.5741567));
    let fitted = select(fit, toe, v < vec3<f32>(0.02));
    return aces_output * fitted;
}

// AgX (tone_mapping.rs `agx`), as Google Filament and three.js run it from
// Blender's: into Rec. 2020 and AgX's inset space, light as stops from 10
// under middle grey to 6.5 over, Wrensch's fit of the S-curve, back out,
// then from the curve's 2.2 gamma to linear sRGB. Matrices are columns.
fn tone_map_agx(color: vec3<f32>) -> vec3<f32> {
    let to_rec2020 = mat3x3<f32>(
        vec3<f32>(0.6274039, 0.0690973, 0.0163914),
        vec3<f32>(0.3292830, 0.9195404, 0.0880133),
        vec3<f32>(0.0433131, 0.0113623, 0.8955953),
    );
    let from_rec2020 = mat3x3<f32>(
        vec3<f32>(1.6604910, -0.1245505, -0.0181508),
        vec3<f32>(-0.5876411, 1.1328999, -0.1005789),
        vec3<f32>(-0.0728499, -0.0083494, 1.1187297),
    );
    let inset = mat3x3<f32>(
        vec3<f32>(0.856627153, 0.137318973, 0.111898213),
        vec3<f32>(0.095121241, 0.761241991, 0.076799419),
        vec3<f32>(0.048251606, 0.101439036, 0.811302368),
    );
    let outset = mat3x3<f32>(
        vec3<f32>(1.127100582, -0.141329763, -0.141329763),
        vec3<f32>(-0.110606643, 1.157823702, -0.110606643),
        vec3<f32>(-0.016493939, -0.016493939, 1.251936407),
    );
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    let v = inset * (to_rec2020 * color);
    let x = clamp((log2(max(v, vec3<f32>(1e-10))) - min_ev) / (max_ev - min_ev), vec3<f32>(0.0), vec3<f32>(1.0));
    let x2 = x * x;
    let x4 = x2 * x2;
    let curved = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
    return from_rec2020 * pow(max(outset * curved, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn tone_map(color: vec3<f32>) -> vec3<f32> {
    if post.flags.z > 2.5 {
        return tone_map_agx(color);
    }
    if post.flags.z > 1.5 {
        return tone_map_filmic(color);
    }
    if post.flags.z > 0.5 {
        return tone_map_neutral(color);
    }
    return tone_map_classic(color);
}

fn scene_at(uv: vec2<f32>) -> vec3<f32> {
    return finite_light(textureSampleLevel(source, linear_sampler, uv, 0.0).rgb, MOST_LIGHT);
}

// The scene at `uv` through the lens: red and blue parted toward the
// edges (chromatic aberration), and the edges between colors sharpened
// (by how far the pixel differs from its four neighbors).
fn through_lens(uv: vec2<f32>) -> vec3<f32> {
    let plain = scene_at(uv);
    var color = plain;
    if post.lens.x > 0.0 {
        let apart = (uv - 0.5) * post.lens.x;
        color = vec3<f32>(scene_at(uv + apart).r, plain.g, scene_at(uv - apart).b);
    }
    // Judged on the scene as it is, so the parted colors aren't sharpened
    // into brighter fringes.
    if post.lens.y > 0.0 {
        let texel = 1.0 / vec2<f32>(textureDimensions(source));
        let around = scene_at(uv + vec2<f32>(texel.x, 0.0)) + scene_at(uv - vec2<f32>(texel.x, 0.0))
            + scene_at(uv + vec2<f32>(0.0, texel.y)) + scene_at(uv - vec2<f32>(0.0, texel.y));
        color = max(color + (plain - around * 0.25) * post.lens.y * 2.0, vec3<f32>(0.0));
    }
    return color;
}

// A number from 0 to 1 that looks random for each `cell` and `seed`.
fn grain_noise(cell: vec2<f32>, seed: f32) -> f32 {
    var bits = vec2<u32>(vec2<i32>(cell)) + vec2<u32>(u32(seed) * 1597u, u32(seed) * 3571u);
    var h = bits.x * 1664525u + bits.y * 1013904223u;
    h ^= h >> 16u;
    h *= 2246822519u;
    h ^= h >> 13u;
    h *= 3266489917u;
    h ^= h >> 16u;
    return f32(h & 0xffffu) / 65535.0;
}

// The finished, sRGB-encoded `input` darkened (or tinted) toward the
// corners, then with film grain over it, at output pixel `pixel`.
fn lens_finish(input: vec3<f32>, uv: vec2<f32>, pixel: vec2<f32>) -> vec3<f32> {
    var color = input;
    if post.vignette.x > 0.0 {
        // 0 in the middle, 1 in the corners, round on any screen.
        let aspect = post.vignette.z;
        let from_middle = length((uv - 0.5 - post.eye.xy) * vec2<f32>(aspect, 1.0)) / length(vec2<f32>(aspect, 1.0) * 0.5);
        let whole = select(1.0, post.eye.w, post.eye.w > 0.0);
        let amount = post.vignette.x * smoothstep(post.vignette.y, whole, from_middle);
        color = mix(color, post.vignette_color.rgb, amount);
    }
    if post.eye.z > 0.0 {
        color *= 1.0 - post.eye.z;
    }
    if post.lens.z > 0.0 {
        let noise = grain_noise(floor(pixel / post.lens.w), post.vignette.w) - 0.5;
        color = clamp(color + noise * post.lens.z * 0.4, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    return color;
}

@fragment
fn fs_composite(in: VertexOut) -> @location(0) vec4<f32> {
    var color = through_lens(in.uv);
    if post.flags.w > 0.5 {
        color *= local_exposure_at(in.uv, color);
    }
    if post.flags.x > 0.5 {
        let glow = finite_light(textureSampleLevel(bloom, linear_sampler, in.uv, 0.0).rgb, MOST_LIGHT)
            * BLOOM_KEPT;
        color += glow * post.values.y;
        if post.flare.x > 0.0 || post.flare.y > 0.0 {
            color += lens_flare(in.uv, glow) * post.values.y;
        }
    }
    color *= post.values.z * post.balance.rgb;
    if post.flags.y > 0.5 {
        color = tone_map(color);
    }
    // Colors past 1 can't be shown. The screen's sRGB format does the rest.
    color = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    let lens = post.vignette.x > 0.0 || post.lens.z > 0.0 || post.eye.z > 0.0;
    let graded_on = grading.tint.w > 0.5;
    if lens || graded_on {
        var shown = to_srgb(color);
        if lens {
            shown = lens_finish(shown, in.uv, in.clip_position.xy);
        }
        if graded_on {
            shown = graded(shown);
        }
        color = to_linear(shown);
    }
    // The picture is kept in 8 bits a color, which shows a smooth sky as
    // bands of single shades. Under a shade of noise per pixel breaks the
    // bands up (only while tone mapping, so flat colors drawn as they are
    // stay exact).
    if post.flags.y > 0.5 {
        color = dithered(color, in.clip_position.xy);
    }
    return vec4<f32>(color, 1.0);
}

// Lens flare (`LensFlareEffect`, renderer/lens.rs): the bloom's light
// mirrored through the middle of the picture as a row of ghosts, each
// tinted as a lens's coatings tint them and parted into red and blue at
// its edge, and a halo ring around the middle, as light bouncing between a
// lens's glass would draw them (after John Chapman's screen-space lens
// flare). The bloom is already only what's brighter than its threshold,
// blurred, so a bright lamp or the sun makes soft ghosts and a dim scene
// none. `glow` is the bloom at this pixel: smudges on the lens light up
// by it (`lens_dirt`). Drawn only with bloom on.
const FLARE_GHOSTS: i32 = 4;
// How far apart the ghosts are, a share of the way to the middle.
const FLARE_SPACING: f32 = 0.37;
// The halo's radius, a share of the picture's height.
const FLARE_HALO: f32 = 0.45;
// How far red and blue part at a ghost's edge, a share of the picture.
const FLARE_FRINGE: f32 = 0.006;
// How bright ghosts are at `Intensity` 1, against the bloom.
const FLARE_GHOST_STRENGTH: f32 = 0.08;
const FLARE_HALO_STRENGTH: f32 = 0.03;
// How much of the bloom is left out of the ghosts: its wide, dim skirt
// would otherwise haze the whole picture, so only its bright core (the
// light itself and its near glow) makes ghosts.
const FLARE_FLOOR: f32 = 1.0;
// How bright lit smudges are at `Dirt` 1, against the bloom.
const DIRT_STRENGTH: f32 = 1.0;

fn lens_flare(uv: vec2<f32>, glow: vec3<f32>) -> vec3<f32> {
    let aspect = max(post.vignette.z, 1e-3);
    let flipped = vec2<f32>(1.0) - uv;
    let step = (vec2<f32>(0.5) - flipped) * FLARE_SPACING;
    let toward = step / max(length(step), 1e-5);
    var light = vec3<f32>(0.0);
    for (var i = 0; i < FLARE_GHOSTS; i++) {
        let at = flipped + step * f32(i);
        // Brightest near the middle, gone at the corners.
        let weight = pow(1.0 - clamp(length(at - vec2<f32>(0.5)) / 0.7071, 0.0, 1.0), 3.0);
        light += flare_tap(at, toward) * ghost_tint(i) * weight;
    }
    light *= FLARE_GHOST_STRENGTH;
    // The halo: a ring around the middle, round on any screen.
    var out = (vec2<f32>(0.5) - flipped) * vec2<f32>(aspect, 1.0);
    out = out / max(length(out), 1e-5) * FLARE_HALO;
    let halo_at = flipped + out / vec2<f32>(aspect, 1.0);
    let halo_weight = pow(1.0 - clamp(length(halo_at - vec2<f32>(0.5)) / 0.7071, 0.0, 1.0), 3.0);
    light += flare_tap(halo_at, toward) * halo_weight * FLARE_HALO_STRENGTH;
    let dirt = lens_dirt(uv, aspect) * post.flare.y * DIRT_STRENGTH;
    return light * post.flare.x * (1.0 + dirt) + glow * dirt;
}

// The bloom's bright core at `at` (past `FLARE_FLOOR`), red read a little
// farther along `toward` and blue a little less far; nothing off the
// picture.
fn flare_tap(at: vec2<f32>, toward: vec2<f32>) -> vec3<f32> {
    let inside = all(at >= vec2<f32>(0.0)) && all(at <= vec2<f32>(1.0));
    let r = textureSampleLevel(bloom, linear_sampler, at + toward * FLARE_FRINGE, 0.0).r;
    let g = textureSampleLevel(bloom, linear_sampler, at, 0.0).g;
    let b = textureSampleLevel(bloom, linear_sampler, at - toward * FLARE_FRINGE, 0.0).b;
    let read = finite_light(vec3<f32>(r, g, b), MOST_LIGHT) * BLOOM_KEPT;
    let core = max(read - vec3<f32>(FLARE_FLOOR), vec3<f32>(0.0));
    return select(vec3<f32>(0.0), core, inside);
}

// Ghost `i`'s tint: warm and cool in turn, as coated glass reflects.
fn ghost_tint(i: i32) -> vec3<f32> {
    switch i {
        case 0: { return vec3<f32>(1.0, 0.75, 0.5); }
        case 1: { return vec3<f32>(0.55, 0.8, 1.0); }
        case 2: { return vec3<f32>(0.7, 1.0, 0.6); }
        default: { return vec3<f32>(1.0, 0.6, 0.85); }
    }
}

// Smudges on the lens, 0 (clean) to about 1, the same every frame: round
// spots of a few sizes, in a pattern fixed to the picture.
fn lens_dirt(uv: vec2<f32>, aspect: f32) -> f32 {
    let p = uv * vec2<f32>(aspect, 1.0);
    var dirt = 0.0;
    var cells = 6.0;
    var weight = 1.0;
    for (var octave = 0; octave < 3; octave++) {
        dirt += smudge(p * cells, f32(octave) * 17.0 + 3.0) * weight;
        cells *= 2.3;
        weight *= 0.6;
    }
    return clamp(dirt, 0.0, 1.0);
}

// A soft spot in some cells of a grid: in a cell picked by its hash, a
// disc of a hashed size and place, fading toward its edge.
fn smudge(p: vec2<f32>, seed: f32) -> f32 {
    let cell = floor(p);
    let picked = grain_noise(cell, seed);
    if picked < 0.55 {
        return 0.0;
    }
    let middle = vec2<f32>(grain_noise(cell, seed + 1.0), grain_noise(cell, seed + 2.0)) * 0.5 + 0.25;
    let radius = 0.15 + 0.3 * grain_noise(cell, seed + 3.0);
    let d = length(fract(p) - middle) / radius;
    return (1.0 - smoothstep(0.3, 1.0, d)) * (picked - 0.55) / 0.45;
}

// `color` (linear) with noise of at most one 8-bit shade added to its
// sRGB encoding at output pixel `pixel`: two numbers' sum, so it averages
// to nothing and rounding the result has no bias. None on pure black or
// white, which stay as they are.
fn dithered(color: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let shown = to_srgb(color);
    let noise = (grain_noise(floor(pixel), 7.0) + grain_noise(floor(pixel), 13.0) - 1.0) / 255.0;
    let room = clamp(min(shown, 1.0 - shown) * 255.0, vec3<f32>(0.0), vec3<f32>(1.0));
    return to_linear(clamp(shown + noise * room, vec3<f32>(0.0), vec3<f32>(1.0)));
}

fn to_srgb(color: vec3<f32>) -> vec3<f32> {
    let high = 1.055 * pow(color, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, color * 12.92, color <= vec3<f32>(0.0031308));
}

fn to_linear(color: vec3<f32>) -> vec3<f32> {
    let high = pow((color + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, color / 12.92, color <= vec3<f32>(0.04045));
}

// One entry of the lookup table.
fn lookup_entry(at: vec3<i32>) -> vec3<f32> {
    return textureLoad(lookup, at, 0).rgb;
}

// `color` looked up in the table, blended between its eight nearest
// entries (trilinear), so a neutral table gives back exactly what it got.
fn looked_up(color: vec3<f32>) -> vec3<f32> {
    let last = i32(grading.counts.x) - 1;
    let at = color * f32(last);
    let low = min(vec3<i32>(floor(at)), vec3<i32>(last - 1));
    let f = at - vec3<f32>(low);
    let r0 = mix(lookup_entry(low), lookup_entry(low + vec3<i32>(1, 0, 0)), f.x);
    let r1 = mix(lookup_entry(low + vec3<i32>(0, 1, 0)), lookup_entry(low + vec3<i32>(1, 1, 0)), f.x);
    let r2 = mix(lookup_entry(low + vec3<i32>(0, 0, 1)), lookup_entry(low + vec3<i32>(1, 0, 1)), f.x);
    let r3 = mix(lookup_entry(low + vec3<i32>(0, 1, 1)), lookup_entry(low + vec3<i32>(1, 1, 1)), f.x);
    return mix(mix(r0, r1, f.y), mix(r2, r3, f.y), f.z);
}

// An S-curve on each channel of `color` (0 to 1) of power `k` about
// `pivot`, which it keeps: below it a power toe from black, above it the
// same mirrored into white, meeting at the pivot with slope `k` on both
// sides. Above a power of 1 it deepens shadows and lifts highlights,
// rolling into black and white (slope 0 there) rather than clipping; below
// 1 it flattens toward the pivot.
fn s_curve(color: vec3<f32>, k: f32, pivot: f32) -> vec3<f32> {
    let x = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    let low = pivot * pow(x / pivot, vec3<f32>(k));
    let high = 1.0 - (1.0 - pivot) * pow((1.0 - x) / (1.0 - pivot), vec3<f32>(k));
    return select(high, low, x < vec3<f32>(pivot));
}

// Split toning: dark colors multiplied by the shadow tint, light ones by
// the highlight tint (each scaled to white's brightness, so the hue shifts
// and the brightness stays), blended by brightness, which the balance
// shifts.
fn split_toned(color: vec3<f32>) -> vec3<f32> {
    let light = dot(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.2126, 0.7152, 0.0722));
    let highlight = smoothstep(0.0, 1.0, clamp(light + 0.5 * grading.shadows.w, 0.0, 1.0));
    return color * mix(grading.shadows.rgb, grading.highlights.rgb, highlight);
}

// The finished, sRGB-encoded `input` graded: brightness, contrast, the
// S-curve, saturation, split toning, tint, the lookup table, posterizing,
// then the palette.
fn graded(input: vec3<f32>) -> vec3<f32> {
    let values = grading.values;
    var color = input + values.x;
    color = (color - 0.5) * (1.0 + values.y) + 0.5;
    if grading.curve.x > 0.0 {
        color = s_curve(color, grading.curve.x, grading.curve.y);
    }
    let grey = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    color = mix(vec3<f32>(grey), color, 1.0 + values.z);
    if grading.highlights.w > 0.5 {
        color = split_toned(color);
    }
    color = clamp(color * grading.tint.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if grading.counts.x > 1.5 {
        color = clamp(looked_up(color), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    // Even steps from black to white, as many as asked for.
    if values.w > 1.5 {
        color = min(floor(color * values.w), vec3<f32>(values.w - 1.0)) / (values.w - 1.0);
    }
    let colors = u32(grading.counts.y);
    if colors > 0u {
        var nearest = grading.palette[0].rgb;
        var best = 4.0;
        for (var i = 0u; i < colors; i += 1u) {
            let offset = grading.palette[i].rgb - color;
            let distance = dot(offset, offset);
            if distance < best {
                best = distance;
                nearest = grading.palette[i].rgb;
            }
        }
        color = nearest;
    }
    return color;
}

// FXAA: smooths stair-stepped edges in the finished picture (`source`, the
// composite's output). Reading it gives linear light, so contrast is judged
// on the square root of its brightness, closer to how the eye sees it.
fn fxaa_luma(uv: vec2<f32>) -> f32 {
    let color = textureSampleLevel(source, linear_sampler, uv, 0.0).rgb;
    return sqrt(dot(color, vec3<f32>(0.299, 0.587, 0.114)));
}

fn fxaa_color(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, linear_sampler, uv, 0.0).rgb;
}

@fragment
fn fs_fxaa(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    let center = fxaa_color(in.uv);
    let middle = sqrt(dot(center, vec3<f32>(0.299, 0.587, 0.114)));
    let nw = fxaa_luma(in.uv + texel * vec2<f32>(-1.0, -1.0));
    let ne = fxaa_luma(in.uv + texel * vec2<f32>(1.0, -1.0));
    let sw = fxaa_luma(in.uv + texel * vec2<f32>(-1.0, 1.0));
    let se = fxaa_luma(in.uv + texel * vec2<f32>(1.0, 1.0));
    let lowest = min(middle, min(min(nw, ne), min(sw, se)));
    let highest = max(middle, max(max(nw, ne), max(sw, se)));
    // Flat areas and faint edges are left exactly as they are.
    if highest - lowest < max(0.0312, highest * 0.125) {
        return vec4<f32>(center, 1.0);
    }
    // The edge runs across the direction brightness changes fastest:
    // blend along it, up to 8 pixels each way.
    var along = vec2<f32>(-((nw + ne) - (sw + se)), (nw + sw) - (ne + se));
    let reduce = max((nw + ne + sw + se) * (0.25 / 8.0), 1.0 / 128.0);
    let scale = 1.0 / (min(abs(along.x), abs(along.y)) + reduce);
    along = clamp(along * scale, vec2<f32>(-8.0), vec2<f32>(8.0)) * texel;
    let near = 0.5 * (fxaa_color(in.uv + along * (1.0 / 3.0 - 0.5))
        + fxaa_color(in.uv + along * (2.0 / 3.0 - 0.5)));
    let far = near * 0.5 + 0.25 * (fxaa_color(in.uv - along * 0.5)
        + fxaa_color(in.uv + along * 0.5));
    // The wider blend reached past the edge into other shades: keep the near one.
    let far_luma = sqrt(dot(far, vec3<f32>(0.299, 0.587, 0.114)));
    if far_luma < lowest || far_luma > highest {
        return vec4<f32>(near, 1.0);
    }
    return vec4<f32>(far, 1.0);
}
