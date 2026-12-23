//! Phase 42: parts with a Fracture shattering into their pieces.

use std::path::PathBuf;

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vec3 {
    to_vec3(
        world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_vector3)
            .unwrap(),
    )
}

fn part(world: &mut World, name: &str, position: Vector3, size: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(position));
    set(world, id, "Size", Value::Vector3(size));
    id
}

/// An empty project folder for this test.
fn project(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-physics-fracture-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A world with an anchored floor and a 4×0.4×6 slab named `Slab` (with
/// `pieces` pieces generated in its Fracture), and the project's assets.
fn slab(name: &str, pieces: f64, at: Vector3) -> (World, Assets, InstanceId, InstanceId) {
    let folder = project(name);
    let mut world = World::new();
    let floor = part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(40.0, 1.0, 40.0));
    set(&mut world, floor, "Anchored", Value::Bool(true));
    let slab = part(&mut world, "Slab", at, v(4.0, 0.4, 6.0));
    let fracture = world.create(ClassName::Fracture).unwrap();
    world.set_parent(fracture, Some(slab)).unwrap();
    set(&mut world, fracture, "Pieces", Value::Number(pieces));
    set(&mut world, fracture, "Seed", Value::Number(3.0));
    let assets = Assets::new(&folder);
    let path = axcenity_mesh_edit::generate(&world, &assets, &folder, fracture).unwrap();
    set(&mut world, fracture, "PiecesId", Value::String(path));
    (world, assets, slab, fracture)
}

fn run(physics: &mut Physics, world: &mut World, seconds: f64) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        physics.step(world, 1.0 / 60.0);
    }
}

#[test]
fn pieces_shattered_at_rest_fill_the_part_without_gaps_or_overlaps() {
    let (mut world, assets, slab, fracture) = slab("rest", 30.0, v(0.0, 0.2, 0.0));
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.5);
    let resting = vector(&world, slab, "Position");
    assert!(physics.shatter(&mut world, fracture, None, 0.0));
    assert_eq!(physics.take_shattered(), vec![fracture]);
    assert_eq!(world.get(slab).unwrap().parent(), None);
    let (_, pieces) = physics.debris().remove(0);
    assert_eq!(pieces.len(), 30);
    let started: Vec<Vec3> = pieces
        .iter()
        .map(|&id| vector(&world, id, "Position"))
        .collect();
    // Their boxes put together are the slab's box.
    let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (&id, &at) in pieces.iter().zip(&started) {
        let half = vector(&world, id, "Size") / 2.0;
        (low, high) = (low.min(at - half), high.max(at + half));
    }
    assert!((low - (resting - Vec3::new(2.0, 0.2, 3.0))).length() < 1e-3);
    assert!((high - (resting + Vec3::new(2.0, 0.2, 3.0))).length() < 1e-3);
    // Overlapping pieces would push each other apart; touching ones lie still.
    run(&mut physics, &mut world, 1.0);
    for (&id, &at) in pieces.iter().zip(&started) {
        let moved = (vector(&world, id, "Position") - at).length();
        assert!(
            moved < 0.05,
            "{} moved {moved}",
            world.get(id).unwrap().name()
        );
    }
}

#[test]
fn a_slow_bump_leaves_the_part_and_a_fast_hit_shatters_it_where_it_hit() {
    let hit = |speed: f32| {
        let (mut world, assets, slab, fracture) = slab("hit", 8.0, v(0.0, 5.0, 0.0));
        set(&mut world, slab, "Anchored", Value::Bool(true));
        set(&mut world, fracture, "Threshold", Value::Number(40.0));
        let ball = part(&mut world, "Ball", v(1.0, 6.5, 1.0), v(1.0, 1.0, 1.0));
        set(
            &mut world,
            ball,
            "AssemblyLinearVelocity",
            Value::Vector3(v(0.0, -speed, 0.0)),
        );
        let mut physics = Physics::with_assets(assets);
        run(&mut physics, &mut world, 0.5);
        (world, physics, ball, fracture)
    };
    let (world, mut physics, ball, _) = hit(10.0);
    assert!(physics.take_shattered().is_empty());
    assert!(world.find_first_child(world.workspace(), "Slab").is_some());
    // It landed on the slab.
    assert!((vector(&world, ball, "Position").y - 5.7).abs() < 0.1);

    let (world, mut physics, ball, fracture) = hit(80.0);
    assert_eq!(physics.take_shattered(), vec![fracture]);
    assert!(world.find_first_child(world.workspace(), "Slab").is_none());
    // The ball went on through, below where the slab was.
    assert!(vector(&world, ball, "Position").y < 4.0);
}

#[test]
fn shattered_pieces_fly_away_from_the_point() {
    let (mut world, assets, slab, fracture) = slab("fly", 12.0, v(0.0, 10.0, 0.0));
    set(&mut world, slab, "Anchored", Value::Bool(true));
    let mut physics = Physics::with_assets(assets);
    physics.step(&mut world, 1.0 / 60.0);
    let point = v(-2.0, 10.0, -3.0);
    assert!(physics.shatter(&mut world, fracture, Some(point), 200.0));
    let (_, pieces) = physics.debris().remove(0);
    for id in pieces {
        let away = vector(&world, id, "Position") - to_vec3(point);
        let velocity = vector(&world, id, "AssemblyLinearVelocity");
        assert!(velocity.dot(away) > 0.0);
        // The slab weighs 4 × 0.4 × 6 = 9.6: up to 200 ÷ 9.6 units a second.
        assert!(velocity.length() <= 200.0 / 9.6 + 1e-3);
        assert!(velocity.length() >= 100.0 / 9.6 - 1e-3);
    }
}

#[test]
fn a_fracture_without_pieces_does_not_shatter() {
    let mut world = World::new();
    let pane = part(&mut world, "Pane", v(0.0, 5.0, 0.0), v(4.0, 4.0, 0.2));
    let fracture = world.create(ClassName::Fracture).unwrap();
    world.set_parent(fracture, Some(pane)).unwrap();
    let mut physics = Physics::new();
    assert!(!physics.shatter(&mut world, fracture, None, 10.0));
    assert!(physics.take_shattered().is_empty());
    assert_eq!(world.get(pane).unwrap().parent(), Some(world.workspace()));
}

#[test]
fn pieces_keep_what_their_part_was_made_of_for_the_dust_they_throw_up() {
    let (mut world, assets, slab, fracture) = slab("made-of", 6.0, v(0.0, 0.2, 0.0));
    set(
        &mut world,
        slab,
        "Material",
        Value::Material(axcenity_core::Material::Brick),
    );
    let color = axcenity_core::Color3 {
        r: 0.5,
        g: 0.25,
        b: 0.2,
    };
    set(&mut world, slab, "Color", Value::Color3(color));
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    assert!(physics.shatter(&mut world, fracture, None, 0.0));
    let (_, pieces) = physics.debris().remove(0);
    assert!(!pieces.is_empty());
    for id in pieces {
        let piece = world.get(id).unwrap();
        assert_eq!(
            piece.attribute(BROKE_FROM_MATERIAL),
            Some(&Value::String("Brick".into()))
        );
        assert_eq!(
            piece.attribute(BROKE_FROM_COLOR),
            Some(&Value::Color3(color))
        );
    }
}

/// Weathering stage 3: a floor plan's pieces are made by its openings and
/// railings (generators), never saved or sent, with pieces cut in memory.
/// A door leaf's pieces break together; theirs go beside the generator,
/// which notes they broke so it doesn't make them again.
#[test]
fn a_generated_door_leaf_breaks_off_whole_and_its_maker_remembers() {
    use axcenity_core::breakable::{BREAKS_WITH, BROKEN_PIECES, PIECE_KEY, broken_pieces};
    let mut world = World::new();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let door = world.create(ClassName::PlanOpening).unwrap();
    world.set_parent(door, Some(plan)).unwrap();
    let assets = Assets::new(project("generated-leaf"));
    let mut fractures = Vec::new();
    for (index, (name, y)) in [("Leaf", 3.0), ("Leaf", 6.0), ("Handle", 4.0)]
        .into_iter()
        .enumerate()
    {
        let id = world.create(ClassName::Part).unwrap();
        world.set_name(id, name).unwrap();
        world.set_parent(id, Some(door)).unwrap();
        set(&mut world, id, "Position", Value::Vector3(v(0.0, y, 0.0)));
        set(&mut world, id, "Size", Value::Vector3(v(4.0, 1.0, 0.2)));
        set(&mut world, id, "Anchored", Value::Bool(true));
        let key = format!("{name}#{index}");
        world
            .set_attribute(id, PIECE_KEY, Some(Value::String(key)))
            .unwrap();
        let fracture = world.create(ClassName::Fracture).unwrap();
        set(&mut world, fracture, "Pieces", Value::Number(1.0));
        world
            .set_attribute(
                fracture,
                BREAKS_WITH,
                Some(Value::String("Leaf".to_owned())),
            )
            .unwrap();
        world.set_parent(fracture, Some(id)).unwrap();
        let settings = axcenity_mesh_edit::Settings::of(world.get(fracture).unwrap());
        let bytes = axcenity_mesh_edit::pieces_of_part(world.get(id).unwrap(), &settings).unwrap();
        let file = format!(":runtime/breakable-test{index}.glb");
        assets.insert_model_file(&file, bytes).unwrap();
        set(&mut world, fracture, "PiecesId", Value::String(file));
        fractures.push((id, fracture));
    }
    let mut physics = Physics::with_assets(assets);
    physics.step(&mut world, 1.0 / 60.0);
    assert!(physics.shatter(&mut world, fractures[1].1, None, 50.0));
    // All three came off, as one piece each, loose.
    for &(part, _) in &fractures {
        assert_eq!(world.get(part).unwrap().parent(), None);
    }
    let kept = world.get(plan).unwrap().children().to_vec();
    let pieces: Vec<InstanceId> = kept
        .iter()
        .filter(|&&id| world.get(id).unwrap().class() == ClassName::Model)
        .flat_map(|&id| world.get(id).unwrap().children().to_vec())
        .collect();
    assert_eq!(pieces.len(), 3, "beside the opening, not in it");
    for &piece in &pieces {
        assert_eq!(
            world.get(piece).unwrap().property("Anchored"),
            Some(&Value::Bool(false))
        );
    }
    let mut broken = broken_pieces(world.get(door).unwrap());
    broken.sort();
    assert_eq!(broken, ["Handle#2", "Leaf#0", "Leaf#1"]);
    assert!(world.get(door).unwrap().attribute(BROKEN_PIECES).is_some());
}

#[test]
fn a_baked_door_leaf_breaks_off_whole_and_leaves_the_other_door() {
    use axcenity_core::breakable::BREAKS_WITH;
    let mut world = World::new();
    let house = world.create(ClassName::Model).unwrap();
    world.set_parent(house, Some(world.workspace())).unwrap();
    let assets = Assets::new(project("baked-leaf"));
    let mut fractures = Vec::new();
    for (index, (group, y)) in [
        ("Door 1/Leaf0", 3.0),
        ("Door 1/Leaf0", 6.0),
        ("Door 2/Leaf0", 9.0),
    ]
    .into_iter()
    .enumerate()
    {
        let id = world.create(ClassName::Part).unwrap();
        world.set_parent(id, Some(house)).unwrap();
        set(&mut world, id, "Position", Value::Vector3(v(0.0, y, 0.0)));
        set(&mut world, id, "Size", Value::Vector3(v(4.0, 1.0, 0.2)));
        set(&mut world, id, "Anchored", Value::Bool(true));
        let fracture = world.create(ClassName::Fracture).unwrap();
        set(&mut world, fracture, "Pieces", Value::Number(1.0));
        world
            .set_attribute(fracture, BREAKS_WITH, Some(Value::String(group.to_owned())))
            .unwrap();
        world.set_parent(fracture, Some(id)).unwrap();
        let settings = axcenity_mesh_edit::Settings::of(world.get(fracture).unwrap());
        let bytes = axcenity_mesh_edit::pieces_of_part(world.get(id).unwrap(), &settings).unwrap();
        let file = format!(":runtime/breakable-baked{index}.glb");
        assets.insert_model_file(&file, bytes).unwrap();
        set(&mut world, fracture, "PiecesId", Value::String(file));
        fractures.push((id, fracture));
    }
    let mut physics = Physics::with_assets(assets);
    physics.step(&mut world, 1.0 / 60.0);
    assert!(physics.shatter(&mut world, fractures[0].1, None, 50.0));
    // The first door's two parts came off together; the other door stays.
    assert_ne!(world.get(fractures[0].0).unwrap().parent(), Some(house));
    assert_ne!(world.get(fractures[1].0).unwrap().parent(), Some(house));
    assert_eq!(world.get(fractures[2].0).unwrap().parent(), Some(house));
}
