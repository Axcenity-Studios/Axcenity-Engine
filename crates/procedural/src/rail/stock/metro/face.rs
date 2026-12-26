//! A metro cab's front: a black face inside the body's aluminium rim,
//! two windscreens with round corners in grey frames either side of a
//! middle door set back into the face (it opens onto the track, for
//! getting out in a tunnel), the destination sign over that door, a
//! headlight pair set into a housing low on each side, marker and tail
//! lights high in the corners, grab handles by the door and the
//! anticlimber across the face's foot.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::{
    CANT_RAIL, CORNER, GLASS, HALF_WIDTH, LAMPS, MASK, RUBBER, SIGNS, TAIL, UNDER, face_at,
    face_normal,
};
use crate::street_kit::{Part, m, shapes};

const FRAMES: Color3 = Color3::new(0.3, 0.31, 0.32);
const LIT: Color3 = Color3::new(1.0, 0.97, 0.88);
const TAIL_LIT: Color3 = Color3::new(1.0, 0.08, 0.04);
const HANDLES: Color3 = Color3::new(0.7, 0.71, 0.72);

/// The face's black, across (either side of the middle) and up.
const RIM: f64 = HALF_WIDTH - CORNER - 0.08;
const LOW: f64 = 1.22;
const HIGH: f64 = CANT_RAIL + 0.04;
/// The middle door: half its width, its sill and head, how far it's set
/// back into the face.
const DOOR_HALF: f64 = 0.42;
const DOOR_LOW: f64 = LOW + 0.04;
const DOOR_HIGH: f64 = HIGH - 0.24;
const DOOR_BACK: f64 = 0.075;
/// How far the black panel stands out from the shell.
const PANEL: f64 = 0.09;
/// The windscreens' bottom and top.
const SCREEN_LOW: f64 = 2.0;
const SCREEN_HIGH: f64 = 2.86;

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

/// The sides of a rectangular hole `z` by `y` in the face, from `proud`
/// back to `back` off it.
fn reveal(body: &mut Body, z: (f64, f64), y: (f64, f64), proud: f64, back: f64) {
    let edges = [
        ((z.0, y.0), (z.1, y.0)),
        ((z.1, y.0), (z.1, y.1)),
        ((z.1, y.1), (z.0, y.1)),
        ((z.0, y.1), (z.0, y.0)),
    ];
    for (a, b) in edges {
        shapes::add(
            body,
            shapes::surface(1, 4, |u, v| {
                let (zz, yy) = (a.0 + (b.0 - a.0) * v, a.1 + (b.1 - a.1) * v);
                on(zz, yy, proud + (back - proud) * u)
            }),
        );
    }
}

/// Where the lamps are on the face: each headlight's and marker
/// light's middle, (across, up), and each tail light's.
fn lamp_spots() -> (Vec<DVec2>, Vec<DVec2>) {
    let mut white = Vec::new();
    let mut red = Vec::new();
    for s in [-1.0, 1.0] {
        white.push(DVec2::new(s * (RIM - 0.14), 1.55));
        white.push(DVec2::new(s * (RIM - 0.38), 1.55));
        white.push(DVec2::new(s * (RIM - 0.31), HIGH - 0.12));
        red.push(DVec2::new(s * (RIM - 0.12), HIGH - 0.12));
    }
    (white, red)
}

/// A lamp at face point `at`, `radius` across, standing on the face: a
/// bright reflector cup with a rim, the bulb in its middle (`bulbs`), and
/// a domed glass lens over it (`lenses`), so it has depth seen from the
/// side and glows from inside when lit.
fn lamp(cups: &mut Body, bulbs: &mut Body, lenses: &mut Body, at: DVec2, radius: f64) {
    let base = on(at.x, at.y, PANEL + 0.006);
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
    for at in whites {
        let r = if at.y < 2.0 { 0.085 } else { 0.05 };
        lamp(&mut cups, &mut white_bulbs, &mut white, at, r);
    }
    for at in reds {
        lamp(&mut cups, &mut red_bulbs, &mut red, at, 0.055);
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
        DVec3::new(face_at(1.55, 0.0) + 0.15, 1.55, 0.0),
        DVec3::new(1.0, -0.03, 0.0).normalize(),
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
    let (mut handles, mut steel) = (Body::default(), Body::default());
    // The black: a panel standing out from the shell, open where the
    // door is set back into it.
    let proud = PANEL;
    patch(&mut face, (-RIM, -DOOR_HALF), (LOW, HIGH), proud);
    patch(&mut face, (DOOR_HALF, RIM), (LOW, HIGH), proud);
    patch(&mut face, (-DOOR_HALF, DOOR_HALF), (DOOR_HIGH, HIGH), proud);
    patch(&mut face, (-DOOR_HALF, DOOR_HALF), (LOW, DOOR_LOW), proud);
    reveal(&mut face, (-RIM, RIM), (LOW, HIGH), 0.0, proud);
    reveal(
        &mut face,
        (-DOOR_HALF, DOOR_HALF),
        (DOOR_LOW, DOOR_HIGH),
        proud,
        proud - DOOR_BACK,
    );
    let set_back = proud - DOOR_BACK;
    // A grey surround round the door's opening, standing out a little.
    let opening = [
        DVec2::new(DOOR_HALF, DOOR_LOW),
        DVec2::new(DOOR_HALF, DOOR_HIGH),
        DVec2::new(-DOOR_HALF, DOOR_HIGH),
        DVec2::new(-DOOR_HALF, DOOR_LOW),
    ];
    band(&mut frames, &opening, 0.035, proud + 0.012);
    patch(
        &mut door,
        (-DOOR_HALF, DOOR_HALF),
        (DOOR_LOW, DOOR_HIGH),
        set_back,
    );
    // The door's window, and the windscreens either side of it.
    let window = rounded_rect((-0.27, 0.27), (SCREEN_LOW, SCREEN_HIGH - 0.04), 0.07);
    fill(&mut glass, &window, set_back + 0.006);
    band(&mut rubber, &window, 0.03, set_back + 0.01);
    for s in [-1.0, 1.0] {
        let (a, b) = (s * (DOOR_HALF + 0.1), s * (RIM - 0.1));
        let screen = rounded_rect((a.min(b), a.max(b)), (SCREEN_LOW, SCREEN_HIGH), 0.1);
        fill(&mut glass, &screen, proud + 0.008);
        band(&mut frames, &screen, 0.045, proud + 0.016);
        // The wiper parked along its foot.
        let (w0, w1) = (
            DVec2::new(s * (DOOR_HALF + 0.18), SCREEN_LOW + 0.05),
            DVec2::new(s * (RIM - 0.2), SCREEN_LOW + 0.09),
        );
        shapes::add(
            &mut rubber,
            shapes::tube(
                &[on(w0.x, w0.y, proud + 0.024), on(w1.x, w1.y, proud + 0.024)],
                m(0.008),
                6,
            ),
        );
        // A grab handle up the face beside the door.
        let z = s * (DOOR_HALF + 0.05);
        shapes::add(
            &mut handles,
            shapes::tube(
                &[
                    on(z, 1.55, proud),
                    on(z, 1.58, proud + 0.05),
                    on(z, 2.17, proud + 0.05),
                    on(z, 2.2, proud),
                ],
                m(0.013),
                8,
            ),
        );
        // The headlight pair set into a housing low down: a grey bezel,
        // its black back set in, the two lamps' reflectors and lenses.
        let (h0, h1) = (s * (RIM - 0.03), s * (RIM - 0.5));
        let housing = rounded_rect((h0.min(h1), h0.max(h1)), (1.43, 1.67), 0.1);
        fill(&mut rubber, &housing, proud + 0.004);
        band(&mut frames, &housing, 0.03, proud + 0.014);
        // Marker and tail lights high in the corner, in a small bezel.
        let (t0, t1) = (s * (RIM - 0.04), s * (RIM - 0.4));
        let marker = rounded_rect((t0.min(t1), t0.max(t1)), (HIGH - 0.2, HIGH - 0.04), 0.06);
        fill(&mut rubber, &marker, proud + 0.004);
        band(&mut frames, &marker, 0.02, proud + 0.01);
    }
    // The destination sign over the door, in its own frame.
    let board = rounded_rect((-0.38, 0.38), (HIGH - 0.2, HIGH - 0.04), 0.03);
    fill(&mut sign, &board, proud + 0.006);
    band(&mut frames, &board, 0.025, proud + 0.012);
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
        Part::new("CarFaceDoors", door, Material::SmoothPlastic, MASK),
        Part::new("CarWindscreens", glass, Material::Glass, GLASS),
        Part::new("CarFaceFrames", frames, Material::SmoothPlastic, FRAMES),
        Part::new("CarFaceRubbers", rubber, Material::Rubber, RUBBER),
        Part::new("CarHeadsigns", sign, Material::SmoothPlastic, SIGNS),
        Part::new("CarFaceHandles", handles, Material::Metal, HANDLES),
        Part::new("CarAnticlimbers", steel, Material::Plastic, UNDER),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cabs_door_is_set_back_and_its_windscreens_have_round_corners() {
        // The door's panel lies behind the face round it.
        let face = on(0.0, 1.8, PANEL);
        let door = on(0.0, 1.8, PANEL - DOOR_BACK);
        assert!(face.x - door.x > 0.07 / 0.35, "{door} {face}");
        assert!(
            door.x * 0.35 > face_at(1.8, 0.0),
            "the door is in front of the shell"
        );
        // A rounded outline stays inside its rectangle and cuts its corners.
        let outline = rounded_rect((0.0, 1.0), (0.0, 0.8), 0.1);
        assert_eq!(outline.len(), 20);
        assert!(
            outline
                .iter()
                .all(|p| p.x >= -1e-9 && p.x <= 1.0 + 1e-9 && p.y >= -1e-9 && p.y <= 0.8 + 1e-9)
        );
        assert!(outline.iter().all(|p| p.distance(DVec2::ZERO) > 0.04));
    }
}
