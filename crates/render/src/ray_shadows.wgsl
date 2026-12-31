// Ray traced sun shadows (renderer/ray_shadows.rs, docs/rendering/ray-tracing.md):
// from each solid pixel of the prepass, rays toward the sun through the ray
// traced scene. Hard shadows trace one ray and write the mask straight
// away; soft ones trace a few rays spread over the sun's disc, then smooth
// the result across and down, by how wide each pixel's soft edge is.
//
// The mask the scene reads (lighting.wgsl's `ray_shadow_mask`) holds a u32
// per pixel: the surface's distance from the camera in the top 24 bits (an
// f32 with its lowest mantissa bits cleared) and how much sunlight reaches
// it in the low 8 (0 to 255). A distance of 0 means "no ray traced shadow
// here": the scene uses the shadow maps.
enable wgpu_ray_query;

// Must match `RayShadowUniform` in renderer/ray_shadows.rs.
struct RayShadows {
    // The prepass's camera (with TAA's jitter), clip to world space.
    inv_view_proj: mat4x4<f32>,
    // The camera's view to world space, for the prepass's normals.
    view_to_world: mat4x4<f32>,
    // xyz: the camera, w: how far ray traced shadows reach in units.
    camera: vec4<f32>,
    // xyz: toward the sun, w: how wide the sun looks (a shadow's soft edge
    // per unit between caster and receiver; 0 for hard shadows).
    sun: vec4<f32>,
    // x: rays per pixel, y: a number that changes each frame (0 without
    // TAA, so a still picture keeps still), z: the size of a pixel per
    // unit away from the camera, w: how far the volumetric fog's grid
    // reaches while its air is traced (`cs_air`), 0 while not.
    settings: vec4<f32>,
    // xy: the scene's width and height in pixels, z: 1 while traced at half
    // resolution (one pixel of each 2 × 2, then `cs_fill`), w: which pixel
    // of each 2 × 2 that is this frame (0 to 3; `traced_in_block`).
    size: vec4<u32>,
    // Lamps' ray traced shadows: x: 1 to trace them, y: the size of a light
    // tile in pixels, z: how many tiles across, w: how many tiles in all.
    lamps: vec4<u32>,
    // x: how wide a lamp's bulb is taken to be, in units (0 for hard
    // shadows), y: rays per lamp for soft shadows, z: the volumetric fog's
    // turn (`air_shift`; `Fog.dust_count.z`), w: the share of a deciduous
    // tree's leaves fallen (`casts_on_this_ray`).
    lamp: vec4<f32>,
    // The fog's air (`cs_air`): x: 1 to leave out rays behind the surfaces
    // the camera sees, y: how far away a cell must start to trace one of
    // its points a frame, in turn (0: none do; `AirRays`).
    air: vec4<f32>,
}

@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var depth_texture: texture_depth_2d;
@group(0) @binding(2) var normal_texture: texture_2d<f32>;
@group(0) @binding(3) var<uniform> rays: RayShadows;
// What the pass reads (the blurs) and writes, a u32 per pixel each.
@group(0) @binding(4) var<storage, read> source: array<u32>;
@group(0) @binding(5) var<storage, read_write> destination: array<u32>;

// Cut-outs' holes (renderer/ray_cut_outs.rs). Must match `CutOutRaw`.
struct CutOut {
    // x: its mesh's first triangle in `cut_out_uvs`, y: its alpha's layer
    // plus 1 (0: no holes), z: the alpha cutoff's bits, w: the bits of the
    // share of its shadow it leaves out (`casts_on_this_ray`).
    mesh: vec4<u32>,
    // The columns of the material's texture coordinate matrix.
    uv_matrix: vec4<f32>,
    // xy: the material's texture coordinate offset.
    uv_offset: vec4<f32>,
}
// One a TLAS slot, by the instance's custom data.
@group(0) @binding(6) var<storage, read> cut_outs: array<CutOut>;
// Three a triangle, from each cut-out mesh's first.
@group(0) @binding(7) var<storage, read> cut_out_uvs: array<vec2<f32>>;
@group(0) @binding(8) var cut_out_alpha: texture_2d_array<f32>;
@group(0) @binding(9) var cut_out_sampler: sampler;

// A point, spot or rect light. Must match `Light` in lighting.wgsl and
// `LightRaw` in renderer/types.rs.
struct Light {
    position_range: vec4<f32>,
    radiance_cone: vec4<f32>,
    direction_inner: vec4<f32>,
    // z: 0 for a lamp that casts no shadows, otherwise 1 plus how far from
    // the light its shadows start (so the lamp's own part doesn't shade).
    shadow: vec4<f32>,
    rect: vec4<f32>,
    // Its room (lighting.wgsl's `Light`), unused here.
    room: vec4<f32>,
}
// The most lights one cluster lists, how many slices of distance each tile
// has and how far the first reaches. Must match `LIGHTS_PER_TILE`,
// `LIGHT_SLICES` and `LIGHT_SLICE_NEAR` in lighting.wgsl.
const LIGHTS_PER_TILE: u32 = 64u;
const LIGHT_SLICES: u32 = 24u;
const LIGHT_SLICE_NEAR: f32 = 2.0;
// The most lamps a pixel traces shadows for: 4 bits each in a u32. Must
// match `TRACED_LAMPS` in lighting.wgsl.
const TRACED_LAMPS: u32 = 8u;
@group(0) @binding(10) var<storage, read> lights: array<Light>;
@group(0) @binding(11) var<storage, read> tile_lights: array<u32>;
// Each pixel's lamps' shadows: 4 bits a lamp (0 in shadow, 15 lit), in the
// order its cluster (`lamps_cluster`) lists the lamps that cast shadows.
@group(0) @binding(12) var<storage, read_write> lamp_mask: array<u32>;
// The volumetric fog's air (LE3): how much sunlight reaches each cell of
// its grid, 0 to 65535, or AIR_UNTRACED past the reach, where the fog
// looks up the shadow maps' cascades (volumetric_fog.wgsl's
// `cell_sun_visibility`).
@group(0) @binding(13) var<storage, read_write> air_mask: array<u32>;

// Instance masks of what casts shadows (renderer/ray_tracing.rs): solid
// items, and cut-outs.
const MASK_SOLID: u32 = 1u;
const MASK_CUT_OUT: u32 = 2u;
// A cut-out nearer than this to the surface isn't counted
// (`cut_out_near`): from a cut-out's own pixel always this much, so its
// own card (whose normals may be bent toward the plant's outside) and the
// cards crossing it at its foot don't speckle it; from a solid surface a
// little up close, so a fern or a grass clump shades the ground at its
// foot, growing with the distance from the camera to this, where depth is
// coarser and a card past the bent budget (renderer/ray_sway.rs) is traced
// at rest while it's drawn swaying.
const CUT_OUT_NEAR_CLOSE: f32 = 0.03;
const CUT_OUT_NEAR_PER_STUD: f32 = 0.005;
const CUT_OUT_NEAR: f32 = 0.35;
// The prepass normal's w on a cut-out's pixel (shader.wgsl's
// `PREPASS_CUT_OUT`).
const PREPASS_CUT_OUT: f32 = 0.875;
// The pixel being traced's `cut_out_near`, set by `cs_trace` and `cs_air`.
var<private> cut_out_near_here: f32 = CUT_OUT_NEAR;
// The ray being traced's place in the pattern a thinning shadow is left
// out by (`casts_on_this_ray`), set by `cs_trace`: 1 casts every shadow.
var<private> shadow_share_here: f32 = 1.0;

// The widest a soft edge is smoothed, in pixels each way.
const MAX_BLUR: i32 = 12;
// The narrowest, so the few rays a pixel traces always even out with
// their neighbours': under grass, every thin blade's shadow is all soft
// edge, however near it is.
const MIN_BLUR: f32 = 2.0;
// Marks a pixel the soft passes have nothing for (sky, or past the reach).
const NOTHING: f32 = -1.0;

// The same noise as `pixel_noise` in lighting.wgsl.
fn pixel_noise(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

fn index_of(pixel: vec2<i32>) -> u32 {
    return u32(pixel.y) * rays.size.x + u32(pixel.x);
}

// At half resolution, the pixel of 2 × 2 block `block` traced this frame:
// each of the four in turn under TAA (one diagonal, then the other), kept
// on the scene.
fn traced_in_block(block: vec2<i32>) -> vec2<i32> {
    let turn = rays.size.w % 4u;
    let offset = array<vec2<i32>, 4>(vec2<i32>(0, 0), vec2<i32>(1, 1), vec2<i32>(1, 0),
        vec2<i32>(0, 1))[turn];
    return min(block * 2 + offset, vec2<i32>(rays.size.xy) - 1);
}

// The world point the prepass drew at `pixel`, or w = 0 for the sky.
fn world_at(pixel: vec2<i32>) -> vec4<f32> {
    let depth = textureLoad(depth_texture, pixel, 0);
    if depth <= 0.0 {
        return vec4<f32>(0.0);
    }
    let size = vec2<f32>(rays.size.xy);
    let uv = (vec2<f32>(pixel) + 0.5) / size;
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let world = rays.inv_view_proj * clip;
    return vec4<f32>(world.xyz / world.w, 1.0);
}

// The mask's u32 for a surface `distance` from the camera, `visible` lit.
fn pack_mask(distance: f32, visible: f32) -> u32 {
    let shade = u32(round(clamp(visible, 0.0, 1.0) * 255.0));
    return (bitcast<u32>(distance) & 0xFFFFFF00u) | shade;
}

// The soft passes' u32: how much is lit and how far away what blocks it is
// (0 for nothing), as two halves.
fn pack_soft(visible: f32, blocker: f32) -> u32 {
    return pack2x16float(vec2<f32>(visible, blocker));
}

// Whether a ray's candidate hit on a cut-out's triangle lands where its
// texture isn't cut out: its texture coordinates there (the triangle's
// three, by where it was hit, through the material's own scale, turn and
// offset), and the alpha at them against the cutoff.
fn cut_out_covers(hit: RayIntersection, origin: vec3<f32>, direction: vec3<f32>) -> bool {
    // The item hit: its instance's first slot plus the geometry hit (swaying
    // plants bent by the wind share an instance, renderer/ray_tracing.rs).
    let cut = cut_outs[hit.instance_custom_data + hit.geometry_index];
    if cut.mesh.y == 0u {
        // No holes. z 1: a solid item seen apart from where it's drawn (at
        // rest while the wind sways it, or its stand-in), whose own rays
        // start on the drawn surface inside or behind it
        // (`CutOutRaw::passing_own_rays`): a ray passes through it from
        // inside (rays' front faces are clockwise, a mesh's outside
        // counter-clockwise), and nearer than the wind carries it at the
        // height hit (its ground, 1 over its height and its reach in
        // `uv_offset`).
        if cut.mesh.z == 0u {
            return true;
        }
        if hit.front_face {
            return false;
        }
        let up = clamp(((origin + direction * hit.t).y - cut.uv_offset.x) * cut.uv_offset.y, 0.0, 1.0);
        return hit.t > cut.uv_offset.z * up * 1.25;
    }
    let corner = (cut.mesh.x + hit.primitive_index) * 3u;
    let b = hit.barycentrics;
    let uv = cut_out_uvs[corner] * (1.0 - b.x - b.y) + cut_out_uvs[corner + 1u] * b.x
        + cut_out_uvs[corner + 2u] * b.y;
    let placed = mat2x2<f32>(cut.uv_matrix.xy, cut.uv_matrix.zw) * uv + cut.uv_offset.xy;
    let alpha = textureSampleLevel(cut_out_alpha, cut_out_sampler, placed, i32(cut.mesh.y - 1u), 0.0).r;
    return alpha >= bitcast<f32>(cut.mesh.z);
}

// Whether the cut-out a ray's candidate hit is on casts its shadow on this
// ray. Near the end of its shadow's reach (renderer/lod.rs) a plant casts
// a share of its shadow: its slot says how much is left out, and the rays
// of that share of the pixels pass through it, by a pattern that moves on
// each frame under TAA, so the smoothing and TAA make a lighter shadow of
// it where the shadow maps' filter does.
//
// A deciduous tree's leaves (`uv_offset.w` 1, `CutOutRaw::shedding`) leave
// out the share of the season's that has fallen (`rays.lamp.w`) the same
// way: the shadow maps drop whole clusters (shader.wgsl's `fallen_leaf`);
// rays thin the crown's shadow by as much.
fn casts_on_this_ray(hit: RayIntersection) -> bool {
    let cut = cut_outs[hit.instance_custom_data + hit.geometry_index];
    let fallen = select(0.0, rays.lamp.w, cut.uv_offset.w > 0.5);
    return shadow_share_here >= max(bitcast<f32>(cut.mesh.w), fallen);
}

// One ray from `origin` along `direction` (normalized), up to `far`:
// whether a solid item blocks it, or a cut-out further off than
// `cut_out_near_here` where its texture isn't cut out. x: how far along
// the ray what the query found is (0 for nothing), y: 1 if that is a
// cut-out.
//
// One query finds both kinds. A solid item's triangles are committed as
// they come (its BLAS is opaque) and end the query; a cut-out's come as
// candidates (its BLAS isn't) and are confirmed here. Until 2026-11-25
// this was two queries a ray, the solid items' and then the cut-outs',
// so every ray that reached the sun walked the scene twice.
fn first_blocker(origin: vec3<f32>, direction: vec3<f32>, far: f32) -> vec2<f32> {
    if far <= 0.0 {
        return vec2<f32>(0.0);
    }
    var query: ray_query;
    rayQueryInitialize(&query, scene, RayDesc(
        RAY_FLAG_TERMINATE_ON_FIRST_HIT, MASK_SOLID | MASK_CUT_OUT, 0.0, far, origin, direction));
    var cut_out = 0.0;
    while rayQueryProceed(&query) {
        let candidate = rayQueryGetCandidateIntersection(&query);
        if candidate.kind == RAY_QUERY_INTERSECTION_TRIANGLE && candidate.t > cut_out_near_here
            && casts_on_this_ray(candidate) && cut_out_covers(candidate, origin, direction) {
            rayQueryConfirmIntersection(&query);
            cut_out = 1.0;
        }
    }
    let hit = rayQueryGetCommittedIntersection(&query);
    if hit.kind == RAY_QUERY_INTERSECTION_NONE {
        return vec2<f32>(0.0);
    }
    return vec2<f32>(max(hit.t, 1e-3), cut_out);
}

// Whether anything blocks the ray from `origin` along `direction`
// (normalized) within `far`.
fn is_blocked(origin: vec3<f32>, direction: vec3<f32>, far: f32) -> bool {
    return first_blocker(origin, direction, far).x > 0.0;
}

// How near a cut-out to a ray's `origin` may be and still not be counted,
// for rays from a cut-out's pixel (`on_cut_out`) or a solid one
// (CUT_OUT_NEAR_CLOSE).
fn cut_out_near(origin: vec3<f32>, on_cut_out: bool) -> f32 {
    if on_cut_out {
        return CUT_OUT_NEAR;
    }
    let distance = length(origin - rays.camera.xyz);
    return min(CUT_OUT_NEAR_CLOSE + distance * CUT_OUT_NEAR_PER_STUD, CUT_OUT_NEAR);
}

// One ray toward the sun: how far to what blocks it, or 0, for a soft
// shadow's edge (`blur_radius`). Whatever the query met first, a solid item
// or a cut-out: until 2026-12-05 a pixel whose ray a cut-out blocked asked
// again for a solid item's distance (as it was before one query found
// both), which under a canopy was 0.2 to 0.9 ms in Overgrown Street with no
// change that could be seen, since the distance only sets how wide the
// soft edge is and the pixel's rays and the smoothing average it.
fn blocker_distance(origin: vec3<f32>, direction: vec3<f32>) -> f32 {
    return first_blocker(origin, direction, rays.camera.w * 2.0).x;
}

// How much of `light` reaches the surface at `point` (facing `normal`): 1
// lit, 0 in shadow. Rays go to points spread over the bulb (a disc as wide
// as `rays.lamp.x`, or the light's own radius in `rect.w` if that's wider,
// facing the surface) or, for a rect light with soft
// shadows, over its rectangle, and stop short of the light by its shadows'
// start, so the part it sits in doesn't shade it.
fn lamp_lit(light: Light, point: vec3<f32>, normal: vec3<f32>, distance: f32, turn: f32) -> f32 {
    let center = light.position_range.xyz;
    let to_center = center - point;
    let range = light.position_range.w;
    if dot(to_center, to_center) >= range * range {
        return 1.0;
    }
    let rect = light.radiance_cone.w < -2.5;
    let half_width = length(light.rect.xyz);
    let right = light.rect.xyz / max(half_width, 0.0001);
    let up = cross(light.direction_inner.xyz, right);
    if rect && dot(-to_center, light.direction_inner.xyz) <= 0.0 {
        return 0.0;
    }
    let origin = point + normal * (0.02 + distance * 0.002);
    let start = max(light.shadow.z - 1.0, 0.0);
    let soft = rays.lamp.x > 0.0;
    let count = select(1u, max(u32(rays.lamp.y), 1u), soft);
    // Square to the way to the light, for spreading over a round bulb.
    let way = normalize(to_center);
    let side = normalize(cross(way, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0),
        abs(way.y) > 0.99)));
    let other = cross(way, side);
    var lit = 0.0;
    for (var i = 0u; i < count; i++) {
        var aim = center;
        if rect {
            if soft {
                // A stratified point of the rectangle, turned per pixel.
                let k = fract((f32(i) + 0.5) / f32(count) + turn);
                let j = fract(f32(i) * 0.618034 + turn * 1.618034);
                aim += right * (k * 2.0 - 1.0) * half_width + up * (j * 2.0 - 1.0) * light.rect.w;
            } else {
                // Hard: from the nearest point, as the rect light shines.
                let from_center = -to_center;
                aim += right * clamp(dot(from_center, right), -half_width, half_width)
                    + up * clamp(dot(from_center, up), -light.rect.w, light.rect.w);
            }
        } else if soft {
            let k = (f32(i) + 0.5) / f32(count);
            let angle = turn * 6.2831853 + f32(i) * 2.3999632;
            // A bulb with a radius of its own (`SourceRadius`) spreads its
            // rays over that, if it's wider than the setting's.
            let bulb = max(rays.lamp.x * 0.5, light.rect.w);
            let offset = sqrt(k) * bulb * vec2<f32>(cos(angle), sin(angle));
            aim += side * offset.x + other * offset.y;
        }
        let toward = aim - origin;
        let length_to = length(toward);
        if length_to < 1e-4 || dot(toward, normal) <= 0.0 {
            continue;
        }
        let direction = toward / length_to;
        if !is_blocked(origin, direction, length_to - start) {
            lit += 1.0;
        }
    }
    return lit / f32(count);
}

// Which of the `LIGHT_SLICES` a surface `distance` from the camera is in, as
// `light_slice` in lighting.wgsl: from the distance as the mask keeps it
// (`pack_mask`), which is what the shading picks its cluster by, so the two
// list the same lamps in the same slots.
fn lamps_slice(distance: f32) -> u32 {
    let kept = bitcast<f32>(bitcast<u32>(distance) & 0xFFFFFF00u);
    if !(kept > LIGHT_SLICE_NEAR) {
        return 0u;
    }
    return min(u32(floor(2.0 * log2(kept / LIGHT_SLICE_NEAR))) + 1u, LIGHT_SLICES - 1u);
}

// Where the lamps of `pixel`'s cluster at `distance` start in `tile_lights`
// (x), and how many there are (y).
fn lamps_cluster(pixel: vec2<i32>, distance: f32) -> vec2<u32> {
    let tile = vec2<u32>(pixel) / max(rays.lamps.y, 1u);
    let header = tile_lights[lamps_slice(distance) * rays.lamps.w
        + tile.y * rays.lamps.z + tile.x];
    return vec2<u32>(header >> 8u, min(header & 255u, LIGHTS_PER_TILE));
}

// The lamps' shadows at `pixel` (on `point`, facing `normal`), packed 4
// bits a lamp in the order its cluster lists the lamps that cast shadows.
fn traced_lamps(pixel: vec2<i32>, point: vec3<f32>, normal: vec3<f32>, distance: f32) -> u32 {
    let listed = lamps_cluster(pixel, distance);
    let first = listed.x;
    let count = listed.y;
    let turn = fract(pixel_noise(vec2<f32>(pixel)) + rays.settings.y * 0.618034);
    var packed = 0xFFFFFFFFu;
    var slot = 0u;
    for (var i = 0u; i < count && slot < TRACED_LAMPS; i++) {
        let light = lights[tile_lights[first + i]];
        if light.shadow.z <= 0.0 {
            continue;
        }
        let lit = lamp_lit(light, point, normal, distance, turn);
        let shade = u32(round(clamp(lit, 0.0, 1.0) * 15.0));
        packed = (packed & ~(15u << (slot * 4u))) | (shade << (slot * 4u));
        slot += 1u;
    }
    return packed;
}

@compute @workgroup_size(8, 8)
fn cs_trace(@builtin(global_invocation_id) id: vec3<u32>) {
    let half = rays.size.z != 0u;
    // At half resolution a thread is a 2 × 2 block, traced from one pixel.
    let blocks = (rays.size.xy + 1u) / 2u;
    if any(id.xy >= select(rays.size.xy, blocks, half)) {
        return;
    }
    let pixel = select(vec2<i32>(id.xy), traced_in_block(vec2<i32>(id.xy)), half);
    let index = index_of(pixel);
    // Soft shadows, or a half-resolution trace: what `cs_fill` reads is
    // written as the soft passes' rays are, for hard shadows too.
    let soft = rays.sun.w > 0.0 || half;
    let point = world_at(pixel);
    let distance = length(point.xyz - rays.camera.xyz);
    if point.w == 0.0 || distance > rays.camera.w {
        destination[index] = select(0u, pack_soft(NOTHING, 0.0), soft);
        return;
    }
    let view_normal = textureLoad(normal_texture, pixel, 0);
    let normal = normalize((rays.view_to_world * vec4<f32>(view_normal.xyz, 0.0)).xyz);
    cut_out_near_here = cut_out_near(point.xyz, abs(view_normal.w - PREPASS_CUT_OUT) < 0.05);
    // Above 0, so a slot that leaves nothing out casts on every ray.
    shadow_share_here = max(fract(pixel_noise(vec2<f32>(pixel)) + rays.settings.y * 0.569840291
        + 0.5), 1e-4);
    if rays.lamps.x != 0u && index < arrayLength(&lamp_mask) {
        lamp_mask[index] = traced_lamps(pixel, point.xyz, normal, distance);
    }
    let sun = rays.sun.xyz;
    // Facing away from the sun: it shades itself.
    if dot(normal, sun) <= 0.0 {
        destination[index] = select(pack_mask(distance, 0.0), pack_soft(0.0, 0.0), soft);
        return;
    }
    // Off the surface, by more the further away it is as depth gets coarser.
    let origin = point.xyz + normal * (0.02 + distance * 0.002);
    if rays.sun.w <= 0.0 {
        let lit = select(0.0, 1.0, !is_blocked(origin, sun, rays.camera.w * 2.0));
        destination[index] = select(pack_mask(distance, lit), pack_soft(lit, 0.0), soft);
        return;
    }

    // Rays spread over the sun's disc: a spiral of golden-angle steps,
    // turned per pixel (and per frame under TAA) so neighbours sample it
    // differently and the smoothing evens them out.
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(sun.y) > 0.99);
    let right = normalize(cross(sun, up));
    let forward = cross(right, sun);
    let radius = rays.sun.w * 0.5;
    let count = max(u32(rays.settings.x), 1u);
    let turn = (pixel_noise(vec2<f32>(pixel)) + rays.settings.y * 0.618034) * 6.2831853;
    var lit = 0.0;
    var blocker = 0.0;
    var blocked = 0.0;
    for (var i = 0u; i < count; i++) {
        let k = (f32(i) + 0.5) / f32(count);
        let angle = turn + f32(i) * 2.3999632;
        let offset = sqrt(k) * radius * vec2<f32>(cos(angle), sin(angle));
        let direction = normalize(sun + right * offset.x + forward * offset.y);
        let t = blocker_distance(origin, direction);
        // The next ray's place in the thinning shadows' pattern.
        shadow_share_here = max(fract(shadow_share_here + 0.618034), 1e-4);
        if t == 0.0 {
            lit += 1.0;
        } else {
            blocker += t;
            blocked += 1.0;
        }
    }
    destination[index] = pack_soft(lit / f32(count), select(0.0, blocker / max(blocked, 1.0), blocked > 0.0));
}

// How many pixels wide the soft edge of a shadow is, each way, for a
// surface `distance` away whose blocker is `blocker` units off.
fn blur_radius(distance: f32, blocker: f32) -> f32 {
    let edge = blocker * rays.sun.w;
    let pixel = max(distance * rays.settings.z, 1e-5);
    return clamp(0.5 * edge / pixel, MIN_BLUR, f32(MAX_BLUR));
}

// Smooths the soft passes' result along `step` (one pixel across or down),
// leaving out neighbours on other surfaces (a different distance, or
// facing another way), over each pixel's soft edge.
fn smoothed_along(pixel: vec2<i32>, step: vec2<i32>) -> vec2<f32> {
    let here = unpack2x16float(source[index_of(pixel)]);
    if here.x < 0.0 {
        return here;
    }
    let point = world_at(pixel);
    let distance = length(point.xyz - rays.camera.xyz);
    let normal = textureLoad(normal_texture, pixel, 0).xyz;
    let world_normal = normalize((rays.view_to_world * vec4<f32>(normal, 0.0)).xyz);
    let last = vec2<i32>(rays.size.xy) - 1;
    // How far a neighbour may be off this pixel's surface (its plane, so a
    // slope seen side-on, whose pixels lie far apart in depth, still
    // smooths: comparing distances from the camera left it dithered).
    let tolerance = 0.01 * distance + 0.05;
    // The widest soft edge near here: a lit pixel next to a shadow has no
    // blocker of its own but lies in that shadow's edge.
    var blocker = here.y;
    for (var k = -MAX_BLUR; k <= MAX_BLUR; k += 3) {
        let other = unpack2x16float(source[index_of(clamp(pixel + step * k, vec2<i32>(0), last))]);
        blocker = max(blocker, other.y);
    }
    let radius = blur_radius(distance, blocker);
    let reach = i32(ceil(radius));
    var total = 0.0;
    var weights = 0.0;
    for (var k = -reach; k <= reach; k++) {
        let at = clamp(pixel + step * k, vec2<i32>(0), last);
        let other = unpack2x16float(source[index_of(at)]);
        if other.x < 0.0 {
            continue;
        }
        let there = world_at(at);
        let apart = abs(dot(there.xyz - point.xyz, world_normal));
        let facing = dot(textureLoad(normal_texture, at, 0).xyz, normal);
        let x = f32(k) / radius;
        let weight = exp(-2.0 * x * x)
            * max(1.0 - apart / tolerance, 0.0)
            * smoothstep(0.7, 0.95, facing);
        total += other.x * weight;
        weights += weight;
    }
    return vec2<f32>(select(here.x, total / weights, weights > 0.0), blocker);
}

// How far apart, in pixels, the traced pixels `cs_fill` reads from may be
// (a Gaussian's width): about the 2 × 2 blocks next to a pixel's own.
const FILL_SPREAD: f32 = 1.5;

// At half resolution (`rays.size.z`), each pixel the trace left: what the
// traced pixels of the 3 × 3 blocks around it saw, weighted by how near
// they are and kept to the same surface (its plane and facing, as the
// smoothing is), so a shadow's edge stays on the edge of what casts it. A
// pixel with no traced neighbour on its surface (a thin blade, a corner)
// takes the one nearest its plane. The lamps' bits are the most weighted
// neighbour's. Writes the soft passes' rays for soft shadows, or the mask
// for hard ones.
@compute @workgroup_size(8, 8)
fn cs_fill(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= rays.size.xy) {
        return;
    }
    let pixel = vec2<i32>(id.xy);
    let index = index_of(pixel);
    let soft = rays.sun.w > 0.0;
    let block = pixel / 2;
    let lamps = rays.lamps.x != 0u && index < arrayLength(&lamp_mask);
    let point = world_at(pixel);
    let distance = length(point.xyz - rays.camera.xyz);
    if point.w == 0.0 || distance > rays.camera.w {
        destination[index] = select(0u, pack_soft(NOTHING, 0.0), soft);
        return;
    }
    if all(pixel == traced_in_block(block)) {
        let traced = unpack2x16float(source[index]);
        destination[index] = select(pack_mask(distance, traced.x), source[index], soft);
        return;
    }
    let view_normal = textureLoad(normal_texture, pixel, 0).xyz;
    let normal = normalize((rays.view_to_world * vec4<f32>(view_normal, 0.0)).xyz);
    let tolerance = 0.01 * distance + 0.05;
    let slice = lamps_slice(distance);
    let blocks = vec2<i32>((rays.size.xy + 1u) / 2u);
    var total = 0.0;
    var weights = 0.0;
    var blocker = 0.0;
    var best = -1;
    var best_weight = 0.0;
    var nearest = -1;
    var nearest_apart = 1e30;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let other_block = block + vec2<i32>(dx, dy);
            if any(other_block < vec2<i32>(0)) || any(other_block >= blocks) {
                continue;
            }
            let at = traced_in_block(other_block);
            let other_index = index_of(at);
            let traced = unpack2x16float(source[other_index]);
            if traced.x < 0.0 {
                continue;
            }
            let there = world_at(at);
            if there.w == 0.0 {
                continue;
            }
            let apart = abs(dot(there.xyz - point.xyz, normal));
            if apart < nearest_apart {
                nearest_apart = apart;
                nearest = i32(other_index);
            }
            let facing = dot(textureLoad(normal_texture, at, 0).xyz, view_normal);
            let d = vec2<f32>(at - pixel) / FILL_SPREAD;
            let weight = exp(-0.5 * dot(d, d))
                * max(1.0 - apart / tolerance, 0.0)
                * smoothstep(0.7, 0.95, facing);
            if weight <= 0.0 {
                continue;
            }
            total += traced.x * weight;
            weights += weight;
            blocker = max(blocker, traced.y);
            // The lamps' mask comes from one in the same slice where it
            // can, so its slots are this pixel's cluster's lamps.
            let same = lamps_slice(length(there.xyz - rays.camera.xyz)) == slice;
            let rank = weight + select(0.0, 2.0, same);
            if rank > best_weight {
                best_weight = rank;
                best = i32(other_index);
            }
        }
    }
    if weights <= 0.0 {
        if nearest < 0 {
            destination[index] = select(0u, pack_soft(NOTHING, 0.0), soft);
            return;
        }
        let traced = unpack2x16float(source[u32(nearest)]);
        total = traced.x;
        weights = 1.0;
        blocker = traced.y;
        best = nearest;
    }
    let visible = total / weights;
    destination[index] = select(pack_mask(distance, visible), pack_soft(visible, blocker), soft);
    if lamps {
        lamp_mask[index] = lamp_mask[u32(best)];
    }
}

@compute @workgroup_size(8, 8)
fn cs_blur_across(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= rays.size.xy) {
        return;
    }
    let pixel = vec2<i32>(id.xy);
    let smoothed = smoothed_along(pixel, vec2<i32>(1, 0));
    destination[index_of(pixel)] = pack_soft(smoothed.x, smoothed.y);
}

@compute @workgroup_size(8, 8)
fn cs_blur_down(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= rays.size.xy) {
        return;
    }
    let pixel = vec2<i32>(id.xy);
    let smoothed = smoothed_along(pixel, vec2<i32>(0, 1));
    if smoothed.x < 0.0 {
        destination[index_of(pixel)] = 0u;
        return;
    }
    let distance = length(world_at(pixel).xyz - rays.camera.xyz);
    destination[index_of(pixel)] = pack_mask(distance, smoothed.x);
}

// The volumetric fog's grid, as volumetric_fog.wgsl lays it out: must match
// its `GRID` and `NEAR_SLICE` (and renderer/fog.rs's `GRID`).
const AIR_GRID: vec3<u32> = vec3<u32>(160u, 90u, 64u);
const AIR_NEAR_SLICE: f32 = 2.0;
// A cell past the reach: the fog uses the shadow maps there.
const AIR_UNTRACED: u32 = 0xffffffffu;
// How much further than the surface seen at a point of the screen a cell's
// ray may start and still be traced: the depth's own error and a margin.
const AIR_HIDDEN_PAST: f32 = 1.02;
// Rays a cell, toward the sun from points spread through it: the first of
// volumetric_fog.wgsl's `CELL_POINTS` (the Halton (2, 3, 5) sequence),
// shifted each frame by `air_shift`, so a shaft's edge crossing a cell
// counts by how much of it is lit, and the fog's history averages the
// whole cell over the frames.
const AIR_SAMPLES: u32 = 4u;
const AIR_POINTS = array<vec3<f32>, 4>(
    vec3<f32>(0.5, 0.333333, 0.2),
    vec3<f32>(0.25, 0.666667, 0.4),
    vec3<f32>(0.75, 0.111111, 0.6),
    vec3<f32>(0.125, 0.444444, 0.8),
);

// volumetric_fog.wgsl's `radical_inverse`.
fn air_radical_inverse(n: u32, base: u32) -> f32 {
    var i = n;
    var scale = 1.0 / f32(base);
    var value = 0.0;
    while i > 0u {
        value += f32(i % base) * scale;
        i /= base;
        scale /= f32(base);
    }
    return value;
}

// volumetric_fog.wgsl's `cell_shift`: keep them matching.
fn air_shift(id: vec3<u32>, turn: u32) -> vec3<f32> {
    if turn == 0u {
        return vec3<f32>(0.0);
    }
    var h = id * vec3<u32>(1664525u, 1013904223u, 2654435761u) + vec3<u32>(id.z, id.x, id.y);
    h ^= h >> vec3<u32>(16u);
    h *= vec3<u32>(0x7feb352du);
    h ^= h >> vec3<u32>(15u);
    let own = vec3<f32>(h >> vec3<u32>(8u)) / 16777216.0;
    let step = vec3<f32>(
        air_radical_inverse(turn, 2u),
        air_radical_inverse(turn, 3u),
        air_radical_inverse(turn, 5u),
    );
    return fract(own + step);
}

// How far along its ray slice `s` ends (volumetric_fog.wgsl's
// `slice_distance`, for the grid reaching `reach`).
fn air_slice_distance(s: f32, reach: f32) -> f32 {
    return AIR_NEAR_SLICE * (pow(1.0 + reach / AIR_NEAR_SLICE, s / f32(AIR_GRID.z)) - 1.0);
}

// The way from the camera through the screen at `uv` (0 to 1, from the
// top left).
fn air_view_ray(uv: vec2<f32>) -> vec3<f32> {
    let far = rays.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    return normalize(far.xyz / far.w - rays.camera.xyz);
}

// Ray traced sun shafts (LE3): how much sunlight reaches each cell of the
// volumetric fog's grid within the reach, by rays toward the sun through
// the ray traced scene. Glass lets it through (see-through items aren't
// traced, as they cast no shadow), and cut-outs' holes do too, so light
// comes through windows, leaves and grilles as it would on the ground.
@compute @workgroup_size(4, 4, 4)
fn cs_air(@builtin(global_invocation_id) id: vec3<u32>) {
    let fog_reach = rays.settings.w;
    if any(id >= AIR_GRID) || fog_reach <= 0.0 {
        return;
    }
    let index = id.x + AIR_GRID.x * (id.y + AIR_GRID.y * id.z);
    let near = air_slice_distance(f32(id.z), fog_reach);
    if near >= rays.camera.w {
        air_mask[index] = AIR_UNTRACED;
        return;
    }
    let far = air_slice_distance(f32(id.z) + 1.0, fog_reach);
    let sun = rays.sun.xyz;
    let shift = air_shift(id, u32(rays.lamp.z));
    let size = vec2<f32>(rays.size.xy);
    let last = vec2<i32>(rays.size.xy) - 1;
    // Far cells may take turns: one of their points a frame, the next one
    // the frame after, for the fog's history to average (`AirRays`).
    let in_turn = rays.air.y > 0.0 && near >= rays.air.y;
    let first = select(0u, u32(rays.lamp.z) % AIR_SAMPLES, in_turn);
    let count = select(AIR_SAMPLES, 1u, in_turn);
    var lit = 0.0;
    var traced = 0.0;
    for (var n = 0u; n < count; n++) {
        let k = (first + n) % AIR_SAMPLES;
        let point = fract(AIR_POINTS[k] + shift);
        let uv = (vec2<f32>(id.xy) + point.xy) / vec2<f32>(AIR_GRID.xy);
        let along = mix(near, far, point.z);
        // Behind the solid surface the camera sees through this point of
        // the screen: its ray is left out, unless the whole cell is (in a
        // forest or a street, most of the grid's far slices).
        let surface = world_at(clamp(vec2<i32>(uv * size), vec2<i32>(0), last));
        let hidden = rays.air.x > 0.0 && surface.w > 0.0
            && along > distance(surface.xyz, rays.camera.xyz) * AIR_HIDDEN_PAST + 0.5;
        // A cell wholly behind the surfaces still has one ray, from its
        // last point: the pixels between those sampled may see further (a
        // gap in a canopy), and the fog filters it with the cells in front.
        if hidden && (traced > 0.0 || n + 1u < count) {
            continue;
        }
        traced += 1.0;
        let position = rays.camera.xyz + air_view_ray(uv) * along;
        cut_out_near_here = cut_out_near(position, false);
        if !is_blocked(position, sun, rays.camera.w * 2.0) {
            lit += 1.0;
        }
    }
    air_mask[index] = u32(round(lit / traced * 65535.0));
}
