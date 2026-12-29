// Fog (graphics Phase 25), shared by the scene's shaders (after `sky.wgsl`,
// before `lighting.wgsl`), the sprites' and the volumetric fog's. No
// bindings: each caller passes in its own copy of the fog. See `Fog` in
// draw_list.rs and renderer/fog.rs, whose `FogRaw` matches `Fog` here.
// Colors are linear light.
//
// The boxes of dust are the exception: they are read one at a time through
// `fog_dust(i)`, which whoever includes this file defines over its own
// uniform (lighting.wgsl's `frame.fog`, sprite.wgsl's `sprites.fog`). Never
// index `dust` on a `Fog` passed by value (`fog.dust[i]` with `fog` an
// argument): that copies all eight boxes for every box looked at, on every
// pixel, and cost 50 ms of GPU time a box at 2560 x 1440 on an RX 9070 XT
// under radv (docs/rendering/performance.md, "Fog boxes read one at a
// time").
//
// The distance haze's light around the horizon (`air`) is read the same
// way, through `fog_air(i)`.

// How far away the sky is taken to be, in units. Must match
// `Fog::SKY_DISTANCE` in draw_list.rs.
const FOG_SKY_DISTANCE: f32 = 5000.0;

// How open to the sky the air must be (its share of the sky, by the weather
// field) for the world's fog in it to be whole (`open_air`).
const OPEN_AIR_FULL: f32 = 0.25;

// How much of the world's fog fills air `open` to the sky (0 to 1): whole
// where a quarter of the sky or more reaches it, under a porch, a bridge or
// a tunnel's mouth (the street's own air, which mixes in under them), thinning
// in step below that, none where none of the sky reaches (a sealed tunnel or
// station). The light it scatters there is held to `open` as well: the sky
// and the sun reach it only that far. So a tunnel's fog thins over its first
// tens of units, and stepping through a doorway there's no edge.
fn open_air(open: f32) -> f32 {
    return clamp(open / OPEN_AIR_FULL, 0.0, 1.0);
}

struct Fog {
    // rgb: the fog's own light, w: 1 while any fog is drawn.
    color: vec4<f32>,
    // x: where distance fog starts, y: where it's whole, in units (y is
    // huge without it), z: how much of the lamps' light height fog
    // scatters (the share of the sun's in `sun`), w: 1 while the volumetric
    // fog scatters height fog's own light within its reach, by how open the
    // air is there, in place of this.
    distance: vec4<f32>,
    // x: how much light height fog takes away per unit at and below its
    // height (0 without it), y: that height, z: how many units above it the
    // fog thins by e, w: how far the volumetric fog reaches (0 while it's
    // off), within which it scatters the sun's light in place of this.
    height: vec4<f32>,
    // rgb: the sun's light the height fog scatters, w: how much of it goes
    // forward (Henyey-Greenstein g).
    sun: vec4<f32>,
    // xyz: toward the sun, w: how many units from the camera height fog
    // starts (the way nearer is clear of it).
    sun_direction: vec4<f32>,
    // x: how many of `dust` are drawn, y: where the ray traced air (LE3,
    // ray_shadows.wgsl's `cs_air`) starts in `ray_shadow_mask`, in u32s
    // (0 while the air isn't traced), z: the volumetric fog's turn, which
    // shifts the points each cell is looked at each frame
    // (volumetric_fog.wgsl's `cell_shift`; 0: not shifted).
    dust_count: vec4<u32>,
    // Boxes of dust, mist or haze (FogEffects with a Density, or marked
    // Interior), in the order they apply: lowest priority first.
    dust: array<DustBox, MAX_DUST>,
    // The distance haze (aerial perspective, RP6): the sky just above the
    // horizon each eighth of the way round from +X toward +Z (rgb)...
    air: array<vec4<f32>, AIR_DIRECTIONS>,
    // ...and how much of each color the air takes away per unit, w: 1 while
    // it's drawn (with an atmosphere, fog or none).
    air_extinction: vec4<f32>,
}

// How many ways around the horizon the air's light is kept. Must match
// `AIR_DIRECTIONS` in renderer/atmosphere_sky.rs.
const AIR_DIRECTIONS: u32 = 8u;

// The most boxes of dust drawn at once. Must match `MAX_DUST_BOXES` in
// draw_list.rs.
const MAX_DUST: u32 = 8u;

// One box of dust. Must match `DustRaw` in renderer/fog.rs.
struct DustBox {
    // x: how much light it takes away per unit inside (0 for none), y: how
    // much of its light goes forward (g), z: the units over which it thins
    // to none across the box's faces, w: the units above its bottom over
    // which it thins by e (0: the same all the way up).
    params: vec4<f32>,
    // rgb: how much of the light it takes away it scatters, w: 1 for an
    // interior, which clears the air outside it (the world's fog and the
    // boxes before it) from inside it.
    color: vec4<f32>,
    // rgb: the sun's light it scatters.
    sun: vec4<f32>,
    // rgb: the sky's light it scatters with nothing in the way, where the
    // volumetric fog (which lights it by the light around it) doesn't reach.
    ambient: vec4<f32>,
    // The rows of the world to the box's own space (units, its middle at
    // 0), and xyz: half its size.
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
    extent: vec4<f32>,
}

fn dust_local(b: DustBox, p: vec3<f32>) -> vec3<f32> {
    let q = vec4<f32>(p, 1.0);
    return vec3<f32>(dot(b.x, q), dot(b.y, q), dot(b.z, q));
}

// How far inside box `b` `p` is: whole inside, thinning to none across its
// faces (half the edge outside them, half inside, so the box's own size is
// right on average).
fn dust_inside(b: DustBox, p: vec3<f32>) -> f32 {
    let local = dust_local(b, p);
    let half_size = b.extent.xyz;
    let inside = min(min(half_size.x - abs(local.x), half_size.y - abs(local.y)), half_size.z - abs(local.z));
    if b.params.z <= 0.0 {
        return select(0.0, 1.0, inside > 0.0);
    }
    return saturate(inside / b.params.z + 0.5);
}

// How much of box `b`'s density is at `p`: `dust_inside`, thinned with
// height above its bottom by its falloff.
fn dust_share(b: DustBox, p: vec3<f32>) -> f32 {
    let inside = dust_inside(b, p);
    if b.params.w <= 0.0 || inside <= 0.0 {
        return inside;
    }
    let above = dust_local(b, p).y + b.extent.y;
    return inside * exp(-max(above, 0.0) / b.params.w);
}

// The air of the boxes at a point.
struct DustAt {
    // How much light the boxes take away per unit.
    density: f32,
    // How much of the world's own fog is left (interiors clear it).
    keep: f32,
    // The light they scatter per unit of light around (density × color).
    scatter: vec3<f32>,
    // The sun's light they scatter toward a viewer looking along `dir`.
    sun: vec3<f32>,
}

// The boxes' air at `p`, seen looking along `dir`. Each in order: an
// interior clears what came before it (the world's fog and lower boxes)
// by how far inside it `p` is, then adds its own.
fn dust_at(fog: Fog, p: vec3<f32>, dir: vec3<f32>) -> DustAt {
    var at = DustAt(0.0, 1.0, vec3<f32>(0.0), vec3<f32>(0.0));
    let count = min(fog.dust_count.x, MAX_DUST);
    for (var i = 0u; i < count; i++) {
        let b = fog_dust(i);
        if b.color.w > 0.5 {
            let clear = 1.0 - dust_inside(b, p);
            at.keep *= clear;
            at.density *= clear;
            at.scatter *= clear;
            at.sun *= clear;
        }
        if b.params.x <= 0.0 {
            continue;
        }
        let density = b.params.x * dust_share(b, p);
        if density <= 0.0 {
            continue;
        }
        at.density += density;
        at.scatter += density * b.color.rgb;
        at.sun += density * b.sun.rgb * fog_phase(dir, fog.sun_direction.xyz, b.params.y);
    }
    return at;
}

// Where the way from `eye` along `dir` (normalized) enters and leaves box
// `b`, in units along it, up to `distance` (x > y: it misses).
fn dust_span(b: DustBox, eye: vec3<f32>, dir: vec3<f32>, distance: f32) -> vec2<f32> {
    let start = dust_local(b, eye);
    let way = vec3<f32>(dot(b.x.xyz, dir), dot(b.y.xyz, dir), dot(b.z.xyz, dir));
    // A way along a face's plane would divide by 0: nudge it off.
    let safe = select(way, vec3<f32>(1e-6), abs(way) < vec3<f32>(1e-6));
    let half_size = b.extent.xyz + vec3<f32>(b.params.z * 0.5);
    let near = (-half_size - start) / safe;
    let far = (half_size - start) / safe;
    let enter = max(max(min(near.x, far.x), min(near.y, far.y)), min(near.z, far.z));
    let leave = min(min(max(near.x, far.x), max(near.y, far.y)), max(near.z, far.z));
    return vec2<f32>(max(enter, 0.0), min(leave, distance));
}

// How much of the light arriving along `toward_light` is scattered toward
// a viewer looking along `view` (Henyey-Greenstein, over 4π): `g` near 1
// sends most of it straight on.
fn fog_phase(view: vec3<f32>, toward_light: vec3<f32>, g: f32) -> f32 {
    let cos_theta = dot(view, toward_light);
    let g2 = g * g;
    let denominator = max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4);
    return (1.0 - g2) / (4.0 * 3.14159265 * denominator * sqrt(denominator));
}

// The height fog's density at height `y`, as a share of its densest.
fn fog_thickness(fog: Fog, y: f32) -> f32 {
    return exp(-max(y - fog.height.y, 0.0) / max(fog.height.z, 0.001));
}

// How much height fog there is below `y` (a column of it, as `y` grows):
// so the fog between two heights is the difference.
fn fog_column(fog: Fog, y: f32) -> f32 {
    let base = fog.height.y;
    let falloff = max(fog.height.z, 0.001);
    return min(y, base) + falloff * (1.0 - exp(-max(y - base, 0.0) / falloff));
}

// How much of the light from `distance` units along `dir` (normalized)
// from `eye` gets through the fog: 1 in clear air, toward 0 in thick fog.
fn fog_transmittance(fog: Fog, eye: vec3<f32>, dir: vec3<f32>, distance: f32) -> f32 {
    var through = 1.0;
    // Height fog: its density, which changes only with height, taken along
    // the way from where it starts. Nearly level, the density halfway
    // stands for the rest.
    let start = min(fog.sun_direction.w, distance);
    let way = distance - start;
    if fog.height.x > 0.0 && way > 0.0 {
        let begin = eye.y + dir.y * start;
        let rise = dir.y * way;
        var mean: f32;
        if abs(rise) < 0.01 * max(fog.height.z, 0.001) {
            mean = fog_thickness(fog, begin + 0.5 * rise);
        } else {
            mean = (fog_column(fog, begin + rise) - fog_column(fog, begin)) / rise;
        }
        through = exp(-fog.height.x * max(mean, 0.0) * way);
    }
    // Distance fog: straight from its start to its end.
    let span = max(fog.distance.y - fog.distance.x, 0.001);
    return through * (1.0 - clamp((distance - fog.distance.x) / span, 0.0, 1.0));
}

// The light reaching `eye` from a surface at `position` that gives `color`:
// some of it lost to the fog and dust on the way, with the fog's own light,
// the sun's and the dust's scattered in its place. Within the volumetric
// fog's reach, its grid scatters the sun's light there (with its shadows),
// height fog's own light (by how open the air is) and the dust's, so those
// are left out here.
fn fogged(fog: Fog, eye: vec3<f32>, position: vec3<f32>, color: vec3<f32>) -> vec3<f32> {
    return fogged_open(fog, eye, position, color, 1.0);
}

// `fogged`, with the world's fog and distance haze only `open_air(open)` as
// thick and `open` (0 to 1) as lit: `open` is how open to the sky the way
// is (`haze_open`). Both are the open air's: inside a sealed tunnel
// or station there's none of either, neither the light they scatter nor
// what they take away. The boxes of dust (a mist placed inside) take light
// away all the same; only their flat light, the open sky's and the sun's
// with nothing in the way, is held to `open`. Until 2026-12-28 only the
// light was (since 2026-12-24) and a sealed station's far end went on
// fading, into the dark, as thick as outside.
fn fogged_open(fog: Fog, eye: vec3<f32>, position: vec3<f32>, color: vec3<f32>, open: f32) -> vec3<f32> {
    if fog.color.w == 0.0 && fog.air_extinction.w < 0.5 {
        return color;
    }
    let to = position - eye;
    let distance = length(to);
    let dir = to / max(distance, 1e-4);
    let hazed = air_hazed_open(fog, dir, distance, color, open);
    if fog.color.w == 0.0 {
        return hazed;
    }
    return fogged_along_open(fog, eye, dir, distance, hazed, open);
}

// The sky's light just above the horizon looking along `dir`, between the
// eighths of the way round it was looked at.
fn air_light(dir: vec3<f32>) -> vec3<f32> {
    let turn = atan2(dir.z, dir.x) / 6.28318531 * f32(AIR_DIRECTIONS);
    let below = floor(turn);
    let first = u32(i32(below) + i32(AIR_DIRECTIONS)) % AIR_DIRECTIONS;
    let second = (first + 1u) % AIR_DIRECTIONS;
    // Read through `fog_air`, as the boxes are through `fog_dust`: indexing
    // the array on `fog`, a value, would copy all eight on every pixel.
    return mix(fog_air(first), fog_air(second), turn - below);
}

// Aerial perspective (RP6): the light from `distance` units along `dir`
// that the air between takes away, each color by its own amount (blue
// most), made up by the air's own light, which a long way through it is
// the sky just above the horizon that way. So far things turn bluer and
// paler and, far enough, melt into the sky behind them. Unlike the height
// fog it's in the sky's own colors, through the air's own thickness.
fn air_hazed(fog: Fog, dir: vec3<f32>, distance: f32, color: vec3<f32>) -> vec3<f32> {
    return air_hazed_open(fog, dir, distance, color, 1.0);
}

// `air_hazed` through air only `open` as thick (`fogged_open`).
fn air_hazed_open(fog: Fog, dir: vec3<f32>, distance: f32, color: vec3<f32>, open: f32) -> vec3<f32> {
    if fog.air_extinction.w < 0.5 {
        return color;
    }
    let through = mix(vec3<f32>(1.0), exp(-fog.air_extinction.rgb * distance), open_air(open));
    return color * through + air_light(dir) * (1.0 - through) * open;
}

// `fogged` for what's `distance` units along `dir` (normalized) from `eye`.
fn fogged_along(fog: Fog, eye: vec3<f32>, dir: vec3<f32>, distance: f32, color: vec3<f32>) -> vec3<f32> {
    return fogged_along_open(fog, eye, dir, distance, color, 1.0);
}

// `fogged_along` with the world's fog only `open` as thick (`fogged_open`).
fn fogged_along_open(fog: Fog, eye: vec3<f32>, dir: vec3<f32>, distance: f32, color: vec3<f32>,
    open: f32) -> vec3<f32> {
    if fog.color.w == 0.0 {
        return color;
    }
    // The fog `fill` as thick takes away what its transmittance's `mix`
    // toward 1 says, and scatters in less with it; and what it scatters is
    // lit only `open` as much (`open_air`).
    let fill = open_air(open);
    let through = mix(1.0, fog_transmittance(fog, eye, dir, distance), fill);
    let reach = min(fog.height.w, distance);
    let near = select(1.0, mix(1.0, fog_transmittance(fog, eye, dir, reach), fill), reach > 0.0);
    var light = fog.color.rgb * max(select(1.0, near, fog.distance.w > 0.5) - through, 0.0);
    if any(fog.sun.rgb > vec3<f32>(0.0)) {
        light += fog.sun.rgb * fog_phase(dir, fog.sun_direction.xyz, fog.sun.w) * max(near - through, 0.0);
    }
    light *= open;
    // Interiors clear the world's fog along the way inside them: what was
    // lost there is given back, taking the fog as even along the way.
    let count = min(fog.dust_count.x, MAX_DUST);
    var cleared = 0.0;
    for (var i = 0u; i < count; i++) {
        let b = fog_dust(i);
        if b.color.w > 0.5 {
            let span = dust_span(b, eye, dir, distance);
            if span.y > span.x {
                cleared += (span.y - span.x) / max(distance, 1e-4)
                    * dust_inside(b, eye + dir * (0.5 * (span.x + span.y)));
            }
        }
    }
    var seen = color * through + light;
    if cleared > 0.0 && through < 1.0 {
        let kept = pow(max(through, 1e-4), 1.0 - min(cleared, 1.0));
        seen = color * kept + light * (1.0 - kept) / (1.0 - through);
    }
    // The boxes of dust, taken as nearer than the rest of the fog (a room's
    // air, around the camera, in front of the world outside).
    for (var i = 0u; i < count; i++) {
        let b = fog_dust(i);
        if b.params.x <= 0.0 {
            continue;
        }
        let span = dust_span(b, eye, dir, distance);
        if span.y <= span.x {
            continue;
        }
        // Its density halfway along the way through it stands for the rest.
        let middle = eye + dir * (0.5 * (span.x + span.y));
        let dust_through = exp(-b.params.x * dust_share(b, middle) * (span.y - span.x));
        seen *= dust_through;
        // Past the volumetric fog's reach (all of it, while that's off),
        // its light is flat: the open sky's and the sun's with nothing in
        // the way.
        let beyond = clamp((span.y - max(span.x, fog.height.w)) / (span.y - span.x), 0.0, 1.0);
        if beyond > 0.0 {
            let sun = b.sun.rgb * fog_phase(dir, fog.sun_direction.xyz, b.params.y);
            seen += (b.ambient.rgb + sun) * (1.0 - dust_through) * beyond * open;
        }
    }
    return seen;
}
