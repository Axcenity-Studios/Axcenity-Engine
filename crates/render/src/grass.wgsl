// Grass layers' tufts, drawn (renderer/grass.rs, foliage plan G2): each
// instance is one tuft the compute pass placed (grass_place.wgsl), and its
// corners are built here from `vertex_index`, so no mesh is read. Compiled
// after the scene's shader (for the frame, `swayed_by`, `lit_leaf` and the
// rest) and grass_field.wgsl.
//
// A tuft is a few strips ("blades"), each a run of quads from its root to
// its tip along a bending arc. What the strips are depends on its kind:
// grass blades, a weed's broad leaves (a low rosette, a tall dock or a mat
// of clover), a stalk with a flower or a seed head and a leaf at its foot,
// or dead brush (bare twigs and broken stems, some lying flat). Blades are
// solid (no cut-out), drawn from both sides, and lit as leaves
// (`lit_leaf`): rain and snow lie on them as on a low plant, light comes
// through them, and they're darker toward their foot.

@group(2) @binding(0) var<uniform> grass_field: GrassField;
@group(2) @binding(1) var<storage, read> grass_tufts: array<Tuft>;
// How far the grass is mown (as grass_place.wgsl reads it): mown far
// enough, it's a lawn.
@group(2) @binding(2) var grass_mown: texture_2d<f32>;
// Where it grows (the placing pass's `ground`): a lawn's blades at its
// edge lean out over it.
@group(2) @binding(3) var grass_ground: texture_2d<f32>;
// How far from the nearest part that keeps grass off (`grass_edge_in`).
@group(2) @binding(4) var grass_edge: texture_2d<f32>;

// Width along a blade (0 at its root, 1 at its tip), as a share of its width.
const PROFILE_BLADE: u32 = 0u;
const PROFILE_LEAF: u32 = 1u;
const PROFILE_STEM: u32 = 2u;
const PROFILE_HEAD: u32 = 3u;
// Two petals, either side of a flower's middle (it narrows to nothing
// there, under the middle's disc), each a strap with a blunt tip.
const PROFILE_PETALS: u32 = 4u;

// How far from the camera (units) a flower's petals and middle start
// narrowing away to its plain disc, and by where they're gone (about 3.5
// to 5 m).
const GRASS_FLOWER_DETAIL: vec2<f32> = vec2<f32>(10.0, 14.3);
// How far a flower's head is tilted from lying flat (radians, 30 to 60
// degrees), each its own amount.
const GRASS_FLOWER_TILT: vec2<f32> = vec2<f32>(0.52, 1.05);
// How far from the camera (units) a daisy's second ring of petals starts
// narrowing away, and by where it's gone (about 2 to 3 m).
const GRASS_DAISY_RING: vec2<f32> = vec2<f32>(7.0, 10.0);
// How much taller than its tuft's height a flower's stem is, at least
// (up to half a height more).
const GRASS_FLOWER_STEM: f32 = 1.6;
// How wide a seed head is, as a share of its length.
const GRASS_SEED_HEAD_WIDTH: f32 = 0.08;

// Blades a tuft has and quads along each, near and far, by kind. Must
// match `SHAPES` in renderer/grass.rs.
fn tuft_shape(kind: u32, far: bool) -> vec2<u32> {
    switch kind {
        case 1u: { return select(vec2<u32>(6u, 4u), vec2<u32>(4u, 2u), far); }
        case 2u: { return select(vec2<u32>(8u, 4u), vec2<u32>(3u, 2u), far); }
        case 3u: { return select(vec2<u32>(5u, 3u), vec2<u32>(3u, 2u), far); }
        default: { return select(vec2<u32>(10u, 3u), vec2<u32>(4u, 2u), far); }
    }
}

struct GrassBlade {
    // Where it grows from, in the world.
    root: vec3<f32>,
    // Which way it leans, level and one unit long.
    out: vec2<f32>,
    length: f32,
    // Radians from upright at its root, and added by its tip.
    lean: f32,
    bend: f32,
    width: f32,
    profile: u32,
    // Radians its flat side turns by its tip.
    twist: f32,
    root_color: vec3<f32>,
    tip_color: vec3<f32>,
    // 0 green to 1 dead.
    dryness: f32,
    roughness: f32,
}

fn blade_width_at(profile: u32, t: f32) -> f32 {
    switch profile {
        case 1u: { return max(pow(sin(3.14159265 * min(t, 1.0)), 0.65), 0.2 * (1.0 - t)); }
        case 2u: { return 1.0 - 0.5 * t; }
        case 3u: { return pow(sin(3.14159265 * min(t, 1.0)), 0.5); }
        case 4u: {
            let d = abs(min(t, 1.0) - 0.5) * 2.0;
            return smoothstep(0.0, 0.5, d) * (1.0 - 0.15 * d);
        }
        default: { return pow(max(1.0 - pow(t, 1.6), 0.0), 0.7); }
    }
}

// Along the blade's arc to `t`: x out along `out`, y up, in lengths.
fn blade_arc(lean: f32, bend: f32, t: f32) -> vec2<f32> {
    if abs(bend) < 1e-3 {
        return vec2<f32>(sin(lean), cos(lean)) * t;
    }
    return vec2<f32>(cos(lean) - cos(lean + bend * t), sin(lean + bend * t) - sin(lean)) / bend;
}

fn level_dir(angle: f32) -> vec2<f32> {
    return vec2<f32>(cos(angle), sin(angle));
}

// A flower head tilted by `tilt` toward `facing` (level): how far from
// upright a strip across it along `out` leans, so it runs down the tilt
// where it points the way the head faces.
fn head_lean(out: vec2<f32>, facing: vec2<f32>, tilt: f32) -> f32 {
    return acos(clamp(-sin(tilt) * dot(out, facing), -1.0, 1.0));
}

// And how far its flat side turns (all along it), so it lies in the tilt.
fn head_twist(out: vec2<f32>, facing: vec2<f32>, tilt: f32) -> f32 {
    return asin(clamp(sin(tilt) * dot(vec2<f32>(-out.y, out.x), facing), -1.0, 1.0));
}

// The tuft's own tint: its meadow patch's (`meadow_patches`, lighting.wgsl)
// hue and tone by the layer's `ColorVariation`, the same patches the
// ground under and past the grass takes (terrain.wgsl's `under_grass`), so
// a meadow isn't one flat green and its ground matches it from afar.
// Until 2026-12-29 the blades drifted in patches of their own the ground
// didn't know of, so far off past the blades a field went one flat green
// (Paul's hills).
// A lawn (`lawn` 1) has its own (`lawn_look`), as its ground does.
fn tuft_tint(meadow: vec3<f32>, lawn: f32) -> vec3<f32> {
    return meadow_tint(vec3<f32>(1.0), meadow, grass_field.look.y * (1.0 - lawn));
}
// How much lighter and yellower a living blade's tip is than its layer's
// `TipColor`: sun through the thin top of a blade. Must match `TIP_LIGHT`
// in renderer/terrain_grass.rs.
const GRASS_TIP_LIGHT: vec3<f32> = vec3<f32>(1.12, 1.1, 0.9);
// How far a grass blade's foot is lifted from its root colour toward its
// tip's: no dark heart. Must match `ROOT_LIFT` in renderer/terrain_grass.rs.
const GRASS_ROOT_LIFT: f32 = 0.35;

// The most of a living blade's tip colour and of its root's the time of
// year's dryness takes toward straw, and of its colour spring's green.
const GRASS_SEASON_DRY: vec2<f32> = vec2<f32>(0.9, 0.7);
// How bright the season's straw is against the layer's own `DryColor`.
const GRASS_SEASON_STRAW: f32 = 1.05;
const GRASS_SEASON_FRESH: f32 = 0.4;

// How dry the time of year (`grass_field.reach.y`) has a blade at `place`
// gone: in patches about 11 units across, some ahead, some behind, and
// each blade (`pick`, 0 to 1) a little different, so late summer's meadow
// browns in drifts with green still among it.
fn grass_season_dry(place: vec2<f32>, pick: f32) -> f32 {
    let drifts = grass_noise2(place / 11.0, grass_seed() + 29u);
    return saturate(grass_field.reach.y * (0.5 + 0.8 * drifts) * (0.7 + 0.6 * pick));
}

// A living blade's colour `color` at this time of year: dried `dry`
// (`grass_season_dry`) toward the layer's straw, its root (`root` 1, tip
// 0) toward a browner straw and by less; spring's (`grass_field.reach.z`)
// lighter, yellow-green. All 0 changes nothing.
fn seasoned_grass(color: vec3<f32>, dry: f32, root: f32) -> vec3<f32> {
    let fresh = grass_field.reach.z;
    let spring = mix(color, season_colour(SEASON_FRESH, color, SEASON_BRIGHTNESS.z),
        GRASS_SEASON_FRESH * fresh * (1.0 - dry));
    // Straw's own colour (`SEASON_STRAW`) at the brightness of the layer's
    // straw: a layer whose `DryColor` is olive still dries to straw. Until
    // 2026-12-15 it went to `DryColor` itself, and Overgrown Street's
    // olive one left autumn's grass reading green (Paul's review).
    let straw = season_colour(SEASON_STRAW, grass_field.dry_color.rgb, GRASS_SEASON_STRAW)
        * mix(1.0, 0.6, root);
    return mix(spring, straw, mix(GRASS_SEASON_DRY.x, GRASS_SEASON_DRY.y, root) * dry);
}

// Blade `k` of the tuft at `root` (`packed` as the compute pass wrote it).
// `height` is the tuft's height, `widen` how much it spreads, `lawn` how
// much of a lawn it grows in (`grass_lawn`, 0 to 1) and `edge` the way
// out over a lawn's edge, as long as how far its blades lean out over it.
fn tuft_blade(root: vec3<f32>, packed: u32, k: u32, count: u32, height: f32, widen: f32,
    lawn: f32, edge: vec2<f32>) -> GrassBlade {
    let kind = tuft_kind(packed);
    let far = tuft_far(packed);
    let seed = tuft_seed(packed);
    let place = root.xz;
    let r = grass_hash4(grass_pcg(seed * 16u + k + 1u));
    let q = grass_hash4(grass_pcg(seed * 16u + k + 9001u));
    let turn = grass_unit(grass_pcg(seed + 3u)) * 6.2831853;
    let dryness = grass_dryness_at(place);
    let meadow = meadow_patches(place);
    let tint = tuft_tint(meadow, lawn) * (0.88 + 0.24 * r.x);
    let lean_amount = grass_field.form.z;
    let curvature = grass_field.form.w;
    // Fewer blades far off: each wider, so the tuft covers as much.
    let far_width = select(1.0, 1.55, far);

    var blade: GrassBlade;
    blade.root = root;
    blade.twist = (q.w - 0.5) * 1.2;
    blade.roughness = 0.6;
    // A lawn has its own fresher green, dried and seasoned as the field's.
    // A layer grown as a lawn (`GrassLayer.Lawn`, `reach.w`) keeps its own:
    // only grass mown to one takes the lawn's.
    let mown_lawn = lawn * (1.0 - grass_field.reach.w);
    let own_root = mix(grass_field.root_color.rgb, grass_field.lawn_root.rgb, mown_lawn);
    let own_tip = mix(grass_field.tip_color.rgb, grass_field.lawn_tip.rgb, mown_lawn);
    blade.root_color = own_root * tint;
    // Tips brown first as the grass dries.
    blade.tip_color = mix(own_tip * GRASS_TIP_LIGHT * tint, grass_field.dry_color.rgb,
        0.45 * dryness);
    if lawn > 0.0 {
        // A lawn's patches, clover and grain, a tuft at a time, and its
        // tips straw where it's dry, as its ground has them.
        let look = lawn_look(root.xz, 0.0);
        let mown = mix(vec3<f32>(1.0), look.rgb, lawn);
        blade.root_color *= mown;
        blade.tip_color = mix(blade.tip_color * mown, LAWN_STRAW,
            LAWN_STRAW_SHARE.x * look.w * lawn);
    }
    blade.dryness = 0.35 * dryness;
    // And the time of year takes whole blades, in drifts.
    let year_dry = grass_season_dry(place, r.z);
    blade.root_color = seasoned_grass(blade.root_color, year_dry, 1.0);
    blade.tip_color = seasoned_grass(blade.tip_color, year_dry, 0.0);
    blade.dryness = mix(blade.dryness, 1.0, 0.6 * year_dry);

    if kind == KIND_WEED {
        let variant = seed % 3u;
        let angle = turn + 6.2831853 * (f32(k) + 0.25 * r.y) / f32(count);
        blade.out = level_dir(angle);
        blade.profile = PROFILE_LEAF;
        blade.roughness = 0.5;
        let green = grass_field.tip_color.rgb * vec3<f32>(0.72, 0.86, 0.74) * tint;
        blade.root_color = seasoned_grass(green * 0.7, year_dry, 1.0);
        blade.tip_color = seasoned_grass(mix(green, grass_field.dry_color.rgb, 0.25 * dryness),
            year_dry, 0.0);
        if variant == 0u {
            // A rosette lying low (plantain, dandelion), its leaves curling up.
            blade.length = height * (0.24 + 0.14 * r.z);
            blade.lean = 1.15 + 0.25 * r.w;
            blade.bend = -0.45;
            blade.width = blade.length * 0.4;
        } else if variant == 1u {
            // A taller broadleaf (dock, sorrel): long leaves arching up and over.
            blade.length = height * (0.38 + 0.22 * r.z);
            blade.lean = 0.45 + 0.35 * r.w;
            blade.bend = 0.8;
            blade.width = blade.length * 0.26;
        } else {
            // A mat of clover: small round leaves spread over the ground.
            let spread = 0.22 * height * widen;
            blade.root = root + vec3<f32>(blade.out.x, 0.0, blade.out.y) * spread * r.z;
            blade.length = height * (0.13 + 0.06 * r.w);
            blade.lean = 1.25 + 0.2 * q.x;
            blade.bend = 0.0;
            blade.width = blade.length * 0.85;
            blade.root_color = blade.root_color * vec3<f32>(0.9, 1.0, 1.1);
            blade.tip_color = blade.tip_color * vec3<f32>(0.9, 1.0, 1.1);
        }
        blade.width *= mix(1.0, widen, 0.5) * select(1.0, 1.25, far);
        return blade;
    }

    if kind == KIND_STALK {
        // A flower or a seed head, by the layer's shares of each.
        let flowers = grass_field.species.y;
        let heads = grass_field.species.z;
        let flower = grass_unit(grass_pcg(seed + 5u)) * (flowers + heads) < flowers;
        // A flower's head faces up and over toward the sun, each by its own
        // amount (`GRASS_FLOWER_TILT`) and its own way round it, a fifth of
        // them any way, and its stem leans and bends into it near the top.
        // Until later on 2026-12-29 every head lay flat, so from eye
        // height each was a thin line.
        let sun_az = atan2(frame.sun_direction.z, frame.sun_direction.x);
        let any_way = grass_unit(grass_pcg(seed + 13u)) < 0.2;
        let face_angle = select(sun_az + 2.2 * (grass_unit(grass_pcg(seed + 12u)) - 0.5), turn,
            any_way);
        let facing = level_dir(face_angle);
        let tilt = mix(GRASS_FLOWER_TILT.x, GRASS_FLOWER_TILT.y, grass_unit(grass_pcg(seed + 14u)));
        let stem_angle = select(turn, face_angle, flower);
        let stem_out = level_dir(stem_angle);
        let stem_lean = (0.06 + 0.3 * grass_unit(grass_pcg(seed + 7u))) * (0.4 + lean_amount);
        let stem_bend = 0.1 + 0.35 * curvature + select(0.0, 0.5 * tilt, flower);
        // A flower stands clearly over the grass round it, a seed head
        // a little less.
        let stem_length = height * select(1.15, GRASS_FLOWER_STEM, flower)
            + height * 0.5 * grass_unit(grass_pcg(seed + 8u));
        // Which flower: one kind leads each soft patch a few metres across,
        // a few of the others among it.
        let kind_patch = saturate((grass_noise2(root.xz / 7.0, grass_seed() + 47u) - 0.5) * 3.5 + 0.5);
        let pick = select(kind_patch, grass_unit(grass_pcg(seed + 10u)),
            grass_unit(grass_pcg(seed + 11u)) < 0.15);
        // Daisies lead the most patches: white and yellow read as a meadow
        // from afar.
        let daisy = flower && pick < 0.55;
        let buttercup = flower && !daisy && pick < 0.8;
        let stem_green = mix(grass_field.root_color.rgb, grass_field.tip_color.rgb, 0.6) * tint;
        let straw = mix(grass_field.dry_color.rgb, grass_field.tip_color.rgb * tint, 0.25);
        let stem_color = select(mix(stem_green, straw, 0.45), stem_green, flower);
        if k == 0u {
            blade.out = stem_out;
            blade.length = stem_length;
            blade.lean = stem_lean;
            blade.bend = stem_bend;
            // A flower's stem is fine, a seed head's a little stouter
            // (until later on 2026-12-29 both were 0.025 of the height, as
            // wide as a grass blade close by).
            blade.width = select(max(0.015 * height, 0.011), max(0.0085 * height, 0.006), flower)
                * widen;
            blade.profile = PROFILE_STEM;
            blade.root_color = stem_color * 0.8;
            blade.tip_color = stem_color;
            blade.twist = 0.0;
            blade.dryness = select(0.6, blade.dryness, flower);
            return blade;
        }
        if !far && k == 1u && !daisy {
            // A leaf at its foot (a daisy's petals take its strip).
            blade.out = level_dir(stem_angle + 2.2 + r.y);
            blade.length = height * (0.4 + 0.2 * r.z);
            blade.lean = 0.55 + 0.3 * r.w;
            blade.bend = 0.6;
            blade.width = grass_field.shape.y * 1.6 * widen;
            blade.profile = PROFILE_BLADE;
            return blade;
        }
        // Its head, at the top of the stem.
        let tip = blade_arc(stem_lean, stem_bend, 1.0) * stem_length;
        let top = root + vec3<f32>(stem_out.x * tip.x, tip.y, stem_out.y * tip.x);
        blade.twist = 0.0;
        let grow = 0.8 + 0.4 * grass_unit(grass_pcg(seed + 9u));
        if flower {
            // Three kinds: a daisy (narrow white petals round a yellow
            // middle), a buttercup (yellow, cupped, glossy) and a campion
            // or cranesbill (broad petals of the layer's flower colour lying
            // open round a pale middle). Near by (`GRASS_FLOWER_DETAIL`) its petals and middle
            // are drawn; farther off one plain disc of its colour, which
            // the petals narrow away to. Until 2026-12-29 every flower was
            // a flat disc of one colour.
            // Far off, where fewer are drawn, a little bigger (not as much as
            // the grass widens: wider, the few left read as big discs).
            // A buttercup or a campion is smaller than a daisy (about 2.5
            // to 3 cm across to its 4 to 5).
            let size = height * 0.11 * grow * mix(1.0, widen, 0.2)
                * select(select(0.75, 0.7, buttercup), 1.0, daisy);
            let white = vec3<f32>(0.78, 0.78, 0.72);
            let yellow = vec3<f32>(0.72, 0.52, 0.04);
            let petal = select(select(grass_field.flower_color.rgb, yellow, buttercup), white,
                daisy);
            let middle = select(select(mix(petal, white, 0.6), vec3<f32>(0.5, 0.46, 0.08),
                buttercup), vec3<f32>(0.76, 0.5, 0.04), daisy);
            blade.roughness = select(0.55, 0.35, buttercup);
            if far {
                // Two crossed discs, tilted as the head is.
                blade.out = level_dir(face_angle + select(0.0, 1.5707963, k == 2u));
                blade.lean = head_lean(blade.out, facing, tilt);
                blade.twist = head_twist(blade.out, facing, tilt);
                blade.bend = 0.0;
                let half = blade_arc(blade.lean, 0.0, 0.5) * size;
                blade.root = top - vec3<f32>(blade.out.x * half.x, half.y, blade.out.y * half.x);
                blade.length = size;
                blade.width = size * 0.95;
                blade.profile = PROFILE_HEAD;
                blade.root_color = petal * 0.85;
                blade.tip_color = petal;
                return blade;
            }
            let detail = 1.0 - smoothstep(GRASS_FLOWER_DETAIL.x, GRASS_FLOWER_DETAIL.y,
                distance(top, grass_field.eye.xyz));
            if k == 2u {
                // Its middle, a little over the petals; the whole flower's
                // disc farther off.
                let share = select(select(0.2, 0.22, buttercup), 0.34, daisy);
                let across = size * mix(0.95, share, detail);
                blade.out = facing;
                blade.lean = 1.5707963 + tilt;
                blade.bend = 0.0;
                let half = blade_arc(blade.lean, 0.0, 0.5) * across;
                let face = vec3<f32>(facing.x * sin(tilt), cos(tilt), facing.y * sin(tilt));
                blade.root = top + face * 0.06 * size * detail
                    - vec3<f32>(facing.x * half.x, half.y, facing.y * half.x);
                blade.length = across;
                blade.width = across * 0.95;
                blade.profile = PROFILE_HEAD;
                blade.root_color = mix(petal * 0.9, middle, detail);
                blade.tip_color = blade.root_color;
                return blade;
            }
            // Its petals: three strips through its middle, two petals each,
            // lying open or cupped (a buttercup). A daisy near by has a
            // second ring of three under the first, turned by half a petal
            // (12 petals), which narrows away from `GRASS_DAISY_RING`.
            let second = k == 1u || k > 5u;
            if second && !daisy {
                blade.width = 0.0;
                return blade;
            }
            let n = f32(select(k - 3u, select(k - 5u, 0u, k == 1u), second));
            blade.out = level_dir(stem_angle + 0.5 + select(0.0, 0.5235988, second)
                + 1.0471976 * n + 0.25 * (r.y - 0.5));
            let cup = select(select(0.25, 0.6, buttercup), 0.15, daisy) + select(0.0, 0.1, second);
            blade.length = size * select(select(0.9, 0.85, buttercup), 1.1, daisy);
            blade.lean = head_lean(blade.out, facing, tilt) + cup;
            blade.twist = head_twist(blade.out, facing, tilt);
            blade.bend = -2.0 * cup;
            let half = blade_arc(blade.lean, blade.bend, 0.5) * blade.length;
            let face = vec3<f32>(facing.x * sin(tilt), cos(tilt), facing.y * sin(tilt));
            blade.root = top - vec3<f32>(blade.out.x * half.x, half.y, blade.out.y * half.x)
                - face * select(0.0, 0.03 * size, second);
            let ring = 1.0 - smoothstep(GRASS_DAISY_RING.x, GRASS_DAISY_RING.y,
                distance(top, grass_field.eye.xyz));
            blade.width = blade.length * select(select(0.42, 0.5, buttercup), 0.17, daisy)
                * detail * select(1.0, ring, second);
            blade.profile = PROFILE_PETALS;
            blade.root_color = petal;
            blade.tip_color = petal;
            return blade;
        }
        // A seed head: a loose, nodding panicle on the stem's line, thin
        // and a dull straw (near by with two side sprays). Until
        // 2026-12-29 it was half again as wide and paler.
        let size = height * 0.2 * grow;
        let thin = size * GRASS_SEED_HEAD_WIDTH * mix(1.0, widen, 0.6);
        blade.root_color = straw * 0.82;
        blade.tip_color = straw * 0.95;
        blade.dryness = 0.7;
        blade.profile = PROFILE_HEAD;
        if far || k == 2u {
            blade.out = level_dir(stem_angle + select(0.0, 1.5707963, far && k == 2u));
            blade.root = top;
            blade.length = size;
            blade.lean = stem_lean + stem_bend;
            blade.bend = 0.45;
            blade.width = thin;
            return blade;
        }
        if k > 4u {
            blade.width = 0.0;
            return blade;
        }
        // A side spray from a little down the head, leaning out more.
        let side = select(-1.2, 1.2, k == 4u) + 0.4 * (r.y - 0.5);
        blade.out = level_dir(stem_angle + side);
        let down = blade_arc(stem_lean + stem_bend, 0.45, 0.25 + 0.2 * r.z) * size;
        blade.root = top + vec3<f32>(stem_out.x * down.x, down.y, stem_out.y * down.x);
        blade.length = size * (0.5 + 0.2 * r.w);
        blade.lean = stem_lean + stem_bend + 0.55;
        blade.bend = 0.6;
        blade.width = thin * 0.75;
        return blade;
    }

    if kind == KIND_DEAD {
        // Bare twigs and broken stems, grey-brown, some lying flat.
        blade.out = level_dir(turn + 6.2831853 * r.y);
        blade.length = height * (0.35 + 0.6 * r.z);
        blade.lean = 0.3 + 1.15 * r.w;
        blade.bend = (q.x - 0.5) * 0.6;
        blade.profile = select(PROFILE_STEM, PROFILE_BLADE, k % 2u == 1u);
        blade.width = grass_field.shape.y * select(0.55, 1.0, k % 2u == 1u) * widen * far_width;
        let brown = grass_field.dry_color.rgb * vec3<f32>(0.62, 0.55, 0.48) * (0.75 + 0.5 * q.y);
        blade.root_color = brown * 0.7;
        blade.tip_color = mix(brown, grass_field.dry_color.rgb, 0.35);
        blade.dryness = 1.0;
        blade.roughness = 0.8;
        return blade;
    }

    // Grass: narrow blades of mixed length and lean, mostly upright, from
    // a foot about a third as wide as they're tall (narrower, each tuft
    // was a star of blades on the floor seen from eye height, 2026-12-29),
    // the outer ones arching over, their tips bending down, and the last
    // one short and splayed low over the ground round it. Each points its own way
    // (spread round the tuft, not fanned evenly) and is a little lighter
    // or yellower than the next. Until 2026-12-29 a tuft was seven broad
    // blades fanned evenly round a dark root, and its last blade was a
    // flat mat of litter as wide as the tufts were apart: on a new
    // project's Lowland Forest (Forest Grass between its clumps) each
    // tuft read as an aloe standing on a brown sheet (Paul's picture).
    // (A far tuft's few blades all stand: it has none to spare.)
    let low = !far && k + 1u >= count;
    let angle = turn + 6.2831853 * (f32(k) + 0.9 * r.y) / f32(count);
    blade.out = level_dir(angle);
    let spread = (0.1 + 0.3 * q.x) * height * widen;
    blade.root = root + vec3<f32>(blade.out.x, 0.0, blade.out.y) * spread;
    // Lengths from a third of the tuft's height to all of it, most
    // between; the low blades shorter still.
    let long = 0.32 + 0.68 * pow(r.z, 0.7);
    blade.length = height * select(long * select(1.0, 1.1, k == 0u), 0.22 + 0.2 * r.z, low);
    // The longer a blade, the more upright it starts; the shorter ones
    // lean out round them.
    let lean = (0.05 + 0.4 * lean_amount) * (0.3 + 1.2 * r.w) * (1.45 - 0.6 * long);
    blade.lean = select(lean, 0.7 + 0.3 * r.w, low);
    blade.bend = 0.2 + curvature * (0.4 + 1.3 * q.y) * (0.5 + long);
    blade.width = grass_field.shape.y * select(0.6 + 0.4 * q.z, 0.75 + 0.5 * q.z, far)
        * mix(1.0, widen, 0.7) * far_width;
    blade.profile = PROFILE_BLADE;
    // No dark heart: its foot is a little darker than its tips, not the
    // root colour, and each blade's own shade of green.
    let own = vec3<f32>(1.0 + 0.1 * (q.y - 0.5), 1.0, 1.0 - 0.16 * (q.y - 0.5));
    blade.root_color = mix(blade.root_color, blade.tip_color, GRASS_ROOT_LIFT) * own;
    blade.tip_color = blade.tip_color * own;
    if lawn > 0.0 {
        // A lawn's blades: fine, upright and cut to one height, spread
        // evenly over the tuft's square of the ground (each blade its own
        // spot in it) rather than fanning from one foot, so no clumps and
        // no bare ground show between tufts.
        let share = grass_field.dry_color.w / sqrt(f32(GRASS_LAWN_TUFTS));
        let spot = vec2<f32>(q.x, r.y) - 0.5;
        blade.root = mix(blade.root, root + vec3<f32>(spot.x, 0.0, spot.y) * share, lawn);
        blade.out = normalize(mix(blade.out, level_dir(6.2831853 * q.z), lawn));
        blade.length = mix(blade.length, height * (0.88 + 0.16 * r.z), lawn);
        blade.lean = mix(blade.lean, 0.08 + 0.3 * r.w, lawn);
        blade.bend = mix(blade.bend, 0.1 + 0.25 * q.y, lawn);
        // Mowing stripes: each pass's blades lean the way it went.
        let stripe = grass_stripe(blade.root.xz);
        if stripe.z != 0.0 {
            blade.out = normalize(blade.out * 0.4 + stripe.xy);
            blade.lean += 0.3 * lawn;
        }
        // At its edge (a path), blades lean out over it.
        let over = length(edge);
        if over > 0.0 {
            blade.out = normalize(mix(blade.out, edge / over, 0.8 * lawn));
            blade.lean += over * lawn * (0.7 + 0.6 * r.w);
        }
        // Fine only near: farther off, where there are fewer tufts, each
        // is as wide as the field's, so it covers as much.
        let near = grass_lawn_near(distance(root, grass_field.eye.xyz));
        blade.width *= mix(1.0, GRASS_LAWN_WIDTH, lawn * near);
    }
    // A few dead blades in every tuft, more as it dries and in its meadow's
    // patches of straw: they flop over (fewer in a lawn, whose cuttings are
    // raked off).
    let dead = 0.03 + 0.4 * dryness + MEADOW_DEAD * meadow.y * grass_field.look.y;
    if q.w < dead * (1.0 - 0.8 * lawn) {
        blade.lean += 0.45;
        blade.bend += 0.6;
        blade.length *= 0.85;
        let straw = grass_field.dry_color.rgb * (0.8 + 0.35 * r.x);
        blade.root_color = straw * 0.7;
        blade.tip_color = straw;
        blade.dryness = 1.0;
        blade.roughness = 0.7;
    }
    return blade;
}

// How much light gets down into the grass. A layer's blades block light
// as a cloud of thin leaves does: each square unit of ground holds
// `Density` tufts of about `GRASS_BLADES` blades, `BladeWidth` wide, half
// of whose area faces any one way on average (so a meadow's leaf area is
// about that of a real one, 3 to 5 times its ground), times
// `GRASS_OPENNESS`: blades stand mostly upright and in tufts, with gaps
// between, so light gets down farther than through an even cloud (at 1,
// the first version on 2026-12-04, the grass went murky). `depth` is how far
// below the grass's top a point is and `cover` how full the grass round it
// is (0 to 1). x: the share of the sun that gets there, along its slant
// (so a low sun lights only the tops); y: the share of the sky, which
// comes in from all round above.
const GRASS_BLADES: f32 = 6.0;
// A lawn's blades' width, as a share of the layer's `BladeWidth`; how far
// (radians) its blades lean out over its edge where it ends sharply; and
// how far its blades' light turns toward the ground's (`fs_grass`).
const GRASS_LAWN_WIDTH: f32 = 0.45;
const GRASS_LAWN_EDGE_LEAN: f32 = 1.0;
const GRASS_LAWN_UP: f32 = 0.65;
// From how far (units) to how far a lawn's blades take on the ground's own
// colour and light, so past about 5 m they melt into it instead of
// standing as dark dots on it; the ground's colour is their far colour, as
// `lawn_far` in renderer/terrain_grass.rs makes it (its `FAR_TIP` and
// `LAWN_SHADE`).
const GRASS_LAWN_MATCH: vec2<f32> = vec2<f32>(6.0, 14.0);
const GRASS_LAWN_FAR_TIP: f32 = 0.65;
const GRASS_LAWN_GROUND_SHADE: f32 = 0.88;
// How much more of its own hue a lawn's blades take where they're lit as
// its ground (`vs_grass`'s `ground`): 0.35, as the ground's `far_color`,
// still left them a little yellower than it from 2 to 5 m out (lit as
// blades nearer by, they match it).
const GRASS_LAWN_DEEP_GREEN: f32 = 0.6;
const GRASS_LAWN_GROUND_ROUGHNESS: f32 = 0.9;
// A field's far tufts take on the ground's colour and light as a lawn's
// do, from x to y times the distance every tuft is drawn to, z of the way
// (2026-12-29: seen from a rise, the thinned-out tufts lit by their own
// upright faces were dark specks on the ground, which takes the blades'
// colour from afar, `far_color`; they keep a little of their own light so
// they still stand up along a ridge). Their colour from afar, as
// `far_color`'s: root to tip at `GRASS_LAWN_FAR_TIP` (its `FAR_TIP`),
// its own hue taken again by `GRASS_FIELD_DEEP_GREEN` (its
// `FAR_DEEP_GREEN`), shaded by `GRASS_FIELD_FAR_SHADE` (its `FAR_SHADE`).
const GRASS_FIELD_MATCH: vec3<f32> = vec3<f32>(0.5, 3.0, 0.85);
// How far toward facing up a blade's tip is lit (`fs_grass`), from what
// share of the way up it starts.
const GRASS_TIP_UP: f32 = 1.0;
const GRASS_TIP_UP_FROM: f32 = 0.3;
// From how far from the camera, in units, near tufts start dropping
// contact shadows (the screen-space searches of a `solid` surface, which
// darken the gaps between blades) and by how far all have (about 1.4 to
// 9 m), short of where the far shapes, which never take them, start (0.9
// of the distance every tuft is drawn to, ±15%). Until later on
// 2026-12-29 every near tuft took them: at eye height the grass round the
// camera was a dome darker than the grass past it, with a curved edge
// where the far shapes began, and seen from a few metres up a dark ring.
const GRASS_CONTACT_FADE: vec2<f32> = vec2<f32>(4.0, 26.0);
// How high over a tuft's ground, in units, the camera starts and has
// finished looking down on the grass (`GRASS_TIP_UP`,
// `GRASS_LOOKED_DOWN_LIFT`): from over a standing person's eyes (1.7 m) to
// 3 m up.
const GRASS_LOOKED_DOWN_ON: vec2<f32> = vec2<f32>(5.2, 8.5);
// From x to y of its first level's reach (`level_reach(0)`) a field's
// blades go down to z of their height (2026-12-30: the taller Forest Grass
// cost 0.27 ms at eye height and 0.6 ms from the editor's view, most of it
// beyond the first level, where the height hardly shows).
const GRASS_FAR_HEIGHT: vec3<f32> = vec3<f32>(0.55, 1.0, 0.79);
// How much lighter a near blade's colour is, looked down on: with what
// facing up and leaving out the contact shadows gave back, the grass round
// a camera 3 to 5 m up was still a tenth darker than the field past it.
const GRASS_LOOKED_DOWN_LIFT: f32 = 0.4;
const GRASS_FIELD_FAR_SHADE: f32 = 0.68;
const GRASS_FIELD_DEEP_GREEN: f32 = 0.35;
const GRASS_OPENNESS: f32 = 0.5;
fn grass_cover_light(depth: f32, cover: f32) -> vec2<f32> {
    let per_unit = 0.5 * GRASS_OPENNESS * grass_field.shape.z * GRASS_BLADES
        * grass_field.shape.y * cover;
    let rise = max(frame.sun_direction.y, 0.12);
    let sun = exp(-per_unit * depth / rise);
    let sky = mix(GRASS_DEEP_SKY, 1.0, exp(-1.5 * per_unit * depth));
    return vec2<f32>(sun, sky);
}
// The least of the sky that reaches the ground under the thickest grass.
const GRASS_DEEP_SKY: f32 = 0.3;
// How much more of its own colour a blade takes by the grass's floor
// (`fs_grass`): light down there has come off and through other blades.
const GRASS_DEEP_GREEN: f32 = 0.7;

// Wind over grass (docs/rendering/grass.md): how far, in radians, the
// grass at `root` bends over by its tip, downwind. A steady lean from the
// wind's speed, and waves: gusts a few units across rolling over the field
// with the wind, which bend whole patches at once and catch the light as
// they go, and each blade's own quick flutter (`phase`). Plants'
// `swayed_by` leans by height, which left grass a hand high all but still.
// A light breeze (5 units a second) is half the push of a gale, and each
// blade sways slowly on its own besides its flutter: with the push by a
// speed of 9 and the flutter alone, grass in a breeze of 4.5 moved its tips
// a hand's breadth in two seconds and looked still (Paul's showcase review,
// 2026-12-14: "Grass is also not swaying lightly or to the wind").
// How far over, in radians, grass right under something standing in it is
// pressed (vegetation touch): nearly flat.
const GRASS_TOUCH_BEND: f32 = 1.4;
const GRASS_WIND_SPEED: f32 = 6.5;
const GRASS_WIND_BEND: f32 = 0.95;
fn grass_wind_bend(root: vec2<f32>, strength: f32, phase: f32) -> f32 {
    let wind = frame.clock.yw;
    let speed = length(wind);
    if speed < 1e-3 || strength <= 0.0 {
        return 0.0;
    }
    let time = frame.clock.x;
    let push = 1.0 - exp(-speed / GRASS_WIND_SPEED);
    let drift = wind * time * 0.85;
    let wave = grass_noise2((root - drift) / 6.5, grass_seed() + 37u);
    let swell = cloud_noise2((root - wind * time) * 0.03);
    let gust = smoothstep(0.3, 0.85, wave) * (0.6 + 0.8 * swell);
    let flutter = sin(time * (2.6 + 0.2 * speed) + phase) * (0.12 + 0.1 * push);
    let sway = sin(time * 0.9 + phase * 1.7 + root.x * 0.31 + root.y * 0.23) * 0.18;
    return strength * GRASS_WIND_BEND * push * (0.3 + 0.9 * gust + flutter + sway);
}

// Grass under lying snow (2026-12-06, Paul: "in reality more grass will
// either die or be barely visible"). Snow's weight presses blades over and
// mats them down, and under a winter's snow most of a meadow is dead and
// flat: of what's left only stiff stems (seed heads, dead brush) and the
// tops of tall tufts show over the snow. x: how far over the tuft's blades
// are pressed (0 to 1), y: how deep the snow lies over its root, in units
// (the terrain's own lift, `snow_ground_lift`, so a tuft and the ground it
// stands in agree anywhere, inside the weather field or not), z: how much
// snow lies there at all (0 to 1), w: 1 where the tuft is matted down
// under the snow and isn't drawn.
// How much of a tuft's height snow as deep as it presses flat (soft
// blades; stiff stems take `GRASS_SNOW_STIFF` of it), and the share of
// tufts that die back flat under lying snow, however shallow.
const GRASS_SNOW_PRESS: f32 = 2.5;
const GRASS_SNOW_STIFF: f32 = 0.3;
const GRASS_SNOW_DIEBACK: f32 = 0.7;
fn grass_under_snow(root: vec3<f32>, seed: u32, kind: u32, height: f32) -> vec4<f32> {
    let cover = frame.weather.y;
    if cover <= 0.0 || frame.weather.z <= 0.0 {
        return vec4<f32>(0.0);
    }
    let at = root + vec3<f32>(0.0, 0.05, 0.0);
    let sample = weather_sample_as(at, true, true);
    let lying = smoothstep(0.2, 0.9, cover) * saturate(sample.z);
    if lying <= 0.0 {
        return vec4<f32>(0.0);
    }
    let depth = snow_ground_lift(root, sample);
    let stiff = kind == KIND_STALK || kind == KIND_DEAD;
    let give = select(1.0, GRASS_SNOW_STIFF, stiff);
    let press = saturate(lying * (0.35 + GRASS_SNOW_PRESS * depth / max(height, 0.05)) * give);
    // Soft tufts die back by their own chance as the snow settles; stiff
    // stems stand on (they're what pokes out of a snowy field).
    let chance = grass_unit(grass_pcg(seed + 61u));
    let matted = select(select(0.0, 1.0, chance < GRASS_SNOW_DIEBACK * lying), 0.0, stiff);
    return vec4<f32>(press, depth, lying, matted);
}

// How far (units) a blade's foot stays out from a part's edge; how near
// its edge a lawn's blades lean out over it, and how far out over it
// they reach at most (3.5 cm): a lawn beside a path flops a little over
// its slab, but never grows up through it.
const GRASS_EDGE_FOOT: f32 = 0.01;
const GRASS_LAWN_OVER_FROM: f32 = 0.35;
const GRASS_LAWN_OVER: f32 = 0.1;

// `blade` by a part that keeps the grass off (`grass_edge_in`): none if
// its foot is under it, and a lawn's (`lawn`) leaning out over its edge,
// no farther than `GRASS_LAWN_OVER`.
fn by_a_part(blade_in: GrassBlade, lawn: f32, plant_root: vec2<f32>) -> GrassBlade {
    var blade = blade_in;
    // A flower's or a seed head's foot is up on its stem: it goes with its
    // stem, by the plant's root (it was kept, floating with no stem, over
    // the ground under a tree's box).
    if blade.profile == PROFILE_HEAD || blade.profile == PROFILE_PETALS {
        if grass_edge_in(grass_edge, plant_root) < GRASS_EDGE_FOOT {
            blade.width = 0.0;
        }
        return blade;
    }
    let foot = blade.root.xz;
    let at = grass_edge_in(grass_edge, foot);
    if at < GRASS_EDGE_FOOT {
        blade.width = 0.0;
        return blade;
    }
    if lawn <= 0.0 || at >= GRASS_LAWN_OVER_FROM {
        return blade;
    }
    let d = 0.05;
    let slope = vec2<f32>(
        grass_edge_in(grass_edge, foot + vec2<f32>(d, 0.0))
            - grass_edge_in(grass_edge, foot - vec2<f32>(d, 0.0)),
        grass_edge_in(grass_edge, foot + vec2<f32>(0.0, d))
            - grass_edge_in(grass_edge, foot - vec2<f32>(0.0, d))) / (2.0 * d);
    let steep = length(slope);
    if steep < 0.1 {
        return blade;
    }
    let toward = -slope / steep;
    let near = (1.0 - at / GRASS_LAWN_OVER_FROM) * lawn;
    blade.out = normalize(mix(blade.out, toward, 0.7 * near));
    blade.lean += 0.9 * near;
    // No farther out over it than it may: less lean and bend, found by
    // halving, until its tip's reach toward the part is short enough.
    let facing = max(dot(blade.out, toward), 0.0);
    let room = at + GRASS_LAWN_OVER;
    var low = 0.0;
    var high = 1.0;
    if blade_arc(blade.lean, blade.bend, 1.0).x * blade.length * facing > room {
        for (var i = 0; i < 5; i++) {
            let s = 0.5 * (low + high);
            if blade_arc(blade.lean * s, blade.bend * s, 1.0).x * blade.length * facing > room {
                high = s;
            } else {
                low = s;
            }
        }
        blade.lean *= low;
        blade.bend *= low;
    }
    return blade;
}

@vertex
fn vs_grass(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32)
    -> VertexOut {
    let tuft = grass_tufts[instance];
    let kind = tuft_kind(tuft.packed);
    let far = tuft_far(tuft.packed);
    let shape = tuft_shape(kind, far);
    let corners = (shape.y + 1u) * 2u;
    let k = vertex / corners;
    let row = (vertex % corners) / 2u;
    let side = f32(vertex % 2u);
    let t = f32(row) / f32(shape.y);

    let fade = tuft_fade(tuft.packed);
    let widen = tuft_widen(tuft.packed);
    var tall = grass_tall(tuft.root.xz, tuft_seed(tuft.packed));
    var lawn = 0.0;
    if kind == KIND_GRASS {
        lawn = grass_lawn(grass_mown_in(grass_mown, tuft.root.xz));
    }
    if lawn > 0.0 {
        // Cut to one height: no tussocks or humps, each tuft nearly the same.
        tall = mix(tall, 0.95 + 0.1 * grass_unit(grass_pcg(tuft_seed(tuft.packed) + 17u)), lawn);
    }
    // At a lawn's edge, which way is out over it: down the slope of how
    // much grows, the steeper the farther its blades lean.
    var edge = vec2<f32>(0.0);
    if lawn > 0.0 && tuft_fill(tuft.packed) < 0.99 {
        let d = 0.5 * grass_field.grid.z;
        let slope = vec2<f32>(
            grass_cover_in(grass_ground, tuft.root.xz + vec2<f32>(d, 0.0))
                - grass_cover_in(grass_ground, tuft.root.xz - vec2<f32>(d, 0.0)),
            grass_cover_in(grass_ground, tuft.root.xz + vec2<f32>(0.0, d))
                - grass_cover_in(grass_ground, tuft.root.xz - vec2<f32>(0.0, d)));
        let steep = length(slope);
        if steep > 0.02 {
            edge = -slope / steep * GRASS_LAWN_EDGE_LEAN * min(steep * 2.0, 1.0);
        }
    }
    // A field's blades past its first level's reach are a little shorter
    // (`GRASS_FAR_HEIGHT`): from there on a field reads by its cover and
    // colour, and the full height cost 0.3 to 0.6 ms in the scene pass.
    var far_low = 1.0;
    if lawn <= 0.0 {
        let first = grass_field.tip_color.w;
        far_low = mix(1.0, GRASS_FAR_HEIGHT.z, smoothstep(GRASS_FAR_HEIGHT.x * first,
            GRASS_FAR_HEIGHT.y * first, distance(tuft.root, grass_field.eye.xyz)));
    }
    let height = grass_field.shape.x * tall * fade * far_low;
    var blade = tuft_blade(tuft.root, tuft.packed, k, shape.x, height, widen, lawn, edge);
    blade = by_a_part(blade, lawn, tuft.root.xz);
    // A blade with no width (a stalk's strips its kind doesn't use, a
    // daisy's second ring of petals past `GRASS_DAISY_RING`, one under a
    // part) is put out of view at once, so the rest of its corners' work
    // isn't done: a flower close by draws 6 of its 8 strips (2026-12-30).
    if blade.width <= 0.0 {
        var gone: VertexOut;
        gone.clip_position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return gone;
    }
    // Under lying snow (`grass_under_snow`): pressed over toward lying
    // flat, shorter for it, dead and straw-coloured, and not drawn where
    // it's matted down or lies wholly under the snow's surface.
    let snowed = grass_under_snow(tuft.root, tuft_seed(tuft.packed), kind, height);
    if snowed.z > 0.0 {
        let press = snowed.x;
        blade.lean = mix(blade.lean, max(blade.lean, 1.4), press);
        blade.bend = blade.bend * (1.0 - press);
        blade.length *= 1.0 - 0.3 * press;
        let straw = grass_field.dry_color.rgb * vec3<f32>(0.85, 0.8, 0.72);
        blade.tip_color = mix(blade.tip_color, straw, snowed.z);
        blade.root_color = mix(blade.root_color, straw * 0.55, snowed.z);
        blade.dryness = mix(blade.dryness, 1.0, snowed.z);
        // Where the blade's top ends up over its root.
        let top = blade_arc(blade.lean, blade.bend, 1.0).y * blade.length
            + blade.root.y - tuft.root.y;
        let buried = top < snowed.y + 0.02;
        if snowed.w > 0.5 || buried {
            blade.width = 0.0;
        }
    }

    let out3 = vec3<f32>(blade.out.x, 0.0, blade.out.y);
    let arc = blade_arc(blade.lean, blade.bend, t) * blade.length;
    let angle = blade.lean + blade.bend * t;
    let along = normalize(out3 * sin(angle) + vec3<f32>(0.0, cos(angle), 0.0));
    let flat = vec3<f32>(-blade.out.y, 0.0, blade.out.x);
    // Its flat side turns a little along it (a flower's head all along,
    // to lie in its tilt).
    let head = blade.profile == PROFILE_HEAD || blade.profile == PROFILE_PETALS;
    let turned = blade.twist * select(t, 1.0, head);
    let across = normalize(flat * cos(turned) + cross(along, flat) * sin(turned));
    let width = blade.width * blade_width_at(blade.profile, t);
    var rest = blade.root + out3 * arc.x + vec3<f32>(0.0, arc.y, 0.0)
        + across * (side - 0.5) * width;

    // Its face points out and up from the tuft, and is rounded across the
    // blade, so snow caps a tuft and thins down its sides.
    var face = normalize(cross(across, along));
    // A flower's head faces up however it tilts: up and out along it, the
    // far petals of a head tilted steeply away faced down, a blue-grey
    // petal in the white.
    let face_up = select(out3 * 0.5, vec3<f32>(0.0), head) + vec3<f32>(0.0, 1.0, 0.0);
    if dot(face, face_up) < 0.0 {
        face = -face;
    }
    // A flower's petals are flat, rounded much less.
    let rested = normalize(face + across * (side * 2.0 - 1.0) * select(0.55, 0.12, head));

    // Bent over downwind (`grass_wind_bend`), more toward its tip, its
    // top dropping so it keeps its length; its face turns the wind's way
    // too, so the waves show in the light. Dead brush is stiff; a flower
    // or seed head rides on its stem.
    let strength = grass_field.look.x * select(1.0, 0.3, kind == KIND_DEAD);
    let phase = f32(tuft_seed(tuft.packed) % 97u) * 0.37 + f32(k) * 1.3;
    // How tall its plant stands (a stalk's head rides over its tuft).
    let reach = select(height, height * 2.2, kind == KIND_STALK);
    // Pushed aside by what stands or moves in the grass (`plant_touch_at`),
    // the blade's tip reaching in from beside it; the wind moves it that
    // much less, held as it is.
    let touch = plant_touch_at(blade.root.xz, tuft.root.y, tuft.root.y + reach,
        0.1 + 0.45 * reach);
    // Less of it, or none, behind a wall or a house upwind (`wind_open`).
    let bend = grass_wind_bend(tuft.root.xz, strength, phase)
        * wind_open(tuft.root + vec3<f32>(0.0, 0.2, 0.0)) * (1.0 - touch.z);
    var world = rest;
    var normal = rested;
    if bend != 0.0 {
        let wind = frame.clock.yw;
        let downwind = vec3<f32>(wind.x, 0.0, wind.y) / max(length(wind), 1e-4);
        // How far up its plant this corner is, 0 at the ground to 1 at the top.
        let up = clamp((rest.y - tuft.root.y) / max(reach, 0.05), 0.0, 1.0);
        let pushed = reach * sin(bend * up) * up;
        let drop = min(0.5 * pushed * pushed / max(reach * up, 0.02), rest.y - tuft.root.y);
        world = rest + downwind * pushed - vec3<f32>(0.0, max(drop, 0.0), 0.0);
        normal = normalize(rested + downwind * (bend * up * 0.9));
    }
    if touch.z > 0.0 {
        // Laid over from its root away from what pushes it: in the plane
        // up and along the push, each corner turns from where it leans
        // toward `GRASS_TOUCH_BEND` from upright (its tip there, its foot
        // most of the way), so a blade leaning the other way is swung
        // right over too; never into the ground.
        let side = vec3<f32>(touch.x, 0.0, touch.y) / touch.z;
        let axis = cross(vec3<f32>(0.0, 1.0, 0.0), side);
        let from_root = world - blade.root;
        let along = dot(from_root, side);
        let lean = atan2(along, max(from_root.y, 0.0));
        let up = clamp(length(vec2<f32>(along, from_root.y)) / max(reach, 0.05), 0.0, 1.0);
        let flat = GRASS_TOUCH_BEND * (0.7 + 0.3 * up);
        let angle = (max(lean, flat) - lean) * touch.z;
        let c = cos(angle);
        let s = sin(angle);
        var turned = from_root * c + cross(axis, from_root) * s
            + axis * dot(axis, from_root) * (1.0 - c);
        turned.y = max(turned.y, 0.01 + 0.03 * up * reach);
        world = blade.root + turned;
        normal = normalize(normal * c + cross(axis, normal) * s + axis * dot(axis, normal) * (1.0 - c));
    }

    var out: VertexOut;
    out.clip_position = frame.view_proj * vec4<f32>(world, 1.0);
    out.world_position = world;
    out.normal = normal;
    // The blade's colour here, from its root's to its tip's; a lawn's,
    // farther off, the ground's (`GRASS_LAWN_MATCH`), and most of a
    // field's far tufts' too (`GRASS_FIELD_MATCH`).
    let to_eye = distance(tuft.root, grass_field.eye.xyz);
    let full = grass_field.tip_color.w;
    let field_match = (1.0 - lawn) * GRASS_FIELD_MATCH.z
        * smoothstep(GRASS_FIELD_MATCH.x * full, GRASS_FIELD_MATCH.y * full, to_eye);
    let matched = max(lawn * smoothstep(GRASS_LAWN_MATCH.x, GRASS_LAWN_MATCH.y, to_eye),
        field_match);
    let far_colour = mix(blade.root_color, blade.tip_color, GRASS_LAWN_FAR_TIP);
    let far_hue = min(far_colour / max(far_colour.g, 1e-3), vec3<f32>(1.0));
    // A lawn's takes its own hue again as its ground does (`lawn_far`
    // through `far_color`'s `FAR_DEEP_GREEN`): without it, from 2 to 5 m out
    // its blades were olive and yellowish on a deeper, bluer green ground,
    // a ring that followed the camera (round 4, 2026-12-31).
    let deep = mix(GRASS_FIELD_DEEP_GREEN, GRASS_LAWN_DEEP_GREEN, lawn);
    let ground = far_colour * mix(vec3<f32>(1.0), far_hue, deep)
        * mix(GRASS_FIELD_FAR_SHADE, GRASS_LAWN_GROUND_SHADE, lawn);
    out.emissive = mix(mix(blade.root_color, blade.tip_color, pow(t, 0.8)), ground, matched);
    // For `fs_grass` (which doesn't otherwise read the base colour): x how
    // much it's lit as the ground is, w how much of a lawn it grows in.
    out.base_color = vec4<f32>(matched, 0.0, 0.0, lawn);
    // x: 1 for a far tuft's shape, which `fs_grass` lights more cheaply;
    // a lawn's blades too: they're a hand high at most, and the
    // screen-space searches darkened the gaps between them to specks. And
    // a flower's head: a flat head marched its contact shadows into
    // itself, in stripes across its petals (until later on 2026-12-29).
    // A head is 0.75, still not solid, and `fs_grass` lights it by its
    // own face.
    out.surface = vec3<f32>(select(select(0.0, 0.75, head), 1.0, far || lawn > 0.5),
        blade.roughness,
        blade.dryness);
    out.uv = vec2<f32>(side, t);
    out.tangent = vec4<f32>(along, 1.0);
    out.fade = 1.0;
    out.role = 0.0;
    // The tuft is the plant `lit_leaf` shades by.
    let spread = select(0.45, 0.6, kind == KIND_WEED) * height * widen + 0.05;
    let span = select(select(1.0, 2.2, kind == KIND_STALK), 0.45, kind == KIND_WEED) * height;
    out.item_middle = tuft.root + vec3<f32>(0.0, 0.5 * span, 0.0);
    out.item_half_size = vec3<f32>(spread, 0.5 * max(span, 0.05), spread);
    // Light down in the grass (`grass_cover_light`), by how far below the
    // grass's top this corner is: its share of the sun in `rise` (which
    // `fs_grass` dapples), and its share of the sky as foliage's x, the
    // occlusion on top of `lit_leaf`'s own foot shade; y below 0: no baked
    // foliage data.
    let top = height * 0.9;
    let depth = max(top - (world.y - tuft.root.y), 0.0);
    let light = grass_cover_light(depth, tuft_fill(tuft.packed));
    out.rise = light.x;
    out.foliage = vec4<f32>(light.y, -1.0, -1.0, -1.0);
    return out;
}

// The sun down in the grass, near the camera: not an even dimming but
// flecks of light between the blades' shadows, as many as `share` (the
// share that gets this deep). The flecks are fixed in the sun's beam, about
// three blades wide, so blades swaying through them flicker as real ones
// do; farther than they can be told apart, it's the even share.
const GRASS_DAPPLE_REACH: vec2<f32> = vec2<f32>(6.0, 16.0);
// A lawn's flecks: as wide as a blade (x, times its width) and soft (y,
// how far either side of a fleck's edge the light fades). Three blades
// wide with sharp edges, as a field's are, a lawn by the camera was all
// near-black blotches a hand wide (round 5, 2026-12-31), where a
// photographed mown lawn has only a fine, soft shade between its blades.
const GRASS_LAWN_DAPPLE: vec2<f32> = vec2<f32>(1.0, 0.45);
fn grass_sun_dapple(world: vec3<f32>, share: f32, lawn: f32) -> f32 {
    let near = 1.0 - smoothstep(GRASS_DAPPLE_REACH.x, GRASS_DAPPLE_REACH.y,
        distance(frame.camera_position.xyz, world));
    if near <= 0.0 || share > 0.98 {
        return share;
    }
    let toward = frame.sun_direction.xyz;
    let side = normalize(select(cross(toward, vec3<f32>(0.0, 1.0, 0.0)), vec3<f32>(1.0, 0.0, 0.0),
        abs(toward.y) > 0.99));
    let other = cross(toward, side);
    let size = max(grass_field.shape.y * mix(3.0, GRASS_LAWN_DAPPLE.x, lawn), 0.02);
    let beam = vec2<f32>(dot(world, side), dot(world, other)) / size;
    let fleck = grass_noise(beam, grass_seed() + 43u);
    // Value noise gathers round a half, so its middle is stretched out to
    // cover 0 to 1 more evenly before it's compared with the share.
    let even = clamp((fleck - 0.5) * 1.7 + 0.5, 0.0, 1.0);
    let soft = mix(0.1, GRASS_LAWN_DAPPLE.y, lawn);
    let lit = smoothstep(even - soft, even + soft, share);
    return mix(share, lit, near);
}

@fragment
fn fs_grass(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let facing = select(-1.0, 1.0, front);
    // A lawn's blades are lit nearly as the ground under them is, whichever
    // side is seen: short and close, their tops make one surface, and lit
    // by their own upright faces each tuft showed as a dark speck on the
    // lawn's ground.
    // Farther off they're lit wholly as the ground is: upright, with all of
    // the sky and sun the ground gets and none through them.
    let matched = in.base_color.x;
    // A blade's upper part is lit more as the open ground it stands on is
    // (`GRASS_TIP_UP`): facing up, with the sky and sun over the grass and
    // none through it. From above what shows of a meadow is its tips,
    // catching the sun with dark only in the gaps between them; lit by
    // their upright faces and the shade down in the grass, the blades near
    // the camera were a ring darker than the field past them. From eye
    // height it's mostly their lower sides, lit as they face.
    // Only once the camera is up over the grass (`GRASS_LOOKED_DOWN_ON`):
    // at eye height the near blades are lit as they always were.
    let ground = in.item_middle.y - in.item_half_size.y;
    let over = smoothstep(GRASS_LOOKED_DOWN_ON.x, GRASS_LOOKED_DOWN_ON.y,
        frame.camera_position.y - ground);
    let tip_up = GRASS_TIP_UP * smoothstep(GRASS_TIP_UP_FROM, 1.0, in.uv.y) * (1.0 - matched)
        * over;
    let open = matched + tip_up;
    let geometric = normalize(mix(normalize(in.normal) * facing, vec3<f32>(0.0, 1.0, 0.0),
        max(GRASS_LAWN_UP * in.base_color.w, open)));
    // Deep in the grass, what light gets there has come off and through
    // other blades, so it's their green, not the sky's blue: the blade's
    // colour taken again in proportion (`GRASS_DEEP_GREEN` of it by the
    // grass's floor). Lit by plain sky down there, a meadow's shade between
    // its blades was grey-blue where a real one's is a deep green.
    let deep = clamp((1.0 - in.foliage.x) / (1.0 - GRASS_DEEP_SKY), 0.0, 1.0)
        * (1.0 - matched);
    let own_hue = in.emissive / max(in.emissive.g, 1e-3);
    var shaded: Surface;
    // Looked down on, a near blade is a little lighter (`GRASS_LOOKED_DOWN_LIFT`),
    // so that with the gaps between them the blades round the camera average
    // the field past them, whose ground is the grass's own average.
    let lift = 1.0 + GRASS_LOOKED_DOWN_LIFT * over * (1.0 - matched);
    shaded.base_color = in.emissive * lift * mix(vec3<f32>(1.0), min(own_hue, vec3<f32>(1.0)),
        GRASS_DEEP_GREEN * deep);
    shaded.metalness = 0.0;
    shaded.roughness = in.surface.y;
    shaded.normal = geometric;
    shaded.emissive = vec3<f32>(0.0);
    shaded.opacity = 1.0;
    let screen = screen_occlusion(in.clip_position.xy);
    // Light down in the grass (`grass_cover_light`), less where snow has
    // settled among the blades: it fills the dark between them, as bright
    // as the snow on open ground.
    var sky = clamp(in.foliage.x, 0.0, 1.0);
    var sun = grass_sun_dapple(in.world_position, clamp(in.rise, 0.0, 1.0), in.base_color.w);
    if frame.weather.y > 0.0 && frame.weather.z > 0.0 {
        // The tuft's root is its ground (`item_middle` is half its span
        // over it), so this works outside the weather field too.
        let settled = snow_among_blades_over(in.world_position,
            in.item_middle.y - in.item_half_size.y);
        sky = mix(sky, 1.0, settled);
        sun = mix(sun, 1.0, settled);
    }
    sky = mix(sky, 1.0, open);
    sun = mix(sun, 1.0, open);
    // A lawn's blades are too small for the screen's ambient occlusion,
    // which darkened each to a speck on the lawn seen from above.
    let occlusion = mix(pow(screen, LEAF_SCREEN_OCCLUSION), 1.0, in.base_color.w) * sky;
    // Dry blades let less light through.
    let through = grass_field.look.w * (1.0 - 0.6 * in.surface.z) * (1.0 - open);
    // Near tufts are `solid`: the screen-space searches a solid surface
    // makes (contact shadows, the bent sky normal, reflections' sky) darken
    // the deep gaps between blades, which roots near grass in the ground.
    // Far tufts (each picks its own distance, so there's no line) skip
    // them: there the gaps are smaller than a pixel and the searches' steps
    // were a third of the grass's scene-pass time.
    // Fewer of them take the searches farther from the camera, each tuft
    // dropping them at its own distance (`GRASS_CONTACT_FADE`), so the dark
    // they leave between the blades fades out with no edge.
    let contact = 1.0 - smoothstep(GRASS_CONTACT_FADE.x, GRASS_CONTACT_FADE.y,
        distance(frame.camera_position.xyz, in.world_position));
    let solid = in.surface.x < 0.5 && plant_random(in.item_middle.xz, 5u).x < contact;
    sun_through_cover = sun;
    leaf_self_shade = 0.0;
    // A flower's head is lit as its face points, not bent to its tuft's
    // shape: bent, its petals took bands of light and shade across them.
    let flower_head = abs(in.surface.x - 0.75) < 0.1;
    leaf_as_it_faces = select(tip_up, 1.0, flower_head);
    var color = vec3<f32>(0.0);
    if matched < 1.0 {
        // A leaf's tone and hue come from its normal (`leaf_tone`), which
        // across a blade gives each its own shade; across a flower's flat,
        // tilted head it laid bands of pink and purple over its petals.
        // A head takes one tone of its own.
        var leaf = in;
        if flower_head {
            let own = plant_random(in.item_middle.xz, 9u);
            leaf.normal = normalize(vec3<f32>(own.x - 0.5, 1.0, own.y - 0.5));
        }
        color = lit_leaf(leaf, shaded, geometric, 0.0, clamp(in.surface.y, 0.04, 1.0), occlusion,
            vec3<f32>(0.04), solid, through, false, false, 0.0);
    }
    if matched > 0.0 {
        // Lit as a leaf, its tuft's own shape still shaded it (darker round
        // its foot and on the tuft's far side) and the tufts stood out as
        // dots; lit as the ground is, plainly facing up, they're the ground.
        let up = vec3<f32>(0.0, 1.0, 0.0);
        // As rough as the ground: smoother, the blades caught the sun as
        // pale glints.
        let weather = weathered(in.world_position, up, up, in.emissive, 0.0,
            max(in.surface.y, GRASS_LAWN_GROUND_ROUGHNESS));
        let plain = shade_surface(in.world_position, up, weather.normal, in.clip_position.xy,
            weather.base_color, weather.metalness, weather.roughness, occlusion,
            vec3<f32>(0.04), false, false);
        color = mix(color, plain, matched);
    }
    let seen = fogged(frame.fog, frame.camera_position.xyz, in.world_position, color);
    return vec4<f32>(seen, 1.0);
}

// The scene pass's depth alone, drawn before its colour where the
// scene's depth didn't start from the prepass's (renderer/grass.rs): no
// colour is written.
@fragment
fn fs_grass_depth() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

// The depth and normal prepass: marked as a leaf's pixel, so ambient
// occlusion searches round it as round a plant's.
@fragment
fn fs_grass_prepass(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let facing = select(-1.0, 1.0, front);
    var normal = prepass_normal(normalize(mix(normalize(in.normal) * facing,
        vec3<f32>(0.0, 1.0, 0.0), max(GRASS_LAWN_UP * in.base_color.w, in.base_color.x))));
    normal.w = PREPASS_LEAF;
    return normal;
}
