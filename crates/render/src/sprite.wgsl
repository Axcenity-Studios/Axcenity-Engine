// Camera-facing sprites, such as particles. See renderer/sprites.rs.
// Compiled after `fog.wgsl`.

struct Sprites {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    // The camera's right and up directions, one unit long.
    right: vec4<f32>,
    up: vec4<f32>,
    // Where the camera is.
    eye: vec4<f32>,
    // The scene's light on a sprite with a light influence: what a white
    // matte thing in the open gives back (sprites.rs's `scene_light`).
    light: vec4<f32>,
    // Prepass depth target size in pixels (xy), and 1 when soft depth fade is
    // active (z > 0.5).
    depth_info: vec4<f32>,
    fog: Fog,
};

@group(0) @binding(0) var<uniform> sprites: Sprites;
@group(0) @binding(1) var sprite_scene_depth: texture_depth_2d;

// A sprite fades out from this many of its sizes away from the camera
// (NEAR_FADE_TO) to none left at NEAR_FADE_FROM.
const NEAR_FADE_FROM: f32 = 0.5;
const NEAR_FADE_TO: f32 = 1.5;
// Soft-particle fade distance as a share of the sprite's size, clamped to
// keep tiny sparks sharp while feathering large dust and smoke puffs softly
// around solid geometry.
const SOFT_FADE_SHARE: f32 = 0.45;
const SOFT_FADE_MIN: f32 = 0.04;
const SOFT_FADE_MAX: f32 = 3.5;
// A texel less solid than this is left out (under half a step of 8 bits).
const EMPTY_TEXEL: f32 = 0.002;

// Box `i` of the sprites' copy of the dust, for fog.wgsl.
fn fog_dust(i: u32) -> DustBox {
    return sprites.fog.dust[i];
}
// The distance haze's light toward eighth `i` of the way round, read from
// the uniform, not from a copy of `Fog` (see `fog_dust`).
fn fog_air(i: u32) -> vec3<f32> {
    return sprites.fog.air[i].rgb;
}
@group(1) @binding(0) var sprite_texture: texture_2d<f32>;
@group(1) @binding(1) var sprite_sampler: sampler;

struct SpriteIn {
    // The center, and the size in units.
    @location(0) center_size: vec4<f32>,
    // Linear color, already times brightness and opacity, and the opacity.
    @location(1) color: vec4<f32>,
    // The turn in radians, the light emission (0 to 1) plus twice the
    // light influence in 127 steps (sprites.rs's `packed_light`), then the
    // flipbook frame shown and how many frames along each side (0 or 1: the
    // whole picture).
    @location(2) params: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) emission: f32,
    @location(3) world: vec3<f32>,
    // The fog on the way to it, as `fogged` gives it: what it keeps of
    // the sprite's light, and the fog's own light added.
    @location(4) fog_keep: vec3<f32>,
    @location(5) fog_light: vec3<f32>,
    @location(6) @interpolate(flat) sprite_size: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32, sprite: SpriteIn) -> VertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-0.5, -0.5),
        vec2<f32>(0.5, -0.5),
        vec2<f32>(0.5, 0.5),
        vec2<f32>(-0.5, -0.5),
        vec2<f32>(0.5, 0.5),
        vec2<f32>(-0.5, 0.5),
    );
    let corner = corners[index];
    let c = cos(sprite.params.x);
    let s = sin(sprite.params.x);
    let turned = vec2<f32>(corner.x * c - corner.y * s, corner.x * s + corner.y * c)
        * sprite.center_size.w;
    let world = sprite.center_size.xyz
        + sprites.right.xyz * turned.x
        + sprites.up.xyz * turned.y;
    var out: VertexOut;
    out.clip = sprites.view_proj * vec4<f32>(world, 1.0);
    // (0, 0) is the texture's top left.
    out.uv = vec2<f32>(corner.x + 0.5, 0.5 - corner.y);
    // A flipbook's frame: its square of the grid, left to right, then top
    // to bottom (roadmap R17.2c).
    let grid = max(sprite.params.w, 1.0);
    let frame = sprite.params.z;
    let cell = vec2<f32>(frame - grid * floor(frame / grid), floor(frame / grid));
    out.uv = (out.uv + cell) / grid;
    // The light influence: how far the scene's light shows on it.
    let steps = floor(sprite.params.y * 0.5);
    let lit = mix(vec3<f32>(1.0), sprites.light.rgb, clamp(steps / 127.0, 0.0, 1.0));
    // Fades as the camera comes within its size of it: a puff of smoke
    // round the camera would cover the whole view (a truck stopped in its
    // own dust cloud saw nothing for 3 seconds on the showcase's PC
    // re-shoot, 2026-12-21).
    let away = distance(sprite.center_size.xyz, sprites.eye.xyz)
        / max(sprite.center_size.w, 1e-4);
    let near = smoothstep(NEAR_FADE_FROM, NEAR_FADE_TO, away);
    out.color = vec4<f32>(sprite.color.rgb * lit, sprite.color.a) * near;
    out.emission = sprite.params.y - 2.0 * steps;
    out.world = world;
    // The fog is a light kept and a light added (`fogged` is
    // `color * keep + light` for each color), worked out at the corners:
    // across one sprite it hardly changes. Until 2026-12-21 it was worked
    // out twice for every pixel of every sprite, and a truck's dust cloud
    // (2,400 puffs, a hundred screens of them over each other once it
    // stopped in it) took the showcase's frame rate from 60 to 31.
    out.fog_light = fogged(sprites.fog, sprites.eye.xyz, world, vec3<f32>(0.0));
    out.fog_keep = fogged(sprites.fog, sprites.eye.xyz, world, vec3<f32>(1.0)) - out.fog_light;
    out.sprite_size = sprite.center_size.w;
    // One faded away (or with no opacity) draws nothing: no pixels at all.
    if out.color.a <= 0.0 {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(sprite_texture, sprite_sampler, in.uv);
    // Where the picture is empty (most of a puff of smoke's square) it
    // adds nothing and hides nothing.
    if texel.a < EMPTY_TEXEL {
        discard;
    }
    var soft = 1.0;
    if sprites.depth_info.z > 0.5 {
        let pixel = vec2<i32>(clamp(in.clip.xy, vec2<f32>(0.0), sprites.depth_info.xy - 1.0));
        let scene_d = textureLoad(sprite_scene_depth, pixel, 0);
        if scene_d > 0.0 {
            let uv = in.clip.xy / sprites.depth_info.xy;
            let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
            let surface_h = sprites.inv_view_proj * vec4<f32>(ndc, scene_d, 1.0);
            let surface = surface_h.xyz / surface_h.w;
            let surface_dist = distance(surface, sprites.eye.xyz);
            let sprite_dist = distance(in.world, sprites.eye.xyz);
            let fade_range = clamp(in.sprite_size * SOFT_FADE_SHARE, SOFT_FADE_MIN, SOFT_FADE_MAX);
            soft = smoothstep(0.0, fade_range, surface_dist - sprite_dist);
            if soft < EMPTY_TEXEL {
                discard;
            }
        }
    }
    // Premultiplied: the color already carries the sprite's opacity.
    let rgb = texel.rgb * in.color.rgb * (texel.a * soft);
    let alpha = texel.a * in.color.a * soft;
    let covers = alpha * (1.0 - in.emission);
    // Fogged like a surface, premultiplied: the fog's light goes only where
    // the sprite hides what's behind it, which had its own.
    return vec4<f32>(rgb * in.fog_keep + in.fog_light * covers, covers);
}
