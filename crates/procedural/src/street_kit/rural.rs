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

use std::f64::consts::{FRAC_PI_2, PI, TAU};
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
/// its spangle mottling it.
fn galvanized_tube() -> ModelMaterial {
    ModelMaterial {
        name: "FarmGateGalvanized".to_owned(),
        base_color: [0.74, 0.75, 0.74, 1.0],
        metalness: 0.2,
        roughness: 0.62,
        ..crate::signs::galvanized()
    }
}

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
    let (x0, x1) = (-wide / 2.0 + 0.045, wide / 2.0 - 0.025);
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
    // sleeve on the hinge pin; a latch plate with a slot on the far end.
    let mut hardware = Body::default();
    let mut pins = Body::default();
    let pin_x = -wide / 2.0 + 0.012;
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
        // The pin: a bolt through the post with its end turned up, a nut
        // on the post's back.
        let bolt_y = hinge_y - 0.04;
        shapes::add(
            &mut pins,
            tube(
                &[
                    at(hinge_x - hinge_r - 0.03, bolt_y, 0.0),
                    at(pin_x - 0.012, bolt_y, 0.0),
                    at(pin_x, bolt_y + 0.012, 0.0),
                    at(pin_x, hinge_y + 0.045, 0.0),
                ],
                m(0.0095),
                8,
            ),
        );
        shapes::add(
            &mut pins,
            mbox(
                [hinge_x - hinge_r - 0.02, bolt_y - 0.016, -0.016],
                [hinge_x - hinge_r - 0.005, bolt_y + 0.016, 0.016],
                0.003,
                false,
            ),
        );
    }
    let latch_y = y0 + BAR_GAPS[..3].iter().sum::<f64>();
    shapes::add(
        &mut hardware,
        mbox(
            [x1 - 0.004, latch_y - 0.06, -0.035],
            [x1 + 0.004, latch_y + 0.06, -0.012],
            0.002,
            false,
        ),
    );
    let mut leaf = Part::finished("FarmGate", gate, galvanized_tube());
    leaf.body.pieces.push(box_piece(
        at(x0 - FRAME_RADIUS, y0 - FRAME_RADIUS, -FRAME_RADIUS),
        at(x1 + FRAME_RADIUS, y1 + FRAME_RADIUS, FRAME_RADIUS),
    ));
    parts.push(leaf.colliding());
    parts.push(Part::finished(
        "FarmGateHinges",
        hardware,
        galvanized_tube(),
    ));
    put(
        &mut parts,
        Part::new("FarmGatePins", pins, Material::Metal, CHAIN_STEEL),
    );
    // The chain: from the latch plate, once round the latch post a little
    // above it, back to its hook on the plate.
    let around = latch_r + 0.012;
    let mut path = vec![at(x1, latch_y + 0.03, -0.03)];
    for k in 0..=24 {
        let a = PI + TAU * k as f64 / 24.0;
        path.push(at(
            latch_x + around * a.cos(),
            latch_y + 0.03 + 0.02 * k as f64 / 24.0,
            around * a.sin(),
        ));
    }
    path.push(at(x1, latch_y - 0.02, -0.03));
    path.push(at(x1 - 0.01, latch_y - 0.12, -0.035));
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

/// Rusted steel, `n` pixels square (it repeats seamlessly): brown with
/// orange blooms and dark scale, in sRGB.
fn rust(n: usize) -> Image {
    // Smooth noise over a `cells` grid that wraps round the square.
    let noise = |x: f64, y: f64, cells: i32, seed: u32| {
        let (fx, fy) = (x * cells as f64, y * cells as f64);
        let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
        let (tx, ty) = (fx - ix as f64, fy - iy as f64);
        let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
        let v = |i: i32, j: i32| f64::from(hash(i.rem_euclid(cells), j.rem_euclid(cells), seed));
        let top = v(ix, iy) + (v(ix + 1, iy) - v(ix, iy)) * sx;
        let bottom = v(ix, iy + 1) + (v(ix + 1, iy + 1) - v(ix, iy + 1)) * sx;
        top + (bottom - top) * sy
    };
    let mut rgba = Vec::with_capacity(n * n * 4);
    for py in 0..n {
        for px in 0..n {
            let (x, y) = (px as f64 / n as f64, py as f64 / n as f64);
            let bloom =
                noise(x, y, 4, 31) * 0.55 + noise(x, y, 9, 37) * 0.3 + noise(x, y, 23, 41) * 0.15;
            let scale = noise(x, y, 13, 43) * 0.6 + noise(x, y, 31, 47) * 0.4;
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

/// Steel tyres have worn bare on a guard's rails' tops: a dull, dark
/// grey, not a mirror.
fn worn_steel() -> ModelMaterial {
    ModelMaterial {
        name: "CattleGuardWornSteel".to_owned(),
        base_color: [0.37, 0.36, 0.35, 1.0],
        metalness: 0.35,
        roughness: 0.52,
        ..ModelMaterial::default()
    }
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
            mbox(
                [-half_wide, RAIL_TOP - 0.003, z - RAIL_WIDE / 2.0 + 0.004],
                [half_wide, RAIL_TOP, z + RAIL_WIDE / 2.0 - 0.004],
                0.001,
                false,
            ),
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
