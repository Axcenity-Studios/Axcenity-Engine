//! Pictures of the whole editor window at the moments a newcomer meets
//! (a project just opened, each ribbon tab, one object selected, building
//! with a floor plan, shaping terrain, drawing a road), with a count of
//! everything clickable on screen beside each, for the layout review
//! (thread "Simplify the editor's overall layout", 2026-12-29). Ignored,
//! since it needs a GPU (or lavapipe) and only saves pictures:
//!
//! `AXCENITY_OVERVIEW=<folder> cargo test -p axcenity-editor editor_overview -- --ignored --test-threads 1`

use std::cell::RefCell;
use std::rc::Rc;

use super::tests::copy_of_example;
use super::*;
use crate::snapshot::Recorder;
use axcenity_locale::tr;
use axcenity_procedural::PathPreset;

const SIZE: egui::Vec2 = egui::vec2(1920.0, 1080.0);

/// One clickable thing the last frame drew: where, and whether it's on
/// top (a menu or pop-up) or greyed out.
#[derive(serde::Serialize, Clone)]
struct Clickable {
    rect: [f32; 4],
    enabled: bool,
    order: String,
}

fn folder() -> Option<PathBuf> {
    std::env::var_os("AXCENITY_OVERVIEW").map(PathBuf::from)
}

type Seen = Rc<RefCell<Vec<Clickable>>>;

/// Every widget that takes a click or a drag inside the window, once each,
/// leaving out big areas (panel backgrounds, the Scene View itself).
fn clickables(ctx: &egui::Context) -> Vec<Clickable> {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
    ctx.viewport(|viewport| {
        let widgets = &viewport.this_pass.widgets;
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for layer in widgets.layer_ids().collect::<Vec<_>>() {
            for widget in widgets.get_layer(layer) {
                let rect = widget.interact_rect.intersect(screen);
                if !rect.is_positive() || rect.area() > 40_000.0 {
                    continue;
                }
                if !(widget.sense.senses_click() || widget.sense.senses_drag()) {
                    continue;
                }
                if seen.insert(widget.id) {
                    out.push(Clickable {
                        rect: [rect.min.x, rect.min.y, rect.max.x, rect.max.y],
                        enabled: widget.enabled,
                        order: format!("{:?}", layer.order),
                    });
                }
            }
        }
        // A click target wholly inside another on the same layer is part of
        // that one thing (an Explorer row's class tag), so it counts once.
        let inside = |inner: &Clickable, outer: &Clickable| {
            let [a, b, c, d] = inner.rect;
            let [e, f, g, h] = outer.rect;
            inner.order == outer.order
                && (c - a) * (d - b) < (g - e) * (h - f)
                && a >= e - 0.5
                && b >= f - 0.5
                && c <= g + 0.5
                && d <= h + 0.5
        };
        let kept: Vec<Clickable> = out
            .iter()
            .filter(|one| !out.iter().any(|other| inside(one, other)))
            .cloned()
            .collect();
        kept
    })
}

fn shoot(recorder: &Recorder, seen: &Seen, dir: &Path, name: &str) {
    recorder.save(&dir.join(format!("{name}.png")), &[]);
    let texts: Vec<_> = recorder
        .texts()
        .iter()
        .map(|t| {
            serde_json::json!({
                "text": t.text,
                "rect": [t.rect.min.x, t.rect.min.y, t.rect.max.x, t.rect.max.y],
            })
        })
        .collect();
    let json = serde_json::json!({
        "clickables": *seen.borrow(),
        "texts": texts,
    });
    std::fs::write(dir.join(format!("{name}.json")), json.to_string()).unwrap();
}

/// Draws `app` whole, noting what's clickable each frame.
fn show_fn<'a>(
    app: &'a mut EditorApp,
    seen: &'a Seen,
) -> impl FnMut(&mut egui::Ui, &eframe::egui_wgpu::RenderState) + 'a {
    show_with(app, seen, None)
}

/// A tool menu drawn over the Scene View (without a GPU the Scene View
/// draws nothing, its menus included).
type Menu = fn(&mut EditorApp, &egui::Context, egui::Rect);

fn show_with<'a>(
    app: &'a mut EditorApp,
    seen: &'a Seen,
    menu: Option<Menu>,
) -> impl FnMut(&mut egui::Ui, &eframe::egui_wgpu::RenderState) + 'a {
    move |ui, _| {
        ui.ctx().set_pixels_per_point(1.0);
        app.frame(ui, None);
        // Without a GPU the Scene View draws neither its bar nor its tool
        // menus: draw them over its place, as it would.
        let scene = app
            .layout
            .dock
            .iter_leaves()
            .find(|(_, leaf)| leaf.tabs.contains(&crate::layout::Pane::Scene))
            .map(|(_, leaf)| leaf.viewport);
        if let Some(scene) = scene {
            let ctx = ui.ctx().clone();
            app.viewport_bar(
                &ctx,
                scene,
                egui::Order::Middle,
                None,
                std::time::Duration::ZERO,
            );
            if let Some(menu) = menu {
                menu(app, &ctx, scene);
            }
        }
        *seen.borrow_mut() = clickables(ui.ctx());
    }
}

/// The mode rail down the left (`ribbon_tabs/modes.rs`), under the toolbar.
fn rail_band() -> Option<egui::Rect> {
    Some(egui::Rect::from_min_max(
        egui::pos2(0.0, 60.0),
        egui::pos2(crate::ribbon_tabs::modes::RAIL_WIDTH + 4.0, SIZE.y),
    ))
}

/// Clicks a mode on the rail, or a page in the tab row. False when
/// neither shows it.
fn pick(
    recorder: &mut Recorder,
    show: &mut impl FnMut(&mut egui::Ui, &eframe::egui_wgpu::RenderState),
    name: &str,
) -> bool {
    let Some(at) = recorder
        .find_in(tr(name), rail_band())
        .or_else(|| recorder.find_in(tr(name), top_band()))
    else {
        return false;
    };
    recorder.click_at(at.center(), egui::PointerButton::Primary, show);
    recorder.idle(2, show);
    true
}

fn top_band() -> Option<egui::Rect> {
    Some(egui::Rect::from_min_max(
        egui::pos2(0.0, 0.0),
        egui::pos2(SIZE.x, 90.0),
    ))
}

#[test]
#[ignore]
fn editor_overview_tabs() {
    let Some(dir) = folder() else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = EditorApp::new(Some(&copy_of_example("buildings", "overview-tabs")));
    let seen: Seen = Default::default();
    let mut recorder = Recorder::new(SIZE).expect("a GPU");
    let mut show = show_fn(&mut app, &seen);
    recorder.idle(6, &mut show);
    shoot(&recorder, &seen, &dir, "01-opened");
    // Each mode on the rail, and the second page of the modes with two.
    let tabs = [
        "Build",
        "Shape & Models",
        "World",
        "Transport",
        "Trains",
        "Metro",
        "Buses",
        "Ferries",
        "Vehicles",
        "Characters",
        "Interface",
        "Code",
        "Add-ons",
        "Test",
    ];
    for (n, tab) in tabs.iter().enumerate() {
        if pick(&mut recorder, &mut show, tab) {
            let name = tab.to_lowercase().replace(" & ", "-").replace(' ', "-");
            shoot(&recorder, &seen, &dir, &format!("02-tab-{n}-{name}"));
        }
    }
    // View > Panels: every panel there is.
    if let Some(at) = recorder.find_in(tr("View"), top_band()) {
        recorder.click_at(at.center(), egui::PointerButton::Primary, &mut show);
        if let Some(item) = recorder.find(tr("Panels")) {
            recorder.frame(vec![egui::Event::PointerMoved(item.center())], &mut show);
            recorder.idle(3, &mut show);
        }
        shoot(&recorder, &seen, &dir, "03-view-panels");
        recorder.key(egui::Key::Escape, egui::Modifiers::NONE, &mut show);
    }
}

#[test]
#[ignore]
fn editor_overview_moments() {
    let Some(dir) = folder() else { return };
    std::fs::create_dir_all(&dir).unwrap();
    // One part selected.
    {
        let mut app = EditorApp::new(Some(&copy_of_example("touched", "overview-part")));
        let part = app.world.all_of(ClassName::Part).next();
        app.select_from_viewport(part);
        let seen: Seen = Default::default();
        let mut recorder = Recorder::new(SIZE).expect("a GPU");
        let mut show = show_fn(&mut app, &seen);
        recorder.idle(6, &mut show);
        shoot(&recorder, &seen, &dir, "04-part-selected");
    }
    // Building a house: a floor plan selected, its menu over the Scene.
    {
        let mut app = EditorApp::new(Some(&copy_of_example("floor-plans", "overview-plan")));
        let plan = app.world.all_of(ClassName::FloorPlan).next();
        app.select_from_viewport(plan);
        let seen: Seen = Default::default();
        let mut recorder = Recorder::new(SIZE).expect("a GPU");
        let mut show = show_with(
            &mut app,
            &seen,
            Some(|app, ctx, scene| app.floor_plan_panel(ctx, scene)),
        );
        recorder.idle(6, &mut show);
        pick(&mut recorder, &mut show, "Build");
        shoot(&recorder, &seen, &dir, "05-floor-plan");
    }
    // Shaping terrain: World tab, Terrain Studio.
    {
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "overview-terrain")));
        let seen: Seen = Default::default();
        let mut recorder = Recorder::new(SIZE).expect("a GPU");
        let mut show = show_fn(&mut app, &seen);
        recorder.idle(6, &mut show);
        pick(&mut recorder, &mut show, "World");
        if let Some(at) = recorder.find_in(
            tr("Terrain Studio"),
            Some(egui::Rect::from_min_max(
                egui::pos2(0.0, 40.0),
                egui::pos2(SIZE.x, 200.0),
            )),
        ) {
            recorder.click_at(at.center(), egui::PointerButton::Primary, &mut show);
            recorder.idle(3, &mut show);
        }
        // The Terrain Studio is a tab behind Properties.
        if let Some(at) = recorder.find_in(
            tr("Terrain"),
            Some(egui::Rect::from_min_max(
                egui::pos2(1400.0, 300.0),
                egui::pos2(SIZE.x, SIZE.y),
            )),
        ) {
            recorder.click_at(at.center(), egui::PointerButton::Primary, &mut show);
            recorder.idle(3, &mut show);
        }
        shoot(&recorder, &seen, &dir, "06-terrain");
    }
    // Drawing a road.
    {
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "overview-road")));
        app.toggle_road_tool(PathPreset::Street);
        let seen: Seen = Default::default();
        let mut recorder = Recorder::new(SIZE).expect("a GPU");
        let mut show = show_fn(&mut app, &seen);
        recorder.idle(6, &mut show);
        pick(&mut recorder, &mut show, "World");
        shoot(&recorder, &seen, &dir, "07-road");
    }
    // A train line being made: its steps at the top of Properties.
    {
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "overview-line")));
        app.insert_transit_line(axcenity_procedural::transit::Mode::Metro);
        let seen: Seen = Default::default();
        let mut recorder = Recorder::new(SIZE).expect("a GPU");
        let mut show = show_fn(&mut app, &seen);
        recorder.idle(6, &mut show);
        pick(&mut recorder, &mut show, "Transport");
        shoot(&recorder, &seen, &dir, "08-train-line");
    }
    // The right column folded to a strip, then Properties slid out over
    // the Scene with a part selected.
    {
        let mut app = EditorApp::new(Some(&copy_of_example("touched", "overview-folded")));
        app.layout.fold();
        let part = app.world.all_of(ClassName::Part).next();
        app.select_from_viewport(part);
        let seen: Seen = Default::default();
        let mut recorder = Recorder::new(SIZE).expect("a GPU");
        let mut show = show_fn(&mut app, &seen);
        recorder.idle(6, &mut show);
        shoot(&recorder, &seen, &dir, "09-folded");
        drop(show);
        app.layout.slide(Some(crate::layout::Pane::Properties));
        let mut show = show_fn(&mut app, &seen);
        recorder.idle(20, &mut show);
        shoot(&recorder, &seen, &dir, "10-folded-properties-slid");
    }
}

/// A Part's whole Properties panel, as it opens and with every section
/// open, to count its rows.
#[test]
#[ignore]
fn editor_overview_part_properties() {
    let Some(dir) = folder() else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let app = EditorApp::new(Some(&copy_of_example("touched", "overview-props")));
    let part = app.world.all_of(ClassName::Part).next();
    let assets = axcenity_assets::Assets::default();
    for (name, open) in [
        ("08-part-properties", false),
        ("09-part-properties-all-open", true),
    ] {
        let seen: Seen = Default::default();
        let mut recorder = Recorder::new(egui::vec2(320.0, 3000.0)).expect("a GPU");
        let mut show = |ui: &mut egui::Ui, _: &eframe::egui_wgpu::RenderState| {
            ui.ctx().set_pixels_per_point(1.0);
            if open {
                crate::properties::open_every_section(ui.ctx());
            }
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = crate::properties::show(ui, &app.world, &assets, part, false, &[], |_| {});
            });
            *seen.borrow_mut() = clickables(ui.ctx());
        };
        recorder.idle(4, &mut show);
        shoot(&recorder, &seen, &dir, name);
    }
}
