//! Selecting, editing, moving and deleting plants on terrains in the Scene
//! View (`app/plant_selection.rs`).

use std::sync::Arc;

use axcenity_core::{FoliageInstance, FoliagePlant, FoliageProp, FoliageSource, TerrainData};
use axcenity_render::glam::Vec3;
use axcenity_scene::PlantRef;

use super::plant_selection::PlantEdit;
use super::tests::with_big_stack;
use super::*;
use crate::viewport::PlantDrag;

/// A flat 128-unit terrain (65 samples, 2 units apart) centred on the
/// origin, with a painted rock at sample (10, 10) (world -44, -44).
fn app_with_terrain() -> (EditorApp, InstanceId) {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    app.world
        .set_property(
            terrain,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(128.0, 32.0, 128.0)),
        )
        .unwrap();
    let mut data = TerrainData::flat(65, 65, 0.0).unwrap();
    data.foliage_mut().push(rock(10.0, 10.0));
    app.world.set_terrain(terrain, Arc::new(data));
    (app, terrain)
}

fn rock(x: f32, z: f32) -> FoliageInstance {
    FoliageInstance {
        source: FoliageSource::Prop(FoliageProp::Rock),
        x,
        z,
        yaw: 0.0,
        scale: 1.0,
        collide: true,
        shadow: true,
        lean: 0.0,
        sink: 0.0,
    }
}

fn painted(app: &EditorApp, terrain: InstanceId) -> Vec<FoliageInstance> {
    app.world.terrain(terrain).unwrap().foliage().to_vec()
}

fn plant(terrain: InstanceId, painted: bool, instance: FoliageInstance) -> PlantRef {
    PlantRef {
        terrain,
        painted,
        instance,
    }
}

/// A scatter rule of bushes on `terrain`, made at once.
fn bushes(app: &mut EditorApp, terrain: InstanceId) -> InstanceId {
    let rule = app.world.create(ClassName::ScatterRule).unwrap();
    app.world.set_parent(rule, Some(terrain)).unwrap();
    for (name, value) in [
        ("Models", Value::String("plant:Bush".into())),
        ("Spacing", Value::Number(8.0)),
        ("Density", Value::Number(100.0)),
    ] {
        app.world.set_property(rule, name, value).unwrap();
    }
    app.generate_frame();
    rule
}

fn generated(app: &EditorApp, terrain: InstanceId) -> Vec<FoliageInstance> {
    app.world
        .terrain(terrain)
        .unwrap()
        .generated_foliage()
        .cloned()
        .collect()
}

#[test]
fn a_painted_plant_is_deleted_as_one_undo_step() {
    with_big_stack(|| {
        let (mut app, terrain) = app_with_terrain();
        app.select_plants(vec![plant(terrain, true, rock(10.0, 10.0))]);
        assert!(app.delete_plants());
        assert!(painted(&app, terrain).is_empty());
        assert!(app.plants.picked.is_empty());
        assert_eq!(app.history.undo_label(), Some("Delete Plant"));
        app.undo();
        assert_eq!(painted(&app, terrain), vec![rock(10.0, 10.0)]);
    });
}

#[test]
fn a_plant_a_rule_placed_stays_deleted_when_the_rules_run_again() {
    with_big_stack(|| {
        let (mut app, terrain) = app_with_terrain();
        bushes(&mut app, terrain);
        let before = generated(&app, terrain);
        assert!(before.len() > 20, "{} bushes", before.len());
        let gone = before[5].clone();
        app.select_plants(vec![plant(terrain, false, gone.clone())]);
        assert!(app.delete_plants());
        // Sculpting makes every chunk again; the spot stays empty.
        let all = app.world.terrain(terrain).unwrap().bounds();
        for height in app
            .world
            .terrain_mut(terrain)
            .unwrap()
            .heights_mut_in(all)
            .iter_mut()
        {
            *height += 0.05;
        }
        app.generate_frame();
        let after = generated(&app, terrain);
        assert_eq!(after.len(), before.len() - 1);
        assert!(!after.contains(&gone));
        // Painted plants weren't touched, and undo gives it back.
        assert_eq!(painted(&app, terrain), vec![rock(10.0, 10.0)]);
        app.undo();
        app.generate_frame();
        assert!(generated(&app, terrain).contains(&gone));
    });
}

#[test]
fn editing_a_plant_a_rule_placed_makes_it_the_terrains_own() {
    with_big_stack(|| {
        let (mut app, terrain) = app_with_terrain();
        bushes(&mut app, terrain);
        let before = generated(&app, terrain);
        let bush = before[3].clone();
        assert_eq!(bush.source, FoliageSource::Plant(FoliagePlant::Bush));
        app.select_plants(vec![plant(terrain, false, bush.clone())]);
        app.edit_plants(PlantEdit::Scale(2.5));
        app.end_plant_step();
        assert_eq!(app.history.undo_label(), Some("Resize Plant"));
        // Now painted, twice the size, and gone from the rule's plants.
        let own = painted(&app, terrain);
        assert_eq!(own.len(), 2);
        assert_eq!(
            own[1],
            FoliageInstance {
                scale: 2.5,
                ..bush.clone()
            }
        );
        app.generate_frame();
        assert!(!generated(&app, terrain).contains(&bush));
        assert!(app.plants.picked[0].painted, "the selection follows it");
        // Two more edits are their own steps, of the same painted plant.
        app.edit_plants(PlantEdit::Collide(false));
        app.end_plant_step();
        assert_eq!(painted(&app, terrain).len(), 2);
        assert!(!painted(&app, terrain)[1].collide);
        app.undo();
        app.undo();
        app.generate_frame();
        assert_eq!(painted(&app, terrain), vec![rock(10.0, 10.0)]);
        assert!(generated(&app, terrain).contains(&bush));
    });
}

#[test]
fn dragging_selected_plants_moves_them_together_along_the_ground() {
    with_big_stack(|| {
        let (mut app, terrain) = app_with_terrain();
        app.world
            .terrain_mut(terrain)
            .unwrap()
            .foliage_mut()
            .push(rock(14.0, 10.0));
        let first = plant(terrain, true, rock(10.0, 10.0));
        app.select_plants(vec![first.clone(), plant(terrain, true, rock(14.0, 10.0))]);
        // The first rock stands at world (-44, -44); drag it 10 units +X
        // over three frames.
        for (step, done) in [(2.0, false), (6.0, false), (10.0, true)] {
            app.drag_plants(PlantDrag {
                grabbed: first.clone(),
                to: Vec3::new(-44.0 + step, 0.0, -44.0),
                done,
            });
        }
        let moved = painted(&app, terrain);
        assert!((moved[0].x - 15.0).abs() < 1e-4, "{moved:?}");
        assert!((moved[1].x - 19.0).abs() < 1e-4, "{moved:?}");
        assert_eq!(app.history.undo_label(), Some("Move Plants"));
        app.undo();
        assert_eq!(
            painted(&app, terrain),
            vec![rock(10.0, 10.0), rock(14.0, 10.0)]
        );
    });
}

#[test]
fn plants_let_go_when_something_else_is_selected() {
    with_big_stack(|| {
        let (mut app, terrain) = app_with_terrain();
        app.select_plants(vec![plant(terrain, true, rock(10.0, 10.0))]);
        app.plants_frame();
        assert_eq!(app.plants.picked.len(), 1);
        app.select_many(vec![terrain]);
        app.plants_frame();
        assert!(app.plants.picked.is_empty());
    });
}
