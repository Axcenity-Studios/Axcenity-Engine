//! A beginner's town block (the elevated roads thread's walk, 2026-12-30):
//! where streets and roads meet, crosswalks only where a sidewalk carries
//! on at both ends, no stop line inside a crosswalk, and a sidewalk that
//! runs off the ground says so.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::Vec3;

use crate::Generators;
use crate::paths::PathPreset;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A Spline through `points` with a TerrainPath set up as `preset`.
pub(crate) fn path(
    world: &mut World,
    preset: PathPreset,
    points: &[(f32, f32, f32)],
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
    for (name, value) in preset.properties() {
        set(world, path, name, value);
    }
    world.set_name(path, format!("{preset:?}")).unwrap();
    path
}

/// The corners of `path`'s pieces called `name`, in the world.
pub(crate) fn corners(world: &World, assets: &Assets, path: InstanceId, name: &str) -> Vec<Vec3> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .filter(|part| part.name() == name)
        .flat_map(|part| {
            let size = crate::v3(part.property("Size").unwrap().as_vector3().unwrap());
            let at = crate::v3(part.property("Position").unwrap().as_vector3().unwrap());
            let mesh = part
                .property("MeshId")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned();
            let model = assets.model_blocking(&mesh).unwrap();
            model
                .primitives
                .iter()
                .flat_map(|p| p.positions.clone())
                .map(|p| Vec3::from(p) * size + at)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The stretches along X (from, to) that `path`'s pieces called `name`
/// cover, each run of them at least `gap` apart its own.
fn runs_along_x(
    world: &World,
    assets: &Assets,
    path: InstanceId,
    name: &str,
    gap: f32,
) -> Vec<(f32, f32)> {
    let mut xs: Vec<f32> = corners(world, assets, path, name)
        .iter()
        .map(|p| p.x)
        .collect();
    xs.sort_by(f32::total_cmp);
    let mut runs: Vec<(f32, f32)> = Vec::new();
    for x in xs {
        match runs.last_mut() {
            Some(run) if x - run.1 < gap => run.1 = x,
            _ => runs.push((x, x)),
        }
    }
    runs
}

/// The south street of the walk's town block (-230 to -30 along X), and
/// what meets it: two Roads ending on it from either side at -130, and a
/// Street ending on it from -Z at -60 and (moved) at -185.
fn town_block(world: &mut World) -> (InstanceId, [InstanceId; 2], [InstanceId; 2]) {
    let street = path(
        world,
        PathPreset::Street,
        &[(-230.0, 0.0, 0.0), (-30.0, 0.0, 0.0)],
    );
    let roads = [
        path(
            world,
            PathPreset::Road,
            &[(-130.0, 0.0, -110.0), (-130.0, 0.0, 0.0)],
        ),
        path(
            world,
            PathPreset::Road,
            &[(-130.0, 0.0, 0.0), (-130.0, 0.0, 90.0)],
        ),
    ];
    let stubs = [
        path(
            world,
            PathPreset::Street,
            &[(-60.0, 0.0, -30.0), (-60.0, 0.0, 0.0)],
        ),
        path(
            world,
            PathPreset::Street,
            &[(-200.0, 0.0, -30.0), (-185.0, 0.0, 12.0)],
        ),
    ];
    (street, roads, stubs)
}

#[test]
fn a_street_has_a_crosswalk_each_side_of_a_road_meeting_it_and_the_road_none() {
    // A Road has no sidewalks, so nothing crosses it; the Street's
    // sidewalks carry on past the Road's mouth either side, so a
    // crosswalk crosses the Street each side of it (the coordinator's
    // rule, 2026-12-30: a crosswalk only where a sidewalk carries on at
    // both its ends).
    for degrees in [90.0_f32, 60.0, 45.0, 30.0] {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        let street = path(
            &mut world,
            PathPreset::Street,
            &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
        );
        let (sin, cos) = degrees.to_radians().sin_cos();
        let road = path(
            &mut world,
            PathPreset::Road,
            &[(100.0 * cos, 0.0, 100.0 * sin), (0.0, 0.0, 0.0)],
        );
        // Kept, as it keeps the models it made.
        let mut generators = Generators::default();
        let problems = generators.update(&mut world, &assets);
        assert!(problems.is_empty(), "{problems:?}");
        let walks = runs_along_x(&world, &assets, street, "Crosswalks", 10.0);
        assert_eq!(walks.len(), 2, "at {degrees}°: {walks:?}");
        // Either side of where the Road meets the Street's middle line.
        assert!(
            walks[0].1 < 0.0 && walks[1].0 > 0.0,
            "at {degrees}°: {walks:?}"
        );
        assert!(
            corners(&world, &assets, road, "Crosswalks").is_empty(),
            "at {degrees}°"
        );
    }
}

#[test]
fn a_road_with_the_way_paints_its_crosswalks_but_no_stop_line_and_no_stub_of_centre_line() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let (street, roads, _) = town_block(&mut world);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // Where the Roads meet it the Street has the way: its crosswalks
    // either side, no stop line near them (a stop line means someone must
    // stop); the Roads, giving way, stop.
    let walks = runs_along_x(&world, &assets, street, "Crosswalks", 10.0);
    let near_roads: Vec<_> = walks
        .iter()
        .filter(|w| (w.0 + w.1) / 2.0 > -170.0 && (w.0 + w.1) / 2.0 < -90.0)
        .collect();
    assert_eq!(near_roads.len(), 2, "{walks:?}");
    let stops = runs_along_x(&world, &assets, street, "WhiteLines", 3.0);
    for stop in &stops {
        let middle = (stop.0 + stop.1) / 2.0;
        assert!(
            // Where the Roads' junction's stop lines stood (by its
            // crosswalks at -156 and -104).
            !(-162.0..-98.0).contains(&middle),
            "a stop line at {middle} where the Street has the way: {stops:?}"
        );
    }
    for road in roads {
        let lines: Vec<f32> = corners(&world, &assets, road, "WhiteLines")
            .iter()
            .map(|p| p.z.abs())
            .collect();
        assert!(
            lines.iter().any(|z| *z > 10.0 && *z < 30.0),
            "the Road gives way and stops: {lines:?}"
        );
    }
    // Where streets as big as each other meet (every way stops) the
    // stop lines stay, each outside its own crosswalk.
    for stop in &stops {
        let middle = (stop.0 + stop.1) / 2.0;
        assert!(
            walks
                .iter()
                .all(|w| middle < w.0 - 1.0 || middle > w.1 + 1.0),
            "a stop line at {middle} inside a crosswalk {walks:?}"
        );
    }
    assert!(
        stops.iter().any(|s| ((s.0 + s.1) / 2.0 + 87.0).abs() < 2.0),
        "{stops:?}"
    );
    // No centre line shorter than a car between two junctions' paint.
    for run in runs_along_x(&world, &assets, street, "CenterLine", 0.6) {
        assert!(
            run.1 - run.0 >= 5.0 / 0.35 - 0.5,
            "a centre line stub {run:?}"
        );
    }
}

/// A 256-unit flat terrain round the origin, 10 high.
fn flat_land(world: &mut World) -> InstanceId {
    let workspace = world.workspace();
    let land = world.create(ClassName::Terrain).unwrap();
    world.set_parent(land, Some(workspace)).unwrap();
    set(world, land, "Position", Value::Vector3(Vector3::default()));
    set(
        world,
        land,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    let data = axcenity_core::TerrainData::flat(257, 257, 0.1).unwrap();
    world.set_terrain(land, std::sync::Arc::new(data));
    land
}

#[test]
fn a_sidewalk_running_out_past_the_edge_of_the_ground_says_so() {
    // Along the terrain's middle, and along its edge (128 out) with its
    // sidewalk hanging over nothing.
    for (z, says) in [(0.0_f32, false), (120.0, true), (-118.0, true)] {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        flat_land(&mut world);
        path(
            &mut world,
            PathPreset::Street,
            &[(-100.0, 10.0, z), (100.0, 10.0, z)],
        );
        let mut generators = Generators::default();
        let problems = generators.update(&mut world, &assets);
        let said = problems
            .iter()
            .any(|p| p.contains("The sidewalk of `Street` runs past the edge of the ground"));
        assert_eq!(said, says, "street at z {z}: {problems:?}");
    }
    // A Road (no sidewalk) half off the edge says its side does.
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    flat_land(&mut world);
    path(
        &mut world,
        PathPreset::Road,
        &[(-100.0, 10.0, 124.0), (100.0, 10.0, 124.0)],
    );
    let problems = Generators::default().update(&mut world, &assets);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("The side of `Road` runs past the edge of the ground")),
        "{problems:?}"
    );
    // With no terrain at all (a street on a baseplate, or on nothing) it
    // says nothing.
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    path(
        &mut world,
        PathPreset::Street,
        &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)],
    );
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
}
