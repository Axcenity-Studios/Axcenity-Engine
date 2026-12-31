//! File > Build Game ▸ for a beginner (the first-game walk's stumble 8):
//! where to build for, and the rest one step further in.

use super::tests::{copy_of_example, drawn_texts};
use super::*;

fn texts(app: &mut EditorApp, show: fn(&mut EditorApp, &mut egui::Ui)) -> Vec<String> {
    let ctx = crate::theme::test_context();
    let mut output = None;
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 1600.0),
            )),
            ..Default::default()
        };
        output = Some(crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| show(app, ui));
        }));
    }
    drawn_texts(&output.unwrap())
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn build_game_lists_where_to_build_for_and_keeps_its_settings_one_step_in() {
    let folder = copy_of_example("touched", "build-game-list");
    let mut app = EditorApp::new(Some(&folder));
    let list = texts(&mut app, |app, ui| app.build_game_list(ui, true));
    let has = |texts: &[String], wanted: &str| texts.iter().any(|text| text.contains(wanted));
    for row in [
        "For this OS",
        "For Windows",
        "For macOS",
        "For Linux",
        "Build Settings",
    ] {
        assert!(has(&list, row), "{row} is in the list: {list:?}");
    }
    for row in [
        "Build profile",
        "Loading screen",
        "Game Console",
        "Ray Traced Look",
    ] {
        assert!(!has(&list, row), "{row} waits in Build Settings: {list:?}");
    }
    assert!(list.len() <= 8, "a short list: {list:?}");

    let settings = texts(&mut app, |app, ui| app.build_settings_menu(ui));
    for row in [
        "Build profile",
        "Loading screen",
        "Game Console (F9)",
        "Ray Traced Look by Default",
    ] {
        assert!(
            has(&settings, row),
            "{row} is in Build Settings: {settings:?}"
        );
    }
}
