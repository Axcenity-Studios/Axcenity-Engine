//! A road's separate utility poles (`road_poles`): StreetFixtures inside
//! it, on one side whichever way it was drawn, on ground, following it,
//! strung in runs that rejoin round a deleted pole.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::DVec3;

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

/// A ground plate `size` across, its top at Y 0, its middle at (`x`, `z`).
fn plate(world: &mut World, x: f32, z: f32, size: f32) -> InstanceId {
    let workspace = world.workspace();
    let part = world.create(ClassName::Part).unwrap();
    set(world, part, "Anchored", Value::Bool(true));
    set(
        world,
        part,
        "Position",
        Value::Vector3(Vector3::new(x, -0.5, z)),
    );
    set(
        world,
        part,
        "Size",
        Value::Vector3(Vector3::new(size, 1.0, size)),
    );
    world.set_parent(part, Some(workspace)).unwrap();
    part
}

/// A road through `points` (at Y 0) with separate wooden poles on one
/// side.
fn road(world: &mut World, points: &[(f32, f32)]) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, z)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    set(world, path, "Width", Value::Number(20.0));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(
        world,
        path,
        "UtilityPoles",
        item("TerrainPathUtilityPoles", "Wood"),
    );
    set(
        world,
        path,
        "UtilityPoleSides",
        item("TerrainPathSides", "Right"),
    );
    set(world, path, "UtilityPolesSeparate", Value::Bool(true));
    path
}

fn update(world: &mut World, generators: &mut Generators) {
    let assets = Assets::new(std::env::temp_dir());
    // Twice: once to stand them, once to see nothing more changes.
    generators.update(world, &assets);
    generators.update(world, &assets);
}

fn poles(world: &World, road: InstanceId) -> Vec<InstanceId> {
    world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::StreetFixture)
        .collect()
}

fn position(world: &World, id: InstanceId) -> DVec3 {
    let v = world
        .get(id)
        .and_then(|i| i.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    DVec3::new(v.x.into(), v.y.into(), v.z.into())
}

fn lines_to(world: &World, id: InstanceId) -> Option<InstanceId> {
    match world.get(id).and_then(|i| i.property("LinesTo")) {
        Some(Value::Instance(to)) => *to,
        _ => None,
    }
}

/// The road's poles in order along X.
fn along_x(world: &World, road: InstanceId) -> Vec<InstanceId> {
    let mut poles = poles(world, road);
    poles.sort_by(|a, b| position(world, *a).x.total_cmp(&position(world, *b).x));
    poles
}

#[test]
fn separate_poles_stand_in_the_road_strung_one_to_the_next_and_none_are_drawn() {
    let mut world = World::new();
    plate(&mut world, 0.0, 0.0, 1000.0);
    let road = road(&mut world, &[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let poles = along_x(&world, road);
    // 600 units long, 115 apart from half a spacing in.
    assert_eq!(poles.len(), 5, "{poles:?}");
    // None drawn with the road.
    let drawn = axcenity_core::spline::made_children(&world, road);
    assert!(
        drawn
            .iter()
            .all(|&id| world.get(id).unwrap().name() != "UtilityPoles"),
        "no pole is drawn with the road"
    );
    // Each strung to the one before, the first to none.
    let strung: Vec<_> = poles.iter().map(|&p| lines_to(&world, p)).collect();
    let starts = strung.iter().filter(|to| to.is_none()).count();
    assert_eq!(starts, 1, "{strung:?}");
    for pair in poles.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        assert!(lines_to(&world, a) == Some(b) || lines_to(&world, b) == Some(a));
        let apart = position(&world, a).distance(position(&world, b));
        assert!((apart - 115.0).abs() < 1.0, "{apart} apart");
    }
    // Behind the road's edge, all on one side, standing on the ground.
    let sides: Vec<f64> = poles
        .iter()
        .map(|&p| position(&world, p).z.signum())
        .collect();
    assert!(sides.windows(2).all(|s| s[0] == s[1]), "{sides:?}");
    for &pole in &poles {
        assert!(
            position(&world, pole).z.abs() > 10.0,
            "{:?}",
            position(&world, pole)
        );
    }
    // Their lines are made by the poles: a Lines piece on all but one.
    let lines = poles
        .iter()
        .filter(|&&p| {
            axcenity_core::spline::made_children(&world, p)
                .iter()
                .any(|&c| world.get(c).unwrap().name() == "Lines")
        })
        .count();
    assert_eq!(lines, 4);
}

#[test]
fn a_road_s_separate_poles_are_guyed_at_the_ends_of_a_run_and_its_bends() {
    let mut world = World::new();
    plate(&mut world, 0.0, 0.0, 1600.0);
    // Straight, then a sharp bend at X 0.
    let road = road(&mut world, &[(-600.0, 0.0), (0.0, 0.0), (0.0, 600.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let poles = poles(&world, road);
    let guyed: Vec<InstanceId> = poles
        .iter()
        .copied()
        .filter(|&p| {
            axcenity_core::spline::made_children(&world, p)
                .iter()
                .any(|&c| world.get(c).unwrap().name() == "Guy")
        })
        .collect();
    // Both ends, and at least one pole round the bend; not the straight
    // middle ones.
    assert!(guyed.len() >= 3, "{} of {} guyed", guyed.len(), poles.len());
    assert!(
        guyed.len() < poles.len(),
        "{} of {} guyed",
        guyed.len(),
        poles.len()
    );
    let near_bend = guyed
        .iter()
        .filter(|&&p| {
            let at = position(&world, p);
            at.x.abs() < 60.0 && at.z.abs() < 60.0
        })
        .count();
    assert!(near_bend >= 1, "a pole at the bend is guyed");
}

#[test]
fn poles_stand_on_the_same_side_whichever_way_the_road_was_drawn() {
    let side = |points: &[(f32, f32)]| {
        let mut world = World::new();
        plate(&mut world, 0.0, 0.0, 1000.0);
        let road = road(&mut world, points);
        let mut generators = Generators::default();
        update(&mut world, &mut generators);
        let poles = poles(&world, road);
        assert!(!poles.is_empty());
        position(&world, poles[0]).z.signum()
    };
    // An east to west road has them on its north side (-Z), drawn
    // either way.
    assert_eq!(side(&[(-300.0, 0.0), (300.0, 0.0)]), -1.0);
    assert_eq!(side(&[(300.0, 0.0), (-300.0, 0.0)]), -1.0);
    // A north to south one on its east side (+X), so a grid agrees.
    for points in [[(0.0, -300.0), (0.0, 300.0)], [(0.0, 300.0), (0.0, -300.0)]] {
        let mut world = World::new();
        plate(&mut world, 0.0, 0.0, 1000.0);
        let road = road(&mut world, &points);
        let mut generators = Generators::default();
        update(&mut world, &mut generators);
        let poles = poles(&world, road);
        assert!(!poles.is_empty());
        assert!(poles.iter().all(|&p| position(&world, p).x > 10.0));
    }
    // Two roads joined end to end, drawn toward each other, as one road.
    let mut world = World::new();
    plate(&mut world, 0.0, 0.0, 1000.0);
    let a = road(&mut world, &[(-300.0, 0.0), (0.0, 0.0)]);
    let b = road(&mut world, &[(300.0, 0.0), (0.0, 0.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let sides: Vec<f64> = [a, b]
        .iter()
        .flat_map(|&r| poles(&world, r))
        .map(|p| position(&world, p).z.signum())
        .collect();
    assert!(sides.len() >= 4, "{sides:?}");
    assert!(sides.windows(2).all(|s| s[0] == s[1]), "{sides:?}");
    // The other side when asked.
    set(&mut world, a, "UtilityPolesOtherSide", Value::Bool(true));
    update(&mut world, &mut generators);
    let flipped = position(&world, poles(&world, a)[0]).z.signum();
    assert_eq!(flipped, -sides[0]);
}

#[test]
fn a_run_carries_on_across_a_junction_on_the_same_side() {
    let mut world = World::new();
    plate(&mut world, 0.0, 0.0, 1000.0);
    let street = road(&mut world, &[(300.0, 0.0), (-300.0, 0.0)]);
    road(&mut world, &[(0.0, 300.0), (0.0, -300.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let poles = along_x(&world, street);
    // Some each side of the crossing road, none in it, all strung as one.
    assert!(poles.iter().any(|&p| position(&world, p).x < -20.0));
    assert!(poles.iter().any(|&p| position(&world, p).x > 20.0));
    let starts = poles.iter().filter(|&&p| lines_to(&world, p).is_none()).count();
    assert_eq!(starts, 1, "one line across the junction");
    assert!(poles.iter().all(|&p| position(&world, p).z < -10.0));
}

#[test]
fn a_pole_needs_ground_under_it() {
    let mut world = World::new();
    // Ground only under the road's first half.
    plate(&mut world, -150.0, 0.0, 300.0);
    let road = road(&mut world, &[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let poles = poles(&world, road);
    assert!(!poles.is_empty());
    for pole in poles {
        let at = position(&world, pole);
        assert!(at.x < 0.0, "a pole off the ground at {at:?}");
    }
}

#[test]
fn poles_follow_the_road_and_moved_ones_keep_their_place_beside_it() {
    let mut world = World::new();
    plate(&mut world, 0.0, 0.0, 1000.0);
    let road = road(&mut world, &[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let poles = along_x(&world, road);
    let (kept, moved) = (poles[1], poles[2]);
    let before = position(&world, kept);
    // Moved by hand.
    let hand = position(&world, moved) + DVec3::new(3.0, 0.0, 4.0);
    set(
        &mut world,
        moved,
        "Position",
        Value::Vector3(Vector3::new(hand.x as f32, hand.y as f32, hand.z as f32)),
    );
    // The road moves 20 along Z.
    let spline = world.get(road).unwrap().parent().unwrap();
    for point in world.get(spline).unwrap().children().to_vec() {
        if let Some(Value::Vector3(p)) = world
            .get(point)
            .and_then(|i| i.property("Position"))
            .cloned()
        {
            set(
                &mut world,
                point,
                "Position",
                Value::Vector3(Vector3::new(p.x, p.y, p.z + 20.0)),
            );
        }
    }
    update(&mut world, &mut generators);
    let after = position(&world, kept);
    assert!(
        (after.z - before.z - 20.0).abs() < 0.01,
        "{before:?} -> {after:?}"
    );
    // The moved one keeps where it was put beside the road: carried the
    // same 20 with it, and left alone while the road is.
    let carried = hand + DVec3::new(0.0, 0.0, 20.0);
    assert!(
        position(&world, moved).distance(carried) < 0.01,
        "{:?}, not {carried:?}",
        position(&world, moved)
    );
    update(&mut world, &mut generators);
    assert!(position(&world, moved).distance(carried) < 0.01);
    // Still in the run.
    let all = along_x(&world, road);
    assert_eq!(all.len(), 5);
    assert!(
        all.iter().any(|&p| lines_to(&world, p) == Some(moved))
            || lines_to(&world, moved).is_some()
    );
}

#[test]
fn a_deleted_pole_stays_gone_and_its_neighbours_join_round_it() {
    let mut world = World::new();
    plate(&mut world, 0.0, 0.0, 1000.0);
    let road = road(&mut world, &[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let poles = along_x(&world, road);
    let (before, gone, after) = (poles[1], poles[2], poles[3]);
    let joined = |world: &World| {
        lines_to(world, before) == Some(after) || lines_to(world, after) == Some(before)
    };
    world.destroy(gone).unwrap();
    update(&mut world, &mut generators);
    assert_eq!(along_x(&world, road).len(), 4, "not stood again");
    assert!(joined(&world), "its neighbours are strung to each other");
    // Left out of the run on purpose: nothing strung to or from it.
    set(&mut world, before, "JoinsRun", Value::Bool(false));
    update(&mut world, &mut generators);
    assert_eq!(lines_to(&world, before), None);
    assert!(
        along_x(&world, road)
            .iter()
            .all(|&p| lines_to(&world, p) != Some(before))
    );
}

#[test]
fn turning_poles_off_takes_the_road_s_poles_away() {
    let mut world = World::new();
    plate(&mut world, 0.0, 0.0, 1000.0);
    let road = road(&mut world, &[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    assert!(!poles(&world, road).is_empty());
    set(
        &mut world,
        road,
        "UtilityPoles",
        item("TerrainPathUtilityPoles", "None"),
    );
    update(&mut world, &mut generators);
    assert!(poles(&world, road).is_empty());
}
