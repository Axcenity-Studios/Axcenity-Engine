//! Destruction D1: Fractures with a LoadStrength break under weight.

use std::path::PathBuf;

use axcenity_core::{ClassName, EnumItem, InstanceId, Material, Value, Vector3, World};

use super::*;

pub(crate) fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

pub(crate) fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

pub(crate) fn part(world: &mut World, name: &str, position: Vector3, size: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(position));
    set(world, id, "Size", Value::Vector3(size));
    id
}

pub(crate) fn anchored_part(
    world: &mut World,
    name: &str,
    position: Vector3,
    size: Vector3,
) -> InstanceId {
    let id = part(world, name, position, size);
    set(world, id, "Anchored", Value::Bool(true));
    id
}

pub(crate) fn project(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-physics-load-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

pub(crate) fn mode(item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "FractureDamageMode".to_owned(),
        item: item.to_owned(),
    })
}

/// A Fracture in `part` with `pieces` pieces generated, in `damage` mode,
/// with this LoadStrength.
pub(crate) fn fracture(
    world: &mut World,
    assets: &Assets,
    folder: &std::path::Path,
    part: InstanceId,
    pieces: f64,
    damage: &str,
    strength: f64,
) -> InstanceId {
    let fracture = world.create(ClassName::Fracture).unwrap();
    world.set_parent(fracture, Some(part)).unwrap();
    set(world, fracture, "Pieces", Value::Number(pieces));
    set(world, fracture, "Seed", Value::Number(3.0));
    set(world, fracture, "DamageMode", mode(damage));
    set(world, fracture, "LoadStrength", Value::Number(strength));
    set(world, fracture, "DebrisLifetime", Value::Number(0.0));
    let path = axcenity_mesh_edit::generate(world, assets, folder, fracture).unwrap();
    set(world, fracture, "PiecesId", Value::String(path));
    fracture
}

/// An anchored 20 × 0.8 × 4 Wood plank across two anchored pillars, its
/// ends resting on them, at y = 5, with a Progressive Fracture of 16
/// pieces.
fn bridge(name: &str, strength: f64) -> (World, Physics, InstanceId, InstanceId) {
    let folder = project(name);
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    anchored_part(&mut world, "Left", v(-9.0, 2.3, 0.0), v(2.0, 4.6, 4.0));
    anchored_part(&mut world, "Right", v(9.0, 2.3, 0.0), v(2.0, 4.6, 4.0));
    let plank = anchored_part(&mut world, "Plank", v(0.0, 5.0, 0.0), v(20.0, 0.8, 4.0));
    set(
        &mut world,
        plank,
        "Material",
        Value::Material(Material::Wood),
    );
    let assets = Assets::new(&folder);
    let fracture = fracture(
        &mut world,
        &assets,
        &folder,
        plank,
        16.0,
        "Progressive",
        strength,
    );
    (world, Physics::with_assets(assets), plank, fracture)
}

pub(crate) fn run(physics: &mut Physics, world: &mut World, seconds: f64) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        physics.step(world, 1.0 / 60.0);
    }
}

pub(crate) fn crate_on(
    world: &mut World,
    at: Vector3,
    size: f32,
    material: Material,
) -> InstanceId {
    let id = part(world, "Crate", at, v(size, size, size));
    set(world, id, "Material", Value::Material(material));
    id
}

fn weight(physics: &Physics, part: InstanceId) -> f32 {
    let body = physics.parts[&part].body;
    physics.rapier.bodies[body].mass() * physics.rapier.gravity.length()
}

#[test]
fn what_rests_on_a_part_presses_on_it_with_its_weight() {
    let (mut world, mut physics, _, fracture) = bridge("press", 1e9);
    let block = crate_on(&mut world, v(2.0, 6.4, 0.0), 2.0, Material::Plastic);
    run(&mut physics, &mut world, 2.0);
    let carrier = &physics.carriers[&fracture];
    let pressing: f32 = carrier.pressing().iter().sum();
    let expected = weight(&physics, block);
    assert!(
        (pressing - expected).abs() < 0.1 * expected,
        "pressing {pressing}, weight {expected}"
    );
    // It presses on the pieces under it, not the far ends.
    let middle = carrier.nearest(Vec3::new(2.0, 0.0, 0.0));
    assert!(carrier.pressing()[middle] > 0.0);
    assert!(carrier.pressing()[carrier.nearest(Vec3::new(-9.5, 0.0, 0.0))] == 0.0);
    assert!(physics.take_shattered().is_empty());
}

/// The pieces of a Progressive Fracture still anchored, once broken.
pub(crate) fn standing(physics: &Physics, fracture: InstanceId) -> usize {
    physics.progressive[&fracture]
        .standing()
        .iter()
        .filter(|&&standing| standing)
        .count()
}

pub(crate) fn y(world: &World, id: InstanceId) -> f32 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
        .y
}

#[test]
fn a_plank_holds_a_light_crate_and_snaps_under_a_heavy_one() {
    let (mut world, mut physics, plank, _) = bridge("light", 30_000.0);
    let light = crate_on(&mut world, v(0.0, 6.4, 0.0), 2.0, Material::Plastic);
    run(&mut physics, &mut world, 2.0);
    assert!(physics.take_shattered().is_empty());
    assert_eq!(world.get(plank).unwrap().parent(), Some(world.workspace()));
    assert!(y(&world, light) > 6.0);

    let (mut world, mut physics, plank, fracture) = bridge("heavy", 30_000.0);
    let heavy = crate_on(&mut world, v(0.0, 6.9, 0.0), 3.0, Material::Metal);
    run(&mut physics, &mut world, 0.5);
    assert_eq!(physics.take_shattered(), vec![fracture]);
    assert_eq!(world.get(plank).unwrap().parent(), None);
    run(&mut physics, &mut world, 1.5);
    // It broke where the crate was and fell through; the ends on the
    // pillars still stand.
    assert!(
        y(&world, heavy) < 3.0,
        "the crate is at {}",
        y(&world, heavy)
    );
    let left = standing(&physics, fracture);
    assert!((2..16).contains(&left), "{left} pieces stand");
}

#[test]
fn a_part_too_weak_for_its_own_weight_falls_when_the_game_starts() {
    let (mut world, mut physics, _, fracture) = bridge("own", 2_000.0);
    run(&mut physics, &mut world, 0.1);
    assert_eq!(physics.take_shattered(), vec![fracture]);
    assert!(standing(&physics, fracture) < 16);
}

#[test]
fn weight_never_breaks_a_fracture_without_a_load_strength() {
    let (mut world, mut physics, plank, _) = bridge("none", 0.0);
    crate_on(&mut world, v(0.0, 6.9, 0.0), 3.0, Material::Metal);
    run(&mut physics, &mut world, 1.0);
    assert!(physics.carriers.is_empty());
    assert!(physics.take_shattered().is_empty());
    assert_eq!(world.get(plank).unwrap().parent(), Some(world.workspace()));
}

#[test]
fn characters_standing_on_a_part_press_on_it() {
    let (mut world, mut physics, plank, fracture) = bridge("rider", 1e9);
    // A stand-in for a character: physics only needs its part.
    let rider = anchored_part(&mut world, "Rider", v(-3.0, 8.0, 0.0), v(2.0, 4.0, 1.0));
    for _ in 0..60 {
        physics.add_riders(vec![(vec![rider], plank)]);
        physics.step(&mut world, 1.0 / 60.0);
    }
    let carrier = &physics.carriers[&fracture];
    let pressing: f32 = carrier.pressing().iter().sum();
    let collider = &physics.rapier.colliders[physics.parts[&rider].collider];
    let expected = collider.mass() * physics.rapier.gravity.length();
    assert!(
        (pressing - expected).abs() < 0.05 * expected,
        "pressing {pressing}, weight {expected}"
    );
    assert!(carrier.pressing()[carrier.nearest(Vec3::new(-3.0, 0.0, 0.0))] > 0.0);
}

#[test]
fn a_loose_shatter_pane_on_two_blocks_shatters_under_a_heavy_load() {
    let folder = project("loose");
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    anchored_part(&mut world, "Left", v(-4.0, 1.0, 0.0), v(1.0, 2.0, 4.0));
    anchored_part(&mut world, "Right", v(4.0, 1.0, 0.0), v(1.0, 2.0, 4.0));
    let pane = part(&mut world, "Pane", v(0.0, 2.2, 0.0), v(10.0, 0.4, 4.0));
    set(
        &mut world,
        pane,
        "Material",
        Value::Material(Material::Glass),
    );
    let assets = Assets::new(&folder);
    let fracture = fracture(
        &mut world, &assets, &folder, pane, 12.0, "Shatter", 30_000.0,
    );
    // Across the blocks it holds itself.
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 1.0);
    assert!(physics.take_shattered().is_empty());
    let carrier = &physics.carriers[&fracture];
    assert!(carrier.holding().iter().filter(|&&up| up > 0.0).count() >= 2);
    crate_on(&mut world, v(0.0, 3.9, 0.0), 3.0, Material::Metal);
    run(&mut physics, &mut world, 1.0);
    assert_eq!(physics.take_shattered(), vec![fracture]);
    assert_eq!(world.get(pane).unwrap().parent(), None);
}

/// A 12 × 8 × 1 anchored brick wall on the floor with 48 Progressive
/// pieces, and a hole knocked out of its bottom middle.
fn holed_wall(name: &str, strength: f64) -> (World, Physics, InstanceId) {
    let folder = project(name);
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    let wall = anchored_part(&mut world, "Wall", v(0.0, 4.0, 0.0), v(12.0, 8.0, 1.0));
    set(
        &mut world,
        wall,
        "Material",
        Value::Material(Material::Brick),
    );
    let assets = Assets::new(&folder);
    let fracture = fracture(
        &mut world,
        &assets,
        &folder,
        wall,
        48.0,
        "Progressive",
        strength,
    );
    set(&mut world, fracture, "Strength", Value::Number(200.0));
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    for x in [-2.0, 0.0, 2.0] {
        for y in [1.0, 3.0] {
            physics.damage(&mut world, fracture, v(x, y, 0.5), 2000.0);
        }
    }
    run(&mut physics, &mut world, 1.0);
    (world, physics, fracture)
}

#[test]
fn what_is_left_over_a_hole_falls_when_it_is_too_weak_to_hang_there() {
    let (_, physics, fracture) = holed_wall("strong", 1e9);
    let strong = standing(&physics, fracture);
    let (_, physics, fracture) = holed_wall("weak", 4_000.0);
    let weak = standing(&physics, fracture);
    assert!(strong > 0 && weak < strong, "strong {strong}, weak {weak}");
}

#[test]
fn weak_spots_and_variation_make_links_weaker_where_they_are() {
    let (mut world, physics, plank, fracture) = bridge("spots", 1e9);
    let file = world
        .get(fracture)
        .unwrap()
        .property("PiecesId")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    let mut files = fracture::PieceFiles::default();
    let graph = files
        .get(&physics.assets, &file)
        .unwrap()
        .graph
        .clone()
        .unwrap();
    let layout = fracture::Layout::of(&world, &physics.assets, &mut files, fracture).unwrap();
    let plain = load::link_factors(&world, fracture, &graph, &layout.local, 3.0);
    assert!(plain.iter().all(|&factor| factor == 1.0));

    let spot = world.create(ClassName::Attachment).unwrap();
    world.set_parent(spot, Some(fracture)).unwrap();
    set(
        &mut world,
        spot,
        "Position",
        Value::Vector3(v(-5.0, 0.0, 0.0)),
    );
    let spotted = load::link_factors(&world, fracture, &graph, &layout.local, 3.0);
    for (index, factor) in spotted.iter().enumerate() {
        let (a, b) = (graph.links[index].a as usize, graph.links[index].b as usize);
        let middle = (layout.local[a] + layout.local[b]) / 2.0;
        let near = middle.distance(Vec3::new(-5.0, 0.0, 0.0));
        if near >= 3.0 {
            assert_eq!(*factor, 1.0);
        } else {
            assert!(*factor < 1.0 && *factor >= load::WEAKEST);
        }
    }
    assert!(spotted.iter().any(|&factor| factor < 0.5));

    world.destroy(spot).unwrap();
    set(&mut world, fracture, "Variation", Value::Number(0.5));
    let varied = load::link_factors(&world, fracture, &graph, &layout.local, 3.0);
    assert!(varied.iter().all(|&factor| (0.5..=1.5).contains(&factor)));
    assert!(varied.iter().any(|&factor| factor != 1.0));
    // The same Seed varies them the same way; another doesn't.
    assert_eq!(
        varied,
        load::link_factors(&world, fracture, &graph, &layout.local, 3.0)
    );
    set(&mut world, fracture, "Seed", Value::Number(4.0));
    assert_ne!(
        varied,
        load::link_factors(&world, fracture, &graph, &layout.local, 3.0)
    );
    let _ = plank;
}

#[test]
fn a_plank_breaks_at_its_weak_spot() {
    // With a weak spot toward the left pillar, a heavy crate in the middle
    // cracks the plank there first, not on the right.
    let (mut world, mut physics, _, fracture) = bridge("spot-break", 30_000.0);
    let spot = world.create(ClassName::Attachment).unwrap();
    world.set_parent(spot, Some(fracture)).unwrap();
    set(
        &mut world,
        spot,
        "Position",
        Value::Vector3(v(-6.0, 0.0, 0.0)),
    );
    crate_on(&mut world, v(0.0, 6.4, 0.0), 2.0, Material::Metal);
    for _ in 0..60 {
        physics.step(&mut world, 1.0 / 60.0);
        if physics.progressive.contains_key(&fracture) {
            break;
        }
    }
    let state = &physics.progressive[&fracture];
    let carrier = &physics.carriers[&fracture];
    let broken: Vec<f32> = state
        .alive()
        .iter()
        .enumerate()
        .filter(|(_, alive)| !**alive)
        .map(|(index, _)| carrier.link_local_middle(index).x)
        .collect();
    assert!(!broken.is_empty());
    let left = broken.iter().filter(|&&x| x < 0.0).count();
    assert!(left * 2 > broken.len(), "it cracked at {broken:?}");
}

#[test]
fn a_cars_wheels_press_on_what_it_stands_on() {
    let folder = project("car");
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    anchored_part(&mut world, "Near", v(0.0, 2.3, -11.0), v(12.0, 4.6, 2.0));
    anchored_part(&mut world, "Far", v(0.0, 2.3, 11.0), v(12.0, 4.6, 2.0));
    let deck = anchored_part(&mut world, "Deck", v(0.0, 5.0, 0.0), v(12.0, 0.8, 24.0));
    let assets = Assets::new(&folder);
    let fracture = fracture(&mut world, &assets, &folder, deck, 48.0, "Progressive", 1e9);
    let car = crate::vehicle_tests::car(&mut world, v(0.0, 8.5, 0.0));
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 3.0);
    let carrier = &physics.carriers[&fracture];
    let pressing: f32 = carrier.pressing().iter().sum();
    let expected = weight(&physics, car.chassis);
    assert!(
        (pressing - expected).abs() < 0.1 * expected,
        "pressing {pressing}, weight {expected}"
    );
    assert!(physics.rapier.bodies[physics.parts[&car.chassis].body].is_sleeping());

    // Too weak for it, the deck gives way and the parked car falls.
    set(&mut world, fracture, "LoadStrength", Value::Number(5_000.0));
    run(&mut physics, &mut world, 2.0);
    assert_eq!(physics.take_shattered(), vec![fracture]);
    assert!(
        y(&world, car.chassis) < 4.0,
        "the car is at {}",
        y(&world, car.chassis)
    );
}
