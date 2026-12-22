// Copies the solid scene for water (renderer/water.rs): each pixel's light
// in rgb, and in a how far what it shows is from the camera, in units, so
// water can see through itself (water.wgsl's `scene_copy`): kept as how
// much farther it is than the water's level along the same ray
// (`copy_level_distance`), since a half float holds that finely where the
// water meets the ground. Drawn between
// the solid items and the see-through ones. With MSAA, `scene_depth` is
// multisampled and its first sample is read.

// Must match `CopyView` in renderer/water.rs.
struct CopyView {
    // Clip space back to world space.
    inv_view_proj: mat4x4<f32>,
    // w: the water's level (`WaterMode::level`).
    camera_position: vec4<f32>,
}

// How far the sky is taken to be, in units: about the most a half float
// holds, and far past the camera's far plane.
const SCENE_COPY_SKY: f32 = 65000.0;

@group(0) @binding(0) var<uniform> copy_view: CopyView;
@group(0) @binding(1) var scene_color: texture_2d<f32>;
@group(0) @binding(2) var scene_depth: texture_depth_2d;

@vertex
fn vs_copy(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let xy = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    return vec4<f32>(xy, 0.0, 1.0);
}

@fragment
fn fs_copy(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let color = textureLoad(scene_color, pixel, 0);
    let depth = textureLoad(scene_depth, pixel, 0);
    var far = SCENE_COPY_SKY;
    let size = vec2<f32>(textureDimensions(scene_color));
    let uv = position.xy / size;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    if depth < 1.0 {
        let world = copy_view.inv_view_proj * vec4<f32>(ndc, depth, 1.0);
        far = min(length(world.xyz / world.w - copy_view.camera_position.xyz), SCENE_COPY_SKY);
    }
    let level = copy_level_distance(copy_view.inv_view_proj, copy_view.camera_position.xyz,
        copy_view.camera_position.w, uv);
    return vec4<f32>(color.rgb, far - level);
}

// How far from the camera the ray through `uv` (0 to 1 across the screen,
// down) meets the level `level`, or 0 if it never does. water.wgsl works it
// out the same way to read the copy back, so it must stay in step with
// `scene_copy_level` there. A half float's steps are up to a thousandth of
// what it holds: a distance of 160 kept whole is only known to 0.16 units,
// and from high up the shore's feather and foam jumped a step from one
// pixel to the next (until 2026-12-22, Lumen Pier's aerial).
fn copy_level_distance(inv_view_proj: mat4x4<f32>, eye: vec3<f32>, level: f32, uv: vec2<f32>)
    -> f32 {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = inv_view_proj * vec4<f32>(ndc, 0.0, 1.0);
    let direction = normalize(near.xyz / near.w - eye);
    if abs(direction.y) < 1e-5 {
        return 0.0;
    }
    let t = (level - eye.y) / direction.y;
    return select(0.0, min(t, SCENE_COPY_SKY), t > 0.0);
}
