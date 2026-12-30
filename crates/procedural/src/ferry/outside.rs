//! The car ferry's outside finish: what makes it read from a distance
//! as the ferries in the photos do. A heavy rubbing strake at the car
//! deck and a lighter one under it, a band of colour along the foot of
//! each white casing, a row of small windows and two doors in the dark
//! hull side under it; and, near only, the welded seams of its plates.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::FERRY_LENGTH;
use super::casings::{self, Opening, band, face_out};
use super::hull::{BOOT_TOP, half_beam, sheer, side_at};
use crate::street_kit::{m, shapes};

/// The heavy strake round the hull at the car deck: how far under the
/// sheer line its middle is, how tall it is and how far it stands out.
const STRAKE_DOWN: f64 = 0.27;
const STRAKE_TALL: f64 = 0.4;
const STRAKE_OUT: f64 = 0.4;
/// The lighter strake under it: how far under the car deck, and its
/// radius.
const LOWER_STRAKE_DOWN: f64 = 0.85;
const LOWER_STRAKE: f64 = 0.09;
/// The band of colour along each casing's foot: how tall.
const BAND_TALL: f64 = 0.42;
/// The hull side's small windows: their size, how far apart, and how
/// far either side of the middle they run.
const WINDOW: (f64, f64) = (0.4, 0.3);
const WINDOW_PITCH: f64 = 1.5;
const WINDOWS_TO: f64 = 10.0;
/// The hull side's doors: where along (either side of the middle), how
/// wide, and how far under the casing's foot their tops are.
const DOORS: [f64; 2] = [-3.5, 3.5];
const DOOR_WIDE: f64 = 0.85;
const DOOR_UNDER: f64 = 0.12;
/// How far apart the plates' upright seams are along the ship.
const SEAM_PITCH: f64 = 6.0;
/// How thick a seam's weld bead is.
pub const SEAM: f64 = 0.025;
/// How far the seams are seen from: past it the ferry's details model
/// isn't drawn (units).
pub const DETAILS_DRAWN_WITHIN: f32 = (90.0 / 0.35) as f32;

/// The finish over the ferry's hull and casings, drawn with them.
#[derive(Default)]
pub(super) struct Outside {
    /// The strakes (dark, as the hull).
    pub strakes: Body,
    /// The band of colour along the casings' feet.
    pub band: Body,
    /// The hull side's windows (glass).
    pub windows: Body,
    /// The hull side's doors (white).
    pub doors: Body,
}

/// The outside finish of a ferry whose car deck is `deck` over the keel,
/// its hull drawn through the stations `xs`.
pub(super) fn outside(deck: f64, xs: &[f64]) -> Outside {
    let mut made = Outside::default();
    for s in [-1.0, 1.0] {
        // The heavy strake: a flat-topped steel box along the hull side.
        let strake = |x: f64| {
            let y = deck + sheer(x) - STRAKE_DOWN;
            let b = half_beam(x);
            let (a, c) = (s * (b - 0.1), s * (b + STRAKE_OUT));
            [y - STRAKE_TALL / 2.0, y + STRAKE_TALL / 2.0, a, c]
        };
        band(&mut made.strakes, xs, &strake);
        // The lighter one, a half round on the side lower down.
        let y = deck - LOWER_STRAKE_DOWN;
        let points: Vec<DVec3> = xs
            .iter()
            .map(|&x| DVec3::new(m(x), m(y), m(s * (side_at(x, y) + 0.02))))
            .collect();
        shapes::add(&mut made.strakes, shapes::tube(&points, m(LOWER_STRAKE), 8));
        colour_band(&mut made.band, deck, s);
        hull_side(&mut made, deck, s);
    }
    made
}

/// The band of colour along the foot of the casing on side `s`, rising
/// with it to its point at each end.
fn colour_band(body: &mut Body, deck: f64, s: f64) {
    let xs = casings::casing_xs_whole();
    let at = |x: f64, y: f64| {
        DVec3::new(
            m(x),
            m(deck + y),
            m(casings::face_z(&xs, s, 1, x) + s * 0.015),
        )
    };
    for w in xs.windows(2) {
        let (x0, x1) = (w[0], w[1]);
        let low = |x: f64| casings::underside(x) - 0.03;
        let high = |x: f64| (casings::underside(x) + BAND_TALL).min(casings::top(x));
        let corners = [
            at(x0, low(x0)),
            at(x1, low(x1)),
            at(x1, high(x1)),
            at(x0, high(x0)),
        ];
        let mid = corners.iter().copied().sum::<DVec3>() / 4.0;
        face_out(body, &corners, mid - DVec3::Z * s);
    }
}

/// The hull side under the casing on side `s`: its row of small windows
/// and its doors, on the side's face.
fn hull_side(made: &mut Outside, deck: f64, s: f64) {
    let z = |x: f64| s * (casings::outer(x) + 0.012);
    let rect = |body: &mut Body, x: f64, wide: f64, y0: f64, y1: f64| {
        let corners = [
            DVec3::new(m(x - wide / 2.0), m(deck + y0), m(z(x))),
            DVec3::new(m(x + wide / 2.0), m(deck + y0), m(z(x))),
            DVec3::new(m(x + wide / 2.0), m(deck + y1), m(z(x))),
            DVec3::new(m(x - wide / 2.0), m(deck + y1), m(z(x))),
        ];
        let mid = corners.iter().copied().sum::<DVec3>() / 4.0;
        face_out(body, &corners, mid - DVec3::Z * s);
    };
    for &x in &DOORS {
        let top = casings::foot(x) - DOOR_UNDER;
        rect(&mut made.doors, x, DOOR_WIDE, 0.12, top);
    }
    let mut x = WINDOW_PITCH / 2.0;
    while x < WINDOWS_TO {
        for x in [-x, x] {
            let clear = DOORS.iter().all(|d| (d - x).abs() > DOOR_WIDE / 2.0 + 0.5);
            let foot = casings::foot(x);
            if clear && foot > 1.0 {
                let y = foot * 0.55;
                rect(
                    &mut made.windows,
                    x,
                    WINDOW.0,
                    y - WINDOW.1 / 2.0,
                    y + WINDOW.1 / 2.0,
                );
            }
        }
        x += WINDOW_PITCH;
    }
}

/// The plates' welded seams, light on the white casings and dark on the
/// hull: one model drawn only near (`DETAILS_DRAWN_WITHIN`).
#[derive(Default)]
pub(super) struct Seams {
    pub white: Body,
    pub dark: Body,
}

/// The seams of a ferry whose car deck is `deck` over the keel.
pub(super) fn seams(deck: f64) -> Seams {
    let mut made = Seams::default();
    let half = FERRY_LENGTH / 2.0;
    let openings = Opening::all();
    let xs = casings::casing_xs_whole();
    let bead = |body: &mut Body, points: &[DVec3]| {
        shapes::add(body, shapes::tube(points, m(SEAM), 4));
    };
    let uprights: Vec<f64> = (-5..=5).map(|k| k as f64 * SEAM_PITCH).collect();
    for s in [-1.0, 1.0] {
        let on_white =
            |x: f64, y: f64| DVec3::new(m(x), m(deck + y), m(casings::face_z(&xs, s, 1, x)));
        for &x in &uprights {
            // Up the white casing, round any opening it crosses.
            let (lo, hi) = (casings::underside(x), casings::top(x));
            let hole = openings.iter().map(|o| o.span(x)).find(|(a, b)| b > a);
            let runs = match hole {
                Some((a, b)) => vec![(lo, a), (b, hi)],
                None => vec![(lo, hi)],
            };
            for (y0, y1) in runs.into_iter().filter(|(a, b)| b - a > 0.1) {
                bead(&mut made.white, &[on_white(x, y0), on_white(x, y1)]);
            }
            // Up the dark side under it.
            if x.abs() < casings::FOOT_END {
                bead(
                    &mut made.dark,
                    &[on_white(x, 0.0), on_white(x, casings::foot(x))],
                );
            }
            // And down the hull from the strake to the water.
            let points: Vec<DVec3> = (0..=4)
                .map(|j| {
                    let y = BOOT_TOP
                        + (deck - STRAKE_DOWN - STRAKE_TALL / 2.0 - BOOT_TOP) * j as f64 / 4.0;
                    DVec3::new(m(x), m(y), m(s * side_at(x, y)))
                })
                .collect();
            bead(&mut made.dark, &points);
        }
        // A seam along the white casing just under its top.
        let along: Vec<DVec3> = xs
            .iter()
            .filter(|x| x.abs() <= half)
            .map(|&x| on_white(x, casings::top(x) - 0.45))
            .collect();
        bead(&mut made.white, &along);
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_doors_and_windows_fit_in_the_dark_side_under_the_casing() {
        for &x in &DOORS {
            assert!(casings::foot(x) - DOOR_UNDER - 0.12 > 1.25, "a door at {x}");
        }
        let made = outside(super::super::FERRY_DEPTH, &[-10.0, 0.0, 10.0]);
        assert!(!made.windows.indices.is_empty() && !made.doors.indices.is_empty());
    }

    #[test]
    fn the_details_drawn_only_near_are_few_draws() {
        let details = super::super::ferry_details();
        let triangles: usize = details.parts.iter().map(|p| p.body.indices.len() / 3).sum();
        assert_eq!(details.parts.len(), 5);
        assert!(triangles < 8_000, "{triangles}");
    }

    #[test]
    fn no_seam_runs_across_an_opening() {
        let deck = super::super::FERRY_DEPTH;
        let made = seams(deck);
        for opening in Opening::all() {
            for p in &made.white.positions {
                let p = DVec3::from(p.map(f64::from)) * 0.35;
                let (lo, hi) = opening.span(p.x);
                let y = p.y - deck;
                assert!(
                    !(y > lo + 0.05 && y < hi - 0.05),
                    "a seam at {p} crosses an opening"
                );
            }
        }
    }
}
