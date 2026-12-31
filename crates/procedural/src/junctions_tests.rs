//! Where paved roads meet: which gives way, what each leaves out, and the
//! corners, stop lines and crossings the smaller one lays.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::{DVec2, DVec3, Vec2, Vec3};

use crate::Generators;
use crate::junctions::{self, Paved, mouths};
use crate::paths::{PathSettings, SURFACE_RISE, road_line};
use crate::road_shape::ShapeReason;
use crate::roads::SPACING;

pub(crate) fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

pub(crate) fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A Spline through `points` with a paved TerrainPath in it, `width`
/// across, with curbs and sidewalks if `curbs`.
pub(crate) fn road(
    world: &mut World,
    points: &[(f32, f32, f32)],
    width: f32,
    curbs: bool,
) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, y, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, y, z)),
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
    set(
        world,
        path,
        "CenterLine",
        item("TerrainPathLine", "DoubleSolid"),
    );
    set(world, path, "Curbs", Value::Bool(curbs));
    set(
        world,
        path,
        "SidewalkWidth",
        Value::Number(if curbs { 5.0 } else { 0.0 }),
    );
    path
}

fn paved(world: &World, id: InstanceId) -> Paved {
    Paved::of(world, id, SPACING).expect("a paved road")
}

fn names(world: &World, path: InstanceId) -> Vec<String> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap().name().to_owned())
        .collect()
}

fn piece(world: &World, path: InstanceId, name: &str) -> (Vec3, Vec3) {
    let id = *world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .find(|&&id| world.get(id).unwrap().name() == name)
        .unwrap_or_else(|| panic!("no {name}"));
    let vector = |property: &str| {
        let v = world
            .get(id)
            .unwrap()
            .property(property)
            .and_then(Value::as_vector3)
            .unwrap();
        Vec3::new(v.x, v.y, v.z)
    };
    (vector("Position"), vector("Size"))
}

/// A 30-wide avenue along X and a 20-wide street coming up to it from +Z,
/// ending on its middle.
fn tee(world: &mut World, curbs: bool) -> (InstanceId, InstanceId) {
    let major = road(world, &[(-100.0, 2.0, 0.0), (100.0, 2.0, 0.0)], 30.0, curbs);
    let minor = road(world, &[(0.0, 0.0, 100.0), (0.0, 0.0, 0.0)], 20.0, curbs);
    (major, minor)
}

#[test]
fn the_wider_road_carries_through_then_the_one_with_curbs_then_the_longer() {
    let mut world = World::new();
    let (major, minor) = tee(&mut world, true);
    let (a, b) = (paved(&world, major), paved(&world, minor));
    assert!(a.outranks(&b) && !b.outranks(&a));

    // Two roads as wide as each other: the one with curbs wins.
    let plain = road(
        &mut world,
        &[(50.0, 0.0, -100.0), (50.0, 0.0, 100.0)],
        30.0,
        false,
    );
    let c = paved(&world, plain);
    assert!(a.outranks(&c) && !c.outranks(&a));
    // Otherwise the longer one.
    let long = road(
        &mut world,
        &[(-200.0, 0.0, 50.0), (200.0, 0.0, 50.0)],
        30.0,
        false,
    );
    let d = paved(&world, long);
    assert!(d.outranks(&c) && !c.outranks(&d));
    // A road never outranks itself, so one always gives way.
    assert!(!a.outranks(&a));
}

#[test]
fn a_t_junction_has_one_mouth_with_two_rounded_corners() {
    let mut world = World::new();
    let (major, minor) = tee(&mut world, true);
    let (a, b) = (paved(&world, major), paved(&world, minor));
    let found = mouths(&b, &a);
    assert_eq!(found.len(), 1, "{found:?}");
    let mouth = &found[0];
    // It leaves the avenue's edge (15 out) heading back up the street.
    assert!(
        mouth.point.distance(DVec2::new(0.0, 15.0)) < 0.05,
        "{mouth:?}"
    );
    assert!(!mouth.forward);
    assert!(mouth.out.distance(DVec2::new(0.0, 1.0)) < 1e-6);
    assert!(mouth.major_side > 0.0, "+Z is the avenue's right");
    assert!((mouth.major_along - 100.0).abs() < 0.05);
    assert_eq!(mouth.corners.len(), 2);
    for &(side, corner) in &mouth.corners {
        // Where the edges meet: the street's edge (10 out) on the avenue's
        // (15 out).
        let x = -side * 10.0;
        assert!(
            corner.point.distance(DVec2::new(x, 15.0)) < 0.05,
            "{side}: {corner:?}"
        );
        // A right-angle fillet: both tangents a radius from that point, and
        // the centre a radius from each edge.
        let r = corner.radius;
        assert!(r >= 12.0, "{r}");
        assert!((corner.minor_tangent - corner.point).length() - r < 1e-6);
        assert!((corner.major_tangent - corner.point).length() - r < 1e-6);
        assert!((corner.center.y - (15.0 + r)).abs() < 1e-6, "{corner:?}");
        assert!(
            (corner.center.x.abs() - (10.0 + r)).abs() < 1e-6,
            "{corner:?}"
        );
        let arc = corner.arc(0.0, 1.0);
        for p in &arc {
            assert!((p.distance(corner.center) - r).abs() < 1e-6);
        }
        assert!(arc[0].distance(corner.minor_tangent) < 1e-6);
        assert!(arc.last().unwrap().distance(corner.major_tangent) < 1e-6);
        // Along the street, the corner ends a radius past the mouth.
        assert!(
            (corner.minor_along - (100.0 - 15.0 - r)).abs() < 0.05,
            "{corner:?}"
        );
    }
}

#[test]
fn a_curving_side_roads_corners_leave_its_own_edge_and_meet_the_other_smoothly() {
    // A road without curbs bending hard as it meets another (Paul's first
    // road): each corner's arc must leave the side road's real edge, along
    // it, not a straight line on from the mouth.
    for curbs in [false, true] {
        let mut world = World::new();
        let major = road(
            &mut world,
            &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
            20.0,
            curbs,
        );
        let minor = road(
            &mut world,
            &[
                (-60.0, 0.0, 70.0),
                (-30.0, 0.0, 50.0),
                (-12.0, 0.0, 22.0),
                (0.0, 0.0, 0.0),
            ],
            20.0,
            curbs,
        );
        let (a, b) = (paved(&world, major), paved(&world, minor));
        let found = mouths(&b, &a);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].corners.len(), 2, "curbs {curbs}");
        for &(side, corner) in &found[0].corners {
            let r = corner.radius;
            // Its middle a radius from each road's edge, 10 out.
            let on_minor = b.near(corner.center).unwrap();
            let on_major = a.near(corner.center).unwrap();
            assert!(
                (on_minor.offset.abs() - (10.0 + r)).abs() < 0.02,
                "{side} curbs {curbs}: {corner:?}"
            );
            assert!(
                (on_major.offset.abs() - (10.0 + r)).abs() < 0.02,
                "{side} curbs {curbs}: {corner:?}"
            );
            // Its ends on each edge, and along it there.
            for (tangent, near) in [(corner.minor_tangent, &b), (corner.major_tangent, &a)] {
                let edge = near.near(tangent).unwrap();
                assert!(
                    (edge.offset.abs() - 10.0).abs() < 0.02,
                    "{side} curbs {curbs}: {corner:?}"
                );
                let radial = (tangent - corner.center).normalize();
                assert!(
                    radial.dot(edge.tangent).abs() < 0.02,
                    "{side} curbs {curbs}: not along the edge"
                );
            }
            // And the side road's own line there is where its curb stops.
            let on_line = b.near(corner.minor_tangent).unwrap();
            assert!((corner.minor_along - on_line.along).abs() < 1e-6);
        }
    }
}

#[test]
fn the_street_sinks_and_stops_at_the_avenue_and_the_avenue_opens_its_curb() {
    let mut world = World::new();
    let (major, minor) = tee(&mut world, true);
    let all = Paved::all(&world, SPACING);
    let (a, b) = (paved(&world, major), paved(&world, minor));

    let (cuts, meetings) = junctions::layout(&b, &all, |_, _| 2.0);
    assert_eq!(meetings.len(), 1);
    assert_eq!(meetings[0].height, 2.0);
    // Its last 15 units are inside the avenue.
    assert_eq!(cuts.sink.len(), 1);
    let (from, to) = cuts.sink[0];
    assert!(
        (from - 85.0).abs() < 0.05 && (to - 100.0).abs() < 0.05,
        "{cuts:?}"
    );
    // Its paint stops short of the avenue, before the stop line.
    let (paint_from, _) = cuts.paint[0];
    assert!(
        paint_from < 85.0 - junctions::stop_distance(&b.settings),
        "{cuts:?}"
    );
    // Both its curbs end where their corners begin.
    for side in 0..2 {
        assert_eq!(cuts.kerb[side].len(), 1, "{cuts:?}");
        let (from, to) = cuts.kerb[side][0];
        assert!(from < 85.0 - 12.0 + 0.1 && to >= 100.0 - 0.05, "{cuts:?}");
    }

    // The avenue keeps its far curb and opens the near one between the two
    // corners; its paint stops at the crossing's outline there too, where
    // the corners leave it.
    let (cuts, meetings) = junctions::layout(&a, &all, |_, _| 0.0);
    assert!(meetings.is_empty() && cuts.sink.is_empty());
    assert_eq!(cuts.paint.len(), 1, "{cuts:?}");
    let (from, to) = cuts.paint[0];
    assert!(
        (from - 78.0).abs() < 0.1 && (to - 122.0).abs() < 0.1,
        "{cuts:?}"
    );
    assert!(cuts.kerb[1].is_empty(), "{cuts:?}");
    assert_eq!(cuts.kerb[0].len(), 1);
    let (from, to) = cuts.kerb[0][0];
    let r = 12.0;
    assert!(
        from <= 100.0 - 10.0 - r + 0.05 && to >= 100.0 + 10.0 + r - 0.05,
        "{cuts:?}"
    );
    assert!(to - from < 2.0 * (10.0 + r) + 1.0, "{cuts:?}");
}

#[test]
fn the_smaller_road_climbs_to_the_bigger_ones_height_and_lays_the_corners() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let (major, minor) = tee(&mut world, true);
    set(&mut world, minor, "Crosswalks", Value::Bool(true));

    // Its line meets the avenue's height inside it and keeps its own far
    // away.
    let line = road_line(&world, minor, SPACING).unwrap();
    assert!(
        (line.last().unwrap().y - 2.0).abs() < 1e-4,
        "{:?}",
        line.last()
    );
    assert!(line[0].y.abs() < 1e-4, "{:?}", line[0]);
    // ...rising smoothly, never past it.
    for pair in line.windows(2) {
        assert!(pair[1].y >= pair[0].y - 1e-5 && pair[1].y <= 2.0 + 1e-5);
    }
    // The avenue's line is its own.
    let other = road_line(&world, major, SPACING).unwrap();
    assert!(other.iter().all(|p| (p.y - 2.0).abs() < 1e-4));

    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let street = names(&world, minor);
    for name in [
        "Surface",
        "Curbs",
        "Sidewalks",
        "CenterLine",
        "Corners",
        "WhiteLines",
        "Crosswalks",
    ] {
        assert!(street.iter().any(|n| n == name), "no {name} in {street:?}");
    }
    let avenue = names(&world, major);
    assert!(
        !avenue.iter().any(|n| n == "Corners" || n == "Crosswalks"),
        "{avenue:?}"
    );

    // The corners fill out to the avenue at its height, either side of the
    // street.
    let (center, size) = piece(&world, minor, "Corners");
    let top = center.y + size.y / 2.0;
    assert!((top - (2.0 + SURFACE_RISE)).abs() < 1e-3, "{center} {size}");
    assert!(center.x.abs() < 0.05, "{center}");
    assert!(size.x > 2.0 * (10.0 + 12.0) - 1.0, "{size}");
    // ...from the avenue's gutter to the end of the arcs.
    let near = center.z - size.z / 2.0;
    assert!(
        (near - (15.0 - crate::paths::GUTTER)).abs() < 0.05,
        "{center} {size}"
    );
    assert!(
        (center.z + size.z / 2.0 - (15.0 + 12.0)).abs() < 0.05,
        "{center} {size}"
    );

    // Moving the avenue remakes the street's corners.
    let before = piece(&world, minor, "Corners");
    let spline = world.get(major).unwrap().parent().unwrap();
    let first = world.get(spline).unwrap().children()[0];
    set(
        &mut world,
        first,
        "Position",
        Value::Vector3(Vector3::new(-100.0, 4.0, 0.0)),
    );
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    assert_ne!(piece(&world, minor, "Corners"), before);
}

#[test]
fn without_crosswalks_a_street_gets_only_a_stop_line_and_a_crossing_has_two_mouths() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let major = road(
        &mut world,
        &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
        30.0,
        true,
    );
    let minor = road(
        &mut world,
        &[(0.0, 0.0, 100.0), (0.0, 0.0, -100.0)],
        20.0,
        true,
    );
    let (a, b) = (paved(&world, major), paved(&world, minor));
    let found = mouths(&b, &a);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|m| m.corners.len() == 2));
    assert_ne!(found[0].major_side, found[1].major_side);

    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let street = names(&world, minor);
    assert!(street.iter().any(|n| n == "WhiteLines"), "{street:?}");
    assert!(!street.iter().any(|n| n == "Crosswalks"), "{street:?}");
    // The avenue opens both curbs.
    let all = Paved::all(&world, SPACING);
    let (cuts, _) = junctions::layout(&a, &all, |_, _| 0.0);
    assert_eq!(cuts.kerb[0].len(), 1);
    assert_eq!(cuts.kerb[1].len(), 1);
}

#[test]
fn roads_that_dont_meet_and_unpaved_paths_leave_each_other_alone() {
    let mut world = World::new();
    let major = road(
        &mut world,
        &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
        30.0,
        true,
    );
    let apart = road(
        &mut world,
        &[(0.0, 0.0, 100.0), (0.0, 0.0, 40.0)],
        20.0,
        true,
    );
    let all = Paved::all(&world, SPACING);
    let (cuts, meetings) = junctions::layout(&paved(&world, apart), &all, |_, _| 0.0);
    assert!(cuts.is_empty() && meetings.is_empty(), "{cuts:?}");
    let (cuts, _) = junctions::layout(&paved(&world, major), &all, |_, _| 0.0);
    assert!(cuts.is_empty(), "{cuts:?}");

    // A trail (no surface) isn't paved, so it makes no junction.
    let trail = road(
        &mut world,
        &[(20.0, 0.0, 100.0), (20.0, 0.0, -100.0)],
        8.0,
        false,
    );
    set(
        &mut world,
        trail,
        "Surface",
        item("TerrainPathSurface", "None"),
    );
    assert!(Paved::of(&world, trail, SPACING).is_none());
    let all = Paved::all(&world, SPACING);
    assert_eq!(all.len(), 2);
}

#[test]
fn a_ring_that_meets_a_road_is_cut_open_there() {
    let mut world = World::new();
    let major = road(
        &mut world,
        &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
        30.0,
        true,
    );
    let ring = road(
        &mut world,
        &[
            (0.0, 0.0, 10.0),
            (60.0, 0.0, 60.0),
            (0.0, 0.0, 110.0),
            (-60.0, 0.0, 60.0),
        ],
        20.0,
        true,
    );
    let spline = world.get(ring).unwrap().parent().unwrap();
    set(&mut world, spline, "Closed", Value::Bool(true));
    let all = Paved::all(&world, SPACING);
    let (a, b) = (paved(&world, major), paved(&world, ring));
    assert!(a.outranks(&b));
    let (cuts, meetings) = junctions::layout(&b, &all, |_, _| 0.0);
    assert!(!cuts.is_empty() && !meetings.is_empty(), "{cuts:?}");
    let assets = Assets::new(std::env::temp_dir());
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn a_bigger_road_with_crosswalks_stops_its_paint_and_lays_a_crossing_on_each_side() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let (major, _minor) = tee(&mut world, true);
    let all = Paved::all(&world, SPACING);
    let a = paved(&world, major);
    // Without Crosswalks the avenue doesn't stop: its paint is only cut
    // back to the crossing's outline, where the corners leave it.
    let (cuts, _) = junctions::layout(&a, &all, |_, _| 0.0);
    assert!(cuts.crossings.is_empty(), "{cuts:?}");
    assert_eq!(cuts.paint.len(), 1, "{cuts:?}");
    let (from, to) = cuts.paint[0];
    assert!(
        (from - 78.0).abs() < 0.1 && (to - 122.0).abs() < 0.1,
        "{cuts:?}"
    );
    set(&mut world, major, "Crosswalks", Value::Bool(true));
    let all = Paved::all(&world, SPACING);
    let a = paved(&world, major);
    let (cuts, _) = junctions::layout(&a, &all, |_, _| 0.0);
    // One stretch where the street comes out (about the middle, 200
    // long), its paint cut a little wider.
    assert_eq!(cuts.crossings.len(), 1, "{cuts:?}");
    let (from, to) = cuts.crossings[0];
    assert!(
        from < 100.0 && to > 100.0 && to - from < 60.0,
        "{from} {to}"
    );
    assert_eq!(cuts.paint.len(), 1);
    assert!(cuts.paint[0].0 < from - 10.0 && cuts.paint[0].1 > to + 10.0);
    // Generated: zebras on both sides of the junction, each right across
    // the avenue and outside the street's corners.
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let (at, size) = piece(&world, major, "Crosswalks");
    assert!(at.x.abs() < 1.0, "centred on the street: {at}");
    assert!(size.x > 2.0 * 20.0, "both sides: {size}");
    assert!(size.z > 20.0, "across the avenue: {size}");
}

#[test]
fn a_street_coming_out_at_an_angle_keeps_its_crossing_out_of_the_avenue() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let _major = road(
        &mut world,
        &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
        30.0,
        true,
    );
    let minor = road(
        &mut world,
        &[(-70.0, 0.0, 90.0), (10.0, 0.0, -10.0)],
        20.0,
        true,
    );
    set(&mut world, minor, "Crosswalks", Value::Bool(true));
    let all = Paved::all(&world, SPACING);
    let b = paved(&world, minor);
    let mouth = &mouths(&b, &all[0])[0];
    assert!(
        mouth.clear() > 3.0,
        "its sharp side comes out later: {}",
        mouth.clear()
    );
    // The two corners round off over about the same length, the sharp one
    // with a smaller arc that still has room for its curb and sidewalk.
    let tangents: Vec<f64> = mouth
        .corners
        .iter()
        .map(|(_, c)| c.point.distance(c.minor_tangent))
        .collect();
    let radii: Vec<f64> = mouth.corners.iter().map(|(_, c)| c.radius).collect();
    assert_eq!(tangents.len(), 2);
    assert!(
        tangents
            .iter()
            .all(|&t| t <= 1.25 * junctions::CURB_RETURN + 1e-6),
        "{tangents:?}"
    );
    assert!(radii.iter().all(|&r| r > 5.6), "{radii:?}");
    // Every stripe of its crossing lies outside the avenue (15 from its
    // middle).
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let (at, size) = piece(&world, minor, "Crosswalks");
    assert!(at.z - size.z / 2.0 > 15.0, "{at} {size}");
}

#[test]
fn applying_curbed_roads_that_meet_keeps_their_corners_and_each_others_asphalt_at_road_level() {
    use std::sync::Arc;

    use axcenity_core::TerrainData;
    use axcenity_terrain::Placement;

    use crate::paths::{PathSettings, apply_line};

    let mut world = World::new();
    let workspace = world.workspace();
    let land = world.create(ClassName::Terrain).unwrap();
    world.set_parent(land, Some(workspace)).unwrap();
    set(
        &mut world,
        land,
        "Position",
        Value::Vector3(Vector3::default()),
    );
    set(
        &mut world,
        land,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    // Flat at 2, a sample every unit.
    world.set_terrain(land, Arc::new(TerrainData::flat(257, 257, 0.02).unwrap()));
    let (major, minor) = tee(&mut world, true);
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    // The avenue, then the street, as a person would draw them.
    for path in [major, minor] {
        let mut settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        settings.beside = junctions::paved_beside(&world, path);
        assert!(!settings.beside.roads.is_empty(), "they meet");
        let line = road_line(&world, path, SPACING).unwrap();
        let mut data = TerrainData::clone(world.terrain(land).unwrap());
        apply_line(&mut data, &placement, &line, &settings, None, None);
        world.set_terrain(land, Arc::new(data));
    }
    let data = world.terrain(land).unwrap();
    let ground = |x: f32, z: f32| placement.ground_y(data, x, z).unwrap();
    let road = 2.0;
    // In a corner, just past both roads' edges: under the corner's
    // surface, not at the curbs' top (2.47).
    for (x, z) in [(10.8, 15.8), (-10.8, 15.8)] {
        let at = ground(x, z);
        assert!(at < road + SURFACE_RISE, "corner ({x}, {z}) at {at}");
    }
    // The avenue's asphalt beside the street's mouth, inside the street's
    // span: not raised to the street's curbs' top.
    for (x, z) in [(12.5, 10.0), (-12.5, 10.0), (13.0, 3.0)] {
        let at = ground(x, z);
        assert!(at < road + SURFACE_RISE, "avenue ({x}, {z}) at {at}");
    }
    // Along the avenue, under its curb and sidewalk (solid down into the
    // ground), the ground stays low, so the terrain's cells don't stand up
    // in front of the curb; past them, on the block, it's at the curbs' top.
    let avenue = PathSettings::of(world.get(major).unwrap()).unwrap();
    let under = ground(60.0, avenue.width / 2.0 + 1.0);
    assert!(under < road + SURFACE_RISE, "under the sidewalk at {under}");
    let block = ground(60.0, avenue.level_span() + 1.0);
    assert!(block > road + 0.3, "block at {block}");
    // The ground comes up to the sidewalk's back edge, low only as far as
    // a curb ramp may slope down: it was low under the whole sidewalk and
    // sloped back up behind it, leaving the slab's back standing out of
    // the grass.
    let back = avenue.width / 2.0 + crate::paths::CURB_WIDTH + avenue.sidewalk;
    let at_back = ground(60.0, back);
    assert!(
        at_back > road + 0.4,
        "the sidewalk's back edge at {at_back}"
    );
}

#[test]
fn a_side_road_all_but_at_the_bigger_roads_height_just_past_its_edge_isnt_lifted_off_it() {
    use crate::paths::{Bigger, PavedBeside};
    use crate::plan_index::LineBlocks;

    // A street along X at 5, 11 either side, a side street's height
    // blending back to its own over 29 units.
    let line: Vec<Vec3> = (0..=12)
        .map(|i| Vec3::new(-60.0 + i as f32 * 10.0, 5.0, 0.0))
        .collect();
    let beside = PavedBeside {
        bigger: vec![Bigger {
            half: 11.0,
            span: 16.0,
            reach: 29.0,
            blocks: LineBlocks::new(&line),
            line,
        }],
        ..PavedBeside::default()
    };
    // The side street's line just past the street's edge has been brought
    // all but all the way to its height (weight 0.9999995), and stands a
    // float's rounding over it. A point a unit further out once took that
    // rounding back to "its height before" by dividing by what's left
    // (5e-7), and stood 1.8 units up: a green hump through the asphalt in
    // the middle of a T.
    let raise = beside.grade(Vec2::new(0.0, 12.0), Vec2::new(3.2, 11.007), 5.000093);
    assert!(raise.abs() < 0.01, "raised {raise}");
}

#[test]
fn stop_lines_stand_where_they_are_painted_across_the_lanes_coming_in() {
    let mut world = World::new();
    let (major, minor) = tee(&mut world, true);
    // The street gives way once: coming down -Z to the avenue's edge (15
    // out) and its stop line 1.5 past that, at the avenue's height (2).
    let stops = junctions::stop_lines(&world, minor);
    assert_eq!(stops.len(), 1, "{stops:?}");
    let stop = stops[0];
    assert!(stop.gives_way);
    assert!(
        stop.arriving.distance(glam::Vec2::new(0.0, -1.0)) < 1e-3,
        "{stop:?}"
    );
    assert!((stop.middle.z - 16.5).abs() < 0.2, "{stop:?}");
    assert!(
        (stop.middle.y - (2.0 + SURFACE_RISE + 0.02)).abs() < 0.05,
        "{stop:?}"
    );
    // Across the lanes coming in: on the right of the way traffic drives
    // up, from 0.2 off the middle to 0.2 short of the gutter.
    let usable = 10.0 - crate::paths::GUTTER;
    let ahead = glam::DVec2::new(f64::from(stop.arriving.x), f64::from(stop.arriving.y));
    let side = junctions::right(ahead).dot(glam::DVec2::new(f64::from(stop.middle.x), 0.0));
    assert!((side as f32 - usable / 2.0).abs() < 0.05, "{side} {stop:?}");
    assert!(
        (stop.half_width - (usable - 0.4) / 2.0).abs() < 0.05,
        "{stop:?}"
    );
    // The same place the painted one is, which `make_road` lays.
    let mut generators = Generators::default();
    let assets = Assets::new(std::env::temp_dir());
    assert!(generators.update(&mut world, &assets).is_empty());
    let (at, size) = piece(&world, minor, "WhiteLines");
    assert!(
        (at.x - stop.middle.x).abs() < 0.05 && (at.z - stop.middle.z).abs() < 0.05,
        "{at} {stop:?}"
    );
    assert!(
        (size.x / 2.0 - stop.half_width).abs() < 0.05,
        "{size} {stop:?}"
    );

    // The avenue carries through without stopping, until it has
    // crosswalks: then it stops for them on each side, not giving way.
    assert!(junctions::stop_lines(&world, major).is_empty());
    set(&mut world, major, "Crosswalks", Value::Bool(true));
    let stops = junctions::stop_lines(&world, major);
    assert_eq!(stops.len(), 2, "{stops:?}");
    assert!(stops.iter().all(|stop| !stop.gives_way));
    assert!(
        stops[0].arriving.dot(stops[1].arriving) < -0.99,
        "{stops:?}"
    );
    for stop in &stops {
        // Outside the street's corners, coming up to them.
        assert!(stop.middle.x.abs() > 10.0, "{stop:?}");
        assert!(stop.arriving.x * stop.middle.x < 0.0, "{stop:?}");
        assert!(
            stop.middle.z.abs() > 0.2 && stop.middle.z.abs() < 15.0,
            "{stop:?}"
        );
    }
    // A path without a surface has none.
    set(
        &mut world,
        minor,
        "Surface",
        item("TerrainPathSurface", "None"),
    );
    assert!(junctions::stop_lines(&world, minor).is_empty());
}

/// A roundabout's ring, `radius` units from its middle at the origin to
/// its line, through 16 points.
fn roundabout(world: &mut World, radius: f32, width: f32) -> InstanceId {
    let points: Vec<(f32, f32, f32)> = (0..16)
        .map(|k| {
            let angle = std::f32::consts::TAU * k as f32 / 16.0;
            (radius * angle.cos(), 0.0, radius * angle.sin())
        })
        .collect();
    let ring = road(world, &points, width, true);
    let spline = world.get(ring).unwrap().parent().unwrap();
    set(world, spline, "Closed", Value::Bool(true));
    set(world, ring, "Roundabout", Value::Bool(true));
    set(world, ring, "CenterLine", item("TerrainPathLine", "None"));
    ring
}

#[test]
fn roads_coming_into_a_roundabout_give_way_to_it_at_a_dashed_line() {
    let mut world = World::new();
    let ring = roundabout(&mut world, 40.0, 18.0);
    // Four streets, each wider than the ring, ending on its line; one
    // without a centre line, which still paints its give-way line.
    let ways = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];
    let streets: Vec<InstanceId> = ways
        .iter()
        .map(|&(x, z)| {
            road(
                &mut world,
                &[(x * 140.0, 0.0, z * 140.0), (x * 40.0, 0.0, z * 40.0)],
                22.0,
                true,
            )
        })
        .collect();
    set(
        &mut world,
        streets[3],
        "CenterLine",
        item("TerrainPathLine", "None"),
    );
    let circle = paved(&world, ring);
    for &street in &streets {
        assert!(circle.outranks(&paved(&world, street)));
    }
    // The ring carries round without stopping.
    assert!(junctions::stop_lines(&world, ring).is_empty());
    let mut generators = Generators::default();
    let assets = Assets::new(std::env::temp_dir());
    assert!(generators.update(&mut world, &assets).is_empty());
    for (&street, &(x, z)) in streets.iter().zip(&ways) {
        let stops = junctions::stop_lines(&world, street);
        assert_eq!(stops.len(), 1, "{stops:?}");
        let stop = stops[0];
        assert!(stop.gives_way && stop.roundabout, "{stop:?}");
        // Coming in towards the middle, outside the ring's outer edge.
        let inward = glam::Vec2::new(-x, -z);
        assert!(stop.arriving.distance(inward) < 1e-3, "{stop:?}");
        let out = glam::Vec2::new(stop.middle.x, stop.middle.z).dot(-inward);
        assert!(out > 40.0 + 9.0 && out < 40.0 + 9.0 + 6.0, "{out} {stop:?}");
        // Painted as two rows of dashes: the paint's corners near the line
        // stand in more than two places across the lanes, and two rows
        // deep.
        let near: Vec<Vec3> = corners_of(&world, &assets, street, "WhiteLines")
            .into_iter()
            .filter(|p| {
                let along = glam::Vec2::new(p.x, p.z).dot(-inward);
                (along - out).abs() < 3.0
            })
            .collect();
        let across = |p: &Vec3| glam::Vec2::new(p.x, p.z).dot(glam::Vec2::new(-z, x));
        let mut places: Vec<i32> = near
            .iter()
            .map(|p| (across(p) * 20.0).round() as i32)
            .collect();
        places.sort_unstable();
        places.dedup();
        assert!(places.len() >= 8, "{places:?}");
        let mut rows: Vec<i32> = near
            .iter()
            .map(|p| (glam::Vec2::new(p.x, p.z).dot(-inward) * 20.0).round() as i32)
            .collect();
        rows.sort_unstable();
        rows.dedup();
        assert_eq!(rows.len(), 4, "{rows:?}");
        // Its curbs stop at the ring's edge on both sides: the corner
        // between two streets coming in beside each other isn't taken
        // for one across the ring, in its middle.
        let curbs = corners_of(&world, &assets, street, "Curbs");
        assert!(!curbs.is_empty());
        let inside = curbs
            .iter()
            .find(|p| glam::Vec2::new(p.x, p.z).length() < 40.0 + 9.0 - 4.0);
        assert!(inside.is_none(), "{inside:?}");
    }
    // The ring keeps its outer curb between them (one street comes in
    // across where its line starts and ends), and cuts it where each
    // comes in.
    let curbs = corners_of(&world, &assets, ring, "Curbs");
    let outer_at = |degrees: f32| {
        let way = glam::Vec2::from_angle(degrees.to_radians());
        curbs.iter().any(|p| {
            let at = glam::Vec2::new(p.x, p.z);
            at.length() > 40.0 + 9.0 && at.normalize().dot(way) > 0.999
        })
    };
    for between in [45.0, 135.0, 225.0, 315.0, 38.0, 322.0] {
        assert!(outer_at(between), "{between}");
    }
    for coming_in in [0.0, 90.0, 180.0, 270.0] {
        assert!(!outer_at(coming_in), "{coming_in}");
    }
}

/// Every corner of `path`'s pieces named `name`, in world units.
pub(crate) fn corners_of(
    world: &World,
    assets: &Assets,
    path: InstanceId,
    name: &str,
) -> Vec<Vec3> {
    let mut out = Vec::new();
    for &child in world.get(path).unwrap().children() {
        let part = world.get(child).unwrap();
        if part.name() != name {
            continue;
        }
        let Some(Value::String(mesh)) = part.property("MeshId") else {
            continue;
        };
        let model = assets.model_blocking(mesh).unwrap();
        let vector = |n: &str| {
            let v = part.property(n).and_then(Value::as_vector3).unwrap();
            Vec3::new(v.x, v.y, v.z)
        };
        let (at, size) = (vector("Position"), vector("Size"));
        for primitive in &model.primitives {
            out.extend(
                primitive
                    .positions
                    .iter()
                    .map(|&p| Vec3::from(p) * size + at),
            );
        }
    }
    out
}

/// The corners of `path`'s pieces called `name` on faces that look up.
fn top_corners_of(world: &World, assets: &Assets, path: InstanceId, name: &str) -> Vec<Vec3> {
    let mut out = Vec::new();
    for &child in world.get(path).unwrap().children() {
        let part = world.get(child).unwrap();
        if part.name() != name {
            continue;
        }
        let Some(Value::String(mesh)) = part.property("MeshId") else {
            continue;
        };
        let model = assets.model_blocking(mesh).unwrap();
        let vector = |n: &str| {
            let v = part.property(n).and_then(Value::as_vector3).unwrap();
            Vec3::new(v.x, v.y, v.z)
        };
        let (at, size) = (vector("Position"), vector("Size"));
        for primitive in &model.primitives {
            // Normals are stored in the unit box's space.
            out.extend(
                primitive
                    .positions
                    .iter()
                    .zip(&primitive.normals)
                    .filter(|(_, n)| (Vec3::from(**n) / size).normalize_or_zero().y > 0.5)
                    .map(|(&p, _)| Vec3::from(p) * size + at),
            );
        }
    }
    out
}

#[test]
fn a_corner_meets_a_sloping_road_at_its_height_all_along_its_edge() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    // A road climbing 8% along X, and a plain one bending into it from
    // the side (so one corner runs a long way along it).
    let major = road(
        &mut world,
        &[(-100.0, -8.0, 0.0), (100.0, 8.0, 0.0)],
        20.0,
        false,
    );
    let minor = road(
        &mut world,
        &[
            (-60.0, 0.0, 90.0),
            (-34.0, 0.0, 58.0),
            (-12.0, 0.0, 26.0),
            (0.0, 0.0, 0.0),
        ],
        16.0,
        false,
    );
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let line = road_line(&world, major, SPACING).unwrap();
    let major_y = |x: f32| {
        let near = line
            .iter()
            .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
            .unwrap();
        near.y
    };
    // The corners' tops along the bigger road's edge (its side the
    // smaller one comes from), each at the bigger road's height there.
    let mut tops: Vec<Vec3> = Vec::new();
    for p in corners_of(&world, &assets, minor, "Corners") {
        if (p.z - 10.0).abs() > 0.05 {
            continue;
        }
        match tops.iter_mut().find(|t| (t.x - p.x).abs() < 1e-3) {
            Some(top) if p.y > top.y => *top = p,
            Some(_) => {}
            None => tops.push(p),
        }
    }
    let reach = tops.iter().map(|t| t.x.abs()).fold(0.0_f32, f32::max);
    assert!(reach > 10.0, "a long corner: {tops:?}");
    for top in &tops {
        let want = major_y(top.x) + SURFACE_RISE;
        assert!((top.y - want).abs() < 0.05, "{top} wants {want}");
    }
}

#[test]
fn a_side_road_coming_in_at_an_angle_ends_flush_with_the_other_roads_edge() {
    // It used to sink 0.03 under the bigger road from where its middle
    // crossed the edge, so on an angled mouth one side sank before it got
    // there: a step down off the bigger road's edge.
    for curbs in [false, true] {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        road(
            &mut world,
            &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
            30.0,
            curbs,
        );
        let minor = road(
            &mut world,
            &[(-60.0, 0.0, 100.0), (0.0, 0.0, 0.0)],
            20.0,
            curbs,
        );
        let mut generators = Generators::default();
        generators.update(&mut world, &assets);
        // The bigger road's surface edge: its gutter's, with curbs.
        let edge = 15.0 - if curbs { crate::paths::GUTTER } else { 0.0 };
        let surface = corners_of(&world, &assets, minor, "Surface");
        assert!(!surface.is_empty());
        for p in &surface {
            assert!(
                p.z >= edge - 0.01,
                "curbs {curbs}: {p} is inside the bigger road"
            );
        }
        // Its top at the edge as high as the bigger road's.
        let mut at_edge = 0;
        for p in top_corners_of(&world, &assets, minor, "Surface") {
            if p.z < edge + 0.01 {
                assert!((p.y - SURFACE_RISE).abs() < 0.005, "curbs {curbs}: {p}");
                at_edge += 1;
            }
        }
        assert!(
            at_edge >= 10,
            "curbs {curbs}: {at_edge} corners along the edge"
        );
    }
}

#[test]
fn where_many_roads_meet_the_smaller_ones_share_corners_and_lay_none_inside_the_biggest() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let at = |degrees: f32| {
        let r = degrees.to_radians();
        (100.0 * r.cos(), 0.0, 100.0 * r.sin())
    };
    // Two streets crossing an avenue at one point: six legs, 60 degrees
    // apart.
    let major = road(
        &mut world,
        &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
        30.0,
        true,
    );
    set(&mut world, major, "Crosswalks", Value::Bool(true));
    let minors = [
        road(&mut world, &[at(60.0), at(240.0)], 20.0, true),
        road(&mut world, &[at(120.0), at(300.0)], 20.0, true),
    ];
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // The avenue stops for one crossing either side of them all.
    let all = Paved::all(&world, SPACING);
    let (cuts, _) = junctions::layout(&paved(&world, major), &all, |_, _| 0.0);
    assert_eq!(cuts.crossings.len(), 1, "{cuts:?}");
    let plans: Vec<Paved> = minors.iter().map(|&m| paved(&world, m)).collect();
    for (k, &minor) in minors.iter().enumerate() {
        for name in ["Curbs", "Sidewalks", "Corners"] {
            for p in corners_of(&world, &assets, minor, name) {
                // No island of curb in the middle of the avenue, where the
                // two streets cross each other.
                if name != "Corners" {
                    assert!(
                        p.z.abs() > 12.0,
                        "{name} of street {k} inside the avenue at {p}"
                    );
                }
                // And none on the other street's asphalt: between two legs
                // side by side, one corner joins them.
                let other = &plans[1 - k];
                let near = junctions::nearest(
                    &other.plan,
                    &other.along,
                    DVec2::new(f64::from(p.x), f64::from(p.z)),
                )
                .unwrap();
                if name != "Corners" {
                    assert!(
                        !near.beside
                            || near.offset.abs() > 10.0 - f64::from(crate::paths::GUTTER) - 0.2,
                        "{name} of street {k} on the other's asphalt at {p}"
                    );
                }
            }
        }
    }
    // Each corner between two neighbouring legs is laid once: the four
    // such corners (two above the avenue, two below) and none doubled.
    let between: Vec<Vec3> = minors
        .iter()
        .flat_map(|&m| corners_of(&world, &assets, m, "Curbs"))
        .filter(|p| p.x.abs() < 1.0 && p.z.abs() > 15.0 && p.z.abs() < 40.0)
        .collect();
    assert!(!between.is_empty());
    for side in [-1.0_f32, 1.0] {
        let laid: Vec<usize> = minors
            .iter()
            .map(|&m| {
                corners_of(&world, &assets, m, "Curbs")
                    .iter()
                    .filter(|p| p.x.abs() < 1.0 && p.z * side > 15.0 && p.z * side < 40.0)
                    .count()
            })
            .collect();
        assert!(
            laid.iter().filter(|&&n| n > 0).count() == 1,
            "side {side}: {laid:?}"
        );
    }
}

/// Roads 18 wide from `100` out at each of `degrees` to the middle, where
/// they all end.
fn star(world: &mut World, degrees: &[f32], width: f32) -> Vec<InstanceId> {
    degrees
        .iter()
        .map(|&d| {
            let r = d.to_radians();
            road(
                world,
                &[(100.0 * r.cos(), 0.0, 100.0 * r.sin()), (0.0, 0.0, 0.0)],
                width,
                false,
            )
        })
        .collect()
}

/// Whether the closed `outline` crosses itself.
fn folds(outline: &[DVec2]) -> bool {
    let n = outline.len();
    let crosses = |a: DVec2, b: DVec2, c: DVec2, d: DVec2| {
        let side = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
        side(a, b, c) * side(a, b, d) < -1e-9 && side(c, d, a) * side(c, d, b) < -1e-9
    };
    (0..n).any(|i| {
        (i + 2..n).filter(|&j| (j + 1) % n != i).any(|j| {
            crosses(
                outline[i],
                outline[(i + 1) % n],
                outline[j],
                outline[(j + 1) % n],
            )
        })
    })
}

#[test]
fn every_pair_of_neighbouring_arms_gets_one_corner_from_three_to_eight_arms() {
    for count in 3..=8 {
        let mut world = World::new();
        let step = 360.0 / count as f32;
        let degrees: Vec<f32> = (0..count).map(|k| 10.0 + k as f32 * step).collect();
        star(&mut world, &degrees, 18.0);
        let all = Paved::all(&world, SPACING);
        let found = crate::crossings::crossings(&all, None, |_, _, _| true);
        assert_eq!(found.len(), 1, "{count} arms: {found:?}");
        let crossing = &found[0];
        assert!(
            crossing.problems.is_empty(),
            "{count}: {:?}",
            crossing.problems
        );
        assert_eq!(crossing.arms.len(), count, "{count}");
        assert_eq!(crossing.corners.len(), count, "{count}");
        assert!(!folds(&crossing.outline), "{count}: {:?}", crossing.outline);
        // The corners never overlap: along each arm, its two corners'
        // ends lie past where its line leaves the others.
        for arm in &crossing.arms {
            for to in arm.edge_to.iter().flatten() {
                assert!((to - arm.leave) * arm.sign() >= -1e-6, "{count}: {arm:?}");
            }
        }
    }
}

#[test]
fn where_seven_roads_end_at_one_spot_no_paint_lies_on_another_road() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let degrees = [0.0, 50.0, 100.0, 150.0, 200.0, 255.0, 305.0];
    let roads = star(&mut world, &degrees, 18.0);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let all = Paved::all(&world, SPACING);
    for &id in &roads {
        for name in ["CenterLine", "WhiteLines"] {
            for p in corners_of(&world, &assets, id, name) {
                let at = DVec2::new(f64::from(p.x), f64::from(p.z));
                for other in all.iter().filter(|o| o.id != id) {
                    let Some(near) = other.near(at) else {
                        continue;
                    };
                    assert!(
                        !near.beside || near.offset.abs() > 9.0 - 0.3,
                        "{name} of a road at {p} lies on another"
                    );
                }
            }
        }
        // Every road stops, but the one it gives way to... here all are
        // alike, so every way stops.
        let stops = junctions::stop_lines(&world, id);
        assert_eq!(stops.len(), 1, "{stops:?}");
        assert!(stops[0].gives_way);
    }
}

#[test]
fn two_equal_roads_crossing_stop_every_way() {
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
    for id in [a, b] {
        let stops = junctions::stop_lines(&world, id);
        assert_eq!(stops.len(), 2, "{stops:?}");
        assert!(stops.iter().all(|s| s.gives_way), "{stops:?}");
    }
}

#[test]
fn where_the_widest_road_ends_among_others_every_way_stops() {
    // Paul's seven-way: the widest road ended there too, so it kept the
    // way and had no stop line, though nobody could go on through it.
    // Also with neighbours close together (25 and 30 degrees apart).
    let layouts: [&[(f32, f32)]; 3] = [
        &[
            (10.0, 20.0),
            (52.0, 16.0),
            (95.0, 20.0),
            (140.0, 24.0),
            (190.0, 16.0),
            (235.0, 20.0),
            (300.0, 18.0),
        ],
        &[(0.0, 24.0), (25.0, 16.0), (55.0, 16.0), (180.0, 18.0)],
        &[(90.0, 30.0), (200.0, 16.0), (230.0, 16.0), (340.0, 20.0)],
    ];
    for layout in layouts {
        let mut world = World::new();
        let roads: Vec<InstanceId> = layout
            .iter()
            .map(|&(d, width)| star(&mut world, &[d], width)[0])
            .collect();
        for (&id, (d, _)) in roads.iter().zip(layout) {
            let stops = junctions::stop_lines(&world, id);
            assert_eq!(stops.len(), 1, "road at {d} degrees: {stops:?}");
            assert!(stops[0].gives_way, "road at {d} degrees: {stops:?}");
        }
    }
}

#[test]
fn where_the_widest_road_ends_at_a_narrower_one_going_through_every_way_stops() {
    let mut world = World::new();
    let through = road(
        &mut world,
        &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
        16.0,
        false,
    );
    let ending = road(
        &mut world,
        &[(0.0, 0.0, 100.0), (0.0, 0.0, 0.0)],
        24.0,
        false,
    );
    assert_eq!(junctions::stop_lines(&world, through).len(), 2);
    assert_eq!(junctions::stop_lines(&world, ending).len(), 1);
}

#[test]
fn arms_too_close_together_are_refused_with_a_reason() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    star(&mut world, &[0.0, 15.0, 180.0], 18.0);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("too sharp for a corner")),
        "{problems:?}"
    );
}

#[test]
fn a_crossings_refusal_carries_the_road_shape_checks_reason_roads_and_spot() {
    let mut world = World::new();
    let ids = star(&mut world, &[0.0, 15.0, 180.0], 18.0);
    let all = Paved::all(&world, SPACING);
    let found = crate::crossings::crossings(&all, None, |_, _, _| true);
    assert_eq!(found.len(), 1, "{found:?}");
    let sharp: Vec<_> = found[0]
        .problems
        .iter()
        .filter(|p| matches!(p.reason, ShapeReason::SharpMeeting { .. }))
        .collect();
    assert_eq!(sharp.len(), 1, "{:?}", found[0].problems);
    let problem = sharp[0];
    let ShapeReason::SharpMeeting { angle, least } = problem.reason else {
        unreachable!()
    };
    assert!((angle - 15.0).abs() < 1.0, "{angle}");
    assert_eq!(least, crate::road_shape::SHARPEST_MEETING);
    assert_eq!(problem.roads.len(), 2, "{:?}", problem.roads);
    assert!(problem.roads.contains(&ids[0]) && problem.roads.contains(&ids[1]));
    // The spot lies out between the two roads, on the 0-15° side.
    let heading = problem.at.y.atan2(problem.at.x).to_degrees();
    assert!((0.0..15.0).contains(&heading), "{:?}", problem.at);
    assert!(problem.to_string().contains("too sharp for a corner"));
}

#[test]
fn a_road_ending_just_past_a_crossing_is_cut_back_to_its_outline() {
    // The fault in the picture: a road point just past the crossing, too
    // close for the corners there (6 round) to round off before its end.
    for past in [0.5_f32, 3.0, 5.0] {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        road(
            &mut world,
            &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
            20.0,
            false,
        );
        let stub = road(
            &mut world,
            &[(0.0, 0.0, -100.0), (0.0, 0.0, 10.0 + past)],
            20.0,
            false,
        );
        let mut generators = Generators::default();
        let problems = generators.update(&mut world, &assets);
        assert!(problems.is_empty(), "{past}: {problems:?}");
        // Nothing of the stub's lies past the far road's edge.
        for name in ["Surface", "CenterLine", "WhiteLines", "Corners"] {
            for p in corners_of(&world, &assets, stub, name) {
                assert!(p.z < 10.0 + 1e-3, "{past}: {name} at {p}");
            }
        }
    }
}

#[test]
fn cars_waiting_at_stop_lines_drip_oil_in_the_lanes_coming_in() {
    use crate::wear_decals::WearDecal;
    let metre = 1.0 / 0.35;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let (major, minor) = tee(&mut world, true);
    // The avenue, which has the way, paints its crosswalks either side of
    // the street but no stop line: nobody waits there, so no drips.
    set(&mut world, major, "Crosswalks", Value::Bool(true));
    for id in [major, minor] {
        set(&mut world, id, "Wear", Value::Number(1.0));
    }
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let all = Paved::all(&world, SPACING);
    for (id, count) in [(minor, 1), (major, 0)] {
        let (cuts, _) = junctions::layout(&paved(&world, id), &all, |_, _| 0.0);
        let line: Vec<DVec3> = road_line(&world, id, SPACING)
            .unwrap()
            .into_iter()
            .map(Vec3::as_dvec3)
            .collect();
        let settings = PathSettings::of(world.get(id).unwrap()).unwrap();
        let stops = crate::roads::stop_points(&settings, &line, &cuts);
        assert_eq!(stops.len(), count, "{stops:?}");
        if id == minor {
            // Where the street's stop line is painted, across its lanes
            // coming in.
            let (at, size) = piece(&world, minor, "WhiteLines");
            let (point, _) = stops[0];
            assert!(
                size.z < 1.0 && (at.z - point.z).abs() < 0.2,
                "{at} {size} {point}"
            );
            assert!(at.x > 0.0, "{at}");
        }
        let oil: Vec<Vec3> = world
            .get(id)
            .unwrap()
            .children()
            .iter()
            .filter_map(|&child| {
                let decal = world.get(child)?;
                let texture = decal.property("Texture").and_then(Value::as_str)?;
                (WearDecal::from_picture(texture)?.0 == WearDecal::OilStain).then(|| {
                    let v = decal
                        .property("Position")
                        .and_then(Value::as_vector3)
                        .unwrap();
                    Vec3::new(v.x, v.y, v.z)
                })
            })
            .collect();
        for (point, out) in stops {
            let across = out.cross(Vec3::Y).normalize();
            // Under the first waiting car, in a lane coming in (on the
            // left of the way out), behind the line.
            let under_car = |at: &Vec3| {
                let d = *at - point;
                let (back, side) = (d.dot(out), d.dot(across));
                (-10.0..-1.0).contains(&side) && (0.8 * metre..2.8 * metre).contains(&back)
            };
            assert!(
                oil.iter().any(under_car),
                "no drips behind {point} {out}: {oil:?}"
            );
        }
    }
}
