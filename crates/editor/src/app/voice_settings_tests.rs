//! The Settings ▸ Voices page (`voice_settings.rs`).

use axcenity_voice::{Model, Status};
use eframe::egui;

use super::super::*;
use crate::voices;

/// Every piece of text the Voices page shows.
fn shown_text(app: &mut EditorApp) -> String {
    let ctx = crate::theme::test_context();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 3000.0),
        )),
        ..egui::RawInput::default()
    };
    let output = crate::theme::run(&ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| app.voices_page(ui));
    });
    output
        .shapes
        .into_iter()
        .filter_map(|clipped| match clipped.shape {
            egui::Shape::Text(shape) => Some(shape.galley.text().to_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The 2026-12-31 walk came here from "Add an announcer voice" with no
/// voice installed: beside each Install, one sentence says what it does
/// and how big its download is. Once one is installed, they go.
#[test]
fn with_no_voice_installed_each_install_says_what_it_does_and_its_size() {
    let mut app = EditorApp::new(None);
    app.voices.status = Some(Status::default());
    let text = shown_text(&mut app).replace('\n', " ");
    for model in Model::ALL {
        let size = voices::size(model.download_size());
        assert!(
            text.contains(&format!("read each station out loud: a {size} download")),
            "{model:?}: {text}"
        );
    }
    app.voices.status = Some(Status {
        models: vec![Model::ALL[0]],
        ..Status::default()
    });
    let text = shown_text(&mut app).replace('\n', " ");
    assert!(!text.contains("read each station out loud"), "{text}");
}
