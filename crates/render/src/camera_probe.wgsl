// The camera's reflection probe (renderer/camera_probe.rs): a face drawn as
// a camera sees it, copied into its cubemap face mirrored left to right
// (cubemaps look out from inside, so +X lies to a face's left).

@group(0) @binding(0) var face: texture_2d<f32>;

// One triangle that covers the whole target.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let xy = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(xy * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_mirror(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let size = textureDimensions(face);
    let pixel = vec2<u32>(position.xy);
    let color = textureLoad(face, vec2<u32>(size.x - 1u - pixel.x, pixel.y), 0).rgb;
    // Never anything that isn't a finite light: a NaN would spread through
    // the filter's blur over the whole probe.
    let finite = all(color == color) && all(abs(color) < vec3<f32>(65000.0));
    return vec4<f32>(select(vec3<f32>(0.0), max(color, vec3<f32>(0.0)), finite), 1.0);
}
