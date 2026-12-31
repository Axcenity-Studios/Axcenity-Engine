//! The crossover's two ends, each its own patch, as the hatchback's are
//! (see [`super::hatch`]): its nose and back drawn from the hatchback's,
//! raised to a crossover's taller face and bonnet and its back carried
//! 20 cm further out behind the rear wheel for a longer tail, then shaped
//! after photographs of the kind (a tall, upright nose; a near-upright
//! tailgate under a long, nearly level roof).

use glam::{DVec2, DVec3};

use super::hatch::{Back, Ends, Front};

/// The crossover's.
pub const ENDS: Ends = Ends {
    front: FRONT,
    back: BACK,
};

/// The crossover's nose: the hatchback's, taller.
pub const FRONT: Front = Front {
    outline: [
        DVec3::new(0.0, 0.22, -2.27),
        DVec3::new(0.33, 0.232, -2.25),
        DVec3::new(0.655, 0.218, -2.17),
        DVec3::new(0.78, 0.225, -1.99),
        DVec3::new(0.81, 0.3, -1.98),
        DVec3::new(0.815, 0.413, -1.965),
        DVec3::new(0.81, 0.525, -1.94),
        DVec3::new(0.815, 0.665, -1.935),
        DVec3::new(0.81, 0.767, -1.925),
        DVec3::new(0.795, 0.826, -1.915),
        DVec3::new(0.78, 0.86, -1.905),
        DVec3::new(0.765, 0.89, -1.9),
        DVec3::new(0.75, 0.925, -1.895),
        DVec3::new(0.71, 0.925, -1.886),
        DVec3::new(0.56, 0.915, -1.98),
        DVec3::new(0.33, 0.927, -2.15),
        DVec3::new(0.0, 0.93, -2.205),
    ],
    middle: [
        DVec2::new(-2.295, 0.31),
        DVec2::new(-2.335, 0.45),
        DVec2::new(-2.335, 0.56),
        DVec2::new(-2.335, 0.62),
        DVec2::new(-2.26, 0.645),
        DVec2::new(-2.255, 0.7),
        DVec2::new(-2.24, 0.78),
        DVec2::new(-2.225, 0.85),
        DVec2::new(-2.212, 0.905),
    ],
    plan: [0.0, 0.08, 0.5],
    creases: [3.0, 0.0, 0.0, 2.0, 3.0, 2.0, 0.0, 0.0, 0.0, 0.0, 3.0],
    corner_crease: 0.5,
    bonnet: &[
        (-2.205, 0.93),
        (-2.043, 0.95),
        (-1.76, 0.985),
        (-1.57, 1.005),
        (-1.381, 1.025),
        (-1.192, 1.042),
        (-1.05, 1.05),
    ],
    cowl: -1.05,
    windscreen_crease: 3.0,
    bonnet_lines: 1.5,
    wing_rise: 0.05,
};

/// The crossover's back: the hatchback's, taller and further out.
pub const BACK: Back = Back {
    side_end: 2.04,
    outline: [
        DVec3::new(0.0, 0.311, 2.235),
        DVec3::new(0.253, 0.311, 2.233),
        DVec3::new(0.507, 0.311, 2.224),
        DVec3::new(0.76, 0.311, 2.19),
        DVec3::new(0.785, 0.525, 2.235),
        DVec3::new(0.785, 0.735, 2.228),
        DVec3::new(0.765, 0.772, 2.15),
        DVec3::new(0.8, 0.922, 2.155),
        DVec3::new(0.8, 1.0, 2.138),
        DVec3::new(0.795, 1.035, 2.13),
        DVec3::new(0.785, 1.071, 2.122),
        DVec3::new(0.705, 1.198, 2.062),
        DVec3::new(0.635, 1.4, 1.95),
        DVec3::new(0.61, 1.47, 1.948),
        DVec3::new(0.41, 1.52, 1.962),
        DVec3::new(0.205, 1.528, 1.962),
        DVec3::new(0.0, 1.53, 1.962),
    ],
    pillar_lead: 0.12,
    middle: [
        DVec2::new(2.285, 0.525),
        DVec2::new(2.278, 0.735),
        DVec2::new(2.215, 0.772),
        DVec2::new(2.225, 0.917),
        DVec2::new(2.197, 1.005),
        DVec2::new(2.172, 1.045),
        DVec2::new(2.145, 1.083),
        DVec2::new(2.06, 1.25),
        DVec2::new(1.945, 1.44),
    ],
    plan: [0.02, 0.07, 0.0],
    creases: [3.0, 0.0, 3.5, 2.0, 5.0, 0.0, 0.0, 1.5, 0.0, 0.0, 3.0],
    edge_crease: 1.5,
    pillar: (1.65, 1.86),
    flush: 0.6,
};
