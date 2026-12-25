// Depth of field (a DepthOfFieldEffect): the scene blurred by how far each
// pixel's surface lies outside the in-focus range, judged from the
// prepass's depth. Drawn after the scene pass, before TAA (which averages
// its per-pixel noise) and bloom, into a target that TAA (or without it,
// bloom and the composite pass) reads in the scene's place.
//
// Each pixel averages the pixels under points on a disc as wide as its own
// blur (a spiral, evenly spread). A pixel counts only as much as its own
// blur reaches back to this one, so a sharp surface never smears into the
// blurred one beside it. Color and depth are read from the same whole
// pixel, never blended with a neighbor.
//
// Something blurred nearer than the focus spreads over what's behind it,
// as a lens draws it: a pixel looks out as far as the widest such blur
// near it (`near_spread`), and what's nearer and more blurred than it
// covers it by the share of its disc they reach (`fs_depth_of_field`'s
// near layer), so a fence post close to the camera has a soft edge over
// the sharp field behind, and its own edge lets that field show through.
//
// With auto focus, `focus.x` is the distance `cs_auto_focus`
// (auto_focus.wgsl) settled on, copied in just before this pass.

// Must match `DepthOfFieldUniform` in renderer/lens.rs.
struct DepthOfField {
    inv_projection: mat4x4<f32>,
    // x: focus distance, y: in-focus radius (units), z: near intensity,
    // w: far intensity.
    focus: vec4<f32>,
    // x: the widest blur in pixels, y: samples per pixel, z: the
    // aperture's blade count (0: round), w: their turn in radians.
    settings: vec4<f32>,
    // x: how far the per-pixel turn moves this frame (0 without TAA after).
    // y: a physical lens's blur radius in pixels per |d - s| / d (0: the
    // in-focus range is used instead).
    noise: vec4<f32>,
}

@group(0) @binding(0) var depth_texture: texture_depth_2d;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var<uniform> dof: DepthOfField;

// The angle between one point of the spiral and the next (the golden angle).
const GOLDEN_ANGLE: f32 = 2.39996323;

// How far out the aperture's edge is along `angle`, as a share of the
// circle through its corners: 1 for a round one; for one of `blades`
// straight blades, a regular polygon's edge (cos(pi/n) at the middle of a
// side, 1 at a corner). Gathering from points pushed in by it makes each
// pixel take light from a polygon around it, so a small bright light far
// out of focus is drawn as that polygon (bokeh), as a real lens's iris
// draws it.
fn aperture_edge(angle: f32) -> f32 {
    let blades = dof.settings.z;
    if blades < 3.0 {
        return 1.0;
    }
    let side = 6.28318530718 / blades;
    let half = side * 0.5;
    let within = angle - dof.settings.w;
    let off_middle = within - side * floor(within / side) - half;
    return cos(half) / cos(off_middle);
}

// Interleaved gradient noise: 0 to 1, a different value at each pixel,
// evenly spread over any small patch (Jimenez 2014).
fn pixel_noise(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

// One triangle that covers the whole target.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let xy = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(xy * 2.0 - 1.0, 0.0, 1.0);
}

// How far in front of the camera the prepass's surface at `pixel` is, in
// units, or very far where nothing solid was drawn (the sky).
fn distance_at(pixel: vec2<i32>) -> f32 {
    let depth = textureLoad(depth_texture, pixel, 0);
    if depth <= 0.0 {
        return 1e9;
    }
    let view = dof.inv_projection * vec4<f32>(0.0, 0.0, depth, 1.0);
    return max(-view.z / view.w, 0.0);
}

// How blurred a surface `distance` units away is: the radius of its blur in
// pixels. Nearer than the in-focus range, it grows to the near intensity at
// the camera; farther, to the far intensity at twice the range's far edge.
fn blur_at(distance: f32) -> f32 {
    // A physical lens: the thin lens's circle of confusion, half of it the
    // radius, no wider than the widest blur.
    if dof.noise.y > 0.0 {
        let s = dof.focus.x;
        return min(dof.noise.y * abs(distance - s) / max(distance, 0.001), dof.settings.x);
    }
    let near_edge = dof.focus.x - dof.focus.y;
    let far_edge = dof.focus.x + dof.focus.y;
    var amount = 0.0;
    if distance < near_edge {
        amount = dof.focus.z * saturate((near_edge - distance) / max(near_edge, 0.001));
    } else if distance > far_edge {
        amount = dof.focus.w * saturate((distance - far_edge) / max(far_edge, 1.0));
    }
    return amount * dof.settings.x;
}

// Whether a surface `distance` units away is blurred for being nearer
// than the focus.
fn is_near(distance: f32) -> bool {
    return distance < dof.focus.x && blur_at(distance) > 0.0;
}

// How far over the pixel at `position` (`distance` units away) something
// blurred nearer than it reaches: the widest blur among probes on two rings
// round it whose surface is nearer than the focus and than this one, and
// whose blur reaches back here. 0 when nothing near is blurred.
fn near_spread(position: vec2<f32>, distance: f32, turn: f32) -> f32 {
    // The blur of something at the camera: the most anything near has.
    let widest_blur = blur_at(0.0);
    if widest_blur < 0.5 {
        return 0.0;
    }
    let last = vec2<i32>(textureDimensions(scene)) - 1;
    var widest = 0.0;
    for (var i = 0u; i < 8u; i += 1u) {
        let angle = f32(i) * 0.78539816 + turn;
        let way = vec2<f32>(cos(angle), sin(angle));
        for (var ring = 1u; ring <= 2u; ring += 1u) {
            let along = widest_blur * f32(ring) * 0.5;
            let at = clamp(vec2<i32>(floor(position + way * along)), vec2<i32>(0), last);
            let theirs = distance_at(at);
            if theirs < distance && is_near(theirs) {
                let blur = blur_at(theirs);
                if blur >= along {
                    widest = max(widest, blur);
                }
            }
        }
    }
    return widest;
}

@fragment
fn fs_depth_of_field(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let last = vec2<i32>(textureDimensions(scene)) - 1;
    let center = textureLoad(scene, pixel, 0).rgb;
    let distance = distance_at(pixel);
    let reach = blur_at(distance);
    // Each pixel turns the spiral its own way and shifts it outward by its
    // own share of a step, so a small bright light far out of focus fills
    // its disc (or polygon) evenly instead of showing the same few dots
    // the spiral's points make (interleaved gradient noise, Jimenez 2014).
    let jitter = pixel_noise(position.xy + dof.noise.x * vec2<f32>(5.588238, 5.588238));
    let turn = jitter * 6.28318530718;
    let radius = max(reach, near_spread(position.xy, distance, turn));
    if radius < 0.5 {
        return vec4<f32>(center, 1.0);
    }
    // Seen past its own blur, what's behind a pixel nearer than the focus
    // shows through its soft edge.
    let near = is_near(distance);
    let samples = u32(dof.settings.y);
    var sum = center;
    var weight = 1.0;
    var near_sum = vec3<f32>(0.0);
    var near_cover = 0.0;
    for (var i = 0u; i < samples; i += 1u) {
        let along = sqrt((f32(i) + jitter) / f32(samples)) * radius;
        let angle = f32(i) * GOLDEN_ANGLE + turn;
        let at = position.xy + vec2<f32>(cos(angle), sin(angle)) * along * aperture_edge(angle);
        let theirs = clamp(vec2<i32>(floor(at)), vec2<i32>(0), last);
        let their_distance = distance_at(theirs);
        let their_blur = blur_at(their_distance);
        let color = textureLoad(scene, theirs, 0).rgb;
        if their_distance < distance * 0.98 && their_blur > reach + 0.5 {
            // Nearer and more blurred: it covers this pixel as far as its
            // blur reaches.
            let covers = saturate(their_blur - along + 1.0);
            near_sum += color * covers;
            near_cover += covers;
        } else {
            // As far as this pixel's own blur reaches (behind a near pixel,
            // all of it), or theirs if that's less.
            var spread = min(their_blur, reach);
            if near && their_distance > distance * 1.02 {
                spread = reach;
            }
            let counts = saturate(spread - along + 1.0);
            sum += color * counts;
            weight += counts;
        }
    }
    let own = sum / weight;
    if near_cover <= 0.0 {
        return vec4<f32>(own, 1.0);
    }
    let covered = saturate(near_cover / f32(samples));
    return vec4<f32>(mix(own, near_sum / near_cover, covered), 1.0);
}
