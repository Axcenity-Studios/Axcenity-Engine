//! Selecting, editing, moving and deleting plants on terrains in the Scene
//! View (`app/plant_selection.rs`).

use std::sync::Arc;

use axcenity_core::{FoliageInstance, FoliagePlant, FoliageProp, FoliageSource, TerrainData};
use axcenity_render::glam::Vec3;
use axcenity_scene::{PlantRef, find_plant};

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
fn a_plant_grabbed_off_its_foot_moves_as_far_as_the_mouse_without_jumping() {
    with_big_stack(|| {
        let (mut app, terrain) = app_with_terrain();
        let tree = plant(terrain, true, rock(10.0, 10.0));
        app.select_plants(vec![tree.clone()]);
        // Grabbed by its crown: the ground under the mouse was 6 units
        // behind its foot at world (-44, -44). The mouse goes 1, then 4
        // units +X.
        for (step, done) in [(1.0, false), (4.0, true)] {
            app.drag_plants(PlantDrag {
                grabbed: tree.clone(),
                from: Vec3::new(-44.0, 0.0, -50.0),
                to: Vec3::new(-44.0 + step, 0.0, -50.0),
                done,
            });
            let moved = painted(&app, terrain);
            // 2 world units a sample: its foot is `step` units along, and
            // it stays at its own Z.
            assert!((moved[0].x - (10.0 + step / 2.0)).abs() < 1e-4, "{moved:?}");
            assert!((moved[0].z - 10.0).abs() < 1e-4, "{moved:?}");
        }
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
                from: Vec3::new(-44.0, 0.0, -44.0),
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

/// The Terrain Studio's Remove an area (coordinator 2026-12-29): the box
/// takes the kinds ticked under it, grass too, says what it holds, and
/// Delete takes it all as one undo step that the rules running again
/// never undo.
#[test]
fn remove_an_area_takes_plants_and_grass_as_one_undo_step() {
    use crate::terrain_studio::TerrainAction;
    use crate::viewport::BoxMode;
    with_big_stack(|| {
        let (mut app, terrain) = app_with_terrain();
        let grass = app.world.create(ClassName::GrassLayer).unwrap();
        app.world.set_parent(grass, Some(terrain)).unwrap();
        bushes(&mut app, terrain);
        let before = generated(&app, terrain);
        app.select_plants(vec![plant(terrain, true, rock(10.0, 10.0))]);
        app.terrain_action(TerrainAction::BoxPlants);
        assert!(app.viewport.box_grass, "the box finds the ground too");
        assert_eq!(
            app.remove_area_holds(),
            None,
            "a plant clicked before isn't in it"
        );
        // Rocks unticked: the painted rock stays.
        app.terrain.remove.rocks = false;
        let mut boxed: Vec<PlantRef> = before[..3]
            .iter()
            .map(|bush| plant(terrain, false, bush.clone()))
            .collect();
        boxed.push(plant(terrain, true, rock(10.0, 10.0)));
        let ground: Vec<u32> = (0..65 * 4).collect();
        app.select_boxed_plants(boxed, BoxMode::Replace);
        app.remove_area_boxed(vec![(terrain, ground.clone())], BoxMode::Replace);
        assert_eq!(app.plants.picked.len(), 3);
        assert_eq!(
            app.remove_area_holds().as_deref(),
            Some("3 plants and the grass here.")
        );
        // With rocks ticked, the rock is counted apart.
        app.terrain.remove.rocks = true;
        app.select_boxed_plants(vec![plant(terrain, true, rock(10.0, 10.0))], BoxMode::Add);
        app.remove_area_boxed(Vec::new(), BoxMode::Add);
        assert_eq!(
            app.remove_area_holds().as_deref(),
            Some("3 plants, 1 rock and the grass here.")
        );
        app.select_boxed_plants(
            vec![plant(terrain, true, rock(10.0, 10.0))],
            BoxMode::Remove,
        );
        app.terrain.remove.rocks = false;
        // Shift's box takes some of the ground out again.
        app.remove_area_boxed(vec![(terrain, (0..65).collect())], BoxMode::Remove);
        assert_eq!(app.plants.grass[0].1.len(), 65 * 3);
        app.terrain_action(TerrainAction::DeletePlants);
        assert_eq!(app.history.undo_label(), Some("Delete 3 Plants and Grass"));
        let data = app.world.terrain(terrain).unwrap();
        assert_eq!(data.thinned_at(5, 2), 1.0, "the grass is gone");
        assert_eq!(data.thinned_at(5, 0), 0.0, "where Shift took it out");
        assert_eq!(painted(&app, terrain), vec![rock(10.0, 10.0)]);
        assert!(!app.plants.any());
        // Sculpting makes every chunk again: still gone.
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
        assert_eq!(after.len(), before.len() - 3);
        assert_eq!(app.world.terrain(terrain).unwrap().thinned_at(5, 2), 1.0);
        // One undo (past the sculpt, made here by hand) gives all of it back.
        app.undo();
        app.generate_frame();
        assert_eq!(generated(&app, terrain).len(), before.len());
        assert_eq!(app.world.terrain(terrain).unwrap().thinned_at(5, 2), 0.0);
        // Grass unticked: the box keeps no ground.
        app.terrain.remove.grass = false;
        app.remove_area_boxed(vec![(terrain, ground)], BoxMode::Replace);
        assert!(app.plants.grass.is_empty());
        // Remove an area put away: the box doesn't look for ground.
        app.terrain_action(TerrainAction::SelectPlants);
        assert!(!app.viewport.box_grass);
    });
}

/// Many plants selected: a value they don't share shows Mixed, and a
/// value given to them all makes it theirs (2026-12-29 review).
#[test]
fn plants_that_differ_show_mixed_until_one_value_is_given_to_all() {
    with_big_stack(|| {
        let (mut app, terrain) = app_with_terrain();
        let mut big = rock(20.0, 20.0);
        big.scale = 2.5;
        app.world
            .terrain_mut(terrain)
            .unwrap()
            .foliage_mut()
            .push(big.clone());
        app.select_plants(vec![
            plant(terrain, true, rock(10.0, 10.0)),
            plant(terrain, true, big),
        ]);
        let shown = rock(10.0, 10.0);
        let mixed = app.mixed_plant_values(&shown);
        assert!(mixed.scale);
        assert!(!mixed.yaw && !mixed.collide && !mixed.shadow);
        app.edit_plants(PlantEdit::Scale(1.5));
        app.end_plant_step();
        let now = find_plant(&app.world, &app.plants.picked[0]).unwrap();
        assert_eq!(app.mixed_plant_values(&now), Default::default());
        assert!(
            painted(&app, terrain)
                .iter()
                .all(|plant| plant.scale == 1.5)
        );
    });
}
