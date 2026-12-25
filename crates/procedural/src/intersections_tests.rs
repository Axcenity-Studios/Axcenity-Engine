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

#[test]
fn traffic_coming_in_can_turn_left_go_on_or_turn_right_as_the_arms_lie() {
    use crate::junctions::Turns;
    // Coming in from +Z (driving -Z): +X is on the right.
    let out = DVec2::new(0.0, 1.0);
    let four = [
        DVec2::new(1.0, 0.0),
        DVec2::new(-1.0, 0.0),
        DVec2::new(0.0, -1.0),
    ];
    assert_eq!(
        Turns::of(out, four),
        Turns {
            left: true,
            through: true,
            right: true
        }
    );
    // The stem of a T: left or right only.
    let tee = Turns::of(out, [DVec2::new(1.0, 0.0), DVec2::new(-1.0, 0.0)]);
    assert!(tee.left && tee.right && !tee.through);
    // Leaving by +X, the driver's right; by -X, the left.
    let right = Turns::of(out, [DVec2::new(1.0, 0.0)]);
    assert!(right.right && !right.left && !right.through);
    let left = Turns::of(out, [DVec2::new(-1.0, 0.0)]);
    assert!(left.left && !left.right && !left.through);
    // Driving +X, the street off to +Z is on the right.
    let east = Turns::of(DVec2::new(-1.0, 0.0), [DVec2::new(0.0, 1.0)]);
    assert!(east.right && !east.left);
    // A slight bend still goes straight on.
    let on = Turns::of(out, [DVec2::new(0.3, -1.0)]);
    assert!(on.through && !on.left && !on.right);
}

/// The lane arrows laid in `road`'s lanes: each one's kind and where it
/// lies (X, Z).
fn arrows_of(world: &World, road: InstanceId) -> Vec<(&'static str, glam::Vec2)> {
    let mut kinds: Vec<&'static str> = crate::wear_decals::WearDecal::ALL
        .iter()
        .map(|decal| decal.name())
        .filter(|name| name.ends_with("Arrow"))
        .collect();
    // Longest first, so ThroughLeftArrow isn't taken for LeftArrow.
    kinds.sort_by_key(|name| std::cmp::Reverse(name.len()));
    world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| {
            let decal = world.get(id)?;
            if decal.class() != ClassName::ProjectedDecal || decal.name() != "Wear" {
                return None;
            }
            let Some(Value::String(texture)) = decal.property("Texture") else {
                return None;
            };
            let kind = kinds.iter().find(|name| texture.contains(*name))?;
            let Some(Value::Vector3(p)) = decal.property("Position") else {
                return None;
            };
            Some((*kind, glam::Vec2::new(p.x, p.z)))
        })
        .collect()
}

/// Two roads crossing at the origin, each 40 wide with two lanes each way.
fn four_way(world: &mut World) -> (InstanceId, InstanceId) {
    let east = road(world, &[(-150.0, 0.0, 0.0), (150.0, 0.0, 0.0)], 40.0, false);
    let north = road(world, &[(0.0, 0.0, -150.0), (0.0, 0.0, 150.0)], 40.0, false);
    for id in [east, north] {
        set(world, id, "LanesEachWay", Value::Number(2.0));
    }
    (east, north)
}

#[test]
fn two_lanes_coming_in_get_arrows_for_where_each_can_go() {
    let mut world = World::new();
    let (east, north) = four_way(&mut world);
    update(&mut world);
    for road in [east, north] {
        let arrows = arrows_of(&world, road);
        // Two ways in, two lanes each: left lane left or on, right lane
        // on or right.
        assert_eq!(arrows.len(), 4, "{arrows:?}");
        let count = |kind: &str| arrows.iter().filter(|(k, _)| *k == kind).count();
        assert_eq!(count("ThroughLeftArrow"), 2, "{arrows:?}");
        assert_eq!(count("ThroughRightArrow"), 2, "{arrows:?}");
    }
    // North's way in from +Z: its left lane nearer the middle (X small),
    // on the driver's right side of the road (+X), behind the crossing.
    let from_north: Vec<_> = arrows_of(&world, north)
        .into_iter()
        .filter(|(_, at)| at.y > 0.0)
        .collect();
    assert_eq!(from_north.len(), 2);
    for (kind, at) in &from_north {
        assert!(at.x > 0.0 && at.x < 20.0, "{kind} {at}");
        assert!(at.y > 20.0 && at.y < 80.0, "{kind} {at}");
    }
    let left = from_north
        .iter()
        .find(|(k, _)| *k == "ThroughLeftArrow")
        .unwrap();
    let right = from_north
        .iter()
        .find(|(k, _)| *k == "ThroughRightArrow")
        .unwrap();
    assert!(left.1.x < right.1.x, "{from_north:?}");
}

#[test]
fn one_lane_roads_get_no_arrows_unless_the_intersection_asks() {
    let mut world = World::new();
    let (avenue, street) = tee(&mut world);
    update(&mut world);
    assert!(arrows_of(&world, street).is_empty());
    intersection(
        &mut world,
        street,
        (0.0, 0.0),
        &[("TurnArrows", choice("On"))],
    );
    update(&mut world);
    // The street's one lane in turns left or right.
    let arrows = arrows_of(&world, street);
    assert_eq!(arrows.len(), 1, "{arrows:?}");
    assert_eq!(arrows[0].0, "LeftRightArrow");
    // The avenue's two ways in: one turns right or goes on, the other
    // left or on.
    let mut kinds: Vec<_> = arrows_of(&world, avenue)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, ["ThroughLeftArrow", "ThroughRightArrow"]);
    // Driving +X (from the west) the street, off to +Z, is on the right.
    for (kind, at) in arrows_of(&world, avenue) {
        let wanted = if at.x < 0.0 {
            "ThroughRightArrow"
        } else {
            "ThroughLeftArrow"
        };
        assert_eq!(kind, wanted, "at {at}");
    }
}

#[test]
fn turn_arrows_off_leaves_them_out() {
    let mut world = World::new();
    let (east, north) = four_way(&mut world);
    intersection(
        &mut world,
        east,
        (0.0, 0.0),
        &[("TurnArrows", choice("Off"))],
    );
    update(&mut world);
    assert!(arrows_of(&world, east).is_empty());
    assert!(arrows_of(&world, north).is_empty());
}
