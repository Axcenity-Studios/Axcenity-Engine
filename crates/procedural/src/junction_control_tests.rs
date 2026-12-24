//! What a road puts up at its junctions (`junction_control`): signs at
//! the corners facing the traffic coming in, all-way stops, and signals
//! whose two roads take turns.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::DVec2;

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

/// A Spline through `points` with a paved TerrainPath, `width` across,
/// with curbs and sidewalks.
fn road(world: &mut World, points: &[(f32, f32)], width: f32) -> InstanceId {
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
    set(world, path, "Width", Value::Number(f64::from(width)));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(world, path, "Curbs", Value::Bool(true));
    set(world, path, "SidewalkWidth", Value::Number(5.0));
    path
}

/// An avenue 30 across along X, and a street 20 across coming down -Z
/// into it from the +Z side.
fn tee(world: &mut World) -> (InstanceId, InstanceId) {
    let major = road(world, &[(-100.0, 0.0), (100.0, 0.0)], 30.0);
    let minor = road(world, &[(0.0, 100.0), (0.0, 0.0)], 20.0);
    (major, minor)
}

fn control(world: &mut World, road: InstanceId, control: &str) {
    set(
        world,
        road,
        "JunctionControl",
        item("TerrainPathJunctionControl", control),
    );
}

/// The road's results of `class`: where each stands, which way it faces
/// (its yaw in degrees) and the instance.
fn made(world: &World, road: InstanceId, class: ClassName) -> Vec<(DVec2, f32, InstanceId)> {
    world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| {
            let instance = world.get(id)?;
            (instance.class() == class).then_some(())?;
            let at = instance.property("Position")?.as_vector3()?;
            let turn = instance.property("Orientation")?.as_vector3()?;
            Some((DVec2::new(f64::from(at.x), f64::from(at.z)), turn.y, id))
        })
        .collect()
}

fn update(world: &mut World) {
    let mut generators = Generators::default();
    let assets = Assets::new(std::env::temp_dir());
    assert!(generators.update(world, &assets).is_empty());
    // The signs and signals it put up are generators too: made next time.
    assert!(generators.update(world, &assets).is_empty());
}

/// Off both roads of [`tee`]: past the avenue's edge, and beside the
/// street if on its side.
fn off_the_road(at: DVec2) -> bool {
    at.y.abs() > 15.0 && (at.y < 0.0 || at.x.abs() > 10.0)
}

fn text(world: &World, id: InstanceId, name: &str) -> String {
    match world.get(id).unwrap().property(name) {
        Some(Value::EnumItem(item)) => item.item.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(text)) => text.clone(),
        other => format!("{other:?}"),
    }
}

#[test]
fn a_stop_sign_stands_at_the_near_right_corner_facing_the_traffic_coming_in() {
    let mut world = World::new();
    let (major, minor) = tee(&mut world);
    // Nothing unless a road asks.
    update(&mut world);
    assert!(made(&world, minor, ClassName::RoadSign).is_empty());

    control(&mut world, minor, "Stop");
    update(&mut world);
    let signs = made(&world, minor, ClassName::RoadSign);
    assert_eq!(signs.len(), 1, "{signs:?}");
    let (at, turn, sign) = signs[0];
    assert_eq!(text(&world, sign, "Sign"), "Stop");
    assert_eq!(text(&world, sign, "Plaque"), "None");
    // Coming down -Z, its right is +X: 2 ft behind the street's right
    // curb (10 out), just before its 12 unit curb return to the avenue's
    // edge (15 out) begins, clear of the curb ramp in the return's middle.
    assert!((at.x - 11.75).abs() < 0.1, "{at}");
    assert!(at.y > 15.0 + 12.0 && at.y < 30.0, "{at}");
    assert!(off_the_road(at), "{at}");
    // Its face (-Z) looks back up the street, at +Z.
    assert!((turn.abs() - 180.0).abs() < 0.5, "{turn}");
    // It's a sign like any other: made into its plate and post.
    assert!(
        !world.get(sign).unwrap().children().is_empty(),
        "the sign was never made"
    );
    // The avenue puts nothing up; it doesn't give way.
    assert!(made(&world, major, ClassName::RoadSign).is_empty());
}

#[test]
fn a_junction_gets_the_more_of_what_its_two_roads_ask_for() {
    let mut world = World::new();
    let (major, minor) = tee(&mut world);
    // Asked of the avenue, the street still puts it up.
    control(&mut world, major, "Yield");
    update(&mut world);
    let signs = made(&world, minor, ClassName::RoadSign);
    assert_eq!(signs.len(), 1, "{signs:?}");
    assert_eq!(text(&world, signs[0].2, "Sign"), "Yield");
    // The street asks for more: a stop.
    control(&mut world, minor, "Stop");
    update(&mut world);
    let signs = made(&world, minor, ClassName::RoadSign);
    assert_eq!(text(&world, signs[0].2, "Sign"), "Stop");
}

#[test]
fn an_all_way_stop_signs_every_way_in_off_the_road() {
    let mut world = World::new();
    let (_, minor) = tee(&mut world);
    control(&mut world, minor, "AllWayStop");
    update(&mut world);
    let signs = made(&world, minor, ClassName::RoadSign);
    // The street's way in and the avenue's two.
    assert_eq!(signs.len(), 3, "{signs:?}");
    for &(at, turn, sign) in &signs {
        assert_eq!(text(&world, sign, "Sign"), "Stop");
        assert_eq!(text(&world, sign, "Plaque"), "AllWay");
        assert!(off_the_road(at), "{at}");
        // Each faces back the way its traffic comes from, and stands on
        // that traffic's right.
        let arriving = DVec2::new(
            f64::from(turn).to_radians().sin(),
            f64::from(turn).to_radians().cos(),
        );
        let side = crate::junctions::right(arriving);
        assert!(at.dot(side) > 10.0, "{at} {turn}");
        assert!(at.dot(arriving) < 0.0, "before the junction: {at} {turn}");
    }
}

#[test]
fn signals_stand_at_the_far_right_corners_and_the_two_roads_take_turns() {
    let mut world = World::new();
    let (_, minor) = tee(&mut world);
    control(&mut world, minor, "Signals");
    update(&mut world);
    assert!(made(&world, minor, ClassName::RoadSign).is_empty());
    let signals = made(&world, minor, ClassName::TrafficSignal);
    assert_eq!(signals.len(), 3, "{signals:?}");
    let mut offsets = Vec::new();
    for &(at, turn, signal) in &signals {
        assert!(off_the_road(at), "{at}");
        let arriving = DVec2::new(
            f64::from(turn).to_radians().sin(),
            f64::from(turn).to_radians().cos(),
        );
        // Past the junction, on the right, its arm reaching back over
        // the lanes coming in.
        assert!(at.dot(arriving) > 0.0, "past the junction: {at} {turn}");
        assert!(at.dot(crate::junctions::right(arriving)) > 10.0, "{at}");
        let reach: f64 = text(&world, signal, "Reach").parse().unwrap();
        assert!(reach > 8.0, "{reach}");
        let (green, yellow, red): (f64, f64, f64) = (
            text(&world, signal, "GreenTime").parse().unwrap(),
            text(&world, signal, "YellowTime").parse().unwrap(),
            text(&world, signal, "RedTime").parse().unwrap(),
        );
        // Red for the other road's green and yellow, and a second of all
        // red each way.
        assert_eq!(red, green + yellow + 2.0);
        offsets.push(text(&world, signal, "Offset").parse::<f64>().unwrap());
        // Made into a working signal, lamps and all.
        assert!(world.get(signal).unwrap().children().len() > 1);
    }
    offsets.sort_by(f64::total_cmp);
    // The avenue's two go together; the street's takes the other half
    // of the cycle.
    assert_eq!(offsets, vec![0.0, 0.0, 30.0]);
}

#[test]
fn a_road_into_a_roundabout_yields_whatever_it_asks_for() {
    let mut world = World::new();
    // A ring 40 out from the middle, 18 across, and a wider street
    // ending on its line from the +Z side.
    let points: Vec<(f32, f32)> = (0..16)
        .map(|k| {
            let angle = std::f32::consts::TAU * k as f32 / 16.0;
            (40.0 * angle.cos(), 40.0 * angle.sin())
        })
        .collect();
    let ring = road(&mut world, &points, 18.0);
    let spline = world.get(ring).unwrap().parent().unwrap();
    set(&mut world, spline, "Closed", Value::Bool(true));
    set(&mut world, ring, "Roundabout", Value::Bool(true));
    let street = road(&mut world, &[(0.0, 140.0), (0.0, 40.0)], 22.0);
    control(&mut world, street, "Signals");
    control(&mut world, ring, "Signals");
    update(&mut world);
    assert!(made(&world, street, ClassName::TrafficSignal).is_empty());
    assert!(made(&world, ring, ClassName::TrafficSignal).is_empty());
    assert!(made(&world, ring, ClassName::RoadSign).is_empty());
    let signs = made(&world, street, ClassName::RoadSign);
    assert_eq!(signs.len(), 1, "{signs:?}");
    let (at, _, sign) = signs[0];
    assert_eq!(text(&world, sign, "Sign"), "Yield");
    // On the right of the traffic coming in (down -Z), off the street,
    // outside the ring.
    assert!(at.x > 11.0 && at.y > 49.0, "{at}");
}

#[test]
fn signal_poles_stand_behind_the_sidewalks_and_name_the_street_they_cross() {
    let mut world = World::new();
    let (major, minor) = tee(&mut world);
    for (road, name) in [(major, "Oak Avenue"), (minor, "Street2")] {
        let spline = world.get(road).unwrap().parent().unwrap();
        world.set_name(spline, name).unwrap();
    }
    control(&mut world, minor, "Signals");
    set(
        &mut world,
        minor,
        "StreetName",
        Value::String("Elm Street".into()),
    );
    update(&mut world);
    let signals = made(&world, minor, ClassName::TrafficSignal);
    assert_eq!(signals.len(), 3, "{signals:?}");
    // Behind the curb (0.45) and the sidewalk (5) of both roads, with a
    // little room for the footing: clear of the crosswalks and the curb
    // ramps, which are on the sidewalk and the road.
    let back = 15.0 + 0.45 + 5.0 + 1.0;
    for &(at, turn, signal) in &signals {
        assert!(at.y.abs() > back, "{at}");
        if at.y > 0.0 {
            assert!(at.x.abs() > 10.0 + 0.45 + 5.0 + 1.0, "{at}");
        }
        // Traffic on the street reads the avenue's name; traffic on the
        // avenue, the street's own StreetName (not its Spline's, Street2,
        // a drawn road's name).
        let on_avenue = (turn.rem_euclid(180.0) - 90.0).abs() < 1.0;
        let want = if on_avenue {
            "Elm Street"
        } else {
            "Oak Avenue"
        };
        assert_eq!(text(&world, signal, "StreetName"), want);
    }
}
