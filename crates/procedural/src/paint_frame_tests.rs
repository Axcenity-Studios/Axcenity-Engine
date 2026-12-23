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
