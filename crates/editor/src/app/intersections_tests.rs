//! Changing a junction after it's made (`app/intersections.rs`): a click
//! picks it, the first change makes its Intersection in one undo step,
//! Reset takes it away and Copy and Paste carry it to another junction.

use axcenity_core::{ClassName, Value, Vector3};
use axcenity_render::glam::Vec3;

use super::intersections::IntersectionAction;
use super::*;

fn enum_value(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A paved road through `points` (X, Z), `width` wide.
fn road(app: &mut EditorApp, points: &[(f32, f32)], width: f64) -> InstanceId {
    let workspace = app.world.workspace();
    let spline = app.world.create(ClassName::Spline).unwrap();
    app.world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, z) in points {
        let point = app.world.create(ClassName::SplinePoint).unwrap();
        app.world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, z)))
            .unwrap();
        app.world.set_parent(point, Some(spline)).unwrap();
    }
    let path = app.world.create(ClassName::TerrainPath).unwrap();
    app.world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in [
        ("Width", Value::Number(width)),
        ("Surface", enum_value("TerrainPathSurface", "Asphalt")),
        ("CenterLine", enum_value("TerrainPathLine", "DoubleSolid")),
    ] {
        app.world.set_property(path, name, value).unwrap();
    }
    path
}

/// An avenue along X with two streets coming into it from +Z, at X 0
/// and X 100.
fn two_tees() -> (EditorApp, InstanceId, InstanceId, InstanceId) {
    let mut app = EditorApp::new(None);
    let avenue = road(&mut app, &[(-200.0, 0.0), (200.0, 0.0)], 30.0);
    let first = road(&mut app, &[(0.0, 100.0), (0.0, 0.0)], 20.0);
    let second = road(&mut app, &[(100.0, 100.0), (100.0, 0.0)], 20.0);
    app.history.seal();
    (app, avenue, first, second)
}

fn click(app: &mut EditorApp, part: InstanceId, x: f32, z: f32) -> bool {
    let clicked = crate::viewport::Clicked {
        part: Some(part),
        plant: None,
        scattered: None,
        modifiers: egui::Modifiers::default(),
        keep_group: false,
        at: Some(Vec3::new(x, 0.0, z)),
    };
    app.junction_clicked(&clicked)
}

fn intersections(app: &EditorApp) -> Vec<InstanceId> {
    app.world.all_below(app.world.workspace(), |class| {
        class == ClassName::Intersection
    })
}

fn item_of(app: &EditorApp, id: InstanceId, name: &str) -> String {
    match app.world.get(id).unwrap().property(name) {
        Some(Value::EnumItem(item)) => item.item.clone(),
        other => format!("{other:?}"),
    }
}

#[test]
fn a_click_on_a_junction_picks_it_and_the_first_change_makes_its_intersection_in_one_step() {
    let (mut app, avenue, first, _) = two_tees();
    assert!(click(&mut app, first, 2.0, 3.0));
    assert!(app.selection.is_empty());
    let junction = app.shown_junction().expect("the junction is picked");
    assert!(junction.roads.contains(&first) && junction.roads.contains(&avenue));
    assert!(intersections(&app).is_empty(), "picking changes nothing");

    app.intersection_action(
        &junction,
        IntersectionAction::Set("StopLines", enum_value("IntersectionChoice", "Off")),
    );
    let made = intersections(&app);
    assert_eq!(made.len(), 1);
    let id = made[0];
    // Inside the biggest road, at the junction, and selected.
    assert_eq!(app.world.get(id).unwrap().parent(), Some(avenue));
    assert_eq!(item_of(&app, id, "StopLines"), "Off");
    assert_eq!(app.selected, Some(id));
    // Clicking the junction again selects it.
    app.select_from_viewport(None);
    assert!(click(&mut app, avenue, -1.0, 1.0));
    assert_eq!(app.selected, Some(id));
    // One undo takes it away again.
    app.undo();
    assert!(intersections(&app).is_empty());
}

#[test]
fn a_click_on_a_road_away_from_its_junctions_selects_the_road() {
    let (mut app, _, first, _) = two_tees();
    assert!(!click(&mut app, first, 0.0, 60.0));
    assert!(app.picked_junction.is_none());
}

#[test]
fn reset_puts_a_junction_back_and_paste_carries_its_settings_to_another() {
    let (mut app, _, first, second) = two_tees();
    assert!(click(&mut app, first, 0.0, 2.0));
    let one = app.shown_junction().unwrap();
    app.intersection_action(
        &one,
        IntersectionAction::Set("Control", enum_value("IntersectionControl", "AllWayStop")),
    );
    let one = app.shown_junction().unwrap();
    app.intersection_action(
        &one,
        IntersectionAction::Set("MainRoad", Value::Instance(Some(first))),
    );
    let one = app.shown_junction().unwrap();
    app.intersection_action(&one, IntersectionAction::Copy);

    assert!(click(&mut app, second, 100.0, 2.0));
    let two = app.shown_junction().unwrap();
    app.intersection_action(&two, IntersectionAction::Paste);
    let pasted = app.selected.unwrap();
    assert_eq!(item_of(&app, pasted, "Control"), "AllWayStop");
    // The first junction's road isn't at this one.
    assert_eq!(
        app.world.get(pasted).unwrap().property("MainRoad"),
        Some(&Value::Instance(None))
    );
    assert_eq!(intersections(&app).len(), 2);

    // Reset the first: gone, and its junction picked as it was.
    assert!(click(&mut app, first, 0.0, 2.0));
    let one = app.shown_junction().unwrap();
    assert!(one.intersection.is_some());
    app.intersection_action(&one, IntersectionAction::Reset);
    assert_eq!(intersections(&app), vec![pasted]);
    assert!(
        app.shown_junction()
            .is_some_and(|j| j.intersection.is_none())
    );
    app.undo();
    assert_eq!(intersections(&app).len(), 2);
}

#[test]
fn the_intersection_card_shows_first_in_the_roads_panel_and_in_properties() {
    let (mut app, _, first, _) = two_tees();
    assert!(click(&mut app, first, 0.0, 2.0));
    let texts = |app: &mut EditorApp, properties: bool| -> Vec<String> {
        let ctx = crate::theme::test_context();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(260.0, 2000.0),
            )),
            ..egui::RawInput::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                if properties {
                    app.properties_pane(ui);
                } else {
                    app.road_pane(ui);
                }
            });
        });
        output
            .shapes
            .into_iter()
            .filter_map(|clipped| match clipped.shape {
                egui::Shape::Text(shape) => Some(shape.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    };
    for properties in [false, true] {
        let shown = texts(&mut app, properties);
        for wanted in [
            "Intersection",
            "Crosswalks",
            "Stop lines",
            "Signs or signals",
        ] {
            assert!(
                shown.iter().any(|t| t.eq_ignore_ascii_case(wanted)),
                "{wanted}: {shown:?}"
            );
        }
        assert!(shown.iter().any(|t| t == "More options"), "{shown:?}");
    }
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        for (properties, name) in [(false, "roads"), (true, "properties")] {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(&folder).join(format!("intersection-card-{name}.png")),
                egui::vec2(260.0, 520.0),
                vec![Vec::new(); 3],
                |ui| {
                    ui.ctx().set_pixels_per_point(2.0);
                    egui::CentralPanel::default().show(ui, |ui| {
                        if properties {
                            app.properties_pane(ui);
                        } else {
                            app.road_pane(ui);
                        }
                    });
                },
            );
        }
    }
}

#[test]
fn dragging_a_corner_handle_sizes_the_junctions_corners_in_one_undo_step() {
    let (mut app, _, first, _) = two_tees();
    assert!(click(&mut app, first, 2.0, 3.0));
    let before = app.shown_junction().unwrap();
    let handles = app.junction_corner_handles();
    assert_eq!(handles.len(), 2, "one on each corner of the T");
    let handle = &handles[0];
    let corner = before.corners[handle.id as usize].clone();
    let axis = handle.axis.unwrap();
    // Drag it 4 units in, towards the corner's centre, in two moves.
    let moved = |step: f32, ended: bool| crate::viewport::HandleMove {
        plugin: super::intersections::CORNER_HANDLES,
        id: handle.id,
        position: Vector3::new(
            handle.position.x + axis.x * step,
            handle.position.y,
            handle.position.z + axis.z * step,
        ),
        ended,
    };
    app.drag_junction_corner(moved(2.0, false));
    app.drag_junction_corner(moved(4.0, false));
    app.drag_junction_corner(moved(4.0, true));
    let made = intersections(&app);
    assert_eq!(made.len(), 1);
    assert_eq!(app.selected, Some(made[0]));
    let radius = match app.world.get(made[0]).unwrap().property("CornerRadius") {
        Some(Value::Number(radius)) => *radius,
        other => panic!("CornerRadius {other:?}"),
    };
    let k = corner.point.distance(corner.center) / corner.radius;
    let wanted = corner.radius + 4.0 / (k - 1.0);
    assert!(
        radius > corner.radius + 1.0,
        "{radius} from {}",
        corner.radius
    );
    assert!((radius - wanted).abs() <= 0.26, "{radius} vs {wanted}");
    // Both corners of the junction take it.
    let after = app.shown_junction().unwrap();
    for c in &after.corners {
        assert!((c.radius - radius).abs() < 0.5, "{} vs {radius}", c.radius);
    }
    // One undo puts the corners back.
    app.undo();
    assert!(intersections(&app).is_empty());
}
