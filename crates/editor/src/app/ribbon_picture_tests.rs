//! The ribbon's button pictures (`ribbon_pictures.rs`): every picture
//! button draws its drawing at the ribbon's real size, in both densities.

use std::path::PathBuf;

use crate::ribbon_tabs::{BuiltInTab, RibbonGroup};

use super::tests::example;
use super::*;

/// One ribbon row of `groups`, as the ribbon draws it, with a Scene View
/// showing so the scene tools aren't greyed out.
fn row(app: &mut EditorApp, ui: &mut egui::Ui, groups: &[RibbonGroup], salt: &str) {
    app.scene_drawn_pass = Some(theme::frame_number(ui.ctx()));
    let mut clicks = RibbonClicks::default();
    ui.push_id(salt, |ui| {
        app.ribbon_row(ui, groups, &mut clicks, salt);
    });
}

/// Every built-in tab's ribbon, one under another.
fn every_tab(app: &mut EditorApp, ui: &mut egui::Ui) {
    for tab in BuiltInTab::ALL {
        ui.label(tab.label());
        row(app, ui, tab.groups(), tab.label());
        ui.separator();
    }
}

#[test]
fn the_tools_and_parts_buttons_draw_pictures() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = theme::test_context();
    let mut shapes = 0;
    for _ in 0..3 {
        let output = crate::theme::run(&ctx, Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                row(
                    &mut app,
                    ui,
                    &[RibbonGroup::Tools, RibbonGroup::Parts],
                    "pictures",
                );
            });
        });
        shapes = output
            .shapes
            .iter()
            .filter(|clipped| matches!(clipped.shape, egui::Shape::Path(_) | egui::Shape::Mesh(_)))
            .count();
    }
    // Thirteen buttons of filled faces, not thirteen glyphs.
    assert!(shapes > 13 * 6, "{shapes} filled shapes");
}

/// With `AXCENITY_SNAPSHOTS` set: every tab's ribbon at its real size, in
/// both themes and densities, and twice as big to look closely.
#[test]
fn the_ribbon_pictures_draw_in_both_themes() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    for (name, light, compact, ppp) in [
        ("ribbon-pictures-dark", false, false, 1.0),
        ("ribbon-pictures-light", true, false, 1.0),
        ("ribbon-pictures-compact", false, true, 1.0),
        ("ribbon-pictures-dark-2x", false, false, 2.0),
        // Wide enough for the whole Create tab, to see what runs off at 1920.
        ("ribbon-pictures-wide", false, false, 1.0),
    ] {
        let mut app = EditorApp::new(Some(&example("touched")));
        // A part picked, so the buttons that act on one aren't greyed out.
        let part = super::tests::inserted(&mut app, Insertable::Part(PartType::Block), None);
        app.selection = vec![part];
        app.selected = Some(part);
        let appearance = Appearance {
            theme: if light {
                theme::ThemeChoice::Light
            } else {
                theme::ThemeChoice::Dark
            },
            density: if compact {
                theme::Density::Compact
            } else {
                theme::Density::Comfortable
            },
            ribbon: theme::RibbonAlign::Left,
            ui_scale: ppp,
            ..Appearance::default()
        };
        let width = if name.ends_with("wide") {
            2600.0
        } else {
            1920.0
        };
        let size = egui::vec2(width, if compact { 420.0 } else { 640.0 });
        crate::snapshot::snapshot(
            &folder.join(format!("{name}.png")),
            size,
            vec![Vec::new(); 4],
            |ui| {
                theme::apply(ui.ctx(), &appearance);
                egui::CentralPanel::default().show(ui, |ui| every_tab(&mut app, ui));
            },
        );
    }
}

/// With `AXCENITY_SNAPSHOTS` set: the whole editor at 1920 x 1080 with
/// the Create and World tabs showing, to see the taller ribbon over the
/// Scene View.
#[test]
fn the_whole_editor_shows_the_picture_ribbon() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    use theme::{Accent, ThemeChoice};
    for (name, tab, size, accent, choice) in [
        (
            "ribbon-pictures-editor-create",
            BuiltInTab::Home,
            (1920.0, 1080.0),
            Accent::Blue,
            ThemeChoice::Dark,
        ),
        (
            "ribbon-pictures-editor-create-orange",
            BuiltInTab::Home,
            (1920.0, 1080.0),
            Accent::Orange,
            ThemeChoice::Dark,
        ),
        (
            "ribbon-pictures-editor-create-green",
            BuiltInTab::Home,
            (1920.0, 1080.0),
            Accent::Green,
            ThemeChoice::Dark,
        ),
        (
            "ribbon-pictures-editor-create-light",
            BuiltInTab::Home,
            (1920.0, 1080.0),
            Accent::Blue,
            ThemeChoice::Light,
        ),
        (
            "ribbon-pictures-editor-create-1440p",
            BuiltInTab::Home,
            (2560.0, 1440.0),
            Accent::Blue,
            ThemeChoice::Dark,
        ),
        (
            "ribbon-pictures-editor-create-1440",
            BuiltInTab::Home,
            (1440.0, 900.0),
            Accent::Blue,
            ThemeChoice::Dark,
        ),
        (
            "ribbon-pictures-editor-create-1680",
            BuiltInTab::Home,
            (1680.0, 1050.0),
            Accent::Blue,
            ThemeChoice::Dark,
        ),
        (
            "ribbon-pictures-editor-create-1280",
            BuiltInTab::Home,
            (1280.0, 720.0),
            Accent::Blue,
            ThemeChoice::Dark,
        ),
        (
            "ribbon-pictures-editor-world",
            BuiltInTab::World,
            (1920.0, 1080.0),
            Accent::Blue,
            ThemeChoice::Dark,
        ),
    ] {
        let mut app = EditorApp::new(Some(&example("touched")));
        app.ribbon_tabs.set_active_for_tour(tab);
        app.appearance.accent = accent;
        app.appearance.theme = choice;
        crate::snapshot::snapshot(
            &folder.join(format!("{name}.png")),
            egui::vec2(size.0, size.1),
            vec![Vec::new(); 4],
            |ui| {
                theme::apply(ui.ctx(), &app.appearance);
                app.frame(ui, None);
            },
        );
    }
}

/// With `AXCENITY_SNAPSHOTS` set: the Create tab's ribbon in the default
/// blue, a warm accent and a cool one, and in the light theme, at its
/// real size and twice as big.
#[test]
fn the_create_pictures_follow_the_accent() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    for (name, accent, light) in [
        ("create-blue", theme::Accent::Blue, false),
        ("create-orange", theme::Accent::Orange, false),
        ("create-green", theme::Accent::Green, false),
        ("create-light", theme::Accent::Blue, true),
    ] {
        for ppp in [1.0, 2.0] {
            let mut app = EditorApp::new(Some(&example("touched")));
            let part = super::tests::inserted(&mut app, Insertable::Part(PartType::Block), None);
            app.selection = vec![part];
            app.selected = Some(part);
            let appearance = Appearance {
                theme: if light {
                    theme::ThemeChoice::Light
                } else {
                    theme::ThemeChoice::Dark
                },
                accent,
                ribbon: theme::RibbonAlign::Left,
                ui_scale: ppp,
                ..Appearance::default()
            };
            crate::snapshot::snapshot(
                &folder.join(format!("{name}-{ppp}x.png")),
                egui::vec2(2600.0, 84.0),
                vec![Vec::new(); 4],
                |ui| {
                    theme::apply(ui.ctx(), &appearance);
                    egui::CentralPanel::default().show(ui, |ui| {
                        row(&mut app, ui, BuiltInTab::Home.groups(), "create")
                    });
                },
            );
        }
    }
}
