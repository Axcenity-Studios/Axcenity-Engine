//! Vertex Paint in Sculpt mode: a stroke that only paints is its own undo
//! step and moves nothing, the chunks are drawn with the paint, Subdivide
//! carries it, and Fill, Clear and To Texture.

use axcenity_mesh_edit::sculpt::SculptTool;
use axcenity_mesh_edit::vertex_paint::VertexChannel;
use axcenity_render::Shape;
use axcenity_render::glam::Vec3;

use super::sculpt_tests::{front, remeshed_sphere, stroke};
use super::*;

/// The sphere with the panel set to paint red only.
fn painting_red() -> ModelStudio {
    let mut studio = remeshed_sphere();
    studio.sculpt.brush.tool = SculptTool::Draw;
    studio.sculpt.brush.symmetry = [false; 3];
    studio.sculpt.paint.shape = false;
    studio.sculpt.paint.color = true;
    studio.sculpt.paint.color_value = [1.0, 0.0, 0.0];
    studio
}

fn mesh_positions(studio: &ModelStudio) -> Vec<Vec3> {
    studio
        .doc
        .as_ref()
        .unwrap()
        .mesh()
        .unwrap()
        .positions()
        .to_vec()
}

#[test]
fn a_paint_only_stroke_is_one_undo_step_that_moves_nothing() {
    let mut studio = painting_red();
    let before = mesh_positions(&studio);
    let screen = front();
    let points = stroke(&screen, Vec3::new(-0.3, 0.0, 1.0), Vec3::new(0.3, 0.0, 1.0));
    assert!(studio.sculpt_stroke(&screen, &points, false));
    let doc = studio.doc.as_ref().unwrap();
    assert_eq!(doc.undo_label(), Some("Vertex Paint Stroke"));
    assert_eq!(mesh_positions(&studio), before);
    let paint = studio.doc.as_ref().unwrap().model.objects[0]
        .vertex_paint()
        .expect("the stroke started the object's Vertex Paint")
        .clone();
    assert!(paint.has(VertexChannel::Color));
    let red = paint
        .values
        .iter()
        .filter(|v| v[0] > 0.99 && v[1] < 0.01)
        .count();
    assert!(red > 10, "{red} red vertices");
    // The view draws the chunks with their paint.
    let items = studio.sculpt_items().expect("sculpting");
    assert!(
        items
            .iter()
            .all(|item| item.material.base_color_texture.is_some())
    );
    assert!(items.iter().all(|item| match &item.shape {
        Shape::Mesh(mesh) => mesh.uvs().len() == mesh.positions().len(),
        _ => false,
    }));
    // Undo takes it all off again, and the view goes back to clay.
    assert!(studio.undo());
    assert!(
        studio.doc.as_ref().unwrap().model.objects[0]
            .vertex_paint
            .is_none()
    );
    let items = studio.sculpt_items().unwrap();
    assert!(
        items
            .iter()
            .all(|item| item.material.base_color_texture.is_none())
    );
}

#[test]
fn with_the_shape_on_the_stroke_is_a_sculpt_stroke_that_paints_too() {
    let mut studio = painting_red();
    studio.sculpt.paint.shape = true;
    let before = mesh_positions(&studio);
    let screen = front();
    let points = stroke(&screen, Vec3::new(-0.3, 0.0, 1.0), Vec3::new(0.3, 0.0, 1.0));
    assert!(studio.sculpt_stroke(&screen, &points, false));
    assert_eq!(
        studio.doc.as_ref().unwrap().undo_label(),
        Some("Sculpt Stroke")
    );
    assert_ne!(mesh_positions(&studio), before);
    assert!(
        studio.doc.as_ref().unwrap().model.objects[0]
            .vertex_paint()
            .is_some()
    );
}

#[test]
fn fill_subdivide_to_texture_and_clear() {
    let mut studio = painting_red();
    assert!(studio.fill_vertex_paint());
    assert_eq!(
        studio.doc.as_ref().unwrap().undo_label(),
        Some("Fill Vertex Paint")
    );
    let count = |studio: &ModelStudio| {
        let object = &studio.doc.as_ref().unwrap().model.objects[0];
        object.vertex_paint().map(|paint| paint.values.len())
    };
    let vertices = studio.doc.as_ref().unwrap().mesh().unwrap().vertex_count();
    assert_eq!(count(&studio), Some(vertices));
    // Subdivide carries it onto the new vertices.
    studio.sculpt_detail(false);
    let finer = studio.doc.as_ref().unwrap().mesh().unwrap().vertex_count();
    assert!(finer > vertices);
    assert_eq!(count(&studio), Some(finer));
    let paint = studio.doc.as_ref().unwrap().model.objects[0]
        .vertex_paint()
        .unwrap()
        .clone();
    assert!(paint.values.iter().all(|v| v[0] > 0.99));
    // The remeshed sphere has no uvs to put it on.
    assert!(studio.vertex_paint_to_texture().is_err());
    assert!(studio.clear_vertex_paint());
    assert_eq!(count(&studio), None);
    assert_eq!(
        studio.doc.as_ref().unwrap().undo_label(),
        Some("Clear Vertex Paint")
    );
}
