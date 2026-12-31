//! The four-door family sedan: our own design, sized as a mid-size sedan
//! is (4.63 m long, 1.85 m wide, 1.445 m tall on a 2.82 m wheelbase,
//! 245/45 R19 tyres), shaped after photographs of the kind (a long low
//! hood, a fast windshield, a long roof whose rear glass runs well back
//! over a short deck, a shoulder crease, full-size rear door windows)
//! without any one maker's lines.

use glam::DVec3;

use super::shell::smoothstep;
use super::{Mesh, SeatSpot, Vehicle, WheelSpot, cabin, trim, wheel};

/// Where the axles are (Z) and the wheels' middles across (X), metres.
pub const FRONT_AXLE: f64 = -1.41;
pub const REAR_AXLE: f64 = 1.41;
pub const TRACK: f64 = 0.765;
/// The tyre's radius and width.
pub const TYRE_RADIUS: f64 = 0.36;
pub const TYRE_WIDTH: f64 = 0.245;

/// The body's plan: its half width at the bumpers' height, its nose and
/// tail.
const HALF_WIDTH: f64 = 0.925;
const NOSE: f64 = -2.31;
const TAIL: f64 = 2.32;
/// The underside's height and how far in the wheel wells reach.
const FLOOR: f64 = 0.215;
/// The sills' bottom edge.
const SILL: f64 = 0.235;
/// The wheel arches: their radius and the height of their middle.
const ARCH: f64 = 0.38;
const ARCH_MIDDLE: f64 = 0.362;

/// Where the roof ends over the back glass.
const ROOF_BACK: f64 = 0.95;
/// Where the doors meet (inside the B-pillar), the rear door's trailing
/// edge, and where the side glass stops at the C-pillar.
const B_PILLAR: (f64, f64) = (-0.03, 0.05);
const DOOR_BACK: f64 = 1.0;
const GLASS_BACK: f64 = 1.33;
/// The rear door's window frame, between its glass and the quarter glass.
const DOOR_FRAME: (f64, f64) = (DOOR_BACK - 0.02, DOOR_BACK + 0.008);

/// How far round the nose (0 the middle, 1 the side) the grille reaches
/// and the headlamps start: on a station, so its edge is straight.
pub const GRILLE_HALF: f64 = 0.36;

pub mod cage_body;
pub(super) use cage_body::{
    GRILLE_FOOT, GRILLE_TOP, HEADLAMP_FOOT, HEADLAMP_TOP, SIDE_END, TAIL_LAMP_TIP,
};

/// The panels, for gaps between them.
mod panel {
    pub const HOOD: u16 = 1;
    pub const FRONT_BUMPER: u16 = 2;
    pub const FENDER: u16 = 3;
    pub const FRONT_DOOR: u16 = 4;
    pub const REAR_DOOR: u16 = 5;
    pub const QUARTER: u16 = 6;
    pub const TRUNK: u16 = 8;
    pub const ROCKER: u16 = 10;
    pub const UNDER: u16 = 11;
    pub const TRIM: u16 = 13;
    pub const GLASS_FRONT: u16 = 14;
    pub const GLASS_REAR: u16 = 15;
    pub const GLASS_SIDE_FRONT: u16 = 16;
    pub const GLASS_SIDE_REAR: u16 = 17;
    pub const HEADLAMP: u16 = 18;
    pub const TAIL_LAMP: u16 = 19;
    pub const GRILLE: u16 = 20;
    pub const INTAKE: u16 = 21;
    pub const PLATE: u16 = 22;
    pub const DIFFUSER: u16 = 23;
    pub const GLASS_QUARTER: u16 = 24;
    pub const WINDOW_CHROME: u16 = 25;
    pub const TAIL_LAMP_LID: u16 = 26;
    pub const FOG_POCKET: u16 = 27;
    pub const REAR_BUMPER: u16 = 28;
}

/// Which part of the plan a station is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Zone {
    /// Round the nose: 0 in the middle, 1 at the side.
    Front(f64),
    /// Along the side, at this Z.
    Side(f64),
    /// Round the tail: 0 in the middle, 1 at the side.
    Rear(f64),
}

fn side_half_width(z: f64) -> f64 {
    // Widest at the doors, the plan narrowing past the wheels by about 9
    // cm a side at the nose and 10 at the tail.
    let d = z - 0.05;
    let past = (d.abs() - 1.3).max(0.0) / 0.6;
    let tail = ((z - 1.6) / 0.8).max(0.0);
    // Less toward the tail, so the rear bumper's corner is about as wide
    // as the quarter over the wheel: narrower, the arch stood out past it
    // from behind.
    let narrowing = if d > 0.0 { 0.045 } else { 0.065 };
    HALF_WIDTH - 0.025 * (d / 1.8).powi(2) - narrowing * past * past - 0.01 * tail * tail
}

/// A point on the body's outside at `zone`, `v` rows up its cage (a
/// fraction between rows; see `cage_body`), with the way out there: where
/// the outside fittings sit.
pub(super) fn surface(zone: Zone, v: f64) -> (DVec3, DVec3) {
    cage_body::surface_at(zone, v)
}

/// The sedan's body shell (both halves): see `cage_body`.
pub fn body() -> Mesh {
    cage_body::body()
}

/// The cabin's lining, both sides: see `cage_body`.
pub fn lining() -> Mesh {
    cage_body::lining()
}

/// The sedan, made.
pub fn sedan() -> Vehicle {
    let mut body = body();
    body.extend(trim::sedan_trim());
    body.extend(lining());
    body.extend(cabin::sedan_cabin());
    let wheels = [
        ("FrontLeft", -TRACK, FRONT_AXLE, true),
        ("FrontRight", TRACK, FRONT_AXLE, true),
        ("BackLeft", -TRACK, REAR_AXLE, false),
        ("BackRight", TRACK, REAR_AXLE, false),
    ]
    .map(|(name, x, z, front)| WheelSpot {
        name,
        at: DVec3::new(x, TYRE_RADIUS, z),
        steers: front,
        driven: front,
        left: x < 0.0,
    })
    .to_vec();
    let seats = vec![
        SeatSpot {
            name: "DriverSeat".into(),
            at: cabin::DRIVER_HIP,
            driver: true,
            facing: 0.0,
            stand_at: None,
        },
        SeatSpot {
            name: "PassengerSeat".into(),
            at: DVec3::new(
                -cabin::DRIVER_HIP.x,
                cabin::DRIVER_HIP.y,
                cabin::DRIVER_HIP.z,
            ),
            driver: false,
            facing: 0.0,
            stand_at: None,
        },
        SeatSpot {
            name: "RearLeftSeat".into(),
            at: cabin::REAR_HIP,
            driver: false,
            facing: 0.0,
            stand_at: None,
        },
        SeatSpot {
            name: "RearMiddleSeat".into(),
            at: DVec3::new(0.0, cabin::REAR_HIP.y + 0.02, cabin::REAR_HIP.z),
            driver: false,
            facing: 0.0,
            stand_at: None,
        },
        SeatSpot {
            name: "RearRightSeat".into(),
            at: DVec3::new(-cabin::REAR_HIP.x, cabin::REAR_HIP.y, cabin::REAR_HIP.z),
            driver: false,
            facing: 0.0,
            stand_at: None,
        },
    ];
    let (steering_wheel, steering_at, steering_axis) = cabin::steering_wheel();
    Vehicle {
        name: "Sedan",
        preset: "Car",
        // 0 to 100 km/h in about 9 s, 190 km/h at most, braking at about
        // 8 m/s² (units per second, and per second squared).
        drive: vec![
            ("Torque", 22.0),
            ("MaxSpeed", 151.0),
            ("BrakeStrength", 23.0),
        ],
        body,
        wheel: wheel::wheel(TYRE_RADIUS, TYRE_WIDTH, 0.2413),
        wheel_radius: TYRE_RADIUS,
        wheel_width: TYRE_WIDTH,
        wheels,
        seats,
        steering_wheel,
        steering_at,
        steering_axis,
        lights: trim::sedan_headlights(),
        exit: DVec3::new(-1.6, 0.0, -0.35),
        mass: 1550.0,
        signs: Vec::new(),
        doors: Vec::new(),
        doorways: Vec::new(),
        scripts: Vec::new(),
        attributes: Vec::new(),
    }
}
