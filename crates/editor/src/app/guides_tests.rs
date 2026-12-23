//! Guides in the app: each is one undo step in the Workspace's Guides
//! folder, Delete All Guides takes them (and the folder) in one, and a
//! sketch shape drawn near a guide snaps to it.

use axcenity_core::guides::{GuideShape, guides};
use axcenity_core::{ClassName, Vector3};
use axcenity_render::glam::Vec3;

use super::*;
use crate::viewport::guide_tool::{GuideAction, GuideToolKind};

#[test]
fn guides_go_in_their_folder_one_step_each_and_go_all_at_once() {
    let mut app = EditorApp::new(None);
    app.history.seal();
    app.toggle_guide_tool(GuideToolKind::Line);
    assert_eq!(app.guide_tool, Some(GuideToolKind::Line));
    let steps = app.history.step_numbers().0.len();
    app.guide_action(GuideAction::Add {
        point: Vec3::new(0.0, 1.0, 2.5),
        direction: Vec3::new(3.0, 0.0, 0.0),
    });
    app.guide_action(GuideAction::Add {
        point: Vec3::new(1.0, 1.0, 1.0),
        direction: Vec3::ZERO,
    });
    assert_eq!(app.history.step_numbers().0.len(), steps + 2);
    let found = guides(&app.world);
    assert_eq!(found.len(), 2);
    assert!(found.iter().any(|(_, g)| *g
        == GuideShape::Line {
            point: Vector3::new(0.0, 1.0, 2.5),
            direction: Vector3::new(1.0, 0.0, 0.0),
        }));
    let folder = app.world.get(found[0].0).unwrap().parent().unwrap();
    assert_eq!(app.world.get(folder).unwrap().name(), "Guides");
    assert_eq!(app.world.get(folder).unwrap().class(), ClassName::Folder);
    app.delete_all_guides();
    assert!(guides(&app.world).is_empty());
    assert!(app.world.get(folder).is_none(), "the empty folder goes too");
    assert_eq!(app.history.step_numbers().0.len(), steps + 3);
    app.undo();
    assert_eq!(guides(&app.world).len(), 2);
    // Escape with nothing going puts the tool away.
    app.guide_action(GuideAction::Stop);
    assert_eq!(app.guide_tool, None);
}

#[test]
fn another_left_button_tool_puts_the_guide_tool_away() {
    let mut app = EditorApp::new(None);
    app.toggle_guide_tool(GuideToolKind::Angle);
    app.toggle_offset_tool();
    assert_eq!(app.guide_tool, None);
    app.toggle_guide_tool(GuideToolKind::Line);
    assert!(app.face_tool.is_none());
    // Picked again, it goes off.
    app.toggle_guide_tool(GuideToolKind::Line);
    assert_eq!(app.guide_tool, None);
}
