// Projected decals (renderer/decals.rs): each is a box that lays its picture
// onto the solid surfaces inside it. Compiled after `lighting.wgsl`, whose
// frame bindings (group 0) it reads, `prepass_depth` among them.
//
// The box's back faces are drawn, with no depth test, so it covers its
// pixels even with the camera inside it. Each pixel finds the solid surface
// the prepass drew there, keeps it only if it's inside the box, and paints
// the picture over it, lit like any surface. Since the surface's own depth
// is used, the decal follows any shape with no gaps and never fights it.
// Its maps (normal, roughness, height), laid like the picture, give it a
// surface of its own: grooves, shine, hollows and depth.

// The prepass's view-space normals; w is 1, or 0.5 for a character's pixel
// (`fs_prepass` in shader.wgsl), and 0 where nothing solid was drawn.
@group(1) @binding(0) var decal_normals: texture_2d<f32>;
@group(2) @binding(0) var decal_texture: texture_2d<f32>;
@group(2) @binding(1) var decal_sampler: sampler;
// OpenGL normal map (green up the picture), roughness in red, height in red
// (light high). White where a decal has none (`DecalIn::surface.w` says
// which it has).
@group(2) @binding(2) var decal_normal_map: texture_2d<f32>;
@group(2) @binding(3) var decal_roughness_map: texture_2d<f32>;
@group(2) @binding(4) var decal_height_map: texture_2d<f32>;

// `DecalIn::surface.w`'s bits.
const MAP_NORMAL: u32 = 1u;
const MAP_ROUGHNESS: u32 = 2u;
const MAP_HEIGHT: u32 = 4u;
// How much ambient light the height map's lowest point loses: a crack's
// floor or the gaps between stones, shaded as hollows.
const HOLLOW_OCCLUSION: f32 = 0.55;
// Parallax steps through a sunk height map: few looking straight in, more
// at a low angle (where the shift is long and few steps slice a hole's
// wall into streaks). And from how far (units) it's drawn flat: depth
// that small isn't seen farther off.
const PARALLAX_STEPS: i32 = 12;
const PARALLAX_STEPS_LOW: i32 = 32;
const PARALLAX_DISTANCE: f32 = 40.0;
// Units from the eye inside which the steps double, and how many times
// the crossing is halved to find a hole's edge.
const PARALLAX_NEAR: f32 = 6.0;
const PARALLAX_REFINE: i32 = 4;
// The steepest the view is followed in: lower than this (looking along
// the surface) the shift stops growing, so a hole's far wall isn't
// stretched into a smear.
const PARALLAX_LOWEST: f32 = 0.2;

// How rough slush is, where a decal shows only on snow: wet, so the lamps
// shine in it softly.
const SLUSH_ROUGHNESS: f32 = 0.35;
// A light picture on snow is packed snow, not slush (a lane's trodden
// middle, a path): dry and dull, from the darkest picture brightness
// (linear, its brightest channel) that still reads as snow to the one
// that's wholly packed, and its roughness.
const PACKED_SNOW: vec2<f32> = vec2<f32>(0.32, 0.5);
const PACKED_SNOW_ROUGHNESS: f32 = 0.62;
// The most of the picture one pixel may span when picking its mip level.
// Where the surface behind a pixel jumps (an edge), the picture's
// coordinates jump too, and would otherwise blur that pixel to its average.
const MAX_GRADIENT: f32 = 0.25;

// One decal. Must match `DecalRaw` in renderer/decals.rs.
struct DecalIn {
    @location(0) model_0: vec4<f32>,
    @location(1) model_1: vec4<f32>,
    @location(2) model_2: vec4<f32>,
    @location(3) model_3: vec4<f32>,
    @location(4) inverse_0: vec4<f32>,
    @location(5) inverse_1: vec4<f32>,
    @location(6) inverse_2: vec4<f32>,
    @location(7) inverse_3: vec4<f32>,
    // Linear color, then opacity.
    @location(8) color: vec4<f32>,
    // x, y: the cosines of the turn away from the picture's facing at which
    // it's gone and at which it starts fading; z: 1 to leave characters
    // bare; w: 1 to show only where snow lies.
    @location(9) params: vec4<f32>,
    // x: roughness without a map; y: how far the normal map tips; z: how
    // deep the height map sinks, in the box's depth; w: which maps it has
    // (`MAP_*` bits).
    @location(10) surface: vec4<f32>,
}

struct DecalOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) @interpolate(flat) inverse_0: vec4<f32>,
    @location(1) @interpolate(flat) inverse_1: vec4<f32>,
    @location(2) @interpolate(flat) inverse_2: vec4<f32>,
    @location(3) @interpolate(flat) inverse_3: vec4<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
    @location(5) @interpolate(flat) params: vec4<f32>,
    // The way the picture faces (the box's -Z side), in world space.
    @location(6) @interpolate(flat) facing: vec3<f32>,
    @location(7) @interpolate(flat) surface: vec4<f32>,
    // The picture's right (+u) and up (-v) in world space: the box's -X
    // and +Y.
    @location(8) @interpolate(flat) right: vec3<f32>,
    @location(9) @interpolate(flat) up: vec3<f32>,
}

// The unit box's corners (bit 0: x, bit 1: y, bit 2: z), and its faces as
// triangles counter-clockwise seen from outside.
var<private> BOX_TRIANGLES: array<u32, 36> = array<u32, 36>(
    0u, 4u, 6u, 0u, 6u, 2u, // -X
    5u, 1u, 3u, 5u, 3u, 7u, // +X
    0u, 1u, 5u, 0u, 5u, 4u, // -Y
    3u, 2u, 6u, 3u, 6u, 7u, // +Y
    1u, 0u, 2u, 1u, 2u, 3u, // -Z
    4u, 5u, 7u, 4u, 7u, 6u, // +Z
);

@vertex
fn vs_decal(@builtin(vertex_index) index: u32, decal: DecalIn) -> DecalOut {
    let corner = BOX_TRIANGLES[index];
    let local = vec3<f32>(
        f32(corner & 1u),
        f32((corner >> 1u) & 1u),
        f32((corner >> 2u) & 1u),
    ) - vec3<f32>(0.5);
    let model = mat4x4<f32>(decal.model_0, decal.model_1, decal.model_2, decal.model_3);
    var out: DecalOut;
    out.clip_position = frame.view_proj * model * vec4<f32>(local, 1.0);
    out.inverse_0 = decal.inverse_0;
    out.inverse_1 = decal.inverse_1;
    out.inverse_2 = decal.inverse_2;
    out.inverse_3 = decal.inverse_3;
    out.color = decal.color;
    out.params = decal.params;
    out.facing = -normalize(decal.model_2.xyz);
    out.surface = decal.surface;
    out.right = -normalize(decal.model_0.xyz);
    out.up = normalize(decal.model_1.xyz);
    return out;
}

fn has_map(surface: vec4<f32>, bit: u32) -> bool {
    return (u32(surface.w + 0.5) & bit) != 0u;
}

// Where in the picture the eye meets its sunk height map, marching from
// `uv` along the view seen in the box (`ray`, toward the surface): the
// height map's darkest point lies `depth` (in the box's depth) below it.
fn parallax_uv(uv: vec2<f32>, ray: vec3<f32>, depth: f32, ddx: vec2<f32>,
    ddy: vec2<f32>, eye: f32) -> vec2<f32> {
    // The box's +Z goes into the surface; the picture's u runs along -X
    // and v along -Y. Looking straight in, nothing shifts.
    let into = max(ray.z, PARALLAX_LOWEST);
    let shift = vec2<f32>(-ray.x, -ray.y) / into * depth;
    // Twice the steps up close, so a thin crack isn't stepped over into
    // dashes.
    let near = 1.0 + smoothstep(PARALLAX_NEAR * 2.0, PARALLAX_NEAR, eye);
    let steps = i32(near * mix(f32(PARALLAX_STEPS_LOW), f32(PARALLAX_STEPS), saturate(ray.z)));
    let step = 1.0 / f32(steps);
    var at = uv;
    var below = 0.0;
    var last_at = uv;
    var last_gap = 0.0;
    for (var i = 0; i < steps; i = i + 1) {
        let sunk = 1.0 - textureSampleGrad(decal_height_map, decal_sampler, at, ddx, ddy).r;
        let gap = below - sunk;
        if gap >= 0.0 {
            // Between the last step and this one, where the ray crossed:
            // halved a few times to find it, then the rest of the way
            // in a straight line, so a hole's edge isn't stepped.
            var above_at = last_at;
            var above_gap = last_gap;
            var under_at = at;
            var under_gap = gap;
            var depth_above = below - step;
            for (var k = 0; k < PARALLAX_REFINE; k = k + 1) {
                let middle_at = mix(above_at, under_at, 0.5);
                let middle_below = depth_above + step * 0.5;
                let middle_gap = middle_below
                    - (1.0 - textureSampleGrad(decal_height_map, decal_sampler, middle_at, ddx, ddy).r);
                if middle_gap >= 0.0 {
                    under_at = middle_at;
                    under_gap = middle_gap;
                } else {
                    above_at = middle_at;
                    above_gap = middle_gap;
                    depth_above = middle_below;
                }
            }
            let t = above_gap / min(above_gap - under_gap, -1e-4);
            return mix(above_at, under_at, saturate(t));
        }
        last_at = at;
        last_gap = gap;
        below = below + step;
        at = at + shift * step;
    }
    return at;
}

fn limited(gradient: vec2<f32>) -> vec2<f32> {
    let length_squared = dot(gradient, gradient);
    if length_squared > MAX_GRADIENT * MAX_GRADIENT {
        return gradient * (MAX_GRADIENT * inverseSqrt(length_squared));
    }
    return gradient;
}

@fragment
fn fs_decal(in: DecalOut) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.clip_position.xy);
    let depth = textureLoad(prepass_depth, pixel, 0);
    // Where the prepass's surface is, in the world and in the box (whose
    // inside runs from -0.5 to 0.5 each way).
    let size = vec2<f32>(textureDimensions(prepass_depth));
    let ndc = vec2<f32>(in.clip_position.x / size.x * 2.0 - 1.0,
        1.0 - in.clip_position.y / size.y * 2.0);
    let world4 = frame.inv_view_proj * vec4<f32>(ndc, depth, 1.0);
    let world = world4.xyz / world4.w;
    let inverse = mat4x4<f32>(in.inverse_0, in.inverse_1, in.inverse_2, in.inverse_3);
    let local = (inverse * vec4<f32>(world, 1.0)).xyz;
    // The picture's top is +Y, and seen from the front (looking along +Z)
    // its right is -X.
    let uv = vec2<f32>(0.5 - local.x, 0.5 - local.y);
    // Worked out before anything is discarded, while every pixel is here.
    let ddx = limited(dpdx(uv));
    let ddy = limited(dpdy(uv));
    if depth <= 0.0 || any(abs(local) > vec3<f32>(0.5)) {
        discard;
    }
    let stored = textureLoad(decal_normals, pixel, 0);
    if stored.w < 0.25 || (in.params.z > 0.5 && stored.w < 0.75) {
        discard;
    }
    // The prepass's normal is in view space: turn it back to the world's.
    let view = mat3x3<f32>(frame.view[0].xyz, frame.view[1].xyz, frame.view[2].xyz);
    let n = normalize(transpose(view) * stored.xyz);
    let fade = smoothstep(in.params.x, in.params.y, dot(n, in.facing));
    let height_map = has_map(in.surface, MAP_HEIGHT);
    var at = uv;
    if height_map && in.surface.z > 0.0 && in.params.w < 0.5 {
        let eye = distance(frame.camera_position.xyz, world);
        if eye < PARALLAX_DISTANCE {
            let ray = normalize((inverse * vec4<f32>(world - frame.camera_position.xyz, 0.0)).xyz);
            let sunk = parallax_uv(uv, ray, in.surface.z, ddx, ddy, eye);
            // Fades in toward the camera, so there's no line where it starts.
            at = mix(sunk, uv, smoothstep(PARALLAX_DISTANCE * 0.6, PARALLAX_DISTANCE, eye));
        }
    }
    let picture = textureSampleGrad(decal_texture, decal_sampler, at, ddx, ddy);
    var alpha = picture.a * in.color.a * fade;
    if alpha <= 1.0 / 512.0 {
        discard;
    }
    let base_color = picture.rgb * in.color.rgb;
    // Its own surface: the normal map tips the surface's normal (in the
    // picture's frame, made square to the surface it's laid on), the
    // roughness map sets its shine, and its height map shades its hollows.
    var shading = n;
    let bumped = has_map(in.surface, MAP_NORMAL);
    if bumped {
        let raw = textureSampleGrad(decal_normal_map, decal_sampler, at, ddx, ddy).rg * 2.0 - 1.0;
        let tipped = raw * in.surface.y;
        // Blue from red and green, so a two-channel (BC5) map works too.
        let m = vec3<f32>(tipped, sqrt(saturate(1.0 - dot(raw, raw))));
        let t = normalize(in.right - n * dot(n, in.right));
        let b = normalize(in.up - n * dot(n, in.up) - t * dot(t, in.up));
        shading = normalize(t * m.x + b * m.y + n * m.z);
    }
    var rough = in.surface.x;
    if has_map(in.surface, MAP_ROUGHNESS) {
        rough = clamp(textureSampleGrad(decal_roughness_map, decal_sampler, at, ddx, ddy).r,
            0.02, 1.0);
    }
    var hollow = 1.0;
    var cavity = -1.0;
    if height_map {
        let h = textureSampleGrad(decal_height_map, decal_sampler, at, ddx, ddy).r;
        hollow = mix(1.0 - HOLLOW_OCCLUSION, 1.0, h);
        cavity = 1.0 - h;
    }
    var lit: vec3<f32>;
    if in.params.w > 0.5 {
        // Only on snow (`OnlyOnSnow`): as much of it as snow lies here, as
        // slush pressed into it, on the snow's own shape (its swells, its
        // prints) but wet and smoother, with no snow's white over it.
        // Packed snow where the picture is light, slush where it's dark.
        let packed = smoothstep(PACKED_SNOW.x, PACKED_SNOW.y,
            max(base_color.r, max(base_color.g, base_color.b)));
        let rough = mix(SLUSH_ROUGHNESS, PACKED_SNOW_ROUGHNESS, packed);
        let weather = weathered_lying(world, n, false, false, false, -1.0, n, base_color, 0.0,
            rough);
        alpha *= weather.snow;
        if alpha <= 1.0 / 512.0 {
            discard;
        }
        lit = shade_surface(world, n, weather.normal, in.clip_position.xy, base_color, 0.0,
            rough, screen_occlusion(in.clip_position.xy), vec3<f32>(0.04), true, false);
    } else {
        // Wet as the surface under it is: a film, water gathered in the
        // world's broad low spots and in its own (its height map's cracks
        // and holes, so a pothole fills with rain) and the same puddles,
        // all from the same world-space noise the surface reads, so a
        // decal neither stays dry in a wet road nor shows its own puddles.
        // Until 2026-12-24 it had a film only: a patch stayed matte and
        // drier-looking than the soaked road round it (Paul's PC stills).
        // (Before decals had their own maps, gathered water half-levelled
        // over a flat picture glittered pale; `WET_GATHERED_LEVEL` levels
        // the bumps under it now.) Painted on the surface, so it lies
        // under the snow: where snow lies on it, it gives way to the
        // surface's own snow, shaded by the surface's own maps. Until
        // 2026-12-23 a decal drew snow of its own over itself, lit without
        // the ground's occlusion map, so under falling snow on Paul's
        // Overgrown Street its fallen-leaf decals showed as round, pale
        // blotches on the road's greyer, cracked snow.
        let weather = weathered_lying(world, n, true, false, false, cavity, shading, base_color,
            0.0, rough);
        alpha *= 1.0 - weather.snow;
        if alpha <= 1.0 / 512.0 {
            discard;
        }
        lit = light_weathered(weather, world, n, in.clip_position.xy,
            screen_occlusion(in.clip_position.xy) * hollow, vec3<f32>(0.04), true, bumped);
    }
    let seen = fogged_open(frame.fog, frame.camera_position.xyz, world, lit, haze_open());
    // Premultiplied, so the blend paints it over the surface by `alpha`.
    return vec4<f32>(seen * alpha, alpha);
}
