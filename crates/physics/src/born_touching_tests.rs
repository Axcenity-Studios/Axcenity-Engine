//! A shatter's pieces are made where the part was, touching what it
//! touched: that contact breaks nothing, while a piece that then flies
//! into something hard enough breaks it (`Physics::shatter_hit_parts`).

use axcenity_core::{InstanceId, Material, Value, Vector3, World};

use super::*;
use crate::load_tests::{anchored_part, fracture, project, run, set, v};

/// A 4 × 3 × 0.2 glass pane at (`x`, 2, `z`) with a Shatter Fracture of 8
/// pieces that breaks at 8 units a second; the pane and its Fracture.
fn pane(
    world: &mut World,
    assets: &Assets,
    folder: &std::path::Path,
    x: f32,
    z: f32,
) -> (InstanceId, InstanceId) {
    let pane = anchored_part(world, "Pane", v(x, 2.0, z), v(4.0, 3.0, 0.2));
    set(world, pane, "Material", Value::Material(Material::Glass));
    let fracture = fracture(world, assets, folder, pane, 8.0, "Shatter", 0.0);
    set(world, fracture, "Threshold", Value::Number(8.0));
    (pane, fracture)
}

fn standing(world: &World, part: InstanceId) -> bool {
    world
        .get(part)
        .is_some_and(|part| part.parent() == Some(world.workspace()))
}

#[test]
fn a_shattered_panes_pieces_dont_break_the_pane_they_were_made_touching() {
    // Two panes edge to edge, as a window's are, or a railing's balusters
    // in its rails; the left one shatters hard from its middle.
    let folder = project("born-touching");
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    let assets = Assets::new(&folder);
    let (_, left) = pane(&mut world, &assets, &folder, 0.0, 0.0);
    let (right, _) = pane(&mut world, &assets, &folder, 4.0, 0.0);
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    assert!(physics.shatter(&mut world, left, Some(v(1.0, 2.0, 0.0)), 400.0));
    physics.take_shattered();
    run(&mut physics, &mut world, 1.0);
    assert!(physics.take_shattered().is_empty(), "nothing else broke");
    assert!(standing(&world, right), "the pane beside it stands");
}

#[test]
fn a_shattered_panes_pieces_flying_into_another_still_break_it() {
    // A pane 1.5 behind another, which shatters hard from in front: its
    // pieces fly back into the far pane.
    let folder = project("thrown-into");
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    let assets = Assets::new(&folder);
    let (_, near) = pane(&mut world, &assets, &folder, 0.0, 0.0);
    let (far, far_fracture) = pane(&mut world, &assets, &folder, 0.0, -1.5);
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    assert!(physics.shatter(&mut world, near, Some(v(0.0, 2.0, 0.5)), 400.0));
    physics.take_shattered();
    run(&mut physics, &mut world, 1.0);
    assert_eq!(physics.take_shattered(), vec![far_fracture]);
    assert!(!standing(&world, far), "the far pane broke");
}

#[test]
fn a_blast_at_one_brick_wall_leaves_the_wall_it_meets_at_a_corner() {
    // Two Progressive brick walls meeting at a corner, touching; a blast
    // at the far end of one.
    let folder = project("born-touching-walls");
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    let assets = Assets::new(&folder);
    let wall = |world: &mut World, at: Vector3, size: Vector3| {
        let wall = anchored_part(world, "Wall", at, size);
        set(world, wall, "Material", Value::Material(Material::Brick));
        let fracture = fracture(world, &assets, &folder, wall, 48.0, "Progressive", 0.0);
        set(world, fracture, "Strength", Value::Number(200.0));
        fracture
    };
    let hit = wall(&mut world, v(0.0, 4.0, 0.0), v(12.0, 8.0, 1.0));
    let other = wall(&mut world, v(6.5, 4.0, 6.5), v(1.0, 8.0, 12.0));
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    let broke = physics.blast(&mut world, v(3.5, 4.0, -1.5), 3.0, 20_000.0);
    assert!(broke >= 1);
    run(&mut physics, &mut world, 1.0);
    let shattered = physics.take_shattered();
    assert!(shattered.contains(&hit), "{shattered:?}");
    assert!(!shattered.contains(&other), "the other wall stands");
}
