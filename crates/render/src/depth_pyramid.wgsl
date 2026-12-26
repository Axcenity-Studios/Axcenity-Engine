// Virtual geometry's depth pyramid (VG3, renderer/cluster_culling.rs),
// which cluster_culling.wgsl tests clusters against.

// The pyramid. Level 0 is the largest power of two at most the depth's
// size each way; each of its texels takes the farthest depth of the
// texels it covers, two or three a side: the least, as depth is reversed
// (renderer/types.rs `DEPTH_CLEAR`: 1 near, 0 far).
@group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var smaller: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8, 8)
fn pyramid_first(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(smaller);
    if id.x >= size.x || id.y >= size.y {
        return;
    }
    let source = textureDimensions(depth);
    let start = id.xy * source / size;
    let end = min(((id.xy + 1u) * source + size - 1u) / size, source);
    var farthest = 1.0;
    for (var y = start.y; y < end.y; y += 1u) {
        for (var x = start.x; x < end.x; x += 1u) {
            farthest = min(farthest, textureLoad(depth, vec2<u32>(x, y), 0));
        }
    }
    textureStore(smaller, id.xy, vec4<f32>(farthest, 0.0, 0.0, 0.0));
}

@group(0) @binding(2) var larger: texture_2d<f32>;

@compute @workgroup_size(8, 8)
fn pyramid_down(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(smaller);
    if id.x >= size.x || id.y >= size.y {
        return;
    }
    let start = vec2<i32>(id.xy * 2u);
    let last = vec2<i32>(textureDimensions(larger)) - vec2<i32>(1);
    let farthest = min(
        min(
            textureLoad(larger, min(start, last), 0).r,
            textureLoad(larger, min(start + vec2<i32>(1, 0), last), 0).r,
        ),
        min(
            textureLoad(larger, min(start + vec2<i32>(0, 1), last), 0).r,
            textureLoad(larger, min(start + vec2<i32>(1, 1), last), 0).r,
        ),
    );
    textureStore(smaller, id.xy, vec4<f32>(farthest, 0.0, 0.0, 0.0));
}
