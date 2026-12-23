//! Cut lines in Sculpt mode: Trim cuts the shaded side away as one undo
//! step (Ctrl the other side), Split makes two closed parts in two
//! regions, Hide Side hides without a step, and a line past the object says
//! so.

use axcenity_mesh_edit::check_manifold;
use eframe::egui;

use super::sculpt_tests::{front, remeshed_sphere};
use super::*;

fn mesh(studio: &ModelStudio) -> &axcenity_mesh_edit::EditMesh {
    studio.doc.as_ref().unwrap().mesh().unwrap()
}

fn heights(studio: &ModelStudio) -> (f32, f32) {
    mesh(studio)
        .positions()
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.y), hi.max(p.y))
        })
}

/// Right to left across the view a hundred points above its middle: the
/// shaded side (right of the way it's drawn) is the top.
fn across_the_top() -> (egui::Pos2, egui::Pos2) {
    (egui::pos2(800.0, 200.0), egui::pos2(0.0, 200.0))
}

#[test]
fn trim_cuts_the_shaded_side_away_as_one_undo_step() {
    let mut studio = remeshed_sphere();
    let screen = front();
    let (from, to) = across_the_top();
    let faces = mesh(&studio).face_count();
    studio.sculpt.cut.action = CutAction::Trim;
    assert!(studio.use_cut_line(&screen, from, to, false));
    let (low, high) = heights(&studio);
    assert!(high < 0.9 && low < -0.95, "{low} to {high}");
    check_manifold(mesh(&studio), true).expect("the cut is closed");
    assert_eq!(studio.doc.as_ref().unwrap().undo_label(), Some("Trim"));
    assert!(studio.undo());
    assert_eq!(mesh(&studio).face_count(), faces);

    // Ctrl: the other side goes.
    assert!(studio.use_cut_line(&screen, from, to, true));
    let (low, high) = heights(&studio);
    assert!(low > 0.3 && high > 0.95, "{low} to {high}");
}

#[test]
fn split_makes_two_closed_parts_and_hide_side_only_hides() {
    let mut studio = remeshed_sphere();
    let screen = front();
    let (from, to) = across_the_top();
    studio.sculpt.cut.action = CutAction::Split;
    assert!(studio.use_cut_line(&screen, from, to, false));
    check_manifold(mesh(&studio), true).expect("both parts closed");
    let doc = studio.doc.as_ref().unwrap();
    let regions = doc.model.objects[doc.active]
        .regions()
        .expect("two regions");
    assert!(regions.contains(&0) && regions.contains(&1));
    let (low, high) = heights(&studio);
    assert!(low < -0.95 && high > 0.95, "nothing went: {low} to {high}");

    let mut studio = remeshed_sphere();
    studio.sculpt.cut.action = CutAction::Hide;
    let steps = studio.doc.as_ref().unwrap().undo_label().map(str::to_owned);
    assert!(studio.use_cut_line(&screen, from, to, false));
    assert!(studio.sculpt_of().unwrap().hidden_count() > 0);
    assert_eq!(
        studio.doc.as_ref().unwrap().undo_label().map(str::to_owned),
        steps
    );
}

#[test]
fn a_line_past_the_object_says_so() {
    let mut studio = remeshed_sphere();
    let screen = front();
    let faces = mesh(&studio).face_count();
    // Across the very top of the view, with the side above it shaded.
    assert!(studio.use_cut_line(&screen, egui::pos2(800.0, 5.0), egui::pos2(0.0, 5.0), false));
    assert_eq!(mesh(&studio).face_count(), faces);
    assert!(
        studio
            .sculpt
            .status
            .as_deref()
            .unwrap()
            .contains("doesn't cross")
    );
}
