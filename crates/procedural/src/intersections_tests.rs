//! Tests for Intersections: what one junction does differently from what
//! its roads ask.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::DVec2;

use crate::Generators;
use crate::intersections;
use crate::junctions::{self, Paved};
use crate::junctions_tests::{corners_of, item, road, set};
use crate::roads::SPACING;

/// An avenue 30 wide along X and a street 20 wide coming into it from +Z
/// (a T at the origin).
fn tee(world: &mut World) -> (InstanceId, InstanceId) {
    let avenue = road(world, &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)], 30.0, false);
    let street = road(world, &[(0.0, 0.0, 100.0), (0.0, 0.0, 0.0)], 20.0, false);
    (avenue, street)
}

/// An Intersection inside `road` at `at` (X, Z), with `settings`.
fn intersection(
    world: &mut World,
    road: InstanceId,
    at: (f32, f32),
    settings: &[(&str, Value)],
) -> InstanceId {
    let id = world.create(ClassName::Intersection).unwrap();
    world.set_parent(id, Some(road)).unwrap();
    set(
        world,
        id,
        "Position",
        Value::Vector3(Vector3::new(at.0, 0.0, at.1)),
    );
    for (name, value) in settings {
        set(world, id, name, value.clone());
    }
    id
}

fn choice(item_name: &str) -> Value {
    item("IntersectionChoice", item_name)
}

fn control(item_name: &str) -> Value {
    item("IntersectionControl", item_name)
}

fn update(world: &mut World) -> (Generators, Assets) {
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // The signs and signals it put up are generators too.
    generators.update(world, &assets);
    (generators, assets)
}

/// How many stop lines `road` has that give way.
fn giving_way(world: &World, road: InstanceId) -> usize {
    junctions::stop_lines(world, road)
        .iter()
        .filter(|stop| stop.gives_way)
        .count()
}

fn named(world: &World, road: InstanceId, class: ClassName, name: &str) -> usize {
    world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == class && i.name() == name)
        })
        .count()
}

#[test]
fn an_intersection_left_automatic_changes_nothing() {
    let mut plain = World::new();
    let (_, street) = tee(&mut plain);
    let (_generators, assets) = update(&mut plain);
    let before = corners_of(&plain, &assets, street, "WhiteLines").len();

    let mut world = World::new();
    let (avenue, street) = tee(&mut world);
    intersection(&mut world, avenue, (0.0, 0.0), &[]);
    let (_generators, assets) = update(&mut world);
    assert_eq!(
        corners_of(&world, &assets, street, "WhiteLines").len(),
        before
    );
    assert_eq!(giving_way(&world, street), 1);
    assert_eq!(giving_way(&world, avenue), 0);
}

#[test]
fn stop_lines_off_leaves_the_paint_out_but_traffic_still_stops() {
    let mut world = World::new();
    let (avenue, street) = tee(&mut world);
    let (_generators, assets) = update(&mut world);
    let with = corners_of(&world, &assets, street, "WhiteLines").len();
    assert!(with > 0);

    let id = intersection(
        &mut world,
        street,
        (0.0, 0.0),
        &[("StopLines", choice("Off"))],
    );
    let (_generators, assets) = update(&mut world);
    assert!(corners_of(&world, &assets, street, "WhiteLines").len() < with);
    // Still where it stops, for its signs and its oil drips.
    assert_eq!(giving_way(&world, street), 1);
    // Deleting it puts the stop line back.
    world.destroy(id).unwrap();
    let (_generators, assets) = update(&mut world);
    assert_eq!(
        corners_of(&world, &assets, street, "WhiteLines").len(),
        with
    );
    let _ = avenue;
}

#[test]
fn stop_lines_on_paints_one_on_a_road_without_a_centre_line() {
    let mut world = World::new();
    let (_, street) = tee(&mut world);
    set(
        &mut world,
        street,
        "CenterLine",
        item("TerrainPathLine", "None"),
    );
    let (_generators, assets) = update(&mut world);
    assert!(corners_of(&world, &assets, street, "WhiteLines").is_empty());

    intersection(
        &mut world,
        street,
        (0.0, 0.0),
        &[("StopLines", choice("On"))],
    );
    let (_generators, assets) = update(&mut world);
    assert!(!corners_of(&world, &assets, street, "WhiteLines").is_empty());
}

#[test]
fn a_road_with_stop_lines_off_paints_none_unless_its_intersection_says() {
    let mut world = World::new();
    let (_, street) = tee(&mut world);
    set(&mut world, street, "StopLines", Value::Bool(false));
    let (_generators, assets) = update(&mut world);
    assert!(corners_of(&world, &assets, street, "WhiteLines").is_empty());
    assert_eq!(giving_way(&world, street), 1);

    intersection(
        &mut world,
        street,
        (0.0, 0.0),
        &[("StopLines", choice("On"))],
    );
    let (_generators, assets) = update(&mut world);
    assert!(!corners_of(&world, &assets, street, "WhiteLines").is_empty());
}

#[test]
fn crosswalks_on_paints_zebras_on_every_way_in() {
    let mut world = World::new();
    let (avenue, street) = tee(&mut world);
    let (_generators, assets) = update(&mut world);
    assert!(corners_of(&world, &assets, street, "Crosswalks").is_empty());
    assert!(corners_of(&world, &assets, avenue, "Crosswalks").is_empty());

    intersection(
        &mut world,
        avenue,
        (0.0, 0.0),
        &[("Crosswalks", choice("On"))],
    );
    let (_generators, assets) = update(&mut world);
    assert!(!corners_of(&world, &assets, street, "Crosswalks").is_empty());
    assert!(!corners_of(&world, &assets, avenue, "Crosswalks").is_empty());
    // The street's stop line moves back behind its zebra.
    let stop = &junctions::stop_lines(&world, street)[0];
    assert!(stop.middle.z > 15.0 + 12.0, "{stop:?}");
}

#[test]
fn an_all_way_stop_stops_every_way_in_with_signs() {
    let mut world = World::new();
    let (avenue, street) = tee(&mut world);
    intersection(
        &mut world,
        street,
        (0.0, 0.0),
        &[("Control", control("AllWayStop"))],
    );
    update(&mut world);
    assert_eq!(giving_way(&world, street), 1);
    assert_eq!(giving_way(&world, avenue), 2);
    let signs = named(&world, street, ClassName::RoadSign, "StopSign");
    assert_eq!(signs, 3, "a sign on every way in");
}

/// How many places across the street (X) its white paint has corners at,
/// within 2 units of `z`: a solid stop line and the edge lines make few,
/// a yield line's dashes many.
fn white_places_near(world: &World, assets: &Assets, street: InstanceId, z: f32) -> usize {
    let mut places: Vec<i32> = corners_of(world, assets, street, "WhiteLines")
        .into_iter()
        .filter(|p| (p.z - z).abs() < 2.0)
        .map(|p| (p.x * 20.0).round() as i32)
        .collect();
    places.sort_unstable();
    places.dedup();
    places.len()
}

#[test]
fn yield_paints_a_dashed_yield_line_where_the_stop_line_stood() {
    let mut world = World::new();
    let (avenue, street) = tee(&mut world);
    let (_generators, assets) = update(&mut world);
    let stop = junctions::stop_lines(&world, street)[0];
    let solid = white_places_near(&world, &assets, street, stop.middle.z);

    intersection(
        &mut world,
        street,
        (0.0, 0.0),
        &[("Control", control("Yield"))],
    );
    let (_generators, assets) = update(&mut world);
    let stops = junctions::stop_lines(&world, street);
    assert_eq!(stops.len(), 1, "{stops:?}");
    let yields = stops[0];
    assert!(yields.gives_way && !yields.roundabout, "{yields:?}");
    // Where the stop line stood, not out where a roundabout's would.
    assert!(
        (yields.middle.z - stop.middle.z).abs() < 0.5,
        "{yields:?} {stop:?}"
    );
    // Two rows of dashes across the lanes coming in, not one solid bar.
    let dashed = white_places_near(&world, &assets, street, yields.middle.z);
    assert!(dashed >= solid + 6, "{solid} -> {dashed}");
    // And a YIELD sign stands by it, no STOP.
    assert_eq!(named(&world, street, ClassName::RoadSign, "YieldSign"), 1);
    assert_eq!(named(&world, street, ClassName::RoadSign, "StopSign"), 0);
    // The avenue goes on through.
    assert_eq!(giving_way(&world, avenue), 0);
}

#[test]
fn a_road_asking_for_yield_signs_paints_yield_lines_too() {
    let mut world = World::new();
    let (_avenue, street) = tee(&mut world);
    set(
        &mut world,
        street,
        "JunctionControl",
        item("TerrainPathJunctionControl", "Yield"),
    );
    let (_generators, assets) = update(&mut world);
    let stop = junctions::stop_lines(&world, street)[0];
    assert!(stop.gives_way && !stop.roundabout, "{stop:?}");
    assert!(white_places_near(&world, &assets, street, stop.middle.z) >= 8);
}

#[test]
fn signals_chosen_at_one_junction_put_up_signals_there() {
    let mut world = World::new();
    let (_, street) = tee(&mut world);
    intersection(
        &mut world,
        street,
        (0.0, 0.0),
        &[("Control", control("Signals"))],
    );
    update(&mut world);
    assert!(named(&world, street, ClassName::TrafficSignal, "JunctionSignal") >= 3);
}

#[test]
fn control_none_lets_one_of_two_equal_roads_go_on_through() {
    let mut world = World::new();
    let a = road(
        &mut world,
        &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
        20.0,
        false,
    );
    let b = road(
        &mut world,
        &[(0.0, 0.0, -100.0), (0.0, 0.0, 100.0)],
        20.0,
        false,
    );
    intersection(&mut world, a, (0.0, 0.0), &[("Control", control("None"))]);
    update(&mut world);
    let stops = [giving_way(&world, a), giving_way(&world, b)];
    assert!(stops == [0, 2] || stops == [2, 0], "{stops:?}");
}

#[test]
fn the_main_road_has_the_way_and_the_others_stop_for_it() {
    let mut world = World::new();
    let (avenue, street) = tee(&mut world);
    intersection(
        &mut world,
        avenue,
        (0.0, 0.0),
        &[("MainRoad", Value::Instance(Some(street)))],
    );
    update(&mut world);
    assert_eq!(giving_way(&world, street), 0);
    assert_eq!(giving_way(&world, avenue), 2);
}

#[test]
fn a_chosen_corner_radius_rounds_every_corner_that_much() {
    let mut world = World::new();
    let (avenue, _) = tee(&mut world);
    let radii = |world: &World| -> Vec<f64> {
        let all = Paved::all(world, SPACING);
        let found = crate::crossings::crossings(&all, None, |_, _, _| true);
        assert_eq!(found.len(), 1);
        found[0].corners.iter().map(|c| c.corner.radius).collect()
    };
    let own = radii(&world);
    assert_eq!(own.len(), 2);
    intersection(
        &mut world,
        avenue,
        (0.0, 0.0),
        &[("CornerRadius", Value::Number(14.0))],
    );
    for radius in radii(&world) {
        assert!((radius - 14.0).abs() < 1e-6, "{radius} (own {own:?})");
    }
}

#[test]
fn an_intersection_changes_only_the_junction_it_stands_at() {
    let mut world = World::new();
    let avenue = road(
        &mut world,
        &[(-200.0, 0.0, 0.0), (200.0, 0.0, 0.0)],
        30.0,
        false,
    );
    let near = road(
        &mut world,
        &[(0.0, 0.0, 100.0), (0.0, 0.0, 0.0)],
        20.0,
        false,
    );
    let far = road(
        &mut world,
        &[(150.0, 0.0, 100.0), (150.0, 0.0, 0.0)],
        20.0,
        false,
    );
    // A little off the junction's middle (a road there was nudged), it
    // still finds it.
    intersection(
        &mut world,
        avenue,
        (4.0, 3.0),
        &[("MainRoad", Value::Instance(Some(near)))],
    );
    update(&mut world);
    assert_eq!(giving_way(&world, near), 0);
    assert_eq!(giving_way(&world, far), 1);
}

#[test]
fn a_click_inside_a_junction_finds_it_and_its_intersection() {
    let mut world = World::new();
    let (avenue, street) = tee(&mut world);
    let found = intersections::junction_at(&world, DVec2::new(2.0, 3.0)).expect("the T");
    assert!(found.roads.contains(&avenue) && found.roads.contains(&street));
    assert_eq!(found.biggest, avenue);
    assert_eq!(found.intersection, None);
    // Out along the street, past its corners, isn't the junction.
    assert!(intersections::junction_at(&world, DVec2::new(0.0, 60.0)).is_none());

    let id = intersection(&mut world, street, (0.0, 0.0), &[]);
    let found = intersections::junction_at(&world, DVec2::new(-2.0, 1.0)).unwrap();
    assert_eq!(found.intersection, Some(id));
}

#[test]
fn an_intersection_stays_with_its_junction_when_a_road_moves() {
    let mut world = World::new();
    let (avenue, street) = tee(&mut world);
    // A second street 70 the other way, whose junction it mustn't take
    // (in the avenue, it's in both junctions' roads).
    let other = road(
        &mut world,
        &[(-70.0, 0.0, 100.0), (-70.0, 0.0, 0.0)],
        20.0,
        false,
    );
    let id = intersection(
        &mut world,
        avenue,
        (0.0, 0.0),
        &[("StopLines", choice("Off"))],
    );
    // The street slides 40 along the avenue.
    let spline = world.get(street).unwrap().parent().unwrap();
    for point in world.get(spline).unwrap().children().to_vec() {
        if let Some(Value::Vector3(p)) = world.get(point).unwrap().property("Position").cloned() {
            set(
                &mut world,
                point,
                "Position",
                Value::Vector3(Vector3::new(p.x + 40.0, p.y, p.z)),
            );
        }
    }
    let (_generators, assets) = update(&mut world);
    assert!(corners_of(&world, &assets, street, "WhiteLines").is_empty());
    assert!(!corners_of(&world, &assets, other, "WhiteLines").is_empty());
    let found = intersections::junction_at(&world, DVec2::new(40.0, 2.0)).unwrap();
    assert_eq!(found.intersection, Some(id));
}
