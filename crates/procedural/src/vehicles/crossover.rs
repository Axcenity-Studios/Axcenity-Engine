//! The crossover SUV: our own design on the hatchback's body made taller,
//! with the sedan's cabin and seats, lifted to a crossover's ride height
//! on larger wheels and drawn in to its own 2.68 m wheelbase (about 4.55
//! m long and 1.66 m tall), shaped after photographs of the kind and with
//! no maker's lines, badge or name. So far only its bare body (no panels,
//! lamps or glass), for its shape's review; not yet in Insert ▸ Vehicle.

use glam::DVec3;

use super::proportions::{self, Proportions};
use super::sedan::cage_body::{self, CROSSOVER_LIFT, CROSSOVER_TYRE_RADIUS};
use super::sedan::{self, TYRE_WIDTH};
use super::{Vehicle, cabin, trim, wheel};

/// The rim's radius: an 18-inch wheel.
const RIM: f64 = 0.2286;
/// The tyre's width: a compact crossover's 235 mm.
const CROSSOVER_TYRE_WIDTH: f64 = TYRE_WIDTH - 0.01;

/// How far in from the sedan's track its wheels stand: on the sedan's
/// track its tyres stood out past the arches' lips at the higher body's
/// arches (the lip covers a tyre's outer face). With the narrower tyre
/// the outer face is 3 cm further in, the inner still clear of the
/// wheel well's inside wall.
const WHEEL_IN: f64 = 0.02;

/// Its own size: a compact crossover's wheelbase, on the body's own
/// height, lifted to its ride height.
pub const PROPORTIONS: Proportions = Proportions {
    axles: (sedan::FRONT_AXLE, sedan::REAR_AXLE),
    arch_reach: 0.6,
    wheelbase: 2.68,
    height: None,
    height_from: 0.9,
    lift: CROSSOVER_LIFT,
};

/// The crossover, made: its bare body for now, the sedan's cabin, seats
/// and steering, on its own wheels at its own size.
pub fn crossover() -> Vehicle {
    let mut body = cage_body::crossover_bare_body();
    body.extend(cabin::sedan_cabin());
    let mut vehicle = sedan::sedan();
    for spot in &mut vehicle.wheels {
        let x = spot.at.x.signum() * (spot.at.x.abs() - WHEEL_IN);
        spot.at = DVec3::new(x, CROSSOVER_TYRE_RADIUS, spot.at.z);
    }
    let mut crossover = Vehicle {
        name: "Crossover",
        body,
        wheel: wheel::wheel(CROSSOVER_TYRE_RADIUS, CROSSOVER_TYRE_WIDTH, RIM),
        wheel_radius: CROSSOVER_TYRE_RADIUS,
        wheel_width: CROSSOVER_TYRE_WIDTH,
        lights: trim::low_beams(cage_body::hatchback_headlamp()),
        mass: 1550.0,
        ..vehicle
    };
    proportions::apply(&mut crossover, &PROPORTIONS);
    crossover
}
