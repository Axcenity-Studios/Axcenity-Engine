//! Foundations (`floor_plan/foundation.rs`): a stem wall under the
//! outside walls onto a wider footing, mitred round the corners, on the
//! ground floor only.

use std::sync::Arc;

use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};

use glam::Vec3;

use crate::Generators;
use crate::floor_plan::{self, Grade, Layout, Plan};
use crate::floor_plan_tests::{assets, floor_plan, make, parts, square, volume, wall};

/// The lowest and highest Y of the foundation and footing the walls
/// `walls` of `plan` make, their pieces' corners turned as they're turned
/// (slabs are wedge pairs laid on their sides).
fn span(world: &World, plan: InstanceId, walls: usize) -> (f32, f32) {
    let mut read = Plan::of(world, plan).unwrap();
    // The ground under it, as `Generators::update` reads it.
    read.grade = Grade::sample(&read, &Grade::terrains(world)).map(std::sync::Arc::new);
    let layout = Layout::of(&read);
    (0..walls)
        .flat_map(|i| floor_plan::wall_blocks(&read, &layout, i))
        .filter(|b| b.name == "Foundation" || b.name == "Footing")
        .flat_map(|b| {
            (0..8).map(move |k| {
                let corner = Vec3::new(
                    if k & 1 == 0 { -0.5 } else { 0.5 },
                    if k & 2 == 0 { -0.5 } else { 0.5 },
                    if k & 4 == 0 { -0.5 } else { 0.5 },
                ) * b.size;
                (b.center + b.rotation * corner).y
            })
        })
        .fold((f32::MAX, f32::MIN), |(low, high), y| {
            (low.min(y), high.max(y))
        })
}

/// A 256-unit terrain round the world's middle (129 samples, 2 apart),
/// its range from Y -20 to 80, with its ground at world Y `ground(x)`
/// at world X `x`.
pub(crate) fn terrain_data(ground: impl Fn(f32) -> f32) -> Arc<TerrainData> {
    let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..129 {
        for x in 0..129 {
            let world_x = -128.0 + 2.0 * x as f32;
            heights[z * 129 + x] = (ground(world_x) + 20.0) / 100.0;
        }
    }
    Arc::new(data)
}

pub(crate) fn terrain(world: &mut World, data: Arc<TerrainData>) -> InstanceId {
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    let vector = |x, y, z| Value::Vector3(Vector3::new(x, y, z));
    world
        .set_property(terrain, "Position", vector(0.0, -20.0, 0.0))
        .unwrap();
    world
        .set_property(terrain, "Size", vector(256.0, 100.0, 256.0))
        .unwrap();
    world.set_terrain(terrain, data);
    terrain
}

#[test]
fn over_falling_terrain_the_foundation_reaches_below_its_lowest_ground() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    world
        .set_property(plan, "Foundation", Value::Bool(true))
        .unwrap();
    // Ground falling away towards +X under the house (0 to 20 across):
    // just under the floor at its -X side, 9.64 under it past the
    // footing's +X edge (21.6).
    let land = terrain(&mut world, terrain_data(|x| -1.0 - 0.4 * x));
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let (low, high) = span(&world, plan, walls.len());
    // The footing's underside 2 (FoundationBelowGround) under the lowest
    // ground under it (sampled a unit apart, so up to a sample past the
    // footing's edge); the top still the floors' underside.
    assert!((-12.1..=-11.63).contains(&low), "{low}");
    assert!((high + 1.0).abs() < 1e-3, "{high}");
    let made = world.get(walls[0]).unwrap().children().to_vec();
    // The ground raised to just under the floor: it's made again, only
    // FoundationDepth deep.
    world.set_terrain(land, terrain_data(|_| -1.5));
    assert!(generators.update(&mut world, &assets()).is_empty());
    assert_ne!(world.get(walls[0]).unwrap().children(), made.as_slice());
    let (low, _) = span(&world, plan, walls.len());
    assert!((low + 5.0).abs() < 1e-3, "{low}");
    // Deeper below ground on request.
    world
        .set_property(plan, "FoundationBelowGround", Value::Number(6.0))
        .unwrap();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let (low, _) = span(&world, plan, walls.len());
    assert!((low + 7.5).abs() < 1e-3, "{low}");
}

#[test]
fn a_foundation_runs_down_under_the_outside_walls_onto_a_wider_footing() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    // An inside wall: no foundation of its own.
    let inside = wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    make(&mut world);
    let named = |world: &World, ids: &[_], name: &str| -> Vec<_> {
        parts(world, ids)
            .into_iter()
            .filter(|(n, ..)| n == name)
            .collect()
    };
    assert!(
        named(&world, &walls, "Foundation").is_empty(),
        "off by default"
    );
    world
        .set_property(plan, "Foundation", Value::Bool(true))
        .unwrap();
    make(&mut world);
    for &id in &walls {
        assert!(!named(&world, &[id], "Foundation").is_empty());
        assert!(!named(&world, &[id], "Footing").is_empty());
    }
    assert!(named(&world, &[inside], "Foundation").is_empty());
    // The stem: the walls' ring (21 x 21 outside, 19 x 19 inside) from
    // the footing's top (-4) up to the floors' underside (-1); the
    // footing 0.6 wider each side (22.2 and 17.8), from -5 to -4. Mitred,
    // so nothing is doubled at the corners.
    let stem = named(&world, &walls, "Foundation");
    let footing = named(&world, &walls, "Footing");
    assert!(
        (volume(&stem) - 80.0 * 3.0).abs() < 0.5,
        "{}",
        volume(&stem)
    );
    assert!(
        (volume(&footing) - 176.0).abs() < 0.5,
        "{}",
        volume(&footing)
    );
    let (low, high) = span(&world, plan, walls.len());
    assert!(
        (low + 5.0).abs() < 1e-3 && (high + 1.0).abs() < 1e-3,
        "{low} {high}"
    );

    // A level above stands on the walls below: no foundation.
    let level = world.create(ClassName::FloorPlan).unwrap();
    world
        .set_property(level, "Foundation", Value::Bool(true))
        .unwrap();
    world.set_parent(level, Some(plan)).unwrap();
    let upper = square(&mut world, level);
    make(&mut world);
    assert!(named(&world, &upper, "Foundation").is_empty());
}
