//! Scatter's Single and Fill in the editor: one item a click, an outline
//! filled, each one undo step, and their ghost.

use axcenity_core::{FoliageProp, FoliageSource};
use axcenity_terrain::brush::ScatterItem;

use super::*;
use crate::terrain_studio::TerrainAction;

/// A project with a terrain 128 by 128 and a palette of rocks, the
/// Scatter pane open: the app, the temp folder, the terrain and its middle.
fn app_with_rocks(name: &str) -> (EditorApp, std::path::PathBuf, InstanceId, Vec3) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-scatter-place-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Scatter Place Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 128.0,
        length: 128.0,
        height: 32.0,
        samples: 65,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    app.layout.open(Pane::Scatter);
    app.refresh_scatter_palettes();
    let palette = app.scatter.palette_mut().unwrap();
    palette.items = vec![ScatterItem::new(FoliageSource::Prop(FoliageProp::Rock))];
    palette.density = 20.0;
    let placement = app.world.get(terrain).and_then(Placement::of).unwrap();
    let data = app.world.terrain(terrain).unwrap();
    let middle = placement.position;
    let ground = placement.ground_y(data, middle.x, middle.z).unwrap();
    (app, parent, terrain, Vec3::new(middle.x, ground, middle.z))
}

fn click(at: Vec3) -> TerrainPointer {
    TerrainPointer {
        point: Some(at),
        pressed: true,
        down: true,
        released: false,
        picked: false,
        modifiers: egui::Modifiers::NONE,
        seconds: 1.0 / 60.0,
    }
}

fn hover(at: Vec3) -> TerrainPointer {
    TerrainPointer {
        pressed: false,
        down: false,
        ..click(at)
    }
}

fn count(app: &EditorApp, terrain: InstanceId) -> usize {
    app.world.terrain(terrain).unwrap().foliage().len()
}

fn key_frame(app: &mut EditorApp, key: egui::Key) {
    let ctx = crate::theme::test_context();
    let input = egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let _ = crate::theme::run(&ctx, input, |ui| {
        let ctx = ui.ctx().clone();
        app.scatter_frame(&ctx);
    });
}

#[test]
fn single_places_one_item_a_click_as_one_undo_step_and_its_ghost_says_why_not() {
    let (mut app, parent, terrain, middle) = app_with_rocks("single");
    app.scatter_action(ScatterAction::Arm(ScatterMode::Single));
    assert!(app.scatter.painting && app.scatter.mode == ScatterMode::Single);

    // Pointing: a blue ghost, nothing placed.
    app.scatter_pointer(hover(middle));
    app.update_scatter_ghost();
    let ghost = app
        .viewport
        .ghost
        .ghost()
        .expect("a ghost where the item would go");
    assert!(ghost.verdict.fits());
    assert_eq!(count(&app, terrain), 0);

    app.scatter_pointer(click(middle));
    assert_eq!(count(&app, terrain), 1);
    assert_eq!(app.history.undo_label(), Some("Place Rock"));
    app.scatter_pointer(click(middle + Vec3::new(6.0, 0.0, 0.0)));
    assert_eq!(count(&app, terrain), 2, "the tool stays armed");
    app.undo();
    assert_eq!(count(&app, terrain), 1);

    // Off the terrain: red, with the reason, and a click adds nothing.
    let off = middle + Vec3::new(200.0, 0.0, 0.0);
    app.scatter_pointer(hover(off));
    app.update_scatter_ghost();
    let ghost = app.viewport.ghost.ghost().unwrap();
    assert_eq!(ghost.verdict.reason(), Some("Not on the terrain"));
    app.scatter_pointer(click(off));
    assert_eq!(count(&app, terrain), 1);
    assert!(
        app.output
            .lines()
            .last()
            .unwrap()
            .text
            .contains("Not on the terrain")
    );
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn fill_closes_its_outline_on_the_first_point_and_fills_it_in_one_undo_step() {
    let (mut app, parent, terrain, middle) = app_with_rocks("fill");
    app.scatter_action(ScatterAction::Arm(ScatterMode::Fill));
    let corners = [(-15.0, -15.0), (15.0, -15.0), (15.0, 15.0), (-15.0, 15.0)]
        .map(|(x, z)| middle + Vec3::new(x, 0.0, z));
    for corner in corners {
        app.scatter_pointer(click(corner));
    }
    assert_eq!(app.scatter.outline.len(), 4);
    assert_eq!(count(&app, terrain), 0, "nothing until it's closed");
    // Its outline shows, on to the mouse and back.
    app.scatter_pointer(hover(middle));
    app.update_scatter_ghost();
    let ghost = app.viewport.ghost.ghost().unwrap();
    assert_eq!(ghost.lines[0].len(), 6);

    // Backspace takes back the last point; another click puts one there.
    key_frame(&mut app, egui::Key::Backspace);
    assert_eq!(app.scatter.outline.len(), 3);
    app.scatter_pointer(click(corners[3]));

    app.scatter_pointer(click(corners[0] + Vec3::new(0.3, 0.0, 0.0)));
    assert!(app.scatter.outline.is_empty(), "closed and started again");
    let placed = count(&app, terrain);
    // 900 square units at 20 per 100: about 180.
    assert!((120..=240).contains(&placed), "{placed} placed");
    assert_eq!(
        app.history.undo_label().map(str::to_owned),
        Some(format!("Fill {placed} Items"))
    );
    app.undo();
    assert_eq!(count(&app, terrain), 0);

    // Escape forgets an outline first, then puts the tool down.
    app.scatter_pointer(click(corners[0]));
    key_frame(&mut app, egui::Key::Escape);
    assert!(app.scatter.outline.is_empty() && app.scatter.painting);
    key_frame(&mut app, egui::Key::Escape);
    assert!(!app.scatter.painting);
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn enter_fills_the_outline_drawn() {
    let (mut app, parent, terrain, middle) = app_with_rocks("enter");
    app.scatter_action(ScatterAction::Arm(ScatterMode::Fill));
    for (x, z) in [(-10.0, -10.0), (10.0, -10.0), (0.0, 10.0)] {
        app.scatter_pointer(click(middle + Vec3::new(x, 0.0, z)));
    }
    key_frame(&mut app, egui::Key::Enter);
    assert!(count(&app, terrain) > 0);
    assert!(app.scatter.outline.is_empty());
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn a_tree_inserted_with_the_mouse_over_the_scene_stands_under_it() {
    let (mut app, parent, _, middle) = app_with_rocks("tree");
    let spot = middle + Vec3::new(20.0, 0.0, -12.0);
    app.viewport.pointer_ray = Some(axcenity_scene::Ray {
        origin: spot + Vec3::Y * 50.0,
        direction: Vec3::NEG_Y,
    });
    app.insert_tree_species(axcenity_procedural::tree::Preset::Maple, None);
    let tree = *app.selection.last().expect("the new tree is selected");
    let at = app
        .world
        .get(tree)
        .and_then(|i| i.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    let size = app
        .world
        .get(tree)
        .and_then(|i| i.property("Size"))
        .and_then(Value::as_vector3)
        .unwrap();
    assert!(
        (at.x - spot.x).abs() < 0.01 && (at.z - spot.z).abs() < 0.01,
        "{at:?}"
    );
    assert!(
        (at.y - size.y / 2.0 - spot.y).abs() < 0.05,
        "stands on the ground: {at:?}"
    );
    std::fs::remove_dir_all(parent).unwrap();
}
