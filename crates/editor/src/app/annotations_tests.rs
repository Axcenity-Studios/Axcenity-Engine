use super::*;

fn part_at(app: &mut EditorApp, position: Vec3, size: Vec3) -> InstanceId {
    let part = app.world.create(ClassName::Part).unwrap();
    let v = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
    app.world
        .set_property(part, "Position", v(position))
        .unwrap();
    app.world.set_property(part, "Size", v(size)).unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

#[test]
fn a_pin_about_the_selection_stands_above_it_in_the_annotations_folder_as_one_step() {
    let mut app = EditorApp::new(None);
    app.history.seal();
    let crate_part = part_at(&mut app, Vec3::new(2.0, 1.0, 0.0), Vec3::new(2.0, 2.0, 2.0));
    app.selected = Some(crate_part);
    let steps = app.history.step_numbers().0.len();
    let pin = app.add_pin().unwrap();
    let instance = app.world.get(pin).unwrap();
    assert_eq!(instance.class(), ClassName::Annotation);
    assert_eq!(
        instance.property("Adornee"),
        Some(&Value::Instance(Some(crate_part)))
    );
    let Some(Value::Vector3(at)) = instance.property("Position") else {
        panic!("a pin has a Position");
    };
    // The box's top is at 2: the pin half a unit above it, over its middle.
    assert_eq!((at.x, at.y, at.z), (2.0, 2.5, 0.0));
    assert!(
        instance
            .property("Created")
            .and_then(Value::as_str)
            .is_some_and(|created| created.ends_with('Z') && created.len() == 20)
    );
    let folder = instance.parent().unwrap();
    assert_eq!(app.world.get(folder).unwrap().name(), FOLDER);
    assert_eq!(app.selected, Some(pin));
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    // A second pin goes into the same folder.
    let second = app.add_pin().unwrap();
    assert_eq!(app.world.get(second).unwrap().parent(), Some(folder));
}

#[test]
fn a_measured_path_is_kept_as_one_dimension_a_segment_and_a_closed_one_closes() {
    let mut app = EditorApp::new(None);
    app.history.seal();
    assert_eq!(app.keep_dimensions(), 0, "nothing measured");
    app.measure_tool = Some(measure::MeasureTool::default());
    let tool = app.measure_tool.as_mut().unwrap();
    for point in [
        Vec3::ZERO,
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::new(4.0, 0.0, 3.0),
    ] {
        tool.points.push(point);
    }
    assert_eq!(app.keep_dimensions(), 2);
    let lines = axcenity_core::annotations::lines(&app.world);
    assert_eq!(lines.len(), 2);
    assert!((lines[0].length() - 4.0).abs() < 1e-6);
    assert!((lines[1].length() - 3.0).abs() < 1e-6);
    app.measure_tool.as_mut().unwrap().closed = true;
    assert_eq!(app.keep_dimensions(), 3, "the closing segment too");
}
