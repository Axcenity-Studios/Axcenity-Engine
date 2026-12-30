//! The airliner's engines: each a hollow nacelle with a bright lip, a
//! fan of swept blades round a spinner set back in its intake, a dark
//! exhaust round a grey cone, and a pylon up to the wing whose fairing
//! runs back under it past its trailing edge.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner::{
    DARK, ENGINE_OUT, ENGINE_RADIUS, GREY, WHITE, facing_out, in_units, under_wing, wing_lead_z,
    wing_surface, wing_trail_z,
};
use crate::street_kit::{Part, put, shapes};

/// The lip's bare metal and the fan's dark blades.
pub(super) const METAL: Color3 = Color3::new(0.78, 0.79, 0.8);
const BLADES: Color3 = Color3::new(0.16, 0.17, 0.18);
/// How far back in the intake the fan is, and how many blades it has.
const FAN_BACK: f64 = 0.55;
const FAN_BLADES: usize = 24;

/// `rings` turned round as `shapes::lathe` turns them, without its flat
/// caps: for a stretch of a hollow shape, open at both ends.
pub(super) fn open_lathe(base: DVec3, axis: DVec3, rings: &[(f64, f64)], sides: usize) -> Body {
    let mut body = shapes::lathe(base, axis, rings, sides, false);
    let caps = [rings[0].1, rings[rings.len() - 1].1]
        .iter()
        .filter(|r| **r > 1e-9)
        .count();
    let keep = body.indices.len() - 3 * sides * caps;
    body.indices.truncate(keep);
    body
}

/// Where the engine on `side` starts (its intake's middle).
pub(super) fn engine_front(side: f64) -> DVec3 {
    let front = wing_lead_z(ENGINE_OUT) - 2.7;
    // Its top tucked up close under the wing's leading edge, about
    // 0.6 m over the ground.
    let y = under_wing(ENGINE_OUT) - 0.75 * ENGINE_RADIUS;
    DVec3::new(side * ENGINE_OUT, y, front)
}

/// The engine on `side`, its parts added to `parts`.
pub(super) fn engine(side: f64, parts: &mut Vec<Part>) {
    let base = engine_front(side);
    let r = ENGINE_RADIUS;
    let mut add = |name: &'static str, body: Body, material: Material, color: Color3| {
        put(parts, Part::new(name, in_units(body), material, color));
    };
    // The nacelle, walked from inside its intake round its lip and back
    // along its outside to the exhaust: the lip bright, the rest white.
    let lip = open_lathe(
        base,
        DVec3::Z,
        &[
            (0.3, 0.875 * r),
            (0.06, 0.88 * r),
            (0.0, 0.91 * r),
            (0.0, 0.94 * r),
            (0.05, 0.975 * r),
            (0.16, 0.995 * r),
        ],
        40,
    );
    add("AirlinerEngineLips", lip, Material::Metal, METAL);
    let liner = open_lathe(
        base,
        DVec3::Z,
        &[(FAN_BACK + 0.05, 0.86 * r), (0.3, 0.875 * r)],
        40,
    );
    add("AirlinerNacelles", liner, Material::SmoothPlastic, GREY);
    let outside = open_lathe(
        base,
        DVec3::Z,
        &[
            (0.16, 0.995 * r),
            (0.45, 1.03 * r),
            (1.6, 1.0 * r),
            (3.1, 0.82 * r),
            (3.6, 0.66 * r),
            (3.45, 0.62 * r),
        ],
        40,
    );
    add("AirlinerNacelles", outside, Material::SmoothPlastic, WHITE);
    // The fan: a dark face across the duct, its blades swept across the
    // airflow, a grey spinner in the middle.
    let face = shapes::lathe(
        base + DVec3::Z * FAN_BACK,
        DVec3::Z,
        &[(0.0, 0.87 * r), (0.04, 0.87 * r)],
        40,
        false,
    );
    add("AirlinerFans", face, Material::SmoothPlastic, DARK);
    for k in 0..FAN_BLADES {
        let a = std::f64::consts::TAU * k as f64 / FAN_BLADES as f64;
        let out = DVec3::new(a.cos(), a.sin(), 0.0);
        let round = DVec3::Z.cross(out);
        // Its chord turned 50° from the fan's face.
        let chord =
            (round * 50f64.to_radians().cos() + DVec3::Z * 50f64.to_radians().sin()).normalize();
        let at = base + DVec3::Z * (FAN_BACK - 0.14);
        let blade = shapes::bar(
            at + out * 0.26 * r,
            at + out * 0.85 * r,
            0.3,
            0.025,
            out.cross(chord),
            0.0,
        );
        add("AirlinerFans", blade, Material::Metal, BLADES);
    }
    let spinner = shapes::lathe(
        base + DVec3::Z * FAN_BACK,
        -DVec3::Z,
        &[
            (0.0, 0.3 * r),
            (0.15, 0.27 * r),
            (0.32, 0.17 * r),
            (0.45, 0.0),
        ],
        32,
        false,
    );
    add("AirlinerSpinners", spinner, Material::Metal, METAL);
    // The exhaust: a dark ring round the core's grey cone.
    let ring = shapes::lathe(
        base + DVec3::Z * 3.42,
        DVec3::Z,
        &[(0.0, 0.64 * r), (0.04, 0.64 * r)],
        40,
        false,
    );
    add("AirlinerFans", ring, Material::SmoothPlastic, DARK);
    let cone = shapes::lathe(
        base + DVec3::Z * 3.5,
        DVec3::Z,
        &[(0.0, 0.5 * r), (0.5, 0.36 * r), (0.95, 0.0)],
        32,
        false,
    );
    add("AirlinerExhausts", cone, Material::Metal, GREY);
    // The pylon: from the nacelle's top up into the wing, a thin
    // upright aerofoil whose top runs back under the wing past its
    // trailing edge.
    let x = side * ENGINE_OUT;
    let top = base.y + 0.8 * r;
    let wing_under = under_wing(ENGINE_OUT) + 0.45;
    let (low_lead, low_back) = (base.z + 0.9, base.z + 3.4);
    let (high_lead, high_back) = (
        wing_lead_z(ENGINE_OUT) + 0.1,
        wing_trail_z(ENGINE_OUT) + 0.9,
    );
    let pylon = wing_surface(
        |u| {
            DVec3::new(
                x,
                top + (wing_under - top) * u,
                low_lead + (high_lead - low_lead) * u,
            )
        },
        |u| (low_back - low_lead) + ((high_back - high_lead) - (low_back - low_lead)) * u,
        |u| 0.42 / ((low_back - low_lead) + ((high_back - high_lead) - (low_back - low_lead)) * u),
        DVec3::X,
        8,
    );
    add(
        "AirlinerPylons",
        facing_out(pylon),
        Material::SmoothPlastic,
        WHITE,
    );
}
