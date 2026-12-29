//! The airliner's gear: the nose gear's leg with its drag brace, taxi
//! light and the two small doors beside it; each main gear's leg,
//! its bright sliding piston and torque links, the side brace up to the
//! wing's root and the drag strut forward, the door on its outer side,
//! and grey hubs in every wheel.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner::{
    GREY, MAIN_GEAR, MAIN_OUT, MAIN_WHEEL, NOSE_GEAR, NOSE_WHEEL, TYRE, WHITE, fuselage_at,
    in_units, under_wing, wheel,
};
use super::airliner_engines::METAL;
use crate::street_kit::{Part, put, shapes};

/// The wheels' hubs, a darker grey than the legs.
const HUB: Color3 = Color3::new(0.45, 0.46, 0.48);

/// A pair of wheels on an axle along X at `at`, `apart` between their
/// middles, with a hub in each one's outer face.
fn wheels(parts: &mut Vec<Part>, at: DVec3, apart: f64, radius: f64, width: f64) {
    for dx in [-apart / 2.0, apart / 2.0] {
        let middle = at + DVec3::X * dx;
        put(
            parts,
            Part::new(
                "AirlinerTyres",
                in_units(wheel(middle, radius, width)),
                Material::Rubber,
                TYRE,
            ),
        );
        let out = DVec3::X * dx.signum();
        let hub = shapes::lathe(
            middle + out * (width / 2.0 - 0.02),
            out,
            &[
                (0.0, 0.6 * radius),
                (0.03, 0.55 * radius),
                (0.05, 0.2 * radius),
            ],
            20,
            false,
        );
        put(
            parts,
            Part::new("AirlinerHubs", in_units(hub), Material::Metal, HUB),
        );
    }
}

fn strut(parts: &mut Vec<Part>, a: DVec3, b: DVec3, radius: f64, color: Color3) {
    put(
        parts,
        Part::new(
            "AirlinerGear",
            in_units(shapes::tube(&[a, b], radius, 12)),
            Material::Metal,
            color,
        ),
    );
}

fn door(parts: &mut Vec<Part>, body: Body) {
    put(
        parts,
        Part::new(
            "AirlinerGearDoors",
            in_units(body),
            Material::SmoothPlastic,
            WHITE,
        ),
    );
}

/// The nose gear and the two main gears.
pub(super) fn gear(parts: &mut Vec<Part>) {
    // The nose gear: a leg from the bay down to the axle, its lower part
    // the bright piston; a drag brace forward up into the bay; the taxi
    // light on the leg's front; a door hanging down each side of the bay.
    let belly = fuselage_at(NOSE_GEAR).1;
    let z = NOSE_GEAR;
    strut(
        parts,
        DVec3::new(0.0, belly + 0.2, z),
        DVec3::new(0.0, 1.0, z),
        0.1,
        GREY,
    );
    strut(
        parts,
        DVec3::new(0.0, 1.05, z),
        DVec3::new(0.0, NOSE_WHEEL, z),
        0.065,
        METAL,
    );
    strut(
        parts,
        DVec3::new(0.0, 1.35, z - 0.05),
        DVec3::new(0.0, fuselage_at(z - 1.3).1 + 0.15, z - 1.3),
        0.05,
        GREY,
    );
    let axle = shapes::tube(
        &[
            DVec3::new(-0.3, NOSE_WHEEL, z),
            DVec3::new(0.3, NOSE_WHEEL, z),
        ],
        0.05,
        10,
    );
    put(
        parts,
        Part::new("AirlinerGear", in_units(axle), Material::Metal, GREY),
    );
    wheels(
        parts,
        DVec3::new(0.0, NOSE_WHEEL, z),
        0.54,
        NOSE_WHEEL,
        0.24,
    );
    let light = shapes::lathe(
        DVec3::new(0.0, 1.28, z - 0.1),
        -DVec3::Z,
        &[(0.0, 0.09), (0.05, 0.08)],
        16,
        false,
    );
    put(
        parts,
        Part::new(
            "AirlinerLightsWhite",
            in_units(light),
            Material::Neon,
            Color3::new(1.0, 0.97, 0.9),
        ),
    );
    // The doors: small, beside the leg and just behind it, as in the
    // photos.
    for x in [-0.36, 0.36] {
        door(
            parts,
            shapes::bar(
                DVec3::new(x, belly + 0.05, z + 0.3),
                DVec3::new(x, belly - 0.42, z + 0.3),
                0.5,
                0.03,
                DVec3::X,
                0.0,
            ),
        );
    }
    // Each main gear: a leg from the wing down to the axle with its
    // piston and torque links; a side brace in to the wing's root and a
    // drag strut forward; a door on the leg's outer side.
    for side in [-1.0, 1.0] {
        let x = side * MAIN_OUT;
        let z = MAIN_GEAR;
        let wing = under_wing(MAIN_OUT) + 0.2;
        strut(
            parts,
            DVec3::new(x, wing, z),
            DVec3::new(x, 1.3, z),
            0.15,
            GREY,
        );
        strut(
            parts,
            DVec3::new(x, 1.35, z),
            DVec3::new(x, MAIN_WHEEL, z),
            0.1,
            METAL,
        );
        // The torque links: two short arms ahead of the piston.
        strut(
            parts,
            DVec3::new(x, 1.32, z - 0.05),
            DVec3::new(x, 1.05, z - 0.28),
            0.035,
            GREY,
        );
        strut(
            parts,
            DVec3::new(x, 1.05, z - 0.28),
            DVec3::new(x, 0.8, z - 0.05),
            0.035,
            GREY,
        );
        let inner = side * (MAIN_OUT - 1.7);
        strut(
            parts,
            DVec3::new(x, 2.0, z),
            DVec3::new(inner, under_wing(MAIN_OUT - 1.7) + 0.15, z),
            0.07,
            GREY,
        );
        strut(
            parts,
            DVec3::new(x, 2.1, z),
            DVec3::new(x, under_wing(MAIN_OUT) + 0.15, z - 1.2),
            0.07,
            GREY,
        );
        let axle = shapes::tube(
            &[
                DVec3::new(x - 0.5, MAIN_WHEEL, z),
                DVec3::new(x + 0.5, MAIN_WHEEL, z),
            ],
            0.08,
            10,
        );
        put(
            parts,
            Part::new("AirlinerGear", in_units(axle), Material::Metal, GREY),
        );
        wheels(parts, DVec3::new(x, MAIN_WHEEL, z), 0.92, MAIN_WHEEL, 0.38);
        door(
            parts,
            shapes::bar(
                DVec3::new(x + side * 0.24, 1.25, z + 0.05),
                DVec3::new(x + side * 0.24, wing - 0.05, z + 0.05),
                1.0,
                0.03,
                DVec3::X,
                0.0,
            ),
        );
    }
}
