//! The editor tabs' start screens (`app/openers.rs`): with nothing open,
//! a tab lists what it can edit, found in the place and the project, what
//! was edited there lately, and ways to make something new; a click opens
//! or selects it.

use super::openers::{Editor, OBJECT, RecentEdits};
use super::tests::{copy_of_example, drawn_texts};
use super::*;

/// Draws `pane` three frames at a narrow 320 × 900 (the last one with
/// `events`), and returns the texts of the last frame.
fn draw(
    app: &mut EditorApp,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    mut pane: impl FnMut(&mut EditorApp, &mut egui::Ui),
) -> Vec<(String, egui::Pos2)> {
    let mut texts = Vec::new();
    let frames = [Vec::new(), Vec::new(), events, Vec::new()];
    for events in frames {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(320.0, 900.0),
            )),
            events,
            ..Default::default()
        };
        let output = crate::theme::run(ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| pane(app, ui));
        });
        texts = drawn_texts(&output);
    }
    texts
}

/// A click at `at`, as one frame's events.
fn click(at: egui::Pos2) -> Vec<egui::Event> {
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    vec![egui::Event::PointerMoved(at), press(true), press(false)]
}

fn at(texts: &[(String, egui::Pos2)], text: &str) -> egui::Pos2 {
    texts
        .iter()
        .find(|(drawn, _)| drawn == text)
        .unwrap_or_else(|| panic!("`{text}` is drawn: {texts:?}"))
        .1
}

/// Saves a picture of `pane` as `name` when `AXCENITY_SNAPSHOTS` names a
/// folder.
fn snapshot(app: &mut EditorApp, name: &str, mut pane: impl FnMut(&mut EditorApp, &mut egui::Ui)) {
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(folder).join(name);
        crate::snapshot::snapshot(&path, egui::vec2(420.0, 640.0), vec![Vec::new(); 3], |ui| {
            egui::CentralPanel::default().show(ui, |ui| pane(app, ui));
        });
    }
}

fn has(texts: &[(String, egui::Pos2)], text: &str) -> bool {
    texts.iter().any(|(drawn, _)| drawn.contains(text))
}

#[test]
fn recent_edits_are_kept_per_project_and_tab_newest_first_and_saved() {
    let mut recent = RecentEdits::default();
    let a = std::path::Path::new("/projects/a");
    let b = std::path::Path::new("/projects/b");
    for n in 0..10 {
        recent.used(a, Editor::Material, &format!("m{n}.material.json"));
    }
    recent.used(a, Editor::Material, "m3.material.json");
    recent.used(a, Editor::Sequencer, "intro.sequence.json");
    recent.used(b, Editor::Material, "other.material.json");
    let materials = recent.of(a, Editor::Material);
    assert_eq!(materials[0], "m3.material.json", "used again goes first");
    assert_eq!(materials[1], "m9.material.json");
    assert_eq!(materials.len(), 6, "a few per tab");
    assert_eq!(recent.of(a, Editor::Sequencer), ["intro.sequence.json"]);
    assert_eq!(recent.of(b, Editor::Material), ["other.material.json"]);
    assert!(recent.of(b, Editor::Dialogue).is_empty());
    assert_eq!(RecentEdits::from_text(&recent.to_text()), recent);
    assert_eq!(RecentEdits::from_text("not json"), RecentEdits::default());
}

#[test]
fn the_sequencer_lists_the_projects_sequences_and_the_one_edited_last() {
    let folder = copy_of_example("cutscene", "opener-sequencer");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    let pane = |app: &mut EditorApp, ui: &mut egui::Ui| app.sequencer_pane(ui);
    let texts = draw(&mut app, &ctx, Vec::new(), pane);
    assert!(has(&texts, "Pick a sequence"), "{texts:?}");
    assert!(has(&texts, "IN THIS PROJECT · 1"), "{texts:?}");
    assert!(!has(&texts, "RECENT"), "nothing edited yet: {texts:?}");
    // A click on it opens it, and it's remembered.
    let intro = at(&texts, "Intro");
    draw(&mut app, &ctx, click(intro), pane);
    let path = "assets/sequences/Intro.sequence.json";
    assert!(app.sequencer.is_open(path));
    draw(&mut app, &ctx, Vec::new(), pane);
    assert_eq!(app.openers.recent.of(&folder, Editor::Sequencer), [path]);
    // Closed again, it's first under Recent.
    app.sequencer.doc = None;
    let texts = draw(&mut app, &ctx, Vec::new(), pane);
    assert!(has(&texts, "RECENT"), "{texts:?}");
    snapshot(&mut app, "opener-sequencer.png", pane);
    // New sequence makes one with a free name and opens it.
    let new = at(&texts, &theme::with_icon(icons::PLUS, "New sequence"));
    draw(&mut app, &ctx, click(new), pane);
    assert!(
        app.sequencer
            .is_open("assets/sequences/Sequence.sequence.json")
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_animation_tab_lists_animated_objects_and_clips_and_selects_one() {
    let folder = copy_of_example("door", "opener-animation");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    app.selected = None;
    app.selection.clear();
    let pane = |app: &mut EditorApp, ui: &mut egui::Ui| app.animation_pane(ui, None);
    let texts = draw(&mut app, &ctx, Vec::new(), pane);
    assert!(has(&texts, "IN THIS PLACE AND PROJECT"), "{texts:?}");
    // The Door part holds an Animator; its clip is in the project.
    let door = texts
        .iter()
        .filter(|(text, _)| text == "Door")
        .map(|(_, at)| *at)
        .collect::<Vec<_>>();
    assert_eq!(door.len(), 2, "the object and its clip: {texts:?}");
    assert!(
        has(&texts, "assets/animations/Door"),
        "the clip's folder: {texts:?}"
    );
    snapshot(&mut app, "opener-animation.png", pane);
    // The object comes first (the place's, then the project's files).
    draw(&mut app, &ctx, click(door[0]), pane);
    let selected = app.selected.expect("a click selects it");
    assert_eq!(
        app.world.full_name(selected).as_deref(),
        Some("Workspace.Door")
    );
    draw(&mut app, &ctx, Vec::new(), pane);
    assert!(
        app.openers
            .recent
            .of(&folder, Editor::Animation)
            .contains(&format!("{OBJECT}Workspace.Door")),
        "what it followed is recent"
    );

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_ui_designer_opens_the_screen_gui_designed_last() {
    let folder = copy_of_example("touched", "opener-ui");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    let workspace = app.world.workspace();
    let mut guis = Vec::new();
    for name in ["HUD", "PauseMenu"] {
        let gui = app.world.create(ClassName::ScreenGui).unwrap();
        app.world.set_name(gui, name.to_owned()).unwrap();
        app.world.set_parent(gui, Some(workspace)).unwrap();
        guis.push(gui);
    }
    let pane = |app: &mut EditorApp, ui: &mut egui::Ui| app.ui_designer_pane(ui, None);
    app.selected = Some(guis[1]);
    draw(&mut app, &ctx, Vec::new(), pane);
    assert_eq!(app.ui_designer.current_gui(), Some(guis[1]));
    // Another run: nothing selected, a designer that's shown nothing yet.
    let saved = app.openers.recent.to_text();
    let mut app = EditorApp::new(Some(&folder));
    app.openers.recent = RecentEdits::from_text(&saved);
    let workspace = app.world.workspace();
    for name in ["HUD", "PauseMenu"] {
        let gui = app.world.create(ClassName::ScreenGui).unwrap();
        app.world.set_name(gui, name.to_owned()).unwrap();
        app.world.set_parent(gui, Some(workspace)).unwrap();
    }
    app.selected = None;
    draw(&mut app, &ctx, Vec::new(), pane);
    let shown = app.ui_designer.current_gui().expect("one is shown");
    assert_eq!(app.world.get(shown).unwrap().name(), "PauseMenu");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn each_editor_tab_with_nothing_open_shows_its_start_screen() {
    let folder = copy_of_example("touched", "opener-tabs");
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    app.selected = None;
    app.selection.clear();
    type Pane = fn(&mut EditorApp, &mut egui::Ui);
    let panes: [(Editor, Pane); 7] = [
        (Editor::Material, |app, ui| app.material_pane(ui, None)),
        (Editor::ModelStudio, |app, ui| {
            app.model_studio_pane(ui, None)
        }),
        (Editor::BehaviorTree, |app, ui| app.behavior_tree_pane(ui)),
        (Editor::Dialogue, |app, ui| app.dialogue_pane(ui)),
        (Editor::DataTable, |app, ui| app.data_table_pane(ui)),
        (Editor::Effect, |app, ui| app.effect_pane(ui, None)),
        (Editor::CharacterStudio, |app, ui| {
            app.character_studio_pane(ui, None)
        }),
    ];
    for (editor, pane) in panes {
        let texts = draw(&mut app, &ctx, Vec::new(), pane);
        assert!(
            has(&texts, editor.title()),
            "{editor:?} shows its start screen: {texts:?}"
        );
        assert!(
            has(&texts, "IN THIS P"),
            "{editor:?} lists what it found: {texts:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
}
