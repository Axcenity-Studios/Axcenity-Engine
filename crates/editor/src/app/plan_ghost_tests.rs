//! A Floor Plan tool's ghost: what it shows, red reasons, and that a red
//! one isn't added.

use axcenity_core::{ClassName, InstanceId};
use axcenity_render::glam::Vec2;

use super::super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;

fn square(app: &mut EditorApp) -> (InstanceId, Vec<InstanceId>) {
    let plan = inserted(app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 0.0),
            Vec2::new(20.0, 20.0),
            Vec2::new(0.0, 20.0),
        ],
        closed: true,
    });
    app.history.seal();
    let walls = app.world.get(plan).unwrap().children().iter().copied();
    let walls = walls
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::PlanWall)
        .collect();
    (plan, walls)
}

fn ghost_of(app: &EditorApp, action: &PlanAction) -> Ghost {
    let (plan, pieces) = app.new_plan_pieces(action).expect("it adds something");
    let camera = app.viewport.render_camera();
    let folder = app.project.as_ref().map(|project| project.folder.as_path());
    plan_ghost(&app.world, &app.assets, camera, plan, &pieces, folder)
        .expect("a ghost")
        .0
}

/// A first window's ghost, curtains and all, finds its materials: the
/// curtain cloth is written into the project before it's drawn (the
/// beginner house walk, 2026-12-31: "Could not load the material
/// `…Curtain cloth.material.json`" in the Console).
#[test]
fn a_first_windows_ghost_draws_without_a_missing_material() {
    use axcenity_procedural::floor_plan::CURTAIN_CLOTH;
    let folder = super::super::tests::copy_of_example("part", "window-ghost-cloth");
    let mut app = EditorApp::new(Some(&folder));
    let (plan, walls) = square(&mut app);
    app.generate_frame();
    let _ = app.assets.take_errors();
    assert!(!folder.join(CURTAIN_CLOTH).exists());
    let window = PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Window,
        offset: 10.0,
    };
    let ghost = ghost_of(&app, &window);
    assert!(ghost.verdict.fits(), "{:?}", ghost.verdict);
    assert!(folder.join(CURTAIN_CLOTH).exists(), "written for the ghost");
    let errors = app.assets.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_door_ghost_shows_the_door_its_wall_with_the_hole_and_its_swing_and_adds_nothing() {
    let mut app = EditorApp::new(None);
    let (plan, walls) = square(&mut app);
    let children = app.world.get(plan).unwrap().children().len();
    let door = PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    };
    let ghost = ghost_of(&app, &door);
    assert!(ghost.verdict.fits(), "{:?}", ghost.verdict);
    assert!(!ghost.pieces.is_empty(), "the door's frame and leaf");
    assert!(!ghost.around.is_empty(), "its wall, with the hole cut");
    assert_eq!(ghost.hides, vec![walls[0]], "over the real wall");
    assert!(!ghost.lines.is_empty(), "its swing");
    let (_, size) = ghost.label.as_ref().expect("its size");
    assert!(size.contains('×'), "{size}");
    assert_eq!(app.world.get(plan).unwrap().children().len(), children);
}

#[test]
fn a_door_over_another_is_red_and_its_click_adds_nothing() {
    let mut app = EditorApp::new(None);
    let (plan, walls) = square(&mut app);
    let door = PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    };
    app.plan_action(door.clone());
    app.history.seal();
    let doors = |app: &EditorApp| {
        app.world
            .get(plan)
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().class() == ClassName::PlanOpening)
            .count()
    };
    assert_eq!(doors(&app), 1);
    let again = PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 11.0,
    };
    let ghost = ghost_of(&app, &again);
    assert_eq!(ghost.verdict, Verdict::Blocked("Overlaps Door".to_owned()));
    app.plan_action(again);
    assert_eq!(doors(&app), 1, "a red ghost isn't placed");
    // Clear of it, it fits.
    let clear = PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Window,
        offset: 16.0,
    };
    assert!(ghost_of(&app, &clear).verdict.fits());
}

#[test]
fn stairs_through_a_wall_and_a_wall_on_a_wall_are_red() {
    let mut app = EditorApp::new(None);
    let (plan, _) = square(&mut app);
    let through = PlanAction::AddStair {
        plan,
        start: Vec2::new(10.0, 12.0),
        end: Vec2::new(10.0, 28.0),
    };
    let ghost = ghost_of(&app, &through);
    assert!(
        ghost
            .verdict
            .reason()
            .is_some_and(|r| r.starts_with("Crosses Wall")),
        "{:?}",
        ghost.verdict
    );
    let inside = PlanAction::AddStair {
        plan,
        start: Vec2::new(10.0, 4.0),
        end: Vec2::new(10.0, 16.0),
    };
    let ghost = ghost_of(&app, &inside);
    assert!(ghost.verdict.fits(), "{:?}", ghost.verdict);
    assert!(!ghost.pieces.is_empty(), "its steps");
    assert!(
        ghost
            .label
            .as_ref()
            .is_some_and(|(_, text)| text.contains("steps"))
    );
    let doubled = PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(5.0, 0.0), Vec2::new(15.0, 0.0)],
        closed: false,
    };
    assert!(
        ghost_of(&app, &doubled)
            .verdict
            .reason()
            .is_some_and(|r| r.starts_with("On top of Wall"))
    );
}

#[test]
fn the_tool_in_use_shows_its_ghost_and_clears_it_with_nothing_to_add() {
    let mut app = EditorApp::new(None);
    let (_, _) = square(&mut app);
    app.update_plan_ghost();
    assert!(
        app.viewport.ghost.ghost().is_none(),
        "nothing under the mouse"
    );
    assert!(!app.viewport.plan.ghost_blocked);
}

// Stair handles and railings at creation: the Stairs tool's ghost counts
// what the click then builds.

#[test]
fn the_stairs_ghost_counts_its_steps_and_treads_and_warns_in_red_when_too_steep() {
    let mut app = EditorApp::new(None);
    let (plan, _) = square(&mut app);
    let long = PlanAction::AddStair {
        plan,
        start: Vec2::new(4.0, 2.0),
        end: Vec2::new(4.0, 18.0),
    };
    let ghost = ghost_of(&app, &long);
    assert!(ghost.verdict.fits(), "{:?}", ghost.verdict);
    let (_, text) = ghost.label.as_ref().expect("its steps");
    assert!(text.contains(" steps · treads "), "{text}");
    // As many steps as the stairs the click makes.
    app.plan_action(long);
    app.history.seal();
    let built = Plan::of(&app.world, plan).unwrap();
    let risers = built.stairs[0].flight.risers;
    assert!(text.contains(&format!("· {risers} steps ·")), "{text}");
    // Up to the floor above in 4 units: treads far under 10 in.
    let short = PlanAction::AddStair {
        plan,
        start: Vec2::new(10.0, 2.0),
        end: Vec2::new(10.0, 6.0),
    };
    let ghost = ghost_of(&app, &short);
    let reason = ghost.warning.expect("too steep");
    assert!(reason.starts_with("Too steep: treads "), "{reason}");
    // Flagged, not refused: the Code Checks list it too.
    assert!(ghost.verdict.fits(), "{:?}", ghost.verdict);
}

/// Pictures of the Stairs tool's ghost labels, fitting and too steep,
/// saved when `AXCENITY_SNAPSHOTS` names a folder.
#[test]
fn pictures_of_the_stairs_ghost_labels() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    let mut app = EditorApp::new(None);
    let (plan, _) = square(&mut app);
    let size = eframe::egui::vec2(700.0, 420.0);
    let screen = crate::screen::Screen::new(
        axcenity_render::Camera {
            position: axcenity_render::glam::Vec3::new(26.0, 22.0, -8.0),
            look_at: axcenity_render::glam::Vec3::new(8.0, 3.0, 10.0),
            fov_y_degrees: 50.0,
        },
        eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, size),
    );
    for (name, end) in [("stairs-ghost", 18.0), ("stairs-ghost-too-steep", 7.0)] {
        let (start, end) = (Vec2::new(4.0, 2.0), Vec2::new(4.0, end));
        let ghost = ghost_of(&app, &PlanAction::AddStair { plan, start, end });
        let read = Plan::of(&app.world, plan).unwrap();
        let path = folder.join(format!("{name}.png"));
        crate::snapshot::snapshot(&path, size, vec![Vec::new(); 2], |ui| {
            let painter = ui.painter();
            painter.rect_filled(
                ui.max_rect(),
                0.0,
                eframe::egui::Color32::from_rgb(38, 42, 48),
            );
            let stroke = eframe::egui::Stroke::new(2.0, eframe::egui::Color32::from_gray(150));
            for wall in &read.walls {
                let at = |p| read.to_world(p, 0.0);
                if let Some(line) = screen.line(at(wall.start), at(wall.end)) {
                    painter.line_segment(line, stroke);
                }
            }
            let color = ghost.verdict.color();
            if let Some(line) = screen.line(read.to_world(start, 0.05), read.to_world(end, 0.05)) {
                painter.line_segment(line, eframe::egui::Stroke::new(2.5, color));
            }
            ghost.paint(painter, &screen, None);
        });
    }
}
