// Hair shading (`Shading::Hair`, `docs/rendering/hair.md`): compiled with
// shader.wgsl, whose material bindings (`maps`, and the metalness and
// specular maps' slots, which hold a card atlas's data and flow maps) and
// `lit_pixel` it works with, after lighting.wgsl, whose lights, shadows
// and sky it takes.
//
// A Marschner-style model in Karis's approximation ("Physically Based
// Hair Shading in Unreal", SIGGRAPH 2016), chosen over Kajiya-Kay with two
// shifted lobes because its three lobes come from the fibre itself: R, a
// white reflection off the cuticle, shifted toward the root by twice the
// cuticle's tilt; TT, light passing through the fibre, which gives hair
// lit from behind its glow; TRT, light reflected once inside, shifted
// toward the tip by four times the tilt, wider, and tinted by the fibre's
// absorption (d'Eon, Francois, Hill, Letteri and Aubry, "An Energy-
// Conserving Hair Reflectance Model", 2011; Chiang, Bitterli, Tappan and
// Burley, 2016, whose colour mapping it shares with Blender's Principled
// Hair BSDF, the reference renders' model). Light scattered among many
// strands is Karis's soft Kajiya-Kay term. It is lit along the strand,
// not the card's normal: a card is a sheet of strands, not a surface.
//
// The colour is the material's (base colour times the atlas's colour),
// moved along the two-pigment absorption curve (eumelanin and
// pheomelanin, Donner and Jensen's coefficients as pbrt v4 gives them) by
// the material values. Neutral values leave it as made.
//
// `Maps::shading` for hair: x SHADING_HAIR; y which maps are bound (1 the
// atlas's data in the metalness map's place, 2 the flow map in the
// specular map's place) and 4 for a shell (a single-sided hair surface,
// or one its file marks a shell: `hair_shell`); z the cuticle tilt's scale (`shift`); w the
// secondary's strength. `Maps::params` holds the colour values
// (renderer/lighting.rs, `hair_uniform`).

// The cuticle's tilt, in radians: 2°, Blender's Principled Hair default
// and inside Marschner's measured 2° to 5°.
const HAIR_TILT: f32 = 0.0349;
// A fibre's reflectance head-on (index of refraction 1.55).
const HAIR_F0: f32 = 0.0465;
// Chiang and others' mapping from colour to absorption at an azimuthal
// roughness of 0.3: absorption = (ln colour / this)².
const HAIR_COLOUR_SCALE: f32 = 5.888;
// Absorption per unit of each pigment, red, green and blue (Donner and
// Jensen 2006, as pbrt v4 gives them).
const HAIR_EUMELANIN: vec3<f32> = vec3<f32>(0.419, 0.697, 1.37);
const HAIR_PHEOMELANIN: vec3<f32> = vec3<f32>(0.187, 0.4, 1.05);
// Melanin 1 multiplies the absorption by 2 to this (8), -1 divides it.
const HAIR_MELANIN_RANGE: f32 = 3.0;
// Pheomelanin's share of the melanin that `redness` 1 and -1 leave at
// least and at most when the colour has next to none (white hair stays
// white; a trace of melanin turns strawberry, not grey).
const HAIR_TRACE: f32 = 0.02;
// How much lighter tips get at `tip_lightening` 1 (a melanin offset), and
// over which part of the strand (root 0, tip 1) it comes in.
const HAIR_TIP_LIGHTENING: f32 = 1.5;
const HAIR_TIP_START: f32 = 0.4;
// How much light scattered among many strands comes back (Karis's
// "scatter"): a quarter, set against Blender's Chiang model on a ball of
// strands (at 1, 30° off the highlight the ball stayed 35 to 50% as
// bright where Blender's falls to 3 to 10%, and read flat). And how much
// each strand's tilt differs from the next (by the atlas's per-strand
// value), so highlights break up as real ones do.
const HAIR_SCATTER: f32 = 0.25;
const HAIR_SHIFT_SPREAD: f32 = 0.3;
// How much rougher or smoother one drawn strand of a card or cap is than
// the next (by the same value): from 30% smoother to 30% rougher, so a
// flat card's highlight lies along its strands, brighter on some and
// fainter on others, instead of lighting the whole card as one rectangle
// (bob02's crown, once its strands ran root to tip: PC pictures,
// 2026-12-24). A strand drawn on its own varies by its tilt alone.
const HAIR_ROUGH_SPREAD: f32 = 0.3;
// The atlas's data where a material has none: halfway along every strand,
// a middle per-strand value, no streak, no occlusion of its own.
const HAIR_NO_DATA: vec4<f32> = vec4<f32>(0.5, 0.5, 0.0, 1.0);
// The data map's own occlusion (0.55 where the hair touches the head, none
// 25 mm off it) darkens the sky's light only on a loose card, one that
// stands clear of the head (`hair_data_occlusion`). On a shell (the cap and
// the cards lying on the head) it took a short hairstyle, which lies within
// 25 mm of the head all over, 39% of the sky's light, and its shaded side
// went from 29 to 17 of 255 outdoors once the editor brought Overgrown
// Street's library up to date (PC pictures, 2026-12-24; 26 with a third of
// it): what is seen of hair lying on the head is the outside of the hair,
// open to the sky. A strand lies outside too, over the mesh.
// How wide the band of opacities round a hair card's cutoff is that its
// hashed alpha grades under TAA (`hair_cut_threshold`): 0.2 to 0.8 at
// glTF's default cutoff of 0.5.
const HAIR_HASH_BAND: f32 = 0.6;
// How much sky light comes back out of the hair after passing through
// strands inside it (`hair_within`), against the colour's own.
const HAIR_WITHIN: f32 = 0.7;
// A hair shell's terminator (`hair_shell`): its light is gone where the
// surface faces this far away from the light (as n·l), and whole where it
// faces it by this much. Whole only well toward the light: from a little
// past the terminator to n·l 0.1 (until 2026-12-24) the lit crown ended on
// a line, and read as a cap over the dark hair below it (Paul: "a glossy
// cap"); real hair carries its light round past where it faces the sun.
// Wider still, both ways (to n·l 0.5 and past the terminator to -0.15,
// where the band's last tenth still ends within a few pixels of it, as
// `terminator_failures` asks): from -0.05 to 0.3, under a high sun
// the back of the head still showed the terminator as one lit-to-shaded
// line, about 30 px soft and up to 31 levels deep, on every short
// hairstyle (PC pictures, 2026-12-25; the same with shadows off).
const HAIR_SHELL_WRAP: f32 = 0.15;
// How far toward the sun a hair pixel's shadow is looked up
// (`hair_shadow_point`): 14 mm, past a short hairstyle's depth over the
// scalp and its strands' lift, well inside the head's own width.
const HAIR_SHADOW_REACH: f32 = 0.04;
const HAIR_SHELL_FULL: f32 = 0.5;

// How much of the white highlight off the cuticle (`hair_scatter`'s R) the
// hairstyle's mesh under its strands keeps: it stands for hair deep under
// the locks, shaded by the strands over it. Its colour alone was darkened
// (`under_layer`), so it kept one broad glossy sheen over the crown that
// the locks over it couldn't break up (Paul, 2026-12-24: "slightly
// plastic-looking sheen... like a glossy cap"); the locks keep theirs.
const HAIR_UNDER_GLOSS: f32 = 0.45;
// How much of the sun and lamps the mesh under the strands takes, and a
// lock wider than a pixel: the deep hair the mesh stands for is shaded by
// the strands over it, so in sunlight the crown is lit lock by lock with
// darker hair between, not as one lit patch (still one patch with its
// highlight alone dimmed: PC pictures, 2026-12-24). The locks take a
// little more, so the hair is no darker for it.
const HAIR_UNDER_SUN: f32 = 0.8;
const HAIR_LOCK_SUN: f32 = 1.1;
// How wide a lock is drawn where it's seen edge on, against its width
// facing the camera (`strand_seen_width`): a lock lies on the head as a
// flat bundle, so at the outline it's seen from its side. Drawn whole,
// turned to the camera there, it stood half its width out past the
// outline, a pale bump on the crown against the sky. Only strands wider
// than about `LOCK_FLAT_WIDTH` (a lock; a hair is a tenth of a millimetre)
// narrow: units, 1.5 mm.
const LOCK_EDGE_ON: f32 = 0.3;
const LOCK_FLAT_WIDTH: f32 = 0.0043;

// The R lobe's share for this pixel (`HAIR_UNDER_GLOSS` on the mesh under
// the strands), as the surface found it, for `hair_scatter`.
var<private> hair_gloss: f32 = 1.0;
// How much rougher this pixel's strand is (`LOCK_ROUGHER` on a lock), as
// the surface found it, for `hair_surface`.
var<private> hair_rough: f32 = 1.0;
// The share of the sun and lamps this pixel takes (`HAIR_UNDER_SUN`,
// `HAIR_LOCK_SUN`), as the surface found it, for `hair_surface`.
var<private> hair_sun: f32 = 1.0;

// The width a strand `width` wide (units) is drawn at where its normal
// (outward, from the shell under it) is `normal` and the camera is
// `to_eye` away: narrower when it's a lock seen edge on. Every pass that
// draws strands to the camera must place them with this, from the same
// values, so their depths agree.
fn strand_seen_width(width: f32, normal: vec3<f32>, to_eye: vec3<f32>) -> f32 {
    let sizes = length(normal) * length(to_eye);
    if sizes < 1e-8 {
        return width;
    }
    let facing = abs(dot(normal, to_eye)) / sizes;
    let flat_lock = smoothstep(0.5 * LOCK_FLAT_WIDTH, LOCK_FLAT_WIDTH, width);
    let seen = mix(LOCK_EDGE_ON, 1.0, smoothstep(0.0, 0.5, facing));
    return width * mix(1.0, seen, flat_lock);
}

fn hair_has_data() -> bool {
    return (u32(maps.shading.y + 0.5) & 1u) != 0u;
}

fn hair_has_flow() -> bool {
    return (u32(maps.shading.y + 0.5) & 2u) != 0u;
}

// Where a hair pixel looks the sun's shadow up: `HAIR_SHADOW_REACH`
// toward the sun, so the hair's own strands and mesh within that of it
// don't shadow it (the shadow map can't tell a strand 0.5 mm over the mesh
// from the mesh, nor a gap between locks: with locks drawn over the mesh,
// each shadowed the other and short02's shaded back went from 29 to 17 of
// 255 on the PC, 2026-12-24), while the head and anything farther still
// do.
fn hair_shadow_point(world: vec3<f32>) -> vec3<f32> {
    return world + frame.sun_direction.xyz * HAIR_SHADOW_REACH;
}

// The sky's light that comes back out of the hair after passing through
// strands inside it, as a share of the light on it, beside the colour's
// own (which is what one layer of strands gives back): more saturated
// than the colour (each strand passed through takes more of what the
// pigment absorbs), little of it in near-black hair, which keeps what
// enters, and in white hair, whose colour is already near all of it.
// Without it, brown hair in shade under a blue sky took the sky's sheen
// and read blue-black (long01 outdoors, PC pictures 2026-12-24).
fn hair_within(colour: vec3<f32>) -> vec3<f32> {
    let luma = max(dot(colour, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-4);
    return HAIR_WITHIN * colour * min(colour / luma, vec3<f32>(2.0)) * (1.0 - colour);
}

// The share of the sky's light the data map's occlusion `a` leaves a
// pixel: all of it on a shell, its strands' included (why: above
// `HAIR_HASH_BAND`), `a` on a loose card.
fn hair_data_occlusion(a: f32) -> f32 {
    return select(a, 1.0, (u32(maps.shading.y + 0.5) & 4u) != 0u);
}

// How much of a light from `l` reaches a hair pixel whose mesh's own
// normal (as made, not turned toward the camera) is `outward`. A loose
// card is a sheet of strands lit from either side (light from behind comes
// through it): all of it. A shell lies over something solid (a hair cap,
// the cards lying on the scalp, or a test ball): single-sided hair, and
// double-sided hair its file marks one (`axcenity_hair_shell`). Its light
// fades out over the solid's terminator, from where the surface faces the
// light a little to where it faces a little away (light reaching a few
// strands deep). Without the fade, the strands' light past the
// terminator, which no n·l dims, showed the shadow map's self-shadow edge
// there, torn by its filter's per-pixel noise (review fixes 1 and 2). The
// normal as made says which side the solid is on, so a shell card seen
// from underneath (a fringe from below) still takes light from outside.
fn hair_shell(outward: vec3<f32>, l: vec3<f32>) -> f32 {
    if (u32(maps.shading.y + 0.5) & 4u) == 0u {
        return 1.0;
    }
    return smoothstep(-HAIR_SHELL_WRAP, HAIR_SHELL_FULL, dot(outward, l));
}

// The amounts of eumelanin and pheomelanin whose absorption is nearest
// `sigma` (least squares, neither below 0).
fn hair_pigments(sigma: vec3<f32>) -> vec2<f32> {
    let ee = dot(HAIR_EUMELANIN, HAIR_EUMELANIN);
    let pp = dot(HAIR_PHEOMELANIN, HAIR_PHEOMELANIN);
    let ep = dot(HAIR_EUMELANIN, HAIR_PHEOMELANIN);
    let es = dot(HAIR_EUMELANIN, sigma);
    let ps = dot(HAIR_PHEOMELANIN, sigma);
    let det = ee * pp - ep * ep;
    var e = (pp * es - ep * ps) / det;
    var p = (ee * ps - ep * es) / det;
    if p < 0.0 {
        p = 0.0;
        e = es / ee;
    }
    if e < 0.0 {
        e = 0.0;
        p = ps / pp;
    }
    return max(vec2<f32>(e, p), vec2<f32>(0.0));
}

// The hair's colour at a pixel `along` its strand (root 0, tip 1), in a
// streak by `streak` (0 to 1): the material's colour `made` moved along
// the pigment curve by melanin (and the root's, tips' and streaks'
// offsets) and redness, then dyed and tinted. Neutral values give `made`.
fn hair_colour(made: vec3<f32>, along: f32, streak: f32) -> vec3<f32> {
    let values = maps.params;
    var melanin = values[0].x;
    if values[1].w != 0.0 {
        melanin += values[1].w * (1.0 - smoothstep(0.0, max(values[2].x, 0.001), along));
    }
    melanin -= HAIR_TIP_LIGHTENING * values[0].z * smoothstep(HAIR_TIP_START, 1.0, along);
    melanin += values[2].z * values[2].y * streak;
    let redness = values[0].y;
    var colour = made;
    if melanin != 0.0 || redness != 0.0 {
        let c = clamp(made, vec3<f32>(0.002), vec3<f32>(0.998));
        let root = log(c) / -HAIR_COLOUR_SCALE;
        var sigma = root * root;
        if redness != 0.0 {
            // Redness moves pheomelanin's share of the same melanin toward
            // all of it (1) or none (-1), as Blender's "melanin redness"
            // splits it; what the two pigments don't explain is kept.
            let pigments = hair_pigments(sigma);
            let total = pigments.x + pigments.y;
            let rest = sigma - pigments.x * HAIR_EUMELANIN - pigments.y * HAIR_PHEOMELANIN;
            let share = pigments.y / max(total, 1e-6);
            let moved = select(mix(share, 0.0, -redness), mix(share, 1.0, redness),
                redness > 0.0);
            let amount = max(total, HAIR_TRACE * abs(redness));
            sigma = max(rest + amount * ((1.0 - moved) * HAIR_EUMELANIN
                + moved * HAIR_PHEOMELANIN), vec3<f32>(0.0));
        }
        sigma *= exp2(HAIR_MELANIN_RANGE * melanin);
        colour = exp(-sqrt(sigma) * HAIR_COLOUR_SCALE);
    }
    colour = mix(colour, values[1].xyz, values[0].w);
    return colour * values[3].xyz;
}

// Along the strand toward its root, in world space: the flow map's
// direction (or the texture's +V) in the card's tangent space, reversed.
// From the item's own normal and tangent, not turned to face the camera,
// so both sides of a card agree which way the root is.
fn hair_toward_root(in: VertexOut, flow_texel: vec4<f32>) -> vec3<f32> {
    if is_strand_pixel(in) && dot(in.tangent.xyz, in.tangent.xyz) > 1e-12 {
        // A strand's own way, root to tip, reversed.
        return -normalize(in.tangent.xyz);
    }
    let n = normalize(in.normal);
    let along_u = in.tangent.xyz - n * dot(n, in.tangent.xyz);
    if dot(along_u, along_u) < 1e-12 {
        return vec3<f32>(0.0, 1.0, 0.0);
    }
    let u = normalize(along_u);
    // +V, down the texture: the tangent's `w` turns `cross(n, u)` up it
    // (glTF's tangents, `assets::tangents`, and since 2026-12-23 the
    // built-in shapes'), and a flow map, the cards' strips and the default
    // all run root to tip down V. Until 2026-12-24 this took up the texture
    // as +V, so on every imported hairstyle the strands ran tip to root,
    // their highlights on the wrong side, and a flow map's V was mirrored.
    let v = cross(n, u) * select(-1.0, 1.0, in.tangent.w < 0.0);
    var flow = vec2<f32>(0.0, 1.0);
    if hair_has_flow() {
        flow = flow_texel.xy * 2.0 - 1.0;
    }
    let tip = u * flow.x + v * flow.y;
    if dot(tip, tip) < 1e-12 {
        return -v;
    }
    return -normalize(tip);
}

// A unit-area Gaussian of `width` at `x`.
fn hair_gaussian(width: f32, x: f32) -> f32 {
    let w = max(width, 1e-3);
    return exp(-0.5 * x * x / (w * w)) / (2.5066283 * w);
}

fn hair_fresnel(cos_theta: f32) -> f32 {
    return HAIR_F0 + (1.0 - HAIR_F0) * pow(1.0 - clamp(cos_theta, 0.0, 1.0), 5.0);
}

// Light from `l` scattered toward `v` by strands running along `t`
// (toward the root), `visible` of it not shadowed: the three lobes and the
// light among many strands, before the light's colour and strength.
fn hair_scatter(
    t: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    colour: vec3<f32>,
    roughness: f32,
    tilt: f32,
    secondary: f32,
    visible: f32,
) -> vec3<f32> {
    let sin_l = clamp(dot(t, l), -1.0, 1.0);
    let sin_v = clamp(dot(t, v), -1.0, 1.0);
    let cos_d = max(cos(0.5 * abs(asin(sin_v) - asin(sin_l))), 0.05);
    let lp = l - sin_l * t;
    let vp = v - sin_v * t;
    let cos_phi = dot(lp, vp) * inverseSqrt(dot(lp, lp) * dot(vp, vp) + 1e-4);
    let cos_half_phi = sqrt(clamp(0.5 + 0.5 * cos_phi, 0.0, 1.0));
    let b = max(roughness * roughness, 0.002);
    let refracted = 1.19 / cos_d + 0.36 * cos_d;
    var s = vec3<f32>(0.0);

    // R: off the cuticle, white, toward the root.
    let alpha = -2.0 * tilt;
    let sa = sin(alpha);
    let ca = cos(alpha);
    let offset = 2.0 * sa * (ca * cos_half_phi * sqrt(clamp(1.0 - sin_v * sin_v, 0.0, 1.0))
        + sa * sin_v);
    let r = hair_gaussian(b * 1.4142136 * cos_half_phi, sin_l + sin_v - offset)
        * 0.25 * cos_half_phi * hair_fresnel(sqrt(clamp(0.5 + 0.5 * dot(v, l), 0.0, 1.0)));
    s += vec3<f32>(r * hair_gloss);

    // TT: through the fibre, for light from behind.
    let a = 1.0 / refracted;
    let h = cos_half_phi * (1.0 + a * (0.6 - 0.8 * cos_phi));
    let f_tt = hair_fresnel(cos_d * sqrt(clamp(1.0 - h * h, 0.0, 1.0)));
    let through = pow(colour, vec3<f32>(0.5 * sqrt(clamp(1.0 - h * h * a * a, 0.0, 1.0)) / cos_d));
    s += hair_gaussian(0.5 * b, sin_l + sin_v - tilt) * exp(-3.65 * cos_phi - 3.98)
        * (1.0 - f_tt) * (1.0 - f_tt) * through;

    // TRT: once round inside, tinted, wider, toward the tip.
    let f_trt = hair_fresnel(cos_d * 0.5);
    let inside = pow(colour, vec3<f32>(0.8 / cos_d));
    s += secondary * hair_gaussian(2.0 * b, sin_l + sin_v - 4.0 * tilt)
        * exp(17.0 * cos_phi - 16.78) * (1.0 - f_trt) * (1.0 - f_trt) * f_trt * inside;

    // Among many strands: a soft Kajiya-Kay diffuse, wrapped round a
    // normal facing the camera across the strand, more saturated where
    // light comes through more hair (in shadow).
    let across = v - t * sin_v;
    var facing = vec3<f32>(0.0, 0.0, 1.0);
    if dot(across, across) > 1e-8 {
        facing = normalize(across);
    }
    let wrapped = clamp((dot(facing, l) + 1.0) * 0.5, 0.0, 1.0);
    let spread = (1.0 / PI) * wrapped * (1.0 - abs(sin_l)) * HAIR_SCATTER;
    let luma = max(dot(colour, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-4);
    let deeper = pow(max(colour / luma, vec3<f32>(1e-4)), vec3<f32>(1.0 - visible));
    s += sqrt(colour) * spread * deeper;
    return max(s, vec3<f32>(0.0));
}

// The light a hair pixel gives back toward the camera: the sun, the lamps
// listed for its tile and the sky, as `light_surface` gathers them.
// `data_texel` and `flow_texel` are the atlas's maps at the pixel.
fn hair_surface(
    in: VertexOut,
    facing: f32,
    shaded: Surface,
    roughness: f32,
    occlusion: f32,
    solid: bool,
    data_texel: vec4<f32>,
    flow_texel: vec4<f32>,
) -> vec3<f32> {
    // PHONE INSTEAD: return vec3<f32>(0.0);
    var data = select(HAIR_NO_DATA, data_texel, hair_has_data());
    if is_strand_pixel(in) {
        // A strand knows how far along it the pixel is and its own value.
        // On a lock, the value of the strand line the pixel is on.
        data = vec4<f32>(in.slab.x, lock_line.y, data.b, data.a);
    }
    // (Never quite black: the lobes raise it to powers.)
    let colour = max(hair_colour(shaded.base_color, data.r, data.b), vec3<f32>(1e-4));
    let t = hair_toward_root(in, flow_texel);
    let outward = normalize(in.normal);
    let geometric = outward * facing;
    let world_position = in.world_position;
    let pixel = in.clip_position.xy;
    let v = normalize(frame.camera_position.xyz - world_position);
    let tilt = HAIR_TILT * maps.shading.z * (1.0 + HAIR_SHIFT_SPREAD * (2.0 * data.g - 1.0));
    let secondary = maps.shading.w;
    let rough = select(roughness * (1.0 + HAIR_ROUGH_SPREAD * (2.0 * data.g - 1.0)),
        roughness * hair_rough, is_strand_pixel(in));

    let sun_parts = sun_arrival_parts(hair_shadow_point(world_position), geometric, pixel,
        solid);
    let sun = sun_parts.arrival;
    let sun_visible = sun.visible * hair_shell(outward, sun.l);
    var lit = hair_scatter(t, v, sun.l, colour, rough, tilt, secondary, sun_visible)
        * sun.radiance * sun_visible;
    let flash = lightning_arrival(world_position, sun.l, sun_parts.shadow);
    if flash.radiance.b > 0.0 {
        let flash_visible = flash.visible * hair_shell(outward, flash.l);
        lit += hair_scatter(t, v, flash.l, colour, rough, tilt, secondary, flash_visible)
            * flash.radiance * flash_visible
            + lightning_fill(world_position, outward, colour, flash);
    }
    let lamps = tile_lamps(pixel);
    var slot = 0u;
    for (var i = 0u; i < lamps.count; i++) {
        let lamp = lamp_arrival(lamps, i, slot, world_position, geometric, pixel, solid);
        slot += lamp_slots(lamps, i);
        let visible = lamp.visible * hair_shell(outward, lamp.l);
        if visible > 0.0 {
            lit += hair_scatter(t, v, lamp.l, colour, rough, tilt, secondary, visible)
                * lamp.radiance * visible;
        }
    }

    // The sky, round a normal facing the camera across the strand, darker
    // where the atlas says strands are deep in a clump.
    let across = v - t * dot(v, t);
    var around = geometric;
    if dot(across, across) > 1e-8 {
        around = normalize(across);
    }
    let environment = frame.sky_top.w;
    let sheen_roughness = max(roughness, 0.3);
    let reflectance = ambient_specular(vec3<f32>(HAIR_F0), sheen_roughness,
        max(dot(around, v), 1e-4));
    let lit_around = surroundings(world_position, around, reflect(-v, around), sheen_roughness,
        environment);
    let ambient = occlusion * hair_data_occlusion(data.a) * (
        lit_around.ambient * reflectance
        + lit_around.light * (colour + hair_within(colour))
        + traced_reflected(world_position, reflect(-v, around), sheen_roughness, environment,
            pixel, solid, lit_around) * reflectance);
    // A lock's strand lines darken or lighten all its light, its highlight
    // too.
    return (lit * hair_sun + ambient) * select(1.0, lock_line.x, is_strand_pixel(in));
    // PHONE END
}

// The opacity under which a pixel of a cut-out is cut: its cutoff, or for
// a hair card while TAA is on (`frame.noise.y`) a threshold from 0 to 1
// that changes from pixel to pixel and frame to frame (hashed alpha: the
// interleaved gradient noise that `shading_noise` moves each frame, offset
// by the atlas's per-strand value so crossing cards don't cut alike), so
// TAA averages a card's soft edges and thin strands into their coverage.
fn hair_cut_threshold(in: VertexOut, cutoff: f32, strand: f32) -> f32 {
    if is_strand_pixel(in) {
        // A strand's pixel is kept by the share it covers (its opacity):
        // hashed over the whole of 0 to 1 under TAA, so the kept share
        // averages to it; without TAA drawn whole (MSAA's alpha to
        // coverage grades it instead, `fs_depth_coverage`).
        if frame.noise.y == 0.0 {
            return 1e-4;
        }
        let layer = floor(in.slab.z * 16.0) * 0.618034;
        return clamp(fract(pixel_noise(in.clip_position.xy) + 0.618034 * frame.noise.x + layer),
            0.002, 0.998);
    }
    if maps.shading.x != SHADING_HAIR || frame.noise.y == 0.0 || cutoff <= 0.0 {
        return cutoff;
    }
    // Each pixel's thresholds step by the golden ratio from frame to frame,
    // so a few frames already cover 0 to 1 evenly and TAA's blend settles
    // with little left to flicker; neighbours start apart (interleaved
    // gradient noise), so a frame's pattern is fine-grained.
    let layer = floor(strand * 16.0) * 0.618034;
    let noise = fract(pixel_noise(in.clip_position.xy) + 0.618034 * frame.noise.x + layer);
    // Over the band round the cutoff only: below it a strand's fringe is
    // cut, above it drawn, every frame. Hashing every opacity from 0 to 1
    // flickered more (5.73 against 4.98 of 255 on the test's ramp card:
    // TAA blends a tenth of each frame in, so a pixel drawn one frame and
    // cut the next swings by a tenth of its brightness), and real atlases
    // are whole or clear but at their strands' edges.
    return clamp(cutoff + HAIR_HASH_BAND * (noise - 0.5), 0.002, 0.998);
}

// Hair strands (assets' model/groom.rs, docs/rendering/hair.md,
// "Strands"). A strand is a ribbon of two corners a point, both at the
// strand's middle: a strand corner's tangent `w` is `STRAND_CODE` or more
// across (its sign the ribbon's side, and its width and how far along the
// strand it is packed in, `strand_code` in groom.rs). The vertex shaders
// spread a point's two corners across the strand as the camera sees it
// (`strand_spread`), never narrower than `STRAND_LEAST_PIXELS`: drawn
// that wide, a strand of a tenth of a millimetre a metre off covers a
// share of its pixels, its coverage, which its pixels take as their
// opacity (hashed under TAA, `hair_cut_threshold`; alpha to coverage
// under MSAA). So a strand is never lost between pixels, and many far
// strands add up to the hair's real density.
// Must match `STRAND_CODE` in groom.rs.
const STRAND_CODE: f32 = 2.0;
const STRAND_WIDTH_STEPS: f32 = 1.0e6;
// A whole pixel: any narrower and a strand lying between two pixels'
// middles covers neither (without TAA's jitter, it's never drawn).
const STRAND_LEAST_PIXELS: f32 = 1.0;
// How far out across a lock (from its middle, 0, to its edge, 1) its
// opacity starts to fade (after its colour has started to darken).
const STRAND_SOFT_EDGE: f32 = 0.6;
// How much lighter a lock is in its middle and darker at its edges.
const LOCK_EDGE_SHADE: f32 = 0.2;
// A lock (assets' groom.rs: one a clump of strands) is drawn as this many
// strands side by side at its tip, each ending at its own length, the
// shortest `LOCK_FRAY` of the lock short of its end, and coming to its
// own point: so a lock's tip frays out into hairs, not a flat end.
const LOCK_FRAY_STRANDS: f32 = 5.0;
const LOCK_FRAY: f32 = 0.35;
// How much darker or lighter one strand line drawn along a lock is than
// the next (`lock_fibres`), and how many pixels across the finest are:
// from 2 to 16 lines a lock, as many as are this wide.
const LOCK_FIBRE_SPREAD: f32 = 0.5;
// How much darker a lock's line is at its edges than along its middle
// (as much lighter there as darker at the edges, on average the same):
// the dark gaps between the strands of a lock.
const LOCK_FIBRE_GAP: f32 = 0.5;
const LOCK_FIBRE_PIXELS: f32 = 1.5;
// A lock fades out over the end of its length, from this share of the way
// along (x) to its tip, where this much of it is gone (y): a lock seen from
// behind ended in a lit dab of a few pixels where it stopped over the
// darker hair under it, which read as specks over a sunlit crown (PC
// pictures, 2026-12-24: 168 against 108 without the locks' own light).
// How much rougher a lock is than a strand: its highlight wider and less
// bright, as a bundle of strands lying a little apart is. Where a lit
// lock's strands turned just so toward the sun (the crown's upper right,
// where they fan out from the whorl), its highlight peaked as a small
// bright dot (Paul, 2026-12-24: "a few small, bright dotted highlights...
// almost like faint stippling"). A wider lobe carries the same light.
const LOCK_ROUGHER: f32 = 1.3;
const LOCK_TIP_FADE: vec2<f32> = vec2<f32>(0.55, 0.85);
// A strand pixel's `VertexOut::tangent.w` (others' are 1 or -1).
const STRAND_MARK: f32 = 2.0;
// Shadow maps are taken to be this many texels across when a strand is
// spread in one (`vs_shadow_cut_out`): the smallest the renderer makes.
// A bigger map only gets strands a little wider and fainter than they
// need be, which its filter averages the same.
const STRAND_SHADOW_TEXELS: f32 = 2048.0;
// How much darker or lighter one strand is than the next (from 25%
// darker to 25% lighter): a thin lock reads apart from its neighbours.
const STRAND_SHADE_SPREAD: f32 = 0.5;
// How far toward the camera a strand is drawn (units: 2 mm), so one lying
// on the hairstyle's own mesh under it (assets' groom.rs `lifted_out`)
// wins the depth test against it. Moved along the line of sight, a strand
// stays on the same pixels. (7 mm, before the strands were moved out onto
// the mesh, drew a short hairstyle's strands over the ear.)
const STRAND_LIFT: f32 = 0.006;

// A strand's point `world` drawn `STRAND_LIFT` nearer the camera at `eye`,
// along the line between them (so it lands on the same pixel). Every pass
// that draws strands into the depth buffer places them with this, so their
// depths agree; shadows cast from where they are.
fn strand_lifted(world: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    let to_eye = eye - world;
    let distance = length(to_eye);
    if distance < 1e-5 {
        return world;
    }
    return world + to_eye * (min(STRAND_LIFT, 0.5 * distance) / distance);
}

// The side a pixel is seen from (1 the front): always the front for a
// strand, a ribbon turned to the camera whose corners' order says nothing.
fn pixel_facing(in: VertexOut, front: bool) -> f32 {
    return select(select(-1.0, 1.0, front), 1.0, is_strand_pixel(in));
}

// Whether a corner's tangent `w` is a strand's.
fn is_strand_corner(w: f32) -> bool {
    return abs(w) >= 1.5;
}

// Whether a hair pixel is a strand's (`VertexOut::tangent` may be turned
// by the side it's seen from, so only its size counts).
fn is_strand_pixel(in: VertexOut) -> bool {
    return abs(in.tangent.w) >= 1.5;
}

// Where across its ribbon a strand corner is, as `item_vertex` puts it in
// `rise` (snow's, which strands never take): from -3 on one side to -1 on
// the other, always below 0 so no snow is drawn on it.
fn strand_rise(side: f32) -> f32 {
    return -2.0 - side;
}

// How much darker a hairstyle's mesh under its locks is drawn (0 to 1),
// from its corner's tangent `w`: between 1.05 and 1.45 (`groom::under_code`),
// where other corners' is 1 and strands' 2 or more; 0 for any other.
fn under_layer(w: f32) -> f32 {
    let size = abs(w);
    return select(0.0, clamp((size - 1.05) / 0.4, 0.0, 1.0), size > 1.02 && size < 1.5);
}

// The `rise` a corner of that mesh carries its darkness in: from -0.05
// (none) to -0.55 (black), between snow's (0 and over) and strands' (-1 and
// under).
fn under_rise(under: f32) -> f32 {
    return -0.05 - 0.5 * under;
}

// A pixel's colour factor for being on that mesh: 1 off it.
fn under_layer_shade(in: VertexOut) -> f32 {
    let on = in.rise < -0.02 && in.rise > -0.8;
    return select(1.0, 1.0 - clamp((-in.rise - 0.05) / 0.5, 0.0, 1.0), on);
}

// A lock's colour factor: lighter in its middle and darker toward its
// edges (`LOCK_EDGE_SHADE` either way), as much lighter as darker over
// what it shows, so a head of locks is no darker than its mesh was (the
// shaded side went near black with darker edges alone, 2026-12-24). A
// thin strand, which its ribbon doesn't show whole, is left as it is.
fn lock_edge_shade(in: VertexOut) -> f32 {
    let across = abs(-in.rise - 2.0);
    let edge = mix(1.0 + LOCK_EDGE_SHADE, 1.0 - LOCK_EDGE_SHADE, smoothstep(0.0, 1.0, across));
    return select(1.0, edge, in.slab.y > 0.999);
}

// A small hash of a strand's own value and `index`, from 0 to 1.
fn lock_hash(value: f32, index: u32) -> f32 {
    var h = bitcast<u32>(value) ^ (index * 0x9e3779b9u);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return f32(h >> 8u) / 16777216.0;
}

// Where across its ribbon a strand pixel is, from 0 on one side to 1 on
// the other.
fn strand_across(in: VertexOut) -> f32 {
    return clamp((-in.rise - 1.0) * 0.5, 0.0, 1.0);
}

// How much of a lock's tip is there at a pixel (0 or 1): the lock is
// `LOCK_FRAY_STRANDS` strands across, each ending at its own length (as
// far along the lock as `in.slab.x`, 0 the root), narrowing to a point
// over the last 6% of it.
fn lock_frayed(in: VertexOut) -> f32 {
    let at = strand_across(in) * LOCK_FRAY_STRANDS;
    let strand = min(floor(at), LOCK_FRAY_STRANDS - 1.0);
    let end = 1.0 - LOCK_FRAY * lock_hash(in.slab.z, u32(strand) + 17u);
    let left = (end - in.slab.x) / 0.06;
    let off_middle = abs(2.0 * (at - strand) - 1.0);
    return select(0.0, 1.0, off_middle <= left);
}

// A lock's colour factor for the strand lines along it: the lock split
// into as many lines as are `LOCK_FIBRE_PIXELS` wide (2 to 16, by halves,
// blended between the two nearest so a line splits in two as the lock
// nears instead of sliding), each a little darker or lighter than the
// next, lighter along its middle and darker at its edges, with its own
// highlight shift (its value, `y`): so the white highlight, which colour
// alone doesn't touch, breaks up line by line instead of lying over a
// lock as one bright sheet (PC pictures, 2026-12-24). A lock under 3
// pixels wide shows none, which would only sparkle. `x` is the factor for
// all its light (`hair_surface`), 1 off a lock.
fn lock_fibres(in: VertexOut) -> vec2<f32> {
    let across = strand_across(in);
    let pixels = 1.0 / max(fwidth(across), 1e-4);
    let level = log2(pixels / LOCK_FIBRE_PIXELS);
    let steps = clamp(level, 1.0, 4.0);
    let low = floor(steps);
    let split = select(steps - low, 0.0, low >= 4.0);
    let count = exp2(low);
    let lines = mix(fibre_line(in.slab.z, across, count),
        fibre_line(in.slab.z, across, 2.0 * count), split);
    let shown = smoothstep(0.5, 1.0, level);
    let line = mix(vec2<f32>(1.0, in.slab.z), lines, shown);
    return select(vec2<f32>(1.0, in.slab.z), line, in.slab.y > 0.999);
}

// The line `across` (0 to 1) falls on when a lock of strand value `value`
// is split into `count` lines: its light's factor (`x`) and its own value
// (`y`, 0 to 1).
fn fibre_line(value: f32, across: f32, count: f32) -> vec2<f32> {
    let at = across * count;
    let line = min(floor(at), count - 1.0);
    let own = lock_hash(value, u32(count) * 32u + u32(line));
    let middle = 1.0 + LOCK_FIBRE_GAP * (0.5 - abs(at - line - 0.5)) * 2.0 - LOCK_FIBRE_GAP * 0.5;
    return vec2<f32>((1.0 + LOCK_FIBRE_SPREAD * (own - 0.5)) * middle, own);
}

// A lock pixel's line (`lock_fibres`), as the surface found it, for
// `hair_surface`: (1, the strand's own value) off a lock.
var<private> lock_line: vec2<f32> = vec2<f32>(1.0, 0.5);

// A strand pixel's opacity: its colour's alpha times the share of the
// drawn ribbon the strand really covers. A ribbon the strand covers whole
// (a lock, wider than a pixel or two) fades out over its outer third each
// side, so a lock is soft at its edges as a real one is, not a flat band,
// and its tip frays (`lock_frayed`).
fn strand_opacity(in: VertexOut) -> f32 {
    let across = abs(-in.rise - 2.0);
    let edge = (1.0 - smoothstep(STRAND_SOFT_EDGE, 1.0, across)) * lock_frayed(in)
        * (1.0 - LOCK_TIP_FADE.y * smoothstep(LOCK_TIP_FADE.x, 1.0, in.slab.x));
    return in.base_color.a * in.slab.y * select(1.0, edge, in.slab.y > 0.999);
}

// A strand corner's width (a share of its model's height) and how far
// along the strand it is (0 at the root, under 1 at the tip), from its
// tangent `w`.
fn strand_parts(w: f32) -> vec2<f32> {
    let rest = abs(w) - STRAND_CODE;
    let steps = floor(rest * 0.5);
    return vec2<f32>(steps / STRAND_WIDTH_STEPS, rest - 2.0 * steps);
}

// A strand corner at `clip` (as `view_proj` places its point), on `side`
// (-1 or 1) of a strand running `along` (in the world) and `width` wide
// (in the world): how far to move it in clip space (xy), and the share of
// what's drawn the strand covers (z). `pixels` is the target's size.
// Every pass that draws a strand must spread it with this, from the same
// values, so their depths agree (`@invariant`).
fn strand_spread(clip: vec4<f32>, along: vec3<f32>, width: f32, side: f32,
    view_proj: mat4x4<f32>, pixels: vec2<f32>) -> vec3<f32> {
    let along_clip = view_proj * vec4<f32>(along, 0.0);
    // Which way the strand runs on screen, in pixels.
    var on_screen = (along_clip.xy * clip.w - clip.xy * along_clip.w) * pixels;
    if dot(on_screen, on_screen) < 1e-20 {
        on_screen = vec2<f32>(0.0, 1.0);
    }
    let across = normalize(vec2<f32>(-on_screen.y, on_screen.x));
    // Pixels a unit across at this depth: the projection's scale (the
    // length of its second row, whatever way the camera turns) over the
    // depth, half the height being one unit of clip space.
    let scale = length(vec3<f32>(view_proj[0].y, view_proj[1].y, view_proj[2].y));
    let per_unit = scale * 0.5 * pixels.y / max(abs(clip.w), 1e-6);
    let real = width * per_unit;
    let drawn = max(real, STRAND_LEAST_PIXELS);
    // Half the drawn width each side: pixels to clip space is 2 / pixels.
    let offset = across * side * drawn / pixels * clip.w;
    return vec3<f32>(offset, real / drawn);
}

// A strand's own value from 0 to 1, the same at all its corners (they
// share their root's texture coordinates, which `attach` in groom.rs
// nudges apart from strand to strand).
fn strand_value(uv: vec2<f32>) -> f32 {
    var h = (bitcast<u32>(uv.x) * 0x9e3779b9u) ^ (bitcast<u32>(uv.y) * 0x85ebca6bu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return f32(h >> 8u) / 16777216.0;
}
