//! Regions and areas in Sculpt mode: a box masks and hides what it takes,
//! a lasso too; From Mask makes a region (an undo step) that a click
//! hides or shows alone; Show regions draws them in colors; Subdivide,
//! detail levels and Live detail keep them.

use axcenity_mesh_edit::sculpt::SculptTool;
use axcenity_render::glam::Vec3;
use eframe::egui::pos2;

use super::regions::{AreaAction, AreaShape};
use super::sculpt_tests::{front, remeshed_sphere, stroke};
use super::*;
use crate::screen::Screen;

/// A box on the front view round the sphere's upper right quarter.
fn upper_right(screen: &Screen) -> Vec<egui::Pos2> {
    let middle = screen.point(Vec3::ZERO).unwrap();
    let corner = screen.point(Vec3::new(1.2, 1.2, 0.0)).unwrap();
    vec![
        middle,
        pos2(corner.x, middle.y),
        corner,
        pos2(middle.x, corner.y),
    ]
}

#[test]
fn a_box_masks_and_hides_what_it_takes_and_a_click_uses_a_whole_region() {
    let mut studio = remeshed_sphere();
    let screen = front();
    studio.sculpt.area.on = true;
    studio.sculpt.area.shape = AreaShape::Box;

    // Mask the upper right: front and back (an area goes through).
    studio.sculpt.area.action = AreaAction::Mask;
    assert!(studio.use_area(&screen, &upper_right(&screen)));
    let sculpt = studio.sculpt_of().unwrap();
    for (p, &m) in sculpt.positions().iter().zip(sculpt.mask()) {
        if p.x > 0.1 && p.y > 0.1 {
            assert_eq!(m, 1.0, "{p}");
        } else if p.x < -0.1 || p.y < -0.1 {
            assert_eq!(m, 0.0, "{p}");
        }
    }
    // The object keeps the mask, to be saved.
    let doc = studio.doc.as_ref().unwrap();
    assert!(doc.model.objects[doc.active].mask().is_some());

    // The masked part becomes region 1: one undo step.
    assert!(studio.region_from_mask());
    let doc = studio.doc.as_ref().unwrap();
    assert_eq!(doc.undo_label(), Some("New Region 1"));
    assert!(doc.model.objects[doc.active].regions().is_some());

    // Clear the mask, then click the region with Show Only.
    studio.change_mask(|sculpt| sculpt.clear_mask());
    studio.sculpt.area.action = AreaAction::ShowOnly;
    let on_region = screen.point(Vec3::new(0.5, 0.5, 0.7).normalize()).unwrap();
    assert!(studio.use_region_at(&screen, on_region));
    let sculpt = studio.sculpt_of().unwrap();
    let shown: Vec<u32> = (0..sculpt.triangle_count() as u32)
        .filter(|&t| !sculpt.is_hidden(t))
        .collect();
    assert!(!shown.is_empty());
    assert!(shown.iter().all(|&t| sculpt.regions()[t as usize] == 1));

    // Undo takes the region away again.
    assert!(studio.undo());
    let doc = studio.doc.as_ref().unwrap();
    assert!(doc.model.objects[doc.active].regions().is_none());
}

#[test]
fn a_lasso_hides_what_it_takes_and_show_regions_draws_colors() {
    let mut studio = remeshed_sphere();
    let screen = front();
    studio.sculpt.area.on = true;
    studio.sculpt.area.shape = AreaShape::Lasso;
    studio.sculpt.area.action = AreaAction::Hide;
    // A rough circle round the middle of the view.
    let middle = screen.point(Vec3::ZERO).unwrap();
    let lasso: Vec<egui::Pos2> = (0..24)
        .map(|k| {
            let angle = k as f32 / 24.0 * std::f32::consts::TAU;
            middle + egui::vec2(angle.cos(), angle.sin()) * 60.0
        })
        .collect();
    assert!(studio.use_area(&screen, &lasso));
    let sculpt = studio.sculpt_of().unwrap();
    let hidden = sculpt.hidden_count();
    assert!(hidden > 0 && hidden < sculpt.triangle_count() / 2);

    // Show regions: every chunk is drawn with a color texture.
    studio.change_mask(|sculpt| {
        sculpt.reveal();
        sculpt.mask_where(|p| p.y > 0.0, 1.0);
    });
    assert!(studio.region_from_mask());
    studio.sculpt.show_regions = true;
    let items = studio.sculpt_items().unwrap();
    assert!(!items.is_empty());
    assert!(
        items
            .iter()
            .all(|item| item.material.base_color_texture.is_some())
    );
    studio.sculpt.show_regions = false;
    let items = studio.sculpt_items().unwrap();
    assert!(
        items
            .iter()
            .all(|item| item.material.base_color_texture.is_none())
    );
}

#[test]
fn subdivide_and_live_detail_keep_the_regions() {
    let mut studio = remeshed_sphere();
    studio.change_mask(|sculpt| {
        sculpt.mask_where(|p| p.y > 0.3, 1.0);
    });
    assert!(studio.region_from_mask());
    let tagged = |studio: &ModelStudio| {
        let doc = studio.doc.as_ref().unwrap();
        let object = &doc.model.objects[doc.active];
        let mesh = object.mesh.as_ref().unwrap();
        let regions = object.regions().expect("regions kept");
        assert_eq!(regions.len(), mesh.face_count());
        // A face well above the line is region 1, well below is 0.
        for face in 0..mesh.face_count() as u32 {
            let corners = mesh.face_vertices(face);
            let y = corners.iter().map(|&v| mesh.position(v).y).sum::<f32>() / corners.len() as f32;
            if y > 0.5 {
                assert_eq!(regions[face as usize], 1, "face {face} at {y}");
            } else if y < 0.1 {
                assert_eq!(regions[face as usize], 0, "face {face} at {y}");
            }
        }
    };
    tagged(&studio);
    studio.sculpt_detail(false);
    tagged(&studio);
    // Up a detail level and back down.
    studio.add_detail_level().unwrap();
    tagged(&studio);
    studio.step_detail_level(0).unwrap();
    tagged(&studio);

    studio.sculpt.brush.symmetry = [false; 3];
    studio.sculpt.brush.tool = SculptTool::Draw;
    studio.sculpt.live.on = true;
    studio.sculpt.live.size = 0.1;
    let screen = front();
    let points = stroke(&screen, Vec3::new(-0.2, 0.4, 1.0), Vec3::new(0.2, 0.4, 1.0));
    assert!(studio.sculpt_stroke(&screen, &points, false));
    tagged(&studio);
}
