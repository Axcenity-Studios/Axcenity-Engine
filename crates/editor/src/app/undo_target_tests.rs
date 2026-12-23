//! Ctrl+Z, Ctrl+Y and Edit ▸ Undo act on the tab in use, not the tab under
//! the mouse (`undo_target.rs`, production readiness P3.1, audit EA03-1).

use super::studios::StudioId;
use super::tests::{copy_of_example, edit_the_pad, part};
use super::undo_target::UndoTarget;
use super::*;

/// Clicks `pane`'s tab: it becomes the tab in use.
fn click(app: &mut EditorApp, pane: Pane) {
    let found = app.layout.dock.find_tab(&pane).expect("the tab is open");
    let _ = app.layout.dock.set_active_tab(found);
    app.layout
        .dock
        .set_focused_node_and_surface(egui_dock::NodePath::new(found.surface, found.node));
    assert_eq!(app.tab_in_use(), Some(pane));
}

/// A project with the pad edited (so the world has steps) and a new
/// material with one color edit, its tab open.
fn material_and_world_edited(test: &str) -> EditorApp {
    let folder = copy_of_example("touched", test);
    let mut app = EditorApp::new(Some(&folder));
    edit_the_pad(&mut app);
    // As the frames between would: those steps were made in the Scene.
    app.note_world_steps();
    app.new_material("Brick");
    app.materials
        .edit("color", |file| file.color = Some([0.7, 0.25, 0.1]));
    app.materials.finish_edit();
    app.hand_over_materials();
    app
}

fn color(app: &EditorApp) -> Option<[f32; 3]> {
    app.materials.current().unwrap().file.color
}

fn remove_copy(app: &EditorApp) {
    if let Some(project) = &app.project {
        let _ = std::fs::remove_dir_all(&project.folder);
    }
}

#[test]
fn ctrl_z_after_a_material_edit_undoes_the_material_even_with_the_mouse_over_the_explorer() {
    let mut app = material_and_world_edited("undo-target-material");
    let world_steps = app.history.undo_labels().len();
    let pad = part(&app, "Launch Pad");
    // Opening the material made its tab the one in use.
    assert_eq!(app.tab_in_use(), Some(Pane::Material));
    assert_eq!(app.undo_target(), UndoTarget::Studio(StudioId::Material));
    // The Edit menu says what Ctrl+Z will undo, and Undo History lists
    // the material's steps, not the world's.
    let steps = app.undo_steps();
    assert_eq!(steps.undo, vec!["Material edit".to_owned()]);
    assert!(steps.redo.is_empty());

    // The mouse rests on the Explorer: nothing it hovers decides.
    app.materials.set_pointer(false);
    app.undo();
    assert_eq!(
        color(&app),
        Some([1.0, 1.0, 1.0]),
        "the material step is undone"
    );
    assert_eq!(
        app.history.undo_labels().len(),
        world_steps,
        "the world is unchanged"
    );
    assert_eq!(app.world.get(pad).unwrap().name(), "Launch Pad");

    // With nothing left in the material, Ctrl+Z doesn't reach the world
    // out of sight.
    app.undo();
    assert_eq!(app.history.undo_labels().len(), world_steps);
    assert_eq!(app.undo_steps().redo, vec!["Material edit".to_owned()]);
    app.redo();
    assert_eq!(color(&app), Some([0.7, 0.25, 0.1]));
    remove_copy(&app);
}

#[test]
fn clicking_the_scene_makes_ctrl_z_the_worlds_even_with_the_mouse_over_a_studio() {
    let mut app = material_and_world_edited("undo-target-scene");
    let world_steps = app.history.undo_labels().len();
    let top = app.history.undo_label().map(str::to_owned);
    click(&mut app, Pane::Scene);
    assert_eq!(app.undo_target(), UndoTarget::World);
    assert_eq!(app.undo_steps().undo.first(), top.as_ref());
    // The mouse over the material's tab no longer takes Ctrl+Z.
    app.materials.set_pointer(true);
    app.undo();
    assert_eq!(app.history.undo_labels().len(), world_steps - 1);
    assert_eq!(
        color(&app),
        Some([0.7, 0.25, 0.1]),
        "the material is left alone"
    );

    // Back on the material's tab, its own undo is used again.
    click(&mut app, Pane::Material);
    app.undo();
    assert_eq!(color(&app), Some([1.0, 1.0, 1.0]));
    assert_eq!(app.history.undo_labels().len(), world_steps - 1);
    remove_copy(&app);
}

#[test]
fn undo_history_jumps_through_the_steps_of_the_tab_in_use() {
    let mut app = material_and_world_edited("undo-target-history");
    for metalness in [0.2, 0.4, 0.6] {
        app.materials
            .edit("metalness", |file| file.metalness = Some(metalness));
        app.materials.finish_edit();
    }
    let world_steps = app.history.undo_labels().len();
    assert_eq!(app.undo_steps().undo.len(), 4);
    // Undo History's third row undoes three material steps.
    app.jump_in_history(-3);
    let steps = app.undo_steps();
    assert_eq!((steps.undo.len(), steps.redo.len()), (1, 3));
    assert_eq!(app.history.undo_labels().len(), world_steps);
    // Asking for more than there are stops at the first.
    app.jump_in_history(-5);
    assert_eq!(app.undo_steps().undo.len(), 0);
    assert_eq!(app.history.undo_labels().len(), world_steps);
    app.jump_in_history(2);
    assert_eq!(app.undo_steps().redo.len(), 2);
    remove_copy(&app);
}

#[test]
fn a_floating_window_with_the_keyboard_uses_its_own_tab_in_use() {
    let mut app = material_and_world_edited("undo-target-window");
    // A window that has since closed is forgotten: the main window's tab.
    app.window_focus = Some((u64::MAX, Some(Pane::Scene)));
    assert_eq!(app.tab_in_use(), Some(Pane::Material));
    let window = app
        .layout
        .tear_off(
            Pane::Explorer,
            None,
            egui::Pos2::ZERO,
            egui::vec2(300.0, 400.0),
        )
        .expect("the Explorer floats");
    app.window_focus = Some((window, Some(Pane::Explorer)));
    assert_eq!(app.undo_target(), UndoTarget::World);
    app.window_focus = None;
    assert_eq!(app.undo_target(), UndoTarget::Studio(StudioId::Material));
    remove_copy(&app);
}

#[test]
fn a_world_step_made_from_a_tab_is_undone_there_in_turn() {
    let mut app = material_and_world_edited("undo-target-in-turn");
    let pad = part(&app, "Launch Pad");
    // From the Material tab, something that changes the world (as Apply to
    // selected parts or a Model Studio save does), then a material edit.
    app.apply(pad, crate::properties::Edit::Name("Brick Pad".to_owned()));
    app.note_world_steps();
    let metalness = app.materials.current().unwrap().file.metalness;
    app.materials
        .edit("metalness", |file| file.metalness = Some(0.5));
    app.materials.finish_edit();
    let steps = app.undo_steps();
    assert_eq!(
        steps.undo[..3],
        ["Material edit", "Rename Launch Pad", "Material edit"]
    );
    assert_eq!(steps.undo.len(), 3, "the Scene's steps are out of reach");

    app.undo();
    assert_eq!(app.materials.current().unwrap().file.metalness, metalness);
    app.undo();
    assert_eq!(
        app.world.get(pad).unwrap().name(),
        "Launch Pad",
        "the rename, in turn"
    );
    app.undo();
    assert_eq!(color(&app), Some([1.0, 1.0, 1.0]));
    app.undo();
    assert_eq!(
        app.world.get(pad).unwrap().name(),
        "Launch Pad",
        "nothing more here"
    );
    assert_eq!(
        app.undo_steps().redo,
        ["Material edit", "Rename Launch Pad", "Material edit"]
    );
    app.redo();
    app.redo();
    assert_eq!(app.world.get(pad).unwrap().name(), "Brick Pad");
    remove_copy(&app);
}

/// The menu bar's undo chip as drawn: the text after its undo arrow.
fn undo_chip_text(app: &mut EditorApp) -> Option<String> {
    let ctx = theme::test_context();
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 900.0),
        )),
        ..Default::default()
    };
    let mut output = None;
    for _ in 0..3 {
        output = Some(crate::theme::run(&ctx, input(), |ui| app.frame(ui, None)));
    }
    let arrow = theme::with_icon(icons::ARROW_COUNTER_CLOCKWISE, "");
    output
        .unwrap()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.pos.y < 40.0 => {
                text.galley.text().strip_prefix(&arrow).map(str::to_owned)
            }
            _ => None,
        })
}

#[test]
fn the_menu_bar_names_the_history_ctrl_z_uses_and_follows_the_tab_in_use() {
    let mut app = material_and_world_edited("undo-target-chip");
    assert_eq!(undo_chip_text(&mut app).as_deref(), Some("Material"));
    assert_eq!(app.undo_target_name(), "Material");
    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(snapshots).join("undo-chip.png");
        crate::snapshot::snapshot(
            &path,
            egui::vec2(1600.0, 900.0),
            vec![Vec::new(); 3],
            |ui| app.frame(ui, None),
        );
    }
    click(&mut app, Pane::Scene);
    assert_eq!(undo_chip_text(&mut app).as_deref(), Some("Scene"));
    // The Explorer, Properties and every other tab without an undo of its
    // own are the scene's.
    click(&mut app, Pane::Explorer);
    assert_eq!(app.undo_target_name(), "Scene");
    remove_copy(&app);
}

#[test]
fn every_tab_with_its_own_undo_is_named_when_it_is_the_tab_in_use() {
    let folder = copy_of_example("touched", "undo-target-names");
    let mut app = EditorApp::new(Some(&folder));
    let panes: Vec<Pane> = app
        .studios()
        .into_iter()
        .filter_map(|studio| studio.undo_pane())
        .collect();
    assert!(panes.len() >= 7, "studios with their own undo: {panes:?}");
    for pane in panes {
        app.layout.open(pane);
        click(&mut app, pane);
        assert_eq!(app.undo_target_name(), pane.label(), "{pane:?}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}
