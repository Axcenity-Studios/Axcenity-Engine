//! The five-door hatchback: our own design on the sedan's body and cabin,
//! drawn in to its own 2.65 m wheelbase (4.37 m long, 1.455 m tall),
//! shaped after photographs of the kind (a short upright nose with
//! a clear corner under each headlamp, a roof highest over the front seats
//! falling gently to a near-upright tailgate, a broad last pillar), with
//! larger wheels for its size, as the photographs' are, and no maker's
//! lines, badge or name.

use glam::DVec3;

use super::proportions::{self, Proportions};
use super::sedan::cage_body::{self, HATCH_TYRE_RADIUS};
use super::sedan::{self, TYRE_WIDTH};
use super::{Vehicle, cabin, trim, wheel};

/// The rim's radius: a 20-inch wheel.
const RIM: f64 = 0.254;

/// Its own size: a compact's wheelbase, shorter than the sedan's body it's
/// drawn on, and its height to the roof.
pub const PROPORTIONS: Proportions = Proportions {
    axles: (sedan::FRONT_AXLE, sedan::REAR_AXLE),
    arch_reach: 0.55,
    wheelbase: 2.65,
    height: Some(1.455),
    height_from: 0.9,
    lift: 0.0,
};

/// The hatchback, made: the sedan's cabin, seats and steering in its own
/// body on its own wheels, at its own size.
pub fn hatchback() -> Vehicle {
    let mut body = cage_body::hatchback_body();
    body.extend(cabin::sedan_cabin());
    let mut vehicle = sedan::sedan();
    for spot in &mut vehicle.wheels {
        spot.at = DVec3::new(spot.at.x, HATCH_TYRE_RADIUS, spot.at.z);
    }
    let mut hatchback = Vehicle {
        name: "Hatchback",
        // 0 to 100 km/h in about 10 s, 185 km/h at most, braking at about
        // 8 m/s² (units per second, and per second squared).
        drive: vec![
            ("Torque", 20.0),
            ("MaxSpeed", 147.0),
            ("BrakeStrength", 23.0),
        ],
        body,
        wheel: wheel::wheel(HATCH_TYRE_RADIUS, TYRE_WIDTH, RIM),
        wheel_radius: HATCH_TYRE_RADIUS,
        lights: trim::low_beams(cage_body::hatchback_headlamp()),
        mass: 1350.0,
        ..vehicle
    };
    proportions::apply(&mut hatchback, &PROPORTIONS);
    hatchback
}
