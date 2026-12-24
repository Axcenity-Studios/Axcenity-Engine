//! Renovation phases in the editor (tool comparison stage 6): marking the
//! selection is one undo step, and the phase view hides and colours what
//! the Scene View draws without being an edit.

use axcenity_render::glam::Vec3;

use super::tests::{copy_of_example, part};
use super::*;
use crate::phases::{ATTRIBUTE, Phase, PhaseView, phase_of};

/// The colour the Scene View draws `id` in, after the phase view's tint.
fn drawn_color(app: &EditorApp, id: InstanceId) -> [f32; 3] {
    let camera = axcenity_render::Camera {
        position: Vec3::new(0.0, 50.0, 50.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 70.0,
    };
    let mut list = axcenity_scene::build_draw_list(&app.world, &app.assets, camera);
    app.viewport
        .phase_marks
        .tint(&mut list, app.viewport.phase_view);
    let at = crate::gizmo::Pose::of(app.world.get(id).unwrap())
        .unwrap()
        .position;
    list.items
        .iter()
        .find(|item| item.transform.w_axis.truncate().distance(at) < 1e-3)
        .expect("drawn")
        .material
        .base_color
}

#[test]
fn marking_a_phase_is_one_undo_step_and_the_view_hides_and_colours_it() {
    let mut app = EditorApp::new(Some(&copy_of_example("touched", "phases")));
    let pad = part(&app, "Pad");
    let own = drawn_color(&app, pad);
    app.select_many(vec![pad]);
    let steps = app.history.undo_label().map(str::to_owned);

    app.set_phase(Some(Phase::Demolish));
    assert_eq!(phase_of(&app.world, pad), Phase::Demolish);
    assert_eq!(app.history.undo_label(), Some("Mark Demolish"));
    app.undo();
    assert_eq!(phase_of(&app.world, pad), Phase::Existing);
    assert_eq!(app.history.undo_label().map(str::to_owned), steps);
    app.redo();

    // After: what's demolished is left out, and a click goes through it.
    app.set_phase_view(PhaseView::After);
    assert!(app.explorer.hidden.contains(&pad));
    assert!(app.viewport.terrain.streaming.is_hidden(pad));
    // The view isn't an edit.
    assert_eq!(app.history.undo_label(), Some("Mark Demolish"));

    // Demolition: drawn red; Before: drawn, in its own colours.
    app.set_phase_view(PhaseView::Demolition);
    assert!(!app.viewport.terrain.streaming.is_hidden(pad));
    let red = drawn_color(&app, pad);
    assert!(red[0] > 0.8 && red[1] < 0.3, "{red:?}");
    app.set_phase_view(PhaseView::Before);
    assert_eq!(drawn_color(&app, pad), own);

    // Marked New, Before leaves it out; cleared, it's Existing again.
    app.set_phase(Some(Phase::New));
    app.update_layer_sets();
    assert!(app.explorer.hidden.contains(&pad));
    app.set_phase(None);
    assert!(app.world.get(pad).unwrap().attribute(ATTRIBUTE).is_none());
    assert!(!app.explorer.hidden.contains(&pad));
    assert_eq!(app.history.undo_label(), Some("Clear phase"));

    // Play shows everything.
    app.set_phase(Some(Phase::New));
    app.play();
    super::tests::play_for(&mut app, 0.2);
    app.update_layer_sets();
    assert!(app.explorer.hidden.is_empty());
    app.stop();
    app.update_layer_sets();
    assert!(app.explorer.hidden.contains(&pad));
}
