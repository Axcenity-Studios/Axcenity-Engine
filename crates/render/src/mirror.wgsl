// Shows one eye of a headset in the desktop window (renderer/eyes.rs):
// the eye's picture scaled to cover the window, cut at the sides or at
// the top and bottom where their shapes differ.

// Must match `Fit` in renderer/eyes.rs.
struct Fit {
    // The part of the eye's picture shown: its size and its corner, in
    // texture coordinates.
    scale: vec2<f32>,
    offset: vec2<f32>,
}

@group(0) @binding(0) var eye: texture_2d<f32>;
@group(0) @binding(1) var eye_sampler: sampler;
@group(0) @binding(2) var<uniform> fit: Fit;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_mirror(@builtin(vertex_index) index: u32) -> Corner {
    // One triangle that covers the screen.
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: Corner;
    out.position = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(corner.x, 1.0 - corner.y);
    return out;
}

@fragment
fn fs_mirror(in: Corner) -> @location(0) vec4<f32> {
    let color = textureSampleLevel(eye, eye_sampler, in.uv * fit.scale + fit.offset, 0.0);
    return vec4<f32>(color.rgb, 1.0);
}
