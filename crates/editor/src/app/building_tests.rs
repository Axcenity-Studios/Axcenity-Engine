//! Procedural worlds PW6 in the editor: Insert a Building standing free or
//! in a Spline, and Bake it, one undo step.

use axcenity_core::{ClassName, Value, Vector3};

use super::tests::inserted;
use super::*;
use crate::properties::Edit;

#[test]
fn an_inserted_building_stands_in_front_of_the_camera_and_bakes_into_a_model() {
    let mut app = EditorApp::new(None);
    let building = inserted(&mut app, Insertable::BuildingGenerator, None);
    let instance = app.world.get(building).unwrap();
    assert_eq!(instance.class(), ClassName::BuildingGenerator);
    assert_eq!(instance.name(), "Building");
    assert_eq!(instance.parent(), Some(app.world.workspace()));
    let made = instance.children().to_vec();
    assert!(made.len() > 30, "{}", made.len());
    // What it made isn't an edit: Insert is the only undo step.
    assert_eq!(app.history.undo_label(), Some("Insert Building"));
    app.history.seal();
    // The handles move its footprint box, not the parts it made.
    let handled = crate::viewport::movable_parts(&app.world, &[building], Some(building));
    assert_eq!(handled.len(), 1);
    assert_eq!(handled[0].0, building);
    assert_eq!(handled[0].1.size.x, 24.0);

    app.apply(building, Edit::BakeSpline);
    assert!(app.world.get(building).is_none());
    let model = app.selected.unwrap();
    let baked = app.world.get(model).unwrap();
    assert_eq!(baked.class(), ClassName::Model);
    assert_eq!(baked.name(), "Building");
    assert_eq!(baked.parent(), Some(app.world.workspace()));
    assert_eq!(baked.children(), made.as_slice());
    assert_eq!(app.history.undo_label(), Some("Bake Building"));
    app.undo();
    app.generate_frame();
    let back = app.world.get(building).unwrap();
    assert_eq!(back.children().len(), made.len());
}

#[test]
fn quick_building_steps_the_camera_back_to_see_the_whole_building() {
    use axcenity_render::glam::Vec3;
    let mut app = EditorApp::new(None);
    // Close over the ground, where the building lands round the camera.
    app.viewport
        .look_at(Vec3::new(0.0, 4.0, 6.0), Vec3::new(0.0, 0.0, 0.0));
    let building = inserted(&mut app, Insertable::BuildingGenerator, None);
    let at = app
        .world
        .get(building)
        .unwrap()
        .property("Position")
        .cloned();
    let Some(Value::Vector3(at)) = at else {
        panic!("{at:?}");
    };
    let at = Vec3::new(at.x, at.y, at.z);
    // Two 10-unit floors and a 6-unit roof on a 24 by 16 foundation.
    let radius = 0.5 * Vec3::new(24.0, 26.0, 16.0).length();
    let camera = app.viewport.fly_camera().position;
    assert!(camera.distance(at) > radius * 1.5, "{camera} {at}");
    // And it looks at it.
    let toward = (at - camera).normalize();
    assert!(app.viewport.fly_camera().forward().dot(toward) > 0.9);
}

#[test]
fn quick_building_lands_beside_a_road_the_view_is_on_not_over_it() {
    use axcenity_render::glam::Vec3;
    let mut app = EditorApp::new(None);
    // A baseplate with an 8-unit road strip on it running away from the
    // camera, right where it looks.
    let workspace = app.world.workspace();
    for (position, size) in [
        (
            Vector3::new(0.0, -0.5, 0.0),
            Vector3::new(512.0, 1.0, 512.0),
        ),
        (Vector3::new(0.0, 0.5, 0.0), Vector3::new(8.0, 1.0, 300.0)),
    ] {
        let part = app.world.create(ClassName::Part).unwrap();
        for (name, value) in [("Position", position), ("Size", size)] {
            app.world
                .set_property(part, name, Value::Vector3(value))
                .unwrap();
        }
        app.world
            .set_property(part, "Anchored", Value::Bool(true))
            .unwrap();
        app.world.set_parent(part, Some(workspace)).unwrap();
    }
    app.viewport
        .look_at(Vec3::new(0.0, 60.0, 80.0), Vec3::new(0.0, 0.0, 0.0));
    let building = inserted(&mut app, Insertable::BuildingGenerator, None);
    let Some(Value::Vector3(at)) = app.world.get(building).unwrap().property("Position") else {
        panic!("no Position");
    };
    // Its 24-unit-wide footprint clear of the road's 8, both sides.
    assert!(at.x.abs() >= 4.0 + 12.0, "over the road: {at:?}");
    assert!(at.x.abs() < 60.0 && at.z.abs() < 60.0, "far off: {at:?}");
}

#[test]
fn a_building_inserted_in_a_selected_spline_uses_its_points_as_corners() {
    let mut app = EditorApp::new(None);
    let spline = inserted(&mut app, Insertable::Spline, None);
    // A third point makes a triangle of the two it starts with.
    let points = crate::splines::points(&app.world, spline);
    let first = app
        .world
        .get(points[0])
        .unwrap()
        .property("Position")
        .cloned();
    let Some(Value::Vector3(first)) = first else {
        panic!("a point has a Position");
    };
    let third = splines::new_point(
        &mut app.world,
        spline,
        Vector3::new(first.x + 8.0, first.y, first.z + 20.0),
    );
    app.world.set_parent(third, Some(spline)).unwrap();
    let building = inserted(&mut app, Insertable::BuildingGenerator, Some(spline));
    assert_eq!(app.world.get(building).unwrap().parent(), Some(spline));
    let made = app.world.get(building).unwrap().children().to_vec();
    assert!(!made.is_empty());
    // A triangle's slabs are wedges.
    let wedges = made
        .iter()
        .filter(|&&id| {
            app.world.get(id).unwrap().property("Shape")
                == Some(&Value::PartType(axcenity_core::PartType::Wedge))
        })
        .count();
    assert!(wedges >= 6, "{wedges}");
}

#[test]
fn an_inserted_road_sign_stands_in_front_of_the_camera_facing_it() {
    let mut app = EditorApp::new(None);
    let sign = inserted(&mut app, Insertable::RoadSign, None);
    let instance = app.world.get(sign).unwrap();
    assert_eq!(instance.class(), ClassName::RoadSign);
    assert_eq!(app.history.undo_label(), Some("Insert RoadSign"));
    // Its one model, made, not saved.
    let made = instance.children().to_vec();
    assert_eq!(made.len(), 1);
    assert_eq!(app.world.get(made[0]).unwrap().name(), "Sign");
    // Its front (-Z turned by its Orientation) looks toward the camera.
    let v = |name| {
        let v = instance.property(name).unwrap().as_vector3().unwrap();
        axcenity_render::glam::Vec3::new(v.x, v.y, v.z)
    };
    let turn = axcenity_procedural::rotation_from_orientation(v("Orientation"));
    let front = turn * -axcenity_render::glam::Vec3::Z;
    let toward = app.viewport.render_camera().position - v("Position");
    let flat = |v: axcenity_render::glam::Vec3| v.with_y(0.0).normalize();
    assert!(flat(front).dot(flat(toward)) > 0.99, "{front} {toward}");
    // Nothing to bake: it's made on every device.
    app.apply(sign, Edit::BakeSpline);
    assert!(app.world.get(sign).is_some());
}

#[test]
fn an_inserted_traffic_signal_stands_on_the_ground_its_lamps_lit() {
    let mut app = EditorApp::new(None);
    let spot = app.viewport.spawn_spot(&app.world);
    let signal = inserted(&mut app, Insertable::TrafficSignal, None);
    let instance = app.world.get(signal).unwrap();
    assert_eq!(instance.class(), ClassName::TrafficSignal);
    assert_eq!(app.history.undo_label(), Some("Insert TrafficSignal"));
    // Its foot where the view looks (to the grid), not lifted.
    let at = instance.property("Position").unwrap().as_vector3().unwrap();
    assert!((at.y - spot.point.y).abs() < 0.51, "{at:?} {spot:?}");
    // Its signal and a lamp of each colour in each of three heads, one
    // lamp of each head lit, while editing too.
    let made = instance.children().to_vec();
    assert_eq!(made.len(), 1 + 9);
    let lit = made
        .iter()
        .filter(|&&id| {
            app.world
                .get(id)
                .and_then(|p| p.property("MeshId"))
                .and_then(Value::as_str)
                .is_some_and(|mesh| mesh.ends_with("-lit.glb"))
        })
        .count();
    assert_eq!(lit, 3);
    // Editing leaves its Light as set (it's saved).
    assert_eq!(
        instance.property("Light"),
        ClassName::TrafficSignal
            .default_properties()
            .iter()
            .find(|(name, _)| *name == "Light")
            .map(|(_, value)| value)
    );
    app.apply(signal, Edit::BakeSpline);
    assert!(app.world.get(signal).is_some());
}

#[test]
fn a_pedestrian_signal_inserted_with_a_traffic_signal_selected_follows_it() {
    let mut app = EditorApp::new(None);
    let signal = inserted(&mut app, Insertable::TrafficSignal, None);
    app.selected = Some(signal);
    let walk = inserted(&mut app, Insertable::PedestrianSignal, None);
    let instance = app.world.get(walk).unwrap();
    assert_eq!(instance.class(), ClassName::PedestrianSignal);
    assert_eq!(
        instance.property("Signal"),
        Some(&Value::Instance(Some(signal)))
    );
    let names: Vec<&str> = instance
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name())
        .collect();
    assert_eq!(
        names,
        ["Signal", "SymbolLamp", "CountdownLamp", "PushButton"]
    );
}

#[test]
fn an_inserted_signal_cabinet_faces_the_camera_and_cant_be_baked() {
    let mut app = EditorApp::new(None);
    let cabinet = inserted(&mut app, Insertable::SignalCabinet, None);
    let instance = app.world.get(cabinet).unwrap();
    assert_eq!(instance.class(), ClassName::SignalCabinet);
    let names: Vec<&str> = instance
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name())
        .collect();
    assert_eq!(names, ["Cabinet"]);
    // Its door (-Z) toward the camera.
    let v = |name: &str| {
        let v = instance.property(name).and_then(Value::as_vector3).unwrap();
        axcenity_render::glam::Vec3::new(v.x, v.y, v.z)
    };
    let turn = axcenity_procedural::rotation_from_orientation(v("Orientation"));
    let front = turn * -axcenity_render::glam::Vec3::Z;
    let toward = app.viewport.render_camera().position - v("Position");
    let flat = |v: axcenity_render::glam::Vec3| v.with_y(0.0).normalize();
    assert!(flat(front).dot(flat(toward)) > 0.99, "{front} {toward}");
    // Nothing to bake: it's made on every device.
    app.apply(cabinet, Edit::BakeSpline);
    assert_eq!(app.world.get(cabinet).unwrap().children().len(), 1);
}

#[test]
fn an_inserted_work_zone_device_is_a_cone_facing_the_camera() {
    let mut app = EditorApp::new(None);
    let cone = inserted(&mut app, Insertable::WorkZoneDevice, None);
    let instance = app.world.get(cone).unwrap();
    assert_eq!(instance.class(), ClassName::WorkZoneDevice);
    let names: Vec<&str> = instance
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name())
        .collect();
    assert_eq!(names, ["Device"]);
    let v = |name: &str| {
        let v = instance.property(name).and_then(Value::as_vector3).unwrap();
        axcenity_render::glam::Vec3::new(v.x, v.y, v.z)
    };
    let turn = axcenity_procedural::rotation_from_orientation(v("Orientation"));
    let front = turn * -axcenity_render::glam::Vec3::Z;
    let toward = app.viewport.render_camera().position - v("Position");
    let flat = |v: axcenity_render::glam::Vec3| v.with_y(0.0).normalize();
    assert!(flat(front).dot(flat(toward)) > 0.99, "{front} {toward}");
    app.apply(cone, Edit::BakeSpline);
    assert_eq!(app.world.get(cone).unwrap().children().len(), 1);
}
