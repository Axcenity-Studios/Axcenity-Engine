//! Phase 38: collision groups, CanTouch, TouchEnded and scripts' queries.

use axcenity_core::{CFrame, ClassName, InstanceId, Value, Vector3, World};

use super::*;

fn part(world: &mut World, position: Vector3, size: Vector3, anchored: bool) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(position));
    set(world, id, "Size", Value::Vector3(size));
    set(world, id, "Anchored", Value::Bool(anchored));
    id
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn group(world: &mut World, id: InstanceId, name: &str) {
    set(world, id, "CollisionGroup", Value::String(name.to_owned()));
}

fn y(world: &World, id: InstanceId) -> f32 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
        .y
}

fn floor(world: &mut World) -> InstanceId {
    part(
        world,
        Vector3::new(0.0, -0.5, 0.0),
        Vector3::new(40.0, 1.0, 40.0),
        true,
    )
}

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

/// Pairs of parts, as physics reports touches.
type Pairs = Vec<(InstanceId, InstanceId)>;

/// Runs `seconds` at 60 frames a second, collecting touches and ends.
fn run(physics: &mut Physics, world: &mut World, seconds: f64) -> (Pairs, Pairs) {
    let (mut touches, mut ends) = (Vec::new(), Vec::new());
    for _ in 0..(seconds * 60.0).round() as u32 {
        physics.step(world, 1.0 / 60.0);
        touches.extend(physics.take_touches());
        ends.extend(physics.take_touch_ends());
    }
    (touches, ends)
}

#[test]
fn parts_in_groups_set_not_to_collide_fall_through_each_other_but_not_the_floor() {
    let mut world = World::new();
    floor(&mut world);
    // A crate resting on a ledge in "NPCs"; a block in "Players" dropped on it.
    let ledge = part(&mut world, v(0.0, 2.0, 0.0), v(4.0, 1.0, 4.0), true);
    let block = part(&mut world, v(0.0, 6.0, 0.0), v(2.0, 1.0, 2.0), false);
    let groups = world.collision_groups_mut();
    groups.register("Players").unwrap();
    groups.register("NPCs").unwrap();
    groups.set_collidable("Players", "NPCs", false).unwrap();
    group(&mut world, ledge, "NPCs");
    group(&mut world, block, "Players");
    let mut physics = Physics::new();
    let (touches, _) = run(&mut physics, &mut world, 2.0);
    // It passed the ledge and landed on the floor (Default collides).
    assert!(
        (y(&world, block) - 0.5).abs() < 0.05,
        "{}",
        y(&world, block)
    );
    assert!(!touches.iter().any(|&(a, b)| a == ledge || b == ledge));

    // Collidable again, a block dropped onto the ledge stays on it.
    world
        .collision_groups_mut()
        .set_collidable("Players", "NPCs", true)
        .unwrap();
    let second = part(&mut world, v(0.0, 6.0, 0.0), v(2.0, 1.0, 2.0), false);
    group(&mut world, second, "Players");
    run(&mut physics, &mut world, 2.0);
    assert!(
        (y(&world, second) - 3.0).abs() < 0.05,
        "{}",
        y(&world, second)
    );
}

#[test]
fn touch_ended_fires_once_when_a_part_leaves_another() {
    let mut world = World::new();
    let floor = floor(&mut world);
    let block = part(&mut world, v(0.0, 3.0, 0.0), v(2.0, 1.0, 2.0), false);
    let mut physics = Physics::new();
    let (touches, ends) = run(&mut physics, &mut world, 1.0);
    assert_eq!(touches, vec![(floor.min(block), floor.max(block))]);
    assert!(ends.is_empty(), "{ends:?}");

    // Thrown up, it leaves the floor: one TouchEnded, then it lands again.
    set(
        &mut world,
        block,
        "AssemblyLinearVelocity",
        Value::Vector3(v(0.0, 60.0, 0.0)),
    );
    let (touches, ends) = run(&mut physics, &mut world, 0.3);
    assert_eq!(ends, vec![(floor.min(block), floor.max(block))]);
    assert!(touches.is_empty(), "{touches:?}");
    // It lands again, maybe bouncing: each touch but the last one ends once.
    let (touches, ends) = run(&mut physics, &mut world, 2.0);
    assert!(!touches.is_empty());
    assert_eq!(ends.len(), touches.len() - 1, "{touches:?} {ends:?}");
}

#[test]
fn a_part_with_can_touch_off_touches_nothing_and_ends_its_touches() {
    let mut world = World::new();
    floor(&mut world);
    let block = part(&mut world, v(0.0, 3.0, 0.0), v(2.0, 1.0, 2.0), false);
    let mut physics = Physics::new();
    let (touches, _) = run(&mut physics, &mut world, 1.0);
    assert_eq!(touches.len(), 1);
    set(&mut world, block, "CanTouch", Value::Bool(false));
    let (touches, ends) = run(&mut physics, &mut world, 0.1);
    assert_eq!(ends.len(), 1, "it stops touching at once");
    assert!(touches.is_empty());
    // It still rests on the floor: CanTouch isn't CanCollide.
    assert!((y(&world, block) - 0.5).abs() < 0.05);

    let falling = part(&mut world, v(5.0, 3.0, 0.0), v(2.0, 1.0, 2.0), false);
    set(&mut world, falling, "CanTouch", Value::Bool(false));
    let (touches, _) = run(&mut physics, &mut world, 1.0);
    assert!(touches.is_empty(), "{touches:?}");
}

/// A character's body, a wall behind it and the floor: a ray from the
/// shooter's eyes through its own body.
#[test]
fn a_raycast_that_excludes_the_shooter_hits_the_wall_behind_it() {
    let mut world = World::new();
    floor(&mut world);
    let character = world.create(ClassName::Model).unwrap();
    world
        .set_parent(character, Some(world.workspace()))
        .unwrap();
    let torso = part(&mut world, v(0.0, 3.0, 0.0), v(2.0, 2.0, 1.0), true);
    world.set_parent(torso, Some(character)).unwrap();
    let wall = part(&mut world, v(0.0, 3.0, -10.0), v(10.0, 6.0, 1.0), true);
    let origin = v(0.0, 3.0, 2.0);
    let direction = v(0.0, 0.0, -50.0);

    let unfiltered = raycast(
        &world,
        &Assets::default(),
        origin,
        direction,
        &QueryParams::default(),
    );
    assert_eq!(unfiltered.unwrap().instance, torso);

    let params = QueryParams {
        filter: vec![character],
        ..QueryParams::default()
    };
    let hit = raycast(&world, &Assets::default(), origin, direction, &params).unwrap();
    assert_eq!(hit.instance, wall);
    assert!((hit.position.z + 9.5).abs() < 1e-3, "{hit:?}");
    assert_eq!(hit.normal, v(0.0, 0.0, 1.0));

    // Include finds only what's listed.
    let only_wall = QueryParams {
        filter: vec![wall],
        include: true,
        ..QueryParams::default()
    };
    let hit = raycast(&world, &Assets::default(), origin, direction, &only_wall).unwrap();
    assert_eq!(hit.instance, wall);
}

#[test]
fn queries_respect_can_collide_can_query_and_collision_groups() {
    let mut world = World::new();
    let ghost = part(&mut world, v(0.0, 0.0, -3.0), v(4.0, 4.0, 1.0), true);
    let glass = part(&mut world, v(0.0, 0.0, -6.0), v(4.0, 4.0, 1.0), true);
    let wall = part(&mut world, v(0.0, 0.0, -9.0), v(4.0, 4.0, 1.0), true);
    set(&mut world, ghost, "CanCollide", Value::Bool(false));
    set(&mut world, glass, "CanQuery", Value::Bool(false));
    world.collision_groups_mut().register("Bullets").unwrap();
    world.collision_groups_mut().register("Walls").unwrap();
    world
        .collision_groups_mut()
        .set_collidable("Bullets", "Walls", false)
        .unwrap();
    let assets = Assets::default();
    let cast = |world: &World, params: &QueryParams| {
        raycast(world, &assets, v(0.0, 0.0, 0.0), v(0.0, 0.0, -20.0), params)
            .map(|hit| hit.instance)
    };
    let scripted = QueryParams {
        respect_can_query: true,
        collision_group: Some("Bullets".to_owned()),
        ..QueryParams::default()
    };
    assert_eq!(cast(&world, &scripted), Some(ghost));
    let solid = QueryParams {
        respect_can_collide: true,
        ..scripted.clone()
    };
    assert_eq!(cast(&world, &solid), Some(wall), "glass can't be queried");
    group(&mut world, wall, "Walls");
    assert_eq!(
        cast(&world, &solid),
        None,
        "bullets don't collide with walls"
    );
    // The characters' probes don't respect CanQuery.
    let probe = QueryParams {
        respect_can_collide: true,
        ..QueryParams::default()
    };
    assert_eq!(cast(&world, &probe), Some(glass));
}

#[test]
fn get_parts_in_part_lists_exactly_the_parts_inside_a_trigger_zone() {
    let mut world = World::new();
    let zone = part(&mut world, v(0.0, 5.0, 0.0), v(10.0, 10.0, 10.0), true);
    set(&mut world, zone, "CanCollide", Value::Bool(false));
    let inside = part(&mut world, v(2.0, 2.0, 2.0), v(1.0, 1.0, 1.0), true);
    let crossing = part(&mut world, v(5.0, 5.0, 0.0), v(2.0, 2.0, 2.0), true);
    let hidden = part(&mut world, v(-2.0, 5.0, 0.0), v(1.0, 1.0, 1.0), true);
    set(&mut world, hidden, "CanQuery", Value::Bool(false));
    let _outside = part(&mut world, v(20.0, 5.0, 0.0), v(1.0, 1.0, 1.0), true);
    // A ball whose bounding box reaches the zone's corner, but not the ball.
    let ball = part(&mut world, v(5.9, 10.9, 5.9), v(2.0, 2.0, 2.0), true);
    set(
        &mut world,
        ball,
        "Shape",
        Value::PartType(axcenity_core::PartType::Ball),
    );
    let assets = Assets::default();
    let params = QueryParams {
        respect_can_query: true,
        ..QueryParams::default()
    };
    assert_eq!(
        parts_in_part(&world, &assets, zone, &params),
        vec![inside, crossing]
    );

    // Bounds queries count the ball by its box.
    let cframe = CFrame {
        position: v(0.0, 5.0, 0.0),
        ..CFrame::IDENTITY
    };
    let in_box = parts_in_box(&world, &assets, cframe, v(10.0, 10.0, 10.0), &params);
    assert_eq!(in_box, vec![zone, inside, crossing, ball]);
    let near = parts_in_radius(&world, &assets, v(20.0, 5.0, 0.0), 1.0, &params);
    assert_eq!(near, vec![_outside]);
    let limited = QueryParams {
        max_parts: 2,
        ..params.clone()
    };
    assert_eq!(
        parts_in_box(&world, &assets, cframe, v(10.0, 10.0, 10.0), &limited).len(),
        2
    );
}

#[test]
fn shape_casts_find_the_first_part_they_sweep_into() {
    let mut world = World::new();
    let wall = part(&mut world, v(0.0, 0.0, -10.0), v(10.0, 10.0, 1.0), true);
    // Off to the side: a ray misses it, a wide ball doesn't.
    let post = part(&mut world, v(2.5, 0.0, -5.0), v(1.0, 10.0, 1.0), true);
    let assets = Assets::default();
    let params = QueryParams::default();
    let ray = raycast(
        &world,
        &assets,
        v(0.0, 0.0, 0.0),
        v(0.0, 0.0, -20.0),
        &params,
    );
    assert_eq!(ray.unwrap().instance, wall);

    let ball = CastShape::Ball {
        center: v(0.0, 0.0, 0.0),
        radius: 2.5,
    };
    let hit = shapecast(&world, &assets, ball, v(0.0, 0.0, -20.0), &params).unwrap();
    assert_eq!(hit.instance, post);
    let small = CastShape::Ball {
        center: v(0.0, 0.0, 0.0),
        radius: 1.0,
    };
    let hit = shapecast(&world, &assets, small, v(0.0, 0.0, -20.0), &params).unwrap();
    assert_eq!(hit.instance, wall);
    // The ball's front reaches the wall's face (z = -9.5) after 8.5 units.
    assert!((hit.distance - 8.5).abs() < 1e-3, "{hit:?}");
    assert!((hit.position.z + 9.5).abs() < 1e-3, "{hit:?}");

    let block = CastShape::Block {
        cframe: CFrame::IDENTITY,
        size: v(6.0, 1.0, 1.0),
    };
    let hit = shapecast(&world, &assets, block, v(0.0, 0.0, -20.0), &params).unwrap();
    assert_eq!(hit.instance, post);

    // A part sweeps as its own shape and never hits itself.
    let bullet = part(&mut world, v(2.5, 0.0, 0.0), v(1.0, 1.0, 1.0), true);
    let hit = shapecast(
        &world,
        &assets,
        CastShape::Part(bullet),
        v(0.0, 0.0, -20.0),
        &params,
    );
    assert_eq!(hit.unwrap().instance, post);
    // A shape that starts inside a part passes it by.
    let inside = CastShape::Ball {
        center: v(2.5, 0.0, -5.0),
        radius: 0.25,
    };
    let hit = shapecast(&world, &assets, inside, v(0.0, 0.0, -20.0), &params);
    assert_eq!(hit.unwrap().instance, wall);
}

#[test]
fn a_ray_hits_the_end_of_a_long_part_whose_center_is_far_from_it() {
    let mut world = World::new();
    let beam = part(&mut world, v(100.0, 0.0, 0.0), v(220.0, 1.0, 1.0), true);
    let hit = raycast(
        &world,
        &Assets::default(),
        v(-5.0, 5.0, 0.0),
        v(0.0, -10.0, 0.0),
        &QueryParams::default(),
    )
    .unwrap();
    assert_eq!(hit.instance, beam);
    assert!((hit.distance - 4.5).abs() < 1e-3, "{hit:?}");
}

#[test]
fn a_ray_past_a_part_does_not_find_it() {
    let mut world = World::new();
    part(&mut world, v(0.0, 0.0, 0.0), v(2.0, 2.0, 2.0), true);
    let hit = raycast(
        &world,
        &Assets::default(),
        v(5.0, 5.0, 0.0),
        v(0.0, -10.0, 0.0),
        &QueryParams::default(),
    );
    assert_eq!(hit, None);
}

/// How far down from 50 units up a ray at (-46, -46) meets `world`.
fn drop_onto(world: &World) -> f32 {
    raycast(
        world,
        &Assets::default(),
        v(-46.0, 50.0, -46.0),
        v(0.0, -100.0, 0.0),
        &QueryParams::default(),
    )
    .unwrap()
    .distance
}

/// Raises the default Terrain to 16 units around (-46, -46).
fn raise(world: &mut World, terrain: InstanceId) {
    let data = world.terrain_mut(terrain).unwrap();
    let rect = axcenity_core::SampleRect::new(90, 90, 120, 120);
    let heights = data.heights_mut_in(rect);
    for z in 90..120 {
        for x in 90..120 {
            heights[z * 257 + x] = 0.375;
        }
    }
}

#[test]
fn rays_meet_a_terrain_where_it_is_now_after_an_edit_or_in_a_copy() {
    let mut world = World::new();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    assert!((drop_onto(&world) - 50.0).abs() < 0.01);

    let mut copy = world.clone();
    raise(&mut copy, terrain);
    assert!((drop_onto(&copy) - 34.0).abs() < 0.01, "the edited copy");
    assert!((drop_onto(&world) - 50.0).abs() < 0.01, "the original");

    raise(&mut world, terrain);
    assert!(
        (drop_onto(&world) - 34.0).abs() < 0.01,
        "the edited original"
    );
}

// --- Kept bounding balls (roadmap L4) ----------------------------------------

/// What a straight-down ray at `x` hits, with the default params.
fn hit_below(world: &World, x: f32) -> Option<InstanceId> {
    raycast(
        world,
        &Assets::default(),
        v(x, 50.0, 0.0),
        v(0.0, -100.0, 0.0),
        &QueryParams::default(),
    )
    .map(|hit| hit.instance)
}

#[test]
fn a_ray_finds_a_part_where_it_is_now_not_where_it_was() {
    let mut world = World::new();
    let block = part(&mut world, v(0.0, 0.0, 0.0), v(2.0, 2.0, 2.0), true);
    assert_eq!(hit_below(&world, 0.0), Some(block));
    assert_eq!(hit_below(&world, 20.0), None);
    // Moved and resized after the first query: the kept ball must follow.
    set(
        &mut world,
        block,
        "Position",
        Value::Vector3(v(20.0, 0.0, 0.0)),
    );
    assert_eq!(hit_below(&world, 0.0), None);
    assert_eq!(hit_below(&world, 20.0), Some(block));
    set(&mut world, block, "Size", Value::Vector3(v(60.0, 2.0, 2.0)));
    assert_eq!(hit_below(&world, 0.0), Some(block));
}

#[test]
fn a_ray_sees_parts_added_removed_and_moved_into_models() {
    let mut world = World::new();
    assert_eq!(hit_below(&world, 5.0), None);
    let block = part(&mut world, v(5.0, 0.0, 0.0), v(2.0, 2.0, 2.0), true);
    assert_eq!(hit_below(&world, 5.0), Some(block));
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    world.set_parent(block, Some(model)).unwrap();
    assert_eq!(hit_below(&world, 5.0), Some(block), "inside a Model");
    world.set_parent(block, None).unwrap();
    assert_eq!(hit_below(&world, 5.0), None, "taken out of the Workspace");
    world.set_parent(block, Some(world.workspace())).unwrap();
    world.destroy(block).unwrap();
    assert_eq!(hit_below(&world, 5.0), None, "destroyed");
}

#[test]
fn a_copy_of_the_world_keeps_its_own_bounds() {
    let mut world = World::new();
    let block = part(&mut world, v(0.0, 0.0, 0.0), v(2.0, 2.0, 2.0), true);
    let mut copy = world.clone();
    assert_eq!(hit_below(&world, 0.0), Some(block));
    assert_eq!(hit_below(&copy, 0.0), Some(block));
    // Same ID and the same revision in both, different places.
    set(
        &mut copy,
        block,
        "Position",
        Value::Vector3(v(30.0, 0.0, 0.0)),
    );
    set(
        &mut world,
        block,
        "Position",
        Value::Vector3(v(-30.0, 0.0, 0.0)),
    );
    assert_eq!(hit_below(&world, -30.0), Some(block));
    assert_eq!(hit_below(&copy, -30.0), None);
    assert_eq!(hit_below(&copy, 30.0), Some(block));
}

#[test]
fn of_two_parts_at_the_same_distance_the_first_in_the_tree_wins() {
    let mut world = World::new();
    let first = part(&mut world, v(0.0, 0.0, 0.0), v(2.0, 2.0, 2.0), true);
    let second = part(&mut world, v(0.0, 0.0, 0.0), v(2.0, 2.0, 2.0), true);
    assert_eq!(hit_below(&world, 0.0), Some(first));
    // Reordered among the Workspace's children: the walk follows.
    world.set_parent(first, None).unwrap();
    world.set_parent(first, Some(world.workspace())).unwrap();
    assert_eq!(hit_below(&world, 0.0), Some(second));
}

// --- Points inside solids (roadmap R18.2) -------------------------------------

#[test]
fn points_inside_colliding_parts_and_under_terrain_are_inside_solids() {
    let mut world = World::new();
    let wall = part(&mut world, v(0.0, 5.0, 0.0), v(1.0, 10.0, 10.0), true);
    let ball = part(&mut world, v(10.0, 5.0, 0.0), v(4.0, 4.0, 4.0), true);
    set(
        &mut world,
        ball,
        "Shape",
        Value::PartType(axcenity_core::PartType::Ball),
    );
    let sensor = part(&mut world, v(20.0, 5.0, 0.0), v(4.0, 4.0, 4.0), true);
    set(&mut world, sensor, "CanCollide", Value::Bool(false));
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    let points = [
        v(0.2, 5.0, 3.0),      // in the wall
        v(1.0, 5.0, 3.0),      // beside it
        v(10.0, 5.5, 0.5),     // in the ball
        v(11.9, 6.9, 0.0),     // in the ball's box, not the ball
        v(20.0, 5.0, 0.0),     // in a part that doesn't collide
        v(-46.0, -3.0, -46.0), // under the ground
        v(-46.0, 3.0, -46.0),  // above it
    ];
    let assets = Assets::default();
    assert_eq!(
        inside_solids(&world, &assets, &points, &[]),
        [true, false, true, false, false, true, false]
    );
    let skipped = inside_solids(&world, &assets, &points[..1], &[wall]);
    assert_eq!(skipped, [false], "a skipped part isn't solid");
}

/// A box of a model, its one material as `material` says.
fn block_model(material: axcenity_assets::ModelMaterial) -> axcenity_assets::Model {
    let corners: Vec<[f32; 3]> = (0..8)
        .map(|i| [(i & 1) as f32, ((i >> 1) & 1) as f32, ((i >> 2) & 1) as f32])
        .collect();
    let primitive = axcenity_assets::Primitive::new(
        corners,
        vec![[0.0, 1.0, 0.0]; 8],
        Vec::new(),
        vec![
            0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4,
            6, 1, 3, 5, 3, 7, 5,
        ],
        material,
    );
    axcenity_assets::Model::from_primitives(vec![primitive]).unwrap()
}

/// The weather's sky-visibility rays: a hit on a plant's crown (a model
/// with leaves) says so and where it stands, so the rays can be cast on
/// through it and snow drifts against its trunk.
#[test]
fn a_hit_on_leaves_says_so() {
    let mut world = World::new();
    floor(&mut world);
    let assets = Assets::default();
    let leaves = axcenity_assets::ModelMaterial {
        flutter: 0.1,
        ..axcenity_assets::ModelMaterial::default()
    };
    assets.insert("crown.glb", block_model(leaves));
    assets.insert(
        "crate.glb",
        block_model(axcenity_assets::ModelMaterial::default()),
    );
    for (x, mesh_id) in [(0.0, "crown.glb"), (10.0, "crate.glb")] {
        let id = world.create(ClassName::MeshPart).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        set(&mut world, id, "MeshId", Value::String(mesh_id.to_owned()));
        set(&mut world, id, "Position", Value::Vector3(v(x, 8.0, 0.0)));
        set(&mut world, id, "Size", Value::Vector3(v(6.0, 6.0, 6.0)));
        set(&mut world, id, "Anchored", Value::Bool(true));
    }
    let down = |x: f32| (v(x, 30.0, 0.0), v(x, -1.0, 0.0));
    let hits = surface_hits(&world, &assets, None, &[down(0.0), down(10.0), down(20.0)]);
    let crown = hits[0].unwrap();
    assert!(
        (crown.position.y - 11.0).abs() < 1e-3
            && crown
                .plant
                .is_some_and(|foot| (foot.y - 5.0).abs() < 1e-3 && foot.x.abs() < 1e-3),
        "{crown:?}"
    );
    let top = hits[1].unwrap();
    assert!(
        (top.position.y - 11.0).abs() < 1e-3 && top.plant.is_none(),
        "{top:?}"
    );
    assert!(hits[2].unwrap().plant.is_none(), "the floor");
    // Cast on from just inside the crown, the ray passes out to the floor.
    let under = surface_hits(
        &world,
        &assets,
        None,
        &[(v(0.0, 10.95, 0.0), v(0.0, -1.0, 0.0))],
    );
    assert!(under[0].unwrap().position.y.abs() < 1e-3, "{under:?}");
}

/// A path that starts inside one piece of a model's collision passes out
/// of that piece only: from inside a porch's roof down, it lands on the
/// porch's floor, a piece of the same model, not on the ground under the
/// house (the weather's look under a roof for the snow that drifts in,
/// Paul's Desert Homestead, 2026-12-14).
#[test]
fn a_path_from_inside_one_collision_piece_still_meets_the_others() {
    let mut world = World::new();
    let ground = floor(&mut world);
    let assets = Assets::default();
    let mut porch = block_model(axcenity_assets::ModelMaterial::default());
    let piece = |low: [f32; 3], high: [f32; 3]| -> Vec<[f32; 3]> {
        (0..8)
            .map(|i| {
                [
                    if i & 1 == 0 { low[0] } else { high[0] },
                    if i & 2 == 0 { low[1] } else { high[1] },
                    if i & 4 == 0 { low[2] } else { high[2] },
                ]
            })
            .collect()
    };
    // In the part's box (-0.5 to 0.5): a roof over the top fifth, a floor
    // under the bottom fifth, open between.
    porch.collision = vec![
        piece([-0.5, 0.3, -0.5], [0.5, 0.5, 0.5]),
        piece([-0.5, -0.5, -0.5], [0.5, -0.3, 0.5]),
    ];
    assets.insert("porch.glb", porch);
    let id = world.create(ClassName::MeshPart).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(
        &mut world,
        id,
        "MeshId",
        Value::String("porch.glb".to_owned()),
    );
    set(&mut world, id, "Position", Value::Vector3(v(0.0, 6.0, 0.0)));
    set(&mut world, id, "Size", Value::Vector3(v(10.0, 10.0, 10.0)));
    set(&mut world, id, "Anchored", Value::Bool(true));
    // The model stands from y 1 to 11: its roof from 9, its floor up to 3.
    let hits = surface_hits(
        &world,
        &assets,
        None,
        &[
            // From inside the roof, down.
            (v(0.0, 10.9, 0.0), v(0.0, -1.0, 0.0)),
            // From just over the floor, up: the roof's underside.
            (v(0.0, 3.05, 0.0), v(0.0, 10.9, 0.0)),
            // From inside the floor, down: out of it to the ground.
            (v(0.0, 2.0, 0.0), v(0.0, -1.0, 0.0)),
        ],
    );
    let down = hits[0].unwrap();
    assert_eq!(down.instance, id);
    assert!((down.position.y - 3.0).abs() < 1e-3, "{down:?}");
    let up = hits[1].unwrap();
    assert!(
        up.instance == id && (up.position.y - 9.0).abs() < 1e-3,
        "{up:?}"
    );
    let out = hits[2].unwrap();
    assert!(
        out.instance == ground && out.position.y.abs() < 1e-3,
        "{out:?}"
    );
}

/// Roadmap R17.4: particles' paths meet solid surfaces, passing by their
/// own part, parts with CanCollide off and the parts they start inside.
#[test]
fn particle_paths_meet_solid_surfaces_but_not_their_own_part_or_sensors() {
    let mut world = World::new();
    let ground = floor(&mut world);
    let own = part(&mut world, v(0.0, 5.0, 0.0), v(2.0, 2.0, 2.0), true);
    let sensor = part(&mut world, v(10.0, 3.0, 0.0), v(4.0, 1.0, 4.0), true);
    set(&mut world, sensor, "CanCollide", Value::Bool(false));
    let assets = Assets::default();
    let paths = [
        // From inside its own part down through it to the floor.
        (v(0.0, 5.0, 0.0), v(0.0, -1.0, 0.0)),
        // Through a sensor to the floor.
        (v(10.0, 5.0, 0.0), v(10.0, -1.0, 0.0)),
        // Short of the floor.
        (v(-5.0, 5.0, 0.0), v(-5.0, 1.0, 0.0)),
        // Starting inside the floor: passes out of it.
        (v(5.0, -0.5, 0.0), v(5.0, 2.0, 0.0)),
        // Not a path.
        (v(1.0, 1.0, 1.0), v(1.0, 1.0, 1.0)),
    ];
    let hits = surface_hits(&world, &assets, Some(own), &paths);
    assert_eq!(hits.len(), paths.len());
    for hit in &hits[..2] {
        let hit = hit.unwrap();
        assert_eq!(hit.instance, ground);
        assert!(hit.position.y.abs() < 1e-3, "{hit:?}");
        assert_eq!(hit.normal, v(0.0, 1.0, 0.0));
    }
    assert_eq!(hits[1].unwrap().position.x, 10.0);
    assert!(hits[2..].iter().all(Option::is_none), "{hits:?}");

    // Without skipping it, the own part stops the first path... except it
    // starts inside it, so it still passes out to the floor.
    let hits = surface_hits(&world, &assets, None, &paths[..1]);
    assert_eq!(hits[0].unwrap().instance, ground);
    // From above, the own part is hit.
    let hits = surface_hits(
        &world,
        &assets,
        None,
        &[(v(0.0, 9.0, 0.0), v(0.0, -1.0, 0.0))],
    );
    assert_eq!(hits[0].unwrap().instance, own);
    assert!(surface_hits(&world, &assets, None, &[]).is_empty());
}

/// A box from `low` to `high` of `material`.
fn box_primitive(
    low: [f32; 3],
    high: [f32; 3],
    material: axcenity_assets::ModelMaterial,
) -> axcenity_assets::Primitive {
    let corners: Vec<[f32; 3]> = (0..8)
        .map(|i| {
            [
                if i & 1 == 0 { low[0] } else { high[0] },
                if i & 2 == 0 { low[1] } else { high[1] },
                if i & 4 == 0 { low[2] } else { high[2] },
            ]
        })
        .collect();
    axcenity_assets::Primitive::new(
        corners,
        vec![[0.0, 1.0, 0.0]; 8],
        Vec::new(),
        vec![
            0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4,
            6, 1, 3, 5, 3, 7, 5,
        ],
        material,
    )
}

/// A tree scattered on a Terrain collides as its bare trunk: a ray or a
/// follow camera's ball passes under its crown to the ground, and meets
/// the trunk. Only the weather's rays (and queries asking for crowns)
/// still find the crown, so rain and snow are partly sheltered under it.
/// Its whole hull stopped the camera in the air round the leaves and
/// pushed it into the trunk (showcase shoot, 2026-12-21).
#[test]
fn a_scattered_tree_collides_as_its_trunk_and_shelters_with_its_crown() {
    let leaves = axcenity_assets::ModelMaterial {
        flutter: 0.1,
        translucency: 0.4,
        ..axcenity_assets::ModelMaterial::default()
    };
    // A trunk 1 unit across and 6 tall, and a crown 8 across from 4 up.
    let tree = axcenity_assets::Model::from_primitives(vec![
        box_primitive(
            [-0.5, 0.0, -0.5],
            [0.5, 6.0, 0.5],
            axcenity_assets::ModelMaterial::default(),
        ),
        box_primitive([-4.0, 4.0, -4.0], [4.0, 10.0, 4.0], leaves),
    ])
    .unwrap();
    let trunk = shapes::trunk_of(&tree).expect("a bare trunk");
    assert!((trunk.height - 4.0).abs() < 1e-3, "{trunk:?}");
    assert!(trunk.radius > 0.5 && trunk.radius < 0.75, "{trunk:?}");
    let assets = Assets::default();
    assets.insert("tree.glb", tree);

    let mut world = World::new();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    set(
        &mut world,
        terrain,
        "Position",
        Value::Vector3(v(0.0, 0.0, 0.0)),
    );
    set(
        &mut world,
        terrain,
        "Size",
        Value::Vector3(v(32.0, 16.0, 32.0)),
    );
    let mut data = axcenity_core::TerrainData::flat(9, 9, 0.0).unwrap();
    data.foliage_mut().push(axcenity_core::FoliageInstance {
        source: axcenity_core::FoliageSource::Model("tree.glb".to_owned()),
        x: 4.0,
        z: 4.0,
        yaw: 0.0,
        scale: 1.0,
        collide: true,
        shadow: true,
        lean: 0.0,
        sink: 0.0,
    });
    world.set_terrain(terrain, std::sync::Arc::new(data));
    let ground_y = raycast(
        &world,
        &assets,
        v(12.0, 30.0, 0.0),
        v(0.0, -40.0, 0.0),
        &QueryParams::default(),
    )
    .expect("the ground")
    .position
    .y;

    // Under the crown, beside the trunk: the ground.
    let under = raycast(
        &world,
        &assets,
        v(3.0, 30.0, 0.0),
        v(0.0, -40.0, 0.0),
        &QueryParams::default(),
    )
    .unwrap();
    assert!((under.position.y - ground_y).abs() < 1e-3, "{under:?}");
    // The trunk stops a ray down on it where the leaves start.
    let top = raycast(
        &world,
        &assets,
        v(0.0, 30.0, 0.0),
        v(0.0, -40.0, 0.0),
        &QueryParams::default(),
    )
    .unwrap();
    assert!(
        (top.position.y - (ground_y + 4.0)).abs() < 0.05 && top.plant.is_some(),
        "{top:?}"
    );
    // A camera's ball swept toward the trunk under the crown meets it.
    let ball = CastShape::Ball {
        center: v(-3.0, ground_y + 2.0, 0.0),
        radius: 0.25,
    };
    let met = shapecast(
        &world,
        &assets,
        ball,
        v(6.0, 0.0, 0.0),
        &QueryParams::default(),
    )
    .expect("the trunk");
    assert!(
        (met.distance - (3.0 - 0.25 - trunk.radius)).abs() < 0.1,
        "{met:?}"
    );
    // The weather's rays and a query asking for crowns find the crown.
    let rain = surface_hits(
        &world,
        &assets,
        None,
        &[(v(3.0, 30.0, 0.0), v(3.0, -10.0, 0.0))],
    );
    let crown = rain[0].unwrap();
    assert!(
        (crown.position.y - (ground_y + 10.0)).abs() < 0.05 && crown.plant.is_some(),
        "{crown:?}"
    );
    let with_crowns = QueryParams {
        crowns: true,
        ..QueryParams::default()
    };
    let roof = raycast(
        &world,
        &assets,
        v(3.0, 1.0, 0.0),
        v(0.0, 40.0, 0.0),
        &with_crowns,
    );
    assert!(roof.is_some_and(|hit| hit.plant.is_some()), "{roof:?}");
    let open = raycast(
        &world,
        &assets,
        v(3.0, 1.0, 0.0),
        v(0.0, 40.0, 0.0),
        &QueryParams::default(),
    );
    assert!(open.is_none(), "{open:?}");
}

/// A Terrain 32 units square with one tree scattered on it (a trunk 1
/// across and 6 tall, its leaves 8 across from 4 up to 10), colliding or
/// not.
fn terrain_with_a_tree(collide: bool) -> (World, Assets) {
    terrain_with_trees(collide, v(0.0, 0.0, 0.0), 32.0, &[(4.0, 4.0)])
}

/// A Terrain `size` units square at `position` (9 × 9 samples), with that
/// tree at each of `spots` (in samples).
fn terrain_with_trees(
    collide: bool,
    position: Vector3,
    size: f32,
    spots: &[(f32, f32)],
) -> (World, Assets) {
    let leaves = axcenity_assets::ModelMaterial {
        flutter: 0.1,
        translucency: 0.4,
        ..axcenity_assets::ModelMaterial::default()
    };
    let tree = axcenity_assets::Model::from_primitives(vec![
        box_primitive(
            [-0.5, 0.0, -0.5],
            [0.5, 6.0, 0.5],
            axcenity_assets::ModelMaterial::default(),
        ),
        box_primitive([-4.0, 4.0, -4.0], [4.0, 10.0, 4.0], leaves),
    ])
    .unwrap();
    let assets = Assets::default();
    assets.insert("tree.glb", tree);
    let mut world = World::new();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    set(&mut world, terrain, "Position", Value::Vector3(position));
    set(
        &mut world,
        terrain,
        "Size",
        Value::Vector3(v(size, 16.0, size)),
    );
    let mut data = axcenity_core::TerrainData::flat(9, 9, 0.0).unwrap();
    for &(x, z) in spots {
        data.foliage_mut().push(axcenity_core::FoliageInstance {
            source: axcenity_core::FoliageSource::Model("tree.glb".to_owned()),
            x,
            z,
            yaw: 0.0,
            scale: 1.0,
            collide,
            shadow: true,
            lean: 0.0,
            sink: 0.0,
        });
    }
    world.set_terrain(terrain, std::sync::Arc::new(data));
    (world, assets)
}

/// A tree that doesn't collide still shelters what's under it from the
/// rain, the snow and the sky (2026-12-25: Overgrown Street's forest is
/// 14,581 scattered trees, none colliding, so the weather saw no canopy
/// anywhere in it and the wet forest mirrored the open sky). Anyone walks
/// through it, and only the weather's rays find its crown.
#[test]
fn a_tree_that_doesnt_collide_still_shelters_with_its_crown() {
    let (world, assets) = terrain_with_a_tree(false);
    let down = |x: f32| {
        raycast(
            &world,
            &assets,
            v(x, 30.0, 0.0),
            v(0.0, -40.0, 0.0),
            &QueryParams::default(),
        )
        .expect("the ground")
    };
    let ground_y = down(12.0).position.y;
    // No trunk stops anyone: a ray down on it meets the ground.
    assert!((down(0.0).position.y - ground_y).abs() < 1e-3);
    // The weather's rays meet the crown at its top, over the trunk and
    // beside it, and pass by outside it.
    let rain = surface_hits(
        &world,
        &assets,
        None,
        &[
            (v(0.0, 30.0, 0.0), v(0.0, -10.0, 0.0)),
            (v(2.5, 30.0, 0.0), v(2.5, -10.0, 0.0)),
            (v(6.0, 30.0, 0.0), v(6.0, -10.0, 0.0)),
        ],
    );
    for crown in &rain[..2] {
        let crown = crown.unwrap();
        assert!(
            (crown.position.y - (ground_y + 10.0)).abs() < 0.05
                && crown.plant.is_some()
                && !crown.can_collide,
            "a crown, which particles pass: {crown:?}"
        );
    }
    let open = rain[2].unwrap();
    assert!(
        (open.position.y - ground_y).abs() < 1e-3 && open.plant.is_none(),
        "{open:?}"
    );
    // From under the crown, a query asking for crowns meets it, and a
    // plain one doesn't.
    let up = |params: &QueryParams| {
        raycast(
            &world,
            &assets,
            v(2.5, ground_y + 1.0, 0.0),
            v(0.0, 40.0, 0.0),
            params,
        )
    };
    let crowns = QueryParams {
        crowns: true,
        ..QueryParams::default()
    };
    assert!(up(&crowns).is_some_and(|hit| hit.plant.is_some()));
    assert!(up(&QueryParams::default()).is_none());
}

/// Crowns are looked up by where they stand ([`Crowns`]): over a moved
/// terrain with trees scattered far apart, a ray down on each finds its
/// crown, and one between them the ground.
#[test]
fn each_crown_is_found_where_it_stands_however_many_there_are() {
    let spots: Vec<(f32, f32)> = (0..9)
        .flat_map(|x| (0..9).map(move |z| (x as f32, z as f32)))
        .filter(|&(x, z)| (x + z) % 2.0 == 0.0)
        .collect();
    let at = v(100.0, 0.0, -50.0);
    let (world, assets) = terrain_with_trees(false, at, 256.0, &spots);
    // 9 samples over 256 units: 32 units apart, from -128 to 128.
    let place = |(x, z): (f32, f32)| (at.x - 128.0 + 32.0 * x, at.z - 128.0 + 32.0 * z);
    let paths: Vec<_> = spots
        .iter()
        .map(|&spot| {
            let (x, z) = place(spot);
            (v(x + 2.0, 30.0, z), v(x + 2.0, -10.0, z))
        })
        .collect();
    // One at a time, so each looks only near itself.
    for path in &paths {
        let hit =
            surface_hits(&world, &assets, None, std::slice::from_ref(path))[0].expect("a crown");
        assert!(
            hit.plant.is_some() && (hit.position.y - 10.0).abs() < 0.05,
            "{hit:?}"
        );
    }
    let (x, z) = place((1.0, 0.0));
    let between = surface_hits(&world, &assets, None, &[(v(x, 30.0, z), v(x, -10.0, z))]);
    assert!(
        between[0].is_some_and(|hit| hit.plant.is_none()),
        "{between:?}"
    );
}

#[test]
fn a_batch_of_tall_rays_finds_what_each_alone_finds_and_reaches_only_round_them() {
    // The weather's rays run from far above to far below a patch of ground:
    // the room the batch searches is a capsule round their box, along its
    // longest side, not a ball as wide as the box is tall. Each ray finds
    // what it finds alone.
    // Parts round the patch, near and far, high and low, some wider than
    // the gaps between the rays, and some leaning over the patch's edge.
    let mut world = World::new();
    for i in 0..60 {
        let (a, b) = ((i * 37 % 61) as f32, (i * 53 % 67) as f32);
        let position = v(a - 30.0, (i % 7) as f32 * 9.0 - 20.0, b - 33.0);
        let size = v(
            1.0 + (i % 5) as f32 * 3.0,
            0.5 + (i % 3) as f32,
            1.0 + (i % 4) as f32 * 2.5,
        );
        part(&mut world, position, size, true);
    }
    let assets = Assets::default();
    let mut paths = Vec::new();
    for z in 0..12 {
        for x in 0..12 {
            let (x, z) = (x as f32 * 4.0 - 22.0, z as f32 * 4.0 - 22.0);
            paths.push((v(x, 256.0, z), v(x, -192.0, z)));
        }
    }
    // And two slanted ones, so the box isn't only tall.
    paths.push((v(-30.0, 40.0, -30.0), v(30.0, -10.0, 25.0)));
    paths.push((v(25.0, 60.0, -28.0), v(-20.0, -30.0, 30.0)));
    let batch = surface_hits(&world, &assets, None, &paths);
    let found = batch.iter().filter(|hit| hit.is_some()).count();
    assert!(found > 40, "{found} of {} rays hit something", paths.len());
    for (path, hit) in paths.iter().zip(&batch) {
        let alone = surface_hits(&world, &assets, None, std::slice::from_ref(path))[0];
        assert_eq!(
            hit.map(|h| (h.instance, h.position)),
            alone.map(|h| (h.instance, h.position)),
            "{path:?}"
        );
    }
}
