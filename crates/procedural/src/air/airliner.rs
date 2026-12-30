//! The airliner's shape: a twin jet with one aisle, the kind most
//! short and medium flights use, at its real size (38 m long, 35.8 m
//! across its wings, 11.8 m to its fin's tip). A round fuselage a little
//! taller than wide, its nose a full dome under a steep windscreen, its
//! tail swept up to
//! a small cone; low wings swept 27° with a straight trailing edge by the
//! body and a little dihedral, a belly fairing under them; two engines
//! hung ahead of the wings on pylons; a swept fin and tailplane; a nose
//! gear and two main gears standing it on the ground. The ground is at
//! Y 0, its nose toward -Z, its middle at X 0, Z 0 about where the wing
//! meets the body. Its outside detail is in the files beside this one
//! (`airliner_engines.rs`, `airliner_gear.rs`, `airliner_skin.rs`): white
//! and grey, no markings or anyone's colours.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::street_kit::{Fixture, Part, put, shapes};

/// Its length, wingspan and height, metres.
pub const AIRLINER_LENGTH: f64 = 38.0;
pub const AIRLINER_SPAN: f64 = 35.8;
pub const AIRLINER_HEIGHT: f64 = 11.8;

pub(super) const WHITE: Color3 = Color3::new(0.96, 0.96, 0.97);
/// The belly's light grey, under the white.
pub(super) const BELLY: Color3 = Color3::new(0.76, 0.77, 0.79);
pub(super) const GREY: Color3 = Color3::new(0.62, 0.63, 0.65);
pub(super) const TYRE: Color3 = Color3::new(0.05, 0.05, 0.05);
pub(super) const DARK: Color3 = Color3::new(0.07, 0.08, 0.09);

/// Where the nose's tip and the tail's end are along Z.
pub(super) const NOSE: f64 = -19.0;
pub(super) const TAIL: f64 = 19.0;
/// The fuselage's middle over the ground, its half width and half
/// height where it's round and straight.
pub(super) const BODY_Y: f64 = 3.75;
pub(super) const HALF_WIDE: f64 = 1.975;
pub(super) const HALF_TALL: f64 = 2.05;
/// Where the nose has filled out to the full fuselage, and where the
/// tail starts to sweep up.
pub(super) const NOSE_ENDS: f64 = NOSE + 5.8;
pub(super) const TAIL_STARTS: f64 = 4.5;
/// Where the body starts narrowing seen from above (its underside sweeps
/// up from `TAIL_STARTS`, sooner).
const WIDE_UNTIL: f64 = 9.0;
/// The nose's top, chin and half width (over and under BODY_Y) by the
/// distance back from its tip, metres, traced from a side photo of the
/// type: a full, short dome from the tip (0.54 m under the middle) up to
/// the windscreen, the windscreen a steep stretch (about 45°) from 1.45 m
/// to 2.1 m back, then the top rounding into the roof.
pub(super) const NOSE_TOP: &[(f64, f64)] = &[
    (0.0, -0.54),
    (0.04, -0.44),
    (0.13, -0.29),
    (0.22, -0.18),
    (0.41, -0.01),
    (0.6, 0.12),
    (0.97, 0.32),
    (1.16, 0.4),
    (1.44, 0.57),
    (1.72, 0.85),
    (2.09, 1.2),
    (2.56, 1.47),
    (3.03, 1.66),
    (3.5, 1.79),
    (3.96, 1.88),
    (4.52, 1.96),
    (5.8, HALF_TALL),
];
pub(super) const NOSE_CHIN: &[(f64, f64)] = &[
    (0.0, -0.54),
    (0.04, -0.66),
    (0.22, -1.05),
    (0.69, -1.32),
    (1.16, -1.5),
    (1.63, -1.64),
    (2.09, -1.73),
    (2.56, -1.79),
    (3.03, -1.86),
    (3.5, -1.9),
    (4.43, -1.96),
    (5.36, -2.0),
    (5.8, -HALF_TALL),
];
pub(super) const NOSE_WIDE: &[(f64, f64)] = &[
    (0.0, 0.0),
    (0.04, 0.3),
    (0.22, 0.52),
    (0.6, 0.8),
    (1.16, 1.1),
    (2.09, 1.55),
    (3.03, 1.82),
    (4.0, 1.93),
    (5.0, HALF_WIDE),
    (5.8, HALF_WIDE),
];

/// The wing: its leading edge's Z at the middle, sweep, half span, the
/// span out to the trailing edge's bend, the chord there and at the tip,
/// dihedral, and the height of its chord at the middle.
pub(super) const WING_LEAD: f64 = -6.6;
pub(super) const WING_SWEEP: f64 = 27.0;
pub(super) const HALF_SPAN: f64 = AIRLINER_SPAN / 2.0;
pub(super) const WING_BEND: f64 = 6.3;
pub(super) const WING_ROOT_TRAIL: f64 = 0.6;
pub(super) const WING_TIP_CHORD: f64 = 1.5;
pub(super) const DIHEDRAL: f64 = 5.1;
pub(super) const WING_Y: f64 = BODY_Y - 1.45;

/// The engines: how far out, and their nacelle's radius.
pub(super) const ENGINE_OUT: f64 = 5.75;
pub(super) const ENGINE_RADIUS: f64 = 1.05;

/// The gear: the nose gear's Z (5 m back from the nose) and wheels'
/// radius, the main gears' Z (a 12.6 m wheelbase behind it), how far
/// out, and their wheels' radius.
pub(super) const NOSE_GEAR: f64 = NOSE + 5.0;
pub(super) const NOSE_WHEEL: f64 = 0.38;
pub(super) const MAIN_GEAR: f64 = NOSE_GEAR + 12.6;
pub(super) const MAIN_OUT: f64 = 3.8;
pub(super) const MAIN_WHEEL: f64 = 0.57;

/// `body` measured in metres, in units.
pub(super) fn in_units(mut body: Body) -> Body {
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
pub(super) fn facing_out(mut body: Body) -> Body {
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

/// A smooth curve through `points` (x rising) at `x`, never overshooting
/// between them (monotone cubic), held flat past either end.
fn through(points: &[(f64, f64)], x: f64) -> f64 {
    let n = points.len();
    if x <= points[0].0 {
        return points[0].1;
    }
    if x >= points[n - 1].0 {
        return points[n - 1].1;
    }
    let slope = |i: usize| (points[i + 1].1 - points[i].1) / (points[i + 1].0 - points[i].0);
    // Each point's tangent: the mean of the slopes either side, or flat
    // where they turn.
    let tangent = |i: usize| {
        if i == 0 {
            slope(0)
        } else if i == n - 1 {
            slope(n - 2)
        } else {
            let (a, b) = (slope(i - 1), slope(i));
            if a * b <= 0.0 {
                0.0
            } else {
                2.0 * a * b / (a + b)
            }
        }
    };
    let i = points.windows(2).position(|w| x < w[1].0).unwrap_or(n - 2);
    let ((x0, y0), (x1, y1)) = (points[i], points[i + 1]);
    let h = x1 - x0;
    let t = (x - x0) / h;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0
        + (t3 - 2.0 * t2 + t) * h * tangent(i)
        + (-2.0 * t3 + 3.0 * t2) * y1
        + (t3 - t2) * h * tangent(i + 1)
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The fuselage at `z`: its top and bottom heights and half width.
pub(crate) fn fuselage_at(z: f64) -> (f64, f64, f64) {
    let (top, bottom) = (BODY_Y + HALF_TALL, BODY_Y - HALF_TALL);
    if z <= NOSE_ENDS {
        // Traced from a side photo, by the distance back from the tip.
        let d = z - NOSE;
        let (top, bottom, wide) = (
            through(NOSE_TOP, d),
            through(NOSE_CHIN, d),
            through(NOSE_WIDE, d),
        );
        (BODY_Y + top, BODY_Y + bottom, wide)
    } else if z >= TAIL_STARTS {
        // The tail cone: its underside sweeping up, its top falling
        // later and less, to a small cone round the exhaust at its end.
        let t = ((z - TAIL_STARTS) / (TAIL - TAIL_STARTS)).clamp(0.0, 1.0);
        let end_y = BODY_Y + 1.05;
        let top_t = smooth((t - 0.2) / 0.8);
        let top_y = top + (end_y + 0.28 - top) * top_t.powf(1.3);
        let bottom_y = bottom + (end_y - 0.28 - bottom) * t.powf(1.5);
        // Seen from above it stays full width back to the back doors,
        // the cabin's six across reaching them, then narrows.
        let w = ((z - WIDE_UNTIL) / (TAIL - WIDE_UNTIL)).clamp(0.0, 1.0);
        let wide = HALF_WIDE + (0.3 - HALF_WIDE) * smooth(w);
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

/// How much fuller than an ellipse its sections are (as a power on the
/// sine and cosine).
pub(super) const ROUND_POWER: f64 = 2.0 / 2.3;

/// Round `angle` of a section `wide` by `tall` (half sizes), a little
/// fuller than an ellipse.
pub(super) fn round_point(angle: f64, wide: f64, tall: f64) -> (f64, f64) {
    let power = ROUND_POWER;
    let (c, s) = (angle.cos(), angle.sin());
    (
        wide * c.signum() * c.abs().powf(power),
        tall * s.signum() * s.abs().powf(power),
    )
}

/// Where the fuselage's rows lie along it, nose to tail: a third of them
/// in the nose, closest at its tip, where it curves most.
fn fuselage_rows() -> Vec<f64> {
    (0..=220)
        .map(|i| {
            let u = i as f64 / 220.0;
            if u < 0.3 {
                NOSE + (NOSE_ENDS - NOSE) * (u / 0.3).powf(1.6)
            } else if u < 0.7 {
                NOSE_ENDS + (TAIL_STARTS - NOSE_ENDS) * (u - 0.3) / 0.4
            } else {
                TAIL_STARTS + (TAIL - TAIL_STARTS) * (u - 0.7) / 0.3
            }
        })
        .collect()
}

/// The fuselage at `z`, `angle` round.
fn fuselage_point(z: f64, angle: f64) -> DVec3 {
    let (top, bottom, wide) = fuselage_at(z);
    let (x, y) = round_point(angle, wide, (top - bottom) / 2.0);
    DVec3::new(x, (top + bottom) / 2.0 + y, z)
}

/// The fuselage, nose to tail; with `door_open`, round the open front
/// door's opening on the left. Square holes go through it at the lit
/// cabin windows, a rim filling from each to its window's outline, so
/// daylight comes in through their glass.
fn fuselage(door_open: bool) -> Body {
    use super::airliner_door::{opening, rows_within, sheet_on_rows, skin_angles};
    use super::window_holes::{
        Zone, cockpit_fill, cockpit_hole, eased, holed_sheet, inside, rim, rows_round, skin_holes,
        with_rows_at,
    };
    let tau = std::f64::consts::TAU;
    let holes = skin_holes();
    let cockpit = [cockpit_hole(-1.0), cockpit_hole(1.0)];
    let rows = rows_round(&fuselage_rows(), &holes);
    let rows = with_rows_at(&rows, &[cockpit[0].z0, cockpit[0].z1]);
    let edge = super::airliner_skin::angle_at;
    let span = |holes: &[super::window_holes::Hole]| {
        holes
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), h| {
                (a.min(h.z0), b.max(h.z1))
            })
    };
    // Round the section, two columns on each side moved onto the
    // windows' top and bottom, and onto the cockpit's band's, eased back
    // to even half a metre beyond them.
    let bands_between = |y0: f64, y1: f64| {
        move |z: f64| {
            vec![
                (edge(z, y0, 1.0), edge(z, y1, 1.0)),
                (edge(z, y1, -1.0), edge(z, y0, -1.0)),
            ]
        }
    };
    let (y0, y1) = holes.first().map_or((0.0, 0.0), |h| (h.y0, h.y1));
    let cabin_bands = bands_between(y0, y1);
    let cockpit_bands = bands_between(cockpit[0].y0, cockpit[0].y1);
    let (first, last) = span(&holes);
    let zones: [Zone; 2] = [
        (cockpit[0].z0, cockpit[0].z1, &cockpit_bands),
        (first, last, &cabin_bands),
    ];
    let even = |_: f64| -> Vec<f64> { (0..=48).map(|k| tau * k as f64 / 48.0).collect() };
    let columns = |z: f64| eased(even, z, &zones);
    let (z0, z1) = if door_open { opening() } else { (TAIL, TAIL) };
    let mut body = Body::default();
    for (from, to, round_door) in [(NOSE, z0, false), (z0, z1, true), (z1, TAIL, false)] {
        if to - from < 1e-6 {
            continue;
        }
        let along = rows_within(&rows, from, to);
        if round_door {
            shapes::add(
                &mut body,
                sheet_on_rows(&along, 48, |z, v| {
                    // From its sill down round the bottom, the right and
                    // over the top to its top.
                    let (top, sill) = skin_angles(z);
                    fuselage_point(z, sill + v * (tau - (sill - top)))
                }),
            );
        } else {
            shapes::add(
                &mut body,
                holed_sheet(&along, columns, fuselage_point, |z, a| {
                    holes.iter().chain(&cockpit).any(|h| inside(h, z, a, edge))
                }),
            );
        }
    }
    for hole in &holes {
        shapes::add(
            &mut body,
            rim(hole, columns, fuselage_point, |z, y| edge(z, y, hole.side)),
        );
    }
    // Round the cockpit's windows, the skin filled back in.
    for side in [-1.0, 1.0] {
        shapes::add(&mut body, cockpit_fill(side, fuselage_point, edge));
    }
    facing_out(body)
}

/// A symmetric aerofoil's half thickness at `x` of its chord (0 at the
/// leading edge, 1 at the trailing), for a thickness of `t` of its
/// chord (the NACA four-digit form, its trailing edge closed).
pub(super) fn aerofoil(x: f64, t: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    5.0 * t
        * (0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1036 * x.powi(4))
}

/// A lifting surface swept along `out` from its root: at each `s` from 0
/// to 1 its leading edge `lead(s)` (a point), its chord `chord(s)` along
/// +Z, its thickness `thick(s)` of the chord, its thickness laid along
/// `across` (square to the chord and `out`). Its tip is pinched shut.
pub(super) fn wing_surface(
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

/// How far out from the middle the wing starts (inside the fuselage).
const WING_FROM: f64 = 1.2;

/// The wing's leading and trailing edges' Z at `s` out from the middle.
/// The trailing edge runs straight across by the body, then sweeps to
/// the tip.
pub(super) fn wing_lead_z(s: f64) -> f64 {
    WING_LEAD + s * WING_SWEEP.to_radians().tan()
}

pub(super) fn wing_trail_z(s: f64) -> f64 {
    let tip = wing_lead_z(HALF_SPAN) + WING_TIP_CHORD;
    if s <= WING_BEND {
        WING_ROOT_TRAIL
    } else {
        WING_ROOT_TRAIL + (tip - WING_ROOT_TRAIL) * (s - WING_BEND) / (HALF_SPAN - WING_BEND)
    }
}

/// The wing's thickness (of its chord) at `s` out.
fn wing_thick(s: f64) -> f64 {
    0.15 - 0.05 * ((s - WING_FROM) / (HALF_SPAN - WING_FROM))
}

/// Which way the wing on `side` is thick: up, tipped by its dihedral.
fn wing_across(side: f64) -> DVec3 {
    DVec3::new(-side * DIHEDRAL.to_radians().tan(), 1.0, 0.0).normalize()
}

/// A point on the wing on `side`: `s` out, `x` of the way back along its
/// chord, on its top (`top`) or underside.
pub(super) fn wing_point(side: f64, s: f64, x: f64, top: bool) -> DVec3 {
    let (lead, trail) = (wing_lead_z(s), wing_trail_z(s));
    let chord = trail - lead;
    let half = aerofoil(x, wing_thick(s)) * chord;
    let middle = DVec3::new(
        side * s,
        WING_Y + s * DIHEDRAL.to_radians().tan(),
        lead + x * chord,
    );
    middle + wing_across(side) * if top { half } else { -half }
}

/// The wing on `side` (+1 to +X, -1 to -X), from inside the fuselage
/// to its tip.
fn wing(side: f64) -> Body {
    let lift = DIHEDRAL.to_radians().tan();
    let span_at = |u: f64| WING_FROM + (HALF_SPAN - WING_FROM) * u;
    wing_surface(
        |u| {
            let s = span_at(u);
            DVec3::new(side * s, WING_Y + s * lift, wing_lead_z(s))
        },
        |u| {
            let s = span_at(u);
            wing_trail_z(s) - wing_lead_z(s)
        },
        |u| wing_thick(span_at(u)),
        wing_across(side),
        48,
    )
}

/// The fin's root (inside the tail's top), tip, leading edge sweep, root
/// leading edge's Z, and root and tip chords.
const FIN_ROOT_Y: f64 = BODY_Y + 1.2;
const FIN_SWEEP: f64 = 36.0;
const FIN_ROOT_LEAD: f64 = 10.0;
const FIN_ROOT_CHORD: f64 = 6.2;
const FIN_TIP_CHORD: f64 = 1.9;
/// The fillet at the fin's foot: how far forward its leading edge runs
/// along the roof, and how high over the roof it curves up into the fin's.
const FILLET_LONG: f64 = 3.0;
const FILLET_TALL: f64 = 1.5;

/// The fin's height `u` of the way from its root to its tip, its
/// leading edge there, its chord, and its thickness (of the chord). Its
/// foot sweeps forward into the roof in a curve: a fillet, as thin as the
/// fin's root.
pub(super) fn fin_at(u: f64) -> (DVec3, f64, f64) {
    let y = FIN_ROOT_Y + (AIRLINER_HEIGHT - FIN_ROOT_Y) * u;
    let roof = BODY_Y + HALF_TALL - 0.02;
    let base_chord = FIN_ROOT_CHORD + (FIN_TIP_CHORD - FIN_ROOT_CHORD) * u;
    let h = ((y - roof) / FILLET_TALL).clamp(0.0, 1.0);
    let forward = FILLET_LONG * (1.0 - h).powf(2.5);
    let lead_z = FIN_ROOT_LEAD + (y - FIN_ROOT_Y) * FIN_SWEEP.to_radians().tan() - forward;
    let chord = base_chord + forward;
    (DVec3::new(0.0, y, lead_z), chord, 0.11 * base_chord / chord)
}

/// The fin: from inside the tail's top to its tip, rows closest at its
/// foot, where the fillet curves.
fn fin() -> Body {
    let at = |u: f64| fin_at(u.powf(1.6));
    wing_surface(|u| at(u).0, |u| at(u).1, |u| at(u).2, DVec3::X, 40)
}

/// The tailplane on `side`, `u` of the way from its root (inside the
/// tail cone) to its tip: its leading edge there, its chord, and which
/// way it's thick.
pub(super) fn tailplane_at(side: f64, u: f64) -> (DVec3, f64, DVec3) {
    let sweep = 31f64.to_radians().tan();
    let lift = 6f64.to_radians().tan();
    let (from, half_span) = (0.4, 6.2);
    let (root_chord, tip_chord) = (3.6, 1.25);
    let s = from + (half_span - from) * u;
    (
        DVec3::new(side * s, BODY_Y + 0.45 + s * lift, 13.6 + s * sweep),
        root_chord + (tip_chord - root_chord) * u,
        DVec3::new(-side * lift, 1.0, 0.0).normalize(),
    )
}

/// The tailplane's thickness, of its chord.
pub(super) const TAILPLANE_THICK: f64 = 0.1;

/// The tailplane on `side`, from inside the tail cone.
fn tailplane(side: f64) -> Body {
    wing_surface(
        |u| tailplane_at(side, u).0,
        |u| tailplane_at(side, u).1,
        |_| TAILPLANE_THICK,
        tailplane_at(side, 0.0).2,
        20,
    )
}

/// The belly fairing where the wings pass under the body: a long, low
/// bulge, drawn up only to just under the cabin floor (where it's well
/// inside the body), so none of it shows in the cabin.
fn belly() -> Body {
    let (front, back) = (-8.0, 3.2);
    let middle = BODY_Y - HALF_TALL + 0.85;
    let top = super::cabin::FLOOR - 0.15;
    let mut body = shapes::surface(40, 32, |u, v| {
        let z = front + (back - front) * u;
        let t = 2.0 * u - 1.0;
        let fill = (1.0 - t * t).max(0.0).powf(0.45);
        // From the right side at the floor's height down round the
        // bottom and up the left side to it.
        let c = ((top - middle) / (1.2 * fill).max(1e-6)).clamp(-1.0, 1.0);
        let reach = c.signum() * c.abs().powf(1.0 / ROUND_POWER).asin();
        let angle = reach - v * (std::f64::consts::PI + 2.0 * reach);
        let (x, y) = round_point(angle, 2.15 * fill, 1.2 * fill);
        DVec3::new(x, middle + y, z)
    });
    for (p, n) in body.positions.iter().zip(body.normals.iter_mut()) {
        let out = DVec3::new(f64::from(p[0]), f64::from(p[1]) - middle, 0.0);
        if DVec3::from(n.map(f64::from)).dot(out) < 0.0 {
            *n = n.map(|c| -c);
        }
    }
    super::airliner_skin::wound_to_normals(body)
}

/// Where the wing's underside is at `s` out and `z` along, roughly.
pub(super) fn under_wing(s: f64) -> f64 {
    WING_Y + s * DIHEDRAL.to_radians().tan() - 0.35
}

/// A wheel of `radius` and `width` on an axle along X at `at`.
pub(super) fn wheel(at: DVec3, radius: f64, width: f64) -> Body {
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

/// The wing's light grey, a little darker than the body's white.
pub(super) const WING_GREY: Color3 = Color3::new(0.78, 0.79, 0.8);

/// The airliner, standing on its gear: its shape and its outside detail
/// (windscreen, windows, doors, gear, engines, flap fairings, lights)
/// and its cabin.
pub fn airliner() -> Fixture {
    airliner_with(false)
}

/// The airliner, its front door on the left open with `door_open`.
pub(super) fn airliner_with(door_open: bool) -> Fixture {
    let mut parts = Vec::new();
    let mut add = |name: &'static str, body: Body, color: Color3| {
        put(
            &mut parts,
            Part::new(name, in_units(body), Material::SmoothPlastic, color),
        )
    };
    add("Airliner", fuselage(door_open), WHITE);
    add("AirlinerBelly", belly(), BELLY);
    add("Airliner", fin(), WHITE);
    for side in [-1.0, 1.0] {
        add("AirlinerWings", wing(side), WING_GREY);
        add("AirlinerWings", tailplane(side), WING_GREY);
    }
    for side in [-1.0, 1.0] {
        super::airliner_engines::engine(side, &mut parts);
    }
    super::airliner_gear::gear(&mut parts);
    super::airliner_skin::skin(&mut parts, door_open);
    super::airliner_skin::wings(&mut parts);
    super::airliner_skin::lights(&mut parts);
    super::cabin_build::cabin_parts(&mut parts, door_open);
    super::cockpit::cockpit_parts(&mut parts, door_open);
    if door_open {
        for (name, body, color) in [
            ("AirlinerDoorFrame", super::airliner_door::frame(), GREY),
            ("AirlinerDoors", super::airliner_door::leaf(), WHITE),
        ] {
            put(
                &mut parts,
                Part::new(name, in_units(body), Material::SmoothPlastic, color),
            );
        }
    }
    Fixture {
        parts,
        ..Fixture::default()
    }
}
