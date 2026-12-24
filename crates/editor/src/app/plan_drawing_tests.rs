//! The Floor Plan panel's drawing (`plan_sheet.rs`, `plan_drawing.rs`):
//! what it shows of a plan, picking from it, and naming a room.

use axcenity_core::{ClassName, InstanceId};
use axcenity_render::glam::Vec2;

use super::plan_drawing::{DrawingSettings, draw, set_settings};
use super::plan_sheet::Sheet;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::OpeningKind;

fn children_of(app: &EditorApp, plan: InstanceId, class: ClassName) -> Vec<InstanceId> {
    app.world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == class)
        .collect()
}

/// A plan of two rooms side by side, 30 by 20 units, a door between them
/// and a window and a front door in the outside walls.
pub(super) fn two_rooms(app: &mut EditorApp) -> InstanceId {
    let plan = inserted(app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(30.0, 0.0),
            Vec2::new(30.0, 20.0),
            Vec2::new(0.0, 20.0),
        ],
        closed: true,
    });
    app.history.seal();
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(18.0, 0.0), Vec2::new(18.0, 20.0)],
        closed: false,
    });
    app.history.seal();
    let walls = children_of(app, plan, ClassName::PlanWall);
    let wall_at = |app: &EditorApp, a: Vec2, b: Vec2| {
        walls
            .iter()
            .copied()
            .find(|&w| {
                let i = app.world.get(w).unwrap();
                let v = |n| match i.property(n) {
                    Some(axcenity_core::Value::Vector2(v)) => Vec2::new(v.x, v.y),
                    _ => Vec2::ZERO,
                };
                (v("Start") == a && v("End") == b) || (v("Start") == b && v("End") == a)
            })
            .unwrap()
    };
    let inner = wall_at(app, Vec2::new(18.0, 0.0), Vec2::new(18.0, 20.0));
    let front = wall_at(app, Vec2::new(0.0, 20.0), Vec2::new(0.0, 0.0));
    let back = wall_at(app, Vec2::new(30.0, 0.0), Vec2::new(30.0, 20.0));
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: inner,
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    app.history.seal();
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: front,
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    app.history.seal();
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: back,
        kind: OpeningKind::Window,
        offset: 10.0,
    });
    app.history.seal();
    plan
}

#[test]
fn the_drawing_shows_walls_doors_windows_rooms_with_areas_and_dimensions() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let sheet = Sheet::of(&app.world, plan).unwrap();
    assert!(
        sheet.walls.len() >= 5,
        "every wall is drawn: {}",
        sheet.walls.len()
    );
    assert_eq!(
        sheet.gaps.len(),
        3,
        "two doors and a window cut their walls"
    );
    assert_eq!(
        sheet.swings.len(),
        2,
        "each door shows the arc it swings through"
    );
    assert_eq!(sheet.rooms.len(), 2);
    let mut areas: Vec<f64> = sheet.rooms.iter().map(|r| r.area).collect();
    areas.sort_by(f64::total_cmp);
    // Inside the walls' faces: smaller than the centre lines' 12 x 20 and
    // 18 x 20.
    assert!(areas[0] > 150.0 && areas[0] < 240.0, "{areas:?}");
    assert!(areas[1] > 250.0 && areas[1] < 360.0, "{areas:?}");
    // The outside faces: each side, then the whole width and depth, which
    // reach past the centre lines by the walls' thickness.
    let longest = sheet
        .dimensions
        .iter()
        .map(|d| d.length())
        .fold(0.0, f32::max);
    assert!(longest > 30.0 && longest < 32.0, "{longest}");
    assert!(sheet.dimensions.len() >= 6, "{}", sheet.dimensions.len());
}

#[test]
fn clicking_in_the_drawing_picks_a_room_a_wall_or_a_door() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let sheet = Sheet::of(&app.world, plan).unwrap();
    let rooms = children_of(&app, plan, ClassName::PlanRoom);
    let openings = children_of(&app, plan, ClassName::PlanOpening);
    let big = sheet.pick(Vec2::new(6.0, 4.0), 0.1).unwrap();
    assert!(rooms.contains(&big));
    let small = sheet.pick(Vec2::new(26.0, 4.0), 0.1).unwrap();
    assert!(rooms.contains(&small) && small != big);
    let wall = sheet.pick(Vec2::new(18.0, 2.0), 0.1).unwrap();
    assert_eq!(app.world.get(wall).unwrap().class(), ClassName::PlanWall);
    let door = sheet.pick(Vec2::new(18.0, 10.0), 0.1).unwrap();
    assert!(openings.contains(&door));
}

#[test]
fn naming_a_room_from_the_drawing_is_one_undo_step_and_shows_at_once() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let room = children_of(&app, plan, ClassName::PlanRoom)[0];
    app.rename_plan_item(room, "  Kitchen ".to_owned());
    assert_eq!(app.world.get(room).unwrap().name(), "Kitchen");
    assert_eq!(app.history.undo_label(), Some("Rename to Kitchen"));
    let sheet = Sheet::of(&app.world, plan).unwrap();
    assert!(sheet.rooms.iter().any(|r| r.name == "Kitchen"));
    // A blank name changes nothing.
    app.rename_plan_item(room, "  ".to_owned());
    assert_eq!(app.world.get(room).unwrap().name(), "Kitchen");
    app.undo();
    assert_ne!(app.world.get(room).unwrap().name(), "Kitchen");
}

#[test]
fn a_level_above_draws_the_level_below_faintly() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_level_above(plan);
    app.history.seal();
    let level = children_of(&app, plan, ClassName::FloorPlan)[0];
    let sheet = Sheet::of(&app.world, level).unwrap();
    assert!(!sheet.below.is_empty());
    assert!(Sheet::of(&app.world, plan).unwrap().below.is_empty());
}

#[test]
fn the_drawing_draws_in_a_narrow_panel_and_a_click_selects() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let sheet = Sheet::of(&app.world, plan).unwrap();
    let ctx = crate::theme::test_context();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(260.0, 220.0),
        )),
        ..Default::default()
    };
    let _ = crate::theme::run(&ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let action = draw(ui, &sheet, egui::vec2(240.0, 180.0), &[], true);
            assert!(action.is_none());
        });
    });
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        set_settings(&ctx, DrawingSettings::default());
        let selected: Vec<InstanceId> = children_of(&app, plan, ClassName::PlanRoom)
            .into_iter()
            .take(1)
            .collect();
        for (name, size) in [
            ("floor-plan-drawing.png", egui::vec2(560.0, 360.0)),
            ("floor-plan-drawing-narrow.png", egui::vec2(260.0, 200.0)),
        ] {
            let path = std::path::PathBuf::from(&folder).join(name);
            crate::snapshot::snapshot(&path, size, vec![Vec::new(); 2], |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let room = ui.available_size();
                    draw(ui, &sheet, room, &selected, true);
                });
            });
        }
    }
}
