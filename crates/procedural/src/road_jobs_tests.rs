//! Roads made on threads of their own (`road_jobs`, Paul 2026-12-29: a
//! click froze the editor for seconds): the same pieces as made in the
//! frame, the old ones kept till then, and never a road gone.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::Generators;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A world with a ground plate and a road through `points` with separate
/// wooden poles on one side (which the road stands, moves and strings).
fn world_with_road(points: &[(f32, f32)]) -> (World, InstanceId, Vec<InstanceId>) {
    let mut world = World::new();
    let workspace = world.workspace();
    let plate = world.create(ClassName::Part).unwrap();
    set(&mut world, plate, "Anchored", Value::Bool(true));
    set(
        &mut world,
        plate,
        "Position",
        Value::Vector3(Vector3::new(0.0, -0.5, 0.0)),
    );
    set(
        &mut world,
        plate,
        "Size",
        Value::Vector3(Vector3::new(1000.0, 1.0, 1000.0)),
    );
    world.set_parent(plate, Some(workspace)).unwrap();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    let mut made = Vec::new();
    for &(x, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            &mut world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, z)),
        );
        world.set_parent(point, Some(spline)).unwrap();
        made.push(point);
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in crate::paths::PathPreset::Street.properties() {
        let _ = world.set_property(path, name, value);
    }
    set(
        &mut world,
        path,
        "UtilityPoles",
        item("TerrainPathUtilityPoles", "Wood"),
    );
    set(&mut world, path, "UtilityPolesSeparate", Value::Bool(true));
    (world, path, made)
}

fn assets() -> Assets {
    Assets::new(std::env::temp_dir())
}

/// Updates till nothing more changes (a road's new poles are made the
/// update after it stands them).
fn settle(world: &mut World, generators: &mut Generators) {
    let assets = assets();
    generators.finish_roads(world, &assets);
    generators.update(world, &assets);
}

/// What `road` made, and what each pole it stood is like and strings its
/// lines to, as text (ids aside), in order.
fn looks(world: &World, road: InstanceId) -> Vec<String> {
    let children = world.get(road).unwrap().children().to_vec();
    let index = |id: Option<InstanceId>| id.and_then(|id| children.iter().position(|&c| c == id));
    children
        .iter()
        .map(|&child| {
            let instance = world.get(child).unwrap();
            let mut text = format!("{:?} {}", instance.class(), instance.name());
            for name in ["Position", "Size", "Piece", "RoadSpot"] {
                text += &format!(" {:?}", instance.property(name));
            }
            if let Some(Value::Instance(to)) = instance.property("LinesTo") {
                text += &format!(" lines to child {:?}", index(*to));
            }
            text
        })
        .collect()
}

fn move_point(world: &mut World, point: InstanceId, x: f32, z: f32) {
    set(
        world,
        point,
        "Position",
        Value::Vector3(Vector3::new(x, 0.0, z)),
    );
}

#[test]
fn a_road_made_on_its_own_thread_comes_out_as_one_made_in_the_frame() {
    let (mut world, road, _) = world_with_road(&[(-300.0, 0.0), (0.0, 40.0), (300.0, 0.0)]);
    let mut in_frame = world.clone();
    let mut generators = Generators::default();
    generators.lay_in_background(true);
    generators.update(&mut world, &assets());
    assert_eq!(generators.roads_being_made(), vec![road]);
    assert!(
        world.get(road).unwrap().children().is_empty(),
        "the update didn't wait for it"
    );
    settle(&mut world, &mut generators);
    assert!(generators.roads_being_made().is_empty());
    let mut made_here = Generators::default();
    settle(&mut in_frame, &mut made_here);
    let (laid, expected) = (looks(&world, road), looks(&in_frame, road));
    assert!(
        laid.iter()
            .filter(|t| t.starts_with("StreetFixture"))
            .count()
            >= 3,
        "it stood its poles: {laid:#?}"
    );
    assert_eq!(laid, expected);
}

#[test]
fn a_road_keeps_its_pieces_till_its_new_ones_are_made_and_the_last_edit_wins() {
    let (mut world, road, points) = world_with_road(&[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    settle(&mut world, &mut generators);
    let was = world.get(road).unwrap().children().to_vec();
    generators.lay_in_background(true);
    move_point(&mut world, points[1], 300.0, 60.0);
    generators.update(&mut world, &assets());
    assert_eq!(generators.roads_being_made(), vec![road]);
    assert_eq!(
        world.get(road).unwrap().children(),
        &was[..],
        "its old pieces stay while it's made"
    );
    // Moved again before it's made: made as it's moved last.
    move_point(&mut world, points[1], 300.0, -80.0);
    generators.update(&mut world, &assets());
    assert_eq!(world.get(road).unwrap().children(), &was[..]);
    settle(&mut world, &mut generators);
    let mut in_frame = world.clone();
    let mut made_here = Generators::default();
    settle(&mut in_frame, &mut made_here);
    // (`in_frame` copied its pieces too: made again from nothing there.)
    assert_ne!(looks(&world, road), Vec::<String>::new());
    assert_eq!(looks(&world, road), looks(&in_frame, road));
}

#[test]
fn a_road_put_back_as_it_was_while_being_made_keeps_its_pieces() {
    let (mut world, road, points) = world_with_road(&[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    settle(&mut world, &mut generators);
    let was = world.get(road).unwrap().children().to_vec();
    generators.lay_in_background(true);
    move_point(&mut world, points[1], 300.0, 60.0);
    generators.update(&mut world, &assets());
    assert_eq!(generators.roads_being_made(), vec![road]);
    // Undone.
    move_point(&mut world, points[1], 300.0, 0.0);
    generators.update(&mut world, &assets());
    assert!(
        generators.roads_being_made().is_empty(),
        "its job is dropped"
    );
    settle(&mut world, &mut generators);
    assert_eq!(world.get(road).unwrap().children(), &was[..]);
}

#[test]
fn a_road_that_cant_be_made_keeps_its_pieces_and_says_why() {
    let (mut world, road, points) = world_with_road(&[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    settle(&mut world, &mut generators);
    let was = world.get(road).unwrap().children().to_vec();
    generators.lay_in_background(true);
    world.set_name(road, crate::road_jobs::FAILS).unwrap();
    move_point(&mut world, points[1], 300.0, 60.0);
    generators.update(&mut world, &assets());
    let problems = generators.finish_roads(&mut world, &assets());
    assert_eq!(
        world.get(road).unwrap().children(),
        &was[..],
        "nothing went"
    );
    assert!(
        problems
            .iter()
            .any(|p| p.contains("keeps the pieces it had") && p.contains("made to fail")),
        "{problems:?}"
    );
    // Said once, and not tried again till it changes.
    assert!(generators.update(&mut world, &assets()).is_empty());
    assert!(generators.roads_being_made().is_empty());
    world.set_name(road, "Street").unwrap();
    move_point(&mut world, points[1], 300.0, 40.0);
    assert!(generators.finish_roads(&mut world, &assets()).is_empty());
    assert_ne!(
        world.get(road).unwrap().children(),
        &was[..],
        "made once it can be"
    );
}

#[test]
fn a_road_gone_while_being_made_leaves_nothing_behind() {
    let (mut world, road, points) = world_with_road(&[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    settle(&mut world, &mut generators);
    generators.lay_in_background(true);
    move_point(&mut world, points[1], 300.0, 60.0);
    generators.update(&mut world, &assets());
    let spline = world.get(road).unwrap().parent().unwrap();
    world.destroy(spline).unwrap();
    assert!(generators.finish_roads(&mut world, &assets()).is_empty());
    assert!(generators.roads_being_made().is_empty());
}
