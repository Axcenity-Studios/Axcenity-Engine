// Grass layers' compute pass (renderer/grass.rs, foliage plan G2): places a
// layer's tufts around the camera each frame and counts them into the
// indirect draws' arguments. Compiled after grass_field.wgsl.
//
// The ground is cut into square tiles, one workgroup each. A tile outside
// the view or past the layer's reach stops at once. The tufts stand on a
// grid anchored to the world (`dry_color.w` units between lines), one at a
// jittered spot in each cell, so they never crawl as the camera moves.
// With distance they thin out by whole levels: a cell whose numbers are
// both multiples of 2^l is of level l, and level l is drawn to twice the
// distance level l - 1 is (`GRASS_FULL` for level 0), the highest to the
// layer's farthest. A tile walks only the cells of the lowest level it
// shows, so a far tile costs no more than a near one; each tuft shrinks
// into the ground before its level's reach, so nothing pops.

@group(0) @binding(0) var<uniform> grass_field: GrassField;
// Per sample: x the ground's world Y, y how much grows there (0 to 1),
// written as -1 minus that when the cell from the sample to +X and +Z is a
// hole.
@group(0) @binding(1) var ground: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> tufts: array<Tuft>;

// `draw_indexed_indirect`'s arguments, one set per bucket.
struct DrawArgs {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}
@group(0) @binding(3) var<storage, read_write> draws: array<DrawArgs, 8>;
// How far the grass is mown at each of the ground's samples, 0 (its full
// height) to 1 (cut to nothing): one texel of 0 when none of it is.
@group(0) @binding(4) var mown: texture_2d<f32>;
// How far from the nearest part that keeps grass off (`grass_edge_in`).
@group(0) @binding(5) var edges: texture_2d<f32>;

// The highest level tufts thin to.
const TOP_LEVEL: u32 = 3u;
// The share of its height grass keeps where the ground hardly grows any.
const GRASS_THIN_HEIGHT: f32 = 0.35;
// Up to a part, a field's tufts (see `place_one`): none whose root is
// nearer than `GRASS_EDGE_FOOT_OUT` units; of those within half a sample,
// as many as this share of how far in they are left out (so at the edge
// about three in ten grow), each down to `GRASS_EDGE_LOW` of its height.
const GRASS_EDGE_FOOT_OUT: f32 = 0.03;
const GRASS_EDGE_THIN: f32 = 0.7;
const GRASS_EDGE_LOW: f32 = 0.45;
// The share of what the clumps leave out that grows between them anyway:
// x near the camera, out to `GRASS_BETWEEN_FROM.x` times the distance
// every tuft is drawn to, y from `GRASS_BETWEEN_FROM.y` times it on; how
// tall it stands there against the clumps' own; and over how much of
// the share a tuft at its edge shrinks into the ground, so none pops in
// or out as the camera moves.
const GRASS_BETWEEN: vec2<f32> = vec2<f32>(0.8, 0.15);
// From what share of the distance in `GrassField.flower_color.w` (0.9 of
// the distance every tuft is drawn to) a tuft may take the far shape, and
// over what share past that: each its own (`place_tuft`).
const GRASS_FAR_SHAPE_FROM: vec2<f32> = vec2<f32>(0.55, 0.9);
// From what share of its level's reach a tuft starts shrinking into the
// ground (`place_tuft`).
const GRASS_FADE_FROM: f32 = 0.5;
const GRASS_BETWEEN_FROM: vec2<f32> = vec2<f32>(0.4, 2.0);
const GRASS_BETWEEN_HEIGHT: f32 = 0.45;
const GRASS_BETWEEN_SHRINK: f32 = 0.06;
// Twice as many tufts out to the first of these distances (units, level
// over the ground) from the camera, thinning to the usual one a cell by
// the second: from eye height a meadow hides its ground for the first few
// metres, where one tuft a cell left the floor showing between them
// (2026-12-29). Paid for by fewer between the clumps farther off
// (`GRASS_BETWEEN`), where the ground under the grass takes its look.
// Out to about 4 m (to 5 m until 2026-12-30, which cost more than the
// grass it replaced).
const GRASS_NEAR: vec2<f32> = vec2<f32>(6.0, 11.4);
// The second near tuft for a camera up to x over the ground (units), none
// from y: a standing person's eyes are 4.9, the editor opens 8 up, where it
// cost 0.44 ms and hardly showed (2026-12-30).
const GRASS_NEAR_UP_TO: vec2<f32> = vec2<f32>(5.6, 7.6);
// The most of a layer's tufts that are flowers anywhere, so grass always
// stands among them.
const GRASS_MOST_FLOWERS: f32 = 0.65;
// Past about 20 m (x, units from the camera) and over the next 5 m (w),
// only y of the grass, weeds and brush are drawn and z of the flowers and
// seed heads, each wider for it so the ground stays as covered (by
// `GRASS_THIN_WIDEN` of the square root of what's left out). From eye
// height the grass that far off is a few pixels a tuft, and the near grass
// costs more since 2026-12-29 (`GRASS_NEAR`, finer flowers).
const GRASS_THIN_FAR: vec4<f32> = vec4<f32>(57.0, 0.5, 0.4, 15.0);
const GRASS_THIN_WIDEN: f32 = 1.0;

fn bucket_base(bucket: u32) -> u32 {
    return grass_field.bases[bucket / 4u][bucket % 4u];
}

fn bucket_capacity(bucket: u32) -> u32 {
    return grass_field.capacities[bucket / 4u][bucket % 4u];
}

// How far tufts of `level` are drawn.
fn level_reach(level: u32) -> f32 {
    if level >= TOP_LEVEL {
        return grass_field.shape.w;
    }
    return min(grass_field.tip_color.w * f32(1u << level), grass_field.shape.w);
}

// The ground at world `place`: x its world Y, y how much grows there, or
// y below 0 off the layer or over a hole.
fn ground_at(place: vec2<f32>) -> vec2<f32> {
    let grid = (place - grass_field.grid.xy) / grass_field.grid.zw;
    let last = grass_field.samples.xy - 1.0;
    if any(grid < vec2<f32>(0.0)) || any(grid > last) {
        return vec2<f32>(0.0, -1.0);
    }
    let cell = min(floor(grid), last - 1.0);
    let f = grid - cell;
    let i = vec2<i32>(cell);
    let a = textureLoad(ground, i, 0).xy;
    if a.y < -0.5 {
        return vec2<f32>(0.0, -1.0);
    }
    let b = textureLoad(ground, i + vec2<i32>(1, 0), 0).xy;
    let c = textureLoad(ground, i + vec2<i32>(0, 1), 0).xy;
    let d = textureLoad(ground, i + vec2<i32>(1, 1), 0).xy;
    // Split along the same diagonal as the terrain's triangles (from
    // (x, z + 1) to (x + 1, z), terrain/src/mesh.rs), so roots sit on the
    // drawn ground.
    var y: f32;
    if f.x + f.y <= 1.0 {
        y = a.x + (b.x - a.x) * f.x + (c.x - a.x) * f.y;
    } else {
        y = d.x + (c.x - d.x) * (1.0 - f.x) + (b.x - d.x) * (1.0 - f.y);
    }
    let grows = vec4<f32>(a.y, b.y, c.y, d.y);
    let open = select(grows, -grows - 1.0, grows < vec4<f32>(-0.5));
    let cover = mix(mix(open.x, open.y, f.x), mix(open.z, open.w, f.x), f.y);
    return vec2<f32>(y, max(cover, 0.0));
}

fn mown_at(place: vec2<f32>) -> f32 {
    return grass_mown_in(mown, place);
}

// Whether the sphere round `center` touches the view.
fn in_view(center: vec3<f32>, radius: f32) -> bool {
    for (var i = 0u; i < 6u; i += 1u) {
        let plane = grass_field.planes[i];
        if dot(plane.xyz, center) + plane.w < -radius {
            return false;
        }
    }
    return true;
}

// Whether the box from `low` to `high` touches the view (by its corner
// farthest along each plane's normal).
fn box_in_view(low: vec3<f32>, high: vec3<f32>) -> bool {
    for (var i = 0u; i < 6u; i += 1u) {
        let plane = grass_field.planes[i];
        let far = select(low, high, plane.xyz >= vec3<f32>(0.0));
        if dot(plane.xyz, far) + plane.w < 0.0 {
            return false;
        }
    }
    return true;
}

// Which kind of tuft grows at `place`, from `pick` (0 to 1): the layer's
// shares of each, gathered into the patches each grows in.
fn kind_at(place: vec2<f32>, pick: f32, dryness: f32) -> u32 {
    let shares = grass_field.species;
    let seed = grass_seed();
    // Weeds come up in loose patches, flowers in drifts, dead brush where
    // it's dry and in its own patches, seed heads anywhere.
    let weeds = shares.x * (0.25 + 1.5 * smoothstep(0.35, 0.75, grass_noise2(place / 7.0, seed + 3u)));
    // A layer with many flowers (a flowering meadow) has them all over,
    // thicker in its drifts, which cover more of it, and never more than
    // `GRASS_MOST_FLOWERS` of the tufts; one with a few, only in its
    // drifts (by the share's square, so a few are as they were until later
    // on 2026-12-29, when every layer's were mostly in drifts and a meadow
    // showed few).
    let many = shares.y * shares.y;
    let drift = smoothstep(0.55 - 0.3 * many, 0.85 - 0.2 * many,
        grass_noise2(place / 5.0, seed + 5u));
    let flowers = min(shares.y * (0.1 + 0.5 * many + (2.4 - 1.6 * many) * drift),
        GRASS_MOST_FLOWERS);
    let heads = shares.z * (0.5 + grass_noise(place / 9.0, seed + 6u));
    let dead = shares.w * (0.2 + 1.8 * smoothstep(0.45, 0.8, grass_noise2(place / 11.0, seed + 7u)))
        * (0.5 + dryness);
    // Their shares of the tufts, at most all of them between them.
    let scale = 0.85 / max(weeds + flowers + heads + dead, 0.85);
    var edge = weeds * scale;
    if pick < edge {
        return KIND_WEED;
    }
    edge += (flowers + heads) * scale;
    if pick < edge {
        return KIND_STALK;
    }
    edge += dead * scale;
    if pick < edge {
        return KIND_DEAD;
    }
    return KIND_GRASS;
}

// A cell's tufts: one, and near the camera where the grass is mown to a
// lawn (`grass_lawn`), up to `GRASS_LAWN_TUFTS`, more of them the more of
// a lawn it is, each in its own quarter of the cell so they spread evenly.
fn place_tuft(cell: vec2<i32>, step: f32) {
    let word = grass_cell_word(cell, grass_seed());
    // Its level: how many times both of its cell's numbers halve evenly.
    let level = min(u32(min(countTrailingZeros(cell.x), countTrailingZeros(cell.y))), TOP_LEVEL);
    let corner = vec2<f32>(cell) * step;
    var lawn = 0.0;
    if level == 0u {
        lawn = grass_lawn(max(mown_at(corner), mown_at(corner + step)));
    }
    place_one(cell, step, word, level, 0.0, select(-1, 0, lawn > 0.0), 1.0);
    if lawn <= 0.0 {
        // Close to the camera, a second tuft in the cell (`GRASS_NEAR`).
        let middle = (vec2<f32>(cell) + 0.5) * step;
        var near = 1.0 - smoothstep(GRASS_NEAR.x, GRASS_NEAR.y,
            distance(middle, grass_field.eye.xz));
        // Only for a camera standing in the grass: from over it the second
        // tuft hardly shows (`GRASS_NEAR_UP_TO`).
        if near > 0.0 {
            let under = ground_at(middle);
            if under.y > 0.0 {
                near *= 1.0 - smoothstep(GRASS_NEAR_UP_TO.x, GRASS_NEAR_UP_TO.y,
                    grass_field.eye.y - under.x);
            }
        }
        // Each grows from the ground as the camera nears, none pops in.
        let pick = grass_unit(grass_pcg(word + 31u));
        if pick < near {
            place_one(cell, step, grass_pcg(word + 104729u), 0u, 0.0, -1,
                smoothstep(0.0, 1.0, (near - pick) / GRASS_BETWEEN_SHRINK));
        }
        return;
    }
    for (var extra = 1u; extra < GRASS_LAWN_TUFTS; extra += 1u) {
        place_one(cell, step, grass_pcg(word + 7919u * extra), 0u, lawn, i32(extra), 1.0);
    }
}

// One of a cell's tufts, from its own `word`, in its `quarter` of the cell
// (0 to 3), or anywhere at -1. An extra lawn tuft (`lawn` above 0,
// `place_tuft`) grows only where it's as much of a lawn. `keep` (0 to 1)
// is how much of its height it has.
fn place_one(cell: vec2<i32>, step: f32, word: u32, level: u32, lawn: f32, quarter: i32,
    keep: f32) {
    let seed = grass_seed();
    let h = grass_hash4(word);
    // Anywhere in the block of cells its level stands for, so the tufts
    // left far off don't line up in rows.
    var spot = h.xy * f32(1u << level);
    if quarter >= 0 {
        let q = vec2<f32>(f32(quarter % 2), f32(quarter / 2));
        spot = (q + 0.15 + 0.7 * h.xy) * 0.5;
    }
    let place = (vec2<f32>(cell) + spot) * step;
    let groundy = ground_at(place);
    if groundy.y <= 0.0 {
        return;
    }
    let cut = mown_at(place);
    let lawned = grass_lawn(cut);
    // Not under a part: a lawn's tufts up to its very edge (`vs_grass`
    // takes off any blade whose foot would be under it). A field's, which
    // spread and lean wider, come in over the last half sample before it
    // fewer and shorter the nearer, at uneven distances (`GRASS_EDGE_THIN`,
    // `GRASS_EDGE_LOW`), so the grass follows the edge in between a tree's
    // roots or a table's legs. Until 2026-12-29 none grew there: an even
    // bare ring round every trunk, like a cut-out disc.
    let clear = mix(0.5 * max(grass_field.grid.z, grass_field.grid.w), 0.0, lawned);
    let edge_at = grass_edge_in(edges, place);
    let by_edge = select(1.0, saturate(edge_at / max(clear, 1e-4)), clear > 0.0);
    if edge_at < GRASS_EDGE_FOOT_OUT
        || by_edge < GRASS_EDGE_THIN * grass_unit(grass_pcg(word + 37u)) {
        return;
    }
    let root = vec3<f32>(place.x, groundy.x, place.y);
    let distance = length(root - grass_field.eye.xyz);
    let reach = level_reach(level);
    if distance >= reach {
        return;
    }
    // A lawn's blades sink into its ground farther off (`GRASS_LAWN_BLADES`),
    // where they've taken on its colour (grass.wgsl's `GRASS_LAWN_MATCH`)
    // and its turf's grain carries it: past there each blade left stood as
    // a dark speck on the smooth lawn, from eye height and from above.
    let lawn_blades = 1.0 - lawned * smoothstep(GRASS_LAWN_BLADES.x, GRASS_LAWN_BLADES.y, distance);
    if lawn_blades <= 0.0 {
        return;
    }
    // Fewer of the extra ones farther off, so the lawn thins out smoothly
    // to the field's one tuft a cell.
    if lawn > 0.0 && grass_unit(grass_pcg(word + 13u)) >= lawned * grass_lawn_near(distance) {
        return;
    }
    // Where the ground is patchy: bare spots and thick ones.
    let clumping = grass_field.form.x;
    let clump = grass_noise2(place / max(grass_field.form.y, 0.5), seed);
    // A lawn grows evenly, with no clumps or bare spots.
    let patchy = mix(mix(1.0, smoothstep(0.28, 0.62, clump), clumping), 1.0, lawned);
    // Between the clumps short grass still grows (`GRASS_BETWEEN` of what
    // the clumps leave out, at `GRASS_BETWEEN_HEIGHT` of their height),
    // except in beds (a marsh's reeds stand in clumps on bare mud). Until
    // 2026-12-29 nothing grew there: a new project's Lowland Forest was
    // tufts standing on bare dirt (Paul's picture). More of it near the
    // camera, where bare ground between clumps shows most, and less far
    // off, where the ground under the grass takes on its colour and litter
    // (terrain.wgsl's `under_grass`) and each tuft left is wider: about as
    // many tufts in all as with half everywhere.
    let beds = smoothstep(0.7, 0.87, clumping);
    let full = grass_field.tip_color.w;
    let between = mix(GRASS_BETWEEN.x, GRASS_BETWEEN.y,
        smoothstep(GRASS_BETWEEN_FROM.x * full, GRASS_BETWEEN_FROM.y * full, distance));
    let kept = mix(patchy, 1.0, between * (1.0 - beds));
    let grows = groundy.y * kept;
    if h.z >= grows {
        return;
    }
    let dryness = grass_dryness_at(place);
    var kind = kind_at(place, h.w, dryness);
    // And only grass: mowing takes the weeds, flowers and seed heads.
    if grass_unit(grass_pcg(word + 53u)) < lawned {
        kind = KIND_GRASS;
    }
    let tuft_seed = grass_pcg(word + 41u) & TUFT_SEED_MASK;
    // Fewer far off (`GRASS_THIN_FAR`), each its own way.
    let thin_t = smoothstep(GRASS_THIN_FAR.x, GRASS_THIN_FAR.x + GRASS_THIN_FAR.w, distance);
    let keep_far = mix(1.0, select(GRASS_THIN_FAR.y, GRASS_THIN_FAR.z, kind == KIND_STALK),
        thin_t);
    if grass_unit(grass_pcg(word + 61u)) >= keep_far {
        return;
    }
    // Lower where the ground grows less of it (thin at a layer's edge, on
    // a slope near its steepest): from GRASS_THIN_HEIGHT of its height
    // where hardly any grows to all of it where it grows fully. And as
    // short as it's mown (a farm track's middle strip); none where it's
    // cut to nothing.
    let low = mix(GRASS_THIN_HEIGHT, 1.0, smoothstep(0.0, 1.0, groundy.y))
        * mix(GRASS_BETWEEN_HEIGHT, 1.0, smoothstep(0.0, 1.0, patchy))
        * smoothstep(0.0, 1.0, (grows - h.z) / GRASS_BETWEEN_SHRINK)
        * mix(GRASS_EDGE_LOW, 1.0, by_edge)
        * (1.0 - cut) * keep * lawn_blades;
    if low <= 0.01 {
        return;
    }
    let tall = grass_tall(place, tuft_seed) * low;
    let height = grass_field.shape.x * tall;
    // Shrinks into the ground over the last half of its reach
    // (`GRASS_FADE_FROM`; kept as a share of its height, so lower where the
    // ground is thin). Over the last fifth (until later on 2026-12-29) three
    // of four tufts went within 2 or 3 m where the first level ends, and at
    // eye height the tall grass round the camera ended in a curved edge
    // about 12 m out, past which sparse tufts stood on lighter ground.
    let fade = (1.0 - smoothstep(GRASS_FADE_FROM * reach, reach, distance)) * low;
    // Wider the more tufts round it have thinned out: each level leaves a
    // quarter of the tufts, and each is spread by 2^(`reach.x`) to cover
    // some of what the four did (0.9 at Ultra keeps about 87% of the cover
    // a level, 0.75 at Medium about 70%, which every preset drew until
    // 2026-12-04).
    let thinned = clamp(log2(max(distance, grass_field.tip_color.w) / grass_field.tip_color.w),
        0.0, f32(TOP_LEVEL));
    let widen = exp2(grass_field.reach.x * thinned)
        * mix(1.0, inverseSqrt(max(keep_far, 0.05)), GRASS_THIN_WIDEN);
    // A flower's stem stands up to 2.1 times the tuft's height.
    let up = select(2.2, 1.0, kind == KIND_GRASS || kind == KIND_DEAD);
    let center = root + vec3<f32>(0.0, 0.5 * height * up, 0.0);
    let radius = height * (0.75 + grass_field.form.z) * widen + 0.3 * height;
    if !in_view(center, radius) {
        return;
    }
    // Each tuft takes the far shape at its own distance, over a wide band
    // (`GRASS_FAR_SHAPE_FROM`): over a narrow one (±15%, until later on
    // 2026-12-29) there was a curved edge at eye height about 11 m out,
    // past which the grass was lighter.
    let far = distance > grass_field.flower_color.w * (GRASS_FAR_SHAPE_FROM.x
        + GRASS_FAR_SHAPE_FROM.y * grass_unit(grass_pcg(word + 29u)));
    let bucket = kind * 2u + select(0u, 1u, far);
    let slot = atomicAdd(&draws[bucket].instance_count, 1u);
    if slot < bucket_capacity(bucket) {
        tufts[bucket_base(bucket) + slot] = Tuft(root,
            pack_tuft(kind, far, fade, widen, grows, tuft_seed));
    }
}

@compute @workgroup_size(64)
fn grass_place(@builtin(workgroup_id) tile_id: vec3<u32>,
    @builtin(local_invocation_index) lane: u32) {
    let size = grass_field.eye.w;
    let tile = vec2<i32>(grass_field.tiles.xy) + vec2<i32>(tile_id.xy);
    let low = vec2<f32>(tile) * size;
    let high = low + size;
    let eye = grass_field.eye.xyz;
    let ground_low = grass_field.samples.z;
    let ground_high = grass_field.samples.w;
    let nearest = vec3<f32>(clamp(eye.x, low.x, high.x), clamp(eye.y, ground_low, ground_high),
        clamp(eye.z, low.y, high.y));
    let tile_distance = length(nearest - eye);
    if tile_distance >= grass_field.shape.w {
        return;
    }
    let tallest = grass_field.shape.x * 2.6;
    let margin = tallest;
    if !box_in_view(vec3<f32>(low.x - margin, ground_low, low.y - margin),
        vec3<f32>(high.x + margin, ground_high + tallest, high.y + margin)) {
        return;
    }
    let step = grass_field.dry_color.w;
    let full = grass_field.tip_color.w;
    // The lowest level any of the tile's tufts is drawn at.
    let level = u32(clamp(ceil(log2(max(tile_distance, full) / full)), 0.0, f32(TOP_LEVEL)));
    let stride = 1 << level;
    // The cells whose corner is in the tile, so tiles share none.
    let first = vec2<i32>(ceil(low / step));
    let end = vec2<i32>(ceil(high / step));
    // The first multiple of the stride at or after `first` (arithmetic
    // shifts round down, also below 0).
    let start = ((first + vec2<i32>(stride - 1)) >> vec2<u32>(level)) << vec2<u32>(level);
    let counts = max((end - start + vec2<i32>(stride - 1)) / vec2<i32>(stride), vec2<i32>(0));
    let total = u32(counts.x * counts.y);
    for (var i = lane; i < total; i += 64u) {
        let at = vec2<i32>(i32(i % u32(counts.x)), i32(i / u32(counts.x)));
        place_tuft(start + at * stride, step);
    }
}

// Caps each bucket's count at what it holds, after placing.
@compute @workgroup_size(8)
fn grass_cap(@builtin(local_invocation_index) bucket: u32) {
    let count = atomicLoad(&draws[bucket].instance_count);
    atomicStore(&draws[bucket].instance_count, min(count, bucket_capacity(bucket)));
}
