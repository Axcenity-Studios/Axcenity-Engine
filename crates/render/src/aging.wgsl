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

// The way the wood grain runs (unit, world) and half the piece's length
// along it (units, in its `w`), from its code (renderer/lighting.rs
// `grain_code`: 1 plus tilt degrees times 400 plus heading degrees, plus
// tenths of a unit of half length times 36400); all 0 for none.
fn grain_of(code: f32) -> vec4<f32> {
    if code < 1.0 {
        return vec4<f32>(0.0);
    }
    let c = round(code - 1.0);
    let tenths = floor(c / 36400.0);
    let way = c - tenths * 36400.0;
    let tilt = radians(floor(way / 400.0));
    let heading = radians(way - floor(way / 400.0) * 400.0);
    return vec4<f32>(cos(tilt) * cos(heading), sin(tilt), cos(tilt) * sin(heading),
        0.1 * tenths);
}

// `p` squeezed `times` along `grain` (unit, or 0 for none), so noise in it
// is that much longer along the grain.
fn along_grain(p: vec3<f32>, grain: vec3<f32>, times: f32) -> vec3<f32> {
    return p - grain * dot(p, grain) * (1.0 - 1.0 / times);
}

// Painted wood's flakes (`peeled_wood`): cells this many units along the
// grain and across it (about 105 by 35 mm), then chips a third of that.
const FLAKE_CELL: vec2<f32> = vec2<f32>(0.3, 0.1);
const CHIP_CELL: vec2<f32> = vec2<f32>(0.1, 0.035);
// How wide the paint's lifted edge is, and the dark line in the step
// beside it on the bare wood (units: about 2.5 and 2 mm).
const PAINT_LIP: f32 = 0.007;
const PAINT_STEP: f32 = 0.006;
// Silver-grey weathered wood, the brown left in it, and its cracks.
const WOOD_SILVER: vec3<f32> = vec3<f32>(0.3, 0.29, 0.27);
const WOOD_BROWN: vec3<f32> = vec3<f32>(0.24, 0.18, 0.12);
const WOOD_CRACK: vec3<f32> = vec3<f32>(0.05, 0.045, 0.04);

// The nearest of the jittered cells round `at` (cell units) that `peeled`
// says are bare where a cell's own number is under `bare`, as
// (signed distance in units to the nearest cell of the other kind, out
// of the paint positive; the way toward that edge across the surface,
// in `(u, v)`).
struct Flake {
    edge: f32,
    toward: vec2<f32>,
}

fn flake_cells(at: vec2<f32>, size: vec2<f32>, bare: f32, salt: f32) -> Flake {
    let base = floor(at);
    // The nearest cell first.
    var nearest = vec2<f32>(0.0);
    var nearest_bare = false;
    var best = 1.0e9;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let cell = base + vec2<f32>(f32(i), f32(j));
            let h = cell_hash(vec3<f32>(cell, salt));
            let point = (cell + 0.15 + 0.7 * h.xy) * size;
            let d = point - at * size;
            let dist = dot(d, d);
            if dist < best {
                best = dist;
                nearest = point;
                nearest_bare = h.z < bare;
            }
        }
    }
    // Then how far its edge with a cell of the other kind is.
    var edge = 1.0e9;
    var toward = vec2<f32>(0.0);
    let here = at * size;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let cell = base + vec2<f32>(f32(i), f32(j));
            let h = cell_hash(vec3<f32>(cell, salt));
            if (h.z < bare) == nearest_bare {
                continue;
            }
            let point = (cell + 0.15 + 0.7 * h.xy) * size;
            let across = point - nearest;
            let way = across / max(length(across), 1.0e-6);
            let distance = dot(0.5 * (nearest + point) - here, way);
            if distance < edge {
                edge = distance;
                toward = way;
            }
        }
    }
    edge = min(edge, 1.0);
    return Flake(select(edge, -edge, nearest_bare), toward);
}

// Units across one pixel at `world_position` (screen space ambient
// occlusion's 1 over the height, or 1080 rows).
fn pixel_units(world_position: vec3<f32>) -> f32 {
    let rows = select(1080.0, 1.0 / frame.ambient_occlusion.w, frame.ambient_occlusion.w > 0.0);
    let focal = length(vec3<f32>(frame.view_proj[0][1], frame.view_proj[1][1],
        frame.view_proj[2][1]));
    return 2.0 * distance(frame.camera_position.xyz, world_position) / max(focal * rows, 1.0e-3);
}

// Paint peeling off wood whose grain runs `grain` (`grain_of`) in a piece
// whose middle is `piece`: it cracks along and across the grain into
// small angular flakes, each board losing its own share (more near its
// ends and round its nails), with islands of paint left in the bare and
// chips out of the rest; the paint's edge stands a little proud, lit
// through the normal, with a thin dark step on the wood beside it; the
// wood under is silver grey to brown with fine grain lines and cracks.
// The finest detail fades into its average over a pixel far away.
fn peeled_wood(
    out_in: Aged,
    share: f32,
    likely: f32,
    keep: f32,
    p: vec3<f32>,
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    piece: vec3<f32>,
    grain: vec4<f32>,
) -> Aged {
    var out = out_in;
    let g = grain.xyz;
    var side = cross(g, geometric);
    if dot(side, side) < 1.0e-4 {
        // End grain: across it any way.
        side = cross(g, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0),
            abs(g.y) > 0.9));
    }
    side = normalize(side);
    let d = world_position - piece;
    let u = dot(d, g);
    let v = dot(d, side);
    let px = pixel_units(world_position);
    // Each board its own share, more at its ends and round its nails.
    let board = cell_hash(round(piece * 23.0) + 0.5);
    let half = grain.w;
    var amount = likely + (board.x - 0.5) * 1.1;
    if half > 0.05 {
        let to_end = max(half - abs(u), 0.0);
        amount += 0.45 * (1.0 - smoothstep(0.0, 0.4, to_end));
        let nail = half - min(0.35, 0.3 * half);
        let from_nail = length(vec2<f32>(abs(u) - nail, v));
        amount += 0.5 * (1.0 - smoothstep(0.03, 0.16, from_nail));
    }
    // The broad strips: two octaves, the finer fading out far away.
    let q = vec3<f32>(u * 0.33, v * 3.0, dot(d, cross(g, side)) * 3.0) + p * 0.05;
    let fine_fade = 1.0 - smoothstep(0.02, 0.06, px);
    let strips = 0.65 * cloud_noise3(q + 7.0 + board.y * 9.0)
        + 0.35 * mix(0.5, cloud_noise3(q * 2.7 + 13.0), fine_fade);
    let line = 1.0 - min(share * 0.75, 1.0);
    let level = clamp(amount, 0.0, 1.6) * (0.3 + 0.7 * aging_spread(strips)) - line;
    // The share of the flakes here that are bare.
    let bare = smoothstep(-0.22, 0.22, level);
    // Their edges jagged at 5 to 30 mm, stretched along the grain.
    let jag_fade = 1.0 - smoothstep(0.006, 0.02, px);
    let jag = vec2<f32>(cloud_noise3(vec3<f32>(u * 12.0, v * 34.0, 1.0)) - 0.5,
        cloud_noise3(vec3<f32>(u * 14.0, v * 40.0, 7.0)) - 0.5) * 0.55 * jag_fade
        + vec2<f32>(cloud_noise3(vec3<f32>(u * 40.0, v * 110.0, 3.0)) - 0.5, 0.0) * 0.25
        * (1.0 - smoothstep(0.003, 0.008, px));
    let uv = vec2<f32>(u, v);
    let flake = flake_cells(uv / FLAKE_CELL + jag, FLAKE_CELL, bare, board.w * 97.0);
    // Chips out of the paint and islands of it in the bare, near the edge
    // between them: small cells there that flip it.
    let near_edge = 1.0 - smoothstep(0.0, 0.12, abs(flake.edge));
    let chip_fade = 1.0 - smoothstep(0.004, 0.012, px);
    var edge = flake.edge;
    var toward = flake.toward;
    let flip = 0.3 * near_edge * chip_fade;
    if flip > 0.0 {
        let chips = flake_cells(uv / CHIP_CELL + 1.7 * jag, CHIP_CELL, flip,
            31.0 + board.w * 97.0);
        if chips.edge < 0.0 {
            // In a chip: the other kind, as far in as it is.
            edge = -sign(flake.edge) * min(-chips.edge, abs(flake.edge));
            toward = select(-chips.toward, chips.toward, edge > 0.0);
        } else if chips.edge < abs(flake.edge) {
            edge = sign(flake.edge) * chips.edge;
            toward = select(-chips.toward, chips.toward, edge > 0.0);
        }
    }
    // Sharp near, the flakes' average share far away.
    let cell_fade = smoothstep(0.03, 0.09, px);
    let sharp = 1.0 - smoothstep(-px, px, edge);
    let peeled = mix(sharp, bare, cell_fade) * keep;
    // The lifted edge of the paint: the normal tips down toward the bare
    // wood across a couple of millimetres, so the light catches one side
    // and leaves the other dark.
    let lip_fade = 1.0 - smoothstep(0.004, 0.014, px);
    let lip = (1.0 - smoothstep(0.0, PAINT_LIP, edge)) * step(0.0, edge) * lip_fade
        * (1.0 - cell_fade) * keep;
    let down = toward.x * g + toward.y * side;
    // The wood: fine grain lines, broad bands, cracks, silver to brown.
    let bands = cloud_noise3(vec3<f32>(u * 0.6, v * 9.0, 2.0 + board.z * 5.0));
    // Rings unevenly apart, wandering along the board.
    let ring = v * 70.0 + 14.0 * cloud_noise3(vec3<f32>(u * 0.5, v * 3.0, 4.0))
        + 3.0 * cloud_noise3(vec3<f32>(u * 4.0, v * 25.0, 9.0));
    let ring_fade = 1.0 - smoothstep(0.002, 0.006, px);
    // A thin dark line once a ring, not a wave, some darker than others.
    let ring_dark = 0.35 + 0.65 * cell_hash(vec3<f32>(floor(ring), board.x * 31.0, 2.0)).x;
    let ring_line = pow(1.0 - abs(fract(ring) * 2.0 - 1.0), 14.0) * ring_dark;
    let lines = mix(0.045, ring_line, ring_fade);
    // Torn fibres along the grain, finer still.
    let fibre_fade = 1.0 - smoothstep(0.0012, 0.004, px);
    let fibres = mix(0.5, cloud_noise3(vec3<f32>(u * 4.0, v * 260.0, 6.0)), fibre_fade);
    let crack_row = floor(v / 0.05);
    let crack_hash = cell_hash(vec3<f32>(crack_row, board.y * 50.0, 5.0));
    let crack_v = (crack_row + 0.2 + 0.6 * crack_hash.x) * 0.05;
    let crack_on = step(0.72, crack_hash.y)
        * smoothstep(0.45, 0.6, cloud_noise3(vec3<f32>(u * 1.5, crack_row, 11.0)));
    let crack_width = max(0.0025, px);
    let crack = crack_on * (1.0 - smoothstep(0.0, crack_width, abs(v - crack_v)))
        * min(0.0025 / crack_width, 1.0);
    let brown = smoothstep(0.3, 0.8, 0.6 * cloud_noise3(vec3<f32>(u * 1.1, v * 5.0,
        board.x * 7.0)) + 0.4 * board.z);
    var wood = mix(WOOD_SILVER, WOOD_BROWN, 0.55 * brown) * (0.78 + 0.4 * bands)
        * (0.88 + 0.24 * fibres);
    wood = wood * (1.0 - 0.6 * lines);
    wood = mix(wood, WOOD_CRACK, 0.85 * crack);
    // The step at the paint's edge is shadowed and dirty.
    let in_step = (1.0 - smoothstep(0.0, PAINT_STEP, -edge)) * step(edge, 0.0) * lip_fade
        * (1.0 - cell_fade);
    wood = wood * (1.0 - 0.55 * in_step);
    // What's left is chalky, a little, where it's about to go.
    let chalk = share * clamp(likely, 0.0, 1.0) * 0.4 * (1.0 - peeled) * keep;
    let grey = vec3<f32>(aging_luminance(out.base_color));
    out.base_color = mix(out.base_color, min(mix(grey, out.base_color, 0.6) * 1.05 + 0.02,
        vec3<f32>(1.0)), 0.5 * chalk);
    out.roughness = mix(out.roughness, max(out.roughness, 0.7), chalk);
    out.base_color = mix(out.base_color, wood, peeled);
    out.roughness = mix(out.roughness, 0.9, peeled);
    // Relief: the lip, the grain lines and the cracks tip the normal.
    // (Each line a narrow groove: its sides tip the normal.)
    let ring_slope = sign(fract(ring) - 0.5) * ring_line * 0.3 * ring_fade;
    var n = out.normal + down * (0.9 * lip) + side * ring_slope * peeled
        - side * sign(v - crack_v) * 0.6 * crack * peeled;
    out.normal = normalize(n);
    return out;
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
    piece: vec3<f32>,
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
        if wood_under && grain_code >= 1.0 {
            out = peeled_wood(out, shares.w, likely, keep, p, world_position, geometric, piece,
                grain_of(grain_code));
        } else {
            let flakes = aging_fbm(p * 2.6 + 7.0);
            let line = 1.0 - min(shares.w * 0.75, 1.0);
            let past = clamp(likely, 0.0, 1.5) * (0.3 + 0.7 * flakes) - line;
            let peeled = smoothstep(0.0, 0.012, past) * keep;
            // The paint lifts at a flake's edge, just outside it.
            let lip = (1.0 - smoothstep(0.0, 0.02, abs(past + 0.015))) * (1.0 - peeled) * keep;
            var under = PLASTER_UNDER * (0.88 + 0.24 * grain);
            if wood_under {
                under = weathered_wood(WOOD_UNDER * (0.8 + 0.4 * grain), 1.0);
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
