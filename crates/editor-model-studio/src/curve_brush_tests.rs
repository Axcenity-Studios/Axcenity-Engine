//! The curve brush in Sculpt mode: a tube or copies laid along a curve
//! drawn over the sculpted ball, as a new object and one undo step.

use axcenity_mesh_edit::{ModelDoc, PrimitiveSettings, PrimitiveShape, check_manifold};
use axcenity_render::glam::Vec3;

use super::sculpt_tests::{front, stroke};
use super::tests::{button, click, frames, studio_with};
use super::*;

/// A New ball (radius 1) in Sculpt mode, with Draw curves on.
fn ball() -> ModelStudio {
    let doc = StudioDoc::new(
        String::new(),
        ModelDoc::primitive(&PrimitiveSettings::of(PrimitiveShape::UvSphere)),
        false,
    );
    let mut studio = studio_with(doc);
    studio.doc.as_mut().unwrap().set_mode(Mode::Sculpt);
    studio.sculpt.curve.on = true;
    studio
}

/// A curve across the front of the ball, left to right.
fn across(screen: &crate::screen::Screen) -> Vec<egui::Pos2> {
    stroke(screen, Vec3::new(-0.8, 0.2, 1.0), Vec3::new(0.8, 0.2, 1.0))
}

fn doc(studio: &ModelStudio) -> &StudioDoc {
    studio.doc.as_ref().unwrap()
}

#[test]
fn a_tube_is_laid_along_the_curve_as_a_new_object_and_one_undo_step() {
    let mut studio = ball();
    studio.sculpt.curve.thickness = 0.04;
    studio.sculpt.curve.sink = 0.0;
    let screen = front();
    let steps = doc(&studio).undo.len();
    assert!(studio.use_curve(&screen, &across(&screen)));
    let doc = doc(&studio);
    assert_eq!(doc.model.objects.len(), 2);
    assert_eq!(doc.active, 0, "still sculpting the ball");
    assert_eq!(doc.mode, Mode::Sculpt);
    assert_eq!(doc.undo.len(), steps + 1);
    assert_eq!(doc.undo_label(), Some("Lay Tube"));
    let tube = &doc.model.objects[1];
    assert_eq!(tube.name, "Tube");
    let mesh = tube.mesh.as_ref().unwrap();
    check_manifold(mesh, true).expect("closed");
    // It sits on the ball's surface: between its skin and a tube's width
    // out (the ball's faces are flat, so a little inside them is fine).
    for &p in mesh.positions() {
        let out = p.length();
        assert!((0.97..1.1).contains(&out), "{p}: {out}");
    }
    // Only on the front, where it was drawn.
    assert!(mesh.positions().iter().all(|p| p.z > 0.3));
    let status = studio.sculpt.status.clone().unwrap();
    assert!(status.starts_with("Tube: "), "{status}");

    // A second is "Tube 2", after the first; undo takes them off one at a
    // time.
    assert!(studio.use_curve(&screen, &across(&screen)));
    let names: Vec<&str> = super::curve_brush_tests::doc(&studio)
        .model
        .objects
        .iter()
        .map(|o| o.name.as_str())
        .collect();
    assert_eq!(names[1..], ["Tube", "Tube 2"]);
    assert!(studio.undo());
    assert!(studio.undo());
    assert_eq!(
        super::curve_brush_tests::doc(&studio).model.objects.len(),
        1
    );
}

#[test]
fn copies_of_a_shape_or_another_object_follow_the_curve() {
    let mut studio = ball();
    let screen = front();
    studio.sculpt.curve.shape = CurveShape::Copies;
    studio.sculpt.curve.source = CopySource::Shape(PrimitiveShape::UvSphere);
    studio.sculpt.curve.thickness = 0.1;
    assert!(studio.use_curve(&screen, &across(&screen)));
    let balls = &doc(&studio).model.objects[1];
    assert_eq!(balls.name, "Balls");
    assert_eq!(doc(&studio).undo_label(), Some("Lay Copies"));
    let mesh = balls.mesh.as_ref().unwrap();
    let one = PrimitiveSettings {
        segments: 12,
        rings: 6,
        ..PrimitiveSettings::of(PrimitiveShape::UvSphere)
    }
    .build()
    .vertex_count();
    let count = mesh.vertex_count() / one;
    assert_eq!(mesh.vertex_count() % one, 0);
    // About 1.7 units of curve, a ball every 0.1.
    assert!((12..=20).contains(&count), "{count} balls");
    for &p in mesh.positions() {
        assert!((0.95..1.15).contains(&p.length()), "{p}");
    }

    // The balls are an object now, so they can be copied in turn.
    studio.sculpt.curve.source = CopySource::Object(1);
    studio.sculpt.curve.scale = 0.5;
    assert!(studio.use_curve(&screen, &across(&screen)));
    assert_eq!(doc(&studio).model.objects[2].name, "Balls Copies");
    assert_eq!(studio.sculpt.curve.source, CopySource::Object(1));

    // The ball being sculpted can't copy itself.
    studio.sculpt.curve.source = CopySource::Object(0);
    assert!(!studio.use_curve(&screen, &across(&screen)));
    assert_eq!(
        studio.sculpt.status.as_deref(),
        Some("Pick the object to copy first")
    );
}

#[test]
fn a_curve_off_the_object_lays_nothing_and_says_so() {
    let mut studio = ball();
    let screen = front();
    let off = [egui::pos2(20.0, 20.0), egui::pos2(120.0, 40.0)];
    assert!(!studio.use_curve(&screen, &off));
    assert_eq!(doc(&studio).model.objects.len(), 1);
    assert!(
        studio
            .sculpt
            .status
            .as_deref()
            .unwrap()
            .starts_with("Draw the curve over the object")
    );
}

#[test]
fn draw_curves_is_one_drawing_tool_at_a_time() {
    let ctx = crate::theme::test_context();
    let mut studio = ball();
    studio.sculpt.curve.on = false;
    studio.sculpt.cut.on = true;
    let shown = frames(&ctx, &mut studio, Vec::new());
    // The section is far down the panel: scroll to it.
    let panel = *button(&shown, "SCULPT").unwrap() + egui::vec2(0.0, 200.0);
    let mut scroll = vec![egui::Event::PointerMoved(panel)];
    scroll.extend((0..12).map(|_| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -400.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
    }));
    let shown = frames(&ctx, &mut studio, scroll);
    let at = *button(&shown, "Draw curves").expect("in the Sculpt panel");
    let shown = frames(&ctx, &mut studio, click(at));
    assert!(studio.sculpt.curve.on);
    assert!(!studio.sculpt.cut.on && !studio.sculpt.area.on);
    assert!(button(&shown, "Tube").is_some() && button(&shown, "Copies").is_some());
}

/// A picture (with `AXCENITY_SNAPSHOTS`): a ball with a tube, a row of
/// studs and a chain of rings laid over it, still in Sculpt mode.
#[test]
fn the_tab_draws_shapes_laid_along_curves() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let mut studio = ball();
    let screen = front();
    studio.sculpt.curve.thickness = 0.05;
    let wave: Vec<egui::Pos2> = (0..=24)
        .filter_map(|k| {
            let t = k as f32 / 24.0;
            let at = Vec3::new(-0.9 + 1.8 * t, 0.45 + 0.15 * (t * 6.0).sin(), 1.0);
            screen.point(at.normalize())
        })
        .collect();
    assert!(studio.use_curve(&screen, &wave));
    studio.sculpt.curve.shape = CurveShape::Copies;
    studio.sculpt.curve.thickness = 0.12;
    studio.sculpt.curve.gap = 0.4;
    let middle = stroke(&screen, Vec3::new(-0.9, 0.0, 1.0), Vec3::new(0.9, 0.0, 1.0));
    assert!(studio.use_curve(&screen, &middle));
    studio.sculpt.curve.source = CopySource::Shape(PrimitiveShape::Torus);
    studio.sculpt.curve.thickness = 0.16;
    studio.sculpt.curve.gap = -0.25;
    let low = stroke(
        &screen,
        Vec3::new(-0.9, -0.45, 1.0),
        Vec3::new(0.9, -0.45, 1.0),
    );
    assert!(studio.use_curve(&screen, &low));
    studio.view.look_from(15.0, 10.0, 1.3);
    crate::snapshot::snapshot_rendered(
        &folder.join("model-studio-curve-brush.png"),
        egui::vec2(1000.0, 700.0),
        vec![Vec::new(); 3],
        |ui, render| {
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = studio.show(ui, Some(render), &[], Snap::default(), true);
            });
        },
    );
}
