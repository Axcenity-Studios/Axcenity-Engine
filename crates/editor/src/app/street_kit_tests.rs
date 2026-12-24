//! Terrain ▸ Street kit: a pole standing on its own, the next one a span
//! along with its lines strung back, and lines that follow a moved pole.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};

use super::*;

fn vector(app: &EditorApp, id: InstanceId, name: &str) -> Vector3 {
    app.world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_vector3)
        .unwrap()
}

fn lines_of(app: &EditorApp, pole: InstanceId) -> Option<InstanceId> {
    axcenity_core::spline::made_children(&app.world, pole)
        .into_iter()
        .find(|&id| app.world.get(id).is_some_and(|i| i.name() == "Lines"))
}

#[test]
fn a_pole_inserted_with_a_pole_selected_stands_a_span_along_strung_back_to_it() {
    let mut app = EditorApp::new(None);
    app.insert_street_piece("WoodUtilityPole", None);
    let first = app.selected.unwrap();
    let pole = app.world.get(first).unwrap();
    assert_eq!(pole.class(), ClassName::StreetFixture);
    assert_eq!(pole.name(), "Wooden pole");
    assert_eq!(app.history.undo_label(), Some("Insert Wooden pole"));
    // It made its pole and, strung to nothing, no lines.
    assert_eq!(
        axcenity_core::spline::made_children(&app.world, first).len(),
        1
    );
    // The handles move its box, not what it made.
    let handled = crate::viewport::movable_parts(&app.world, &[first], Some(first));
    assert_eq!(handled.len(), 1);
    assert_eq!(handled[0].0, first);

    app.history.seal();
    app.insert_street_piece("WoodUtilityPoleTransformer", Some(first));
    let second = app.selected.unwrap();
    assert_ne!(second, first);
    assert_eq!(
        app.world.get(second).and_then(|i| i.property("LinesTo")),
        Some(&Value::Instance(Some(first)))
    );
    let (a, b) = (
        vector(&app, first, "Position"),
        vector(&app, second, "Position"),
    );
    let apart = ((b.x - a.x).powi(2) + (b.z - a.z).powi(2)).sqrt();
    assert!(
        (apart - street_kit::POLE_SPAN as f32).abs() < 1.0,
        "{apart} apart"
    );
    let lines = lines_of(&app, second).expect("lines back to the first pole");
    let reach = vector(&app, lines, "Size");
    assert!(reach.x.max(reach.z) > 100.0, "{reach:?}");

    // A third carries on the same way, away from the first.
    app.history.seal();
    app.insert_street_piece("WoodUtilityPole", Some(second));
    let third = app.selected.unwrap();
    let c = vector(&app, third, "Position");
    let along = (c.x - a.x).hypot(c.z - a.z);
    assert!(
        (along - 2.0 * street_kit::POLE_SPAN as f32).abs() < 2.0,
        "{along}"
    );
    // One undo step takes it away again.
    assert_eq!(app.history.undo_label(), Some("Insert Wooden pole2"));
    app.undo();
    app.generate_frame();
    assert!(app.world.get(third).is_none_or(|p| p.parent().is_none()));

    // Moving the first pole takes the second's lines with it.
    let before = vector(&app, lines_of(&app, second).unwrap(), "Position");
    app.world
        .set_property(
            first,
            "Position",
            Value::Vector3(Vector3::new(a.x + 20.0, a.y, a.z)),
        )
        .unwrap();
    app.generate_frame();
    let after = vector(&app, lines_of(&app, second).unwrap(), "Position");
    assert!((after.x - before.x).abs() > 5.0, "{before:?} -> {after:?}");
}
