//! Where a plan's roofs meet (`floor_plan/roof_joins.rs`): a wing's roof
//! carried on into the house's and meeting it in valleys, a porch roof
//! rising to the house wall, and nothing of one roof inside another.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::Vec3;

use crate::floor_plan_tests::{floor_plan, make, parts, wall};

/// An L house: a 30 by 20 main block and a 14 by 12 wing off its east
/// side (walls 10 high, the wall between them too).
fn l_house(world: &mut World) -> InstanceId {
    let plan = floor_plan(world);
    for (a, b) in [
        ((0.0, 0.0), (30.0, 0.0)),
        ((30.0, 0.0), (30.0, 6.0)),
        ((30.0, 6.0), (30.0, 18.0)),
        ((30.0, 18.0), (30.0, 20.0)),
        ((30.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
        ((30.0, 6.0), (44.0, 6.0)),
        ((44.0, 6.0), (44.0, 18.0)),
        ((44.0, 18.0), (30.0, 18.0)),
    ] {
        wall(world, plan, a, b);
    }
    plan
}

/// A roof of `shape` drawn round `outline`, standing at `base` (0 for its
/// walls) at `pitch` degrees (0 for the default).
fn drawn(
    world: &mut World,
    plan: InstanceId,
    shape: &str,
    outline: &str,
    (base, pitch): (f64, f64),
) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    let shape = Value::EnumItem(EnumItem {
        enum_name: "PlanRoofShape".to_owned(),
        item: shape.to_owned(),
    });
    world.set_property(id, "Shape", shape).unwrap();
    world
        .set_property(id, "Outline", Value::String(outline.to_owned()))
        .unwrap();
    if base > 0.0 {
        world.set_property(id, "Base", Value::Number(base)).unwrap();
    }
    if pitch > 0.0 {
        world
            .set_property(id, "Pitch", Value::Number(pitch))
            .unwrap();
    }
    world.set_parent(id, Some(plan)).unwrap();
    id
}

const MAIN: &str = "0 0, 30 0, 30 20, 0 20";
const WING: &str = "30 6, 44 6, 44 18, 30 18";
const PORCH: &str = "7 -7, 23 -7, 23 0, 7 0";

/// Whether `at` is well inside the main block's walls.
fn in_main(at: Vec3) -> bool {
    at.x > 0.6 && at.x < 29.4 && at.z > 0.6 && at.z < 19.4
}

#[test]
fn a_wings_roof_runs_on_into_the_houses_and_meets_it_in_flashed_valleys() {
    let mut world = World::new();
    let plan = l_house(&mut world);
    let main = drawn(&mut world, plan, "Hip", MAIN, (0.0, 0.0));
    let wing = drawn(&mut world, plan, "Gable", WING, (0.0, 0.0));
    make(&mut world);
    let (main_parts, wing_parts) = (parts(&world, &[main]), parts(&world, &[wing]));
    // The wing's slopes carry on past the wall between them, into the
    // house's roof...
    assert!(
        wing_parts
            .iter()
            .any(|(n, c, ..)| n == "Roof" && c.x < 29.0),
        "the wing's roof stops at the wall"
    );
    // ...but its eaves' gutters, its gable end and its downspouts stop
    // short of the house: nothing of them stands inside it.
    for (name, center, ..) in &wing_parts {
        if ["Gutter", "Downspout", "Gable", "SplashBlock", "Fascia"].contains(&name.as_str()) {
            assert!(!in_main(*center), "wing {name} inside the house: {center}");
        }
    }
    // Nor the house's on the wing's side.
    for (name, center, ..) in &main_parts {
        if ["Gutter", "Downspout", "SplashBlock"].contains(&name.as_str()) {
            let in_wing = center.x > 30.6 && center.x < 43.4 && center.z > 6.6 && center.z < 17.4;
            assert!(!in_wing, "house {name} inside the wing: {center}");
        }
    }
    // Flashed down each valley, on both roofs.
    let valleys = |made: &[(String, Vec3, Vec3, bool)]| {
        made.iter().filter(|(n, ..)| n == "ValleyFlashing").count()
    };
    assert!(valleys(&wing_parts) > 0, "no valley flashing on the wing");
    assert!(valleys(&main_parts) > 0, "no valley flashing on the house");
}

#[test]
fn a_low_porch_roof_rises_to_the_house_wall_flashed_and_a_steep_one_slopes_down_to_it() {
    let mut world = World::new();
    let plan = l_house(&mut world);
    let _main = drawn(&mut world, plan, "Hip", MAIN, (0.0, 0.0));
    let porch = drawn(&mut world, plan, "Gable", PORCH, (7.0, 22.0));
    make(&mut world);
    let made = parts(&world, &[porch]);
    // Flashed up the wall, and no eave, gutter or gable against it.
    assert!(
        made.iter().any(|(n, ..)| n == "WallFlashing"),
        "no flashing up the wall"
    );
    for (name, center, ..) in &made {
        if ["Gutter", "Fascia", "Gable", "Downspout"].contains(&name.as_str()) {
            assert!(center.z < -0.3, "porch {name} at the wall: {center}");
        }
    }
    // Its slope climbs to the wall, under the house's eaves (10 high).
    let top = made
        .iter()
        .filter(|(n, ..)| n == "Roof")
        .map(|(_, c, ..)| c)
        .fold(Vec3::splat(f32::MIN), |a, &c| if c.y > a.y { c } else { a });
    assert!(top.z > -2.0, "its highest slab isn't by the wall: {top}");
    assert!(top.y < 10.0, "it climbs over the house's eaves: {top}");

    // Too steep to stay under the eaves: it slopes down to the wall as a
    // roof of its own.
    world
        .set_property(porch, "Pitch", Value::Number(45.0))
        .unwrap();
    make(&mut world);
    let made = parts(&world, &[porch]);
    assert!(!made.iter().any(|(n, ..)| n == "WallFlashing"));
}

#[test]
fn a_wing_on_a_gable_end_rises_to_the_gable_wall_flashed() {
    let mut world = World::new();
    let plan = l_house(&mut world);
    // The house's gambrel ends in a gable wall on the wing's side.
    let _main = drawn(&mut world, plan, "Gambrel", MAIN, (0.0, 0.0));
    let wing = drawn(&mut world, plan, "Hip", WING, (0.0, 0.0));
    make(&mut world);
    let made = parts(&world, &[wing]);
    assert!(
        made.iter().any(|(n, ..)| n == "WallFlashing"),
        "no flashing up the gable wall"
    );
    for (name, center, ..) in &made {
        assert!(
            center.x > 29.8,
            "wing {name} through the gable wall: {center}"
        );
    }
}
