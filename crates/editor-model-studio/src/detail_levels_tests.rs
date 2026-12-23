//! Detail levels in Sculpt mode: Add Level, stepping down to move a big
//! shape and back up with the fine detail kept, each an undo step, and
//! Delete Higher.

use axcenity_mesh_edit::sculpt::SculptTool;
use axcenity_render::glam::Vec3;

use super::sculpt_tests::{front, remeshed_sphere, stroke};
use super::*;

fn vertex_count(studio: &ModelStudio) -> usize {
    studio.doc.as_ref().unwrap().mesh().unwrap().vertex_count()
}

#[test]
fn sculpt_detail_high_move_a_big_shape_low_and_step_back_up() {
    let mut studio = remeshed_sphere();
    studio.sculpt.brush.symmetry = [false; 3];
    let coarse = vertex_count(&studio);
    assert_eq!(studio.detail_levels(), None);
    studio.add_detail_level().unwrap();
    assert_eq!(studio.detail_levels(), Some((2, 1)));
    assert_eq!(
        studio.doc.as_ref().unwrap().undo_label(),
        Some("Detail Level 2")
    );
    let fine = vertex_count(&studio);
    assert!(fine > coarse * 3);

    // Fine detail at level 2.
    let screen = front();
    studio.sculpt.brush.tool = SculptTool::Draw;
    let points = stroke(&screen, Vec3::new(-0.2, 0.1, 1.0), Vec3::new(0.2, 0.1, 1.0));
    assert!(studio.sculpt_stroke(&screen, &points, false));
    let detailed = studio
        .doc
        .as_ref()
        .unwrap()
        .mesh()
        .unwrap()
        .positions()
        .to_vec();

    // Down to level 1 and back with nothing done: the detail is there.
    studio.step_detail_level(0).unwrap();
    assert_eq!(vertex_count(&studio), coarse);
    assert_eq!(studio.detail_levels(), Some((2, 0)));
    studio.step_detail_level(1).unwrap();
    let back = studio
        .doc
        .as_ref()
        .unwrap()
        .mesh()
        .unwrap()
        .positions()
        .to_vec();
    assert_eq!(back.len(), detailed.len());
    assert!(
        back.iter()
            .zip(&detailed)
            .all(|(a, b)| a.distance(*b) < 1e-4)
    );

    // Undo steps back down; Delete Higher there drops level 2.
    assert!(studio.undo());
    assert_eq!(studio.detail_levels(), Some((2, 0)));
    assert!(studio.delete_higher_levels());
    assert_eq!(studio.detail_levels(), None, "one level is no levels");
    assert_eq!(
        studio.doc.as_ref().unwrap().undo_label(),
        Some("Delete Higher Levels")
    );

    // Voxel Remesh makes a new mesh: no levels to step to.
    studio.add_detail_level().unwrap();
    studio.sculpt_detail(true);
    assert_eq!(studio.detail_levels(), None);
}
