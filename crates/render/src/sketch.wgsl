// The Sketch view's ink (renderer/sketch.rs): lines found in the debug
// views' capture of depth and normals (renderer/capture.rs), then drawn
// over the white clay picture as pen lines that run a few pixels past
// their ends, as an architect's hand sketch crosses its corners.
//
// `fs_lines` marks each line's pixels, one pixel wide, in a mask: where
// the depth falls away behind a surface (an outline, on the nearer side)
// or two surfaces meet at a crease (two pixels, one each side). `fs_ink` then draws the mask a little
// wider and softer, and walks out from every pixel off a line in 32
// directions: a straight line that starts a few pixels ahead and carries
// on that way is a line ending just short of here, so here is inked too,
// fainter the farther past its end.

// Must match `SketchUniform` in renderer/sketch.rs.
struct Sketch {
    // x: the lines' half width in pixels, y: how far they run past their
    // ends, z: how long a line must run straight to be carried on, both in
    // steps of w pixels.
    settings: vec4<f32>,
    // The ink's linear color and how dark it's drawn.
    ink: vec4<f32>,
}

// Group 0, both passes: the capture and the settings. Group 1, the ink
// pass only: the mask the lines pass drew.
@group(0) @binding(0) var capture_depth: texture_2d<f32>;
@group(0) @binding(1) var capture_normal: texture_2d<f32>;
@group(0) @binding(2) var<uniform> sketch: Sketch;
@group(1) @binding(0) var line_mask: texture_2d<f32>;
@group(1) @binding(1) var mask_sampler: sampler;

// How far a neighbor's nearness must fall behind the surface's own line
// (as a share of its nearness) to be an outline, and how far apart two
// neighbors' facings must turn (1 - the cosine: about 35 degrees) to be a
// crease.
const DEPTH_EDGE: f32 = 0.06;
const CREASE: f32 = 0.18;
// How strong each kind of line is drawn: outlines full, creases lighter,
// as a pen presses harder on the shape's outline.
const OUTLINE_INK: f32 = 1.0;
const CREASE_INK: f32 = 0.6;
// A mask sample at or above this is on a line.
const ON_LINE: f32 = 0.25;
const DIRECTIONS: i32 = 32;
// The capture's normal w: 1 on a solid surface, LEAF on a cut-out one
// (leaves, grass cards), 0 where nothing was drawn.
const DRAWN: f32 = 0.25;
const LEAF: f32 = 0.5;
// The smallest gap between leaves, in pixels, that a line is drawn round.
const GAP: i32 = 7;
// How thin, in pixels, a solid thing in front of leaves (a twig, a
// branch inside the canopy) is drawn as part of the foliage, unlined.
const THIN: i32 = 8;
// How far, in pixels, a line must run on from any of its pixels: shorter,
// it's a speck (the edge of a road paint seam far off, a stud) and draws
// nothing.
const SPECK: i32 = 6;
const TAU: f32 = 6.2831853;

// One triangle that covers the whole target.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let xy = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(xy * 2.0 - 1.0, 0.0, 1.0);
}

// 1 over how far along the camera's view the surface at `pixel` is, or 0
// where nothing was drawn (the sky). It changes evenly across any flat
// surface on screen, so a step in it is an edge.
fn nearness(pixel: vec2<i32>) -> f32 {
    let last = vec2<i32>(textureDimensions(capture_depth)) - 1;
    let at = clamp(pixel, vec2<i32>(0), last);
    if textureLoad(capture_normal, at, 0).w < DRAWN {
        return 0.0;
    }
    return 1.0 / max(textureLoad(capture_depth, at, 0).r, 1e-4);
}

// Whether a capture normal is on a cut-out surface: a leaf.
fn leafy(facing: vec4<f32>) -> bool {
    return facing.w > DRAWN && facing.w < (LEAF + 1.0) * 0.5;
}

fn facing(pixel: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(capture_normal)) - 1;
    return textureLoad(capture_normal, clamp(pixel, vec2<i32>(0), last), 0);
}

// Whether the face at `next` turns away from `normal` and both are real
// faces, not slivers: this pixel's face is still there at `own`, a couple
// of pixels back, and the next one at `beyond`, a few pixels on. A sliver
// a pixel or two across (the side of road paint, a far sidewalk joint, a
// shingle step) draws no line.
fn crease_to(normal: vec4<f32>, own: vec4<f32>, next: vec4<f32>, beyond: vec4<f32>) -> bool {
    if own.w < DRAWN || next.w < DRAWN || beyond.w < DRAWN || leafy(next) {
        return false;
    }
    let turn = 1.0 - dot(normal.xyz, next.xyz);
    let keeps = dot(normal.xyz, own.xyz) > 1.0 - CREASE * 0.5;
    let goes_on = dot(next.xyz, beyond.xyz) > 1.0 - CREASE * 0.5;
    return turn > CREASE && keeps && goes_on;
}

// Whether what lies past a leaf at `pixel`, `away` from it, is a real
// gap: sky or a solid surface for GAP pixels on end. A tree's foliage
// is drawn as one shape, outlined only round its outside and its big
// gaps, never round the small holes between its leaves.
fn clear_beyond(pixel: vec2<i32>, away: vec2<i32>) -> bool {
    // As many pixels on a bigger picture as on a 1080 one.
    let gap = max(GAP, i32(round(f32(GAP) * sketch.settings.w)));
    for (var step = 1; step <= gap; step++) {
        if leafy(facing(pixel + away * step)) {
            return false;
        }
    }
    return true;
}

// Whether the solid surface at `pixel` is thin on its own side, away
// from `away`: it ends (at a leaf, a step back or the sky) within THIN
// pixels. A twig or a branch inside a canopy is; a wall isn't.
fn thin(pixel: vec2<i32>, away: vec2<i32>, center: f32) -> bool {
    let reach = max(THIN, i32(round(f32(THIN) * sketch.settings.w)));
    for (var step = 1; step <= reach; step++) {
        let at = pixel - away * step;
        let face = facing(at);
        if face.w < DRAWN || leafy(face) || nearness(at) < center * (1.0 - DEPTH_EDGE) {
            return true;
        }
    }
    return false;
}

@fragment
fn fs_lines(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let center = nearness(pixel);
    // Never on the sky: an outline is drawn on the nearer surface.
    if center <= 0.0 {
        return vec4<f32>(0.0);
    }
    let normal = facing(pixel);
    let axes = array<vec2<i32>, 4>(
        vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(1, 1), vec2<i32>(1, -1),
    );
    var line = 0.0;
    for (var i = 0; i < 4; i++) {
        let ahead = nearness(pixel + axes[i]);
        let behind = nearness(pixel - axes[i]);
        // On a flat surface the two neighbors sum to twice the middle,
        // however steeply it slopes away. Far short of that, one of them
        // is far behind: this is the nearer side of an outline.
        let bend = ahead + behind - 2.0 * center;
        // Leaves in front of leaves draw no line, or a tree would be
        // nothing but ink: a tree's outline is against the sky or a
        // solid surface behind it, round its outside and its big gaps.
        let away = select(-axes[i], axes[i], ahead < behind);
        // A twig in front of leaves is part of the foliage too.
        let twig = !leafy(normal) && leafy(facing(pixel + away)) && thin(pixel, away, center);
        let among_leaves = (leafy(normal) || twig) && !clear_beyond(pixel, away);
        if bend < -DEPTH_EDGE * center && !among_leaves {
            line = OUTLINE_INK;
        }
    }
    if line < OUTLINE_INK && !leafy(normal) {
        // Creases against the four neighbors, marked on both sides: a
        // line's two pixels, so it never breaks up where the two faces
        // turn to the camera about evenly. Only between two real faces
        // (`crease_to`).
        for (var i = 0; i < 4; i++) {
            let axis = axes[i];
            let ahead = crease_to(normal, facing(pixel - axis * 2), facing(pixel + axis), facing(pixel + axis * 3));
            let behind = crease_to(normal, facing(pixel + axis * 2), facing(pixel - axis), facing(pixel - axis * 3));
            if ahead || behind {
                line = max(line, CREASE_INK);
            }
        }
    }
    return vec4<f32>(line, 0.0, 0.0, 0.0);
}

// Whether the mask is on a line at `pixel`.
fn marked(pixel: vec2<i32>) -> bool {
    let last = vec2<i32>(textureDimensions(line_mask)) - 1;
    return textureLoad(line_mask, clamp(pixel, vec2<i32>(0), last), 0).r >= ON_LINE;
}

// The lines pass's mask without its specks: a pixel of a line is kept only
// if the line runs on unbroken SPECK pixels from it, some way. A speck (the
// tiny side of road paint seen far off, a stud) or a row of them doesn't,
// and its ink would only be a row of blots.
@fragment
fn fs_specks(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let own = textureLoad(line_mask, pixel, 0).r;
    if own < ON_LINE {
        return vec4<f32>(own, 0.0, 0.0, 0.0);
    }
    let speck = max(SPECK, i32(round(f32(SPECK) * sketch.settings.w)));
    // Half the directions: a line runs both ways, so the walk goes both.
    for (var i = 0; i < DIRECTIONS / 2; i++) {
        let angle = f32(i) * TAU / f32(DIRECTIONS);
        // Each step a whole row or column on, so SPECK steps reach SPECK
        // pixels away whichever way the line slants.
        let slant = vec2<f32>(cos(angle), sin(angle));
        let way = slant / max(abs(slant.x), abs(slant.y));
        let across = vec2<i32>(round(vec2<f32>(-slant.y, slant.x)));
        var ahead = 0;
        var behind = 0;
        for (var k = 1; k <= speck; k++) {
            // A pixel to either side counts too: a slanting line one
            // pixel wide steps sideways as it goes.
            let on = vec2<i32>(round(position.xy - 0.5 + way * f32(k)));
            if ahead == k - 1 && (marked(on) || marked(on + across) || marked(on - across)) {
                ahead = k;
            }
            let back = vec2<i32>(round(position.xy - 0.5 - way * f32(k)));
            if behind == k - 1 && (marked(back) || marked(back + across) || marked(back - across)) {
                behind = k;
            }
        }
        if ahead + behind >= speck {
            return vec4<f32>(own, 0.0, 0.0, 0.0);
        }
    }
    return vec4<f32>(0.0);
}

// The mask at a point in pixels, blended between pixels.
fn mask_at(point: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(line_mask));
    return textureSampleLevel(line_mask, mask_sampler, point / size, 0.0).r;
}

// Whether the line met at `met`, walking `way`, also lies a little to
// either side just behind that point: the walk came in across it at a
// slant rather than past its end.
fn alongside(met: vec2<f32>, way: vec2<f32>) -> bool {
    let across = vec2<f32>(-way.y, way.x);
    for (var back = 1; back <= 3; back++) {
        let behind = met - way * f32(back);
        for (var side = 1; side <= 2; side++) {
            let off = across * f32(side);
            if mask_at(behind + off) >= ON_LINE || mask_at(behind - off) >= ON_LINE {
                return true;
            }
        }
    }
    return false;
}

@fragment
fn fs_ink(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let last = vec2<i32>(textureDimensions(line_mask)) - 1;
    let half_width = sketch.settings.x;
    // The line itself: the mask widened to the pen's width, its last pixel
    // only partly covered so it doesn't look jagged.
    var ink = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let offset = vec2<i32>(x, y);
            let cover = clamp(half_width + 0.5 - length(vec2<f32>(offset)), 0.0, 1.0);
            if cover > 0.0 {
                let mark = textureLoad(line_mask, clamp(pixel + offset, vec2<i32>(0), last), 0).r;
                ink = max(ink, mark * cover);
            }
        }
    }
    // Past a line's end: a straight run of line starting no more than
    // `reach` steps ahead.
    let reach = i32(sketch.settings.y);
    let run = i32(sketch.settings.z);
    let step = sketch.settings.w;
    if ink < 0.95 && reach > 0 {
        for (var i = 0; i < DIRECTIONS; i++) {
            let angle = f32(i) * TAU / f32(DIRECTIONS);
            let way = vec2<f32>(cos(angle), sin(angle)) * step;
            var first = 0;
            var strength = 0.0;
            var count = 0;
            for (var k = 1; k <= reach + run; k++) {
                let mark = mask_at(position.xy + way * f32(k));
                if mark >= ON_LINE {
                    if first == 0 {
                        if k > reach {
                            break;
                        }
                        first = k;
                        strength = mark;
                    }
                    count += 1;
                    if count >= run {
                        break;
                    }
                } else if first > 0 {
                    break;
                }
            }
            // A line met from its side at a slant (one running alongside
            // the walk a pixel or two off it) isn't one ending here: past
            // a true end, nothing of the line lies just behind where the
            // walk met it.
            // Nor one that ends behind something nearer: it runs on past
            // a corner, never across the post or trunk in front of it. The
            // walk may meet the post's own outline first, so the line's
            // end is the farthest of its first three pixels.
            var end = nearness(vec2<i32>(position.xy + way * f32(first)));
            for (var on = 1; on <= 2; on++) {
                end = min(end, nearness(vec2<i32>(position.xy + way * f32(first + on))));
            }
            let in_front = nearness(pixel) > end * (1.0 + DEPTH_EDGE);
            if count >= run && !in_front && !alongside(position.xy + way * f32(first), way) {
                // Darkest right at the end, fading out toward the tip.
                let along = f32(first - 1) / max(f32(reach), 1.0);
                let line = min(strength / ON_LINE * 0.5, 1.0) * mix(0.85, 0.1, along);
                ink = max(ink, line);
            }
        }
    }
    if ink <= 0.0 {
        discard;
    }
    return vec4<f32>(sketch.ink.rgb, ink * sketch.ink.a);
}
