//! Live detail in Sculpt mode: a stroke adds triangles where it goes, is
//! one undo step, carries Vertex Paint and drops detail levels.

use axcenity_mesh_edit::check_manifold;
use axcenity_mesh_edit::sculpt::SculptTool;
use axcenity_render::glam::Vec3;

use super::sculpt_tests::{front, remeshed_sphere, stroke};
use super::*;

fn face_count(studio: &ModelStudio) -> usize {
    studio.doc.as_ref().unwrap().mesh().unwrap().face_count()
}

#[test]
fn a_live_detail_stroke_adds_triangles_where_it_goes_as_one_undo_step() {
    let mut studio = remeshed_sphere();
    studio.sculpt.brush.symmetry = [false; 3];
    studio.sculpt.brush.tool = SculptTool::Draw;
    studio.add_detail_level().unwrap();
    studio.step_detail_level(0).unwrap();
    let faces = face_count(&studio);
    let before = studio.doc.as_ref().unwrap().mesh().unwrap().clone();

    studio.sculpt.live.on = true;
    studio.sculpt.live.size = 0.1;
    let screen = front();
    let points = stroke(&screen, Vec3::new(-0.2, 0.1, 1.0), Vec3::new(0.2, 0.1, 1.0));
    assert!(studio.sculpt_stroke(&screen, &points, false));

    let doc = studio.doc.as_ref().unwrap();
    let mesh = doc.mesh().unwrap();
    assert!(
        mesh.face_count() > faces,
        "{} vs {faces}",
        mesh.face_count()
    );
    check_manifold(mesh, true).expect("still closed");
    assert_eq!(doc.undo_label(), Some("Sculpt Stroke"));
    // New triangles only near the stroke: the back is the faces it was.
    let back = |mesh: &axcenity_mesh_edit::EditMesh| {
        mesh.positions().iter().filter(|p| p.z < -0.5).count()
    };
    assert_eq!(back(mesh), back(&before));
    // The topology is new: no levels to step to.
    assert_eq!(studio.detail_levels(), None);
    // The sculpt draws the new mesh.
    assert_eq!(
        studio.sculpt_of().unwrap().positions().len(),
        studio.doc.as_ref().unwrap().mesh().unwrap().vertex_count()
    );

    assert!(studio.undo());
    assert_eq!(face_count(&studio), faces);
    assert_eq!(studio.detail_levels(), Some((2, 0)));
}

#[test]
fn live_detail_carries_vertex_paint_and_leaves_grab_alone() {
    let mut studio = remeshed_sphere();
    studio.sculpt.brush.symmetry = [false; 3];
    studio.sculpt.live.on = true;
    studio.sculpt.live.size = 0.1;
    let screen = front();
    let points = stroke(&screen, Vec3::new(-0.2, 0.1, 1.0), Vec3::new(0.2, 0.1, 1.0));

    // Grab drags its vertices: it never splits them.
    studio.sculpt.brush.tool = SculptTool::Grab;
    let faces = face_count(&studio);
    assert!(studio.sculpt_stroke(&screen, &points, false));
    assert_eq!(face_count(&studio), faces);

    // Paint and shape together: the paint follows the new vertices.
    studio.sculpt.brush.tool = SculptTool::Draw;
    studio.sculpt.paint.color = true;
    studio.sculpt.paint.color_value = [1.0, 0.0, 0.0];
    assert!(studio.sculpt_stroke(&screen, &points, false));
    let doc = studio.doc.as_ref().unwrap();
    let object = &doc.model.objects[doc.active];
    let mesh = object.mesh.as_ref().unwrap();
    assert!(mesh.face_count() > faces);
    let paint = object.vertex_paint().expect("paint fits the new mesh");
    assert_eq!(paint.values.len(), mesh.vertex_count());
    let red = paint
        .values
        .iter()
        .filter(|v| v[0] > 0.9 && v[1] < 0.1)
        .count();
    assert!(red > 10, "{red} red vertices");
}
