//! The Place panel: its pieces, search and groups, Recent, and placing an
//! armed piece where the mouse points.

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_procedural::street_kit::KIT;
use axcenity_render::glam::{DVec3, Vec3};

use super::*;

fn names(sections: &[(String, Vec<Item>)]) -> Vec<&'static str> {
    sections
        .iter()
        .flat_map(|(_, items)| items.iter().map(|item| item.piece))
        .collect()
}

#[test]
fn every_street_piece_is_listed_once_in_its_section_in_kit_order() {
    let browser = PlaceBrowser::default();
    let shown = browser.shown();
    let listed = names(&shown);
    // Roads' pieces first, then Trains', then Buses', each in the kit's
    // order.
    let of = |groups: &[&str]| -> Vec<&str> {
        KIT.iter()
            .filter(|piece| groups.contains(&piece.group))
            .map(|piece| piece.name)
            .collect()
    };
    let (trains, buses) = (["Railroad crossing"], ["Transit stop"]);
    let roads: Vec<&str> = KIT
        .iter()
        .map(|piece| piece.group)
        .filter(|group| !trains.contains(group) && !buses.contains(group))
        .collect();
    let kit: Vec<&str> = [of(&roads), of(&trains), of(&buses)].concat();
    assert_eq!(listed, kit);
    assert_eq!(listed.len(), KIT.len());
    // Each section is one run, in the kit's order of groups.
    let sections: Vec<&str> = shown.iter().map(|(name, _)| name.as_str()).collect();
    let mut groups = roads.clone();
    groups.dedup();
    assert_eq!(Category::Roads.sections(), groups);
    assert_eq!(Category::Trains.sections(), trains);
    assert_eq!(Category::Buses.sections(), buses);
    groups.extend(trains);
    groups.extend(buses);
    assert_eq!(sections, groups);
    // Every piece has a name of its own, not the fallback.
    for item in items() {
        assert_ne!(item.name(), "Street piece", "{} has no name", item.piece);
    }
}

#[test]
fn a_search_finds_pieces_by_any_word_of_their_name_section_or_what_they_are() {
    let mut browser = PlaceBrowser {
        search: "HYDRANT".to_owned(),
        ..PlaceBrowser::default()
    };
    // Its section's name finds the whole section, whatever the case.
    assert_eq!(
        names(&browser.shown()),
        [
            "FireHydrant",
            "HydrantMarker",
            "ValveLid",
            "CurbPaintFireLane",
            "CurbPaintNoParking"
        ],
    );
    browser.search = "blue marker".to_owned();
    assert_eq!(names(&browser.shown()), ["HydrantMarker"], "every word");
    browser.search = "parking meter".to_owned();
    assert_eq!(
        names(&browser.shown()),
        ["ParkingMeter", "DoubleParkingMeter"]
    );
    // A section's name finds all of it.
    browser.search = "railroad".to_owned();
    assert_eq!(names(&browser.shown()).len(), 4);
    browser.search = "nothing like this".to_owned();
    assert!(browser.shown().is_empty());
    // A search looks everywhere, whatever shelf is picked.
    browser.shelf = Shelf::Section("Parking");
    browser.search = "mailbox".to_owned();
    assert_eq!(
        names(&browser.shown()),
        ["RuralMailbox", "GalvanizedRuralMailbox"]
    );
    browser.search.clear();
    assert!(
        browser
            .shown()
            .iter()
            .all(|(_, items)| items.iter().all(|item| item.section == "Parking"))
    );
}

#[test]
fn recent_keeps_the_last_pieces_used_first_once_each() {
    let ctx = egui::Context::default();
    let mut browser = PlaceBrowser {
        shelf: Shelf::Recent,
        ..PlaceBrowser::default()
    };
    assert!(browser.shown().is_empty(), "nothing used yet");
    browser.used(&ctx, "FireHydrant");
    browser.used(&ctx, "BusShelter");
    browser.used(&ctx, "FireHydrant");
    assert_eq!(names(&browser.shown()), ["FireHydrant", "BusShelter"]);
    for piece in KIT.iter().map(|piece| piece.name) {
        browser.used(&ctx, piece);
    }
    assert_eq!(browser.recent.len(), RECENT);
    // Read back in a new session's panel.
    let mut again = PlaceBrowser::default();
    again.read_recent(&ctx);
    assert_eq!(again.recent, browser.recent);
}

#[test]
fn the_grid_has_two_columns_in_a_narrow_panel_and_more_as_it_widens() {
    assert_eq!(columns(244.0, 6.0), 2);
    assert_eq!(columns(120.0, 6.0), 2, "never fewer than two");
    assert_eq!(columns(370.0, 6.0), 3);
    assert_eq!(columns(600.0, 6.0), 5);
}

#[test]
fn a_piece_faces_the_way_it_is_turned_toward() {
    for toward in [
        DVec3::new(0.0, 0.0, -1.0),
        DVec3::new(1.0, 5.0, 0.0),
        DVec3::new(-3.0, 0.0, 4.0),
    ] {
        let yaw = yaw_facing(toward);
        let turn = axcenity_procedural::rotation_from_orientation(Vec3::new(0.0, yaw as f32, 0.0));
        let front = turn * Vec3::NEG_Z;
        let want = toward.with_y(0.0).normalize().as_vec3();
        assert!(front.abs_diff_eq(want, 1e-4), "{toward}: {front} vs {want}");
    }
}

/// An app with a flat floor to place on and the mouse pointing down at
/// `at` on it.
fn app_pointing_at(at: Vec3) -> EditorApp {
    let mut app = EditorApp::new(None);
    let floor = app.world.create(ClassName::Part).unwrap();
    for (name, value) in [
        (
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(2000.0, 1.0, 2000.0)),
        ),
        (
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, -0.5, 0.0)),
        ),
        ("Anchored", Value::Bool(true)),
    ] {
        app.world.set_property(floor, name, value).unwrap();
    }
    let workspace = app.world.workspace();
    app.world.set_name(floor, "Floor").unwrap();
    app.world.set_parent(floor, Some(workspace)).unwrap();
    point_at(&mut app, at);
    app
}

fn point_at(app: &mut EditorApp, at: Vec3) {
    app.viewport.pointer_ray = Some(axcenity_scene::Ray {
        origin: at + Vec3::Y * 50.0,
        direction: Vec3::NEG_Y,
    });
}

fn fixtures(app: &EditorApp) -> Vec<InstanceId> {
    app.world
        .descendants(app.world.workspace())
        .into_iter()
        .filter(|&id| {
            app.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::StreetFixture)
        })
        .collect()
}

#[test]
fn an_armed_piece_has_a_ghost_under_the_mouse_and_a_click_places_it_there() {
    let ctx = egui::Context::default();
    let mut app = app_pointing_at(Vec3::new(10.0, 0.0, 20.0));
    app.arm_piece("FireHydrant");
    assert!(
        app.tool_armed(),
        "Esc puts it down before clearing the selection"
    );
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().expect("a ghost under the mouse");
    assert!(ghost.verdict.fits());
    assert!(!ghost.pieces.is_empty(), "drawn as it will look");
    assert_eq!(ghost.label.as_ref().unwrap().1, "Fire hydrant");
    let pose = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert!(pose.foot.abs_diff_eq(DVec3::new(10.0, 0.0, 20.0), 1e-4));

    app.place_armed_piece(&ctx);
    let placed = fixtures(&app);
    assert_eq!(placed.len(), 1);
    assert_eq!(app.history.undo_label(), Some("Insert Fire hydrant"));
    assert_eq!(app.place.recent, ["FireHydrant"]);
    assert!(app.placing.is_some(), "it stays armed for the next");
    // Its foot is where the mouse was (its box's middle above it).
    let position = app
        .world
        .get(placed[0])
        .and_then(|i| i.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    assert!((position.x - 10.0).abs() < 0.5 && (position.z - 20.0).abs() < 0.5);

    // On the same spot again, it would go into the one placed: red, with
    // its name, and a click places nothing.
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().unwrap();
    assert_eq!(ghost.verdict.reason(), Some("Overlaps Fire hydrant"));
    app.place_armed_piece(&ctx);
    assert_eq!(fixtures(&app).len(), 1);

    // , and . turn it a step at a time.
    app.placing.as_mut().unwrap().turn += TURN_STEP;
    point_at(&mut app, Vec3::new(30.0, 0.0, 20.0));
    app.update_place_ghost();
    let turned = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert!(turned.verdict.fits());
    assert_eq!(turned.yaw % TURN_STEP, 0.0);

    // Off the ground, no ghost and no place.
    app.viewport.pointer_ray = Some(axcenity_scene::Ray {
        origin: Vec3::new(0.0, 50.0, 0.0),
        direction: Vec3::Y,
    });
    app.update_place_ghost();
    assert!(app.viewport.ghost.ghost().is_none());

    app.put_piece_down();
    assert!(app.placing.is_none());
    assert!(!app.tool_armed());
}

#[test]
fn a_pole_placed_with_a_pole_selected_is_strung_back_to_it() {
    let ctx = egui::Context::default();
    let mut app = app_pointing_at(Vec3::new(0.0, 0.0, 0.0));
    app.arm_piece("WoodUtilityPole");
    app.update_place_ghost();
    app.place_armed_piece(&ctx);
    let first = app.selected.expect("the pole placed is selected");
    // The next click, a span on, strings it back to the first.
    point_at(&mut app, Vec3::new(100.0, 0.0, 0.0));
    app.update_place_ghost();
    let pose = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert_eq!(pose.lines_to, Some(first));
    let ghost = app.viewport.ghost.ghost().unwrap();
    assert_eq!(ghost.lines.len(), 1, "a line back to the first pole");
    app.place_armed_piece(&ctx);
    let second = app.selected.unwrap();
    assert_ne!(second, first);
    assert_eq!(
        app.world.get(second).and_then(|i| i.property("LinesTo")),
        Some(&Value::Instance(Some(first)))
    );
    // Its line runs along its Z, as a pole strung on does.
    let orientation = app
        .world
        .get(second)
        .and_then(|i| i.property("Orientation"))
        .and_then(Value::as_vector3)
        .unwrap();
    let turn = axcenity_procedural::rotation_from_orientation(Vec3::new(0.0, orientation.y, 0.0));
    assert!((turn * Vec3::Z).x.abs() > 0.99, "{orientation:?}");

    // Too far for one span, a new line starts; a hydrant has no lines.
    point_at(&mut app, Vec3::new(100.0, 0.0, 400.0));
    app.update_place_ghost();
    assert_eq!(
        app.placing.as_ref().unwrap().at.as_ref().unwrap().lines_to,
        None
    );
    app.arm_piece("FireHydrant");
    point_at(&mut app, Vec3::new(130.0, 0.0, 0.0));
    app.update_place_ghost();
    assert_eq!(
        app.placing.as_ref().unwrap().at.as_ref().unwrap().lines_to,
        None
    );
}

#[test]
fn clicking_the_armed_piece_again_puts_it_down() {
    let mut app = EditorApp::new(None);
    app.arm_piece("BusShelter");
    assert_eq!(app.armed_piece(), Some("BusShelter"));
    app.arm_piece("BikeRack");
    assert_eq!(app.placing.as_ref().map(|p| p.piece), Some("BikeRack"));
    app.arm_piece("BikeRack");
    assert!(app.placing.is_none());
    // Another tool that takes the left button puts it down too.
    app.arm_piece("BikeRack");
    app.put_left_button_tools_away();
    assert!(app.placing.is_none());
}

#[test]
fn a_piece_dropped_in_the_scene_stands_where_it_was_let_go() {
    let ctx = egui::Context::default();
    let mut app = app_pointing_at(Vec3::ZERO);
    app.drop_piece(&ctx, "LitterBin", Vec3::new(-5.0, 0.0, 8.0));
    let placed = fixtures(&app);
    assert_eq!(placed.len(), 1);
    assert_eq!(app.history.undo_label(), Some("Insert Litter bin"));
    assert_eq!(app.place.recent, ["LitterBin"]);
}

#[test]
fn street_kit_opens_the_place_panel_on_the_street_pieces() {
    let mut app = EditorApp::new(None);
    assert!(!app.layout.is_open(Pane::Place), "it starts closed");
    app.place.search = "bus".to_owned();
    app.open_place(Some(Shelf::Category(Category::Roads)));
    assert!(app.layout.is_open(Pane::Place));
    assert_eq!(app.place.shelf, Shelf::Category(Category::Roads));
    assert!(app.place.search.is_empty());
}

/// The panel drawn wide (groups down the side) and narrow (chips), each
/// with every tile's picture drawn: with `AXCENITY_SNAPSHOTS` naming a
/// folder, saved there to look at. Draws every piece on the GPU, so it's
/// slow on a software one (lavapipe): run it on its own.
#[test]
#[ignore]
fn place_panel_pictures() {
    let Some(dir) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) else {
        eprintln!("set AXCENITY_SNAPSHOTS to a folder");
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    // Kept between runs, so a run stopped part way (the cloud's software
    // GPU runs short of memory) picks up from the pictures already cached.
    let project = std::env::temp_dir().join("axcenity-place-panel-pictures");
    if !project.join("world.json").exists() {
        let copy = crate::app::tests::copy_of_example("touched", "place-panel");
        let _ = std::fs::remove_dir_all(&project);
        std::fs::rename(&copy, &project).expect("the copy moves");
    }
    for (name, width, height) in [("wide", 560.0, 3300.0), ("narrow", 270.0, 4000.0)] {
        // An app of its own for each: its pictures are textures of the
        // recorder's own context (the second reads them from the cache).
        let mut app = EditorApp::new(Some(&project));
        let mut recorder =
            crate::snapshot::Recorder::new(egui::vec2(width, height)).expect("a GPU");
        let waiting = std::cell::Cell::new(usize::MAX);
        let mut failed = Vec::new();
        let mut show = |ui: &mut egui::Ui, render_state: &eframe::egui_wgpu::RenderState| {
            ui.ctx().set_pixels_per_point(2.0);
            app.asset_browser.render_state = Some(render_state.clone());
            let palette = theme::palette(ui.ctx());
            let frame = egui::Frame::new()
                .fill(palette.panel)
                .inner_margin(egui::Margin::symmetric(8, 6));
            egui::CentralPanel::default()
                .frame(frame)
                .show(ui, |ui| app.place_pane(ui));
            failed = items()
                .filter_map(|item| {
                    let why = app.asset_browser.piece_picture_failed(item.piece)?;
                    Some(format!("{}: {why}", item.piece))
                })
                .collect();
            waiting.set(
                items()
                    .filter(|item| {
                        app.asset_browser.piece_picture_failed(item.piece).is_none()
                            && app
                                .asset_browser
                                .piece_picture(ui.ctx(), item.piece)
                                .is_none()
                    })
                    .count(),
            );
        };
        let started = std::time::Instant::now();
        loop {
            recorder.frame(Vec::new(), &mut show);
            let waiting = waiting.get();
            if waiting == 0 {
                break;
            }
            assert!(
                started.elapsed().as_secs() < 3600,
                "{waiting} pictures still not drawn"
            );
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        recorder.idle(3, &mut show);
        recorder.save(&dir.join(format!("place-panel-{name}.png")), &[]);
        assert!(failed.is_empty(), "{failed:?}");
    }
}
