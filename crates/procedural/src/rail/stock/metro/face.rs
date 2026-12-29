//! A metro cab's front: a black mask standing out from the shell's end
//! and filling nearly all of it, its outer edges angled back round the
//! corners onto a thin aluminium rim; two tall windscreens close either
//! side of a middle door set deep into the mask (it opens onto the track,
//! for getting out in a tunnel), the destination sign over that door, a
//! big headlight and a smaller lamp low on each side, marker and tail
//! lights high in the corners, grab handles by the door, the ribbed
//! anticlimber across the foot and an aluminium skirt round each lower
//! corner. Its proportions are measured from photographs of a big
//! American metro's newest cars (shape only: no operator's marks).

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::{
    CORNER, GLASS, HALF_WIDTH, LAMPS, MASK_DEPTH, SIGNS, TAIL, UNDER, brushed, face_at,
    face_normal, gloss_black, side_at,
};
use crate::street_kit::{Part, m, shapes};

const FRAMES: Color3 = Color3::new(0.3, 0.31, 0.32);
const LIT: Color3 = Color3::new(1.0, 0.97, 0.88);
const TAIL_LIT: Color3 = Color3::new(1.0, 0.08, 0.04);
const HANDLES: Color3 = Color3::new(0.7, 0.71, 0.72);

/// The mask's foot over the anticlimber, and its top just under the
/// roof's edge; its lower corners give way to the skirts, `SKIRT_IN`
/// out from the middle and up to `SKIRT_TOP`, which reach down with the
/// anticlimber to `FOOT`.
pub(super) const MASK_LOW: f64 = 1.06;
pub(super) const MASK_TOP: f64 = 3.24;
const SKIRT_IN: f64 = 1.1;
const SKIRT_TOP: f64 = 1.27;
const FOOT: f64 = 0.73;
/// How far across the mask's outer edges angle back to the shell.
const CHAMFER: f64 = 0.1;
/// The end door: half its width and its head (its sill is the mask's
/// foot, its floor the anticlimber's top).
pub(super) const DOOR_HALF: f64 = 0.36;
pub(super) const DOOR_HIGH: f64 = 3.0;
/// The windscreens: their inner edge, close to the door, and their
/// bottom and top.
const SCREEN_IN: f64 = 0.6;
const SCREEN_LOW: f64 = 1.9;
const SCREEN_HIGH: f64 = 2.92;

/// The mask's front edge at height `y`, out from the middle; the shell's
/// rim it angles back to.
fn edge(y: f64) -> f64 {
    rim(y) - CHAMFER
}

fn rim(y: f64) -> f64 {
    side_at(y) - CORNER
}

/// A windscreen's outer edge at height `y`, following the side's lean.
fn screen_out(y: f64) -> f64 {
    edge(y) - 0.06
}

/// A point on the face `z` across and `y` up, `proud` metres off it
/// along its normal, in units.
fn on(z: f64, y: f64, proud: f64) -> DVec3 {
    (DVec3::new(face_at(y, z), y, z) + face_normal(y, z) * proud) / 0.35
}

/// A patch of the face, `z` across and `y` up, `proud` metres off it.
fn patch(body: &mut Body, z: (f64, f64), y: (f64, f64), proud: f64) {
    shapes::add(
        body,
        shapes::surface(14, 8, |u, v| {
            on(z.0 + (z.1 - z.0) * v, y.0 + (y.1 - y.0) * u, proud)
        }),
    );
}

/// A rectangle's outline (across, up) with its corners rounded over
/// `r`, anticlockwise seen from the front, five points a corner.
fn rounded_rect(z: (f64, f64), y: (f64, f64), r: f64) -> Vec<DVec2> {
    let r = r.min((z.1 - z.0) / 2.0).min((y.1 - y.0) / 2.0);
    let corners = [
        (DVec2::new(z.1 - r, y.0 + r), -90.0),
        (DVec2::new(z.1 - r, y.1 - r), 0.0),
        (DVec2::new(z.0 + r, y.1 - r), 90.0),
        (DVec2::new(z.0 + r, y.0 + r), 180.0),
    ];
    let mut points = Vec::new();
    for (centre, from) in corners {
        for k in 0..5 {
            let a = (from + 90.0 * k as f64 / 4.0_f64).to_radians();
            points.push(centre + DVec2::new(a.cos(), a.sin()) * r);
        }
    }
    points
}

/// Pushes the face point (across, up) `p` `proud` off it, facing out.
fn push(body: &mut Body, p: DVec2, proud: f64) -> u32 {
    let at = on(p.x, p.y, proud);
    let n = face_normal(p.y, p.x);
    body.positions.push([at.x as f32, at.y as f32, at.z as f32]);
    body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
    body.uvs.push([0.0, 0.0]);
    (body.positions.len() - 1) as u32
}

/// Whether a triangle of `body` faces out (along +X, the face's way).
fn wind(body: &mut Body, t: [u32; 3]) {
    let p = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from));
    if (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).x >= 0.0 {
        body.indices.extend(t);
    } else {
        body.indices.extend([t[0], t[2], t[1]]);
    }
}

/// A flat (on the face) fill of the convex `outline`, `proud` off it.
fn fill(body: &mut Body, outline: &[DVec2], proud: f64) {
    let centre = outline.iter().copied().sum::<DVec2>() / outline.len() as f64;
    let c = push(body, centre, proud);
    let ring: Vec<u32> = outline.iter().map(|&p| push(body, p, proud)).collect();
    for k in 0..ring.len() {
        wind(body, [c, ring[k], ring[(k + 1) % ring.len()]]);
    }
}

/// A band round `outline`, `width` wide outside it, `proud` off the
/// face, its outer edge eased down to the face.
fn band(body: &mut Body, outline: &[DVec2], width: f64, proud: f64) {
    let n = outline.len();
    let centre = outline.iter().copied().sum::<DVec2>() / n as f64;
    let inner: Vec<u32> = outline.iter().map(|&p| push(body, p, proud)).collect();
    let outer: Vec<u32> = outline
        .iter()
        .map(|&p| {
            push(
                body,
                p + (p - centre).normalize_or_zero() * width,
                proud * 0.5,
            )
        })
        .collect();
    for k in 0..n {
        let j = (k + 1) % n;
        wind(body, [inner[k], outer[k], outer[j]]);
        wind(body, [inner[k], outer[j], inner[j]]);
    }
}

/// A patch of the face from `z0(y)` to `z1(y)` across (z0 < z1) and
/// `y` up, `proud` metres off it.
fn region(
    body: &mut Body,
    z0: impl Fn(f64) -> f64,
    z1: impl Fn(f64) -> f64,
    y: (f64, f64),
    proud: f64,
) {
    let rows = ((y.1 - y.0) / 0.12).ceil().max(1.0) as usize;
    shapes::add(
        body,
        shapes::surface(rows, 6, |u, v| {
            let yy = y.0 + (y.1 - y.0) * u;
            let (a, b) = (z0(yy), z1(yy));
            on(a + (b - a) * v, yy, proud)
        }),
    );
}

/// A windscreen's glass outline on side `s`: a rectangle with round
/// corners, its outer edge leaning with the side.
fn screen(s: f64) -> Vec<DVec2> {
    rounded_rect((0.0, 1.0), (SCREEN_LOW, SCREEN_HIGH), 0.14)
        .into_iter()
        .map(|p| {
            // Across runs 0 at the inner edge to 1 at the outer.
            let (a, b) = (SCREEN_IN, screen_out(p.y));
            DVec2::new(s * (a + (b - a) * p.x), p.y)
        })
        .collect()
}

/// A lamp's middle on the face (across, up) and its radius.
type Lamp = (DVec2, f64);

/// Where the lamps are on the face: the big headlights low and inboard,
/// the smaller lamps beside them, a little higher, and the marker lights
/// high up; then each tail light's middle, high in the corners.
fn lamp_spots() -> (Vec<Lamp>, Vec<Lamp>) {
    let mut white = Vec::new();
    let mut red = Vec::new();
    for s in [-1.0, 1.0] {
        white.push((DVec2::new(s * 0.94, 1.28), 0.12));
        white.push((DVec2::new(s * 1.2, 1.39), 0.095));
        white.push((DVec2::new(s * 0.86, 3.03), 0.055));
        red.push((DVec2::new(s * 1.08, 3.0), 0.058));
    }
    (white, red)
}

/// A lamp at face point `at`, `radius` across, standing on the face: a
/// bright reflector cup with a rim, the bulb in its middle (`bulbs`), and
/// a domed glass lens over it (`lenses`), so it has depth seen from the
/// side and glows from inside when lit.
fn lamp(cups: &mut Body, bulbs: &mut Body, lenses: &mut Body, at: DVec2, radius: f64) {
    let base = on(at.x, at.y, MASK_DEPTH + 0.004);
    let r = |k: f64| m(radius * k);
    shapes::add(
        cups,
        shapes::lathe(
            base,
            DVec3::X,
            &[
                (0.0, r(1.12)),
                (m(0.026), r(1.06)),
                (m(0.032), r(0.98)),
                (m(0.03), r(0.9)),
                (m(0.012), r(0.62)),
                (m(0.004), r(0.3)),
                (m(0.003), 0.0),
            ],
            24,
            false,
        ),
    );
    shapes::add(
        bulbs,
        shapes::lathe(
            base + DVec3::X * m(0.004),
            DVec3::X,
            &[
                (0.0, r(0.6)),
                (m(0.01), r(0.52)),
                (m(0.016), r(0.3)),
                (m(0.019), 0.0),
            ],
            16,
            false,
        ),
    );
    shapes::add(
        lenses,
        shapes::lathe(
            base + DVec3::X * m(0.03),
            DVec3::X,
            &[
                (0.0, r(0.95)),
                (m(0.008), r(0.85)),
                (m(0.015), r(0.6)),
                (m(0.019), 0.0),
            ],
            24,
            false,
        ),
    );
}

/// A cab's lamps in the car's own space: its headlights and marker
/// lights glowing white when its end `leads`, its tail lights glowing red
/// when it doesn't; the others dark behind their lenses.
pub(super) fn lamps(leads: bool) -> Vec<Part> {
    let mut cups = Body::default();
    let (mut white_bulbs, mut white) = (Body::default(), Body::default());
    let (mut red_bulbs, mut red) = (Body::default(), Body::default());
    let (whites, reds) = lamp_spots();
    for (at, r) in whites {
        lamp(&mut cups, &mut white_bulbs, &mut white, at, r);
    }
    for (at, r) in reds {
        lamp(&mut cups, &mut red_bulbs, &mut red, at, r);
    }
    let bulb = |name, body, lit: bool, on: Color3| {
        if lit {
            Part::new(name, body, Material::Neon, on)
        } else {
            Part::new(
                name,
                body,
                Material::SmoothPlastic,
                Color3::new(0.5, 0.5, 0.48),
            )
        }
    };
    vec![
        Part::new(
            "CarLampCups",
            cups,
            Material::Metal,
            Color3::new(0.86, 0.86, 0.84),
        ),
        bulb("CarHeadlightBulbs", white_bulbs, leads, LIT),
        bulb("CarTailLightBulbs", red_bulbs, !leads, TAIL_LIT),
        Part::new("CarHeadlights", white, Material::Glass, LAMPS),
        Part::new("CarTailLights", red, Material::Glass, TAIL),
    ]
}

/// Where a cab's headlights shine from, metres in its car's space, and
/// which way: ahead from between them, a little down.
pub(super) fn headlight() -> (DVec3, DVec3) {
    (
        DVec3::new(face_at(1.28, 0.0) + MASK_DEPTH + 0.15, 1.28, 0.0),
        // Its beam's middle on the track some 20 m ahead.
        DVec3::new(1.0, -0.06, 0.0).normalize(),
    )
}

/// The cab front's parts.
pub(super) fn front() -> Vec<Part> {
    let (mut face, mut door, mut glass, mut frames, mut rubber, mut sign) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    let (mut handles, mut steel, mut skirts, mut tread) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    let d = MASK_DEPTH;
    // The mask's front: a column each side of the door down to the
    // anticlimber, the outer columns down to the skirts, a header over
    // the door across the whole face.
    for s in [-1.0, 1.0] {
        let (a, b) = (s * DOOR_HALF, s * SKIRT_IN);
        let span = (a.min(b), a.max(b));
        region(&mut face, |_| span.0, |_| span.1, (MASK_LOW, DOOR_HIGH), d);
        let inner = move |_: f64| s * SKIRT_IN;
        let outer = move |y: f64| s * edge(y);
        if s > 0.0 {
            region(&mut face, inner, outer, (SKIRT_TOP, DOOR_HIGH), d);
        } else {
            region(&mut face, outer, inner, (SKIRT_TOP, DOOR_HIGH), d);
        }
        // Its outer edge angled back round the corner onto the rim.
        shapes::add(
            &mut face,
            shapes::surface(10, 2, |u, v| {
                let y = SKIRT_TOP + (MASK_TOP - SKIRT_TOP) * u;
                let v = if s > 0.0 { v } else { 1.0 - v };
                let z = edge(y) + (rim(y) + 0.004 - edge(y)) * v;
                on(s * z, y, d * (1.0 - v))
            }),
        );
    }
    region(&mut face, |y| -edge(y), edge, (DOOR_HIGH, MASK_TOP), d);
    // Its top, a ledge back into the shell's rounded edge.
    shapes::add(
        &mut face,
        shapes::surface(2, 12, |u, v| {
            let z = -edge(MASK_TOP) + 2.0 * edge(MASK_TOP) * v;
            on(z, MASK_TOP, d - (d + 0.03) * u)
        }),
    );
    // The door, set back the mask's depth: its sides and head (each
    // facing into the opening), and the door at the back of them.
    for (a, b) in [
        ((DOOR_HALF, DOOR_HIGH), (DOOR_HALF, MASK_LOW)),
        ((-DOOR_HALF, DOOR_HIGH), (DOOR_HALF, DOOR_HIGH)),
        ((-DOOR_HALF, MASK_LOW), (-DOOR_HALF, DOOR_HIGH)),
    ] {
        shapes::add(
            &mut face,
            shapes::surface(1, 6, |u, v| {
                let (z, y) = (a.0 + (b.0 - a.0) * v, a.1 + (b.1 - a.1) * v);
                on(z, y, d * u)
            }),
        );
    }
    patch(
        &mut door,
        (-DOOR_HALF, DOOR_HALF),
        (MASK_LOW, DOOR_HIGH),
        0.004,
    );
    // The door's window, and the windscreens either side of it.
    let window = rounded_rect((-0.24, 0.24), (1.95, 2.86), 0.07);
    fill(&mut glass, &window, 0.01);
    band(&mut rubber, &window, 0.03, 0.014);
    for s in [-1.0, 1.0] {
        let screen = screen(s);
        fill(&mut glass, &screen, d + 0.008);
        band(&mut rubber, &screen, 0.035, d + 0.012);
        // The wiper parked along its foot.
        let (w0, w1) = (
            DVec2::new(s * (SCREEN_IN + 0.08), SCREEN_LOW + 0.06),
            DVec2::new(s * (screen_out(SCREEN_LOW) - 0.12), SCREEN_LOW + 0.1),
        );
        shapes::add(
            &mut rubber,
            shapes::tube(
                &[on(w0.x, w0.y, d + 0.024), on(w1.x, w1.y, d + 0.024)],
                m(0.008),
                6,
            ),
        );
        // A grab handle up the face beside the door.
        let z = s * (DOOR_HALF + 0.07);
        shapes::add(
            &mut handles,
            shapes::tube(
                &[
                    on(z, 1.75, d),
                    on(z, 1.78, d + 0.05),
                    on(z, 2.37, d + 0.05),
                    on(z, 2.4, d),
                ],
                m(0.013),
                8,
            ),
        );
        // A bezel round each lamp.
        for (at, r) in lamp_spots().0.into_iter().chain(lamp_spots().1) {
            if at.x * s > 0.0 {
                let ring = rounded_rect(
                    (at.x - r * 1.35, at.x + r * 1.35),
                    (at.y - r * 1.35, at.y + r * 1.35),
                    r * 1.35,
                );
                band(&mut frames, &ring, 0.012, d + 0.006);
            }
        }
        // The aluminium skirt round the lower corner, wrapping a little
        // way along the side.
        let x = face_at(1.0, s * 1.3);
        let (z0, z1) = (s * SKIRT_IN, s * (HALF_WIDTH + 0.004));
        shapes::add(
            &mut skirts,
            shapes::mbox(
                [x - 0.45, FOOT, z0.min(z1)],
                [x + d, SKIRT_TOP, z0.max(z1)],
                0.05,
                false,
            ),
        );
    }
    // The destination sign over the door.
    let board = rounded_rect((-0.46, 0.46), (3.03, 3.21), 0.03);
    fill(&mut sign, &board, d + 0.006);
    band(&mut frames, &board, 0.022, d + 0.01);
    // The anticlimber across the foot between the skirts: a block with
    // ribs along it, and the door's step plate on its top.
    let x = face_at(1.0, 0.0);
    shapes::add(
        &mut steel,
        shapes::mbox(
            [x - 0.1, FOOT, -SKIRT_IN],
            [x + d, MASK_LOW, SKIRT_IN],
            0.01,
            false,
        ),
    );
    for k in 0..4 {
        let y = FOOT + 0.03 + 0.075 * k as f64;
        shapes::add(
            &mut steel,
            shapes::mbox(
                [x + d - 0.02, y, -SKIRT_IN + 0.02],
                [x + d + 0.03, y + 0.045, SKIRT_IN - 0.02],
                0.012,
                false,
            ),
        );
    }
    shapes::add(
        &mut tread,
        shapes::mbox(
            [x - 0.02, MASK_LOW, -DOOR_HALF],
            [x + d + 0.03, MASK_LOW + 0.012, DOOR_HALF],
            0.004,
            false,
        ),
    );
    vec![
        Part::finished("CarFaces", face, gloss_black()),
        Part::finished("CarFaceDoors", door, gloss_black()),
        Part::new("CarWindscreens", glass, Material::Glass, GLASS),
        Part::new("CarFaceFrames", frames, Material::SmoothPlastic, FRAMES),
        Part::finished("CarFaceRubbers", rubber, super::rubber()),
        Part::new("CarHeadsigns", sign, Material::SmoothPlastic, SIGNS),
        Part::new("CarFaceHandles", handles, Material::Metal, HANDLES),
        Part::new("CarAnticlimbers", steel, Material::Plastic, UNDER),
        Part::finished("CarSkirts", skirts, brushed()),
        Part::new("CarSteps", tread, Material::Metal, HANDLES),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cabs_door_is_set_deep_into_its_mask_and_its_windscreens_have_round_corners() {
        // The door's panel lies the mask's depth behind the face round it.
        let face = on(0.0, 1.8, MASK_DEPTH);
        let door = on(0.0, 1.8, 0.004);
        assert!(face.x - door.x > 0.14 / 0.35, "{door} {face}");
        // The mask reaches nearly to the side, leaving a thin rim.
        assert!(side_at(1.5) - edge(1.5) < 0.2);
        assert!(side_at(3.0) - edge(3.0) < 0.2);
        // A rounded outline stays inside its rectangle and cuts its corners.
        let outline = rounded_rect((0.0, 1.0), (0.0, 0.8), 0.1);
        assert_eq!(outline.len(), 20);
        assert!(
            outline
                .iter()
                .all(|p| p.x >= -1e-9 && p.x <= 1.0 + 1e-9 && p.y >= -1e-9 && p.y <= 0.8 + 1e-9)
        );
        assert!(outline.iter().all(|p| p.distance(DVec2::ZERO) > 0.04));
        // The windscreens are tall and start close beside the door.
        const { assert!(SCREEN_HIGH - SCREEN_LOW > 0.95) };
        const { assert!(SCREEN_IN - DOOR_HALF < 0.3) };
    }
}
