//! A lift at each end of the car ferry, so a passenger in a wheelchair can
//! get from the car deck to the lounge: its shaft inside a casing, its
//! doors on the casing's inside at the car deck, and a house on the
//! casing's top whose doors face along the ship onto the open deck, a
//! level way from there to the lounge's doorway. The ship is the same
//! turned end for end, so the second lift is the first turned half round.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::casings::{CASING_TOP, inner};
use super::looks::{self, Sign};
use crate::street_kit::shapes;

/// How far along from the middle the lift stands (past the bridge's end,
/// beside the casing's walkway), and its car's inside: along, across.
pub(super) const LIFT_X: f64 = 11.0;
pub(super) const CAR: (f64, f64) = (1.1, 1.4);
/// The shaft's walls, the doors' width and height, and the house's
/// height over the passenger deck.
const SHAFT_WALL: f64 = 0.15;
const DOOR: (f64, f64) = (0.9, 2.1);
const HOUSE_TALL: f64 = 2.5;
/// How far in from the casing's inside face the shaft starts, clear of
/// the walkway's railing along the casing's top edge.
const SHAFT_IN: f64 = 0.2;

#[derive(Default)]
pub(super) struct Lifts {
    pub houses: Body,
    pub doors: Body,
    pub frames: Body,
    pub signs: Body,
    /// The signs' faces: a lift and a wheelchair ([`looks::Sign::Lift`]).
    pub pictograms: Body,
    /// Each lift's top door: its middle on the passenger deck (metres)
    /// and the way it faces.
    pub top_doors: Vec<(DVec3, DVec3)>,
}

fn block(body: &mut Body, a: DVec3, b: DVec3) {
    shapes::add(
        body,
        shapes::mbox(a.min(b).to_array(), a.max(b).to_array(), 0.0, false),
    );
}

/// Where the shaft's inside is, for the lift on side +Z at -X (the other
/// is it turned half round): along, across (low, high), metres.
pub(super) fn shaft() -> ((f64, f64), (f64, f64)) {
    let z0 = inner(0.0) + SHAFT_IN + SHAFT_WALL;
    (
        (-LIFT_X - CAR.0 / 2.0, -LIFT_X + CAR.0 / 2.0),
        (z0, z0 + CAR.1),
    )
}

/// Each lift's house on the casing's top over a car deck `deck` over the
/// keel: its low and high corners (metres), roof and all.
pub(super) fn houses(deck: f64) -> [(DVec3, DVec3); 2] {
    let floor = deck + CASING_TOP;
    let ((x0, x1), (z0, z1)) = shaft();
    let w = SHAFT_WALL + 0.1;
    let tall = HOUSE_TALL + 0.15;
    [1.0, -1.0].map(|turn: f64| {
        let (a, b) = (
            DVec3::new(x0 - w, floor, z0 - w) * DVec3::new(turn, 1.0, turn),
            DVec3::new(x1 + w, floor + tall, z1 + w) * DVec3::new(turn, 1.0, turn),
        );
        (a.min(b), a.max(b))
    })
}

/// The lifts over a car deck `deck` over the keel.
pub(super) fn lifts(deck: f64) -> Lifts {
    let mut made = Lifts::default();
    let floor = deck + CASING_TOP;
    let ((x0, x1), (z0, z1)) = shaft();
    for turn in [1.0, -1.0] {
        // Turned half round about the upright through the middle.
        let at = |x: f64, y: f64, z: f64| DVec3::new(x * turn, y, z * turn);
        let w = SHAFT_WALL;
        // The house on the casing's top, over the shaft.
        let lo = at(x0 - w, floor, z0 - w);
        let hi = at(x1 + w, floor + HOUSE_TALL, z1 + w);
        block(&mut made.houses, lo, hi);
        block(
            &mut made.houses,
            at(x0 - w - 0.1, floor + HOUSE_TALL, z0 - w - 0.1),
            at(x1 + w + 0.1, floor + HOUSE_TALL + 0.15, z1 + w + 0.1),
        );
        // Its doors face along the ship toward the lounge (+X here), on a
        // frame, a sign over them.
        let mid_z = (z0 + z1) / 2.0;
        let face = x1 + w;
        door(&mut made, &at, (face, mid_z), floor, true);
        made.top_doors
            .push((at(face, floor, mid_z), DVec3::X * turn));
        // The doors at the car deck, on the casing's inside face.
        let mid_x = (x0 + x1) / 2.0;
        door(&mut made, &at, (mid_x, inner(mid_x)), deck, false);
    }
    made
}

/// A pair of closed lift doors with their frame, a call button and a
/// blue sign over them, in a wall at `(x, z)` that faces +X
/// (`along`) or -Z (the casing's inside face on the +Z side).
fn door(
    made: &mut Lifts,
    at: &dyn Fn(f64, f64, f64) -> DVec3,
    (x, z): (f64, f64),
    floor: f64,
    along: bool,
) {
    let (half, tall) = (DOOR.0 / 2.0, DOOR.1);
    // A point `out` off the wall, `side` along it, `up` over the floor.
    let p = |out: f64, side: f64, up: f64| {
        if along {
            at(x + out, floor + up, z + side)
        } else {
            at(x + side, floor + up, z - out)
        }
    };
    for s in [-1.0, 1.0] {
        // Each leaf, a hair apart in the middle.
        block(
            &mut made.doors,
            p(0.0, s * 0.005, 0.0),
            p(0.03, s * half, tall),
        );
        // The frame's sides.
        block(
            &mut made.frames,
            p(0.0, s * half, 0.0),
            p(0.06, s * (half + 0.08), tall + 0.08),
        );
    }
    block(
        &mut made.frames,
        p(0.0, -half - 0.08, tall),
        p(0.06, half + 0.08, tall + 0.08),
    );
    // The call button beside it, and the sign over it.
    block(
        &mut made.frames,
        p(0.0, half + 0.2, 1.0),
        p(0.03, half + 0.32, 1.2),
    );
    block(
        &mut made.signs,
        p(0.0, -0.32, tall + 0.14),
        p(0.02, 0.32, tall + 0.46),
    );
    let normal = (p(1.0, 0.0, 0.0) - p(0.0, 0.0, 0.0)).normalize();
    looks::sign(
        &mut made.pictograms,
        Sign::Lift,
        p(0.022, 0.0, tall + 0.3),
        normal,
        0.6,
        0.3,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ferry::lounge::{CHAIR, CHAIR_WAY};
    use crate::ferry::upper::BRIDGE;

    #[test]
    fn a_wheelchair_fits_the_lift_and_rolls_level_from_it_to_the_lounge() {
        let ((x0, x1), (z0, z1)) = shaft();
        let (along, across) = (x1 - x0, z1 - z0);
        // A wheelchair's space fits in the car, either way round.
        assert!((across >= CHAIR.0 && along >= CHAIR.1) || (along >= CHAIR.0 && across >= CHAIR.1));
        // Its door is wide enough to roll through.
        assert!(DOOR.0 >= CHAIR_WAY);
        // The shaft stands in the casing, past the bridge's end, so its
        // car deck doors open onto the walkway and its top doors onto the
        // casing's top beside the open deck, the railing along the
        // casing's inside edge outside it.
        assert!(x1 < -BRIDGE && z0 - SHAFT_WALL > inner(0.0) + 0.1);
        let lifts = lifts(4.0);
        assert_eq!(lifts.top_doors.len(), 2);
        for (at, facing) in &lifts.top_doors {
            assert!(
                (at.y - (4.0 + CASING_TOP)).abs() < 1e-9,
                "on the passenger deck"
            );
            // Facing the lounge, along the ship toward the middle.
            assert!(facing.x * at.x < 0.0);
        }
    }
}
