//! The preview's life (`life.rs`): alive once the studio wakes it, the
//! face and body moving by themselves, the eyes on the pointer or the
//! camera, small reactions to changes, Hold still holding everything, and
//! none of it in the saved character.

use axcenity_core::{ClassName, Value};

use super::intent::Intent;
use super::life::{Life, React};
use super::motion::Motion;
use super::*;
use crate::character_studio::test_folder;

const FRAME: f64 = 1.0 / 30.0;

fn run_for(workspace: &mut CharacterWorkspace, seconds: f64) {
    for _ in 0..(seconds / FRAME).round() as usize {
        workspace.advance(FRAME);
    }
}

fn body(workspace: &CharacterWorkspace) -> InstanceId {
    applier::body_of(&workspace.world, workspace.character.unwrap()).unwrap()
}

fn weights(workspace: &CharacterWorkspace) -> Vec<f32> {
    workspace.poses()[&body(workspace)].morph_weights().to_vec()
}

fn joints(workspace: &CharacterWorkspace) -> Vec<f32> {
    workspace.poses()[&body(workspace)]
        .joints()
        .iter()
        .flat_map(|joint| joint.to_cols_array())
        .collect()
}

fn largest_difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

fn property(workspace: &CharacterWorkspace, name: &str) -> Value {
    let face = workspace.preview_face().expect("the preview's face");
    workspace
        .world
        .get(face)
        .unwrap()
        .property(name)
        .cloned()
        .unwrap()
}

/// Woken, the preview is Natural: its face is on and alive, and over ten
/// seconds held on the rest pose (nothing played on the body) the face
/// blinks and moves and the chest and head move by themselves. Hold still
/// stops all of it; nothing is saved, undone or dirtied.
#[test]
fn the_woken_preview_lives_and_hold_still_holds_it() {
    let folder = test_folder("life-natural");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    let path = workspace.save().unwrap();
    let before = std::fs::read(&path).unwrap();
    assert_eq!(workspace.life(), Life::Still, "a workspace starts still");
    assert!(workspace.preview_face().is_none());

    workspace.wake_for_test();
    assert_eq!(
        workspace.life(),
        Life::Natural,
        "the studio wakes it Natural"
    );
    workspace.apply(Intent::PreviewMotion(Motion::Still));
    run_for(&mut workspace, 0.5);
    assert!(workspace.preview_face().is_some(), "alive, it has its face");
    assert_eq!(property(&workspace, "Liveliness"), Value::Number(0.7));
    assert_eq!(property(&workspace, "BlinkEnabled"), Value::Bool(true));
    assert_eq!(
        property(&workspace, "GazeMode"),
        Value::String("Position".into())
    );

    let (face, bones) = (weights(&workspace), joints(&workspace));
    let (mut face_moved, mut body_moved) = (0.0f32, 0.0f32);
    for _ in 0..(10.0 / FRAME) as usize {
        workspace.advance(FRAME);
        face_moved = face_moved.max(largest_difference(&face, &weights(&workspace)));
        body_moved = body_moved.max(largest_difference(&bones, &joints(&workspace)));
    }
    assert!(face_moved > 0.3, "it blinks: {face_moved}");
    assert!(
        body_moved > 1e-3,
        "it breathes and its head moves: {body_moved}"
    );

    workspace.apply(Intent::SetLife(Life::Still));
    assert!(
        workspace.preview_face().is_none(),
        "held still with nothing shown, the face is the plain character's"
    );
    run_for(&mut workspace, 1.0);
    let (face, bones) = (weights(&workspace), joints(&workspace));
    for _ in 0..(5.0 / FRAME) as usize {
        workspace.advance(FRAME);
    }
    assert!(largest_difference(&face, &weights(&workspace)) < 1e-5);
    assert!(largest_difference(&bones, &joints(&workspace)) < 1e-5);

    assert!(!workspace.dirty() && !workspace.can_undo());
    assert_eq!(std::fs::read(workspace.save().unwrap()).unwrap(), before);
    // The choice is kept with the favourites: a new workspace wakes still.
    let mut again = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    again.wake_for_test();
    assert_eq!(again.life(), Life::Still);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The eyes look where the studio says: at the camera, at the pointer
/// while it moves over the viewport (for two seconds after), and at what
/// changed during a reaction, which shows a faint expression under the
/// page's and is let go after it.
#[test]
fn the_eyes_find_the_pointer_and_the_camera_and_a_change_gets_a_reaction() {
    use axcenity_render::glam::Vec3;
    use eframe::egui::{Rect, pos2};
    let folder = test_folder("life-looks");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    workspace.wake_for_test();
    run_for(&mut workspace, 0.2);
    let gaze = |workspace: &CharacterWorkspace| match property(workspace, "GazePosition") {
        Value::Vector3(at) => Vec3::new(at.x, at.y, at.z),
        other => panic!("{other:?}"),
    };
    let camera = workspace.orbit.camera().position;
    assert!(gaze(&workspace).distance(camera) < 1e-3, "at the camera");

    // The pointer at the viewport's top left.
    let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0));
    workspace.point_at(Some(pos2(40.0, 40.0)), rect);
    run_for(&mut workspace, 0.1);
    let pointed = gaze(&workspace);
    assert!(pointed.distance(camera) > 0.5, "at the pointer: {pointed}");
    assert!(
        pointed.y > workspace.head().unwrap().y,
        "up where it points"
    );
    run_for(&mut workspace, 2.5);
    assert!(
        gaze(&workspace).distance(camera) < 1e-3,
        "back to the camera once the pointer rests"
    );

    // Wearing something: a glance down at it and a faint pleased look.
    let reactions = |workspace: &CharacterWorkspace| {
        let face = workspace.preview_face().unwrap();
        workspace
            .world
            .face(face)
            .map(|state| {
                state
                    .expressions
                    .iter()
                    .filter(|play| play.priority < 0)
                    .map(|play| (play.name.clone(), play.target_presence))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    workspace.react(React::Clothes);
    run_for(&mut workspace, 0.1);
    assert!(
        gaze(&workspace).y < workspace.head().unwrap().y - 0.3,
        "down at it"
    );
    assert_eq!(reactions(&workspace), [("Proud".to_owned(), 1.0)]);
    // A second change straight after gets none.
    workspace.react(React::Hair);
    assert_eq!(reactions(&workspace).len(), 1);
    run_for(&mut workspace, 1.3);
    assert!(
        reactions(&workspace).iter().all(|(_, to)| *to == 0.0),
        "let go"
    );
    assert!(gaze(&workspace).distance(workspace.orbit.camera().position) < 1e-3);

    // Under an expression the page shows, a reaction only glances.
    workspace.apply(Intent::PickCategory(Category::Expressions));
    workspace.apply(Intent::PreviewExpression(Some("Sad".into())));
    run_for(&mut workspace, 3.5);
    workspace.react(React::Hair);
    assert!(reactions(&workspace).iter().all(|(_, to)| *to == 0.0));
    let face = workspace.preview_face().unwrap();
    let shown: Vec<String> = workspace
        .world
        .face(face)
        .unwrap()
        .expressions
        .iter()
        .filter(|play| play.priority >= 0)
        .map(|play| play.name.clone())
        .collect();
    assert_eq!(shown, ["Sad"]);
    assert!(
        workspace
            .world
            .get(face)
            .is_some_and(|face| face.class() == ClassName::FaceControls)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Hold still pauses the body's Idle where it is, not only the face
/// (Paul's PC, 2026-12-24: the Idle's head sway went on), while the face
/// still eases into an expression; picking a motion lets go of the hold.
#[test]
fn hold_still_pauses_the_idle_where_it_is_and_a_picked_motion_lets_go() {
    let folder = test_folder("life-hold");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    workspace.wake_for_test();
    assert_eq!(workspace.motion, Motion::Idle);
    run_for(&mut workspace, 1.0);
    workspace.apply(Intent::SetLife(Life::Still));
    assert!(workspace.held());
    run_for(&mut workspace, 0.2);
    let bones = joints(&workspace);
    run_for(&mut workspace, 3.0);
    assert!(
        largest_difference(&bones, &joints(&workspace)) < 1e-5,
        "the Idle is paused"
    );

    // An expression still comes in on the held face.
    workspace.apply(Intent::PickCategory(Category::Expressions));
    workspace.apply(Intent::PreviewExpression(Some("Happy".into())));
    let face = weights(&workspace);
    run_for(&mut workspace, 1.0);
    assert!(largest_difference(&face, &weights(&workspace)) > 0.1);
    workspace.apply(Intent::PreviewExpression(None));
    workspace.apply(Intent::PickCategory(Category::Body));

    // Picking Walk is asking to see it move: back to Natural, walking.
    workspace.apply(Intent::PreviewMotion(Motion::Walk));
    assert_eq!(workspace.life(), Life::Natural);
    assert!(!workspace.held());
    let bones = joints(&workspace);
    run_for(&mut workspace, 0.5);
    assert!(largest_difference(&bones, &joints(&workspace)) > 1e-3);
    let _ = std::fs::remove_dir_all(&folder);
}
