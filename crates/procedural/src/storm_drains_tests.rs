//! Storm drains in a street's curbs (`storm_drains.rs`).

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::{DVec3, Vec3};

use crate::Generators;
use crate::junctions::Cuts;
use crate::paths::{PathPreset, PathSettings};
use crate::storm_drains::{Drain, LENGTH, SPACING, places};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A Spline through `points` with a TerrainPath in it, set up as a Street.
fn street(world: &mut World, points: &[(f32, f32, f32)]) -> InstanceId {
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
    for (name, value) in PathPreset::Street.properties() {
        set(world, path, name, value);
    }
    path
}

fn made(world: &World, path: InstanceId) -> Vec<(String, InstanceId)> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| (world.get(id).unwrap().name().to_owned(), id))
        .collect()
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vec3 {
    let v = world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap();
    Vec3::new(v.x, v.y, v.z)
}

/// Every corner, in world units, of `path`'s pieces called `name`.
fn corners(world: &World, assets: &Assets, path: InstanceId, name: &str) -> Vec<Vec3> {
    let mut out = Vec::new();
    for (_, id) in made(world, path).into_iter().filter(|(n, _)| n == name) {
        let part = world.get(id).unwrap();
        let mesh = part.property("MeshId").and_then(Value::as_str).unwrap();
        let model = assets.model_blocking(mesh).unwrap();
        let (at, size) = (vector(world, id, "Position"), vector(world, id, "Size"));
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

fn settings(world: &World, path: InstanceId) -> PathSettings {
    PathSettings::of(world.get(path).unwrap()).unwrap()
}

#[test]
fn a_sloping_street_drains_at_its_low_end_and_every_ninety_metres() {
    let line = [DVec3::new(0.0, 0.0, 0.0), DVec3::new(600.0, 12.0, 0.0)];
    let mut world = World::new();
    let path = street(&mut world, &[(0.0, 0.0, 0.0), (600.0, 12.0, 0.0)]);
    let drains = places(&settings(&world, path), &line, false, &Cuts::default(), &[]);
    for side in 0..2 {
        let mine: Vec<f64> = drains
            .iter()
            .filter(|d| d.side == side)
            .map(|d| d.along)
            .collect();
        // The low end first, 8 units (an open end) and half a drain in.
        assert!((mine[0] - (8.0 + LENGTH / 2.0)).abs() < 1e-6, "{mine:?}");
        // No more than a spacing apart, nor from the high end.
        for pair in mine.windows(2) {
            assert!(pair[1] - pair[0] <= SPACING + 1e-6, "{mine:?}");
        }
        assert!(600.0 - mine.last().unwrap() <= SPACING + 8.0, "{mine:?}");
        assert_eq!(mine.len(), 3, "{mine:?}");
    }
}

#[test]
fn a_street_drains_at_its_dip_and_where_it_lies_level_at_both_ends() {
    let mut world = World::new();
    let path = street(&mut world, &[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)]);
    let path = settings(&world, path);
    // Down into a dip at 150 and up again: one at the dip each side, none
    // at the high ends.
    let dip = [
        DVec3::new(0.0, 4.0, 0.0),
        DVec3::new(150.0, 0.0, 0.0),
        DVec3::new(300.0, 4.0, 0.0),
    ];
    let drains = places(&path, &dip, false, &Cuts::default(), &[]);
    assert_eq!(drains.len(), 2, "{drains:?}");
    assert!(
        drains.iter().all(|d| (d.along - 150.0).abs() < 2.5),
        "{drains:?}"
    );
    // Level: at both ends.
    let level = [DVec3::new(0.0, 0.0, 0.0), DVec3::new(100.0, 0.0, 0.0)];
    let drains = places(&path, &level, false, &Cuts::default(), &[]);
    assert_eq!(drains.len(), 4, "{drains:?}");
    // Before a junction's corner (a cut in the curb), 4 units short of it.
    let cuts = Cuts {
        kerb: [vec![(60.0, 100.0)], vec![(60.0, 100.0)]],
        ..Cuts::default()
    };
    let drains = places(&path, &level, false, &cuts, &[]);
    assert!(
        drains
            .iter()
            .any(|d| d.side == 0 && (d.along - (60.0 - 4.0 - LENGTH / 2.0)).abs() < 1e-6),
        "{drains:?}"
    );
    assert!(drains.iter().all(|d| d.along < 60.0), "{drains:?}");
}

#[test]
fn a_storm_drain_opens_the_curb_with_a_curb_box_and_a_grate_in_the_gutter() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = street(&mut world, &[(-100.0, 0.0, 0.0), (100.0, 4.0, 0.0)]);
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let names: Vec<String> = made(&world, path).into_iter().map(|(n, _)| n).collect();
    for look in [
        "StormDrainCurbBoxes",
        "StormDrainBoxTops",
        "StormDrains",
        "StormDrainTops",
        "StormDrainThroats",
        "StormDrainJoints",
        "StormDrainDirt",
    ] {
        assert!(names.iter().any(|n| n == look), "{look} in {names:?}");
    }
    let path_settings = settings(&world, path);
    let face = path_settings.width / 2.0;
    let gutter = crate::paths::GUTTER;
    // The low end's drain on the right (+Z going +X), near the start.
    let right_boxes: Vec<Vec3> = corners(&world, &assets, path, "StormDrainCurbBoxes")
        .into_iter()
        .filter(|p| p.z > 0.0 && p.x < -80.0)
        .collect();
    assert!(!right_boxes.is_empty(), "a drain at the low end");
    let (low, high) = right_boxes
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
    assert!((high - low - LENGTH as f32).abs() < 0.05, "{low} {high}");
    let middle_x = (low + high) / 2.0;
    let near = |p: &Vec3| (p.x - middle_x).abs() < 0.4 && p.z > 0.0;
    // The curb is left out over the throat: no curb corner there.
    let curbs = corners(&world, &assets, path, "Curbs");
    assert!(!curbs.is_empty());
    assert!(!curbs.iter().any(near), "curb over the drain");
    // The curb box stands where the curb was, its top the curb's.
    let boxes = right_boxes;
    let top = boxes.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let curb_top = crate::paths::SURFACE_RISE + path_settings.curb_height;
    let rise = (middle_x + 100.0) * 4.0 / 200.0;
    // A little proud of the curb (6 mm, and the slope across the box).
    let over = top - rise - curb_top;
    assert!(over > 0.0 && over < 0.04 + 0.02, "{top} {rise} {curb_top}");
    // Its hood overhangs the grate by 25 mm, no more.
    let overhang = 25.0 / 350.0;
    assert!(
        boxes.iter().all(|p| p.z >= face - overhang - 1e-3),
        "box in the road"
    );
    // Its throat: open from the gutter up under the hood, the hood's
    // front starting 110 mm (0.314 units) over the flow line.
    let flow = crate::paths::SURFACE_RISE - crate::paths::GUTTER_FALL;
    let rise_at = |p: &Vec3| (p.x + 100.0) * 4.0 / 200.0;
    assert!(
        boxes.iter().any(|p| {
            let up = p.y - rise_at(p) - flow;
            (p.z - (face - overhang)).abs() < 1e-3 && (up - 0.314).abs() < 0.005
        }),
        "a throat under the hood"
    );
    // The grate over the whole gutter pan, a few millimetres proud of it
    // (its frame's rim and letters a few more).
    let tops: Vec<Vec3> = corners(&world, &assets, path, "StormDrainTops")
        .into_iter()
        .filter(near)
        .collect();
    assert!(!tops.is_empty());
    assert!(
        tops.iter()
            .all(|p| p.z >= face - gutter - 1e-3 && p.z <= face + 1e-3)
    );
    assert!(tops.iter().any(|p| p.z < face - gutter + 0.05));
    let highest = tops
        .iter()
        .map(|p| p.y - rise_at(p))
        .fold(f32::MIN, f32::max);
    assert!(
        highest > crate::paths::SURFACE_RISE && highest < crate::paths::SURFACE_RISE + 0.03,
        "{highest}"
    );
    // The slots' walls are lit near the top and dark down to the basin's
    // floor, which lies just under the pan (following its fall), over
    // the ground Apply lays there, so no grass or dirt shows through
    // (2026-12-29).
    let slot_walls = corners(&world, &assets, path, "StormDrainThroats")
        .into_iter()
        .filter(|p| near(p) && p.z < face - 0.05 && p.z > face - gutter + 0.05)
        .map(|p| (p.z, p.y - rise_at(&p)))
        .collect::<Vec<_>>();
    let pan = |z: f32| {
        let top = crate::paths::SURFACE_RISE;
        top + (flow - top) * ((z - (face - gutter)) / gutter).clamp(0.0, 1.0)
    };
    let floor = |z: f32| pan(z) - 5.0 / 350.0;
    assert!(
        slot_walls
            .iter()
            .any(|&(z, y)| (y - floor(z)).abs() < 0.002)
    );
    assert!(slot_walls.iter().all(|&(z, y)| y > floor(z) - 0.002));
    assert!(slot_walls.iter().all(|&(z, _)| floor(z) > flow - 0.02));
    assert!(
        slot_walls
            .iter()
            .any(|&(z, y)| y > floor(z) + 0.002 && y < pan(z))
    );
    // The grate doesn't collide; the curb box does.
    for (name, collides) in [("StormDrainTops", false), ("StormDrainCurbBoxes", true)] {
        let (_, id) = made(&world, path)
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap();
        assert_eq!(
            world.get(id).unwrap().property("CanCollide"),
            Some(&Value::Bool(collides)),
            "{name}"
        );
    }

    // A country road (no curbs), or a street with StormDrains off, has none.
    for (name, value) in PathPreset::Road.properties() {
        set(&mut world, path, name, value);
    }
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(
        made(&world, path)
            .iter()
            .all(|(n, _)| !n.starts_with("StormDrain"))
    );
    for (name, value) in PathPreset::Street.properties() {
        set(&mut world, path, name, value);
    }
    set(&mut world, path, "StormDrains", Value::Bool(false));
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(
        made(&world, path)
            .iter()
            .all(|(n, _)| !n.starts_with("StormDrain"))
    );
    // Without drains the curb runs through: no end of it there.
    let curbs = corners(&world, &assets, path, "Curbs");
    assert!(!curbs.is_empty());
    assert!(
        !curbs
            .iter()
            .any(|p| (p.x - middle_x).abs() < 3.0 && p.z > 0.0)
    );
}

#[test]
fn drains_are_listed_right_side_first_and_their_spans_are_a_drain_long() {
    let spans = crate::storm_drains::spans(&[
        Drain {
            along: 10.0,
            side: 0,
        },
        Drain {
            along: 20.0,
            side: 1,
        },
    ]);
    assert_eq!(spans[0], vec![(10.0 - LENGTH / 2.0, 10.0 + LENGTH / 2.0)]);
    assert_eq!(spans[1], vec![(20.0 - LENGTH / 2.0, 20.0 + LENGTH / 2.0)]);
}

#[test]
fn one_storm_drain_is_a_few_thousand_triangles() {
    let mut world = World::new();
    let path = street(&mut world, &[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0)]);
    let settings = settings(&world, path);
    let line = [DVec3::ZERO, DVec3::new(100.0, 0.0, 0.0)];
    let one = [Drain {
        along: 50.0,
        side: 0,
    }];
    let triangles: usize = crate::storm_drains::pieces(&settings, &line, &one)
        .iter()
        .map(|piece| piece.body.indices.len() / 3)
        .sum();
    assert!(
        (2_000..16_000).contains(&triangles),
        "{triangles} triangles"
    );
}
