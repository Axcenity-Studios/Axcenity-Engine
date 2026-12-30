//! Grey path gravel and its loose stones along a footpath's edges
//! (`path_stones`, the Path Gravel layer).

use axcenity_core::sound::footsteps::Surface as Footing;
use axcenity_core::{ClassName, EnumItem, Value, World};
use glam::DVec3;

use crate::junctions::Cuts;
use crate::path_stones::{self, NAME};
use crate::paths::{PathPreset, PathSettings};

/// `preset`'s settings, with `Layer` set to `layer` and `PathEdging` to
/// `edging` where given.
fn path(preset: PathPreset, layer: Option<&str>, edging: Option<&str>) -> PathSettings {
    let mut world = World::new();
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    let id = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(id, Some(spline)).unwrap();
    for (name, value) in preset.properties() {
        world.set_property(id, name, value).unwrap();
    }
    if let Some(layer) = layer {
        world
            .set_property(id, "Layer", Value::String(layer.to_owned()))
            .unwrap();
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

/// Each stone's middle seen from above and its length across, from the
/// piece's corners (eight a stone, as `hexahedron` lays them: four faces'
/// worth of corners each, in turn).
fn stones(path: &PathSettings, length: usize) -> Vec<(f64, f64, f64)> {
    let pieces = path_stones::pieces(path, &level(length), &Cuts::default());
    let Some(piece) = pieces.first() else {
        return Vec::new();
    };
    assert_eq!(piece.name, NAME);
    assert!(!piece.collides);
    piece
        .body
        .pieces
        .iter()
        .map(|corners| {
            let n = corners.len() as f64;
            let x = corners.iter().map(|c| f64::from(c[0])).sum::<f64>() / n;
            let z = corners.iter().map(|c| f64::from(c[2])).sum::<f64>() / n;
            let reach = corners
                .iter()
                .map(|c| ((f64::from(c[0]) - x).powi(2) + (f64::from(c[2]) - z).powi(2)).sqrt())
                .fold(0.0, f64::max);
            (x, z, reach * 2.0)
        })
        .collect()
}

#[test]
fn a_new_footpath_paints_grey_path_gravel_with_loose_stones_along_its_edges() {
    let footpath = path(PathPreset::Footpath, None, None);
    assert_eq!(footpath.layer, "Path Gravel");
    assert_eq!(PathPreset::Footpath.layers(), &["Path Gravel"]);
    let length = 40;
    let found = stones(&footpath, length);
    let half = f64::from(footpath.width) / 2.0;
    // About five a metre each side.
    let metres = length as f64 * 0.35;
    for side in [-1.0, 1.0] {
        let here: Vec<_> = found.iter().filter(|s| s.0 * side > 0.0).collect();
        let per_metre = here.len() as f64 / metres;
        assert!((3.0..8.0).contains(&per_metre), "{per_metre} a metre");
        // Along the edge: from 120 mm in to 40 mm out, thickest near it.
        for &&(x, _, across) in &here {
            let x = x * side;
            assert!(
                x >= half - 0.12 / 0.35 - 1e-6 && x <= half + 0.04 / 0.35 + 1e-6,
                "{x}"
            );
            // 20 to 50 mm long (corner to corner, a little more).
            assert!(across <= 0.075 / 0.35, "{across}");
        }
        let near = here
            .iter()
            .filter(|s| s.0 * side > half - 0.06 / 0.35)
            .count();
        assert!(
            near * 2 > here.len(),
            "{near} of {} near the edge",
            here.len()
        );
    }
}

#[test]
fn a_path_saved_on_the_old_gravel_and_other_grounds_lay_no_stones() {
    // A footpath saved before Path Gravel came paints the Gravel layer: it
    // looks as it did.
    for layer in ["Gravel", "Packed Earth", "Bark Mulch", "Dirt"] {
        let footpath = path(PathPreset::Footpath, Some(layer), None);
        assert!(stones(&footpath, 20).is_empty(), "{layer}");
    }
    // Nor does a gravel road painted with it, too wide to be walked.
    let road = path(PathPreset::GravelRoad, Some("Path Gravel"), None);
    assert!(stones(&road, 20).is_empty());
}

#[test]
fn stones_lie_inside_a_paths_edging_and_the_same_each_time() {
    let edged = path(PathPreset::Footpath, None, Some("Steel"));
    let half = f64::from(edged.width) / 2.0;
    let found = stones(&edged, 30);
    assert!(!found.is_empty());
    for &(x, _, across) in &found {
        assert!(x.abs() + across / 2.0 < half + 1e-6, "{x} {across}");
    }
    assert_eq!(found, stones(&edged, 30));
}

#[test]
fn each_ground_of_a_footpath_is_drawn_in_its_own_photographs_and_walked_on_as_itself() {
    use crate::bare_paths::{
        BARK_MULCH_MATERIAL, DIRT_PATH_MATERIAL, GRAVEL_PATH_MATERIAL, PACKED_EARTH_MATERIAL,
        PATH_GRAVEL_MATERIAL,
    };
    for (layer, file, footing) in [
        ("Path Gravel", PATH_GRAVEL_MATERIAL, Footing::Gravel),
        ("Gravel", GRAVEL_PATH_MATERIAL, Footing::Gravel),
        ("Packed Earth", PACKED_EARTH_MATERIAL, Footing::Dirt),
        ("Bark Mulch", BARK_MULCH_MATERIAL, Footing::Dirt),
        ("Dirt", DIRT_PATH_MATERIAL, Footing::Dirt),
    ] {
        let footpath = path(PathPreset::Footpath, Some(layer), None);
        assert_eq!(crate::bare_paths::look(&footpath).2, file, "{layer}");
        assert_eq!(Footing::from_name(layer), Some(footing), "{layer}");
    }
}

#[test]
fn each_stone_is_closed_and_faces_out() {
    let footpath = path(PathPreset::Footpath, None, None);
    let pieces = path_stones::pieces(&footpath, &level(10), &Cuts::default());
    let body = &pieces[0].body;
    assert!(body.volume() > 0.0, "{}", body.volume());
    // More of it faces up (its top, its sides leaning in) than down (its
    // foot).
    let ups = body.normals.iter().filter(|n| n[1] > 0.5).count();
    let downs = body.normals.iter().filter(|n| n[1] < -0.5).count();
    assert!(ups > downs && downs > 0, "{ups} up, {downs} down");
}
