// Weathering (2026-12-23, docs/rendering/weathering.md): moss, damp,
// rust, peeling paint and grime laid over a Standard surface by where it
// is, in the material's `maps.aging` and `maps.aging_place` (renderer/
// lighting.rs's `aging_uniform`). Read by shader.wgsl's `lit_pixel` (its
// `aged`) before the weather (`weathered`), so rain wets the moss and snow
// covers it, and by terrain.wgsl for a painted part (`aged_by`, with each
// layer's shares blended as its paint is). It needs only clouds.wgsl and
// lighting.wgsl, so the terrain shader can take it.
//
// Each layer covers the share of the surface its `maps.aging` value says
// where it's most likely, in patches from world-space noise (so it runs
// on across parts and doesn't stretch with them), and less elsewhere:
// - rust on metallic pixels, from cracks (the occlusion map), the ground
//   and what the rain reaches, with a thin stain round its patches;
// - peeling paint on the rest, more on walls out in the rain and near
//   the ground, flaking off to pale plaster or grey bare wood with a
//   lifted lip at each flake's edge, the paint left chalky;
// - damp rising up to `aging_place.z` from the ground (`aging_place.y`, or
//   the item's own bottom), darkest at the foot, its top wandering;
// - grime streaked down walls by the rain, splashed up near the ground,
//   settled in cracks and under shelter;
// - moss last, on what faces up in the rain, near the ground and in
//   cracks, with pale lichen at its thin edges.
// The weather field's shelter (`weather_field_sample`) says what the rain
// reaches when the field is bound; without it everything is out in it.

const MOSS_DARK: vec3<f32> = vec3<f32>(0.03, 0.05, 0.016);
const MOSS_LIGHT: vec3<f32> = vec3<f32>(0.1, 0.14, 0.035);
const MOSS_ROUGHNESS: f32 = 0.92;
const LICHEN_COLOR: vec3<f32> = vec3<f32>(0.36, 0.37, 0.29);
const RUST_DARK: vec3<f32> = vec3<f32>(0.09, 0.035, 0.018);
const RUST_ORANGE: vec3<f32> = vec3<f32>(0.3, 0.11, 0.035);
const RUST_ROUGHNESS: f32 = 0.82;
const PLASTER_UNDER: vec3<f32> = vec3<f32>(0.54, 0.51, 0.46);
const WOOD_UNDER: vec3<f32> = vec3<f32>(0.28, 0.24, 0.19);
// How dark soaked masonry and wood get where damp rises.
const DAMP_DARKENING: f32 = 0.5;
// Dirt multiplies the colour by this where it's thickest.
const GRIME_TINT: vec3<f32> = vec3<f32>(0.55, 0.5, 0.42);
// How high rain splashes dirt up a wall from the ground, in units (about
// 40 cm).
const SPLASH_HEIGHT: f32 = 1.2;

struct Aged {
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    normal: vec3<f32>,
}

// Spreads a sum of noises (bunched round 0.5) out over 0 to 1.
fn aging_spread(noise: f32) -> f32 {
    return clamp((noise - 0.5) * 2.2 + 0.5, 0.0, 1.0);
}

// Three octaves of value noise at `p`, its place first pushed about by a
// broad noise so the patches' edges wander instead of following the
// noise's grid. 0 to 1, spread out (`aging_spread`).
fn aging_fbm(p: vec3<f32>) -> f32 {
    let q = p + (cloud_noise3(p * 0.5 + 3.1) - 0.5) * vec3<f32>(1.6, 1.2, -1.4);
    let sum = 0.5 * cloud_noise3(q) + 0.3 * cloud_noise3(q * 2.03 + 5.0)
        + 0.2 * cloud_noise3(q * 4.07 + 11.0);
    return aging_spread(sum);
}

// How much of a point a layer of `share` (0 to 1) covers, where it's
// `likely` (0 to about 1.5; 0: never) and its patches' noise is `noise`
// (0 to 1): likely places fill first and the rest follow by the noise,
// over a soft edge `edge` wide.
fn aging_layer(share: f32, likely: f32, noise: f32, edge: f32) -> f32 {
    if share <= 0.0 {
        return 0.0;
    }
    let value = clamp(likely, 0.0, 1.5) * (0.35 + 0.65 * noise);
    let line = 1.0 - min(share, 1.0);
    return smoothstep(line - edge, line + edge, value);
}

fn aging_luminance(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// How far bark with a weathering mask of 1 goes toward silver-grey wood
// (`weathered_wood`), and how much paler that is than the bark's own
// brightness.
const WOOD_WEATHERING: f32 = 0.65;
const WEATHERED_WOOD_LIFT: f32 = 1.35;

// Bark's colour where it's weathered by `amount` (0 to 1, a tree's
// foliage mask): stripped and greyed, as dead wood bleaches in the sun.
fn weathered_wood(color: vec3<f32>, amount: f32) -> vec3<f32> {
    let grey = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    let silver = vec3<f32>(grey * WEATHERED_WOOD_LIFT + 0.04) * vec3<f32>(1.0, 0.98, 0.94);
    return mix(color, min(silver, vec3<f32>(1.0)), clamp(amount, 0.0, 1.0) * WOOD_WEATHERING);
}

// Paint on wood lifts in strips this many times longer along the grain
// than across it, and the bare wood's streaks are longer still.
const GRAIN_STRIPS: f32 = 6.0;
const GRAIN_STREAKS: f32 = 20.0;

// The way the wood grain runs (unit, world), from its code
// (renderer/lighting.rs `grain_code`: 1 plus tilt degrees times 400 plus
// heading degrees); 0 for none.
fn grain_of(code: f32) -> vec3<f32> {
    if code < 1.0 {
        return vec3<f32>(0.0);
    }
    let c = round(code - 1.0);
    let tilt = radians(floor(c / 400.0));
    let heading = radians(c - floor(c / 400.0) * 400.0);
    return vec3<f32>(cos(tilt) * cos(heading), sin(tilt), cos(tilt) * sin(heading));
}

// `p` squeezed `times` along `grain` (unit, or 0 for none), so noise in it
// is that much longer along the grain.
fn along_grain(p: vec3<f32>, grain: vec3<f32>, times: f32) -> vec3<f32> {
    return p - grain * dot(p, grain) * (1.0 - 1.0 / times);
}

// As `aged`, by the shares and place given (laid out as `maps.aging` and
// `maps.aging_place`, `renderer/lighting.rs` `aging_uniform`), for a pass
// whose surface isn't one material's: painted layers, each by its own.
fn aged_by(
    shares: vec4<f32>,
    place: vec4<f32>,
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    n: vec3<f32>,
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    cavity: f32,
    foot: f32,
    grain_code: f32,
) -> Aged {
    var out = Aged(base_color, metalness, roughness, n);
    // Grime's share is never 0 while it ages (`aging_uniform`).
    if place.x <= 0.0 {
        return out;
    }
    let wood_under = place.w >= 1.0;
    let seed = fract(place.w) * 251.0;
    let p = world_position + vec3<f32>(seed, 0.37 * seed, -0.71 * seed);
    let ground = select(foot, place.y, place.y > -1.0e8);
    let height = world_position.y - ground;
    let up = geometric.y;
    let wall = 1.0 - abs(up);
    // Out in the rain (1) or under a roof (0).
    let open = clamp(weather_field_sample(world_position, false).x, 0.0, 1.0);
    let low_spot = select(0.35, saturate(cavity), cavity >= 0.0);
    // Patches a few units across, and finer ones a unit or so across.
    let broad = aging_fbm(p * 0.35);
    let detail = aging_fbm(p * 1.3 + 41.0);
    let grain = cloud_noise3(p * 9.0 + 5.0);
    let metal = smoothstep(0.3, 0.7, metalness);
    let near_ground = 1.0 - smoothstep(0.0, 4.0, height);

    // Rust, on what's metal: patches, and runs down from them.
    if shares.z > 0.0 && metal > 0.0 {
        let runs = cloud_noise3(vec3<f32>(p.x * 3.0, p.y * 0.25, p.z * 3.0) + 61.0);
        let likely = 0.25 + 0.55 * low_spot + 0.45 * near_ground
            + 0.3 * open * (1.0 - max(up, 0.0)) + 0.35 * smoothstep(0.55, 0.85, runs) * wall;
        let noise = 0.6 * detail + 0.4 * broad;
        let rust = aging_layer(shares.z * 0.85, likely, noise, 0.05) * metal;
        let stain = aging_layer(shares.z, likely, noise, 0.2) * metal * 0.4 * (1.0 - rust);
        out.base_color = mix(out.base_color, out.base_color * vec3<f32>(0.75, 0.55, 0.42), stain);
        out.roughness = mix(out.roughness, max(out.roughness, 0.6), stain);
        let rust_color = mix(RUST_DARK, RUST_ORANGE, 0.7 * grain + 0.3 * detail);
        out.base_color = mix(out.base_color, rust_color, rust);
        out.metalness = mix(out.metalness, 0.0, rust);
        out.roughness = mix(out.roughness, RUST_ROUGHNESS, rust);
    }

    // Paint peeling, on what isn't: small flakes where the weather beats.
    if shares.w > 0.0 && metal < 1.0 {
        let keep = 1.0 - metal;
        let likely = 0.2 + 0.45 * open * wall + 0.35 * near_ground + 0.3 * low_spot
            + 0.4 * (broad - 0.5);
        // On wood with a known grain, the paint cracks along it and lifts in
        // long strips, a board at a time (the strips are finer across).
        let grain_way = select(vec3<f32>(0.0), grain_of(grain_code), wood_under);
        let strips = along_grain(p, grain_way, GRAIN_STRIPS);
        let flakes = aging_fbm(strips * select(2.6, 3.6, grain_code >= 1.0) + 7.0);
        let line = 1.0 - min(shares.w * 0.75, 1.0);
        let past = clamp(likely, 0.0, 1.5) * (0.3 + 0.7 * flakes) - line;
        let peeled = smoothstep(0.0, 0.012, past) * keep;
        // The paint lifts at a flake's edge, just outside it.
        let lip = (1.0 - smoothstep(0.0, 0.02, abs(past + 0.015))) * (1.0 - peeled) * keep;
        var under = PLASTER_UNDER * (0.88 + 0.24 * grain);
        if wood_under {
            under = weathered_wood(WOOD_UNDER * (0.8 + 0.4 * grain), 1.0);
            if grain_code >= 1.0 {
                // Grey wood with a little of its brown left, darker lines
                // and broader bands running along the grain.
                let along = along_grain(p, grain_way, GRAIN_STREAKS);
                let lines = smoothstep(0.3, 0.7, cloud_noise3(along * 16.0 + 3.0));
                let bands = smoothstep(0.25, 0.75, cloud_noise3(along * 5.0 + 11.0));
                under = weathered_wood(WOOD_UNDER * (0.85 + 0.3 * bands), 0.8)
                    * (0.55 + 0.6 * (0.6 * lines + 0.4 * bands));
            }
        }
        // What's left is faded and chalky, most where the flakes come.
        let faded = shares.w * clamp(likely, 0.0, 1.0) * 0.6 * (1.0 - peeled) * keep;
        let grey = vec3<f32>(aging_luminance(out.base_color));
        out.base_color = mix(out.base_color, min(mix(grey, out.base_color, 0.55) * 1.1 + 0.025,
            vec3<f32>(1.0)), 0.5 * faded);
        out.roughness = mix(out.roughness, max(out.roughness, 0.75), faded);
        out.base_color = min(out.base_color * (1.0 + 0.3 * lip), vec3<f32>(1.0));
        out.roughness = mix(out.roughness, max(out.roughness, 0.6), lip);
        out.base_color = mix(out.base_color, under, peeled);
        out.roughness = mix(out.roughness, select(0.85, 0.9, wood_under), peeled);
    }

    // Damp rising from the ground, wettest at the foot, its top wandering.
    if shares.y > 0.0 && metal < 1.0 {
        let reach = max(place.z * (0.6 + 0.8 * broad), 0.01);
        let rising = 1.0 - smoothstep(0.35 * reach, reach, height);
        let damp = shares.y * rising * (1.0 - metal) * (0.6 + 0.4 * detail);
        out.base_color = out.base_color * mix(1.0, DAMP_DARKENING, damp);
        out.base_color = mix(out.base_color, out.base_color * vec3<f32>(0.96, 1.0, 0.93), 0.5 * damp);
        out.roughness = mix(out.roughness, max(out.roughness, 0.8), 0.3 * damp);
    }

    // Grime.
    {
        let streak_noise = cloud_noise3(vec3<f32>(p.x * 2.2, p.y * 0.18, p.z * 2.2) + 31.0);
        let streaks = smoothstep(0.45, 0.85, streak_noise) * wall * (0.35 + 0.65 * open);
        let splash = (1.0 - smoothstep(0.0, SPLASH_HEIGHT * (0.6 + 0.8 * detail), height)) * wall
            * open;
        let settled = 0.8 * low_spot + 0.35 * (1.0 - open) + 0.3 * max(up, 0.0);
        let grime = clamp(place.x * (0.8 * streaks + 0.8 * splash + settled * (0.3 + 0.7 * broad)),
            0.0, 1.0) * 0.7;
        out.base_color = mix(out.base_color, out.base_color * GRIME_TINT, grime);
        out.roughness = mix(out.roughness, max(out.roughness, 0.7), 0.6 * grime);
        out.metalness = out.metalness * (1.0 - 0.5 * grime);
    }

    // Moss and lichen, over everything: thick on what faces up in the
    // rain, in tufts at a wall's foot and in its cracks.
    if shares.x > 0.0 {
        let top = smoothstep(0.35, 0.85, up) * (0.4 + 0.6 * open);
        let low = (1.0 - smoothstep(0.0, 0.5 * place.z + 0.5, height)) * (0.4 + 0.6 * wall);
        let likely = max(0.95 * top + 0.95 * low + 0.5 * low_spot - 0.2, 0.0) * (1.0 - 0.85 * metal);
        let noise = 0.55 * detail + 0.45 * broad;
        let moss = aging_layer(shares.x, likely, noise, 0.04);
        let lichen = aging_layer(shares.x * 1.25, likely, noise, 0.04) * (1.0 - moss)
            * (0.3 + 0.7 * top) * 0.55;
        let moss_color = mix(MOSS_DARK, MOSS_LIGHT, 0.6 * grain + 0.4 * detail);
        out.base_color = mix(out.base_color, LICHEN_COLOR * (0.8 + 0.35 * grain), lichen);
        out.base_color = mix(out.base_color, moss_color, moss);
        out.roughness = mix(out.roughness, MOSS_ROUGHNESS, max(moss, 0.7 * lichen));
        out.metalness = mix(out.metalness, 0.0, moss);
        // Moss fills the surface's bumps.
        out.normal = normalize(mix(out.normal, geometric, 0.6 * moss));
    }
    return out;
}
