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

/// Every Build, Code and Playtest picture (and the redrawn World and
/// studio ones) draws in both themes without a point going NaN, which
/// would stop the whole frame drawing, and inside its box.
#[test]
fn the_build_pictures_draw_finite_shapes_inside_their_box() {
    use crate::app::ribbon_pictures::{
        BuildPicture, CodePicture, draw_build, draw_code, draw_part_tool,
    };
    for light in [false, true] {
        let ctx = theme::test_context();
        let appearance = Appearance {
            theme: if light {
                theme::ThemeChoice::Light
            } else {
                theme::ThemeChoice::Dark
            },
            ..Appearance::default()
        };
        theme::apply(&ctx, &appearance);
        type Draw = Box<dyn Fn(&egui::Painter, egui::Rect)>;
        let mut pictures: Vec<(String, Draw)> = Vec::new();
        for which in BuildPicture::ALL {
            pictures.push((
                format!("{which:?}"),
                Box::new(move |p, r| draw_build(p, r, which)),
            ));
        }
        for which in CodePicture::ALL {
            pictures.push((
                format!("{which:?}"),
                Box::new(move |p, r| draw_code(p, r, which)),
            ));
        }
        for tool in crate::gizmo::Tool::BUILD {
            pictures.push((
                format!("{tool:?}"),
                Box::new(move |p, r| draw_part_tool(p, r, tool)),
            ));
        }
        for which in crate::app::ribbon_pictures::SketchPicture::ALL {
            pictures.push((
                format!("{which:?}"),
                Box::new(move |p, r| crate::app::ribbon_pictures::draw_sketch(p, r, which)),
            ));
        }
        for which in crate::app::ribbon_pictures::PanelPicture::ALL {
            pictures.push((
                format!("{which:?}"),
                Box::new(move |p, r| crate::app::ribbon_pictures::draw_panel(p, r, which)),
            ));
        }
        use crate::app::ribbon_pictures as pictures_of;
        for (name, draw) in [
            (
                "Road",
                pictures_of::draw_road as fn(&egui::Painter, egui::Rect),
            ),
            ("Street kit", pictures_of::draw_street_kit),
            ("Light", pictures_of::draw_light),
            ("Effect", pictures_of::draw_effect),
            ("Tree Studio", pictures_of::draw_tree_studio),
            ("Character Studio", pictures_of::draw_character_studio),
            ("Face Studio", pictures_of::draw_face_studio),
        ] {
            pictures.push((name.to_owned(), Box::new(draw)));
        }
        for (name, draw) in &pictures {
            let output = crate::theme::run(&ctx, Default::default(), |ui| {
                let rect =
                    egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(34.0, 28.0));
                draw(ui.painter(), rect);
            });
            let meshes = ctx.tessellate(output.shapes, 1.0);
            for clipped in meshes {
                if let egui::epaint::Primitive::Mesh(mesh) = clipped.primitive {
                    assert!(
                        mesh.vertices
                            .iter()
                            .all(|v| v.pos.x.is_finite() && v.pos.y.is_finite()),
                        "{name} draws a NaN point (light theme: {light})"
                    );
                    // And stays in its box, give or take an outline.
                    let room =
                        egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(34.0, 28.0))
                            .expand(4.0);
                    assert!(
                        mesh.vertices.iter().all(|v| room.contains(v.pos)),
                        "{name} draws outside its box: {:?}",
                        mesh.vertices
                            .iter()
                            .map(|v| v.pos)
                            .find(|at| !room.contains(*at))
                    );
                }
            }
        }
    }
}

/// With `AXCENITY_SNAPSHOTS` set: every Build tab picture big, as none
/// of them is greyed out, to look at each closely.
#[test]
fn the_build_pictures_show_big() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    use crate::app::ribbon_pictures::{
        BuildPicture, CodePicture, draw_build, draw_code, draw_part_tool,
    };
    let appearance = Appearance {
        ui_scale: 4.0,
        ..Appearance::default()
    };
    crate::snapshot::snapshot(
        &folder.join("build-pictures-big.png"),
        egui::vec2(560.0, 330.0),
        vec![Vec::new(); 4],
        |ui| {
            theme::apply(ui.ctx(), &appearance);
            egui::CentralPanel::default().show(ui, |ui| {
                let origin = ui.max_rect().min;
                let painter = ui.painter();
                let size = egui::vec2(34.0, 28.0);
                let at = |k: usize| {
                    origin + egui::vec2((k % 12) as f32 * 44.0 + 4.0, (k / 12) as f32 * 40.0 + 4.0)
                };
                let mut k = 0;
                for which in BuildPicture::ALL {
                    draw_build(painter, egui::Rect::from_min_size(at(k), size), which);
                    k += 1;
                }
                for tool in crate::gizmo::Tool::BUILD {
                    draw_part_tool(painter, egui::Rect::from_min_size(at(k), size), tool);
                    k += 1;
                }
                for which in CodePicture::ALL {
                    draw_code(painter, egui::Rect::from_min_size(at(k), size), which);
                    k += 1;
                }
                use crate::app::ribbon_pictures as pictures;
                let places: [fn(&egui::Painter, egui::Rect); 7] = [
                    pictures::draw_road,
                    pictures::draw_street_kit,
                    pictures::draw_light,
                    pictures::draw_effect,
                    pictures::draw_tree_studio,
                    pictures::draw_character_studio,
                    pictures::draw_face_studio,
                ];
                for draw in places {
                    draw(painter, egui::Rect::from_min_size(at(k), size));
                    k += 1;
                }
            });
        },
    );
}

/// With `AXCENITY_SNAPSHOTS` set: a few pictures from every tab in blue,
/// orange and green, to see that the marks follow the accent and the
/// bodies stay silver.
#[test]
fn the_pictures_follow_the_accent() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    use crate::app::ribbon_pictures::{self as pictures, BuildPicture, CodePicture};
    let draws: [fn(&egui::Painter, egui::Rect); 10] = [
        |p, r| pictures::draw_tool(p, r, crate::gizmo::Tool::Select),
        |p, r| pictures::draw_part(p, r, PartType::Wedge),
        |p, r| pictures::draw_build(p, r, BuildPicture::Pull),
        |p, r| pictures::draw_build(p, r, BuildPicture::Negate),
        pictures::draw_road,
        pictures::draw_vehicle,
        pictures::draw_spawn,
        |p, r| pictures::draw_code(p, r, CodePicture::Script),
        |p, r| pictures::draw_code(p, r, CodePicture::Network),
        |p, r| pictures::draw_code(p, r, CodePicture::PauseOnErrors),
    ];
    for (name, accent) in [
        ("accent-blue", theme::Accent::Blue),
        ("accent-orange", theme::Accent::Orange),
        ("accent-green", theme::Accent::Green),
    ] {
        let appearance = Appearance {
            accent,
            ui_scale: 3.0,
            ..Appearance::default()
        };
        crate::snapshot::snapshot(
            &folder.join(format!("ribbon-pictures-{name}.png")),
            egui::vec2(10.0 * 44.0 + 8.0, 40.0),
            vec![Vec::new(); 4],
            |ui| {
                theme::apply(ui.ctx(), &appearance);
                egui::CentralPanel::default().show(ui, |ui| {
                    let origin = ui.max_rect().min;
                    for (k, draw) in draws.iter().enumerate() {
                        let at = origin + egui::vec2(k as f32 * 44.0 + 4.0, 4.0);
                        draw(
                            ui.painter(),
                            egui::Rect::from_min_size(at, egui::vec2(34.0, 28.0)),
                        );
                    }
                });
            },
        );
    }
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
        ("ribbon-pictures-wide-2x", false, false, 2.0),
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
        let width = if name.contains("wide") {
            3400.0
        } else {
            1920.0
        };
        let height = if compact { 420.0 } else { 1000.0 };
        let size = egui::vec2(width, height);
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
            "ribbon-pictures-editor-build",
            BuiltInTab::Model,
            (1920.0, 1080.0),
            Accent::Blue,
            ThemeChoice::Dark,
        ),
        (
            "ribbon-pictures-editor-build-1440",
            BuiltInTab::Model,
            (1440.0, 900.0),
            Accent::Blue,
            ThemeChoice::Dark,
        ),
        (
            "ribbon-pictures-editor-playtest-1280",
            BuiltInTab::Test,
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

/// With `AXCENITY_SNAPSHOTS` set: every tool panel picture big, to look
/// at each closely, then the same at the panels' real size.
#[test]
fn the_panel_pictures_show_big() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    use crate::app::ribbon_pictures::{PanelPicture, draw_panel};
    for (name, scale, size, step) in [
        (
            "panel-pictures-big.png",
            4.0,
            egui::vec2(34.0, 28.0),
            egui::vec2(44.0, 40.0),
        ),
        (
            "panel-pictures.png",
            2.0,
            egui::vec2(18.0, 16.0),
            egui::vec2(26.0, 22.0),
        ),
    ] {
        let appearance = Appearance {
            ui_scale: scale,
            ..Appearance::default()
        };
        crate::snapshot::snapshot(
            &folder.join(name),
            egui::vec2(step.x * 6.0 + 8.0, step.y * 3.0 + 8.0),
            vec![Vec::new(); 4],
            |ui| {
                theme::apply(ui.ctx(), &appearance);
                egui::CentralPanel::default().show(ui, |ui| {
                    let origin = ui.max_rect().min;
                    let painter = ui.painter();
                    for (k, which) in PanelPicture::ALL.into_iter().enumerate() {
                        let at = origin
                            + egui::vec2(
                                (k % 6) as f32 * step.x + 4.0,
                                (k / 6) as f32 * step.y + 4.0,
                            );
                        draw_panel(painter, egui::Rect::from_min_size(at, size), which);
                    }
                });
            },
        );
    }
}

/// With `AXCENITY_SNAPSHOTS` set: the tool panels over the Scene view, side
/// by side as each draws with a part selected, at twice their size.
#[test]
fn the_tool_panels_show_their_pictures() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    let mut app = EditorApp::new(Some(&example("touched")));
    let part = app.world.create(axcenity_core::ClassName::Part).unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(part, Some(workspace)).unwrap();
    app.selection = vec![part];
    app.selected = Some(part);
    for dark in [true, false] {
        let appearance = Appearance {
            ui_scale: 2.0,
            theme: if dark {
                theme::ThemeChoice::Dark
            } else {
                theme::ThemeChoice::Light
            },
            ..Appearance::default()
        };
        let name = if dark {
            "tool-panels.png"
        } else {
            "tool-panels-light.png"
        };
        crate::snapshot::snapshot(
            &folder.join(name),
            egui::vec2(1180.0, 640.0),
            vec![Vec::new(); 3],
            |ui| {
                theme::apply(ui.ctx(), &appearance);
                egui::CentralPanel::default().show(ui, |ui| {
                    for row in [
                        [
                            (Tool::Move, false),
                            (Tool::Scale, false),
                            (Tool::Rotate, false),
                            (Tool::Transform, false),
                        ],
                        [
                            (Tool::Move, true),
                            (Tool::Material, false),
                            (Tool::Paint, false),
                            (Tool::Angular, false),
                        ],
                    ] {
                        ui.horizontal_top(|ui| {
                            for (tool, pivot) in row {
                                egui::Frame::popup(ui.style())
                                    .inner_margin(egui::Margin::same(10))
                                    .show(ui, |ui| {
                                        ui.set_max_width(260.0);
                                        ui.vertical(|ui| {
                                            ui.push_id((tool, pivot), |ui| {
                                                if tool == Tool::Material {
                                                    let _ = app.material_tool_panel(ui);
                                                    return;
                                                }
                                                let parts = [part];
                                                let scene = crate::build_tools::PanelScene {
                                                    world: &app.world,
                                                    parts: &parts,
                                                    pivot_target: Some(part),
                                                    edit_pivot: pivot,
                                                };
                                                let _ = crate::build_tools::panel(
                                                    ui,
                                                    tool,
                                                    &scene,
                                                    &mut app.build,
                                                    &mut app.modes,
                                                    &mut app.snap,
                                                );
                                            });
                                        });
                                    });
                            }
                        });
                        ui.add_space(8.0);
                    }
                });
            },
        );
    }
}

/// With `AXCENITY_SNAPSHOTS` set: every Sketch panel picture big, then at
/// its real size.
#[test]
fn the_sketch_pictures_show_big() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    use crate::app::ribbon_pictures::{SketchPicture, draw_sketch};
    for (name, scale, size, step) in [
        (
            "sketch-pictures-big.png",
            4.0,
            egui::vec2(34.0, 28.0),
            egui::vec2(44.0, 40.0),
        ),
        (
            "sketch-pictures.png",
            2.0,
            egui::vec2(18.0, 16.0),
            egui::vec2(26.0, 22.0),
        ),
    ] {
        let appearance = Appearance {
            ui_scale: scale,
            ..Appearance::default()
        };
        crate::snapshot::snapshot(
            &folder.join(name),
            egui::vec2(step.x * 7.0 + 8.0, step.y * 3.0 + 8.0),
            vec![Vec::new(); 4],
            |ui| {
                theme::apply(ui.ctx(), &appearance);
                egui::CentralPanel::default().show(ui, |ui| {
                    let origin = ui.max_rect().min;
                    let painter = ui.painter();
                    for (k, which) in SketchPicture::ALL.into_iter().enumerate() {
                        let at = origin
                            + egui::vec2(
                                (k % 7) as f32 * step.x + 4.0,
                                (k / 7) as f32 * step.y + 4.0,
                            );
                        draw_sketch(painter, egui::Rect::from_min_size(at, size), which);
                    }
                });
            },
        );
    }
}
