// A headset's screen UI on a flat panel standing in the world
// (renderer/eye_panel.rs): the UI's own picture, drawn over each eye's
// finished picture where the panel is, and left out where something
// within reach (a hand) is in front of it.

// Must match `PanelUniform` in renderer/eye_panel.rs.
struct Panel {
    // The eye's world to clip.
    view_proj: mat4x4<f32>,
    // The panel's middle in the world.
    centre: vec4<f32>,
    // Half its width along its right, and half its height along its up.
    right: vec4<f32>,
    up: vec4<f32>,
    // Scene depth pixels to a picture pixel (xy), and the depth nothing
    // further than hides the panel (z).
    depth: vec4<f32>,
    // The pointer's dot: its middle in the panel (xy, 0 to 1 from the
    // top left), its radius as a share of the panel's height (z), and
    // 1 when there is one (w).
    cursor: vec4<f32>,
    // The panel's width over its height (x), how solid it is (y).
    shape: vec4<f32>,
}

@group(0) @binding(0) var<uniform> panel: Panel;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var picture_sampler: sampler;
// The scene's depth, with SAMPLES a pixel. With more than one the type is
// replaced by the multisampled one when the pipeline is made.
@group(0) @binding(3) var scene_depth: texture_depth_2d;

const SAMPLES: i32 = 1;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_panel(@builtin(vertex_index) index: u32) -> Corner {
    // A strip of two triangles: left then right, bottom then top.
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    let across = corner * 2.0 - 1.0;
    let world = panel.centre.xyz + panel.right.xyz * across.x + panel.up.xyz * across.y;
    var out: Corner;
    out.position = panel.view_proj * vec4<f32>(world, 1.0);
    out.uv = vec2<f32>(corner.x, 1.0 - corner.y);
    return out;
}

@fragment
fn fs_panel(in: Corner) -> @location(0) vec4<f32> {
    // The UI's picture holds colors already multiplied by how solid they
    // are, and so does what leaves here.
    var color = textureSample(picture, picture_sampler, in.uv);
    if panel.cursor.w > 0.5 {
        // A white dot with a dark rim, soft at its edges.
        let offset = (in.uv - panel.cursor.xy) * vec2<f32>(panel.shape.x, 1.0);
        let reach = length(offset) / max(panel.cursor.z, 1e-6);
        let soft = max(fwidth(reach), 1e-4);
        let rim = 1.0 - smoothstep(1.0 - soft, 1.0 + soft, reach);
        let dot = 1.0 - smoothstep(0.62 - soft, 0.62 + soft, reach);
        let over = vec4<f32>(vec3<f32>(dot), 1.0) * rim;
        color = over + color * (1.0 - over.a);
    }
    // Seen where nothing within reach is nearer than the panel (depth is
    // reversed, renderer/types.rs `DEPTH_CLEAR`: nearer is greater).
    let pixel = vec2<i32>(in.position.xy * panel.depth.xy);
    var seen = 0.0;
    for (var sample = 0; sample < SAMPLES; sample += 1) {
        let depth = textureLoad(scene_depth, pixel, sample);
        let hidden = depth > in.position.z + 2e-5 && depth > panel.depth.z;
        seen += select(1.0, 0.0, hidden);
    }
    return color * (seen / f32(SAMPLES)) * panel.shape.y;
}
