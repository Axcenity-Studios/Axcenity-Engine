//! The user's own road kinds: saved, listed in every project, drawn,
//! changed, copied, shared and deleted without breaking a road.

use std::path::PathBuf;

use axcenity_core::Value;
use axcenity_procedural::paths::{Line, Surface};
use axcenity_procedural::{PathPreset, PathSettings};
use axcenity_render::glam::Vec3;

use super::*;

/// A folder of its own for a test's kinds.
fn kinds_folder(test: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("axcenity-road-kinds-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

/// An editor with its own folder of kinds and no project.
fn editor(test: &str) -> (EditorApp, PathBuf) {
    let folder = kinds_folder(test);
    let mut app = EditorApp::new(None);
    app.set_road_kinds_folder(Some(folder.clone()));
    (app, folder)
}

const POINTS: [Vec3; 3] = [
    Vec3::new(-40.0, 0.0, 0.0),
    Vec3::new(0.0, 0.0, 0.0),
    Vec3::new(40.0, 0.0, 8.0),
];

fn property(app: &EditorApp, path: InstanceId, name: &str) -> Option<Value> {
    app.world.get(path)?.property(name).cloned()
}

/// A kind holds every option of the Roads panel, so it gives them all
/// back, through its file too.
#[test]
fn a_kind_gives_back_the_options_it_was_saved_with() {
    for preset in PathPreset::ALL {
        let options = RoadOptions::of(preset);
        let kind = RoadKind::new("Mine", &options, KindIcon::Drawn);
        assert_eq!(kind.base(), preset);
        assert_eq!(kind.options(), options, "{preset:?}");
        let text = serde_json::to_string(&kind).unwrap();
        let read: RoadKind = serde_json::from_str(&text).unwrap();
        assert_eq!(read, kind);
    }
    // A setting a kind's file doesn't have (one added later) is its base
    // kind's.
    let mut kind = RoadKind::new(
        "Mine",
        &RoadOptions::of(PathPreset::Street),
        KindIcon::Drawn,
    );
    kind.settings.remove("SidewalkWidth");
    assert_eq!(
        kind.options().sidewalk,
        RoadOptions::of(PathPreset::Street).sidewalk
    );
    // Ids differ even for the same name, and stay file-safe.
    let (a, b) = (new_id("Tree / Avenue"), new_id("Tree / Avenue"));
    assert_ne!(a, b);
    assert!(a.starts_with("tree-avenue-"), "{a}");
}

/// The Roads panel's new rows change what a road is laid in and painted
/// with, and a built-in kind's own options set them as before.
#[test]
fn the_surface_and_paint_options_reach_the_road() {
    let road = RoadOptions::of(PathPreset::Road);
    assert_eq!(road.surface, Surface::Asphalt);
    assert_eq!(road.center_line, Line::Dashed);
    assert!(road.edge_lines);
    let mut options = road.clone();
    options.surface = Surface::Concrete;
    options.center_line = Line::Solid;
    options.line_color = super::super::road_panel::WHITE_LINE;
    options.edge_lines = false;
    let properties = options.properties();
    let get = |name: &str| {
        properties
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(
        get("Surface"),
        Some(Value::EnumItem(EnumItem {
            enum_name: "TerrainPathSurface".to_owned(),
            item: "Concrete".to_owned()
        }))
    );
    assert_eq!(get("EdgeLines"), Some(Value::Bool(false)));
    assert_eq!(
        get("CenterLineColor"),
        Some(Value::Color3(super::super::road_panel::WHITE_LINE))
    );
    // Two lanes each way of a dashed road are kept apart by a double line.
    let mut wide = road;
    wide.lanes = 2;
    assert!(wide.properties().contains(&(
        "CenterLine",
        Value::EnumItem(EnumItem {
            enum_name: "TerrainPathLine".to_owned(),
            item: "DoubleSolid".to_owned()
        })
    )));
}

/// Saved from the panel's options, a kind is under My kinds (in every
/// editor that reads the same folder), draws a road with its settings
/// linked to it, and a change to it leaves that road alone until the
/// user updates it, in one undo step.
#[test]
fn a_saved_kind_draws_roads_that_keep_their_look_until_updated() {
    let (mut app, folder) = editor("draw");
    app.toggle_road_tool(PathPreset::Street);
    app.road_options.width = 30.0;
    app.road_options.surface = Surface::Concrete;
    app.road_options.lanes = 2;
    let id = app
        .save_new_road_kind("Avenue", KindIcon::Drawn, None)
        .unwrap();
    assert!(folder.join(format!("{id}{KIND_FILE}")).exists());
    assert_eq!(app.road_kind.as_deref(), Some(id.as_str()));
    // Its name can't be taken twice, nor a built-in kind's.
    assert!(
        app.save_new_road_kind("avenue", KindIcon::Drawn, None)
            .is_err()
    );
    assert!(
        app.save_new_road_kind("Street", KindIcon::Drawn, None)
            .is_err()
    );

    // Another editor (another project) lists it.
    let mut other = EditorApp::new(None);
    other.set_road_kinds_folder(Some(folder.clone()));
    assert_eq!(other.road_kinds.mine.len(), 1);
    assert_eq!(other.road_kinds.mine[0].name, "Avenue");

    // Drawn: a road with its settings, linked to it.
    app.pick_built_in_kind(PathPreset::Road);
    assert_eq!(app.road_kind, None);
    app.pick_own_kind(&id);
    assert_eq!(app.road_tool, Some(PathPreset::Street));
    assert_eq!(app.road_options.width, 30.0);
    let path = app.draw_road(PathPreset::Street, &POINTS).unwrap();
    assert_eq!(property(&app, path, "Width"), Some(Value::Number(30.0)));
    assert_eq!(
        app.world.get(path).unwrap().attribute(ATTRIBUTE),
        Some(&Value::String(id.clone()))
    );
    assert_eq!(app.roads_made_as(&id), vec![path]);

    // Changed: the road keeps its width until it's updated.
    app.road_options.width = 40.0;
    app.save_road_kind_changes().unwrap();
    assert_eq!(app.road_kind_update.as_deref(), Some(id.as_str()));
    assert_eq!(property(&app, path, "Width"), Some(Value::Number(30.0)));
    assert_eq!(app.update_roads_made_as(&id), 1);
    assert_eq!(property(&app, path, "Width"), Some(Value::Number(40.0)));
    assert_eq!(app.history.undo_label(), Some("Update 1 Avenue"));
    app.undo();
    assert_eq!(property(&app, path, "Width"), Some(Value::Number(30.0)));

    // Deleted: the road keeps its look.
    app.delete_road_kind(&id);
    assert!(app.road_kinds.mine.is_empty());
    assert!(!folder.join(format!("{id}{KIND_FILE}")).exists());
    assert_eq!(property(&app, path, "Width"), Some(Value::Number(30.0)));
    assert!(PathSettings::of(app.world.get(path).unwrap()).is_some());
    let _ = fs::remove_dir_all(folder);
}

/// A road in the scene's options become the panel's, saved as a kind;
/// the kind is renamed, copied, exported and imported, and a selected
/// road made that kind.
#[test]
fn kinds_start_from_a_road_and_are_renamed_copied_and_shared() {
    let (mut app, folder) = editor("manage");
    app.toggle_road_tool(PathPreset::Trail);
    let trail = app.draw_road(PathPreset::Trail, &POINTS).unwrap();
    let _ = app.world.set_property(trail, "Width", Value::Number(5.5));
    app.toggle_road_tool(PathPreset::Trail);
    app.select_from_viewport(Some(trail));
    assert_eq!(app.selected_roads(), vec![trail]);
    assert!(app.copy_selected_road_options());
    assert_eq!(app.road_options.kind, PathPreset::Trail);
    assert_eq!(app.road_options.width, 5.5);
    let id = app
        .save_new_road_kind(
            "Wide Trail",
            KindIcon::Symbol {
                icon: "TREE".to_owned(),
                color: ICON_COLORS[2],
            },
            None,
        )
        .unwrap();

    // Renamed: same id, so roads stay linked.
    app.change_road_kind(&id, "Forest Trail", KindIcon::Drawn, None)
        .unwrap();
    assert_eq!(app.road_kinds.get(&id).unwrap().name, "Forest Trail");
    assert_eq!(app.road_kinds.get(&id).unwrap().icon, KindIcon::Drawn);

    // Copied: its own id, the next free name, picked to draw.
    let copy = app.duplicate_road_kind(&id).unwrap();
    assert_ne!(copy, id);
    assert_eq!(app.road_kinds.get(&copy).unwrap().name, "Forest Trail 2");
    assert_eq!(app.road_kind.as_deref(), Some(copy.as_str()));

    // Exported and imported into another user's kinds.
    let export = folder.join("shared");
    fs::create_dir_all(&export).unwrap();
    let file = export.join(format!("Forest Trail{KIND_FILE}"));
    app.export_road_kind(&id, &file).unwrap();
    let (mut theirs, their_folder) = editor("manage-theirs");
    assert_eq!(theirs.import_road_kinds(&[file]), ["Forest Trail"]);
    assert!(theirs.road_kinds.get(&id).is_some());

    // The selected road made the copy, in one undo step.
    app.road_kind = Some(copy.clone());
    assert_eq!(app.make_selected_roads(&copy), 1);
    assert_eq!(
        app.world.get(trail).unwrap().attribute(ATTRIBUTE),
        Some(&Value::String(copy.clone()))
    );
    assert_eq!(property(&app, trail, "Width"), Some(Value::Number(5.5)));
    app.undo();
    assert_eq!(app.world.get(trail).unwrap().attribute(ATTRIBUTE), None);
    let _ = fs::remove_dir_all(folder);
    let _ = fs::remove_dir_all(their_folder);
}

/// Lines changed one by one on a road (its `LineMarkings`) go with its
/// options into a kind and onto the roads drawn as it, the whole-line
/// ones only: a change along a stretch stays with the road it's on.
#[test]
fn a_kind_keeps_the_lines_changed_on_the_road_it_came_from() {
    let (mut app, folder) = editor("lines");
    app.toggle_road_tool(PathPreset::Road);
    let road = app.draw_road(PathPreset::Road, &POINTS).unwrap();
    let marks = |text: &str| Value::String(text.to_owned());
    let _ = app.world.set_property(
        road,
        "LineMarkings",
        marks("Center: Solid White; EdgeL 0-1: None"),
    );
    app.toggle_road_tool(PathPreset::Road);
    app.select_from_viewport(Some(road));
    assert!(app.copy_selected_road_options());
    assert_eq!(app.road_options.line_markings, "Center: Solid White");
    let id = app
        .save_new_road_kind("White Line Road", KindIcon::Drawn, None)
        .unwrap();
    assert_eq!(
        app.road_kinds.get(&id).unwrap().options().line_markings,
        "Center: Solid White"
    );

    // Drawn as it: the same whole-line change.
    let drawn = app.draw_road(PathPreset::Road, &POINTS).unwrap();
    assert_eq!(
        property(&app, drawn, "LineMarkings"),
        Some(marks("Center: Solid White"))
    );

    // The road it came from made that kind: its stretch stays, after the
    // kind's lines.
    let _ = app.world.set_property(
        road,
        "LineMarkings",
        marks("Center: Dashed; EdgeL 0-1: None"),
    );
    app.toggle_road_tool(PathPreset::Road);
    app.select_from_viewport(Some(road));
    assert_eq!(app.make_selected_roads(&id), 1);
    assert_eq!(
        property(&app, road, "LineMarkings"),
        Some(marks("Center: Solid White; EdgeL 0-1: None"))
    );

    // Cleared, the next road is painted as its kind is.
    app.road_options.line_markings.clear();
    assert_eq!(
        app.road_options
            .properties()
            .into_iter()
            .find(|(n, _)| *n == "LineMarkings"),
        Some(("LineMarkings", marks("")))
    );
    let _ = fs::remove_dir_all(folder);
}

/// A road drawn as a kind copies it into the project, so the project
/// lists it on a computer that hasn't got it; keeping it there makes it
/// the user's.
#[test]
fn a_project_carries_the_kinds_its_roads_were_drawn_with() {
    let project = super::super::tests::copy_of_example("part", "road-kinds");
    let mine = kinds_folder("project-mine");
    let mut app = EditorApp::new(Some(&project));
    app.set_road_kinds_folder(Some(mine.clone()));
    app.toggle_road_tool(PathPreset::Road);
    app.road_options.edge_lines = false;
    let id = app
        .save_new_road_kind("Lane", KindIcon::Drawn, None)
        .unwrap();
    app.draw_road(PathPreset::Road, &POINTS).unwrap();
    assert!(
        project
            .join(PROJECT_FOLDER)
            .join(format!("{id}{KIND_FILE}"))
            .exists()
    );

    // On another computer: not theirs, but the project's.
    let elsewhere = kinds_folder("project-elsewhere");
    let mut other = EditorApp::new(Some(&project));
    other.set_road_kinds_folder(Some(elsewhere.clone()));
    assert!(other.road_kinds.mine.is_empty());
    assert_eq!(other.road_kinds.project.len(), 1);
    assert!(!other.road_kinds.is_mine(&id));
    other.keep_road_kind(&id).unwrap();
    assert!(other.road_kinds.is_mine(&id));
    assert!(other.road_kinds.project.is_empty());
    for folder in [project, mine, elsewhere] {
        let _ = fs::remove_dir_all(folder);
    }
}

/// A kind's picture is copied in small, and shown on its card.
#[test]
fn a_picture_file_becomes_a_kinds_card() {
    let (mut app, folder) = editor("picture");
    let source = folder.join("source.png");
    fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(1200, 600, image::Rgba([200, 30, 30, 255]))
        .save(&source)
        .unwrap();
    let id = app
        .save_new_road_kind("Red Road", KindIcon::Drawn, Some(&source))
        .unwrap();
    let kind = app.road_kinds.get(&id).unwrap().clone();
    let KindIcon::Picture { file } = &kind.icon else {
        panic!("{:?}", kind.icon);
    };
    let saved = image::open(folder.join(file)).unwrap();
    assert!(saved.width() <= PICTURE_SIDE && saved.height() <= PICTURE_SIDE);
    let ctx = crate::theme::test_context();
    assert!(app.road_kinds.picture(&ctx, &kind, None).is_some());
    let _ = fs::remove_dir_all(folder);
}

/// The Roads panel shows My kinds with their cards and what can be done
/// to the one picked, and the Name and picture dialog draws, at the
/// panel's narrowest and usual widths (look with `AXCENITY_SNAPSHOTS`).
#[test]
fn the_roads_panel_shows_your_kinds() {
    let (mut app, folder) = editor("panel");
    // (Tall enough for every row of the panel, down to its buttons.)
    let texts = |app: &mut EditorApp, width: f32| {
        let ctx = crate::theme::test_context();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 6000.0),
            )),
            ..egui::RawInput::default()
        };
        crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
            app.road_kind_dialog(ui.ctx());
        })
        .shapes
        .into_iter()
        .filter_map(|clipped| match clipped.shape {
            egui::Shape::Text(shape) => Some(shape.galley.text().to_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    let shown = texts(&mut app, 260.0);
    assert!(
        shown.iter().any(|t| t.eq_ignore_ascii_case("My kinds")),
        "{shown:?}"
    );
    assert!(shown.iter().any(|t| t == "New kind…"), "{shown:?}");
    app.toggle_road_tool(PathPreset::Street);
    app.road_options.lanes = 2;
    for (name, icon) in [
        ("Avenue", KindIcon::Drawn),
        (
            "Park Road",
            KindIcon::Symbol {
                icon: "TREE".to_owned(),
                color: ICON_COLORS[2],
            },
        ),
    ] {
        app.save_new_road_kind(name, icon, None).unwrap();
    }
    app.road_options.width = 33.0;
    for width in [260.0f32, 340.0] {
        let shown = texts(&mut app, width);
        for wanted in [
            "Avenue",
            "Park Road",
            "Duplicate",
            "Save changes to Park Road",
        ] {
            assert!(
                shown.iter().any(|t| t.contains(wanted)),
                "{wanted}: {shown:?}"
            );
        }
        if let Some(out) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &PathBuf::from(out).join(format!("roads-panel-my-kinds-{width}.png")),
                egui::vec2(width, 2300.0),
                vec![Vec::new(); 8],
                |ui| {
                    ui.ctx().set_pixels_per_point(2.0);
                    egui::CentralPanel::default().show(ui, |ui| app.road_pane(ui));
                },
            );
        }
    }
    let id = app.road_kind.clone();
    app.open_kind_draft(id.as_deref());
    app.road_kind_draft.as_mut().unwrap().icon = KindIcon::Symbol {
        icon: "TREE".to_owned(),
        color: ICON_COLORS[2],
    };
    let shown = texts(&mut app, 900.0);
    assert!(shown.iter().any(|t| t == "Name and picture"), "{shown:?}");
    assert!(app.road_kind_draft.is_some());
    if let Some(out) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &PathBuf::from(out).join("road-kind-dialog.png"),
            egui::vec2(700.0, 620.0),
            vec![Vec::new(); 3],
            |ui| {
                ui.ctx().set_pixels_per_point(2.0);
                app.road_kind_dialog(ui.ctx());
            },
        );
    }
    let _ = fs::remove_dir_all(folder);
}
