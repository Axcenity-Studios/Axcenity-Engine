//! Play in a window of its own: the Play menu's pick, the window it opens,
//! and the game hearing that window's keys.

use super::*;
use crate::app::tests::{drawn_texts, example};
use axcenity_core::KeyCode;

fn frame(app: &mut EditorApp, ctx: &egui::Context) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1440.0, 900.0),
        )),
        ..Default::default()
    };
    crate::theme::run(ctx, input, |ui| app.frame(ui, None))
}

fn says(output: &egui::FullOutput, text: &str) -> bool {
    drawn_texts(output)
        .iter()
        .any(|(drawn, _)| drawn.contains(text))
}

fn key(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn the_play_menu_opens_the_game_in_its_own_window_until_stop_and_remembers_the_pick() {
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("touched")));
    assert_eq!(app.play_window, PlayWindow::Viewport);
    frame(&mut app, &ctx);

    app.play_in(PlayWindow::Windowed);
    assert!(app.playing());
    assert!(app.game_window_shown());
    let output = frame(&mut app, &ctx);
    // The Scene View says where the game is; the window shows it.
    assert!(says(&output, "Playing in its own window (Window)"));
    assert!(says(
        &output,
        "Shift+F5 or closing this window stops the game"
    ));
    assert!(app.game_window.as_ref().unwrap().shown_at.is_some());

    app.stop();
    assert!(app.game_window.is_none());
    let output = frame(&mut app, &ctx);
    assert!(!says(&output, "Playing in its own window"));

    // Play opens it again: the menu's pick is remembered.
    app.play();
    assert_eq!(
        app.game_window.as_ref().map(|window| window.mode),
        Some(PlayWindow::Windowed)
    );
    // Picking another mode during Play moves the game there.
    app.play_in(PlayWindow::Fullscreen);
    assert_eq!(app.shown_play_window(), PlayWindow::Fullscreen);
    let output = frame(&mut app, &ctx);
    assert!(says(&output, "Shift+F5 stops the game"));
    app.play_in(PlayWindow::Viewport);
    assert!(!app.game_window_shown());
    assert!(app.playing(), "moving the game doesn't stop it");
    app.stop();

    // Run shows the server in the viewport, whatever the pick.
    app.play_window = PlayWindow::WindowedFullscreen;
    app.run();
    assert!(app.running());
    assert!(!app.game_window_shown());
    app.stop();
}

#[test]
fn the_pick_is_kept_between_runs_of_the_editor() {
    #[derive(Default)]
    struct MemoryStorage(std::collections::HashMap<String, String>);
    impl eframe::Storage for MemoryStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(None);
    app.play_window = PlayWindow::WindowedFullscreen;
    let mut storage = MemoryStorage::default();
    eframe::App::save(&mut app, &mut storage);
    let mut restarted = EditorApp::new(None);
    restarted.load_settings(&ctx, Some(&storage));
    assert_eq!(restarted.play_window, PlayWindow::WindowedFullscreen);
}

#[test]
fn the_game_hears_the_keys_of_the_window_it_plays_in() {
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("touched")));
    app.play_in(PlayWindow::Windowed);
    frame(&mut app, &ctx);

    // W held in the game's window, while the editor's window has no keys.
    app.game_window_keys = Some(WindowKeys {
        events: vec![key(egui::Key::W, true)],
        focused: true,
        ..Default::default()
    });
    frame(&mut app, &ctx);
    assert!(app.game_keys.holds(KeyCode::W));

    // The game's window lost the focus: what it held is let go.
    app.game_window_keys = Some(WindowKeys::default());
    frame(&mut app, &ctx);
    assert!(!app.game_keys.holds(KeyCode::W));

    // Back in the viewport, the editor window's keys are the game's again,
    // and a stale game-window key is ignored.
    app.play_in(PlayWindow::Viewport);
    app.game_window_keys = Some(WindowKeys {
        events: vec![key(egui::Key::A, true)],
        focused: true,
        ..Default::default()
    });
    frame(&mut app, &ctx);
    assert!(!app.game_keys.holds(KeyCode::A));
}

#[test]
fn play_here_moves_the_game_into_the_scene_view_for_this_play_only() {
    let ctx = crate::theme::test_context();
    let mut app = EditorApp::new(Some(&example("touched")));
    app.play_in(PlayWindow::Windowed);
    frame(&mut app, &ctx);
    app.move_game_to(PlayWindow::Viewport);
    assert!(app.playing() && !app.game_window_shown());
    // Play Here is for this Play only.
    assert_eq!(app.play_window, PlayWindow::Windowed);
    let output = frame(&mut app, &ctx);
    assert!(!says(&output, "Playing in its own window"));
}
