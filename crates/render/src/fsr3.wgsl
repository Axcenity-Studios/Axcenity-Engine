// FSR 3 upscaling: a port of the upscaler of AMD FidelityFX Super
// Resolution 3.1 (FidelityFX SDK, `upscalers/fsr3/include/gpu/fsr3upscaler`)
// to WGSL compute shaders. Copyright (C) 2026 Advanced Micro Devices, Inc.,
// MIT licence (the notice is in NOTICE); changes for Axcenity's renderer by
// the Axcenity authors. Behavior and what differs from the SDK:
// `docs/rendering/upscaling.md`.
//
// The passes, in order, each its own entry point (renderer/fsr3.rs records
// them):
// 1. cs_prepare_inputs (scene size): nearest-depth dilated motion and depth,
//    the luma, and last frame's nearest depth reconstructed from this one's.
// 2. cs_shading_pyramid, cs_shading_downsample ×2 (half size and below):
//    how the luma changed since last frame, averaged down three levels.
// 3. cs_shading_change (half size): the shading change from those levels.
// 4. cs_prepare_reactivity (scene size): disocclusion, motion divergence,
//    the reactive mask, how many frames each pixel has gathered, and new
//    locks on thin features.
// 5. cs_luma_instability (scene size): pixels whose luma flips back and
//    forth from frame to frame.
// 6. cs_accumulate (output size): the jittered samples gathered through a
//    Lanczos kernel into last frame's reprojected picture.
// The sharpen (RCAS) after it is the post pass's (upscale.wgsl).
//
// The engine's motion vectors are this frame's place minus last frame's
// (texture coordinates, without the jitter); FSR's are last frame's minus
// this one's, so they're turned round as they're read. Depth is 0 at the
// near plane and 1 at the far. Exposure is the engine's own (the composite
// pass's), so the SDK's luma pyramid and auto-exposure aren't needed; its
// farthest-depth level is made by the shading pyramid's first pass.

struct Fsr3 {
    // The scene's width and height in pixels, and 1 over each.
    render: vec4<f32>,
    // The output's.
    output: vec4<f32>,
    // This frame's jitter in the scene's pixels, then last frame's.
    jitter: vec4<f32>,
    // The near and far planes, view units to meters, and 1 when the
    // reactive mask is made from the scene before see-through surfaces.
    depth: vec4<f32>,
    // The exposure, the frame index (0 on a reset: no history), the jitter's
    // places and the seconds since last frame.
    frame: vec4<f32>,
    // FSR's tuning: velocity factor, accumulation added per frame, least
    // accumulation after a disocclusion, reactiveness scale.
    tuning: vec4<f32>,
    // The reactive mask made from the scene before see-through surfaces:
    // scale, threshold and the value above it.
    reactive: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: Fsr3;
@group(0) @binding(1) var linear_clamp: sampler;

// Inputs.
@group(1) @binding(2) var scene_color: texture_2d<f32>;
@group(1) @binding(3) var scene_depth: texture_depth_2d;
@group(1) @binding(4) var scene_motion: texture_2d<f32>;
// cs_prepare_inputs' outputs.
@group(1) @binding(5) var out_motion: texture_storage_2d<rgba16float, write>;
@group(1) @binding(6) var out_depth: texture_storage_2d<r32float, write>;
@group(1) @binding(7) var out_luma: texture_storage_2d<rgba16float, write>;
@group(1) @binding(8) var<storage, read_write> reconstructed: array<atomic<u32>>;
// The shading pyramid.
@group(1) @binding(9) var luma: texture_2d<f32>;
@group(1) @binding(10) var previous_luma: texture_2d<f32>;
@group(1) @binding(11) var motion: texture_2d<f32>;
@group(1) @binding(12) var out_pyramid: texture_storage_2d<rgba16float, write>;
@group(1) @binding(13) var pyramid_in: texture_2d<f32>;
@group(1) @binding(14) var pyramid: texture_2d<f32>;
@group(1) @binding(15) var out_shading: texture_storage_2d<rgba16float, write>;
// cs_prepare_reactivity.
@group(1) @binding(16) var depth: texture_2d<f32>;
@group(1) @binding(17) var<storage, read> reconstructed_depth: array<u32>;
@group(1) @binding(18) var shading: texture_2d<f32>;
@group(1) @binding(19) var previous_accumulation: texture_2d<f32>;
@group(1) @binding(20) var out_reactive: texture_storage_2d<rgba16float, write>;
@group(1) @binding(21) var out_accumulation: texture_storage_2d<rgba16float, write>;
@group(1) @binding(22) var<storage, read_write> locks: array<f32>;
@group(1) @binding(23) var opaque_color: texture_2d<f32>;
// cs_luma_instability.
@group(1) @binding(24) var reactive: texture_2d<f32>;
@group(1) @binding(25) var previous_luma_history: texture_2d<f32>;
@group(1) @binding(26) var out_luma_history: texture_storage_2d<rgba16float, write>;
@group(1) @binding(27) var out_instability: texture_storage_2d<rgba16float, write>;
// cs_accumulate.
@group(1) @binding(28) var instability: texture_2d<f32>;
@group(1) @binding(29) var previous_history: texture_2d<f32>;
@group(1) @binding(30) var out_history: texture_storage_2d<rgba16float, write>;
@group(1) @binding(31) var out_color: texture_storage_2d<rgba16float, write>;

const FP16_MIN: f32 = 6.10e-05;
const FP16_MAX: f32 = 65504.0;
const EPSILON: f32 = 6.10e-05;
const FP32_MIN: f32 = 1.175494351e-38;
const FP32_MAX: f32 = 3.402823466e+38;
const RECONSTRUCTED_DEPTH_WEIGHT_THRESHOLD: f32 = 6.10e-04;
const UPSAMPLE_LANCZOS_WEIGHT_SCALE: f32 = 1.0 / 16.0;
const AVERAGE_LANCZOS_WEIGHT_PER_FRAME: f32 = 0.74 * UPSAMPLE_LANCZOS_WEIGHT_SCALE;
const LOCK_THRESHOLD: f32 = 1.0;
const LOCK_MAX: f32 = 2.0;
const PI: f32 = 3.141592653589793;

// ---- Sizes and the uniform's fields ----

fn render_size() -> vec2<i32> {
    return vec2<i32>(u.render.xy);
}

fn output_size() -> vec2<i32> {
    return vec2<i32>(u.output.xy);
}

// The shading pyramid's first level: half the scene's size.
fn half_size() -> vec2<i32> {
    return max(render_size() / 2, vec2<i32>(1));
}

fn jitter() -> vec2<f32> {
    return u.jitter.xy;
}

fn previous_jitter() -> vec2<f32> {
    return u.jitter.zw;
}

fn exposure() -> f32 {
    return select(u.frame.x, 1.0, u.frame.x == 0.0);
}

fn first_frame() -> bool {
    return u.frame.y == 0.0;
}

fn jitter_phases() -> f32 {
    return max(u.frame.z, 1.0);
}

fn downscale_factor() -> vec2<f32> {
    return u.render.xy * u.output.zw;
}

// ---- Shared helpers (ffx_fsr3upscaler_common.h) ----

fn reconstructed_depth_mv_px_threshold(nearest_depth_in_meters: f32) -> f32 {
    return mix(0.25, 0.75, saturate(nearest_depth_in_meters / 100.0));
}

fn velocity_4k(motion_vector: vec2<f32>) -> f32 {
    return length(motion_vector * vec2<f32>(3840.0, 2160.0));
}

fn min_divided_by_max(v0: f32, v1: f32, on_zero: f32) -> f32 {
    let m = max(v0, v1);
    return select(on_zero, min(v0, v1) / m, m != 0.0);
}

fn ycocg_to_rgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

fn rgb_to_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b,
    );
}

fn rgb_to_luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn tonemap(c: vec3<f32>) -> vec3<f32> {
    return c / (max(max(0.0, c.r), max(c.g, c.b)) + 1.0);
}

fn inverse_tonemap(c: vec3<f32>) -> vec3<f32> {
    return c / max(FP16_MIN, 1.0 - max(c.r, max(c.g, c.b)));
}

fn uv_inside(uv: vec2<f32>) -> bool {
    return all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
}

fn clamp_load(p: vec2<i32>, offset: vec2<i32>, size: vec2<i32>) -> vec2<i32> {
    return clamp(p + offset, vec2<i32>(0), size - 1);
}

// A texture coordinate held half a texel inside `size` (the part of a
// `extent`-sized texture in use).
fn clamp_uv(uv: vec2<f32>, size: vec2<i32>, extent: vec2<i32>) -> vec2<f32> {
    let at = uv * vec2<f32>(size);
    let held = clamp(at, vec2<f32>(0.5), vec2<f32>(size) - 0.5);
    return held / vec2<f32>(extent);
}

fn on_screen(p: vec2<i32>, size: vec2<i32>) -> bool {
    return all(p >= vec2<i32>(0)) && all(p < size);
}

// The view-space distance of a depth-buffer `depth`, in view units. Depth
// is reversed (renderer/types.rs `DEPTH_CLEAR`: 1 near, 0 far), as FSR's
// own `FFX_FSR3UPSCALER_ENABLE_DEPTH_INVERTED`.
fn view_depth(device_depth: f32) -> f32 {
    let near = u.depth.x;
    let far = u.depth.y;
    return near * far / max(device_depth * (far - near) + near, 1e-6);
}

fn view_depth_in_meters(device_depth: f32) -> f32 {
    return view_depth(device_depth) * u.depth.z;
}

// The output pixel a scene pixel's jittered sample lands in.
fn output_pixel_of(scene_pixel: vec2<i32>) -> vec2<i32> {
    let jittered = vec2<f32>(scene_pixel) + 0.5 - jitter();
    return vec2<i32>(floor(jittered * u.render.zw * u.output.xy));
}

struct Bilinear {
    base: vec2<i32>,
    weights: vec4<f32>,
}

fn bilinear(uv: vec2<f32>, size: vec2<i32>) -> Bilinear {
    let at = uv * vec2<f32>(size) - 0.5;
    let base = vec2<i32>(floor(at));
    let f = fract(at);
    return Bilinear(
        base,
        vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y),
    );
}

fn bilinear_offset(index: i32) -> vec2<i32> {
    return vec2<i32>(index & 1, index >> 1);
}

// FSR's motion vector (to last frame's place) from the engine's.
fn fsr_motion(engine: vec2<f32>) -> vec2<f32> {
    return -engine;
}

// The reconstructed buffer keeps 1 − depth, so `atomicMax` keeps the
// nearest and a cleared (0) entry reads as the far plane.
fn reconstructed_index(p: vec2<i32>) -> u32 {
    return u32(p.y) * u32(u.render.x) + u32(p.x);
}

// ---- 1. Prepare inputs (ffx_fsr3upscaler_prepare_inputs.h) ----

const NEIGHBORS: array<vec2<i32>, 9> = array<vec2<i32>, 9>(
    vec2<i32>(0, 0),
    vec2<i32>(1, 0),
    vec2<i32>(0, 1),
    vec2<i32>(0, -1),
    vec2<i32>(-1, 0),
    vec2<i32>(-1, 1),
    vec2<i32>(1, 1),
    vec2<i32>(-1, -1),
    vec2<i32>(1, -1),
);

fn reconstruct_previous_depth(p: vec2<i32>, nearest: f32, motion_vector: vec2<f32>) {
    let size = render_size();
    let nearest_in_meters = min(view_depth_in_meters(nearest), FP16_MAX);
    let threshold = reconstructed_depth_mv_px_threshold(nearest_in_meters);
    // Small motion vectors are left out.
    let mv = motion_vector * f32(velocity_4k(motion_vector) > threshold);
    let uv = (vec2<f32>(p) + 0.5) * u.render.zw;
    let sampling = bilinear(uv + mv, size);
    // The nearest is kept (`atomicMax`): reversed, it's the greatest depth,
    // and a positive float's bits keep its order.
    let stored = bitcast<u32>(clamp(nearest, 0.0, 1.0));
    for (var index = 0; index < 4; index++) {
        if sampling.weights[index] > RECONSTRUCTED_DEPTH_WEIGHT_THRESHOLD {
            let at = sampling.base + bilinear_offset(index);
            if on_screen(at, size) {
                atomicMax(&reconstructed[reconstructed_index(at)], stored);
            }
        }
    }
}

@compute @workgroup_size(8, 8)
fn cs_prepare_inputs(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    let size = render_size();
    if !on_screen(p, size) {
        return;
    }
    // The nearest surface in the 3×3 around the pixel. (The SDK's farthest
    // depth only ever keeps the middle sample's.)
    let center = textureLoad(scene_depth, p, 0);
    var nearest = center;
    var nearest_at = p;
    var neighbors = NEIGHBORS;
    for (var index = 1; index < 9; index++) {
        let at = p + neighbors[index];
        if on_screen(at, size) {
            let sample_depth = textureLoad(scene_depth, at, 0);
            if sample_depth > nearest {
                nearest_at = at;
                nearest = sample_depth;
            }
        }
    }
    let mv = fsr_motion(textureLoad(scene_motion, nearest_at, 0).xy);
    reconstruct_previous_depth(p, nearest, mv);
    textureStore(out_motion, p, vec4<f32>(mv, 0.0, 0.0));
    textureStore(out_depth, p, vec4<f32>(nearest, 0.0, 0.0, 0.0));
    let farthest_in_meters = min(view_depth_in_meters(center), FP16_MAX);
    let color = max(vec3<f32>(0.0), textureLoad(scene_color, p, 0).rgb);
    textureStore(out_luma, p, vec4<f32>(rgb_to_luma(color), farthest_in_meters, 0.0, 0.0));
}

// ---- 2. Shading change pyramid (ffx_fsr3upscaler_shading_change_pyramid.h) ----

const CROSS: array<vec2<i32>, 5> = array<vec2<i32>, 5>(
    vec2<i32>(0, 0),
    vec2<i32>(-1, 0),
    vec2<i32>(1, 0),
    vec2<i32>(0, -1),
    vec2<i32>(0, 1),
);

fn compare_swap(values: ptr<function, array<f32, 5>>, i: i32, j: i32) {
    let low = min((*values)[i], (*values)[j]);
    (*values)[j] = max((*values)[i], (*values)[j]);
    (*values)[i] = low;
}

fn sort_set(values: ptr<function, array<f32, 5>>) {
    compare_swap(values, 0, 3);
    compare_swap(values, 1, 4);
    compare_swap(values, 0, 2);
    compare_swap(values, 1, 3);
    compare_swap(values, 0, 1);
    compare_swap(values, 2, 4);
    compare_swap(values, 1, 2);
    compare_swap(values, 3, 4);
    compare_swap(values, 2, 3);
}

fn minimum_difference(current: array<f32, 5>, previous: array<f32, 5>) -> f32 {
    var set0 = current;
    var set1 = previous;
    sort_set(&set0);
    sort_set(&set1);
    var min_diff = FP16_MAX - 1.0;
    var a = 0;
    var b = 0;
    let highest = min(set0[4], set1[4]);
    if highest > FP32_MIN {
        for (var i = 0; i < 5 && min_diff < FP16_MAX; i++) {
            var diff = set0[a] - set1[b];
            if abs(diff) > FP16_MIN {
                diff = sign(diff) * (1.0 - min_divided_by_max(set0[a], set1[b], 0.0));
                min_diff = select(min_diff, diff, abs(diff) < abs(min_diff));
                // As the SDK: `b` compares with `a` already moved on.
                a = min(a + i32(set0[a] < set1[b]), 4);
                b = min(b + i32(set0[a] >= set1[b]), 4);
            } else {
                min_diff = FP16_MAX;
            }
        }
    }
    return min_diff * f32(min_diff < FP16_MAX - 1.0);
}

// How much the luma around a scene pixel changed since last frame, signed:
// FSR's `ComputeDiff`.
fn luma_difference(p: vec2<i32>) -> f32 {
    let size = render_size();
    let mv = textureLoad(motion, p, 0).xy;
    let uv = (vec2<f32>(p) + 0.5) * u.render.zw;
    let reprojected = uv + previous_jitter() * u.render.zw + mv;
    if first_frame() || !uv_inside(reprojected) {
        return 0.0;
    }
    let base = vec2<i32>(floor((uv + jitter() * u.render.zw) * vec2<f32>(size)));
    let previous_base = vec2<i32>(floor(reprojected * vec2<f32>(size)));
    var current: array<f32, 5>;
    var previous: array<f32, 5>;
    var cross = CROSS;
    for (var index = 0; index < 5; index++) {
        let at = clamp_load(base, cross[index], size);
        current[index] = max(textureLoad(luma, at, 0).x * exposure(), EPSILON);
        let previous_at = clamp_load(previous_base, cross[index], size);
        previous[index] = max(textureLoad(previous_luma, previous_at, 0).x * exposure(), EPSILON);
    }
    return minimum_difference(current, previous);
}

// The pyramid's first level (half size): the luma difference and its sign
// averaged over each 2×2 of scene pixels, and their farthest depth (the
// SDK's luma pyramid's `FarthestDepthMip1`).
@compute @workgroup_size(8, 8)
fn cs_shading_pyramid(@builtin(global_invocation_id) id: vec3<u32>) {
    let h = vec2<i32>(id.xy);
    if !on_screen(h, half_size()) {
        return;
    }
    let size = render_size();
    var sum = vec3<f32>(0.0);
    for (var index = 0; index < 4; index++) {
        let p = clamp_load(h * 2, bilinear_offset(index), size);
        let diff = luma_difference(p);
        sum += vec3<f32>(diff, select(0.0, sign(diff), diff != 0.0), textureLoad(luma, p, 0).y);
    }
    textureStore(out_pyramid, h, vec4<f32>(sum * 0.25, 1.0));
}

// Each further level: the 2×2 below it averaged.
@compute @workgroup_size(8, 8)
fn cs_shading_downsample(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    let size = vec2<i32>(textureDimensions(out_pyramid));
    if !on_screen(p, size) {
        return;
    }
    let below = vec2<i32>(textureDimensions(pyramid_in));
    var sum = vec4<f32>(0.0);
    for (var index = 0; index < 4; index++) {
        sum += textureLoad(pyramid_in, clamp_load(p * 2, bilinear_offset(index), below), 0);
    }
    textureStore(out_pyramid, p, sum * 0.25);
}

// ---- 3. Shading change (ffx_fsr3upscaler_shading_change.h) ----

const SHADING_LEVELS: i32 = 3;

@compute @workgroup_size(8, 8)
fn cs_shading_change(@builtin(global_invocation_id) id: vec3<u32>) {
    let h = vec2<i32>(id.xy);
    let size = half_size();
    if !on_screen(h, size) {
        return;
    }
    let uv = (vec2<f32>(h) + 0.5) / vec2<f32>(size) + jitter() * u.render.zw;
    let level_uv = clamp_uv(uv, size, size);
    var change = 0.0;
    for (var level = 0; level < SHADING_LEVELS; level++) {
        let sampled = textureSampleLevel(pyramid, linear_clamp, level_uv, f32(level)).xy;
        let strength = abs(sampled.x * sampled.y);
        if strength > 0.0 {
            change = max(change, strength);
        }
    }
    textureStore(out_shading, h, vec4<f32>(saturate(change), 0.0, 0.0, 0.0));
}

// ---- 4. Prepare reactivity (ffx_fsr3upscaler_prepare_reactivity.h) ----

fn reconstructed_previous_depth(p: vec2<i32>) -> f32 {
    return bitcast<f32>(reconstructed_depth[reconstructed_index(p)]);
}

fn disocclusion(uv: vec2<f32>, motion_vector: vec2<f32>, current_view_depth: f32) -> f32 {
    let size = render_size();
    let nearest_in_meters = min(current_view_depth * u.depth.z, FP16_MAX);
    let threshold = reconstructed_depth_mv_px_threshold(nearest_in_meters);
    let mv = motion_vector * f32(velocity_4k(motion_vector) > threshold);
    let sampling = bilinear(uv + mv, size);
    var amount = 0.0;
    var weight_sum = 0.0;
    var potential = true;
    for (var index = 0; index < 4 && potential; index++) {
        let at = clamp_load(sampling.base, bilinear_offset(index), size);
        let weight = sampling.weights[index];
        if weight > RECONSTRUCTED_DEPTH_WEIGHT_THRESHOLD {
            let previous = view_depth(reconstructed_previous_depth(at));
            let difference = current_view_depth - previous;
            potential = potential && difference > FP32_MIN;
            if potential {
                let half_viewport = length(u.render.xy * 0.5);
                let depth_threshold = max(current_view_depth, previous);
                let separation = 1.37e-05 * half_viewport * depth_threshold;
                amount += saturate(separation / difference) * weight;
                weight_sum += weight;
            }
        }
    }
    return select(0.0, saturate(1.0 - amount / weight_sum), potential && weight_sum > 0.0);
}

// The SDK loads outside the scene as zero.
fn load_or_zero(source: texture_2d<f32>, p: vec2<i32>) -> vec4<f32> {
    if on_screen(p, render_size()) {
        return textureLoad(source, p, 0);
    }
    return vec4<f32>(0.0);
}

fn motion_divergence(uv: vec2<f32>, mv: vec2<f32>, current_depth: f32) -> f32 {
    let at = vec2<i32>((uv + mv) * u.render.xy);
    let reprojected_depth = load_or_zero(depth, at).x;
    let reprojected_mv = load_or_zero(motion, at).xy;
    let reprojected_velocity = velocity_4k(reprojected_mv);
    let velocity = velocity_4k(mv);
    let distance_factor = min_divided_by_max(
        view_depth_in_meters(reprojected_depth),
        view_depth_in_meters(current_depth),
        0.0,
    );
    let velocity_factor = saturate(velocity / 10.0);
    let ratio = select(saturate(reprojected_velocity / velocity), 0.0, velocity <= 0.0);
    return (1.0 - ratio) * distance_factor * velocity_factor;
}

// FSR's generated reactive mask: how much see-through surfaces changed the
// pixel (tonemapped, the widest channel, held to a threshold).
fn reactive_input(p: vec2<i32>) -> f32 {
    if u.depth.w < 0.5 {
        return 0.0;
    }
    let before = tonemap(textureLoad(opaque_color, p, 0).rgb);
    let after = tonemap(textureLoad(scene_color, p, 0).rgb);
    let delta = abs(after - before);
    let value = max(delta.x, max(delta.y, delta.z)) * u.reactive.x;
    return select(u.reactive.z, 0.0, value < u.reactive.y) * u.tuning.w;
}

fn dilated_reactive_input(p: vec2<i32>) -> f32 {
    var dilated = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            dilated = max(dilated, reactive_input(clamp_load(p, vec2<i32>(x, y), render_size())));
        }
    }
    return dilated;
}

fn thin_feature_confidence(p: vec2<i32>) -> f32 {
    // 1 2 3
    // 4 0 5
    // 6 7 8
    var offsets = array<vec2<i32>, 9>(
        vec2<i32>(0, 0),
        vec2<i32>(-1, -1),
        vec2<i32>(0, -1),
        vec2<i32>(1, -1),
        vec2<i32>(-1, 0),
        vec2<i32>(1, 0),
        vec2<i32>(-1, 1),
        vec2<i32>(0, 1),
        vec2<i32>(1, 1),
    );
    var samples: array<f32, 9>;
    var luma_min = FP32_MAX;
    var luma_max = FP32_MIN;
    for (var index = 0; index < 9; index++) {
        let at = clamp_load(p, offsets[index], render_size());
        samples[index] = textureLoad(luma, at, 0).x * exposure();
        luma_min = min(luma_min, samples[index]);
        luma_max = max(luma_max, samples[index]);
    }
    // All alike: no ridge (the SDK's 0/0 compares false the same way).
    if luma_max - luma_min <= 0.0 {
        return 0.0;
    }
    var dissimilar_min = FP32_MAX;
    var dissimilar_max = 0.0;
    var pattern = 1u;
    for (var index = 1; index < 9; index++) {
        let difference = abs(samples[index] - samples[0]) / (luma_max - luma_min);
        if difference < 0.9 {
            pattern |= 1u << u32(index);
        } else {
            dissimilar_min = min(dissimilar_min, samples[index]);
            dissimilar_max = max(dissimilar_max, samples[index]);
        }
    }
    let ridge = samples[0] > dissimilar_max || samples[0] < dissimilar_min;
    if !ridge {
        return 0.0;
    }
    // Upper left, upper right, lower left, lower right.
    var rejections = array<u32, 4>(
        (1u << 1u) | (1u << 2u) | (1u << 4u) | 1u,
        (1u << 2u) | (1u << 3u) | (1u << 5u) | 1u,
        (1u << 4u) | (1u << 6u) | (1u << 7u) | 1u,
        (1u << 5u) | (1u << 7u) | (1u << 8u) | 1u,
    );
    for (var index = 0; index < 4; index++) {
        if (pattern & rejections[index]) == rejections[index] {
            return 0.0;
        }
    }
    return 1.0 - luma_min / luma_max;
}

fn update_accumulation(p: vec2<i32>, uv: vec2<f32>, mv: vec2<f32>, disoccluded: f32, shading_change: f32) -> f32 {
    let reprojected = uv + mv;
    var accumulation = 0.0;
    if !first_frame() && uv_inside(reprojected) {
        let at = clamp_uv(reprojected, render_size(), render_size());
        accumulation = saturate(textureSampleLevel(previous_accumulation, linear_clamp, at, 0.0).x);
    }
    // A shading change starts the count again; a disocclusion takes it a
    // frame below that.
    accumulation = mix(accumulation, 0.0, shading_change);
    accumulation = mix(accumulation, min(u.tuning.z, accumulation), disoccluded);
    accumulation *= f32(round(accumulation * 100.0) > 1.0);
    textureStore(out_accumulation, p, vec4<f32>(saturate(accumulation + u.tuning.y), 0.0, 0.0, 0.0));
    return accumulation;
}

@compute @workgroup_size(8, 8)
fn cs_prepare_reactivity(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    let size = render_size();
    if !on_screen(p, size) {
        return;
    }
    let uv = (vec2<f32>(p) + 0.5) * u.render.zw;
    let mv = textureLoad(motion, p, 0).xy;
    let dilated_depth = textureLoad(depth, p, 0).x;
    let disoccluded = disocclusion(uv, mv, view_depth(dilated_depth));
    let shading_uv = clamp_uv(uv - jitter() * u.render.zw, half_size(), half_size());
    let shading_change = max(
        dilated_reactive_input(p),
        saturate(textureSampleLevel(shading, linear_clamp, shading_uv, 0.0).x),
    );
    let reactiveness = motion_divergence(uv, mv, dilated_depth);
    let accumulation = update_accumulation(p, uv, mv, disoccluded, shading_change);
    textureStore(out_reactive, p, vec4<f32>(reactiveness, disoccluded, shading_change, accumulation));
    let lock = thin_feature_confidence(p);
    if lock > 0.01 {
        let at = output_pixel_of(p);
        if on_screen(at, output_size()) {
            locks[u32(at.y) * u32(u.output.x) + u32(at.x)] = lock;
        }
    }
}

// ---- 5. Luma instability (ffx_fsr3upscaler_luma_instability.h) ----

@compute @workgroup_size(8, 8)
fn cs_luma_instability(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    let size = render_size();
    if !on_screen(p, size) {
        return;
    }
    var history = vec4<f32>(0.0);
    var factor = 0.0;
    let mv = textureLoad(motion, p, 0).xy;
    let uv = (vec2<f32>(p) + 0.5) * u.render.zw;
    let uv_jittered = uv + jitter() * u.render.zw;
    let reprojected = uv + previous_jitter() * u.render.zw + mv;
    if uv_inside(reprojected) {
        let at = clamp_uv(uv_jittered, size, size);
        let masks = saturate(textureSampleLevel(reactive, linear_clamp, at, 0.0));
        // Only where the pixel has gathered enough frames.
        if masks.w > 0.9 {
            let current = textureSampleLevel(luma, linear_clamp, at, 0.0).x * exposure();
            if !first_frame() {
                let previous_at = clamp_uv(reprojected, size, size);
                history = textureSampleLevel(previous_luma_history, linear_clamp, previous_at, 0.0)
                    * exposure();
            }
            var flips = 0.0;
            let diff0 = current - history.x;
            let similarity0 = min_divided_by_max(current, history.x, 1.0);
            var max_similarity = similarity0;
            if similarity0 < 1.0 {
                for (var i = 1; i <= 3; i++) {
                    let diff1 = current - history[i];
                    let similarity1 = min_divided_by_max(current, history[i], 0.0);
                    if sign(diff0) == sign(diff1) {
                        max_similarity = max(max_similarity, similarity1);
                    }
                }
                flips = f32(max_similarity > similarity0);
            }
            history = vec4<f32>(current, history.x, history.y, history.z) / exposure();
            factor = flips * f32(history.w != 0.0);
            let velocity_weight = 1.0 - saturate(velocity_4k(mv) / 20.0);
            factor *= velocity_weight * (1.0 - masks.y) * (1.0 - masks.x) * (1.0 - masks.z);
        }
    }
    textureStore(out_luma_history, p, history);
    textureStore(out_instability, p, vec4<f32>(factor, 0.0, 0.0, 0.0));
}

// ---- 6. Accumulate (ffx_fsr3upscaler_accumulate.h, _upsample.h, _reproject.h) ----

fn lanczos2(x: f32) -> f32 {
    let held = min(abs(x), 2.0);
    if held < EPSILON {
        return 1.0;
    }
    return (sin(PI * held) / (PI * held)) * (sin(0.5 * PI * held) / (0.5 * PI * held));
}

// FSR 1's approximation of Lanczos 2 from the squared distance (at most 4).
fn lanczos2_approx_sq(x2: f32) -> f32 {
    let held = min(x2, 4.0);
    let a = (2.0 / 5.0) * held - 1.0;
    let b = (1.0 / 4.0) * held - 1.0;
    return ((25.0 / 16.0) * a * a - (25.0 / 16.0 - 1.0)) * (b * b);
}

fn lanczos2_row(c0: vec4<f32>, c1: vec4<f32>, c2: vec4<f32>, c3: vec4<f32>, t: f32) -> vec4<f32> {
    let w0 = lanczos2(-1.0 - t);
    let w1 = lanczos2(-0.0 - t);
    let w2 = lanczos2(1.0 - t);
    let w3 = lanczos2(2.0 - t);
    return (w0 * c0 + w1 * c1 + w2 * c2 + w3 * c3) / (w0 + w1 + w2 + w3);
}

fn history_at(p: vec2<i32>, size: vec2<i32>) -> vec4<f32> {
    return textureLoad(previous_history, clamp(p, vec2<i32>(0), size - 1), 0);
}

// Last frame's picture at `uv` through a 4×4 Lanczos 2 kernel, held within
// the four texels around it (the SDK's reference history sampler).
fn sample_history(uv: vec2<f32>, size: vec2<i32>) -> vec4<f32> {
    var at = uv * vec2<f32>(size) - 0.5;
    let f = fract(at);
    at = clamp(at, vec2<f32>(0.0), vec2<f32>(size - 1));
    let base = vec2<i32>(floor(at));
    var rows: array<vec4<f32>, 4>;
    for (var y = 0; y < 4; y++) {
        let row = base.y - 1 + y;
        rows[y] = lanczos2_row(
            history_at(vec2<i32>(base.x - 1, row), size),
            history_at(vec2<i32>(base.x, row), size),
            history_at(vec2<i32>(base.x + 1, row), size),
            history_at(vec2<i32>(base.x + 2, row), size),
            f.x,
        );
    }
    let color = lanczos2_row(rows[0], rows[1], rows[2], rows[3], f.y);
    let c11 = history_at(base, size);
    let c21 = history_at(base + vec2<i32>(1, 0), size);
    let c12 = history_at(base + vec2<i32>(0, 1), size);
    let c22 = history_at(base + vec2<i32>(1, 1), size);
    return clamp(color, min(min(c11, c21), min(c12, c22)), max(max(c11, c21), max(c12, c22)));
}

struct Box {
    center: vec3<f32>,
    spread: vec3<f32>,
    low: vec3<f32>,
    high: vec3<f32>,
    weight: f32,
}

fn box_add(clip_box: ptr<function, Box>, first: bool, color: vec3<f32>, weight: f32) {
    let weighted = color * weight;
    if first {
        (*clip_box).low = color;
        (*clip_box).high = color;
        (*clip_box).center = weighted;
        (*clip_box).spread = color * weighted;
        (*clip_box).weight = weight;
    } else {
        (*clip_box).low = min((*clip_box).low, color);
        (*clip_box).high = max((*clip_box).high, color);
        (*clip_box).center += weighted;
        (*clip_box).spread += color * weighted;
        (*clip_box).weight += weight;
    }
}

// The box's mean and standard deviation.
fn box_finish(clip_box: ptr<function, Box>) {
    let weight = select(1.0, (*clip_box).weight, abs((*clip_box).weight) > FP32_MIN);
    (*clip_box).weight = weight;
    (*clip_box).center /= weight;
    (*clip_box).spread /= weight;
    (*clip_box).spread = sqrt(abs((*clip_box).spread - (*clip_box).center * (*clip_box).center));
}

fn prepared_color(p: vec2<i32>) -> vec3<f32> {
    return rgb_to_ycocg(max(vec3<f32>(0.0), textureLoad(scene_color, p, 0).rgb) * exposure());
}

@compute @workgroup_size(8, 8)
fn cs_accumulate(@builtin(global_invocation_id) id: vec3<u32>) {
    let q = vec2<i32>(id.xy);
    let output = output_size();
    if !on_screen(q, output) {
        return;
    }
    let size = render_size();

    // The pass's inputs (InitPassData).
    let hr_uv = (vec2<f32>(q) + 0.5) * u.output.zw;
    let lr_uv_jittered = hr_uv + jitter() * u.render.zw;
    let lr_uv_sampler = clamp_uv(lr_uv_jittered, size, size);
    let mv = textureLoad(motion, clamp(vec2<i32>(hr_uv * u.render.xy), vec2<i32>(0), size - 1), 0).xy;
    let velocity = velocity_4k(mv);
    let reprojected_uv = hr_uv + mv;
    let existing = uv_inside(reprojected_uv);
    let luma_instability = textureSampleLevel(instability, linear_clamp, clamp_uv(hr_uv, size, size), 0.0).x;
    let farthest_uv = clamp_uv(lr_uv_jittered, half_size(), half_size());
    let farthest_in_meters = textureSampleLevel(pyramid, linear_clamp, farthest_uv, 0.0).z;
    let new_sample = !existing || first_frame();
    let masks = saturate(textureSampleLevel(reactive, linear_clamp, lr_uv_sampler, 0.0));
    let reactive_mask = masks.x;
    let disoccluded = masks.y;
    let shading_change = masks.z;
    let accumulation = masks.w * f32(round(masks.w * 100.0) > 1.0);

    // Last frame's picture where this pixel was (ReprojectHistoryColor).
    var history_color = vec3<f32>(0.0);
    var lock = 0.0;
    if existing && !new_sample {
        let reprojected = sample_history(reprojected_uv, output);
        history_color = rgb_to_ycocg(reprojected.rgb * exposure());
        lock = reprojected.w;
    }

    // Locks (UpdateLockStatus).
    let lock_index = u32(q.y) * u32(u.output.x) + u32(q.x);
    lock *= f32(!new_sample);
    let lifetime_decrease_factor = max(shading_change, max(reactive_mask, disoccluded));
    lock = max(0.0, lock - lifetime_decrease_factor * LOCK_MAX);
    let lock_contribution = saturate(saturate(lock - LOCK_THRESHOLD) * (LOCK_MAX - LOCK_THRESHOLD));
    let new_lock = locks[lock_index] * (1.0 - reactive_mask);
    lock = clamp(lock + new_lock, 0.0, LOCK_MAX);
    lock = max(0.0, lock - (0.1 / jitter_phases()) * (1.0 - lifetime_decrease_factor));
    // A lock that would leave the screen next frame goes.
    lock *= f32(uv_inside(hr_uv - mv));

    // ComputeBaseAccumulationWeight.
    var history_weight = min(
        accumulation,
        mix(accumulation, 0.15, saturate(max(0.0, velocity * u.tuning.x) / 0.5)),
    );

    // This frame's samples through a sliced Lanczos 2 kernel
    // (ComputeUpsampledColorAndWeight).
    let dst = vec2<f32>(q) + 0.5;
    let src = dst * downscale_factor();
    let src_pixel = vec2<i32>(floor(src));
    let src_unjittered = vec2<f32>(src_pixel) + 0.5 - jitter();
    let base_offset = src_unjittered - src;
    let flip_col = src_unjittered.x > src.x;
    let flip_row = src_unjittered.y > src.y;
    let offset_tl = vec2<i32>(select(-1, -2, flip_col), select(-1, -2, flip_row));
    let initial = accumulation == 0.0;
    let kernel_bias_max = min(1.99, 1.0 + (1.0 / downscale_factor().x - 1.0));
    let kernel_bias_min = max(1.0, (1.0 + kernel_bias_max) * 0.3);
    let kernel_bias_weight = min(
        1.0 - disoccluded * 0.5,
        min(1.0 - shading_change, saturate(history_weight * 5.0)),
    );
    let kernel_bias = mix(kernel_bias_min, kernel_bias_max, kernel_bias_weight);
    var upsampled = vec3<f32>(0.0);
    var upsampled_weight = 0.0;
    var clip_box: Box;
    for (var row = 0; row < 3; row++) {
        for (var col = 0; col < 3; col++) {
            let col_row = vec2<i32>(select(col, 3 - col, flip_col), select(row, 3 - row, flip_row));
            let sample_offset = base_offset + vec2<f32>(offset_tl + col_row);
            let sample_at = src_pixel + offset_tl + col_row;
            var color = prepared_color(clamp_load(sample_at, vec2<i32>(0), size));
            if initial {
                color = rgb_to_ycocg(tonemap(ycocg_to_rgb(color)));
            }
            let on = f32(on_screen(sample_at, size));
            if !initial {
                let biased = sample_offset * kernel_bias;
                let weight = on * lanczos2_approx_sq(dot(biased, biased));
                upsampled += color * weight;
                upsampled_weight += weight;
            }
            let box_weight = exp(-2.3 * dot(sample_offset, sample_offset)) * on;
            box_add(&clip_box, row == 0 && col == 0, color, box_weight);
        }
    }
    box_finish(&clip_box);
    upsampled_weight *= f32(upsampled_weight > EPSILON);
    if upsampled_weight > EPSILON {
        upsampled /= upsampled_weight;
        upsampled_weight *= AVERAGE_LANCZOS_WEIGHT_PER_FRAME;
        upsampled = clamp(upsampled, clip_box.low, clip_box.high);
    }
    if initial {
        upsampled = rgb_to_ycocg(inverse_tonemap(ycocg_to_rgb(clip_box.center)));
        upsampled_weight = 1.0;
        history_weight = 0.0;
    }

    // RectifyHistory: last frame's color held near this frame's.
    let velocity_factor = saturate(velocity / 20.0);
    let distance_factor = saturate(0.75 - farthest_in_meters / 20.0);
    let box_scale_t = max(
        velocity_factor,
        max(distance_factor, max(1.0 - accumulation, max(sqrt(reactive_mask), shading_change))),
    );
    let box_scale = mix(3.0, 1.0, box_scale_t);
    let scaled = clip_box.spread * vec3<f32>(1.7, 1.0, 1.0) * box_scale;
    let held_scaled = max(scaled, vec3<f32>(1.193e-7));
    let transformed = (history_color - clip_box.center) / held_scaled;
    if length(transformed) > 1.0 {
        let clamped = normalize(transformed) * scaled + clip_box.center;
        let contribution = max(luma_instability, lock_contribution) * accumulation * (1.0 - disoccluded);
        history_color = mix(clamped, history_color, saturate(contribution));
    }

    // Accumulate, tonemapped as the input is HDR.
    history_weight *= f32(history_weight > FP16_MIN);
    history_weight = max(EPSILON, history_weight + upsampled_weight);
    let upsampled_toned = rgb_to_ycocg(tonemap(ycocg_to_rgb(upsampled)));
    let history_toned = rgb_to_ycocg(tonemap(ycocg_to_rgb(history_color)));
    let alpha = saturate(upsampled_weight / history_weight);
    var result = inverse_tonemap(ycocg_to_rgb(mix(history_toned, upsampled_toned, alpha)));
    result = max(result / exposure(), vec3<f32>(0.0));

    textureStore(out_history, q, vec4<f32>(result, lock));
    textureStore(out_color, q, vec4<f32>(result, 1.0));
    locks[lock_index] = 0.0;
}
