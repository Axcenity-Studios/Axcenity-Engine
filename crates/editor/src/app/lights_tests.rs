//! Placing, attaching and adjusting lights (`lights.rs`).

use axcenity_core::{ClassName, InstanceId, PartType, Value, Vector3};
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::super::EditorApp;
use super::super::tests::{example, inserted, property};
use crate::gizmo::Tool;
use crate::tree::Insertable;
use crate::viewport::{LightDrop, LightEdit};

fn app() -> EditorApp {
    let mut app = EditorApp::new(Some(&example("touched")));
    app.selection.clear();
    app.selected = None;
    app
}

fn marker(app: &EditorApp, id: InstanceId) -> axcenity_scene::LightMarker {
    axcenity_scene::light_markers(&app.world)
        .into_iter()
        .find(|marker| marker.id == id)
        .unwrap()
}

fn vector(app: &EditorApp, id: InstanceId, name: &str) -> Vec3 {
    let v = property(app, id, name).as_vector3().unwrap();
    Vec3::new(v.x, v.y, v.z)
}

fn block(app: &mut EditorApp, at: Vector3) -> InstanceId {
    let part = inserted(app, Insertable::Part(PartType::Block), None);
    app.world
        .set_property(part, "Position", Value::Vector3(at))
        .unwrap();
    app.world
        .set_property(part, "Anchored", Value::Bool(true))
        .unwrap();
    part
}

#[test]
fn the_lighting_menu_places_a_light_on_its_own_where_the_scene_is_clicked() {
    let mut app = app();
    // A part is selected, but a placed light stands on its own.
    let part = block(&mut app, Vector3::new(0.0, 0.5, 0.0));
    app.select_from_viewport(Some(part));
    app.pick_light_to_place(ClassName::SpotLight);
    assert_eq!(app.tool, Tool::Lighting);
    let lights_before = app.world.descendants(app.world.workspace()).len();
    // Clicked on a wall facing +X.
    app.place_light(LightDrop {
        point: Vec3::new(4.0, 2.0, 1.0),
        normal: Some(Vec3::X),
    });
    assert_eq!(
        app.world.descendants(app.world.workspace()).len(),
        lights_before + 1
    );
    let light = app.selected.unwrap();
    let instance = app.world.get(light).unwrap();
    assert_eq!(instance.class(), ClassName::SpotLight);
    assert_eq!(instance.parent(), Some(app.world.workspace()));
    let shown = marker(&app, light);
    assert!(
        shown.position.abs_diff_eq(Vec3::new(4.1, 2.0, 1.0), 1e-3),
        "{}",
        shown.position
    );
    let (beam, _) = shown.cone.unwrap();
    assert!(
        beam.abs_diff_eq(Vec3::X, 1e-3),
        "shines out of the wall: {beam}"
    );
    // The tool stays on for the next one (Escape puts it down).
    assert_eq!(app.tool, Tool::Lighting);
    app.pick_light_to_place(ClassName::PointLight);
    app.place_light(LightDrop {
        point: Vec3::new(0.0, 0.0, 8.0),
        normal: Some(Vec3::Y),
    });
    assert_eq!(app.tool, Tool::Lighting);
    let bulb = app.selected.unwrap();
    assert_eq!(vector(&app, bulb, "Position"), Vec3::new(0.0, 3.0, 8.0));
    // Each is one undo step.
    app.undo();
    assert!(app.world.get(bulb).and_then(|b| b.parent()).is_none());
    app.undo();
    assert!(app.world.get(light).and_then(|l| l.parent()).is_none());
}

#[test]
fn a_light_dragged_onto_a_part_keeps_its_place_and_moves_with_the_part() {
    let mut app = app();
    let car = block(&mut app, Vector3::new(10.0, 1.0, 0.0));
    let light = inserted(&mut app, Insertable::PointLight, None);
    app.world
        .set_property(
            light,
            "Position",
            Value::Vector3(Vector3::new(11.0, 3.0, -2.0)),
        )
        .unwrap();
    let before = marker(&app, light).position;
    assert!(app.move_into(light, car));
    assert_eq!(app.world.get(light).unwrap().parent(), Some(car));
    assert_eq!(property(&app, light, "SitsOnPart"), Value::Bool(false));
    let after = marker(&app, light);
    assert!(
        after.position.distance(before) < 1e-3,
        "{} vs {before}",
        after.position
    );
    assert!(after.offset && after.part == Some(car));
    // Its Position is now its offset on the car.
    assert!(vector(&app, light, "Position").abs_diff_eq(Vec3::new(1.0, 2.0, -2.0), 1e-3));
    // The car moves: the light goes with it.
    app.world
        .set_property(car, "Position", Value::Vector3(Vector3::new(0.0, 1.0, 0.0)))
        .unwrap();
    assert!(
        marker(&app, light)
            .position
            .abs_diff_eq(Vec3::new(1.0, 3.0, -2.0), 1e-3)
    );
    // Taken back off, it stands free where it is.
    assert!(app.detach_light(light));
    assert_eq!(
        app.world.get(light).unwrap().parent(),
        Some(app.world.workspace())
    );
    assert!(vector(&app, light, "Position").abs_diff_eq(Vec3::new(1.0, 3.0, -2.0), 1e-3));
    // Each was one step.
    app.undo();
    assert_eq!(app.world.get(light).unwrap().parent(), Some(car));
}

#[test]
fn attach_puts_a_light_on_the_part_it_is_nearest() {
    let mut app = app();
    let near = block(&mut app, Vector3::new(0.0, 0.5, 0.0));
    let _far = block(&mut app, Vector3::new(12.0, 0.5, 0.0));
    let light = inserted(&mut app, Insertable::RectLight, None);
    app.world
        .set_property(
            light,
            "Position",
            Value::Vector3(Vector3::new(1.5, 2.0, 0.0)),
        )
        .unwrap();
    assert_eq!(app.nearest_part(light), Some(near));
    assert!(app.attach_light(light, near));
    assert_eq!(app.world.get(light).unwrap().parent(), Some(near));
    // A light out in the open has nothing to go on.
    let lonely = inserted(&mut app, Insertable::PointLight, None);
    app.world
        .set_property(
            lonely,
            "Position",
            Value::Vector3(Vector3::new(500.0, 50.0, 500.0)),
        )
        .unwrap();
    assert_eq!(app.nearest_part(lonely), None);
}

#[test]
fn a_light_handle_drag_is_one_undo_step() {
    let mut app = app();
    let light = inserted(&mut app, Insertable::SpotLight, None);
    for (value, ended) in [(40.0, false), (45.0, false), (50.0, true)] {
        app.drag_light_handle(LightEdit {
            id: light,
            property: "Range",
            value,
            ended,
        });
    }
    assert_eq!(property(&app, light, "Range"), Value::Number(50.0));
    app.undo();
    assert_eq!(property(&app, light, "Range"), Value::Number(32.0));
}

#[test]
fn the_bar_is_for_the_selected_light_or_the_one_light_in_a_selected_part() {
    let mut app = app();
    let lamp = block(&mut app, Vector3::new(0.0, 0.5, 0.0));
    let bulb = inserted(&mut app, Insertable::PointLight, Some(lamp));
    app.select_from_viewport(Some(lamp));
    assert_eq!(app.bar_light(), Some(bulb));
    app.select_from_viewport(Some(bulb));
    assert_eq!(app.bar_light(), Some(bulb));
    let _second = inserted(&mut app, Insertable::SpotLight, Some(lamp));
    app.select_from_viewport(Some(lamp));
    assert_eq!(app.bar_light(), None, "two lights: pick one");
}

/// The texts one frame of `draw` paints.
fn drawn(ctx: &egui::Context, mut draw: impl FnMut(&egui::Ui)) -> Vec<String> {
    fn texts_in(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(all) => all.iter().for_each(|s| texts_in(s, out)),
            _ => {}
        }
    }
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 720.0),
        )),
        ..Default::default()
    };
    let out = crate::theme::run(ctx, input, |ui| draw(ui));
    let mut texts = Vec::new();
    for clipped in &out.shapes {
        texts_in(&clipped.shape, &mut texts);
    }
    texts
}

#[test]
fn the_bar_shows_only_while_properties_does_not() {
    let mut app = app();
    let bulb = inserted(&mut app, Insertable::PointLight, None);
    app.select_from_viewport(Some(bulb));
    let ctx = crate::theme::test_context();
    // Two frames: an Area's first is a sizing pass, drawn invisibly.
    let bar = |app: &mut EditorApp, properties: bool| {
        (0..2).fold(Vec::new(), |_, _| {
            drawn(&ctx, |ui| {
                if properties {
                    app.properties_drawn = ui.ctx().cumulative_pass_nr();
                }
                app.light_bar(ui.ctx(), ui.max_rect());
            })
        })
    };
    let hidden = bar(&mut app, false);
    assert!(hidden.iter().any(|t| t == "Temperature"), "{hidden:?}");
    let shown = bar(&mut app, true);
    assert!(
        !shown.iter().any(|t| t == "Temperature"),
        "Properties has the same rows: {shown:?}"
    );
}

#[test]
fn point_at_here_turns_a_spot_light_to_shine_on_the_spot_in_one_undo_step() {
    let mut app = app();
    app.pick_light_to_place(ClassName::SpotLight);
    // On the floor: 3 up, shining straight down, but turned on its own.
    app.place_light(LightDrop {
        point: Vec3::new(0.0, 0.0, 0.0),
        normal: Some(Vec3::Y),
    });
    let light = app.selected.unwrap();
    app.world
        .set_property(
            light,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        )
        .unwrap();
    let target = Vec3::new(4.0, 0.0, 0.0);
    app.aim_light(crate::viewport::LightAim { id: light, target });
    let shown = marker(&app, light);
    let (beam, _) = shown.cone.unwrap();
    let wanted = (target - shown.position).normalize();
    assert!(beam.abs_diff_eq(wanted, 1e-3), "{beam} not {wanted}");
    app.undo();
    let (beam, _) = marker(&app, light).cone.unwrap();
    assert!(beam.abs_diff_eq(Vec3::NEG_Y, 1e-3), "{beam}");
    // In a part, the way is in the part's frame.
    let part = block(&mut app, Vector3::new(10.0, 4.0, 0.0));
    app.world
        .set_property(
            part,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 0.0, 90.0)),
        )
        .unwrap();
    let held = inserted(&mut app, Insertable::SpotLight, Some(part));
    let target = Vec3::new(10.0, 0.0, 6.0);
    app.aim_light(crate::viewport::LightAim { id: held, target });
    let shown = marker(&app, held);
    let (beam, _) = shown.cone.unwrap();
    let wanted = (target - shown.position).normalize();
    assert!(beam.abs_diff_eq(wanted, 1e-2), "{beam} not {wanted}");
}

/// Pictures of each light placed on its own and selected: its gizmo and
/// handles as the Scene view draws them, one handle hovered so its number
/// shows, and the quick bar. Ignored, since it needs a GPU (lavapipe is
/// enough). The scene itself isn't drawn: a software GPU hasn't the
/// memory for its renderer beside the editor's.
///
/// `AXCENITY_SNAPSHOTS=<folder> cargo test -p axcenity-editor --bin axcenity-editor light_pictures -- --ignored`
#[test]
#[ignore]
fn light_pictures() {
    use eframe::egui;
    let Ok(out) = std::env::var("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let shots = [
        // Its name, class, the camera's place from the light, the handle
        // hovered and its temperature.
        (
            "point",
            ClassName::PointLight,
            Vec3::new(20.0, 14.0, -34.0),
            "Range",
            3200.0,
        ),
        (
            "spot",
            ClassName::SpotLight,
            Vec3::new(8.0, 3.0, -14.0),
            "Angle",
            6500.0,
        ),
        (
            "spot-inner",
            ClassName::SpotLight,
            Vec3::new(8.0, 3.0, -14.0),
            "ConeSoftness",
            6500.0,
        ),
        (
            "rect",
            ClassName::RectLight,
            Vec3::new(9.0, 5.0, -15.0),
            "Width",
            5000.0,
        ),
    ];
    for (name, class, from, hovered, kelvin) in shots {
        let mut app = app();
        app.pick_light_to_place(class);
        // Clicked on the floor: it goes 3 units up, shining down.
        app.place_light(LightDrop {
            point: Vec3::ZERO,
            normal: Some(Vec3::Y),
        });
        let light = app.selected.expect("the placed light is selected");
        app.world
            .set_property(light, "Temperature", Value::Number(kelvin))
            .unwrap();
        if class != ClassName::PointLight {
            app.world
                .set_property(light, "Range", Value::Number(5.0))
                .unwrap();
        }
        let light_at = marker(&app, light).position;
        app.viewport
            .look_at(light_at + from, light_at - Vec3::Y * 1.0);
        axcenity_editor_kit::snapshot::snapshot(
            &out.join(format!("light-{name}.png")),
            egui::vec2(1200.0, 720.0),
            vec![Vec::new(); 2],
            |ui| {
                let rect = ui.max_rect();
                let selection = app.selection.clone();
                app.viewport
                    .paint_light_overlays(ui, rect, &app.world, &selection, Some(hovered));
                app.light_bar(ui.ctx(), rect);
            },
        );
    }
}
