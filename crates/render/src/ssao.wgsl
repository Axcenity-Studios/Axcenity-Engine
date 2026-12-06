// Screen-space ambient occlusion: how much of the hemisphere above each
// solid surface is hidden by what's near it, from the prepass's depth and
// view-space normals. Drawn at half the scene's size, then blurred without
// blurring across edges. The scene pass multiplies the result into ambient
// and sky light only.
//
// `fs_occlusion` is horizon-based (ground-truth ambient occlusion, as
// Jimenez et al. 2016 and Intel's XeGTAO): along a few lines across the
// screen through each pixel it finds the highest thing standing on each
// side, and works out how much of the sky between the two horizons the
// surface sees, cosine-weighted. It also finds the way the open sky lies
// from the surface (its bent normal), which the scene pass takes sky light
// from. `fs_occlusion_classic` is the point-sampled occlusion from before
// 2026-11-29 (RP1), kept for `AXCENITY_NO_GROUNDING`.
//
// The target's r is how open the surface is (1 nothing hidden), g and b
// its bent normal in view space (octahedral, 0 to 1), and a how little
// that bent normal counts (1 not at all: the sky, cut-outs, ray traced
// occlusion over nothing).
//
// With screen-space GI, `fs_occlusion_gi` also writes a second target: the
// light that bounces onto the surface off what stands over it. Each time a
// step along a line finds a higher horizon, the cosine-weighted share of
// the sky that step hid is lit instead by what the step found, as last
// frame's picture showed it (reprojected, so it holds still as the camera
// moves). Its rgb is that light, ready to be multiplied by the surface's
// diffuse colour; a is unused. `fs_blur_gi` blurs both into the two layers
// the scene reads.
// View space is right-handed: the camera looks down -Z, so nearer points
// have larger (less negative) z.

// Must match `OcclusionUniform` in renderer/types.rs.
struct Occlusion {
    projection: mat4x4<f32>,
    inv_projection: mat4x4<f32>,
    // x: lines across the screen per pixel (`fs_occlusion_classic`:
    // samples), y: the radius of ray traced and classic occlusion in units,
    // z: the horizons' radius in units, w: steps along each half line.
    settings: vec4<f32>,
}

@group(0) @binding(0) var depth_texture: texture_depth_2d;
// The occlusion pass reads the normals here; the blur reads the raw occlusion.
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var<uniform> occlusion: Occlusion;
// The blur with screen-space GI: the raw bounce, beside the raw occlusion
// in `source`.
@group(0) @binding(3) var bounce_source: texture_2d<f32>;

// Must match `ScreenGiUniform` in renderer/types.rs.
struct ScreenGi {
    // The camera's view space to last frame's clip space, where its
    // picture was drawn.
    to_previous: mat4x4<f32>,
    // x: 1 to gather (0 when there's no last frame to read), y: the
    // brightest a step's light counts as, so a glint doesn't speckle.
    settings: vec4<f32>,
}

// Last frame's picture, linear light, before bloom and tone mapping (as
// screen-space reflections read it), for `fs_occlusion_gi`. Bound for
// every horizon pass; read only while gathering.
@group(1) @binding(0) var previous_scene: texture_2d<f32>;
@group(1) @binding(1) var previous_sampler: sampler;
@group(1) @binding(2) var<uniform> screen_gi: ScreenGi;

// One triangle that covers the whole target.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let xy = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(xy * 2.0 - 1.0, 0.0, 1.0);
}

// The same noise as `pixel_noise` in lighting.wgsl.
fn pixel_noise(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

// The full-size pixel a half-size one stands for, kept on the texture.
fn depth_pixel(half_pixel: vec2<i32>) -> vec2<i32> {
    let last = vec2<i32>(textureDimensions(depth_texture)) - 1;
    return clamp(half_pixel * 2, vec2<i32>(0), last);
}

// The view-space point at texture coordinate `uv` (0 to 1, down from the
// top) with prepass depth `depth`.
fn view_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let view = occlusion.inv_projection * clip;
    return view.xyz / view.w;
}

// Nothing hidden, and no bent normal.
const OPEN: vec4<f32> = vec4<f32>(1.0, 0.5, 0.5, 1.0);
const PI: f32 = 3.14159265;
const HALF_PI: f32 = 1.5707963;
// The furthest a pixel's search reaches across the screen, as a share of
// its height. Up close the radius covers much of the screen; past this it
// shrinks, so a surface near the camera searches its own neighbourhood and
// not the whole frame.
const MAX_SCREEN_RADIUS: f32 = 0.25;
// The outer share of the radius over which something standing there counts
// less and less (XeGTAO's falloff), so a building far behind a post doesn't
// darken it and the occlusion ends softly at the radius.
const FALLOFF: f32 = 0.5;

// The prepass normal's w on cut-outs' pixels and see-through leaves'
// (shader.wgsl's `PREPASS_CUT_OUT`, `PREPASS_STANDARD_CUT_OUT`,
// `PREPASS_CHARACTER_CUT_OUT` and `PREPASS_LEAF`; solid pixels are 1 or
// more, a character's 0.5).
fn is_cut_out(w: f32) -> bool {
    return abs(w - 0.875) < 0.01 || abs(w - 0.85) < 0.01 || abs(w - 0.625) < 0.01
        || abs(w - 0.75) < 0.01;
}

// `normal` (view space, normalized) folded onto an octahedron, 0 to 1.
fn octahedral(normal: vec3<f32>) -> vec2<f32> {
    var p = normal.xy / (abs(normal.x) + abs(normal.y) + abs(normal.z));
    if normal.z < 0.0 {
        p = (1.0 - abs(p.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    }
    return p * 0.5 + 0.5;
}

// The view-space point on screen at `uv`, or none (w 0) off the screen
// and in the sky.
fn seen_at(uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    if any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) {
        return vec4<f32>(0.0);
    }
    let pixel = vec2<i32>(uv * size);
    let depth = textureLoad(depth_texture, pixel, 0);
    if depth >= 1.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(view_position((vec2<f32>(pixel) + 0.5) / size, depth), 1.0);
}

// The cosine of the angle from the view direction `v` up to `seen` from
// `p`, eased down to `low` (the surface's own horizon) as `seen` gets
// further than the falloff's start: `falloff` is its multiply and add.
fn horizon_cos(seen: vec4<f32>, p: vec3<f32>, v: vec3<f32>, low: f32, falloff: vec2<f32>) -> f32 {
    if seen.w == 0.0 {
        return low;
    }
    let delta = seen.xyz - p;
    let distance = length(delta);
    if distance < 1e-4 {
        return low;
    }
    let weight = clamp(distance * falloff.x + falloff.y, 0.0, 1.0);
    return mix(low, dot(delta, v) / distance, weight);
}

// The occlusion target, and the bounce target while gathering.
struct Horizons {
    @location(0) occlusion: vec4<f32>,
    @location(1) bounce: vec4<f32>,
}

@fragment
fn fs_occlusion(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return horizons(position, false).occlusion;
}

@fragment
fn fs_occlusion_gi(@builtin(position) position: vec4<f32>) -> Horizons {
    return horizons(position, screen_gi.settings.x > 0.5);
}

// The cosine-weighted share of a line's half that's open above the horizon
// at angle `h` from the view direction, for a normal at `angle_n` (XeGTAO's
// `iarc`). The higher the horizon (`h` toward 0), the less.
fn open_arc(h: f32, angle_n: f32, cos_n: f32, sin_n: f32) -> f32 {
    return (cos_n + 2.0 * h * sin_n - cos(2.0 * h - angle_n)) * 0.25;
}

// The horizon's angle from the view direction on the line's side ahead
// (`side` 1) or behind (-1), from its cosine, kept inside the normal's
// hemisphere.
fn horizon_angle(horizon: f32, side: f32, angle_n: f32) -> f32 {
    return angle_n + clamp(side * acos(clamp(horizon, -1.0, 1.0)) - angle_n, -HALF_PI, HALF_PI);
}

// The light last frame's picture showed at view-space `seen` (at `seen_uv`
// on this frame's screen), as it falls on the surface at `p`: nothing when
// it's off last frame's screen or faces away from `p`.
fn bounced_light(seen: vec3<f32>, seen_uv: vec2<f32>, p: vec3<f32>, size: vec2<f32>) -> vec3<f32> {
    let facing = textureLoad(source, vec2<i32>(seen_uv * size), 0).xyz;
    if dot(facing, p - seen) <= 0.0 {
        return vec3<f32>(0.0);
    }
    let clip = screen_gi.to_previous * vec4<f32>(seen, 1.0);
    if clip.w <= 1e-4 {
        return vec3<f32>(0.0);
    }
    let ndc = clip.xy / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) {
        return vec3<f32>(0.0);
    }
    let light = max(textureSampleLevel(previous_scene, previous_sampler, uv, 0.0).rgb,
        vec3<f32>(0.0));
    let peak = max(max(light.r, light.g), light.b);
    return light * min(1.0, screen_gi.settings.y / max(peak, 1e-4));
}

fn horizons(position: vec4<f32>, gather: bool) -> Horizons {
    var out: Horizons;
    out.occlusion = OPEN;
    out.bounce = vec4<f32>(0.0);
    let pixel = depth_pixel(vec2<i32>(position.xy));
    let size = vec2<f32>(textureDimensions(depth_texture));
    let depth = textureLoad(depth_texture, pixel, 0);
    // Nothing solid here (the sky): nothing to hide.
    if depth >= 1.0 {
        return out;
    }
    let uv = (vec2<f32>(pixel) + 0.5) / size;
    let p = view_position(uv, depth);
    let normal_texel = textureLoad(source, pixel, 0);
    let n = normalize(normal_texel.xyz);
    let v = normalize(-p);
    // A cut-out's pixel (a leaf card, a blade of grass) and a see-through
    // leaf's keep the classic occlusion over the short radius: the prepass
    // sees a crown as a solid heap of cards, and horizons over it, even
    // over 1.5 units, took a quarter of a crown's light from below. Their
    // look was tuned on it (`LEAF_SCREEN_OCCLUSION`). What cut-outs hide
    // on the ground round them is found by the ground's own horizons.
    // Nothing bounces onto them here (leaves light themselves through).
    if is_cut_out(normal_texel.w) {
        // 8 points at Low (2 lines), 16 at High (`horizon_search`).
        let count = select(16u, 8u, u32(occlusion.settings.x) <= 2u);
        out.occlusion = vec4<f32>(classic_open(position.xy, p, n, count), OPEN.yzw);
        return out;
    }

    // How far a unit reaches across the screen (0 to 1 each way) here, and
    // the radius, held to `MAX_SCREEN_RADIUS` of the screen.
    let per_stud = vec2<f32>(occlusion.projection[0][0], occlusion.projection[1][1]) * 0.5
        / max(-p.z, 1e-4);
    let reach = min(occlusion.settings.z * per_stud.y, MAX_SCREEN_RADIUS);
    let radius = reach / per_stud.y;
    // Under two pixels across: too far for anything near it to show.
    if reach * size.y < 2.0 {
        return out;
    }
    let falloff_range = FALLOFF * radius;
    let falloff = vec2<f32>(-1.0 / falloff_range, radius / falloff_range);

    let slices = max(u32(occlusion.settings.x), 1u);
    let steps = max(u32(occlusion.settings.w), 1u);
    // Turned and stepped differently from pixel to pixel; the blur evens
    // them out.
    let turn = pixel_noise(position.xy);
    let jitter = pixel_noise(position.xy + vec2<f32>(17.0, 59.0));
    // The nearest step is a pixel out, so a pixel never finds itself.
    let nearest = 1.0 / (reach * size.y);

    var visibility = 0.0;
    var bent = vec3<f32>(0.0);
    var bounce = vec3<f32>(0.0);
    for (var s = 0u; s < slices; s++) {
        // A line across the screen (`direction` in view space), and the
        // plane through it and the camera that the horizons are found in.
        let phi = (f32(s) + turn) * PI / f32(slices);
        let line = vec2<f32>(cos(phi), sin(phi));
        let direction = vec3<f32>(line, 0.0);
        let ortho = normalize(direction - dot(direction, v) * v);
        let axis = normalize(cross(direction, v));
        // The normal flattened onto that plane, and its angle from `v`.
        let projected = n - axis * dot(n, axis);
        let projected_length = length(projected);
        let cos_n = clamp(dot(projected, v) / max(projected_length, 1e-4), 0.0, 1.0);
        let angle_n = select(-1.0, 1.0, dot(ortho, projected) >= 0.0) * acos(cos_n);
        let sin_n = sin(angle_n);
        // The surface's own horizons, which nothing lower can hide.
        let low_ahead = cos(angle_n + HALF_PI);
        let low_behind = cos(angle_n - HALF_PI);
        var ahead = low_ahead;
        var behind = low_behind;
        let offset = vec2<f32>(line.x * per_stud.x, -line.y * per_stud.y) * radius;
        for (var i = 0u; i < steps; i++) {
            // Closer together near the pixel, where creases are.
            let k = (f32(i) + jitter) / f32(steps);
            let t = max(k * k, nearest);
            let uv_ahead = uv + offset * t;
            let uv_behind = uv - offset * t;
            let seen_ahead = seen_at(uv_ahead, size);
            let seen_behind = seen_at(uv_behind, size);
            let new_ahead = max(ahead, horizon_cos(seen_ahead, p, v, low_ahead, falloff));
            let new_behind = max(behind,
                horizon_cos(seen_behind, p, v, low_behind, falloff));
            if gather {
                // The share of the sky this step hid on each side is lit
                // by what hid it.
                let hid_ahead = open_arc(horizon_angle(ahead, 1.0, angle_n), angle_n, cos_n, sin_n)
                    - open_arc(horizon_angle(new_ahead, 1.0, angle_n), angle_n, cos_n, sin_n);
                let hid_behind =
                    open_arc(horizon_angle(behind, -1.0, angle_n), angle_n, cos_n, sin_n)
                    - open_arc(horizon_angle(new_behind, -1.0, angle_n), angle_n, cos_n, sin_n);
                if hid_ahead > 1e-5 {
                    bounce += bounced_light(seen_ahead.xyz, uv_ahead, p, size) * hid_ahead
                        * projected_length;
                }
                if hid_behind > 1e-5 {
                    bounce += bounced_light(seen_behind.xyz, uv_behind, p, size) * hid_behind
                        * projected_length;
                }
            }
            ahead = new_ahead;
            behind = new_behind;
        }
        // The horizons as angles from `v`, inside the normal's hemisphere,
        // and the cosine-weighted share of the arc between them.
        let h0 = horizon_angle(behind, -1.0, angle_n);
        let h1 = horizon_angle(ahead, 1.0, angle_n);
        let arc0 = open_arc(h0, angle_n, cos_n, sin_n);
        let arc1 = open_arc(h1, angle_n, cos_n, sin_n);
        visibility += projected_length * (arc0 + arc1);
        // The cosine-weighted mean of the open directions in this plane
        // (XeGTAO's bent normal): flat open ground gives back its normal.
        let t0 = (6.0 * sin(h0 - angle_n) - sin(3.0 * h0 - angle_n)
            + 6.0 * sin(h1 - angle_n) - sin(3.0 * h1 - angle_n)
            + 16.0 * sin_n - 3.0 * (sin(h0 + angle_n) + sin(h1 + angle_n))) / 12.0;
        let t1 = (-cos(3.0 * h0 - angle_n) - cos(3.0 * h1 - angle_n) + 8.0 * cos_n
            - 3.0 * (cos(h0 + angle_n) + cos(h1 + angle_n))) / 12.0;
        bent += (ortho * t0 + v * t1) * projected_length;
    }
    let open = clamp(visibility / f32(slices), 0.0, 1.0);
    let length_bent = length(bent);
    let solid = length_bent > 1e-4;
    let bent_normal = select(n, bent / max(length_bent, 1e-4), solid);
    out.occlusion = vec4<f32>(open, octahedral(bent_normal), select(1.0, 0.0, solid));
    out.bounce = vec4<f32>(bounce / f32(slices), 0.0);
    return out;
}

// How open the surface at view-space `p`, facing `n`, is by the classic
// occlusion: `count` points over its hemisphere out to the short radius.
fn classic_open(position: vec2<f32>, p: vec3<f32>, n: vec3<f32>, count: u32) -> f32 {
    let size = vec2<f32>(textureDimensions(depth_texture));
    // A frame around the normal, turned per pixel so the few samples hit
    // different places from one pixel to the next (the blur evens them out).
    let angle = pixel_noise(position) * 6.2831853;
    let turn = vec3<f32>(cos(angle), sin(angle), 0.0);
    var t = turn - n * dot(turn, n);
    if dot(t, t) < 1e-4 {
        t = vec3<f32>(0.0, 0.0, 1.0) - n * n.z;
    }
    t = normalize(t);
    let b = cross(n, t);

    let radius = occlusion.settings.y;
    // Small, so flat ground isn't hidden by itself, and growing with
    // distance as depth gets coarser.
    let bias = 0.02 + 0.002 * -p.z;
    var hidden = 0.0;
    for (var i = 0u; i < count; i++) {
        // Points over the hemisphere (a spiral of golden-angle steps, kept
        // off the surface), closer to the middle the earlier they are, so
        // near creases count most.
        let k = (f32(i) + 0.5) / f32(count);
        let up = mix(0.15, 1.0, k);
        let around = f32(i) * 2.3999632;
        let side = sqrt(1.0 - up * up);
        let direction = vec3<f32>(cos(around) * side, sin(around) * side, up);
        let reach = radius * mix(0.1, 1.0, k * k);
        let probe = p + (t * direction.x + b * direction.y + n * direction.z) * reach;

        let clip = occlusion.projection * vec4<f32>(probe, 1.0);
        if clip.w <= 0.0 {
            continue;
        }
        let ndc = clip.xy / clip.w;
        let sample_uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        if any(sample_uv < vec2<f32>(0.0)) || any(sample_uv >= vec2<f32>(1.0)) {
            continue;
        }
        let sample_pixel = vec2<i32>(sample_uv * size);
        let scene_depth = textureLoad(depth_texture, sample_pixel, 0);
        let scene = view_position((vec2<f32>(sample_pixel) + 0.5) / size, scene_depth);
        // Something solid is in front of the sample point. A surface far in
        // front (a part between here and the camera) counts less and less.
        let in_front = select(0.0, 1.0, scene.z >= probe.z + bias);
        let near = smoothstep(0.0, 1.0, radius / max(abs(p.z - scene.z), 1e-4));
        hidden += in_front * near;
    }
    return 1.0 - hidden / f32(max(count, 1u));
}

@fragment
fn fs_occlusion_classic(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = depth_pixel(vec2<i32>(position.xy));
    let size = vec2<f32>(textureDimensions(depth_texture));
    let depth = textureLoad(depth_texture, pixel, 0);
    // Nothing solid here (the sky): nothing to hide.
    if depth >= 1.0 {
        return OPEN;
    }
    let p = view_position((vec2<f32>(pixel) + 0.5) / size, depth);
    let n = normalize(textureLoad(source, pixel, 0).xyz);
    let open = classic_open(position.xy, p, n, u32(occlusion.settings.x));
    return vec4<f32>(open, 0.5, 0.5, 1.0);
}

// How far in front of the camera the prepass's surface at `pixel` is.
fn view_distance(pixel: vec2<i32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth_texture));
    let uv = (vec2<f32>(pixel) + 0.5) / size;
    return -view_position(uv, textureLoad(depth_texture, pixel, 0)).z;
}

// A 3x3 average of the raw occlusion and bent normals, leaving out pixels
// whose surface is at a different distance, so a part's occlusion doesn't
// smear onto what's behind it.
@fragment
fn fs_blur(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let here = vec2<i32>(position.xy);
    let last = vec2<i32>(textureDimensions(source)) - 1;
    let center = view_distance(depth_pixel(here));
    let tolerance = 0.05 * center + 0.05;
    var total = vec4<f32>(0.0);
    var weights = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let pixel = clamp(here + vec2<i32>(x, y), vec2<i32>(0), last);
            let other = view_distance(depth_pixel(pixel));
            let weight = max(1.0 - abs(other - center) / tolerance, 0.0);
            total += textureLoad(source, pixel, 0) * weight;
            weights += weight;
        }
    }
    return select(OPEN, total / weights, weights > 0.0);
}

// `fs_blur` for the occlusion and the bounce together, into the two layers
// the scene reads.
@fragment
fn fs_blur_gi(@builtin(position) position: vec4<f32>) -> Horizons {
    let here = vec2<i32>(position.xy);
    let last = vec2<i32>(textureDimensions(source)) - 1;
    let center = view_distance(depth_pixel(here));
    let tolerance = 0.05 * center + 0.05;
    var occlusion_total = vec4<f32>(0.0);
    var bounce_total = vec4<f32>(0.0);
    var weights = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let pixel = clamp(here + vec2<i32>(x, y), vec2<i32>(0), last);
            let other = view_distance(depth_pixel(pixel));
            let weight = max(1.0 - abs(other - center) / tolerance, 0.0);
            occlusion_total += textureLoad(source, pixel, 0) * weight;
            bounce_total += textureLoad(bounce_source, pixel, 0) * weight;
            weights += weight;
        }
    }
    var out: Horizons;
    out.occlusion = select(OPEN, occlusion_total / weights, weights > 0.0);
    out.bounce = select(vec4<f32>(0.0), bounce_total / weights, weights > 0.0);
    return out;
}
