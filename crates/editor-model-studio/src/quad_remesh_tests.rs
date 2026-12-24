//! Quad Remesh in Sculpt mode: a remeshed sphere's many quads rebuilt as
//! about the count asked for, from the panel, as one undo step.

use axcenity_mesh_edit::{ModelDoc, PrimitiveSettings, PrimitiveShape, check_manifold};

use super::sculpt_tests::remeshed_sphere;
use super::tests::{button, click, frames, studio_with};
use super::*;

fn faces(studio: &ModelStudio) -> usize {
    studio.doc.as_ref().unwrap().mesh().unwrap().face_count()
}

fn all_quads(studio: &ModelStudio) -> bool {
    let mesh = studio.doc.as_ref().unwrap().mesh().unwrap();
    (0..mesh.face_count() as u32).all(|f| mesh.face_vertices(f).len() == 4)
}

#[test]
fn quad_remesh_rebuilds_the_sculpt_as_one_undo_step() {
    let mut studio = remeshed_sphere();
    let before = faces(&studio);
    studio.sculpt.quad_faces = 600;
    assert!(studio.quad_remesh());
    let after = faces(&studio);
    assert!((450..=750).contains(&after), "{after} faces for 600");
    assert!(all_quads(&studio));
    check_manifold(studio.doc.as_ref().unwrap().mesh().unwrap(), true).unwrap();
    assert_eq!(
        studio.doc.as_ref().unwrap().undo_label(),
        Some("Quad Remesh")
    );
    let status = studio.sculpt.status.clone().unwrap();
    assert!(status.starts_with("Quad Remesh: "), "{status}");
    assert!(studio.undo());
    assert_eq!(faces(&studio), before);
}

#[test]
fn the_detail_section_has_quad_remesh() {
    let ctx = crate::theme::test_context();
    let doc = StudioDoc::new(
        String::new(),
        ModelDoc::primitive(&PrimitiveSettings::of(PrimitiveShape::UvSphere)),
        false,
    );
    let mut studio = studio_with(doc);
    studio.doc.as_mut().unwrap().set_mode(Mode::Sculpt);
    studio.sculpt.quad_faces = 300;
    let shown = frames(&ctx, &mut studio, Vec::new());
    // The section is far down the panel: scroll to it.
    let panel = *button(&shown, "SCULPT").unwrap() + egui::vec2(0.0, 200.0);
    let mut scroll = vec![egui::Event::PointerMoved(panel)];
    scroll.extend((0..16).map(|_| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -400.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
    }));
    let shown = frames(&ctx, &mut studio, scroll);
    let at = *button(&shown, "Quad Remesh").expect("in the Detail section");
    frames(&ctx, &mut studio, click(at));
    assert!(all_quads(&studio));
    assert!((200..=400).contains(&faces(&studio)), "{}", faces(&studio));
}

/// Pictures (with `AXCENITY_SNAPSHOTS`): a voxel-remeshed ring's dense
/// quads, then the same ring after Quad Remesh, in Edit mode to show the
/// edges.
#[test]
fn the_tab_draws_a_ring_before_and_after_quad_remesh() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let doc = StudioDoc::new(
        String::new(),
        ModelDoc::primitive(&PrimitiveSettings::of(PrimitiveShape::Torus)),
        false,
    );
    let mut studio = studio_with(doc);
    studio.doc.as_mut().unwrap().set_mode(Mode::Sculpt);
    studio.sculpt.voxel_size = 0.04;
    studio.sculpt_detail(true);
    let shoot = |studio: &mut ModelStudio, name: &str| {
        let doc = studio.doc.as_mut().unwrap();
        doc.set_mode(Mode::Edit);
        doc.set_select_mode(axcenity_mesh_edit::SelectMode::Edge);
        studio.view.look_from(20.0, 40.0, 1.4);
        crate::snapshot::snapshot_rendered(
            &folder.join(name),
            egui::vec2(1000.0, 700.0),
            vec![Vec::new(); 3],
            |ui, render| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = studio.show(ui, Some(render), &[], Snap::default(), true);
                });
            },
        );
        studio.doc.as_mut().unwrap().set_mode(Mode::Sculpt);
    };
    shoot(&mut studio, "model-studio-quad-remesh-before.png");
    studio.sculpt.quad_faces = 1200;
    assert!(studio.quad_remesh());
    // A new tab, since its view's pictures belong to the last renderer.
    let mut after = studio_with(studio.doc.take().unwrap());
    shoot(&mut after, "model-studio-quad-remesh-after.png");
}
