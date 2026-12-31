//! The Draw Road tool and a TerrainPath's kinds in the editor
//! (`docs/architecture/splines.md`, Drawing roads): one undo step each.

use std::sync::Arc;

use axcenity_core::{ClassName, TerrainData, Value, Vector3};
use axcenity_procedural::structures::EmbankmentSides;
use axcenity_procedural::{PathPreset, PathSettings};
use axcenity_render::glam::Vec3;

use super::*;
use crate::properties::Edit;

/// An editor with a 256-unit Terrain round the origin (2 units a sample),
/// sloping 0.1 a unit along X from 20 high at the middle, with one layer.
pub(super) fn sloped_ground() -> (EditorApp, InstanceId) {
    let mut app = EditorApp::new(None);
    let terrain = add_slope(&mut app);
    (app, terrain)
}

/// Adds `sloped_ground`'s Terrain to `app`'s world, as a step of its own.
pub(super) fn add_slope(app: &mut EditorApp) -> InstanceId {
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
    terrain
}

pub(super) fn ground_at(app: &EditorApp, terrain: InstanceId, x: f32, z: f32) -> f32 {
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
fn laid_as_it_is_drawn_each_leg_extends_one_road_and_is_its_own_undo_step() {
    use crate::viewport::road::RoadAction;
    let (mut app, _terrain) = sloped_ground();
    app.toggle_road_tool(PathPreset::Street);
    assert!(app.road_draw.lay_as_you_go);
    let a = Vec3::new(-60.0, 14.0, 0.0);
    let b = Vec3::new(0.0, 20.0, 0.0);
    let c = Vec3::new(60.0, 26.0, 10.0);
    // The first leg is laid as soon as its end is clicked.
    app.road_action(RoadAction::Lay(vec![a, b]));
    let path = app.laying_road.expect("a road being laid");
    assert_eq!(app.history.undo_label(), Some("Draw Street"));
    let spline = app.world.get(path).unwrap().parent().unwrap();
    assert_eq!(crate::splines::points(&app.world, spline).len(), 2);
    // The next carries the same road on, as its own step.
    app.road_action(RoadAction::Lay(vec![a, b, c]));
    assert_eq!(app.laying_road, Some(path));
    assert_eq!(app.history.undo_label(), Some("Extend Street"));
    assert_eq!(crate::splines::points(&app.world, spline).len(), 3);
    let paths = app.world.all_below(app.world.workspace(), |class| {
        class == ClassName::TerrainPath
    });
    assert_eq!(paths.len(), 1);
    // Finishing with nothing new adds no step and lets the road go.
    app.road_action(RoadAction::Finish(vec![a, b, c]));
    assert_eq!(app.laying_road, None);
    assert_eq!(app.history.undo_label(), Some("Extend Street"));
    // Undo takes back one leg at a time.
    app.undo();
    assert_eq!(crate::splines::points(&app.world, spline).len(), 2);
    app.undo();
    assert!(app.world.get(path).is_none());
    // The next road drawn is a new one, laid as it's drawn.
    app.road_action(RoadAction::Lay(vec![b, c]));
    assert_eq!(app.history.undo_label(), Some("Draw Street"));
    let laying = app.laying_road.expect("a new road being laid");
    let spline = app.world.get(laying).unwrap().parent().unwrap();
    assert_eq!(crate::splines::points(&app.world, spline).len(), 2);
}

#[test]
fn a_leg_of_any_length_carries_on_the_road_being_laid_rather_than_ending_it() {
    use crate::viewport::road::RoadAction;
    use crate::viewport::road_draw::{self, Snapped};
    let (mut app, _terrain) = sloped_ground();
    app.toggle_road_tool(PathPreset::Street);
    // A first leg 1.5 units long.
    let a = Vec3::new(0.0, 20.0, 0.0);
    let b = Vec3::new(1.5, 20.15, 0.0);
    app.road_action(RoadAction::Lay(vec![a, b]));
    let path = app.laying_road.expect("a road being laid");
    // The road being laid isn't snapped to: a click 3 units on, well
    // inside its width, was a click "on a road" that joined it and ended
    // it.
    app.road_lines.refresh(&app.world, app.laying_road);
    let drawing = app.road_draw.drawing(&app.road_options, &app.road_lines);
    let c = Vec3::new(4.5, 20.45, 1.0);
    assert_eq!(
        road_draw::snap_to_roads(c, drawing.roads, drawing.snaps),
        None
    );
    // Once it's done, it is.
    app.road_lines.refresh(&app.world, None);
    let drawing = app.road_draw.drawing(&app.road_options, &app.road_lines);
    assert!(matches!(
        road_draw::snap_to_roads(c, drawing.roads, drawing.snaps),
        Some((_, Snapped::End | Snapped::Road))
    ));
    // So the short leg carries it on.
    app.road_action(RoadAction::Lay(vec![a, b, c]));
    assert_eq!(app.laying_road, Some(path));
    let spline = app.world.get(path).unwrap().parent().unwrap();
    assert_eq!(crate::splines::points(&app.world, spline).len(), 3);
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

#[test]
fn a_road_with_two_lanes_each_way_gets_a_solid_double_centre_line() {
    let line = |options: &super::road_panel::RoadOptions| {
        options
            .properties()
            .into_iter()
            .find(|(name, _)| *name == "CenterLine")
            .map(|(_, value)| value)
    };
    let item = |item: &str| {
        Some(Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "TerrainPathLine".into(),
            item: item.into(),
        }))
    };
    let mut road = super::road_panel::RoadOptions::of(PathPreset::Road);
    assert_eq!(
        line(&road),
        item("Dashed"),
        "one lane each way keeps the dashed line"
    );
    road.lanes = 2;
    assert_eq!(
        line(&road),
        Some(Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "TerrainPathLine".into(),
            item: "DoubleSolid".into()
        }))
    );
    // A kind without a dashed line keeps its own: none on a cobbled
    // street, a solid line each side of a highway's median.
    for (kind, own) in [
        (PathPreset::CobblestoneStreet, "None"),
        (PathPreset::Highway, "Solid"),
    ] {
        let mut options = super::road_panel::RoadOptions::of(kind);
        options.lanes = 3;
        assert_eq!(line(&options), item(own), "{kind:?}");
    }
}

#[test]
fn picking_another_kind_keeps_the_options_changed_unless_asked_not_to() {
    let (mut app, _terrain) = sloped_ground();
    app.toggle_road_tool(PathPreset::Road);
    let road = super::road_panel::RoadOptions::of(PathPreset::Road);
    let street = super::road_panel::RoadOptions::of(PathPreset::Street);
    assert_ne!(road.lanes, 3);
    app.road_options.lanes = 3;
    app.road_options.wear = 0.9;
    app.toggle_road_tool(PathPreset::Street);
    let kept = app.road_options.clone();
    assert_eq!(kept.kind, PathPreset::Street);
    assert_eq!(
        (kept.lanes, kept.wear),
        (3, 0.9),
        "what was changed is kept"
    );
    // What wasn't changed, and what makes a Street one, are the Street's.
    assert_eq!(kept.sidewalk, street.sidewalk);
    assert_eq!(kept.curbs, street.curbs);
    assert_eq!(kept.surface, street.surface);
    // Into a trail its own ground, not the road's asphalt.
    app.toggle_road_tool(PathPreset::Trail);
    let trail = super::road_panel::RoadOptions::of(PathPreset::Trail);
    assert_eq!(app.road_options.surface, trail.surface);
    assert_eq!(app.road_options.layer, trail.layer);
    // Off: each kind starts with its own.
    app.road_draw.keep_options = false;
    app.toggle_road_tool(PathPreset::Street);
    assert_eq!(app.road_options, street);
}

#[test]
fn the_road_tool_shows_its_options_and_draws_with_them() {
    let (mut app, _terrain) = sloped_ground();
    assert!(!app.layout.is_open(Pane::Roads));
    app.toggle_road_tool(PathPreset::Street);
    // Its options are at the top of Properties (`app/tool_panel.rs`), not
    // a tab of their own; with Properties closed, the tab opens.
    assert!(app.layout.is_open(Pane::Properties));
    assert!(!app.layout.is_open(Pane::Roads), "no tab beside Properties");
    app.toggle_road_tool(PathPreset::Street);
    app.layout.toggle(Pane::Properties);
    app.toggle_road_tool(PathPreset::Street);
    assert!(app.layout.is_open(Pane::Roads), "the tool opens its tab");
    assert_eq!(
        app.road_options,
        super::road_panel::RoadOptions::of(PathPreset::Street)
    );
    // Changed in the panel: two lanes each way, wider, no zebra crossings.
    app.road_options.lanes = 2;
    app.road_options.width = 30.0;
    app.road_options.crosswalks = false;
    let limits = app.road_options.limits();
    assert!((limits.width - app.road_options.overall_width()).abs() < 1e-6);
    let path = app
        .draw_road(
            PathPreset::Street,
            &[Vec3::new(-40.0, 16.0, 0.0), Vec3::new(40.0, 24.0, 0.0)],
        )
        .unwrap();
    let property = |name: &str| app.world.get(path).unwrap().property(name).cloned();
    assert_eq!(property("LanesEachWay"), Some(Value::Number(2.0)));
    assert_eq!(property("Width"), Some(Value::Number(30.0)));
    assert_eq!(property("Crosswalks"), Some(Value::Bool(false)));
    assert_eq!(property("Curbs"), Some(Value::Bool(true)));
    assert_eq!(app.history.undo_label(), Some("Draw Street"));
    // With Keep my options off, another kind starts from its own options
    // (on, see `picking_another_kind_keeps_the_options_changed_unless_asked_not_to`).
    app.road_draw.keep_options = false;
    app.toggle_road_tool(PathPreset::DirtRoad);
    assert_eq!(
        app.road_options,
        super::road_panel::RoadOptions::of(PathPreset::DirtRoad)
    );
    // The tab draws every kind's tile.
    let ctx = crate::theme::test_context();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.road_pane(ui));
    out.textures_delta.clear();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let folder = std::path::PathBuf::from(folder);
        crate::snapshot::snapshot(
            &folder.join("roads-panel.png"),
            egui::vec2(260.0, 1000.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
            },
        );
        app.toggle_road_tool(PathPreset::Street);
        crate::snapshot::snapshot(
            &folder.join("roads-panel-street.png"),
            egui::vec2(260.0, 820.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
            },
        );
    }
}

#[test]
fn gravel_and_dirt_roads_are_car_wide_unmarked_and_painted_into_the_ground() {
    let (mut app, terrain) = sloped_ground();
    for kind in [PathPreset::GravelRoad, PathPreset::DirtRoad] {
        let path = app
            .draw_road(
                kind,
                &[Vec3::new(-40.0, 16.0, 30.0), Vec3::new(40.0, 24.0, 30.0)],
            )
            .unwrap();
        let settings = PathSettings::of(app.world.get(path).unwrap()).unwrap();
        // About 5 m: a car's width and more.
        assert!(settings.width >= 14.0, "{kind:?}");
        assert!(!settings.builds(), "{kind:?} lays no surface or paint");
        assert_eq!(
            axcenity_procedural::PathPreset::of(app.world.get(path).unwrap()),
            Some(kind)
        );
    }
    let layers = layer_names(&app, terrain);
    assert!(
        layers.iter().any(|l| l == "Gravel") && layers.iter().any(|l| l == "Dirt"),
        "{layers:?}"
    );
}

#[test]
fn a_footpath_paints_grey_path_gravel_and_its_other_grounds_join_the_terrain_when_chosen() {
    let (mut app, terrain) = sloped_ground();
    let path = app
        .draw_road(
            PathPreset::Footpath,
            &[Vec3::new(-40.0, 16.0, 30.0), Vec3::new(40.0, 24.0, 30.0)],
        )
        .unwrap();
    let settings = PathSettings::of(app.world.get(path).unwrap()).unwrap();
    assert_eq!(settings.layer, "Path Gravel");
    let layers = layer_names(&app, terrain);
    assert!(layers.iter().any(|l| l == "Path Gravel"), "{layers:?}");
    // The old sandy Gravel isn't added for it.
    assert!(!layers.iter().any(|l| l == "Gravel"), "{layers:?}");
    for ground in ["Packed Earth", "Bark Mulch", "Packed Earth"] {
        app.add_path_layer(ground);
    }
    let layers = layer_names(&app, terrain);
    assert_eq!(
        layers.iter().filter(|l| *l == "Packed Earth").count(),
        1,
        "{layers:?}"
    );
    assert!(layers.iter().any(|l| l == "Bark Mulch"), "{layers:?}");
    // A terrain with no room left is told about, not overfilled.
    while axcenity_terrain::materials::layers(&app.world, terrain).len()
        < axcenity_core::MAX_TERRAIN_LAYERS
    {
        let layer = app.world.create(ClassName::TerrainLayer).unwrap();
        app.world.set_parent(layer, Some(terrain)).unwrap();
    }
    app.add_path_layer("Gravel");
    assert!(!layer_names(&app, terrain).iter().any(|l| l == "Gravel"));
    let said = &app.output.lines().last().unwrap().text;
    assert!(said.contains("no room for another layer"), "{said}");
}

#[test]
fn a_road_drawn_on_a_baseplate_lies_on_it_and_leaves_the_terrain_under_it() {
    let (mut app, terrain) = sloped_ground();
    // A baseplate over the sloping terrain, its top at 30.
    let workspace = app.world.workspace();
    let plate = app.world.create(ClassName::Part).unwrap();
    app.world.set_parent(plate, Some(workspace)).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(0.0, 29.0, 0.0))),
        ("Size", Value::Vector3(Vector3::new(100.0, 2.0, 100.0))),
        ("Anchored", Value::Bool(true)),
        ("CanCollide", Value::Bool(true)),
    ] {
        app.world.set_property(plate, name, value).unwrap();
    }
    let before = app.world.terrain(terrain).unwrap().heights().to_vec();
    let line = [
        Vec3::new(-40.0, 30.2, 0.0),
        Vec3::new(0.0, 30.0, 10.0),
        Vec3::new(40.0, 30.3, 0.0),
    ];
    let path = app.draw_road(PathPreset::Street, &line).expect("a road");
    let laid = axcenity_procedural::road_line(&app.world, path, 1.0).unwrap();
    let worst = laid.iter().map(|p| (p.y - 30.0).abs()).fold(0.0, f32::max);
    assert!(worst < 1e-3, "flat on the baseplate: {worst} off");
    // Its Apply left the terrain under the baseplate as it was.
    assert_eq!(app.world.terrain(terrain).unwrap().heights(), &before[..]);
}

#[test]
fn a_grid_of_streets_is_one_undo_step_and_the_tool_snaps_to_its_roads() {
    use crate::viewport::road::RoadAction;
    use crate::viewport::road_draw::{self, DrawMode, RoadSnaps, Snapped};
    let (mut app, _terrain) = sloped_ground();
    app.toggle_road_tool(PathPreset::Street);
    let streets = road_draw::grid_streets(
        Vec3::new(-60.0, 20.0, -60.0),
        Vec3::new(60.0, 20.0, 60.0),
        60.0,
        app.road_options.overall_width() / 2.0,
    );
    assert_eq!(
        streets.len(),
        3,
        "two blocks each way: a ring and a street across each way"
    );
    app.road_action(RoadAction::Grid(streets));
    let paths = app.world.all_below(app.world.workspace(), |class| {
        class == ClassName::TerrainPath
    });
    assert_eq!(paths.len(), 3);
    let ring = app.world.get(paths[0]).unwrap().parent().unwrap();
    assert_eq!(
        app.world.get(ring).unwrap().property("Closed"),
        Some(&Value::Bool(true))
    );
    assert_eq!(app.history.undo_label(), Some("Draw Street Grid"));
    // The tool snaps to them: a road's middle, and a road's end first.
    app.road_lines.refresh(&app.world, None);
    assert_eq!(app.road_lines.roads.len(), 3);
    let drawing = app.road_draw.drawing(&app.road_options, &app.road_lines);
    assert_eq!(drawing.mode, DrawMode::Line);
    let on = road_draw::snap_to_roads(Vec3::new(30.0, 0.0, 2.0), drawing.roads, drawing.snaps);
    assert!(
        matches!(on, Some((at, Snapped::Road)) if at.z.abs() < 0.5 && (at.x - 30.0).abs() < 0.5),
        "{on:?}"
    );
    let end = road_draw::snap_to_roads(Vec3::new(62.0, 0.0, 3.0), drawing.roads, drawing.snaps);
    assert!(
        matches!(end, Some((at, Snapped::End)) if (at.x - 60.0).abs() < 0.5 && at.z.abs() < 0.5),
        "{end:?}"
    );
    let off = RoadSnaps {
        roads: false,
        ends: false,
        ..RoadSnaps::default()
    };
    assert_eq!(
        road_draw::snap_to_roads(Vec3::new(30.0, 0.0, 2.0), drawing.roads, off),
        None
    );
    // Undo takes the whole grid away, and the snaps follow.
    app.undo();
    assert!(
        app.world
            .all_below(app.world.workspace(), |class| class
                == ClassName::TerrainPath)
            .is_empty()
    );
    app.road_lines.refresh(&app.world, None);
    assert!(app.road_lines.roads.is_empty());
    // The tab in Grid mode, for a look.
    app.road_draw.mode = DrawMode::Grid;
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("roads-panel-grid.png"),
            egui::vec2(260.0, 900.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
            },
        );
    }
}

#[test]
fn a_roundabout_is_one_ring_that_roads_drawn_to_it_give_way_to() {
    use crate::viewport::road::RoadAction;
    use crate::viewport::road_draw;
    let (mut app, _terrain) = sloped_ground();
    app.toggle_road_tool(PathPreset::Street);
    let half = app.road_options.overall_width() / 2.0;
    // Too small a ring is made big enough for an island in the middle.
    let middle = Vec3::new(0.0, 20.0, 0.0);
    let tiny = road_draw::roundabout_ring(middle, Vec3::new(3.0, 20.0, 0.0), half, 8.0);
    assert!(
        (tiny[0].x - (half + road_draw::SMALLEST_ISLAND)).abs() < 1e-3,
        "{tiny:?}"
    );
    let ring = road_draw::roundabout_ring(middle, Vec3::new(30.0, 20.0, 40.0), half, 8.0);
    // 50 out: a point about every 8 units round.
    assert_eq!(ring.len(), 40);
    assert!(
        ring.iter()
            .all(|p| (p.distance(middle) - 50.0).abs() < 1e-3)
    );
    app.road_action(RoadAction::Roundabout(ring));
    let paths = app.world.all_below(app.world.workspace(), |class| {
        class == ClassName::TerrainPath
    });
    assert_eq!(paths.len(), 1);
    let path = paths[0];
    let spline = app.world.get(path).unwrap().parent().unwrap();
    assert_eq!(
        app.world.get(spline).unwrap().property("Closed"),
        Some(&Value::Bool(true))
    );
    let settings = PathSettings::of(app.world.get(path).unwrap()).unwrap();
    assert!(settings.roundabout && !settings.crosswalks);
    assert_eq!(settings.center_line, axcenity_procedural::paths::Line::None);
    assert_eq!(app.history.undo_label(), Some("Draw Street Roundabout"));
    // A street drawn to its ring gives way to it at a dashed line.
    let street = app
        .draw_road(
            PathPreset::Street,
            &[Vec3::new(0.0, 20.0, 160.0), Vec3::new(0.0, 20.0, 50.0)],
        )
        .unwrap();
    let stops = axcenity_procedural::junctions::stop_lines(&app.world, street);
    assert_eq!(stops.len(), 1, "{stops:?}");
    assert!(stops[0].roundabout);
    assert!(axcenity_procedural::junctions::stop_lines(&app.world, path).is_empty());
}

#[test]
fn a_bridge_is_drawn_up_off_the_ground_with_ramps_and_leaves_the_ground_under_it() {
    use axcenity_core::spline::Elevation;
    let (mut app, terrain) = sloped_ground();
    app.road_draw.elevation = Elevation::Bridge;
    app.road_draw.height = 10.0;
    let points = [Vec3::new(-100.0, 10.0, 0.0), Vec3::new(100.0, 30.0, 0.0)];
    let before = ground_at(&app, terrain, 0.0, 0.0);
    let path = app.draw_road(PathPreset::Road, &points).unwrap();
    let spline = app.world.get(path).unwrap().parent().unwrap();
    let ids = crate::splines::points(&app.world, spline);
    // A Road may climb 12%, so 10 up ramps over about 83 units: a point
    // added where each ramp tops out, those held up by the bridge.
    assert_eq!(ids.len(), 4);
    let elevations: Vec<Elevation> = ids
        .iter()
        .map(|&id| Elevation::of(&app.world, id))
        .collect();
    assert_eq!(
        elevations,
        [
            Elevation::Ground,
            Elevation::Bridge,
            Elevation::Bridge,
            Elevation::Ground
        ]
    );
    let top = app.world.get(ids[1]).unwrap().property("Position").unwrap();
    let top = top.as_vector3().unwrap();
    assert!((top.x - (-100.0 + 10.0 / 0.12)).abs() < 0.01, "{top:?}");
    // 10 over the ground the clicks were on, that far along.
    let ground_there = 10.0 + (top.x + 100.0) * 0.1;
    assert!((top.y - (ground_there + 10.0)).abs() < 0.01, "{top:?}");
    // Apply left the ground under the middle as it was.
    assert!((ground_at(&app, terrain, 0.0, 0.0) - before).abs() < 1e-3);
    // The tab with Bridge picked, for a look.
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("roads-panel-bridge.png"),
            egui::vec2(260.0, 700.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
            },
        );
    }
}

/// A low bridge with ramps has its ramp points a few units in from each
/// end of a long road; the curve through them used to swing back on
/// itself there, and the road refused to build.
#[test]
fn a_low_bridge_with_ramps_on_a_long_road_builds() {
    use axcenity_core::spline::Elevation;
    let (mut app, _) = sloped_ground();
    app.road_draw.elevation = Elevation::Bridge;
    app.road_draw.height = 2.0;
    assert!(app.road_draw.ramps);
    let points = [Vec3::new(-110.0, 9.0, 0.0), Vec3::new(110.0, 31.0, 0.0)];
    let road = app.draw_road(PathPreset::Road, &points).unwrap();
    app.generate_frame();
    let refused: Vec<&str> = app
        .output
        .lines()
        .iter()
        .map(|line| line.text.as_str())
        .filter(|text| text.contains("can't be made"))
        .collect();
    assert!(refused.is_empty(), "{refused:?}");
    assert!(
        !app.world.get(road).unwrap().children().is_empty(),
        "the road was laid"
    );
}

#[test]
fn page_up_raises_the_next_point_and_an_automatic_road_bridges_where_it_stands_high() {
    use crate::viewport::road::RoadAction;
    use axcenity_core::spline::Elevation;
    let (mut app, terrain) = sloped_ground();
    // Automatic by default, starting on the ground.
    assert_eq!(app.road_draw.elevation, Elevation::Automatic);
    assert_eq!(app.road_draw.raise, 0.0);
    // Page Up three times, then Shift+Page Up: 8 steps of 1 m.
    let step = app.road_draw.raise_step;
    for steps in [1.0, 1.0, 1.0, 5.0] {
        app.road_action(RoadAction::Raise(steps));
    }
    assert!((app.road_draw.raise - 8.0 * step).abs() < 1e-9);
    app.road_action(RoadAction::Raise(-8.0));
    assert_eq!(app.road_draw.raise, 0.0);

    // Points on the ground at each end and raised 10 in the middle (as
    // the tool clicks them with Page Up pressed): a bridge in the middle,
    // ramps on fill each side, the ground left alone under the span.
    let ground = |x: f32| 20.0 + x * 0.1;
    let points = [
        Vec3::new(-100.0, ground(-100.0), 0.0),
        Vec3::new(-15.0, ground(-15.0) + 10.0, 0.0),
        Vec3::new(15.0, ground(15.0) + 10.0, 0.0),
        Vec3::new(100.0, ground(100.0), 0.0),
    ];
    let before = ground_at(&app, terrain, 0.0, 0.0);
    let path = app.draw_road(PathPreset::Road, &points).unwrap();
    let spline = app.world.get(path).unwrap().parent().unwrap();
    let ids = crate::splines::points(&app.world, spline);
    assert_eq!(ids.len(), 4);
    assert!(
        ids.iter()
            .all(|&id| Elevation::of(&app.world, id) == Elevation::Automatic)
    );
    app.generate_frame();
    let names: Vec<String> = app
        .world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect();
    assert!(names.iter().any(|n| n == "BridgeDeck"), "{names:?}");
    assert!((ground_at(&app, terrain, 0.0, 0.0) - before).abs() < 1e-3);

    // On the ground all along: nothing built under it, as a road on the
    // ground.
    let flat = [
        Vec3::new(-100.0, ground(-100.0), 60.0),
        Vec3::new(100.0, ground(100.0), 60.0),
    ];
    let road = app.draw_road(PathPreset::Road, &flat).unwrap();
    app.generate_frame();
    let names: Vec<String> = app
        .world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect();
    assert!(!names.iter().any(|n| n.starts_with("Bridge")), "{names:?}");

    // Always on the ground: Page Up does nothing.
    app.road_draw.elevation = Elevation::Ground;
    app.road_action(RoadAction::Raise(3.0));
    assert_eq!(app.road_draw.raise, 0.0);
}

#[test]
fn a_bridge_or_tunnel_is_drawn_as_the_kind_picked_in_the_height_rows() {
    use axcenity_core::spline::Elevation;
    use axcenity_procedural::structures::{BridgeKind, TunnelKind};
    let (mut app, _) = sloped_ground();
    let item = |app: &EditorApp, path: InstanceId, name: &str| match app
        .world
        .get(path)
        .unwrap()
        .property(name)
    {
        Some(Value::EnumItem(item)) => item.item.clone(),
        _ => String::new(),
    };
    let made = |app: &EditorApp, path: InstanceId| -> Vec<String> {
        app.world
            .get(path)
            .unwrap()
            .children()
            .iter()
            .map(|&id| app.world.get(id).unwrap().name().to_owned())
            .collect()
    };
    app.road_draw.elevation = Elevation::Bridge;
    app.road_draw.height = 10.0;
    app.road_draw.bridge = BridgeKind::Truss;
    app.road_draw.sides = EmbankmentSides::Riprap;
    app.road_draw.riprap_density = 0.6;
    let points = [Vec3::new(-100.0, 10.0, 0.0), Vec3::new(100.0, 30.0, 0.0)];
    let bridge = app.draw_road(PathPreset::Road, &points).unwrap();
    assert_eq!(item(&app, bridge, "Bridge"), "Truss");
    assert_eq!(item(&app, bridge, "EmbankmentSides"), "Riprap");
    assert_eq!(
        app.world.get(bridge).unwrap().property("RiprapDensity"),
        Some(&Value::Number(0.6))
    );
    app.generate_frame();
    let names = made(&app, bridge);
    for name in ["BridgeDeck", "BridgeTruss", "BridgeAbutments", "Riprap"] {
        assert!(names.iter().any(|n| n == name), "{name}: {names:?}");
    }
    // A tunnel deep enough for its bore all the way, as a box.
    app.road_draw.elevation = Elevation::Tunnel;
    app.road_draw.height = 25.0;
    app.road_draw.ramps = false;
    app.road_draw.tunnel = TunnelKind::Box;
    let points = [Vec3::new(-100.0, 10.0, 60.0), Vec3::new(100.0, 30.0, 60.0)];
    let tunnel = app.draw_road(PathPreset::Road, &points).unwrap();
    assert_eq!(item(&app, tunnel, "Tunnel"), "Box");
    app.generate_frame();
    let names = made(&app, tunnel);
    for name in ["TunnelLining", "TunnelPortals", "TunnelLight"] {
        assert!(names.iter().any(|n| n == name), "{name}: {names:?}");
    }
    // On the ground, none of them is set.
    app.road_draw.elevation = Elevation::Ground;
    assert!(app.road_draw.structure_properties().is_empty());
}

#[test]
fn a_worn_road_writes_the_pictures_of_its_wear_decals_into_the_project() {
    let folder = super::tests::copy_of_example("part", "worn-road");
    let mut app = EditorApp::new(Some(&folder));
    app.toggle_road_tool(PathPreset::Street);
    app.road_options.wear = 0.5;
    let points = [Vec3::new(-60.0, 0.0, 40.0), Vec3::new(60.0, 0.0, 40.0)];
    let path = app.draw_road(PathPreset::Street, &points).unwrap();
    app.generate_frame();
    let textures: Vec<String> = app
        .world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| {
            let decal = app.world.get(id)?;
            (decal.name() == "Wear")
                .then(|| decal.property("Texture")?.as_str().map(str::to_owned))?
        })
        .collect();
    assert!(textures.len() > 10, "{textures:?}");
    for texture in &textures {
        assert!(folder.join(texture).is_file(), "{texture}");
    }
    // Its raised patches and silt banks stand on their looks' own meshes,
    // written with the pictures.
    let meshes: Vec<String> = app
        .world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| {
            let part = app.world.get(id)?;
            matches!(part.name(), "RaisedPatch" | "DirtBank")
                .then(|| part.property("MeshId")?.as_str().map(str::to_owned))?
        })
        .collect();
    assert!(!meshes.is_empty());
    for mesh in &meshes {
        assert!(folder.join(mesh).is_file(), "{mesh}");
    }
    // A road uses a few looks of each kind, not one a decal.
    let mut looks = textures.clone();
    looks.sort();
    looks.dedup();
    assert!(looks.len() < textures.len());
    // The tab with its Wear slider, for a look.
    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(snapshots).join("roads-panel-wear.png"),
            egui::vec2(260.0, 1150.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
            },
        );
    }
}

/// A causeway's riprap stones are drawn in photographed granite: the
/// first road that lays them writes its maps and material file into the
/// project, and every section of stones names it.
#[test]
fn riprap_writes_its_granite_into_the_project_and_its_stones_use_it() {
    use axcenity_core::spline::Elevation;
    use axcenity_procedural::structures::{RIPRAP_STONE_MATERIAL, RIPRAP_STONE_TONES};
    let folder = super::tests::copy_of_example("part", "riprap-stone");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    for (name, value) in [
        ("Position", Vector3::default()),
        ("Size", Vector3::new(256.0, 100.0, 256.0)),
    ] {
        let _ = app.world.set_property(terrain, name, Value::Vector3(value));
    }
    let data = TerrainData::flat(129, 129, 0.1).unwrap();
    app.world.set_terrain(terrain, Arc::new(data));
    assert!(!folder.join(RIPRAP_STONE_MATERIAL).exists());
    app.road_draw.elevation = Elevation::Embankment;
    app.road_draw.height = 8.0;
    app.road_draw.sides = EmbankmentSides::Riprap;
    let points = [Vec3::new(-110.0, 10.0, 0.0), Vec3::new(110.0, 10.0, 0.0)];
    let road = app.draw_road(PathPreset::Road, &points).unwrap();
    app.generate_frame();
    let stones: Vec<InstanceId> = app
        .world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().name() == "RiprapStones")
        .collect();
    assert!(stones.len() > 1, "in sections: {}", stones.len());
    for &id in &stones {
        let variant = app.world.get(id).unwrap().property("MaterialVariant");
        let variant = variant.and_then(Value::as_str).unwrap_or_default();
        assert!(RIPRAP_STONE_TONES.contains(&variant), "{variant}");
    }
    // Each of its three tones in the granite's maps, a shade apart: the
    // light and mid grey ones in the granite turned grey, the fewest in
    // its warm brown as photographed.
    let mut shades = Vec::new();
    for (k, tone) in RIPRAP_STONE_TONES.into_iter().enumerate() {
        let material = std::fs::read_to_string(folder.join(tone)).unwrap();
        let color = if k < 2 {
            "gabion_stone_color.jpg"
        } else {
            "riprap_granite_color.jpg"
        };
        for map in [
            color,
            "riprap_granite_normal.jpg",
            "riprap_granite_height_rough_ao.jpg",
        ] {
            assert!(material.contains(map), "{material}");
            assert!(
                folder.join("assets/roads/textures").join(map).is_file(),
                "{map}"
            );
        }
        let file = app.assets.material(tone).expect(tone);
        shades.push(format!("{:?}", file.color));
    }
    shades.dedup();
    assert_eq!(shades.len(), 3, "{shades:?}");
    assert!(app.assets.material(RIPRAP_STONE_MATERIAL).is_some());
    // The bedding under them in darkened pea gravel, not black.
    use axcenity_procedural::structures::RIPRAP_BEDDING_MATERIAL;
    let bedding = app
        .world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| app.world.get(id))
        .find(|c| c.name() == "Riprap")
        .unwrap();
    assert_eq!(
        bedding.property("MaterialVariant").and_then(Value::as_str),
        Some(RIPRAP_BEDDING_MATERIAL)
    );
    let material = std::fs::read_to_string(folder.join(RIPRAP_BEDDING_MATERIAL)).unwrap();
    assert!(material.contains("pea_gravel_color.jpg"), "{material}");
    assert!(app.assets.material(RIPRAP_BEDDING_MATERIAL).is_some());
}

/// A gabion's stones are drawn in the granite turned grey: the first road
/// that lays gabions writes a grey colour map beside the granite's other
/// maps, and its material file.
#[test]
fn gabions_write_their_grey_stone_into_the_project() {
    use axcenity_core::spline::Elevation;
    use axcenity_procedural::structures::GABION_STONE_MATERIAL;
    let folder = super::tests::copy_of_example("part", "gabion-stone");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    for (name, value) in [
        ("Position", Vector3::default()),
        ("Size", Vector3::new(256.0, 100.0, 256.0)),
    ] {
        let _ = app.world.set_property(terrain, name, Value::Vector3(value));
    }
    let data = TerrainData::flat(129, 129, 0.1).unwrap();
    app.world.set_terrain(terrain, Arc::new(data));
    app.road_draw.elevation = Elevation::Embankment;
    app.road_draw.height = 8.0;
    app.road_draw.sides = EmbankmentSides::Gabions;
    let points = [Vec3::new(-60.0, 10.0, 0.0), Vec3::new(60.0, 10.0, 0.0)];
    app.draw_road(PathPreset::Road, &points).unwrap();
    app.generate_frame();
    let material = std::fs::read_to_string(folder.join(GABION_STONE_MATERIAL)).unwrap();
    assert!(material.contains("gabion_stone_color.jpg"), "{material}");
    let picture = image::open(folder.join("assets/roads/textures/gabion_stone_color.jpg"))
        .unwrap()
        .to_rgb8();
    // Grey: red, green and blue about the same on average, a mid grey.
    let count = f64::from(picture.width() * picture.height());
    let mean = |k: usize| picture.pixels().map(|p| f64::from(p[k])).sum::<f64>() / count;
    let (r, g, b) = (mean(0), mean(1), mean(2));
    assert!((r - b).abs() < 10.0 && (r - g).abs() < 6.0, "{r} {g} {b}");
    assert!(g > 100.0 && g < 140.0, "{g}");
    assert!(
        folder
            .join("assets/roads/textures/riprap_granite_normal.jpg")
            .is_file()
    );
    assert!(app.assets.material(GABION_STONE_MATERIAL).is_some());
}

#[test]
fn a_tree_lined_street_writes_its_trees_into_the_project_and_stands_them_in_their_grates() {
    use axcenity_procedural::streetscape::VergeSurface;
    use axcenity_procedural::strip_furniture::StreetTree;
    let folder = super::tests::copy_of_example("part", "street-trees");
    let mut app = EditorApp::new(Some(&folder));
    app.toggle_road_tool(PathPreset::Street);
    app.road_options.sidewalk = 5.0;
    app.road_options.verge = 4.0;
    app.road_options.verge_surface = VergeSurface::Pavers;
    app.road_options.tree_grates = 28.0;
    app.road_options.street_tree = StreetTree::Oak;
    let points = [Vec3::new(-80.0, 0.0, 40.0), Vec3::new(80.0, 0.0, 40.0)];
    let path = app.draw_road(PathPreset::Street, &points).unwrap();
    app.generate_frame();
    let names: Vec<String> = app
        .world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect();
    for name in ["StreetTree", "TreeGrates", "TreeTrunks", "Benches"] {
        assert!(names.iter().any(|n| n == name), "{name}: {names:?}");
    }
    // The oak's recipe and model are written, for the Tree Studio too,
    // and those of each other look the street uses.
    let trees = folder.join("assets/trees");
    assert!(trees.join("StreetOak.axtree").is_file());
    assert!(trees.join("StreetOak.glb").is_file());
    let used: Vec<String> = app
        .world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| app.world.get(id).unwrap().property("MeshId"))
        .filter_map(|mesh| mesh.as_str().map(str::to_owned))
        .filter(|mesh| StreetTree::of_mesh_id(mesh).is_some())
        .collect();
    assert!(
        used.iter().any(|mesh| mesh != &StreetTree::Oak.mesh_id()),
        "{used:?}"
    );
    for mesh in &used {
        assert!(folder.join(mesh).is_file(), "{mesh}");
        assert!(folder.join(mesh.replace(".glb", ".axtree")).is_file());
    }
    assert!(
        app.assets
            .model_blocking(&StreetTree::Oak.mesh_id())
            .is_some()
    );
}

#[test]
fn the_new_kinds_draw_with_their_own_surfaces_and_cobblestones_bring_their_photographs() {
    let folder = super::tests::copy_of_example("part", "road-surfaces");
    let mut app = EditorApp::new(Some(&folder));
    let mut z = -60.0;
    let mut drawn = Vec::new();
    for kind in [
        PathPreset::Highway,
        PathPreset::CobblestoneStreet,
        PathPreset::Alley,
        PathPreset::Boardwalk,
    ] {
        let points = [Vec3::new(-60.0, 0.0, z), Vec3::new(60.0, 0.0, z)];
        let path = app.draw_road(kind, &points).unwrap();
        assert_eq!(PathPreset::of(app.world.get(path).unwrap()), Some(kind));
        drawn.push((kind, path));
        z += 40.0;
    }
    app.generate_frame();
    let pieces = |path: InstanceId| -> Vec<String> {
        app.world
            .get(path)
            .unwrap()
            .children()
            .iter()
            .map(|&id| app.world.get(id).unwrap().name().to_owned())
            .collect()
    };
    let variant = |path: InstanceId| {
        app.world
            .get(path)
            .unwrap()
            .property("SurfaceMaterialVariant")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned()
    };
    for (kind, path) in drawn {
        let names = pieces(path);
        assert!(names.iter().any(|n| n == "Surface"), "{kind:?}: {names:?}");
        match kind {
            PathPreset::Highway => {
                assert!(names.iter().any(|n| n == "MedianBarrier"), "{names:?}");
                assert_eq!(variant(path), super::roads::ASPHALT_MATERIAL);
            }
            PathPreset::CobblestoneStreet => {
                let file = variant(path);
                assert_eq!(file, super::roads::COBBLESTONE_MATERIAL);
                // The material file and its photographs, in the project,
                // turned so the rows of stones run across the road.
                let text = std::fs::read_to_string(folder.join(&file)).unwrap();
                assert!(text.contains("cobblestone_color.jpg"), "{text}");
                assert!(text.contains("\"rotation\": 90"), "{text}");
                for map in ["color", "normal", "rough_ao"] {
                    let map = format!("assets/roads/textures/cobblestone_{map}.jpg");
                    assert!(folder.join(&map).is_file(), "{map}");
                }
                let surface = app
                    .world
                    .get(path)
                    .unwrap()
                    .children()
                    .iter()
                    .copied()
                    .find(|&id| app.world.get(id).unwrap().name() == "Surface")
                    .unwrap();
                assert_eq!(
                    app.world.get(surface).unwrap().property("MaterialVariant"),
                    Some(&Value::String(file))
                );
            }
            PathPreset::Boardwalk => {
                assert!(names.iter().any(|n| n == "Boards"), "{names:?}");
                assert_eq!(variant(path), "");
            }
            _ => assert_eq!(variant(path), ""),
        }
    }
}

#[test]
fn the_roads_panel_sets_what_stands_beside_the_next_road() {
    use axcenity_procedural::road_props::{Barrier, Ends, Lights, Sides};
    let (mut app, _terrain) = sloped_ground();
    app.toggle_road_tool(PathPreset::Road);
    let own = super::road_panel::RoadOptions::of(PathPreset::Road);
    assert_eq!(own.barrier, Barrier::None, "nothing beside a road at first");
    assert_eq!(own.lights, Lights::None);
    assert!(!own.walls && !own.median);
    // Picked in the panel: a guardrail on the left, lights taking turns.
    app.road_options.barrier = Barrier::Guardrail;
    app.road_options.barrier_sides = Sides::Left;
    app.road_options.barrier_ends = Ends::ExtruderHead;
    app.road_options.lights = Lights::Arm;
    app.road_options.light_sides = Sides::Staggered;
    app.road_options.light_spacing = 60.0;
    app.road_options.walls = true;
    let path = app
        .draw_road(
            PathPreset::Road,
            &[Vec3::new(-40.0, 16.0, 0.0), Vec3::new(40.0, 24.0, 0.0)],
        )
        .unwrap();
    let item = |name: &str| match app.world.get(path).unwrap().property(name) {
        Some(Value::EnumItem(item)) => item.item.clone(),
        other => panic!("{name} is {other:?}"),
    };
    assert_eq!(item("Barrier"), "Guardrail");
    assert_eq!(item("BarrierSides"), "Left");
    assert_eq!(item("BarrierEnds"), "ExtruderHead");
    assert_eq!(item("StreetLights"), "Arm");
    assert_eq!(item("StreetLightSides"), "Staggered");
    let property = |name: &str| app.world.get(path).unwrap().property(name).cloned();
    assert_eq!(property("StreetLightSpacing"), Some(Value::Number(60.0)));
    assert_eq!(property("RetainingWalls"), Some(Value::Bool(true)));
    assert_eq!(property("MedianBarrier"), Some(Value::Bool(false)));
    // The road reads them back as what it stands beside it.
    let props =
        axcenity_procedural::road_props::PropSettings::of(app.world.get(path).unwrap()).unwrap();
    assert_eq!(props.barrier, Barrier::Guardrail);
    assert_eq!(props.light_sides, Sides::Staggered);
    assert!(props.walls);
    // The tab draws the roadside tiles and rows.
    let ctx = crate::theme::test_context();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.road_pane(ui));
    out.textures_delta.clear();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let folder = std::path::PathBuf::from(folder);
        crate::snapshot::snapshot(
            &folder.join("roads-panel-roadside.png"),
            egui::vec2(260.0, 1700.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
            },
        );
    }
}

#[test]
fn the_roads_panel_strings_utility_poles_along_the_next_road() {
    use axcenity_procedural::road_props::{Poles, Sides};
    let (mut app, _terrain) = sloped_ground();
    app.toggle_road_tool(PathPreset::Road);
    let own = super::road_panel::RoadOptions::of(PathPreset::Road);
    assert_eq!(own.poles, Poles::None, "no poles beside a road at first");
    assert_eq!(own.pole_sides, Sides::Right);
    app.road_options.poles = Poles::Concrete;
    app.road_options.pole_sides = Sides::Left;
    app.road_options.pole_spacing = 100.0;
    let path = app
        .draw_road(
            PathPreset::Road,
            &[Vec3::new(-40.0, 16.0, 0.0), Vec3::new(40.0, 24.0, 0.0)],
        )
        .unwrap();
    let instance = app.world.get(path).unwrap();
    let item = |name: &str| match instance.property(name) {
        Some(Value::EnumItem(item)) => item.item.clone(),
        other => panic!("{name} is {other:?}"),
    };
    assert_eq!(item("UtilityPoles"), "Concrete");
    assert_eq!(item("UtilityPoleSides"), "Left");
    assert_eq!(
        instance.property("UtilityPoleSpacing"),
        Some(&Value::Number(100.0))
    );
    let props = axcenity_procedural::road_props::PropSettings::of(instance).unwrap();
    assert_eq!(props.poles, Poles::Concrete);
    assert_eq!(props.pole_sides, Sides::Left);
    // The tab draws the poles' tiles and rows.
    let ctx = crate::theme::test_context();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.road_pane(ui));
    out.textures_delta.clear();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let folder = std::path::PathBuf::from(folder);
        crate::snapshot::snapshot(
            &folder.join("roads-panel-utility-poles.png"),
            egui::vec2(260.0, 1900.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
            },
        );
    }
}

#[test]
fn an_old_projects_unchanged_asphalt_material_is_brought_up_to_date_and_its_own_edits_kept() {
    let folder = super::tests::copy_of_example("part", "old-asphalt");
    // The material file as an older engine wrote it (the smoother photo,
    // 6 units a copy), and a colour map the project painted over.
    let material = folder.join(super::roads::ASPHALT_MATERIAL);
    std::fs::create_dir_all(material.parent().unwrap()).unwrap();
    let written = super::roads::old_asphalt_json();
    std::fs::write(&material, &written).unwrap();
    let painted = folder.join("assets/roads/textures/asphalt_color.jpg");
    std::fs::create_dir_all(painted.parent().unwrap()).unwrap();
    std::fs::write(&painted, b"the project's own picture").unwrap();

    let replaced = super::roads::refresh_old_road_maps(&folder);
    assert_eq!(replaced, [super::roads::ASPHALT_MATERIAL]);
    // Today's: the finer photo, 1.2 m a copy.
    let today = std::fs::read_to_string(&material).unwrap();
    assert_ne!(today, written);
    assert!(today.contains("2.33"), "{today}");
    assert_eq!(
        std::fs::read(&painted).unwrap(),
        b"the project's own picture"
    );
    // And again changes nothing.
    assert!(super::roads::refresh_old_road_maps(&folder).is_empty());
}

#[test]
fn an_old_projects_unchanged_ballast_material_gets_stones_of_their_real_size() {
    let folder = super::tests::copy_of_example("part", "old-ballast");
    // The material files as older engines wrote them (the photo every 2 m,
    // its stones half their real size; then its copies shuffled).
    let material = folder.join(axcenity_procedural::rail::BALLAST_MATERIAL);
    std::fs::create_dir_all(material.parent().unwrap()).unwrap();
    for written in super::roads::old_ballast_jsons() {
        std::fs::write(&material, &written).unwrap();
        let replaced = super::roads::refresh_old_road_maps(&folder);
        assert_eq!(replaced, [axcenity_procedural::rail::BALLAST_MATERIAL]);
        // Today's: 4 m a copy, 8 units of texture coordinates every 11.4,
        // its copies not shuffled (so its stones never show twice).
        let today: axcenity_assets::MaterialFile =
            serde_json::from_str(&std::fs::read_to_string(&material).unwrap()).unwrap();
        let tiling = today.tiling.unwrap();
        assert!((tiling[0] - 0.7).abs() < 0.01, "{tiling:?}");
        assert_eq!(today.keep_joints_lined_up, Some(true));
        assert!(
            today.hide_repeats.is_some_and(|h| h > 0.0),
            "still in patches"
        );
        // And again changes nothing.
        assert!(super::roads::refresh_old_road_maps(&folder).is_empty());
    }
    // A project's own ballast is kept.
    std::fs::write(&material, "{\"color\": [0.5, 0.5, 0.5]}").unwrap();
    assert!(super::roads::refresh_old_road_maps(&folder).is_empty());
}

#[test]
fn todays_road_maps_are_none_of_the_old_ones_they_replace() {
    use super::roads::{
        ASPHALT_MAPS, OLD_ASPHALT_MAPS, OLD_ROAD_PAINT_MAPS, OLD_ROAD_SURFACE_MAPS,
        ROAD_PAINT_MAPS, ROAD_SURFACE_MAPS, fnv1a,
    };
    // Each set's maps (file and bytes) and the old maps it replaces (file,
    // length and hash).
    type Maps = &'static [(&'static str, &'static [u8])];
    type Olds = &'static [(&'static str, usize, u64)];
    let surfaces: Vec<(&str, &[u8])> = ROAD_SURFACE_MAPS.concat();
    let surfaces: Maps = surfaces.leak();
    let sets: [(Maps, Olds); 3] = [
        (&ASPHALT_MAPS, &OLD_ASPHALT_MAPS),
        (&ROAD_PAINT_MAPS, &OLD_ROAD_PAINT_MAPS),
        (surfaces, &OLD_ROAD_SURFACE_MAPS),
    ];
    for (maps, olds) in sets {
        for &(file, bytes) in maps {
            assert!(
                !olds.iter().any(|&(old, length, hash)| old == file
                    && length == bytes.len()
                    && hash == fnv1a(bytes)),
                "{file} would be replaced by itself every time a project opens"
            );
        }
        // Every old map is one of the set's own files.
        for &(old, _, _) in olds {
            assert!(maps.iter().any(|(file, _)| *file == old), "{old}");
        }
    }
}

/// A steel girder bridge's concrete and weathering steel are photographed:
/// the first road that lays them writes their maps and material files
/// into the project, and its pieces name them.
#[test]
fn a_bridge_writes_its_concrete_and_weathering_steel_into_the_project() {
    use axcenity_core::spline::Elevation;
    use axcenity_procedural::structures::{
        BRIDGE_CONCRETE_MATERIAL, BridgeKind, WEATHERING_STEEL_MATERIAL,
    };
    let folder = super::tests::copy_of_example("part", "bridge-looks");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    for (name, value) in [
        ("Position", Vector3::default()),
        ("Size", Vector3::new(256.0, 100.0, 256.0)),
    ] {
        let _ = app.world.set_property(terrain, name, Value::Vector3(value));
    }
    let data = TerrainData::flat(129, 129, 0.1).unwrap();
    app.world.set_terrain(terrain, Arc::new(data));
    for file in [BRIDGE_CONCRETE_MATERIAL, WEATHERING_STEEL_MATERIAL] {
        assert!(!folder.join(file).exists(), "{file}");
    }
    app.road_draw.elevation = Elevation::Bridge;
    app.road_draw.height = 12.0;
    app.road_draw.bridge = BridgeKind::SteelGirder;
    // Held up to its ends, so its abutments stand the full height.
    app.road_draw.ramps = false;
    let points = [Vec3::new(-110.0, 10.0, 0.0), Vec3::new(110.0, 10.0, 0.0)];
    let road = app.draw_road(PathPreset::Road, &points).unwrap();
    app.generate_frame();
    let variant = |name: &str| {
        let road = app.world.get(road).unwrap();
        let id = *road
            .children()
            .iter()
            .find(|&&id| app.world.get(id).unwrap().name() == name)
            .unwrap_or_else(|| panic!("no {name}"));
        let variant = app.world.get(id).unwrap().property("MaterialVariant");
        variant.and_then(Value::as_str).map(str::to_owned)
    };
    assert_eq!(
        variant("SteelGirders").as_deref(),
        Some(WEATHERING_STEEL_MATERIAL)
    );
    for name in ["BridgePiers", "BridgeDeck", "BridgeAbutments"] {
        assert_eq!(
            variant(name).as_deref(),
            Some(BRIDGE_CONCRETE_MATERIAL),
            "{name}"
        );
    }
    // Its abutments' panels, in batches a shade apart (each batch may be
    // cut into more than one stretch), each one's file written.
    let mut panels: Vec<String> = app
        .world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| app.world.get(id))
        .filter(|child| child.name().starts_with("AbutmentPanels"))
        .filter_map(|child| child.property("MaterialVariant").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    panels.sort();
    panels.dedup();
    assert_eq!(panels.len(), 3, "{panels:?}");
    for file in &panels {
        assert!(folder.join(file).is_file(), "{file}");
        assert!(app.assets.material(file).is_some(), "{file}");
    }
    for (file, prefix) in [
        (BRIDGE_CONCRETE_MATERIAL, "bridge_concrete"),
        (WEATHERING_STEEL_MATERIAL, "weathering_steel"),
    ] {
        let material = std::fs::read_to_string(folder.join(file)).unwrap();
        for map in ["color", "normal", "rough_ao"] {
            let map = format!("{prefix}_{map}.jpg");
            assert!(material.contains(&map), "{material}");
            assert!(
                folder.join("assets/roads/textures").join(&map).is_file(),
                "{map}"
            );
        }
        assert!(app.assets.material(file).is_some(), "{file}");
    }
}

/// A stone arch bridge writes its dressed stone (our own ashlar) into the
/// project, the walls and the rings round its openings a shade apart.
#[test]
fn a_stone_arch_bridge_writes_its_dressed_stone_into_the_project() {
    use axcenity_core::spline::Elevation;
    use axcenity_procedural::structures::{
        BRIDGE_RING_STONE_MATERIAL, BRIDGE_STONE_MATERIAL, BridgeKind,
    };
    let folder = super::tests::copy_of_example("part", "arch-looks");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    for (name, value) in [
        ("Position", Vector3::default()),
        ("Size", Vector3::new(256.0, 100.0, 256.0)),
    ] {
        let _ = app.world.set_property(terrain, name, Value::Vector3(value));
    }
    app.world
        .set_terrain(terrain, Arc::new(TerrainData::flat(129, 129, 0.1).unwrap()));
    app.road_draw.elevation = Elevation::Bridge;
    app.road_draw.height = 12.0;
    app.road_draw.bridge = BridgeKind::Arch;
    app.road_draw.ramps = false;
    let points = [Vec3::new(-110.0, 10.0, 0.0), Vec3::new(110.0, 10.0, 0.0)];
    let road = app.draw_road(PathPreset::Road, &points).unwrap();
    app.generate_frame();
    let variants: Vec<(String, String)> = app
        .world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| app.world.get(id))
        .filter_map(|child| {
            let variant = child.property("MaterialVariant").and_then(Value::as_str)?;
            Some((child.name().to_owned(), variant.to_owned()))
        })
        .collect();
    // (the voussoirs each cut on their own: plain dressed faces)
    for (name, file, maps) in [
        ("BridgeArches", BRIDGE_STONE_MATERIAL, "ashlar"),
        ("ArchRings", BRIDGE_RING_STONE_MATERIAL, "ashlar_plain"),
    ] {
        assert!(
            variants.iter().any(|(n, v)| n == name && v == file),
            "{name} {variants:?}"
        );
        let material = std::fs::read_to_string(folder.join(file)).unwrap();
        // (the walls' joints kept lined up where its repeats are hidden;
        // the voussoirs' plain faces have none to keep)
        assert_eq!(
            material.contains("keepJointsLinedUp"),
            maps == "ashlar",
            "{material}"
        );
        for map in ["color", "normal", "rough_ao"] {
            let map = format!("{maps}_{map}.jpg");
            assert!(material.contains(&map), "{material}");
            assert!(
                folder.join("assets/roads/textures").join(&map).is_file(),
                "{map}"
            );
        }
        assert!(app.assets.material(file).is_some(), "{file}");
    }
}

/// Each piece of text the Roads tab shows, drawn `width` points across.
fn road_pane_texts(app: &mut EditorApp, width: f32) -> Vec<String> {
    let ctx = crate::theme::test_context();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, 4000.0),
        )),
        ..egui::RawInput::default()
    };
    let output = crate::theme::run(&ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
    });
    output
        .shapes
        .into_iter()
        .filter_map(|clipped| match clipped.shape {
            egui::Shape::Text(shape) => Some(shape.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn paths_people_walk_are_offered_only_what_a_path_has() {
    let (mut app, _terrain) = sloped_ground();
    let road_only = [
        "Lanes each way",
        "Curbs",
        "Sidewalks",
        "Crosswalks",
        "Bike lanes",
        "Barrier",
        "Middle barrier",
        "Edge posts",
        "Tall pole",
        "High mast",
    ];
    app.toggle_road_tool(PathPreset::Street);
    // With More options open, where most of them are.
    app.road_draw.more_options = true;
    let street = road_pane_texts(&mut app, 300.0);
    for name in road_only {
        assert!(street.iter().any(|t| t == name), "a street offers {name}");
    }
    for kind in [
        PathPreset::Boardwalk,
        PathPreset::ConcretePath,
        PathPreset::Footpath,
        PathPreset::Trail,
    ] {
        app.toggle_road_tool(kind);
        let shown = road_pane_texts(&mut app, 300.0);
        for name in road_only {
            assert!(!shown.iter().any(|t| t == name), "{kind:?} offers {name}");
        }
        for name in [
            "Width",
            "Follow the ground",
            "Wear",
            "Streetlights",
            "Lantern",
        ] {
            assert!(shown.iter().any(|t| t == name), "{kind:?} lacks {name}");
        }
        // A path people walk can be kept a plain slope, for bikes and
        // wheelchairs; a boardwalk lays no steps.
        let steps = shown.iter().any(|t| t == "Steps on steep parts");
        assert_eq!(steps, kind != PathPreset::Boardwalk, "{kind:?}");
        // With lengths in units, its width in metres beside it.
        let width = super::road_panel::RoadOptions::of(kind).width;
        let metres = format!(
            "≈ {}",
            axcenity_core::units::format_length(width, axcenity_core::units::LengthUnit::Metres)
        );
        assert!(shown.contains(&metres), "{kind:?}: {metres} in {shown:?}");
        // Nothing it can't have is set when it's drawn.
        let options = &app.road_options;
        assert_eq!(
            options.barrier,
            axcenity_procedural::road_props::Barrier::None
        );
        assert_eq!(
            options.lights,
            axcenity_procedural::road_props::Lights::None
        );
    }
    // Short names on the cards, with room either side.
    assert!(street.iter().any(|t| t == "Cobblestone"), "{street:?}");
    for name in ["White", "Yellow", "Snow poles"] {
        assert!(street.iter().any(|t| t == name), "{name}");
    }
}

/// The Roads tab at its narrowest and usual widths, for a street and a
/// boardwalk, and its cards beside the Floor Plan panel's (look at them
/// with `AXCENITY_SNAPSHOTS` set).
/// A card picture for the preview sheet.
type Picture = Box<dyn Fn(&egui::Painter, egui::Rect)>;

#[test]
fn the_roads_panel_draws_at_its_narrowest_and_usual_widths() {
    let (mut app, _terrain) = sloped_ground();
    for (kind, name) in [
        (PathPreset::Street, "street"),
        (PathPreset::Boardwalk, "boardwalk"),
    ] {
        app.toggle_road_tool(kind);
        for width in [260.0f32, 340.0] {
            let texts = road_pane_texts(&mut app, width);
            assert!(
                texts.iter().any(|t| t.eq_ignore_ascii_case("Kind")),
                "{texts:?}"
            );
            if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
                crate::snapshot::snapshot(
                    &std::path::PathBuf::from(folder)
                        .join(format!("roads-panel-{name}-{width}.png")),
                    egui::vec2(width, 1700.0),
                    vec![Vec::new(); 3],
                    |ui| {
                        ui.ctx().set_pixels_per_point(2.0);
                        egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
                    },
                );
            }
        }
        app.toggle_road_tool(kind);
    }
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        use axcenity_procedural::floor_plan::{RoofShape, StairShape};
        use axcenity_procedural::road_props::{
            Barrier, Delineators, Gantries, Lights, Mileposts, Poles,
        };
        let pictures = super::option_pictures::PICTURE;
        let width = super::option_pictures::CARD_WIDTH;
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("roads-cards-beside-floor-plan.png"),
            egui::vec2(560.0, 1000.0),
            vec![Vec::new(); 3],
            |ui| {
                ui.ctx().set_pixels_per_point(2.0);
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.label("Floor Plan panel");
                    ui.horizontal_wrapped(|ui| {
                        for shape in [RoofShape::Gable, RoofShape::Hip, RoofShape::Flat] {
                            super::option_pictures::roof_button(ui, false, shape);
                        }
                        super::option_pictures::stair_button(
                            ui,
                            false,
                            StairShape::Straight,
                            "Straight",
                            false,
                        );
                        super::option_pictures::stair_button(
                            ui,
                            true,
                            StairShape::L,
                            "L-Shape",
                            false,
                        );
                    });
                    ui.label("Roads panel");
                    ui.horizontal_wrapped(|ui| {
                        for kind in PathPreset::ALL {
                            super::option_pictures::card(
                                ui,
                                kind == PathPreset::Street,
                                super::road_panel::kind_card_name(kind),
                                egui::vec2(84.0, 58.0),
                                96.0,
                                |painter, rect, _| {
                                    super::road_pictures::draw_kind(painter, rect, kind)
                                },
                            );
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        let roadside: Vec<(&str, Picture)> = vec![
                            (
                                "None",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_barrier(p, r, Barrier::None)
                                }),
                            ),
                            (
                                "Guardrail",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_barrier(p, r, Barrier::Guardrail)
                                }),
                            ),
                            (
                                "Thrie beam",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_barrier(p, r, Barrier::ThrieBeam)
                                }),
                            ),
                            (
                                "Concrete",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_barrier(
                                        p,
                                        r,
                                        Barrier::ConcreteBarrier,
                                    )
                                }),
                            ),
                            (
                                "Tall F-shape",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_barrier(p, r, Barrier::FShape)
                                }),
                            ),
                            (
                                "Single slope",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_barrier(p, r, Barrier::ConstantSlope)
                                }),
                            ),
                            (
                                "Cable",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_barrier(p, r, Barrier::Cable)
                                }),
                            ),
                            (
                                "Water-filled",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_barrier(p, r, Barrier::WaterFilled)
                                }),
                            ),
                            (
                                "None",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_light(p, r, Lights::None)
                                }),
                            ),
                            (
                                "Tall pole",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_light(p, r, Lights::Arm)
                                }),
                            ),
                            (
                                "Lantern",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_light(p, r, Lights::Lantern)
                                }),
                            ),
                            (
                                "High mast",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_light(p, r, Lights::HighMast)
                                }),
                            ),
                            (
                                "None",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_posts(p, r, Delineators::None)
                                }),
                            ),
                            (
                                "White",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_posts(p, r, Delineators::WhitePosts)
                                }),
                            ),
                            (
                                "Yellow",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_posts(p, r, Delineators::YellowPosts)
                                }),
                            ),
                            (
                                "Snow poles",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_posts(p, r, Delineators::SnowPoles)
                                }),
                            ),
                            (
                                "None",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_poles(p, r, Poles::None)
                                }),
                            ),
                            (
                                "Wood",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_poles(p, r, Poles::Wood)
                                }),
                            ),
                            (
                                "Concrete",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_poles(p, r, Poles::Concrete)
                                }),
                            ),
                            (
                                "None",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_gantry(p, r, Gantries::None)
                                }),
                            ),
                            (
                                "Sign bridge",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_gantry(p, r, Gantries::SignBridge)
                                }),
                            ),
                            (
                                "Cantilever",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_gantry(p, r, Gantries::Cantilever)
                                }),
                            ),
                            (
                                "None",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_milepost(p, r, Mileposts::None)
                                }),
                            ),
                            (
                                "Every mile",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_milepost(p, r, Mileposts::Miles)
                                }),
                            ),
                            (
                                "Every tenth",
                                Box::new(|p, r| {
                                    super::road_pictures::draw_milepost(p, r, Mileposts::Tenths)
                                }),
                            ),
                        ];
                        for (name, draw) in &roadside {
                            super::option_pictures::card(
                                ui,
                                false,
                                name,
                                pictures,
                                width,
                                |p, r, _| draw(p, r),
                            );
                        }
                    });
                });
            },
        );
    }
}
