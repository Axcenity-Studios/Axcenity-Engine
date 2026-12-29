//! What's on the car ferry's car deck: two lanes marked down its middle
//! with a walkway each side along the casings, tie-down points in rows for
//! lashing trucks, lamps down the casings' insides and a handrail along
//! them.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::casings::{CASING_TOP, FOOT_END, inner};
use super::lift::LIFT_X;
use super::upper::{BRIDGE, STAIR_STEEP};
use crate::street_kit::{m, shapes};

/// How wide each lane is (two, either side of the middle line).
pub(super) const LANE: f64 = 3.6;
/// How far along either side of the middle the markings run.
const MARKED: f64 = 27.0;
/// The tie-down points: how far apart along, and across which lines.
const TIE_PITCH: f64 = 2.5;
const TIE_LINES: [f64; 4] = [-2.7, -0.9, 0.9, 2.7];
/// The lamps down each casing's inside: how high and how far apart.
const LAMP_UP: f64 = 3.4;
const LAMP_PITCH: f64 = 6.0;
/// The handrail along each casing's inside: its height.
const HANDRAIL_UP: f64 = 1.0;

/// What the car deck's fittings are made of.
#[derive(Default)]
pub(super) struct DeckFittings {
    pub paint: Body,
    pub walkway_paint: Body,
    pub ties: Body,
    pub lamps: Body,
    pub handrails: Body,
}

fn block(body: &mut Body, a: [f64; 3], b: [f64; 3]) {
    shapes::add(body, shapes::mbox(a, b, 0.0, false));
}

/// The fittings on a car deck `deck` over the keel.
pub(super) fn deck_fittings(deck: f64) -> DeckFittings {
    let mut made = DeckFittings::default();
    let y = deck + 0.005;
    // The lanes' edges, solid; the middle line dashed.
    for z in [-LANE, LANE] {
        block(
            &mut made.paint,
            [-MARKED, deck, z - 0.06],
            [MARKED, y, z + 0.06],
        );
        // The walkway beyond each edge, yellow.
        let s = z.signum();
        let (a, b) = (s * (LANE + 0.12), s * (inner(0.0) - 0.05));
        block(
            &mut made.walkway_paint,
            [-MARKED, deck, a.min(b)],
            [MARKED, deck + 0.003, a.max(b)],
        );
    }
    let mut x = -MARKED;
    while x + 2.0 <= MARKED {
        block(&mut made.paint, [x, deck, -0.06], [x + 2.0, y, 0.06]);
        x += 4.0;
    }
    // Tie-down points: low round pockets in rows down the lanes.
    let mut x = -MARKED + 1.0;
    while x <= MARKED - 1.0 {
        for z in TIE_LINES {
            let p = DVec3::new(x, deck, z) / 0.35;
            shapes::add(
                &mut made.ties,
                shapes::tube(&[p, p + DVec3::Y * m(0.025)], m(0.11), 8),
            );
        }
        x += TIE_PITCH;
    }
    // Lamps and a handrail down each casing's inside.
    let reach = FOOT_END - 1.0;
    for s in [-1.0, 1.0] {
        let z = s * inner(0.0);
        let mut x = -reach;
        while x <= reach + 1e-6 {
            // None over the stair, where it would meet a head.
            let over_stair = (s * x) > BRIDGE - 0.5 && (s * x) < BRIDGE + 7.0;
            if over_stair {
                x += LAMP_PITCH;
                continue;
            }
            let (z0, z1) = (z, z - s * 0.12);
            block(
                &mut made.lamps,
                [x - 0.5, deck + LAMP_UP, z0.min(z1)],
                [x + 0.5, deck + LAMP_UP + 0.12, z0.max(z1)],
            );
            x += LAMP_PITCH;
        }
        // Along the wall, but for where the lift's doors and the stair's
        // foot stand (on this side, the lift toward -X·s, the stair toward
        // +X·s).
        let lift = (-s * LIFT_X - 0.75, -s * LIFT_X + 0.75);
        let run = BRIDGE + CASING_TOP / STAIR_STEEP.to_radians().tan();
        let (s0, s1) = (s * (BRIDGE - 0.1), s * (run + 0.1));
        let gaps = [
            (lift.0.min(lift.1), lift.0.max(lift.1)),
            (s0.min(s1), s0.max(s1)),
        ];
        let rail_z = z - s * 0.08;
        let mut pieces = vec![(-reach, reach)];
        for (g0, g1) in gaps {
            pieces = pieces
                .into_iter()
                .flat_map(|(a, b): (f64, f64)| [(a, b.min(g0)), (a.max(g1), b)])
                .filter(|(a, b)| b - a > 0.3)
                .collect();
        }
        for (a, b) in pieces {
            let at = |x: f64, z: f64| DVec3::new(x, deck + HANDRAIL_UP, z) / 0.35;
            shapes::add(
                &mut made.handrails,
                shapes::tube(&[at(a, rail_z), at(b, rail_z)], m(0.025), 8),
            );
            let brackets = ((b - a) / 2.0).ceil().max(1.0) as usize;
            for k in 0..=brackets {
                let x = a + (b - a) * k as f64 / brackets as f64;
                shapes::add(
                    &mut made.handrails,
                    shapes::tube(&[at(x, rail_z), at(x, z)], m(0.02), 6),
                );
            }
        }
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_lanes_fit_between_the_casings_with_a_walkway_beside_each() {
        let walkway = inner(0.0) - LANE;
        assert!(walkway > 1.0, "{walkway}");
        const { assert!(LANE > 2.55 + 0.6, "a truck and room either side") };
    }
}
