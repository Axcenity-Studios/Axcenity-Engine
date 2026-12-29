//! The airliner's bare shape: a twin jet with one aisle, the kind most
//! short and medium flights use, at its real size (38 m long, 35.8 m
//! across its wings, 11.8 m to its fin's tip). A round fuselage a little
//! taller than wide, its nose rounded and drooping, its tail swept up to
//! a small cone; low wings swept 27° with a straight trailing edge by the
//! body and a little dihedral, a belly fairing under them; two engines
//! hung ahead of the wings on pylons; a swept fin and tailplane; a nose
//! gear and two main gears standing it on the ground. The ground is at
//! Y 0, its nose toward -Z, its middle at X 0, Z 0 about where the wing
//! meets the body. Shape only for now: one white, no windows, doors,
//! markings or anyone's colours.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::street_kit::{Fixture, Part, put, shapes};

/// Its length, wingspan and height, metres.
pub const AIRLINER_LENGTH: f64 = 38.0;
pub const AIRLINER_SPAN: f64 = 35.8;
pub const AIRLINER_HEIGHT: f64 = 11.8;

const WHITE: Color3 = Color3::new(0.9, 0.9, 0.9);
const GREY: Color3 = Color3::new(0.62, 0.63, 0.65);
const TYRE: Color3 = Color3::new(0.05, 0.05, 0.05);
const DARK: Color3 = Color3::new(0.07, 0.08, 0.09);

/// Where the nose's tip and the tail's end are along Z.
const NOSE: f64 = -19.0;
const TAIL: f64 = 19.0;
/// The fuselage's middle over the ground, its half width and half
/// height where it's round and straight.
const BODY_Y: f64 = 3.75;
const HALF_WIDE: f64 = 1.975;
const HALF_TALL: f64 = 2.05;
/// Where the nose has filled out to the full fuselage, and where the
/// tail starts to sweep up.
const NOSE_ENDS: f64 = -13.2;
/// How far back from its tip the nose's sides and chin are round.
const NOSE_BLUFF: f64 = 4.5;
const TAIL_STARTS: f64 = 4.5;

/// The wing: its leading edge's Z at the middle, sweep, half span, the
/// span out to the trailing edge's bend, the chord there and at the tip,
/// dihedral, and the height of its chord at the middle.
const WING_LEAD: f64 = -6.6;
const WING_SWEEP: f64 = 27.0;
const HALF_SPAN: f64 = AIRLINER_SPAN / 2.0;
const WING_BEND: f64 = 6.3;
const WING_ROOT_TRAIL: f64 = 0.6;
const WING_TIP_CHORD: f64 = 1.5;
const DIHEDRAL: f64 = 5.1;
const WING_Y: f64 = BODY_Y - 1.45;

/// The engines: how far out, and their nacelle's radius.
const ENGINE_OUT: f64 = 5.75;
const ENGINE_RADIUS: f64 = 1.05;

/// The gear: the nose gear's Z (5 m back from the nose) and wheels'
/// radius, the main gears' Z (a 12.6 m wheelbase behind it), how far
/// out, and their wheels' radius.
const NOSE_GEAR: f64 = NOSE + 5.0;
const NOSE_WHEEL: f64 = 0.38;
const MAIN_GEAR: f64 = NOSE_GEAR + 12.6;
const MAIN_OUT: f64 = 3.8;
const MAIN_WHEEL: f64 = 0.57;

/// `body` measured in metres, in units.
fn in_units(mut body: Body) -> Body {
    for p in &mut body.positions {
        *p = p.map(|c| c / 0.35);
    }
    for piece in &mut body.pieces {
        for p in piece.iter_mut() {
            *p = p.map(|c| c / 0.35);
        }
    }
    body
}

/// `body` turned inside out when its faces point in, so a closed shape
/// built either way round faces out.
fn facing_out(mut body: Body) -> Body {
    if body.volume() < 0.0 {
        for t in body.indices.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
        for n in &mut body.normals {
            *n = n.map(|c| -c);
        }
    }
    body
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The fuselage at `z`: its top and bottom heights and half width.
pub(crate) fn fuselage_at(z: f64) -> (f64, f64, f64) {
    let (top, bottom) = (BODY_Y + HALF_TALL, BODY_Y - HALF_TALL);
    if z <= NOSE_ENDS {
        // An elliptical nose, its tip below the middle (about a third of
        // the way up), its top line falling further than its bottom's
        // rises, as the cockpit's windscreen slopes.
        // The sides and chin round off over the nose's first 4.5 m, a
        // bluff nose; the top falls over all of it, the windscreen's slope.
        let t = ((z - NOSE) / (NOSE_ENDS - NOSE)).clamp(0.0, 1.0);
        let short = ((z - NOSE) / NOSE_BLUFF).clamp(0.0, 1.0);
        let round = (1.0 - (1.0 - short).powi(2)).max(0.0).sqrt();
        let tip = BODY_Y - 0.7;
        let top_round = (1.0 - (1.0 - t).powf(2.4)).max(0.0).powf(0.5);
        (
            tip + (top - tip) * top_round,
            tip + (bottom - tip) * round.powf(0.9),
            HALF_WIDE * round,
        )
    } else if z >= TAIL_STARTS {
        // The tail cone: its underside sweeping up, its top falling
        // later and less, to a small cone round the exhaust at its end.
        let t = ((z - TAIL_STARTS) / (TAIL - TAIL_STARTS)).clamp(0.0, 1.0);
        let end_y = BODY_Y + 1.05;
        let top_t = smooth((t - 0.2) / 0.8);
        let top_y = top + (end_y + 0.28 - top) * top_t.powf(1.3);
        let bottom_y = bottom + (end_y - 0.28 - bottom) * t.powf(1.15);
        let wide = HALF_WIDE + (0.3 - HALF_WIDE) * t.powf(1.25);
        // Rounded shut over its last 15 cm.
        let shut = ((TAIL - z) / 0.15).clamp(0.0, 1.0).sqrt();
        let middle = (top_y + bottom_y) / 2.0;
        (
            middle + (top_y - middle) * shut,
            middle + (bottom_y - middle) * shut,
            wide * shut,
        )
    } else {
        (top, bottom, HALF_WIDE)
    }
}

/// Round `angle` of a section `wide` by `tall` (half sizes), a little
/// fuller than an ellipse.
fn round_point(angle: f64, wide: f64, tall: f64) -> (f64, f64) {
    let power = 2.0 / 2.3;
    let (c, s) = (angle.cos(), angle.sin());
    (
        wide * c.signum() * c.abs().powf(power),
        tall * s.signum() * s.abs().powf(power),
    )
}

/// The fuselage, nose to tail.
fn fuselage() -> Body {
    let sides = 48;
    facing_out(shapes::surface(160, sides, |u, v| {
        // Rows closer together at the nose and tail, where it curves.
        let z = NOSE + (TAIL - NOSE) * (u - 0.035 * (std::f64::consts::TAU * u).sin());
        let (top, bottom, wide) = fuselage_at(z);
        let (x, y) = round_point(std::f64::consts::TAU * v, wide, (top - bottom) / 2.0);
        DVec3::new(x, (top + bottom) / 2.0 + y, z)
    }))
}

/// A symmetric aerofoil's half thickness at `x` of its chord (0 at the
/// leading edge, 1 at the trailing), for a thickness of `t` of its
/// chord (the NACA four-digit form, its trailing edge closed).
fn aerofoil(x: f64, t: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    5.0 * t
        * (0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1036 * x.powi(4))
}

/// A lifting surface swept along `out` from its root: at each `s` from 0
/// to 1 its leading edge `lead(s)` (a point), its chord `chord(s)` along
/// +Z, its thickness `thick(s)` of the chord, its thickness laid along
/// `across` (square to the chord and `out`). Its tip is pinched shut.
fn wing_surface(
    lead: impl Fn(f64) -> DVec3,
    chord: impl Fn(f64) -> f64,
    thick: impl Fn(f64) -> f64,
    across: DVec3,
    spans: usize,
) -> Body {
    facing_out(shapes::surface(spans, 32, |u, v| {
        // Round the section: trailing edge, over the top to the leading
        // edge and back under, points bunched at the leading edge.
        let a = std::f64::consts::TAU * v;
        let x = 0.5 * (1.0 + a.cos());
        let side = if v < 0.5 { 1.0 } else { -1.0 };
        let shut = ((1.0 - u) / 0.03).clamp(0.0, 1.0).sqrt();
        let half = aerofoil(x, thick(u)) * chord(u) * shut;
        lead(u) + DVec3::Z * (x * chord(u)) + across * (side * half)
    }))
}

/// The wing on `side` (+1 to +X, -1 to -X), from inside the fuselage
/// to its tip.
fn wing(side: f64) -> Body {
    let sweep = WING_SWEEP.to_radians().tan();
    let lift = DIHEDRAL.to_radians().tan();
    let from = 1.2;
    let span_at = |u: f64| from + (HALF_SPAN - from) * u;
    let lead_z = |s: f64| WING_LEAD + s * sweep;
    // The trailing edge runs straight across by the body, then sweeps
    // to the tip.
    let trail_z = |s: f64| {
        let tip = lead_z(HALF_SPAN) + WING_TIP_CHORD;
        if s <= WING_BEND {
            WING_ROOT_TRAIL
        } else {
            WING_ROOT_TRAIL + (tip - WING_ROOT_TRAIL) * (s - WING_BEND) / (HALF_SPAN - WING_BEND)
        }
    };
    let across = DVec3::new(-side * lift, 1.0, 0.0).normalize();
    wing_surface(
        |u| {
            let s = span_at(u);
            DVec3::new(side * s, WING_Y + s * lift, lead_z(s))
        },
        |u| {
            let s = span_at(u);
            trail_z(s) - lead_z(s)
        },
        |u| 0.15 - 0.05 * u,
        across,
        48,
    )
}

/// The fin: from inside the tail's top to its tip.
fn fin() -> Body {
    let root_y = BODY_Y + 1.2;
    let tip_y = AIRLINER_HEIGHT;
    let sweep = 36f64.to_radians().tan();
    let root_lead = 10.0;
    let (root_chord, tip_chord) = (6.2, 1.9);
    wing_surface(
        |u| {
            let y = root_y + (tip_y - root_y) * u;
            DVec3::new(0.0, y, root_lead + (y - root_y) * sweep)
        },
        |u| root_chord + (tip_chord - root_chord) * u,
        |_| 0.11,
        DVec3::X,
        24,
    )
}

/// The tailplane on `side`, from inside the tail cone.
fn tailplane(side: f64) -> Body {
    let sweep = 31f64.to_radians().tan();
    let lift = 6f64.to_radians().tan();
    let (from, half_span) = (0.4, 6.2);
    let root_lead = 13.6;
    let (root_chord, tip_chord) = (3.6, 1.25);
    let root_y = BODY_Y + 0.45;
    let across = DVec3::new(-side * lift, 1.0, 0.0).normalize();
    wing_surface(
        |u| {
            let s = from + (half_span - from) * u;
            DVec3::new(side * s, root_y + s * lift, root_lead + s * sweep)
        },
        |u| root_chord + (tip_chord - root_chord) * u,
        |_| 0.1,
        across,
        20,
    )
}

/// The belly fairing where the wings pass under the body: a long, low
/// bulge.
fn belly() -> Body {
    let (front, back) = (-8.0, 3.2);
    facing_out(shapes::surface(40, 32, |u, v| {
        let z = front + (back - front) * u;
        let t = 2.0 * u - 1.0;
        let fill = (1.0 - t * t).max(0.0).powf(0.45);
        let (x, y) = round_point(std::f64::consts::TAU * v, 2.15 * fill, 1.2 * fill);
        DVec3::new(x, BODY_Y - HALF_TALL + 0.85 + y, z)
    }))
}

/// Where the wing's underside is at `s` out and `z` along, roughly.
fn under_wing(s: f64) -> f64 {
    WING_Y + s * DIHEDRAL.to_radians().tan() - 0.35
}

/// The engine on `side`: its nacelle, its dark intake and its exhaust
/// cone, and the pylon up to the wing.
fn engine(side: f64, parts: &mut Vec<Part>) {
    let sweep = WING_SWEEP.to_radians().tan();
    let lead = WING_LEAD + ENGINE_OUT * sweep;
    let front = lead - 2.7;
    // Its top tucked up close under the wing's leading edge, about
    // 0.6 m over the ground.
    let y = under_wing(ENGINE_OUT) - 0.75 * ENGINE_RADIUS;
    let base = DVec3::new(side * ENGINE_OUT, y, front);
    let r = ENGINE_RADIUS;
    let nacelle = shapes::lathe(
        base,
        DVec3::Z,
        &[
            (0.0, 0.9 * r),
            (0.12, 0.99 * r),
            (0.45, 1.03 * r),
            (1.6, 1.0 * r),
            (3.1, 0.82 * r),
            (3.6, 0.66 * r),
        ],
        40,
        false,
    );
    put(
        parts,
        Part::new(
            "AirlinerEngines",
            in_units(nacelle),
            Material::SmoothPlastic,
            WHITE,
        ),
    );
    let intake = shapes::lathe(
        base - DVec3::Z * 0.02,
        DVec3::Z,
        &[(0.0, 0.0), (0.01, 0.86 * r)],
        40,
        false,
    );
    put(
        parts,
        Part::new(
            "AirlinerIntakes",
            in_units(intake),
            Material::SmoothPlastic,
            DARK,
        ),
    );
    let cone = shapes::lathe(
        base + DVec3::Z * 3.55,
        DVec3::Z,
        &[(0.0, 0.5 * r), (0.5, 0.36 * r), (0.95, 0.0)],
        32,
        false,
    );
    put(
        parts,
        Part::new(
            "AirlinerExhausts",
            in_units(cone),
            Material::SmoothPlastic,
            GREY,
        ),
    );
    let top = y + 0.85 * r;
    let pylon = shapes::bar(
        DVec3::new(
            side * ENGINE_OUT,
            (top + under_wing(ENGINE_OUT) + 0.4) / 2.0,
            front + 1.0,
        ),
        DVec3::new(
            side * ENGINE_OUT,
            (top + under_wing(ENGINE_OUT) + 0.4) / 2.0,
            front + 4.6,
        ),
        0.45,
        under_wing(ENGINE_OUT) + 0.4 - top,
        DVec3::Y,
        0.1,
    );
    put(
        parts,
        Part::new(
            "AirlinerEngines",
            in_units(pylon),
            Material::SmoothPlastic,
            WHITE,
        ),
    );
}

/// A wheel of `radius` and `width` on an axle along X at `at`.
fn wheel(at: DVec3, radius: f64, width: f64) -> Body {
    shapes::lathe(
        at - DVec3::X * (width / 2.0),
        DVec3::X,
        &[
            (0.0, 0.55 * radius),
            (0.04 * width, 0.9 * radius),
            (0.25 * width, radius),
            (0.75 * width, radius),
            (0.96 * width, 0.9 * radius),
            (width, 0.55 * radius),
        ],
        24,
        false,
    )
}

/// The nose gear and the two main gears: legs and wheels.
fn gear(parts: &mut Vec<Part>) {
    // The nose gear: a leg from the body down to two small wheels.
    let belly_at = |z: f64| fuselage_at(z).1;
    let leg = shapes::tube(
        &[
            DVec3::new(0.0, belly_at(NOSE_GEAR) + 0.2, NOSE_GEAR),
            DVec3::new(0.0, NOSE_WHEEL, NOSE_GEAR),
        ],
        0.09,
        12,
    );
    put(
        parts,
        Part::new("AirlinerGear", in_units(leg), Material::Metal, GREY),
    );
    for x in [-0.27, 0.27] {
        let tyre = wheel(DVec3::new(x, NOSE_WHEEL, NOSE_GEAR), NOSE_WHEEL, 0.24);
        put(
            parts,
            Part::new("AirlinerTyres", in_units(tyre), Material::Rubber, TYRE),
        );
    }
    // Each main gear: a leg from under the wing to two big wheels side
    // by side.
    for side in [-1.0, 1.0] {
        let x = side * MAIN_OUT;
        let leg = shapes::tube(
            &[
                DVec3::new(x, under_wing(MAIN_OUT) + 0.2, MAIN_GEAR),
                DVec3::new(x, MAIN_WHEEL, MAIN_GEAR),
            ],
            0.14,
            12,
        );
        put(
            parts,
            Part::new("AirlinerGear", in_units(leg), Material::Metal, GREY),
        );
        let axle = shapes::tube(
            &[
                DVec3::new(x - 0.5, MAIN_WHEEL, MAIN_GEAR),
                DVec3::new(x + 0.5, MAIN_WHEEL, MAIN_GEAR),
            ],
            0.08,
            10,
        );
        put(
            parts,
            Part::new("AirlinerGear", in_units(axle), Material::Metal, GREY),
        );
        for dx in [-0.46, 0.46] {
            let tyre = wheel(DVec3::new(x + dx, MAIN_WHEEL, MAIN_GEAR), MAIN_WHEEL, 0.38);
            put(
                parts,
                Part::new("AirlinerTyres", in_units(tyre), Material::Rubber, TYRE),
            );
        }
    }
}

/// The airliner's bare shape, standing on its gear.
pub fn airliner() -> Fixture {
    let mut parts = Vec::new();
    let mut white = |body: Body| {
        put(
            &mut parts,
            Part::new("Airliner", in_units(body), Material::SmoothPlastic, WHITE),
        )
    };
    white(fuselage());
    white(belly());
    for side in [-1.0, 1.0] {
        white(wing(side));
        white(tailplane(side));
    }
    white(fin());
    for side in [-1.0, 1.0] {
        engine(side, &mut parts);
    }
    gear(&mut parts);
    Fixture {
        parts,
        ..Fixture::default()
    }
}
