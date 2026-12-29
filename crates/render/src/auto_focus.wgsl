// Auto focus (a DepthOfFieldEffect's AutoFocus): before depth of field is
// drawn, one thread finds the nearest surface on a small grid round the
// middle of the view in the prepass's depth and eases the focus toward it,
// in diopters (1 over the distance), as a camera's focus ring turns: a
// step from far to near and back takes as long either way. The result
// stays in `auto_focus` from frame to frame, and its distance is copied
// into the uniform's `focus.x` for depth_of_field.wgsl
// (`DepthOfFieldPass::draw`).

// The first four fields of `DepthOfField` in depth_of_field.wgsl, which
// the same buffer holds (`DepthOfFieldUniform` in renderer/lens.rs).
struct DepthOfField {
    inv_projection: mat4x4<f32>,
    focus: vec4<f32>,
    settings: vec4<f32>,
    // z: this frame's share of the way to the new focus (1 snaps to it),
    // w: the nearest it focuses, in units.
    noise: vec4<f32>,
}

// x: the focus distance in units, y: 1 once it's set.
struct AutoFocus {
    focus: vec4<f32>,
}

@group(0) @binding(0) var depth_texture: texture_depth_2d;
@group(0) @binding(1) var<uniform> dof: DepthOfField;
@group(0) @binding(2) var<storage, read_write> auto_focus: AutoFocus;

// The farthest auto focus looks, in units: past it (the sky) is as good as
// far off.
const FARTHEST: f32 = 2000.0;

fn distance_at(pixel: vec2<i32>) -> f32 {
    let depth = textureLoad(depth_texture, pixel, 0);
    if depth <= 0.0 {
        return FARTHEST;
    }
    let view = dof.inv_projection * vec4<f32>(0.0, 0.0, depth, 1.0);
    return clamp(-view.z / view.w, 0.0, FARTHEST);
}

@compute @workgroup_size(1)
fn cs_auto_focus() {
    let size = vec2<i32>(textureDimensions(depth_texture));
    let middle = size / 2;
    // A 5 × 5 grid over the middle 4% of the view's height, so aiming at a
    // thin gap or a wire doesn't jump the focus past it.
    let step = max(size.y / 100, 1);
    var nearest = FARTHEST;
    for (var y = -2; y <= 2; y += 1) {
        for (var x = -2; x <= 2; x += 1) {
            let at = clamp(middle + vec2<i32>(x, y) * step, vec2<i32>(0), size - 1);
            nearest = min(nearest, distance_at(at));
        }
    }
    let goal = max(nearest, dof.noise.w);
    let share = saturate(dof.noise.z);
    if auto_focus.focus.y < 0.5 || share >= 1.0 {
        auto_focus.focus = vec4<f32>(goal, 1.0, 0.0, 0.0);
        return;
    }
    let eased = mix(1.0 / max(auto_focus.focus.x, 0.01), 1.0 / goal, share);
    auto_focus.focus = vec4<f32>(1.0 / max(eased, 1.0 / FARTHEST), 1.0, 0.0, 0.0);
}
