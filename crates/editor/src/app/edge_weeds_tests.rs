use axcenity_render::glam::Vec3;

use super::*;
use crate::app::tests::{copy_of_example, with_big_stack};

fn wall(app: &mut EditorApp) -> InstanceId {
    let part = app.world.create(ClassName::Part).unwrap();
    let v = |x: f32, y: f32, z: f32| Value::Vector3(Vector3::new(x, y, z));
    app.world
        .set_property(part, "Position", v(0.0, 4.0, 0.0))
        .unwrap();
    app.world
        .set_property(part, "Size", v(12.0, 8.0, 0.6))
        .unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

fn weeds(app: &EditorApp) -> Vec<InstanceId> {
    let root = app.world.root();
    app.world
        .descendants(root)
        .into_iter()
        .filter(|id| {
            app.world
                .get(*id)
                .and_then(|i| i.property("MeshId"))
                .and_then(Value::as_str)
                .is_some_and(|mesh| WEEDS.iter().any(|w| w.model == mesh))
        })
        .collect()
}

/// The box round a model file's full object (not its `_LOD` copies), in
/// its own units, from the glTF's position bounds.
fn glb_box(bytes: &[u8]) -> (Vec3, Vec3) {
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + length]).unwrap();
    let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for mesh in json["meshes"].as_array().unwrap() {
        if mesh["name"].as_str().unwrap().contains("_LOD") {
            continue;
        }
        for primitive in mesh["primitives"].as_array().unwrap() {
            let accessor =
                &json["accessors"][primitive["attributes"]["POSITION"].as_u64().unwrap() as usize];
            let v = |key: &str| {
                let a = accessor[key].as_array().unwrap();
                Vec3::new(
                    a[0].as_f64().unwrap() as f32,
                    a[1].as_f64().unwrap() as f32,
                    a[2].as_f64().unwrap() as f32,
                )
            };
            low = low.min(v("min"));
            high = high.max(v("max"));
        }
    }
    (low, high)
}

#[test]
fn each_weeds_box_is_its_models_own() {
    for weed in WEEDS.iter().chain([&axcenity_procedural::edge_weeds::JOINT_GRASS]) {
        let (_, bytes) = super::super::terrain::plants::built_in_plant(weed.model)
            .unwrap_or_else(|| panic!("{} isn't a built-in plant", weed.model));
        let (low, high) = glb_box(bytes);
        assert!(
            (low - weed.min).abs().max_element() < 2e-3
                && (high - weed.max).abs().max_element() < 2e-3,
            "{}: the model's box is {low} to {high}, edge_weeds has {} to {}",
            weed.name,
            weed.min,
            weed.max
        );
    }
}

#[test]
fn weeds_go_along_the_foot_of_the_selected_wall_in_one_undo_step() {
    with_big_stack(|| {
        let folder = copy_of_example("touched", "edge-weeds");
        let mut app = EditorApp::new(Some(&folder));
        app.history.seal();
        let wall = wall(&mut app);
        app.history.seal();
        // Nothing selected: nothing grows.
        app.grow_edge_weeds(Amount::Weedy);
        assert!(weeds(&app).is_empty());

        app.selected = Some(wall);
        app.grow_edge_weeds(Amount::Weedy);
        let first = weeds(&app);
        assert!(first.len() >= 8, "{} weeds", first.len());
        let group = app.world.get(first[0]).and_then(|p| p.parent()).unwrap();
        let model = app.world.get(group).unwrap();
        assert_eq!(model.class(), ClassName::Model);
        assert_eq!(model.name(), "Edge weeds");
        assert_eq!(app.selected, Some(group));
        for &id in &first {
            let part = app.world.get(id).unwrap();
            assert_eq!(part.class(), ClassName::MeshPart);
            assert_eq!(part.property("Anchored"), Some(&Value::Bool(true)));
            assert_eq!(part.property("CanCollide"), Some(&Value::Bool(false)));
            let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) =
                (part.property("Position"), part.property("Size"))
            else {
                panic!("a weed has a place and a size");
            };
            // Beside the wall's foot (the wall stands on y = 0), small.
            assert!(at.y - size.y / 2.0 < 0.1, "{at:?} {size:?}");
            assert!(size.y < 1.2, "{size:?}");
            // Outside the wall (12 long, 0.6 thick), near its faces or ends.
            assert!(at.x.abs() > 6.0 || at.z.abs() > 0.3, "inside: {at:?}");
            assert!(at.x.abs() < 7.6 && at.z.abs() < 1.6, "far off: {at:?}");
        }
        for weed in &WEEDS {
            assert!(folder.join(weed.model).is_file(), "{}", weed.model);
        }

        // Again: more weeds, others than before; undo takes them away whole.
        // With the weeds just made selected, nothing grows on them.
        let before = weeds(&app).len();
        app.grow_edge_weeds(Amount::Weedy);
        assert_eq!(weeds(&app).len(), before);
        app.selected = Some(wall);
        app.selection = vec![wall];
        app.grow_edge_weeds(Amount::Weedy);
        assert!(weeds(&app).len() > first.len());
        app.undo();
        assert_eq!(weeds(&app).len(), first.len());
    });
}
