//! A set of mobile boarding stairs standing at the airliner's front door
//! on the left: a small truck carrying a flight of steps up to a
//! platform level with the door's sill, railed on both sides. Of our own
//! design, in no operator's colours.
//!
//! Built in metres in the airliner's own space (its nose along -Z, its
//! left -X, the ground at 0). The steps climb away from the door, out
//! along -X, so people walk up them square to the body.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner::{TYRE, in_units};
use super::airliner_skin::front_door;
use super::solid::{Pieces, cuboid};
use crate::street_kit::{Part, put, shapes};

/// The stairs' steel and treads, and the truck under them.
const STEEL: Color3 = Color3::new(0.84, 0.85, 0.86);
const TREAD: Color3 = Color3::new(0.32, 0.33, 0.35);
const TRUCK: Color3 = Color3::new(0.93, 0.74, 0.18);

/// How far the platform stands off the skin, metres: a hand's width, so
/// it never touches the body.
const GAP: f64 = 0.08;
/// The platform's length out from the door and its width along the body.
const PLATFORM_OUT: f64 = 1.5;
const WIDE: f64 = 1.3;
/// No step rises more than this, metres (a character steps up 0.35 m).
pub(super) const RISE_MOST: f64 = 0.19;
/// Each step's going (how deep its tread is), metres.
const GOING: f64 = 0.27;
/// The handrails' height over the treads' noses, metres.
const RAIL: f64 = 0.95;
/// How thick a tread and the platform are.
const THICK: f64 = 0.05;

/// Where the steps are: the platform's top, how far out the platform
/// reaches (its outer edge's X) and the middle of the door along Z.
pub(super) struct Flight {
    pub top: f64,
    pub platform_edge: f64,
    pub door_z: f64,
    pub steps: usize,
    pub rise: f64,
}

/// The flight that reaches the front door's sill.
pub(super) fn flight() -> Flight {
    let door = front_door();
    let top = door.y - 0.02;
    let steps = (top / RISE_MOST).ceil() as usize;
    Flight {
        top,
        platform_edge: door.x - GAP - PLATFORM_OUT,
        door_z: door.z,
        steps,
        rise: top / steps as f64,
    }
}

impl Flight {
    /// The top of step `k` (1 the lowest, `steps` the platform) and how
    /// far out along -X its tread's outer edge is.
    fn step(&self, k: usize) -> (f64, f64) {
        let y = self.rise * k as f64;
        let out = self.platform_edge - GOING * (self.steps - k) as f64;
        (y, out)
    }

    /// How far out the lowest step reaches.
    pub fn foot(&self) -> f64 {
        self.step(1).1 - GOING
    }
}

/// The stairs' parts, added to `parts`, and their solid pieces, added to
/// `pieces`: every step from its tread down to the one under it, the
/// platform, and the railings as walls people can't fall past.
pub(super) fn stairs(parts: &mut Vec<Part>, pieces: &mut Pieces) {
    let flight = flight();
    let door = front_door();
    let (z0, z1) = (flight.door_z - WIDE / 2.0, flight.door_z + WIDE / 2.0);
    let mut add = |name: &'static str, body: Body, color: Color3| {
        put(
            parts,
            Part::new(name, in_units(body), Material::SmoothPlastic, color),
        );
    };
    let block = |a: DVec3, b: DVec3| {
        let (lo, hi) = (a.min(b), a.max(b));
        // `mbox` takes metres and gives units: back to metres for
        // `in_units` with the rest.
        let mut body = shapes::mbox(lo.to_array(), hi.to_array(), 0.0, false);
        for p in &mut body.positions {
            *p = p.map(|c| c * 0.35);
        }
        body
    };
    // The platform, from the skin's gap out, and each step's tread.
    let inner = door.x - GAP;
    add(
        "AirlinerStairs",
        block(
            DVec3::new(flight.platform_edge, flight.top - THICK, z0),
            DVec3::new(inner, flight.top, z1),
        ),
        TREAD,
    );
    cuboid(
        pieces,
        DVec3::new(flight.platform_edge, flight.top - flight.rise, z0),
        DVec3::new(inner, flight.top, z1),
    );
    for k in 1..flight.steps {
        let (y, out) = flight.step(k);
        add(
            "AirlinerStairs",
            block(
                DVec3::new(out - GOING, y - THICK, z0 + 0.06),
                DVec3::new(out, y, z1 - 0.06),
            ),
            TREAD,
        );
        // Solid from its tread down to the step under it, so no foot
        // finds a gap.
        cuboid(
            pieces,
            DVec3::new(out - GOING, (y - flight.rise).max(0.0), z0),
            DVec3::new(out, y, z1),
        );
    }
    // The stringers and the handrails on both sides, and the platform's
    // rails round its open ends.
    let (low, high) = (
        DVec3::new(flight.foot(), 0.0, 0.0),
        DVec3::new(flight.platform_edge, flight.top, 0.0),
    );
    for z in [z0, z1] {
        let at = |p: DVec3, up: f64| DVec3::new(p.x, p.y + up, z);
        add(
            "AirlinerStairs",
            shapes::bar(at(low, 0.16), at(high, -0.05), 0.06, 0.3, DVec3::Y, 0.0),
            STEEL,
        );
        add(
            "AirlinerStairs",
            shapes::bar(at(low, RAIL), at(high, RAIL), 0.05, 0.05, DVec3::Y, 0.0),
            STEEL,
        );
        add(
            "AirlinerStairs",
            shapes::bar(
                at(high, RAIL),
                DVec3::new(inner - 0.05, flight.top + RAIL, z),
                0.05,
                0.05,
                DVec3::Y,
                0.0,
            ),
            STEEL,
        );
        // Posts every other metre along the flight, and at the platform.
        let posts = ((high.x - low.x).abs() / 1.0).ceil() as usize;
        for k in 0..=posts {
            let p = low.lerp(high, k as f64 / posts as f64);
            add(
                "AirlinerStairs",
                shapes::bar(at(p, 0.0), at(p, RAIL), 0.04, 0.04, DVec3::X, 0.0),
                STEEL,
            );
        }
        let corner = DVec3::new(inner - 0.05, flight.top, 0.0);
        add(
            "AirlinerStairs",
            shapes::bar(at(corner, 0.0), at(corner, RAIL), 0.04, 0.04, DVec3::X, 0.0),
            STEEL,
        );
        // The railing as a wall, step by step and along the platform.
        let side = if z == z0 { -1.0 } else { 1.0 };
        let wall = |pieces: &mut Pieces, x0: f64, x1: f64, y: f64| {
            cuboid(
                pieces,
                DVec3::new(x0, y, z - side * 0.03),
                DVec3::new(x1, y + RAIL, z + side * 0.03),
            );
        };
        for k in 1..flight.steps {
            let (y, out) = flight.step(k);
            wall(pieces, out - GOING, out, y);
        }
        wall(pieces, flight.platform_edge, inner, flight.top);
    }
    // The truck under the steps: a low body on four wheels.
    let (front, back) = (flight.foot() + 0.4, flight.platform_edge + 0.3);
    add(
        "AirlinerStairsTruck",
        block(
            DVec3::new(front, 0.45, z0 + 0.05),
            DVec3::new(back, 0.95, z1 - 0.05),
        ),
        TRUCK,
    );
    for x in [front + 0.5, back - 0.5] {
        for z in [z0 + 0.05, z1 - 0.05] {
            add(
                "AirlinerStairsTyres",
                shapes::lathe(
                    DVec3::new(x, 0.32, z - 0.1),
                    DVec3::Z,
                    &[(0.0, 0.2), (0.03, 0.3), (0.17, 0.32), (0.2, 0.2)],
                    20,
                    false,
                ),
                TYRE,
            );
        }
    }
}
