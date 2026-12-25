//! A metro car: the kind that runs under a city and out along its
//! viaducts, made for crowds getting on and off rather than long rides.
//! Shaped after the cars of a big American metro (shape only: our own
//! colours, no operator's marks): 22.6 m long, 3.1 m wide and 3.3 m tall
//! over the rails, its floor level with the platforms 1.04 m up. Its
//! sides are almost upright, under a low, nearly flat roof with an air
//! conditioner at each end; it has three wide doorways a side, each shut
//! by two leaves that part, and big windows between them. A cab car's
//! face stands almost upright, bowed a little, black inside the body's
//! aluminium rim, with a door in its middle between two windscreens.
//!
//! Cars come in pairs, a cab at each pair's outer end, so a train is two,
//! three or four pairs. The car's space is the regional car's (see
//! [`super`]): metres made units, X toward its front, Y up from the rails'
//! tops, Z across.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::{end_rings, running_gear, skin};
use crate::street_kit::{Fixture, Part, m, shapes};

mod inside;

/// A car's body: its length, half its width, its height over the rails.
pub const LENGTH: f64 = 22.6;
pub const HALF_WIDTH: f64 = 1.55;
pub const HEIGHT: f64 = 3.3;
/// Metres between the middles of two cars coupled together.
pub const SPACING: f64 = 23.2;
/// The bogies' middles either side of the car's, their wheelsets either
/// side of theirs, and the wheels' radius (710 mm wheels).
pub const BOGIE_CENTRES: f64 = 7.9;
const WHEELBASE: f64 = 1.07;
const WHEEL: f64 = 0.355;
/// The body's bottom edge, its floor (level with a metro platform), the
/// side windows' openings and where the roof begins, over the rails.
const SOLE: f64 = 0.95;
pub const FLOOR: f64 = 1.04;
const WINDOW_BOTTOM: f64 = 1.9;
const WINDOW_TOP: f64 = 2.72;
const CANT_RAIL: f64 = 3.04;
/// The doorways: their middles along the car, half their width (each
/// 1.28 m wide), and their heads.
pub const DOORWAYS: [f64; 3] = [-7.25, 0.0, 7.25];
pub const DOOR_HALF: f64 = 0.64;
pub const DOOR_TOP: f64 = 2.95;
/// Where the cab's back wall stands, from the car's middle.
const CAB_WALL: f64 = LENGTH / 2.0 - 1.65;
/// Below this the cab's face stands upright; above it, it leans back
/// `RAKE` degrees. Its sides are rounded over `CORNER`, its top over
/// `DOME`.
const NOSE: f64 = 1.25;
const RAKE: f64 = 4.0;
const CORNER: f64 = 0.17;
const DOME: f64 = 0.3;
/// How far the cab's face bows out at its middle, over its sides.
const BULGE: f64 = 0.1;

/// Our own colours: bare brushed aluminium with one teal line under the
/// windows, the cab's face black inside an aluminium rim.
const BODY: Color3 = Color3::new(0.71, 0.72, 0.73);
const ROOF: Color3 = Color3::new(0.42, 0.43, 0.44);
const LINE: Color3 = Color3::new(0.0, 0.5, 0.52);
const MASK: Color3 = Color3::new(0.03, 0.035, 0.04);
const GLASS: Color3 = Color3::new(0.3, 0.36, 0.38);
const RUBBER: Color3 = Color3::new(0.06, 0.06, 0.06);
const DOORS: Color3 = Color3::new(0.76, 0.77, 0.78);
const UNDER: Color3 = Color3::new(0.13, 0.13, 0.14);
const EQUIPMENT: Color3 = Color3::new(0.22, 0.22, 0.23);
const COOLERS: Color3 = Color3::new(0.55, 0.56, 0.57);
const LAMPS: Color3 = Color3::new(0.92, 0.92, 0.88);
const TAIL: Color3 = Color3::new(0.55, 0.04, 0.03);
const SIGNS: Color3 = Color3::new(0.1, 0.085, 0.05);

/// The side's distance out from the middle at height `y`, metres: upright
/// to the windows' sills, then leaning in a little to the cant rail.
fn side_at(y: f64) -> f64 {
    if y <= WINDOW_BOTTOM {
        HALF_WIDTH
    } else {
        HALF_WIDTH - 0.03 * (y - WINDOW_BOTTOM) / (CANT_RAIL - WINDOW_BOTTOM)
    }
}

/// The body's section, metres (across, up), anticlockwise seen from the
/// front: a rounded foot, near-upright sides, a rounded shoulder and a
/// low roof.
fn section() -> Vec<DVec2> {
    let mut right = vec![
        DVec2::new(1.42, SOLE),
        DVec2::new(1.52, SOLE + 0.035),
        DVec2::new(1.548, FLOOR),
        DVec2::new(HALF_WIDTH, FLOOR + 0.08),
    ];
    for y in [WINDOW_BOTTOM, WINDOW_TOP, DOOR_TOP, CANT_RAIL] {
        right.push(DVec2::new(side_at(y), y));
    }
    // The shoulder, a quarter round turning onto the roof.
    let (centre, r) = (DVec2::new(side_at(CANT_RAIL) - 0.22, CANT_RAIL), 0.22);
    for degrees in [20.0, 40.0, 60.0, 76.0_f64] {
        let a = degrees.to_radians();
        right.push(centre + DVec2::new(a.cos(), a.sin()) * r);
    }
    // The roof, crowned a little over the middle.
    let edge = *right.last().unwrap();
    for x in [1.0, 0.6, 0.25] {
        let t = x / edge.x;
        right.push(DVec2::new(x, HEIGHT - (HEIGHT - edge.y) * t * t));
    }
    let mut all = vec![DVec2::new(0.0, SOLE)];
    all.extend(right.iter().copied());
    all.push(DVec2::new(0.0, HEIGHT));
    all.extend(right.iter().rev().map(|p| DVec2::new(-p.x, p.y)));
    all
}

/// Where the cab's face is at height `y` and `z` across, metres from
/// the car's middle: bowed out `BULGE` in the middle, leaning back above
/// the nose.
fn face_at(y: f64, z: f64) -> f64 {
    let t = (z / HALF_WIDTH).clamp(-1.0, 1.0);
    LENGTH / 2.0 - BULGE * t * t - RAKE.to_radians().tan() * (y - NOSE).max(0.0)
}

/// The cab face's outward normal at height `y` and `z` across.
fn face_normal(y: f64, z: f64) -> DVec3 {
    let lean = if y > NOSE {
        RAKE.to_radians().tan()
    } else {
        0.0
    };
    DVec3::new(1.0, lean, 2.0 * BULGE * z / (HALF_WIDTH * HALF_WIDTH)).normalize()
}

/// How far an end's edge at section point `p` is rounded over: the cab's
/// sides well, its roof more, down over the face; the coupled end only
/// eased.
fn rounding(cab: bool, p: DVec2) -> f64 {
    if !cab {
        return 0.08;
    }
    let t = ((p.y - (CANT_RAIL - 0.3)) / (HEIGHT - CANT_RAIL + 0.3)).clamp(0.0, 1.0);
    CORNER + (DOME - CORNER) * t * t * (3.0 - 2.0 * t)
}

/// The side windows' openings, (from, to) along the car: two big ones in
/// each bay between doorways, one in each end bay, and on a cab car a
/// smaller one in the cab's side.
pub fn side_windows(cab: bool) -> Vec<(f64, f64)> {
    let (d, h) = (DOORWAYS[2], DOOR_HALF);
    let mut windows = vec![
        (-LENGTH / 2.0 + 0.45, -d - h - 0.3),
        (-d + h + 0.3, -3.08),
        (-2.88, -h - 0.3),
        (h + 0.3, 2.88),
        (3.08, d - h - 0.3),
    ];
    if cab {
        windows.push((d + h + 0.3, CAB_WALL - 0.25));
        windows.push((CAB_WALL + 0.2, CAB_WALL + 0.95));
    } else {
        windows.push((d + h + 0.3, LENGTH / 2.0 - 0.45));
    }
    windows
}

/// A metro car: its body, what it carries outside, its saloon, the
/// equipment under it and its bogies, with its cab at its front (+X)
/// when `cab`; its doors drawn shut when `shut` (a running train moves
/// its own leaves instead, see [`door_leaf`]).
pub fn metro_car(cab: bool, shut: bool) -> Fixture {
    let section = section();
    let n = section.len();
    let half = LENGTH / 2.0;
    let at = |x: f64, p: DVec2| DVec3::new(m(x), m(p.y), m(p.x));
    let end = |front: f64, cab: bool| {
        let face = |p: DVec2| if cab { face_at(p.y, p.x) } else { half };
        end_rings(&section, half, front, face, |p| rounding(cab, p))
    };
    // One shell from the coupled end's face over the cab's: a ring at
    // each window's and doorway's ends and the skin left open between the
    // two over its opening.
    let mut rings: Vec<Vec<DVec3>> = end(-1.0, false).into_iter().rev().collect();
    let first_opening = rings.len();
    let mut openings: Vec<(f64, f64, (f64, f64))> = side_windows(cab)
        .into_iter()
        .map(|(x0, x1)| (x0, x1, (WINDOW_BOTTOM, WINDOW_TOP)))
        .collect();
    for c in DOORWAYS {
        openings.push((c - DOOR_HALF, c + DOOR_HALF, (FLOOR, DOOR_TOP)));
    }
    openings.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(x0, x1, _) in &openings {
        rings.push(section.iter().map(|&p| at(x0, p)).collect());
        rings.push(section.iter().map(|&p| at(x1, p)).collect());
    }
    let front_rings = end(1.0, cab);
    let last = rings.len() + front_rings.len() - super::CAP_RINGS;
    rings.extend(front_rings);
    let opening = |r: usize, i: usize| {
        let Some(k) = r.checked_sub(first_opening).filter(|k| k.is_multiple_of(2)) else {
            return false;
        };
        let Some(&(_, _, (y0, y1))) = openings.get(k / 2) else {
            return false;
        };
        let (a, b) = (section[i], section[(i + 1) % n]);
        a.x.abs() > 1.45
            && b.x.abs() > 1.45
            && a.y.min(b.y) >= y0 - 1e-9
            && a.y.max(b.y) <= y1 + 1e-9
    };
    let mut shell = Body::default();
    skin(
        &mut shell,
        &rings,
        (SOLE + HEIGHT) / 2.0,
        |r, p| {
            if r < super::CAP_RINGS {
                Some(-DVec3::X)
            } else if r >= last {
                Some(if cab {
                    face_normal(p.y * 0.35, p.z * 0.35)
                } else {
                    DVec3::X
                })
            } else {
                None
            }
        },
        opening,
    );
    let mut parts = vec![Part::new("CarBodies", shell, Material::SmoothPlastic, BODY)];
    parts.extend(roof(&section));
    parts.extend(outside(cab));
    if cab {
        parts.extend(front());
    }
    if shut {
        let mut leaves: Vec<Part> = Vec::new();
        for c in DOORWAYS {
            for side in [-1.0, 1.0] {
                for way in [-1.0, 1.0] {
                    leaves.extend(leaf(c + way * DOOR_HALF / 2.0, side));
                }
            }
        }
        parts.extend(leaves);
    }
    parts.extend(inside::fit(cab));
    parts.extend(under());
    parts.push(collision(cab));
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// One leaf of a metro car's doors, shut, on its +Z side with its middle
/// at X = 0: half a doorway wide, it slides along the car into the wall
/// beside the doorway.
pub fn door_leaf() -> Fixture {
    Fixture {
        parts: leaf(0.0, 1.0),
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// Where the lights that light a metro car's saloon hang, metres in its
/// space.
pub fn saloon_lights(cab: bool) -> Vec<DVec3> {
    inside::lights(cab)
}

/// A flat piece standing `proud` metres off side `s` (+1 is +Z) of the
/// car, `x` along and `y` up it, following its lean, `thick` deep.
fn on_side(body: &mut Body, s: f64, x: (f64, f64), y: (f64, f64), proud: f64, thick: f64) {
    let mut cuts = vec![y.0];
    if y.0 < WINDOW_BOTTOM && y.1 > WINDOW_BOTTOM {
        cuts.push(WINDOW_BOTTOM);
    }
    cuts.push(y.1);
    for w in cuts.windows(2) {
        let (ya, yb) = (w[0], w[1]);
        let (za, zb) = (side_at(ya), side_at(yb));
        let up = DVec3::new(0.0, yb - ya, s * (zb - za)).normalize();
        let out = DVec3::new(0.0, -s * up.z, s * up.y);
        let middle = DVec3::new((x.0 + x.1) / 2.0, (ya + yb) / 2.0, s * (za + zb) / 2.0)
            + out * (proud - thick / 2.0);
        let length = ((yb - ya).powi(2) + (zb - za).powi(2)).sqrt();
        shapes::add(
            body,
            shapes::bevel_box(
                middle / 0.35,
                [DVec3::X, up, out],
                [m((x.1 - x.0) / 2.0), m(length / 2.0), m(thick / 2.0)],
                m(0.003),
                false,
            ),
        );
    }
}

/// A frame `width` wide round the opening `x` by `y` on side `s`.
fn frame(body: &mut Body, s: f64, x: (f64, f64), y: (f64, f64), width: f64, proud: f64) {
    let w = width;
    on_side(body, s, (x.0 - w, x.1 + w), (y.0 - w, y.0), proud, 0.03);
    on_side(body, s, (x.0 - w, x.1 + w), (y.1, y.1 + w), proud, 0.03);
    on_side(body, s, (x.0 - w, x.0), (y.0, y.1), proud, 0.03);
    on_side(body, s, (x.1, x.1 + w), (y.0, y.1), proud, 0.03);
}

/// One door leaf with its middle at `x` on side `s`: an aluminium panel
/// round a tall window, a rubber nosing on its leading edge.
fn leaf(x: f64, s: f64) -> Vec<Part> {
    let (mut panel, mut glass, mut rubber) = (Body::default(), Body::default(), Body::default());
    let half = DOOR_HALF / 2.0;
    let (x0, x1) = (x - half, x + half);
    let (w0, w1, h0, h1) = (x - 0.2, x + 0.2, 1.62, 2.66);
    let proud = 0.008;
    for (a, b) in [
        ((x0, FLOOR), (x1, h0)),
        ((x0, h1), (x1, DOOR_TOP)),
        ((x0, h0), (w0, h1)),
        ((w1, h0), (x1, h1)),
    ] {
        on_side(&mut panel, s, (a.0, b.0), (a.1, b.1), proud, 0.04);
    }
    on_side(&mut glass, s, (w0, w1), (h0, h1), proud - 0.025, 0.01);
    frame(&mut rubber, s, (w0, w1), (h0, h1), 0.025, proud + 0.004);
    for edge in [x0, x1] {
        on_side(
            &mut rubber,
            s,
            (edge - 0.012, edge + 0.012),
            (FLOOR, DOOR_TOP),
            proud + 0.004,
            0.03,
        );
    }
    vec![
        Part::new("CarDoors", panel, Material::SmoothPlastic, DOORS),
        Part::new("CarDoorGlass", glass, Material::Glass, GLASS),
        Part::new("CarDoorRubbers", rubber, Material::Rubber, RUBBER),
    ]
}

/// The side windows' glass in black rubber, the teal line under them,
/// the side destination signs by the middle doors.
fn outside(cab: bool) -> Vec<Part> {
    let (mut glass, mut cab_glass, mut rubber, mut line, mut signs) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    for s in [-1.0, 1.0] {
        for (x0, x1) in side_windows(cab) {
            // The cab's own windows dark, as its unlit cab is.
            let pane = if cab && x0 > CAB_WALL {
                &mut cab_glass
            } else {
                &mut glass
            };
            on_side(pane, s, (x0, x1), (WINDOW_BOTTOM, WINDOW_TOP), -0.03, 0.01);
            frame(
                &mut rubber,
                s,
                (x0, x1),
                (WINDOW_BOTTOM, WINDOW_TOP),
                0.035,
                0.006,
            );
        }
        // The line, broken by each doorway (its leaves carry none).
        let mut from = -LENGTH / 2.0 + 0.1;
        for c in DOORWAYS.iter().copied().chain([f64::INFINITY]) {
            let to = (c - DOOR_HALF - 0.05).min(if cab {
                face_at(1.6, HALF_WIDTH) - CORNER
            } else {
                LENGTH / 2.0 - 0.1
            });
            on_side(&mut line, s, (from, to), (1.6, 1.72), 0.004, 0.02);
            from = c + DOOR_HALF + 0.05;
        }
        // A destination sign beside the middle doorway, over the window.
        on_side(
            &mut signs,
            s,
            (DOOR_HALF + 0.35, DOOR_HALF + 1.35),
            (2.76, 2.93),
            0.006,
            0.03,
        );
    }
    let mut parts = vec![
        Part::new("CarWindows", glass, Material::Glass, GLASS),
        Part::new("CarWindowRubbers", rubber, Material::Rubber, RUBBER),
        Part::new("CarLines", line, Material::SmoothPlastic, LINE),
        Part::new("CarSideSigns", signs, Material::SmoothPlastic, SIGNS),
    ];
    if cab {
        parts.push(Part::new("CarCabWindows", cab_glass, Material::Glass, MASK));
    }
    parts
}

/// A patch of the cab's face, `z` across and `y` up, `proud` metres off
/// it along its normal.
fn on_face(z: (f64, f64), y: (f64, f64), proud: f64) -> Body {
    shapes::surface(6, 8, |u, v| {
        let (y, z) = (y.0 + (y.1 - y.0) * u, z.0 + (z.1 - z.0) * v);
        (DVec3::new(face_at(y, z), y, z) + face_normal(y, z) * proud) / 0.35
    })
}

/// A frame `width` wide round the face's opening `z` by `y`.
fn face_frame(body: &mut Body, z: (f64, f64), y: (f64, f64), width: f64, proud: f64) {
    let w = width;
    for (zz, yy) in [
        ((z.0 - w, z.1 + w), (y.0 - w, y.0)),
        ((z.0 - w, z.1 + w), (y.1, y.1 + w)),
        ((z.0 - w, z.0), (y.0, y.1)),
        ((z.1, z.1 + w), (y.0, y.1)),
    ] {
        shapes::add(body, on_face(zz, yy, proud));
    }
}

/// The cab's front: a black face inside the body's aluminium rim, with
/// two windscreens either side of the middle door (it opens onto the
/// track for getting out in a tunnel), the destination sign over that
/// door, a headlight pair low on each side, marker and tail lights high
/// in the corners, and the anticlimber across its foot.
fn front() -> Vec<Part> {
    let (mut face, mut glass, mut rubber, mut sign) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    let (mut lamps, mut tails, mut steel) = (Body::default(), Body::default(), Body::default());
    let rim = HALF_WIDTH - CORNER - 0.08;
    let (low, high) = (1.22, CANT_RAIL + 0.04);
    shapes::add(&mut face, on_face((-rim, rim), (low, high), 0.006));
    // The windscreens and the door's window, and the door's outline.
    let (w0, w1) = (2.0, 2.86);
    for (z0, z1) in [(-rim + 0.12, -0.52), (-0.3, 0.3), (0.52, rim - 0.12)] {
        shapes::add(&mut glass, on_face((z0, z1), (w0, w1), 0.012));
        face_frame(&mut rubber, (z0, z1), (w0, w1), 0.03, 0.014);
    }
    face_frame(
        &mut rubber,
        (-0.4, 0.4),
        (low + 0.05, high - 0.24),
        0.012,
        0.012,
    );
    // The sign, lit from behind (dark until the lines give it words).
    shapes::add(
        &mut sign,
        on_face((-0.38, 0.38), (high - 0.2, high - 0.04), 0.012),
    );
    face_frame(
        &mut rubber,
        (-0.38, 0.38),
        (high - 0.2, high - 0.04),
        0.02,
        0.014,
    );
    // A headlight pair low on each side, marker and tail lights high.
    let lamp = |body: &mut Body, y: f64, z: f64, r: f64| {
        shapes::add(
            body,
            shapes::lathe(
                DVec3::new(m(face_at(y, z) - 0.01), m(y), m(z)),
                DVec3::X,
                &[
                    (0.0, 0.0),
                    (0.0, m(r)),
                    (m(0.03), m(r * 0.94)),
                    (m(0.04), 0.0),
                ],
                20,
                false,
            ),
        );
    };
    for s in [-1.0, 1.0] {
        lamp(&mut lamps, 1.55, s * (rim - 0.14), 0.085);
        lamp(&mut lamps, 1.55, s * (rim - 0.36), 0.085);
        face_frame(
            &mut rubber,
            (s * (rim - 0.04), s * (rim - 0.46)),
            (1.43, 1.67),
            0.02,
            0.012,
        );
        lamp(&mut tails, high - 0.12, s * (rim - 0.12), 0.055);
        lamp(&mut lamps, high - 0.12, s * (rim - 0.3), 0.045);
    }
    // The anticlimber's ribs across the face's foot.
    for k in 0..3 {
        let y = 1.0 + 0.07 * k as f64;
        let x = face_at(1.0, 0.0);
        shapes::add(
            &mut steel,
            shapes::mbox(
                [x - 0.1, y, -1.05],
                [x + 0.05, y + 0.05, 1.05],
                0.012,
                false,
            ),
        );
    }
    vec![
        Part::new("CarFaces", face, Material::SmoothPlastic, MASK),
        Part::new("CarWindscreens", glass, Material::Glass, GLASS),
        Part::new("CarFaceRubbers", rubber, Material::Rubber, RUBBER),
        Part::new("CarHeadsigns", sign, Material::SmoothPlastic, SIGNS),
        Part::new("CarHeadlights", lamps, Material::SmoothPlastic, LAMPS),
        Part::new("CarTailLights", tails, Material::SmoothPlastic, TAIL),
        Part::new("CarAnticlimbers", steel, Material::Plastic, UNDER),
    ]
}

/// The roof: a grey sheet over the shell's top between the shoulders,
/// with a low air conditioner near each end.
fn roof(section: &[DVec2]) -> [Part; 2] {
    let half = LENGTH / 2.0;
    let arc: Vec<DVec2> = section
        .iter()
        .copied()
        .filter(|p| p.y >= CANT_RAIL + 0.1 && p.x >= 0.0)
        .collect();
    let mut arc: Vec<DVec2> = arc
        .iter()
        .rev()
        .map(|p| DVec2::new(-p.x, p.y))
        .chain(arc.iter().copied().skip(1))
        .collect();
    arc.sort_by(|a, b| a.x.total_cmp(&b.x));
    let last = arc.len() - 1;
    let (x0, x1) = (-half + 0.3, half - 0.6);
    let sheet = shapes::surface(8, last, |u, v| {
        let t = v * last as f64;
        let j = (t.floor() as usize).min(last - 1);
        let p = arc[j].lerp(arc[j + 1], t - j as f64);
        DVec3::new(m(x0 + (x1 - x0) * u), m(p.y + 0.006), m(p.x))
    });
    let mut coolers = Body::default();
    for x in [-half + 3.2, half - 3.6] {
        shapes::add(
            &mut coolers,
            shapes::mbox(
                [x - 1.5, HEIGHT - 0.06, -1.05],
                [x + 1.5, HEIGHT + 0.16, 1.05],
                0.06,
                false,
            ),
        );
    }
    [
        Part::new("CarRoofs", sheet, Material::SmoothPlastic, ROOF),
        Part::new("CarRoofCoolers", coolers, Material::SmoothPlastic, COOLERS),
    ]
}

/// Under the floor: the frame along the body's foot, the traction and
/// auxiliary boxes between the bogies, the couplers, and the bogies.
fn under() -> Vec<Part> {
    use running_gear::add_box;
    let half = LENGTH / 2.0;
    let (mut frame, mut kit) = (Body::default(), Body::default());
    for z in [-1.0, 1.0] {
        add_box(
            &mut frame,
            [-half + 0.4, 0.8, z * 1.3 - 0.06],
            [half - 0.4, SOLE, z * 1.3 + 0.06],
            0.01,
        );
    }
    for sign in [-1.0, 1.0] {
        let tip = sign * (half + 0.3);
        add_box(
            &mut frame,
            [tip.min(sign * (half - 0.6)), 0.74, -0.16],
            [tip.max(sign * (half - 0.6)), 0.94, 0.16],
            0.02,
        );
        add_box(
            &mut frame,
            [tip - 0.1, 0.66, -0.2],
            [tip + 0.1, 1.0, 0.2],
            0.04,
        );
    }
    // Boxes of every size between the bogies, both sides of the middle.
    for (x0, x1, z0, z1) in [
        (-5.9, -3.9, -1.3, -0.2),
        (-3.6, -1.2, -1.3, -0.3),
        (-0.9, 0.9, -1.25, 1.25),
        (1.2, 3.2, 0.2, 1.3),
        (3.5, 5.9, 0.3, 1.3),
        (-5.9, -4.4, 0.3, 1.3),
        (-4.1, -1.5, 0.4, 1.3),
        (1.4, 2.9, -1.3, -0.4),
        (3.3, 5.6, -1.3, -0.2),
    ] {
        add_box(&mut kit, [x0, 0.48, z0], [x1, 0.93, z1], 0.03);
    }
    let mut parts = vec![
        Part::new("CarFrames", frame, Material::Plastic, UNDER),
        Part::new("CarEquipment", kit, Material::Plastic, EQUIPMENT),
    ];
    parts.extend(running_gear::bogies(BOGIE_CENTRES, WHEELBASE, WHEEL));
    parts
}

/// What a car collides as: a floor, side walls open at the doorways, the
/// roof, each end (the cab shut off) and the frame under the floor;
/// drawn not at all.
fn collision(cab: bool) -> Part {
    let half = LENGTH / 2.0;
    let mut body = Body::default();
    let mut solid = |a: [f64; 3], b: [f64; 3]| {
        body.pieces.extend(shapes::mbox(a, b, 0.0, true).pieces);
    };
    let (x0, x1) = (-half + 0.05, half - 0.05);
    let wall = inside::WALL;
    solid([x0, 0.8, -HALF_WIDTH], [x1, FLOOR, HALF_WIDTH]);
    let mut from = x0;
    for c in DOORWAYS.iter().copied().chain([f64::INFINITY]) {
        let to = (c - DOOR_HALF).min(x1);
        for s in [-1.0, 1.0] {
            let (z0, z1) = (s * wall, s * HALF_WIDTH);
            solid([from, FLOOR, z0.min(z1)], [to, CANT_RAIL, z0.max(z1)]);
            if c.is_finite() {
                solid(
                    [to, DOOR_TOP, z0.min(z1)],
                    [c + DOOR_HALF, CANT_RAIL, z0.max(z1)],
                );
            }
        }
        from = c + DOOR_HALF;
    }
    solid(
        [x0, inside::CEILING, -HALF_WIDTH],
        [x1, HEIGHT - 0.05, HALF_WIDTH],
    );
    solid([x0, FLOOR, -wall], [x0 + 0.15, CANT_RAIL, wall]);
    let cab_wall = if cab { CAB_WALL } else { x1 - 0.15 };
    solid([cab_wall, FLOOR, -wall], [x1, CANT_RAIL, wall]);
    Part::new("CarCollision", body, Material::SmoothPlastic, BODY).colliding()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(body: &Body) -> f64 {
        body.indices
            .chunks(3)
            .map(|t| {
                let p = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from));
                p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0
            })
            .sum()
    }

    fn part<'a>(car: &'a Fixture, name: &str) -> &'a Part {
        car.parts
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
    }

    #[test]
    fn a_metro_car_is_its_size_closed_and_faces_out() {
        for cab in [false, true] {
            let car = metro_car(cab, true);
            let shell = &part(&car, "CarBodies").body;
            let v = volume(shell) * 0.35f64.powi(3);
            assert!(
                v > 0.85 * LENGTH * 2.0 * HALF_WIDTH * (HEIGHT - SOLE) * 0.85,
                "{v}"
            );
            let (lo, hi) =
                shell
                    .positions
                    .iter()
                    .fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| {
                        let p = p.map(|v| f64::from(v) * 0.35);
                        (
                            [lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])],
                            [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])],
                        )
                    });
            assert!((hi[0] - lo[0] - LENGTH).abs() < 0.01, "{lo:?} {hi:?}");
            assert!(
                (hi[2] - lo[2] - 2.0 * HALF_WIDTH).abs() < 0.01,
                "{lo:?} {hi:?}"
            );
            assert!(
                (hi[1] - HEIGHT).abs() < 0.01 && (lo[1] - SOLE).abs() < 0.01,
                "{lo:?} {hi:?}"
            );
        }
    }

    #[test]
    fn its_three_doorways_a_side_open_level_with_the_floor_and_its_windows_miss_them() {
        let windows = side_windows(true);
        for c in DOORWAYS {
            for &(x0, x1) in &windows {
                assert!(
                    x1 < c - DOOR_HALF || x0 > c + DOOR_HALF,
                    "{x0}..{x1} over the doorway at {c}"
                );
            }
        }
        const { assert!(DOOR_TOP - FLOOR > 1.88) };
        const { assert!(2.0 * DOOR_HALF > 1.25) };
        // Its wheels on 1435 mm gauge, like any car's.
        let car = metro_car(false, true);
        let wheels = &part(&car, "CarWheels").body;
        let widest = wheels
            .positions
            .iter()
            .map(|p| f64::from(p[2]).abs() * 0.35)
            .filter(|z| *z < 0.9)
            .fold(0.0, f64::max);
        assert!(widest < crate::rail::GAUGE / 2.0 + 0.1, "{widest}");
    }
}
