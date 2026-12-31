// Parts and imported models: physically based materials with texture maps,
// drawn into the HDR scene. Compiled after `lighting.wgsl`, which lights
// each pixel (`light_surface`). Also the shadow pass's and the sky's entry points.
// Followed by one `surface` function: surface.wgsl's, or a material's own
// (renderer/surface_shaders.rs), so this file must not define one.

// How the item's texture maps are read. Must match `MapsUniform` in
// renderer/types.rs.
struct Maps {
    // Which channel of each map holds its value: 1 in that channel, 0 in
    // the others.
    metalness: vec4<f32>,
    roughness: vec4<f32>,
    occlusion: vec4<f32>,
    opacity: vec4<f32>,
    // 1 to use 1 minus the value, for metalness, roughness, occlusion and opacity.
    invert: vec4<f32>,
    // x: normal map scale (0: no normal map), y: 1, or -1 to flip the
    // normal map's green, z: occlusion strength, w: 1 if opacity comes from
    // its own map rather than the base color's alpha.
    settings: vec4<f32>,
    // x: 1 if there's a specular map. y: 1 if the normal map holds only
    // red and green (BC5), so its blue is worked out from them. For
    // standard: z its detail map's tiling (0: none), w its strength
    // (`with_detail`); skin's values otherwise.
    specular: vec4<f32>,
    // The columns of a 2x2 matrix that scales and turns the texture
    // coordinates (read by the vertex shader).
    uv_matrix: vec4<f32>,
    // xy: added to the texture coordinates after `uv_matrix`.
    uv_offset: vec4<f32>,
    // How it's lit. x: the model (SHADING_STANDARD, _UNLIT, _TOON, _SKIN,
    // _HAIR or _CLOTH); for toon, y: its bands (0: read its ramp, bound in
    // the specular map's place), z: softness, w: highlight size; for skin,
    // hair and cloth, see skin.wgsl, hair.wgsl and cloth.wgsl; for
    // standard, y: a leaf's translucency, w its Season (2: thin cloth,
    // `lit_thin_cloth` whether or not it hangs).
    shading: vec4<f32>,
    // x: toon's rim light. Cloth's sheen colour (cloth.wgsl). For
    // standard: x its clear coat, y its height map's depth, w the coat's
    // roughness.
    toon: vec4<f32>,
    // The outline's linear color, then its width (0: none) in pixels of a
    // view 1080 pixels tall.
    outline: vec4<f32>,
    // The surface shader's values (`Material::surface_parameters`).
    params: array<vec4<f32>, 8>,
    // Its Weathering's look (aging.wgsl's `aged`): the shares of moss,
    // damp, rust and peeling paint; then grime's, the ground's height
    // (below -1e8: the item's own bottom), how high damp rises, and 1 for
    // bare wood under the paint plus the seed's fraction.
    aging: vec4<f32>,
    aging_place: vec4<f32>,
    // The levels the cut-out's alpha texture left out (texture_need.rs),
    // a wire's radius in units (`wire_spread`; 0 for anything else), then
    // how retroreflective it is (lighting.wgsl's `retroreflection`), and
    // the way the wood grain under its Weathering's paint runs (aging.wgsl's
    // `grain_of`; 0 for none).
    levels: vec4<f32>,
    // A leaf cut-out's opacity scale at each level of its alpha texture,
    // 0 to 11 (`leaf_coverage`; renderer/cut_out_levels.rs).
    coverage: array<vec4<f32>, 3>,
    // The inside of a mouth (`MouthShade`, `mouth_light`): its front
    // along the mesh's +Z, how far behind it it starts to darken, over how
    // far (0: not a mouth), and the darkest share of the light.
    mouth: vec4<f32>,
}

// The item's material textures. Color ones (base color, emission) are read
// through sRGB views, so samples are linear light; the rest hold plain
// values. A map an item doesn't have is a single white pixel, which
// changes nothing.
@group(1) @binding(0) var base_color_texture: texture_2d<f32>;
@group(1) @binding(1) var material_sampler: sampler;
@group(1) @binding(2) var<uniform> maps: Maps;
@group(1) @binding(3) var normal_texture: texture_2d<f32>;
@group(1) @binding(4) var metalness_texture: texture_2d<f32>;
@group(1) @binding(5) var roughness_texture: texture_2d<f32>;
@group(1) @binding(6) var occlusion_texture: texture_2d<f32>;
@group(1) @binding(7) var emissive_texture: texture_2d<f32>;
@group(1) @binding(8) var opacity_texture: texture_2d<f32>;
@group(1) @binding(9) var specular_texture: texture_2d<f32>;
// `material_sampler` with no anisotropic filtering, for cut-out tests.
@group(1) @binding(10) var cut_out_sampler: sampler;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(12) uv: vec2<f32>,
    @location(13) tangent: vec4<f32>,
    @builtin(vertex_index) index: u32,
}

// Animated meshes are posed once a frame, before any pass, by the posing
// pass (CO8, renderer/posing.rs, posing.wgsl): each skinned or morphed
// item's corners, leaned toward its blend shapes and moved by its joints,
// are in `posed_corners`, five words a corner from the first its instance's
// `skin.x` names.
@group(0) @binding(9) var<storage, read> posed_corners: array<u32>;

// Plants' packed data per corner (foliage W3b, ADR-0053,
// renderer/foliage.rs): one word a corner, 8 bits each of how open it is
// to the sky, its share of the wind's lean, its share of its item's
// flutter and a shade mask (a leaf's tint, bark's weathering), from the
// first corner an unposed instance's `skin.x` names when its `skin.y` is
// `FOLIAGE_CORNERS`.
@group(0) @binding(20) var<storage, read> foliage_corners: array<u32>;

// `skin.y` of an item at rest with foliage data. Must match `FOLIAGE` in
// renderer/foliage.rs.
const FOLIAGE_CORNERS: u32 = 4294967294u;

// A corner without foliage data: open, leaning by its height on the
// plant (`swayed_by`'s weight below 0), all of its item's flutter and no
// shade mask (below 0).
const NO_FOLIAGE: vec4<f32> = vec4<f32>(1.0, -1.0, 1.0, -1.0);

// `skin.y` of an item at rest whose corners' ledge widths are in the same
// table (`corner_ledge`). Must match `LEDGES` in renderer/foliage.rs.
const LEDGE_CORNERS: u32 = 4294967293u;

// `skin.y` of an item at rest whose corners' lowness (where water gathers,
// `corner_lows`) is in the table, a word a corner; and of one with both its
// ledge widths and its lowness, two words a corner, the ledge's first. Must
// match `LOWS` and `LEDGES_AND_LOWS` in renderer/foliage.rs.
const LOW_CORNERS: u32 = 4294967292u;
const LEDGE_LOW_CORNERS: u32 = 4294967291u;

// Whether an instance's `skin` has it at rest: not posed (0), or at rest
// with its corners' data in the table.
fn at_rest(skin: vec2<u32>) -> bool {
    return skin.y == 0u || skin.y == FOLIAGE_CORNERS || skin.y == LEDGE_CORNERS
        || skin.y == LOW_CORNERS || skin.y == LEDGE_LOW_CORNERS;
}

// Whether an instance's corners have their ledge widths in the table.
fn has_ledges(skin: vec2<u32>) -> bool {
    return skin.y == LEDGE_CORNERS || skin.y == LEDGE_LOW_CORNERS;
}

// Corner `index`'s ledge word, for an instance that `has_ledges`.
fn ledge_word(index: u32, skin: vec2<u32>) -> u32 {
    return foliage_corners[skin.x + index * select(1u, 2u, skin.y == LEDGE_LOW_CORNERS)];
}

// Where water gathers at corner `index` (renderer/foliage.rs's
// `lowness_words`, from a road's own marks): how low it lies (x: 0 on the
// crown to 1 at a curb's foot or round a manhole) and how worn by wheels
// it is (y), or below 0 for an item without the data.
fn corner_lows(index: u32, skin: vec2<u32>) -> vec2<f32> {
    if skin.y == LOW_CORNERS {
        return unpack4x8unorm(foliage_corners[skin.x + index]).xy;
    }
    if skin.y == LEDGE_LOW_CORNERS {
        return unpack4x8unorm(foliage_corners[skin.x + index * 2u + 1u]).xy;
    }
    return vec2<f32>(-1.0);
}

// How near straight up an item's own up has to be for its ledges to be the
// world's (`item_vertex`): within about 14 degrees.
const UPRIGHT: f32 = 0.97;

// The ledge corner `index` lies on (renderer/snow_caps.rs's `ledges`): how
// wide it is across the mesh's X and Z, in its own units (xy; as wide as can
// be for an item without the data), and the way out of the ledge at the
// corner across X and Z (zw: a unit long at the ledge's edge, nothing in
// its middle; on a rounded ledge's band, the way to its edge). A width is
// its logarithm in 8 bits over `LEDGE_OCTAVES` octaves, half each side of
// 1, the top code as wide as can be.
const LEDGE_OCTAVES: f32 = 20.0;
fn corner_ledge(index: u32, skin: vec2<u32>) -> vec4<f32> {
    if !has_ledges(skin) {
        return vec4<f32>(65504.0, 65504.0, 0.0, 0.0);
    }
    let word = ledge_word(index, skin);
    let codes = vec2<f32>(f32(word & 255u), f32((word >> 8u) & 255u));
    let wide = select(exp2(codes / 254.0 * LEDGE_OCTAVES - LEDGE_OCTAVES * 0.5),
        vec2<f32>(65504.0), codes > vec2<f32>(254.5));
    let out = (vec2<f32>(f32((word >> 16u) & 63u), f32((word >> 22u) & 63u)) - 32.0) / 31.0;
    return vec4<f32>(wide, out);
}

// How far in from its ledge's outer edge corner `index` lies, as a share
// of the ledge's narrower width (renderer/snow_caps.rs's `INWARD_MOST`):
// 0 on the edge, and below 0 for a corner past the band or on a ledge not
// rounded over (or an item without the data).
const LEDGE_INWARD_MOST: f32 = 0.3;
fn corner_inward(index: u32, skin: vec2<u32>) -> f32 {
    if !has_ledges(skin) {
        return -1.0;
    }
    let code = ledge_word(index, skin) >> 28u;
    return select(f32(code) / 14.0 * LEDGE_INWARD_MOST, -1.0, code == 15u);
}

// Corner `index`'s foliage data, as its instance's `skin` finds it, or
// `NO_FOLIAGE`.
fn corner_foliage(index: u32, skin: vec2<u32>) -> vec4<f32> {
    if skin.y != FOLIAGE_CORNERS {
        return NO_FOLIAGE;
    }
    return unpack4x8unorm(foliage_corners[skin.x + index]);
}

// Words per posed corner. Must match `POSED_WORDS` in posing.wgsl.
const POSED_WORDS: u32 = 5u;
// A zero direction. Must match `ZERO_DIRECTION` in posing.wgsl.
const ZERO_DIRECTION: u32 = 0x80008000u;

// A direction from its octahedral word (`octahedral` in posing.wgsl).
fn from_octahedral(word: u32) -> vec3<f32> {
    if word == ZERO_DIRECTION {
        return vec3<f32>(0.0);
    }
    let p = unpack2x16snorm(word);
    var v = vec3<f32>(p, 1.0 - abs(p.x) - abs(p.y));
    let t = max(-v.z, 0.0);
    v.x += select(t, -t, v.x >= 0.0);
    v.y += select(t, -t, v.y >= 0.0);
    return normalize(v);
}

// The position of posed corner `at`.
fn posed_position(at: u32) -> vec3<f32> {
    let word = at * POSED_WORDS;
    return bitcast<vec3<f32>>(vec3<u32>(posed_corners[word], posed_corners[word + 1u],
        posed_corners[word + 2u]));
}

// The last word of the corner before a posed face's own that holds its
// wrinkle weights. Must match `WRINKLE_MARK` in renderer/posing.rs.
const WRINKLE_MARK: u32 = 0x57524b4cu;

// A posed face's wrinkle weights (skin.wgsl's `skin_wrinkle`): sixteen
// bytes, region 0 in the first word's lowest, in the corner just before
// its own (renderer/posing.rs `wrinkle_header`). All 0 for an item at
// rest, one whose material has no wrinkle map, or one posed without them.
fn item_wrinkles(skin: vec2<u32>) -> vec4<u32> {
    if at_rest(skin) || skin.x == 0u || maps.shading.x != SHADING_SKIN
        || maps.specular.x <= 0.0 {
        return vec4<u32>(0u);
    }
    let word = (skin.x - 1u) * POSED_WORDS;
    if posed_corners[word + 4u] != WRINKLE_MARK {
        return vec4<u32>(0u);
    }
    return vec4<u32>(posed_corners[word], posed_corners[word + 1u], posed_corners[word + 2u],
        posed_corners[word + 3u]);
}

struct Posed {
    position: vec3<f32>,
    normal: vec3<f32>,
    tangent: vec3<f32>,
}

// Corner `index` of an item as its `skin` has it: from the posed corners
// (`skin.y` not 0: posed this frame, from corner `skin.x`), or at rest.
fn pose_corner(index: u32, skin: vec2<u32>, rest_position: vec3<f32>, rest_normal: vec3<f32>,
    tangent: vec3<f32>) -> Posed {
    if at_rest(skin) {
        return Posed(rest_position, rest_normal, tangent);
    }
    let at = skin.x + index;
    let word = at * POSED_WORDS;
    return Posed(posed_position(at), from_octahedral(posed_corners[word + 3u]),
        from_octahedral(posed_corners[word + 4u]));
}

fn unit_or_zero(v: vec3<f32>) -> vec3<f32> {
    let length_squared = dot(v, v);
    return select(vec3<f32>(0.0), v * inverseSqrt(length_squared), length_squared > 0.0);
}

// Where `world` is bent by the frame's wind: `swayed_by` (sway.wgsl) at
// this frame's time, by the corner's `foliage` data (`corner_foliage`):
// its shares of the lean and the flutter, and by as much of the wind as
// reaches it past what shelters it (lighting.wgsl's `wind_open`).
// Then pushed aside by what stands or moves among its leaves
// (`touched_plant`).
fn swayed(world: vec3<f32>, sway: vec4<f32>, foliage: vec4<f32>) -> vec3<f32> {
    return touched_plant(world,
        swayed_by(world, sway, frame.clock, foliage.yz, wind_open(world)), sway, foliage.yz);
}

// The farthest something pushing through a plant moves a corner aside, as
// a share of its height. Must match `TOUCH_REACH` in draw_list.rs, which
// bounds the plant by it (`Sway::touch_reach`).
const TOUCH_REACH: f32 = 0.35;

// A swaying plant's corner `moved` (from `rest`, bent by the wind) pushed
// aside by what's in the plant (lighting.wgsl's `plant_touch_at`): out of
// its way, by as much as the corner gives (its foliage `weights.x`, or its
// height up the plant as a share, so a bush's foot and a tree's trunk stay
// put while twigs and leaves part), at most `TOUCH_REACH` of the plant's
// height, its top dropping a little so a branch keeps its length. What
// doesn't lean (strength 0) or hangs isn't pushed.
fn touched_plant(rest: vec3<f32>, moved: vec3<f32>, sway: vec4<f32>, weights: vec2<f32>)
    -> vec3<f32> {
    if frame.plant_touch.x < 0.5 || sway.z <= 0.0 || sway.y <= 0.0 {
        return moved;
    }
    let height = 1.0 / sway.y;
    let up = clamp((rest.y - sway.x) * sway.y, 0.0, 1.0);
    let give = select(up, min(weights.x, 1.0), weights.x >= 0.0);
    if give <= 0.0 {
        return moved;
    }
    let touch = plant_touch_at(rest.xz, rest.y - 0.1, rest.y + 0.25, 0.1 + 0.15 * height);
    if touch.z <= 0.0 {
        return moved;
    }
    let aside = min(touch.w * give, TOUCH_REACH * height);
    let level = touch.xy / touch.z * aside;
    let drop = min(0.5 * aside * aside * sway.y, aside);
    return moved + vec3<f32>(level.x, -drop, level.y);
}

// Per draw item. Must match `InstanceRaw` in renderer.rs.
struct InstanceIn {
    @location(2) model_0: vec4<f32>,
    @location(3) model_1: vec4<f32>,
    @location(4) model_2: vec4<f32>,
    @location(5) model_3: vec4<f32>,
    @location(6) normal_0: vec3<f32>,
    @location(7) normal_1: vec3<f32>,
    @location(8) normal_2: vec3<f32>,
    @location(9) base_color: vec4<f32>, // rgb, opacity
    // Light given off, then how much of the item is drawn (see `dithered_out`).
    @location(10) emissive_fade: vec4<f32>,
    // Metalness, roughness, alpha cutoff, and how many units one copy of
    // the texture covers (0 keeps the mesh's own coordinates).
    @location(11) surface: vec4<f32>,
    // Where the item's posed corners start, and 1 if it's posed (0: drawn
    // at rest; see `pose_corner`).
    @location(14) skin: vec2<u32>,
    // How it sways in the wind (see `swayed`); w's whole part is its decal role
    // (`ROLE_CHARACTER`, `ROLE_DECAL`, else 0) plus four times its weather
    // code (`item_role`, `item_weather`).
    @location(15) sway: vec4<f32>,
}

// `DrawItem::decal_role` (renderer/lighting.rs's `instance_raw`): a
// character's item, which projected decals that ignore characters leave
// bare, and a Part's Decal, drawn a hair toward the camera.
const ROLE_CHARACTER: f32 = 1.0;
const ROLE_DECAL: f32 = 2.0;

// An item's decal role, from the whole part of its `sway.w` (or its
// `VertexOut::role`), which also carries its weather code.
fn item_role(code: f32) -> f32 {
    let whole = floor(code);
    return whole - 4.0 * floor(whole / 4.0);
}

// An item's `WeatherSurface` (lighting.wgsl's `WEATHER_INTERIOR` and
// `WEATHER_EXTERIOR`, else 0), from the same.
fn item_weather(code: f32) -> f32 {
    let quarters = floor(floor(code) / 4.0);
    return quarters - 16.0 * floor(quarters / 16.0);
}

// Added to `VertexOut::role` for something that hangs (`item_hangs`).
const HANGING: f32 = 64.0;

// Whether `VertexOut::role` says its item hangs.
fn item_hangs(code: f32) -> bool {
    return code >= HANGING;
}
// The prepass normal's w on a cut-out's pixel (1 on others, 0.5 on a
// character's). Must match `PREPASS_CUT_OUT` in ray_shadows.wgsl and
// ray_ao.wgsl.
const PREPASS_CUT_OUT: f32 = 0.875;
// The prepass normal's w on a cut-out pixel of the standard material
// (`fs_prepass_standard`), whose depth the scene pass's depth start keeps
// exactly (depth_start.wgsl): near enough `PREPASS_CUT_OUT` that everything
// else reads it as that. A surface shader's cut-outs are lit with a depth
// test of their own and keep `PREPASS_CUT_OUT`.
const PREPASS_STANDARD_CUT_OUT: f32 = 0.85;
// The same on a character's cut-out pixel (hair cards): read as a
// character's (0.5) by everything but the depth start.
const PREPASS_CHARACTER_CUT_OUT: f32 = 0.625;
// The prepass normal's w on a pixel of a leaf that lets light through but
// isn't cut out (a translucent standard material): ssao.wgsl's `is_cut_out`
// reads it as a cut-out's, and nothing else as anything but solid that isn't
// reflective (screen-space and ray traced reflections trace only 1 and up;
// ray traced shadows' and AO's cut-out test is 0.875 ± 0.05).
const PREPASS_LEAF: f32 = 0.75;
// How far toward the camera a Decal's depth is moved, in clip-space depth
// (0 to 1): many times the depth's rounding, so it always wins over the
// face it lies on, yet far less than anything placed in front of it.
const DECAL_DEPTH_BIAS: f32 = 1e-6;

struct VertexOut {
    // Invariant, so the prepass and the moving items' motion pass
    // (`vs_motion`) put a corner at exactly the same depth.
    @builtin(position) @invariant clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Flat: the item's own, the same at every corner. Interpolated, the
    // opacity of a solid item could come out a hair under 1 in places,
    // which then weren't treated as solid.
    @location(2) @interpolate(flat) base_color: vec4<f32>,
    @location(3) emissive: vec3<f32>,
    @location(4) surface: vec3<f32>,
    @location(5) uv: vec2<f32>,
    @location(6) tangent: vec4<f32>,
    @location(7) @interpolate(flat) fade: f32,
    // Its decal role (`ROLE_CHARACTER`, `ROLE_DECAL`, else 0) plus four
    // times its weather code (`item_role`, `item_weather`), plus
    // `HANGING` for something that hangs (`Sway::hanging`: drapes,
    // washing), which lets light through as cloth does, not as a leaf
    // (`item_hangs`). (One value: with the pixel's facing, a GPU passes
    // at most 16 from vertex to pixel.)
    @location(8) @interpolate(flat) role: f32,
    // The middle of the item and half its size, for leaves (`leaf_canopy`).
    @location(9) @interpolate(flat) item_middle: vec3<f32>,
    @location(10) @interpolate(flat) item_half_size: vec3<f32>,
    // How far the snow lying on the item lifted this point, in units
    // (lighting.wgsl's `snow_cap`): above 0 it's the slab of snow itself.
    @location(11) rise: f32,
    // A face's wrinkle weights (`item_wrinkles`), sixteen bytes; all 0 for
    // anything without them.
    @location(12) @interpolate(flat) wrinkle: vec4<u32>,
    // A plant's baked data (`corner_foliage`): how open it is to the sky,
    // and its shade mask (below 0 for an item without the data); and where
    // water gathers on a road (zw, `corner_lows`: how low, how worn; below
    // 0 without the data).
    @location(13) foliage: vec4<f32>,
    // How high the top of the snow lying on the item stands over this
    // point, in units (`item_vertex`): its slab's side is `rise` of it (x).
    // And how its top leans out where it's rounded over its ledge's edge
    // (`SNOW_PILLOW`), across the ground: the slope of the top, toward the
    // edge (yz). (One output: a small GPU passes 16 from vertex to pixel.)
    @location(14) slab: vec3<f32>,
}

@vertex
fn vs_main(vertex: VertexIn, instance: InstanceIn) -> VertexOut {
    var out = item_vertex(vertex, instance);
    if item_role(out.role) == ROLE_DECAL {
        // Toward the camera: the greater depth, reversed.
        out.clip_position.z += DECAL_DEPTH_BIAS * out.clip_position.w;
    }
    return out;
}

// A corner of an item, posed, swayed and placed (`vs_main`'s work, shared
// with `vs_outline`).
fn item_vertex(vertex: VertexIn, instance: InstanceIn) -> VertexOut {
    let model = mat4x4<f32>(instance.model_0, instance.model_1, instance.model_2, instance.model_3);
    let normal_matrix = mat3x3<f32>(instance.normal_0, instance.normal_1, instance.normal_2);
    let posed = pose_corner(vertex.index, instance.skin, vertex.position, vertex.normal,
        vertex.tangent.xyz);
    let foliage = corner_foliage(vertex.index, instance.skin);
    var world_position = vec4<f32>(swayed((model * vec4<f32>(posed.position, 1.0)).xyz,
        instance.sway, foliage), 1.0);
    let world_normal = normal_matrix * posed.normal;
    // A wire's tube far away: spread to a pixel, faded below (`wire_spread`).
    let wire = wire_spread(world_position.xyz, world_normal, instance.skin);
    world_position = vec4<f32>(wire.xyz, 1.0);

    var out: VertexOut;
    out.wrinkle = item_wrinkles(instance.skin);
    // Painted Interior or Exterior, the item takes the weather so
    // (lighting.wgsl's `weather_sample_as`), snow slab included.
    item_weather_code = item_weather(instance.sway.w);
    item_is_character = item_role(instance.sway.w) == ROLE_CHARACTER;
    // Snow with a thickness lies on a solid thing as a slab: the corners
    // that face up rise by its depth. Not on what's see-through or cut out
    // (leaves take snow by their crown, `lit_leaf`), on what sways or is
    // posed, or on a decal.
    let moves = instance.sway.z > 0.0 || fract(instance.sway.w) > 0.0;
    let hangs = instance.sway.y < 0.0 && moves;
    out.rise = 0.0;
    out.slab = vec3<f32>(0.0);
    if frame.weather.y > 0.0 && frame.weather.z > 0.0 && instance.base_color.a >= 1.0
        && instance.surface.z <= 0.0 && !moves && at_rest(instance.skin)
        && item_role(instance.sway.w) != ROLE_DECAL && !is_strand_corner(vertex.tangent.w)
        && maps.levels.y <= 0.0 {
        let facing = world_normal / max(length(world_normal), 1e-6);
        // No taller than the item is narrow: snow on a picket or a post top
        // stands about as high as the top is wide, not as deep as on a
        // table (`SNOW_CAP_ROOM`). The item's box, across the ground.
        let across = 0.5 * vec2<f32>(
            abs(instance.model_0.x) + abs(instance.model_1.x) + abs(instance.model_2.x),
            abs(instance.model_0.z) + abs(instance.model_1.z) + abs(instance.model_2.z));
        // Nor taller than a share of how narrow the ledge it lies on is
        // (`corner_ledge`, its widths in the mesh's units times the item's
        // stretch along them): a windowsill on a house drawn as one model
        // takes a thin cap, not the roof's slab (`SNOW_LEDGE_ROOM`).
        let on = corner_ledge(vertex.index, instance.skin);
        let ledge = on.xy * vec2<f32>(length(instance.model_0.xyz), length(instance.model_2.xyz));
        let narrow = min(ledge.x, ledge.y);
        // A corner on none of an upright item's ledges takes no snow. The
        // ledges are found in the mesh's own space, where a model is fitted
        // to a unit box; stretched to the item's size, a face that doesn't
        // face up there can face up in the world. Until 2026-12-14 such
        // corners rose by the whole depth of the snow: the bevels under the
        // pickets' tops in Paul's Overgrown Street (one model 7.5 by 5 by 88
        // units) stood a sliver of snow a foot high over every picket. A
        // tilted item's ledges don't lie up, so its corners keep the item's
        // own limit.
        let upright = normalize(instance.model_1.xyz).y > UPRIGHT;
        let off_ledges = has_ledges(instance.skin) && upright && on.x > 65000.0;
        let room = min(SNOW_CAP_ROOM * 2.0 * min(across.x, across.y), SNOW_LEDGE_ROOM * narrow);
        out.rise = select(min(snow_cap(world_position.xyz, facing.y), room), 0.0, off_ledges);
        // How high the slab's top stands here, as a level corner here
        // rises: what its side's rounding runs down from
        // (`snow_slab_rounded`). Found in the fragment shader from the
        // place alone until 2026-12-15, it was the snow's whole depth where
        // the ledge held less, and the side's top was already turned away
        // from the top's: a crease along every step's edge.
        out.slab.x = select(min(snow_cap(world_position.xyz, 1.0), room), 0.0, off_ledges);
        let way_out = instance.model_0.xyz * on.z + instance.model_2.xyz * on.w;
        let level = vec2<f32>(way_out.x, way_out.z);
        let far_out = length(level);
        // On a ledge made of many faces the snow is rounded over the edge,
        // a cushion (`SNOW_PILLOW`): the rim rises a share of the depth
        // (none on a sheet's open edge) and the top swells to its whole
        // depth over a band in from the edge, leaning out as it falls.
        let inward = corner_inward(vertex.index, instance.skin);
        let rounded = inward >= 0.0 && out.rise > 0.0;
        if rounded {
            // In units: the share of the narrower width in the mesh, times
            // the item's stretch along the way to the edge.
            let stretch = select(1.0, far_out / max(length(on.zw), 1e-5), far_out > 1e-5);
            let from_edge = inward * min(on.x, on.y) * stretch;
            let band = max(min(SNOW_PILLOW.x * narrow, SNOW_PILLOW.y * out.slab.x), 1e-4);
            let t = saturate(from_edge / band);
            let edge = select(0.0, SNOW_PILLOW.z, far_out > 1e-5 || inward > 0.0);
            let full = out.rise;
            out.rise = full * mix(edge, 1.0, 1.0 - (1.0 - t) * (1.0 - t));
            let slope = min((1.0 - edge) * full * 2.0 * (1.0 - t) / band, SNOW_PILLOW.w);
            let lean = select(vec2<f32>(0.0), level / far_out * slope, far_out > 1e-5);
            out.slab = vec3<f32>(out.slab.x, lean);
        }
        world_position.y += out.rise;
        // The snow's top is drawn in from its ledge's edge, so the slab's
        // sides (the skirt, from the thing's edge up to the top) lean in
        // as a heap's do: by a share of how far it rose (`SNOW_CAP_LEAN`),
        // and no further than leaves the ledge most of its top, nor past
        // the ledge's next corner inward (the way out is shortened to the
        // room there is, renderer/snow_caps.rs's `ledges`).
        // (Not a corner of a rounded ledge's band: its way out is the way
        // to the edge, and it isn't drawn in.)
        if far_out > 1e-5 && !(rounded && inward > 0.0) {
            let drawn_in = min(SNOW_CAP_LEAN.x * out.rise, SNOW_CAP_LEAN.y * narrow)
                * min(length(on.zw), 1.0);
            world_position = vec4<f32>(world_position.x - level.x / far_out * drawn_in,
                world_position.y, world_position.z - level.y / far_out * drawn_in,
                world_position.w);
        }
    }
    out.clip_position = select(frame.view_proj * world_position, FALLEN,
        fallen_leaf(foliage.w));
    out.world_position = world_position.xyz;
    out.normal = world_normal;
    out.foliage = vec4<f32>(foliage.xw, corner_lows(vertex.index, instance.skin));
    out.base_color = instance.base_color;
    out.emissive = instance.emissive_fade.xyz;
    out.fade = wire_faded(instance.emissive_fade.w, wire.w);
    out.role = floor(instance.sway.w) + select(0.0, HANGING, hangs);
    out.item_middle = instance.model_3.xyz;
    out.item_half_size = 0.5 * vec3<f32>(length(instance.model_0.xyz),
        length(instance.model_1.xyz), length(instance.model_2.xyz));
    out.surface = instance.surface.xyz;
    let tile = instance.surface.w;
    var uv = vertex.uv;
    if (tile > 0.0) {
        // The coordinates are distances on the unit mesh. Scale them by
        // how long those edges are on this part, so the texture repeats
        // every `tile` units instead of stretching once across it.
        let along_u = (model * vec4<f32>(posed.tangent, 0.0)).xyz;
        let v_dir = cross(posed.normal, posed.tangent) * vertex.tangent.w;
        let along_v = (model * vec4<f32>(v_dir, 0.0)).xyz;
        uv = uv * vec2<f32>(length(along_u), length(along_v)) / tile;
    }
    // Then the material's own tiling, turn and offset.
    out.uv = mat2x2<f32>(maps.uv_matrix.xy, maps.uv_matrix.zw) * uv + maps.uv_offset.xy;
    // A direction along the surface, so it stretches with the shape: the
    // way the placed texture's U runs, so a turned or mirrored normal map
    // still tips the surface the way its picture shows.
    // A hairstyle's mesh under its locks marks how much darker it's drawn
    // in its tangent's `w` (hair.wgsl's `under_layer`): its handedness is
    // the sign alone, and the darkness goes on in `rise` (below 0, no snow).
    let under = under_layer(vertex.tangent.w);
    let handed = select(vertex.tangent.w, sign(vertex.tangent.w), under > 0.0);
    out.tangent = placed_tangent((model * vec4<f32>(posed.tangent, 0.0)).xyz,
        (model * vec4<f32>(cross(posed.normal, posed.tangent), 0.0)).xyz, handed);
    if under > 0.0 {
        out.rise = under_rise(under);
    }
    // The inside of a mouth: how far into its darkening this corner lies
    // (0 to 1), in `rise` below -1 (it takes no snow).
    if maps.mouth.z > 0.0 {
        out.rise = -1.0 - saturate((maps.mouth.x - vertex.position.z - maps.mouth.y) / maps.mouth.z);
    }
    if is_strand_corner(vertex.tangent.w) {
        // A hair strand's corner, spread across it (hair.wgsl's
        // `strand_spread`): it carries the way the strand runs, and in
        // `slab` (snow's, which strands never take) how far along the
        // strand it is, how much of what's drawn it covers and the
        // strand's own value.
        let along = (model * vec4<f32>(posed.tangent, 0.0)).xyz;
        let parts = strand_parts(vertex.tangent.w);
        // Drawn a little nearer, over the hairstyle's own mesh.
        out.clip_position = frame.view_proj
            * vec4<f32>(strand_lifted(world_position.xyz, frame.camera_position.xyz), 1.0);
        let width = strand_seen_width(parts.x * length(instance.model_1.xyz),
            (model * vec4<f32>(posed.normal, 0.0)).xyz,
            frame.camera_position.xyz - world_position.xyz);
        let spread = strand_spread(out.clip_position, along, width, sign(vertex.tangent.w),
            frame.view_proj, 1.0 / max(frame.ambient_occlusion.zw, vec2<f32>(1e-6)));
        out.clip_position = vec4<f32>(out.clip_position.xy + spread.xy, out.clip_position.zw);
        out.tangent = vec4<f32>(along, STRAND_MARK);
        out.slab = vec3<f32>(parts.y, spread.z, strand_value(vertex.uv));
        out.rise = strand_rise(sign(vertex.tangent.w));
    }
    return out;
}

// A wire's tube (`Material::wire_radius`, `maps.levels.y` its radius in
// units) is never drawn thinner than this many pixels across: thinner, its
// triangles fall between pixels' middles and it breaks into dots.
const WIRE_LEAST_PIXELS: f32 = 1.0;
// Below this share of a pixel a wire covers, it isn't drawn at all.
const WIRE_GONE: f32 = 0.04;

// A corner `world` of a wire's tube, whose normal there (`normal`) points
// out from its middle: moved out so the tube is at least
// `WIRE_LEAST_PIXELS` across on screen (xyz), and the share of that the
// wire really covers (w: 1 where it's wide enough, and for anything that
// isn't a wire). A wire is drawn with the see-through items (not in the
// prepass); the shadow pass and the moving items' motion pass, which have
// no material, leave it as it is: a far wire's shadow is a hair thinner.
fn wire_spread(world: vec3<f32>, normal: vec3<f32>, skin: vec2<u32>) -> vec4<f32> {
    let radius = maps.levels.y;
    if radius <= 0.0 || !at_rest(skin) {
        return vec4<f32>(world, 1.0);
    }
    let out = normalize_or_zero(normal);
    let middle = world - out * radius;
    // Pixels a unit across at the middle's depth (`strand_spread`'s way).
    let depth = abs((frame.view_proj * vec4<f32>(middle, 1.0)).w);
    let pixels = 1.0 / max(frame.ambient_occlusion.zw, vec2<f32>(1e-6));
    let scale = length(vec3<f32>(frame.view_proj[0].y, frame.view_proj[1].y,
        frame.view_proj[2].y));
    let real = 2.0 * radius * scale * 0.5 * pixels.y / max(depth, 1e-6);
    if real >= WIRE_LEAST_PIXELS {
        return vec4<f32>(world, 1.0);
    }
    return vec4<f32>(middle + out * radius * WIRE_LEAST_PIXELS / max(real, 1e-9),
        real / WIRE_LEAST_PIXELS);
}

// An item's fade for a corner of a wire spread to `cover` of a pixel's
// share (`wire_spread`): how much of it is drawn, which `main_pixel`
// blends it by (none below `WIRE_GONE`). Anything else keeps its own.
fn wire_faded(fade: f32, cover: f32) -> f32 {
    if cover >= 1.0 {
        return fade;
    }
    let shown = select(fade, 2.0 - fade, fade > 1.0);
    return select(shown * cover, 0.0, cover < WIRE_GONE);
}

// The tangent (`xyz`, and its handedness in `w`) of the texture as the
// material places it (`maps.uv_matrix`), from the mesh's own: U running
// along `along`, the texture's up along `up` times `w` (`mapped_normal`'s
// frame). One step along the placed U is the placement's inverse's first
// column in the mesh's (u, v), here with V's direction as minus up; a
// mirrored placement flips the handedness. A copy of the texture is taken
// to be as wide as it is tall on the surface. With no placement it's the
// mesh's own tangent.
fn placed_tangent(along: vec3<f32>, up: vec3<f32>, w: f32) -> vec4<f32> {
    let m = maps.uv_matrix;
    if m.y == 0.0 && m.z == 0.0 && m.x > 0.0 && m.w > 0.0 {
        return vec4<f32>(along, w);
    }
    // Columns (m.x, m.y) and (m.z, m.w): the inverse's first column is
    // (m.w, -m.y) over the determinant.
    let det = m.x * m.w - m.z * m.y;
    let mirrored = select(1.0, -1.0, det < 0.0);
    let u = normalize_or_zero(along);
    let b = normalize_or_zero(up) * w;
    return vec4<f32>((u * m.w + b * m.y) * mirrored * length(along), w * mirrored);
}

// `v` at unit length, or zero for a zero `v`.
fn normalize_or_zero(v: vec3<f32>) -> vec3<f32> {
    let length_squared = dot(v, v);
    return select(vec3<f32>(0.0), v * inverseSqrt(length_squared), length_squared > 1e-20);
}

// An outline's corner: the item's, pushed out on screen along its normal
// by the outline's width, the same number of pixels however far away it
// is. Only back faces are kept (`fs_outline`), so the line shows just past
// the item's silhouette, hidden by the item itself everywhere else.
@vertex
fn vs_outline(vertex: VertexIn, instance: InstanceIn) -> VertexOut {
    var out = item_vertex(vertex, instance);
    // `frame.ambient_occlusion.zw` is 1 over the scene's size in pixels.
    let size = 1.0 / frame.ambient_occlusion.zw;
    // Never under one pixel, so a small view still shows it.
    let pixels = max(maps.outline.w * size.y / 1080.0, 1.0);
    // The normal's direction on screen, in pixels (so the view's shape
    // doesn't squash it).
    let across = (frame.view_proj * vec4<f32>(out.normal, 0.0)).xy * size;
    if dot(across, across) > 1e-12 {
        let push = normalize(across) * pixels * 2.0 / size;
        out.clip_position = vec4<f32>(out.clip_position.xy + push * out.clip_position.w,
            out.clip_position.zw);
    }
    return out;
}

// The outline's color, unlit but fogged, on back faces only. Cut-out holes
// aren't followed: the outline is of the whole mesh.
@fragment
fn fs_outline(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if front || dithered_out(in.fade, in.clip_position.xy) {
        discard;
    }
    let seen = fogged(frame.fog, frame.camera_position.xyz, in.world_position, maps.outline.rgb);
    return vec4<f32>(seen, 1.0);
}

// The shadow pass's cascade: turns world space to that cascade's view from
// the sun. Bound with a different offset for each cascade.
@group(0) @binding(5) var<uniform> shadow_cascade: mat4x4<f32>;

// Draws solid items into one cascade of the shadow map, from the sun's point of view.
@vertex
fn vs_shadow(
    @builtin(vertex_index) index: u32,
    @location(0) position: vec3<f32>,
    @location(2) model_0: vec4<f32>,
    @location(3) model_1: vec4<f32>,
    @location(4) model_2: vec4<f32>,
    @location(5) model_3: vec4<f32>,
    @location(14) skin: vec2<u32>,
    @location(15) sway: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let model = mat4x4<f32>(model_0, model_1, model_2, model_3);
    let posed = pose_corner(index, skin, position, vec3<f32>(0.0), vec3<f32>(0.0));
    // Swaying plants' shadows sway with them.
    let world = swayed((model * vec4<f32>(posed.position, 1.0)).xyz, sway,
        corner_foliage(index, skin));
    return shadow_cascade * vec4<f32>(world, 1.0);
}

// A cut-out caster's corner in the shadow pass (`fs_shadow_cut_out`): its
// texture coordinates, placed as `item_vertex` places them, and what its
// opacity is cut at.
struct ShadowCutOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // The item's own opacity, its cutoff, how much of its shadow it casts
    // (1 all of it; less near the end of its shadow's reach), and 1 when a
    // plant's simpler copy casts its leaves fuller (lighting.rs `cast_by`).
    @location(1) @interpolate(flat) cut: vec4<f32>,
    // A hair strand's coverage (`strand_spread`), or below 0 for any
    // other caster.
    @location(2) strand: f32,
}

// Draws a cut-out caster (a leaf card, a blade of grass, a hair card) into
// a shadow map, as `vs_shadow` does, with what its fragment needs to leave
// out its holes. Its texture coordinates aren't tiled by its size: a
// cut-out drawn that way (`DrawItem::uv_tile`) casts its whole mesh.
@vertex
fn vs_shadow_cut_out(
    @builtin(vertex_index) index: u32,
    @location(0) position: vec3<f32>,
    @location(12) uv: vec2<f32>,
    @location(13) tangent: vec4<f32>,
    @location(2) model_0: vec4<f32>,
    @location(3) model_1: vec4<f32>,
    @location(4) model_2: vec4<f32>,
    @location(5) model_3: vec4<f32>,
    @location(9) base_color: vec4<f32>,
    @location(10) emissive_fade: vec4<f32>,
    @location(11) surface: vec4<f32>,
    @location(14) skin: vec2<u32>,
    @location(15) sway: vec4<f32>,
) -> ShadowCutOut {
    let model = mat4x4<f32>(model_0, model_1, model_2, model_3);
    let posed = pose_corner(index, skin, position, vec3<f32>(0.0), tangent.xyz);
    let foliage = corner_foliage(index, skin);
    let world = swayed((model * vec4<f32>(posed.position, 1.0)).xyz, sway, foliage);
    var out: ShadowCutOut;
    // A fallen leaf casts no shadow.
    out.clip_position = select(shadow_cascade * vec4<f32>(world, 1.0), FALLEN,
        fallen_leaf(foliage.w));
    out.uv = mat2x2<f32>(maps.uv_matrix.xy, maps.uv_matrix.zw) * uv + maps.uv_offset.xy;
    out.cut = vec4<f32>(base_color.a, surface.z, emissive_fade.w, emissive_fade.x);
    out.strand = -1.0;
    if is_strand_corner(tangent.w) {
        // A hair strand, spread over the shadow map's texels as over the
        // screen's pixels (hair.wgsl's `strand_spread`).
        let spread = strand_spread(out.clip_position, (model * vec4<f32>(posed.tangent, 0.0)).xyz,
            strand_parts(tangent.w).x * length(model_1.xyz), sign(tangent.w), shadow_cascade,
            vec2<f32>(STRAND_SHADOW_TEXELS));
        out.clip_position = vec4<f32>(out.clip_position.xy + spread.xy, out.clip_position.zw);
        out.strand = spread.z;
    }
    return out;
}

// The mip bias surface textures are read with: below 100% render scale,
// the mips the output's pixels would pick, not the scene's
// (`render_types::texture_mip_bias`, `docs/rendering/upscaling.md`); 0
// otherwise. Cut-out tests (`isotropic_sample`) keep the scene's mips, so
// coverage, and the shadow maps that share them, don't change.
fn mip_bias() -> f32 {
    return frame.noise.z;
}

// `texture` at `uv` with no anisotropic filtering (`cut_out_sampler`).
// Every cut-out test (opacity, in the shadow maps, the prepass and the
// scene pass alike) reads it, so cut-outs keep the coverage and cost they
// had before items' colours were filtered anisotropically (RP10):
// filtering leaf cards seen edge-on cost 1.3 ms in Overgrown Street's
// shadow pass and changed how much of each card was left. Only colour and
// the other maps are filtered 4×.
fn isotropic_sample(texture: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    return textureSample(texture, cut_out_sampler, uv);
}

// A cut-out caster's pixel of a shadow map: left out where its texture is
// cut out, so leaves and strands cast their own shapes, not their cards'.
// A hair card's opacity is hashed against a fixed per-texel pattern over
// the band round its cutoff (`HAIR_HASH_BAND`, as the scene pass hashes
// it under TAA), so the shadow map's filter averages a strand's soft
// fringe into a partial shadow, not a hard slab edge.
@fragment
fn fs_shadow_cut_out(in: ShadowCutOut) {
    var texel = isotropic_sample(base_color_texture, in.uv);
    var opacity_texel = isotropic_sample(opacity_texture, in.uv);
    // A leaf casts the share it covers at the level its shadow map reads
    // (`leaf_cutoff`), as it's drawn.
    _ = cut_out_blur(in.uv);
    var threshold = select(in.cut.y, leaf_cutoff(in.cut.y), is_leaf_cut_out());
    if in.cut.w > 0.0 && is_leaf_cut_out() && in.cut.y > 0.0 {
        // Cast by a plant's simpler copy: each leaf's outline blurred to the
        // level `FULLER_TEXELS` across and cut lower, so its fewer layers of
        // cards shade as much as its own mesh's many (lighting.rs `cast_by`).
        let size = vec2<f32>(select(textureDimensions(base_color_texture),
            textureDimensions(opacity_texture), maps.settings.w > 0.5)) * exp2(maps.levels.x);
        let level = max(cut_level, log2(max(size.x, 1.0) / FULLER_TEXELS));
        texel = textureSampleLevel(base_color_texture, cut_out_sampler, in.uv,
            max(level - maps.levels.x, 0.0));
        opacity_texel = textureSampleLevel(opacity_texture, cut_out_sampler, in.uv,
            max(level - maps.levels.x, 0.0));
        threshold = clamp(FULLER_CUT * in.cut.y / leaf_coverage(level), 0.002, 0.998);
    }
    let opacity = in.cut.x * mix(texel.a, map_value(opacity_texel, maps.opacity, maps.invert.w),
        maps.settings.w);
    if maps.shading.x == SHADING_HAIR {
        threshold = clamp(in.cut.y + HAIR_HASH_BAND * (pixel_noise(in.clip_position.xy) - 0.5),
            0.002, 0.998);
    }
    // A strand casts as much as it covers: its texels are kept by a share
    // of the whole hash, whatever its texture says (its root's colour).
    let strand = in.strand >= 0.0;
    let casts = select(opacity, in.cut.x * in.strand, strand);
    threshold = select(threshold, clamp(pixel_noise(in.clip_position.xy), 0.002, 0.998), strand);
    // A caster near the end of its shadow's reach (renderer/lod.rs) casts
    // a share of it: the rest of its texels are left out by the same fixed
    // pattern, and the shadow filter averages them into a lighter shadow.
    if casts < threshold || dithered_out(in.cut.z, in.clip_position.xy) {
        discard;
    }
}

// How many texels across a leaf atlas is read at when a plant's simpler
// copy casts its leaves fuller (`fs_shadow_cut_out`): a 2048 atlas's
// seventh level, where each leaf has blurred into its spray's outline. And
// the share of the cutoff it's cut at there. Between them a maple's first
// copy shades 89% of its outline under the sun, as its own mesh shades 88%
// (83% at 64 texels and a quarter of the cutoff; PR 1935, 2026-12-29).
const FULLER_TEXELS: f32 = 32.0;
const FULLER_CUT: f32 = 0.15;

// How much the normal map's mipmap spread the pixel's normals (1 over the
// spread's von Mises-Fisher sharpness), set by `surface_normal`.
var<private> normal_spread: f32 = 0.0;

// Specular anti-aliasing (RP3): how far a GGX lobe this pixel's highlight
// is spread over adds to its width, so a bumpy or curved surface far away
// doesn't sparkle and crawl. Two parts: the normal map's mipmaps
// (`normal_spread`, Toksvig) and how fast the normal turns across the
// pixel on screen (Kaplanyan and Hoffman, "Stable specular highlights",
// 2016, as Filament does: its variance over 0.15 of a pixel, at most 0.2
// added to alpha squared).
fn filtered_roughness(roughness: f32, n: vec3<f32>) -> f32 {
    let du = dpdx(n);
    let dv = dpdy(n);
    let screen = SPECULAR_AA_VARIANCE * (dot(du, du) + dot(dv, dv));
    let added = min(2.0 * screen + normal_spread, SPECULAR_AA_MOST);
    let alpha = roughness * roughness;
    return sqrt(sqrt(saturate(alpha * alpha + added)));
}

const SPECULAR_AA_VARIANCE: f32 = 0.15;
const SPECULAR_AA_MOST: f32 = 0.2;

// One map's value: the channel picked by `mask`, inverted if `invert` is 1.
fn map_value(texel: vec4<f32>, mask: vec4<f32>, invert: f32) -> f32 {
    let value = dot(texel, mask);
    return mix(value, 1.0 - value, invert);
}

// Hiding repeats (`Variety`, docs/rendering/pipeline.md): a standard
// material with a shuffle (`maps.uv_offset.w`) reads each map at two
// places, blended by a smooth value across the surface, so no copy of the
// maps lines up with the next; one with patches (`maps.toon.z`) is
// lighter and darker by where it is in the world. Set once a pixel by
// `vary_at`, before any map is read.
struct Varied {
    // Added to the texture coordinates for the first and second read.
    first: vec2<f32>,
    second: vec2<f32>,
    // How much of the second read shows.
    blend: f32,
    // How the texture coordinates change across the screen: the reads use
    // them, so the jumps between places leave no seam of blurred mips.
    ddx: vec2<f32>,
    ddy: vec2<f32>,
}
var<private> varied: Varied;

// Whether this item's maps are shuffled. Read from the uniform, so every
// pixel of a draw takes the same branch.
fn shuffles() -> bool {
    return maps.shading.x == SHADING_STANDARD && maps.uv_offset.w > 0.0;
}

fn variety_hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Smooth value noise from 0 to 1, one bump per unit.
fn variety_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(variety_hash(i), variety_hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(variety_hash(i + vec2<f32>(0.0, 1.0)), variety_hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y);
}

// The same in three dimensions, for patches by world position.
fn variety_noise3(p: vec3<f32>) -> f32 {
    let i = floor(p.z);
    let f = p.z - i;
    let u = f * f * (3.0 - 2.0 * f);
    // Two slices of the flat noise, one for each whole Z either side.
    let lift = vec2<f32>(37.0, 17.0);
    return mix(variety_noise(p.xy + lift * i), variety_noise(p.xy + lift * (i + 1.0)), u);
}

// Sets `varied` for a pixel at texture coordinates `uv` (Inigo Quilez's
// "texture repetition", technique 3): a smooth value across the surface,
// changing about once every three copies of the maps, picks which of
// eight places each stretch reads from, and blends between neighbouring
// ones. Only moved, never turned, so grain keeps its direction.
fn vary_at(uv: vec2<f32>) {
    if !shuffles() {
        return;
    }
    let scale = exp2(mip_bias());
    varied.ddx = dpdx(uv) * scale;
    varied.ddy = dpdy(uv) * scale;
    let k = (variety_noise(uv / 3.0) * 0.7 + variety_noise(uv / 1.3 + 7.3) * 0.3) * 8.0;
    let index = floor(k);
    let amount = maps.uv_offset.w;
    varied.first = vec2<f32>(variety_hash(vec2<f32>(index, 3.1)), variety_hash(vec2<f32>(index, 9.7)))
        * 7.0 * amount;
    varied.second = vec2<f32>(variety_hash(vec2<f32>(index + 1.0, 3.1)),
        variety_hash(vec2<f32>(index + 1.0, 9.7))) * 7.0 * amount;
    varied.blend = smoothstep(0.3, 0.7, k - index);
}

// `texture` at `uv` as every map of the item is read: shuffled if its
// material shuffles (two reads), as it is otherwise.
fn varied_sample(texture: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    if !shuffles() {
        return textureSampleBias(texture, material_sampler, uv, mip_bias());
    }
    let first = textureSampleGrad(texture, material_sampler, uv + varied.first, varied.ddx, varied.ddy);
    let second = textureSampleGrad(texture, material_sampler, uv + varied.second, varied.ddx,
        varied.ddy);
    return mix(first, second, varied.blend);
}

// How much lighter or darker a standard material with patches
// (`maps.toon.z`) is at `world`: patches about 30 and 9 units across, at
// 1 about ±14%. 1 without.
fn patch_tone(world: vec3<f32>) -> f32 {
    let amount = maps.toon.z;
    if maps.shading.x != SHADING_STANDARD || amount <= 0.0 {
        return 1.0;
    }
    let broad = variety_noise3(world / 30.0) * 0.7 + variety_noise3(world / 9.0 + 5.1) * 0.3;
    return 1.0 + (broad - 0.5) * 0.55 * amount;
}

// The surface normal at `uv`, tipped by the normal map if there is one,
// from the mesh's normal `n` (unit length) and `tangent`.
fn surface_normal(n: vec3<f32>, tangent: vec4<f32>, uv: vec2<f32>) -> vec3<f32> {
    let texel = varied_sample(normal_texture, uv).xyz;
    // A normal map's smaller mipmaps average bumpy normals into shorter
    // ones: how much shorter says how much they spread (Toksvig), for
    // `filtered_roughness`. Only a map with all three channels keeps it.
    if maps.settings.x != 0.0 && maps.specular.y == 0.0 {
        let length = clamp(length(texel * 2.0 - 1.0), 0.001, 1.0);
        normal_spread = (1.0 - length * length) / max(3.0 * length - length * length * length, 0.001);
    }
    // Skin's defined normal map, when it has a share, or its wrinkles
    // (skin.wgsl).
    let defined = skin_defined_texel(uv);
    let wrinkle = skin_wrinkle(uv, skin_wrinkle_texel(uv));
    return mapped_normal(n, tangent, texel, defined, wrinkle.xy);
}

// A normal map's texel as a direction in its tangent space; `bc5` if it
// holds only red and green.
fn unpacked_normal(texel: vec3<f32>, bc5: bool) -> vec3<f32> {
    var tipped = texel * 2.0 - 1.0;
    if bc5 {
        // A unit normal's Z from its X and Y.
        tipped.z = sqrt(saturate(1.0 - dot(tipped.xy, tipped.xy)));
    }
    return tipped;
}

// `surface_normal` from the normal map's `texel` (and, on skin with a
// share of it, the defined normal map's `defined`, blended in tangent
// space by `Maps::shading`'s y), tilted by `wrinkle`, a face's wrinkles'
// slope in the same tangent space (skin.wgsl's `skin_wrinkle`).
fn mapped_normal(n: vec3<f32>, tangent: vec4<f32>, texel: vec3<f32>, defined: vec3<f32>,
    wrinkle: vec2<f32>) -> vec3<f32> {
    // The tangent, made perpendicular to the normal.
    let along = tangent.xyz - n * dot(n, tangent.xyz);
    if maps.settings.x == 0.0 || dot(along, along) < 1e-12 {
        return n;
    }
    let t = normalize(along);
    let b = cross(n, t) * tangent.w;
    var tipped = unpacked_normal(texel, maps.specular.y != 0.0);
    if maps.shading.x == SHADING_SKIN && maps.shading.y > 0.0 {
        // Written so a share of 1 gives the defined map's value exactly.
        let share = maps.shading.y;
        tipped = tipped * (1.0 - share) + unpacked_normal(defined, maps.shading.w != 0.0) * share;
    }
    // The wrinkles' slope added to the map's (as a height's gradients
    // add). Only where they show, so a face without them is drawn exactly
    // as before.
    if any(wrinkle != vec2<f32>(0.0)) {
        tipped = vec3<f32>(tipped.xy / max(tipped.z, WRINKLE_FLATTEST) + wrinkle, 1.0);
    }
    tipped = vec3<f32>(tipped.x, tipped.y * maps.settings.y, tipped.z);
    tipped = vec3<f32>(tipped.xy * maps.settings.x, max(tipped.z, 0.0));
    let mapped = mat3x3<f32>(t, b, n) * tipped;
    if dot(mapped, mapped) < 1e-12 {
        return n;
    }
    return normalize(mapped);
}

// `surface` with its material's detail map (`DetailMap`, bound in the
// specular map's place) laid over it, tiled `maps.specular.z` times over
// the other maps at `maps.specular.w` of its strength, packed as Unity
// HDRP's: red brightens or darkens the colour (twice red times it, so 0.5
// changes nothing), blue makes it smoother or rougher (0.5 changes
// nothing), and alpha and green tilt its normal along the texture's U and
// V. Its mipmaps average to no change, so far away it fades by itself.
fn with_detail(surface: Surface, input: SurfaceInput) -> Surface {
    var out = surface;
    let texel = textureSampleBias(specular_texture, material_sampler, input.uv * maps.specular.z, mip_bias());
    let strength = maps.specular.w;
    out.base_color = saturate(out.base_color * mix(1.0, 2.0 * texel.r, strength));
    out.roughness = saturate(out.roughness - (texel.b - 0.5) * strength);
    let n = input.normal;
    let along = input.tangent.xyz - n * dot(n, input.tangent.xyz);
    if dot(along, along) > 1e-12 {
        let t = normalize(along);
        let b = cross(n, t) * input.tangent.w;
        let tilt = (vec2<f32>(texel.a, texel.g) * 2.0 - 1.0) * strength;
        out.normal = normalize(out.normal + t * tilt.x + b * tilt.y);
    }
    return out;
}

// What a material's `surface` function is given about the pixel it shades.
// Colors are linear light. Documented in docs/rendering/models.md.
struct SurfaceInput {
    // The texture coordinates, already tiled and offset by the material.
    uv: vec2<f32>,
    world_position: vec3<f32>,
    // The mesh's normal (unit length, facing the camera), before the normal map.
    normal: vec3<f32>,
    // Along the texture's U; w is the side its V is on. Turned with `normal`.
    tangent: vec4<f32>,
    // Seconds, for surfaces that move (`DrawList::time`).
    time: f32,
    // The item's own values, before its maps: the part's color and
    // opacity, metalness, roughness and glow.
    color: vec3<f32>,
    opacity: f32,
    metalness: f32,
    roughness: f32,
    emissive: vec3<f32>,
}

// What a `surface` function gives back, lit by the scene's lights.
struct Surface {
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    // Unit length, in world space.
    normal: vec3<f32>,
    // Light given off, added after lighting.
    emissive: vec3<f32>,
    // Below the material's cutoff, the pixel is cut out. An item is only
    // see-through when its material's opacity is below 1.
    opacity: f32,
}

// The item's own material at `input`: its values times its maps, read at
// `input.uv`. A custom surface can call it and change what it gives back.
fn standard_surface(input: SurfaceInput) -> Surface {
    let uv = input.uv;
    let texel = varied_sample(base_color_texture, uv);
    let metalness_texel = varied_sample(metalness_texture, uv);
    let roughness_texel = varied_sample(roughness_texture, uv);
    let emissive_texel = varied_sample(emissive_texture, uv);
    // Opacity is read with no anisotropic filtering, as every cut-out test
    // reads it (`isotropic_sample`).
    // (A shuffled one reads them with the rest: it's never cut out.)
    let alpha = select(isotropic_sample(base_color_texture, uv).a, texel.a, shuffles());
    let opacity_texel = select(isotropic_sample(opacity_texture, uv),
        varied_sample(opacity_texture, uv), shuffles());
    let opacity_map = map_value(opacity_texel, maps.opacity, maps.invert.w);
    var out: Surface;
    out.base_color = input.color * texel.rgb * patch_tone(input.world_position);
    // A skin between two colour maps (two photographed ages): the second
    // is in the occlusion map's place, read as colour, and `uv_offset.z`
    // of it shows. `maps` is uniform, so every pixel takes the same branch.
    if maps.shading.x == SHADING_SKIN && maps.uv_offset.z > 0.0 {
        let second = textureSampleBias(occlusion_texture, material_sampler, uv, mip_bias());
        out.base_color = input.color * mix(texel.rgb, second.rgb, maps.uv_offset.z);
    }
    out.metalness = input.metalness * map_value(metalness_texel, maps.metalness, maps.invert.x);
    out.roughness = input.roughness * map_value(roughness_texel, maps.roughness, maps.invert.y);
    out.normal = surface_normal(input.normal, input.tangent, uv);
    out.emissive = input.emissive * emissive_texel.rgb;
    out.opacity = input.opacity * mix(alpha, opacity_map, maps.settings.w);
    // A standard material's detail map, finer than its maps. `maps` is
    // uniform, so every pixel takes the same branch.
    if maps.shading.x == SHADING_STANDARD && maps.specular.z > 0.0 {
        out = with_detail(out, input);
    }
    // Skin's pores and fine lines (skin.wgsl), finer than its maps, under
    // any makeup. `maps` is uniform, so every pixel takes the same branch.
    if maps.shading.x == SHADING_SKIN && maps.settings.x > 0.0 {
        let micro = skin_micro(out.normal, input.world_position, uv);
        out.normal = micro.xyz;
        out.base_color *= 1.0 - micro.w;
    }
    // Skin's makeup and markings (skin.wgsl): their masks are in the
    // metalness, emissive and opacity maps' places. `maps` is uniform, so
    // every pixel takes the same branch.
    if maps.shading.x == SHADING_SKIN && maps.specular.z != 0.0 {
        let layered = skin_layered(out.base_color, out.roughness, input.color, uv,
            metalness_texel, emissive_texel, opacity_texel);
        out.base_color = layered.rgb;
        out.roughness = layered.a;
        out.metalness = 0.0;
        out.emissive = input.emissive;
        // (Only with a scar on: tilting by nothing still renormalizes.)
        if maps.toon.z > 0.0 {
            out.normal = skin_scar_relief(out.normal, input.world_position,
                emissive_texel.b * maps.toon.z);
        }
    }
    // A face's wrinkles darken their creases, over any makeup.
    if maps.shading.x == SHADING_SKIN && maps.specular.x > 0.0 && maps.shading.y <= 0.0 {
        out.base_color *= skin_crease_shade(skin_wrinkle(uv, skin_wrinkle_texel(uv)).z);
    }
    return out;
}

// The material's value `index` (0 to 7: its `parameters` in name order).
// A number is in x, a color or vector in xyz (colors as written, sRGB).
fn parameter(index: i32) -> vec4<f32> {
    return maps.params[index];
}

// An sRGB color (as a Part's `Color` is written) as linear light.
fn srgb(color: vec3<f32>) -> vec3<f32> {
    return select(pow((color + 0.055) / 1.055, vec3<f32>(2.4)), color / 12.92,
        color <= vec3<f32>(0.04045));
}

// The pixel's surface: the material's `surface` function (appended after
// this file, see renderer/surface_shaders.rs) at the pixel. Only
// double-sided items show their backs, which are lit as fronts facing the
// other way, so the normal and tangent are turned to face the camera.
fn pixel_surface(in: VertexOut, facing: f32) -> Surface {
    return pixel_surface_with(in, facing, true);
}

// `pixel_surface`, with specular anti-aliasing (`filtered_roughness`) or
// without: the prepass keeps the material's own roughness, as before RP3.
// Widening it there took the normal's screen derivatives on every pixel of
// Overgrown Street's cut-out leaves before their alpha test, and its depth
// prepass took 1 to 2.3 ms longer; what it writes is only which pixels ray
// traced and screen-space reflections march (smooth enough) and their cone.
fn pixel_surface_with(in: VertexOut, facing: f32, specular_aa: bool) -> Surface {
    // Everything after reads the weather as the item is painted
    // (`weather_sample_as`).
    item_weather_code = item_weather(in.role);
    item_is_character = item_role(in.role) == ROLE_CHARACTER;
    face_wrinkles = in.wrinkle;
    vary_at(in.uv);
    var input: SurfaceInput;
    input.uv = in.uv;
    input.world_position = in.world_position;
    input.normal = normalize(in.normal) * facing;
    input.tangent = in.tangent * facing;
    input.time = frame.clock.x;
    input.color = in.base_color.rgb;
    input.opacity = in.base_color.a;
    input.metalness = in.surface.x;
    input.roughness = in.surface.y;
    input.emissive = in.emissive;
    var shaded = surface(input);
    if specular_aa {
        shaded.roughness = filtered_roughness(shaded.roughness, shaded.normal);
    }
    // What the snow lifted is the snow: the top of the slab, and its sides
    // (the mesh's skirt), whichever way they face. Its corners carry the
    // thing's texture coordinates, stretched up the slab's height (the
    // skirt's run from one face's to another's), so nothing of the thing's
    // maps is read there: the snow has its own grain in world space, and
    // where the ragged foot of the slab leaves the thing's side showing it's
    // the thing's average color, its map's smallest level. Before
    // 2026-12-06 streaks of the thing's texture ran up the slab's sides and
    // a roof's shingles showed through its snow.
    slab_snow = 0.0;
    if in.rise > 0.0 {
        let snow = snow_cap_cover(in.world_position, in.rise, in.slab.x);
        slab_snow = snow;
        let slab = normalize(snow_slab_rounded(normalize(in.normal) * facing, in.rise, in.slab.x)
            + vec3<f32>(in.slab.y, 0.0, in.slab.z));
        let average = in.base_color.rgb
            * textureSampleLevel(base_color_texture, material_sampler, in.uv, 16.0).rgb;
        // Only as far as the slab has risen: a dusting has lifted nothing
        // worth the name, and the thing keeps its own maps under it. Until
        // 2026-12-14 the thing's maps went the moment its corners rose at
        // all (from a cover of 0.2), a hair's breadth with no snow on it
        // yet: stones lying in sand turned one flat dark colour as the
        // first snow fell (Paul's Desert Homestead: "phantom rocks which
        // appear when the snow shows up").
        let risen = max(snow, smoothstep(0.0, SNOW_CAP_WHOLE, in.rise));
        // The average is for the skirt, whose texture coordinates are
        // stretched up the slab; on the top, where they aren't, what the
        // snow leaves showing is the thing itself. Until 2026-12-14 bare
        // spots on a slab's top were one flat colour (Paul's porch steps).
        let skirt = 1.0 - smoothstep(0.5, 0.85, (normalize(in.normal) * facing).y);
        let bare = mix(shaded.base_color, average, skirt);
        shaded.base_color = mix(shaded.base_color,
            mix(bare, snow_slab_color(in.world_position), snow), risen);
        shaded.normal = normalize(mix(shaded.normal,
            normalize(mix(slab, snow_slab_normal(in.world_position, slab), snow)), risen));
        shaded.metalness = mix(shaded.metalness, 0.0, snow);
        shaded.roughness = mix(shaded.roughness, SNOW_ROUGHNESS, snow);
        shaded.emissive = shaded.emissive * (1.0 - snow);
        shaded.opacity = max(shaded.opacity, snow);
    }
    // A hair strand's pixel is as opaque as the strand covers it, whatever
    // its texture says there (its root's colour), a little darker or
    // lighter than the next strand.
    // Its normal map isn't read (what it holds at the root is a card's).
    let strand = is_strand_pixel(in);
    shaded.opacity = select(shaded.opacity, strand_opacity(in), strand);
    shaded.normal = select(shaded.normal, normalize(in.normal) * facing, strand);
    shaded.base_color *= select(1.0, 1.0 + STRAND_SHADE_SPREAD * (in.slab.z - 0.5), strand);
    // A lock darkens toward its edges, and the mesh under the locks is
    // drawn darker, so neighbouring locks part with shadow between them.
    shaded.base_color *= select(under_layer_shade(in), lock_edge_shade(in), strand);
    // The mesh under the strands keeps less of the white highlight.
    let under_locks = !strand && under_layer_shade(in) < 1.0;
    hair_gloss = select(1.0, HAIR_UNDER_GLOSS, under_locks);
    hair_rough = select(1.0, LOCK_ROUGHER, strand && in.slab.y > 0.999);
    // It takes less of the sun, the locks over it a little more.
    hair_sun = select(select(1.0, HAIR_UNDER_SUN, under_locks),
        select(1.0, HAIR_LOCK_SUN, in.slab.y > 0.999), strand);
    // Its strand lines, for `hair_surface` (in uniform control flow: they
    // take the pixel's derivatives).
    lock_line = select(vec2<f32>(1.0, 0.5), lock_fibres(in), strand);
    return shaded;
}

// How far from the camera a height map's depth fades out (from x to y
// units), and the fewest and most steps it's found in (looking straight
// at the surface, and along it). As terrain.wgsl's.
const ITEM_PARALLAX_FADE: vec2<f32> = vec2<f32>(20.0, 40.0);
const ITEM_PARALLAX_STEPS: vec2<f32> = vec2<f32>(8.0, 24.0);

// `in` with its texture coordinates moved to where the view ray, going in
// under the surface, first meets the material's height map (parallax
// occlusion mapping): its light is high, its dark `maps.toon.y` units
// down. The map is bound in the opacity map's place and read through
// `maps.opacity`'s channel. Only on standard surfaces with a depth
// (renderer/lighting.rs `parallax_height`), and near the camera. The
// screen derivatives give how the texture lies on the surface, so it needs
// no tangents.
fn with_parallax(in: VertexOut, facing: f32) -> VertexOut {
    var moved = in;
    // PHONE INSTEAD: return moved;
    // The uniform's values are the same for every pixel, so the
    // derivatives below are taken in uniform control flow.
    if maps.shading.x != SHADING_STANDARD || maps.toon.y <= 0.0 {
        return moved;
    }
    let dpx = dpdx(in.world_position);
    let dpy = dpdy(in.world_position);
    let duvx = dpdx(in.uv);
    let duvy = dpdy(in.uv);
    let to_camera = frame.camera_position.xyz - in.world_position;
    let distance = length(to_camera);
    let reach = maps.toon.y
        * (1.0 - smoothstep(ITEM_PARALLAX_FADE.x, ITEM_PARALLAX_FADE.y, distance));
    let n = normalize(in.normal) * facing;
    let v = to_camera / max(distance, 1e-4);
    let facing_camera = dot(v, n);
    // How U and V change across the surface in world space (the inverse of
    // how the texture lies on it, from the screen derivatives).
    let across_y = cross(dpy, n);
    let across_x = cross(n, dpx);
    let area = dot(dpx, across_y);
    if reach <= 0.001 || facing_camera <= 0.0 || abs(area) < 1e-12 {
        return moved;
    }
    let grad_u = (across_y * duvx.x + across_x * duvy.x) / area;
    let grad_v = (across_y * duvx.y + across_x * duvy.y) / area;
    // Where the ray has gone across the surface once it's all the way
    // down, held back at grazing angles.
    let along = -(v - n * facing_camera) * (reach / max(facing_camera, 0.25));
    let drift = vec2<f32>(dot(grad_u, along), dot(grad_v, along));
    let steps = mix(ITEM_PARALLAX_STEPS.y, ITEM_PARALLAX_STEPS.x, facing_camera);
    let step = 1.0 / steps;
    // Depths from 0 at the surface to 1 at the map's darkest.
    var ray = 0.0;
    var below = 1.0 - item_height(in.uv, duvx, duvy);
    var last_ray = 0.0;
    var last_below = below;
    for (var i = 0u; i < u32(ITEM_PARALLAX_STEPS.y) && ray < below; i++) {
        last_ray = ray;
        last_below = below;
        ray += step;
        below = 1.0 - item_height(in.uv + drift * ray, duvx, duvy);
    }
    // Between the last step above the map and the first under it, where
    // the two lines cross.
    let after = below - ray;
    let before = last_below - last_ray;
    let t = select(1.0, before / (before - after), before - after > 1e-5);
    moved.uv = in.uv + drift * clamp(mix(last_ray, ray, t), 0.0, 1.0);
    return moved;
    // PHONE END
}

// The material's height map at `uv` (`with_parallax`).
fn item_height(uv: vec2<f32>, duvx: vec2<f32>, duvy: vec2<f32>) -> f32 {
    let texel = textureSampleGrad(opacity_texture, material_sampler, uv, duvx, duvy);
    return map_value(texel, maps.opacity, maps.invert.w);
}

@fragment
fn fs_main(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return main_pixel(in, front, false);
}

// `fs_main` for see-through items (`create_pipeline_for`'s transparent
// pipelines): a Standard surface keeps what it reflects whole
// (`see_through_specular`). An entry point of its own, so the GPU's
// compiler leaves that work out of `fs_main` and solid pixels don't pay
// for it in registers (it cost 0.15 ms of Desert Homestead's frame while
// both shared one).
@fragment
fn fs_see_through(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return main_pixel(in, front, true);
}

fn main_pixel(drawn: VertexOut, front: bool, see_through: bool) -> vec4<f32> {
    // Every texture is sampled before anything branches, as WGSL requires.
    let facing = pixel_facing(drawn, front);
    let in = with_parallax(drawn, facing);
    let shaded = pixel_surface(in, facing);
    let occlusion_texel = varied_sample(occlusion_texture, in.uv);
    let specular_texel = varied_sample(specular_texture, in.uv);
    let data_texel = textureSample(metalness_texture, material_sampler, in.uv);
    let footprint = skin_footprint(in, shaded.normal, facing);

    // Cut-out materials (leaves, fences) leave holes where the texture is
    // clear (a hair card's, hashed under TAA: `hair_cut_threshold`; far
    // off, any cut-out's: `cut_threshold`).
    let blur = cut_out_blur(in.uv);
    let cut = cut_threshold(in, in.surface.z, data_texel.g, blur);
    // A wire is drawn with the see-through items, blended by how much of
    // its pixel it covers far away (`wire_faded`, in its fade) instead of
    // dithered: TAA keeps a dithered line a pixel wide dotted.
    let wire = see_through && maps.levels.y > 0.0;
    if shaded.opacity < cut || (!wire && dithered_out(in.fade, in.clip_position.xy))
        || (wire && in.fade <= 0.0) || sectioned_out(drawn.world_position) {
        discard;
    }
    let lit = lit_pixel(in, facing, shaded, occlusion_texel, specular_texel, data_texel,
        footprint, see_through);
    // Blended premultiplied: the whole colour scales with the coverage.
    return select(lit, lit * min(in.fade, 1.0), wire);
}

// How bright a section's fill is, as a share of the light falling on the
// scene: the cut faces of walls and floors read as solid, flat and a
// little darker than what's lit beside them.
const SECTION_FILL: f32 = 0.35;

// How far toward the eye a cut item's back face is drawn: enough to win
// over a surface it lies in (a wall's foot in the floor it stands on), in
// units, growing with the distance as the depth buffer's steps do. Far
// less than any part is thick, so the item's own front faces still win.
const SECTION_FILL_LIFT: f32 = 0.005;
const SECTION_FILL_LIFT_PER_UNIT: f32 = 0.0005;

// What `fs_capped` draws: a colour, and the depth it's drawn at.
struct CappedOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// `fs_main` for solid one-sided items while a section cuts the scene open
// (`ItemPipelines::capped`, drawn from both sides). Where the cut opens an
// item, its back faces show through the opening: they're filled flat in
// the item's colour, so a cut wall reads as solid rather than hollow. A
// back face is drawn a little toward the eye (`SECTION_FILL_LIFT`): a
// wall's back face at its foot lies in the floor it stands on and would
// otherwise lose to it. It stays at the back face itself, not at the cut:
// moved to the cut, an item the cut doesn't open (a floor below a section
// height) showed its fill over its own top.
@fragment
fn fs_capped(in: VertexOut, @builtin(front_facing) front: bool) -> CappedOut {
    // Lit first, as its textures must be sampled before anything branches.
    let lit = main_pixel(in, front, false);
    var out: CappedOut;
    if front {
        out.color = lit;
        out.depth = in.clip_position.z;
        return out;
    }
    let eye = frame.camera_position.xyz;
    let away = in.world_position - eye;
    let distance = length(away);
    let lift = SECTION_FILL_LIFT + SECTION_FILL_LIFT_PER_UNIT * distance;
    let drawn = in.world_position - away * (min(lift, 0.5 * distance) / max(distance, 1e-6));
    let clip = frame.view_proj * vec4<f32>(drawn, 1.0);
    let light = frame.ambient.rgb + frame.sun_radiance.rgb * max(frame.sun_direction.y, 0.0);
    let fill = in.base_color.rgb * light * SECTION_FILL;
    out.color = vec4<f32>(fogged(frame.fog, eye, in.world_position, fill), 1.0);
    out.depth = clamp(clip.z / clip.w, 0.0, 1.0);
    return out;
}

// A surface every pixel of which is drawn, in the scene pass
// (`PrefillPipelines` in renderer/types.rs). With no `discard` here the
// GPU tests depth before running this, so what's hidden is never lit;
// `fs_main`, which can discard, is run first and tested after.
//
// A cut-out surface's depth was drawn just before (`fs_depth_only`), so
// its depth test (equal) passes only its nearest layer, and only where it
// isn't cut out: the leaves hidden behind the nearest one are never lit.
// A solid item with no cutoff that isn't fading (`dithered_out`) has
// nothing `fs_main` would discard, so it's lit here with the plain test.
@fragment
fn fs_prefilled(drawn: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let facing = pixel_facing(drawn, front);
    let in = with_parallax(drawn, facing);
    let shaded = pixel_surface(in, facing);
    let occlusion_texel = varied_sample(occlusion_texture, in.uv);
    let specular_texel = varied_sample(specular_texture, in.uv);
    let data_texel = textureSample(metalness_texture, material_sampler, in.uv);
    let footprint = skin_footprint(in, shaded.normal, facing);
    return lit_pixel(in, facing, shaded, occlusion_texel, specular_texel, data_texel, footprint,
        false);
}

// Measuring only (`AXCENITY_PLANT_PROBE`, docs/rendering/performance.md):
// scattered items' pixels in the scene pass with part of `fs_main`'s work
// left out, to tell what their time is spent on. The picture is wrong
// while one is on.
//
// `flat`: nothing read, so the vertex shader carries nothing to a corner
// but its position, and a pixel costs nothing.
@fragment
fn fs_probe_flat() -> @location(0) vec4<f32> {
    return vec4<f32>(0.18, 0.18, 0.18, 1.0);
}

// `carried`: everything the vertex shader carries is read, and nothing is
// done with it. Against `flat`, the cost of carrying it.
@fragment
fn fs_probe_carried(in: VertexOut) -> @location(0) vec4<f32> {
    let sum = in.world_position + in.normal + in.base_color.rgb + in.emissive + in.surface
        + in.tangent.xyz + in.item_middle + in.item_half_size
        + vec3<f32>(in.uv, in.fade) + vec3<f32>(in.role, in.rise, f32(in.wrinkle.x));
    return vec4<f32>(fract(sum * 0.01), in.base_color.a + in.tangent.w);
}

// `surface`: the material's textures are read as `fs_prefilled` reads
// them, and the surface is not lit. Against `carried`, the textures'
// cost; against the pass as it is, the lighting's.
@fragment
fn fs_probe_surface(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let facing = select(-1.0, 1.0, front);
    let shaded = pixel_surface(in, facing);
    let occlusion_texel = varied_sample(occlusion_texture, in.uv);
    let specular_texel = varied_sample(specular_texture, in.uv);
    let data_texel = textureSample(metalness_texture, material_sampler, in.uv);
    let rest = occlusion_texel.rgb + specular_texel.rgb + data_texel.rgb + shaded.normal
        + shaded.emissive + vec3<f32>(shaded.metalness, shaded.roughness, shaded.opacity);
    return vec4<f32>(shaded.base_color + rest * 0.001, 1.0);
}

// How far mipmaps have averaged a cut-out's alpha where this pixel reads
// it: 0 while its texture is read within 2.5 levels of full size, rising to
// 1 four levels down. Nearer, the mips keep most of an atlas's shapes and
// the cutoff loses little. A leaf atlas's alpha is whole or clear, and its mips
// average that into a grey: under the cutoff a far bush thinned to
// nothing, over it it filled in solid. That grey is the share of texels
// covered, so under TAA it is kept as coverage instead (`cut_threshold`). The level is the hardware's, from the shorter of
// the pixel's two steps across the texture (anisotropic filtering reads
// along the longer one at about that level). Called before any branch:
// it takes derivatives.
fn cut_out_blur(uv: vec2<f32>) -> f32 {
    // Its full size: levels the texture left out (`maps.levels.x`)
    // halve what `textureDimensions` says.
    let size = vec2<f32>(select(textureDimensions(base_color_texture),
        textureDimensions(opacity_texture), maps.settings.w > 0.5)) * exp2(maps.levels.x);
    let across = dpdx(uv) * size;
    let down = dpdy(uv) * size;
    let level = 0.5 * log2(max(min(dot(across, across), dot(down, down)), 1e-8));
    cut_level = level;
    return clamp((level - 2.5) / 1.5, 0.0, 1.0);
}

// The level `cut_out_blur` found this pixel reads its cut-out's alpha at,
// for `leaf_cutoff`.
var<private> cut_level: f32 = 0.0;

// Whether this is a leaf cut-out: Standard with translucency
// (`maps.shading.y`), cut at a fixed threshold that `leaf_cutoff` moves.
fn is_leaf_cut_out() -> bool {
    return maps.shading.x == SHADING_STANDARD && maps.shading.y > 0.0;
}

// What a leaf's opacity is scaled by at `level` of its alpha texture to
// keep the share of it its largest level covers (`maps.coverage`, by level
// from the GPU's largest: renderer/cut_out_levels.rs), between the two
// levels the pixel reads.
fn leaf_coverage(level: f32) -> f32 {
    let at = clamp(level, 0.0, 11.0);
    let below = u32(floor(at));
    let above = min(below + 1u, 11u);
    let low = maps.coverage[below / 4u][below % 4u];
    let high = maps.coverage[above / 4u][above % 4u];
    return max(mix(low, high, at - f32(below)), 0.01);
}

// A leaf cut-out's threshold at the level `cut_out_blur` found: the
// cutoff over its level's scale, so a needle atlas read far down its mips,
// where averaging has greyed its needles under the cutoff, still keeps as
// much of its card as near (Castaño's coverage-preserving alpha). Fixed
// from frame to frame, so a swaying crown holds still.
fn leaf_cutoff(cutoff: f32) -> f32 {
    if cutoff <= 0.0 {
        return cutoff;
    }
    return clamp(cutoff / leaf_coverage(cut_level), 0.002, 0.998);
}

// The opacity under which a cut-out's pixel at `pixel` is cut: a hair
// card's (`hair_cut_threshold`), or a Standard cut-out's cutoff. While TAA
// is on (`frame.noise.y`), a Standard cut-out's drifts with `blur`
// (`cut_out_blur`) toward a threshold that changes from pixel to pixel and
// frame to frame (hashed alpha), so the share of pixels kept is the
// averaged alpha, the share of the texture covered, and TAA averages them
// smooth. Without TAA it stays the cutoff: nothing averages a still pattern,
// and MSAA's alpha to coverage or a fixed hash showed as a dither over every
// far canopy (a fixed 2×2 pattern on RADV) where the cutoff's solid crowns
// had looked right.
fn cut_threshold(in: VertexOut, cutoff: f32, strand: f32, blur: f32) -> f32 {
    if maps.shading.x == SHADING_HAIR {
        return hair_cut_threshold(in, cutoff, strand);
    }
    return far_cut_threshold(cutoff, blur, in.clip_position.xy);
}

// `cut_threshold` for a Standard cut-out. A leaf (`maps.shading.y`, its
// translucency, above 0) isn't hashed: its crown sways, so the hashed
// threshold's pattern slid over the moving leaves and TAA, which can't take
// history from where they were, left it as grain over every far tree
// (Overgrown Street, 2.9 times the change frame to frame). It keeps its
// coverage with a fixed threshold for each level instead (`leaf_cutoff`),
// with or without TAA: a pine's thin needles, averaged away by its mips,
// had turned into sprays 10 m off.
fn far_cut_threshold(cutoff: f32, blur: f32, pixel: vec2<f32>) -> f32 {
    if is_leaf_cut_out() {
        return leaf_cutoff(cutoff);
    }
    if cutoff <= 0.0 || blur <= 0.0 || frame.noise.y == 0.0 {
        return cutoff;
    }
    let noise = fract(pixel_noise(pixel) + 0.618034 * frame.noise.x);
    return mix(cutoff, clamp(noise, 0.002, 0.998), blur);
}

// A cut-out surface's opacity at this pixel, as `standard_surface` and
// `fs_main` work it out.
fn cut_out_opacity(in: VertexOut) -> f32 {
    let texel = isotropic_sample(base_color_texture, in.uv);
    let opacity_texel = isotropic_sample(opacity_texture, in.uv);
    let opacity_map = map_value(opacity_texel, maps.opacity, maps.invert.w);
    return select(in.base_color.a * mix(texel.a, opacity_map, maps.settings.w),
        strand_opacity(in), is_strand_pixel(in));
}

// Draws a cut-out surface's depth before the scene is lit, with one sample
// per pixel. What it cuts out must match `standard_surface` and `fs_main`.
@fragment
fn fs_depth_only(in: VertexOut) -> @location(0) vec4<f32> {
    let strand = textureSample(metalness_texture, material_sampler, in.uv).g;
    let blur = cut_out_blur(in.uv);
    let cut = cut_threshold(in, in.surface.z, strand, blur);
    if cut_out_opacity(in) < cut || dithered_out(in.fade, in.clip_position.xy)
        || sectioned_out(in.world_position) {
        discard;
    }
    return vec4<f32>(0.0);
}

// `fs_depth_only` when multisampled. MSAA smooths the edges of triangles,
// not the holes a texture cuts in them, so the returned alpha says how much
// of the pixel the surface covers and the GPU writes depth to that share of
// its samples (alpha to coverage). The cut-off's edge is ramped over one
// pixel, at the same place as `fs_depth_only`'s, so distant leaves don't thin
// out. `fs_prefilled` then lights just the samples this left its depth in.
//
// A hair card's coverage is its opacity itself, so its soft edges and
// thin strands cover a graded share of each pixel's samples.
@fragment
fn fs_depth_coverage(in: VertexOut) -> @location(0) vec4<f32> {
    let opacity = cut_out_opacity(in);
    // A leaf's cutoff keeps its coverage level by level (`leaf_cutoff`).
    _ = cut_out_blur(in.uv);
    let cutoff = select(in.surface.z, leaf_cutoff(in.surface.z), is_leaf_cut_out());
    var coverage = (opacity - cutoff) / max(fwidth(opacity), 0.0001) + 0.5;
    if maps.shading.x == SHADING_HAIR {
        coverage = select(opacity, 0.0, opacity < 0.002);
    }
    if coverage <= 0.0 || dithered_out(in.fade, in.clip_position.xy)
        || sectioned_out(in.world_position) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, min(coverage, 1.0));
}

// The lit color of a pixel of a surface: `shaded`, its two remaining maps'
// texels already read, and (for skin) its `footprint`.
// `data_texel` is the metalness map's texel, which on hair is the card
// atlas's data (and `specular_texel` its flow).
// How much light reaches a point inside a mouth (a mouth-shaded material,
// `maps.mouth`; 1 for everything else): all of it at the front, down to
// `maps.mouth.w` deep inside, by how deep it lies (`item_vertex` carries
// how far into the darkening in `rise`).
fn mouth_light(rise: f32) -> f32 {
    if maps.mouth.z <= 0.0 {
        return 1.0;
    }
    return mix(1.0, maps.mouth.w, mouth_depth(rise));
}

// How far into a mouth's darkening a point lies, 0 at the front to 1 deep
// inside (`mouth_light`).
fn mouth_depth(rise: f32) -> f32 {
    return smoothstep(0.0, 1.0, clamp(-rise - 1.0, 0.0, 1.0));
}

// The colour the light deep in a mouth takes, a factor on a surface's lit
// colour: what reaches the side teeth and the tongue has come in off the
// red walls of the cheeks and the gums, so it is warm. Without it the
// darkened side teeth read grey-green under a sky's cool light, where
// photographs show them going warm toward the back. Only a hint of it:
// at (1.3, 0.85, 0.62) the back teeth read stained brown; a third of that
// keeps them white teeth in shadow. Its brightness (about 0.98) is kept
// near 1, so the darkening stays `mouth_light`'s.
const MOUTH_WARM: vec3<f32> = vec3<f32>(1.1, 0.95, 0.87);

// The lit colour's factor at a point inside a mouth (1 at the front and
// for everything that isn't a mouth), warmer with depth.
fn mouth_warmth(rise: f32) -> vec3<f32> {
    if maps.mouth.z <= 0.0 {
        return vec3<f32>(1.0);
    }
    return mix(vec3<f32>(1.0), MOUTH_WARM, mouth_depth(rise));
}

fn lit_pixel(
    in: VertexOut,
    facing: f32,
    shaded: Surface,
    occlusion_texel: vec4<f32>,
    specular_texel: vec4<f32>,
    data_texel: vec4<f32>,
    footprint: SkinFootprint,
    see_through: bool,
) -> vec4<f32> {
    // Where a road says water gathers on it, for the weather below.
    weather_lows = in.foliage.zw;
    let metalness = clamp(shaded.metalness, 0.0, 1.0);
    // Perfectly smooth surfaces make the highlight infinitely small, so keep a minimum.
    let roughness = clamp(shaded.roughness, 0.04, 1.0);
    // The map's, and for solid items the screen-space ambient occlusion's.
    let solid = in.base_color.a >= 1.0;
    // The occlusion map isn't the snow's: what the snow lifted keeps none
    // of it (`pixel_surface_with`).
    let mapped = select(mix(
        1.0, map_value(occlusion_texel, maps.occlusion, maps.invert.z), maps.settings.z), 1.0,
        in.rise > 0.0);
    let screen = select(1.0, screen_occlusion(in.clip_position.xy), solid);
    // A plant's own baked occlusion (foliage W3b): darker deep in a crown
    // and in the crotches of its limbs.
    let foliage = in.foliage.y >= 0.0;
    let baked = select(1.0, clamp(in.foliage.x, 0.0, 1.0), foliage);
    let mouth = mouth_light(in.rise);
    let occlusion = mapped * screen * baked * mouth;
    // Non-metals reflect about 4% of light, or as their specular map says
    // (a standard material's: skin's `specular.x` is its wrinkles').
    let dielectric = mix(vec3<f32>(0.04), 0.08 * specular_texel.rgb,
        select(0.0, maps.specular.x, maps.shading.x == SHADING_STANDARD));

    let geometric = normalize(in.normal) * facing;
    var color: vec3<f32>;
    // Lit by `light_surface_low` (the Standard model), so a see-through
    // pixel keeps its reflection whole.
    var standard = false;
    if maps.shading.x == SHADING_UNLIT {
        color = shaded.base_color;
    // Phones light toon, skin, hair, cloth and leaf surfaces as standard
    // ones (their drivers can't compile them all with the rest; see
    // `lighting.wgsl`).
    // PHONE INSTEAD:
    // Each kind of lighting below is built into a pipeline of its own,
    // with only the standard and unlit lighting beside it: the scene's
    // pipelines for a material keep only its kind's part, from its
    // `// KIND` line to the next (renderer/types.rs `ShadingKind`, which
    // picks the kind by the same tests in the same order).
    // KIND toon
    } else if maps.shading.x == SHADING_TOON {
        color = toon_surface(in.world_position, geometric, shaded.normal, in.clip_position.xy,
            shaded.base_color, occlusion, solid);
    // KIND skin
    } else if maps.shading.x == SHADING_SKIN {
        color = skin_surface(in, facing, geometric, shaded, roughness, occlusion, solid, footprint);
    // KIND hair
    } else if maps.shading.x == SHADING_HAIR {
        color = hair_surface(in, facing, shaded, roughness, occlusion, solid, data_texel,
            specular_texel);
    // KIND cloth
    } else if maps.shading.x == SHADING_CLOTH {
        color = cloth_surface(in, facing, geometric, shaded, metalness, roughness, occlusion,
            dielectric, solid);
    // KIND foliage
    } else if maps.shading.y > 0.0 && (item_hangs(in.role) || maps.shading.w > 1.5)
        && maps.shading.z < 0.5 {
        color = lit_thin_cloth(in, shaded, geometric, metalness, roughness, occlusion, dielectric,
            solid, maps.shading.y, maps.shading.w > 2.5);
    // KIND foliage
    } else if maps.shading.y > 0.0 {
        // A crown of leaf cards isn't a solid ball: light comes through its
        // leaves and its holes, and `lit_leaf` shades its inside and its foot
        // itself, so screen-space occlusion counts for a share of its strength.
        color = lit_leaf(in, shaded, geometric, metalness, roughness,
            mapped * pow(screen, LEAF_SCREEN_OCCLUSION) * baked, dielectric, solid, maps.shading.y,
            maps.shading.z > 0.5, deciduous_leaf(), season_shift());
    // PHONE END
    } else {
        standard = true;
        // Bump shadowing only with a normal map (`maps.settings.x`, its
        // scale, is 0 without one).
        // Where its ambient occlusion map is dark, it lies low: water
        // gathers there first when it's wet.
        var cavity = -1.0;
        if maps.settings.z > 0.0 {
            let open = map_value(occlusion_texel, maps.occlusion, maps.invert.z);
            cavity = saturate((1.0 - open) * WET_CAVITY_FROM_OCCLUSION * maps.settings.z);
            // Its own relief shades slanting sunlight in its cracks.
            micro_open = mapped;
        }
        // Deep in a mouth, the lips and cheeks shade the sun and lamps as
        // they do the sky: evenly, whichever way the light comes in. (With
        // the sun taking 85 % of the darkening and micro-shadowing on top,
        // the back teeth in a laugh kept a fifth of the sun where their
        // ambient light kept a sixteenth, falling off as the square across
        // their slopes: each cusp read lit or black, speckled grey lumps
        // beside the even front teeth, 2026-12-30.)
        if mouth < 1.0 {
            direct_open = mouth;
        }
        // Its clear coat, if any (`clear_coat_uniform`).
        clear_coat = maps.toon.xw;
        // How brightly it shines back at lamps by the eye
        // (`retroreflection_uniform`).
        retroreflection = maps.levels.z;
        // A tree's bark greys where its mask says it's weathered. On a leaf
        // (lit as standard only while its own lighting builds, or on a
        // phone) the mask is its cluster's shade, which mustn't grey it.
        var base_color = shaded.base_color;
        if foliage && maps.shading.y <= 0.0 {
            base_color = weathered_wood(base_color, in.foliage.y);
        }
        // Its Weathering's moss, damp, rust, peeling paint and grime
        // (aging.wgsl), before the weather wets and snows on it.
        var surface = Aged(base_color, metalness, roughness, shaded.normal);
        if maps.aging_place.x > 0.0 && !foliage {
            surface = aged(in.world_position, geometric, shaded.normal, base_color, metalness,
                roughness, cavity, in.item_middle.y - in.item_half_size.y, in.item_middle);
        }
        color = light_surface_low(in.world_position, geometric, surface.normal,
            in.clip_position.xy, surface.base_color, surface.metalness,
            clamp(surface.roughness, 0.04, 1.0), occlusion, dielectric, solid,
            maps.settings.x != 0.0, cavity, true);
    }

    // Solid items stay solid whatever the texture's alpha, so the window's
    // own alpha stays 1.
    let alpha = select(clamp(shaded.opacity, 0.0, 1.0), 1.0, solid);
    // Deep in a mouth, the light that reaches it is warm (`mouth_warmth`).
    color *= mouth_warmth(in.rise);
    let eye = frame.camera_position.xyz;
    let seen = fogged_open(frame.fog, eye, in.world_position, color + shaded.emissive, haze_open());
    // See-through items blend premultiplied (`create_pipeline_for`): what
    // enters the surface counts by its opacity, what it reflects in whole
    // (`see_through_specular`, the Standard model's), dimmed by the fog
    // between, as `seen` is.
    var reflected = vec3<f32>(0.0);
    if see_through && !solid && standard {
        let specular = see_through_specular(in.world_position, geometric, shaded.normal,
            in.clip_position.xy, shaded.base_color, metalness, roughness, occlusion, dielectric);
        let open = haze_open();
        reflected = fogged_open(frame.fog, eye, in.world_position, specular, open)
            - fogged_open(frame.fog, eye, in.world_position, vec3<f32>(0.0), open);
    }
    return vec4<f32>(seen * alpha + reflected * (1.0 - alpha), alpha);
}

// How dark an ambient occlusion map must be (times this) for water to
// gather there as in the deepest crack (`light_surface_low`).
const WET_CAVITY_FROM_OCCLUSION: f32 = 1.6;
// The smoothest a film of water leaves a leaf (`lit_leaf`). A wet leaf has
// a sheen, not a shine: at 0.3 (until 2026-12-25) the soaked leaves and
// grass of Paul's rainy forest mirrored the overcast sky as a chalky grey.
const WET_LEAF_ROUGHNESS: f32 = 0.45;
// How far over its plant's foot (units) a leaf starts to be part of the
// canopy, and from where it wholly is: there a crown's outer leaves see the
// sky over them (`crown_sky_share`), while an undergrowth plant's leaves,
// and a crown's inner ones, are under the canopy's shade.
const CROWN_SKY_HEIGHTS: vec2<f32> = vec2<f32>(8.0, 20.0);
// How much of the sky over a leaf the crowns hide from its mirror
// (`canopy_mirror_shade`): more than from the ground's, since a wet leaf
// mirroring the canopy's gaps was a pale, chalky leaf.
const LEAF_MIRROR_SHADE: f32 = 0.9;

// How much of what a translucent surface passes on it no longer reflects.
const LEAF_REFLECTION_LOSS: f32 = 0.6;
// How much of its colour thin glass's face keeps of the light falling on
// it (`lit_thin_cloth`): stained glass is almost all colour passed
// through, little scattered back.
const THIN_GLASS_DIFFUSE: f32 = 0.06;

// How much of screen-space ambient occlusion's darkening a leaf takes (an
// exponent on it). The prepass sees a crown as a heap of solid cards, so
// each leaf in it was darkened as if it were deep in a solid ball, on top of
// the crown's own shade (`CANOPY_DEPTH_SHADE`, `LEAF_FOOT_SHADE`): at the
// Overgrown Street showcase's strength (1.6) every crown went near black.
// Leaves pass light and the cards have holes, so they take half of it
// (its square root): enough to keep the clusters of leaves apart (0.35
// flattened a forest seen from above).
const LEAF_SCREEN_OCCLUSION: f32 = 0.5;

// How much of each color a leaf lets through, compared with what it
// reflects: green and red pass, blue is taken, so lit from behind it glows
// a brighter, yellower green.
const THROUGH_LEAF_TINT: vec3<f32> = vec3<f32>(1.0, 1.12, 0.35);

// How many layers of leaves a line right through a crown crosses: the sun
// reaching a leaf part way through it has passed that share of them, each
// passing `LEAF_PASS_ON` of it.
const CROWN_LEAF_LAYERS: f32 = 1.5;

// How far a leaf's light is turned from its own card toward the outside of
// its plant. Foliage is a volume: it's lit by where in the crown it is far
// more than by which way one card happens to face.
const CANOPY_BEND: f32 = 0.6;
// How much sky reaches the very middle of a crown, compared with its outside.
const CANOPY_DEPTH_SHADE: f32 = 0.5;
// A crown's mass sits above the middle of the plant, by this share of half
// its height: the trunk or stems are below.
const CANOPY_LIFT: f32 = 0.3;
// How many times taller than wide a crown is when it starts being taken as
// a cone, and when it's all cone (`leaf_canopy`).
const CANOPY_CONE_SLENDER: vec2<f32> = vec2<f32>(1.3, 1.8);
// How rough a leaf is at least, on the outside of a crown and deep inside it.
// Rough enough, a leaf seen edge-on doesn't mirror a white sky as grey.
const LEAF_ROUGHNESS_OUTSIDE: f32 = 0.72;
const LEAF_ROUGHNESS_INSIDE: f32 = 0.9;
// How rough a glossy leaf (ivy, `Material::glossy_leaf`) is at least: a
// waxy sheen, not a mirror, and rough enough that the light probes darken
// its reflection of the sky (`SKY_SEEN_ROUGHNESS`). Smoother, ivy in a
// room no reflection probe covers mirrored the open sky and shone white.
const GLOSSY_LEAF_ROUGHNESS: f32 = 0.45;
// How far what lies on a leaf (rain, snow) follows its crown's shape and
// not its own card's, and how much further up the outside of a crown faces
// for it: snow caps a bush.
const LEAF_SNOW_CROWN: f32 = 0.65;
const LEAF_SNOW_LIFT: f32 = 0.45;
// How much less snow a low plant's leaves hold (grass, ferns: thin leaves
// that bend under it), as a share of what a crown's hold.
const LEAF_SNOW_LOW: f32 = 0.5;
// Snow on clinging and hanging leaves (ivy; `ivy_snow_lie`): how steeply a
// leaf's facing counts (its height raised to this power, so a leaf tipped
// 30 degrees from up still holds its clumps whole and one at 45 about
// half as much), the size in units
// of the clumps it lies in, and how much less up a leaf counts between
// them (where none lies).
const IVY_SNOW_STEEP: f32 = 1.4;
const IVY_SNOW_CLUMP: f32 = 0.07;
const IVY_SNOW_BARE: f32 = 0.45;
// The distances in units over which the clumps blend to their average.
const IVY_SNOW_FAR: vec2<f32> = vec2<f32>(10.0, 30.0);
// How far a low plant's leaves face up for the light, whichever way their
// cards face (added to the bent normal before it's made unit length), and
// the heights in units between which that fades out: grass and low brush
// are ground cover, lit like the ground they stand on. An upright card
// lit by the way it faces takes little of a high sun and most of the
// horizon's light, so pale grass looked dull at noon and glowed at dusk
// while the ground around it went dark. A tree's crown keeps its own shape.
const LEAF_GROUND_LIFT: f32 = 0.8;
const LEAF_GROUND_HEIGHTS: vec2<f32> = vec2<f32>(3.0, 9.0);
// How much of the surrounding light reaches the foot of a plant, and how far
// up it (of its height) the shade lasts: its own leaves and stems stand in
// the way, so it's darker toward the ground and sits on it. Ground cover
// (`LEAF_GROUND_HEIGHTS`) is shaded more: a tuft of grass or a fern is
// densest at its foot, and its foot is what meets the ground. Screen-space
// occlusion, which had darkened it there, counts for less on leaves now
// (`LEAF_SCREEN_OCCLUSION`).
const LEAF_FOOT_SHADE: f32 = 0.55;
const LEAF_FOOT_SHADE_LOW: f32 = 0.3;
const LEAF_FOOT_REACH: f32 = 0.5;
// How far the sky that comes through a leaf is taken from above rather than
// from straight behind it (added to the far side's direction before it's
// made unit length): light comes down through a crown or a tuft from leaf
// to leaf, so even a leaf whose far side faces the ground glows a little.
const LEAF_SKY_WRAP: f32 = 0.35;
// How much individual leaves differ in brightness and in hue.
const LEAF_TONE_VARIATION: f32 = 0.2;
const LEAF_HUE_VARIATION: f32 = 0.18;
// How much whole trees differ from each other, by where each stands: a
// wood of one species isn't one green (every crown came out the same
// yellow-green in Overgrown Street, 2026-12-04). Brighter crowns lean a
// little yellower, darker ones bluer, as sun-grown and shade-grown leaves
// do. Only plants taller than `LEAF_GROUND_HEIGHTS` (grass and ferns have
// variation of their own).
const LEAF_PLANT_TONE: f32 = 0.16;
// How much yellower a tree's sunlit clusters are, and bluer its shaded
// ones deep in the crown, as a share of `LEAF_HUE_VARIATION` either way,
// on top of the spray's own: sun leaves and shade leaves (a crown read one
// even green, 2026-12-29 review). Only plants with their own foliage data.
const LEAF_SUN_HUE: f32 = 0.6;
const LEAF_PLANT_HUE: f32 = 0.1;

// How much of the time from green to turned a cluster waits for its turn
// (by its shade mask), so a crown turns patch by patch; and the most of a
// low plant's colour the dryness takes, and of a leaf's spring's green.
const SEASON_TURN_WAIT: f32 = 0.6;
const SEASON_DRY_MOST: f32 = 0.85;
const SEASON_FRESH_MOST: f32 = 0.55;
// Where a fallen leaf's corners go: all to one point outside the view, so
// its triangles have no area and nothing is drawn.
const FALLEN: vec4<f32> = vec4<f32>(2.0, 2.0, 2.0, 1.0);

// Whether the item's material is a leaf the Season changes: a standard
// one that lets light through, neither glossy (ivy, laurel) nor evergreen
// (`Maps::shading` z and w).
fn deciduous_leaf() -> bool {
    return maps.shading.x == SHADING_STANDARD && maps.shading.y > 0.0
        && maps.shading.z < 0.5 && maps.shading.w < 0.5;
}

// How much earlier (up to 1) or later (down to -1) a deciduous leaf's
// species turns (`Material::season_shift`, carried in `Maps::shading.w`
// at 0.4 a whole shift, below evergreen's 1).
fn season_shift() -> f32 {
    return clamp(maps.shading.w * 2.5, -1.0, 1.0);
}

// Whether a corner of a cluster with shade mask `mask` (a tree's foliage
// data, below 0 for none) has fallen: the clusters whose mask is under the
// share fallen (`frame.season.y`). Only a tree with the data drops leaves.
fn fallen_leaf(mask: f32) -> bool {
    return fallen_cluster(mask) && deciduous_leaf();
}

// Whether a cluster with shade mask `mask` has fallen, if it's a
// deciduous leaf's (`fallen_leaf`).
fn fallen_cluster(mask: f32) -> bool {
    return frame.season.y > 0.0 && mask >= 0.0 && mask < frame.season.y;
}

// A leaf of colour `color` at this time of year (`frame.season`): `mask` its
// cluster's shade (below 0 for none), `middle` its plant's middle, `tall`
// 1 for a tree's leaf and 0 for a low plant's. A tall plant's leaves turn
// to its autumn colour cluster by cluster, the last brown in winter; a low
// plant's dry to straw; spring's leaves come in light. `deciduous` is
// `deciduous_leaf()`, asked by the caller: grass (grass.wgsl) has no `maps`
// bound, and a pipeline whose shader reads it fails to build.
fn seasoned_leaf(color: vec3<f32>, mask: f32, middle: vec3<f32>, tall: f32, deciduous: bool,
    shift: f32) -> vec3<f32> {
    var season = frame.season;
    if !deciduous || all(season == vec4<f32>(0.0)) {
        return color;
    }
    // A species that feels the cold sooner turns sooner: twice as far
    // along at a shift of 1, half at -1 (`season_shift`).
    season.x = saturate(season.x * exp2(shift));
    let plant = plant_random(middle.xz, 1u);
    let cluster = select(plant.y, mask, mask >= 0.0);
    // Its turn, and where its tree's colours lie between yellow and red.
    let wait = cluster * SEASON_TURN_WAIT;
    let turned = smoothstep(wait, wait + (1.0 - SEASON_TURN_WAIT), season.x) * tall;
    let pick = fract(plant.x * 0.8 + cluster * 0.35);
    let autumn = select(mix(SEASON_ORANGE, SEASON_RED, 2.0 * pick - 1.0),
        mix(SEASON_YELLOW, SEASON_ORANGE, 2.0 * pick), pick < 0.5);
    let dead = smoothstep(0.5, 0.9, season.y);
    let fall = mix(season_colour(autumn, color, SEASON_BRIGHTNESS.x),
        season_colour(SEASON_BROWN, color, SEASON_BRIGHTNESS.y), dead);
    var seasoned = mix(color, season_colour(SEASON_FRESH, color, SEASON_BRIGHTNESS.z),
        SEASON_FRESH_MOST * season.w);
    seasoned = mix(seasoned, fall, turned);
    let dry = SEASON_DRY_MOST * season.z * (1.0 - tall);
    return mix(seasoned, season_colour(SEASON_STRAW, color, SEASON_BRIGHTNESS.w), dry);
}

// Where a leaf is in its plant.
struct Canopy {
    // Away from the crown's middle, in world space.
    normal: vec3<f32>,
    // 0 deep inside the crown, 1 on its outside.
    openness: f32,
}

// The crown is taken as the ball filling the item, a little above its middle.
fn leaf_canopy(world_position: vec3<f32>, middle: vec3<f32>, half_size: vec3<f32>, fallback: vec3<f32>)
    -> Canopy {
    let safe = max(half_size, vec3<f32>(0.001));
    let along = (world_position - middle) / safe - vec3<f32>(0.0, CANOPY_LIFT, 0.0);
    let reach = length(along);
    if reach < 0.001 {
        return Canopy(fallback, 0.0);
    }
    var canopy = Canopy(along / reach, smoothstep(0.2, 0.95, reach));
    // A tall, narrow crown (a spruce's, a poplar's) is a cone, its point at
    // the item's top and its widest at the foot: taken as a ball, its top
    // faced the sky (a pale band down its middle) and its lower boughs the
    // ground (near black).
    let wide = max(safe.x, safe.z);
    let cone = smoothstep(CANOPY_CONE_SLENDER.x, CANOPY_CONE_SLENDER.y, safe.y / wide);
    if cone > 0.0 {
        let from_middle = world_position - middle;
        let level = vec2<f32>(from_middle.x, from_middle.z);
        let r = length(level);
        let side = select(vec2<f32>(0.0), level / max(r, 1e-4), r > 1e-4);
        let surface = normalize(vec3<f32>(side.x * 2.0 * safe.y, wide, side.y * 2.0 * safe.y));
        let below_top = clamp((safe.y - from_middle.y) / (2.0 * safe.y), 0.0, 1.0);
        let open = smoothstep(0.2, 0.95, r / max(wide * below_top, 0.001));
        canopy = Canopy(normalize(mix(canopy.normal, surface, cone)),
            mix(canopy.openness, open, cone));
    }
    return canopy;
}

// The sunlight reaching a leaf at `world_position` through its crown's
// other leaves (the item's box taken as a ball): what lights the crown's
// sunward side, where a line toward the sun leaves it, less a layer's
// `LEAF_PASS_ON` for each of the `CROWN_LEAF_LAYERS` it crosses on the way.
// The shadow maps see a leaf behind the sunward layer as in shade, so
// before 2026-12-29 a crown seen against the sun was near black-green, where
// a real one glows yellow-green at its edges and between its layers. A crown
// in a building's shadow is dark at its sunward side too, so stays dark.
fn crown_sun_through(world_position: vec3<f32>, middle: vec3<f32>, half_size: vec3<f32>,
    pixel: vec2<f32>) -> f32 {
    let toward = frame.sun_direction.xyz;
    let safe = max(half_size, vec3<f32>(0.001));
    let p = (world_position - middle) / safe;
    let d = toward / safe;
    let a = dot(d, d);
    let b = dot(p, d);
    let reach = b * b - a * (dot(p, p) - 1.0);
    if reach <= 0.0 || a < 1e-8 {
        return 0.0;
    }
    let root = sqrt(reach);
    // How far toward the sun to the crown's edge, and right across it.
    let out = max((root - b) / a, 0.0);
    let across = 2.0 * root / a;
    let layers = CROWN_LEAF_LAYERS * clamp(out / max(across, 1e-4), 0.0, 1.0);
    let edge = soft_sun_visibility(world_position + toward * out, toward, pixel);
    return edge * pow(LEAF_PASS_ON, layers);
}

// A leaf's own brightness and hue: every card faces its own way, so the way
// it faces tells them apart without any data of its own, and where it is
// shifts whole sprays of them together, or its cluster's shade (`mask`, 0
// to 1, a tree's foliage data; below 0 for none) does. Smooth, so a bent
// card has no seams.
fn leaf_tone(unflipped_normal: vec3<f32>, world_position: vec3<f32>, base_color: vec3<f32>,
    mask: f32, middle: vec3<f32>, tall: f32) -> vec3<f32> {
    let n = unflipped_normal;
    // The whole plant's own tone and hue, -1 to 1 each, from where it stands.
    let plant = plant_random(middle.xz, 0u) * 2.0 - 1.0;
    let plant_tone = plant.x * LEAF_PLANT_TONE * tall;
    let plant_hue = (0.6 * plant.x + 0.4 * plant.y) * LEAF_PLANT_HUE * tall;
    let spray = select(sin(dot(world_position, vec3<f32>(1.13, 0.71, 1.37))), 2.0 * mask - 1.0,
        mask >= 0.0);
    let tone = 0.65 * sin(dot(n, vec3<f32>(41.3, 67.1, 29.7))) + 0.35 * spray;
    let sun_hue = select(0.0, LEAF_SUN_HUE * (2.0 * mask - 1.0), mask >= 0.0);
    let hue = 0.65 * sin(dot(n, vec3<f32>(23.9, 13.7, 57.1))) + 0.35 * spray + sun_hue;
    // Olive one way, blue-green the other.
    let tint = vec3<f32>(1.0 + LEAF_HUE_VARIATION * hue + plant_hue, 1.0,
        1.0 - LEAF_HUE_VARIATION * hue - plant_hue);
    // Never more than all the light that reaches it: toned up, a white or
    // very pale leaf's color came out over 1.
    let toned = base_color * tint * (1.0 + LEAF_TONE_VARIATION * tone) * (1.0 + plant_tone);
    return min(toned, max(base_color, vec3<f32>(1.0)));
}

// Two numbers from 0 to 1 for the plant whose item's middle stands at
// `place` (`salt` for another pair), the same on every GPU: an integer
// hash of where it stands, to a centimetre (pcg2d, Jarzynski and Olano
// 2020, "Hash Functions for GPU Rendering"). Until 2026-12-28 they were
// `fract(sin(x) * 43758.5453)`, which hangs on the last bits of a sine
// some hundreds of radians round, and GPUs work those out differently: the
// same tree took another tone on Paul's PC than on the test machine (a
// white leaf about a fifth brighter there).
fn plant_random(place: vec2<f32>, salt: u32) -> vec2<f32> {
    var v = bitcast<vec2<u32>>(vec2<i32>(floor(place * 100.0)));
    v = v * 1664525u + vec2<u32>(1013904223u) + vec2<u32>(salt, salt * 2654435761u);
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    return vec2<f32>(v >> vec2<u32>(8u)) / 16777216.0;
}

// The way snow lies on a clinging or hanging leaf facing `normal` at
// `world_position`: its own facing, but steeper (`IVY_SNOW_STEEP`), and
// steeper still between clumps a few centimetres across, so a leaf tipped
// up carries snow in soft clumps with leaf between, as snow caught in ivy
// does, not a whole leaf turned white with the card's hard outline (Paul's
// snowy pickup, 2026-12-14: "snow accumulating at a weird angle and
// looking messy"). The clumps are fixed in the world, not on the leaf, so
// a swaying leaf moves under them a little; at this size it reads as the
// snow shifting.
fn ivy_snow_lie(normal: vec3<f32>, world_position: vec3<f32>) -> vec3<f32> {
    let at = world_position / IVY_SNOW_CLUMP;
    let clump = 0.5 * cloud_noise2(vec2<f32>(at.x + 0.6 * at.z, at.y) + 17.0)
        + 0.5 * cloud_noise2(vec2<f32>(at.z - 0.6 * at.x, at.y * 1.3) + 43.0);
    // Far off the clumps are smaller than a pixel and would shimmer: there
    // their average holds.
    let far = smoothstep(IVY_SNOW_FAR.x, IVY_SNOW_FAR.y,
        distance(frame.camera_position.xyz, world_position));
    let held = mix(mix(IVY_SNOW_BARE, 1.0, smoothstep(0.34, 0.58, clump)),
        0.5 * (1.0 + IVY_SNOW_BARE), far);
    let up = pow(max(normal.y, 0.0), IVY_SNOW_STEEP) * held;
    let level = normal.xz / max(length(normal.xz), 1e-4);
    let side = sqrt(max(1.0 - up * up, 0.0));
    return vec3<f32>(level.x * side, up, level.y * side);
}

// A leaf's light: reflected, and come through it from behind.
fn lit_leaf(
    in: VertexOut,
    shaded: Surface,
    geometric: vec3<f32>,
    metalness: f32,
    roughness: f32,
    occlusion: f32,
    dielectric: vec3<f32>,
    solid: bool,
    amount: f32,
    // A leaf with a sheen of its own (ivy; `Material::glossy_leaf`): at its
    // own roughness, raised only to `GLOSSY_LEAF_ROUGHNESS`, not to a leaf's
    // least.
    glossy_leaf: bool,
    // A leaf the Season turns and drops (`deciduous_leaf`); false for grass,
    // which dries by its own `dry`.
    deciduous: bool,
    // How much earlier (up to 1) or later (down to -1) its species turns
    // (`season_shift`; 0 for grass).
    shift: f32,
) -> vec3<f32> {
    let canopy = leaf_canopy(in.world_position, in.item_middle, in.item_half_size, shaded.normal);
    let low = 1.0 - smoothstep(LEAF_GROUND_HEIGHTS.x, LEAF_GROUND_HEIGHTS.y,
        2.0 * in.item_half_size.y);
    let crown = mix(shaded.normal, canopy.normal, CANOPY_BEND * (1.0 - leaf_as_it_faces));
    let bent = normalize(crown + vec3<f32>(0.0, LEAF_GROUND_LIFT * low, 0.0));
    // The sky comes through from the leaf's far side in its crown, not lifted
    // as a low plant's light is (lifted, a tuft's far side faced the ground,
    // so grass let through only the ground's dark and was darker than if it
    // let nothing through), and partly from above (`LEAF_SKY_WRAP`).
    let away = -crown / max(length(crown), 1e-4);
    let far = normalize(away + vec3<f32>(0.0, LEAF_SKY_WRAP, 0.0));
    let base_color = seasoned_leaf(leaf_tone(normalize(in.normal), in.world_position,
        shaded.base_color, in.foliage.y, in.item_middle, 1.0 - low), in.foliage.y, in.item_middle,
        1.0 - low, deciduous, shift);
    // Darker toward its foot, where the plant shades itself, and deep in
    // its crown; a tree with its own baked occlusion (foliage W3b) has that
    // in `occlusion` already, worked out from its crown's real shape.
    let foot = in.item_middle.y - in.item_half_size.y;
    let up_it = (in.world_position.y - foot) / max(2.0 * in.item_half_size.y, 0.001);
    let open = select(mix(CANOPY_DEPTH_SHADE, 1.0, canopy.openness)
        * mix(mix(LEAF_FOOT_SHADE, LEAF_FOOT_SHADE_LOW, low), 1.0,
            smoothstep(0.0, LEAF_FOOT_REACH, up_it)), 1.0,
        in.foliage.y >= 0.0 || leaf_self_shade <= 0.0);
    let rough = max(roughness, select(
        mix(LEAF_ROUGHNESS_INSIDE, LEAF_ROUGHNESS_OUTSIDE, canopy.openness),
        GLOSSY_LEAF_ROUGHNESS, glossy_leaf));
    // Rain and snow lie on the plant, not on each card of it: on the top of
    // its crown, the way the crown faces there, and more on the cards that
    // face up themselves. No water stands on leaves. Ivy (a glossy leaf,
    // clinging to a wall or a car) and what hangs has no crown to cap: it
    // lies by how each leaf faces. Until 2026-12-14 ivy took it by its box as
    // a bush's crown does, and the ivy on the side of Paul's snowy pickup was
    // flat white cut-outs of leaves.
    let clings = glossy_leaf || item_hangs(in.role);
    let crowned = select(1.0, 0.0, clings);
    var lie = normalize(mix(shaded.normal, canopy.normal, LEAF_SNOW_CROWN * crowned)
        + vec3<f32>(0.0, LEAF_SNOW_LIFT * canopy.openness * crowned, 0.0));
    if clings {
        lie = ivy_snow_lie(lie, in.world_position);
    }
    var weather = weathered_lying(in.world_position, lie, false, false, true, -1.0, bent,
        base_color, metalness, rough);
    // Little snow clings to a blade of grass or a low plant's thin leaves:
    // half what lies on a crown's.
    weather.base_color = mix(base_color, weather.base_color,
        1.0 - LEAF_SNOW_LOW * low * weather.snow);
    // Snow settled between the blades and round the stems near the ground:
    // not on ivy or what hangs, whose leaves the ground's snow buries or
    // doesn't reach. Until 2026-12-14 ivy on the side of Paul's snowy pickup
    // was taken for grass in the snow (the field's ground there blends from
    // the pickup's top to the road) and turned white.
    let settled = select(snow_among_blades(in.world_position), 0.0, clings);
    if settled > 0.0 {
        weather.base_color = mix(weather.base_color, SNOW_COLOR, settled);
        weather.roughness = mix(weather.roughness, SNOW_ROUGHNESS, settled);
        weather.metalness = mix(weather.metalness, 0.0, settled);
        weather.snow = max(weather.snow, settled);
    }
    // A wet leaf has a sheen, never a mirror's shine.
    weather.roughness = max(weather.roughness, min(rough, WET_LEAF_ROUGHNESS));
    // Under the canopy its leaves mirror the crowns' shade, not the sky,
    // but for a crown's own outer leaves up in it (`sky_open_under_crowns`).
    let over_foot = in.world_position.y - foot;
    crown_sky_share = 1.0 - canopy.openness
        * smoothstep(CROWN_SKY_HEIGHTS.x, CROWN_SKY_HEIGHTS.y, over_foot);
    canopy_mirror_shade = LEAF_MIRROR_SHADE;
    // `bent` leans by the crown, not by bumps: no bump shadowing.
    let reflected_light = shade_surface(in.world_position, geometric, weather.normal,
        in.clip_position.xy, weather.base_color, weather.metalness, weather.roughness,
        occlusion * mix(open, 1.0, weather.snow), dielectric, solid, false);
    crown_sky_share = 1.0;
    canopy_mirror_shade = CANOPY_MIRROR_SHADE;
    // What passes through isn't also reflected, and nothing passes snow.
    let through = amount * (1.0 - weather.snow);
    // Low plants (grass, a ground cover) take their light through by their
    // own cover (`sun_through_cover`), not a crown's.
    let crown_sun = crown_sun_through(in.world_position, in.item_middle, in.item_half_size,
        in.clip_position.xy) * (1.0 - low);
    return reflected_light * (1.0 - LEAF_REFLECTION_LOSS * through)
        + through_thin(in.world_position, geometric, shaded.normal, far, in.clip_position.xy,
            weather.base_color, THROUGH_LEAF_TINT, occlusion, open, through, crown_sun,
            frame.leaves);
}

// Thin cloth that hangs (a drape, washing on a line), or a material file's
// thin cloth (an awning, a blind: `Material::thin_cloth`), with light coming
// through it: lit by the way it faces and in its own colors, with none of
// what makes a leaf a leaf (the crown's shape, the tones from leaf to leaf,
// the green of the light that comes through). Before 2026-11-23 a drape
// with a translucency was lit as a leaf, and glowed yellow-green in the sun.
fn lit_thin_cloth(
    in: VertexOut,
    shaded: Surface,
    geometric: vec3<f32>,
    metalness: f32,
    roughness: f32,
    occlusion: f32,
    dielectric: vec3<f32>,
    solid: bool,
    amount: f32,
    glass: bool,
) -> vec3<f32> {
    // PHONE INSTEAD: return vec3<f32>(0.0);
    let weather = weathered(in.world_position, geometric, shaded.normal, shaded.base_color,
        metalness, roughness);
    let through = amount * (1.0 - weather.snow);
    // Glass: its colour is what comes through. Its face keeps almost none
    // of the light falling on it (only its gloss, the sky's reflection), so
    // from the bright side it's dark and from the dim side it glows; what
    // passes isn't held back by a reflection it hardly has. One call each
    // to `shade_surface` and `through_thin` for both, with the inputs
    // chosen: a second copy of each, inlined, made the scene shader big
    // enough that a software GPU (lavapipe) ran out of memory building it
    // (2026-12-29).
    let faced = select(weather.base_color, weather.base_color * THIN_GLASS_DIFFUSE, glass);
    let kept = select(1.0 - LEAF_REFLECTION_LOSS * through, 1.0, glass);
    let reflected_light = shade_surface(in.world_position, geometric, weather.normal,
        in.clip_position.xy, faced, weather.metalness, weather.roughness, occlusion,
        dielectric, solid, false);
    return reflected_light * kept
        + through_thin(in.world_position, geometric, shaded.normal, -shaded.normal,
            in.clip_position.xy, weather.base_color, vec3<f32>(1.0), occlusion, 1.0, through,
            0.0, vec4<f32>(0.0));
    // PHONE END
}

// The light that comes through a thin surface from its far side, from the
// sun and from the sky behind it, scattered toward the viewer. The sun
// lights each leaf by its own card (`n`), a sharp thing; the sky by the
// crown around it (`far`, the way its far side faces, and `open`), a soft
// one. `light` is `Frame::leaves` for a leaf (realism pass RP8): part of
// the sun's light goes on forward (Henyey-Greenstein), so a leaf glows
// brightest seen against the sun, and it comes through a card turned a
// little toward the sun too (wrap). All zeros, the sun's light is spread
// evenly, as cloth's is (and leaves' before RP8). Occlusion counts by half: what's close in front of a leaf doesn't
// block what reaches it from behind. What passes is at most what the
// surface doesn't reflect (`LEAF_REFLECTION_LOSS`), so a pale leaf with a
// strong tint can't give back more than reaches it. `crown_sun` is the sun
// reaching it through other leaves (`crown_sun_through`; 0 for cloth): it
// gets the more of that and what the shadow maps let by.
fn through_thin(
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    n: vec3<f32>,
    far: vec3<f32>,
    pixel: vec2<f32>,
    base_color: vec3<f32>,
    tint: vec3<f32>,
    occlusion: f32,
    open: f32,
    amount: f32,
    crown_sun: f32,
    light: vec4<f32>,
) -> vec3<f32> {
    let sun_visible = max(soft_sun_visibility(world_position, -geometric, pixel), crown_sun)
        * cloud_shadow(frame.clouds, world_position, frame.sun_direction.xyz)
        * sun_through_cover;
    let wrap = light.z;
    let reach = clamp((dot(-n, frame.sun_direction.xyz) + wrap) / (1.0 + wrap), 0.0, 1.0)
        / (1.0 + wrap);
    let g = light.y;
    let toward_sun = dot(normalize(frame.camera_position.xyz - world_position),
        -frame.sun_direction.xyz);
    let forward = light.w * (1.0 - g * g)
        / (4.0 * PI * pow(max(1.0 + g * g - 2.0 * g * toward_sun, 1e-4), 1.5));
    let from_sun = frame.sun_radiance.rgb * sun_visible * reach
        * mix(1.0 / PI, forward, light.x);
    let from_sky = surrounding_diffuse_unseen_roofed(world_position, far, frame.sky_top.w,
        surface_roofs) * open;
    let reflects = base_color * (1.0 - LEAF_REFLECTION_LOSS * amount);
    let passes = min(amount * base_color * tint, max(vec3<f32>(1.0) - reflects, vec3<f32>(0.0)));
    return passes * mix(1.0, occlusion, 0.5) * (from_sun + from_sky);
}

// `Maps::shading`'s models. Must match `SHADING_*` in renderer/types.rs.
const SHADING_STANDARD: f32 = 0.0;
const SHADING_UNLIT: f32 = 1.0;
const SHADING_TOON: f32 = 2.0;
const SHADING_SKIN: f32 = 3.0;
const SHADING_HAIR: f32 = 4.0;
const SHADING_CLOTH: f32 = 5.0;

// How far round from the camera a toon surface's rim light starts (in
// 1 - cos of the angle), and how large a highlight of size 1 is (its
// half-angle in radians).
const TOON_RIM_WIDTH: f32 = 0.35;
const TOON_HIGHLIGHT_ANGLE: f32 = 0.5;

// Cuts `x` (0 to 1) into the material's bands, or reads its ramp at `x`
// (its middle row, left to right, one pixel unblended).
fn toon_band(x: f32) -> vec3<f32> {
    let light = clamp(x, 0.0, 1.0);
    let steps = maps.shading.y;
    if steps < 1.0 {
        let size = textureDimensions(specular_texture);
        let at = vec2<u32>(u32(round(light * f32(size.x - 1u))), size.y / 2u);
        return textureLoad(specular_texture, at, 0).rgb;
    }
    // Any light at all lifts a point to the first band, and each band's
    // lower edge blends over `softness` of a band.
    let scaled = light * steps;
    let below = floor(scaled);
    let blend = clamp((scaled - below) / max(maps.shading.z, 1e-4), 0.0, 1.0);
    return vec3<f32>(min((below + blend) / steps, 1.0));
}

// 0 below `edge`, 1 above it, blended over `softness` of `width`.
fn toon_step(value: f32, edge: f32, width: f32) -> f32 {
    return clamp((value - edge) / max(maps.shading.z * width, 1e-4), 0.0, 1.0);
}

// One light on a toon surface: its banded share (how squarely it falls,
// times its shadow) of the base color, plus the highlight, in its color.
fn toon_light(n: vec3<f32>, v: vec3<f32>, arrival: Arrival, base_color: vec3<f32>) -> vec3<f32> {
    let n_dot_l = max(dot(n, arrival.l), 0.0);
    let diffuse = base_color / PI * toon_band(n_dot_l * arrival.visible);
    let h = normalize(v + arrival.l);
    let cut = cos(maps.shading.w * TOON_HIGHLIGHT_ANGLE);
    let highlight = toon_step(dot(n, h), cut, 1.0 - cut) * arrival.visible
        * select(0.0, 1.0, n_dot_l > 0.0 && maps.shading.w > 0.0);
    return (diffuse + vec3<f32>(highlight / PI)) * arrival.radiance;
}

// The light a toon surface gives back toward the camera, from the same
// lights and shadows as `light_surface` (the weather too), but cut into
// bands, with a rim light around its outline and flat ambient light.
fn toon_surface(
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    normal: vec3<f32>,
    pixel: vec2<f32>,
    base_color: vec3<f32>,
    occlusion: f32,
    solid: bool,
) -> vec3<f32> {
    // PHONE INSTEAD: return vec3<f32>(0.0);
    let weather = weathered(world_position, geometric, normal, base_color, 0.0, 1.0);
    let n = weather.normal;
    let color = weather.base_color;
    let v = normalize(frame.camera_position.xyz - world_position);

    let sun_parts = sun_arrival_parts(world_position, geometric, pixel, solid);
    let sun = sun_parts.arrival;
    var lit = toon_light(n, v, sun, color);
    let flash = lightning_arrival(world_position, sun.l, sun_parts.shadow);
    if flash.radiance.b > 0.0 {
        lit += toon_light(n, v, flash, color) + lightning_fill(world_position, n, color, flash);
    }
    let lamps = tile_lamps(pixel, world_position);
    var slot = 0u;
    for (var i = 0u; i < lamps.count; i++) {
        let lamp = lamp_arrival(lamps, i, slot, world_position, geometric, pixel, solid);
        slot += lamp_slots(lamps, i);
        if lamp.visible > 0.0 {
            lit += toon_light(n, v, lamp, color);
        }
    }

    let surrounding = surrounding_diffuse(world_position, n, frame.sky_top.w);
    let ambient = occlusion * surrounding * color;
    // The rim catches the sun (where it isn't shadowed) and the sky.
    let rim = maps.toon.x * toon_step(1.0 - max(dot(n, v), 0.0), 1.0 - TOON_RIM_WIDTH,
        TOON_RIM_WIDTH) * (sun.radiance * sun.visible / PI + surrounding);
    return lit + ambient + rim;
    // PHONE END
}

// Whether a fading item leaves out the pixel at `pixel`, in a fine pattern,
// so two meshes cross-fade without sorting or blending (level of detail, and
// foliage near its cull distance). A fade of 1 draws every pixel. Below 1,
// only the pixels whose noise is under it are drawn; above 1, only the
// others. So a mesh fading in at `t` and one fading out at `1 + t` draw
// each pixel exactly once between them.
fn dithered_out(fade: f32, pixel: vec2<f32>) -> bool {
    let noise = pixel_noise(pixel);
    // The comparison is in brackets so WGSL doesn't read `noise < ... >` as a
    // template list.
    return select(noise >= fade, (noise < fade - 1.0), fade > 1.0);
}

// The depth and normal prepass, for ambient occlusion: solid items' depth
// and view-space normals. Cut-out pixels are left out, as in `fs_main`.
@fragment
fn fs_prepass(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return prepass_pixel(in, front, false);
}

// `fs_prepass` for the standard material's items, whose cut-outs the scene
// pass lights over the prepass's depth (their pixels are marked as such).
@fragment
fn fs_prepass_standard(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return prepass_pixel(in, front, true);
}

fn prepass_pixel(in: VertexOut, front: bool, standard: bool) -> vec4<f32> {
    let facing = pixel_facing(in, front);
    let shaded = pixel_surface_with(in, facing, false);
    let strand = textureSample(metalness_texture, material_sampler, in.uv).g;
    let blur = cut_out_blur(in.uv);
    let cut = cut_threshold(in, in.surface.z, strand, blur);
    if shaded.opacity < cut || dithered_out(in.fade, in.clip_position.xy)
        || sectioned_out(in.world_position) {
        discard;
    }
    // As the weather leaves it: wet, it's smoother, and rain rings it.
    weather_lows = in.foliage.zw;
    let weather = weathered_prepass(in.world_position, normalize(in.normal) * facing,
        shaded.roughness);
    var normal = prepass_normal(weather.normal);
    // A plain solid pixel keeps its roughness, 1 plus it, for ray traced
    // reflections (ray_reflections.wgsl); anything reading the flags below
    // sees it as solid (1 or more).
    normal.w = 1.0 + clamp(weather.roughness, 0.0, 0.999);
    // A character's pixels are marked for projected decals (decal.wgsl).
    if item_role(in.role) == ROLE_CHARACTER {
        normal.w = select(0.5, PREPASS_CHARACTER_CUT_OUT, standard && in.surface.z > 0.0);
    } else if in.surface.z > 0.0 {
        // A cut-out's pixel, for ray traced shadows and AO
        // (ray_shadows.wgsl's `cut_out_near`); decals treat it as solid.
        normal.w = select(PREPASS_CUT_OUT, PREPASS_STANDARD_CUT_OUT, standard);
    } else if maps.shading.x == SHADING_STANDARD && maps.shading.y > 0.0 {
        // A leaf (or a thin drape) letting light through, though not cut
        // out: ambient occlusion searches round it as round a cut-out.
        normal.w = PREPASS_LEAF;
    }
    return normal;
}

// Motion vectors for items that moved since last frame (renderer/temporal.rs):
// how far each pixel of a moved item went across the screen, drawn over
// the camera's motion where the prepass shows the item.

// Must match the start of `TemporalUniform` in renderer/temporal.rs: this
// frame's and last frame's views, without TAA's jitter.
// `Temporal` in temporal.wgsl (`TemporalUniform` in renderer/temporal.rs).
struct MotionView {
    view_proj: mat4x4<f32>,
    previous_view_proj: mat4x4<f32>,
    // Last frame's time and wind (as `Frame::clock`), for swayed plants.
    previous_clock: vec4<f32>,
    inv_view_proj: mat4x4<f32>,
    settings: vec4<f32>,
    size: vec4<f32>,
    blur: vec4<f32>,
    noise: vec4<f32>,
    output: vec4<f32>,
    jitter: vec4<f32>,
    // The view and the clock the frame before last.
    before_view_proj: mat4x4<f32>,
    before_clock: vec4<f32>,
}

@group(3) @binding(0) var<uniform> motion_view: MotionView;
// Last frame's posed corners and the frame before's (renderer/posing.rs
// copies them aside).
@group(3) @binding(1) var<storage, read> previous_corners: array<u32>;
@group(3) @binding(2) var<storage, read> older_corners: array<u32>;

// A moved item: where it is now and where it was. Must match
// `MotionInstance` in renderer/temporal.rs.
// Added to a moving item's fade when it's a deciduous leaf the Season can
// drop. Must match `MOTION_SHEDS` in renderer/temporal.rs.
const MOTION_SHEDS: f32 = 2.0;

struct MotionIn {
    @location(2) model_0: vec4<f32>,
    @location(3) model_1: vec4<f32>,
    @location(4) model_2: vec4<f32>,
    @location(5) model_3: vec4<f32>,
    @location(6) previous_0: vec4<f32>,
    @location(7) previous_1: vec4<f32>,
    @location(8) previous_2: vec4<f32>,
    @location(9) previous_3: vec4<f32>,
    // x, y: as an item's `skin`, with last frame's corners (`previous_corner`);
    // z: 2 more than its first corner in the frame before last's, or 0.
    @location(10) skin: vec4<u32>,
    @location(11) sway: vec4<f32>,
    @location(12) fade: f32,
    // How the item was turned and moved the frame before last from where it
    // was last frame: a quaternion, and a shift (`older_corner`).
    @location(14) older_turn: vec4<f32>,
    @location(15) older_shift: vec4<f32>,
}

struct MotionOut {
    @builtin(position) @invariant clip_position: vec4<f32>,
    @location(0) now: vec4<f32>,
    @location(1) before: vec4<f32>,
    @location(2) @interpolate(flat) fade: f32,
    @location(3) older: vec4<f32>,
}

// Corner `index` where it was last frame: `skin.y` is 0 for an item that
// isn't posed (at rest), 1 for one posed this frame and not the last (where
// it is now), `FOLIAGE_CORNERS` for one at rest with foliage data, else 2
// more than its first corner in last frame's posed corners.
fn previous_corner(index: u32, skin: vec2<u32>, rest: vec3<f32>) -> vec3<f32> {
    if at_rest(skin) {
        return rest;
    }
    if skin.y == 1u {
        return posed_position(skin.x + index);
    }
    let word = (skin.y - 2u + index) * POSED_WORDS;
    return bitcast<vec3<f32>>(vec3<u32>(previous_corners[word], previous_corners[word + 1u],
        previous_corners[word + 2u]));
}

// Corner `index` where it was the frame before last, in the item's space
// then: `skin` as `MotionIn`'s, `rest` where it is at rest, `now` where it
// is this frame and `was` last frame. A posed item with nothing kept from
// then is taken to have kept its pace (as far again before `was` as `now`
// is past it).
fn older_corner(index: u32, skin: vec4<u32>, rest: vec3<f32>, now: vec3<f32>,
    was: vec3<f32>) -> vec3<f32> {
    if at_rest(skin.xy) {
        return rest;
    }
    if skin.y == 1u {
        return now;
    }
    if skin.z == 0u {
        return 2.0 * was - now;
    }
    let word = (skin.z - 2u + index) * POSED_WORDS;
    return bitcast<vec3<f32>>(vec3<u32>(older_corners[word], older_corners[word + 1u],
        older_corners[word + 2u]));
}

// `point` turned by the quaternion `turn`.
fn turned_by(turn: vec4<f32>, point: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(turn.xyz, point);
    return point + turn.w * t + cross(turn.xyz, t);
}

@vertex
fn vs_motion(@builtin(vertex_index) index: u32, @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>, @location(13) tangent: vec4<f32>, instance: MotionIn)
    -> MotionOut {
    let model = mat4x4<f32>(instance.model_0, instance.model_1, instance.model_2, instance.model_3);
    let previous = mat4x4<f32>(instance.previous_0, instance.previous_1, instance.previous_2,
        instance.previous_3);
    // Placed as `item_vertex` places it, so the depth matches the prepass's
    // (the normal narrows a lock seen edge on, `strand_seen_width`).
    let posed = pose_corner(index, instance.skin.xy, position, normal, tangent.xyz);
    let foliage = corner_foliage(index, instance.skin.xy);
    let world = vec4<f32>(swayed((model * vec4<f32>(posed.position, 1.0)).xyz, instance.sway,
        foliage), 1.0);
    let was = previous_corner(index, instance.skin.xy, position);
    let rest_before = (previous * vec4<f32>(was, 1.0)).xyz;
    // Pushed aside by this frame's touches both times: a plant held aside
    // isn't moving.
    let world_before = vec4<f32>(touched_plant(rest_before, swayed_by(rest_before, instance.sway,
        motion_view.previous_clock, foliage.yz, wind_open(rest_before)), instance.sway,
        foliage.yz), 1.0);
    // And the frame before last, for how its motion changed since then.
    let older = older_corner(index, instance.skin, position, posed.position, was);
    let rest_older = turned_by(instance.older_turn, (previous * vec4<f32>(older, 1.0)).xyz)
        + instance.older_shift.xyz;
    let world_older = vec4<f32>(touched_plant(rest_older, swayed_by(rest_older, instance.sway,
        motion_view.before_clock, foliage.yz, wind_open(rest_older)), instance.sway,
        foliage.yz), 1.0);
    var out: MotionOut;
    // A deciduous leaf's fade comes `MOTION_SHEDS` up (the pass has no
    // material): a fallen one has no motion to give.
    let sheds = instance.fade >= MOTION_SHEDS;
    out.clip_position = select(frame.view_proj * world, FALLEN,
        sheds && fallen_cluster(foliage.w));
    if is_strand_corner(tangent.w) {
        // Lifted and spread as `item_vertex` does it (the motion itself is
        // the strand's middle's).
        out.clip_position = frame.view_proj
            * vec4<f32>(strand_lifted(world.xyz, frame.camera_position.xyz), 1.0);
        let width = strand_seen_width(strand_parts(tangent.w).x * length(instance.model_1.xyz),
            (model * vec4<f32>(posed.normal, 0.0)).xyz, frame.camera_position.xyz - world.xyz);
        let spread = strand_spread(out.clip_position, (model * vec4<f32>(posed.tangent, 0.0)).xyz,
            width, sign(tangent.w), frame.view_proj,
            1.0 / max(frame.ambient_occlusion.zw, vec2<f32>(1e-6)));
        out.clip_position = vec4<f32>(out.clip_position.xy + spread.xy, out.clip_position.zw);
    }
    out.now = motion_view.view_proj * world;
    out.before = motion_view.previous_view_proj * world_before;
    out.older = motion_view.before_view_proj * world_older;
    out.fade = instance.fade - select(0.0, MOTION_SHEDS, sheds);
    return out;
}

// How far the pixel moved since last frame, in texture coordinates (0 to 1
// across the scene, down the screen), and how much more than it moved the
// frame before (its own change of pace, which TAA doesn't take for
// something uncovered: temporal.wgsl `own_change`).
@fragment
fn fs_motion(in: MotionOut) -> @location(0) vec4<f32> {
    if dithered_out(in.fade, in.clip_position.xy) {
        discard;
    }
    let now = in.now.xy / in.now.w;
    let before = in.before.xy / in.before.w;
    let older = in.older.xy / in.older.w;
    let to_uv = vec2<f32>(0.5, -0.5);
    return vec4<f32>((now - before) * to_uv, ((now - before) - (before - older)) * to_uv);
}

// The sky's clouds as the traced clouds' passes left them, a texel for each
// of the frame's pixels (rgb: the light they add, a: the share of the sky
// behind that shows, or below 0 where they weren't traced), read only by
// the sky pass (renderer/cloud_trace.rs).
@group(2) @binding(0) var traced_clouds: texture_2d<f32>;

// A full-screen triangle at the far plane (depth 0: reversed,
// renderer/types.rs `DEPTH_CLEAR`), for drawing the sky.
struct SkyOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) clip_xy: vec2<f32>,
}

@vertex
fn vs_sky(@builtin(vertex_index) index: u32) -> SkyOut {
    let xy = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    var out: SkyOut;
    out.clip_position = vec4<f32>(xy, 0.0, 1.0);
    out.clip_xy = xy;
    return out;
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let far = frame.inv_view_proj * vec4<f32>(in.clip_xy, 0.0, 1.0);
    let dir = normalize(far.xyz / far.w - frame.camera_position.xyz);
    // How far the direction turns from one pixel to the next: about the
    // angle each pixel covers (taken here, where every pixel runs together).
    let spread = length(fwidth(dir));
    var sky = sky_radiance(dir, spread);
    if frame.clouds.color.w != 0.0 {
        // Traced in passes of their own (renderer/cloud_trace.rs), which
        // leave this pixel's clouds in a texture: unless it was left out
        // there (an alpha below 0: a pixel the prepass covered and this
        // pass didn't), and then they're worked out here as without tracing.
        var layer = vec4<f32>(0.0, 0.0, 0.0, -1.0);
        if frame.clouds.quality.w != 0.0 {
            layer = textureLoad(traced_clouds, vec2<i32>(in.clip_position.xy), 0);
        }
        if layer.a < 0.0 {
            layer = cloud_layer(frame.clouds, frame.camera_position.xyz, dir, frame.sun_direction.xyz,
                frame.sun_radiance.rgb, frame.sky_top.rgb, frame.sky_horizon.rgb,
                pixel_noise(in.clip_position.xy));
        }
        sky = sky * layer.a + layer.rgb;
        sky += lightning_sky(frame.camera_position.xyz, dir);
    }
    return vec4<f32>(fogged_along(frame.fog, frame.camera_position.xyz, dir, FOG_SKY_DISTANCE, sky), 1.0);
}

// The surface at `world_position` (its own normal `geometric`, its
// shading normal `n`) aged as the material's Weathering says (aging.wgsl). `cavity` is how low
// its maps say it lies (0 to 1; below 0 not known), `foot` the bottom of
// its item and `piece` its middle (so each board of a fence peels its own
// share).
fn aged(
    world_position: vec3<f32>,
    geometric: vec3<f32>,
    n: vec3<f32>,
    base_color: vec3<f32>,
    metalness: f32,
    roughness: f32,
    cavity: f32,
    foot: f32,
    piece: vec3<f32>,
) -> Aged {
    return aged_by(
        maps.aging,
        maps.aging_place,
        world_position,
        geometric,
        n,
        base_color,
        metalness,
        roughness,
        cavity,
        foot,
        maps.levels.w,
        piece,
    );
}

