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

// Width along a blade (0 at its root, 1 at its tip), as a share of its width.
const PROFILE_BLADE: u32 = 0u;
const PROFILE_LEAF: u32 = 1u;
const PROFILE_STEM: u32 = 2u;
const PROFILE_HEAD: u32 = 3u;

// Blades a tuft has and quads along each, near and far, by kind. Must
// match `SHAPES` in renderer/grass.rs.
fn tuft_shape(kind: u32, far: bool) -> vec2<u32> {
    switch kind {
        case 1u: { return select(vec2<u32>(6u, 4u), vec2<u32>(4u, 2u), far); }
        case 2u: { return select(vec2<u32>(4u, 4u), vec2<u32>(3u, 2u), far); }
        case 3u: { return select(vec2<u32>(5u, 3u), vec2<u32>(3u, 2u), far); }
        default: { return select(vec2<u32>(7u, 4u), vec2<u32>(4u, 2u), far); }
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
        default: { return min(1.0, 1.7 * (1.0 - t)) * (1.0 - 0.15 * t); }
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

// The tuft's own tint: its patch's tone and hue, which drift over the
// ground, so a meadow isn't one flat green.
fn tuft_tint(place: vec2<f32>) -> vec3<f32> {
    let variation = grass_field.look.y;
    let seed = grass_seed();
    let tone = grass_noise2(place / 9.0, seed + 21u) - 0.5;
    let hue = grass_noise2(place / 23.0, seed + 23u) - 0.5;
    return vec3<f32>(1.0 + 0.5 * variation * hue, 1.0, 1.0 - 0.6 * variation * hue)
        * (1.0 + 0.9 * variation * tone);
}

// Blade `k` of the tuft at `root` (`packed` as the compute pass wrote it).
// `height` is the tuft's height, `widen` how much it spreads.
fn tuft_blade(root: vec3<f32>, packed: u32, k: u32, count: u32, height: f32, widen: f32)
    -> GrassBlade {
    let kind = tuft_kind(packed);
    let far = tuft_far(packed);
    let seed = tuft_seed(packed);
    let place = root.xz;
    let r = grass_hash4(grass_pcg(seed * 16u + k + 1u));
    let q = grass_hash4(grass_pcg(seed * 16u + k + 9001u));
    let turn = grass_unit(grass_pcg(seed + 3u)) * 6.2831853;
    let dryness = grass_dryness_at(place);
    let tint = tuft_tint(place) * (0.88 + 0.24 * r.x);
    let lean_amount = grass_field.form.z;
    let curvature = grass_field.form.w;
    // Fewer blades far off: each wider, so the tuft covers as much.
    let far_width = select(1.0, 1.55, far);

    var blade: GrassBlade;
    blade.root = root;
    blade.twist = (q.w - 0.5) * 1.2;
    blade.roughness = 0.6;
    blade.root_color = grass_field.root_color.rgb * tint;
    // Tips brown first as the grass dries.
    blade.tip_color = mix(grass_field.tip_color.rgb * tint, grass_field.dry_color.rgb,
        0.45 * dryness);
    blade.dryness = 0.35 * dryness;

    if kind == KIND_WEED {
        let variant = seed % 3u;
        let angle = turn + 6.2831853 * (f32(k) + 0.25 * r.y) / f32(count);
        blade.out = level_dir(angle);
        blade.profile = PROFILE_LEAF;
        blade.roughness = 0.5;
        let green = grass_field.tip_color.rgb * vec3<f32>(0.72, 0.86, 0.74) * tint;
        blade.root_color = green * 0.7;
        blade.tip_color = mix(green, grass_field.dry_color.rgb, 0.25 * dryness);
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
        let stem_angle = turn;
        let stem_out = level_dir(stem_angle);
        let stem_lean = (0.06 + 0.3 * grass_unit(grass_pcg(seed + 7u))) * (0.4 + lean_amount);
        let stem_bend = 0.1 + 0.35 * curvature;
        let stem_length = height * (1.0 + 0.35 * grass_unit(grass_pcg(seed + 8u)));
        let stem_green = mix(grass_field.root_color.rgb, grass_field.tip_color.rgb, 0.6) * tint;
        let straw = mix(grass_field.dry_color.rgb, grass_field.tip_color.rgb * tint, 0.25);
        let stem_color = select(mix(stem_green, straw, 0.6), stem_green, flower);
        if k == 0u {
            blade.out = stem_out;
            blade.length = stem_length;
            blade.lean = stem_lean;
            blade.bend = stem_bend;
            blade.width = max(0.025 * height, 0.018) * widen;
            blade.profile = PROFILE_STEM;
            blade.root_color = stem_color * 0.8;
            blade.tip_color = stem_color;
            blade.twist = 0.0;
            blade.dryness = select(0.6, blade.dryness, flower);
            return blade;
        }
        if k == 3u {
            // A leaf at its foot.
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
        let across = stem_angle + select(0.0, 1.5707963, k == 2u);
        blade.out = level_dir(across);
        blade.twist = 0.0;
        if flower {
            // A small flat flower: two crossed petal cards lying open.
            let size = height * 0.11 * (0.8 + 0.4 * grass_unit(grass_pcg(seed + 9u)))
                * mix(1.0, widen, 0.6);
            blade.root = top - vec3<f32>(blade.out.x, 0.0, blade.out.y) * 0.5 * size;
            blade.length = size;
            blade.lean = 1.45;
            blade.bend = 0.0;
            blade.width = size * 0.95;
            blade.profile = PROFILE_HEAD;
            let pick = grass_unit(grass_pcg(seed + 10u));
            let white = vec3<f32>(0.78, 0.78, 0.72);
            let yellow = vec3<f32>(0.72, 0.52, 0.04);
            let petal = select(select(grass_field.flower_color.rgb, yellow, pick < 0.75), white,
                pick < 0.4);
            blade.root_color = petal * 0.85;
            blade.tip_color = petal;
            blade.roughness = 0.55;
        } else {
            // A seed head: a narrow spike carrying on the stem's line.
            // A loose, nodding panicle rather than an ear of wheat.
            let size = height * 0.2 * (0.8 + 0.4 * grass_unit(grass_pcg(seed + 9u)));
            blade.root = top;
            blade.length = size;
            blade.lean = stem_lean + stem_bend;
            blade.bend = 0.45;
            blade.width = size * 0.13 * mix(1.0, widen, 0.6);
            blade.profile = PROFILE_HEAD;
            blade.root_color = straw * 0.95;
            blade.tip_color = straw * 1.1;
            blade.dryness = 0.7;
        }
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

    // Grass: blades fanning out from the tuft's foot.
    let angle = turn + 6.2831853 * (f32(k) / f32(count) + 0.35 * r.y);
    blade.out = level_dir(angle);
    let spread = 0.06 * height * widen;
    blade.root = root + vec3<f32>(blade.out.x, 0.0, blade.out.y) * spread * q.x;
    blade.length = height * (0.55 + 0.5 * r.z) * select(1.0, 1.1, k == 0u);
    blade.lean = (0.1 + 0.6 * lean_amount) * (0.35 + 0.9 * r.w);
    blade.bend = 0.12 + curvature * (0.3 + 1.1 * q.y);
    blade.width = grass_field.shape.y * (0.75 + 0.5 * q.z) * mix(1.0, widen, 0.7) * far_width;
    blade.profile = PROFILE_BLADE;
    // A few dead blades in every tuft, more as it dries: they flop over.
    if q.w < 0.05 + 0.65 * dryness {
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
    let height = grass_field.shape.x * grass_tall(tuft.root.xz, tuft_seed(tuft.packed)) * fade;
    var blade = tuft_blade(tuft.root, tuft.packed, k, shape.x, height, widen);

    let out3 = vec3<f32>(blade.out.x, 0.0, blade.out.y);
    let arc = blade_arc(blade.lean, blade.bend, t) * blade.length;
    let angle = blade.lean + blade.bend * t;
    let along = normalize(out3 * sin(angle) + vec3<f32>(0.0, cos(angle), 0.0));
    let flat = vec3<f32>(-blade.out.y, 0.0, blade.out.x);
    // Its flat side turns a little along it.
    let turned = blade.twist * t;
    let across = normalize(flat * cos(turned) + cross(along, flat) * sin(turned));
    let width = blade.width * blade_width_at(blade.profile, t);
    var rest = blade.root + out3 * arc.x + vec3<f32>(0.0, arc.y, 0.0)
        + across * (side - 0.5) * width;

    // Its face points out and up from the tuft, and is rounded across the
    // blade, so snow caps a tuft and thins down its sides.
    var face = normalize(cross(across, along));
    if dot(face, out3 * 0.5 + vec3<f32>(0.0, 1.0, 0.0)) < 0.0 {
        face = -face;
    }
    let normal = normalize(face + across * (side * 2.0 - 1.0) * 0.55);

    // Swayed by the same wind as every other plant; dead brush is stiff.
    let tall = select(height, height * 1.5, kind == KIND_STALK);
    let strength = grass_field.look.x * select(1.0, 0.3, kind == KIND_DEAD);
    let world = swayed_by(rest, vec4<f32>(tuft.root.y, 1.0 / max(tall, 0.05), strength, 0.0),
        frame.clock, vec2<f32>(-1.0, 1.0));

    var out: VertexOut;
    out.clip_position = frame.view_proj * vec4<f32>(world, 1.0);
    out.world_position = world;
    out.normal = normal;
    out.base_color = vec4<f32>(blade.root_color, 1.0);
    // The blade's colour here, from its root's to its tip's.
    out.emissive = mix(blade.root_color, blade.tip_color, pow(t, 0.8));
    out.surface = vec3<f32>(0.0, blade.roughness, blade.dryness);
    out.uv = vec2<f32>(side, t);
    out.tangent = vec4<f32>(along, 1.0);
    out.fade = 1.0;
    out.role = 0.0;
    // The tuft is the plant `lit_leaf` shades by.
    let spread = select(0.45, 0.6, kind == KIND_WEED) * height * widen + 0.05;
    let span = select(select(1.0, 1.4, kind == KIND_STALK), 0.45, kind == KIND_WEED) * height;
    out.item_middle = tuft.root + vec3<f32>(0.0, 0.5 * span, 0.0);
    out.item_half_size = vec3<f32>(spread, 0.5 * max(span, 0.05), spread);
    out.rise = 0.0;
    out.hangs = 0.0;
    // x: a little occlusion low in the tuft (on top of `lit_leaf`'s own
    // foot shade); y below 0: no baked foliage data.
    out.foliage = vec2<f32>(mix(0.7, 1.0, smoothstep(0.0, 0.6, t)), -1.0);
    return out;
}

@fragment
fn fs_grass(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let facing = select(-1.0, 1.0, front);
    let geometric = normalize(in.normal) * facing;
    var shaded: Surface;
    shaded.base_color = in.emissive;
    shaded.metalness = 0.0;
    shaded.roughness = in.surface.y;
    shaded.normal = geometric;
    shaded.emissive = vec3<f32>(0.0);
    shaded.opacity = 1.0;
    let screen = screen_occlusion(in.clip_position.xy);
    let occlusion = pow(screen, LEAF_SCREEN_OCCLUSION) * clamp(in.foliage.x, 0.0, 1.0);
    // Dry blades let less light through.
    let through = grass_field.look.w * (1.0 - 0.6 * in.surface.z);
    let color = lit_leaf(in, shaded, geometric, 0.0, clamp(in.surface.y, 0.04, 1.0), occlusion,
        vec3<f32>(0.04), true, through, false);
    let seen = fogged(frame.fog, frame.camera_position.xyz, in.world_position, color);
    return vec4<f32>(seen, 1.0);
}

// Measuring switches (AXCENITY_GRASS_PROBE, renderer/grass.rs): no
// lighting at all, and lighting without the light through the blade.
@fragment
fn fs_grass_flat(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let facing = select(-1.0, 1.0, front);
    let geometric = normalize(in.normal) * facing;
    let lit = in.emissive * (0.3 + 0.7 * max(dot(geometric, -frame.sun_direction.xyz), 0.0));
    return vec4<f32>(fogged(frame.fog, frame.camera_position.xyz, in.world_position, lit), 1.0);
}

@fragment
fn fs_grass_no_through(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let facing = select(-1.0, 1.0, front);
    let geometric = normalize(in.normal) * facing;
    let screen = screen_occlusion(in.clip_position.xy);
    let occlusion = pow(screen, LEAF_SCREEN_OCCLUSION) * clamp(in.foliage.x, 0.0, 1.0);
    let color = shade_surface(in.world_position, geometric, geometric, in.clip_position.xy,
        in.emissive, 0.0, clamp(in.surface.y, 0.04, 1.0), occlusion, vec3<f32>(0.04), true,
        false);
    let seen = fogged(frame.fog, frame.camera_position.xyz, in.world_position, color);
    return vec4<f32>(seen, 1.0);
}

// The depth and normal prepass: marked as a leaf's pixel, so ambient
// occlusion searches round it as round a plant's.
@fragment
fn fs_grass_prepass(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let facing = select(-1.0, 1.0, front);
    var normal = prepass_normal(normalize(in.normal) * facing);
    normal.w = PREPASS_LEAF;
    return normal;
}
