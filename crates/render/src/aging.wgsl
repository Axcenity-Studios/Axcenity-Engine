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
// - peeling paint on the rest, mostly near the ground and fading upward
//   (`PEEL_REACH`), more on walls out in the rain and in hollows where
//   water sits, flaking off to pale plaster or grey bare wood with a
//   lifted lip at each flake's edge, the paint left chalky; painted
//   steel (a meter box, an air conditioner) keeps its paint and rusts a
//   little at its edges and foot instead;
// - damp rising up to `aging_place.z` from the ground (`aging_place.y`, or
//   the item's own bottom), darkest at the foot, its top wandering;
// - grime faintly uneven down walls (streaks hang under what drips),
//   splashed up near the ground,
//   settled in cracks and under shelter;
// - moss last, on what faces up in the rain, near the ground and in
//   cracks, with pale lichen at its thin edges.
// The weather field's shelter (`weather_exposure_at`, in any weather) says
// what the weather reaches when the field is bound; without it everything
// is out in it. What it can't reach at all (a room's walls, floor and
// trim) takes only the Weathering's `Indoors` share of each layer
// (`aging_place.z`'s whole 64ths, in 16ths), so a room doesn't peel like
// the outside but can still be aged on purpose.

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
// How much of the grime streaked down open wall is left: rain streaks
// under what drips, not evenly over a wall.
const OPEN_WALL_STREAKS: f32 = 0.2;
// How high rain splashes dirt up a wall from the ground, in units (about
// 40 cm).
const SPLASH_HEIGHT: f32 = 1.2;
// How high above the ground paint is most likely to peel, fading upward
// over it, in units (about 2.8 m: a storey's worth of splash, damp and
// snow against the wall): the peel thins out up the wall with no line
// where one storey's wall meets the next.
const PEEL_REACH: f32 = 8.0;
// How high above the ground painted steel rusts at its foot, in units
// (about 50 cm).
const STEEL_FOOT: f32 = 1.4;
// `aging_place.z` holds how high damp rises (0 to 50) plus this times the
// Weathering's `Indoors` share in 16ths (renderer/lighting.rs
// `aging_values`).
const AGING_INDOORS_PACK: f32 = 64.0;
const AGING_INDOORS_STEPS: f32 = 16.0;
// How far out from a face the field is read for what the weather reaches
// (as the sky's `SKY_OPEN_OUT`): a wall's outside face reads the open air
// beside it and its inside face the room.
const AGING_OUT: f32 = 1.0;
// What the field's exposure must be for the weather's whole share, from
// the least that counts as out in it: a room's sky through its windows
// stays under the first; a porch's or a carport's open sides reach it.
const AGING_REACHED: vec2<f32> = vec2<f32>(0.05, 0.35);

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

// How far a peeling share lowers the line flakes come over (`aging_layer`'s
// line): paint peels where how likely it is, times its patches' noise,
// stands over 1 less this times the share.
const PEEL_SHARE: f32 = 0.85;
// The same for paint on wood with a grain, whose flakes come in narrow
// strips and so cover less for the same line: more, so a neglected
// house's siding (Age 1, a share of about 0.35) clearly peels up the
// wall while a lightly weathered one (Age 0.4, about 0.05) only wears
// near the ground.
const PEEL_WOOD_SHARE: f32 = 1.5;

// Painted wood's flakes (`peeled_wood`): cells this many units along the
// grain and across it (about 52 by 17 mm), then chips about 10 by 4 mm.
const FLAKE_CELL: vec2<f32> = vec2<f32>(0.15, 0.05);
const CHIP_CELL: vec2<f32> = vec2<f32>(0.03, 0.012);
// How wide the paint's lifted edge is, and the dark line in the step
// beside it on the bare wood (units: about 2.5 and 2 mm).
const PAINT_LIP: f32 = 0.007;
const PAINT_STEP: f32 = 0.006;
// Weathered grey wood, the brown left in it, its cracks and its knots
// (linear: weathered siding and trim, mid grey as photographed beside
// white paint; darker read as black dashes on it).
const WOOD_SILVER: vec3<f32> = vec3<f32>(0.19, 0.182, 0.165);
const WOOD_BROWN: vec3<f32> = vec3<f32>(0.18, 0.135, 0.092);
const WOOD_CRACK: vec3<f32> = vec3<f32>(0.05, 0.045, 0.04);
const WOOD_KNOT: vec3<f32> = vec3<f32>(0.09, 0.065, 0.045);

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
// whose middle is `piece`: it goes in long narrow streaks along the grain,
// led by the wood's own cracks and knots, more near the
// board's ends and round its nails, each board losing its own share. It
// breaks into small cells with straight edges and sharp corners (no
// warping), with many small chips round the edges; the paint's edge
// stands a little proud, lit through the normal, with a thin dark step on
// the wood beside it. The paint left is faded, dirty and finely cracked
// along the grain; the wood under is dark grey to brown with fine uneven
// grain, fibres, a few long straight cracks and now and then a knot.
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
    let board = cell_hash(round(piece * 23.0) + 0.5);
    let half = grain.w;

    // The wood first: the paint follows it.
    // A knot now and then (on about two boards in five).
    let knot_at = vec2<f32>((board.y - 0.5) * 1.4 * max(half, 0.1), (board.w - 0.5) * 0.06);
    let knot_d = length((vec2<f32>(u, v) - knot_at) / vec2<f32>(0.04, 0.026));
    let knot_on = select(0.0, 1.0, board.z > 0.6);
    // Dark, with rings of its own and a darker rim, its edge a little uneven.
    let knot_edge = knot_d * (1.0 + 0.15 * (cloud_noise3(vec3<f32>(u * 60.0, v * 90.0, 3.0)) - 0.5));
    let knot = knot_on * (1.0 - smoothstep(0.85, 1.0, knot_edge))
        * (0.55 + 0.25 * smoothstep(0.5, 0.95, knot_edge)
        + 0.2 * pow(abs(sin(knot_edge * 14.0)), 6.0));
    let round_knot = select(0.0, exp(-0.35 * knot_d * knot_d), board.z > 0.6);
    // Rings unevenly apart and finer, bending round a knot.
    let ring = v * 150.0 + 3.0 * cloud_noise3(vec3<f32>(u * 0.2, v * 1.5, 4.0))
        + 1.2 * cloud_noise3(vec3<f32>(u * 1.5, v * 20.0, 9.0)) + 6.0 * round_knot;
    let ring_fade = 1.0 - smoothstep(0.0015, 0.005, px);
    let ring_dark = 0.2 + 0.8 * cell_hash(vec3<f32>(floor(ring), board.x * 31.0, 2.0)).x;
    let ring_line = pow(1.0 - abs(fract(ring) * 2.0 - 1.0), 10.0) * ring_dark;
    let lines = mix(0.05, ring_line, ring_fade);
    let fibre_fade = 1.0 - smoothstep(0.0012, 0.004, px);
    let fibres = mix(0.5, cloud_noise3(vec3<f32>(u * 4.0, v * 300.0, 6.0)), fibre_fade);
    // A few long straight cracks.
    let crack_row = floor(v / 0.04);
    let crack_hash = cell_hash(vec3<f32>(crack_row, board.y * 50.0, 5.0));
    let crack_v = (crack_row + 0.2 + 0.6 * crack_hash.x) * 0.04;
    let crack_on = step(0.62, crack_hash.y)
        * smoothstep(0.42, 0.55, cloud_noise3(vec3<f32>(u * 0.6, crack_row, 11.0)));
    let crack_width = max(0.002, px);
    let crack_off = abs(v - crack_v);
    let crack = crack_on * (1.0 - smoothstep(0.0, crack_width, crack_off))
        * min(0.002 / crack_width, 1.0);
    // Near a crack (a centimetre or so), the paint goes first.
    let by_crack = crack_on * (1.0 - smoothstep(0.004, 0.03, crack_off));

    // Where it peels: each board its own share, more at its ends, round its
    // nails and knots and along its cracks. A piece far longer than a
    // board is a skin of courses over a whole wall (siding): its share
    // wanders along and between its courses in the world instead, so two
    // storeys' skins don't each take one share and meet in a line, and it
    // has no nails of its own.
    let skin = smoothstep(1.5, 4.0, half);
    let wu = dot(p, g);
    let wv = dot(p, side);
    let courses = aging_spread(cloud_noise3(vec3<f32>(wu * 0.35, wv * 4.0, 21.0)));
    let own = mix(board.x, courses, skin);
    var amount = likely + (own - 0.5) * 0.7 + 0.4 * by_crack
        + 0.3 * knot_on * (1.0 - smoothstep(0.9, 1.8, knot_d));
    if half > 0.05 {
        let to_end = max(half - abs(u), 0.0);
        amount += 0.3 * (1.0 - smoothstep(0.0, 0.4, to_end));
        let nail = half - min(0.35, 0.3 * half);
        let from_nail = length(vec2<f32>(abs(u) - nail, v));
        amount += 0.35 * (1.0 - skin) * (1.0 - smoothstep(0.03, 0.16, from_nail));
    }
    // Long narrow streaks along the grain, about 10 times as long as wide
    // (about 15 cm by 2), ragged at their ends; the finer octave fades far.
    let fine_fade = 1.0 - smoothstep(0.01, 0.04, px);
    // (Nothing finer than a flake moves it: that would stripe the paint.)
    let streaks = 0.7 * cloud_noise3(vec3<f32>(u * 1.1, v * 12.0, 7.0 + board.y * 9.0))
        + 0.3 * mix(0.5, cloud_noise3(vec3<f32>(u * 3.5, v * 30.0, 13.0)), fine_fade);
    let line = 1.0 - min(share * PEEL_WOOD_SHARE, 1.0);
    let level = clamp(amount, 0.0, 1.6) * (0.3 + 0.7 * aging_spread(streaks)) - line;
    // The share of the flakes here that are bare.
    let bare = smoothstep(-0.18, 0.18, level);
    let uv = vec2<f32>(u, v);
    let flake = flake_cells(uv / FLAKE_CELL, FLAKE_CELL, bare, board.w * 97.0);
    // Many small chips round the edges of the losses: tiny cells there that
    // flip it, sharp near and their average share far.
    let near_edge = 1.0 - smoothstep(0.0, 0.06, abs(flake.edge));
    let chip_fade = 1.0 - smoothstep(0.002, 0.006, px);
    var edge = flake.edge;
    var toward = flake.toward;
    let flip = 0.45 * near_edge;
    var chip_soft = 0.0;
    if flip > 0.0 && chip_fade > 0.0 {
        let chips = flake_cells(uv / CHIP_CELL, CHIP_CELL, flip, 31.0 + board.w * 97.0);
        if chips.edge < 0.0 {
            // In a chip: the other kind, as far in as it is.
            edge = -sign(flake.edge) * min(-chips.edge, abs(flake.edge));
            toward = select(-chips.toward, chips.toward, edge > 0.0);
        } else if chips.edge < abs(flake.edge) {
            edge = sign(flake.edge) * chips.edge;
            toward = select(-chips.toward, chips.toward, edge > 0.0);
        }
        edge = mix(flake.edge, edge, chip_fade);
    } else {
        chip_soft = flip;
    }
    // Sharp near, the flakes' average share far away (and the chips' share
    // where they're too small to draw).
    let cell_fade = smoothstep(0.03, 0.09, px);
    let sharp = 1.0 - smoothstep(-px, px, edge);
    let sharp_bare = select(sharp + chip_soft * 0.5 * (1.0 - sharp),
        sharp - chip_soft * 0.5 * sharp, edge < 0.0);
    let peeled = mix(sharp_bare, bare, cell_fade) * keep;
    // The lifted edge of the paint: the normal tips down toward the bare
    // wood across a couple of millimetres, so the light catches one side
    // and leaves the other dark.
    let lip_fade = 1.0 - smoothstep(0.004, 0.014, px);
    let lip = (1.0 - smoothstep(0.0, PAINT_LIP, edge)) * step(0.0, edge) * lip_fade
        * (1.0 - cell_fade) * keep;
    let down = toward.x * g + toward.y * side;

    // The wood's colour: dark grey to brown, fibres, lines, cracks, knot.
    let bands = cloud_noise3(vec3<f32>(u * 0.5, v * 8.0, 2.0 + board.z * 5.0));
    let brown = smoothstep(0.3, 0.8, 0.6 * cloud_noise3(vec3<f32>(u * 1.1, v * 5.0,
        board.x * 7.0)) + 0.4 * board.z);
    var wood = mix(WOOD_SILVER, WOOD_BROWN, 0.35 * brown) * (0.8 + 0.4 * bands)
        * (0.8 + 0.4 * fibres);
    wood = wood * (1.0 - 0.45 * lines);
    wood = mix(wood, WOOD_KNOT, knot);
    wood = mix(wood, WOOD_CRACK, 0.9 * crack);
    // The step at the paint's edge is shadowed and dirty.
    let in_step = (1.0 - smoothstep(0.0, PAINT_STEP, -edge)) * step(edge, 0.0) * lip_fade
        * (1.0 - cell_fade);
    wood = wood * (1.0 - 0.55 * in_step);

    // The paint left: faded and chalky where it's about to go, dirty in
    // streaks along the grain, and finely cracked along its grain lines.
    let chalk = share * clamp(likely, 0.0, 1.0) * 0.45 * (1.0 - peeled) * keep;
    let grey = vec3<f32>(aging_luminance(out.base_color));
    out.base_color = mix(out.base_color, min(mix(grey, out.base_color, 0.6) * 1.05 + 0.02,
        vec3<f32>(1.0)), 0.5 * chalk);
    let dirt = cloud_noise3(vec3<f32>(u * 2.0, v * 25.0, 17.0 + board.x * 3.0));
    out.base_color = out.base_color * (0.8 + 0.2 * dirt) * mix(vec3<f32>(1.0),
        vec3<f32>(0.92, 0.88, 0.8), share * 0.6);
    // (On one grain line in five or so, a fraction of a millimetre wide but
    // never less than a pixel, fainter as the pixel grows past it.)
    let hair_fade = 1.0 - smoothstep(0.0015, 0.005, px);
    let to_line = (0.5 - abs(fract(ring) - 0.5)) / 150.0;
    let hair_width = max(px, 0.0004);
    let hairline = (1.0 - smoothstep(0.0, hair_width, to_line)) * min(0.0004 / hair_width, 1.0)
        * step(0.84, ring_dark) * hair_fade * smoothstep(-0.4, 0.0, level);
    out.base_color = out.base_color * (1.0 - 0.4 * hairline);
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
    given: vec4<f32>,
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
    let wood_under = place.w >= 1.0 && place.w < 2.0;
    let steel_under = place.w >= 2.0;
    let seed = fract(place.w) * 251.0;
    let p = world_position + vec3<f32>(seed, 0.37 * seed, -0.71 * seed);
    let ground = select(foot, place.y, place.y > -1.0e8);
    let height = world_position.y - ground;
    let up = geometric.y;
    let wall = 1.0 - abs(up);
    // Out in the weather (1) or under a roof (0), in any weather (the rain
    // falling now says nothing of the years): the field just outside the
    // face, so a wall's two faces each read their own side.
    var open = 1.0;
    if weather_field_on() {
        // A roofed cell's sky as seen facing the face's way (a porch's
        // open sides count), as `sky_open_seen` reads it.
        weather_sky_facing = geometric;
        open = clamp(weather_exposure_at(world_position + geometric * AGING_OUT), 0.0, 1.0);
        weather_sky_facing = vec3<f32>(0.0, 1.0, 0.0);
    }
    // Where the weather can't reach, only the Weathering's `Indoors` share.
    let indoors_code = floor(place.z / AGING_INDOORS_PACK);
    let damp_height = place.z - AGING_INDOORS_PACK * indoors_code;
    let indoors = clamp(indoors_code / AGING_INDOORS_STEPS, 0.0, 1.0);
    let weathered = mix(indoors, 1.0, smoothstep(AGING_REACHED.x, AGING_REACHED.y, open));
    let shares = given * weathered;
    let grime_share = place.x * weathered;
    let low_spot = select(0.35, saturate(cavity), cavity >= 0.0);
    // Patches a few units across, and finer ones a unit or so across.
    let broad = aging_fbm(p * 0.35);
    let detail = aging_fbm(p * 1.3 + 41.0);
    let grain = cloud_noise3(p * 9.0 + 5.0);
    let metal = smoothstep(0.3, 0.7, metalness);
    let near_ground = 1.0 - smoothstep(0.0, 4.0, height);

    // Rust, on what's metal: patches, and runs down from them. Painted
    // steel rusts only where its paint gives first: at its foot, in its
    // seams and down from them.
    let rusts = select(metal, 1.0, steel_under);
    if shares.z > 0.0 && rusts > 0.0 {
        let runs = cloud_noise3(vec3<f32>(p.x * 3.0, p.y * 0.25, p.z * 3.0) + 61.0);
        var likely = 0.25 + 0.55 * low_spot + 0.45 * near_ground
            + 0.3 * open * (1.0 - max(up, 0.0)) + 0.35 * smoothstep(0.55, 0.85, runs) * wall;
        if steel_under {
            let foot_band = 1.0 - smoothstep(0.0, STEEL_FOOT, height);
            likely = 0.5 * low_spot + 0.9 * foot_band + 0.25 * smoothstep(0.6, 0.9, runs) * wall
                - 0.15;
        }
        let noise = 0.6 * detail + 0.4 * broad;
        let rust = aging_layer(shares.z * 0.85, likely, noise, 0.05) * rusts;
        let stain = aging_layer(shares.z, likely, noise, 0.2) * rusts * 0.4 * (1.0 - rust);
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
        let low = 1.0 - smoothstep(0.0, PEEL_REACH, height);
        let likely = 0.1 + 0.3 * open * wall + 0.6 * low + 0.3 * low_spot
            + 0.3 * (broad - 0.5);
        if wood_under && grain_code >= 1.0 {
            out = peeled_wood(out, shares.w, likely, keep, p, world_position, geometric, piece,
                grain_of(grain_code));
        } else {
            let flakes = aging_fbm(p * 2.6 + 7.0);
            let line = 1.0 - min(shares.w * PEEL_SHARE, 1.0);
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
        let reach = max(damp_height * (0.6 + 0.8 * broad), 0.01);
        let rising = 1.0 - smoothstep(0.35 * reach, reach, height);
        let damp = shares.y * rising * (1.0 - metal) * (0.6 + 0.4 * detail);
        out.base_color = out.base_color * mix(1.0, DAMP_DARKENING, damp);
        out.base_color = mix(out.base_color, out.base_color * vec3<f32>(0.96, 1.0, 0.93), 0.5 * damp);
        out.roughness = mix(out.roughness, max(out.roughness, 0.8), 0.3 * damp);
    }

    // Grime.
    {
        // Rain streaks a wall only under what it drips from (a sill, a
        // coping, a gutter: a floor plan's own wear decals draw those), so
        // open wall gets no more than a faint unevenness down it.
        let streak_noise = cloud_noise3(vec3<f32>(p.x * 2.2, p.y * 0.18, p.z * 2.2) + 31.0);
        let streaks = OPEN_WALL_STREAKS * smoothstep(0.45, 0.85, streak_noise) * wall
            * (0.35 + 0.65 * open);
        let splash = (1.0 - smoothstep(0.0, SPLASH_HEIGHT * (0.6 + 0.8 * detail), height)) * wall
            * open;
        let settled = 0.8 * low_spot + 0.35 * (1.0 - open) + 0.3 * max(up, 0.0);
        let grime = clamp(grime_share * (0.8 * streaks + 0.8 * splash + settled * (0.3 + 0.7 * broad)),
            0.0, 1.0) * 0.7;
        out.base_color = mix(out.base_color, out.base_color * GRIME_TINT, grime);
        out.roughness = mix(out.roughness, max(out.roughness, 0.7), 0.6 * grime);
        out.metalness = out.metalness * (1.0 - 0.5 * grime);
    }

    // Moss and lichen, over everything: thick on what faces up in the
    // rain, in tufts at a wall's foot and in its cracks.
    if shares.x > 0.0 {
        let top = smoothstep(0.35, 0.85, up) * (0.4 + 0.6 * open);
        let low = (1.0 - smoothstep(0.0, 0.5 * damp_height + 0.5, height)) * (0.4 + 0.6 * wall);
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
