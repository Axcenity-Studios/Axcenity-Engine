//! The tab's text stays inside the window (Paul's 2026-12-24 review: the
//! Mass row's "(auto)", the objects row's buttons, the Game Ready bar and
//! the view's hint line ran past an edge), and the side panel's scroll bar
//! shows when there's more below. Pictures with `AXCENITY_SNAPSHOTS`.

use axcenity_mesh_edit::{ModelDoc, PrimitiveSettings, PrimitiveShape};
use eframe::egui;

use super::tests::studio_with;
use super::*;

/// Every text the last frame drew, with the rect it covers.
fn texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    fn walk(shape: &egui::Shape, clip: egui::Rect, found: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                let rect = text.visual_bounding_rect();
                // Text a scroll area hides is clipped there on purpose.
                if clip.intersects(rect) {
                    found.push((text.galley.text().to_owned(), rect));
                }
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, clip, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut found);
    }
    found
}

/// The tab drawn (no GPU) in a window of `size` for a few frames: the
/// last frame's texts.
fn drawn_in(studio: &mut ModelStudio, size: egui::Vec2) -> Vec<(String, egui::Rect)> {
    let ctx = crate::theme::test_context();
    let mut last = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = studio.show(ui, None, &[], Snap::default(), true);
            });
        });
        last = texts(&output);
    }
    last
}

fn torus_studio(mode: Mode) -> ModelStudio {
    let settings = PrimitiveSettings {
        shape: PrimitiveShape::Torus,
        ..PrimitiveSettings::default()
    };
    let mut studio = studio_with(StudioDoc::new(
        String::new(),
        ModelDoc::primitive(&settings),
        false,
    ));
    studio.doc.as_mut().unwrap().set_mode(mode);
    studio
}

fn assert_inside(texts: &[(String, egui::Rect)], size: egui::Vec2) {
    for (text, rect) in texts {
        assert!(
            rect.max.x <= size.x + 0.5 && rect.max.y <= size.y + 0.5,
            "{text:?} runs past the window ({rect:?} in {size:?})"
        );
    }
}

#[test]
fn the_tab_keeps_its_text_inside_the_window() {
    for size in [egui::vec2(1000.0, 700.0), egui::vec2(1280.0, 720.0)] {
        for mode in [Mode::Object, Mode::Edit, Mode::Sculpt] {
            let mut studio = torus_studio(mode);
            let texts = drawn_in(&mut studio, size);
            assert!(
                texts.iter().any(|(t, _)| t.contains("kg")) || mode == Mode::Sculpt,
                "the Mass row is drawn in {mode:?}"
            );
            assert_inside(&texts, size);
        }
    }
}

#[test]
fn pictures_of_the_panel_fit() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let size = egui::vec2(1000.0, 700.0);
    for (mode, name) in [
        (Mode::Edit, "model-studio-fit-edit.png"),
        (Mode::Sculpt, "model-studio-fit-sculpt.png"),
    ] {
        let mut studio = torus_studio(mode);
        crate::snapshot::snapshot(&folder.join(name), size, vec![Vec::new(); 3], |ui| {
            let _ = studio.show(ui, None, &[], Snap::default(), true);
        });
    }
}
