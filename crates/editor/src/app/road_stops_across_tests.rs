//! The Draw Road card says when the next leg of a street would cross a
//! track where trains stopped at a station stand, and Ctrl+M places the
//! point so it's clear of them (the click itself still places it where
//! it is: some real places are like that).

use axcenity_core::{ClassName, EnumItem, Value};
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::super::road_edit_buttons_tests::{Drive, ground};
use super::super::roads_tests::ground_at;
use super::*;
use crate::viewport::road::{RoadAction, card_text};

/// A double track along X on flat ground, with Mill Lane's platforms
/// about its middle: the ground, and where they are along it (units).
fn station(app: &mut EditorApp) -> (InstanceId, (f64, f64)) {
    let terrain = ground(app);
    let on = |app: &EditorApp, x: f32| Vec3::new(x, ground_at(app, terrain, x, 0.0), 0.0);
    let line = [on(app, -190.0), on(app, 190.0)];
    let railway = app
        .draw_road(PathPreset::DoubleTrack, &line)
        .expect("a railway");
    let item = |enum_name: &str, item: &str| EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    };
    for (name, value) in [
        (
            "Platforms",
            Value::EnumItem(item("TerrainPathPlatforms", "Both")),
        ),
        ("PlatformAt", Value::Number(0.5)),
        ("StationName", Value::String("Mill Lane".into())),
    ] {
        app.world.set_property(railway, name, value).unwrap();
    }
    app.history.seal();
    app.finish_roads();
    let platforms = axcenity_procedural::rail::station::stations_on(&app.world, railway)
        .into_iter()
        .next()
        .expect("its platforms");
    (terrain, (platforms.from, platforms.to))
}

/// Whether a street along `leg` crosses where Mill Lane's trains stand.
fn blocked(app: &EditorApp, leg: &[Vec3]) -> bool {
    let settings = app.new_road_settings(PathPreset::Street).unwrap();
    axcenity_procedural::rail_crossings::trains_stop_across(&app.world, leg, &settings, None)
        .is_some()
}

#[test]
fn a_street_drawn_across_where_stopped_trains_stand_says_so_and_ctrl_m_moves_it_clear() {
    let mut app = EditorApp::new(None);
    let (terrain, (from, to)) = station(&mut app);
    let middle = ((from + to) / 2.0) as f32 - 190.0;
    app.toggle_road_tool(PathPreset::Street);
    let y = ground_at(&app, terrain, middle, 0.0);
    let (start, hover) = (Vec3::new(middle, y, -80.0), Vec3::new(middle, y, 80.0));
    let tool = &mut app.viewport.road_tool;
    tool.mode = crate::viewport::road_draw::DrawMode::Line;
    tool.points = vec![start];
    tool.hover = Some(hover);
    app.update_stops_across();
    let across = app
        .viewport
        .road_tool
        .stops_across
        .clone()
        .expect("the card says the trains would block it");
    assert_eq!(across.station, "Mill Lane");
    let card = card_text(&app.viewport.road_tool, start, hover);
    assert!(
        card.contains("Trains stopping at Mill Lane would block this street.")
            && card.contains("Ctrl+M moves it"),
        "{card}"
    );
    // Away from the platforms, nothing.
    app.viewport.road_tool.points = vec![Vec3::new(-170.0, y, -80.0)];
    app.viewport.road_tool.hover = Some(Vec3::new(-170.0, y, 80.0));
    app.update_stops_across();
    assert!(app.viewport.road_tool.stops_across.is_none());
    // Ctrl+M's point: the leg to it crosses clear of them.
    app.viewport.road_tool.points = vec![start];
    app.viewport.road_tool.hover = Some(hover);
    app.update_stops_across();
    let moved = app
        .viewport
        .road_tool
        .clear_of_stopped_trains(&app.world, 0.0)
        .expect("somewhere clear");
    assert!(!blocked(&app, &[start, moved]), "{start} -> {moved}");
    assert!(moved.z > 0.0 && (moved.x - middle).abs() > 10.0, "{moved}");
    // Placing it there lays the leg as a click there would.
    app.road_action(RoadAction::Lay(vec![start, moved]));
    app.finish_roads();
    let streets: Vec<_> = app
        .world
        .all_of(ClassName::TerrainPath)
        .filter(|&path| {
            app.world
                .get(path)
                .is_some_and(|p| PathPreset::of(p) == Some(PathPreset::Street))
        })
        .collect();
    assert_eq!(streets.len(), 1);
}

/// The same, driven: a click, the mouse across the platforms, Ctrl+M.
#[test]
fn ctrl_m_while_drawing_places_the_next_point_clear_of_stopped_trains() {
    let Some(mut drive) = Drive::open("ctrl_m_clear_of_stopped_trains") else {
        return;
    };
    let (middle, y) = {
        let mut app = drive.app.borrow_mut();
        let (terrain, (from, to)) = station(&mut app);
        let middle = ((from + to) / 2.0) as f32 - 190.0;
        let y = ground_at(&app, terrain, middle, 0.0);
        app.select_from_viewport(None);
        app.toggle_road_tool(PathPreset::Street);
        app.viewport
            .look_at(Vec3::new(0.0, 420.0, 160.0), Vec3::new(0.0, 0.0, 0.0));
        (middle, y)
    };
    drive.idle(3);
    let start = Vec3::new(middle, y, -80.0);
    drive.click(drive.on_screen(start));
    drive.hover(drive.on_screen(Vec3::new(middle, y, 80.0)));
    drive.idle(3);
    assert!(
        drive.app.borrow().viewport.road_tool.stops_across.is_some(),
        "the card says so before the click"
    );
    drive.key_with(
        egui::Key::M,
        egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
    );
    drive.key(egui::Key::Enter);
    let mut app = drive.app.borrow_mut();
    app.finish_roads();
    let street = app
        .world
        .all_of(ClassName::TerrainPath)
        .find(|&path| {
            app.world
                .get(path)
                .is_some_and(|p| PathPreset::of(p) == Some(PathPreset::Street))
        })
        .expect("the street");
    let spline = app.world.get(street).unwrap().parent().unwrap();
    let points: Vec<Vec3> = crate::splines::points(&app.world, spline)
        .into_iter()
        .filter_map(|point| app.world.get(point)?.property("Position")?.as_vector3())
        .map(|v| Vec3::new(v.x, v.y, v.z))
        .collect();
    assert_eq!(points.len(), 2, "{points:?}");
    assert!(!blocked(&app, &points), "{points:?}");
    // One step to take it back.
    app.undo();
    assert!(app.world.get(street).is_none());
}

/// A street already drawn across them, selected: "Move it clear" turns
/// its stretch there so it crosses clear, as one undo step.
#[test]
fn move_it_clear_turns_a_drawn_streets_stretch_clear_in_one_step() {
    let mut app = EditorApp::new(None);
    let (terrain, (from, to)) = station(&mut app);
    let middle = ((from + to) / 2.0) as f32 - 190.0;
    let on = |app: &EditorApp, x: f32, z: f32| Vec3::new(x, ground_at(app, terrain, x, z), z);
    let line = [on(&app, middle, -80.0), on(&app, middle, 80.0)];
    let street = app.draw_road(PathPreset::Street, &line).expect("a street");
    app.history.seal();
    app.finish_roads();
    app.select_from_viewport(Some(street));
    let offer = app.stops_clear_offer().expect("Move it clear is offered");
    assert!((offer.at.x - middle).abs() < 1.0, "{offer:?}");
    let before = app.history.undo_label().map(str::to_owned);
    app.move_clear_of_stopped_trains();
    app.finish_roads();
    let spline = app.world.get(street).unwrap().parent().unwrap();
    let points: Vec<Vec3> = crate::splines::points(&app.world, spline)
        .into_iter()
        .filter_map(|point| app.world.get(point)?.property("Position")?.as_vector3())
        .map(|v| Vec3::new(v.x, v.y, v.z))
        .collect();
    assert_eq!(points.len(), 2);
    assert!(!blocked(&app, &points), "{points:?}");
    assert!(app.stops_clear_offer().is_none(), "nothing more to move");
    assert_ne!(app.history.undo_label().map(str::to_owned), before);
    app.undo();
    let back: Vec<Vec3> = crate::splines::points(&app.world, spline)
        .into_iter()
        .filter_map(|point| app.world.get(point)?.property("Position")?.as_vector3())
        .map(|v| Vec3::new(v.x, v.y, v.z))
        .collect();
    assert!(back[1].distance(line[1]) < 0.01, "{back:?}");
}
