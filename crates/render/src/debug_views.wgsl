// The editor's debug views (renderer/debug_views.rs): every item drawn
// again as one of its inputs, unlit, as a wireframe, as overdraw or by its
// level of detail. Compiled after shader.wgsl and surface.wgsl, so items
// are posed, swayed and textured as the scene pass does it, and read their
// material with `standard_surface` (a material's own surface shader is
// left out).
//
// The corners are read from the mesh's buffers here ("vertex pulling"),
// not through a vertex layout: drawn without its index buffer, each corner
// knows which corner of its triangle it is, which gives the wireframe its
// edges without line drawing, which isn't on every backend.

// Must match `DebugUniform` in renderer/debug_views.rs: one per batch.
struct Debug {
    // The camera's view, without TAA's jitter.
    view_proj: mat4x4<f32>,
    // x: the view (DEBUG_* below), y: 1 if the indices are 16-bit, z: the
    // batch's level of detail (-1: its mesh has none), w: lux per light
    // unit (the Illuminance view).
    settings: vec4<f32>,
    // xy: the scene's size over the output's, to read ambient occlusion
    // and the lights' screen tiles (both at the scene's size) at an output
    // pixel; zw: the Illuminance view's lux at the ramp's ends, as base-10
    // logarithms.
    scale: vec4<f32>,
    // xyz: the way the camera looks, for the capture's depth (its distance
    // along it); w: unused.
    forward: vec4<f32>,
}

// The mesh's corners as `Vertex` in mesh.rs lays them out (12 floats each),
// and its indices. Bindings 0 and 1 of this group are shader.wgsl's motion
// vectors', so these start at 2.
@group(3) @binding(2) var<storage, read> debug_corners: array<f32>;
@group(3) @binding(3) var<storage, read> debug_indices: array<u32>;
@group(3) @binding(4) var<uniform> debug: Debug;
// The capture's label of each of the frame's instances, by its index in
// the instance buffer (renderer/capture.rs): 0 for none.
@group(3) @binding(5) var<storage, read> capture_labels: array<u32>;

// Must match `DebugView` in renderer/debug_views.rs.
const DEBUG_UNLIT: f32 = 0.0;
const DEBUG_WIREFRAME: f32 = 1.0;
const DEBUG_NORMALS: f32 = 2.0;
const DEBUG_BASE_COLOR: f32 = 3.0;
const DEBUG_METALNESS: f32 = 4.0;
const DEBUG_ROUGHNESS: f32 = 5.0;
const DEBUG_OCCLUSION: f32 = 6.0;
const DEBUG_OVERDRAW: f32 = 7.0;
const DEBUG_LOD: f32 = 8.0;
const DEBUG_ILLUMINANCE: f32 = 11.0;
const DEBUG_SKETCH: f32 = 12.0;

// The Sketch view's clay (white, a touch warm) and glass (pale blue-grey),
// in linear light.
const CLAY: vec3<f32> = vec3<f32>(0.86, 0.85, 0.83);
const SKETCH_GLASS: vec3<f32> = vec3<f32>(0.60, 0.68, 0.74);

// The ramp the Illuminance view colours lux by: render-types'
// `heat_ramp::TURBO` stops, sRGB (a test checks they match).
const HEAT_STOPS: array<vec3<f32>, 11> = array<vec3<f32>, 11>(
    vec3<f32>(0.136, 0.091, 0.107),
    vec3<f32>(0.288, 0.346, 0.867),
    vec3<f32>(0.184, 0.618, 0.960),
    vec3<f32>(0.154, 0.844, 0.765),
    vec3<f32>(0.304, 0.975, 0.512),
    vec3<f32>(0.589, 0.982, 0.313),
    vec3<f32>(0.876, 0.862, 0.196),
    vec3<f32>(1.000, 0.637, 0.136),
    vec3<f32>(0.958, 0.363, 0.091),
    vec3<f32>(0.721, 0.125, 0.031),
    vec3<f32>(0.566, 0.050, 0.000),
);

// Each layer drawn over a pixel adds this much light in the overdraw view.
const OVERDRAW_STEP: vec3<f32> = vec3<f32>(0.12, 0.05, 0.02); // overdraw.rs reads it back

struct DebugOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Flat: the item's own, the same at every corner. Interpolated, the
    // opacity of a solid item could come out a hair under 1 in places,
    // which then weren't treated as solid.
    @location(2) @interpolate(flat) base_color: vec4<f32>,
    @location(3) emissive: vec3<f32>,
    @location(4) surface: vec3<f32>,
    @location(5) uv: vec2<f32>,
    @location(6) tangent: vec4<f32>,
    @location(7) @interpolate(flat) fade: f32,
    // 1 at this corner of the triangle, 0 at the other two.
    @location(8) corner: vec3<f32>,
}

// The `at`th index of the mesh.
fn debug_index(at: u32) -> u32 {
    if debug.settings.y > 0.5 {
        let pair = debug_indices[at / 2u];
        return select(pair & 0xffffu, pair >> 16u, (at & 1u) == 1u);
    }
    return debug_indices[at];
}

@vertex
fn vs_debug(@builtin(vertex_index) at: u32, instance: InstanceIn) -> DebugOut {
    return debug_vertex(at, instance);
}

// The `at`th corner drawn of `instance`, posed and placed.
fn debug_vertex(at: u32, instance: InstanceIn) -> DebugOut {
    let index = debug_index(at);
    let c = index * 12u;
    var vertex: VertexIn;
    vertex.position = vec3<f32>(debug_corners[c], debug_corners[c + 1u], debug_corners[c + 2u]);
    vertex.normal = vec3<f32>(debug_corners[c + 3u], debug_corners[c + 4u],
        debug_corners[c + 5u]);
    vertex.uv = vec2<f32>(debug_corners[c + 6u], debug_corners[c + 7u]);
    vertex.tangent = vec4<f32>(debug_corners[c + 8u], debug_corners[c + 9u],
        debug_corners[c + 10u], debug_corners[c + 11u]);
    vertex.index = index;
    let item = item_vertex(vertex, instance);
    var out: DebugOut;
    out.clip_position = debug.view_proj * vec4<f32>(item.world_position, 1.0);
    out.world_position = item.world_position;
    out.normal = item.normal;
    out.base_color = item.base_color;
    out.emissive = item.emissive;
    out.surface = item.surface;
    out.uv = item.uv;
    out.tangent = item.tangent;
    out.fade = item.fade;
    let which = at % 3u;
    out.corner = vec3<f32>(f32(which == 0u), f32(which == 1u), f32(which == 2u));
    return out;
}

// A value from 0 to 1 shown as grey, so the pixel's byte is the value
// times 255 (the target turns linear light to sRGB).
fn shown(value: vec3<f32>) -> vec3<f32> {
    return srgb(clamp(value, vec3<f32>(0.0), vec3<f32>(1.0)));
}

// The ramp's colour at `t` (0 to 1), in linear light, as
// `HeatRamp::sample_linear` gives it.
fn heat_color(t: f32) -> vec3<f32> {
    let at = clamp(t, 0.0, 1.0) * 10.0;
    let below = min(u32(floor(at)), 9u);
    let srgb_color = mix(HEAT_STOPS[below], HEAT_STOPS[below + 1u], at - f32(below));
    return select(pow((srgb_color + 0.055) / 1.055, vec3<f32>(2.4)), srgb_color / 12.92,
        srgb_color <= vec3<f32>(0.04045));
}

// Lux on the ramp: `debug.scale.z` (a log10) at 0 to `debug.scale.w` at 1.
fn illuminance_color(lux: f32) -> vec3<f32> {
    let span = max(debug.scale.w - debug.scale.z, 1e-3);
    return heat_color((log2(max(lux, 1e-6)) / log2(10.0) - debug.scale.z) / span);
}

// Each level of detail's color: green for the item's own mesh, through
// yellow and orange to red for the simplest.
fn lod_color(level: f32) -> vec3<f32> {
    if level < 0.0 {
        return vec3<f32>(0.5);
    }
    let colors = array<vec3<f32>, 4>(
        vec3<f32>(0.2, 0.8, 0.25),
        vec3<f32>(0.95, 0.85, 0.2),
        vec3<f32>(0.95, 0.5, 0.15),
        vec3<f32>(0.9, 0.2, 0.2),
    );
    return colors[min(u32(level), 3u)];
}

@fragment
fn fs_debug(in: DebugOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Every texture is sampled, and the wireframe's edges measured, before
    // anything branches, as WGSL requires.
    let facing = select(-1.0, 1.0, front);
    var input: SurfaceInput;
    input.uv = in.uv;
    input.world_position = in.world_position;
    input.normal = normalize(in.normal) * facing;
    input.tangent = in.tangent * facing;
    input.time = frame.clock.x;
    input.color = in.base_color.rgb;
    input.opacity = in.base_color.a;
    input.metalness = in.surface.x;
    input.roughness = in.surface.y;
    input.emissive = in.emissive;
    let shaded = standard_surface(input);
    let occlusion_texel = textureSample(occlusion_texture, material_sampler, in.uv);
    // How far the pixel is from its triangle's nearest edge, in pixels.
    let edge_distance = in.corner / max(fwidth(in.corner), vec3<f32>(1e-6));
    let edge = min(edge_distance.x, min(edge_distance.y, edge_distance.z));

    if shaded.opacity < in.surface.z || dithered_out(in.fade, in.clip_position.xy) {
        discard;
    }
    let mode = debug.settings.x;
    // Lit from the camera, so a shape's sides can be told apart.
    let toward = normalize(frame.camera_position.xyz - in.world_position);
    let headlight = 0.35 + 0.65 * max(dot(shaded.normal, toward), 0.0);
    var color: vec3<f32>;
    if mode == DEBUG_UNLIT {
        color = shaded.base_color + shaded.emissive;
    } else if mode == DEBUG_WIREFRAME {
        let line = 1.0 - clamp(edge - 0.5, 0.0, 1.0);
        color = mix(vec3<f32>(0.03) * headlight, vec3<f32>(0.85, 0.9, 1.0), line);
    } else if mode == DEBUG_NORMALS {
        color = shown(shaded.normal * 0.5 + 0.5);
    } else if mode == DEBUG_BASE_COLOR {
        color = shaded.base_color;
    } else if mode == DEBUG_METALNESS {
        color = shown(vec3<f32>(shaded.metalness));
    } else if mode == DEBUG_ROUGHNESS {
        color = shown(vec3<f32>(shaded.roughness));
    } else if mode == DEBUG_OCCLUSION {
        // The map's, and for solid items the screen-space ambient occlusion's.
        let solid = in.base_color.a >= 1.0;
        let mapped = mix(1.0, map_value(occlusion_texel, maps.occlusion, maps.invert.z),
            maps.settings.z);
        let screen = select(1.0, screen_occlusion(in.clip_position.xy * debug.scale.xy), solid);
        color = shown(vec3<f32>(mapped * screen));
    } else if mode == DEBUG_OVERDRAW {
        color = OVERDRAW_STEP;
    } else if mode == DEBUG_SKETCH {
        color = sketch_clay(in, input.normal, in.base_color.a >= 1.0);
    } else if mode == DEBUG_ILLUMINANCE {
        // On the surface's own normal (normal maps included), by the
        // eye's weights for brightness.
        let pixel = in.clip_position.xy * debug.scale.xy;
        let light = surface_irradiance(in.world_position, input.normal, shaded.normal, pixel,
            in.base_color.a >= 1.0);
        let lux = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722)) * debug.settings.w;
        color = illuminance_color(lux);
    } else {
        color = lod_color(debug.settings.z) * headlight;
    }
    return vec4<f32>(color, 1.0);
}

// The Sketch view's clay at a surface facing `normal` (its own face's,
// without normal maps, so the shapes stay smooth): lit softly from over
// the camera's left shoulder, a little brighter facing up, and darker in
// corners by the frame's ambient occlusion (solid surfaces only). See-
// through surfaces are pale glass.
fn sketch_clay(in: DebugOut, normal: vec3<f32>, solid: bool) -> vec3<f32> {
    let forward = normalize(debug.forward.xyz);
    let right = normalize(cross(forward, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(1e-5, 0.0, 0.0));
    let key = normalize(-0.55 * right + vec3<f32>(0.0, 0.8, 0.0) - 0.45 * forward);
    let diffuse = max(dot(normal, key), 0.0);
    let sky = 0.5 + 0.5 * normal.y;
    let light = 0.62 + 0.28 * diffuse + 0.12 * sky;
    // Ambient occlusion as found on screen, whatever the world's strength,
    // made a little stronger: white is wholly open.
    let uv = in.clip_position.xy * debug.scale.xy * frame.ambient_occlusion.zw;
    let open = textureSampleLevel(screen_occlusion_map, screen_occlusion_sampler, uv, 0, 0.0).r;
    let occlusion = select(1.0, pow(clamp(open, 0.0, 1.0), 1.4), solid);
    let albedo = select(SKETCH_GLASS, CLAY, solid);
    return albedo * light * occlusion;
}

// The capture's ground-truth passes (renderer/capture.rs): each pixel's
// depth along the camera's view, the way its surface faces and which item
// it shows, drawn from the same batches as the debug views.
struct CaptureOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(flat) base_color: vec4<f32>,
    @location(3) surface: vec3<f32>,
    @location(4) uv: vec2<f32>,
    @location(5) tangent: vec4<f32>,
    @location(6) @interpolate(flat) fade: f32,
    @location(7) @interpolate(flat) label: u32,
}

struct CaptureTargets {
    // Units from the camera along the way it looks.
    @location(0) depth: f32,
    // The surface's world normal, normal maps included; w is 1 where
    // something was drawn.
    @location(1) normal: vec4<f32>,
    @location(2) label: u32,
}

@vertex
fn vs_capture(@builtin(vertex_index) at: u32, @builtin(instance_index) which: u32,
    instance: InstanceIn) -> CaptureOut {
    let item = debug_vertex(at, instance);
    var out: CaptureOut;
    out.clip_position = item.clip_position;
    out.world_position = item.world_position;
    out.normal = item.normal;
    out.base_color = item.base_color;
    out.surface = item.surface;
    out.uv = item.uv;
    out.tangent = item.tangent;
    out.fade = item.fade;
    out.label = capture_labels[which];
    return out;
}

@fragment
fn fs_capture(in: CaptureOut, @builtin(front_facing) front: bool) -> CaptureTargets {
    let facing = select(-1.0, 1.0, front);
    var input: SurfaceInput;
    input.uv = in.uv;
    input.world_position = in.world_position;
    input.normal = normalize(in.normal) * facing;
    input.tangent = in.tangent * facing;
    input.time = frame.clock.x;
    input.color = in.base_color.rgb;
    input.opacity = in.base_color.a;
    input.metalness = in.surface.x;
    input.roughness = in.surface.y;
    input.emissive = vec3<f32>(0.0);
    let shaded = standard_surface(input);
    // Cut-out holes (leaves) and faded copies leave what's behind, as the
    // picture does.
    if shaded.opacity < in.surface.z || dithered_out(in.fade, in.clip_position.xy) {
        discard;
    }
    var out: CaptureTargets;
    out.depth = dot(in.world_position - frame.camera_position.xyz, debug.forward.xyz);
    // The Sketch view finds creases in this: its faces' own way, without
    // the bumps of normal maps.
    let sketch = debug.settings.x == DEBUG_SKETCH;
    let normal = select(shaded.normal, input.normal, sketch);
    // And it draws no lines among cut-out leaves: they're marked 0.5.
    let drawn = select(1.0, 0.5, sketch && in.surface.z > 0.0);
    out.normal = vec4<f32>(normal, drawn);
    out.label = in.label;
    return out;
}
