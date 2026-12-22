//! The Body page's measurements and the kept height (`measures.rs`).

use super::intent::{Gesture, Intent};
use super::*;
use crate::character_studio::test_folder;

fn height(workspace: &CharacterWorkspace) -> f32 {
    workspace
        .measures()
        .expect("the human body is measured")
        .height
}

/// A typed height is reached to a millimetre in one undo step; with the
/// height kept, an edit that makes the legs longer is followed by a
/// shorter Height slider in the same step, and one undo takes back both.
#[test]
fn a_typed_height_is_reached_and_a_kept_height_holds_through_an_edit() {
    let folder = test_folder("workspace-measures");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    let start = height(&workspace);
    assert!(
        (1.6..1.95).contains(&start),
        "the default body is {start} m"
    );

    let wanted = start + 0.05;
    workspace.apply(Intent::SetHeight(wanted));
    assert!(
        (height(&workspace) - wanted).abs() < 0.001,
        "{} not {wanted}",
        height(&workspace)
    );
    workspace.undo();
    assert!((height(&workspace) - start).abs() < 1e-4, "one undo step");

    workspace.apply(Intent::KeepHeight(true));
    assert_eq!(workspace.kept_height(), Some(start));
    let base = workspace.base().unwrap();
    let legs = base.parameter("leg_length").unwrap().clone();
    let slider_before = workspace.parameter("height");
    let longest = legs.range[1].max(legs.range[0]);
    let lengthen = || Intent::SetParameter {
        id: legs.id.clone(),
        value: longest,
        gesture: Gesture::Commit,
    };
    workspace.apply(lengthen());
    assert!(
        (height(&workspace) - start).abs() < 0.001,
        "kept: {} not {start}",
        height(&workspace)
    );
    assert!(
        workspace.parameter("height") < slider_before,
        "the Height slider went down"
    );
    workspace.undo();
    assert_eq!(
        workspace.parameter("height"),
        slider_before,
        "one undo takes back both"
    );

    // Off, the same edit makes the body taller.
    workspace.apply(Intent::KeepHeight(false));
    workspace.apply(lengthen());
    assert!(height(&workspace) > start + 0.005);
    let _ = std::fs::remove_dir_all(&folder);
}
