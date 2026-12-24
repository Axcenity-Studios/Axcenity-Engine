//! The Pull tool's faces of a floor plan wall, and what pulling them sets.

use axcenity_core::{InstanceId, Value, World};
use glam::{Vec2, Vec3};

use crate::floor_plan_tests::{floor_plan, make, square, wall};
use crate::plan_faces::{WallFace, pulled, wall_face};

fn pull(world: &mut World, wall: InstanceId, face: WallFace, distance: f32) {
    for (id, name, value) in pulled(world, wall, face, distance).unwrap() {
        world.set_property(id, name, value).unwrap();
    }
}

fn point(world: &World, id: InstanceId, name: &str) -> Vec2 {
    match world.get(id).unwrap().property(name) {
        Some(Value::Vector2(v)) => Vec2::new(v.x, v.y),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_walls_side_moves_it_and_the_walls_at_its_corners_follow() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    make(&mut world);
    // The front wall runs along X at plan y 0; its outside faces -Z.
    let found = wall_face(&world, walls[0], Vec3::new(10.0, 5.0, -0.5), -Vec3::Z).unwrap();
    assert_eq!(found.face, WallFace::Side(-1.0));
    assert!(found.normal.abs_diff_eq(-Vec3::Z, 1e-5), "{}", found.normal);
    // Its outline reaches down through the floor and up to its top.
    let ys: Vec<f32> = found.outline.iter().map(|p| p.y).collect();
    assert!(ys.iter().any(|y| (y + 1.0).abs() < 1e-4), "{ys:?}");
    assert!(ys.iter().any(|y| (y - 10.0).abs() < 1e-4), "{ys:?}");
    pull(&mut world, walls[0], found.face, 4.0);
    assert_eq!(point(&world, walls[0], "Start"), Vec2::new(0.0, -4.0));
    assert_eq!(point(&world, walls[0], "End"), Vec2::new(20.0, -4.0));
    // The side walls stretch to meet it; the back wall stays.
    assert_eq!(point(&world, walls[1], "Start"), Vec2::new(20.0, -4.0));
    assert_eq!(point(&world, walls[3], "End"), Vec2::new(0.0, -4.0));
    assert_eq!(point(&world, walls[2], "Start"), Vec2::new(20.0, 20.0));
    make(&mut world);
}

#[test]
fn a_walls_top_sets_its_height_and_not_below_the_least() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    make(&mut world);
    let found = wall_face(&world, walls[0], Vec3::new(10.0, 10.0, 0.0), Vec3::Y).unwrap();
    assert_eq!(found.face, WallFace::Top);
    pull(&mut world, walls[0], WallFace::Top, 2.5);
    assert_eq!(
        world.get(walls[0]).unwrap().property("Height"),
        Some(&Value::Number(12.5))
    );
    let problem = pulled(&world, walls[0], WallFace::Top, -12.4).unwrap_err();
    assert!(problem.contains("lower than"), "{problem}");
    // A baseboard's top, low on the wall, isn't its top.
    assert!(wall_face(&world, walls[0], Vec3::new(10.0, 0.4, -0.6), Vec3::Y).is_none());
}

#[test]
fn only_a_free_end_makes_a_wall_longer() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let free = wall(&mut world, plan, (20.0, 10.0), (30.0, 10.0));
    make(&mut world);
    // Its Start meets the square's side; its End is free.
    assert!(wall_face(&world, free, Vec3::new(20.5, 5.0, 10.0), -Vec3::X).is_none());
    let found = wall_face(&world, free, Vec3::new(30.0, 5.0, 10.0), Vec3::X).unwrap();
    assert_eq!(found.face, WallFace::End(false));
    pull(&mut world, free, found.face, 5.0);
    assert_eq!(point(&world, free, "End"), Vec2::new(35.0, 10.0));
    // A square's corners are all joined.
    assert!(wall_face(&world, walls[0], Vec3::new(20.5, 5.0, 0.0), Vec3::X).is_none());
    // Moving the square's right side carries the wall that meets it.
    let side = wall_face(&world, walls[1], Vec3::new(20.5, 5.0, 5.0), Vec3::X).unwrap();
    assert_eq!(side.face, WallFace::Side(-1.0));
    pull(&mut world, walls[1], side.face, 2.0);
    assert_eq!(point(&world, free, "Start"), Vec2::new(22.0, 10.0));
    make(&mut world);
}
