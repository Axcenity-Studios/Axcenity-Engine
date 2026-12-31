//! The sedan's body as a control cage (see `vehicles::cage`): 30 stations
//! nose to tail by 17 rows from the middle underneath to the middle of the
//! roof, with its feature lines creased.
//!
//! Rows, at the side (and what the same row is round the nose and tail):
//! 0-2 under the floor; 3 the sill's lower edge (the bumpers' lower
//! edge); 4 the rocker; 5 the lower character line (the bumpers' most
//! forward line); 6 the hollow above it; 7 the shoulder crease (the top of
//! the lamps); 8 the upper door; 9 the belt's edge; 10 the glass's foot
//! (the bonnet's and boot lid's leading edge); 11-13 up the side glass to
//! the roof rail; 14-16 over the roof to its middle.

use glam::{DVec2, DVec3};

use std::sync::OnceLock;

use super::super::cage::{Cage, Surface};
use super::super::shell::{self, Grid, Region, curve, skin};
use super::super::{Look, Mesh};

mod crossover;
mod hatch;
use super::{
    ARCH, ARCH_MIDDLE, B_PILLAR, DOOR_BACK, DOOR_FRAME, FLOOR, FRONT_AXLE, GLASS_BACK, GRILLE_HALF,
    HALF_WIDTH, NOSE, REAR_AXLE, ROOF_BACK, SILL, TAIL, Zone, panel, side_half_width, smoothstep,
};

/// Where the windscreen meets the bonnet.
const COWL: f64 = -1.18;

/// The sedan's beltline along the car (over the front wheels, the wing's
/// top), which the sedan's panels and windows follow.
fn belt(z: f64) -> f64 {
    SEDAN.belt(z)
}

/// What sets one body on this platform apart from another: its top's
/// line (bonnet, windscreen, roof, rear glass and boot lid or hatch), the
/// greenhouse's, and the tail. The nose, sides, wheels and doors are
/// shared.
pub struct Shape {
    /// The beltline along the car, (Z, height).
    belt: &'static [(f64, f64)],
    /// The height of the middle of the top along the car, (Z, height).
    top: &'static [(f64, f64)],
    /// The top of the side glass at the side (the A-pillar, the roof
    /// rail, the last pillar), from the windscreen's foot back to where
    /// it meets the belt.
    glass_top: &'static [(f64, f64)],
    /// How far out the greenhouse's foot is along the car.
    glass_foot: &'static [(f64, f64)],
    /// Where the side ends before the tail, the tail's middle, and the
    /// side's stations from the rear door's back edge to its end.
    rear_end: f64,
    tail: f64,
    rear_stations: &'static [f64],
    /// Round the tail, rows 3 to 10 (see `REAR_FACE`), how far the
    /// underside rises under it, how square its plan's corners are, and
    /// how its lid's columns round over (see `face_column`).
    rear_face: [DVec2; 8],
    rear_kick: f64,
    rear_squareness: f64,
    rear_round: f64,
    rear_lip: [f64; 3],
    /// Where along the side, behind the glass, the belt's edge starts to
    /// rise to the deck's, and how far it has risen by the tail's corner.
    deck_rise: (f64, f64),
    /// A side station (one of `rear_stations`) where the roof ends in a
    /// crisp edge over the back glass, as a hatchback's spoiler does.
    roof_edge: Option<f64>,
    /// How far the side glass leans in from its foot to the roof rail
    /// (over a full height of glass).
    tumblehome: f64,
    /// A hatchback's nose and back, each its own patch of the cage (see
    /// [`hatch`]), or none for the nose and tail round the side's ends.
    ends: Option<&'static hatch::Ends>,
    /// The shoulder line's ends, (Z, height).
    shoulder: (DVec2, DVec2),
    /// The wheel arches round the wheels.
    arch: Arch,
}

/// A wheel arch: its radius, the height of its middle (the wheel's), how
/// far its lip flares out over the wheel, and the radius of the round
/// corner where its edge meets the sill (`None`: round all the way down
/// from its middle; a smaller one drops straight from the middle first).
#[derive(Clone, Copy, Debug)]
pub struct Arch {
    pub radius: f64,
    pub middle: f64,
    pub flare: f64,
    pub corner: Option<f64>,
}

impl Arch {
    /// The round corner's radius down to `foot`.
    fn corner_to(&self, foot: f64) -> f64 {
        let most = (self.middle - foot).max(0.0);
        self.corner.map_or(most, |c| c.min(most))
    }

    /// How far from its axle the arch reaches along the sill.
    pub fn reach(&self) -> f64 {
        self.radius + self.corner_to(SILL)
    }
}

/// The four-door sedan.
pub const SEDAN: Shape = Shape {
    belt: &[
        (-1.84, 0.775),
        (-1.60, 0.845),
        (-1.41, 0.885),
        (-1.0, 0.915),
        (-0.84, 0.92),
        (0.0, 0.928),
        (0.5, 0.945),
        (1.0, 0.975),
        (1.4, 1.0),
        (1.8, 1.03),
        (2.2, 1.045),
    ],
    top: &[
        (-1.84, 0.89),
        (-1.60, 0.945),
        (-1.40, 0.978),
        (-1.26, 0.995),
        (COWL, 1.005),
        (-1.0, 1.05),
        (-0.80, 1.13),
        (-0.62, 1.215),
        (-0.44, 1.31),
        (-0.26, 1.39),
        (-0.05, 1.435),
        (0.20, 1.446),
        (0.50, 1.44),
        (0.80, 1.42),
        (1.05, 1.38),
        (1.28, 1.31),
        (1.45, 1.235),
        (1.58, 1.16),
        (1.70, 1.112),
        (1.85, 1.098),
        (2.1, 1.095),
    ],
    glass_top: &[
        (-1.01, 0.93),
        (-0.76, 1.085),
        (-0.52, 1.215),
        (-0.30, 1.318),
        (-0.08, 1.372),
        (0.20, 1.398),
        (0.60, 1.396),
        (0.95, 1.362),
        (1.06, 1.335),
        (1.15, 1.275),
        (1.23, 1.17),
        (1.29, 1.06),
        (1.33, 1.0),
    ],
    glass_foot: &[
        (COWL, 0.73),
        (-0.95, 0.79),
        (-0.30, 0.802),
        (0.60, 0.80),
        // Tucked in toward the side glass's tip, under the pillar.
        (1.0, 0.792),
        (1.30, 0.765),
        (1.68, 0.73),
        (1.95, 0.69),
    ],
    rear_end: REAR_END,
    tail: TAIL,
    rear_stations: &[0.95, 1.15, 1.30, 1.45, 1.58, 1.71],
    rear_face: REAR_FACE,
    rear_kick: REAR_KICK,
    rear_squareness: REAR_SQUARENESS,
    rear_round: 2.0,
    rear_lip: [0.004, 0.008, 0.012],
    deck_rise: (1.35, 0.05),
    roof_edge: None,
    tumblehome: 0.16,
    ends: None,
    shoulder: SHOULDER,
    arch: Arch {
        radius: ARCH,
        middle: ARCH_MIDDLE,
        flare: FLARE,
        corner: None,
    },
};

/// The five-door hatchback on the same nose, doors and wheelbase: the
/// roof runs on nearly level past the rear doors to a short spoiler, the
/// hatch's glass falls steeply from it to a short tail that stands nearly
/// upright, 19 cm shorter than the sedan's (4.44 m long). The beltline
/// stays lower than the sedan's at the back, so the side glass is taller
/// and runs back past the rear wheel's middle.
pub const HATCHBACK: Shape = Shape {
    belt: &[
        (-1.84, 0.84),
        (-1.60, 0.87),
        (-1.41, 0.89),
        (-1.0, 0.915),
        (-0.84, 0.92),
        (0.0, 0.93),
        (0.5, 0.945),
        (1.0, 0.97),
        (1.4, 0.99),
        (1.66, 1.0),
        (1.86, 0.985),
        (2.2, 0.96),
    ],
    // A bonnet nearly level back to the windscreen's foot, the glass
    // rising from there at about 30°; the roof highest over the front
    // seats, falling gently to the back.
    top: &[
        (-1.84, 0.905),
        (-1.40, 0.952),
        (-1.05, 0.99),
        (-0.85, 1.105),
        (-0.65, 1.22),
        (-0.44, 1.335),
        (-0.26, 1.40),
        (-0.05, 1.452),
        (0.15, 1.465),
        (0.45, 1.462),
        (0.80, 1.452),
        (1.10, 1.44),
        (1.35, 1.428),
        (1.55, 1.418),
        (1.69, 1.412),
        (1.76, 1.409),
    ],
    glass_top: &[
        (-1.01, 0.93),
        (-0.76, 1.085),
        (-0.52, 1.215),
        (-0.30, 1.315),
        (-0.08, 1.375),
        (0.20, 1.405),
        (0.60, 1.402),
        (1.00, 1.39),
        (1.35, 1.372),
        (1.55, 1.362),
        (1.69, 1.355),
        (1.80, 1.347),
    ],
    // The glass's foot draws in over the tail, so in plan the
    // greenhouse narrows to the hatch over broad shoulders.
    glass_foot: &[
        (-1.05, 0.73),
        (-0.95, 0.79),
        (-0.30, 0.802),
        (0.60, 0.80),
        (1.30, 0.788),
        (1.55, 0.775),
        (1.72, 0.75),
        (1.86, 0.73),
    ],
    rear_end: hatch::ENDS.back.side_end,
    tail: 2.085,
    rear_stations: &[0.95, 1.15, 1.30, 1.45],
    rear_face: [
        DVec2::new(-0.07, 0.30),
        DVec2::new(-0.02, 0.37),
        DVec2::new(0.0, 0.55),
        DVec2::new(-0.012, 0.60),
        DVec2::new(-0.03, 0.65),
        DVec2::new(-0.05, 0.84),
        DVec2::new(-0.075, 0.95),
        DVec2::new(-0.12, 1.0),
    ],
    rear_kick: 0.08,
    rear_squareness: 1.5,
    rear_round: 1.0,
    rear_lip: [0.03, 0.07, 0.12],
    deck_rise: (1.75, 0.0),
    roof_edge: None,
    // From behind the side glass stands nearly upright, so the roof is
    // most of the body's width.
    tumblehome: 0.07,
    ends: Some(&hatch::ENDS),
    // A little higher at the front than the sedan's, clear over the
    // larger front wheel's arch.
    shoulder: (DVec2::new(-1.75, 0.845), DVec2::new(1.85, 0.90)),
    // Round the larger wheels, close round the tyre.
    arch: Arch {
        radius: HATCH_TYRE_RADIUS + 0.01,
        middle: HATCH_TYRE_RADIUS,
        // Barely: flared as the sedan's, the lip stood out past the nose's
        // corner seen from straight ahead.
        flare: 0.003,
        // Its edge drops nearly straight to the sill behind the wheel, as
        // the photographs' do: the sedan's broad round corner there read
        // as a hook.
        corner: Some(0.04),
    },
};

/// The crossover: the hatchback's body made taller (its nose, bonnet,
/// belt and greenhouse raised, the nose 7 cm shorter, the tail 20 cm longer), drawn round the
/// sedan's axles at the sedan's ground, then lifted to its ride height
/// and drawn in to its own wheelbase (see `vehicles::crossover`).
pub const CROSSOVER: Shape = Shape {
    belt: &[
        (-1.84, 0.896),
        (-1.6, 0.928),
        (-1.41, 0.949),
        (-1.0, 0.999),
        (-0.84, 1.02),
        (0.0, 1.03),
        (0.5, 1.045),
        (1.0, 1.07),
        (1.4, 1.09),
        (1.768, 1.1),
        (2.06, 1.085),
        (2.4, 1.06),
    ],
    // A bonnet nearly level back to the windscreen's foot; the roof
    // highest over the front seats, falling only a little to the back.
    top: &[
        (-1.84, 0.965),
        (-1.4, 1.012),
        (-1.05, 1.05),
        (-0.85, 1.181),
        (-0.65, 1.313),
        (-0.44, 1.445),
        (-0.26, 1.52),
        (-0.05, 1.579),
        (0.15, 1.594),
        (0.45, 1.591),
        (0.8, 1.579),
        (1.1, 1.566),
        (1.35, 1.552),
        (1.601, 1.54),
        (1.813, 1.533),
        (1.919, 1.53),
    ],
    glass_top: &[
        (-1.01, 0.99),
        (-0.76, 1.158),
        (-0.52, 1.307),
        (-0.3, 1.422),
        (-0.08, 1.491),
        (0.2, 1.525),
        (0.6, 1.522),
        (1.0, 1.508),
        (1.35, 1.487),
        (1.601, 1.476),
        (1.813, 1.468),
        (1.979, 1.459),
    ],
    // The glass's foot draws in over the tail.
    glass_foot: &[
        (-1.05, 0.73),
        (-0.95, 0.79),
        (-0.3, 0.802),
        (0.6, 0.8),
        (1.3, 0.788),
        (1.601, 0.775),
        (1.858, 0.75),
        (2.06, 0.73),
    ],
    rear_end: crossover::ENDS.back.side_end,
    tail: 2.285,
    rear_stations: &[0.95, 1.15, 1.30, 1.45, 1.72],
    rear_face: [
        DVec2::new(-0.07, 0.30),
        DVec2::new(-0.02, 0.37),
        DVec2::new(0.0, 0.55),
        DVec2::new(-0.012, 0.60),
        DVec2::new(-0.03, 0.65),
        DVec2::new(-0.05, 0.84),
        DVec2::new(-0.075, 0.95),
        DVec2::new(-0.12, 1.0),
    ],
    rear_kick: 0.08,
    rear_squareness: 1.5,
    rear_round: 1.0,
    rear_lip: [0.03, 0.07, 0.12],
    deck_rise: (1.95, 0.0),
    roof_edge: None,
    tumblehome: 0.07,
    ends: Some(&crossover::ENDS),
    shoulder: (DVec2::new(-1.75, 0.901), DVec2::new(2.05, 0.96)),
    // Round the wheels with a crossover's wider gap, its middle the
    // wheel's once the body is lifted to its ride height.
    arch: Arch {
        radius: CROSSOVER_TYRE_RADIUS + 0.04,
        middle: CROSSOVER_TYRE_RADIUS - CROSSOVER_LIFT,
        flare: 0.003,
        corner: Some(0.04),
    },
};

/// The crossover's tyres' radius, and how far its body is lifted over
/// the sedan's ground (its ride height over the hatchback's).
pub const CROSSOVER_TYRE_RADIUS: f64 = 0.365;
pub const CROSSOVER_LIFT: f64 = 0.065;

/// The hatchback's tyres' radius: larger than the sedan's for its size,
/// as the photographs' are.
pub const HATCH_TYRE_RADIUS: f64 = 0.385;

impl Shape {
    /// The beltline's height at `z`.
    fn belt(&self, z: f64) -> f64 {
        curve(self.belt, z)
    }

    /// The height of the middle of the top at `z`.
    fn top(&self, z: f64) -> f64 {
        curve(self.top, z)
    }

    /// The top of the side glass at `z`, never below the beltline (and the
    /// belt itself outside the greenhouse).
    fn glass_top(&self, z: f64) -> f64 {
        let (first, last) = (
            self.glass_top[0].0,
            self.glass_top[self.glass_top.len() - 1].0,
        );
        if !(first..=last).contains(&z) {
            return self.belt(z);
        }
        curve(self.glass_top, z).max(self.belt(z))
    }

    /// How far out the greenhouse's foot is at `z`.
    fn glass_foot(&self, z: f64) -> f64 {
        curve(self.glass_foot, z)
    }
}

pub const ROWS: usize = 17;
/// The sharpness across each row.
const ROW_CREASES: [f64; ROWS] = [
    0.0, 0.0, 0.0, 3.0, 0.0, 3.5, 0.0, 5.0, 0.0, 2.5, 3.0, 0.0, 0.0, 2.5, 0.0, 0.0, 0.0,
];
/// Where the side starts behind the nose and ends before the tail.
const FRONT_END: f64 = -1.81;
const REAR_END: f64 = 1.86;
/// How square the plan's corners are (2 a quarter circle).
const FRONT_SQUARENESS: f64 = 1.7;
const REAR_SQUARENESS: f64 = 2.1;

#[derive(Clone, Copy, Debug)]
enum Station {
    Front(f64),
    Side(f64),
    Rear(f64),
}

/// Stations round each corner of the plan, closer toward the side.
const CORNER: [f64; 6] = [0.0, 0.3, 0.55, 0.75, 0.9, 0.97];

/// The stations round the nose, each as its corner's fraction at row 9
/// and how it leans: its fraction changes by `lean` a row, between rows
/// `from` and `to` (it's upright outside them). One leans along the
/// grille's slanted side and on up the headlamp's inner end, one along
/// the bumper's crease from the headlamp's outer end down to the fog
/// lamp (and the one inside it leans to keep the fog lamp's pocket wide),
/// so those edges lie on the grid instead of across it.
const NOSE_STATIONS: [(f64, f64, f64, f64); 7] = [
    (0.0, 0.0, 9.0, 9.0),
    (0.2, 0.0, 9.0, 9.0),
    (GRILLE_HALF, 0.035, 6.0, 10.0),
    (0.5, 0.02, 4.0, 9.0),
    (BUMPER_CREASE, 0.0675, 5.0, 9.0),
    (0.9, 0.0, 9.0, 9.0),
    (0.97, 0.0, 9.0, 9.0),
];
/// The station of the bumper's crease (its fraction at the headlamp).
const BUMPER_CREASE: f64 = 0.82;

/// How far a nose station's row `k` stands out from the face's profile:
/// the grille sunk in a shallow hollow, the bumper standing proud under
/// it, and the lower corners outside the crease carved in round the fog
/// lamps.
fn nose_relief(a: f64, k: usize) -> f64 {
    let grille = a <= GRILLE_HALF;
    let middle = a < BUMPER_CREASE;
    match k {
        8 if grille => -0.02,
        9 if grille && a < GRILLE_HALF => -0.012,
        5 | 6 if middle => 0.014,
        4..=6 if a > BUMPER_CREASE && a < 0.95 => -0.022,
        _ => 0.0,
    }
}

/// How far a nose station's row `k` is lifted: the bonnet's front edge
/// (and the grille's and lamps' top with it) arcs up from the middle
/// toward the corners, and the lamps' foot rises more, so the lamps
/// narrow up and back toward the wing.
fn nose_lift(a: f64, k: usize) -> f64 {
    let arc = 0.022 * a * a;
    match k {
        10..=13 => arc,
        9 => arc + 0.045 * smoothstep(0.4, 1.0, a),
        _ => 0.0,
    }
}

/// A nose station's corner fraction at control row `k`.
fn nose_lean(a: f64, k: usize) -> f64 {
    NOSE_STATIONS
        .iter()
        .find(|s| s.0 == a)
        .map_or(a, |&(a, lean, from, to)| {
            a + lean * ((k as f64).clamp(from, to) - 9.0)
        })
}

fn stations(shape: &Shape) -> Vec<Station> {
    let mut out: Vec<Station> = NOSE_STATIONS.map(|s| Station::Front(s.0)).to_vec();
    out.extend(
        [
            FRONT_END, -1.70, -1.58, -1.41, -1.20, -0.98, -0.75, -0.50, -0.24, 0.0, 0.30, 0.60,
        ]
        .iter()
        .chain(shape.rear_stations)
        .chain([shape.rear_end].iter())
        .map(|&z| Station::Side(z)),
    );
    out.extend(CORNER.iter().rev().map(|&a| Station::Rear(a)));
    out
}

/// A plan corner's point at fraction `a` (0 the middle, 1 the side) and
/// the way out there.
fn corner(a: f64, end: f64, tip: f64, squareness: f64) -> (DVec3, DVec3) {
    let at = |a: f64| {
        let theta = a.clamp(0.0, 1.0) * std::f64::consts::FRAC_PI_2;
        let e = 2.0 / squareness;
        let w = side_half_width(end);
        let (s, c) = (theta.sin().max(0.0), theta.cos().max(0.0));
        DVec3::new(w * s.powf(e), 0.0, end + (tip - end) * c.powf(e))
    };
    let p = at(a);
    let t = at(a + 1e-4) - at(a - 1e-4);
    let mut out = DVec3::new(t.z, 0.0, -t.x).normalize_or_zero();
    if a <= 0.0 {
        out = DVec3::new(0.0, 0.0, (tip - end).signum());
    }
    if tip > end {
        out = -out;
        if a <= 0.0 {
            out = DVec3::Z;
        }
    }
    (p, out)
}

/// How far the arches' lip stands out from the panel round it, and how
/// far up from the lip that flare runs.
const FLARE: f64 = 0.01;
const FLARE_RISE: f64 = 0.035;
/// How far the lip's edge stands off the arch's circle.
const LIP_GAP: f64 = 0.018;
/// How far in the wheel's tub reaches: the floor inside it is whole.
const WELL_INSIDE: f64 = HALF_WIDTH - 0.30;
/// How deep the lip turns in behind its edge.
const LIP_DEPTH: f64 = 0.035;

/// The shoulder's crease along the side: one straight line rising from
/// behind the headlamp to the tail lamp, clear over both arches' lips.
fn shoulder(shape: &Shape, z: f64) -> f64 {
    let (front, back) = shape.shoulder;
    let line = front.y + (back.y - front.y) * (z - front.x) / (back.x - front.x);
    // Never up to the belt, or the wing's corners stand up over the nose.
    line.min(shape.belt(z) - 0.04)
}

/// The lower fold's height along the side: low behind the front wheel,
/// rising to the rear arch.
fn lower_fold(z: f64) -> f64 {
    0.42 + 0.17 * smoothstep(-0.9, 1.1, z)
}

/// The shoulder line's ends, (Z, height).
const SHOULDER: (DVec2, DVec2) = (DVec2::new(-1.75, 0.80), DVec2::new(1.85, 0.90));

/// The side's column of control points at `z`.
fn side_column(shape: &Shape, z: f64) -> [DVec3; ROWS] {
    let w = side_half_width(z);
    let b = shape.belt(z);
    // The lower side swells out a little round each wheel
    // (a quarter as much at the back, or the rear quarter looks swollen
    // and stands out past the bumper from behind).
    let flare = [(FRONT_AXLE, 0.016), (REAR_AXLE, 0.004)]
        .iter()
        .fold(0.0f64, |f, (axle, out)| {
            f.max(out * (1.0 - smoothstep(ARCH * 0.6, ARCH + 0.4, (z - axle).abs())))
        });
    let crease = shoulder(shape, z);
    let fold = lower_fold(z);
    let foot = shape.glass_foot(z);
    let gtop = shape.glass_top(z);
    let rise = gtop - b;
    let open = (rise / 0.06).clamp(0.0, 1.0);
    let rail = foot - shape.tumblehome * (rise / 0.42).clamp(0.0, 1.2);
    let side = |d: f64, y: f64| DVec3::new(w + d, y, z);
    let abs = |x: f64, y: f64| DVec3::new(x, y, z);
    // Behind the side glass the belt's edge rises to the deck's, so the
    // pillar's foot runs on back into the boot lid's edge at the corner
    // with no dip between them.
    let (lift_from, lift) = shape.deck_rise;
    let rim = abs(
        foot,
        b + 0.015 + lift * smoothstep(lift_from, shape.rear_end, z),
    );
    let glass = |x: f64, y: f64| rim + (abs(x, y) - rim) * open;
    let hub = abs(0.0, shape.top(z));
    let roof_edge = glass(rail - 0.045, gtop + 0.002);
    let crown = |t: f64| {
        let flat = roof_edge + (hub - roof_edge) * t;
        DVec3::new(
            flat.x,
            roof_edge.y + (hub.y - roof_edge.y) * (1.0 - (1.0 - t).powi(2)),
            z,
        )
    };
    [
        abs(0.0, FLOOR),
        abs(w * 0.5, FLOOR),
        side(-0.12, FLOOR + 0.005),
        // The sill stands out under the door, so the door's foot is a
        // hollow between it and the lower fold, in shade.
        side(-0.07, SILL),
        side(-0.088 + flare * 0.6, SILL + 0.45 * (fold - SILL)),
        // The lower fold, rising from behind the front wheel to the rear
        // arch.
        side(-0.022 + flare, fold),
        // A shallow hollow between the fold and the shoulder's crease
        // through the door handles, so each catches its own light.
        side(-0.008 + flare * 0.5, fold + 0.42 * (crease - fold)),
        // The crease stands out less toward the tail, so the shoulder
        // rounds into the corner instead of ending in a fin there.
        side(0.03 * (1.0 - smoothstep(1.55, shape.rear_end, z)), crease),
        {
            // Toward the tail lamp's tip this row closes up under the
            // belt's, squeezing the lamp's band to a point; toward the
            // tail it drops near the crease, so the lamp is as tall
            // round the corner as across the back, one lamp from the
            // lid to its tip.
            let squeeze = tail_lamp_squeeze(z, shape.rear_end);
            let tip = shape.rear_end - TAIL_LAMP_SIDE;
            let base = 0.45 - 0.33 * smoothstep(tip - 0.1, shape.rear_end, z);
            let y = crease + (b - crease) * (base + (0.96 - base) * squeeze);
            side(-0.03 - 0.018 * squeeze, y)
        },
        {
            // Toward the headlamp's tip this row closes up on the glass
            // foot's, so the lamp sweeps back along the wing to a point.
            side(-0.075, b).lerp(rim, 0.92 * headlamp_squeeze(z))
        },
        rim,
        glass(
            foot + (rail - foot) * 0.5,
            b + 0.015 + (gtop - 0.045 - b - 0.015) * 0.5,
        ),
        glass(rail - 0.008, gtop - 0.02),
        roof_edge,
        crown(0.45),
        crown(0.78),
        hub,
    ]
}

/// A face's column round the nose or tail: its profile `face` (rows 3 to
/// 10, each out from the plan point and up), under to the middle below
/// and back over the bonnet or boot lid to the middle above, rising from
/// the face's top edge as `1 - (1 - t)^round` (2 rounds it over at once;
/// nearer 1 keeps falling to the edge in one slope).
fn face_column(
    shape: &Shape,
    place: &dyn Fn(usize) -> (DVec3, DVec3),
    face: &[DVec2; 8],
    hub_z: f64,
    kick: f64,
    round: f64,
    lip: [f64; 3],
) -> [DVec3; ROWS] {
    // Row `k`'s plan point and the way out there.
    let p = |k: usize, d: DVec2| {
        let (at, out) = place(k);
        at + out * d.x + DVec3::Y * d.y
    };
    let below = DVec3::new(0.0, FLOOR + kick * 0.4, hub_z);
    let edge = p(3, DVec2::new(-0.16, FLOOR + kick));
    let rim = p(10, face[7]);
    let hub = DVec3::new(0.0, shape.top(hub_z), hub_z);
    let crown = |t: f64| {
        let flat = rim + (hub - rim) * t;
        DVec3::new(
            flat.x,
            rim.y + (hub.y - rim.y) * (1.0 - (1.0 - t).powf(round)),
            flat.z,
        )
    };
    let mut column = [DVec3::ZERO; ROWS];
    column[0] = below;
    column[1] = below + (edge - below) * 0.5;
    column[2] = edge;
    for (k, d) in face.iter().enumerate() {
        column[3 + k] = p(3 + k, *d);
    }
    // Rows 11 to 13 (the side glass's) close up on the lid's edge (`lip`,
    // as fractions of the way to the middle), so their creases make that
    // one edge, rounded over as far as they spread, and leave the lid's
    // top smooth.
    column[11] = crown(lip[0]);
    column[12] = crown(lip[1]);
    column[13] = crown(lip[2]);
    column[14] = crown(0.45);
    column[15] = crown(0.78);
    column[16] = hub;
    column
}

/// How far back from the face's edge the bonnet or boot lid falls to it.
const LID_FALL: f64 = 0.3;

/// The bonnet's or boot lid's height at `x`, `z`, its edge row's along
/// the side at `hub_z` (where the nose's or tail's columns meet): the
/// side's crown (its middle's height, falling as the square of the way
/// out to the edge), carried on forward or back with the middle's slope.
fn lid_height(shape: &Shape, x: f64, z: f64, hub_z: f64) -> f64 {
    let side = side_column(shape, hub_z);
    let (edge, middle) = (side[10], side[16]);
    let inward = if hub_z < 0.0 { 0.1 } else { -0.1 };
    let slope = (shape.top(hub_z + inward) - shape.top(hub_z)) / inward;
    let centre = middle.y + slope * (z - hub_z);
    let out = (x / edge.x).clamp(0.0, 1.0);
    centre - (centre - edge.y) * out * out
}

/// Round the nose, rows 3 to 10, fitted to the side photograph (scaled
/// by its wheel centres): the lip's lower edge tucked back, the lower
/// opening's foot and top (the most forward line), the plate's middle,
/// the shelf under the grille, the grille's face nearly upright, the
/// lamps' foot, the bonnet's edge (the grille's and lamps' top).
const FRONT_FACE: [DVec2; 8] = [
    DVec2::new(-0.15, 0.22),
    DVec2::new(-0.035, 0.29),
    DVec2::new(0.0, 0.38),
    DVec2::new(0.0, 0.46),
    DVec2::new(-0.018, 0.575),
    DVec2::new(-0.035, 0.63),
    DVec2::new(-0.06, 0.68),
    DVec2::new(-0.13, 0.785),
];

/// How far the underside rises under the tail.
const REAR_KICK: f64 = 0.06;

/// Round the tail, rows 3 to 10: the lower lip, the bumper's face and
/// shelf, the tail panel leaning in, the boot lid's back and top edges.
const REAR_FACE: [DVec2; 8] = [
    DVec2::new(-0.07, 0.30),
    DVec2::new(-0.02, 0.37),
    DVec2::new(0.0, 0.55),
    DVec2::new(-0.012, 0.60),
    DVec2::new(-0.072, 0.62),
    DVec2::new(-0.072, 0.87),
    DVec2::new(-0.13, 1.03),
    DVec2::new(-0.17, 1.118),
];

fn column(shape: &Shape, st: Station) -> [DVec3; ROWS] {
    // `low` rows from the bottom keep the face's profile all the way
    // round (see the tail's).
    let blend = |face: [DVec3; ROWS], side: [DVec3; ROWS], a: f64, from: f64, low: usize| {
        let w = smoothstep(from, 1.0, a);
        let mut out = face;
        for k in low..ROWS {
            out[k] = face[k].lerp(side[k], w);
        }
        out
    };
    match st {
        Station::Side(z) => side_column(shape, z),
        Station::Front(a) => {
            let place = |k: usize| {
                let (at, out) = corner(nose_lean(a, k), FRONT_END, NOSE, FRONT_SQUARENESS);
                // The bumper's crease stands a little proud, so the
                // faces either side meet at an angle along it.
                // It tapers out under the headlamp's corner: ending at
                // full height there, the crease's end was a point that
                // caught the sun from every side, a glare spot by the lamp.
                let ridge = if a == BUMPER_CREASE {
                    match k {
                        5..=7 => 0.025,
                        8 => 0.014,
                        4 => 0.01,
                        9 => 0.004,
                        _ => 0.0,
                    }
                } else {
                    0.0
                };
                (
                    at + out * (ridge + nose_relief(a, k)) + DVec3::Y * nose_lift(a, k),
                    out,
                )
            };
            let face = face_column(
                shape,
                &place,
                &FRONT_FACE,
                FRONT_END,
                0.0,
                1.35,
                [0.02, 0.05, 0.09],
            );
            blend(face, side_column(shape, FRONT_END), a, 0.7, 0)
        }
        Station::Rear(a) => {
            let place = |_: usize| corner(a, shape.rear_end, shape.tail, shape.rear_squareness);
            let face = face_column(
                shape,
                &place,
                &shape.rear_face,
                shape.rear_end,
                shape.rear_kick,
                shape.rear_round,
                shape.rear_lip,
            );
            // Round the tail the side's profile gives way to the face's
            // over most of the corner, so the quarter rounds into the
            // bumper as one surface. Under the bumper the face's own rows
            // run on round the corner: the side's there reach down to the
            // sill, which the rear arch cuts away at the side's end, and
            // blended in they hung below the bumper as a flap.
            blend(face, side_column(shape, shape.rear_end), a, 0.4, 4)
        }
    }
}

/// The shoulder's crease's row.
const SHOULDER_ROW: usize = 7;
/// Round the tail, the tail lamps' foot's row and the boot lid's top
/// edge's.
const LAMP_FOOT_ROW: usize = 8;
const LID_EDGE_ROW: usize = 10;

/// The bumper crease's station's index.
const BUMPER_CREASE_STATION: usize = 4;

/// The body's cage.
pub fn cage(shape: &Shape) -> Cage {
    let stations = stations(shape);
    // The roof's edge over the back glass, creased from the side glass's
    // top over to the middle.
    let roof_edge = shape.roof_edge.and_then(|edge| {
        stations
            .iter()
            .position(|st| matches!(st, Station::Side(z) if (z - edge).abs() < 1e-9))
    });
    let mut points = Vec::with_capacity(stations.len() * ROWS);
    for st in &stations {
        points.extend(column(shape, *st));
    }
    Cage {
        stations: stations.len(),
        rows: ROWS,
        points,
        row_creases: ROW_CREASES.to_vec(),
        station_creases: (0..stations.len())
            .map(|i| match i {
                BUMPER_CREASE_STATION => 3.0,
                i if Some(i) == roof_edge => 2.5,
                _ => 0.0,
            })
            .collect(),
        station_crease_rows: [(BUMPER_CREASE_STATION, 4.5, 8.4)]
            .into_iter()
            .chain(roof_edge.map(|i| (i, 12.75, 16.0)))
            .collect(),
        // Across the back three lines: the shelf where the boot lid meets
        // the bumper (the shoulder's row), softening round the tail's
        // corner, where its row falls from the shoulder to under the
        // plate (creased there it was a fold down the corner); a crisp
        // edge along the lid's top; and a crease running out of the tail
        // lamps' foot across the lid.
        row_crease_scale: stations
            .iter()
            .enumerate()
            .flat_map(|(i, st)| match st {
                Station::Rear(a) => {
                    let shelf = if *a > 0.85 {
                        0.0
                    } else if *a > 0.65 {
                        0.5
                    } else {
                        1.0
                    };
                    vec![(SHOULDER_ROW, i, shelf), (LID_EDGE_ROW, i, 2.0)]
                }
                _ => Vec::new(),
            })
            .collect(),
        row_crease_add: stations
            .iter()
            .enumerate()
            .filter_map(|(i, st)| match st {
                Station::Rear(a) if *a < 0.95 => Some((LAMP_FOOT_ROW, i, 4.5)),
                _ => None,
            })
            .collect(),
    }
}

/// How high the rear bumper's foot is (`REAR_FACE`'s lowest row), where
/// the rear arch's back corner comes down to.
const REAR_ARCH_FOOT: f64 = 0.30;

/// The wheel arch's top at `z`, if there's one: a circle round the
/// wheel, and past each of its ends a round corner down into the sill or
/// bumper (a quarter circle from the circle's end at the wheel's middle
/// height down to the sill), instead of a square one.
fn arch_top(arch: Arch, z: f64) -> Option<f64> {
    let Arch { radius, middle, .. } = arch;
    [FRONT_AXLE, REAR_AXLE].iter().find_map(|axle| {
        let dz = (z - axle).abs();
        // Behind the rear wheel the corner comes down only to the rear
        // bumper's foot and runs on level to the side's end, so the
        // quarter's lower edge meets the bumper's: down to the sill it
        // hung below the bumper as a loose flap, seen from behind.
        let behind = *axle == REAR_AXLE && z > *axle;
        let foot = if behind { REAR_ARCH_FOOT } else { SILL };
        let corner = arch.corner_to(foot);
        if dz < radius {
            Some(middle + (radius * radius - dz * dz).sqrt())
        } else if behind && dz >= radius + corner {
            Some(foot)
        } else if dz < radius + corner {
            let out = radius + corner - dz;
            Some(foot + corner - (corner * corner - out * out).max(0.0).sqrt())
        } else {
            None
        }
    })
}

/// The subdivided surface with the wheel arches cut up into it: round
/// each arch the panel's points below the shoulder close up to the lip,
/// keeping the side's own profile at their new height, with a slight
/// flare just above the lip. Cells under the lip are open.
pub fn surface(shape: &Shape, levels: u32) -> (Surface, Vec<bool>) {
    if let Some(ends) = shape.ends {
        return hatch::surfaces(shape, ends, levels).0;
    }
    let mut surface = cage(shape).subdivide(levels);
    let open = cut_arches(&mut surface, &stations(shape), levels, shape.arch, |_| 1.0);
    smooth_bonnet(shape, &mut surface, levels);
    (surface, open)
}

/// Cuts the wheel arches up into a surface subdivided `levels` times from
/// `control`'s columns, each dense column by `cut(z)` of the way (1 the
/// whole cut). Returns which points are under the lips: open.
fn cut_arches(
    surface: &mut Surface,
    control: &[Station],
    levels: u32,
    arch: Arch,
    cut: impl Fn(f64) -> f64,
) -> Vec<bool> {
    let shoulder = 7 << levels;
    let sill = 3 << levels;
    let rows = surface.rows;
    let mut open = vec![false; surface.stations * rows];
    // Only the side's columns are cut: round the nose and tail the
    // columns turn across the car, and the arch's round corner reaching
    // onto them tore the bumper's lower corner.
    let side = |i: usize| matches!(control[i], Station::Side(_));
    let first = (0..control.len()).find(|&i| side(i)).unwrap_or(0) << levels;
    let last = (0..control.len()).rev().find(|&i| side(i)).unwrap_or(0) << levels;
    for i in first..=last {
        let z = surface.at(i, shoulder).z;
        let Some(top) = arch_top(arch, z) else {
            continue;
        };
        let w = cut(z);
        if w <= 0.0 {
            continue;
        }
        let column: Vec<DVec3> = (sill..=shoulder).map(|j| surface.at(i, j)).collect();
        let lift_to = surface.at(i, shoulder).y - 0.03;
        let lip = top + LIP_GAP;
        for j in 0..shoulder {
            let p = surface.points[i * rows + j];
            // The floor inside the wheel's tub stays as it is.
            if p.x < WELL_INSIDE {
                continue;
            }
            if j < sill && w > 0.5 {
                open[i * rows + j] = true;
            }
            if p.y < lift_to {
                let t = ((p.y - SILL) / (lift_to - SILL)).clamp(0.0, 1.0);
                let y = lip + t * (lift_to - lip);
                // A slim flat lip: level out from the edge, then a quick
                // step back to the panel.
                let flare = arch.flare * (1.0 - ((y - lip) / FLARE_RISE).powi(4)).max(0.0);
                let to = DVec3::new(x_at(&column, y) + flare, y, p.z);
                surface.points[i * rows + j] = p.lerp(to, w);
            }
        }
    }
    open
}

/// Lays the bonnet's points (above the nose's edge row, ahead of the
/// cowl) on one smooth surface, `lid_height` falling to that edge. The
/// nose's columns fan in over the bonnet to one point, and however their
/// control points are set, a fan subdivided ripples in its reflections;
/// a height for each place, not each column, doesn't.
fn smooth_bonnet(shape: &Shape, surface: &mut Surface, levels: u32) {
    let rows = surface.rows;
    let edge_row = 10 << levels;
    let first_lid_row = (13 << levels) + 1;
    // The edge round the nose, as its Z and height across: X rising.
    let mut edge: Vec<DVec3> = (0..surface.stations)
        .map(|i| surface.at(i, edge_row))
        .filter(|p| p.z < FRONT_END + 0.01 && p.x >= 0.0)
        .collect();
    edge.sort_by(|a, b| a.x.total_cmp(&b.x));
    let along = |x: f64| -> (f64, f64) {
        let k = edge.partition_point(|p| p.x < x).clamp(1, edge.len() - 1);
        let (a, b) = (edge[k - 1], edge[k]);
        let t = ((x - a.x) / (b.x - a.x).max(1e-9)).clamp(0.0, 1.0);
        (a.z + (b.z - a.z) * t, a.y + (b.y - a.y) * t)
    };
    for i in 0..surface.stations {
        for j in first_lid_row..rows {
            let p = surface.points[i * rows + j];
            if p.z > COWL {
                continue;
            }
            // How far behind the edge, along the car: smooth across,
            // where the way to the nearest edge point isn't.
            let (edge_z, edge_y) = along(p.x.abs());
            let d = (p.z - edge_z).max(0.0);
            let fall = 1.0 - (1.0 - (d / LID_FALL).min(1.0)).powi(2);
            let at = p.z.max(FRONT_END);
            let lid = edge_y + (lid_height(shape, p.x.abs(), p.z, at) - edge_y) * fall;
            // Left as it is toward the cowl and out toward the wings,
            // where the side's columns already lie on this surface.
            let wing = side_column(shape, at)[10].x;
            let keep =
                smoothstep(COWL - 0.15, COWL, p.z).max(smoothstep(0.9, 1.0, p.x.abs() / wing));
            // The bonnet's raised middle between two soft creases, from
            // the windscreen's pillars to the grille's corners.
            let crease = BONNET_CREASE.0
                + (BONNET_CREASE.1 - BONNET_CREASE.0)
                    * ((p.z - COWL) / (edge_z - COWL)).clamp(0.0, 1.0);
            let dome = BONNET_DOME
                * (1.0 - smoothstep(crease - 0.035, crease + 0.035, p.x.abs()))
                * (1.0 - smoothstep(COWL - 0.3, COWL, p.z))
                * smoothstep(0.0, 0.7, fall);
            surface.points[i * rows + j].y = lid + (p.y - lid) * keep + dome;
        }
    }
}

/// How far the bonnet's middle stands up, and where its creases are
/// across at the windscreen and at the bonnet's front edge.
const BONNET_DOME: f64 = 0.014;
const BONNET_CREASE: (f64, f64) = (0.52, 0.36);

/// The X of a column (rising in Y) at height `y`.
fn x_at(column: &[DVec3], y: f64) -> f64 {
    for w in column.windows(2) {
        if (w[0].y..=w[1].y).contains(&y) {
            let t = (y - w[0].y) / (w[1].y - w[0].y).max(1e-9);
            return w[0].x + (w[1].x - w[0].x) * t;
        }
    }
    if y < column[0].y {
        column[0].x
    } else {
        column[column.len() - 1].x
    }
}

/// The lips' return: from each arch's edge a strip turning in, so the
/// opening shows a thickness instead of a paper edge.
fn lips(surface: &Surface, open: &[bool], arch: Arch) -> Mesh {
    let mut body = axcenity_mesh_edit::profile::Body::default();
    let rows = surface.rows;
    let mut last: Option<u32> = None;
    for i in 0..surface.stations {
        let Some(j) = (0..rows).find(|&j| !open[i * rows + j]) else {
            last = None;
            continue;
        };
        if j == 0 {
            last = None;
            continue;
        }
        let edge = surface.at(i, j);
        let axle = if edge.z < 0.0 { FRONT_AXLE } else { REAR_AXLE };
        let down = DVec3::new(0.0, arch.middle - edge.y, axle - edge.z).normalize();
        let base = body.positions.len() as u32;
        shell::push(&mut body, edge, down, [edge.z, 0.0]);
        let inner = edge - DVec3::X * LIP_DEPTH;
        shell::push(&mut body, inner, down, [edge.z, LIP_DEPTH]);
        if let Some(prev) = last {
            // Facing down, toward the wheel.
            body.indices
                .extend([prev, base + 1, prev + 1, prev, base, base + 1]);
        }
        last = Some(base);
    }
    let mut mesh = Mesh::default();
    mesh.add(Look::Paint, body);
    mesh
}

/// The bare body in plain paint, both halves, with liners in the arches:
/// the shape alone.
pub fn bare_body(shape: &Shape) -> Mesh {
    if let Some(ends) = shape.ends {
        return hatch::bare_body(shape, ends);
    }
    let (surface, open) = surface(shape, 4);
    let grid = Grid {
        stations: surface.stations,
        rows: surface.rows,
        points: surface.points.clone(),
    };
    let rows = surface.rows;
    let mut mesh = skin(&grid, |i, j| {
        let shut = open[i * rows + j] && open[(i + 1) * rows + j];
        (!shut).then_some(Region::plain(Look::Paint, 1))
    });
    mesh.extend(lips(&surface, &open, shape.arch));
    mesh.extend(wells(shape));
    mesh.mirrored_too()
}

/// The middle of the hatchback's right headlamp lens, metres, where its
/// beam starts.
pub fn hatchback_headlamp() -> DVec3 {
    hatch::headlamp_at(&HATCHBACK, &hatch::ENDS)
}

/// The crossover's bare body (no panels, lamps or glass yet).
pub fn crossover_bare_body() -> Mesh {
    bare_body(&CROSSOVER)
}

/// The hatchback's finished body shell, both halves, with its fittings.
pub fn hatchback_body() -> Mesh {
    hatch::body(&HATCHBACK, &hatch::ENDS)
}

/// Dark liners up inside the arches: a tub round each wheel just above
/// the lip's edge, coming down to the floor at its ends, walled in on the
/// inside.
fn wells(shape: &Shape) -> Mesh {
    let mut body = axcenity_mesh_edit::profile::Body::default();
    let inner = WELL_INSIDE;
    // The liner's outer edge stays inside the side, which leans in and
    // tucks under toward the sill, so none of it shows below the arch.
    let outer = |p: DVec2| {
        let tuck = if p.y < 0.30 {
            0.13
        } else {
            0.13 - 0.09 * ((p.y - 0.30) / 0.12).min(1.0)
        };
        (side_half_width(p.x) - tuck - 0.015).min(HALF_WIDTH - 0.02)
    };
    let middle = shape.arch.middle;
    let reach = shape.arch.reach();
    for axle in [FRONT_AXLE, REAR_AXLE] {
        // Along the arch's opening, round corners and all, just above
        // its lip, then down to the floor at each end.
        // Never past the side's ends: the arch's round corner reaches
        // beyond them, and the liner hung under the bumper's corner there.
        let n = 48;
        let on_side = |z: f64| z.clamp(FRONT_END + 0.01, shape.rear_end - 0.01);
        let mut path = vec![DVec2::new(on_side(axle - reach), FLOOR)];
        path.extend((0..=n).map(|k| {
            let dz = -reach + 2.0 * reach * k as f64 / n as f64;
            let z = on_side(axle + dz * 0.999);
            DVec2::new(z, arch_top(shape.arch, z).unwrap_or(SILL) + LIP_GAP + 0.004)
        }));
        path.push(DVec2::new(on_side(axle + reach), FLOOR));
        let toward = |p: DVec2| {
            let d = DVec2::new(axle, middle) - p;
            DVec3::new(0.0, d.y, d.x).normalize_or(DVec3::Y)
        };
        let base = body.positions.len() as u32;
        for p in &path {
            for x in [outer(*p), inner] {
                shell::push(&mut body, DVec3::new(x, p.y, p.x), toward(*p), [x, p.x]);
            }
        }
        for k in 0..(path.len() - 1) as u32 {
            let (a, b, c, d) = (
                base + 2 * k,
                base + 2 * k + 1,
                base + 2 * k + 3,
                base + 2 * k + 2,
            );
            // Facing the wheel.
            body.indices.extend([a, c, b, a, d, c]);
        }
        let base = body.positions.len() as u32;
        for p in &path {
            shell::push(&mut body, DVec3::new(inner, p.y, p.x), DVec3::X, [p.x, p.y]);
            shell::push(
                &mut body,
                DVec3::new(inner, FLOOR, p.x),
                DVec3::X,
                [p.x, FLOOR],
            );
        }
        for k in 0..(path.len() - 1) as u32 {
            let (a, b, c, d) = (
                base + 2 * k,
                base + 2 * k + 1,
                base + 2 * k + 3,
                base + 2 * k + 2,
            );
            body.indices.extend([a, c, b, a, d, c]);
        }
    }
    let mut mesh = Mesh::default();
    mesh.add(Look::Underbody, body);
    mesh
}

/// How many times the shipped body's cage is subdivided.
const LEVELS: u32 = 3;
/// Where the side's panels and windows start and end along the car.
const DOOR_FRONT: f64 = -0.96;
const MIRROR_SAIL: f64 = -0.84;
const ROOF_FRONT: f64 = -0.27;
const DECK: f64 = 1.72;
const FRONT_BUMPER_END: f64 = -1.79;

/// The subdivided body, made once: its surface, which cells are open
/// under the arches, each station's place on the plan, and the grid that
/// is skinned.
struct Built {
    surface: Surface,
    open: Vec<bool>,
    zones: Vec<Zone>,
    grid: Grid,
}

fn built() -> &'static Built {
    static BUILT: OnceLock<Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        let (surface, open) = surface(&SEDAN, LEVELS);
        let zones = zones(&surface);
        let grid = Grid {
            stations: surface.stations,
            rows: surface.rows,
            points: surface.points.clone(),
        };
        Built {
            surface,
            open,
            zones,
            grid,
        }
    })
}

/// How far the tail lamp sweeps back onto the side, metres: it narrows
/// to a point there, its foot rising toward its top.
const TAIL_LAMP_SIDE: f64 = 0.14;
/// Where the side ends before the tail, and the tail lamp's tip on it.
pub(in super::super) const SIDE_END: f64 = REAR_END;
pub(in super::super) const TAIL_LAMP_TIP: f64 = REAR_END - TAIL_LAMP_SIDE;
/// The lamps' feet and tops, as rows: each runs along one row, so its
/// edge is clean, and rises round the corner with the row itself, so
/// the lamp sweeps up into the wing or quarter and narrows there.
pub(in super::super) const HEADLAMP_FOOT: f64 = 9.0;
pub(in super::super) const HEADLAMP_TOP: f64 = 10.0;
const TAIL_LAMP_FOOT: f64 = 8.0;
/// Where the headlamp starts round the nose, and the grille's foot and
/// top, as rows.
const HEADLAMP_INNER: f64 = GRILLE_HALF + 0.005;
pub(in super::super) const GRILLE_FOOT: f64 = 7.5;
pub(in super::super) const GRILLE_TOP: f64 = 10.0;
const TAIL_LAMP_TOP: f64 = 8.875;
/// Where round the nose the fog lamps' pockets are: from the lower
/// opening's end out to the bumper's crease.
const FOG_LAMPS: (f64, f64) = (0.5, BUMPER_CREASE);
/// The top of the corner lamp's clear lower band.
const TAIL_LAMP_CLEAR: f64 = 8.25;
/// Where round the tail the boot lid's sides are, and how far onto the
/// lid the tail lamps carry.
const LID_SIDE: f64 = 0.44;
const LID_LAMP: f64 = 0.27;

/// How far the tail lamp's tip squeezes its band of rows along the side,
/// from 0 (its full height, at the corner) to 1 (a point, at its tip):
/// the band stays between two rows, so its edges stay smooth, and the
/// rows themselves close up.
fn tail_lamp_squeeze(z: f64, rear_end: f64) -> f64 {
    let tip = rear_end - TAIL_LAMP_SIDE;
    smoothstep(tip - 0.16, tip, z) * (1.0 - smoothstep(tip, rear_end + 0.02, z))
}

/// How far the headlamp's foot closes up on its top along the side:
/// none round the nose, all of it at the lamp's tip, and back to none
/// behind it.
fn headlamp_squeeze(z: f64) -> f64 {
    smoothstep(FRONT_END, HEADLAMP_TIP, z)
        * (1.0 - smoothstep(HEADLAMP_TIP, HEADLAMP_TIP + 0.17, z))
}

/// Where along the wing the headlamp ends in its point.
const HEADLAMP_TIP: f64 = -1.58;

/// The boot lid's foot across the back, as a row, under its plate. The
/// lid's sides rise from it to the tail lamps and on to the deck's edge
/// (`LID_EDGE`), which they follow forward to the back glass. There is
/// no joint along the side: the bumper is one with the quarter there,
/// as in the photographs, where its joint is out of sight.
const LID_FOOT: f64 = 6.0;
/// The row along the deck's top just in from its edge (where the rows
/// under it close up), where the lid's sides meet the quarters: the C-pillar runs on down into the quarter's top above the
/// tail lamp, one surface, with the lid's edge behind it.
const LID_EDGE: f64 = 13.5;
/// The row the back glass's sides lie on, in from the roof's edge: the
/// pillars either side of it are body-coloured, broad at the foot.
const PILLAR_EDGE: f64 = LID_EDGE;
/// The plate's recess, as rows up the lid and how far round the tail.
const PLATE_RECESS: (f64, f64) = (7.0625, 7.9375);
const PLATE_RECESS_HALF: f64 = 0.125;

/// The row in the middle of a cell.
fn cell_v(j: usize) -> f64 {
    (j as f64 + 0.5) / f64::from(1u32 << LEVELS)
}

/// Each subdivided station's place on the plan: round the nose or tail by
/// the corner's fraction, along the side by its Z.
fn zones(surface: &Surface) -> Vec<Zone> {
    let control = stations(&SEDAN);
    let scale = f64::from(1u32 << LEVELS);
    let shoulder = 7 << LEVELS;
    (0..surface.stations)
        .map(|i| {
            let u = i as f64 / scale;
            let k = (u.floor() as usize).min(control.len() - 2);
            let t = u - k as f64;
            let z = surface.at(i, shoulder).z;
            match (control[k], control[k + 1]) {
                (Station::Front(a), Station::Front(b)) => Zone::Front(a + (b - a) * t),
                (Station::Front(a), Station::Side(_)) => Zone::Front(a + (1.0 - a) * t),
                (Station::Side(_), Station::Rear(b)) => Zone::Rear(1.0 + (b - 1.0) * t),
                (Station::Rear(a), Station::Rear(b)) => Zone::Rear(a + (b - a) * t),
                _ => Zone::Side(z),
            }
        })
        .collect()
}

/// How far along the plan a zone is, as one number rising nose to tail.
fn plan_key(zone: Zone) -> f64 {
    match zone {
        Zone::Front(a) => a - 10.0,
        Zone::Side(z) => z,
        Zone::Rear(a) => 10.0 - a,
    }
}

/// A point on the body's outside at `zone`, `v` control rows up (see the
/// module's rows; a fraction between rows), with the way out there:
/// where the outside fittings sit.
pub(in super::super) fn surface_at(zone: Zone, v: f64) -> (DVec3, DVec3) {
    let built = built();
    let key = plan_key(zone);
    let keys: Vec<f64> = built.zones.iter().map(|z| plan_key(*z)).collect();
    let i = keys.partition_point(|k| *k < key).clamp(1, keys.len() - 1);
    let t = ((key - keys[i - 1]) / (keys[i] - keys[i - 1]).max(1e-12)).clamp(0.0, 1.0);
    let scale = f64::from(1u32 << LEVELS);
    let u = (i as f64 - 1.0 + t) / scale;
    let at = |u: f64, v: f64| built.surface.sample(u, v);
    let p = at(u, v);
    let du = 0.25 / scale;
    let along = at(u + du, v) - at(u - du, v);
    let up = at(u, v + du) - at(u, v - du);
    (p, up.cross(along).normalize_or_zero())
}

/// The middle zone of the cell between stations `i` and `i + 1`.
fn cell_zone(zones: &[Zone], i: usize) -> Zone {
    match (zones[i], zones[i + 1]) {
        (Zone::Side(a), Zone::Side(b)) => Zone::Side((a + b) / 2.0),
        (Zone::Front(a), Zone::Front(b)) => Zone::Front((a + b) / 2.0),
        (Zone::Rear(a), Zone::Rear(b)) => Zone::Rear((a + b) / 2.0),
        (Zone::Front(_), _) => Zone::Front(1.0),
        (_, Zone::Rear(_)) => Zone::Rear(1.0),
        (a, _) => a,
    }
}

/// What the cell at station `i`, row `j` of the subdivided surface is.
fn region(built: &Built, i: usize, j: usize) -> Option<Region> {
    use panel::*;
    let rows = built.surface.rows;
    if built.open[i * rows + j] && built.open[(i + 1) * rows + j] {
        return None;
    }
    let v = cell_v(j);
    let zone = cell_zone(&built.zones, i);
    let paint = Region::panel;
    // Along the boot lid's top edge the surface rounds over tighter than
    // a panel's return is deep, and a deep return showed through below
    // it as dark ticks at the deck's corners.
    let lid_edge = |panel: u16| Region {
        flange: 0.006,
        ..paint(panel)
    };

    let under = Region::plain(Look::Underbody, UNDER);
    let lip = Region::plain(Look::BlackPlastic, DIFFUSER);
    let headlamp = Region {
        cavity: 0.08,
        flange_look: Look::LampHousing,
        gap: 0.002,
        ..Region::glass(Look::HeadLens, HEADLAMP, 0.002)
    };
    let tail_lamp = Region {
        cavity: 0.065,
        flange_look: Look::TailHousing,
        gap: 0.002,
        ..Region::glass(Look::TailLens, TAIL_LAMP, 0.001)
    };
    let grille = Region::recessed(Look::GlossBlack, GRILLE, 0.075, Look::BlackPlastic);
    let intake = Region::recessed(Look::BlackPlastic, INTAKE, 0.045, Look::BlackPlastic);
    if v < 3.0 {
        return Some(under);
    }
    Some(match zone {
        Zone::Front(a) => match v {
            // A body-coloured lip under the lower opening.
            v if v < 4.0 => paint(FRONT_BUMPER),
            v if v < 5.0 && a < FOG_LAMPS.0 => intake,
            // A pocket at each end of the opening for the fog lamp.
            v if v < 5.375 && (FOG_LAMPS.0..FOG_LAMPS.1).contains(&a) => Region::recessed(
                Look::BlackPlastic,
                panel::FOG_POCKET,
                0.045,
                Look::BlackPlastic,
            ),
            v if (GRILLE_FOOT..GRILLE_TOP).contains(&v) && a < GRILLE_HALF => grille,
            v if (HEADLAMP_FOOT..HEADLAMP_TOP).contains(&v) && a > HEADLAMP_INNER => headlamp,
            v if v >= 10.0 => paint(HOOD),
            _ => paint(FRONT_BUMPER),
        },
        Zone::Rear(a) => match v {
            // The black lip runs across the middle only, a diffuser: round
            // the corners the bumper is body-coloured down to the arch, or
            // a black stub showed behind the rear wheel from the side.
            v if v < 4.0 && a < 0.6 => lip,
            v if v < LID_FOOT => paint(QUARTER),
            // The plate's recess, a little wider than its holder, its
            // walls in shadow.
            v if (PLATE_RECESS.0..PLATE_RECESS.1).contains(&v) && a < PLATE_RECESS_HALF => {
                Region::recessed(Look::Paint, PLATE, 0.018, Look::Paint)
            }
            // A clear lower band in the corner's lamp (the reversing
            // lamp), short of the corner, so the red runs on unbroken
            // round it.
            v if (TAIL_LAMP_FOOT..TAIL_LAMP_CLEAR).contains(&v)
                && (LID_SIDE..0.75).contains(&a) =>
            {
                Region {
                    look: Look::HeadLens,
                    ..tail_lamp
                }
            }
            v if (TAIL_LAMP_FOOT..TAIL_LAMP_TOP).contains(&v) && a >= LID_SIDE => tail_lamp,
            v if (TAIL_LAMP_FOOT..TAIL_LAMP_TOP).contains(&v) && a >= LID_LAMP => Region {
                panel: TAIL_LAMP_LID,
                ..tail_lamp
            },
            v if v >= LID_EDGE || a < LID_SIDE => lid_edge(TRUNK),
            _ => lid_edge(QUARTER),
        },
        Zone::Side(z) => side_region(z, v, arch_top(SEDAN.arch, z).is_some()),
    })
}

/// What the side is at `z`, `v` rows up.
fn side_region(z: f64, v: f64, arched: bool) -> Region {
    use panel::*;
    let paint = Region::panel;
    let black = |p| Region {
        gap: 0.002,
        flange: 0.01,
        ..Region::plain(Look::GlossBlack, p)
    };
    let headlamp = Region {
        cavity: 0.08,
        flange_look: Look::LampHousing,
        gap: 0.002,
        ..Region::glass(Look::HeadLens, HEADLAMP, 0.002)
    };
    let tail_lamp = Region {
        cavity: 0.065,
        flange_look: Look::TailHousing,
        gap: 0.002,
        ..Region::glass(Look::TailLens, TAIL_LAMP, 0.001)
    };
    let body = if z < DOOR_FRONT {
        FENDER
    } else if z < (B_PILLAR.0 + B_PILLAR.1) / 2.0 {
        FRONT_DOOR
    } else if z < DOOR_BACK {
        REAR_DOOR
    } else {
        QUARTER
    };
    // The side glass, its frames and the pillars between.
    let rise = SEDAN.glass_top(z) - belt(z);
    let glass_z = z > MIRROR_SAIL && z < GLASS_BACK && rise > 0.05;
    let pillar = (z > B_PILLAR.0 && z < B_PILLAR.1) || (z > DOOR_FRAME.0 && z < DOOR_FRAME.1);
    let near_edge = [
        MIRROR_SAIL,
        B_PILLAR.0,
        B_PILLAR.1,
        DOOR_FRAME.0,
        DOOR_FRAME.1,
    ]
    .iter()
    .any(|e| (z - e).abs() < 0.014)
        || SEDAN.glass_top(z) - belt(z) < 0.09;
    match v {
        // The rocker turns under the sill, so its gap is out of sight.
        _ if v < 2.5 => Region::plain(Look::Underbody, UNDER),
        // Round the arches the wing's panel reaches up to the crease, but
        // not into a door: there the door's edge goes straight down to
        // the sill, with no step along the crease.
        v if v < 7.0 && arched && !(DOOR_FRONT..DOOR_BACK).contains(&z) => {
            paint(if z < 0.0 { FENDER } else { QUARTER })
        }
        v if z < HEADLAMP_TIP && (HEADLAMP_FOOT..HEADLAMP_TOP).contains(&v) => headlamp,
        v if z > REAR_END - TAIL_LAMP_SIDE && (TAIL_LAMP_FOOT..TAIL_LAMP_TOP).contains(&v) => {
            tail_lamp
        }
        v if z < FRONT_BUMPER_END && v < 9.0 => paint(FRONT_BUMPER),
        // The sill's panel runs between the arches; behind the rear one
        // the quarter reaches down to the sill, one with the bumper.
        v if v < 3.6 && z < REAR_AXLE => paint(ROCKER),
        v if v < 10.0 => paint(body),
        // Over the front: the bonnet, the cowl, the windscreen.
        _ if z < COWL => paint(HOOD),
        _ if z < COWL + 0.04 => black(TRIM),
        v if v < 13.0 && z < MIRROR_SAIL => {
            if rise > 0.03 {
                black(TRIM)
            } else {
                paint(FENDER)
            }
        }
        // The side's window band.
        // The bright strip along the glass's foot runs on unbroken under
        // the pillars.
        v if v < 10.22 && glass_z => Region {
            gap: 0.002,
            flange: 0.008,
            ..Region::plain(Look::Chrome, WINDOW_CHROME)
        },
        v if v < 13.0 && pillar => black(TRIM),
        // A bright strip along the glass's top, as along its foot.
        v if v < 13.0 && glass_z && v > 12.6 && !near_edge => Region {
            gap: 0.002,
            flange: 0.008,
            ..Region::plain(Look::Chrome, WINDOW_CHROME)
        },
        v if v < 13.0 && glass_z && (near_edge || v > 12.6) => black(TRIM),
        // The quarter glass behind the rear door is a small third window
        // in the back glass's dark tint (clear, the sun on the back seat
        // lit it up; black, it read as a thick upright pillar).
        v if v < 13.0 && glass_z && z > DOOR_FRAME.1 => {
            Region::glass(Look::TintedGlass, GLASS_QUARTER, 0.006)
        }
        v if v < 13.0 && glass_z => Region::glass(
            Look::SideGlass,
            if z < B_PILLAR.0 {
                GLASS_SIDE_FRONT
            } else {
                GLASS_SIDE_REAR
            },
            0.006,
        ),
        // Behind the back glass the quarter reaches up to the deck's
        // edge, the lid's edge along it.
        v if v < 12.0 || (v < 13.0 && z <= DECK) => paint(QUARTER),
        v if z > DECK && v < LID_EDGE => Region {
            flange: 0.006,
            ..paint(QUARTER)
        },
        // The roof, with the windscreen ahead and the back glass behind,
        // each with a black band printed round its edge.
        _ if z < ROOF_FRONT => {
            if v < 13.3 || !(COWL + 0.075..=ROOF_FRONT - 0.035).contains(&z) {
                Region::glass(Look::GlossBlack, GLASS_FRONT, 0.004)
            } else {
                Region::glass(Look::Glass, GLASS_FRONT, 0.004)
            }
        }
        // The roof is one with the quarters (its joint is out of sight on
        // a real car), and from over the rear door back its sides sweep
        // down past the side glass's tip into the quarters as a broad
        // pillar, the back glass set in between them.
        _ if z < ROOF_BACK => paint(QUARTER),
        v if v < PILLAR_EDGE => paint(QUARTER),
        _ if z < DECK - 0.04 => {
            if v < PILLAR_EDGE + 0.3 || !(ROOF_BACK + 0.035..=DECK - 0.08).contains(&z) {
                Region::glass(Look::GlossBlack, GLASS_REAR, 0.004)
            } else {
                Region::glass(Look::TintedGlass, GLASS_REAR, 0.004)
            }
        }
        _ if z < DECK => black(TRIM),
        _ => Region {
            flange: 0.006,
            ..paint(TRUNK)
        },
    }
}

/// The lamps' insides: each lamp's cells again, sunk to the back of its
/// housing (a dark reflector in a headlamp, a red glow behind the tail
/// lamp's middle and a darker housing round it).
fn lamp_back(built: &Built, i: usize, j: usize) -> Option<Region> {
    let r = region(built, i, j)?;
    let v = cell_v(j);
    match r.look {
        Look::HeadLens if r.panel == panel::TAIL_LAMP => {
            Some(Region::sunk(Look::LampChrome, 34, 0.035))
        }
        // A headlamp's back: one satin housing deep behind the lens, up
        // to the bonnet's shut line (a mirror reflector over its upper
        // half showed the dark road, a grey strip between lamp and
        // bonnet); the projectors' bright bowls are trim.
        Look::HeadLens => Some(Region::sunk(Look::LampHousing, 30, 0.08)),
        // Behind the nearly clear outer lens: a red band part way in,
        // with the light strip (trim) in front of it, and a dark housing
        // deep behind the rest, so the lamp reads in layers rather than
        // as a flat red.
        Look::TailLens if (8.25..8.625).contains(&v) => {
            Some(Region::sunk(Look::TailGlow, 33, 0.035))
        }
        Look::TailLens => Some(Region::sunk(Look::TailHousing, 32, 0.065)),
        _ => None,
    }
}

/// The sedan's body shell (both halves), its lamps' insides, the arches'
/// lips and liners and the pieces it collides as.
pub fn body() -> Mesh {
    let built = built();
    let grid = &built.grid;
    let mut mesh = skin(grid, |i, j| region(built, i, j));
    mesh.extend(skin(grid, |i, j| lamp_back(built, i, j)));
    mesh.extend(lips(&built.surface, &built.open, SEDAN.arch));
    mesh.extend(wells(&SEDAN));
    mesh = mesh.mirrored_too();
    // What it collides as: the lower body and the greenhouse.
    let lower: Vec<[f32; 3]> = [-HALF_WIDTH, HALF_WIDTH]
        .iter()
        .flat_map(|&x| {
            [
                (0.20, NOSE + 0.08),
                (0.20, TAIL - 0.08),
                (0.94, NOSE + 0.25),
                (1.0, TAIL - 0.15),
            ]
            .map(move |(y, z)| [x as f32, y as f32, z as f32])
        })
        .collect();
    let upper: Vec<[f32; 3]> = [-1.0f64, 1.0]
        .iter()
        .flat_map(|&s| {
            [
                (0.79, 1.0, COWL),
                (0.76, 1.05, DECK),
                (0.62, 1.40, ROOF_FRONT),
                (0.62, 1.40, ROOF_BACK),
            ]
            .map(move |(x, y, z)| [(s * x) as f32, y as f32, z as f32])
        })
        .collect();
    if let Some((_, paint)) = mesh.bodies.iter_mut().find(|(l, _)| *l == Look::Paint) {
        paint.pieces = vec![lower, upper];
    }
    mesh
}

/// The cabin's lining, both sides: carpet over the floor and up to the
/// sills, door cards and pillar trims below the glass, the headliner
/// over the roof, all a little inside the shell so every panel is
/// trimmed from inside. The windows are left open.
pub fn lining() -> Mesh {
    let built = built();
    shell::lining(&built.grid, 0.035, |i, j| {
        let Zone::Side(z) = cell_zone(&built.zones, i) else {
            return None;
        };
        if !(COWL + 0.04..=DECK - 0.04).contains(&z) {
            return None;
        }
        let r = region(built, i, j)?;
        // Nor the back glass's printed edge: it falls steeply to the deck,
        // and a lining set in from that slope stood out of the body.
        if matches!(r.look, Look::Glass | Look::SideGlass | Look::TintedGlass)
            || r.panel == panel::GLASS_REAR
            || r.panel == panel::TRIM
        {
            return None;
        }
        let v = cell_v(j);
        // Over a wheel the tub is lined, but not round the arch, which
        // would stand out into it.
        let near_arch = [FRONT_AXLE, REAR_AXLE]
            .iter()
            .any(|axle| (z - axle).abs() < ARCH + (ARCH_MIDDLE - SILL) + 0.08);
        if near_arch && v < 8.0 {
            return None;
        }
        // Under the belt's edge and up the pillar not quite to the deck:
        // there the edge rises and the pillar falls steeply to it, and a
        // lining set in from those slopes stood out of the body (from
        // outside, a dotted speck on the quarter).
        if v >= 8.6 && z > DECK - 0.18 {
            return None;
        }
        Some(match v {
            v if v < 4.5 => Look::Carpet,
            v if v < 6.5 => Look::InteriorPlastic,
            // A cloth insert along the doors.
            v if v < 8.6 => Look::Upholstery,
            v if v < 10.5 => Look::DashSoft,
            _ => Look::Headliner,
        })
    })
    .mirrored_too()
}
