// Shows the Path Traced view's sums (path_tracer.wgsl, renderer/path_tracer.rs):
// each output pixel the average of its traced pixel's paths so far, through
// the frame's own exposure and tone mapping curve (the view is drawn after
// the frame's own post-processing, so it does them itself), so it's on the
// lit picture's scale. The curves are post.wgsl's: keep them matching
// (`the_path_traced_views_tone_curves_match_the_composites`). Bloom, lens
// effects and grading aren't applied.

// Must match `PathTraceUniform` in renderer/path_tracer.rs.
struct PathTrace {
    inv_view_proj: mat4x4<f32>,
    counts: vec4<u32>,
    // x: output pixels a side per traced pixel, y: the exposure, z: the
    // tone mapping curve (0 Classic, 1 Neutral, 2 Filmic, 3 AgX; -1 off).
    settings: vec4<f32>,
}

@group(0) @binding(0) var<uniform> pt: PathTrace;
@group(0) @binding(1) var<storage, read> pt_sum: array<vec4<f32>>;

@vertex
fn vs_path_traced(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // One triangle covering the screen.
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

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

@fragment
fn fs_path_traced(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let size = pt.counts.xy;
    let traced = min(vec2<u32>(position.xy / pt.settings.x), size - vec2<u32>(1u));
    let sum = pt_sum[traced.y * size.x + traced.x];
    let color = sum.rgb / max(sum.w, 1.0) * pt.settings.y;
    if pt.settings.z > 2.5 {
        return vec4<f32>(clamp(tone_map_agx(color), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
    if pt.settings.z > 1.5 {
        return vec4<f32>(clamp(tone_map_filmic(color), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
    if pt.settings.z > 0.5 {
        return vec4<f32>(clamp(tone_map_neutral(color), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
    if pt.settings.z > -0.5 {
        return vec4<f32>(clamp(tone_map_classic(color), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
