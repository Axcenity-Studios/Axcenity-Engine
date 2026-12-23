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

#[test]
fn the_modeling_tools_sample_opens_with_its_guides_frames_and_row_of_posts() {
    let folder = super::tests::copy_of_example("modeling-tools", "modeling tools sample");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let found = guides(&app.world);
    let lines = found
        .iter()
        .filter(|(_, g)| matches!(g, GuideShape::Line { .. }))
        .count();
    assert_eq!((found.len(), lines), (4, 3));
    // Every Extrude makes its solid, standing out of the shed's front wall
    // (Z = -4) rather than into it.
    let extrudes: Vec<_> = app.world.all_of(ClassName::Extrude).collect();
    assert_eq!(extrudes.len(), 4);
    for id in extrudes {
        let extrude = app.world.get(id).unwrap();
        let name = extrude.name().to_owned();
        assert_eq!(extrude.children().len(), 1, "{name} makes its solid");
        let body = app.world.get(extrude.children()[0]).unwrap();
        let at = body
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        assert!(at.z < -4.0 && at.z > -4.3, "{name} at {at:?}");
    }
    // The window frame is a ring: its solid is the outside's size, and the
    // pane fits its opening.
    let body_size = |name: &str| {
        let extrude = app
            .world
            .all_of(ClassName::Extrude)
            .find(|&id| app.world.get(id).unwrap().name() == name)
            .unwrap();
        let body = app.world.get(extrude).unwrap().children()[0];
        app.world
            .get(body)
            .unwrap()
            .property("Size")
            .and_then(Value::as_vector3)
            .unwrap()
    };
    let frame = body_size("Frame");
    // (A body's size is in its sketch's terms: across, out, up.)
    assert!(
        (frame.x - 2.6).abs() < 1e-3 && (frame.z - 2.6).abs() < 1e-3,
        "{frame:?}"
    );
    let pane = body_size("Pane");
    assert!((pane.x - 2.0).abs() < 1e-3, "{pane:?}");
    // Nine posts, 2 apart along the Fence Line guide.
    let mut posts: Vec<f32> = app
        .world
        .get(app.world.workspace())
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| app.world.get(id).unwrap().name() == "Post")
        .map(|&id| {
            let at = app.world.get(id).unwrap().property("Position");
            at.and_then(Value::as_vector3).unwrap().x
        })
        .collect();
    posts.sort_by(f32::total_cmp);
    assert_eq!(posts.len(), 9);
    assert!(posts.windows(2).all(|w| (w[1] - w[0] - 2.0).abs() < 1e-4));
    let problems: Vec<String> = app
        .output
        .lines()
        .iter()
        .filter(|line| {
            matches!(
                line.kind,
                crate::output::OutputKind::Warning | crate::output::OutputKind::Error
            )
        })
        .map(|line| line.text.clone())
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
}
