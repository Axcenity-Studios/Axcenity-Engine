//! A bus stop, and its other side across the road, never stand in
//! another street or on its crossing: a click there slides along to the
//! nearest clear pavement, the other side is left out where none is clear
//! across the road, and a stop a new street has been drawn past says so.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use glam::DVec3;

use super::road_route::RoadPiece;
use super::{CROSSING_CLEAR, STOP_SPAN, in_the_way, kerb_spots_on, line_route, stop_on_road, u};
use crate::paths::PathPreset;

/// Half a street's width, units (10 m across).
const HALF: f64 = 5.0 / 0.35;

/// A street's middle from `a` to `b` (x, z), every 4 units.
fn road(world: &mut World, a: (f64, f64), b: (f64, f64)) -> (InstanceId, RoadPiece) {
    let id = world.create(ClassName::Part).unwrap();
    let (a, b) = (DVec3::new(a.0, 0.0, a.1), DVec3::new(b.0, 0.0, b.1));
    let n = (a.distance(b) / 4.0).ceil().max(1.0) as usize;
    let piece = RoadPiece {
        line: (0..=n).map(|k| a.lerp(b, k as f64 / n as f64)).collect(),
        half_width: HALF,
        lane: HALF * 0.75,
    };
    (id, piece)
}

/// How far along road 0 (along X) a spot is from x 0, and whether it's
/// clear of the other roads on its side.
fn clear(roads: &[(InstanceId, RoadPiece)], spot: DVec3) -> bool {
    let on = stop_on_road(roads, spot).expect("by a road");
    in_the_way(roads, on.railway, on.along, on.right || !on.left).is_none()
}

/// Where a stop clicked by x is clear of a street crossing at x 0: the
/// bus calling there, half a bus either way, past its edge and crossing.
const CLEAR_OF_IT: f64 = HALF + CROSSING_CLEAR + STOP_SPAN;

#[test]
fn a_stop_clicked_on_a_crossing_slides_along_the_pavement_clear_of_it_and_its_other_side_too() {
    let mut world = World::new();
    let roads = vec![
        road(&mut world, (-1000.0, 0.0), (1000.0, 0.0)),
        road(&mut world, (0.0, -1000.0), (0.0, 1000.0)),
    ];
    // Clicked on the corner's pavement, just past the cross street's edge.
    let (here, there) =
        kerb_spots_on(&roads, DVec3::new(HALF + u(2.0), 0.0, HALF + u(1.0))).expect("by a road");
    let there = there.expect("room across the road");
    for spot in [here, there] {
        assert!(clear(&roads, spot), "clear of the crossing: {spot}");
        assert!(
            spot.x.abs() >= CLEAR_OF_IT - u(1.0),
            "past the crossing and its crosswalk: {spot}"
        );
        assert!(
            spot.z.abs() > HALF,
            "on the pavement, not in the road: {spot}"
        );
    }
    assert!(
        here.z > 0.0 && there.z < 0.0,
        "across the road: {here} {there}"
    );
    assert!(
        (here.x - there.x).abs() >= u(12.0) - 1e-6,
        "not side by side: {here} {there}"
    );
}

#[test]
fn a_stop_clicked_well_away_from_a_crossing_stays_where_it_was_clicked() {
    let mut world = World::new();
    let roads = vec![
        road(&mut world, (-1000.0, 0.0), (1000.0, 0.0)),
        road(&mut world, (0.0, -1000.0), (0.0, 1000.0)),
    ];
    let (here, there) =
        kerb_spots_on(&roads, DVec3::new(300.0, 0.0, HALF + u(1.0))).expect("by a road");
    let there = there.expect("room across the road");
    assert!((here.x - 300.0).abs() < 1e-6, "where clicked: {here}");
    assert!(
        (there.x - here.x - u(20.0)).abs() < 1e-6,
        "20 m further along: {there}"
    );
}

#[test]
fn with_no_clear_pavement_across_the_road_the_other_side_is_left_out() {
    let mut world = World::new();
    // A short street between two cross streets, room for one stop only.
    let length = 2.0 * CLEAR_OF_IT + u(2.0);
    let roads = vec![
        road(&mut world, (0.0, 0.0), (length, 0.0)),
        road(&mut world, (0.0, -1000.0), (0.0, 1000.0)),
        road(&mut world, (length, -1000.0), (length, 1000.0)),
    ];
    let (here, there) =
        kerb_spots_on(&roads, DVec3::new(length / 2.0, 0.0, HALF + u(1.0))).expect("by a road");
    assert!(clear(&roads, here), "clear of both crossings: {here}");
    assert_eq!(there, None, "no room across the road");
}

#[test]
fn the_far_side_of_a_t_junction_is_clear_and_its_near_side_is_not() {
    let mut world = World::new();
    // A side street coming into the main one from its right (+z).
    let roads = vec![
        road(&mut world, (-1000.0, 0.0), (1000.0, 0.0)),
        road(&mut world, (0.0, 0.0), (0.0, 1000.0)),
    ];
    let x = HALF + u(2.0);
    let far = kerb_spots_on(&roads, DVec3::new(x, 0.0, -HALF - u(1.0)))
        .expect("by a road")
        .0;
    assert!((far.x - x).abs() < 1e-6, "where clicked: {far}");
    let near = kerb_spots_on(&roads, DVec3::new(x, 0.0, HALF + u(1.0)))
        .expect("by a road")
        .0;
    assert!(
        near.x.abs() >= CLEAR_OF_IT - u(1.0) && near.z > HALF,
        "slid along the main street clear of the side street: {near}"
    );
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A town street from `a` to `b` (x, z).
fn street(world: &mut World, a: (f32, f32), b: (f32, f32)) {
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for (x, z) in [a, b] {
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
    for (key, value) in PathPreset::Street.properties() {
        set(world, path, key, value);
    }
}

#[test]
fn a_stop_a_new_street_is_drawn_past_says_so_but_the_line_still_runs() {
    let mut world = World::new();
    street(&mut world, (0.0, 0.0), (1000.0, 0.0));
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    let bus = EnumItem {
        enum_name: "TransitMode".to_owned(),
        item: "Bus".to_owned(),
    };
    set(&mut world, line, "Mode", Value::EnumItem(bus));
    for (x, name) in [(300.0, "Mill Lane"), (800.0, "Quarry Road")] {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(
            &mut world,
            stop,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 25.0)),
        );
        set(&mut world, stop, "StopName", Value::String(name.to_owned()));
    }
    let found = line_route(&world, line);
    assert!(found.notes.is_empty(), "{:?}", found.notes);
    // A street drawn across, right through Mill Lane's stop.
    street(&mut world, (300.0, -500.0), (300.0, 500.0));
    let found = line_route(&world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    assert!(found.route.is_some(), "it still runs");
    assert_eq!(found.notes.len(), 1, "{:?}", found.notes);
    assert!(
        found.notes[0]
            .text
            .starts_with("Mill Lane is in the road or on a crossing"),
        "{}",
        found.notes[0].text
    );
}
