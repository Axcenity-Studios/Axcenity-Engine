// Virtual geometry's occlusion culling (VG3, renderer/cluster_culling.rs,
// docs/rendering/virtual-geometry.md): a depth pyramid of the prepass's
// depth, the farthest depth of each texel's footprint at every level, and
// two culling passes over the clusters the CPU's cut picked. The first
// tests each cluster's sphere against last frame's pyramid, seen from last
// frame's camera, and keeps what it doesn't hide; the prepass draws those,
// the pyramid is made again from that depth, and the second tests the rest
// against it, from this frame's camera. What the first got wrong (a
// cluster coming out from behind something) is drawn by the second.

struct Args {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

struct Culling {
    // This frame's camera, then last frame's (whose pyramid phase 1 reads).
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    last_view: mat4x4<f32>,
    last_projection: mat4x4<f32>,
    // The pyramid's level 0 size in texels, then its levels.
    pyramid: vec2<f32>,
    levels: u32,
    // The clusters to test.
    count: u32,
    // 1 when last frame's pyramid can be read (phase 1), else 0: all kept.
    last_valid: u32,
    near: f32,
    _pad: vec2<u32>,
}

@group(0) @binding(0) var<uniform> culling: Culling;
// Each cluster's sphere in world space: centre, then radius.
@group(0) @binding(1) var<storage, read> spheres: array<vec4<f32>>;
// Each cluster's draw as the cut made it.
@group(0) @binding(2) var<storage, read> base: array<Args>;
// What phase 1 keeps, then what phase 2 adds.
@group(0) @binding(3) var<storage, read_write> first: array<Args>;
@group(0) @binding(4) var<storage, read_write> second: array<Args>;
@group(0) @binding(5) var pyramid: texture_2d<f32>;

// Whether `sphere` (world space) lies wholly behind what `pyramid` holds,
// as `view` and `projection` see it.
fn hidden(sphere: vec4<f32>, view: mat4x4<f32>, projection: mat4x4<f32>) -> bool {
    let centre = (view * vec4<f32>(sphere.xyz, 1.0)).xyz;
    let radius = sphere.w;
    // The view looks down -Z: `ahead` is the distance in front.
    let ahead = -centre.z;
    if ahead < radius + culling.near {
        // Touching the near plane, or behind the eye: kept.
        return false;
    }
    // The sphere's bounds on screen, each axis by the tangent lines from
    // the eye (Mara and McGuire, "2D Polyhedral Bounds of a Clipped,
    // Perspective-Projected 3D Sphere", JCGT 2013).
    let along = ahead * ahead - radius * radius;
    let tx = sqrt(centre.x * centre.x + along);
    let ty = sqrt(centre.y * centre.y + along);
    let min_x = (tx * centre.x - radius * ahead) / (tx * ahead + radius * centre.x);
    let max_x = (tx * centre.x + radius * ahead) / (tx * ahead - radius * centre.x);
    let min_y = (ty * centre.y - radius * ahead) / (ty * ahead + radius * centre.y);
    let max_y = (ty * centre.y + radius * ahead) / (ty * ahead - radius * centre.y);
    // To normalized device coordinates (an off-centre view's shift too),
    // then to texture coordinates, Y down.
    let scale = vec2<f32>(projection[0][0], projection[1][1]);
    let shift = vec2<f32>(projection[2][0], projection[2][1]);
    let low = vec2<f32>(min_x, min_y) * scale - shift;
    let high = vec2<f32>(max_x, max_y) * scale - shift;
    let uv_low = clamp(vec2<f32>(low.x, -high.y) * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let uv_high = clamp(vec2<f32>(high.x, -low.y) * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    // The level at which the bounds cover at most two texels a side, read
    // at its four corners.
    let span = (uv_high - uv_low) * culling.pyramid;
    let level = min(
        u32(max(ceil(log2(max(max(span.x, span.y), 1.0))), 0.0)),
        culling.levels - 1u,
    );
    let size = vec2<i32>(textureDimensions(pyramid, level));
    let last = size - vec2<i32>(1);
    let a = clamp(vec2<i32>(uv_low * vec2<f32>(size)), vec2<i32>(0), last);
    let b = clamp(vec2<i32>(uv_high * vec2<f32>(size)), vec2<i32>(0), last);
    // Depth is reversed (renderer/types.rs `DEPTH_CLEAR`): the farthest is
    // the least, and the sphere is hidden where its nearest depth is less.
    let farthest = min(
        min(
            textureLoad(pyramid, a, i32(level)).r,
            textureLoad(pyramid, vec2<i32>(b.x, a.y), i32(level)).r,
        ),
        min(
            textureLoad(pyramid, vec2<i32>(a.x, b.y), i32(level)).r,
            textureLoad(pyramid, b, i32(level)).r,
        ),
    );
    // The sphere's nearest depth.
    let nearest = projection * vec4<f32>(centre.xy, centre.z + radius, 1.0);
    return nearest.z / nearest.w < farthest;
}

fn with_instances(args: Args, count: u32) -> Args {
    var out = args;
    out.instance_count = count;
    return out;
}

@compute @workgroup_size(64)
fn cull_first(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if index >= culling.count {
        return;
    }
    let kept = culling.last_valid == 0u
        || !hidden(spheres[index], culling.last_view, culling.last_projection);
    first[index] = with_instances(base[index], select(0u, 1u, kept));
}

@compute @workgroup_size(64)
fn cull_second(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if index >= culling.count {
        return;
    }
    let drawn = first[index].instance_count != 0u;
    let shown = !drawn && !hidden(spheres[index], culling.view, culling.projection);
    second[index] = with_instances(base[index], select(0u, 1u, shown));
}
