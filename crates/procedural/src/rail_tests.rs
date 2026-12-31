//! Railway track a TerrainPath lays when its Surface is Track: the
//! ballast bed, the rails at standard gauge, the ties and what holds the
//! rails on them, for each railway preset.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::Generators;
use crate::paths::{PathPreset, PathSettings};
use crate::rail;
use glam::DVec3;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A straight 120-unit (42 m) TerrainPath along X, set up as `preset`.
fn railway(world: &mut World, preset: PathPreset) -> InstanceId {
    railway_through(world, preset, &[(-60.0, 0.0), (60.0, 0.0)])
}

/// A TerrainPath through `points` (x, z), set up as `preset`.
fn railway_through(world: &mut World, preset: PathPreset, points: &[(f32, f32)]) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, z) in points {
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
    for (name, value) in preset.properties() {
        set(world, path, name, value);
    }
    path
}

/// The pieces `path` was made of, by name, after building it with
/// `generators` (which keep the models while they live).
fn built(
    generators: &mut Generators,
    world: &mut World,
    assets: &Assets,
    path: InstanceId,
) -> Vec<(String, InstanceId)> {
    let problems = generators.update(world, assets);
    assert!(problems.is_empty(), "{problems:?}");
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| (world.get(id).unwrap().name().to_owned(), id))
        .collect()
}

/// The corners of the piece's model, in units from its middle (a model
/// keeps them in its own frame, from -0.5 to 0.5 of its size).
fn corners(world: &World, assets: &Assets, piece: InstanceId) -> Vec<[f32; 3]> {
    let part = world.get(piece).unwrap();
    let size = part.property("Size").and_then(Value::as_vector3).unwrap();
    let mesh = part
        .property("MeshId")
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap();
    let model = assets.model_blocking(&mesh).unwrap();
    model
        .primitives
        .iter()
        .flat_map(|p| p.positions.iter())
        .map(|c| [c[0] * size.x, c[1] * size.y, c[2] * size.z])
        .collect()
}

/// Groups `values` (sorted here) into runs no more than `gap` apart, and
/// gives each run's middle.
fn clusters(mut values: Vec<f32>, gap: f32) -> Vec<f32> {
    values.sort_by(f32::total_cmp);
    let mut runs: Vec<Vec<f32>> = Vec::new();
    for v in values {
        match runs.last_mut() {
            Some(run) if v - run.last().unwrap() <= gap => run.push(v),
            _ => runs.push(vec![v]),
        }
    }
    runs.iter().map(|r| (r[0] + r[r.len() - 1]) / 2.0).collect()
}

fn piece(pieces: &[(String, InstanceId)], name: &str) -> InstanceId {
    pieces
        .iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no {name} in {pieces:?}"))
        .1
}

#[test]
fn the_railway_presets_lay_track_not_paint() {
    for preset in PathPreset::ALL {
        let mut world = World::new();
        let path = railway(&mut world, preset);
        let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        assert_eq!(
            preset.rail(),
            settings.surface == crate::paths::Surface::Track
        );
        if preset.rail() {
            assert!(settings.builds(), "{preset:?} builds its bed");
            assert!(!preset.paved(), "{preset:?} is not a road");
            assert_eq!(settings.center_line, crate::paths::Line::None);
            assert!(!settings.curbs && !settings.edge_lines);
        }
    }
    let mut world = World::new();
    let double = railway(&mut world, PathPreset::DoubleTrack);
    let settings = PathSettings::of(world.get(double).unwrap()).unwrap();
    assert_eq!(settings.tracks, 2);
    let middles = rail::track_middles(&settings);
    assert_eq!(middles.len(), 2);
    assert!(
        (middles[0] + middles[1]).abs() < 1e-9,
        "centred: {middles:?}"
    );
    assert!((middles[1] - middles[0] - rail::TRACK_SPACING).abs() < 1e-6);
}

#[test]
fn the_ballast_bed_is_one_closed_shape_wide_enough_for_its_ties() {
    for preset in [
        PathPreset::Railway,
        PathPreset::Siding,
        PathPreset::DoubleTrack,
    ] {
        let mut world = World::new();
        let path = railway(&mut world, preset);
        let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        let bed = rail::bed(&settings);
        // Anticlockwise: a positive area by the shoelace sum.
        let area: f64 = (0..bed.len())
            .map(|i| {
                let (a, b) = (bed[i], bed[(i + 1) % bed.len()]);
                a.x * b.y - b.x * a.y
            })
            .sum::<f64>()
            / 2.0;
        assert!(area > 0.0, "{preset:?}: {area}");
        // Mirrored about the line.
        let (left, right) = bed
            .iter()
            .fold((0.0_f64, 0.0_f64), |(l, r), p| (l.min(p.x), r.max(p.x)));
        assert!((left + right).abs() < 1e-9, "{preset:?}");
        // Its top under the rails, past the outer ties' ends.
        let top = bed.iter().fold(f64::MIN, |t, p| t.max(p.y));
        assert!(top > 0.0 && top < rail::rail_top(&settings), "{preset:?}");
        let middles = rail::track_middles(&settings);
        let outmost = middles.iter().fold(0.0_f64, |a, m| a.max(m.abs()));
        let flat: Vec<f64> = bed
            .iter()
            .filter(|p| (p.y - top).abs() < 1e-9)
            .map(|p| p.x.abs())
            .collect();
        // (The top also has a point under each end of each track's ties,
        // so it can tilt with each track on a curve.)
        let tie_end = outmost + 1.3 / 0.35;
        let ends = flat.iter().fold(0.0_f64, |a, x| a.max(*x));
        assert!(
            ends > tie_end,
            "{preset:?}: the top ends at {flat:?}, the ties at {tie_end}"
        );
        // And under the ground at the bottom.
        assert!(bed.iter().any(|p| p.y < 0.0));
    }
}

#[test]
fn a_railway_lays_two_rails_at_standard_gauge_on_concrete_ties() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world, PathPreset::Railway);
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let names: Vec<&str> = pieces.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "Surface",
            "BallastStones",
            "Rails",
            "RailHeads",
            "RailRust",
            "Ties",
            "RailPads",
            "RailClips",
            "RailShoulders",
            "BufferBeams",
            "BufferFrames",
            "Buffers",
            "BufferLamps"
        ]
    );
    let property = |name: &str, property: &str| {
        world
            .get(piece(&pieces, name))
            .unwrap()
            .property(property)
            .cloned()
    };
    assert_eq!(property("Surface", "CanCollide"), Some(Value::Bool(true)));
    assert_eq!(property("Rails", "CanCollide"), Some(Value::Bool(false)));

    // The two bands the wheels run on, across the line (the model's Z):
    // their middles a rail's head apart more than the gauge.
    let heads = corners(&world, &assets, piece(&pieces, "RailHeads"));
    let across = clusters(heads.iter().map(|c| c[2]).collect(), 0.5);
    assert_eq!(across.len(), 2, "{across:?}");
    let apart = f64::from(across[1] - across[0]) * 0.35;
    assert!((apart - (rail::GAUGE + 0.072)).abs() < 0.005, "{apart} m");

    // 42 m of ties 0.6 m apart, each three blocks of 24 corners: about 70.
    let ties = corners(&world, &assets, piece(&pieces, "Ties")).len() / 72;
    assert!((68..=72).contains(&ties), "{ties} ties");
    // Each tie's two rails get a pad.
    let pads = corners(&world, &assets, piece(&pieces, "RailPads")).len() / 24;
    assert_eq!(pads, ties * 2);
    // And a clip each side of each rail: a bent rod, not a block.
    let clips = corners(&world, &assets, piece(&pieces, "RailClips")).len();
    assert!(
        clips > ties * 4 * 24 * 2,
        "{clips} corners of clips for {ties} ties"
    );
}

#[test]
fn a_branch_line_lays_wood_ties_in_three_tones_with_tie_plates() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world, PathPreset::BranchLine);
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let names: Vec<&str> = pieces.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "Surface",
            "BallastStones",
            "Rails",
            "RailHeads",
            "RailRust",
            "WoodTies",
            "WoodTiesDark",
            "WoodTiesOld",
            "TiePlates",
            "BufferBeams",
            "BufferFrames",
            "Buffers",
            "BufferLamps"
        ]
    );
    // 42 m of ties about 0.5 m apart: about 84, one block each.
    let ties: usize = ["WoodTies", "WoodTiesDark", "WoodTiesOld"]
        .iter()
        .map(|n| corners(&world, &assets, piece(&pieces, n)).len() / 24)
        .sum();
    assert!((80..=88).contains(&ties), "{ties} ties");
    // Laid by hand: not all square to the line, nor all one length.
    let mut ends: Vec<i64> = corners(&world, &assets, piece(&pieces, "WoodTies"))
        .iter()
        .map(|c| (c[2] * 1e3).round() as i64)
        .collect();
    ends.sort_unstable();
    ends.dedup();
    assert!(ends.len() > 8, "{} tie ends", ends.len());
}

#[test]
fn a_double_track_lays_four_rails_two_tracks_apart() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world, PathPreset::DoubleTrack);
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let heads = corners(&world, &assets, piece(&pieces, "RailHeads"));
    let across = clusters(heads.iter().map(|c| c[2]).collect(), 0.5);
    assert_eq!(across.len(), 4, "{across:?}");
    let spacing = f64::from((across[2] + across[3]) - (across[0] + across[1])) / 2.0;
    assert!((spacing - rail::TRACK_SPACING).abs() < 0.01, "{spacing}");
}

#[test]
fn a_siding_is_rustier_than_a_main_line() {
    let mut world = World::new();
    let (main, siding) = (
        railway(&mut world, PathPreset::Railway),
        railway(&mut world, PathPreset::Siding),
    );
    let main = PathSettings::of(world.get(main).unwrap()).unwrap();
    let siding = PathSettings::of(world.get(siding).unwrap()).unwrap();
    assert!(siding.rail_rust > main.rail_rust);
    assert_eq!(siding.ties, rail::Ties::Wood);
    assert_eq!(main.ties, rail::Ties::Concrete);
}

#[test]
fn the_ballast_spills_past_the_beds_foot_in_a_wandering_edge() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world, PathPreset::Railway);
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let toe = rail::bed(&settings)
        .iter()
        .filter(|p| p.y == 0.0)
        .fold(0.0_f64, |a, p| a.max(p.x)) as f32;
    // The Surface's corners on the ground past its foot (the line runs
    // along X, so across is Z), by how far out each one reaches.
    let surface = piece(&pieces, "Surface");
    let middle = world
        .get(surface)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    let outside: Vec<f32> = corners(&world, &assets, surface)
        .iter()
        .map(|c| (c[2] + middle.z).abs() - toe)
        .filter(|&out| out > 0.05)
        .collect();
    assert!(!outside.is_empty(), "nothing past the foot");
    let furthest = outside.iter().fold(0.0_f32, |a, &b| a.max(b)) * 0.35;
    assert!((0.5..0.9).contains(&furthest), "{furthest} m");
    // The sheet's edge wanders: its corners lie at many distances out.
    let mut reaches: Vec<i32> = outside.iter().map(|o| (o * 10.0).round() as i32).collect();
    reaches.sort_unstable();
    reaches.dedup();
    assert!(reaches.len() > 8, "{reaches:?}");
}

/// Each corner of the piece in the world: its middle plus its model's.
fn world_corners(world: &World, assets: &Assets, piece: InstanceId) -> Vec<[f32; 3]> {
    let middle = world
        .get(piece)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    corners(world, assets, piece)
        .into_iter()
        .map(|c| [c[0] + middle.x, c[1] + middle.y, c[2] + middle.z])
        .collect()
}

/// The world corners of every piece called `name` (a long path's pieces
/// are cut into chunks along it, each its own part).
fn all_corners(
    world: &World,
    assets: &Assets,
    pieces: &[(String, InstanceId)],
    name: &str,
) -> Vec<[f32; 3]> {
    pieces
        .iter()
        .filter(|(n, _)| n == name)
        .flat_map(|&(_, id)| world_corners(world, assets, id))
        .collect()
}

#[test]
fn loose_stones_lie_past_the_spill_in_the_beds_own_colour() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world, PathPreset::Railway);
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let toe = rail::bed(&settings)
        .iter()
        .filter(|p| p.y == 0.0)
        .fold(0.0_f64, |a, p| a.max(p.x)) as f32;
    let stones = piece(&pieces, "BallastStones");
    let part = world.get(stones).unwrap();
    // Plain stone, not the bed's photograph, so they take its colour.
    let variant = match part.property("MaterialVariant") {
        Some(Value::String(v)) => v.clone(),
        _ => String::new(),
    };
    assert!(variant.is_empty(), "{variant}");
    assert_eq!(part.property("CanCollide"), Some(&Value::Bool(false)));
    let out: Vec<f32> = world_corners(&world, &assets, stones)
        .iter()
        .map(|c| (c[2].abs() - toe) * 0.35)
        .collect();
    let furthest = out.iter().fold(0.0_f32, |a, &b| a.max(b));
    assert!((0.9..1.8).contains(&furthest), "{furthest} m");
    assert!(out.iter().all(|&o| o > -0.3), "a stone under the bed");
}

#[test]
fn cant_and_the_tightest_curve_follow_the_line_speed() {
    // 11.8 V² / R mm balances a bend; two thirds of that is laid, 150 mm
    // at most, none under 40 km/h.
    assert!((rail::tightest_radius(100.0) - 455.9).abs() < 1.0);
    assert!((rail::tightest_radius(160.0) - 1167.0).abs() < 3.0);
    // A slow line bends as tightly as light rail and yards do, to 25 m.
    assert!((rail::tightest_radius(30.0) - 41.0).abs() < 1.0);
    assert_eq!(rail::tightest_radius(15.0), 25.0);
    // And the other way: the speed that goes with a curve.
    assert_eq!(rail::fastest_for(456.0), 100.0);
    assert_eq!(rail::fastest_for(41.5), 30.0);
    assert_eq!(rail::fastest_for(20.0), 0.0);
    assert_eq!(rail::cant::cant_for(100.0, 455.9), 0.15);
    assert_eq!(rail::cant::cant_for(100.0, 2000.0), 0.04);
    assert_eq!(rail::cant::cant_for(30.0, 100.0), 0.0);
    // A circle of 300 units is measured as one.
    let circle: Vec<glam::DVec3> = (0..=200)
        .map(|i| {
            let t = f64::from(i) / 200.0 * 2.0;
            glam::DVec3::new(300.0 * t.sin(), 0.0, 300.0 * (1.0 - t.cos()))
        })
        .collect();
    let tightest = rail::tightest_bend(&circle).unwrap();
    assert!((tightest - 300.0).abs() < 3.0, "{tightest}");
    // It bends right (walking along it, +Z is right of +X).
    let bends = rail::cant::bends(&circle);
    assert!(bends[100] > 0.0);
    let straight = [
        glam::DVec3::ZERO,
        glam::DVec3::X * 50.0,
        glam::DVec3::X * 100.0,
    ];
    assert_eq!(rail::tightest_bend(&straight), None);
}

/// An arc of a circle `radius` units round, `turn` radians long, from the
/// origin heading along X and bending to its right (towards +Z).
fn arc(radius: f32, turn: f32) -> Vec<(f32, f32)> {
    (0..=24)
        .map(|i| {
            let t = (i as f32 / 24.0 - 0.5) * turn;
            (radius * t.sin(), radius * (1.0 - t.cos()))
        })
        .collect()
}

/// The highest a rail's head reaches each side of the line, metres, near
/// where it crosses X = 0: (left, right).
fn rail_tops(world: &World, assets: &Assets, pieces: &[(String, InstanceId)]) -> (f32, f32) {
    let heads = all_corners(world, assets, pieces, "RailHeads");
    let top = |left: bool| {
        heads
            .iter()
            .filter(|c| c[0].abs() < 3.0 && (c[2] < 0.0) == left)
            .fold(f32::MIN, |a, c| a.max(c[1]))
            * 0.35
    };
    (top(true), top(false))
}

#[test]
fn a_curved_main_line_raises_its_outer_rail() {
    // 600 m round at 100 km/h wants 198 mm: 130 mm is laid. 170 m of arc
    // leaves it room to come on along the line.
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let points = arc(600.0 / 0.35, 0.28);
    let path = railway_through(&mut world, PathPreset::Railway, &points);
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let (left, right) = rail_tops(&world, &assets, &pieces);
    // It bends right, so its left rail is the outer, raised one.
    let cant = left - right;
    assert!((0.11..0.15).contains(&cant), "{cant} m of cant");
    // The ties tilt with it: their tops rise towards the outside.
    let ties = all_corners(&world, &assets, &pieces, "Ties");
    let near: Vec<&[f32; 3]> = ties.iter().filter(|c| c[0].abs() < 1.0).collect();
    let end_top = |left: bool| {
        near.iter()
            .filter(|c| (c[2] < -2.0) == left && (c[2] > 2.0) != left)
            .fold(f32::MIN, |a, c| a.max(c[1]))
    };
    assert!(end_top(true) > end_top(false) + 0.2, "ties don't tilt");
    // And the bed's top under them; its foot stays on the ground.
    let bed = all_corners(&world, &assets, &pieces, "Surface");
    let crest = |left: bool| {
        bed.iter()
            .filter(|c| c[0].abs() < 2.0 && (c[2] < 0.0) == left)
            .fold(f32::MIN, |a, c| a.max(c[1]))
    };
    assert!(crest(true) > crest(false) + 0.2, "the bed's top is level");
    // Its taller outer side keeps the stones' size: the texture is
    // carried round the section as far as that side grew.
    let (outer, inner) = (
        slope_density(&world, &assets, &pieces, true),
        slope_density(&world, &assets, &pieces, false),
    );
    assert!(
        (outer / inner - 1.0).abs() < 0.1 && (inner * 8.0 - 1.0).abs() < 0.1,
        "stones {outer} on the outer side, {inner} on the inner"
    );
    let lowest_foot = bed
        .iter()
        .filter(|c| c[0].abs() < 2.0 && c[1].abs() < 0.2)
        .count();
    assert!(lowest_foot > 0, "the bed's foot left the ground");

    // The same curve on a siding, laid for 20 km/h, is level; so is a
    // straight main line.
    for (preset, points) in [
        (PathPreset::Siding, points.clone()),
        (PathPreset::Railway, vec![(-200.0, 0.0), (200.0, 0.0)]),
    ] {
        let mut world = World::new();
        let path = railway_through(&mut world, preset, &points);
        let mut generators = Generators::default();
        let pieces = built(&mut generators, &mut world, &assets, path);
        let (left, right) = rail_tops(&world, &assets, &pieces);
        assert!((left - right).abs() < 0.005, "{preset:?}: {left} {right}");
    }
}

#[test]
fn each_end_of_the_track_has_a_buffer_stop_at_buffer_height() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world, PathPreset::Railway);
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let beams = piece(&pieces, "BufferBeams");
    assert_eq!(
        world.get(beams).unwrap().property("CanCollide"),
        Some(&Value::Bool(true))
    );
    // One stop just in from each end of the 120-unit line.
    let along = clusters(
        world_corners(&world, &assets, beams)
            .iter()
            .map(|c| c[0])
            .collect(),
        3.0,
    );
    assert_eq!(along.len(), 2, "{along:?}");
    assert!(along[0] < -50.0 && along[1] > 50.0, "{along:?}");
    // Two buffers on each, 1.75 m apart, their middles 1.06 m over the
    // rails' tops.
    let buffers = world_corners(&world, &assets, piece(&pieces, "Buffers"));
    let near_end: Vec<&[f32; 3]> = buffers.iter().filter(|c| c[0] > 0.0).collect();
    let across = clusters(near_end.iter().map(|c| c[2]).collect(), 1.0);
    assert_eq!(across.len(), 2, "{across:?}");
    let apart = (across[1] - across[0]) * 0.35;
    assert!((apart - 1.75).abs() < 0.02, "{apart} m apart");
    let (low, high) = near_end
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(c[1]), h.max(c[1])));
    let height = ((low + high) / 2.0) as f64 * 0.35 - rail::rail_top(&settings) * 0.35;
    assert!((height - 1.06).abs() < 0.02, "{height} m over the rails");

    // Turned off, the track just ends.
    set(&mut world, path, "BufferStops", Value::Bool(false));
    let pieces = built(&mut generators, &mut world, &assets, path);
    assert!(
        pieces.iter().all(|(n, _)| !n.starts_with("Buffer")),
        "{pieces:?}"
    );
}

/// Units of texture per unit across, up and down the bed's side, on the
/// left (`left`) or right side near X = 0: how big its stones look.
fn slope_density(
    world: &World,
    assets: &Assets,
    pieces: &[(String, InstanceId)],
    left: bool,
) -> f32 {
    let (mut texture, mut length) = (0.0_f32, 0.0_f32);
    for (_, id) in pieces.iter().filter(|(n, _)| n == "Surface") {
        let part = world.get(*id).unwrap();
        let size = part.property("Size").and_then(Value::as_vector3).unwrap();
        let middle = part
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        let mesh = part
            .property("MeshId")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap();
        let model = assets.model_blocking(&mesh).unwrap();
        for p in &model.primitives {
            let at = |i: u32| {
                let c = p.positions[i as usize];
                glam::Vec3::new(
                    c[0] * size.x + middle.x,
                    c[1] * size.y + middle.y,
                    c[2] * size.z + middle.z,
                )
            };
            for t in p.indices.chunks(3) {
                let [a, b, c] = [at(t[0]), at(t[1]), at(t[2])];
                let n = (b - a).cross(c - a).normalize_or_zero();
                let mid = (a + b + c) / 3.0;
                // A side: tilted well off level and off upright, above
                // the ground, near the middle of the arc.
                if mid.x.abs() > 20.0 || mid.y < 0.05 || n.y.abs() > 0.9 || n.y.abs() < 0.3 {
                    continue;
                }
                if (n.z < 0.0) != left {
                    continue;
                }
                // Each edge's length up the side against its texture's.
                for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                    let (p0, p1) = ([a, b, c][i], [a, b, c][j]);
                    // Straight up the side, not along the line.
                    let rise = (p1.y - p0.y).abs();
                    if rise < 0.05 || (p1.x - p0.x).abs() > 0.1 * p0.distance(p1) {
                        continue;
                    }
                    let (u0, u1) = (p.uvs[t[i] as usize], p.uvs[t[j] as usize]);
                    texture += (u1[1] - u0[1]).abs();
                    length += p0.distance(p1);
                }
            }
        }
    }
    assert!(length > 0.0, "no side found");
    texture / length
}

#[test]
fn a_station_lays_platforms_at_their_real_height_beside_its_track() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    // 140 m of straight main line, a 60 m station in its middle.
    let path = railway_through(
        &mut world,
        PathPreset::Railway,
        &[(-200.0, 0.0), (200.0, 0.0)],
    );
    set(&mut world, path, "Platforms", platforms("Both"));
    set(
        &mut world,
        path,
        "PlatformLength",
        Value::Number(60.0 / 0.35),
    );
    set(
        &mut world,
        path,
        "StationName",
        Value::String("Elm Park".into()),
    );
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    assert_eq!(
        world
            .get(piece(&pieces, "PlatformWalls"))
            .unwrap()
            .property("CanCollide"),
        Some(&Value::Bool(true))
    );
    let paving = all_corners(&world, &assets, &pieces, "PlatformPaving");
    // Its top 0.76 m over the rails' tops.
    let top = paving.iter().fold(f32::MIN, |a, c| a.max(c[1])) as f64 * 0.35;
    let over = top - rail::rail_top(&settings) * 0.35;
    assert!((over - 0.76).abs() < 0.01, "{over} m over the rails");
    // 60 m long, ramps and all, and down to the ground at its ends.
    let (low, high) = paving
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(c[0]), h.max(c[0])));
    let long = (high - low) * 0.35;
    assert!((long - 60.0).abs() < 0.5, "{long} m long");
    let end_top = paving
        .iter()
        .filter(|c| (c[0] - low).abs() < 0.1)
        .fold(f32::MIN, |a, c| a.max(c[1]))
        * 0.35;
    assert!(end_top < 0.1, "its end stands {end_top} m up");
    // Its edge 1.65 m from the track's middle, on both sides.
    let coping = all_corners(&world, &assets, &pieces, "PlatformEdgeLine");
    for left in [true, false] {
        let edge = coping
            .iter()
            .filter(|c| (c[2] < 0.0) == left)
            .fold(f32::MAX, |a, c| a.min(c[2].abs()))
            * 0.35;
        assert!((edge - 1.65).abs() < 0.01, "edge {edge} m out");
    }
    // A modern canopy over its middle, its name on boards, and what makes
    // it a station.
    for name in [
        "CanopyRoof",
        "CanopyFascia",
        "CanopyLights",
        "StationNameBoards",
        "StationClockFaces",
        "StationHelpPoints",
        "TicketMachines",
        "WayOutSignsAhead",
        "PlatformTactile",
        "PlatformFence",
        "PlatformWallGrime",
    ] {
        assert!(
            pieces.iter().any(|(n, _)| n == name),
            "no {name}: {pieces:?}"
        );
    }
    // The coping overhangs its brick wall.
    let walls = all_corners(&world, &assets, &pieces, "PlatformWalls");
    let wall_front = walls
        .iter()
        .filter(|c| c[2] > 0.0)
        .fold(f32::MAX, |a, c| a.min(c[2]))
        * 0.35;
    let coping_front = all_corners(&world, &assets, &pieces, "PlatformEdgeLine")
        .iter()
        .filter(|c| c[2] > 0.0)
        .fold(f32::MAX, |a, c| a.min(c[2]))
        * 0.35;
    assert!(
        (wall_front - coping_front - 0.06).abs() < 0.01,
        "{wall_front} {coping_front}"
    );

    // A traditional canopy hangs a valance; with none, a waiting shelter
    // stands on each platform.
    set(
        &mut world,
        path,
        "PlatformCanopy",
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "TerrainPathPlatformCanopy".into(),
            item: "Traditional".into(),
        }),
    );
    let pieces = built(&mut generators, &mut world, &assets, path);
    assert!(pieces.iter().any(|(n, _)| n == "CanopyValance"));
    assert!(pieces.iter().all(|(n, _)| n != "ShelterGlass"));
    set(
        &mut world,
        path,
        "PlatformCanopy",
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "TerrainPathPlatformCanopy".into(),
            item: "None".into(),
        }),
    );
    let pieces = built(&mut generators, &mut world, &assets, path);
    assert!(pieces.iter().all(|(n, _)| !n.starts_with("Canopy")));
    assert!(pieces.iter().any(|(n, _)| n == "ShelterGlass"));

    // No station: no platforms.
    set(&mut world, path, "Platforms", platforms("None"));
    let pieces = built(&mut generators, &mut world, &assets, path);
    assert!(
        pieces.iter().all(|(n, _)| !n.starts_with("Platform")
            && !n.starts_with("Station")
            && !n.starts_with("Shelter")),
        "{pieces:?}"
    );
}

#[test]
fn people_can_stand_under_either_canopy_only_its_columns_get_in_the_way() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway_through(
        &mut world,
        PathPreset::Railway,
        &[(-200.0, 0.0), (200.0, 0.0)],
    );
    set(&mut world, path, "Platforms", platforms("Both"));
    let mut generators = Generators::default();
    for style in ["Modern", "Traditional"] {
        set(
            &mut world,
            path,
            "PlatformCanopy",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "TerrainPathPlatformCanopy".into(),
                item: style.into(),
            }),
        );
        let pieces = built(&mut generators, &mut world, &assets, path);
        for (name, id) in pieces
            .iter()
            .filter(|(n, _)| n == "CanopySteel" || n == "CanopyColumns")
        {
            let part = world.get(*id).unwrap();
            if part.property("CanCollide") != Some(&Value::Bool(true)) {
                continue;
            }
            let Some(Value::String(mesh)) = part.property("MeshId") else {
                panic!("{name} has no model");
            };
            let model = assets.model_ready(mesh).unwrap();
            // Without pieces of its own a model collides as one hull
            // round everything: here, the whole canopy.
            assert!(!model.collision.is_empty(), "{style} {name}: one hull");
            for solid in &model.collision {
                let (low, high) = solid
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(c[2]), h.max(c[2])));
                assert!(
                    (high - low) * 0.35 < 0.4,
                    "{style} {name}: a solid {} m across",
                    (high - low) * 0.35
                );
            }
        }
    }
}

fn platforms(item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "TerrainPathPlatforms".into(),
        item: item.into(),
    })
}

#[test]
fn an_underground_metro_station_is_level_with_a_metro_floor_under_its_lit_vault() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway_through(
        &mut world,
        PathPreset::DoubleTrack,
        &[(-300.0, 0.0), (300.0, 0.0)],
    );
    set(&mut world, path, "Platforms", platforms("Both"));
    set(
        &mut world,
        path,
        "StationStyle",
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "TerrainPathStationStyle".into(),
            item: "Underground".into(),
        }),
    );
    set(
        &mut world,
        path,
        "StationName",
        Value::String("Harbour Square".into()),
    );
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let tiles = all_corners(&world, &assets, &pieces, "PlatformHexTiles");
    // Its floor level with a metro car's, all the way to its ends.
    let rail = rail::rail_top(&settings) * 0.35;
    let (low, high) = tiles
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(c[1]), h.max(c[1])));
    let over = f64::from(high) * 0.35 - rail;
    assert!((over - 1.04).abs() < 0.01, "{over} m over the rails");
    assert!(
        f64::from(high - low) * 0.35 < 0.05,
        "it isn't level: {low} to {high}"
    );
    for name in [
        "PlatformGranite",
        "PlatformEdgeLights",
        "StationVault",
        "StationEndWalls",
        "StationTunnels",
        "StationTunnelEnds",
        "StationTrackBed",
        "StationWalkway",
        "StationMezzanine",
        "StationPylons",
        "StationNameBoards",
        "EscalatorSteps",
        "EscalatorHandrails",
    ] {
        assert!(
            pieces.iter().any(|(n, _)| n == name),
            "no {name}: {pieces:?}"
        );
    }
    // None of a main-line station's fittings.
    for name in ["PlatformFence", "CanopyRoof", "PlatformCoping"] {
        assert!(!pieces.iter().any(|(n, _)| n == name), "a {name}");
    }
    // The vault high over the tracks, and lights under it.
    let vault = all_corners(&world, &assets, &pieces, "StationVault");
    let crown = vault.iter().fold(f32::MIN, |a, c| a.max(c[1])) as f64 * 0.35 - rail;
    assert!(crown > 7.0 && crown < 11.0, "its crown {crown} m up");
    let lights = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| world.get(id).unwrap().name() == "StationLight")
        .count();
    assert!(lights >= 10, "{lights} lights");
}

#[test]
fn an_underground_station_gives_its_signs_spots_on_its_platforms() {
    let mut world = World::new();
    let path = railway_through(
        &mut world,
        PathPreset::DoubleTrack,
        &[(-300.0, 0.0), (300.0, 0.0)],
    );
    set(&mut world, path, "Platforms", platforms("Both"));
    set(
        &mut world,
        path,
        "StationStyle",
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "TerrainPathStationStyle".into(),
            item: "Underground".into(),
        }),
    );
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let line = [
        glam::DVec3::new(-300.0, 0.0, 0.0),
        glam::DVec3::new(300.0, 0.0, 0.0),
    ];
    let spots = rail::station_sign_spots(&settings, &line, false);
    // Per platform, the arrival board's two faces and a pylon.
    for k in 0..2 {
        let names: Vec<&str> = spots
            .iter()
            .filter(|s| s.platform == k)
            .map(|s| s.name)
            .collect();
        assert_eq!(names, ["ArrivalBoard", "ArrivalBoard", "StationPylon"]);
    }
    let rail = rail::rail_top(&settings);
    for spot in &spots {
        // Over a platform, not over the tracks (4.1 m apart, so their
        // middles 2.05 m out) and inside the 100 m station.
        let out = spot.at.z.abs() * 0.35;
        assert!(out > 2.05 + 1.5, "{} {out} m out", spot.name);
        assert!(spot.at.x.abs() * 0.35 < 50.0, "{}", spot.name);
        let up = (spot.at.y - rail) * 0.35;
        match spot.name {
            "ArrivalBoard" => {
                assert!(spot.facing.x.abs() > 0.99, "read along the platform");
                assert!((3.0..5.0).contains(&up), "board {up} m over the rails");
            }
            _ => assert!(up < 1.5, "pylon foot {up} m over the rails"),
        }
    }
}

/// Flat terrain round the origin, its ground at Y 0, and a block `size`
/// standing on it there: the sample scenes' red Block is 4 by 2 by 3.
fn flat_ground_with_a_block(world: &mut World, size: Vector3) {
    let workspace = world.workspace();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(workspace)).unwrap();
    set(
        world,
        terrain,
        "Position",
        Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
    );
    set(
        world,
        terrain,
        "Size",
        Value::Vector3(Vector3::new(800.0, 100.0, 800.0)),
    );
    let data = axcenity_core::TerrainData::flat(401, 401, 0.0).unwrap();
    world.set_terrain(terrain, std::sync::Arc::new(data));
    let block = world.create(ClassName::Part).unwrap();
    world.set_parent(block, Some(workspace)).unwrap();
    set(
        world,
        block,
        "Position",
        Value::Vector3(Vector3::new(0.0, size.y / 2.0 - 1.0, 0.0)),
    );
    set(world, block, "Size", Value::Vector3(size));
    set(world, block, "Anchored", Value::Bool(true));
}

/// How far `p` is from `line` seen from above, and the line's height
/// nearest it.
fn off_line(line: &[glam::Vec3], p: [f32; 3]) -> (f32, f32) {
    let at = glam::Vec2::new(p[0], p[2]);
    line.windows(2)
        .map(|w| {
            let (a, b) = (
                glam::Vec2::new(w[0].x, w[0].z),
                glam::Vec2::new(w[1].x, w[1].z),
            );
            let t = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
            (at.distance(a + (b - a) * t), w[0].y + (w[1].y - w[0].y) * t)
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .unwrap()
}

#[test]
fn the_rails_run_level_and_true_over_a_small_block_under_the_track() {
    // A train can't climb a step: the sample scenes' small Block, hidden
    // under the ballast where a track is drawn over it (often at a
    // joined track's middle point), was ridden over in a 0.35 m hump
    // that looked like the rails jogging sideways. Single and double
    // track, straight through a middle point and round a curve.
    let straight = [(-230.0, 0.0), (20.0, 0.0), (230.0, 0.0)];
    let curve = [(-150.0, 40.0), (0.0, 0.0), (150.0, 40.0)];
    for preset in [PathPreset::Railway, PathPreset::DoubleTrack] {
        for points in [&straight[..], &curve[..]] {
            let mut world = World::new();
            let assets = Assets::new(std::env::temp_dir());
            flat_ground_with_a_block(&mut world, Vector3::new(4.0, 2.0, 3.0));
            let path = railway_through(&mut world, preset, points);
            set(&mut world, path, "LineSpeed", Value::Number(40.0));
            let mut generators = Generators::default();
            let pieces = built(&mut generators, &mut world, &assets, path);
            // The train's own path: level all along, and on the drawn
            // line.
            let line = crate::paths::road_line(&world, path, crate::roads::SPACING).unwrap();
            let (low, high) = line
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
            assert!(high - low < 0.05, "{preset:?} {points:?}: {low}..{high}");
            // Every rail head keeps its distance from the line and its
            // height over it, past the block too.
            let middles = rail::track_middles(&PathSettings::of(world.get(path).unwrap()).unwrap());
            let heads = all_corners(&world, &assets, &pieces, "RailHeads");
            let across = clusters(heads.iter().map(|&p| off_line(&line, p).0).collect(), 0.2);
            assert_eq!(
                across.len(),
                middles.len(),
                "{preset:?} {points:?}: {across:?}"
            );
            let heights = clusters(
                heads.iter().map(|&p| p[1] - off_line(&line, p).1).collect(),
                0.05,
            );
            assert_eq!(heights.len(), 1, "{preset:?} {points:?}: {heights:?}");
        }
    }
}

#[test]
fn a_railway_still_lies_on_a_block_wide_enough_for_its_bed() {
    // A baseplate under the whole track carries it on its top.
    let mut world = World::new();
    flat_ground_with_a_block(&mut world, Vector3::new(120.0, 2.0, 120.0));
    let path = railway_through(
        &mut world,
        PathPreset::Railway,
        &[(-40.0, 0.0), (40.0, 0.0)],
    );
    let line = crate::paths::road_line(&world, path, crate::roads::SPACING).unwrap();
    let middle = line
        .iter()
        .min_by(|a, b| a.x.abs().total_cmp(&b.x.abs()))
        .unwrap();
    assert!((middle.y - 1.0).abs() < 0.05, "{middle}");
}

/// The world triangles of every piece called `name`.
fn all_triangles(
    world: &World,
    assets: &Assets,
    pieces: &[(String, InstanceId)],
    name: &str,
) -> Vec<[glam::Vec3; 3]> {
    let mut out = Vec::new();
    for &(_, id) in pieces.iter().filter(|(n, _)| n == name) {
        let part = world.get(id).unwrap();
        let size = part.property("Size").and_then(Value::as_vector3).unwrap();
        let middle = part
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        let mesh = part
            .property("MeshId")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap();
        let model = assets.model_blocking(&mesh).unwrap();
        for p in &model.primitives {
            let at = |k: u32| {
                let c = p.positions[k as usize];
                glam::Vec3::new(
                    c[0] * size.x + middle.x,
                    c[1] * size.y + middle.y,
                    c[2] * size.z + middle.z,
                )
            };
            for t in p.indices.chunks_exact(3) {
                out.push([at(t[0]), at(t[1]), at(t[2])]);
            }
        }
    }
    out
}

/// The highest a set of triangles reaches straight over or under each
/// point seen from above, looked up by 2-unit squares.
struct Heights {
    cells: std::collections::HashMap<(i32, i32), Vec<[glam::Vec3; 3]>>,
}

impl Heights {
    fn new(triangles: Vec<[glam::Vec3; 3]>) -> Self {
        let mut cells: std::collections::HashMap<(i32, i32), Vec<[glam::Vec3; 3]>> =
            std::collections::HashMap::new();
        let cell = |v: f32| (v / 2.0).floor() as i32;
        for t in triangles {
            let (lo, hi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            for i in cell(lo.x)..=cell(hi.x) {
                for k in cell(lo.z)..=cell(hi.z) {
                    cells.entry((i, k)).or_default().push(t);
                }
            }
        }
        Self { cells }
    }

    fn top(&self, x: f32, z: f32) -> Option<f32> {
        let key = ((x / 2.0).floor() as i32, (z / 2.0).floor() as i32);
        let mut best: Option<f32> = None;
        for [a, b, c] in self.cells.get(&key)? {
            let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
            if d.abs() < 1e-9 {
                continue;
            }
            let l1 = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
            let l2 = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
            let l3 = 1.0 - l1 - l2;
            if l1 < -1e-4 || l2 < -1e-4 || l3 < -1e-4 {
                continue;
            }
            let y = l1 * a.y + l2 * b.y + l3 * c.y;
            best = Some(best.map_or(y, |b: f32| b.max(y)));
        }
        best
    }
}

/// The world corners of every piece called `name` on a face turned up
/// (a tie's top, not its sides or ends).
fn top_corners(
    world: &World,
    assets: &Assets,
    pieces: &[(String, InstanceId)],
    name: &str,
) -> Vec<glam::Vec3> {
    let mut out = Vec::new();
    for &(_, id) in pieces.iter().filter(|(n, _)| n == name) {
        let part = world.get(id).unwrap();
        let size = part.property("Size").and_then(Value::as_vector3).unwrap();
        let middle = part
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        let size = glam::Vec3::new(size.x, size.y, size.z);
        let middle = glam::Vec3::new(middle.x, middle.y, middle.z);
        let mesh = part
            .property("MeshId")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap();
        let model = assets.model_blocking(&mesh).unwrap();
        // Fitting a model into its cube scaled its normals by its size.
        let normal_scale = model.normal_scale();
        for p in &model.primitives {
            for (c, n) in p.positions.iter().zip(&p.normals) {
                let n = (glam::Vec3::from(*n) / normal_scale).normalize_or_zero();
                if n.y > 0.9 {
                    out.push(glam::Vec3::from(*c) * size + middle);
                }
            }
        }
    }
    out
}

#[test]
fn no_rail_or_tie_lies_under_the_bed_on_a_curve_either_way() {
    // Paul's curved double metro track, 2026-12-30: each track's low side
    // was buried in the bed, which tilted as one plane.
    let assets = Assets::new(std::env::temp_dir());
    for preset in [PathPreset::Railway, PathPreset::DoubleTrack] {
        for radius in [0.0, 300.0, 1000.0] {
            for way in [1.0f32, -1.0] {
                let mut world = World::new();
                let points: Vec<(f32, f32)> = if radius == 0.0 {
                    vec![(-200.0, 0.0), (200.0, 0.0)]
                } else {
                    arc(radius / 0.35, 0.5)
                        .into_iter()
                        .map(|(x, z)| (x, z * way))
                        .collect()
                };
                let path = railway_through(&mut world, preset, &points);
                let mut generators = Generators::default();
                let pieces = built(&mut generators, &mut world, &assets, path);
                let bed = Heights::new(all_triangles(&world, &assets, &pieces, "Surface"));
                let case = format!("{preset:?}, radius {radius} m, bending {way}");
                // Every corner of a rail stands over the bed: on its pad
                // on a tie whose top is 40 mm over the bed's.
                for c in all_corners(&world, &assets, &pieces, "Rails") {
                    if let Some(top) = bed.top(c[0], c[2]) {
                        let over = (c[1] - top) * 0.35;
                        assert!(over > 0.03, "{case}: a rail {over} m over the bed at {c:?}");
                    }
                }
                // And every tie's top shows over it (between the rails,
                // where a concrete tie is thinner, by 10 mm).
                let ties = top_corners(&world, &assets, &pieces, "Ties");
                assert!(ties.len() > 100, "{case}");
                for c in ties {
                    if let Some(top) = bed.top(c.x, c.z) {
                        let over = (c.y - top) * 0.35;
                        assert!(
                            over > 0.005,
                            "{case}: a tie's top {over} m over the bed at {c}"
                        );
                    }
                }
            }
        }
    }
}

/// A railway through `points` (x, y, z units) laid as `preset` at the
/// heights drawn, with a station named `name` `at` of the way along.
fn railway_at_heights(
    world: &mut World,
    preset: PathPreset,
    points: &[(f32, f32, f32)],
    name: &str,
    at: f64,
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
    for (key, value) in preset.properties() {
        set(world, path, key, value);
    }
    set(world, path, "FollowGround", Value::Bool(false));
    set(world, path, "Platforms", platforms("Both"));
    set(world, path, "PlatformAt", Value::Number(at));
    set(world, path, "StationName", Value::String(name.to_owned()));
    path
}

#[test]
fn a_lines_train_keeps_every_bogie_on_its_rails_up_slopes_and_round_curves() {
    // Paul, 2026-12-30: a metro "strangely elevated going up inclines",
    // leaving its track where a curve began.
    for mode in ["Metro", "Train"] {
        every_bogie_on_its_rails(mode, 0.0);
    }
    // A curve drawn on from a track's end used to start as far down as
    // the buffer stop's top and climb out over its length (fixed in the
    // drawing tool); projects already have some, and trains keep to them.
    every_bogie_on_its_rails("Metro", 1.0 / 0.35);
}

/// Runs a `mode` line's trains for a quarter of an hour over a level
/// stretch, up 1 in 40 and round a curve to an end stop and back, and
/// checks every bogie stands on its two rails' heads all the while. The
/// second railway starts `low` units under the first's end.
fn every_bogie_on_its_rails(mode: &str, low: f32) {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let first = railway_at_heights(
        &mut world,
        PathPreset::DoubleTrack,
        &[(0.0, 0.0, 0.0), (1000.0, 0.0, 0.0)],
        "Elm Park",
        0.2,
    );
    // Up 1 in 40 (10 units over 400), then round a curve to the left.
    let second = railway_at_heights(
        &mut world,
        PathPreset::DoubleTrack,
        &[
            (1000.0, -low, 0.0),
            (1200.0, 0.0, 0.0),
            (1600.0, 10.0, 0.0),
            (1900.0, 10.0, -150.0),
            (2000.0, 10.0, -500.0),
        ],
        "Harbor Point",
        0.85,
    );
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(
        &mut world,
        line,
        "LineName",
        Value::String("Copper Line".into()),
    );
    set(&mut world, line, "Every", Value::Number(2.0));
    let kind = Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "TransitMode".into(),
        item: mode.into(),
    });
    set(&mut world, line, "Mode", kind);
    let far = crate::paths::road_line(&world, second, crate::roads::SPACING).unwrap();
    let harbor = far[far.len() * 85 / 100];
    for at in [
        Vector3::new(210.0, 0.0, 20.0),
        Vector3::new(harbor.x + 20.0, harbor.y, harbor.z),
    ] {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(&mut world, stop, "Position", Value::Vector3(at));
    }
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let mut heads = Vec::new();
    for path in [first, second] {
        let pieces: Vec<(String, InstanceId)> = world
            .get(path)
            .unwrap()
            .children()
            .iter()
            .map(|&id| (world.get(id).unwrap().name().to_owned(), id))
            .collect();
        heads.extend(all_triangles(&world, &assets, &pieces, "RailHeads"));
    }
    let heads = Heights::new(heads);
    let holder = axcenity_core::spline::made_children(&world, line)
        .into_iter()
        .find(|&id| world.get(id).unwrap().class() == ClassName::Model)
        .unwrap();
    // The stretches of the line that cross over between its tracks.
    let route = crate::transit::line_route(&world, line).route.unwrap();
    let crossing_over: Vec<DVec3> = route
        .legs
        .iter()
        .flat_map(|leg| {
            leg.crossovers.iter().flat_map(move |&(from, to)| {
                leg.line
                    .iter()
                    .zip(&leg.alongs)
                    .filter(move |&(_, &a)| a >= from && a <= to)
                    .map(|(&p, _)| p)
            })
        })
        .collect();
    assert!(
        !crossing_over.is_empty(),
        "the line crosses over at its ends"
    );
    let start = 1_798_000_000.0;
    generators.run_transit(&mut world, start - 0.5, true);
    let (mut worst, mut worst_at, mut off_rail) = (0.0_f64, String::new(), 0);
    let (mut bridged, mut over_crossovers) = (0, 0);
    let mut t = start;
    while t < start + 900.0 {
        generators.run_trains(&mut world, t, true, true);
        for (car, bogies) in generators
            .trains
            .bogies_of(&world, holder)
            .iter()
            .enumerate()
        {
            for (bogie, &(at, across, _)) in bogies.iter().enumerate() {
                // The rails' heads either side of the bogie's middle.
                let half = (1.435 / 2.0 + 0.036) / 0.35;
                let way = DVec3::new(across.z, 0.0, -across.x);
                let tops: Vec<f32> = [-half, half]
                    .iter()
                    .filter_map(|&s| {
                        let p = at + across * s;
                        heads.top(p.x as f32, p.z as f32).or_else(|| {
                            // Over a frog's gap, where a crossover's rail
                            // crosses this one, the wheel rolls on from
                            // the head behind it to the one ahead.
                            let nearest = |toward: f64| {
                                (1..=(FROG_GAP_REACH / 0.35 / 0.1) as usize).find_map(|k| {
                                    let q = p + way * (toward * 0.1 * k as f64);
                                    heads.top(q.x as f32, q.z as f32)
                                })
                            };
                            let (behind, ahead) = (nearest(-1.0)?, nearest(1.0)?);
                            bridged += 1;
                            Some((behind + ahead) / 2.0)
                        })
                    })
                    .collect();
                if tops.len() < 2 {
                    off_rail += 1;
                    continue;
                }
                // Both wheels on rails while it crosses over: the
                // crossover's own rails.
                if crossing_over
                    .iter()
                    .any(|q| (q.x - at.x).hypot(q.z - at.z) < 2.0)
                {
                    over_crossovers += 1;
                }
                let rail = f64::from(tops[0] + tops[1]) / 2.0;
                let gap = (at.y - rail) * 0.35;
                if gap.abs() > worst.abs() {
                    worst = gap;
                    worst_at = format!("car {car} bogie {bogie} at {at:.1} ({t})");
                }
            }
        }
        t += 1.0;
    }
    assert!(!worst_at.is_empty(), "{mode}: no bogie on its rails");
    assert!(
        worst.abs() < 0.03,
        "{mode}: a bogie {worst} m off its rails: {worst_at}"
    );
    assert_eq!(
        off_rail, 0,
        "{mode}: bogies with no rail under them ({bridged} wheels over frogs' gaps)"
    );
    assert!(
        over_crossovers > 0,
        "{mode}: no bogie ran on a crossover's rails"
    );
}

/// How far (metres) a wheel reaches each way over a frog's gap: from the
/// head behind it to the one ahead (a crossover's rail crossing halves a
/// gap about a metre long).
const FROG_GAP_REACH: f64 = 0.7;

#[test]
fn a_line_whose_track_ends_too_soon_past_its_end_stop_says_so() {
    // The coordinator, 2026-12-30: "a train never runs past the end of its
    // track or through a buffer stop. If a line is too short for the
    // train, the tools should say so."
    let made = |end: f32| {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        railway_at_heights(
            &mut world,
            PathPreset::DoubleTrack,
            &[(0.0, 0.0, 0.0), (1000.0, 0.0, 0.0)],
            "Elm Park",
            0.2,
        );
        let second = railway_at_heights(
            &mut world,
            PathPreset::DoubleTrack,
            &[(1000.0, 0.0, 0.0), (end, 0.0, 0.0)],
            "Harbor Point",
            0.5,
        );
        let line = world.create(ClassName::TransitLine).unwrap();
        world.set_parent(line, Some(world.workspace())).unwrap();
        set(
            &mut world,
            line,
            "LineName",
            Value::String("Copper Line".into()),
        );
        let far = crate::paths::road_line(&world, second, crate::roads::SPACING).unwrap();
        let harbor = far[far.len() / 2];
        for at in [
            Vector3::new(210.0, 0.0, 20.0),
            Vector3::new(harbor.x, 0.0, 20.0),
        ] {
            let stop = world.create(ClassName::TransitStop).unwrap();
            world.set_parent(stop, Some(line)).unwrap();
            set(&mut world, stop, "Position", Value::Vector3(at));
        }
        let mut generators = Generators::default();
        generators.update(&mut world, &assets)
    };
    let fits = made(1600.0);
    assert!(
        !fits.iter().any(|p| p.contains("doesn't fit on the track")),
        "{fits:?}"
    );
    let short = made(1250.0);
    assert!(
        short.iter().any(|p| p.contains("doesn't fit on the track")),
        "{short:?}"
    );
}

#[test]
fn nothing_but_its_door_leaves_stands_in_a_cars_doorway() {
    // Paul, 2026-12-30: a sign stayed hanging in the doorway as the doors
    // opened. Nothing of the car itself may be in a doorway, inside or
    // out, from just over its floor to its head: when the leaves slide
    // away, whatever was there would be left in the air.
    use crate::rail::stock::Stock;
    for stock in [Stock::Regional, Stock::Metro] {
        let sizes = stock.sizes();
        let floor = match stock {
            Stock::Metro => crate::rail::stock::metro::FLOOR,
            // Its doorway's sill (`trim::DOOR_BOTTOM`).
            Stock::Regional => 1.12,
        };
        for cab in [true, false] {
            let mut found: std::collections::BTreeMap<&str, usize> = Default::default();
            for part in &stock.car(cab).parts {
                let p = &part.body.positions;
                for t in part.body.indices.chunks(3) {
                    // Its middle, metres.
                    let c = t
                        .iter()
                        .map(|&k| glam::Vec3::from(p[k as usize]))
                        .sum::<glam::Vec3>()
                        / 3.0
                        * 0.35;
                    let (x, y, z) = (f64::from(c.x), f64::from(c.y), f64::from(c.z).abs());
                    let in_doorway = sizes
                        .doorways
                        .iter()
                        .any(|d| (x - d).abs() < sizes.door_half - 0.03);
                    if in_doorway
                        && y > floor + 0.1
                        && y < sizes.door_top - 0.05
                        && z > sizes.half_width - 0.3
                        && z < sizes.half_width + 0.12
                    {
                        *found.entry(part.name).or_default() += 1;
                    }
                }
            }
            assert!(
                found.is_empty(),
                "{stock:?} (cab {cab}): {found:?} in a doorway"
            );
        }
    }
}

#[test]
fn every_wheel_stays_on_its_rails_round_the_tightest_curve_a_railway_takes() {
    // Paul has seen trains leave their track. A car's bogies used to be
    // part of its body, turned with it: round a tight curve the body cuts
    // across the rails and so did they, their wheels off the rails' heads.
    // Each bogie now pivots under its car, turned to the track under it.
    for stock in ["Regional", "Metro"] {
        wheels_on_rails_round_a_tight_curve(stock);
    }
}

/// Runs a `stock` Train for three minutes along a slow railway that turns
/// back round a curve as tight as a railway takes (25 m, its line speed
/// 15 km/h), and checks every wheel's tread stands on a rail's head.
fn wheels_on_rails_round_a_tight_curve(stock: &str) {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let radius = (rail::tightest_radius(15.0) / 0.35) as f32;
    let lead = 40.0 / 0.35;
    let mut points = vec![(-radius, radius + lead)];
    points.extend((0..=36).map(|i| {
        let t = (i as f32 / 36.0 - 0.5) * std::f32::consts::PI;
        (radius * t.sin(), radius * (1.0 - t.cos()))
    }));
    points.push((radius, radius + lead));
    let path = railway_through(&mut world, PathPreset::Railway, &points);
    set(&mut world, path, "LineSpeed", Value::Number(15.0));
    let train = world.create(ClassName::Train).unwrap();
    world.set_parent(train, Some(world.workspace())).unwrap();
    set(
        &mut world,
        train,
        "Position",
        Value::Vector3(Vector3::new(0.0, 1.0 / 0.35, 0.0)),
    );
    let kind = Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "TrainStock".into(),
        item: stock.into(),
    });
    set(&mut world, train, "Stock", kind);
    let mut generators = Generators::default();
    let pieces = built(&mut generators, &mut world, &assets, path);
    let heads = Heights::new(all_triangles(&world, &assets, &pieces, "RailHeads"));
    let start = 1_798_000_000.0;
    let (mut worst, mut worst_at, mut off_rail, mut wheels) =
        (0.0_f64, String::new(), Vec::new(), 0);
    for second in 0..180 {
        let t = start + f64::from(second);
        generators.run_trains(&mut world, t, true, true);
        for (car, bogies) in generators
            .trains
            .bogies_of(&world, train)
            .iter()
            .enumerate()
        {
            for (bogie, (_, _, treads)) in bogies.iter().enumerate() {
                for w in treads {
                    wheels += 1;
                    let Some(top) = heads.top(w.x as f32, w.z as f32) else {
                        off_rail.push(format!("car {car} bogie {bogie} at {w:.1} ({second} s)"));
                        continue;
                    };
                    let gap = (w.y - f64::from(top)) * 0.35;
                    if gap.abs() > worst.abs() {
                        worst = gap;
                        worst_at = format!("car {car} bogie {bogie} at {w:.1} ({second} s)");
                    }
                }
            }
        }
    }
    assert!(wheels > 0, "{stock}: no wheels");
    assert!(
        off_rail.is_empty(),
        "{stock}: {} of {wheels} wheel treads not on a rail's head, first {:?}",
        off_rail.len(),
        off_rail.first()
    );
    assert!(
        worst.abs() < 0.03,
        "{stock}: a wheel {worst} m off its rail: {worst_at}"
    );
}

#[test]
fn a_crossover_with_no_level_place_before_the_next_station_says_so() {
    // Two stations on one long banked curve: nowhere between them do the
    // tracks lie level across, so the crossover's rails would cross the
    // other track's off their height.
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let arc = |from: f32, to: f32| -> Vec<(f32, f32, f32)> {
        (0..=6)
            .map(|k| {
                let a = (from + (to - from) * k as f32 / 6.0).to_radians();
                (600.0 * a.sin(), 0.0, 600.0 - 600.0 * a.cos())
            })
            .collect()
    };
    let first = railway_at_heights(
        &mut world,
        PathPreset::DoubleTrack,
        &arc(0.0, 90.0),
        "Elm Park",
        0.5,
    );
    let second = railway_at_heights(
        &mut world,
        PathPreset::DoubleTrack,
        &arc(90.0, 180.0),
        "Harbor Point",
        0.5,
    );
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    for path in [first, second] {
        let points = crate::paths::road_line(&world, path, crate::roads::SPACING).unwrap();
        let middle = points[points.len() / 2];
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(
            &mut world,
            stop,
            "Position",
            Value::Vector3(Vector3::new(middle.x, middle.y, middle.z)),
        );
    }
    assert!(
        !crate::transit::crossovers(&world).is_empty(),
        "the line crosses over at its ends"
    );
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(
        problems.iter().any(|p| p.contains("banked curve")),
        "{problems:?}"
    );
}
