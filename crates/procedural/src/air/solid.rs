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
use super::airliner_skin::angle_at;
use super::cabin::{BACK_WALL, FLOOR, FRONT_WALL, LINING};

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

/// `from` to `to` in even stretches of about [`STRETCH`].
fn stretches(from: f64, to: f64) -> Vec<(f64, f64)> {
    let count = ((to - from) / STRETCH).ceil().max(1.0) as usize;
    (0..count)
        .map(|k| {
            let at = |k: usize| from + (to - from) * k as f64 / count as f64;
            (at(k), at(k + 1))
        })
        .collect()
}

/// How many pieces the cabin's wall is in, round from floor to floor.
const WALL_PIECES: usize = 16;

/// The body's skin at `z`, `angle` round, and the cabin's wall inside it
/// there (brought in towards the section's middle).
fn skin_and_wall(z: f64, angle: f64) -> [DVec3; 2] {
    let (top, bottom, wide) = fuselage_at(z);
    let middle = DVec3::new(0.0, (top + bottom) / 2.0, z);
    let (x, y) = round_point(angle, wide, (top - bottom) / 2.0);
    let skin = middle + DVec3::new(x, y, 0.0);
    let out = skin - middle;
    [
        skin,
        middle + out * (1.0 - LINING / out.length().max(LINING * 2.0)),
    ]
}

/// The wall between the cockpit and the cabin, a slab on the cockpit's
/// side of it: whole, or with `open` its doorway left open (the open
/// door's leaf is solid too).
fn cockpit_wall(pieces: &mut Pieces, open: bool) {
    use super::cabin::{COCKPIT_WAY, wall_at};
    use super::cockpit::DOOR_TOP;
    let (z0, z1) = (FRONT_WALL - 0.05, FRONT_WALL);
    let (top, _, _) = fuselage_at(FRONT_WALL);
    let heights: Vec<f64> = (0..=24)
        .map(|k| FLOOR + (top - LINING - FLOOR) * k as f64 / 24.0)
        .collect();
    let mut slab = |points: Vec<(f64, f64)>| {
        if points.len() > 2 {
            hull(
                pieces,
                points
                    .iter()
                    .flat_map(|&(x, y)| [z0, z1].map(|z| DVec3::new(x, y, z))),
            );
        }
    };
    if !open {
        slab(
            heights
                .iter()
                .flat_map(|&y| {
                    let w = wall_at(FRONT_WALL, y);
                    [(-w, y), (w, y)]
                })
                .collect(),
        );
        return;
    }
    for side in [-1.0, 1.0] {
        slab(
            heights
                .iter()
                .filter(|&&y| wall_at(FRONT_WALL, y) > COCKPIT_WAY)
                .flat_map(|&y| [(side * wall_at(FRONT_WALL, y), y), (side * COCKPIT_WAY, y)])
                .collect(),
        );
    }
    let lintel = FLOOR + DOOR_TOP;
    slab(
        heights
            .iter()
            .copied()
            .chain([lintel])
            .filter(|&y| y >= lintel)
            .flat_map(|y| {
                let w = wall_at(FRONT_WALL, y).min(COCKPIT_WAY + 0.05);
                [(-w, y), (w, y)]
            })
            .collect(),
    );
    hull(
        pieces,
        (0..8).map(|k| {
            DVec3::new(
                if k & 1 == 0 {
                    COCKPIT_WAY - 0.045
                } else {
                    COCKPIT_WAY
                },
                if k & 2 == 0 { FLOOR } else { lintel },
                if k & 4 == 0 {
                    FRONT_WALL - 2.0 * COCKPIT_WAY
                } else {
                    FRONT_WALL - 0.01
                },
            )
        }),
    );
}

/// The airliner's solid pieces; with `door_open`, its front door's
/// opening on the left left open.
pub(super) fn pieces(door_open: bool) -> Pieces {
    let mut pieces = Pieces::new();
    // The nose up to the cockpit's forward wall and the tail from the cabin's
    // back wall, solid, a stretch at a time (the tip and tail end close
    // to a point, which a ring there still gives).
    let cockpit_from = NOSE + super::cockpit::FORWARD_WALL;
    for (z0, z1) in stretches(NOSE + 0.02, cockpit_from)
        .into_iter()
        .chain(stretches(BACK_WALL, TAIL - 0.02))
    {
        hull(&mut pieces, ring(z0).chain(ring(z1)));
    }
    // The cabin between, hollow: what's under its floor, and its wall
    // round from the floor on the left over the top to the floor on the
    // right, but where the open door's opening is.
    let (open_from, open_to) = if door_open {
        super::airliner_door::opening()
    } else {
        (BACK_WALL, BACK_WALL)
    };
    // The cockpit, hollow as the cabin is, then the cabin.
    let mut cabin: Vec<((f64, f64), bool)> = stretches(cockpit_from, FRONT_WALL)
        .into_iter()
        .map(|s| (s, false))
        .collect();
    for (from, to) in [
        (FRONT_WALL, open_from),
        (open_from, open_to),
        (open_to, BACK_WALL),
    ] {
        if to - from > 1e-6 {
            cabin.extend(
                stretches(from, to)
                    .into_iter()
                    .map(|s| (s, from == open_from)),
            );
        }
    }
    let pi = std::f64::consts::PI;
    for ((z0, z1), round_door) in cabin {
        let below: Vec<DVec3> = [z0, z1]
            .into_iter()
            .flat_map(|z| {
                let floor = angle_at(z, FLOOR, 1.0);
                (0..=16).map(move |k| {
                    // From the floor on the right round the bottom to the
                    // floor on the left.
                    let angle = floor - (pi + 2.0 * floor) * k as f64 / 16.0;
                    skin_and_wall(z, angle)[0]
                })
            })
            .collect();
        hull(&mut pieces, below);
        let ends = |z: f64| {
            let right = angle_at(z, FLOOR, 1.0);
            let left = if round_door {
                angle_at(z, super::airliner_door::TOP, -1.0)
            } else {
                angle_at(z, FLOOR, -1.0)
            };
            (right, left)
        };
        for j in 0..WALL_PIECES {
            let mut corners = Vec::new();
            for z in [z0, z1] {
                let (right, left) = ends(z);
                for k in [j, j + 1] {
                    let angle = right + (left - right) * k as f64 / WALL_PIECES as f64;
                    corners.extend(skin_and_wall(z, angle));
                }
            }
            hull(&mut pieces, corners);
        }
    }
    // The wall between the cockpit and the cabin, its doorway open while
    // the door is.
    cockpit_wall(&mut pieces, door_open);
    for (a, b) in super::cockpit_desk::cockpit_solids() {
        cuboid(&mut pieces, a, b);
    }
    // What stands in the cabin: its seats, bins, galleys and lavatories.
    for solid in super::cabin_build::cabin_pieces() {
        hull(&mut pieces, solid);
    }
    if door_open {
        hull(&mut pieces, super::airliner_door::leaf_corners());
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
