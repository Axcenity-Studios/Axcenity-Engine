//! Two railways crossing at the same level (`rail_crossings`): Paul's
//! single track across a double one (2026-12-30) is a diamond, its bed
//! stopping at the double's, both tracks' rails gapped where they cross,
//! long timbers under it, the rails level; a crossing too shallow for a
//! diamond, or one passing over the other, is left alone.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use glam::{DVec2, Vec3};

use crate::Generators;
use crate::paths::{PathPreset, PathSettings, road_line};
use crate::rail;
use crate::rail_crossings::{self, Crossed, SHALLOWEST, crosses};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A TerrainPath through `points` (x, y, z), set up as `preset`, held up
/// by `elevation` between them.
fn railway(
    world: &mut World,
    preset: PathPreset,
    elevation: &str,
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
        set(
            world,
            point,
            "Elevation",
            Value::EnumItem(EnumItem {
                enum_name: "RoadElevation".to_owned(),
                item: elevation.to_owned(),
            }),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in preset.properties() {
        set(world, path, name, value);
    }
    path
}

fn settings(world: &World, id: InstanceId) -> PathSettings {
    PathSettings::of(world.get(id).unwrap()).unwrap()
}

fn line(world: &World, id: InstanceId) -> Vec<Vec3> {
    road_line(world, id, crate::roads::SPACING).unwrap()
}

fn crossed(world: &World, id: InstanceId) -> Crossed {
    rail_crossings::crossed(world, id, &settings(world, id), &line(world, id), |other| {
        road_line(world, other, crate::roads::SPACING)
    })
}

fn plan(line: &[Vec3]) -> Vec<DVec2> {
    line.iter()
        .map(|p| DVec2::new(f64::from(p.x), f64::from(p.z)))
        .collect()
}

/// A double track along X and a single one across it at about 70°, the
/// single 0.6 units higher where they cross (as the ground had them).
fn paul_s_crossing(world: &mut World) -> (InstanceId, InstanceId) {
    let double = railway(
        world,
        PathPreset::DoubleTrack,
        "Ground",
        &[(-80.0, 0.0, 0.0), (80.0, 0.0, 0.0)],
    );
    let single = railway(
        world,
        PathPreset::Railway,
        "Ground",
        &[(-20.0, 0.6, -55.0), (20.0, 0.6, 55.0)],
    );
    (double, single)
}

/// Every corner, in the world, of the pieces named `name` that `path` was
/// made of.
fn corners(world: &World, assets: &Assets, path: InstanceId, name: &str) -> Vec<Vec3> {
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

#[test]
fn a_single_track_across_a_double_one_is_a_diamond() {
    let mut world = World::new();
    let (double, single) = paul_s_crossing(&mut world);
    // The double runs through; the single makes way.
    let through = crossed(&world, double);
    let crossing = crossed(&world, single);
    assert!(
        through.bed.is_empty() && through.ties.is_empty(),
        "{through:?}"
    );
    assert!(
        !through.timbers.is_empty(),
        "long timbers under the diamond"
    );
    assert_eq!(
        crossing.bed.len(),
        1,
        "its bed stops over the double's: {crossing:?}"
    );
    assert!(crossing.timbers.is_empty());
    // Each of the single's two rails crosses the double's four, and each
    // of the double's four crosses the single's two.
    assert_eq!(crossing.gaps.len(), 1);
    for side in &crossing.gaps[0] {
        assert_eq!(side.len(), 4, "{side:?}");
    }
    assert_eq!(through.gaps.len(), 2);
    for track in &through.gaps {
        for side in track {
            assert_eq!(side.len(), 2, "{side:?}");
            for &(from, to) in side {
                // A flangeway each side of the other's head, seen along
                // this rail at the crossing's angle.
                let wide = (to - from) * 0.35;
                assert!(wide > 0.15 && wide < 0.3, "{wide} m");
            }
        }
    }
    // Its line is level with the double's where they cross (the two
    // presets' rails stand the same height over their lines), and eases
    // back to its own height well away.
    let (mine, theirs) = (line(&world, single), line(&world, double));
    let cross = crosses(&plan(&mine), &plan(&theirs))[0];
    let nearest = |l: &[Vec3]| {
        let d = |p: &Vec3| DVec2::new(f64::from(p.x), f64::from(p.z)).distance(cross.at);
        l.iter().min_by(|a, b| d(a).total_cmp(&d(b))).unwrap().y
    };
    assert_eq!(
        rail::rail_top(&settings(&world, single)),
        rail::rail_top(&settings(&world, double))
    );
    assert!(
        (nearest(&mine) - nearest(&theirs)).abs() < 0.02,
        "{} {}",
        nearest(&mine),
        nearest(&theirs)
    );
    assert!((mine[0].y - 0.6).abs() < 0.01 && (mine[mine.len() - 1].y - 0.6).abs() < 0.01);
    // Coming down to it no steeper than 2%.
    for pair in mine.windows(2) {
        let run = Vec3::new(pair[1].x - pair[0].x, 0.0, pair[1].z - pair[0].z).length();
        assert!((pair[1].y - pair[0].y).abs() <= run * 0.021, "{pair:?}");
    }
}

#[test]
fn built_the_crossing_tracks_bed_lies_off_the_through_ones_and_the_rails_pass() {
    let mut world = World::new();
    let (double, single) = paul_s_crossing(&mut world);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let crest = rail::bed_crest(&settings(&world, double)) as f32;
    // No corner of the single's bed on the double's top near where they
    // cross (its sides' feet go down under the double's bed): the
    // double's own bed shows there.
    let bed = corners(&world, &assets, single, "Surface");
    assert!(!bed.is_empty());
    let top = bed.iter().fold(f32::MIN, |most, p| most.max(p.y));
    let over: Vec<&Vec3> = bed
        .iter()
        .filter(|p| p.z.abs() < crest * 0.6 && p.x.abs() < 15.0 && p.y > top - 0.3)
        .collect();
    assert!(
        over.is_empty(),
        "{} corners over it: {:?}",
        over.len(),
        &over[..over.len().min(4)]
    );
    // Its rails still run across the double's bed, between its tracks.
    let rails = corners(&world, &assets, single, "Rails");
    let between =
        |z: std::ops::Range<f32>| rails.iter().any(|p| z.contains(&p.z) && p.x.abs() < 4.0);
    assert!(
        between(-3.6..-1.0) && between(1.0..3.6),
        "its rails pass between the double's tracks"
    );
    // The double's rails stop either side of where the single's cross.
    let double_rails = corners(&world, &assets, double, "Rails");
    let single_line = line(&world, single);
    let (a, b) = (single_line[0], single_line[single_line.len() - 1]);
    let way = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize();
    let right = Vec3::new(-way.z, 0.0, way.x);
    let spacing = rail::TRACK_SPACING as f32;
    for offset in rail::rail_offsets(&settings(&world, single))
        .into_iter()
        .flatten()
    {
        for z in [-spacing / 2.0, spacing / 2.0] {
            // Where that rail of the single crosses that track of the
            // double's middle line.
            let start = a + right * offset as f32;
            let x = start.x + way.x * (z - start.z) / way.z;
            let near = double_rails
                .iter()
                .filter(|p| (p.x - x).abs() < 0.1 && (p.z - z).abs() < 2.5)
                .count();
            assert_eq!(
                near, 0,
                "a double's rail runs under the single's at x {x}, z {z}"
            );
        }
    }
    // Long timbers under it: wood reaching past both tracks' ties.
    let reach = world
        .get(double)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .map(|part| part.name().to_owned())
        .filter(|name| name.contains("Tie") || name.contains("Timber"))
        .collect::<std::collections::BTreeSet<_>>()
        .iter()
        .flat_map(|name| corners(&world, &assets, double, name))
        .filter(|p| p.x.abs() < 3.0)
        .fold(0.0_f32, |most, p| most.max(p.z.abs()));
    assert!(reach > spacing / 2.0 + 3.0, "{reach}");
}

#[test]
fn a_crossing_too_shallow_for_a_diamond_is_left_alone() {
    let mut world = World::new();
    let double = railway(
        &mut world,
        PathPreset::DoubleTrack,
        "Ground",
        &[(-80.0, 0.0, 0.0), (80.0, 0.0, 0.0)],
    );
    // About 1 in 13 across it.
    let shallow = railway(
        &mut world,
        PathPreset::Railway,
        "Ground",
        &[(-80.0, 0.0, -6.0), (80.0, 0.0, 6.0)],
    );
    const { assert!(12.0 / 160.0 < SHALLOWEST) };
    assert!(crossed(&world, shallow).is_empty());
    assert!(crossed(&world, double).is_empty());
}

#[test]
fn a_track_passing_over_on_a_bridge_is_left_alone() {
    let mut world = World::new();
    let double = railway(
        &mut world,
        PathPreset::DoubleTrack,
        "Ground",
        &[(-80.0, 0.0, 0.0), (80.0, 0.0, 0.0)],
    );
    // 8 m up.
    let over = railway(
        &mut world,
        PathPreset::Railway,
        "Bridge",
        &[(0.0, 23.0, -60.0), (0.0, 23.0, 60.0)],
    );
    assert!(crossed(&world, over).is_empty());
    assert!(crossed(&world, double).is_empty());
    assert!(line(&world, over).iter().all(|p| (p.y - 23.0).abs() < 0.01));
}

/// A line along `points` (x, y, z) every unit, as the drawing tool has a
/// line it's drawing.
fn drawn(points: &[(f32, f32, f32)]) -> Vec<Vec3> {
    let mut line = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (Vec3::from(pair[0]), Vec3::from(pair[1]));
        let steps = a.distance(b).ceil() as usize;
        for k in 0..steps {
            line.push(a.lerp(b, k as f32 / steps as f32));
        }
    }
    line.push(Vec3::from(points[points.len() - 1]));
    line
}

fn fit(
    world: &World,
    preset: PathPreset,
    line: &[Vec3],
) -> Result<rail_crossings::Fit, rail_crossings::Why> {
    rail_crossings::level_fit(world, line, &settings_of(preset), None, |other| {
        road_line(world, other, crate::roads::SPACING)
    })
}

/// `preset`'s settings, as a path drawn with it would have.
fn settings_of(preset: PathPreset) -> PathSettings {
    let mut world = World::new();
    let id = railway(
        &mut world,
        preset,
        "Ground",
        &[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)],
    );
    settings(&world, id)
}

fn double_along_x(world: &mut World) -> InstanceId {
    railway(
        world,
        PathPreset::DoubleTrack,
        "Ground",
        &[(-80.0, 0.0, 0.0), (80.0, 0.0, 0.0)],
    )
}

#[test]
fn drawing_a_track_across_one_lines_it_up_as_a_diamond() {
    let mut world = World::new();
    let double = double_along_x(&mut world);
    let fit = fit(
        &world,
        PathPreset::Railway,
        &drawn(&[(-20.0, 0.6, -55.0), (20.0, 0.6, 55.0)]),
    )
    .unwrap();
    assert_eq!(fit.met.len(), 1);
    let met = fit.met[0];
    assert_eq!(
        (met.other, met.meets),
        (double, rail_crossings::Meets::Diamond)
    );
    assert!((met.moved + 0.6).abs() < 1e-3, "{met:?}");
    assert!(met.at.y.abs() < 0.02, "{met:?}");
    // As laying it will.
    let single = railway(
        &mut world,
        PathPreset::Railway,
        "Ground",
        &[(-20.0, 0.6, -55.0), (20.0, 0.6, 55.0)],
    );
    let laid = line(&world, single);
    let nearest = |l: &[Vec3]| {
        l.iter()
            .min_by(|a, b| a.distance(met.at).total_cmp(&b.distance(met.at)))
            .unwrap()
            .y
    };
    assert!((nearest(&fit.line) - nearest(&laid)).abs() < 0.02);
}

#[test]
fn a_track_drawn_too_shallow_too_far_apart_or_too_close_says_why() {
    use rail_crossings::Why;
    let mut world = World::new();
    double_along_x(&mut world);
    // About 4° across it.
    match fit(
        &world,
        PathPreset::Railway,
        &drawn(&[(-80.0, 0.0, -6.0), (80.0, 0.0, 6.0)]),
    ) {
        Err(Why::TooShallow { degrees, least, .. }) => {
            assert!((degrees - 4.3).abs() < 0.2, "{degrees}");
            assert_eq!(least, 7.0);
        }
        other => panic!("{other:?}"),
    }
    // 3 m above it on the ground: neither meets nor passes over.
    match fit(
        &world,
        PathPreset::Railway,
        &drawn(&[(0.0, 8.6, -60.0), (0.0, 8.6, 60.0)]),
    ) {
        Err(Why::TooFarApart { apart, clear, .. }) => {
            assert!((apart - 8.6).abs() < 0.01, "{apart}");
            assert_eq!(clear, rail_crossings::CLEAR_OVER_TRACK);
        }
        other => panic!("{other:?}"),
    }
    // High enough over it: it passes over (on a bridge).
    let over = fit(
        &world,
        PathPreset::Railway,
        &drawn(&[(0.0, 23.0, -60.0), (0.0, 23.0, 60.0)]),
    )
    .unwrap();
    assert_eq!(over.met[0].meets, rail_crossings::Meets::Over);
    assert!(over.line.iter().all(|p| (p.y - 23.0).abs() < 1e-4));
    // Two tracks 20 units apart at heights 1.2 m apart: no 2% slope
    // meets both.
    railway(
        &mut world,
        PathPreset::Railway,
        "Ground",
        &[(-80.0, 3.4, 30.0), (80.0, 3.4, 30.0)],
    );
    match fit(
        &world,
        PathPreset::Railway,
        &drawn(&[(0.0, 1.7, -60.0), (0.0, 1.7, 60.0)]),
    ) {
        Err(Why::TooClose { apart, .. }) => assert!((apart - 30.0).abs() < 1.0, "{apart}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_road_drawn_across_a_track_comes_to_the_rails_at_a_level_crossing() {
    use rail_crossings::{Meets, Why};
    let mut world = World::new();
    let double = double_along_x(&mut world);
    let rail_top = rail::rail_top(&settings(&world, double)) as f32;
    // At 60°, its surface 0.5 units under the rails' tops.
    let surface = crate::paths::SURFACE_RISE + rail_crossings::UNDER_PANELS;
    let y = rail_top - surface - 0.5;
    let line = drawn(&[(-35.0, y, -60.0), (35.0, y, 60.0)]);
    let fit = fit(&world, PathPreset::Street, &line).unwrap();
    assert_eq!(fit.met[0].meets, Meets::LevelCrossing);
    assert!((fit.met[0].moved - 0.5).abs() < 1e-3);
    assert!(
        (fit.met[0].at.y + surface - rail_top).abs() < 0.02,
        "{:?}",
        fit.met[0]
    );
    // Coming up to it no steeper than 5%.
    for pair in fit.line.windows(2) {
        let run = Vec3::new(pair[1].x - pair[0].x, 0.0, pair[1].z - pair[0].z).length();
        assert!((pair[1].y - pair[0].y).abs() <= run * 0.051, "{pair:?}");
    }
    // At 20° it's refused.
    match fit_road_at(&world, 20.0) {
        Err(Why::TooShallow { least, .. }) => assert_eq!(least, 30.0),
        other => panic!("{other:?}"),
    }
}

fn fit_road_at(world: &World, degrees: f32) -> Result<rail_crossings::Fit, rail_crossings::Why> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let line = drawn(&[
        (-60.0 * cos, 0.0, -60.0 * sin),
        (60.0 * cos, 0.0, 60.0 * sin),
    ]);
    fit(world, PathPreset::Street, &line)
}

/// Where each car of `train` is, Car1, Car2, ….
fn car_middles(world: &World, train: InstanceId) -> Vec<Vec3> {
    world
        .get(train)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .filter(|part| {
            part.name()
                .strip_prefix("Car")
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
        .map(|part| crate::v3(part.property("Position").unwrap().as_vector3().unwrap()))
        .collect()
}

#[test]
fn a_train_runs_through_the_diamond_on_either_line_without_a_jump() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let double = railway(
        &mut world,
        PathPreset::DoubleTrack,
        "Ground",
        &[(-300.0, 0.0, 0.0), (300.0, 0.0, 0.0)],
    );
    let single = railway(
        &mut world,
        PathPreset::Railway,
        "Ground",
        &[(-80.0, 0.6, -220.0), (80.0, 0.6, 220.0)],
    );
    let spacing = rail::TRACK_SPACING as f32;
    let mut trains = Vec::new();
    for at in [
        Vector3::new(-62.0, 0.6, -170.0),
        Vector3::new(-240.0, 0.0, spacing / 2.0),
        Vector3::new(-240.0, 0.0, -spacing / 2.0),
    ] {
        let train = world.create(ClassName::Train).unwrap();
        world.set_parent(train, Some(world.workspace())).unwrap();
        set(&mut world, train, "Position", Value::Vector3(at));
        trains.push(train);
    }
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let laid = [line(&world, single), line(&world, double)];
    let start = 1000.0;
    let mut last: Vec<Vec<Vec3>> = Vec::new();
    let mut passed = vec![false; trains.len()];
    let mut t = 0.0;
    while t < 90.0 {
        generators.run_trains(&mut world, start + t, true, true);
        let now: Vec<Vec<Vec3>> = trains.iter().map(|&tr| car_middles(&world, tr)).collect();
        for (k, cars) in now.iter().enumerate() {
            assert_eq!(cars.len(), 2, "train {k}");
            for car in cars {
                // Over the diamond, on whichever line it runs.
                if car.x.abs() < 2.0 && car.z.abs() < 2.0 + spacing {
                    passed[k] = true;
                }
            }
            if let Some(before) = last.get(k) {
                for (a, b) in before.iter().zip(cars) {
                    let run = Vec3::new(b.x - a.x, 0.0, b.z - a.z).length();
                    // No steeper than the 2% it eases at, nor any jump.
                    assert!(
                        (b.y - a.y).abs() <= run * 0.025 + 0.01,
                        "train {k} at {t} s: {a} to {b}"
                    );
                }
            }
        }
        last = now;
        t += 0.25;
    }
    assert_eq!(passed, vec![true; 3], "each train ran over the diamond");
    // Every car rides its own line's height there, the lines level.
    let near = |l: &[Vec3]| {
        l.iter()
            .min_by(|a, b| a.x.hypot(a.z).total_cmp(&b.x.hypot(b.z)))
            .unwrap()
            .y
    };
    assert!((near(&laid[0]) - near(&laid[1])).abs() < 0.02);
}

/// A Street (curbs, sidewalks, paint) across the double track at 60°,
/// its surface `under` units below the rails' tops where it's drawn.
fn street_across(world: &mut World, under: f32) -> (InstanceId, InstanceId) {
    let double = double_along_x(world);
    let rail_top = rail::rail_top(&settings(world, double)) as f32;
    let y = rail_top - crate::paths::SURFACE_RISE - under;
    let street = railway(
        world,
        PathPreset::Street,
        "Ground",
        &[(-40.0, y, -69.0), (40.0, y, 69.0)],
    );
    (double, street)
}

#[test]
fn a_street_across_a_track_is_a_level_crossing_flush_with_the_rails() {
    let mut world = World::new();
    let (double, street) = street_across(&mut world, 0.5);
    let rail_top = rail::rail_top(&settings(&world, double)) as f32;
    // Its line comes to the rails, its surface just under their tops, at
    // 5% at most, and back to where it was drawn.
    let laid = line(&world, street);
    let surface = crate::paths::SURFACE_RISE + rail_crossings::UNDER_PANELS;
    let middle = laid
        .iter()
        .min_by(|a, b| a.x.hypot(a.z).total_cmp(&b.x.hypot(b.z)))
        .unwrap();
    assert!((middle.y + surface - rail_top).abs() < 0.02, "{middle}");
    for pair in laid.windows(2) {
        let run = Vec3::new(pair[1].x - pair[0].x, 0.0, pair[1].z - pair[0].z).length();
        assert!((pair[1].y - pair[0].y).abs() <= run * 0.051, "{pair:?}");
    }
    let drawn_y = rail_top - crate::paths::SURFACE_RISE - 0.5;
    assert!((laid[0].y - drawn_y).abs() < 0.01);
    // The track runs on untouched: a level crossing isn't a diamond.
    assert!(crossed(&world, double).is_empty());
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // Panels flush with the rails' tops, across all four rails and past
    // them, a flangeway inside each rail.
    let panels = corners(&world, &assets, street, "CrossingPanels");
    assert!(!panels.is_empty(), "no panels");
    let top = panels.iter().fold(f32::MIN, |most, p| most.max(p.y));
    assert!((top - rail_top).abs() < 0.01, "{top} {rail_top}");
    let spacing = rail::TRACK_SPACING as f32;
    let reach = panels.iter().fold(0.0_f32, |most, p| most.max(p.z.abs()));
    assert!(
        reach > spacing / 2.0 + 2.5 && reach < spacing / 2.0 + 30.0,
        "{reach}"
    );
    // No panel over a rail's head.
    let heads: Vec<f32> = rail::rail_offsets(&settings(&world, double))
        .into_iter()
        .flatten()
        .map(|x| x as f32)
        .collect();
    let half_head = rail::HEAD_UNITS as f32 / 2.0;
    for p in &panels {
        for &z in &heads {
            // The rails run along X at z = -offset (right of a line along
            // +X is -Z).
            assert!(
                (p.z + z).abs() >= half_head - 1e-3 || (p.z - z).abs() >= half_head - 1e-3,
                "{p}"
            );
        }
    }
    // Its asphalt stops where the panels cover it all, and runs just
    // under them where they don't (its edges, crossing at an angle).
    let asphalt = corners(&world, &assets, street, "Surface");
    let over: Vec<&Vec3> = asphalt
        .iter()
        .filter(|p| p.z.abs() < spacing / 2.0 + 3.0 && p.y > top - 0.01)
        .collect();
    assert!(
        over.is_empty(),
        "top {top}: {:?}",
        &over[..over.len().min(4)]
    );
}

#[test]
fn a_street_too_far_below_the_rails_is_no_level_crossing() {
    let mut world = World::new();
    let (_, street) = street_across(&mut world, 10.0);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    assert!(corners(&world, &assets, street, "CrossingPanels").is_empty());
    let laid = line(&world, street);
    assert!(laid.windows(2).all(|p| (p[1].y - p[0].y).abs() < 1e-3));
}

/// A Street (curbs, sidewalks, paint) drawn through the middle of a track
/// (`preset`) along X at `degrees` to it, its surface level with the
/// rails' tops where it's drawn, made.
fn street_at(
    preset: PathPreset,
    degrees: f32,
) -> (World, Assets, Generators, InstanceId, InstanceId) {
    let mut world = World::new();
    let track = railway(
        &mut world,
        preset,
        "Ground",
        &[(-160.0, 0.0, 0.0), (160.0, 0.0, 0.0)],
    );
    let rail_top = rail::rail_top(&settings(&world, track)) as f32;
    let y = rail_top - crate::paths::SURFACE_RISE - rail_crossings::UNDER_PANELS;
    let (sin, cos) = degrees.to_radians().sin_cos();
    let reach = 90.0;
    let street = railway(
        &mut world,
        PathPreset::Street,
        "Ground",
        &[
            (-reach * cos, y, -reach * sin),
            (reach * cos, y, reach * sin),
        ],
    );
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // The generators kept, as they keep the models they made.
    (world, assets, generators, track, street)
}

#[test]
fn a_level_crossing_s_sidewalks_ramp_down_clear_of_trains_at_any_angle() {
    for preset in [PathPreset::Railway, PathPreset::DoubleTrack] {
        for degrees in [90.0_f32, 60.0, 30.5] {
            let (world, assets, _generators, track, street) = street_at(preset, degrees);
            let case = format!("{preset:?} at {degrees}°");
            let rails: Vec<f32> = rail::rail_offsets(&settings(&world, track))
                .into_iter()
                .flatten()
                .map(|x| x as f32)
                .collect();
            let nearest_rail = rails.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
            let rail_top = rail::rail_top(&settings(&world, track)) as f32;
            let u = |m: f32| m / 0.35;
            // A train's side, 1.7 m from a track's middle; the panels'
            // edge; the ramps' foot and top.
            let train_side = nearest_rail - 0.7175 / 0.35 + u(1.7);
            let edge = nearest_rail + u(1.0);
            let foot = edge + u(0.6);
            let ramp_top = foot + u(2.0);
            // No curb or sidewalk stands near the track: each stops where
            // its ramp starts, cut along the track (the track is along X).
            for name in [
                "Curbs",
                "Sidewalks",
                "SidewalksPale",
                "SidewalksDeep",
                "Verge",
                "VergeSoil",
            ] {
                let near: Vec<Vec3> = corners(&world, &assets, street, name)
                    .into_iter()
                    .filter(|p| p.z.abs() < ramp_top - 0.05)
                    .collect();
                assert!(
                    near.is_empty(),
                    "{case}: {name} at {:?}",
                    &near[..near.len().min(3)]
                );
            }
            // Its ramps come down to the panels by the track, flush with
            // the rails' tops inside a train's side, 8% at most.
            let ramps = corners(&world, &assets, street, "CrossingRamps");
            assert!(!ramps.is_empty(), "{case}: no ramps");
            let curb_top =
                rail_top - rail_crossings::UNDER_PANELS + settings(&world, street).curb_height;
            for p in &ramps {
                let d = p.z.abs();
                assert!(d >= edge - 0.01, "{case}: a ramp over the panels at {p}");
                let most = rail_top + 0.01 + (d - foot).max(0.0) * 0.08;
                assert!(
                    p.y <= most.min(curb_top + 0.01),
                    "{case}: ramp {p}, most {most}"
                );
            }
            assert!(
                edge >= train_side - 0.01,
                "{case}: panels' edge inside a train's side"
            );
            let high = ramps.iter().fold(f32::MIN, |most, p| most.max(p.y));
            assert!(
                (high - curb_top).abs() < 0.01,
                "{case}: ramps reach {high}, curb {curb_top}"
            );
            // A tactile strip at each sidewalk's ramp's foot: four.
            let tactile = corners(&world, &assets, street, "CrossingTactile");
            assert!(
                tactile
                    .iter()
                    .all(|p| p.z.abs() > edge - 0.05 && p.z.abs() < foot + 0.05),
                "{case}: tactile strip off the flat"
            );
            for (x_side, z_side) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let (sin, cos) = degrees.to_radians().sin_cos();
                assert!(
                    tactile.iter().any(|p| {
                        // Right (or left) of the street's line, either side
                        // of the track.
                        let across = -p.x * sin + p.z * cos;
                        across * x_side > 0.0 && p.z * z_side > 0.0
                    }),
                    "{case}: no tactile strip {x_side} {z_side}"
                );
            }
            // Panels in their tones, the rubber under them.
            let panels: Vec<Vec3> = rail_crossings::PANEL_TONES
                .iter()
                .flat_map(|(name, _)| corners(&world, &assets, street, name))
                .collect();
            assert!(!panels.is_empty(), "{case}: no panels");
            let tones = rail_crossings::PANEL_TONES
                .iter()
                .filter(|(name, _)| !corners(&world, &assets, street, name).is_empty())
                .count();
            assert!(tones >= 2, "{case}: {tones} tone");
            let reach = panels.iter().fold(0.0_f32, |most, p| most.max(p.z.abs()));
            assert!(
                (reach - edge).abs() < 0.01,
                "{case}: panels reach {reach}, {edge}"
            );
            assert!(!corners(&world, &assets, street, "CrossingRubber").is_empty());
            // Paint stops at a stop line, each side, at least 4.6 m from
            // the nearest rail (8 ft before the gate:
            // `a_level_crossing_s_lamps_flash...`), and the center line
            // comes up to it.
            let stop_at = nearest_rail + u(4.6);
            for name in ["WhiteLines", "CenterLine"] {
                let near: Vec<Vec3> = corners(&world, &assets, street, name)
                    .into_iter()
                    .filter(|p| p.z.abs() < stop_at - 0.05)
                    .collect();
                assert!(
                    near.is_empty(),
                    "{case}: {name} at {:?}",
                    &near[..near.len().min(3)]
                );
            }
            let lines = corners(&world, &assets, street, "WhiteLines");
            let mut stop_lines = [0.0_f32; 2];
            for (k, z_side) in [1.0_f32, -1.0].into_iter().enumerate() {
                stop_lines[k] = lines
                    .iter()
                    .filter(|p| p.z * z_side > 0.0)
                    .fold(f32::MAX, |least, p| least.min(p.z.abs()));
                assert!(
                    stop_lines[k] < nearest_rail + u(9.0),
                    "{case}: no stop line {z_side}"
                );
            }
            let lane = settings(&world, street).width / 2.0;
            let cos = degrees.to_radians().cos();
            let center = corners(&world, &assets, street, "CenterLine");
            for (k, z_side) in [1.0_f32, -1.0].into_iter().enumerate() {
                let nearest = center
                    .iter()
                    .filter(|p| p.z * z_side > 0.0)
                    .fold(f32::MAX, |least, p| least.min(p.z.abs()));
                let line = stop_lines[k];
                assert!(
                    nearest < line + lane * cos + u(0.4),
                    "{case}: center line stops {nearest} from the track, stop line {line}"
                );
            }
            // Nothing stands on the crossing: no storm drain, manhole or
            // light between the stop lines.
            for name in ["StormDrains", "Manholes", "StreetLights"] {
                let near: Vec<Vec3> = corners(&world, &assets, street, name)
                    .into_iter()
                    .filter(|p| p.z.abs() < stop_at)
                    .collect();
                assert!(
                    near.is_empty(),
                    "{case}: {name} at {:?}",
                    &near[..near.len().min(3)]
                );
            }
            // The street runs straight on either side, its center line too.
            let (sin, cos) = degrees.to_radians().sin_cos();
            let off = |p: &Vec3| -p.x * sin + p.z * cos;
            let laid = line(&world, street);
            assert!(
                laid.iter().all(|p| off(p).abs() < 1e-3),
                "{case}: line bends"
            );
            let wide = |side: f32| {
                center
                    .iter()
                    .filter(|p| p.z * side > 0.0)
                    .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                        (lo.min(off(p)), hi.max(off(p)))
                    })
            };
            let (near, far) = (wide(-1.0), wide(1.0));
            assert!(
                (near.0 - far.0).abs() < 0.01 && (near.1 - far.1).abs() < 0.01,
                "{case}: center line {near:?} one side, {far:?} the other"
            );
        }
    }
}

#[test]
fn a_train_runs_through_a_level_crossing_on_either_track_without_a_jump() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let double = railway(
        &mut world,
        PathPreset::DoubleTrack,
        "Ground",
        &[(-300.0, 0.0, 0.0), (300.0, 0.0, 0.0)],
    );
    let rail_top = rail::rail_top(&settings(&world, double)) as f32;
    let y = rail_top - crate::paths::SURFACE_RISE - rail_crossings::UNDER_PANELS - 0.5;
    railway(
        &mut world,
        PathPreset::Street,
        "Ground",
        &[(-40.0, y, -69.0), (40.0, y, 69.0)],
    );
    let spacing = rail::TRACK_SPACING as f32;
    let mut trains = Vec::new();
    for z in [spacing / 2.0, -spacing / 2.0] {
        let train = world.create(ClassName::Train).unwrap();
        world.set_parent(train, Some(world.workspace())).unwrap();
        set(
            &mut world,
            train,
            "Position",
            Value::Vector3(Vector3::new(-240.0, 0.0, z)),
        );
        trains.push(train);
    }
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // The track lies as it was drawn: the street came to it.
    assert!(line(&world, double).iter().all(|p| p.y.abs() < 1e-3));
    let mut last: Vec<Vec<Vec3>> = Vec::new();
    let mut passed = vec![false; trains.len()];
    let mut t = 0.0;
    while t < 90.0 {
        generators.run_trains(&mut world, 1000.0 + t, true, true);
        let now: Vec<Vec<Vec3>> = trains.iter().map(|&tr| car_middles(&world, tr)).collect();
        for (k, cars) in now.iter().enumerate() {
            assert_eq!(cars.len(), 2, "train {k}");
            for car in cars {
                if car.x.abs() < 3.0 {
                    passed[k] = true;
                }
            }
            if let Some(before) = last.get(k) {
                for (a, b) in before.iter().zip(cars) {
                    assert!((b.y - a.y).abs() < 0.01, "train {k} at {t} s: {a} to {b}");
                }
            }
        }
        last = now;
        t += 0.25;
    }
    assert_eq!(passed, vec![true; 2], "each train ran over the crossing");
}

/// A 256-unit flat terrain round the origin, 10 high, a cell every unit.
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

/// Applies each of `paths` to `land` in turn, as the editor does: with
/// what's paved beside it.
fn apply(world: &mut World, land: InstanceId, paths: &[InstanceId]) {
    let placement = axcenity_terrain::Placement::of(world.get(land).unwrap()).unwrap();
    for &id in paths {
        let mut s = settings(world, id);
        s.beside = crate::junctions::paved_beside(world, id);
        let (line, held) = crate::paths::road_line_held(world, id, 1.0).unwrap();
        let mut data = axcenity_core::TerrainData::clone(world.terrain(land).unwrap());
        crate::paths::apply_line_held(&mut data, &placement, &line, &held, &s, None, None);
        world.set_terrain(land, std::sync::Arc::new(data));
    }
}

#[test]
fn on_terrain_the_ground_banks_up_under_a_level_crossing_and_stays_put() {
    for track_first in [true, false] {
        let mut world = World::new();
        let land = flat_land(&mut world);
        let track = railway(
            &mut world,
            PathPreset::Railway,
            "Ground",
            &[(-120.0, 10.0, 0.0), (120.0, 10.0, 0.0)],
        );
        let street = railway(
            &mut world,
            PathPreset::Street,
            "Ground",
            &[(0.0, 10.0, -110.0), (0.0, 10.0, 110.0)],
        );
        let order = if track_first {
            [track, street]
        } else {
            [street, track]
        };
        let case = format!("track first {track_first}");
        let track_before = line(&world, track);
        apply(&mut world, land, &order);
        let once = line(&world, street);
        apply(&mut world, land, &order);
        apply(&mut world, land, &order);
        // Neither moves once the ground is applied, however often: the
        // street's fill no longer lifts the track, nor the street with it.
        let moved = |a: &[Vec3], b: &[Vec3]| {
            a.iter()
                .zip(b)
                .map(|(p, q)| (p.y - q.y).abs())
                .fold(0.0_f32, f32::max)
        };
        let laid = line(&world, street);
        assert!(moved(&track_before, &line(&world, track)) < 0.01, "{case}");
        assert!(moved(&once, &laid) < 0.01, "{case}");
        for pair in laid.windows(2) {
            let run = Vec3::new(pair[1].x - pair[0].x, 0.0, pair[1].z - pair[0].z).length();
            assert!(
                (pair[1].y - pair[0].y).abs() <= run * 0.051,
                "{case}: {pair:?}"
            );
        }
        let placement = axcenity_terrain::Placement::of(world.get(land).unwrap()).unwrap();
        let data = world.terrain(land).unwrap().clone();
        let ground = |x: f32, z: f32| placement.ground_y(&data, x, z).unwrap();
        let street_y = |z: f32| {
            laid.iter()
                .min_by(|a, b| (a.z - z).abs().total_cmp(&(b.z - z).abs()))
                .unwrap()
                .y
        };
        let s = settings(&world, street);
        let crest = rail::bed_crest(&settings(&world, track)) as f32;
        let span = s.span();
        let lifted = street_y(0.0) - 10.0;
        assert!(lifted > 1.0, "{case}: {lifted}");
        // The track's bed keeps its own ground under the panels.
        assert!((ground(0.0, 0.0) - 10.0).abs() < 0.01, "{case}");
        // Where its sidewalks ramp down to the panels.
        let rails = rail::rail_offsets(&settings(&world, track));
        let nearest = rails
            .iter()
            .flatten()
            .fold(0.0_f64, |most, x| most.max(x.abs()));
        let ramps = (nearest + (1.0 + 0.6 + 2.0) / 0.35) as f32;
        for z in [-(crest + 1.0), -12.0, -16.0, -20.0, crest + 1.0, 12.0, 16.0] {
            let y = street_y(z);
            // Under the street, at its height: filled over the bed's sides.
            assert!((ground(0.0, z) - y).abs() < 0.05, "{case} z {z}");
            // Beside it a bank, down at 1 in 2 from its edge to the ground.
            for side in [-1.0, 1.0] {
                let edge = ground(side * span, z);
                if z.abs() < ramps {
                    // No higher than the road under the ramps.
                    assert!(edge <= y + 0.01, "{case} z {z}: {edge} {y}");
                } else {
                    // At the sidewalk's foot elsewhere.
                    assert!(edge > y, "{case} z {z}");
                }
                for out in [1.0, 2.0, 3.0] {
                    let g = ground(side * (span + out), z);
                    let bank = (edge - out / 2.0).max(10.0);
                    assert!((g - bank).abs() < 0.3, "{case} z {z} out {out}: {g} {bank}");
                }
            }
        }
        // On terrain Apply banks it: the street lays no bank of its own.
        let assets = Assets::new(std::env::temp_dir());
        let mut generators = Generators::default();
        let problems = generators.update(&mut world, &assets);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(
            corners(&world, &assets, street, "CrossingBank").is_empty(),
            "{case}"
        );
    }
}

#[test]
fn on_a_plain_part_a_level_crossing_stands_on_its_own_bank() {
    for degrees in [90.0_f32, 60.0, 30.5] {
        let case = format!("{degrees}°");
        let mut world = World::new();
        let workspace = world.workspace();
        let block = world.create(ClassName::Part).unwrap();
        world.set_parent(block, Some(workspace)).unwrap();
        set(&mut world, block, "Anchored", Value::Bool(true));
        set(
            &mut world,
            block,
            "Position",
            Value::Vector3(Vector3::new(0.0, -2.0, 0.0)),
        );
        set(
            &mut world,
            block,
            "Size",
            Value::Vector3(Vector3::new(400.0, 4.0, 400.0)),
        );
        let track = railway(
            &mut world,
            PathPreset::DoubleTrack,
            "Ground",
            &[(-150.0, 0.0, 0.0), (150.0, 0.0, 0.0)],
        );
        let (sin, cos) = degrees.to_radians().sin_cos();
        let street = railway(
            &mut world,
            PathPreset::Street,
            "Ground",
            &[
                (-110.0 * cos, 0.0, -110.0 * sin),
                (110.0 * cos, 0.0, 110.0 * sin),
            ],
        );
        let assets = Assets::new(std::env::temp_dir());
        let mut generators = Generators::default();
        let problems = generators.update(&mut world, &assets);
        assert!(problems.is_empty(), "{problems:?}");
        let laid = line(&world, street);
        let top = laid.iter().fold(f32::MIN, |most, p| most.max(p.y));
        assert!(top > 1.0, "{case}: the street wasn't brought up: {top}");
        let bank = corners(&world, &assets, street, "CrossingBank");
        assert!(!bank.is_empty(), "{case}: no bank");
        // From just under the street down into the block's top, on both
        // sides of the track, up to its bed and panels but not on them.
        let rails = rail::rail_offsets(&settings(&world, track));
        let nearest = rails
            .iter()
            .flatten()
            .fold(0.0_f64, |most, x| most.max(x.abs()));
        let bed =
            (rail::bed_crest(&settings(&world, track)) as f32).max((nearest + 1.0 / 0.35) as f32);
        let low = bank.iter().fold(f32::MAX, |least, p| least.min(p.y));
        let high = bank.iter().fold(f32::MIN, |most, p| most.max(p.y));
        assert!(low < 0.0 && low > -0.2, "{case}: {low}");
        assert!(high < top, "{case}: {high} {top}");
        let nearest_bank = bank.iter().fold(f32::MAX, |least, p| least.min(p.z.abs()));
        assert!(
            nearest_bank > bed,
            "{case}: a bank on the track's bed: {nearest_bank} {bed}"
        );
        assert!(
            nearest_bank < bed + 0.2,
            "{case}: it stops short: {nearest_bank} {bed}"
        );
        assert!(bank.iter().any(|p| p.z > 0.0) && bank.iter().any(|p| p.z < 0.0));
        // Its sides slope out, 1 in 2, from past the street's edge far
        // enough to carry the signals' foundations.
        let span = settings(&world, street).span() + rail_crossings::SIGNAL_SHOULDER as f32;
        let across = |p: &Vec3| (p.x * sin - p.z * cos).abs();
        let widest = bank.iter().map(across).fold(0.0_f32, f32::max);
        assert!(
            widest > span + 2.0 && widest < span + 2.0 * top + 1.0,
            "{case}: {widest}"
        );
        // It's walked on.
        let collides = world.get(street).unwrap().children().iter().any(|&id| {
            world.get(id).is_some_and(|part| {
                part.name() == "CrossingBank"
                    && part.property("CanCollide") == Some(&Value::Bool(true))
            })
        });
        assert!(collides, "{case}: the bank doesn't collide");
    }
}

#[test]
fn a_level_crossing_stands_a_signal_with_its_gate_for_the_lanes_coming_in_each_way() {
    for preset in [PathPreset::Railway, PathPreset::DoubleTrack] {
        for degrees in [90.0_f32, 60.0, 30.5] {
            let (world, assets, _generators, track, street) = street_at(preset, degrees);
            let case = format!("{preset:?} at {degrees}°");
            // Its crossbuck reads RAILROAD CROSSING: each blade printed.
            for blade in crate::street_kit::railroad::CROSSBUCK_BLADES {
                let printed: Vec<bool> = world
                    .get(street)
                    .unwrap()
                    .children()
                    .iter()
                    .filter_map(|&id| world.get(id))
                    .filter(|part| part.name() == blade)
                    .map(|part| {
                        let mesh = part.property("MeshId").unwrap().as_str().unwrap();
                        let model = assets.model_blocking(mesh).unwrap();
                        model
                            .primitives
                            .iter()
                            .all(|p| p.material.base_color_texture.is_some())
                    })
                    .collect();
                assert!(
                    !printed.is_empty() && printed.iter().all(|p| *p),
                    "{case}: {blade} blank"
                );
            }
            let nearest_rail = rail::rail_offsets(&settings(&world, track))
                .into_iter()
                .flatten()
                .fold(0.0_f64, |most, x| most.max(x.abs())) as f32;
            let u = |m: f32| m / 0.35;
            let street_settings = settings(&world, street);
            let half = street_settings.width / 2.0;
            let (sin, cos) = degrees.to_radians().sin_cos();
            // Right of the street's middle line (it runs toward +Z).
            let across = |p: Vec3| -p.x * sin + p.z * cos;
            // One signal each side of the track (the track is along X).
            let feet = corners(&world, &assets, street, "CrossingSignalFoundations");
            for side in [1.0_f32, -1.0] {
                let mine: Vec<Vec3> = feet.iter().copied().filter(|p| p.z * side > 0.0).collect();
                assert!(!mine.is_empty(), "{case}: no signal on side {side}");
                // Back from the nearest rail between the ramps and the stop
                // line, off the road on the right of the lanes coming in.
                let near = mine.iter().fold(f32::MAX, |n, p| n.min(p.z.abs()));
                let far = mine.iter().fold(0.0_f32, |n, p| n.max(p.z.abs()));
                assert!(
                    near > nearest_rail + u(3.4),
                    "{case}: mast {near} near the track"
                );
                assert!(
                    far < nearest_rail + u(4.6),
                    "{case}: mast {far} past the stop line"
                );
                for p in &mine {
                    // Behind the sidewalk, out of the way of people
                    // walking along it.
                    assert!(
                        across(*p).abs() > street_settings.span(),
                        "{case}: mast on the sidewalk at {p}"
                    );
                    // On the right of the lanes coming toward the track
                    // from this side.
                    assert!(across(*p) * side < 0.0, "{case}: mast on the left at {p}");
                }
                // Its gate stands raised by its mast, reaching (lowered) to
                // just short of the road's middle.
                let foot = mine.iter().fold(f32::MIN, |m, p| m.max(p.y)) - u(0.15);
                let middle = mine.iter().fold(Vec3::ZERO, |m, p| m + *p) / mine.len() as f32;
                let arm: Vec<Vec3> = ["CrossingGateRed", "CrossingGateWhite"]
                    .iter()
                    .flat_map(|name| corners(&world, &assets, street, name))
                    .filter(|p| p.z * side > 0.0)
                    .collect();
                assert!(!arm.is_empty(), "{case}: no gate on side {side}");
                for p in &arm {
                    assert!(
                        across(*p).abs() > half - 0.01,
                        "{case}: a raised gate over the road at {p}"
                    );
                }
                let top = arm.iter().fold(f32::MIN, |m, p| m.max(p.y));
                let long = (top - foot) * 0.35 - 1.2 - 0.1;
                let wanted = across(middle).abs() * 0.35 - 0.3 - 0.15;
                assert!(
                    (long - wanted).abs() < 0.25,
                    "{case}: arm {long} m, the middle {wanted} m off"
                );
            }
            // Its lamps dark with no train.
            assert!(
                lamps_lit(&world, street).iter().all(|(_, lit)| !lit),
                "{case}: lamps lit with no train"
            );
        }
    }
}

/// Each lamp lit of the road `path`'s level crossings (its `Flashes`: 0 or
/// 1 for each of a pair, 2 steady) and whether it's shown.
fn lamps_lit(world: &World, path: InstanceId) -> Vec<(u8, bool)> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .filter_map(|part| {
            let flashes = part.attribute("Flashes")?.as_number()? as u8;
            let shown = part.property("Transparency")?.as_number()? < 0.5;
            Some((flashes, shown))
        })
        .collect()
}

/// The parts of the road `path` called `name` as they're turned now:
/// each one's turn (degrees) and its corners.
/// The bells' Sounds on `path`'s signals.
fn bells(world: &World, path: InstanceId) -> Vec<InstanceId> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .flat_map(|&id| world.get(id).unwrap().children().to_vec())
        .filter(|&id| world.get(id).unwrap().name() == "CrossingBell")
        .collect()
}

fn turned(world: &World, assets: &Assets, path: InstanceId, name: &str) -> Vec<(f32, Vec<Vec3>)> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .filter(|part| part.name() == name)
        .map(|part| {
            let vector = |name: &str| crate::v3(part.property(name).unwrap().as_vector3().unwrap());
            let (size, at) = (vector("Size"), vector("Position"));
            let turn = crate::rotation_from_orientation(vector("Orientation"));
            let mesh = part
                .property("MeshId")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned();
            let model = assets.model_blocking(&mesh).unwrap();
            let points = model
                .primitives
                .iter()
                .flat_map(|p| p.positions.clone())
                .map(|p| at + turn * (Vec3::from(p) * size))
                .collect();
            (
                turn.angle_between(glam::Quat::IDENTITY).to_degrees(),
                points,
            )
        })
        .collect()
}

#[test]
fn a_level_crossing_s_lamps_flash_and_its_gates_come_down_as_a_train_comes_and_go_up_after() {
    use crate::crossing_gates::{GATE_DELAY, GATE_LOWERS, GATE_RISES};
    for degrees in [90.0_f32, 60.0] {
        let case = format!("at {degrees}°");
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        let track = railway(
            &mut world,
            PathPreset::Railway,
            "Ground",
            &[(-700.0, 0.0, 0.0), (400.0, 0.0, 0.0)],
        );
        let rail_top = rail::rail_top(&settings(&world, track)) as f32;
        let y = rail_top - crate::paths::SURFACE_RISE - rail_crossings::UNDER_PANELS;
        let (sin, cos) = degrees.to_radians().sin_cos();
        let street = railway(
            &mut world,
            PathPreset::Street,
            "Ground",
            &[(-90.0 * cos, y, -90.0 * sin), (90.0 * cos, y, 90.0 * sin)],
        );
        let half = settings(&world, street).width / 2.0;
        let across = |p: Vec3| -p.x * sin + p.z * cos;
        let train = world.create(ClassName::Train).unwrap();
        world.set_parent(train, Some(world.workspace())).unwrap();
        set(
            &mut world,
            train,
            "Position",
            Value::Vector3(Vector3::new(-600.0, 0.0, 0.0)),
        );
        let mut generators = Generators::default();
        let problems = generators.update(&mut world, &assets);
        assert!(problems.is_empty(), "{case}: {problems:?}");
        // While editing, with the train standing still, all's raised and
        // dark.
        generators.run_trains(&mut world, 1000.0, false, true);
        let gates = |world: &World| {
            let mut arms = turned(world, &assets, street, "CrossingGateRed");
            arms.extend(turned(world, &assets, street, "CrossingGateWhite"));
            arms
        };
        assert_eq!(gates(&world).len(), 4, "{case}: two gates of two stripes");
        // A bell on each signal, heard near it and fading out with
        // distance, quiet while editing.
        let bells = bells(&world, street);
        assert_eq!(bells.len(), 2, "{case}: a bell a signal");
        for &bell in &bells {
            let bell = world.get(bell).unwrap();
            let number = |name: &str| bell.property(name).and_then(Value::as_number).unwrap();
            assert_eq!(bell.property("Spatial"), Some(&Value::Bool(true)), "{case}");
            assert_eq!(bell.property("Looped"), Some(&Value::Bool(true)), "{case}");
            assert!(
                number("RollOffMinDistance") < number("RollOffMaxDistance"),
                "{case}"
            );
            assert!(
                assets
                    .read_file(bell.property("SoundId").unwrap().as_str().unwrap())
                    .is_ok(),
                "{case}: its sound is kept"
            );
        }
        let ringing = |world: &World| {
            bells
                .iter()
                .map(|&b| world.get(b).unwrap().property("Playing") == Some(&Value::Bool(true)))
                .collect::<Vec<_>>()
        };
        assert!(ringing(&world).iter().all(|r| !r), "{case}");
        let mut rang = false;
        // What a script reads: whether the crossing is closed, on each
        // of its moving parts.
        let closed = |world: &World| {
            let says: Vec<bool> = world
                .get(street)
                .unwrap()
                .children()
                .iter()
                .filter_map(|&id| world.get(id)?.attribute("CrossingClosed")?.as_bool())
                .collect();
            assert!(
                says.len() >= 4 && says.iter().all(|&c| c == says[0]),
                "{case}: {says:?}"
            );
            says[0]
        };
        assert!(!closed(&world), "{case}: closed while editing");
        assert!(gates(&world).iter().all(|(turn, _)| *turn < 0.01), "{case}");
        assert!(
            lamps_lit(&world, street).iter().all(|(_, lit)| !lit),
            "{case}"
        );
        let (mut first_lit, mut first_lowering) = (None, None);
        let (mut flashes, mut was) = (0, None);
        let (mut on_road, mut left_at) = (false, None);
        let mut checked_up = false;
        let step = 0.25;
        let mut t = 0.0;
        while t < 120.0 && !checked_up {
            generators.run_trains(&mut world, 1000.0 + t, true, true);
            let cars = car_middles(&world, train);
            assert!(!cars.is_empty(), "{case}: no cars");
            // The road reaches this far either way along the track, and
            // a car half its spacing past its middle.
            let road_along = half / sin + 1.0;
            let car_half = match cars.as_slice() {
                [a, b, ..] => (a.x - b.x).abs() / 2.0,
                _ => 30.0,
            };
            let (back, front) = cars
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(c.x), h.max(c.x)));
            let nearest = (back - car_half).max(-front - car_half).max(0.0);
            let on = nearest < road_along;
            let lamps = lamps_lit(&world, street);
            let lit = lamps.iter().any(|(_, lit)| *lit);
            let arms = gates(&world);
            let lowest = arms.iter().fold(0.0_f32, |m, (turn, _)| m.max(*turn));
            assert_eq!(closed(&world), lit, "{case}: closed at {t} s");
            if lit && first_lit.is_none() {
                first_lit = Some(t);
                assert!(
                    ringing(&world).iter().all(|r| *r),
                    "{case}: silent as it lit"
                );
                rang = true;
                assert!(
                    cars.iter().all(|c| c.x < -road_along),
                    "{case}: lit only at {t} s"
                );
            }
            if lowest > 0.5 && first_lowering.is_none() {
                first_lowering = Some(t);
            }
            if lit {
                // A pair's lamps in turn, the steady ones on.
                let side = |k: u8| {
                    lamps
                        .iter()
                        .filter(|(f, _)| *f == k)
                        .map(|(_, l)| *l)
                        .collect::<Vec<_>>()
                };
                let (one, other, steady) = (side(0), side(1), side(2));
                assert!(!one.is_empty() && !steady.is_empty(), "{case}");
                assert!(
                    one.iter().all(|&l| l == one[0]) && other.iter().all(|&l| l != one[0]),
                    "{case}: pair at {t} s"
                );
                assert!(
                    steady.iter().all(|&l| l),
                    "{case}: steady lamp out at {t} s"
                );
                if was.is_some_and(|w| w != one[0]) {
                    flashes += 1;
                }
                was = Some(one[0]);
            }
            if on {
                on_road = true;
                // Down across the lanes coming in by the time it's here.
                assert!(lit, "{case}: dark with the train on the road at {t} s");
                // Quiet once its gates are down.
                assert!(
                    ringing(&world).iter().all(|r| !r),
                    "{case}: ringing at {t} s"
                );
                for (turn, points) in &arms {
                    assert!(
                        (turn - 90.0).abs() < 0.5,
                        "{case}: a gate at {turn}° at {t} s"
                    );
                    let reach = points.iter().fold(f32::MAX, |n, p| n.min(across(*p).abs()));
                    // Its tip over the centre line (0.3 m across), not
                    // a car's width short of it.
                    assert!(
                        reach < 0.25 / 0.35,
                        "{case}: a gate down short of the middle by {reach}"
                    );
                    let (low, high) = points
                        .iter()
                        .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
                    assert!(high - low < 0.6 / 0.35, "{case}: a gate down not level");
                }
                // The stop line about 8 ft (2.4 m) before the lowered gate
                // (the MUTCD, 8B.28), so a car waiting at it isn't under
                // the arm.
                // Along the street from where it meets the track.
                let along = |p: &Vec3| p.x * cos + p.z * sin;
                for side in [1.0_f32, -1.0] {
                    let gate = arms
                        .iter()
                        .flat_map(|(_, points)| points.iter())
                        .filter(|p| along(p) * side > 0.0)
                        .fold(0.0_f32, |m, p| m.max(along(p).abs()));
                    let line = corners(&world, &assets, street, "WhiteLines")
                        .into_iter()
                        .filter(|p| along(p) * side > 0.0 && across(*p).abs() < half)
                        .fold(f32::MAX, |m, p| m.min(along(&p).abs()));
                    let before = (line - gate) * 0.35;
                    assert!(
                        (before - 2.44).abs() < 0.3,
                        "{case}: the stop line {before:.2} m before the gate"
                    );
                }
            } else if on_road && left_at.is_none() {
                left_at = Some(t);
            }
            if let Some(left) = left_at
                && t > left + GATE_RISES + 1.0
            {
                // Gone by and far off: up again and dark.
                assert!(
                    arms.iter().all(|(turn, _)| *turn < 0.01),
                    "{case}: a gate still down at {t} s"
                );
                assert!(!lit, "{case}: lamps lit after the train at {t} s");
                assert!(
                    ringing(&world).iter().all(|r| !r),
                    "{case}: ringing at {t} s"
                );
                checked_up = true;
            }
            t += step;
        }
        assert!(
            on_road && checked_up && rang,
            "{case}: the train came by and went"
        );
        let (lit, lowering) = (first_lit.unwrap(), first_lowering.unwrap());
        // The gates wait for the lamps, then take their time.
        assert!(
            lowering - lit >= GATE_DELAY - step,
            "{case}: lowering {lowering} s, lit {lit} s"
        );
        assert!(flashes >= 4, "{case}: the lamps flashed {flashes} times");
        let _ = GATE_LOWERS;
    }
}
