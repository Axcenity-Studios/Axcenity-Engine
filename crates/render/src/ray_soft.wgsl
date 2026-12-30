// Rays traced in software (RL3, renderer/ray_soft.rs,
// docs/rendering/ray-tracing.md): the ray traced scene as bounding volume
// hierarchies (BVHs) in one storage buffer, walked by a compute shader, for
// GPUs without hardware ray queries. The shader including it binds the
// buffer as `soft_scene`.
//
// `soft_scene`, all vec4s (u32s as their bits):
// - [0]: x the top BVH's root, y how many items, z 1 to walk each node's
//   children in their stored order rather than the nearer first (to measure
//   it: `AXCENITY_SOFT_RAYS_STORED_ORDER`).
// - A node: two vec4s, (its box's least corner, a) then (its greatest
//   corner, count). With count 0 its two children are at a and a + 2;
//   otherwise it's a leaf of `count` things from a: triangles (three vec4s
//   each: the first corner, then the edges to the second and third) in a
//   mesh's BVH, items (four vec4s each) in the top one.
// - An item: three rows of its world-to-mesh matrix (xyz times a point, w
//   added), then x its mesh's root, y its mask (`MASK_*` in
//   renderer/ray_tracing.rs), z its slot, w how many of 256 rays meeting
//   one of its triangles pass it (0 solid, 128 a cut-out, a plant's rough
//   stand-in its own).
//
// A cut-out's holes aren't known here: a ray passes one of its triangles
// half the time, by a hash of the ray, so many rays see it half there. A
// plant's stand-in, a box over its crown, passes as much as its leaves let
// through.

// The deepest a BVH walk goes: renderer/ray_soft.rs builds none deeper.
const SOFT_STACK: u32 = 32u;
// Nothing is hit nearer than this along a ray (units), so a ray started
// on a surface doesn't find it.
const SOFT_NEAREST: f32 = 0.0001;

// What a ray found: whether it hit, how far along it, the item's slot,
// whether it hit the front (the side the triangle's corners go
// counter-clockwise from, as meshes face outward) and the hit triangle's
// outward world-space normal.
struct SoftHit {
    found: bool,
    t: f32,
    slot: u32,
    front_face: bool,
    normal: vec3<f32>,
}

struct SoftMeshHit {
    t: f32,
    front_face: bool,
    normal: vec3<f32>,
}

fn soft_u32(value: f32) -> u32 {
    return bitcast<u32>(value);
}

// The ray's direction with no part exactly 0, so 1 / it is finite.
fn soft_inverse(direction: vec3<f32>) -> vec3<f32> {
    let tiny = vec3<f32>(1e-12);
    let safe = select(direction, select(-tiny, tiny, direction >= vec3<f32>(0.0)),
        abs(direction) < tiny);
    return 1.0 / safe;
}

// How far along the ray (from `origin`, 1 / direction `inverse`) it enters
// the box from `low` to `high`, or a huge number if it misses it or only
// past `t_max`.
fn soft_box(low: vec3<f32>, high: vec3<f32>, origin: vec3<f32>, inverse: vec3<f32>, t_max: f32) -> f32 {
    let a = (low - origin) * inverse;
    let b = (high - origin) * inverse;
    let near = max(max(min(a.x, b.x), min(a.y, b.y)), min(a.z, b.z));
    let far = min(min(max(a.x, b.x), max(a.y, b.y)), max(a.z, b.z));
    if far >= max(near, 0.0) && near <= t_max {
        return max(near, 0.0);
    }
    return 3.4e38;
}

// A number from `seed` that looks random (PCG's hash).
fn soft_hash(seed: u32) -> u32 {
    let state = seed * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// Where a ray (in a mesh's own space) meets the triangle at `at`: how far
// along it (or a huge number for a miss), whether that's its front, and its
// unnormalized local geometric normal (`cross(e1, e2)`).
fn soft_triangle(at: u32, origin: vec3<f32>, direction: vec3<f32>) -> SoftMeshHit {
    let miss = SoftMeshHit(3.4e38, false, vec3<f32>(0.0));
    let v0 = soft_scene[at].xyz;
    let e1 = soft_scene[at + 1u].xyz;
    let e2 = soft_scene[at + 2u].xyz;
    let p = cross(direction, e2);
    let det = dot(e1, p);
    if abs(det) < 1e-12 {
        return miss;
    }
    let inv_det = 1.0 / det;
    let s = origin - v0;
    let u = dot(s, p) * inv_det;
    if u < 0.0 || u > 1.0 {
        return miss;
    }
    let q = cross(s, e1);
    let v = dot(direction, q) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return miss;
    }
    let t = dot(e2, q) * inv_det;
    if t <= SOFT_NEAREST {
        return miss;
    }
    // Counter-clockwise seen from the ray's start: its front.
    return SoftMeshHit(t, det > 0.0, cross(e1, e2));
}

// Puts the children of a node (at `first` and `first + 2`) that the ray
// enters before `reach` on the walk's stack above `depth`, the nearer last
// so it's walked first: its hits shorten the ray before the farther one
// is looked at, and a farther child entered past a nearer hit is passed
// over without reading it again. In their stored order, a ray could walk
// boxes all along its length, past the hit in front of it, before finding
// that hit. Returns the new depth. With no room for both on
// the stack, neither goes on (no BVH is built that deep).
fn soft_push_children(
    stack: ptr<function, array<u32, SOFT_STACK>>,
    entered: ptr<function, array<f32, SOFT_STACK>>,
    depth: u32,
    first: u32,
    origin: vec3<f32>,
    inverse: vec3<f32>,
    reach: f32,
    stored: bool,
) -> u32 {
    if depth + 2u > SOFT_STACK {
        return depth;
    }
    if stored {
        // As before 2026-12-29: both, the second walked first, each box
        // looked at once it's taken off (-1).
        (*stack)[depth] = first;
        (*entered)[depth] = -1.0;
        (*stack)[depth + 1u] = first + 2u;
        (*entered)[depth + 1u] = -1.0;
        return depth + 2u;
    }
    let a = soft_box(soft_scene[first].xyz, soft_scene[first + 1u].xyz, origin, inverse, reach);
    let b = soft_box(soft_scene[first + 2u].xyz, soft_scene[first + 3u].xyz, origin, inverse, reach);
    let a_first = a <= b;
    var top = depth;
    let far = max(a, b);
    if far <= reach {
        (*stack)[top] = select(first, first + 2u, a_first);
        (*entered)[top] = far;
        top += 1u;
    }
    let near = min(a, b);
    if near <= reach {
        (*stack)[top] = select(first + 2u, first, a_first);
        (*entered)[top] = near;
        top += 1u;
    }
    return top;
}

// The nearest hit (or, with `any_hit`, the first found) of a ray in a
// mesh's own space with the mesh whose BVH's root is `root`, nearer than
// `t_max`. Its triangles are passed by `passes` of 256 rays, by `seed`.
fn soft_mesh(root: u32, origin: vec3<f32>, direction: vec3<f32>, t_max: f32, any_hit: bool, passes: u32, seed: u32, stored: bool) -> SoftMeshHit {
    var best = SoftMeshHit(3.4e38, false, vec3<f32>(0.0));
    var reach = t_max;
    let inverse = soft_inverse(direction);
    var stack: array<u32, SOFT_STACK>;
    var entered: array<f32, SOFT_STACK>;
    stack[0] = root;
    entered[0] = soft_box(soft_scene[root].xyz, soft_scene[root + 1u].xyz, origin, inverse, reach);
    var depth = 1u;
    while depth > 0u {
        depth -= 1u;
        // Entered past the nearest hit found since it was put here.
        if entered[depth] > reach {
            continue;
        }
        let node = stack[depth];
        let low = soft_scene[node];
        let high = soft_scene[node + 1u];
        if entered[depth] < 0.0 && soft_box(low.xyz, high.xyz, origin, inverse, reach) > reach {
            continue;
        }
        let first = soft_u32(low.w);
        let count = soft_u32(high.w);
        if count == 0u {
            depth = soft_push_children(&stack, &entered, depth, first, origin, inverse, reach, stored);
            continue;
        }
        for (var k = 0u; k < count; k++) {
            let at = first + 3u * k;
            let hit = soft_triangle(at, origin, direction);
            if hit.t >= reach {
                continue;
            }
            if passes > 0u && (soft_hash(seed ^ (at * 2654435761u)) & 255u) < passes {
                continue;
            }
            best = hit;
            reach = hit.t;
            if any_hit {
                return best;
            }
        }
    }
    return best;
}

// The nearest hit of a ray from `origin` along `direction` nearer than
// `t_max` with the items whose mask shares a bit with `mask`; with
// `any_hit`, the first hit found (for shadow rays).
fn soft_trace(origin: vec3<f32>, direction: vec3<f32>, t_max: f32, mask: u32, any_hit: bool) -> SoftHit {
    var found = SoftHit(false, t_max, 0u, false, vec3<f32>(0.0));
    let header = soft_scene[0];
    if soft_u32(header.y) == 0u {
        return found;
    }
    let inverse = soft_inverse(direction);
    let seed = soft_hash(bitcast<u32>(origin.x) ^ soft_hash(bitcast<u32>(origin.y)
        ^ soft_hash(bitcast<u32>(direction.x) ^ soft_hash(bitcast<u32>(direction.z)))));
    var stack: array<u32, SOFT_STACK>;
    var entered: array<f32, SOFT_STACK>;
    let root = soft_u32(header.x);
    let stored = soft_u32(header.z) == 1u;
    stack[0] = root;
    entered[0] = soft_box(soft_scene[root].xyz, soft_scene[root + 1u].xyz, origin, inverse, found.t);
    var depth = 1u;
    while depth > 0u {
        depth -= 1u;
        if entered[depth] > found.t {
            continue;
        }
        let node = stack[depth];
        let low = soft_scene[node];
        let high = soft_scene[node + 1u];
        if entered[depth] < 0.0 && soft_box(low.xyz, high.xyz, origin, inverse, found.t) > found.t {
            continue;
        }
        let first = soft_u32(low.w);
        let count = soft_u32(high.w);
        if count == 0u {
            depth = soft_push_children(&stack, &entered, depth, first, origin, inverse, found.t, stored);
            continue;
        }
        for (var k = 0u; k < count; k++) {
            let at = first + 4u * k;
            let item = bitcast<vec4<u32>>(soft_scene[at + 3u]);
            if (item.y & mask) == 0u {
                continue;
            }
            let r0 = soft_scene[at];
            let r1 = soft_scene[at + 1u];
            let r2 = soft_scene[at + 2u];
            // Into the mesh's own space. The direction isn't made one long
            // again, so distances along it stay the world's.
            let o = vec3<f32>(dot(r0.xyz, origin) + r0.w, dot(r1.xyz, origin) + r1.w,
                dot(r2.xyz, origin) + r2.w);
            let d = vec3<f32>(dot(r0.xyz, direction), dot(r1.xyz, direction), dot(r2.xyz, direction));
            let hit = soft_mesh(item.x, o, d, found.t, any_hit, item.w, seed ^ item.z, stored);
            if hit.t < found.t {
                // Transform local normal to world space by the inverse-transpose
                // (transpose of the world-to-mesh 3x3 rows r0, r1, r2).
                let wn = r0.xyz * hit.normal.x + r1.xyz * hit.normal.y + r2.xyz * hit.normal.z;
                let len = length(wn);
                let world_n = select(-direction, wn / len, len > 1e-12);
                found = SoftHit(true, hit.t, item.z, hit.front_face, world_n);
                if any_hit {
                    return found;
                }
            }
        }
    }
    return found;
}
