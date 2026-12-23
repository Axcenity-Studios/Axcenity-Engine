//! The Draw Road tool and a TerrainPath's kinds in the editor
//! (`docs/architecture/splines.md`, Drawing roads): one undo step each.

use std::sync::Arc;

use axcenity_core::{ClassName, TerrainData, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::*;
use crate::properties::Edit;

/// An editor with a 256-unit Terrain round the origin (2 units a sample),
/// sloping 0.1 a unit along X from 20 high at the middle, with one layer.
fn sloped_ground() -> (EditorApp, InstanceId) {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    let _ = app
        .world
        .set_property(terrain, "Position", Value::Vector3(Vector3::default()));
    let _ = app.world.set_property(
        terrain,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..129 {
        for x in 0..129 {
            heights[z * 129 + x] = (20.0 + (x as f32 * 2.0 - 128.0) * 0.1) / 100.0;
        }
    }
    app.world.set_terrain(terrain, Arc::new(data));
    let layer = app.world.create(ClassName::TerrainLayer).unwrap();
    app.world.set_name(layer, "Grass".to_owned()).unwrap();
    app.world.set_parent(layer, Some(terrain)).unwrap();
    app.history.seal();
    (app, terrain)
}

fn ground_at(app: &EditorApp, terrain: InstanceId, x: f32, z: f32) -> f32 {
    let data = app.world.terrain(terrain).unwrap();
    let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
    placement.ground_y(data, x, z).unwrap()
}

fn layer_names(app: &EditorApp, terrain: InstanceId) -> Vec<String> {
    axcenity_terrain::materials::layers(&app.world, terrain)
        .into_iter()
        .map(|layer| app.world.get(layer).unwrap().name().to_owned())
        .collect()
}

#[test]
fn drawing_a_road_makes_its_spline_path_and_ground_in_one_undo_step() {
    let (mut app, terrain) = sloped_ground();
    let before = ground_at(&app, terrain, 0.0, 0.0);
    let points = [
        Vec3::new(-60.0, 14.0, 0.0),
        Vec3::new(0.0, 20.0, 0.0),
        Vec3::new(60.0, 26.0, 10.0),
    ];
    app.toggle_road_tool(PathPreset::Trail);
    assert_eq!(app.road_tool, Some(PathPreset::Trail));
    let path = app.draw_road(PathPreset::Trail, &points).unwrap();
    assert_eq!(app.history.undo_label(), Some("Draw Trail"));

    // A Spline named after the kind, with the clicked points, holding a
    // TerrainPath set up as a Trail, selected.
    let spline = app.world.get(path).unwrap().parent().unwrap();
    let spline_instance = app.world.get(spline).unwrap();
    assert_eq!(spline_instance.class(), ClassName::Spline);
    assert_eq!(spline_instance.name(), "Trail");
    assert_eq!(crate::splines::points(&app.world, spline).len(), 3);
    assert_eq!(
        PathPreset::of(app.world.get(path).unwrap()),
        Some(PathPreset::Trail)
    );
    assert_eq!(app.selected, Some(path));

    // The trail's Dirt layer was added, and its middle worn into the ground.
    assert_eq!(layer_names(&app, terrain), ["Grass", "Dirt"]);
    let worn = ground_at(&app, terrain, 0.0, 0.0);
    assert!(worn < before - 0.1, "{before} -> {worn}");

    // One undo takes it all back.
    app.undo();
    assert!(app.world.get(path).is_none());
    assert!(app.world.get(spline).is_none());
    assert_eq!(layer_names(&app, terrain), ["Grass"]);
    assert!((ground_at(&app, terrain, 0.0, 0.0) - before).abs() < 1e-3);
}

#[test]
fn a_kind_button_sets_a_path_up_as_another_kind_in_one_step() {
    let (mut app, terrain) = sloped_ground();
    let path = app
        .draw_road(
            PathPreset::Trail,
            &[Vec3::new(-40.0, 16.0, 0.0), Vec3::new(40.0, 24.0, 0.0)],
        )
        .unwrap();
    app.history.seal();
    let street = PathPreset::ALL
        .iter()
        .position(|&preset| preset == PathPreset::Street)
        .unwrap();
    app.apply(path, Edit::TerrainPathPreset(street));
    assert_eq!(app.history.undo_label(), Some("Make Trail a Street"));
    let instance = app.world.get(path).unwrap();
    assert_eq!(PathPreset::of(instance), Some(PathPreset::Street));
    assert_eq!(instance.property("Curbs"), Some(&Value::Bool(true)));
    // Without a project there's nowhere to write the asphalt: the
    // built-in look.
    assert_eq!(
        instance.property("SurfaceMaterialVariant"),
        Some(&Value::String(String::new()))
    );
    // It lays its road: the surface, curbs, sidewalks and centre line.
    app.generate_frame();
    let pieces: Vec<String> = app
        .world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect();
    for piece in ["Surface", "Curbs", "Sidewalks", "CenterLine"] {
        assert!(pieces.iter().any(|p| p == piece), "{pieces:?}");
    }
    let _ = terrain;
}

#[test]
fn the_road_tool_goes_away_when_another_left_button_tool_comes_on() {
    let (mut app, _) = sloped_ground();
    app.toggle_road_tool(PathPreset::Road);
    app.toggle_guide_tool(crate::viewport::guide_tool::GuideToolKind::Line);
    assert_eq!(app.road_tool, None);
    app.toggle_road_tool(PathPreset::Road);
    assert_eq!(app.guide_tool, None);
    app.toggle_road_tool(PathPreset::Road);
    assert_eq!(app.road_tool, None);
}
