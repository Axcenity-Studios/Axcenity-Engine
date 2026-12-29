//! What of the airliner is solid, so people walk round it and under its
//! wings but not through it: convex pieces (metres, its own space) for
//! the body in short stretches, each wing, tailplane and the fin in a few
//! slabs, the engines and the gear. Its windows, lights and seams aren't.
//!
//! Like the ferry's, its model collides as these pieces only, never as
//! one hull round the whole plane (that would fill the space under its
//! wings).

use glam::DVec3;

use super::airliner::{
    ENGINE_RADIUS, HALF_SPAN, MAIN_GEAR, MAIN_OUT, MAIN_WHEEL, NOSE, NOSE_GEAR, NOSE_WHEEL, TAIL,
    fin_at, fuselage_at, round_point, tailplane_at, under_wing, wing_point,
};
use super::airliner_engines::engine_front;

/// Convex pieces, each its corners (metres).
pub(super) type Pieces = Vec<Vec<[f32; 3]>>;

/// The corners `points` as one convex piece.
pub(super) fn hull(pieces: &mut Pieces, points: impl IntoIterator<Item = DVec3>) {
    pieces.push(
        points
            .into_iter()
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
    );
}

/// A box from `a` to `b` (any two opposite corners).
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

/// How long each stretch of the body is, metres.
const STRETCH: f64 = 1.5;
/// How many corners round each end of a stretch.
const ROUND: usize = 16;

/// The body's section at `z`: its corners round.
fn ring(z: f64) -> impl Iterator<Item = DVec3> {
    let (top, bottom, wide) = fuselage_at(z);
    (0..ROUND).map(move |k| {
        let angle = k as f64 / ROUND as f64 * std::f64::consts::TAU;
        let (x, y) = round_point(angle, wide, (top - bottom) / 2.0);
        DVec3::new(x, (top + bottom) / 2.0 + y, z)
    })
}

/// The airliner's solid pieces.
pub(super) fn pieces() -> Pieces {
    let mut pieces = Pieces::new();
    // The body, nose to tail, a stretch at a time (its tip and tail end
    // close to a point, which a ring there still gives).
    let stretches = ((TAIL - NOSE) / STRETCH).ceil() as usize;
    for k in 0..stretches {
        let z0 = NOSE + 0.02 + (TAIL - NOSE - 0.04) * k as f64 / stretches as f64;
        let z1 = NOSE + 0.02 + (TAIL - NOSE - 0.04) * (k + 1) as f64 / stretches as f64;
        hull(&mut pieces, ring(z0).chain(ring(z1)));
    }
    for side in [-1.0, 1.0] {
        // Each wing in slabs from the body out, its chord's corners top
        // and bottom at each end.
        let spans = [1.2, 4.0, 6.3, 10.0, 14.0, HALF_SPAN];
        for pair in spans.windows(2) {
            hull(
                &mut pieces,
                pair.iter().flat_map(|&s| {
                    [0.0, 0.3, 1.0]
                        .into_iter()
                        .flat_map(move |x| [true, false].map(|top| wing_point(side, s, x, top)))
                }),
            );
        }
        // Each tailplane as one slab.
        hull(
            &mut pieces,
            [0.0, 1.0].into_iter().flat_map(|u| {
                let (lead, chord, up) = tailplane_at(side, u);
                [0.0, chord]
                    .into_iter()
                    .flat_map(move |back| [-0.15, 0.15].map(|t| lead + DVec3::Z * back + up * t))
            }),
        );
        // Each engine: a round can from its intake to its exhaust.
        let front = engine_front(side);
        hull(
            &mut pieces,
            [0.0, 4.2].into_iter().flat_map(|back| {
                (0..12).map(move |k| {
                    let a = k as f64 / 12.0 * std::f64::consts::TAU;
                    front + DVec3::new(a.cos(), a.sin(), 0.0) * ENGINE_RADIUS + DVec3::Z * back
                })
            }),
        );
        // The main gear: its wheels and its leg up to the wing.
        let x = side * MAIN_OUT;
        cuboid(
            &mut pieces,
            DVec3::new(x - 0.7, 0.0, MAIN_GEAR - 0.6),
            DVec3::new(x + 0.7, 2.0 * MAIN_WHEEL, MAIN_GEAR + 0.6),
        );
        cuboid(
            &mut pieces,
            DVec3::new(x - 0.12, MAIN_WHEEL, MAIN_GEAR - 0.12),
            DVec3::new(x + 0.12, under_wing(MAIN_OUT), MAIN_GEAR + 0.12),
        );
    }
    // The fin, in two slabs.
    for pair in [[0.0, 0.4], [0.4, 1.0]] {
        hull(
            &mut pieces,
            pair.into_iter().flat_map(|u| {
                let (lead, chord, thick) = fin_at(u);
                let half = thick * chord / 2.0;
                [0.0, chord].into_iter().flat_map(move |back| {
                    [-half.max(0.05), half.max(0.05)].map(|t| lead + DVec3::Z * back + DVec3::X * t)
                })
            }),
        );
    }
    // The nose gear: its wheels and its leg up into the body.
    cuboid(
        &mut pieces,
        DVec3::new(-0.5, 0.0, NOSE_GEAR - 0.4),
        DVec3::new(0.5, 2.0 * NOSE_WHEEL, NOSE_GEAR + 0.4),
    );
    let (_, bottom, _) = fuselage_at(NOSE_GEAR);
    cuboid(
        &mut pieces,
        DVec3::new(-0.1, NOSE_WHEEL, NOSE_GEAR - 0.1),
        DVec3::new(0.1, bottom + 0.1, NOSE_GEAR + 0.1),
    );
    pieces
}
