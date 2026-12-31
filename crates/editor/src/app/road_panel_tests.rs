//! The Roads panel (`app/road_panel.rs`) is simple by default, with the
//! finer settings folded under More options (Paul 2026-12-25), and every
//! setting has a ↺ that takes it back to how it starts.

use std::path::PathBuf;

use axcenity_procedural::PathPreset;
use eframe::egui;

use super::road_panel::RoadOptions;
use super::tests::drawn_texts;
use super::*;
use crate::theme::icons;

/// How wide the panel is drawn: a usual dock column.
const WIDTH: f32 = 320.0;

/// The Roads panel with the Street tool picked, drawn frame by frame in
/// one context so what's folded open stays open.
struct Panel {
    app: EditorApp,
    ctx: egui::Context,
}

impl Panel {
    fn new() -> Self {
        let mut app = EditorApp::new(None);
        app.toggle_road_tool(PathPreset::Street);
        let ctx = crate::theme::test_context();
        // Folds open at once, so what's under them is where it ends up.
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        Self { app, ctx }
    }

    /// Draws a frame with `events`; what it wrote, and where.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
        let input = egui::RawInput {
            // Tall enough for every row, folded open or not.
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(WIDTH, 9000.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        let app = &mut self.app;
        let output = crate::theme::run(&self.ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
        });
        drawn_texts(&output)
    }

    /// Clicks at `at`: the pointer moves there, presses and lets go.
    fn click(&mut self, at: egui::Pos2) -> Vec<(String, egui::Pos2)> {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frame(Vec::new())
    }

    /// Opens both More options (how to draw, and the road's), one after
    /// the other; what's drawn then, and where each was clicked.
    fn open_more(&mut self) -> (Vec<(String, egui::Pos2)>, Vec<egui::Pos2>) {
        let mut texts = self.frame(Vec::new());
        let mut clicked = Vec::new();
        // The second moves down as the first opens, so find it again.
        for index in 0..2 {
            let Some(at) = texts
                .iter()
                .filter(|(text, _)| text == "More options")
                .map(|(_, at)| *at)
                .nth(index)
            else {
                break;
            };
            texts = self.click(at);
            clicked.push(at);
        }
        (texts, clicked)
    }
}

fn shown(texts: &[(String, egui::Pos2)], wanted: &str) -> bool {
    texts.iter().any(|(text, _)| text == wanted)
}

/// Where each ↺ is drawn.
fn resets(texts: &[(String, egui::Pos2)]) -> Vec<egui::Pos2> {
    texts
        .iter()
        .filter(|(text, _)| text == icons::ARROW_COUNTER_CLOCKWISE)
        .map(|(_, at)| *at)
        .collect()
}

/// The ↺ on the same row as the name `name`.
fn reset_by(texts: &[(String, egui::Pos2)], name: &str) -> Option<egui::Pos2> {
    let (_, label) = texts.iter().find(|(text, _)| text == name)?;
    resets(texts)
        .into_iter()
        .find(|at| (at.y - label.y).abs() < 6.0 && at.x > label.x)
}

#[test]
fn the_roads_panel_shows_the_main_settings_and_folds_the_rest_under_more_options() {
    let mut panel = Panel::new();
    let texts = panel.frame(Vec::new());
    for wanted in [
        "Width",
        "Lanes each way",
        "Sidewalks",
        "Crosswalks",
        "Condition",
        "Height",
        "Streetlights",
        "More options",
    ] {
        assert!(shown(&texts, wanted), "{wanted}: {texts:?}");
    }
    for folded in [
        "Lay as you go",
        "Snap to",
        "Center line",
        "Tire wear",
        "Retaining walls",
        "Edge posts",
    ] {
        assert!(!shown(&texts, folded), "{folded} is folded: {texts:?}");
    }
    let (texts, _) = panel.open_more();
    assert!(panel.app.road_draw.more_drawing && panel.app.road_draw.more_options);
    for wanted in [
        "Lay as you go",
        "Snap to",
        "Center line",
        "Tire wear",
        "Retaining walls",
        "Edge posts",
        "Middle barrier",
    ] {
        assert!(
            shown(&texts, wanted),
            "{wanted} under More options: {texts:?}"
        );
    }
}

#[test]
fn a_changed_road_setting_gets_a_reset_that_takes_it_back_to_the_kinds_own() {
    let mut panel = Panel::new();
    let own = RoadOptions::of(PathPreset::Street);
    assert_eq!(panel.app.road_options, own);
    panel.app.road_draw.more_drawing = true;
    panel.app.road_draw.more_options = true;
    let texts = panel.frame(Vec::new());
    assert!(resets(&texts).is_empty(), "nothing changed yet: {texts:?}");
    // One setting of each part: how to draw, the road, under More
    // options, and the roadside.
    panel.app.road_draw.mode = crate::viewport::road_draw::DrawMode::Grid;
    panel.app.road_options.width = own.width + 10.0;
    panel.app.road_options.crosswalks = !own.crosswalks;
    panel.app.road_options.walls = !own.walls;
    let texts = panel.frame(Vec::new());
    assert_eq!(resets(&texts).len(), 4, "{texts:?}");
    for name in ["Width", "Crosswalks", "Retaining walls"] {
        let texts = panel.frame(Vec::new());
        let at = reset_by(&texts, name).unwrap_or_else(|| panic!("{name}: {texts:?}"));
        let texts = panel.click(at);
        assert!(
            reset_by(&texts, name).is_none(),
            "{name} is back: {texts:?}"
        );
    }
    assert_eq!(panel.app.road_options, own);
    let texts = panel.frame(Vec::new());
    let at = resets(&texts)[0];
    panel.click(at);
    assert_eq!(
        panel.app.road_draw.mode,
        crate::viewport::road_draw::DrawMode::Line
    );
    if let Some(out) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        snapshots(&PathBuf::from(out));
    }
}

/// With `AXCENITY_SNAPSHOTS`, the panel as it opens and with both More
/// options open and two settings changed, to look at.
fn snapshots(out: &std::path::Path) {
    for (name, more) in [
        ("roads-panel-simple.png", false),
        ("roads-panel-more.png", true),
    ] {
        let mut panel = Panel::new();
        if more {
            panel.app.road_draw.more_drawing = true;
            panel.app.road_draw.more_options = true;
            panel.app.road_options.lanes = 2;
            panel.app.road_options.walls = true;
        }
        crate::snapshot::snapshot(
            &out.join(name),
            egui::vec2(WIDTH, if more { 3000.0 } else { 1900.0 }),
            vec![Vec::new(); 6],
            |ui| {
                ui.ctx().set_pixels_per_point(2.0);
                egui::CentralPanel::default().show(ui, |ui| panel.app.road_pane(ui));
            },
        );
    }
}

/// The town block walk (2026-12-30): with a street picked, Width and the
/// crosswalks were a long scroll past fifteen kind tiles, and Footpath
/// the tenth of them. Now the settings most used lead, and the kinds most
/// used come first with the rest folded.
#[test]
fn a_picked_streets_width_and_crosswalks_lead_and_footpath_is_among_the_first_kinds() {
    let mut app = EditorApp::new(None);
    let terrain = super::road_edit_buttons_tests::ground(&mut app);
    let on = |app: &EditorApp, x: f32| {
        axcenity_render::glam::Vec3::new(
            x,
            super::roads_tests::ground_at(app, terrain, x, 0.0),
            0.0,
        )
    };
    let line = [on(&app, -60.0), on(&app, 60.0)];
    let path = app.draw_road(PathPreset::Street, &line).expect("a street");
    let world = app.world.clone();
    let ctx = crate::theme::test_context();
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let mut texts = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(WIDTH, 9000.0),
            )),
            ..egui::RawInput::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = crate::properties::show(
                    ui,
                    &world,
                    &Default::default(),
                    Some(path),
                    false,
                    &[],
                    |_| {},
                );
            });
        });
        texts = drawn_texts(&output);
    }
    let top = |wanted: &str| {
        texts
            .iter()
            .filter(|(text, _)| text == wanted)
            .map(|(_, at)| at.y)
            .min_by(f32::total_cmp)
            .unwrap_or_else(|| panic!("{wanted}: {texts:?}"))
    };
    // The kinds' tiles start below the settings most used (the Road
    // tile: "Street" is the road's own name in the header too).
    let kinds = top("Road");
    for wanted in ["Width", "Crosswalks"] {
        assert!(top(wanted) < kinds, "{wanted} before the kinds: {texts:?}");
    }
    assert!(
        top("Footpath") < kinds + 200.0,
        "Footpath in the first rows"
    );
    // The rest are folded under More kinds.
    assert!(shown(&texts, "More kinds"));
    assert!(!shown(&texts, "Boardwalk"), "folded: {texts:?}");
}

/// A kind tile picked while the road just drawn is still selected by the
/// drawing sets the next road and leaves that one be; a road clicked on
/// purpose takes it, and one undo brings its old kind back (the town block
/// walk, 2026-12-30: picking Footpath for a side path turned the Road just
/// drawn into a 4 m path).
#[test]
fn a_kind_tile_changes_a_road_picked_on_purpose_but_not_the_one_just_drawn() {
    let mut panel = Panel::new();
    let terrain = super::road_edit_buttons_tests::ground(&mut panel.app);
    let on = |app: &EditorApp, x: f32| {
        axcenity_render::glam::Vec3::new(
            x,
            super::roads_tests::ground_at(app, terrain, x, 0.0),
            0.0,
        )
    };
    let line = [on(&panel.app, -60.0), on(&panel.app, 60.0)];
    let path = panel
        .app
        .draw_road(PathPreset::Road, &line)
        .expect("a road");
    panel.app.history.seal();
    let width = |app: &EditorApp| {
        app.world
            .get(path)
            .and_then(|road| road.property("Width").cloned())
    };
    let road_width = width(&panel.app);
    let tile = |texts: &[(String, egui::Pos2)], name: &str| {
        texts
            .iter()
            .find(|(text, _)| text == name)
            .map(|(_, at)| *at + egui::vec2(4.0, 4.0))
            .unwrap_or_else(|| panic!("{name}: {texts:?}"))
    };
    let texts = panel.frame(Vec::new());
    panel.click(tile(&texts, "Footpath"));
    assert_eq!(
        panel.app.road_tool,
        Some(PathPreset::Footpath),
        "the next road"
    );
    assert_eq!(
        width(&panel.app),
        road_width,
        "the road just drawn kept its kind"
    );
    assert!(
        panel
            .app
            .toasts
            .texts()
            .iter()
            .any(|text| text.starts_with("The next road you draw is a Footpath.")),
        "{:?}",
        panel.app.toasts.texts()
    );
    // Clicked on purpose, it takes the kind picked.
    panel.app.select_from_viewport(Some(path));
    let texts = panel.frame(Vec::new());
    panel.click(tile(&texts, "Street"));
    assert_ne!(width(&panel.app), road_width, "made a Street");
    panel.app.history.seal();
    panel.app.undo();
    assert_eq!(
        width(&panel.app),
        road_width,
        "one undo brings the Road back"
    );
}

/// The town block walk (2026-12-30) looked for a parking lane and found
/// none. A street's Parking lanes switch, in Properties or for the next
/// road, widens it by both lanes in the same step, so its travel lanes
/// keep their width; one undo takes both back.
#[test]
fn parking_lanes_are_one_switch_that_widens_the_street_by_both() {
    use axcenity_procedural::parking_lanes::PARKING_LANE;
    let mut app = EditorApp::new(None);
    let terrain = super::road_edit_buttons_tests::ground(&mut app);
    let on = |app: &EditorApp, x: f32| {
        axcenity_render::glam::Vec3::new(
            x,
            super::roads_tests::ground_at(app, terrain, x, 0.0),
            0.0,
        )
    };
    let line = [on(&app, -60.0), on(&app, 60.0)];
    let path = app.draw_road(PathPreset::Street, &line).expect("a street");
    app.history.seal();
    let get = |app: &EditorApp, name: &str| {
        app.world
            .get(path)
            .and_then(|road| road.property(name).cloned())
    };
    let width = get(&app, "Width").and_then(|w| w.as_number()).unwrap();
    app.apply(path, Edit::Property("ParkingLanes", Value::Bool(true)));
    app.history.seal();
    assert_eq!(get(&app, "ParkingLanes"), Some(Value::Bool(true)));
    let wider = get(&app, "Width").and_then(|w| w.as_number()).unwrap();
    assert!(
        (wider - width - 2.0 * PARKING_LANE).abs() < 0.1,
        "{width} -> {wider}"
    );
    app.undo();
    assert_eq!(get(&app, "ParkingLanes"), Some(Value::Bool(false)));
    assert_eq!(get(&app, "Width").and_then(|w| w.as_number()), Some(width));
    // The next road's switch in the Roads panel does the same: its
    // toggle is at the end of the row, so click along it from the right.
    let mut panel = Panel::new();
    let width = panel.app.road_options.width;
    let texts = panel.frame(Vec::new());
    let (_, at) = texts
        .iter()
        .find(|(text, _)| text == "Parking lanes")
        .unwrap_or_else(|| panic!("{texts:?}"))
        .clone();
    let mut x = WIDTH - 8.0;
    while !panel.app.road_options.parking_lanes && x > 8.0 {
        panel.click(egui::pos2(x, at.y));
        x -= 8.0;
    }
    assert!(panel.app.road_options.parking_lanes, "switched on");
    let wider = panel.app.road_options.width;
    assert!(
        (wider - width - 2.0 * PARKING_LANE).abs() < 0.1,
        "{width} -> {wider}"
    );
}
