use std::sync::Arc;

use super::*;
use crate::water::{WaterBodies, WaterCache};

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A WaterVolume `size` units around `at`.
fn volume(world: &mut World, at: Vector3, size: Vector3) -> InstanceId {
    let id = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    set(world, id, "Size", Value::Vector3(size));
    id
}

/// An anchored Part of `shape`, `size` units around `at`.
fn part(world: &mut World, shape: PartType, at: Vector3, size: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    set(world, id, "Size", Value::Vector3(size));
    set(world, id, "Shape", Value::PartType(shape));
    set(world, id, "Anchored", Value::Bool(true));
    id
}

/// Water to Y 0 over 200 × 200 units, 20 deep.
fn sea(world: &mut World) -> InstanceId {
    volume(world, v(0.0, -10.0, 0.0), v(200.0, 20.0, 200.0))
}

fn baked(world: &World, water: InstanceId) -> Arc<GroundMap> {
    let mut cache = GroundCache::default();
    cache.update(world);
    cache.map(water).expect("a map").clone()
}

fn close(a: f32, b: f32, within: f32) -> bool {
    (a - b).abs() <= within
}

#[test]
fn depths_keep_their_steps_in_the_shallows_and_unknown_stays_unknown() {
    assert_eq!(encode(0.0), 0);
    assert_eq!(encode(-3.0), 0, "above the surface is dry");
    assert_eq!(encode(1e6), 254, "the deepest kept, never unknown");
    for depth in [0.05, 0.5, 1.0, 4.0, 12.0] {
        let back = decode(f32::from(encode(depth)) / 255.0).unwrap();
        // A step is a share of the depth, plus a little at the shore.
        assert!(
            close(back, depth, 0.01 + depth * 0.03),
            "{depth} came back {back}"
        );
    }
    assert_eq!(decode(1.0), None);
    assert!(decode(254.0 / 255.0).unwrap() > 20.0);
}

#[test]
fn a_slab_under_the_water_is_its_ground_and_nothing_else_is_known() {
    let mut world = World::new();
    let water = sea(&mut world);
    // A shelf 3 units under the surface.
    part(
        &mut world,
        PartType::Block,
        v(20.0, -4.0, 0.0),
        v(30.0, 2.0, 30.0),
    );
    let map = baked(&world, water);
    assert!(close(map.depth_at(20.0, 0.0).unwrap(), 3.0, 0.1));
    // The map covers the shelf and a margin, finely.
    assert!(map.size[0] < 40.0 && map.size[1] < 40.0, "{:?}", map.size);
    assert!(close(map.size[0] / map.width as f32, FINEST_TEXEL, 1e-4));
    // Off the shelf, on the map's margin and off the map: nothing found.
    assert_eq!(map.depth_at(5.0 - FINEST_TEXEL, 0.0), None);
    assert_eq!(map.depth_at(-60.0, 0.0), None);
}

#[test]
fn a_deck_over_the_water_is_not_ground_but_a_post_through_it_is_dry() {
    let mut world = World::new();
    let water = sea(&mut world);
    // A deck from 1 to 2 over the water, on a post standing on a sea bed
    // 6 deep.
    part(
        &mut world,
        PartType::Block,
        v(0.0, 1.5, 0.0),
        v(20.0, 1.0, 6.0),
    );
    part(
        &mut world,
        PartType::Block,
        v(0.0, -7.0, 0.0),
        v(40.0, 2.0, 40.0),
    );
    part(
        &mut world,
        PartType::Block,
        v(5.0, -3.0, 0.0),
        v(2.0, 6.0, 2.0),
    );
    let map = baked(&world, water);
    assert!(close(map.depth_at(-5.0, 0.0).unwrap(), 6.0, 0.15));
    assert_eq!(map.depth_at(5.0, 0.0), Some(0.0));
}

#[test]
fn a_ramp_a_ball_and_a_rod_are_ground_by_their_own_shapes() {
    let mut world = World::new();
    let water = sea(&mut world);
    // A Wedge 20 long (Z) rising from Y -10 at its front (-Z) to 0 at its
    // back.
    part(
        &mut world,
        PartType::Wedge,
        v(-40.0, -5.0, 0.0),
        v(10.0, 10.0, 20.0),
    );
    // A ball 8 across, its top 1 under the surface.
    part(
        &mut world,
        PartType::Ball,
        v(0.0, -5.0, 0.0),
        v(8.0, 8.0, 8.0),
    );
    // A cylinder lying along Z (its own X turned 90 degrees about Y),
    // 4 across, its top 2 under.
    let rod = part(
        &mut world,
        PartType::Cylinder,
        v(40.0, -4.0, 0.0),
        v(20.0, 4.0, 4.0),
    );
    set(
        &mut world,
        rod,
        "Orientation",
        Value::Vector3(v(0.0, 90.0, 0.0)),
    );
    let map = baked(&world, water);
    for (z, depth) in [(-5.0, 7.5), (0.0, 5.0), (5.0, 2.5)] {
        let found = map.depth_at(-40.0, z).unwrap();
        assert!(close(found, depth, 0.3), "ramp at z {z}: {found}");
    }
    assert!(close(map.depth_at(0.0, 0.0).unwrap(), 1.0, 0.15));
    // Halfway out on the ball its top is lower: 4 - sqrt(16 - 4) under 1.
    let side = 5.0 - (16.0f32 - 4.0).sqrt();
    assert!(close(map.depth_at(2.0, 0.0).unwrap(), side, 0.2));
    assert!(close(map.depth_at(40.0, 5.0).unwrap(), 2.0, 0.15));
    assert!(close(
        map.depth_at(41.0, 5.0).unwrap(),
        4.0 - 3f32.sqrt(),
        0.2
    ));
}

#[test]
fn what_doesnt_hold_still_or_collide_isnt_ground() {
    let mut world = World::new();
    let water = sea(&mut world);
    let loose = part(
        &mut world,
        PartType::Block,
        v(0.0, -2.0, 0.0),
        v(10.0, 2.0, 10.0),
    );
    set(&mut world, loose, "Anchored", Value::Bool(false));
    let ghost = part(
        &mut world,
        PartType::Block,
        v(30.0, -2.0, 0.0),
        v(10.0, 2.0, 10.0),
    );
    set(&mut world, ghost, "CanCollide", Value::Bool(false));
    // Deeper than the reach.
    part(
        &mut world,
        PartType::Block,
        v(-30.0, -45.0, 0.0),
        v(10.0, 2.0, 10.0),
    );
    let mut cache = GroundCache::default();
    cache.update(&world);
    assert!(cache.map(water).is_none());
}

#[test]
fn a_terrain_under_the_water_is_its_ground() {
    let mut world = World::new();
    let water = sea(&mut world);
    // A 64-unit Terrain sloping from Y -8 at -X to 2 at +X.
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    set(
        &mut world,
        terrain,
        "Position",
        Value::Vector3(v(0.0, -8.0, 0.0)),
    );
    set(
        &mut world,
        terrain,
        "Size",
        Value::Vector3(v(64.0, 10.0, 64.0)),
    );
    let (size_x, size_z) = (33, 33);
    let heights = (0..size_x * size_z)
        .map(|i| (i % size_x) as f32 / (size_x - 1) as f32)
        .collect();
    let paint = vec![[0; crate::MAX_TERRAIN_LAYERS]; size_x * size_z];
    let data = TerrainData::from_parts(size_x, size_z, heights, paint).unwrap();
    world.set_terrain(terrain, Arc::new(data));
    let map = baked(&world, water);
    // Ground at -8 + 10 (x + 32) / 64.
    for (x, depth) in [(-28.0, 7.375), (0.0, 3.0), (16.0, 0.5), (30.0, 0.0)] {
        let found = map.depth_at(x, 0.0).unwrap();
        assert!(close(found, depth, 0.1), "at x {x}: {found}");
    }
}

#[test]
fn a_sea_spends_its_texels_on_the_shore() {
    let mut world = World::new();
    // Lumen Pier's sea: 6857 × 4314, with a beach 300 units long.
    let water = volume(&mut world, v(0.0, -17.0, -2128.0), v(6857.0, 34.0, 4314.0));
    part(
        &mut world,
        PartType::Wedge,
        v(0.0, -2.0, 0.0),
        v(300.0, 8.0, 40.0),
    );
    let map = baked(&world, water);
    assert!(map.width <= MOST_TEXELS && map.height <= MOST_TEXELS);
    let texel = map.size[0] / map.width as f32;
    assert!(close(texel, FINEST_TEXEL, 1e-3), "{texel} units a texel");
    assert!(map.size[0] < 310.0);
}

#[test]
fn the_cache_bakes_again_only_when_its_ground_changes() {
    let mut world = World::new();
    let water = sea(&mut world);
    let shelf = part(
        &mut world,
        PartType::Block,
        v(0.0, -4.0, 0.0),
        v(10.0, 2.0, 10.0),
    );
    let mut cache = GroundCache::default();
    assert!(cache.update(&world));
    assert!(!cache.update(&world), "nothing changed");
    // A part far over the water, or one that isn't ground, changes nothing.
    let lamp = part(
        &mut world,
        PartType::Ball,
        v(0.0, 30.0, 0.0),
        v(1.0, 1.0, 1.0),
    );
    assert!(!cache.update(&world));
    set(
        &mut world,
        lamp,
        "Position",
        Value::Vector3(v(5.0, 31.0, 0.0)),
    );
    assert!(!cache.update(&world));
    // The shelf rising does.
    set(
        &mut world,
        shelf,
        "Position",
        Value::Vector3(v(0.0, -2.0, 0.0)),
    );
    assert!(cache.update(&world));
    assert!(close(
        cache.map(water).unwrap().depth_at(0.0, 0.0).unwrap(),
        1.0,
        0.05
    ));
    // And going.
    world.destroy(shelf).unwrap();
    assert!(cache.update(&world));
    assert!(cache.map(water).is_none());
    // A part moved down into reach does.
    set(
        &mut world,
        lamp,
        "Position",
        Value::Vector3(v(5.0, -1.0, 0.0)),
    );
    assert!(cache.update(&world));
    assert!(cache.map(water).is_some());
}

#[test]
fn floats_feel_the_shore_calm_their_water_has() {
    let mut world = World::new();
    let water = sea(&mut world);
    set(&mut world, water, "WavePhysics", Value::Bool(true));
    set(&mut world, water, "WaveHeight", Value::Number(1.0));
    // A beach whose top is at the surface over X 0 to 40.
    part(
        &mut world,
        PartType::Block,
        v(20.0, -5.0, 0.0),
        v(40.0, 10.0, 200.0),
    );
    let mut cache = WaterCache::default();
    let (bodies, changed) = cache.update(&world);
    assert!(changed);
    assert!(bodies.bodies[0].ground.is_some());
    // Over the beach the water lies still at its rest; out at sea it
    // moves (somewhere along a line).
    let still = (0..20).all(|i| {
        let at = v(20.0, -0.01, -50.0 + i as f32 * 5.0);
        bodies
            .at(at)
            .is_none_or(|water| close(water.surface, 0.0, 1e-4))
    });
    assert!(still);
    let moving = (0..20).any(|i| {
        let at = v(-60.0, -3.0, -50.0 + i as f32 * 5.0);
        bodies
            .at(at)
            .is_some_and(|water| !close(water.surface, 0.0, 0.05))
    });
    assert!(moving);
    // Without the cache a volume's water is deep everywhere.
    assert!(WaterBodies::of(&world).bodies[0].ground.is_none());
}
