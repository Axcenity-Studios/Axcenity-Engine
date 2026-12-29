//! Terrain ▸ Street kit: a pole standing on its own, the next one a span
//! along with its lines strung back, and lines that follow a moved pole.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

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

fn strung_to(app: &EditorApp, pole: InstanceId) -> Option<InstanceId> {
    match app.world.get(pole).and_then(|i| i.property("LinesTo")) {
        Some(Value::Instance(to)) => *to,
        _ => None,
    }
}

#[test]
fn a_pole_inserted_between_two_splits_the_line_and_deleting_it_joins_them_again() {
    let mut app = EditorApp::new(None);
    app.insert_street_piece("WoodUtilityPole", None);
    let first = app.selected.unwrap();
    app.history.seal();
    app.insert_street_piece("WoodUtilityPole", Some(first));
    let second = app.selected.unwrap();
    app.history.seal();

    // With the first selected, whose lines the second's run back to, the
    // new pole goes halfway between them.
    app.insert_street_piece("WoodUtilityPole", Some(first));
    let middle = app.selected.unwrap();
    let (a, b, m) = (
        vector(&app, first, "Position"),
        vector(&app, second, "Position"),
        vector(&app, middle, "Position"),
    );
    let halfway = ((a.x + b.x) / 2.0 - m.x).hypot((a.z + b.z) / 2.0 - m.z);
    assert!(halfway < 0.5, "{halfway} from halfway");
    assert_eq!(strung_to(&app, middle), Some(first));
    assert_eq!(strung_to(&app, second), Some(middle));
    // One step takes both back.
    app.undo();
    assert_eq!(strung_to(&app, second), Some(first));
    app.redo();
    assert_eq!(strung_to(&app, second), Some(middle));
    app.history.seal();

    // Deleting it strings the second back to the first, in one step.
    app.delete(middle);
    assert!(app.world.get(middle).is_none_or(|p| p.parent().is_none()));
    assert_eq!(strung_to(&app, second), Some(first));
    assert_eq!(app.history.undo_label(), Some("Delete Wooden pole3"));
    app.undo();
    assert_eq!(strung_to(&app, second), Some(middle));
}

#[test]
fn a_new_roads_poles_are_its_own_movable_poles_and_go_with_it() {
    use axcenity_procedural::road_props::Poles;
    let mut app = EditorApp::new(None);
    let plate = app.world.create(ClassName::Part).unwrap();
    for (property, value) in [
        ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
        ("Size", Value::Vector3(Vector3::new(1024.0, 1.0, 1024.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        app.world.set_property(plate, property, value).unwrap();
    }
    let workspace = app.world.workspace();
    app.world.set_parent(plate, Some(workspace)).unwrap();
    app.road_options.poles = Poles::Wood;
    let road = app
        .draw_road(
            PathPreset::Road,
            &[Vec3::new(-300.0, 0.0, 0.0), Vec3::new(300.0, 0.0, 0.0)],
        )
        .unwrap();
    app.generate_frame();
    let poles: Vec<_> = app
        .world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| {
            app.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::StreetFixture)
        })
        .collect();
    assert!(poles.len() >= 4, "{} poles", poles.len());
    for &pole in &poles {
        // Each can be selected and moved like any pole.
        assert!(tree::check_editable(&app.world, pole).is_ok());
    }
    let strung = poles
        .iter()
        .filter(|&&pole| strung_to(&app, pole).is_some())
        .count();
    assert_eq!(strung, poles.len() - 1, "strung one to the next");

    // Deleting the road takes its poles and lines with it, in one step.
    app.history.seal();
    app.delete(road);
    app.generate_frame();
    for &pole in &poles {
        assert!(!app.world.is_descendant_of(pole, workspace));
    }
    app.undo();
    app.generate_frame();
    assert!(poles.iter().all(|&pole| {
        app.world
            .get(pole)
            .is_some_and(|p| p.parent() == Some(road))
    }));
}

#[test]
fn changing_an_older_roads_poles_makes_them_separate() {
    let mut app = EditorApp::new(None);
    let path = app.world.create(ClassName::TerrainPath).unwrap();
    app.world
        .set_parent(path, Some(app.world.workspace()))
        .unwrap();
    let separate = |app: &EditorApp| {
        app.world
            .get(path)
            .and_then(|i| i.property("UtilityPolesSeparate"))
            .cloned()
    };
    // Saved before poles stood on their own, it keeps drawing them.
    assert_eq!(separate(&app), Some(Value::Bool(false)));
    app.apply(
        path,
        crate::properties::Edit::Property("UtilityPoleSpacing", Value::Number(100.0)),
    );
    assert_eq!(separate(&app), Some(Value::Bool(true)));
    assert_eq!(
        app.world
            .get(path)
            .and_then(|i| i.property("UtilityPoleSpacing")),
        Some(&Value::Number(100.0))
    );
    app.undo();
    assert_eq!(separate(&app), Some(Value::Bool(false)));
}

#[test]
fn a_piece_inserted_with_nothing_selected_stands_beside_what_is_already_there() {
    // With no ground, and on a ground plate whose top is at Y = 0.
    for ground in [false, true] {
        beside_what_is_already_there(ground);
    }
}

fn beside_what_is_already_there(ground: bool) {
    let mut app = EditorApp::new(None);
    if ground {
        let plate = app.world.create(ClassName::Part).unwrap();
        for (property, value) in [
            ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
            ("Size", Value::Vector3(Vector3::new(512.0, 1.0, 512.0))),
            ("Anchored", Value::Bool(true)),
        ] {
            app.world.set_property(plate, property, value).unwrap();
        }
        let workspace = app.world.workspace();
        app.world.set_parent(plate, Some(workspace)).unwrap();
    }
    app.insert_street_piece("WoodUtilityPole", None);
    let pole = app.selected.unwrap();
    app.history.seal();
    // Where the view looks there's a pole now: the lamp goes beside it.
    app.insert_street_piece("LotLight", None);
    let lamp = app.selected.unwrap();
    assert_ne!(lamp, pole);
    let (a, b) = (
        vector(&app, pole, "Position"),
        vector(&app, lamp, "Position"),
    );
    let (sa, sb) = (vector(&app, pole, "Size"), vector(&app, lamp, "Size"));
    // Its box at least a metre from the pole's, so its arm isn't against
    // the pole's crossarm (it was 0.9 m in front of it).
    let room = street_kit::CLEARANCE as f32 - 0.02;
    let apart_x = (b.x - a.x).abs() >= (sa.x + sb.x) / 2.0 + room;
    let apart_z = (b.z - a.z).abs() >= (sa.z + sb.z) / 2.0 + room;
    assert!(
        apart_x || apart_z,
        "pole at {a:?} {sa:?}, lamp at {b:?} {sb:?}"
    );
    // As close beside it as it can be.
    let off = (b.x - a.x).hypot(b.z - a.z);
    assert!(
        off < sa.x.max(sa.z) + sb.x.max(sb.z) + 2.0 * street_kit::CLEARANCE as f32,
        "{off} away"
    );
    if ground {
        // On the plate, as the pole is: its foot at the same height.
        let foot = |at: Vector3, size: Vector3, model: &str| {
            let m = axcenity_procedural::street_kit::make(model)
                .unwrap()
                .model()
                .unwrap();
            at.y - (m.center[1] / m.size[1]) * size.y
        };
        let (fa, fb) = (foot(a, sa, "WoodUtilityPole"), foot(b, sb, "LotLight"));
        assert!(
            (fa - fb).abs() < 0.01 && fa.abs() < 0.01,
            "feet at {fa} and {fb}"
        );
    }
}
