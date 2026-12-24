//! A floor plan wall's paint: kept as the plan makes the wall again, in
//! the wall's own frame, and carried onto baked parts.

use axcenity_core::surface_paint::{Face, PaintMask};
use axcenity_core::{ClassName, Value, World};
use glam::Vec3;

use super::*;
use crate::Generators;
use crate::floor_plan_tests::{assets, floor_plan, opening, wall};

/// A SurfacePaint with one PaintLayer in `owner`, its whole front (+Z in
/// its frame) covered with the layer.
fn paint_front(world: &mut World, owner: InstanceId) -> InstanceId {
    let paint = world.create(ClassName::SurfacePaint).unwrap();
    let layer = world.create(ClassName::PaintLayer).unwrap();
    world.set_parent(layer, Some(paint)).unwrap();
    world.set_parent(paint, Some(owner)).unwrap();
    let frame = frame_of(world, owner).unwrap();
    let mut mask = PaintMask::new(4.0);
    let (min, max) = frame.bounds().rect(Face::PosZ);
    assert!(mask.fill(Face::PosZ, min, max, 1, 1.0, false));
    world
        .set_property(paint, "Detail", Value::Number(4.0))
        .unwrap();
    world
        .set_property(paint, "Data", Value::String(mask.encode()))
        .unwrap();
    paint
}

#[test]
fn a_wall_s_frame_runs_along_it_from_its_middle() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = wall(&mut world, plan, (0.0, 0.0), (0.0, 12.0));
    let frame = frame_of(&world, id).unwrap();
    // Along +Z on the plan (plan Y is world Z): X in its frame points there.
    let along = frame.rotation * Vec3::X;
    assert!((along - Vec3::Z).length() < 1e-4, "{along}");
    assert!((frame.position.z - 6.0).abs() < 1e-4 && frame.position.x.abs() < 1e-4);
    assert!(frame.half.x > 6.0 && frame.half.z > 0.0 && frame.half.y > 0.0);
}

#[test]
fn a_wall_keeps_its_paint_when_the_plan_makes_it_again() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = wall(&mut world, plan, (0.0, 0.0), (12.0, 0.0));
    let mut generators = Generators::default();
    let assets = assets();
    generators.update(&mut world, &assets);
    let paint = paint_front(&mut world, id);
    // Its paint isn't something the wall made: it's saved and sent.
    assert!(!axcenity_core::spline::is_generated(&world, paint));
    let layer = world.get(paint).unwrap().children()[0];
    assert!(!axcenity_core::spline::is_generated(&world, layer));
    let pieces = axcenity_core::spline::made_children(&world, id);
    assert!(!pieces.is_empty() && !pieces.contains(&paint));
    // Each piece takes the wall's paint.
    for &piece in &pieces {
        assert_eq!(paint_owner(&world, piece), Some(id));
    }
    // A door cut into it makes it again: the paint stays.
    opening(&mut world, plan, id, "Door");
    generators.update(&mut world, &assets);
    let again = axcenity_core::spline::made_children(&world, id);
    assert!(again.len() > pieces.len(), "cut round the door");
    assert!(world.get(paint).is_some_and(|p| p.parent() == Some(id)));
    assert_eq!(surface_paint_in(&world, id), Some(paint));
    // And nothing changes when nothing does.
    generators.update(&mut world, &assets);
    assert_eq!(axcenity_core::spline::made_children(&world, id), again);
}

#[test]
fn baked_pieces_carry_the_wall_s_paint_into_their_own_frame() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = wall(&mut world, plan, (0.0, 0.0), (12.0, 0.0));
    opening(&mut world, plan, id, "Door");
    Generators::default().update(&mut world, &assets());
    paint_front(&mut world, id);
    let wall_frame = frame_of(&world, id).unwrap();
    let front = wall_frame.rotation * Vec3::Z;
    let mut carried = 0;
    for piece in axcenity_core::spline::made_children(&world, id) {
        if !carry(&mut world, id, piece) {
            continue;
        }
        carried += 1;
        let own = frame_of(&world, piece).unwrap();
        let paint = surface_paint_in(&world, piece).unwrap();
        assert_eq!(
            world.get(paint).unwrap().children().len(),
            1,
            "its layer too"
        );
        let mask = mask_of(&world, paint);
        // The piece's side that faces the wall's front is covered, its
        // back isn't.
        let normal = own.direction_to_local(front);
        let on = (normal * own.half * 0.999).to_array();
        assert!(mask.shares_at(on, normal.to_array())[1] > 0.99);
        let back = (-normal * own.half * 0.999).to_array();
        assert_eq!(mask.shares_at(back, (-normal).to_array())[1], 0.0);
    }
    assert!(carried >= 2, "the pieces either side of the door");
}

#[test]
fn a_room_s_wall_paint_bakes_as_a_layer_under_the_wall_s_own() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = crate::floor_plan_tests::square(&mut world, plan);
    let room = crate::floor_plan_tests::room(&mut world, plan, (10.0, 10.0));
    world
        .set_property(room, "PaintWalls", Value::Bool(true))
        .unwrap();
    Generators::default().update(&mut world, &assets());
    // Moss brushed on the first wall's outside.
    let paint = paint_front(&mut world, walls[0]);
    let mut baked = 0;
    for piece in axcenity_core::spline::made_children(&world, walls[0]) {
        if !carry(&mut world, walls[0], piece) {
            continue;
        }
        baked += 1;
        let copy = surface_paint_in(&world, piece).unwrap();
        let names: Vec<String> = world
            .get(copy)
            .unwrap()
            .children()
            .iter()
            .map(|&id| world.get(id).unwrap().name().to_owned())
            .collect();
        // The room's paint first, then the wall's own layer.
        assert_eq!(names[0], "Wall Paint");
        assert_eq!(names.len(), 2, "{names:?}");
        assert_ne!(copy, paint);
    }
    assert!(baked > 0);
}

/// An anchored part `size` big at `position`, turned `yaw` degrees.
fn block(world: &mut World, class: ClassName, position: Vec3, size: Vec3, yaw: f32) -> InstanceId {
    let part = world.create(class).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    let v = |v: Vec3| Value::Vector3(axcenity_core::Vector3::new(v.x, v.y, v.z));
    world.set_property(part, "Position", v(position)).unwrap();
    world.set_property(part, "Size", v(size)).unwrap();
    world
        .set_property(part, "Orientation", v(Vec3::new(0.0, yaw, 0.0)))
        .unwrap();
    part
}

#[test]
fn a_mesh_merged_from_painted_parts_keeps_each_ones_paint_where_it_was() {
    let mut world = World::new();
    // Two walls side by side, the second turned to face the other way,
    // each with its front painted in its own colour.
    let size = Vec3::new(4.0, 3.0, 0.5);
    let a = block(
        &mut world,
        ClassName::Part,
        Vec3::new(-2.0, 1.5, 0.0),
        size,
        0.0,
    );
    let b = block(
        &mut world,
        ClassName::Part,
        Vec3::new(2.0, 1.5, 0.0),
        size,
        180.0,
    );
    let red = paint_front(&mut world, a);
    let blue = paint_front(&mut world, b);
    for (paint, color) in [
        (red, Color3::new(1.0, 0.0, 0.0)),
        (blue, Color3::new(0.0, 0.0, 1.0)),
    ] {
        let layer = world.get(paint).unwrap().children()[0];
        world
            .set_property(layer, "Color", Value::Color3(color))
            .unwrap();
    }
    assert!(holds_only_paint(&world, a));
    assert_eq!(paint_looks(&world, a).len(), 1);
    assert_ne!(paint_looks(&world, a), paint_looks(&world, b));
    // The mesh made of them covers both.
    let merged = block(
        &mut world,
        ClassName::MeshPart,
        Vec3::new(0.0, 1.5, 0.0),
        Vec3::new(8.0, 3.0, 0.5),
        0.0,
    );
    assert!(merge_paint(&mut world, &[a, b], merged));
    let paint = surface_paint_in(&world, merged).unwrap();
    let layers = world.get(paint).unwrap().children().to_vec();
    assert_eq!(layers.len(), 2);
    let mask = mask_of(&world, paint);
    assert!(mask.is_sliced());
    let frame = frame_of(&world, merged).unwrap();
    let share = |point: Vec3, normal: Vec3| {
        mask.shares_at(
            frame.to_local(point).to_array(),
            frame.direction_to_local(normal).to_array(),
        )
    };
    // a's front is +Z, painted with the first layer; b's (turned) is -Z,
    // with the second; their backs keep their own look.
    let on_a = share(Vec3::new(-2.0, 1.5, 0.25), Vec3::Z);
    assert!(on_a[1] > 0.9 && on_a[2] < 0.1, "{on_a:?}");
    let on_b = share(Vec3::new(2.0, 1.5, -0.25), -Vec3::Z);
    assert!(on_b[2] > 0.9 && on_b[1] < 0.1, "{on_b:?}");
    assert!(share(Vec3::new(-2.0, 1.5, -0.25), -Vec3::Z)[0] > 0.99);
    assert!(share(Vec3::new(2.0, 1.5, 0.25), Vec3::Z)[0] > 0.99);
}
