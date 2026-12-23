//! Sculpt layers in Sculpt mode: strokes go into the picked layer, its
//! amount dials them (a drag is one undo step), a hidden layer won't take
//! strokes, the Restore brush pulls back, and Voxel Remesh merges the
//! layers with a note that says so.

use axcenity_mesh_edit::sculpt::SculptTool;
use axcenity_render::glam::Vec3;

use super::sculpt_tests::{front, remeshed_sphere, stroke};
use super::*;

fn positions(studio: &ModelStudio) -> Vec<Vec3> {
    studio
        .doc
        .as_ref()
        .unwrap()
        .mesh()
        .unwrap()
        .positions()
        .to_vec()
}

/// How far the mesh is from `from`, all vertices together.
fn off(studio: &ModelStudio, from: &[Vec3]) -> f32 {
    positions(studio)
        .iter()
        .zip(from)
        .map(|(a, b)| a.distance(*b))
        .sum()
}

fn draw(studio: &mut ModelStudio) -> bool {
    let screen = front();
    let points = stroke(&screen, Vec3::new(-0.2, 0.1, 1.0), Vec3::new(0.2, 0.1, 1.0));
    studio.sculpt_stroke(&screen, &points, false)
}

fn undo_count(studio: &ModelStudio) -> usize {
    studio.doc.as_ref().unwrap().undo.len()
}

#[test]
fn a_stroke_goes_into_the_new_layer_and_its_amount_dials_it() {
    let mut studio = remeshed_sphere();
    studio.sculpt.brush.symmetry = [false; 3];
    studio.sculpt.brush.tool = SculptTool::Draw;
    let base = positions(&studio);
    studio.add_sculpt_layer().unwrap();
    assert_eq!(studio.doc.as_ref().unwrap().undo_label(), Some("New Layer"));
    assert!(draw(&mut studio));
    let sculpted = positions(&studio);
    let moved = off(&studio, &base);
    assert!(moved > 0.05, "Draw moved {moved}");

    // Dragging the amount to 0 and on to 2 is one undo step.
    let steps = undo_count(&studio);
    studio.set_sculpt_layer_amount(0, 0.0);
    assert!(off(&studio, &base) < 1e-4, "at 0 the layer adds nothing");
    studio.set_sculpt_layer_amount(0, 2.0);
    assert!((off(&studio, &base) - moved * 2.0).abs() < moved * 0.01);
    assert_eq!(undo_count(&studio), steps + 1);
    // The sculpt drawn is the mesh as it is.
    let now = positions(&studio);
    assert_eq!(studio.sculpt_of().unwrap().positions(), now);
    studio.doc.as_mut().unwrap().layer_edit = None;
    assert!(studio.undo());
    assert!(off(&studio, &sculpted) < 1e-4);

    // Hidden, the layer won't take strokes, and says why.
    studio.set_sculpt_layer_shown(0, false);
    assert!(off(&studio, &base) < 1e-4);
    assert!(!draw(&mut studio));
    assert!(studio.sculpt.status.as_deref().unwrap().contains("Layer 1"));

    // With the base picked, the stroke goes in the base: the layer at 0
    // leaves it.
    studio.set_sculpt_layer_shown(0, true);
    studio.pick_sculpt_layer(None);
    assert!(draw(&mut studio));
    studio.set_sculpt_layer_amount(0, 0.0);
    assert!(off(&studio, &base) > 0.05, "the base kept its stroke");
}

#[test]
fn restore_pulls_back_to_the_shape_without_the_layer_or_the_kept_shape() {
    let mut studio = remeshed_sphere();
    studio.sculpt.brush.symmetry = [false; 3];
    let base = positions(&studio);
    // Nothing to go back to yet.
    studio.sculpt.brush.tool = SculptTool::Restore;
    assert!(!draw(&mut studio));
    assert!(studio.sculpt.status.is_some());

    studio.sculpt.brush.tool = SculptTool::Draw;
    studio.add_sculpt_layer().unwrap();
    assert!(draw(&mut studio));
    let sculpted = off(&studio, &base);
    studio.sculpt.brush.tool = SculptTool::Restore;
    studio.sculpt.brush.strength = 1.0;
    for _ in 0..4 {
        assert!(draw(&mut studio));
    }
    let restored = off(&studio, &base);
    assert!(restored < sculpted * 0.4, "{restored} of {sculpted} left");
    assert_eq!(
        studio.doc.as_ref().unwrap().undo_label(),
        Some("Sculpt Stroke")
    );

    // On the base, Restore goes to the kept shape.
    studio.pick_sculpt_layer(None);
    studio.keep_sculpt_shape().unwrap();
    let kept = positions(&studio);
    studio.sculpt.brush.tool = SculptTool::Draw;
    assert!(draw(&mut studio));
    let drawn = off(&studio, &kept);
    studio.sculpt.brush.tool = SculptTool::Restore;
    for _ in 0..4 {
        assert!(draw(&mut studio));
    }
    assert!(off(&studio, &kept) < drawn * 0.4);
}

#[test]
fn voxel_remesh_merges_the_layers_and_says_so() {
    let mut studio = remeshed_sphere();
    studio.sculpt.brush.symmetry = [false; 3];
    studio.sculpt.brush.tool = SculptTool::Draw;
    studio.add_sculpt_layer().unwrap();
    assert!(draw(&mut studio));
    studio.sculpt.voxel_size = 0.1;
    studio.sculpt_detail(true);
    assert!(studio.sculpt_layers().is_none());
    let status = studio.sculpt.status.clone().unwrap();
    assert!(status.contains("merged"), "{status}");
    assert!(studio.undo());
    assert_eq!(studio.sculpt_layers().unwrap().layers().len(), 1);
}
