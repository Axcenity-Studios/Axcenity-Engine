//! What of the car ferry is solid, so people and vehicles can stand on
//! it and walk aboard: convex pieces (in units, its own space) for its
//! car deck, casings, the bridge deck over the cars, the lounge's walls
//! and roof, the lift houses, the railings round the open decks, every
//! stair step, and each end's ramp while it's raised. Seats, tables and
//! the wheelhouse aren't.
//!
//! A ferry's model collides as these pieces only ([`super::put`] gives
//! them to its model as a part of their own with no faces), never as one
//! hull round the whole ship.

use glam::DVec3;

use super::casings::{CASING_TOP, inner, outer, top};
use super::hull::half_beam;
use super::lounge::{BAND, DOORWAY, TWEEN, WALL};
use super::upper::{BRIDGE, CLEAR, LOUNGE, LOUNGE_IN, RAIL_HIGH};
use super::{FERRY_LENGTH, lift};
use crate::street_kit::m;

/// Where railings run and each stair step's tread, metres.
pub(super) type Walks = (Vec<(DVec3, DVec3)>, Vec<(DVec3, DVec3)>);

/// Convex pieces, each its corners in units.
pub(super) type Pieces = Vec<Vec<[f32; 3]>>;

/// How long each stretch of the car deck and casings is, metres: short
/// enough that the casings' slopes and the deck's narrowing ends follow
/// the ship's lines.
const STRETCH: f64 = 2.0;
/// How thick the car deck's solid is under its top, and a railing's.
const DECK_SOLID: f64 = 0.5;
const RAIL_SOLID: f64 = 0.06;

/// The corners `points` (metres) as one convex piece.
pub(super) fn hull(pieces: &mut Pieces, points: impl IntoIterator<Item = DVec3>) {
    pieces.push(
        points
            .into_iter()
            .map(|p| [m(p.x) as f32, m(p.y) as f32, m(p.z) as f32])
            .collect(),
    );
}

/// A box from `a` to `b` (metres, any two opposite corners).
pub(super) fn cuboid(pieces: &mut Pieces, a: DVec3, b: DVec3) {
    let (lo, hi) = (a.min(b), a.max(b));
    hull(
        pieces,
        (0..8).map(|k| {
            DVec3::new(
                if k & 1 == 0 { lo.x } else { hi.x },
                if k & 2 == 0 { lo.y } else { hi.y },
                if k & 4 == 0 { lo.z } else { hi.z },
            )
        }),
    );
}

/// A railing's solid from `a` to `b` at the deck it stands on: a thin
/// wall its height.
fn rail(pieces: &mut Pieces, a: DVec3, b: DVec3) {
    let along = (b - a).with_y(0.0).normalize_or_zero();
    let side = DVec3::new(-along.z, 0.0, along.x) * RAIL_SOLID / 2.0;
    let up = DVec3::Y * RAIL_HIGH;
    hull(
        pieces,
        [a - side, a + side, b - side, b + side]
            .into_iter()
            .flat_map(|p| [p, p + up]),
    );
}

/// The ferry's solid pieces over a car deck `deck` over its keel, with
/// its passenger deck's railings and stair steps (`walks`, as
/// `upper::Upper` has them), and the corners of each ramp that's raised (a
/// docked end's is let down out of the way).
pub(super) fn ferry(deck: f64, walks: &Walks, raised: &[Vec<DVec3>]) -> Pieces {
    let mut pieces = Pieces::new();
    let half = FERRY_LENGTH / 2.0;
    let stretches = (FERRY_LENGTH / STRETCH).round() as usize;
    for k in 0..stretches {
        let (x0, x1) = (
            -half + FERRY_LENGTH * k as f64 / stretches as f64,
            -half + FERRY_LENGTH * (k + 1) as f64 / stretches as f64,
        );
        // The car deck, as wide as the narrower end of the stretch.
        let wide = half_beam(x0.abs().max(x1.abs()));
        cuboid(
            &mut pieces,
            DVec3::new(x0, deck - DECK_SOLID, -wide),
            DVec3::new(x1, deck, wide),
        );
        // Each casing, its top following its slope.
        for s in [-1.0, 1.0] {
            hull(
                &mut pieces,
                [x0, x1].into_iter().flat_map(|x| {
                    let (zi, zo) = (s * inner(x), s * outer(x));
                    let y = deck + top(x);
                    [
                        DVec3::new(x, deck, zi),
                        DVec3::new(x, deck, zo),
                        DVec3::new(x, y, zi),
                        DVec3::new(x, y, zo),
                    ]
                }),
            );
        }
    }
    // The bridge deck over the cars, between the casings.
    let floor = deck + CASING_TOP;
    let zi = inner(0.0) + 0.05;
    cuboid(
        &mut pieces,
        DVec3::new(-BRIDGE, deck + CLEAR, -zi),
        DVec3::new(BRIDGE, floor, zi),
    );
    // The lounge: its sides, its ends round each doorway (up to the
    // window band's top over it), and its roof.
    let (lx, lz) = (LOUNGE, outer(0.0) - LOUNGE_IN);
    let ceiling = floor + TWEEN;
    let d = DOORWAY / 2.0;
    for s in [-1.0, 1.0] {
        cuboid(
            &mut pieces,
            DVec3::new(-lx, floor, s * lz),
            DVec3::new(lx, ceiling, s * (lz - WALL)),
        );
        let (xa, xb) = (s * lx, s * (lx - WALL));
        for (z0, z1) in [(-lz, -d), (d, lz)] {
            cuboid(
                &mut pieces,
                DVec3::new(xa, floor, z0),
                DVec3::new(xb, ceiling, z1),
            );
        }
        cuboid(
            &mut pieces,
            DVec3::new(xa, floor + BAND.1, -d),
            DVec3::new(xb, ceiling, d),
        );
    }
    cuboid(
        &mut pieces,
        DVec3::new(-lx - 0.3, ceiling, -lz - 0.3),
        DVec3::new(lx + 0.3, ceiling + 0.22, lz + 0.3),
    );
    for (a, b) in lift::houses(deck) {
        cuboid(&mut pieces, a, b);
    }
    for &(a, b) in &walks.0 {
        rail(&mut pieces, a, b);
    }
    // Each stair step solid down to the car deck, so feet step up them.
    for &(low, high) in walks.1.iter().filter(|(_, high)| high.y > deck + 0.01) {
        cuboid(
            &mut pieces,
            DVec3::new(low.x, deck, low.z),
            DVec3::new(high.x, high.y, high.z),
        );
    }
    for corners in raised {
        hull(&mut pieces, corners.iter().copied());
    }
    pieces
}

#[cfg(test)]
#[path = "solid_tests.rs"]
mod tests;
