//! Draws the whole editor window in the states the beginner guides in
//! `guides/` show, and saves each as a PNG. Ignored, since it needs a GPU
//! (lavapipe is enough) and only saves pictures:
//!
//! `AXCENITY_SNAPSHOTS=<folder> cargo test -p axcenity-editor --bin axcenity-editor guide_snapshots -- --ignored`
//!
//! `TOUR_ONLY=<parts of names, comma-separated>` draws only the shots whose names have one.
//! The files are `guide-<name>.png`; `guides/README.md` says how they
//! become the guides' WebP pictures. The examples are copied to a
//! temporary folder first, so nothing in `crates/samples/projects/`
//! changes.

use super::*;
use crate::layout::Pane;
use crate::scripts::ScriptView;
use crate::terrain_studio::TerrainTool;
use axcenity_render::glam::Vec3;

pub(super) fn copy_example(name: &str) -> PathBuf {
    let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../samples/projects")
        .join(name);
    // The folder is named after the sample, since panels show its name.
    let to = std::env::temp_dir()
        .join(format!("axcenity-guide-{}", std::process::id()))
        .join(name);
    let _ = std::fs::remove_dir_all(&to);
    copy_dir(&from, &to);
    to
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

pub(super) fn find(app: &EditorApp, name: &str) -> InstanceId {
    let root = app.world.workspace();
    app.world.find_first_descendant(root, name).expect(name)
}

pub(super) fn select(app: &mut EditorApp, id: InstanceId) {
    app.selection = vec![id];
    app.selected = Some(id);
}

/// Shuts the bottom panels (Console, Assets, Profiler), so a timeline
/// under a document tab has room to show its rows.
pub(super) fn tall(app: &mut EditorApp) {
    for pane in [Pane::Console, Pane::Assets, Pane::Profiler] {
        if app.layout.is_open(pane) {
            app.layout.toggle(pane);
        }
    }
}

/// The abandoned-house sample's view of its house, as its own camera
/// script has it in Play.
pub(super) fn house_view(app: &mut EditorApp) {
    app.viewport
        .look_at(Vec3::new(8.0, 9.0, -40.0), Vec3::new(0.0, 4.0, -6.0));
}

/// The house's Weathering, or Lighting's Weather.
pub(super) fn house_weathering(app: &EditorApp) -> InstanceId {
    find(app, "Weathering")
}

pub(super) fn lighting_weather(app: &EditorApp) -> InstanceId {
    let lighting = app.world.lighting();
    app.world
        .find_first_child(lighting, "Weather")
        .expect("Weather")
}

pub(super) fn folder_of(app: &EditorApp) -> PathBuf {
    app.project.as_ref().unwrap().folder.clone()
}

#[test]
#[ignore]
fn guide_snapshots() {
    let Ok(out) = std::env::var("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let out = PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let only = std::env::var("TOUR_ONLY").unwrap_or_default();
    // `every` runs before each drawn frame, for state a tab only takes once
    // it has drawn (a clip opens on the tab's first frame).
    // `frames` are the input events of each drawn frame (a drag, say).
    let run_frames = |name: &str,
                      example: Option<&str>,
                      setup: &dyn Fn(&mut EditorApp),
                      every: &dyn Fn(&mut EditorApp),
                      frames: Vec<Vec<egui::Event>>| {
        if !only.is_empty() && !only.split(',').any(|part| name.contains(part)) {
            return;
        }
        let mut app = match example {
            None => EditorApp::new(None),
            Some(example) => EditorApp::new(Some(&copy_example(example))),
        };
        setup(&mut app);
        // The opening line names the temporary copy's folder, which means
        // nothing to a reader.
        app.output.clear();
        crate::snapshot::snapshot_rendered(
            &out.join(format!("guide-{name}.png")),
            egui::vec2(1600.0, 900.0),
            frames,
            |ui, rs| {
                every(&mut app);
                app.frame(ui, Some(rs))
            },
        );
        if let Some(project) = &app.project {
            let _ = std::fs::remove_dir_all(&project.folder);
        }
    };
    let run_with = |name: &str,
                    example: Option<&str>,
                    setup: &dyn Fn(&mut EditorApp),
                    every: &dyn Fn(&mut EditorApp)| {
        run_frames(name, example, setup, every, vec![Vec::new(); 8])
    };
    let run = |name: &str, example: Option<&str>, setup: &dyn Fn(&mut EditorApp)| {
        run_with(name, example, setup, &|_| {})
    };

    // Scripting.
    run("scripting-open", Some("script"), &|app| {
        app.open_script("scripts/build.server.lua", Some(1))
    });
    run("scripting-object-scripts", Some("object-scripts"), &|app| {
        // The front door's own script, so the Explorer opens the branch.
        let door = find(app, "FrontDoor");
        let open = app.world.find_first_child(door, "Open").expect("Open");
        app.select_from_viewport(Some(open));
    });

    // Blocks and the Graph view: one script, three views.
    run("blocks-blocks", Some("touched-blocks"), &|app| {
        app.open_script("scripts/pad.server.blocks.json", None)
    });
    run("blocks-graph", Some("touched-blocks"), &|app| {
        app.open_script("scripts/pad.server.blocks.json", None);
        app.switch_script_view("scripts/pad.server.blocks.json", ScriptView::Graph);
    });

    // Animation.
    run("animation-empty", Some("door"), &|app| {
        app.layout.open(Pane::Animation);
        let id = find(app, "Pad");
        select(app, id);
    });
    run("animation-keyed", Some("door"), &|app| {
        app.layout.open(Pane::Animation);
        tall(app);
        let id = find(app, "Door");
        select(app, id);
    });
    // The timeline's top edge dragged up, so the curves have room.
    let mut frames = vec![Vec::new(); 4];
    frames.extend(crate::animation::testing::drag_frames(
        egui::pos2(700.0, 756.0),
        egui::pos2(700.0, 430.0),
    ));
    frames.extend(vec![Vec::new(); 4]);
    run_frames(
        "animation-curves",
        Some("door"),
        &|app| {
            app.layout.open(Pane::Animation);
            tall(app);
            let id = find(app, "Door");
            select(app, id);
        },
        &|app| app.animation.show_curves(true),
        frames,
    );
    run_with(
        "animation-state-machine",
        Some("animation"),
        &|app| {
            app.layout.open(Pane::Animation);
            let id = find(app, "Noodle");
            select(app, id);
            let folder = folder_of(app);
            app.animation.open_controller(
                &folder,
                &app.assets,
                "assets/animations/noodle/noodle.statemachine.json",
                Some("assets/models/noodle.fbx".into()),
                &mut app.output,
            );
        },
        // Every transition, not only the hovered state's (the eye button).
        // The tab opens the machine again on its first frame, so each frame.
        &|app| app.animation.show_all_wires(),
    );
    run("animation-humanoid", Some("animation"), &|app| {
        // The engine's default character, animated: its left upper arm
        // picked and keyed at rest, then turned half a second in.
        let folder = folder_of(app);
        axcenity_project::add_default_humanoid(&folder).unwrap();
        let model =
            axcenity_project::default_character(&mut app.world, Vector3::new(0.0, 0.0, 0.0));
        let workspace = app.world.workspace();
        app.world.set_parent(model, Some(workspace)).unwrap();
        app.layout.open(Pane::Animation);
        tall(app);
        select(app, model);
        app.animate(crate::animation::animatable_of(&app.world, &app.assets, model).unwrap());
        let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
        studio.pick_bone(assets, world, "LeftUpperArm");
        studio.set_playhead(0.0);
        studio.key_picked(assets, world).unwrap();
        studio.set_playhead(0.5);
        studio
            .turn_bone(
                assets,
                world,
                axcenity_render::glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_3),
            )
            .unwrap();
    });
    let humanoid_studio = |app: &mut EditorApp, mode: crate::model_studio::Mode| {
        app.layout.open(Pane::ModelStudio);
        tall(app);
        let model = crate::model_studio::rig_tests::humanoid_doc();
        app.model_studio.open(crate::model_studio::StudioDoc::new(
            String::new(),
            model,
            false,
        ));
        // The Humanoid rig and automatic weights, so both steps have bones.
        crate::model_studio::rig_tests::rigged(&mut app.model_studio);
        // The left upper arm: its weights read clearly as a coloured arm.
        let arm = crate::model_studio::rig_tests::bone(&app.model_studio, "LeftUpperArm");
        app.model_studio.rig.bone = Some(arm);
        app.model_studio.doc.as_mut().unwrap().set_mode(mode);
    };
    run("rigging-bones", Some("part"), &|app| {
        humanoid_studio(app, crate::model_studio::Mode::Armature)
    });
    run("rigging-weights", Some("part"), &|app| {
        humanoid_studio(app, crate::model_studio::Mode::Weights)
    });

    // The Sequencer, cameras and movies.
    run("sequencer-open", Some("cutscene"), &|app| {
        app.open_sequence("assets/sequences/Intro.sequence.json");
        app.sequencer.doc.as_mut().unwrap().keys.playhead = 10.0;
        tall(app);
    });
    run("sequencer-camera", Some("cutscene"), &|app| {
        let id = find(app, "ShotWide");
        select(app, id);
    });
    run("sequencer-look-through", Some("cutscene"), &|app| {
        let id = find(app, "ShotDoor");
        select(app, id);
        app.look_through(id);
    });
    run_with(
        "sequencer-movie",
        Some("cutscene"),
        &|app| {
            app.open_sequence("assets/sequences/Intro.sequence.json");
            app.movie.open = true;
        },
        // A folder a reader would pick, not the temporary copy's. Each
        // frame, since the window's first frame works out its own.
        &|app| app.movie.set_output(PathBuf::from("~/Videos/Intro")),
    );

    // Materials.
    run_with(
        "materials-part",
        Some("graphics"),
        &|app| {
            // Its SurfaceAppearance, so the Explorer opens the part and
            // Properties lists the maps.
            let part = find(app, "Tiled");
            let look = app
                .world
                .find_first_child(part, "SurfaceAppearance")
                .unwrap();
            app.select_from_viewport(Some(look));
        },
        // Time for its texture maps to load off the editor's thread.
        &|_| std::thread::sleep(std::time::Duration::from_millis(700)),
    );
    run("materials-tab", Some("material-graph"), &|app| {
        app.open_material("assets/materials/MossyStone.material.json");
        app.materials.view = crate::material_editor::MaterialView::Values;
    });
    run("materials-graph", Some("material-graph"), &|app| {
        app.open_material("assets/materials/MossyStone.material.json");
        app.materials.view = crate::material_editor::MaterialView::Graph;
        tall(app);
    });

    // The UI Designer.
    let designer = |app: &mut EditorApp, tab: crate::ui_designer::DesignerTab| {
        app.layout.open(Pane::UiDesigner);
        app.ui_designer.set_tab(tab);
    };
    run("ui-design", Some("menu"), &|app| {
        designer(app, crate::ui_designer::DesignerTab::Design);
        let id = find(app, "Play");
        select(app, id);
    });
    run("ui-components", Some("menu"), &|app| {
        designer(app, crate::ui_designer::DesignerTab::Design);
        app.ui_designer.show_components();
        let id = find(app, "Menu");
        select(app, id);
    });
    run("ui-event-graph", Some("ui-graph"), &|app| {
        designer(app, crate::ui_designer::DesignerTab::EventGraph)
    });

    // The Terrain Studio and the Scatter pane.
    for (name, tool) in [
        ("terrain-sculpt", TerrainTool::Raise),
        ("terrain-materials", TerrainTool::Paint),
        ("terrain-generate", TerrainTool::Generate),
    ] {
        run(name, Some("caves"), &|app| {
            app.layout.open(Pane::Terrain);
            // The Explorer shut, so the panel has the column's height.
            if app.layout.is_open(Pane::Explorer) {
                app.layout.toggle(Pane::Explorer);
            }
            let id = find(app, "Terrain");
            select(app, id);
            app.terrain.pick(Some(tool));
        });
    }
    run("terrain-scatter", Some("caves"), &|app| {
        app.layout.open(Pane::Scatter);
        if app.layout.is_open(Pane::Explorer) {
            app.layout.toggle(Pane::Explorer);
        }
    });

    // Character Studio, then Collaborate.
    // The status line shows where characters are saved, so the folder is
    // given relative to a temporary working folder, named as the editor's own
    // data folder is.
    let scratch = std::env::temp_dir().join(format!("axcenity-guide-{}", std::process::id()));
    std::fs::create_dir_all(scratch.join("Character Studio")).unwrap();
    let cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(&scratch).unwrap();
    run_with(
        "character-studio",
        None,
        &|app| {
            app.set_characters_folder(Some(PathBuf::from("Character Studio")));
            app.open_character_studio();
        },
        // Time for the preview's body and clothes to load.
        &|_| std::thread::sleep(std::time::Duration::from_millis(500)),
    );
    std::env::set_current_dir(cwd).unwrap();
    run("collaborate-panel", Some("part"), &|app| {
        app.layout.open(Pane::TeamCreate);
        if app.layout.is_open(Pane::Explorer) {
            app.layout.toggle(Pane::Explorer);
        }
    });
    run("collaborate-board", Some("part"), &|app| {
        use crate::team_board::{BoardAction, View};
        use axcenity_teamwork::{Kind, Status, time};
        app.layout.open(Pane::TeamBoard);
        // A few tasks and a bug, spread over the columns.
        let items = [
            (Kind::Task, "Sculpt the river valley", Status::Done),
            (Kind::Task, "Door opens when touched", Status::InProgress),
            (Kind::Task, "Intro cutscene camera cuts", Status::InReview),
            (Kind::Bug, "Player falls through the bridge", Status::Todo),
            (Kind::Task, "Main menu theme", Status::Todo),
        ];
        let creates = items
            .iter()
            .map(|(kind, title, _)| BoardAction::Create {
                kind: *kind,
                title: title.to_string(),
            })
            .collect();
        app.apply_board_actions(creates);
        let me = app.board_me();
        let mut saves = Vec::new();
        for item in app
            .team_board
            .board()
            .map(|board| board.items().cloned().collect::<Vec<_>>())
            .unwrap_or_default()
        {
            let Some((_, _, status)) = items.iter().find(|(_, title, _)| *title == item.title)
            else {
                continue;
            };
            let mut item = item;
            item.set_status(*status, &me, time::now());
            saves.push(BoardAction::Save(Box::new(item)));
        }
        app.apply_board_actions(saves);
        app.team_board.panel.open = None;
        app.team_board.panel.view = View::Columns;
    });

    // Old and breakable buildings.
    run("weathering-house", Some("abandoned-house"), &house_view);
    run("weathering-age", Some("abandoned-house"), &|app| {
        house_view(app);
        let id = house_weathering(app);
        select(app, id);
    });
    run("weathering-new", Some("abandoned-house"), &|app| {
        house_view(app);
        let id = house_weathering(app);
        app.world
            .set_property(id, "Enabled", Value::Bool(false))
            .unwrap();
        select(app, id);
    });
    run("weathering-icicles", Some("abandoned-house"), &|app| {
        app.viewport
            .look_at(Vec3::new(7.0, 15.0, -27.0), Vec3::new(1.0, 20.0, -11.0));
        let id = lighting_weather(app);
        select(app, id);
    });
    run("weathering-breakable", Some("abandoned-house"), &|app| {
        house_view(app);
        let id = find(app, "House");
        select(app, id);
    });
    run("weathering-broken", Some("abandoned-house"), &|app| {
        house_view(app);
        app.play();
        // The sample's blast goes off 4 seconds in; the pieces settle by 7.
        for _ in 0..7 * 60 {
            app.play_frame(1.0 / 60.0, &[], None, None);
        }
    });
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("axcenity-guide-{}", std::process::id())),
    );
}
