//! A bus line's stops by the road: each side's sign just ahead of where
//! the front door stops, its flag away from the road, and a shelter
//! facing the road, at the back of a wide pavement or just behind a
//! narrow one; one set for lines sharing a stop, and none where a stop's
//! Shelter is off.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use glam::DVec3;

use super::{SHELTER_DEPTH, SIGN_AHEAD};
use crate::Generators;
use crate::paths::PathPreset;
use crate::transit::kerb_spots;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A street along X from 0 to 1500, its sidewalk `walk` units.
fn street(world: &mut World, walk: f64) {
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for x in [0.0, 1500.0] {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 0.0)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::Street.properties() {
        set(world, path, name, value);
    }
    set(world, path, "FollowGround", Value::Bool(false));
    set(world, path, "SidewalkWidth", Value::Number(walk));
}

/// A bus line named `name` calling at a stop by x 300 and x 900, each
/// with its other side.
fn line(world: &mut World, name: &str, badge: &str) -> (InstanceId, Vec<InstanceId>) {
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(world, line, "LineName", Value::String(name.into()));
    set(world, line, "Badge", Value::String(badge.into()));
    let bus = EnumItem {
        enum_name: "TransitMode".into(),
        item: "Bus".into(),
    };
    set(world, line, "Mode", Value::EnumItem(bus));
    let mut stops = Vec::new();
    for (x, stop_name) in [(300.0, "Mill Lane"), (900.0, "Quarry Road")] {
        let (here, there) = kerb_spots(world, DVec3::new(x, 0.0, 30.0)).unwrap();
        let there = there.expect("room across the road");
        let v = |p: DVec3| Value::Vector3(Vector3::new(p.x as f32, p.y as f32, p.z as f32));
        let stop = world.create(ClassName::TransitStop).unwrap();
        let other = world.create(ClassName::TransitStop).unwrap();
        set(world, stop, "Position", v(here));
        set(world, stop, "StopName", Value::String(stop_name.into()));
        set(world, stop, "Across", Value::Instance(Some(other)));
        set(world, other, "Position", v(there));
        set(world, other, "Across", Value::Instance(Some(stop)));
        world.set_parent(stop, Some(line)).unwrap();
        world.set_parent(other, Some(line)).unwrap();
        stops.extend([stop, other]);
    }
    (line, stops)
}

fn made(world: &World, line: InstanceId, name: &str) -> Vec<DVec3> {
    axcenity_core::spline::made_children(world, line)
        .into_iter()
        .filter(|&id| world.get(id).unwrap().name() == name)
        .map(|id| {
            let p = world
                .get(id)
                .unwrap()
                .property("Position")
                .and_then(Value::as_vector3)
                .unwrap();
            DVec3::new(p.x.into(), p.y.into(), p.z.into())
        })
        .collect()
}

#[test]
fn each_side_of_a_stop_has_its_sign_by_the_front_door_and_a_shelter_facing_the_road() {
    let mut world = World::new();
    street(&mut world, 5.0);
    let (line, stops) = line(&mut world, "Fern Line", "12");
    let assets = Assets::new(std::env::temp_dir());
    Generators::default().update(&mut world, &assets);
    let signs = made(&world, line, "BusStopSign");
    let shelters = made(&world, line, "BusShelter");
    assert_eq!(signs.len(), 4, "{signs:?}");
    assert_eq!(shelters.len(), 4);
    // Street half width 11, curb 0.45: the kerb at |z| 11.45.
    for (k, &stop) in stops.iter().enumerate() {
        let p = world
            .get(stop)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        let side = p.z.signum() as f64;
        // Just ahead of where a bus's front door stops (its middle at the
        // stop), whichever way buses go on this side.
        let sign = signs
            .iter()
            .find(|s| s.z.signum() == side && (s.x - f64::from(p.x)).abs() < SIGN_AHEAD + 1.0)
            .unwrap_or_else(|| panic!("stop {k}: no sign near {p:?} in {signs:?}"));
        let ahead = (sign.x - f64::from(p.x)).abs();
        assert!(
            (ahead - SIGN_AHEAD).abs() < 0.5,
            "stop {k}: sign at {sign:?}, stop at {p:?}"
        );
        // Clear of the front door (5.07 m ahead of the middle, 1.22 m
        // wide) by more than its ramp's edge.
        assert!(ahead > (5.68 + 0.4) / 0.35, "stop {k}: {ahead}");
        // Back from the kerb, on the pavement, off the road.
        assert!(
            sign.z.abs() > 11.45 && sign.z.abs() < 11.45 + 5.0,
            "{sign:?}"
        );
        // A narrow pavement: the shelter just behind it.
        let shelter = shelters
            .iter()
            .find(|s| s.z.signum() == side && (s.x - f64::from(p.x)).abs() < 10.0)
            .expect("a shelter");
        assert!(
            shelter.z.abs() - SHELTER_DEPTH / 2.0 >= 11.45 + 5.0 - 0.01,
            "{shelter:?}"
        );
    }
    assert_eq!(made(&world, line, "BusStopPad").len(), 4);
}

#[test]
fn on_a_wide_pavement_the_shelter_stands_at_its_back_and_none_where_turned_off() {
    let mut world = World::new();
    street(&mut world, 14.0);
    let (line, stops) = line(&mut world, "Fern Line", "12");
    set(&mut world, stops[0], "Shelter", Value::Bool(false));
    let assets = Assets::new(std::env::temp_dir());
    Generators::default().update(&mut world, &assets);
    let shelters = made(&world, line, "BusShelter");
    assert_eq!(shelters.len(), 3);
    assert_eq!(made(&world, line, "BusStopSign").len(), 4);
    assert!(made(&world, line, "BusStopPad").is_empty());
    // Its middle (a few centimetres off its foot's: the map case) half
    // its depth in from the pavement's back.
    for s in &shelters {
        let back = s.z.abs() + SHELTER_DEPTH / 2.0;
        assert!((back - (11.45 + 14.0)).abs() < 0.3, "{s:?}");
    }
}

#[test]
fn two_lines_sharing_a_stop_share_one_sign_listing_both() {
    let mut world = World::new();
    street(&mut world, 5.0);
    let (first, _) = line(&mut world, "Fern Line", "12");
    let (second, _) = line(&mut world, "Slate Line", "40");
    let assets = Assets::new(std::env::temp_dir());
    Generators::default().update(&mut world, &assets);
    assert_eq!(made(&world, first, "BusStopSign").len(), 4);
    assert!(made(&world, second, "BusStopSign").is_empty());
    assert!(made(&world, second, "BusShelter").is_empty());
}
