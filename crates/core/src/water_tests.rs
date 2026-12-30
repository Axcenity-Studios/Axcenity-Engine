use std::sync::Arc;

use super::*;
use crate::{SampleRect, TerrainData};

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A WaterVolume in the Workspace, `size` units around `at`.
fn volume(world: &mut World, at: Vector3, size: Vector3) -> InstanceId {
    let id = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    set(world, id, "Size", Value::Vector3(size));
    id
}

/// A 64 × 64 unit Terrain (33 × 33 samples, a cell every 2 units) from Y 0
/// to 10: the -X half is ground at 0, the +X half ground at 10.
fn terrain(world: &mut World) -> InstanceId {
    let id = world.create(ClassName::Terrain).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(v(0.0, 0.0, 0.0)));
    set(world, id, "Size", Value::Vector3(v(64.0, 10.0, 64.0)));
    let (size_x, size_z) = (33, 33);
    let mut heights = vec![0.0; size_x * size_z];
    for z in 0..size_z {
        for x in 17..size_x {
            heights[z * size_x + x] = 1.0;
        }
    }
    let paint = vec![[0; crate::MAX_TERRAIN_LAYERS]; size_x * size_z];
    let data = TerrainData::from_parts(size_x, size_z, heights, paint).unwrap();
    world.set_terrain(id, Arc::new(data));
    id
}

/// Paints water at `level` (0 to 1) in the cells of `rect`.
fn paint_water(data: &mut TerrainData, rect: SampleRect, level: f32) {
    let (size_x, _) = data.size();
    let water = data.water_mut_in(rect);
    for z in rect.z0..rect.z1 {
        water[z * size_x + rect.x0..z * size_x + rect.x1].fill(level);
    }
}

#[test]
fn a_world_without_water_has_none_anywhere() {
    let mut world = World::new();
    assert!(WaterBodies::of(&world).is_empty());
    assert_eq!(water_at(&world, v(0.0, 0.0, 0.0)), None);
    // A Terrain with neither a flood nor painted water holds none.
    terrain(&mut world);
    assert!(WaterBodies::of(&world).is_empty());
}

#[test]
fn a_water_volume_is_full_to_its_top() {
    let mut world = World::new();
    let pool = volume(&mut world, v(0.0, 2.0, 0.0), v(10.0, 4.0, 10.0));
    let sample = water_at(&world, v(1.0, 1.0, -2.0)).unwrap();
    assert_eq!(sample.source, pool);
    assert!((sample.surface - 4.0).abs() < 1e-5, "{sample:?}");
    assert!((sample.depth - 3.0).abs() < 1e-5);
    assert_eq!(sample.physics, WaterPhysics::default());
    // At the surface, still in; above it, or beside the pool, out.
    assert!(water_at(&world, v(0.0, 4.0, 0.0)).is_some());
    assert_eq!(water_at(&world, v(0.0, 4.1, 0.0)), None);
    assert_eq!(water_at(&world, v(5.5, 1.0, 0.0)), None);
    assert_eq!(water_at(&world, v(0.0, -0.1, 0.0)), None);
    // Switched off, it holds none.
    set(&mut world, pool, "Enabled", Value::Bool(false));
    assert_eq!(water_at(&world, v(0.0, 1.0, 0.0)), None);
}

#[test]
fn a_turned_volume_is_full_to_its_highest_face_over_each_point() {
    let turned = TurnedBox::new(v(0.0, 0.0, 0.0), v(30.0, 50.0, 70.0), v(1.0, 2.0, 3.0));
    for direction in [v(1.0, 0.0, 0.0), v(0.3, -0.7, 0.2), v(0.0, 0.0, 1.0)] {
        let back = turned.to_local(turned.to_world(direction));
        for (a, b) in [
            (back.x, direction.x),
            (back.y, direction.y),
            (back.z, direction.z),
        ] {
            assert!((a - b).abs() < 1e-5, "{back:?} {direction:?}");
        }
    }
    let mut world = World::new();
    // A 4 × 2 × 6 box stood on its end by a quarter turn about X: 6 high.
    let pool = volume(&mut world, v(0.0, 3.0, 0.0), v(4.0, 2.0, 6.0));
    set(
        &mut world,
        pool,
        "Orientation",
        Value::Vector3(v(90.0, 0.0, 0.0)),
    );
    let sample = water_at(&world, v(0.0, 0.5, 0.0)).unwrap();
    assert!((sample.surface - 6.0).abs() < 1e-4, "{sample:?}");
    assert_eq!(
        water_at(&world, v(0.0, 3.0, 1.5)),
        None,
        "only 2 deep along Z now"
    );
    // Tipped 45° about Z, a 2 × 2 × 2 box's top is its upper edge: over
    // its middle, √2 above it; a unit to the side, one less.
    let tipped = volume(&mut world, v(20.0, 0.0, 0.0), v(2.0, 2.0, 2.0));
    set(
        &mut world,
        tipped,
        "Orientation",
        Value::Vector3(v(0.0, 0.0, 45.0)),
    );
    let middle = water_at(&world, v(20.0, 0.0, 0.0)).unwrap();
    assert!((middle.surface - 2f32.sqrt()).abs() < 1e-4, "{middle:?}");
    let side = water_at(&world, v(20.5, 0.0, 0.0)).unwrap();
    assert!(
        (side.surface - (2f32.sqrt() - 0.5)).abs() < 1e-4,
        "{side:?}"
    );
}

#[test]
fn a_terrain_floods_up_to_its_level_where_the_ground_is_below_it() {
    let mut world = World::new();
    let land = terrain(&mut world);
    set(&mut world, land, "Water", Value::Bool(true));
    set(&mut world, land, "WaterLevel", Value::Number(5.0));
    // Over the low half, water from the ground up to 5.
    let sample = water_at(&world, v(-20.0, 1.0, 3.0)).unwrap();
    assert_eq!(sample.source, land);
    assert!((sample.surface - 5.0).abs() < 1e-5);
    assert!((sample.depth - 4.0).abs() < 1e-5);
    assert_eq!(
        water_at(&world, v(-20.0, 5.5, 3.0)),
        None,
        "above the surface"
    );
    // The high half's ground (10) is above the level: dry.
    assert_eq!(water_at(&world, v(20.0, 4.0, 3.0)), None);
    // Off the terrain's footprint there's no flood.
    assert_eq!(water_at(&world, v(-40.0, 1.0, 0.0)), None);
    // With Water off, none.
    set(&mut world, land, "Water", Value::Bool(false));
    assert!(WaterBodies::of(&world).is_empty());
}

#[test]
fn painted_water_and_a_flood_at_the_same_level_give_the_same_depth() {
    let mut world = World::new();
    let land = terrain(&mut world);
    {
        let data = world.terrain_mut(land).unwrap();
        // Cells 2..6 along X and Z (world -60..-52 from the edge), at
        // height 0.3: Y 3.
        paint_water(data, SampleRect::new(2, 2, 6, 6), 0.3);
        // A cell on the high ground painted below its ground: dry.
        paint_water(data, SampleRect::new(25, 25, 26, 26), 0.5);
    }
    let point = v(-27.0, 1.0, -27.0);
    let painted = water_at(&world, point).unwrap();
    assert!((painted.surface - 3.0).abs() < 1e-4, "{painted:?}");
    assert_eq!(water_at(&world, v(18.5, 4.0, 18.5)), None);
    // Outside the painted cells, none.
    assert_eq!(water_at(&world, v(-10.0, 1.0, -10.0)), None);
    // A flood at the same level, with the painted water gone.
    paint_water(
        world.terrain_mut(land).unwrap(),
        SampleRect::new(2, 2, 6, 6),
        crate::NO_WATER,
    );
    set(&mut world, land, "Water", Value::Bool(true));
    set(&mut world, land, "WaterLevel", Value::Number(3.0));
    let flooded = water_at(&world, point).unwrap();
    assert!((flooded.depth - painted.depth).abs() < 0.01);
}

#[test]
fn the_higher_priority_wins_then_the_higher_surface() {
    let mut world = World::new();
    let land = terrain(&mut world);
    set(&mut world, land, "Water", Value::Bool(true));
    set(&mut world, land, "WaterLevel", Value::Number(5.0));
    set(&mut world, land, "FluidDensity", Value::Number(1.0));
    // A shallower pool inside the flood, at the same priority: the flood's
    // higher surface wins.
    let pool = volume(&mut world, v(-20.0, 1.0, 0.0), v(8.0, 2.0, 8.0));
    set(&mut world, pool, "FluidDensity", Value::Number(1.03));
    let point = v(-20.0, 1.0, 0.0);
    assert_eq!(water_at(&world, point).unwrap().source, land);
    // At a higher priority, the pool wins though its surface is lower.
    set(&mut world, pool, "Priority", Value::Number(1.0));
    let sample = water_at(&world, point).unwrap();
    assert_eq!(sample.source, pool);
    assert!((sample.surface - 2.0).abs() < 1e-5);
    assert!((sample.physics.density - 1.03).abs() < 1e-6);
}

#[test]
fn water_values_are_read_and_kept_sane() {
    let mut world = World::new();
    let pool = volume(&mut world, v(0.0, 0.0, 0.0), v(4.0, 4.0, 4.0));
    let instance = world.get(pool).unwrap();
    assert_eq!(WaterPhysics::of(instance), WaterPhysics::default());
    set(&mut world, pool, "FluidDensity", Value::Number(f64::NAN));
    set(&mut world, pool, "FluidDrag", Value::Number(-3.0));
    set(&mut world, pool, "FluidAngularDrag", Value::Number(1e9));
    set(
        &mut world,
        pool,
        "WaterCurrent",
        Value::Vector3(v(2.0, 0.0, -1.0)),
    );
    set(&mut world, pool, "Buoyancy", Value::Bool(false));
    set(&mut world, pool, "Swimmable", Value::Bool(false));
    set(&mut world, pool, "WavePhysics", Value::Bool(true));
    let physics = WaterPhysics::of(world.get(pool).unwrap());
    assert_eq!(physics.density, DEFAULT_FLUID_DENSITY);
    assert_eq!(physics.drag, 0.0);
    assert_eq!(physics.angular_drag, 1e9);
    assert_eq!(physics.current, v(2.0, 0.0, -1.0));
    assert!(!physics.buoyancy && !physics.swimmable && physics.waves);
    set(&mut world, pool, "FluidDensity", Value::Number(5000.0));
    assert_eq!(WaterPhysics::of(world.get(pool).unwrap()).density, 100.0);
}

#[test]
fn a_hole_in_flooded_ground_is_water_all_the_way_down() {
    let mut world = World::new();
    let land = terrain(&mut world);
    set(&mut world, land, "Water", Value::Bool(true));
    set(&mut world, land, "WaterLevel", Value::Number(5.0));
    let data = world.terrain_mut(land).unwrap();
    let (size_x, _) = data.size();
    let holes = data.holes_mut_in(SampleRect::new(24, 10, 28, 14));
    for z in 10..14 {
        holes[z * size_x + 24..z * size_x + 28].fill(true);
    }
    // Over high ground (10) with a hole: water below 5, all the way down.
    let sample = water_at(&world, v(20.0, -50.0, -10.0)).unwrap();
    assert!((sample.surface - 5.0).abs() < 1e-5);
    assert!((sample.depth - 55.0).abs() < 1e-4);
}

#[test]
fn every_water_class_has_the_water_properties() {
    for class in [ClassName::WaterVolume, ClassName::Terrain] {
        let names: Vec<&str> = class.default_properties().iter().map(|(n, _)| *n).collect();
        for name in [
            "FluidDensity",
            "FluidDrag",
            "FluidAngularDrag",
            "WaterCurrent",
            "Buoyancy",
            "Swimmable",
            "WavePhysics",
            "WaterColor",
            "WaveHeight",
        ] {
            assert!(names.contains(&name), "{class:?} has no {name}");
        }
    }
    let volume = ClassName::WaterVolume;
    assert!(volume.is_part() && volume.is_a("BasePart") && volume.is_a("Part"));
    let value = |name: &str| {
        volume
            .default_properties()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, value)| value)
    };
    assert_eq!(value("Anchored"), Some(Value::Bool(true)));
    assert_eq!(value("CanCollide"), Some(Value::Bool(false)));
    assert_eq!(value("Priority"), Some(Value::Number(0.0)));
    assert_eq!(value("FluidDensity"), Some(Value::Number(1.0)));
}

#[test]
fn the_cache_reads_the_water_again_only_when_it_changed() {
    let mut world = World::new();
    let mut cache = WaterCache::default();
    assert!(cache.update(&world).0.is_empty());
    assert!(!cache.update(&world).1, "nothing changed");
    // A part that isn't water changes nothing.
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    assert!(!cache.update(&world).1, "a new part isn't water");
    set(&mut world, part, "Transparency", Value::Number(0.5));
    assert!(!cache.update(&world).1);
    // A new pool, moving it, switching it off and on.
    let pool = volume(&mut world, v(0.0, 0.0, 0.0), v(4.0, 4.0, 4.0));
    assert_eq!(cache.update(&world).0.bodies.len(), 1);
    set(&mut world, pool, "Enabled", Value::Bool(false));
    let (bodies, read) = cache.update(&world);
    assert!(read && bodies.is_empty());
    set(&mut world, pool, "Enabled", Value::Bool(true));
    assert_eq!(cache.update(&world).0.bodies.len(), 1);
    set(
        &mut world,
        pool,
        "Position",
        Value::Vector3(v(0.0, 10.0, 0.0)),
    );
    let (bodies, read) = cache.update(&world);
    assert!(read);
    assert!((bodies.at(v(0.0, 11.0, 0.0)).unwrap().surface - 12.0).abs() < 1e-5);
    // Painting a terrain's water is a change to its data, not its Instance.
    let land = terrain(&mut world);
    cache.update(&world);
    paint_water(
        world.terrain_mut(land).unwrap(),
        SampleRect::new(2, 2, 6, 6),
        0.3,
    );
    let (bodies, read) = cache.update(&world);
    assert!(read);
    assert!(bodies.at(v(-27.0, 1.0, -27.0)).is_some());
    // Taking the pool out is a change.
    world.set_parent(pool, None).unwrap();
    let (bodies, read) = cache.update(&world);
    assert!(read && bodies.at(v(0.0, 11.0, 0.0)).is_none());
}

#[test]
fn with_wave_physics_the_surface_is_the_drawn_waves_on_the_game_clock() {
    let mut world = World::new();
    let pool = volume(&mut world, v(0.0, -10.0, 0.0), v(200.0, 20.0, 200.0));
    set(&mut world, pool, "WaveHeight", Value::Number(1.5));
    set(&mut world, pool, "WaveLength", Value::Number(20.0));
    // Off by default: the surface at rest.
    assert_eq!(water_at(&world, v(3.0, -1.0, 4.0)).unwrap().surface, 0.0);

    set(&mut world, pool, "WavePhysics", Value::Bool(true));
    world.set_game_clock(12.5);
    let look = WaveLook::of(world.get(pool).unwrap());
    // 200 wide is drawn in tiles, finest near the camera: 1 unit for waves
    // 20 long.
    let cell = waves::drawn_cell(200.0 / waves::WATER_GRID, look.length);
    assert_eq!(cell, 1.0);
    let mut above_rest = 0;
    for i in 0..100 {
        let (x, z) = (i as f32 * 1.7 - 80.0, i as f32 * -1.1 + 50.0);
        let expected = look.height_over(x, z, 12.5, cell, 1.0);
        let found = water_at(&world, v(x, -5.0, z)).unwrap();
        assert!(
            (found.surface - expected).abs() < 1e-5,
            "{} vs {expected}",
            found.surface
        );
        // A point between the rest and a crest is in the water.
        if expected > 0.2 {
            assert!(water_at(&world, v(x, expected - 0.1, z)).is_some());
            above_rest += 1;
        }
        // Above the wave isn't.
        assert!(water_at(&world, v(x, expected + 0.05, z)).is_none());
    }
    assert!(above_rest > 10, "only {above_rest} crests");
    // The waves roll on with the clock.
    let now = water_at(&world, v(7.0, -5.0, 7.0)).unwrap().surface;
    world.set_game_clock(14.0);
    assert_ne!(water_at(&world, v(7.0, -5.0, 7.0)).unwrap().surface, now);
}

#[test]
fn a_terrains_flood_has_waves_too() {
    let mut world = World::new();
    let land = terrain(&mut world);
    set(&mut world, land, "Water", Value::Bool(true));
    set(&mut world, land, "WaterLevel", Value::Number(5.0));
    set(&mut world, land, "WavePhysics", Value::Bool(true));
    set(&mut world, land, "WaveHeight", Value::Number(1.0));
    set(&mut world, land, "WaveVariation", Value::Number(0.0));
    let mut swing = |x: f32| {
        (0..60)
            .map(|i| {
                world.set_game_clock(i as f64 * 0.21);
                let water = WaterBodies::of(&world);
                water
                    .at(v(x, -20.0, 3.0))
                    .map_or(0.0, |s| (s.surface - 5.0).abs())
            })
            .fold(0.0f32, f32::max)
    };
    // The -X half's ground is at 0, five under the flood: deep enough
    // for the waves' full height.
    let deep = swing(-20.0);
    assert!(deep > 0.3, "{deep}");
}

/// A small flood rides small waves, as it's drawn (`sizes`): its default
/// waves fit its size; set by hand they're kept.
#[test]
fn a_small_floods_default_waves_fit_its_size() {
    let mut world = World::new();
    let land = terrain(&mut world);
    set(&mut world, land, "Water", Value::Bool(true));
    set(&mut world, land, "WaterLevel", Value::Number(5.0));
    set(&mut world, land, "WavePhysics", Value::Bool(true));
    set(&mut world, land, "WaveVariation", Value::Number(0.0));
    let swing = |world: &mut World| {
        (0..60)
            .map(|i| {
                world.set_game_clock(i as f64 * 0.21);
                WaterBodies::of(world)
                    .at(v(-20.0, -20.0, 3.0))
                    .map_or(0.0, |s| (s.surface - 5.0).abs())
            })
            .fold(0.0f32, f32::max)
    };
    let fitted = swing(&mut world);
    set(&mut world, land, "WaveHeight", Value::Number(0.26));
    let by_hand = swing(&mut world);
    assert!(by_hand > 0.1, "{by_hand}");
    assert!(fitted < by_hand * 0.3, "{fitted} against {by_hand}");
}
