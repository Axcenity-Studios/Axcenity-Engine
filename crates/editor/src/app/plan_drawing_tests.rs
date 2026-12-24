//! The Floor Plan panel's drawing (`plan_sheet.rs`, `plan_drawing.rs`):
//! what it shows of a plan, picking from it, and naming a room.

use axcenity_core::{ClassName, InstanceId};
use axcenity_render::glam::Vec2;

use super::plan_drawing::{DrawingAction, DrawingSettings, draw, set_settings};
use super::plan_sheet::Sheet;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::OpeningKind;

pub(super) fn children_of(app: &EditorApp, plan: InstanceId, class: ClassName) -> Vec<InstanceId> {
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

#[test]
fn moving_a_room_label_is_saved_with_the_room_and_undoes_in_one_step() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let room = children_of(&app, plan, ClassName::PlanRoom)[0];
    let before = Sheet::of(&app.world, plan).unwrap();
    let label = before.rooms.iter().find(|r| r.id == room).unwrap();
    assert_eq!(
        label.at, label.middle,
        "a new room's label is in its middle"
    );
    app.move_room_label(room, Vec2::new(2.0, -3.0));
    assert_eq!(app.history.undo_label(), Some("Move Label"));
    let after = Sheet::of(&app.world, plan).unwrap();
    let moved = after.rooms.iter().find(|r| r.id == room).unwrap();
    assert_eq!(moved.at, label.middle + Vec2::new(2.0, -3.0));
    assert_eq!(moved.middle, label.middle);
    // Back in the middle, then undo twice to where it started.
    app.move_room_label(room, Vec2::ZERO);
    assert_eq!(app.history.undo_label(), Some("Put Label in the Middle"));
    app.undo();
    let undone = Sheet::of(&app.world, plan).unwrap();
    assert_eq!(
        undone.rooms.iter().find(|r| r.id == room).unwrap().at,
        moved.at
    );
    app.undo();
    let undone = Sheet::of(&app.world, plan).unwrap();
    assert_eq!(
        undone.rooms.iter().find(|r| r.id == room).unwrap().at,
        label.middle
    );
}

#[test]
fn dragging_a_room_label_in_the_drawing_moves_it_and_near_the_middle_snaps_back() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let sheet = Sheet::of(&app.world, plan).unwrap();
    let ctx = crate::theme::test_context();
    let size = egui::vec2(560.0, 360.0);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let run = |events: Vec<egui::Event>| {
        let mut action = None;
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    action = draw(ui, &sheet, size, &[], false);
                });
        });
        (action, output)
    };
    // Find the first room's name among the texts drawn.
    let (_, output) = run(Vec::new());
    let room = &sheet.rooms[0];
    let mut grab = None;
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape
            && text.galley.text() == room.name
        {
            grab = Some(text.pos + text.galley.size() / 2.0);
        }
    }
    let grab = grab.expect("the room's name is drawn");
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let drag = |to: egui::Pos2| {
        run(vec![egui::Event::PointerMoved(grab), button(grab, true)]);
        let mut pos = grab;
        for _ in 0..6 {
            pos += (to - grab) / 6.0;
            run(vec![egui::Event::PointerMoved(pos)]);
        }
        run(vec![button(to, false)]).0
    };
    let to = grab + egui::vec2(40.0, 30.0);
    match drag(to) {
        Some(DrawingAction::MoveLabel(id, offset)) => {
            assert_eq!(id, room.id);
            assert!(
                offset.x > 0.5 && offset.y > 0.5,
                "moved right and down: {offset}"
            );
        }
        other => panic!("a drag moves the label: {other:?}"),
    }
    // Dropped a few points from the middle, it goes back to the middle.
    match drag(grab + egui::vec2(8.0, -5.0)) {
        Some(DrawingAction::MoveLabel(_, offset)) => assert_eq!(offset, Vec2::ZERO),
        other => panic!("{other:?}"),
    }
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        app.move_room_label(room.id, Vec2::new(4.0, 6.0));
        let moved = Sheet::of(&app.world, plan).unwrap();
        let path = std::path::PathBuf::from(folder).join("floor-plan-moved-label.png");
        crate::snapshot::snapshot(&path, egui::vec2(560.0, 360.0), vec![Vec::new(); 2], |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let room = ui.available_size();
                draw(ui, &moved, room, &[], true);
            });
        });
    }
}

#[test]
fn a_room_label_sits_in_the_middle_unless_a_door_swings_through_it() {
    use super::plan_sheet::{Swing, label_middle};
    use axcenity_render::glam::Vec2;
    let square = [
        Vec2::new(0.0, 0.0),
        Vec2::new(20.0, 0.0),
        Vec2::new(20.0, 20.0),
        Vec2::new(0.0, 20.0),
    ];
    let plain = label_middle(&square, &[], &[]);
    assert!(plain.distance(Vec2::new(10.0, 10.0)) < 0.01, "{plain}");
    // A door hung near the middle, swinging over it.
    let swing = Swing {
        id: axcenity_core::World::new().root(),
        centre: Vec2::new(8.0, 8.0),
        radius: 6.0,
        from: Vec2::X,
        to: Vec2::Y,
    };
    let moved = label_middle(&square, std::slice::from_ref(&swing), &[]);
    let off = moved - swing.centre;
    let in_arc = off.length() < swing.radius && off.x >= 0.0 && off.y >= 0.0;
    assert!(!in_arc, "the label moved off the swing: {moved}");
    assert!(super::plan_sheet::inside(&square, moved));
}
