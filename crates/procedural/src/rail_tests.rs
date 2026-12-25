//! Railway track a TerrainPath lays when its Surface is Track: the
//! ballast bed, the rails at standard gauge, the ties and what holds the
//! rails on them, for each railway preset.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::Generators;
use crate::paths::{PathPreset, PathSettings};
use crate::rail;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A straight 120-unit (42 m) TerrainPath along X, set up as `preset`.
fn railway(world: &mut World, preset: PathPreset) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [-60.0, 60.0] {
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
        let tie_end = outmost + 1.3 / 0.35;
        assert!(
            flat.iter().all(|x| *x > tie_end),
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
            "Rails",
            "RailHeads",
            "Ties",
            "RailPads",
            "RailClips",
            "RailShoulders"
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
            "Rails",
            "RailHeads",
            "WoodTies",
            "WoodTiesDark",
            "WoodTiesOld",
            "TiePlates"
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
    assert!((0.7..1.8).contains(&furthest), "{furthest} m");
    // The sheet's edge wanders: its corners lie at many distances out.
    let mut reaches: Vec<i32> = outside.iter().map(|o| (o * 10.0).round() as i32).collect();
    reaches.sort_unstable();
    reaches.dedup();
    assert!(reaches.len() > 8, "{reaches:?}");
}
