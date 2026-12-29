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
fn an_outline_reads_anticlockwise_without_repeats_keeping_corners_on_a_side() {
    // Clockwise, with a repeated point, a corner halfway along a side (it
    // stays, to be dragged) and the first point again at the end.
    let read = drawn_outline("0 0, 0 20, 0 20, 30 20, 30 10, 30 0, 0 0");
    assert_eq!(read.len(), 5, "{read:?}");
    for corner in [
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 10.0),
        (30.0, 20.0),
        (0.0, 20.0),
    ] {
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

#[test]
fn gable_ends_chosen_on_the_long_sides_turn_the_ridge_across() {
    let mut world = World::new();
    let plan = house(&mut world);
    let roof = drawn(&mut world, plan, "Gable", "");
    let ends = |world: &World| -> Vec<Vec3> {
        made(world, plan, roof)
            .0
            .iter()
            .filter(|b| b.name == "Gable")
            .map(|b| b.center)
            .collect()
    };
    // Along the long sides, the ridge runs from end to end: its gables
    // stand over the short walls (x 0 and 30).
    let along = ends(&world);
    assert!(!along.is_empty());
    assert!(along.iter().all(|c| c.x < 2.0 || c.x > 28.0), "{along:?}");
    // Gable ends chosen on the long sides, by a point on each.
    world
        .set_property(roof, "GableEnds", Value::String("15 0, 15 20".to_owned()))
        .unwrap();
    let across = ends(&world);
    assert!(!across.is_empty());
    assert!(across.iter().all(|c| c.z < 2.0 || c.z > 18.0), "{across:?}");
    // Its peak is higher: the slopes climb half the long way.
    let read = Plan::of(&world, plan).unwrap();
    let turned = crate::floor_plan::roof_reach(&read, &read.roofs[0]);
    world
        .set_property(roof, "GableEnds", Value::String(String::new()))
        .unwrap();
    let read = Plan::of(&world, plan).unwrap();
    let plain = crate::floor_plan::roof_reach(&read, &read.roofs[0]);
    assert!(turned.peak.unwrap().y > plain.peak.unwrap().y + 2.0);
}

#[test]
fn a_roofs_reach_has_its_peak_its_height_over_its_eaves() {
    let mut world = World::new();
    let plan = house(&mut world);
    let roof = drawn(&mut world, plan, "Hip", "0 0, 30 0, 30 20, 0 20");
    world
        .set_property(roof, "Height", Value::Number(6.0))
        .unwrap();
    let read = Plan::of(&world, plan).unwrap();
    let reach = crate::floor_plan::roof_reach(&read, &read.roofs[0]);
    assert_eq!(reach.outlines.len(), 1);
    let peak = reach.peak.unwrap();
    // The top surface: a little over the Height, by the slab.
    let over = peak.y - reach.base;
    assert!((6.0..7.0).contains(&over), "{over}");
    assert!(
        (peak.x - 15.0).abs() < 5.5 && (peak.z - 10.0).abs() < 0.5,
        "{peak}"
    );
}

#[test]
fn gable_ends_chosen_by_hand_make_one_end_hipped_or_none_a_hip_roof() {
    use crate::floor_plan::{gable_points, roof_ends};
    let mut world = World::new();
    let plan = house(&mut world);
    let roof = drawn(&mut world, plan, "Gable", "");
    let ends = |world: &World| {
        let read = Plan::of(world, plan).unwrap();
        let mut all = roof_ends(&read, &read.roofs[0]);
        assert_eq!(all.len(), 1);
        all.remove(0)
    };
    // Worked out: the two short ends.
    let (outline, auto) = ends(&world);
    assert_eq!(
        auto.iter().filter(|&&e| e).count(),
        2,
        "{outline:?} {auto:?}"
    );
    // Only the end at x 30: the other end hips.
    world
        .set_property(roof, "GableEnds", Value::String("30 10".to_owned()))
        .unwrap();
    let (outline, one) = ends(&world);
    let at: Vec<usize> = (0..one.len()).filter(|&i| one[i]).collect();
    assert_eq!(at.len(), 1, "{one:?}");
    let (a, b) = (outline[at[0]], outline[(at[0] + 1) % outline.len()]);
    assert!(a.x > 29.0 && b.x > 29.0, "{a} {b}");
    let (blocks, _) = made(&world, plan, roof);
    assert!(blocks.iter().any(|b| b.name == "Gable"));
    // None: every edge slopes.
    world
        .set_property(roof, "GableEnds", Value::String("none".to_owned()))
        .unwrap();
    assert!(ends(&world).1.iter().all(|&e| !e));
    let (blocks, _) = made(&world, plan, roof);
    assert!(!blocks.iter().any(|b| b.name == "Gable"));
    // Two side by side can't both be ends: the first stays.
    world
        .set_property(roof, "GableEnds", Value::String("30 10, 15 20".to_owned()))
        .unwrap();
    assert_eq!(ends(&world).1.iter().filter(|&&e| e).count(), 1);
    assert_eq!(gable_points("1 x"), None);
    assert_eq!(gable_points("none"), Some(Vec::new()));
}
