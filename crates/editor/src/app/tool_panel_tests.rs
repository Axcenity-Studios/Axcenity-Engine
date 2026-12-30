//! The shared tool menu (`app/tool_panel.rs`): every menu over the Scene
//! view is one, it moves by its name, docks as a tab when dropped on a
//! panel or by its Dock button, closes and comes back, keeps its place
//! with the layout, and its tab fits a narrow column and a short strip.

use super::tests::example;
use super::tool_panel::menu_id;
use super::*;
use crate::layout::{Layout, MenuPlace};
use crate::viewport::section::SectionCut;

const SCREEN: egui::Vec2 = egui::vec2(1440.0, 900.0);

/// The files that draw an `egui::Area` of their own, and why it isn't a
/// tool menu. A menu with settings for a tool over the Scene view goes
/// through `EditorApp::tool_menu` instead, so it moves, docks and closes
/// like the rest.
const NOT_TOOL_MENUS: &[(&str, usize, &str)] = &[
    ("app/tool_panel.rs", 1, "the shared tool menu itself"),
    (
        "app/fold.rs",
        1,
        "a folded right column's panel slid out over the Scene (a panel, not a menu)",
    ),
    (
        "app/lights.rs",
        1,
        "the Lighting tool's light bar at the bottom of the Scene view (no menu)",
    ),
    (
        "app/viewport_bar.rs",
        1,
        "the bar along the Scene view's top",
    ),
    (
        "app/scene_pill.rs",
        1,
        "the pill of a tool's own tools along the Scene view's bottom (no settings)",
    ),
    (
        "app/cameras.rs",
        1,
        "the banner while looking through a camera",
    ),
    ("app/photo_match.rs", 1, "the handles on a matched photo"),
    ("app/session.rs", 1, "the loading screen"),
    ("command_palette.rs", 1, "the command palette"),
    ("toast.rs", 4, "notices"),
    ("scripts.rs", 2, "the script editor's popups"),
    ("scripts/assist.rs", 2, "completions in the script editor"),
    (
        "scripts/hover_docs.rs",
        1,
        "docs on hover in the script editor",
    ),
    (
        "viewport/light_handles.rs",
        1,
        "the box a light handle's value is typed into, at the handle",
    ),
    (
        "viewport/segment_bar.rs",
        3,
        // Three buttons (Curve, Straight, Break segment) for the road
        // stretches just clicked: it sits under the last one so the choice
        // is next to what it changes, and goes when they're let go. And
        // "Join these two tracks", standing at the gap it closes. And
        // "Finish the route to …" at a gap between two road ends, then the
        // route's card beside the route it's about, built or cancelled.
        "the road segment bar, under the picked stretch, the track join button at its gap, \
         and the route finisher's button and card beside its route",
    ),
    (
        "viewport/legend.rs",
        1,
        "the view mode's legend in a corner",
    ),
    ("viewport/wind_dial.rs", 1, "the wind dial in a corner"),
    (
        "scene_folds.rs",
        2,
        "a folded Scene view bar's round button at the edge, and the fold button beside the view cube and the wind dial",
    ),
    (
        "viewport/probe_overlay.rs",
        1,
        "the light probe legend in a corner",
    ),
    (
        "viewport/ray_badge.rs",
        1,
        "the ray tracing badge in a corner",
    ),
    (
        "viewport/streaming_overlay.rs",
        1,
        "the streaming legend in a corner",
    ),
    (
        "animation/machine_ui.rs",
        1,
        "the state machine's corner preview",
    ),
    (
        "animation/controller_editor/wire_editor.rs",
        1,
        "the wire editor's popup",
    ),
];

fn rust_files(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn every_menu_over_the_scene_view_is_the_shared_tool_menu() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    let mut problems = Vec::new();
    for path in files {
        let name = path
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let test_file = name.ends_with("_tests.rs") || name.ends_with("/tests.rs");
        if test_file || name.ends_with("_tmp.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        // Spelt in two, so this file isn't one it finds.
        let areas = text.matches(&format!("egui::{}::new(", "Area")).count();
        let windows = text.matches(&format!("egui::{}::new(", "Window")).count();
        let allowed = NOT_TOOL_MENUS
            .iter()
            .find(|(file, ..)| *file == name)
            .map_or(0, |(_, count, _)| *count);
        if areas + windows > allowed {
            problems.push(format!(
                "{name} draws {} Area or Window ({allowed} allowed): draw a tool's \
                 menu with EditorApp::tool_menu (app/tool_panel.rs), or add the file \
                 to NOT_TOOL_MENUS saying why it isn't a menu",
                areas + windows
            ));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The Scene view's rectangle, after a frame laid out the dock.
fn scene_rect(app: &EditorApp) -> egui::Rect {
    app.layout
        .dock
        .iter_leaves()
        .find(|(_, leaf)| leaf.tabs.contains(&Pane::Scene))
        .map(|(_, leaf)| leaf.viewport)
        .expect("the Scene view is open")
}

/// The panel holding `pane`, after a frame laid out the dock.
fn panel_rect(app: &EditorApp, pane: Pane) -> egui::Rect {
    app.layout
        .dock
        .iter_leaves()
        .find(|(_, leaf)| leaf.tabs.contains(&pane))
        .map(|(_, leaf)| leaf.rect)
        .unwrap_or_else(|| panic!("{pane:?} is open"))
}

/// One frame of the whole editor, then the Section menu over its Scene
/// view (with no GPU the Scene view draws nothing, menus included).
fn frame(app: &mut EditorApp, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
        events,
        ..Default::default()
    };
    crate::theme::run(ctx, input, |ui| {
        app.frame(ui, None);
        let ctx = ui.ctx().clone();
        let scene = scene_rect(app);
        app.section_panel(&ctx, scene);
    })
}

/// Where `icon` (a button's glyph) was drawn inside `menu`.
fn glyph(output: &egui::FullOutput, menu: egui::Rect, icon: &str) -> egui::Pos2 {
    super::tests::drawn_texts(output)
        .into_iter()
        .find(|(text, at)| text == icon && menu.contains(*at))
        .map(|(_, at)| at + egui::vec2(4.0, 4.0))
        .unwrap_or_else(|| panic!("{icon} is drawn in the menu"))
}

/// Where the Section menu is drawn, if it was drawn last frame.
fn menu_rect(ctx: &egui::Context) -> Option<egui::Rect> {
    let layer = egui::LayerId::new(egui::Order::Middle, menu_id(Pane::Section));
    ctx.memory(|memory| {
        memory
            .areas()
            .visible_last_frame(&layer)
            .then(|| memory.area_rect(layer.id))
            .flatten()
    })
}

fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

/// Drags from `from` to `to` in a few steps, then lets go.
fn drag(app: &mut EditorApp, ctx: &egui::Context, from: egui::Pos2, to: egui::Pos2) {
    frame(app, ctx, vec![egui::Event::PointerMoved(from)]);
    frame(app, ctx, vec![button(from, true)]);
    for step in 1..=4 {
        let at = from.lerp(to, step as f32 / 4.0);
        frame(app, ctx, vec![egui::Event::PointerMoved(at)]);
    }
    frame(app, ctx, vec![button(to, false)]);
    frame(app, ctx, Vec::new());
}

fn click(app: &mut EditorApp, ctx: &egui::Context, at: egui::Pos2) {
    frame(app, ctx, vec![egui::Event::PointerMoved(at)]);
    frame(app, ctx, vec![button(at, true)]);
    frame(app, ctx, vec![button(at, false)]);
    frame(app, ctx, Vec::new());
}

/// The Section on, over the Scene view: with Properties hidden, since
/// while it shows a tool's options are at its top instead.
fn sectioned() -> (EditorApp, egui::Context) {
    let mut app = EditorApp::new(Some(&example("touched")));
    if app.layout.is_open(Pane::Properties) {
        app.layout.toggle(Pane::Properties);
    }
    app.section = Some(SectionCut::Below(3.0));
    let ctx = crate::theme::test_context();
    for _ in 0..3 {
        frame(&mut app, &ctx, Vec::new());
    }
    (app, ctx)
}

#[test]
fn a_tool_menu_moves_by_its_name_and_docks_where_it_is_dropped() {
    let (mut app, ctx) = sectioned();
    let scene = scene_rect(&app);
    let start = menu_rect(&ctx).expect("the Section menu is over the Scene view");
    assert!(scene.contains_rect(start), "{start:?} in {scene:?}");
    // It first opens at the bottom left.
    assert!(start.min.x - scene.min.x < 30.0 && scene.max.y - start.max.y < 30.0);

    // Dragged by its name, it moves, and its place is kept.
    let name = start.min + egui::vec2(40.0, 14.0);
    drag(&mut app, &ctx, name, name + egui::vec2(200.0, -150.0));
    let moved = menu_rect(&ctx).expect("still over the Scene view");
    let by = moved.min - start.min;
    assert!(
        (by.x - 200.0).abs() < 2.0 && (by.y + 150.0).abs() < 2.0,
        "moved by {by:?}"
    );
    assert!(app.layout.menu_place(Pane::Section).offset.is_some());

    // Let go over the Explorer: it's a tab there, no longer over the view.
    assert!(!app.layout.is_open(Pane::Section));
    let explorer = panel_rect(&app, Pane::Explorer);
    let name = moved.min + egui::vec2(40.0, 14.0);
    drag(&mut app, &ctx, name, explorer.center());
    assert!(app.layout.is_open(Pane::Section), "docked as a tab");
    assert_eq!(
        panel_rect(&app, Pane::Section),
        explorer,
        "in the panel it was dropped on"
    );
    assert!(menu_rect(&ctx).is_none(), "docked, it isn't over the view");

    // Closing its tab puts it back over the view, where it was.
    app.layout.toggle(Pane::Section);
    frame(&mut app, &ctx, Vec::new());
    frame(&mut app, &ctx, Vec::new());
    let back = menu_rect(&ctx).expect("back over the view");
    assert!(
        (back.min - moved.min).length() < 2.0,
        "{back:?} vs {moved:?}"
    );
}

#[test]
fn a_dropped_menu_does_not_dock_over_the_scene_view() {
    let (mut app, ctx) = sectioned();
    let start = menu_rect(&ctx).unwrap();
    let name = start.min + egui::vec2(40.0, 14.0);
    let middle = scene_rect(&app).center();
    drag(&mut app, &ctx, name, middle);
    assert!(!app.layout.is_open(Pane::Section));
    assert!(menu_rect(&ctx).is_some());
}

#[test]
fn dock_and_close_are_in_every_menus_header_and_a_closed_menu_comes_back() {
    let (mut app, ctx) = sectioned();
    let start = menu_rect(&ctx).unwrap();
    let drawn = frame(&mut app, &ctx, Vec::new());
    let close = glyph(&drawn, start, icons::X);
    let dock = glyph(&drawn, start, icons::SIDEBAR_SIMPLE);
    assert!(
        close.x > dock.x && (close.y - dock.y).abs() < 2.0,
        "side by side"
    );
    assert!(close.y < start.min.y + 30.0, "in the header");
    click(&mut app, &ctx, close);
    assert!(app.layout.menu_place(Pane::Section).closed, "× closes it");
    assert!(menu_rect(&ctx).is_none());
    assert!(!app.layout.menu_shown(Pane::Section));
    frame(&mut app, &ctx, Vec::new());
    assert!(
        menu_rect(&ctx).is_none(),
        "it stays closed while its tool is on"
    );

    // The tool starting again brings it back.
    app.section = None;
    frame(&mut app, &ctx, Vec::new());
    app.section = Some(SectionCut::Below(3.0));
    frame(&mut app, &ctx, Vec::new());
    frame(&mut app, &ctx, Vec::new());
    assert!(menu_rect(&ctx).is_some(), "back when its tool starts again");

    // View > Panels > Tool Menus hides and shows it.
    app.layout.toggle_menu(Pane::Section);
    frame(&mut app, &ctx, Vec::new());
    assert!(menu_rect(&ctx).is_none());
    app.layout.toggle_menu(Pane::Section);
    frame(&mut app, &ctx, Vec::new());
    frame(&mut app, &ctx, Vec::new());
    assert_eq!(
        menu_rect(&ctx),
        Some(start),
        "shown again from the View menu, where it was"
    );

    // Dock puts it in a tab beside Properties.
    click(&mut app, &ctx, dock);
    assert!(app.layout.is_open(Pane::Section), "Dock makes it a tab");
    assert!(menu_rect(&ctx).is_none());
}

#[test]
fn a_menus_place_width_and_closing_are_kept_with_the_layout() {
    let mut layout = Layout::default();
    *layout.menu_place_mut(Pane::Sketch) = MenuPlace {
        offset: Some([120.0, 40.0]),
        width: Some(300.0),
        closed: false,
    };
    layout.menu_place_mut(Pane::Section).closed = true;
    let again = Layout::from_text(&layout.to_text());
    assert_eq!(
        again.menu_place(Pane::Sketch),
        layout.menu_place(Pane::Sketch)
    );
    assert!(again.menu_place(Pane::Section).closed);
    assert_eq!(again.menu_place(Pane::FloorPlan), MenuPlace::default());
    // A layout saved before tool menus had places still reads.
    let text = Layout::default().to_text();
    assert!(text.contains(",\"menus\":[]"), "{text}");
    let old = Layout::from_text(&text.replace(",\"menus\":[]", ""));
    assert_eq!(old.menu_place(Pane::Sketch), MenuPlace::default());
}

#[test]
fn a_menu_stays_on_the_scene_view_however_small_it_gets() {
    let area = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(400.0, 300.0));
    let size = egui::vec2(200.0, 120.0);
    let at = super::tool_panel::keep_on(area, egui::pos2(900.0, 900.0), size);
    assert_eq!(at, egui::pos2(300.0, 230.0));
    let at = super::tool_panel::keep_on(area, egui::pos2(-50.0, -50.0), size);
    assert_eq!(at, area.min);
    // Bigger than the view: its top-left corner stays on it.
    let big = egui::vec2(800.0, 800.0);
    assert_eq!(
        super::tool_panel::keep_on(area, egui::pos2(0.0, 0.0), big),
        area.min
    );
}

/// Each tool menu's tab, with its tool in use, drawn in a column 260
/// points wide and a strip 260 tall, keeps everything inside it.
#[test]
fn every_tool_menus_tab_fits_a_narrow_column_and_a_short_strip() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let pad = app
        .world
        .get(app.world.workspace())
        .and_then(|workspace| workspace.children().last().copied())
        .expect("the example has parts");
    app.select_clicked(Some(pad), egui::Modifiers::NONE, None, false);
    app.section = Some(SectionCut::Below(3.0));
    for pane in Pane::TOOL_MENUS.iter().copied() {
        if pane == Pane::FloorPlan {
            // Its own test fits it (floor_plan_panel_tests.rs).
            continue;
        }
        for tool in [Tool::Move, Tool::Paint] {
            if pane != Pane::ToolOptions && tool != Tool::Move {
                continue;
            }
            app.tool = tool;
            for size in [egui::vec2(260.0, 900.0), egui::vec2(900.0, 260.0)] {
                let mut fit = None;
                let ctx = crate::theme::test_context();
                for _ in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let _ = crate::theme::run(&ctx, input, |ui| {
                        let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 6));
                        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
                            let room = ui.max_rect();
                            match pane {
                                Pane::ToolOptions => app.tool_options_pane(ui),
                                Pane::Sketch => app.sketch_pane(ui),
                                Pane::PhysicsDrop => app.physics_drop_pane(ui),
                                Pane::Section => app.section_pane(ui),
                                Pane::LaneLines => app.lane_lines_pane(ui),
                                _ => unreachable!(),
                            }
                            fit = Some((ui.min_rect(), room));
                        });
                    });
                }
                let (used, room) = fit.unwrap();
                assert!(
                    used.width() <= room.width() + 0.5 && used.height() <= room.height() + 0.5,
                    "{pane:?} ({tool:?}) at {size:?} drew {:?} in {:?}",
                    used.size(),
                    room.size()
                );
            }
        }
    }
}

/// While Properties shows, a tool's options are at its top, not over the
/// Scene view, and the selection's properties are under them; put the
/// tool down and they go (coordinator 2026-12-29: tools in the bar at the
/// bottom, their options in Properties).
#[test]
fn a_tools_options_are_at_the_top_of_properties_while_it_is_in_use() {
    let mut app = EditorApp::new(Some(&example("touched")));
    assert!(app.layout.is_open(Pane::Properties));
    let part = app
        .world
        .get(app.world.workspace())
        .and_then(|workspace| workspace.children().first().copied())
        .expect("a part in the Workspace");
    app.select_from_viewport(Some(part));
    app.section = Some(SectionCut::Below(3.0));
    let ctx = crate::theme::test_context();
    let mut drawn = frame(&mut app, &ctx, Vec::new());
    for _ in 0..3 {
        drawn = frame(&mut app, &ctx, Vec::new());
    }
    assert!(menu_rect(&ctx).is_none(), "not over the Scene view");
    let properties = panel_rect(&app, Pane::Properties);
    let texts = super::tests::drawn_texts(&drawn);
    let at = |part: &str| {
        texts
            .iter()
            .find(|(text, at)| text.contains(part) && properties.contains(*at))
            .map(|(_, at)| at.y)
    };
    let section = at("Height").expect("the Section's rows in Properties");
    let name = app.world.get(part).unwrap().name().to_owned();
    let selection = at(&name).expect("the selection's properties too");
    assert!(section < selection, "the tool's options first");

    // Put down: Properties is the selection's alone again.
    app.section = None;
    for _ in 0..3 {
        drawn = frame(&mut app, &ctx, Vec::new());
    }
    let texts = super::tests::drawn_texts(&drawn);
    assert!(
        !texts
            .iter()
            .any(|(text, at)| text == "Height" && properties.contains(*at)),
        "gone with the tool"
    );
}

/// The Terrain Studio has no tab of its own (2026-12-29): the ribbon's
/// Terrain button shows its rows at the top of Properties, over the
/// selected terrain's own, and pressing it again puts them away.
#[test]
fn the_terrain_studio_is_at_the_top_of_properties_with_no_tab_of_its_own() {
    let mut app = EditorApp::new(Some(&example("caves")));
    assert!(app.layout.is_open(Pane::Properties));
    assert!(!app.layout.is_open(Pane::Terrain));
    let terrain = app
        .world
        .all_of(ClassName::Terrain)
        .next()
        .expect("a terrain");
    app.select_from_viewport(Some(terrain));
    app.show_terrain_studio();
    let ctx = crate::theme::test_context();
    let mut drawn = frame(&mut app, &ctx, Vec::new());
    for _ in 0..3 {
        drawn = frame(&mut app, &ctx, Vec::new());
    }
    assert!(!app.layout.is_open(Pane::Terrain), "no tab opened");
    let properties = panel_rect(&app, Pane::Properties);
    let texts = super::tests::drawn_texts(&drawn);
    let at = |part: &str| {
        texts
            .iter()
            .find(|(text, at)| text.ends_with(part) && properties.contains(*at))
            .map(|(_, at)| at.y)
    };
    let studio = at("Terrain Studio").expect("the studio in Properties");
    // At the top: the selected terrain's own rows are under it (scrolled
    // to, as the studio takes most of the column).
    assert!(
        studio < properties.top() + 80.0,
        "the studio at the top of Properties: {studio} in {properties:?}"
    );
    // The terrain's own rows are folded to one line under it, so the
    // studio has the room (2026-12-29 review), until that line is clicked.
    let own = |texts: &[(String, egui::Pos2)]| {
        texts
            .iter()
            .find(|(text, at)| text.ends_with("own properties") && properties.contains(*at))
            .map(|(_, at)| *at)
    };
    let rows = |texts: &[(String, egui::Pos2)]| {
        texts
            .iter()
            .any(|(text, at)| text == "Filter properties" && properties.contains(*at))
    };
    let line = own(&texts).expect("the terrain's rows folded to a line");
    assert!(!rows(&texts), "its rows are folded");
    click(&mut app, &ctx, line + egui::vec2(30.0, 6.0));
    for _ in 0..3 {
        drawn = frame(&mut app, &ctx, Vec::new());
    }
    let texts = super::tests::drawn_texts(&drawn);
    assert!(rows(&texts), "a click shows them");
    app.hide_terrain_studio();
    for _ in 0..3 {
        drawn = frame(&mut app, &ctx, Vec::new());
    }
    let texts = super::tests::drawn_texts(&drawn);
    assert!(
        !texts
            .iter()
            .any(|(text, at)| text.ends_with("Terrain Studio") && properties.contains(*at)),
        "put away"
    );
}

/// In a new project with nothing selected, the studio's Create terrain is
/// on screen: the scene's settings fold to one line under it rather than
/// taking the column (2026-12-29 beginner's pass: only the size rows
/// showed, the button below the screen).
#[test]
fn a_new_projects_terrain_studio_shows_create_terrain_over_the_scenes_settings() {
    let parent = std::env::temp_dir().join(format!("axcenity-new-studio-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "New").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.selection.clear();
    app.show_terrain_studio();
    let ctx = crate::theme::test_context();
    let mut drawn = frame(&mut app, &ctx, Vec::new());
    for _ in 0..3 {
        drawn = frame(&mut app, &ctx, Vec::new());
    }
    let properties = panel_rect(&app, Pane::Properties);
    let texts = super::tests::drawn_texts(&drawn);
    let shown = |part: &str| {
        texts
            .iter()
            .any(|(text, at)| text.ends_with(part) && properties.contains(*at))
    };
    assert!(shown("Create terrain"), "{texts:?}");
    assert!(shown("The scene's settings"), "{texts:?}");
    assert!(!shown("Day and night cycle"), "the scene's rows are folded");
    // They come back by themselves once the studio is put away.
    app.hide_terrain_studio();
    for _ in 0..3 {
        drawn = frame(&mut app, &ctx, Vec::new());
    }
    let texts = super::tests::drawn_texts(&drawn);
    assert!(
        texts
            .iter()
            .any(|(text, at)| text.ends_with("Day and night cycle") && properties.contains(*at)),
        "{texts:?}"
    );
    let _ = std::fs::remove_dir_all(parent);
}

/// The Transit panel is at the top of Properties while a line is edited,
/// and keeps the line it's making while the railway just drawn is
/// selected; with Properties closed it's a tab.
#[test]
fn the_transit_panel_is_at_the_top_of_properties_while_a_line_is_edited() {
    let mut app = EditorApp::new(Some(&example("part")));
    let ctx = crate::theme::test_context();
    let draw = |app: &mut EditorApp| {
        let _ = frame(app, &ctx, Vec::new());
    };
    app.insert_transit_line(axcenity_procedural::transit::Mode::Metro);
    let line = app.selected.expect("the new line");
    assert!(!app.layout.is_open(Pane::Lines), "no tab beside Properties");
    draw(&mut app);
    draw(&mut app);
    assert!(app.transit.in_properties);
    assert_eq!(app.tool_options_now(&ctx), Some(Pane::Lines));
    // Something else selected while a step is going: still that line.
    app.transit.adding = true;
    app.select_from_viewport(Some(app.world.workspace()));
    draw(&mut app);
    assert_eq!(app.edited_line(), Some(line));
    // Done, nothing of it selected: Properties is the selection's again.
    app.transit.adding = false;
    draw(&mut app);
    draw(&mut app);
    assert!(!app.transit.in_properties);
    assert_eq!(app.tool_options_now(&ctx), None);
    // Properties closed: the tab.
    app.layout.toggle(Pane::Properties);
    app.insert_transit_line(axcenity_procedural::transit::Mode::Metro);
    assert!(app.layout.is_open(Pane::Lines));
}

/// The right column folds to a strip from the button on its tab bar; the
/// Scene takes the room; selecting slides nothing out; a strip tab slides
/// its panel out over the Scene, and a click in the Scene puts it back.
#[test]
fn the_right_column_folds_to_a_strip_and_a_tab_slides_its_panel_out() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let ctx = crate::theme::test_context();
    for _ in 0..2 {
        frame(&mut app, &ctx, Vec::new());
    }
    let wide = scene_rect(&app).width();
    let bar = panel_rect(&app, Pane::Explorer);
    let size = crate::layout::TAB_BAR_HEIGHT - 8.0;
    let fold = egui::pos2(
        bar.right() - 4.0 - size / 2.0,
        bar.top() + crate::layout::TAB_BAR_HEIGHT / 2.0,
    );
    click(&mut app, &ctx, fold);
    assert!(app.layout.is_folded(), "the tab bar's fold button");
    assert_eq!(
        app.layout.folded_panes(),
        [Pane::Explorer, Pane::Properties]
    );
    let mut drawn = frame(&mut app, &ctx, Vec::new());
    assert!(app.fold_strip.is_positive());
    assert!(
        scene_rect(&app).width() > wide + 200.0,
        "the Scene takes the room"
    );

    // Selecting slides nothing out.
    let part = app
        .world
        .get(app.world.workspace())
        .and_then(|workspace| workspace.children().first().copied())
        .expect("a part");
    app.select_from_viewport(Some(part));
    for _ in 0..3 {
        drawn = frame(&mut app, &ctx, Vec::new());
    }
    assert_eq!(app.layout.slid(), None);

    // Its tab slides Properties out over the Scene, with the selection.
    let tab = glyph(&drawn, app.fold_strip, Pane::Properties.icon());
    click(&mut app, &ctx, tab);
    assert_eq!(app.layout.slid(), Some(Pane::Properties));
    for _ in 0..12 {
        drawn = frame(&mut app, &ctx, Vec::new());
    }
    let name = app.world.get(part).unwrap().name().to_owned();
    let scene = scene_rect(&app);
    let shown = super::tests::drawn_texts(&drawn)
        .into_iter()
        .find(|(text, at)| *text == name && scene.contains(*at) && at.x > scene.center().x);
    assert!(shown.is_some(), "Properties over the Scene's right side");

    // A click in the Scene: it slides back.
    click(&mut app, &ctx, scene.left_center() + egui::vec2(80.0, 0.0));
    assert_eq!(app.layout.slid(), None);
    assert!(app.layout.is_folded(), "still folded");

    // The strip's last button unfolds it.
    app.layout.unfold();
    frame(&mut app, &ctx, Vec::new());
    assert!(app.layout.dock.find_tab(&Pane::Properties).is_some());
    assert_eq!(app.fold_strip, egui::Rect::NOTHING);
}
