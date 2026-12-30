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
