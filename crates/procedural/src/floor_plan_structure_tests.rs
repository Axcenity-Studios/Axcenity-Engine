//! Columns and beams (`floor_plan/structure.rs`): a column stands from
//! its base up to the walls' height or its own, with a wider base and
//! cap; a beam's top is at the walls' tops or its own.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::Vec3;

use crate::building::Look;
use crate::floor_plan::{self, Plan};
use crate::floor_plan_tests::{floor_plan, make, parts};

fn column(world: &mut World, plan: InstanceId, at: (f32, f32), shape: &str) -> InstanceId {
    let id = world.create(ClassName::PlanColumn).unwrap();
    world
        .set_property(id, "Point", Value::Vector2(Vector2::new(at.0, at.1)))
        .unwrap();
    world
        .set_property(
            id,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanColumnShape".to_owned(),
                item: shape.to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

/// The lowest and highest Y of `ids`' parts.
fn span(world: &World, ids: &[InstanceId]) -> (f32, f32) {
    parts(world, ids)
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), (_, at, size, _)| {
            (low.min(at.y - size.y / 2.0), high.max(at.y + size.y / 2.0))
        })
}

#[test]
fn a_column_stands_from_the_floor_to_the_walls_tops_with_a_wider_base_and_cap() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let square = column(&mut world, plan, (4.0, 6.0), "Square");
    make(&mut world);
    let made = parts(&world, &[square]);
    let names: Vec<&str> = made.iter().map(|(n, ..)| n.as_str()).collect();
    assert_eq!(names, ["Column", "ColumnBase", "ColumnCap"]);
    // Walls are 10 high: from 0 to 10, at its point.
    let (low, high) = span(&world, &[square]);
    assert!(
        low.abs() < 1e-3 && (high - 10.0).abs() < 1e-3,
        "{low} {high}"
    );
    for (name, at, size, _) in &made {
        assert!(
            (at.x - 4.0).abs() < 1e-3 && (at.z - 6.0).abs() < 1e-3,
            "{name}"
        );
        let across = if name == "Column" { 1.0 } else { 1.3 };
        assert!(
            (size.x - across).abs() < 1e-3 && (size.z - across).abs() < 1e-3,
            "{name} {size}"
        );
    }
    // Its own height, standing on a raised deck; no trims.
    world
        .set_property(square, "Base", Value::Number(2.0))
        .unwrap();
    world
        .set_property(square, "Height", Value::Number(5.0))
        .unwrap();
    world
        .set_property(square, "Trim", Value::Bool(false))
        .unwrap();
    make(&mut world);
    assert_eq!(parts(&world, &[square]).len(), 1);
    let (low, high) = span(&world, &[square]);
    assert!(
        (low - 2.0).abs() < 1e-3 && (high - 7.0).abs() < 1e-3,
        "{low} {high}"
    );
}

#[test]
fn a_round_column_is_turned_narrowing_up_its_shaft_between_its_base_and_cap() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let round = column(&mut world, plan, (0.0, 0.0), "Round");
    let read = Plan::of(&world, plan).unwrap();
    let blocks = floor_plan::column_blocks(&read, &read.columns[0]);
    assert_eq!(blocks.len(), 1);
    let block = &blocks[0];
    assert_eq!(block.name, "Column");
    let Look::Swept(swept) = &block.look else {
        panic!("turned: {block:?}");
    };
    // 10 tall, as wide as its base and cap (1.3), standing on the floor.
    assert!((block.size.y - 10.0).abs() < 1e-3, "{}", block.size);
    assert!((block.size.x - 1.3).abs() < 0.02 && (block.size.z - 1.3).abs() < 0.02);
    assert!((block.center.y - 5.0).abs() < 1e-3);
    // The shaft (from 0.495 up to 9.615, between its base's and cap's
    // mouldings) is narrower at its top than at its foot.
    let widest_at = |y: f32| {
        swept
            .body
            .positions
            .iter()
            .map(|&p| Vec3::from(p) + block.center)
            .filter(|p| (p.y - y).abs() < 0.015)
            .map(|p| p.x.hypot(p.z))
            .fold(0.0, f32::max)
    };
    let (foot, head) = (widest_at(0.495), widest_at(9.615));
    assert!(
        (foot - 0.5).abs() < 0.01 && (head - 0.44).abs() < 0.01,
        "{foot} {head}"
    );
    // It's made as a model of its own, and collides.
    make(&mut world);
    let made = parts(&world, &[round]);
    assert_eq!(made.len(), 1);
    let part = world.get(world.get(round).unwrap().children()[0]).unwrap();
    assert_eq!(part.class(), ClassName::MeshPart);
}

#[test]
fn a_beam_runs_between_its_ends_with_its_top_at_the_walls_tops() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let beam = world.create(ClassName::PlanBeam).unwrap();
    world
        .set_property(beam, "Start", Value::Vector2(Vector2::new(0.0, 4.0)))
        .unwrap();
    world
        .set_property(beam, "End", Value::Vector2(Vector2::new(12.0, 4.0)))
        .unwrap();
    world.set_parent(beam, Some(plan)).unwrap();
    make(&mut world);
    let made = parts(&world, &[beam]);
    assert_eq!(made.len(), 1);
    let (name, at, size, _) = &made[0];
    assert_eq!(name, "Beam");
    assert!((at - Vec3::new(6.0, 9.5, 4.0)).length() < 1e-3, "{at}");
    assert!((size - Vec3::new(12.0, 1.0, 0.6)).length() < 1e-3, "{size}");
    world.set_property(beam, "Top", Value::Number(8.0)).unwrap();
    make(&mut world);
    let (low, high) = span(&world, &[beam]);
    assert!((low - 7.0).abs() < 1e-3 && (high - 8.0).abs() < 1e-3);
    // A column under it stands up to its underside; one beside it, to the
    // walls' tops.
    let under = column(&mut world, plan, (6.0, 4.5), "Square");
    let beside = column(&mut world, plan, (6.0, 8.0), "Square");
    make(&mut world);
    assert!((span(&world, &[under]).1 - 7.0).abs() < 1e-3);
    assert!((span(&world, &[beside]).1 - 10.0).abs() < 1e-3);
}
