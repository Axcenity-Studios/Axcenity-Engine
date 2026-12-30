//! How many gutters and downspouts a roof gets (`roof_edges::GutterLayout`):
//! Automatic, the default for a new roof, as a builder would lay them out;
//! AtEveryEnd, as houses saved before the choice keep them.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};

use crate::floor_plan_roof_tests::at_every_end;
use crate::floor_plan_tests::{floor_plan, make, parts, room, wall};

fn roof(world: &mut World, plan: InstanceId, shape: &str) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    let shape = Value::EnumItem(EnumItem {
        enum_name: "PlanRoofShape".to_owned(),
        item: shape.to_owned(),
    });
    world.set_property(id, "Shape", shape).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

/// A 30 by 20 house under a gable roof, a 12 by 10 wing off its back under
/// its own lower gable roof, and a 12 long porch along its front: the
/// house's roof, the wing's and the porch.
fn house_with_small_roofs(world: &mut World) -> (InstanceId, InstanceId, InstanceId) {
    let plan = floor_plan(world);
    for (a, b, height) in [
        ((0.0, 0.0), (30.0, 0.0), 0.0),
        ((30.0, 0.0), (30.0, 20.0), 0.0),
        ((30.0, 20.0), (18.0, 20.0), 0.0),
        ((18.0, 20.0), (0.0, 20.0), 0.0),
        ((0.0, 20.0), (0.0, 0.0), 0.0),
        ((18.0, 20.0), (18.0, 30.0), 7.0),
        ((18.0, 30.0), (30.0, 30.0), 7.0),
        ((30.0, 30.0), (30.0, 20.0), 7.0),
    ] {
        let id = wall(world, plan, a, b);
        if height > 0.0 {
            world
                .set_property(id, "Height", Value::Number(height))
                .unwrap();
        }
    }
    room(world, plan, (10.0, 10.0));
    let wing = room(world, plan, (24.0, 25.0));
    let main = roof(world, plan, "Gable");
    let wing_roof = roof(world, plan, "Gable");
    world
        .set_property(wing, "Roof", Value::Instance(Some(wing_roof)))
        .unwrap();
    let porch = world.create(ClassName::PlanPorch).unwrap();
    for (name, (x, y)) in [("Start", (4.0, 0.0)), ("End", (16.0, 0.0))] {
        world
            .set_property(porch, name, Value::Vector2(Vector2::new(x, y)))
            .unwrap();
    }
    world.set_parent(porch, Some(plan)).unwrap();
    (main, wing_roof, porch)
}

/// How many gutters and downspouts `item` made.
fn counted(world: &World, item: InstanceId) -> (usize, usize) {
    let made = parts(world, &[item]);
    let count = |name: &str| made.iter().filter(|(n, ..)| n == name).count();
    (count("Gutter"), count("Downspout"))
}

#[test]
fn automatic_gutters_leave_small_roofs_bare_and_drain_each_run_with_few_downspouts() {
    let mut world = World::new();
    let (main, wing, porch) = house_with_small_roofs(&mut world);
    make(&mut world);
    // The house's two eaves, 33 long (about 11.5 m): a gutter each and
    // one downspout at its far end; the front one stops at the sides of
    // the porch's roof, which rises over it, a downspout on each piece.
    // The wing's and the porch's eaves are under 18 long: no gutters
    // there at all.
    assert_eq!(counted(&world, main), (3, 3));
    assert_eq!(counted(&world, wing), (0, 0));
    assert_eq!(counted(&world, porch), (0, 0));

    // As houses saved before kept them: a gutter on every eave, a
    // downspout at each end of each (the porch takes the house's).
    at_every_end(&mut world, main);
    at_every_end(&mut world, wing);
    make(&mut world);
    // (The front gutter's two pieces each a downspout at both ends.)
    assert_eq!(counted(&world, main), (3, 6));
    // (The wing's back eave runs into the house: its downspouts there
    // would stand inside, so they're left out, `roof_joins.rs`.)
    assert_eq!(counted(&world, wing), (2, 2));
    assert_eq!(counted(&world, porch), (1, 2));
}

#[test]
fn a_long_eave_gets_a_downspout_for_every_34_units_and_a_hip_roof_at_spread_corners() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    for (a, b) in [
        ((0.0, 0.0), (70.0, 0.0)),
        ((70.0, 0.0), (70.0, 20.0)),
        ((70.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        wall(&mut world, plan, a, b);
    }
    // Gable: eaves 73 long, so three downspouts each, one at each end and
    // one in the middle.
    let gable = roof(&mut world, plan, "Gable");
    make(&mut world);
    assert_eq!(counted(&world, gable), (2, 6));
    // Hip: one gutter round it, 186 long, so six downspouts, but only four
    // outside corners to put them at: all four.
    world.destroy(gable).unwrap();
    let hip = roof(&mut world, plan, "Hip");
    make(&mut world);
    assert_eq!(counted(&world, hip), (1, 4));
}

fn by_hand(world: &mut World, roof: InstanceId) {
    let layout = Value::EnumItem(EnumItem {
        enum_name: "PlanRoofGutterLayout".to_owned(),
        item: "ByHand".to_owned(),
    });
    world.set_property(roof, "GutterLayout", layout).unwrap();
}

fn mark(world: &mut World, plan: InstanceId, class: ClassName, (x, y): (f32, f32)) -> InstanceId {
    let id = world.create(class).unwrap();
    world
        .set_property(id, "Point", Value::Vector2(Vector2::new(x, y)))
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

fn box_house(world: &mut World, (w, d): (f32, f32), shape: &str) -> (InstanceId, InstanceId) {
    let plan = floor_plan(world);
    for (a, b) in [
        ((0.0, 0.0), (w, 0.0)),
        ((w, 0.0), (w, d)),
        ((w, d), (0.0, d)),
        ((0.0, d), (0.0, 0.0)),
    ] {
        wall(world, plan, a, b);
    }
    let roof = roof(world, plan, shape);
    (plan, roof)
}

#[test]
fn by_hand_a_gutter_hangs_only_on_the_eave_picked_and_a_downspout_where_its_put() {
    let mut world = World::new();
    let (plan, roof) = box_house(&mut world, (30.0, 20.0), "Gable");
    by_hand(&mut world, roof);
    make(&mut world);
    // Nothing placed yet: no gutters at all.
    assert_eq!(counted(&world, roof), (0, 0));
    // A gutter by the front eave (y = 0, its edge out past the wall).
    let gutter = mark(&mut world, plan, ClassName::PlanGutter, (15.0, -1.0));
    make(&mut world);
    assert_eq!(counted(&world, roof), (1, 0));
    // A downspout near its left end, and one nowhere near a gutter (the
    // back eave has none), which makes nothing.
    mark(&mut world, plan, ClassName::PlanDownspout, (1.0, -1.0));
    mark(&mut world, plan, ClassName::PlanDownspout, (15.0, 21.0));
    make(&mut world);
    assert_eq!(counted(&world, roof), (1, 1));
    // Moved to the back eave, the gutter takes the far downspout.
    world
        .set_property(gutter, "Point", Value::Vector2(Vector2::new(15.0, 21.0)))
        .unwrap();
    make(&mut world);
    assert_eq!(counted(&world, roof), (1, 1));
}

#[test]
fn by_hand_on_a_hip_roof_side_by_side_eaves_make_one_gutter_capped_at_its_ends() {
    let mut world = World::new();
    let (plan, roof) = box_house(&mut world, (30.0, 20.0), "Hip");
    by_hand(&mut world, roof);
    mark(&mut world, plan, ClassName::PlanGutter, (15.0, -1.0));
    mark(&mut world, plan, ClassName::PlanGutter, (31.0, 10.0));
    make(&mut world);
    let made = parts(&world, &[roof]);
    let count = |name: &str| made.iter().filter(|(n, ..)| n == name).count();
    assert_eq!(count("Gutter"), 1, "round the corner in one piece");
    assert_eq!(count("GutterCap"), 2);
}

#[test]
fn laid_out_gives_where_a_roofs_eaves_gutters_and_downspouts_are() {
    use crate::floor_plan::{Layout, Plan, gutters_laid_out};
    let mut world = World::new();
    let (plan, roof) = box_house(&mut world, (30.0, 20.0), "Gable");
    let read = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&read);
    let laid = gutters_laid_out(&read, &layout, &read.roofs[0]);
    // Two runs of eaves (front and back), a gutter on each, a downspout
    // at each's far end.
    assert_eq!(laid.eaves.len(), 2);
    assert_eq!(laid.gutters.len(), 2);
    assert_eq!(laid.downspouts.len(), 2);
    assert!(laid.gutters.iter().any(|g| g.y < 0.0) && laid.gutters.iter().any(|g| g.y > 20.0));
    // Placed by hand there, the house gets the same.
    by_hand(&mut world, roof);
    for &at in &laid.gutters {
        mark(&mut world, plan, ClassName::PlanGutter, (at.x, at.y));
    }
    for &at in &laid.downspouts {
        mark(&mut world, plan, ClassName::PlanDownspout, (at.x, at.y));
    }
    make(&mut world);
    assert_eq!(counted(&world, roof), (2, 2));
}
