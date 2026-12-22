//! Teleport bookmarks (`app/bookmarks.rs`): saving the Scene view's place,
//! jumping back with a click or Ctrl+1 to 9, kept in the project folder.

use axcenity_core::Vector3;
use eframe::egui::{Key, Modifiers};

use super::EditorApp;
use super::tests::{copy_of_example, press};
use crate::bookmarks::{self, Bookmarks, MenuAction};

#[test]
fn bookmarks_save_the_view_and_jump_back_to_it_with_ctrl_and_a_number() {
    let folder = copy_of_example("touched", "bookmarks-jump");
    let mut app = EditorApp::new(Some(&folder));
    let pier = (
        Vector3::new(120.0, 8.0, -40.0),
        Vector3::new(-15.0, 30.0, 0.0),
    );
    let hill = (
        Vector3::new(-300.0, 60.0, 500.0),
        Vector3::new(-40.0, 200.0, 0.0),
    );
    let undo_steps = app.history.undo_labels().len();

    // The menu's Add bookmark here saves where the view is.
    app.viewport.set_camera_view(pier.0, pier.1);
    app.bookmark_menu_action(MenuAction::Add);
    // Ctrl+Shift+2 saves the second.
    app.viewport.set_camera_view(hill.0, hill.1);
    press(&mut app, Modifiers::COMMAND | Modifiers::SHIFT, Key::Num2);
    app.bookmark_menu_action(MenuAction::Rename(0, "Pier".to_owned()));

    let kept = Bookmarks::load(&folder);
    let level = kept.levels.keys().next().cloned().unwrap();
    let names: Vec<&str> = kept.of(&level).iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["Pier", "Bookmark 2"]);

    // Ctrl+1 jumps there at once, and Ctrl+2 to the other.
    app.viewport
        .set_camera_view(Vector3::new(0.0, 5.0, 0.0), Vector3::new(0.0, 0.0, 0.0));
    press(&mut app, Modifiers::COMMAND, Key::Num1);
    assert_eq!(app.viewport.camera_view().0, pier.0);
    press(&mut app, Modifiers::COMMAND, Key::Num2);
    assert_eq!(app.viewport.camera_view().0, hill.0);
    // A number with no bookmark leaves the view alone; Ctrl+3 isn't a tool.
    press(&mut app, Modifiers::COMMAND, Key::Num3);
    assert_eq!(app.viewport.camera_view().0, hill.0);
    assert_eq!(app.tool, crate::gizmo::Tool::Select);
    // A click in the menu jumps too.
    app.bookmark_menu_action(MenuAction::Jump(0));
    assert_eq!(app.viewport.camera_view().0, pier.0);
    // None of it is an undo step or a change to the place.
    assert_eq!(app.history.undo_labels().len(), undo_steps);

    // Reopened, the project has them still.
    let mut again = EditorApp::new(Some(&folder));
    again.jump_to_bookmark(1);
    assert_eq!(again.viewport.camera_view().0, hill.0);
    // Updating moves one to the view; deleting the last removes the file.
    again
        .viewport
        .set_camera_view(Vector3::new(1.0, 2.0, 3.0), Vector3::new(0.0, 0.0, 0.0));
    again.bookmark_menu_action(MenuAction::Update(0));
    again.jump_to_bookmark(1);
    again.jump_to_bookmark(0);
    assert_eq!(again.viewport.camera_view().0, Vector3::new(1.0, 2.0, 3.0));
    again.bookmark_menu_action(MenuAction::Remove(1));
    again.bookmark_menu_action(MenuAction::Remove(0));
    assert!(!folder.join(bookmarks::FILE).exists());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn jumping_while_looking_through_a_camera_keeps_the_camera_where_it_was() {
    let folder = copy_of_example("camera", "bookmarks-camera");
    let mut app = EditorApp::new(Some(&folder));
    let camera = super::tests::inserted(&mut app, crate::tree::Insertable::Camera, None);
    let camera_at = match super::tests::property(&app, camera, "Position") {
        axcenity_core::Value::Vector3(v) => v,
        other => panic!("{other:?}"),
    };
    app.viewport
        .set_camera_view(Vector3::new(50.0, 9.0, 50.0), Vector3::new(0.0, 0.0, 0.0));
    app.save_bookmark(None);
    app.look_through(camera);
    app.look_through_before_drawing();
    app.jump_to_bookmark(0);
    assert_eq!(app.looking_through(), None);
    app.look_through_before_drawing();
    app.look_through_after_drawing();
    assert_eq!(app.viewport.camera_view().0, Vector3::new(50.0, 9.0, 50.0));
    assert_eq!(
        super::tests::property(&app, camera, "Position"),
        axcenity_core::Value::Vector3(camera_at)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_bookmarks_menu_and_the_camera_bars_draw() {
    use eframe::egui;

    let folder = copy_of_example("camera", "bookmarks-draw");
    let mut app = EditorApp::new(Some(&folder));
    app.viewport
        .set_camera_view(Vector3::new(10.0, 4.0, 0.0), Vector3::new(0.0, 0.0, 0.0));
    app.save_bookmark(None);
    app.bookmark_menu_action(MenuAction::Rename(0, "Pier end".to_owned()));
    app.save_bookmark(None);
    let list = Bookmarks::load(&folder);
    let level = list.levels.keys().next().cloned().unwrap();
    let list = list.of(&level).to_vec();
    let camera = super::tests::inserted(&mut app, crate::tree::Insertable::Camera, None);
    app.selected = Some(camera);
    app.selection = vec![camera];

    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 360.0));
    let draw = |ui: &mut egui::Ui, app: &mut EditorApp| {
        let mut state = bookmarks::MenuState::default();
        egui::Area::new(egui::Id::new("menu"))
            .fixed_pos(egui::pos2(20.0, 120.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    assert_eq!(bookmarks::menu(ui, &list, &mut state), None);
                });
            });
        app.look_through_banner(ui.ctx(), rect);
    };
    // A selected Camera's small bar, then the bar while looking through it.
    let ctx = crate::theme::test_context();
    let _ = crate::theme::run(&ctx, egui::RawInput::default(), |ui| draw(ui, &mut app));
    app.look_through(camera);
    let _ = crate::theme::run(&ctx, egui::RawInput::default(), |ui| draw(ui, &mut app));
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(folder).join("bookmarks-and-look-through.png");
        crate::snapshot::snapshot(&path, rect.size(), vec![Vec::new(); 2], |ui| {
            draw(ui, &mut app)
        });
        app.stop_looking_through();
        let path = std::path::PathBuf::from(std::env::var_os("AXCENITY_SNAPSHOTS").unwrap())
            .join("camera-selected-bar.png");
        crate::snapshot::snapshot(&path, rect.size(), vec![Vec::new(); 2], |ui| {
            draw(ui, &mut app)
        });
    }
    let _ = std::fs::remove_dir_all(&folder);
}
