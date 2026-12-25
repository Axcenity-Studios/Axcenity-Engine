//! Bike lanes painted along a street.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::DVec3;

use crate::Generators;
use crate::bikeways::{self, BIKE_LANE, BUFFER, BikeLane, LEAST_TRAVEL_LANE};
use crate::paths::{GUTTER, PathSettings};
use crate::roads::{LINE_WIDTH, bike_layout, painted_lines};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A straight curbed asphalt street 300 units long and `width` across,
/// `lanes` each way, with `bike` lanes.
fn street(world: &mut World, width: f64, lanes: f64, bike: &str) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [-150.0, 150.0] {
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
    set(world, path, "Width", Value::Number(width));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(world, path, "Curbs", Value::Bool(true));
    set(world, path, "LanesEachWay", Value::Number(lanes));
    set(world, path, "BikeLanes", item("TerrainPathBikeLane", bike));
    path
}

fn settings(world: &World, path: InstanceId) -> PathSettings {
    PathSettings::of(world.get(path).unwrap()).unwrap()
}

#[test]
fn saved_roads_have_no_bike_lanes() {
    let mut world = World::new();
    let path = street(&mut world, 30.0, 1.0, "None");
    let path = settings(&world, path);
    assert_eq!(path.bike_lanes, BikeLane::None);
    assert!(!path.bike_lane_green);
    assert!(bike_layout(&path).is_none());
    for name in BikeLane::NAMES {
        assert_eq!(BikeLane::from_name(name).name(), name);
    }
}

#[test]
fn a_painted_bike_lane_is_one_and_a_half_metres_behind_a_solid_line() {
    let mut world = World::new();
    let path = street(&mut world, 30.0, 1.0, "Painted");
    let path = settings(&world, path);
    let lay = bike_layout(&path).expect("room for bike lanes");
    let lip = 15.0 - f64::from(GUTTER);
    assert!((lay.outer - lip).abs() < 1e-9);
    assert!((lay.inner - (lip - BIKE_LANE)).abs() < 1e-9);
    assert_eq!(lay.travel, lay.inner);
    // Its solid line is the lane's own paint, not the road's: the road's
    // lines stop at the travel lanes.
    assert!(
        painted_lines(&path)
            .iter()
            .all(|l| l.0.abs() < lay.inner - LINE_WIDTH)
    );
    let run = [DVec3::ZERO, DVec3::new(100.0, 0.0, 0.0)];
    let body = bikeways::marks(&path, lay, &run, [false, false], false, 0.1);
    let on_line = |p: &&[f32; 3]| (f64::from(p[2]) - lay.inner).abs() <= LINE_WIDTH / 2.0 + 1e-4;
    let line: Vec<f64> = body
        .positions
        .iter()
        .filter(on_line)
        .map(|p| f64::from(p[0]))
        .collect();
    assert!(line.iter().any(|&x| x < 0.1) && line.iter().any(|&x| x > 99.9));
    // Flat on the road: every corner at the paint's top.
    assert!(
        body.positions
            .iter()
            .all(|p| (f64::from(p[1]) - 0.1).abs() < 0.02)
    );
}

#[test]
fn before_a_junction_the_lines_are_dotted_and_the_buffer_bare() {
    let mut world = World::new();
    let path = street(&mut world, 60.0, 1.0, "Buffered");
    let path = settings(&world, path);
    let lay = bike_layout(&path).unwrap();
    let run = [DVec3::ZERO, DVec3::new(200.0, 0.0, 0.0)];
    // The right side's riders go towards the run's end, where a junction
    // cuts it.
    let body = bikeways::marks(&path, lay, &run, [false, true], false, 0.1);
    let approach = 200.0 - 15.0 / 0.35;
    let near = |x: f64, z: f64| {
        body.positions.iter().any(|p| {
            (f64::from(p[0]) - x).abs() < 0.3 && (f64::from(p[2]) - z).abs() < LINE_WIDTH / 2.0
        })
    };
    // The inner line is solid up to the approach, then has gaps.
    assert!(near(approach - 20.0, lay.inner));
    let gaps = (0..40)
        .map(|k| approach + 1.0 + k as f64)
        .filter(|&x| x < 199.0 && !near(x, lay.inner))
        .count();
    assert!(gaps > 10, "{gaps}");
    // No hatching in the approach: no triangle's middle lies in the
    // buffer's middle there.
    let middle = (lay.travel + lay.inner) / 2.0;
    let hatch: Vec<f64> = body
        .indices
        .chunks(3)
        .map(|t| {
            let c = |k: usize| body.positions[t[k] as usize];
            let (a, b, d) = (c(0), c(1), c(2));
            DVec3::new(
                f64::from(a[0] + b[0] + d[0]) / 3.0,
                0.0,
                f64::from(a[2] + b[2] + d[2]) / 3.0,
            )
        })
        .filter(|m| (m.z - middle).abs() < 0.3)
        .map(|m| m.x)
        .collect();
    assert!(hatch.iter().any(|&x| x < approach));
    assert!(hatch.iter().all(|&x| x < approach), "{hatch:?}");
}

#[test]
fn through_a_junction_the_lane_is_dotted_with_dashes_of_green() {
    let mut world = World::new();
    let id = street(&mut world, 30.0, 1.0, "Painted");
    set(&mut world, id, "BikeLaneGreen", Value::Bool(true));
    let path = settings(&world, id);
    assert!(path.bike_lane_junctions);
    let lay = bike_layout(&path).unwrap();
    let run = [DVec3::ZERO, DVec3::new(30.0, 0.0, 0.0)];
    let (white, green) = bikeways::through(&path, lay, &run, false, 0.1);
    assert!(!white.indices.is_empty() && !green.indices.is_empty());
    // The green stays inside the lane's lines.
    assert!(green.positions.iter().all(|p| {
        let z = f64::from(p[2]);
        z > lay.inner && z < lay.outer
    }));
    set(&mut world, id, "BikeLaneJunctions", Value::Bool(false));
    let off = settings(&world, id);
    let (white, green) = bikeways::through(&off, lay, &run, false, 0.1);
    assert!(white.indices.is_empty() && green.indices.is_empty());
}

#[test]
fn travel_lanes_share_out_what_a_buffered_bike_lane_leaves() {
    let mut world = World::new();
    let path = street(&mut world, 60.0, 2.0, "Buffered");
    let path = settings(&world, path);
    let lay = bike_layout(&path).unwrap();
    assert!((lay.inner - lay.travel - BUFFER).abs() < 1e-9);
    let lines = painted_lines(&path);
    // The lane divider is halfway to the buffer's inner line.
    let divider = lines.iter().find(|l| l.1 && l.0 > 1.0).unwrap().0;
    assert!((divider - lay.travel / 2.0).abs() < 1e-9, "{divider}");
}

#[test]
fn a_buffers_separators_stand_in_its_middle_and_stop_short_of_a_junction() {
    use crate::bikeways::{Separator, separators};
    let mut world = World::new();
    let id = street(&mut world, 60.0, 1.0, "Buffered");
    let run = [DVec3::ZERO, DVec3::new(200.0, 0.0, 0.0)];
    for name in Separator::NAMES {
        assert_eq!(Separator::from_name(name).name(), name);
    }
    // Saved roads have none, and neither does a lane with no buffer.
    let path = settings(&world, id);
    assert_eq!(path.bike_separator, Separator::None);
    let lay = bike_layout(&path).unwrap();
    assert!(separators(&path, lay, &run, [false, true], false, 0.1).is_empty());
    let mut painted = path.clone();
    painted.bike_lanes = BikeLane::Painted;
    painted.bike_separator = Separator::FlexPosts;
    let painted_lay = bike_layout(&painted).unwrap();
    assert!(separators(&painted, painted_lay, &run, [false, true], false, 0.1).is_empty());
    let approach = 200.0 - 15.0 / 0.35;
    let middle = (lay.travel + lay.inner) / 2.0;
    for (kind, names, collides) in [
        (
            "FlexPosts",
            &[
                "BikeSeparatorPosts",
                "BikeSeparatorBands",
                "BikeSeparatorBases",
                "BikeSeparatorCaps",
            ][..],
            false,
        ),
        ("Armadillos", &["Armadillos", "ArmadilloStripes"][..], true),
        (
            "CurbBlocks",
            &["CurbBlocks", "CurbBlockReflectors"][..],
            true,
        ),
    ] {
        set(
            &mut world,
            id,
            "BikeLaneSeparator",
            item("TerrainPathBikeSeparator", kind),
        );
        let path = settings(&world, id);
        let pieces = separators(&path, lay, &run, [false, true], false, 0.1);
        let got: Vec<&str> = pieces.iter().map(|p| p.name).collect();
        assert_eq!(got, names, "{kind}");
        // The first piece is what cars meet: only the posts let them by.
        assert_eq!(pieces[0].collides, collides, "{kind}");
        // What shines back at headlights: the posts' bands, the
        // armadillos' inserts and the blocks' reflectors.
        assert_eq!(pieces[1].retroreflection, 1.0, "{kind}");
        for piece in &pieces {
            let xs = piece.body.positions.iter().map(|p| f64::from(p[0]));
            let (low, high) = xs.fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(x), h.max(x)));
            assert!(low > 0.0 && high < approach, "{kind} {low}..{high}");
            assert!(high > approach - 15.0, "{kind} runs down the road: {high}");
            // In the buffer, clear of both its lines, and standing on the road.
            for p in &piece.body.positions {
                let across = f64::from(p[2]);
                assert!(
                    (across.abs() - middle).abs() < (lay.inner - lay.travel).abs() / 2.0,
                    "{kind} {across}"
                );
                // (A post's rubber base is sunk 20 mm into the road.)
                assert!(
                    f64::from(p[1]) >= 0.1 - 0.021 / 0.35,
                    "{kind} under the road"
                );
            }
        }
    }
}

#[test]
fn a_road_too_narrow_for_bike_lanes_has_none_until_widened() {
    let mut world = World::new();
    let path = street(&mut world, 16.0, 1.0, "Painted");
    let narrow = settings(&world, path);
    assert!(bike_layout(&narrow).is_none());
    assert!(painted_lines(&narrow).iter().all(|l| !l.3));
    // The width the Roads panel widens it to is just enough.
    let wide = bikeways::width_for(1, true, false, false, BikeLane::Painted);
    set(&mut world, path, "Width", Value::Number(f64::from(wide)));
    let lay = bike_layout(&settings(&world, path)).unwrap();
    assert!(lay.travel >= LEAST_TRAVEL_LANE && lay.travel < LEAST_TRAVEL_LANE + 1.0);
}

#[test]
fn symbols_lie_in_the_lane_facing_its_riders() {
    let mut world = World::new();
    let path = street(&mut world, 60.0, 1.0, "Buffered");
    let path = settings(&world, path);
    let lay = bike_layout(&path).unwrap();
    let run = [DVec3::ZERO, DVec3::new(300.0, 0.0, 0.0)];
    for left in [false, true] {
        let body = bikeways::marks(&path, lay, &run, [false, false], left, 0.1);
        let out = |p: &[f32; 3]| f64::from(p[2]) * if left { -1.0 } else { 1.0 };
        // Every mark is on its own side, between the travel lanes and the
        // lane's outer edge.
        assert!(
            body.positions
                .iter()
                .all(|p| out(p) > lay.travel - LINE_WIDTH && out(p) < lay.outer)
        );
        // Symbols 4 m past the start (from the rider's side) and 50 m on:
        // two on 105 m. Hatching only in the buffer.
        let along = |p: &[f32; 3]| {
            let x = f64::from(p[0]);
            if left { 300.0 - x } else { x }
        };
        let symbol: Vec<f64> = body
            .positions
            .iter()
            .filter(|p| out(p) > lay.inner + LINE_WIDTH)
            .map(along)
            .collect();
        let first = symbol.iter().copied().fold(f64::MAX, f64::min);
        let last = symbol.iter().copied().fold(f64::MIN, f64::max);
        assert!((first - 4.0 / 0.35).abs() < 0.5, "{first}");
        assert!(last < 300.0 - 4.0 / 0.35 && last > 50.0 / 0.35, "{last}");
        assert!(
            body.positions
                .iter()
                .any(|p| out(p) < lay.inner - LINE_WIDTH)
        );
        // The arrow is ahead of the bicycle, the way riders go: the
        // farthest symbol point is in the lane's middle (its tip).
        let tip = body
            .positions
            .iter()
            .filter(|p| out(p) > lay.inner + LINE_WIDTH && along(p) < 100.0)
            .max_by(|a, b| along(a).total_cmp(&along(b)))
            .unwrap();
        assert!((out(tip) - (lay.inner + lay.outer) / 2.0).abs() < 0.1);
    }
}

#[test]
fn green_bike_lanes_are_their_own_painted_piece() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = street(&mut world, 30.0, 1.0, "Painted");
    set(&mut world, path, "BikeLaneGreen", Value::Bool(true));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<String> = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap().name().to_owned())
        .collect();
    assert!(names.iter().any(|n| n == "BikeLanePaint"), "{names:?}");
    assert!(names.iter().any(|n| n == "BikeLaneMarks"), "{names:?}");
    // The green and the marks on it are worn paint, flat: the marks'
    // tops a millimetre or two over the green's.
    let piece = |name: &str| {
        let id = *world
            .get(path)
            .unwrap()
            .children()
            .iter()
            .find(|&&id| world.get(id).unwrap().name() == name)
            .unwrap();
        let variant = world.get(id).unwrap().property("MaterialVariant").cloned();
        assert_eq!(
            variant,
            Some(Value::String(crate::roads::PAINT_MATERIAL.to_owned())),
            "{name}"
        );
        let Some(Value::String(mesh)) = world.get(id).unwrap().property("MeshId").cloned() else {
            panic!("{name} has no mesh");
        };
        let at = world
            .get(id)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        let size = world
            .get(id)
            .unwrap()
            .property("Size")
            .and_then(Value::as_vector3)
            .unwrap();
        let model = assets.model_blocking(&mesh).unwrap();
        model
            .primitives
            .iter()
            .flat_map(|p| p.positions.iter())
            .map(|q| at.y + q[1] * size.y)
            .fold(f32::MIN, f32::max)
    };
    let (green, marks) = (piece("BikeLanePaint"), piece("BikeLaneMarks"));
    assert!(marks > green && marks - green < 0.012, "{green} {marks}");
}
