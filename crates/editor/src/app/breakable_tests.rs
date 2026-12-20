//! Destruction D2 in the editor: Make Breakable, and Fractures' pieces
//! kept up to date.

use std::time::Duration;

use axcenity_core::{Material, Vector3};

use super::tests::copy_of_example;
use super::*;
use crate::explorer::Action;

fn part(
    app: &mut EditorApp,
    parent: InstanceId,
    name: &str,
    size: Vector3,
    at: Vector3,
) -> InstanceId {
    let id = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(id, name).unwrap();
    app.world
        .set_property(id, "Size", Value::Vector3(size))
        .unwrap();
    app.world
        .set_property(id, "Position", Value::Vector3(at))
        .unwrap();
    app.world
        .set_property(id, "Anchored", Value::Bool(true))
        .unwrap();
    app.world.set_parent(id, Some(parent)).unwrap();
    id
}

fn fracture_in(app: &EditorApp, part: InstanceId) -> Option<InstanceId> {
    app.world
        .get(part)?
        .children()
        .iter()
        .copied()
        .find(|&child| app.world.get(child).unwrap().class() == ClassName::Fracture)
}

fn property<'a>(app: &'a EditorApp, id: InstanceId, name: &str) -> &'a Value {
    app.world.get(id).unwrap().property(name).unwrap()
}

#[test]
fn make_breakable_sets_up_each_part_by_its_material_and_strengthens_its_welds() {
    let folder = copy_of_example("part", "make-breakable");
    let mut app = EditorApp::new(Some(&folder));
    let model = app.world.create(ClassName::Model).unwrap();
    app.world.set_name(model, "Shed").unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(model, Some(workspace)).unwrap();
    let window = part(
        &mut app,
        model,
        "Window",
        Vector3::new(4.0, 3.0, 0.2),
        Vector3::new(0.0, 5.0, 0.0),
    );
    app.world
        .set_property(window, "Material", Value::Material(Material::Glass))
        .unwrap();
    let beam = part(
        &mut app,
        model,
        "Beam",
        Vector3::new(10.0, 1.0, 1.0),
        Vector3::new(0.0, 7.0, 0.0),
    );
    app.world
        .set_property(beam, "Material", Value::Material(Material::Wood))
        .unwrap();
    let weld = app.world.create(ClassName::WeldConstraint).unwrap();
    app.world
        .set_property(weld, "Part0", Value::Instance(Some(window)))
        .unwrap();
    app.world
        .set_property(weld, "Part1", Value::Instance(Some(beam)))
        .unwrap();
    app.world.set_parent(weld, Some(window)).unwrap();
    assert!(can_make_breakable(&app.world, model));
    let undo_steps = app.history.undo_labels().len();

    app.act(Action::MakeBreakable(model));

    assert_eq!(app.history.undo_labels().len(), undo_steps + 1);
    let glass = fracture_in(&app, window).expect("the window has a Fracture");
    let wood = fracture_in(&app, beam).expect("the beam has a Fracture");
    let mode = |f| match property(&app, f, "DamageMode") {
        Value::EnumItem(item) => item.item.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(mode(glass), "Shatter");
    assert_eq!(mode(wood), "Progressive");
    for fracture in [glass, wood] {
        let path = property(&app, fracture, "PiecesId")
            .as_str()
            .unwrap()
            .to_owned();
        assert!(folder.join(&path).is_file(), "{path}");
        assert!(
            property(&app, fracture, "LoadStrength")
                .as_number()
                .unwrap()
                > 0.0
        );
    }
    // The pane is cut by its face: 4 × 3 at a unit a piece.
    assert_eq!(property(&app, glass, "Pieces"), &Value::Number(12.0));
    let force = property(&app, weld, "BreakForce").as_number().unwrap();
    assert!(force > 0.0);
    assert!(property(&app, weld, "BreakTorque").as_number().unwrap() > 0.0);
    // Once is enough: it isn't offered again, but the Explorer keeps its
    // place in the menu, greyed out, so the next item doesn't slide under
    // the pointer.
    assert!(!can_make_breakable(&app.world, model));
    assert!(already_breakable(&app.world, model));
    assert!(already_breakable(&app.world, window));
    // With the Model selected, the viewport draws both parts' pieces.
    let mut shown = crate::fracture_view::all_shown(&app.world, &[model]);
    shown.sort();
    let mut both = vec![glass, wood];
    both.sort();
    assert_eq!(shown, both);

    app.undo();
    assert!(fracture_in(&app, window).is_none() && fracture_in(&app, beam).is_none());
    assert!(!already_breakable(&app.world, model));
    assert_eq!(property(&app, weld, "BreakForce"), &Value::Number(0.0));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn fractures_cut_their_pieces_again_once_their_part_changes() {
    let folder = copy_of_example("part", "fracture-refresh");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let wall = part(
        &mut app,
        workspace,
        "Wall",
        Vector3::new(8.0, 6.0, 1.0),
        Vector3::new(0.0, 3.0, 0.0),
    );
    app.act(Action::MakeBreakable(wall));
    let fracture = fracture_in(&app, wall).unwrap();
    let path = property(&app, fracture, "PiecesId")
        .as_str()
        .unwrap()
        .to_owned();
    let graph = || {
        let json = axcenity_assets::fracture_graph_path(&path).unwrap();
        let text = std::fs::read_to_string(folder.join(json)).unwrap();
        axcenity_assets::FractureGraph::from_json(&text).unwrap()
    };
    let signature = |app: &EditorApp| axcenity_mesh_edit::signature(&app.world, fracture).unwrap();
    assert_eq!(graph().made_for, signature(&app));

    // Nothing changed: nothing is cut.
    app.refresh_fractures();
    assert!(app.fracture_refresh.changed.is_empty());

    app.world
        .set_property(wall, "Size", Value::Vector3(Vector3::new(12.0, 6.0, 1.0)))
        .unwrap();
    app.refresh_fractures();
    // Not at once: it waits for the change to settle.
    assert_ne!(graph().made_for, signature(&app));
    std::thread::sleep(breakable::SETTLE + Duration::from_millis(50));
    app.refresh_fractures();
    assert_eq!(graph().made_for, signature(&app));

    // A weak spot is a change too.
    let spot = app.world.create(ClassName::Attachment).unwrap();
    app.world.set_parent(spot, Some(fracture)).unwrap();
    app.refresh_fractures();
    std::thread::sleep(breakable::SETTLE + Duration::from_millis(50));
    app.refresh_fractures();
    assert_eq!(graph().made_for, signature(&app));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_fracture_inserted_with_no_pieces_gets_them() {
    let folder = copy_of_example("part", "fracture-auto");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let pane = part(
        &mut app,
        workspace,
        "Pane",
        Vector3::new(4.0, 4.0, 0.2),
        Vector3::new(0.0, 2.0, 0.0),
    );
    let fracture = app.world.create(ClassName::Fracture).unwrap();
    app.world.set_parent(fracture, Some(pane)).unwrap();
    app.refresh_fractures();
    std::thread::sleep(breakable::SETTLE + Duration::from_millis(50));
    app.refresh_fractures();
    let path = property(&app, fracture, "PiecesId")
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!path.is_empty() && folder.join(&path).is_file());
    let _ = std::fs::remove_dir_all(&folder);
}
