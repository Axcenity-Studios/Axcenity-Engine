// A grass layer as both of its shaders see it (renderer/grass.rs): the
// compute pass that places its tufts (grass_place.wgsl) and the scene's
// grass pipelines that draw them (grass.wgsl). Also their shared hashes and
// noise, so the drawing works out the same things from a tuft's place as
// the placing did.

// Must match `FieldUniform` in renderer/grass.rs.
struct GrassField {
    // xy: the world X and Z of sample (0, 0); zw: units between samples.
    grid: vec4<f32>,
    // xy: samples along X and Z; zw: the lowest and highest ground (world Y).
    samples: vec4<f32>,
    // Tuft height and blade width (units), tufts a square unit, the
    // farthest a tuft is drawn (units).
    shape: vec4<f32>,
    // Clumping (0 to 1), clump size (units), lean (0 to 1), curvature (0 to 1).
    form: vec4<f32>,
    // Wind response, colour variation, dryness (each 0 to 1), how much
    // light comes through a blade.
    look: vec4<f32>,
    // Shares of broadleaf weeds, flowers, seed heads and dead brush (0 to 1).
    species: vec4<f32>,
    // Linear colours; root's w is the seed (a whole number), tip's the
    // distance every tuft is drawn to (`GRASS_FULL`), dry's the units
    // between the tufts' grid lines, flower's the distance the near shapes
    // are drawn to.
    root_color: vec4<f32>,
    tip_color: vec4<f32>,
    dry_color: vec4<f32>,
    flower_color: vec4<f32>,
    // The camera, and w: units a side of a tile (one workgroup).
    eye: vec4<f32>,
    // The first tile (world tile numbers along X and Z) and how many along each.
    tiles: vec4<f32>,
    // x: how much wider (a power of 2) a tuft spreads for each level the
    // tufts round it have thinned (the Grass Detail setting's,
    // `GrassDetail::reach`); y and z: the time of year's dry and fresh
    // (`Season::uniform`, `seasoned_grass` in grass.wgsl); w: nothing yet.
    reach: vec4<f32>,
    // The view's planes (unit normal and offset; inside is >= 0).
    planes: array<vec4<f32>, 6>,
    // Each bucket's first tuft and how many it holds (see `BUCKETS`).
    bases: array<vec4<u32>, 2>,
    capacities: array<vec4<u32>, 2>,
}

// What a placed tuft is: where its root is, then its kind, detail, fade,
// width and seed packed in one word (`pack_tuft`).
struct Tuft {
    root: vec3<f32>,
    packed: u32,
}

// Kinds of tuft. Each is drawn near (more blades, more bends) and far.
const KIND_GRASS: u32 = 0u;
const KIND_WEED: u32 = 1u;
const KIND_STALK: u32 = 2u;
const KIND_DEAD: u32 = 3u;

// A tuft's packed word: kind (2 bits), far (1 bit), fade (8 bits: how much
// of its size it has, 0 to 1), widen (5 bits: 1 + x/4, how much wider it
// spreads to cover for the tufts thinned out round it), fill (4 bits: how
// full the grass is where it stands, 0 to 1, `place_tuft`), seed
// (`TUFT_SEED_BITS`).
const TUFT_SEED_BITS: u32 = 12u;
const TUFT_SEED_MASK: u32 = 0xfffu;
fn pack_tuft(kind: u32, far: bool, fade: f32, widen: f32, fill: f32, seed: u32) -> u32 {
    let f = u32(clamp(fade, 0.0, 1.0) * 255.0 + 0.5);
    let w = u32(clamp((widen - 1.0) * 4.0 + 0.5, 0.0, 31.0));
    let full = u32(clamp(fill, 0.0, 1.0) * 15.0 + 0.5);
    return kind | (select(0u, 1u, far) << 2u) | (f << 3u) | (w << 11u) | (full << 16u)
        | ((seed & TUFT_SEED_MASK) << (32u - TUFT_SEED_BITS));
}

fn tuft_kind(packed: u32) -> u32 {
    return packed & 3u;
}

fn tuft_far(packed: u32) -> bool {
    return ((packed >> 2u) & 1u) == 1u;
}

fn tuft_fade(packed: u32) -> f32 {
    return f32((packed >> 3u) & 255u) / 255.0;
}

fn tuft_widen(packed: u32) -> f32 {
    return 1.0 + f32((packed >> 11u) & 31u) / 4.0;
}

fn tuft_fill(packed: u32) -> f32 {
    return f32((packed >> 16u) & 15u) / 15.0;
}

fn tuft_seed(packed: u32) -> u32 {
    return packed >> (32u - TUFT_SEED_BITS);
}

// PCG's output step: a well-mixed word from any word.
fn grass_pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// A word from a grid cell and the layer's seed.
fn grass_cell_word(cell: vec2<i32>, seed: u32) -> u32 {
    return grass_pcg(bitcast<u32>(cell.x) ^ grass_pcg(bitcast<u32>(cell.y) ^ grass_pcg(seed)));
}

// 0 to 1 from a word.
fn grass_unit(word: u32) -> f32 {
    return f32(word >> 8u) / 16777216.0;
}

// Four numbers from 0 to 1 from a word.
fn grass_hash4(word: u32) -> vec4<f32> {
    let a = grass_pcg(word);
    let b = grass_pcg(a);
    let c = grass_pcg(b);
    let d = grass_pcg(c);
    return vec4<f32>(grass_unit(a), grass_unit(b), grass_unit(c), grass_unit(d));
}

// Smooth value noise from 0 to 1, one bump per unit, its own for each
// `salt`.
fn grass_noise(p: vec2<f32>, salt: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = grass_unit(grass_cell_word(i, salt));
    let b = grass_unit(grass_cell_word(i + vec2<i32>(1, 0), salt));
    let c = grass_unit(grass_cell_word(i + vec2<i32>(0, 1), salt));
    let d = grass_unit(grass_cell_word(i + vec2<i32>(1, 1), salt));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Two octaves of `grass_noise`, still from 0 to 1.
fn grass_noise2(p: vec2<f32>, salt: u32) -> f32 {
    return grass_noise(p, salt) * 0.65 + grass_noise(p * 2.13 + 7.7, salt + 1u) * 0.35;
}

// The layer's seed as a word. (`grass_field` is declared by the file
// that follows this one, in its own bind group.)
fn grass_seed() -> u32 {
    return u32(grass_field.root_color.w);
}

// How dry the ground's grass is at `place`: the layer's dryness, drifting
// in patches about 14 units across (sunny, thin-soiled spots dry first).
fn grass_dryness_at(place: vec2<f32>) -> f32 {
    let dryness = grass_field.look.z;
    let drift = grass_noise2(place / 14.0, grass_seed() + 11u) - 0.5;
    return clamp(dryness + drift * (0.35 + 0.5 * dryness), 0.0, 1.0);
}

// How tall a tuft at `place` is, as a share of the layer's tuft height:
// tussocks, taller in the thick of a patch and in small humps, and each
// tuft a little different (`seed`, its own 16 bits).
fn grass_tall(place: vec2<f32>, seed: u32) -> f32 {
    let layer = grass_seed();
    let clump = grass_noise2(place / max(grass_field.form.y, 0.5), layer);
    let hump = grass_noise(place / 2.5, layer + 2u);
    return (0.7 + 0.6 * hump) * mix(1.0, 0.65 + 0.7 * clump, grass_field.form.x * 0.6)
        * (0.8 + 0.4 * grass_unit(grass_pcg(seed + 17u)));
}
