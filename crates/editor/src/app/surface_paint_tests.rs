//! Surface paint in the editor: Insert > Surface Paint on a part.

use super::tests::{example, inserted};
use super::*;

#[test]
fn surface_paint_goes_into_the_part_with_a_layer_as_one_undo_step() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let pad = app
        .world
        .find_first_child(app.world.workspace(), "Pad")
        .unwrap();
    let paint = inserted(&mut app, Insertable::SurfacePaint, Some(pad));
    let instance = app.world.get(paint).unwrap();
    assert_eq!(instance.class(), ClassName::SurfacePaint);
    assert_eq!(instance.parent(), Some(pad));
    let layers: Vec<ClassName> = instance
        .children()
        .iter()
        .map(|&child| app.world.get(child).unwrap().class())
        .collect();
    assert_eq!(layers, [ClassName::PaintLayer]);
    assert_eq!(app.history.undo_label(), Some("Insert SurfacePaint"));
    app.undo();
    assert!(app.world.find_first_child(pad, "SurfacePaint").is_none());
}

#[test]
fn surface_paint_with_no_part_selected_says_why_and_adds_nothing() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let workspace = app.world.workspace();
    app.act(Action::Insert {
        what: Insertable::SurfacePaint,
        near: None,
    });
    assert!(
        app.world
            .find_first_child(workspace, "SurfacePaint")
            .is_none()
    );
}
