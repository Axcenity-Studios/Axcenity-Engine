//! Edging along a painted path's edges (`path_edging`).

use axcenity_core::{ClassName, EnumItem, Value, World};
use glam::{DVec3, Vec2};

use crate::junctions::Cuts;
use crate::path_edging::{self, NAME};
use crate::paths::{Edging, PathPreset, PathSettings};

/// `preset`'s settings, with `PathEdging` set to `edging` (or left at the
/// class's own value for `None`).
fn path(preset: PathPreset, edging: Option<&str>) -> PathSettings {
    let mut world = World::new();
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    let id = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(id, Some(spline)).unwrap();
    for (name, value) in preset.properties() {
        if name != "PathEdging" || edging.is_some() {
            world.set_property(id, name, value).unwrap();
        }
    }
    if let Some(item) = edging {
        let value = Value::EnumItem(EnumItem {
            enum_name: "TerrainPathEdging".to_owned(),
            item: item.to_owned(),
        });
        world.set_property(id, "PathEdging", value).unwrap();
    }
    PathSettings::of(world.get(id).unwrap()).unwrap()
}

/// A level line along Z from 0 to `length`, every unit.
fn level(length: usize) -> Vec<DVec3> {
    (0..=length)
        .map(|z| DVec3::new(0.0, 0.0, z as f64))
        .collect()
}

#[test]
fn a_footpaths_gravel_is_held_by_timber_edging_along_both_edges() {
    let footpath = path(PathPreset::Footpath, Some("Timber"));
    assert_eq!(footpath.edging, Edging::Timber);
    let pieces = path_edging::pieces(&footpath, &level(20), &Cuts::default()).unwrap();
    assert_eq!(pieces.len(), 1);
    let piece = &pieces[0];
    assert_eq!(piece.name, NAME);
    assert!(!piece.collides);
    let half = f64::from(footpath.width) / 2.0;
    let xs: Vec<f64> = piece.body.positions.iter().map(|p| f64::from(p[0])).collect();
    let ys: Vec<f64> = piece.body.positions.iter().map(|p| f64::from(p[1])).collect();
    // A board each side, its inner face at the path's edge, 25 mm thick.
    let board = 0.025 / 0.35;
    for side in [-1.0, 1.0] {
        assert!(
            xs.iter().all(|x| (x * side < 0.0) || (x * side >= half - 1e-4 && x * side <= half + board + 1e-4)),
            "{xs:?}"
        );
        assert!(xs.iter().any(|x| x * side > 0.0));
    }
    // Its top 20 mm up, reaching 150 mm down.
    let (top, foot) = ys.iter().fold((f64::MIN, f64::MAX), |(t, f), &y| (t.max(y), f.min(y)));
    assert!((top - 0.02 / 0.35).abs() < 1e-3 && (top - foot - 0.15 / 0.35).abs() < 1e-3, "{top} {foot}");
}

#[test]
fn concrete_edging_is_laid_in_915_mm_lengths_and_steel_is_a_thin_strip() {
    let concrete = path(PathPreset::Footpath, Some("Concrete"));
    let piece = path_edging::pieces(&concrete, &level(20), &Cuts::default())
        .unwrap()
        .remove(0);
    // Gaps between the lengths along each edge: Z spots with no corner
    // near them.
    let unit: f64 = 0.915 / 0.35;
    let mut zs: Vec<f64> = piece
        .body
        .positions
        .iter()
        .filter(|p| p[0] > 0.0)
        .map(|p| f64::from(p[2]))
        .collect();
    zs.sort_by(f64::total_cmp);
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    let ends = zs.windows(2).filter(|w| w[1] - w[0] < 0.02 && w[1] - w[0] > 1e-3).count();
    assert_eq!(ends, (20.0 / unit).floor() as usize, "{zs:?}");
    let steel = path(PathPreset::Footpath, Some("Steel"));
    let piece = path_edging::pieces(&steel, &level(20), &Cuts::default())
        .unwrap()
        .remove(0);
    let half = f64::from(steel.width) / 2.0;
    assert!(
        piece
            .body
            .positions
            .iter()
            .all(|p| (f64::from(p[0]).abs() - half) <= 0.005 / 0.35 + 1e-4)
    );
}

#[test]
fn a_path_saved_before_edging_came_and_a_street_lay_none() {
    let saved = path(PathPreset::Footpath, None);
    assert_eq!(saved.edging, Edging::None);
    assert!(path_edging::pieces(&saved, &level(20), &Cuts::default()).unwrap().is_empty());
    let street = path(PathPreset::Street, Some("Steel"));
    assert!(path_edging::pieces(&street, &level(20), &Cuts::default()).unwrap().is_empty());
    // New footpaths start with timber; other kinds with none.
    assert_eq!(path(PathPreset::Footpath, Some("Timber")).edging, Edging::Timber);
    assert!(
        PathPreset::Footpath
            .properties()
            .iter()
            .any(|(name, value)| *name == "PathEdging"
                && matches!(value, Value::EnumItem(item) if item.item == "Timber"))
    );
    for preset in [PathPreset::Trail, PathPreset::ConcretePath, PathPreset::GravelRoad] {
        assert!(
            preset
                .properties()
                .iter()
                .any(|(name, value)| *name == "PathEdging"
                    && matches!(value, Value::EnumItem(item) if item.item == "None")),
            "{preset:?}"
        );
    }
}

#[test]
fn edging_stops_at_junctions_and_up_a_flight_of_steps() {
    let footpath = path(PathPreset::Footpath, Some("Steel"));
    // Up 3 from z 10 to z 20: a flight of steps.
    let hill: Vec<DVec3> = (0..=120)
        .map(|i| {
            let z = i as f64 * 0.25;
            DVec3::new(0.0, ((z - 10.0) / 10.0).clamp(0.0, 1.0) * 3.0, z)
        })
        .collect();
    let flight = crate::hill_steps::flights(&footpath, &hill).remove(0);
    let mut cuts = Cuts::default();
    // Another path meets it from the right at z 4 to 6.
    cuts.kerb[0] = vec![(4.0, 6.0)];
    let piece = path_edging::pieces(&footpath, &hill, &cuts)
        .unwrap()
        .remove(0);
    for p in &piece.body.positions {
        let z = f64::from(p[2]);
        assert!(
            z < flight.low.min(flight.high) + 1e-3 || z > flight.low.max(flight.high) - 1e-3,
            "edging up the flight at z {z}"
        );
    }
    // One side is open where the other path meets it (no face spans z 5
    // there); the other runs on.
    let body = &piece.body;
    let spans_five = |side: f32| {
        body.indices.chunks(3).any(|t| {
            let ps: Vec<[f32; 3]> = t.iter().map(|&i| body.positions[i as usize]).collect();
            ps.iter().all(|p| p[0] * side > 0.0)
                && ps.iter().any(|p| p[2] < 5.0)
                && ps.iter().any(|p| p[2] > 5.0)
        })
    };
    assert!(spans_five(1.0) != spans_five(-1.0));
}

#[test]
fn edging_holds_the_paths_gravel_in_and_its_edge_isnt_ragged() {
    let plain = path(PathPreset::Footpath, None);
    let edged = path(PathPreset::Footpath, Some("Timber"));
    let half = edged.span();
    let at = Vec2::new(3.0, 7.0);
    // Without edging the gravel fades out over the falloff, raggedly.
    assert!(plain.ragged() > 0.0);
    assert!(plain.paint_amounts(half + 1.0, at, false).0 > 0.0);
    // With it the gravel stops just past the edging.
    assert_eq!(edged.ragged(), 0.0);
    assert_eq!(edged.paint_amounts(half, at, false).0, 1.0);
    assert_eq!(edged.paint_amounts(half + path_edging::PAINT_PAST, at, false).0, 0.0);
}
