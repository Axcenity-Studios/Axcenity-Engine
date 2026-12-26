//! Where a country road meets a farm's fence, at real sizes: a tube farm
//! gate hung between two wooden posts (12 ft and 16 ft across), and a
//! cattle guard laid across a road where the fence crosses it. In the
//! kit's own space (Y up, origin at the middle of the foot on the
//! ground): the gate spans X with its face toward -Z; the guard's rails
//! run along X, across a road that runs along Z.
//!
//! A tube gate is one galvanized frame tube bent round four corners with
//! six bars welded across it (closer together near the ground, where a
//! calf or a dog would squeeze through) and upright stays between them.
//! It hangs on two bolt-through hinge pins in its post and is held shut
//! by a chain round the other post.
//!
//! A cattle guard is a grid of flat-topped steel beams over a pit, with
//! gaps between them a hoof can't stand across and a wheel rolls over,
//! framed in channel, its rails' sides rusted and their tops worn bare by
//! tyres, with a painted wing at each end that the fence ties into. The pit is a dark floor under the rails: what a
//! driver sees through the gaps.

use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::{Arc, OnceLock};

use axcenity_assets::{Image, ModelMaterial};
use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::shapes::{self, bar, lathe, mbox, tube};
use super::{Fixture, Part, m, put};
use crate::signs::finish::hash;

/// Treated pine posts, weathered grey-brown.
const POST_WOOD: Color3 = Color3::new(0.56, 0.5, 0.41);
/// A gate chain's bare steel, dulled.
const CHAIN_STEEL: Color3 = Color3::new(0.42, 0.42, 0.41);
/// The yellow a guard's wings are painted, and its pit's dark floor.
const WING_YELLOW: Color3 = Color3::new(0.86, 0.7, 0.16);
const PIT: Color3 = Color3::new(0.045, 0.04, 0.035);
/// The packed gravel ramped up to a guard's ends.
const PACKED_GRAVEL: Color3 = Color3::new(0.5, 0.46, 0.41);

/// A tube gate's frame tube (1 3/4 in) and its bars (1 5/8 in), radii in
/// metres.
const FRAME_RADIUS: f64 = 0.0222;
const BAR_RADIUS: f64 = 0.0206;
/// A tube gate's height (50 in) and how far its bottom is off the ground.
const GATE_TALL: f64 = 1.27;
const GATE_CLEAR: f64 = 0.2;
/// The bend at each of its frame's corners.
const CORNER: f64 = 0.1;
/// The gaps between its six bars, bottom to top (metres, summing to its
/// height): narrow low down, wider up top.
const BAR_GAPS: [f64; 5] = [0.165, 0.2, 0.24, 0.29, 0.375];
/// How far into the ground a post is shown (so bumps never show its foot).
const BURY: f64 = 0.3;

fn fixture(parts: Vec<Part>) -> Fixture {
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// A point given in metres, in units.
fn at(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z) / 0.35
}

/// The eight corners of the box between opposite corners `a` and `b`
/// (units): a convex piece to collide as.
fn box_piece(a: DVec3, b: DVec3) -> Vec<[f32; 3]> {
    let (lo, hi) = (a.min(b), a.max(b));
    let mut corners = Vec::new();
    for x in [lo.x, hi.x] {
        for y in [lo.y, hi.y] {
            for z in [lo.z, hi.z] {
                corners.push([x as f32, y as f32, z as f32]);
            }
        }
    }
    corners
}

/// The box round the tube from `a` to `b` (units), `radius` metres.
fn tube_piece(a: DVec3, b: DVec3, radius: f64) -> Vec<[f32; 3]> {
    let r = DVec3::splat(m(radius));
    box_piece(a.min(b) - r, a.max(b) + r)
}

/// A round wooden post `radius` metres, `tall` metres out of the ground
/// at (`x`, `z`), its top cut level with a chamfer round it.
fn post(x: f64, z: f64, radius: f64, tall: f64) -> Body {
    lathe(
        at(x, -BURY, z),
        DVec3::Y,
        &[
            (0.0, m(radius)),
            (m(BURY + tall - 0.015), m(radius)),
            (m(BURY + tall), m(radius - 0.015)),
            (m(BURY + tall), 0.0),
        ],
        20,
        true,
    )
}

/// Hot-dip galvanized tube as a farm gate weathers to: pale, dull grey,
/// its spangle a faint, even mottle. The spangle picture is four inches
/// a copy, so `uv_scale` brings the parts' coordinates to that: a tube's
/// go once round it (about 0.14 m on the gate's) by every 4 units
/// (1.4 m) along it, a turned or boxed part's by 4 units both ways.
fn galvanized_tube(name: &str, uv_scale: [f32; 2]) -> ModelMaterial {
    ModelMaterial {
        name: name.to_owned(),
        base_color: [0.74, 0.75, 0.74, 1.0],
        metalness: 0.2,
        roughness: 0.62,
        uv_scale,
        base_color_texture: Some(crate::signs::finish::weathered_galvanized()),
        ..crate::signs::galvanized()
    }
}

/// Copies of the spangle once round the gate's tubes, and along 4 units.
const TUBE_SPANGLE: [f32; 2] = [1.4, 14.0];
/// Copies of the spangle over 4 units of a turned or boxed part.
const PART_SPANGLE: [f32; 2] = [14.0, 14.0];

/// The points of a rounded rectangle from (`x0`, `y0`) to (`x1`, `y1`)
/// in the plane z = 0 (metres), corners bent `bend` round, starting and
/// ending at the middle of its bottom side (so the tube's two capped
/// ends meet head on).
fn rounded_frame(x0: f64, y0: f64, x1: f64, y1: f64, bend: f64) -> Vec<DVec3> {
    let mid = (x0 + x1) / 2.0;
    let mut path = vec![at(mid, y0, 0.0)];
    // Each corner's bend middle and the angle its bend starts at, walking
    // round: bottom right, top right, top left, bottom left.
    let corners = [
        (x1 - bend, y0 + bend, -FRAC_PI_2),
        (x1 - bend, y1 - bend, 0.0),
        (x0 + bend, y1 - bend, FRAC_PI_2),
        (x0 + bend, y0 + bend, PI),
    ];
    for (cx, cy, start) in corners {
        for k in 0..=6 {
            let a = start + FRAC_PI_2 * k as f64 / 6.0;
            path.push(at(cx + bend * a.cos(), cy + bend * a.sin(), 0.0));
        }
    }
    path.push(at(mid, y0, 0.0));
    path
}

/// One oval chain link of 4.5 mm wire, 35 mm long inside, its middle at
/// `centre` (units), its length along `along` and its loop in the plane
/// of `along` and `side` (unit vectors).
fn link(centre: DVec3, along: DVec3, side: DVec3) -> Body {
    let (wire, half_long, half_wide) = (0.0045, 0.0175 + 0.0045, 0.009 + 0.0045);
    let straight = half_long - half_wide;
    let mut loop_points = Vec::new();
    for (end, start) in [(1.0, -FRAC_PI_2), (-1.0, FRAC_PI_2)] {
        for k in 0..=5 {
            let a = start + PI * k as f64 / 5.0;
            loop_points.push(
                centre
                    + along * m(end * straight + half_wide * a.cos())
                    + side * m(half_wide * a.sin()),
            );
        }
    }
    loop_points.push(loop_points[0]);
    tube(&loop_points, m(wire), 6)
}

/// A chain of links along `path` (units), each turned a quarter round
/// from the last, as a real chain hangs.
fn chain(path: &[DVec3]) -> Body {
    let mut body = Body::default();
    let pitch = m(0.035);
    let mut walked = 0.0;
    let mut next = pitch / 2.0;
    let mut count = 0;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let long = a.distance(b);
        let along = (b - a).normalize_or_zero();
        if long < 1e-9 {
            continue;
        }
        while next <= walked + long {
            let centre = a + along * (next - walked);
            let flat = if along.y.abs() > 0.9 {
                DVec3::X
            } else {
                DVec3::Y
            };
            let across = along.cross(flat).normalize();
            let side = if count % 2 == 0 {
                across
            } else {
                along.cross(across).normalize()
            };
            shapes::add(&mut body, link(centre, along, side));
            count += 1;
            next += pitch;
        }
        walked += long;
    }
    body
}

/// A tube farm gate `wide` metres across between its posts' faces: the
/// gate itself, its two hinge pins and its chain round the latch post.
fn tube_gate(wide: f64) -> Fixture {
    let mut parts = Vec::new();
    let (hinge_r, latch_r) = (0.1, 0.09);
    let (hinge_x, latch_x) = (-wide / 2.0 - hinge_r, wide / 2.0 + latch_r);
    // The leaf: from just off the hinge post (room for the pins) to a
    // finger's gap short of the latch post.
    let (x0, x1) = (-wide / 2.0 + 0.075, wide / 2.0 - 0.025);
    let (y0, y1) = (GATE_CLEAR, GATE_CLEAR + GATE_TALL);
    let mut gate = tube(&rounded_frame(x0, y0, x1, y1, CORNER), m(FRAME_RADIUS), 12);
    // The four bars between the frame's top and bottom, each into the
    // frame's ends.
    let mut y = y0;
    for gap in &BAR_GAPS[..4] {
        y += gap;
        shapes::add(
            &mut gate,
            tube(&[at(x0, y, 0.0), at(x1, y, 0.0)], m(BAR_RADIUS), 10),
        );
    }
    // Upright stays about every 0.9 m, from the bottom tube to the top.
    let stays = ((x1 - x0) / 0.9).round().max(2.0) as usize - 1;
    for k in 1..=stays {
        let x = x0 + (x1 - x0) * k as f64 / (stays + 1) as f64;
        shapes::add(
            &mut gate,
            tube(&[at(x, y0, 0.0), at(x, y1, 0.0)], m(BAR_RADIUS), 10),
        );
    }
    // Hinges: a collar round the frame's end, a strap to the post and a
    // sleeve on the hinge pin.
    let mut hardware = Body::default();
    let mut pins = Body::default();
    let pin_x = -wide / 2.0 + 0.042;
    for hinge_y in [y0 + CORNER + 0.06, y1 - CORNER - 0.06] {
        shapes::add(
            &mut hardware,
            lathe(
                at(x0, hinge_y - 0.03, 0.0),
                DVec3::Y,
                &[(0.0, m(0.03)), (m(0.06), m(0.03))],
                12,
                false,
            ),
        );
        shapes::add(
            &mut hardware,
            bar(
                at(x0, hinge_y, 0.0),
                at(pin_x, hinge_y, 0.0),
                m(0.04),
                m(0.008),
                DVec3::Z,
                0.0,
            ),
        );
        shapes::add(
            &mut hardware,
            lathe(
                at(pin_x, hinge_y - 0.025, 0.0),
                DVec3::Y,
                &[(0.0, m(0.017)), (m(0.05), m(0.017))],
                10,
                false,
            ),
        );
        // The pin: a 3/4 in bolt through the post with its end turned up,
        // drawn tight on a square washer and a nut on each face.
        let bolt_y = hinge_y - 0.04;
        shapes::add(
            &mut pins,
            tube(
                &[
                    at(hinge_x - hinge_r - 0.035, bolt_y, 0.0),
                    at(pin_x - 0.014, bolt_y, 0.0),
                    at(pin_x, bolt_y + 0.014, 0.0),
                    at(pin_x, hinge_y + 0.045, 0.0),
                ],
                m(0.0095),
                8,
            ),
        );
        for (face, out) in [(-wide / 2.0, 1.0), (hinge_x - hinge_r, -1.0)] {
            shapes::add(
                &mut pins,
                mbox(
                    [face.min(face + out * 0.006), bolt_y - 0.025, -0.025],
                    [face.max(face + out * 0.006), bolt_y + 0.025, 0.025],
                    0.0015,
                    false,
                ),
            );
            shapes::add(
                &mut pins,
                lathe(
                    at(face + out * 0.006, bolt_y, 0.0),
                    DVec3::X * out,
                    &[(0.0, m(0.016)), (m(0.016), m(0.016)), (m(0.019), m(0.012))],
                    6,
                    false,
                ),
            );
        }
    }
    let latch_y = y0 + BAR_GAPS[..3].iter().sum::<f64>();
    let mut leaf = Part::finished(
        "FarmGate",
        gate,
        galvanized_tube("FarmGateGalvanized", TUBE_SPANGLE),
    );
    leaf.body.pieces.push(box_piece(
        at(x0 - FRAME_RADIUS, y0 - FRAME_RADIUS, -FRAME_RADIUS),
        at(x1 + FRAME_RADIUS, y1 + FRAME_RADIUS, FRAME_RADIUS),
    ));
    parts.push(leaf.colliding());
    parts.push(Part::finished(
        "FarmGateHinges",
        hardware,
        galvanized_tube("FarmGateHinges", PART_SPANGLE),
    ));
    put(
        &mut parts,
        Part::new("FarmGatePins", pins, Material::Metal, CHAIN_STEEL),
    );
    // The chain: a closed loop round the gate's end tube and the latch
    // post together, drawn snug (so it holds the gate shut), its loose end
    // hanging from where it's hooked back on itself.
    let chain_y = latch_y + 0.03;
    let (post_round, tube_round) = (latch_r + 0.008, FRAME_RADIUS + 0.008);
    let mut path = Vec::new();
    for k in 0..=12 {
        let a = -FRAC_PI_2 + PI * k as f64 / 12.0;
        path.push(at(
            latch_x + post_round * a.cos(),
            chain_y,
            post_round * a.sin(),
        ));
    }
    for k in 0..=6 {
        let a = FRAC_PI_2 + PI * k as f64 / 6.0;
        path.push(at(x1 + tube_round * a.cos(), chain_y, tube_round * a.sin()));
    }
    path.push(path[0]);
    path.extend([
        at(x1 - 0.01, chain_y - 0.01, -tube_round - 0.004),
        at(x1 - 0.02, chain_y - 0.16, -tube_round - 0.006),
    ]);
    put(
        &mut parts,
        Part::new("FarmGateChain", chain(&path), Material::Metal, CHAIN_STEEL),
    );
    let mut posts = post(hinge_x, 0.0, hinge_r, y1 + 0.25);
    shapes::add(&mut posts, post(latch_x, 0.0, latch_r, y1 + 0.12));
    put(
        &mut parts,
        Part::new("FarmGatePosts", posts, Material::Wood, POST_WOOD).colliding(),
    );
    fixture(parts)
}

/// A 12 ft tube farm gate between its two posts.
pub fn farm_gate() -> Fixture {
    tube_gate(3.658)
}

/// A 16 ft tube farm gate, wide enough for a tractor and its implement.
pub fn wide_farm_gate() -> Fixture {
    tube_gate(4.877)
}

/// Smooth noise from 0 to 1 at (`x`, `y`) (each 0 to 1 across a
/// picture) over a grid of `cells` across and `rows` down, wrapping
/// round both ways.
fn noise(x: f64, y: f64, cells: i32, rows: i32, seed: u32) -> f64 {
    let (fx, fy) = (x * f64::from(cells), y * f64::from(rows));
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let (tx, ty) = (fx - f64::from(ix), fy - f64::from(iy));
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let v = |i: i32, j: i32| f64::from(hash(i.rem_euclid(cells), j.rem_euclid(rows), seed));
    let top = v(ix, iy) + (v(ix + 1, iy) - v(ix, iy)) * sx;
    let bottom = v(ix, iy + 1) + (v(ix + 1, iy + 1) - v(ix, iy + 1)) * sx;
    top + (bottom - top) * sy
}

/// Rusted steel, `n` pixels square (it repeats seamlessly): brown with
/// orange blooms and dark scale, in sRGB.
fn rust(n: usize) -> Image {
    let mut rgba = Vec::with_capacity(n * n * 4);
    for py in 0..n {
        for px in 0..n {
            let (x, y) = (px as f64 / n as f64, py as f64 / n as f64);
            let bloom = noise(x, y, 4, 4, 31) * 0.55
                + noise(x, y, 9, 9, 37) * 0.3
                + noise(x, y, 23, 23, 41) * 0.15;
            let scale = noise(x, y, 13, 13, 43) * 0.6 + noise(x, y, 31, 31, 47) * 0.4;
            let grain = f64::from(hash(px as i32, py as i32, 53));
            // Brown, toward orange where it blooms, near black in scale.
            let orange = ((bloom - 0.5) * 2.0).clamp(0.0, 1.0);
            let dark = ((scale - 0.6) * 2.5).clamp(0.0, 1.0);
            let mut c = [
                0.34 + 0.12 * orange,
                0.21 + 0.06 * orange,
                0.14 + 0.02 * orange,
            ];
            for v in &mut c {
                *v *= (1.0 - 0.35 * dark) * (0.94 + 0.12 * grain);
            }
            rgba.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            rgba.push(255);
        }
    }
    Image::new(n as u32, n as u32, rgba)
}

/// A cattle guard's rusted steel.
fn rusted_steel() -> ModelMaterial {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    ModelMaterial {
        name: "CattleGuardRust".to_owned(),
        base_color: [1.0; 4],
        base_color_texture: Some(MADE.get_or_init(|| Arc::new(rust(256))).clone()),
        metalness: 0.15,
        roughness: 0.82,
        ..ModelMaterial::default()
    }
}

/// A rail's top as tyres wear it, `long` pixels along it (repeating
/// that way) by `across` over its width, in sRGB: dark bare steel with
/// fine scratches along it, rust creeping in from both edges in a
/// ragged line, and rusty pits and blooms here and there.
fn worn_top(long: usize, across: usize) -> Image {
    let mut rgba = Vec::with_capacity(long * across * 4);
    for py in 0..across {
        for px in 0..long {
            let (x, y) = (px as f64 / long as f64, py as f64 / across as f64);
            // Scratches: each pixel row its own shade, drifting along it.
            let row = f64::from(hash(0, py as i32, 61));
            let drift = noise(x, y, 24, across as i32, 67);
            let scratch = ((row - 0.82) * 6.0).clamp(0.0, 1.0) * drift;
            let grain = f64::from(hash(px as i32, py as i32, 71));
            // How far in from the nearer edge, against a ragged line.
            let edge = y.min(1.0 - y);
            let reach = 0.03
                + 0.09 * noise(x, if y < 0.5 { 0.0 } else { 0.5 }, 40, 2, 73)
                + 0.03 * noise(x, y, 160, 8, 79);
            let rusty_edge = 1.0 - ((edge - reach) / 0.04).clamp(0.0, 1.0);
            let bloom = ((noise(x, y, 18, 3, 83) - 0.78) * 5.0).clamp(0.0, 1.0);
            let rust = rusty_edge.max(bloom * 0.8);
            let steel = 0.25 + 0.035 * grain + 0.1 * scratch;
            let rust_shade = 0.85 + 0.3 * noise(x, y, 90, 6, 89);
            let c = [
                steel + (0.34 * rust_shade - steel) * rust,
                steel + (0.2 * rust_shade - steel) * rust,
                steel + 0.01 + (0.13 * rust_shade - steel - 0.01) * rust,
            ];
            rgba.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            rgba.push(255);
        }
    }
    Image::new(long as u32, across as u32, rgba)
}

/// How long one copy of [`worn_top`] is along a rail, in metres.
const TOP_REPEAT: f64 = 1.6;

/// Steel tyres have worn bare on a guard's rails' tops: dark, scratched
/// along, rust at its edges, with a dull shine.
fn worn_steel() -> ModelMaterial {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    ModelMaterial {
        name: "CattleGuardWornSteel".to_owned(),
        base_color: [1.0; 4],
        base_color_texture: Some(MADE.get_or_init(|| Arc::new(worn_top(512, 32))).clone()),
        metalness: 0.3,
        roughness: 0.55,
        ..ModelMaterial::default()
    }
}

/// One rail's worn top: a flat strip `RAIL_TOP` up from -`half_wide` to
/// `half_wide` along X, over the rail at `z`, its picture's length along
/// X from `shift` (metres, so the rails' scratches and rust don't line
/// up) and its width across.
fn rail_top(z: f64, half_wide: f64, shift: f64) -> Body {
    let mut body = Body::default();
    let half = RAIL_WIDE / 2.0 - 0.003;
    for (x, side) in [
        (-half_wide, -1.0),
        (half_wide, -1.0),
        (half_wide, 1.0),
        (-half_wide, 1.0),
    ] {
        let p = at(x, RAIL_TOP, z + side * half);
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([0.0, 1.0, 0.0]);
        body.uvs.push([
            ((x + shift) / TOP_REPEAT) as f32,
            ((side + 1.0) / 2.0) as f32,
        ]);
    }
    body.indices.extend([0, 2, 1, 0, 3, 2]);
    body
}

/// A ramp of packed gravel from the ground up to `tall` metres, across
/// X from `x0` to `x1`, its top edge at `z_top` and its toe at `z_toe`
/// (metres): a wedge with flat faces that collides.
fn ramp(x0: f64, x1: f64, z_top: f64, z_toe: f64, tall: f64) -> Body {
    let mut body = Body::default();
    let corners = [
        at(x0, 0.0, z_toe),
        at(x1, 0.0, z_toe),
        at(x0, -0.05, z_top),
        at(x1, -0.05, z_top),
        at(x0, tall, z_top),
        at(x1, tall, z_top),
    ];
    let mut face = |ids: &[usize]| {
        let p: Vec<DVec3> = ids.iter().map(|&i| corners[i]).collect();
        let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        // Faces out of the wedge (its middle is inside).
        let middle = corners.iter().sum::<DVec3>() / 6.0;
        let flip = n.dot(p[0] - middle) < 0.0;
        if flip {
            n = -n;
        }
        let start = body.positions.len() as u32;
        for q in &p {
            body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
            body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            body.uvs
                .push([(q.x / 4.0) as f32, ((q.z + q.y) / 4.0) as f32]);
        }
        for k in 1..p.len() as u32 - 1 {
            if flip {
                body.indices.extend([start, start + k + 1, start + k]);
            } else {
                body.indices.extend([start, start + k, start + k + 1]);
            }
        }
    };
    face(&[0, 1, 5, 4]);
    face(&[0, 4, 2]);
    face(&[1, 3, 5]);
    body.pieces.push(
        corners
            .iter()
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
    );
    body
}

/// The guard's rails: flat-topped beams 4 in across and 6 in deep, how
/// many and their middles apart (a 5 in gap between them).
const RAIL_WIDE: f64 = 0.102;
const RAIL_DEEP: f64 = 0.152;
const RAILS: usize = 11;
const RAIL_PITCH: f64 = 0.229;
/// How far the rails' tops stand above the ground (the lip a wheel
/// feels).
const RAIL_TOP: f64 = 0.06;
/// How far out a guard's gravel lip reaches from its ends.
const LIP: f64 = 0.45;
/// The frame's channel: how wide its top flange is and how deep it is.
const CHANNEL_WIDE: f64 = 0.076;
const CHANNEL_DEEP: f64 = 0.2;
/// A wing's pipe (2 3/8 in), how far out it reaches past the guard's
/// end and how tall its outer post stands.
const WING_RADIUS: f64 = 0.03;
const WING_OUT: f64 = 1.6;
const WING_TALL: f64 = 1.3;

/// A 16 ft cattle guard, 8 ft along the road: eleven flat-topped beams
/// across it in a channel frame over a dark pit, their tops worn bare
/// and their sides rusted, and a yellow wing standing at each end,
/// square to the road, for the fence to tie into.
pub fn cattle_guard() -> Fixture {
    let half_wide = 4.877 / 2.0;
    let first = -RAIL_PITCH * (RAILS - 1) as f64 / 2.0;
    let mut rails = Body::default();
    let mut tops = Body::default();
    for k in 0..RAILS {
        let z = first + RAIL_PITCH * k as f64;
        shapes::add(
            &mut rails,
            mbox(
                [-half_wide, RAIL_TOP - RAIL_DEEP, z - RAIL_WIDE / 2.0],
                [half_wide, RAIL_TOP - 0.002, z + RAIL_WIDE / 2.0],
                0.003,
                false,
            ),
        );
        shapes::add(
            &mut tops,
            rail_top(z, half_wide, f64::from(hash(k as i32, 0, 97)) * TOP_REPEAT),
        );
    }
    // The frame: channel along each end (across the road) and down each
    // side, its top flush with the rails'.
    let end_z = -first + RAIL_WIDE / 2.0 + CHANNEL_WIDE / 2.0 + 0.03;
    let side_x = half_wide + CHANNEL_WIDE / 2.0;
    let mut frame = Body::default();
    let (low, top) = (RAIL_TOP - CHANNEL_DEEP, RAIL_TOP);
    for z in [-end_z, end_z] {
        shapes::add(
            &mut frame,
            mbox(
                [-side_x - CHANNEL_WIDE / 2.0, low, z - CHANNEL_WIDE / 2.0],
                [side_x + CHANNEL_WIDE / 2.0, top, z + CHANNEL_WIDE / 2.0],
                0.004,
                false,
            ),
        );
    }
    for x in [-side_x, side_x] {
        shapes::add(
            &mut frame,
            mbox(
                [x - CHANNEL_WIDE / 2.0, low, -end_z + CHANNEL_WIDE / 2.0],
                [x + CHANNEL_WIDE / 2.0, top, end_z - CHANNEL_WIDE / 2.0],
                0.004,
                false,
            ),
        );
    }
    let mut steel = rails;
    shapes::add(&mut steel, frame);
    steel.pieces.push(box_piece(
        at(
            -side_x - CHANNEL_WIDE / 2.0,
            low,
            -end_z - CHANNEL_WIDE / 2.0,
        ),
        at(side_x + CHANNEL_WIDE / 2.0, top, end_z + CHANNEL_WIDE / 2.0),
    ));
    let mut parts = vec![Part::finished("CattleGuardRails", steel, rusted_steel()).colliding()];
    parts.push(Part::finished("CattleGuardRailTops", tops, worn_steel()));
    // A lip of packed gravel ramped up to each end's channel, so a wheel
    // climbs onto the rails rather than bumping into them.
    let mut lips = Body::default();
    for side in [-1.0, 1.0] {
        let top = side * (end_z + CHANNEL_WIDE / 2.0);
        shapes::add(
            &mut lips,
            ramp(
                -side_x - CHANNEL_WIDE / 2.0,
                side_x + CHANNEL_WIDE / 2.0,
                top,
                top + side * LIP,
                RAIL_TOP - 0.004,
            ),
        );
    }
    put(
        &mut parts,
        Part::new("CattleGuardLips", lips, Material::Concrete, PACKED_GRAVEL).colliding(),
    );
    // The pit's floor, just over the ground, under the whole grid.
    put(
        &mut parts,
        Part::new(
            "CattleGuardPit",
            mbox(
                [-half_wide, 0.002, -end_z],
                [half_wide, 0.006, end_z],
                0.0,
                false,
            ),
            Material::Concrete,
            PIT,
        ),
    );
    // The wings: an outer post, a bottom rail, a brace sloping from the
    // post's top down to the guard's end, and three rungs between.
    let mut wings = Body::default();
    for side in [-1.0, 1.0] {
        let inner = side * (side_x + CHANNEL_WIDE);
        let outer = side * (side_x + CHANNEL_WIDE + WING_OUT);
        let foot = 0.12;
        let pipes = [
            (at(outer, -BURY, 0.0), at(outer, WING_TALL, 0.0)),
            (at(inner, -BURY, 0.0), at(inner, foot + 0.1, 0.0)),
            (at(inner, foot, 0.0), at(outer, foot, 0.0)),
            (at(inner, foot + 0.1, 0.0), at(outer, WING_TALL - 0.02, 0.0)),
        ];
        for (a, b) in pipes {
            shapes::add(&mut wings, tube(&[a, b], m(WING_RADIUS), 10));
            wings.pieces.push(tube_piece(a, b, WING_RADIUS));
        }
        // Rungs from the brace across to the post, level.
        for rung in [0.45, 0.75, 1.02] {
            let t = (rung - foot - 0.1) / (WING_TALL - 0.02 - foot - 0.1);
            let x = inner + (outer - inner) * t;
            shapes::add(
                &mut wings,
                tube(&[at(x, rung, 0.0), at(outer, rung, 0.0)], m(0.022), 8),
            );
        }
        // A cap on the post.
        shapes::add(
            &mut wings,
            lathe(
                at(outer, WING_TALL, 0.0),
                DVec3::Y,
                &[
                    (0.0, m(WING_RADIUS + 0.004)),
                    (m(0.012), m(WING_RADIUS + 0.004)),
                    (m(0.02), 0.0),
                ],
                10,
                false,
            ),
        );
    }
    put(
        &mut parts,
        Part::new("CattleGuardWings", wings, Material::Plastic, WING_YELLOW).colliding(),
    );
    fixture(parts)
}
