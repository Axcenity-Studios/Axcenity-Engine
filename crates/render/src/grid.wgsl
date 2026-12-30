// The editor's measuring grid (`DrawList::grid`): thin lines on a flat
// rectangle, hidden by whatever stands in front of it. Lines keep their
// width on screen, and a set of lines fades out before it gets too dense
// to read.

// Must match `GridUniform` in renderer/grid.rs.
struct Grid {
    view_proj: mat4x4<f32>,
    camera: vec4<f32>,
    // The rectangle: smallest X and Z, then largest X and Z.
    bounds: vec4<f32>,
    // x: its height, y: units between lines, z: lines per heavy line,
    // w: how far from the camera it has faded out (0 never).
    params: vec4<f32>,
    // xyz: linear color of the lines, w: how solid they are, 1 the usual.
    color: vec4<f32>,
    // A place the lines take the color of: x, z, how far it reaches, and
    // how much of its color they take right by it (0 for no place at all).
    tint_at: vec4<f32>,
    tint_color: vec4<f32>,
    // Places left without lines (ground drawn by something else, such as
    // a Terrain): smallest X and Z, then largest. One with no area leaves
    // nothing out.
    cuts: array<vec4<f32>, 4>,
}

@group(0) @binding(0) var<uniform> grid: Grid;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) xz: vec2<f32>,
}

// The rectangle as a strip of two triangles.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    let xz = mix(grid.bounds.xy, grid.bounds.zw, corner);
    var out: VertexOut;
    out.position = grid.view_proj * vec4<f32>(xz.x, grid.params.x, xz.y, 1.0);
    out.xz = xz;
    return out;
}

// A terrain chunk's corner and its instance, as the scene's `InstanceIn`
// has it: only the model matrix is read.
struct MeshIn {
    @location(0) position: vec3<f32>,
}
struct ItemIn {
    @location(2) model_0: vec4<f32>,
    @location(3) model_1: vec4<f32>,
    @location(4) model_2: vec4<f32>,
    @location(5) model_3: vec4<f32>,
}

// The lines over a terrain chunk's own triangles, placed as the terrain
// places them (model, then the camera), so they lie exactly on it.
@vertex
fn vs_mesh(vertex: MeshIn, item: ItemIn) -> VertexOut {
    let model = mat4x4<f32>(item.model_0, item.model_1, item.model_2, item.model_3);
    let world_position = model * vec4<f32>(vertex.position, 1.0);
    var out: VertexOut;
    out.position = grid.view_proj * world_position;
    out.xz = world_position.xz;
    return out;
}

// How much of this pixel a line at each whole number of `at` covers, the
// line `width` pixels wide.
fn lines(at: vec2<f32>, change: vec2<f32>, width: f32) -> f32 {
    let distance = abs(fract(at - 0.5) - 0.5) / max(change, vec2<f32>(0.00001));
    return 1.0 - clamp(min(distance.x, distance.y) - width * 0.5 + 0.5, 0.0, 1.0);
}

// How much of this pixel the line through 0 covers, along one coordinate.
fn axis(at: f32, change: f32, width: f32) -> f32 {
    return 1.0 - clamp(abs(at) / max(change, 0.00001) - width * 0.5 + 0.5, 0.0, 1.0);
}

// Fully there while lines are at least about 8 pixels apart, gone by 3.
fn readable(cells_per_pixel: f32) -> f32 {
    return 1.0 - smoothstep(0.12, 0.33, cells_per_pixel);
}

// The lines' color and coverage at `xz`, premultiplied.
fn shade(xz: vec2<f32>, change: vec2<f32>) -> vec4<f32> {
    let spacing = grid.params.y;
    let major = spacing * grid.params.z;
    let dense = max(change.x, change.y);

    let minor_line = lines(xz / spacing, change / spacing, 1.0)
        * readable(dense / spacing) * 0.16;
    let major_line = lines(xz / major, change / major, 1.6)
        * (1.0 - smoothstep(0.2, 0.5, dense / major)) * 0.34;
    var color = grid.color.rgb;
    var alpha = max(minor_line, major_line) * grid.color.w;

    // Near a selected or glowing part the lines take on its color, and
    // stand out a little more.
    let near = (1.0 - smoothstep(0.0, grid.tint_at.z, length(xz - grid.tint_at.xy)))
        * grid.tint_at.w;
    color = mix(color, grid.tint_color.rgb, near);
    alpha = min(alpha * (1.0 + near), 1.0);

    // The world's X axis in red and its Z axis in blue, as the handles are.
    let along_x = axis(xz.y, change.y, 2.2);
    let along_z = axis(xz.x, change.x, 2.2);
    if along_x > 0.0 {
        color = mix(color, vec3<f32>(0.8, 0.07, 0.07), along_x);
        alpha = max(alpha, along_x * 0.5 * grid.color.w);
    }
    if along_z > 0.0 {
        color = mix(color, vec3<f32>(0.04, 0.2, 0.9), along_z);
        alpha = max(alpha, along_z * 0.5 * grid.color.w);
    }

    if grid.params.w > 0.0 {
        let distance = length(xz - grid.camera.xz);
        alpha *= 1.0 - smoothstep(grid.params.w * 0.6, grid.params.w, distance);
    }
    return vec4<f32>(color * alpha, alpha);
}

// Whether `xz` is in one of the places the flat grid leaves out.
fn in_cut(xz: vec2<f32>) -> bool {
    var cut_out = false;
    for (var i = 0u; i < 4u; i++) {
        let cut = grid.cuts[i];
        cut_out = cut_out || (all(xz > cut.xy) && all(xz < cut.zw));
    }
    return cut_out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    var color = shade(in.xz, fwidth(in.xz));
    if in_cut(in.xz) {
        color = vec4<f32>(0.0);
    }
    if color.a <= 0.002 {
        discard;
    }
    return color;
}

// The lines on a terrain chunk: everywhere on it, cut or not.
@fragment
fn fs_mesh(in: VertexOut) -> @location(0) vec4<f32> {
    let color = shade(in.xz, fwidth(in.xz));
    if color.a <= 0.002 {
        discard;
    }
    return color;
}
