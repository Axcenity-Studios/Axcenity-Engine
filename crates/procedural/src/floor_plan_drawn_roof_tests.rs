//! Roofs drawn by hand (PlanRoof `Outline`): any outline, on walls or
//! off them, in place of the walls' own.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::{Vec2, Vec3};

use crate::building::Block;
use crate::floor_plan::{Layout, Plan, drawn_outline, outline_text, roof_blocks};
use crate::floor_plan_tests::{floor_plan, wall};

/// A 30 by 20 house (walls 10 high, 1 thick, along the walls' middles).
fn house(world: &mut World) -> InstanceId {
    let plan = floor_plan(world);
    wall(world, plan, (0.0, 0.0), (30.0, 0.0));
    wall(world, plan, (30.0, 0.0), (30.0, 20.0));
    wall(world, plan, (30.0, 20.0), (0.0, 20.0));
    wall(world, plan, (0.0, 20.0), (0.0, 0.0));
    plan
}

/// A roof of `shape` drawn round `outline` on `plan`.
fn drawn(world: &mut World, plan: InstanceId, shape: &str, outline: &str) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            id,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: shape.to_owned(),
            }),
        )
        .unwrap();
    world
        .set_property(id, "Outline", Value::String(outline.to_owned()))
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

/// `roof`'s blocks, and the outlines it covers.
fn made(world: &World, plan: InstanceId, roof: InstanceId) -> (Vec<Block>, Vec<Vec<Vec2>>) {
    let read = Plan::of(world, plan).unwrap();
    let layout = Layout::of(&read);
    let roof = read.roofs.iter().find(|r| r.id == roof).unwrap();
    let outlines = layout.roof_outlines(&read, roof);
    (roof_blocks(&read, &outlines, roof), outlines)
}

/// The lowest and highest corners of `blocks` named `name`, on X, Y and Z.
fn reach(blocks: &[Block], name: &str) -> (Vec3, Vec3) {
    let mut low = Vec3::splat(f32::MAX);
    let mut high = Vec3::splat(f32::MIN);
    for b in blocks.iter().filter(|b| b.name == name) {
        // A wedge's corners are its box's, less the top front edge.
        let wedge = matches!(b.look, crate::building::Look::Part { wedge: true, .. });
        for x in [-0.5, 0.5] {
            for y in [-0.5, 0.5] {
                for z in [-0.5, 0.5] {
                    if wedge && y > 0.0 && z < 0.0 {
                        continue;
                    }
                    let p = b.center + b.rotation * (b.size * Vec3::new(x, y, z));
                    low = low.min(p);
                    high = high.max(p);
                }
            }
        }
    }
    (low, high)
}

#[test]
fn an_outline_reads_anticlockwise_without_repeats_or_straight_through_corners() {
    // Clockwise, with a repeated point, a corner halfway along a side and
    // the first point again at the end.
    let read = drawn_outline("0 0, 0 20, 0 20, 30 20, 30 10, 30 0, 0 0");
    assert_eq!(read.len(), 4, "{read:?}");
    for corner in [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)] {
        assert!(read.contains(&Vec2::new(corner.0, corner.1)), "{read:?}");
    }
    assert!(crate::building::area(&read) > 0.0);
    // Written back, it reads the same.
    assert_eq!(drawn_outline(&outline_text(&read)), read);
    // Nothing usable: empty, too few corners, a bad number, crossing
    // itself (a bow tie), or flat.
    for text in [
        "",
        "0 0, 10 0",
        "0 0, 10 x, 10 10",
        "0 0, 10 10, 10 0, 0 10",
        "0 0, 10 0, 20 0",
    ] {
        assert!(drawn_outline(text).is_empty(), "{text}");
    }
}

#[test]
fn a_drawn_roof_covers_its_own_outline_not_the_walls() {
    let mut world = World::new();
    let plan = house(&mut world);
    // Over the left half of the house only.
    let roof = drawn(&mut world, plan, "Gable", "0 0, 15 0, 15 20, 0 20");
    let (blocks, outlines) = made(&world, plan, roof);
    assert_eq!(outlines.len(), 1);
    assert_eq!(outlines[0].len(), 4);
    // Its slopes reach the overhang (1) and half a wall past the outline
    // and no further: to x 16.5 on the right, not over the other half.
    let (low, high) = reach(&blocks, "Roof");
    assert!(high.x < 17.0 && high.x > 16.0, "{low} {high}");
    assert!(low.x < -1.0 && low.x > -2.0, "{low} {high}");
    // It stands on the walls' tops, 10.
    assert!(low.y > 9.0 && low.y < 10.5, "{low}");
}

#[test]
fn a_drawn_roof_off_the_walls_stands_at_the_walls_height_or_its_base() {
    let mut world = World::new();
    let plan = house(&mut world);
    // Out past the front wall, over nothing (a porch on posts).
    let roof = drawn(&mut world, plan, "Hip", "5 -10, 25 -10, 25 -2, 5 -2");
    let (blocks, _) = made(&world, plan, roof);
    let (low, high) = reach(&blocks, "Roof");
    assert!(low.z > -12.5 && high.z < 0.5, "{low} {high}");
    assert!(low.y > 9.0 && low.y < 10.5, "{low}");
    // Its Base raises the whole roof.
    world
        .set_property(roof, "Base", Value::Number(14.0))
        .unwrap();
    let (blocks, _) = made(&world, plan, roof);
    let (raised, _) = reach(&blocks, "Roof");
    assert!((raised.y - low.y - 4.0).abs() < 0.01, "{raised} {low}");
}

#[test]
fn every_roof_shape_builds_over_a_drawn_l_shape() {
    for shape in [
        "Flat",
        "Shed",
        "Gable",
        "Hip",
        "Gambrel",
        "Mansard",
        "Saltbox",
        "DutchGable",
        "ClippedGable",
        "Pyramid",
    ] {
        let mut world = World::new();
        let plan = house(&mut world);
        let roof = drawn(
            &mut world,
            plan,
            shape,
            "0 0, 30 0, 30 20, 15 20, 15 8, 0 8",
        );
        let (blocks, _) = made(&world, plan, roof);
        assert!(blocks.iter().any(|b| b.name == "Roof"), "{shape}");
        // Nothing past the outline (0..30 by 0..20) by more than half a
        // wall and the overhang (a saltbox's lower back eave reaches out
        // further, up to 3), give or take a slab's thickness.
        let (low, high) = reach(&blocks, "Roof");
        assert!(
            high.x < 33.5 && high.z < 23.5 && low.x > -3.5 && low.z > -3.5,
            "{shape} {low} {high}"
        );
    }
}

#[test]
fn an_empty_outline_keeps_the_walls_roof() {
    let mut world = World::new();
    let plan = house(&mut world);
    let roof = drawn(&mut world, plan, "Gable", "");
    let (_, outlines) = made(&world, plan, roof);
    assert_eq!(outlines.len(), 1);
    let read = Plan::of(&world, plan).unwrap();
    assert_eq!(outlines, Layout::of(&read).outlines(&read));
}
