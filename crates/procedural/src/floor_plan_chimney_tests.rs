//! Chimneys (`floor_plan/chimneys.rs`): outside against a wall or up
//! through the roof, as tall as building codes ask, with flashing and a
//! cricket where the roof meets them.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::Vec2;

use crate::building::Block;
use crate::floor_plan::{FaceKind, Layout, Plan, chimney_blocks, chimney_footprint, roof_faces};
use crate::floor_plan_tests::{floor_plan, wall};

/// Units in a foot.
const FOOT: f32 = 0.3048 / 0.35;

/// A 30 by 20 house with walls round it and a gable roof whose ridge runs
/// along X at Y 10 (the short ends, X 0 and 30, are gables).
fn house(world: &mut World) -> InstanceId {
    house_of(world, 30.0, 20.0)
}

/// The same, `wide` along X and `deep` from front to back (its ridge
/// along the longer way).
fn house_of(world: &mut World, wide: f32, deep: f32) -> InstanceId {
    let plan = floor_plan(world);
    for (a, b) in [
        ((0.0, 0.0), (wide, 0.0)),
        ((wide, 0.0), (wide, deep)),
        ((wide, deep), (0.0, deep)),
        ((0.0, deep), (0.0, 0.0)),
    ] {
        wall(world, plan, a, b);
    }
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            roof,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: "Gable".to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    plan
}

fn chimney(world: &mut World, plan: InstanceId, at: (f32, f32), settings: &[(&str, Value)]) {
    let id = world.create(ClassName::PlanChimney).unwrap();
    world
        .set_property(id, "Point", Value::Vector2(Vector2::new(at.0, at.1)))
        .unwrap();
    for (name, value) in settings {
        world.set_property(id, name, value.clone()).unwrap();
    }
    world.set_parent(id, Some(plan)).unwrap();
}

/// The plan's first chimney's blocks, its footprint and top, and the
/// roof's highest point.
fn made(world: &World, plan: InstanceId) -> (Vec<Block>, [Vec2; 4], f32, f32) {
    let read = Plan::of(world, plan).unwrap();
    let layout = Layout::of(&read);
    let chimney = &read.chimneys[0];
    let (corners, top) = chimney_footprint(&read, &layout, chimney).unwrap();
    let ridge = read
        .roofs
        .iter()
        .flat_map(|roof| roof_faces(&read, &layout.roof_outlines(&read, roof), roof))
        .filter(|face| face.kind != FaceKind::GableEnd)
        .flat_map(|face| face.corners)
        .map(|c| c.y)
        .fold(f32::MIN, f32::max);
    (chimney_blocks(&read, &layout, chimney), corners, top, ridge)
}

fn count(blocks: &[Block], name: &str) -> usize {
    blocks.iter().filter(|b| b.name == name).count()
}

fn top_of(blocks: &[Block], name: &str) -> f32 {
    blocks
        .iter()
        .filter(|b| b.name == name)
        .map(|b| b.center.y + b.size.y / 2.0)
        .fold(f32::MIN, f32::max)
}

#[test]
fn a_chimney_inside_comes_up_through_the_roof_two_feet_over_the_ridge_near_it() {
    let mut world = World::new();
    let plan = house(&mut world);
    // On the front slope, 2 from the ridge: the ridge is within 10 ft.
    chimney(&mut world, plan, (15.0, 8.0), &[]);
    let (blocks, corners, top, ridge) = made(&world, plan);
    // 2 ft over the ridge, or 3 ft over where it comes through just under
    // the ridge, whichever is higher.
    assert!(top >= ridge + 2.0 * FOOT - 1e-3 && top <= ridge + 3.0 * FOOT, "{top} {ridge}");
    // Its crown's top is its top, with 3 corbel courses and 2 pots.
    assert!((top_of(&blocks, "ChimneyCrown") - top).abs() < 1e-3);
    assert_eq!(count(&blocks, "ChimneyCorbel"), 3);
    assert_eq!(count(&blocks, "ChimneyPot"), 2);
    assert_eq!(count(&blocks, "ChimneyBase"), 0);
    assert_eq!(count(&blocks, "ChimneyFlashing"), 1);
    // Its stack starts under the roof and stands where it was put, 2.6
    // by 1.8.
    let stack = blocks.iter().find(|b| b.name == "ChimneyStack").unwrap();
    assert!((stack.center.x - 15.0).abs() < 1e-3 && (stack.center.z - 8.0).abs() < 1e-3);
    assert!((stack.size.x - 2.6).abs() < 1e-3 && (stack.size.z - 1.8).abs() < 1e-3);
    let middle = corners.iter().copied().sum::<Vec2>() / 4.0;
    assert!(middle.distance(Vec2::new(15.0, 8.0)) < 1e-3);
    // The pots stand on the crown.
    for pot in blocks.iter().filter(|b| b.name == "ChimneyPot") {
        assert!((pot.center.y - pot.size.y / 2.0 - top).abs() < 0.01);
    }
}

#[test]
fn a_chimney_low_on_a_slope_stands_two_feet_over_the_roof_ten_feet_up_from_it() {
    let mut world = World::new();
    // A deep house: its ridge, at Y 20, is more than 10 ft from a chimney
    // low on the front slope.
    let plan = house_of(&mut world, 60.0, 40.0);
    chimney(&mut world, plan, (30.0, 4.0), &[]);
    let (blocks, _, top, ridge) = made(&world, plan);
    assert!(top < ridge, "lower than the ridge, far from it: {top} {ridge}");
    // The flashing follows the roof up the stack's sides: its top is the
    // roof's highest point there plus the turn up the stack.
    let flashing = blocks.iter().find(|b| b.name == "ChimneyFlashing").unwrap();
    let roof_high = flashing.center.y + flashing.size.y / 2.0 - 0.15 / 0.35;
    // At least 3 ft over that; on a slope, the roof 10 ft up from it
    // with 2 ft over it is what sets it here.
    assert!(top >= roof_high + 3.0 * FOOT - 0.05, "{top} {roof_high}");
    let rise = (ridge - roof_high) / (20.0 - 4.9);
    let up_there = roof_high + rise * 10.0 * FOOT;
    assert!((top - (up_there + 2.0 * FOOT)).abs() < 0.1, "{top} {up_there}");
}

#[test]
fn a_chimney_outside_stands_on_the_gable_wall_from_the_ground_with_shoulders() {
    let mut world = World::new();
    let plan = house(&mut world);
    // Just outside the west gable wall, near its middle.
    chimney(&mut world, plan, (-1.0, 9.0), &[]);
    let (blocks, corners, top, ridge) = made(&world, plan);
    let read = Plan::of(&world, plan).unwrap();
    let half = read.walls[0].thickness / 2.0;
    // Its back is on the wall's outside face, its front 1.8 out.
    let xs: Vec<f32> = corners.iter().map(|c| c.x).collect();
    let back = xs.iter().copied().fold(f32::MIN, f32::max);
    let front = xs.iter().copied().fold(f32::MAX, f32::min);
    assert!((back + half).abs() < 1e-3, "{back} {half}");
    assert!((back - front - 1.8).abs() < 1e-3);
    // From under the ground, wide at the foot, with a shoulder each side.
    let base = blocks.iter().find(|b| b.name == "ChimneyBase").unwrap();
    assert!(base.center.y - base.size.y / 2.0 < 0.0);
    assert!(base.size.x > 2.6 + 1.0, "{:?}", base.size);
    assert_eq!(count(&blocks, "ChimneyShoulder"), 2);
    // It comes up through the rake's overhang right under the ridge's
    // end: 3 ft over that.
    assert!((top - (ridge + 3.0 * FOOT)).abs() < 0.05, "{top} {ridge}");
    // The stack runs from the shoulders up to the crown.
    let stack = blocks.iter().find(|b| b.name == "ChimneyStack").unwrap();
    assert!((stack.center.y - stack.size.y / 2.0 - (base.center.y + base.size.y / 2.0)).abs() < 1e-3);
}

#[test]
fn a_wide_stack_gets_a_cricket_on_its_high_side_and_a_narrow_one_doesnt() {
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(&mut world, plan, (15.0, 5.0), &[("Width", Value::Number(4.0))]);
    let (blocks, ..) = made(&world, plan);
    let cricket = blocks.iter().find(|b| b.name == "ChimneyCricket").expect("a cricket");
    // Up the slope from the stack (the ridge is at Y 10, so +Z).
    assert!(cricket.center.z > 5.0 + 0.9, "{:?}", cricket.center);
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(&mut world, plan, (15.0, 5.0), &[("Width", Value::Number(2.0))]);
    let (blocks, ..) = made(&world, plan);
    assert_eq!(count(&blocks, "ChimneyCricket"), 0);
}

#[test]
fn no_pots_shows_the_flue_tile_and_a_cap_covers_each_flue() {
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(
        &mut world,
        plan,
        (15.0, 8.0),
        &[
            ("Pots", Value::Number(0.0)),
            ("Cap", Value::Bool(true)),
            ("Corbel", Value::Bool(false)),
        ],
    );
    let (blocks, _, top, _) = made(&world, plan);
    assert_eq!(count(&blocks, "ChimneyPot"), 0);
    assert_eq!(count(&blocks, "ChimneyCorbel"), 0);
    // The tile and its dark hole, then a screen and a lid over it.
    assert_eq!(count(&blocks, "ChimneyFlue"), 2);
    assert_eq!(count(&blocks, "ChimneyCap"), 2);
    assert!(top_of(&blocks, "ChimneyCap") > top + 0.3);
    let flue = blocks.iter().find(|b| b.name == "ChimneyFlue").unwrap();
    assert!(flue.center.y > top, "{} {top}", flue.center.y);
}

#[test]
fn a_chimney_model_is_drawn_above_the_roof_at_the_stacks_size() {
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(
        &mut world,
        plan,
        (15.0, 8.0),
        &[("Model", Value::String("assets/models/chimney.glb".to_owned()))],
    );
    let (blocks, _, top, _) = made(&world, plan);
    let model = blocks.iter().find(|b| b.name == "Chimney").unwrap();
    assert!((model.center.y + model.size.y / 2.0 - top).abs() < 1e-3);
    assert!((model.size.x - 2.6).abs() < 1e-3 && (model.size.z - 1.8).abs() < 1e-3);
    assert_eq!(count(&blocks, "ChimneyCrown"), 0);
    assert_eq!(count(&blocks, "ChimneyFlashing"), 1);
}

