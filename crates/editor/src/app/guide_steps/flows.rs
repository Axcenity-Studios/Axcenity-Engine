//! The guides' steps, one flow per run through a sample. Each `shot` is a
//! step's picture: its name is what the guide's `[[step …]]` names.

use super::*;
use crate::terrain_studio::TerrainTool;
use Mark::*;
use axcenity_anim::{EvaluatedProperty, PropertyName};
use axcenity_core::ClassName;
use egui::Key;

/// The menu bar along the top.
fn menu_bar() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(560.0, 32.0))
}

/// The ribbon tabs (Create, Shape, World…).
pub(super) fn ribbon_tabs() -> Rect {
    Rect::from_min_max(pos2(0.0, 34.0), pos2(560.0, 62.0))
}

/// The ribbon's buttons, without the menus that open under them.
pub(super) fn ribbon() -> Rect {
    Rect::from_min_max(pos2(0.0, 62.0), pos2(1600.0, 112.0))
}

/// The document tabs (Scene View, Animation…).
fn doc_tabs() -> Rect {
    Rect::from_min_max(pos2(0.0, 142.0), pos2(1248.0, 166.0))
}

/// The bar along the bottom of the Scene View (the Terrain Studio's steps
/// and their tools, the floor plan's).
fn scene_bar() -> Rect {
    Rect::from_min_max(pos2(0.0, 700.0), pos2(1248.0, 900.0))
}

/// The left half of the window, where a tab's own toolbar and palette are.
fn left() -> Rect {
    Rect::from_min_max(pos2(0.0, 140.0), pos2(640.0, 900.0))
}

fn class_in(app: &EditorApp, root: InstanceId, class: ClassName) -> Option<InstanceId> {
    app.world
        .descendants(root)
        .into_iter()
        .find(|&id| app.world.get(id).is_some_and(|i| i.class() == class))
}

pub(super) fn all(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    scripting(flow, nothing);
    blocks(flow, nothing);
    animation(flow, nothing);
    rigging(flow, nothing);
    states(flow, nothing);
    sequencer(flow, nothing);
    materials(flow, nothing);
    terrain(flow, nothing);
    ui(flow, nothing);
    character(flow);
    collaborate(flow, nothing);
    weathering(flow, nothing);
}

fn scripting(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "scripting";
    // Open the sample: the start screen's Learn.
    flow(guide, "learn", None, &|_| {}, nothing(), &|f| {
        f.click("Learn");
        f.rest();
        f.shot(
            "learn",
            &[In(
                "Learn",
                Rect::from_min_max(pos2(0.0, 60.0), pos2(260.0, 900.0)),
            )],
        );
        f.scroll_until("Scripting and the API", pos2(800.0, 600.0), 4);
        f.rest();
        f.shot("chapter", &[Text("Scripting and the API")]);
        f.click("Scripting and the API");
        f.rest();
        f.scroll_until("Hello Script", pos2(800.0, 600.0), 10);
        f.scroll_at(pos2(800.0, 600.0), 250.0);
        f.rest();
        // The Open sample under Hello Script, not another sample's.
        let script = f.rec.find("Hello Script").unwrap_or(Rect::NOTHING);
        let below = Rect::from_min_max(
            pos2(script.min.x - 30.0, script.max.y),
            pos2(script.min.x + 200.0, script.max.y + 50.0),
        );
        f.shot("open-sample", &[In("Open sample", below)]);
    });
    flow(guide, "sample", Some("script"), &|_| {}, nothing(), &|f| {
        // World shut, so the services show.
        f.expand_in("World", explorer());
        f.expand_in("ServerScripts", explorer());
        f.rest();
        f.shot(
            "double-click",
            &[In("ServerScripts", explorer()), In("build", explorer())],
        );
        f.double_click_in("build", explorer());
        f.rest();
        f.shot("play", &[In("Play", top())]);
        f.click_in("Play", top());
        f.draw(6);
        f.rest();
        f.shot("playing", &[In("Stop", top())]);
        f.click_in("Stop", top());
        f.rest();
    });
    // Breakpoints.
    flow(
        guide,
        "breakpoint",
        Some("script"),
        &|app| app.open_script("scripts/build.server.lua", Some(1)),
        nothing(),
        &|f| {
            let gutter = Rect::from_min_max(pos2(0.0, 170.0), pos2(70.0, 735.0));
            f.click_in("11", gutter);
            f.rest();
            f.shot("line", &[In("11", gutter)]);
            f.click_in("Play", top());
            f.draw(6);
            f.rest();
            f.shot("paused", &[In("11", gutter)]);
            f.shot(
                "stack",
                &[Text("Paused before line 11"), Text("build.server.lua:11")],
            );
            f.shot("continue", &[Text("Continue")]);
            f.click("Continue");
            f.draw(2);
            f.click_in("Stop", top());
        },
    );
}

fn blocks(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "blocks";
    flow(
        guide,
        "sample",
        Some("touched-blocks"),
        &|_| {},
        nothing(),
        &|f| {
            f.expand_in("World", explorer());
            f.expand_in("ServerScripts", explorer());
            f.rest();
            f.shot(
                "open-pad",
                &[In("ServerScripts", explorer()), In("pad", explorer())],
            );
            f.double_click_in("pad", explorer());
            f.rest();
            f.shot("play", &[In("Play", top())]);
        },
    );
    // Build a first block script.
    flow(guide, "build", Some("part"), &|_| {}, nothing(), &|f| {
        f.click_in("Block", ribbon());
        f.rest();
        f.key(Key::F2);
        f.select_all();
        f.type_text("Pad");
        f.shot("name-pad", &[In("Block", ribbon()), In("Pad", explorer())]);
        f.key(Key::Enter);
        f.click_in("Code", ribbon_tabs());
        f.rest();
        f.shot(
            "new-script",
            &[In("Code", ribbon_tabs()), In("Script", ribbon())],
        );
        f.click_in("Script", ribbon());
        f.rest();
        f.shot("choose-blocks", &[In("Blocks", main_area())]);
        f.click_in("Blocks", main_area());
        f.rest();
        f.click_in("Events", left());
        f.rest();
        let palette = Rect::from_min_max(pos2(0.0, 200.0), pos2(500.0, 735.0));
        let canvas = Rect::from_min_max(pos2(500.0, 200.0), pos2(1248.0, 735.0));
        f.shot(
            "events",
            &[In("Events", palette), In("is touched", palette)],
        );
        f.drag(In("is touched", palette), pos2(700.0, 480.0));
        f.rest();
        f.shot("dropped", &[In("is touched", canvas)]);
        f.click_in("Looks", palette);
        f.rest();
        f.shot("looks", &[In("Looks", palette), In("color", palette)]);
        f.drag(In("color", palette), pos2(605.0, 525.0));
        f.rest();
        f.click_in("Control", palette);
        f.rest();
        f.shot("control", &[In("Control", palette), In("wait", palette)]);
        f.drag(In("wait", palette), pos2(585.0, 570.0));
        f.rest();
        f.shot("view-as-lua", &[Text("View as Lua")]);
        f.click("View as Lua");
        f.rest();
        f.shot("lua", &[Text("What these blocks become")]);
    });
}

fn animation(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "animation";
    flow(
        guide,
        "first",
        Some("door"),
        &|app| tall(app),
        nothing(),
        &|f| {
            f.click_in("Pad", explorer());
            f.rest();
            f.shot("select", &[In("Pad", explorer())]);
            f.click_in("Animation", doc_tabs());
            f.rest();
            f.shot(
                "animate",
                &[In("Animation", doc_tabs()), In("Animate", main_area())],
            );
            f.click_in("Animate", main_area());
            f.draw(2);
            f.rest();
            f.shot(
                "preview",
                &[In("Preview on", main_area()), In("Objects", main_area())],
            );
            f.shot("key", &[In("Key selected", main_area())]);
            f.click_in("Key selected", main_area());
            f.rest();
            f.shot(
                "keyed",
                &[
                    In("Key selected", main_area()),
                    In("· Position", main_area()),
                ],
            );
            // Animate turned Auto Key on already; the playhead goes to 1.5 s.
            let ruler = Rect::from_min_max(pos2(180.0, 400.0), pos2(1248.0, 900.0));
            f.app.animation.set_playhead(1.5);
            f.draw(2);
            f.rest();
            f.shot("record", &[In("1.5", ruler), In("Auto Key", main_area())]);
            // Dragging the Move handle up: the copy rises 4 studs, keyed by Auto Key.
            let from = pos2(620.0, 500.0);
            f.film_event(serde_json::json!({ "move": [from.x, from.y] }));
            f.film_event(serde_json::json!({ "press": [from.x, from.y] }));
            for step in 1..=8 {
                let k = step as f32 / 8.0;
                f.film_event(serde_json::json!({ "drag": [from.x, from.y - 110.0 * k] }));
                f.app.animation.move_in_preview(vec![EvaluatedProperty {
                    target: ".".into(),
                    property: PropertyName::Position,
                    value: vec![0.0, 0.25 + 1.5 * k, 6.0],
                }]);
                f.draw(1);
            }
            f.film_event(serde_json::json!({ "release": true }));
            f.rest();
            let preview = Rect::from_min_max(pos2(270.0, 245.0), pos2(970.0, 725.0));
            f.shot("moved", &[Area(preview), In("1.5", ruler)]);
            f.key(Key::Space);
            f.draw(2);
            f.rest();
            // The round play button (it shows Pause while playing).
            let button = [crate::theme::icons::PAUSE, crate::theme::icons::PLAY]
                .iter()
                .find_map(|glyph| {
                    f.rec
                        .texts()
                        .iter()
                        .rfind(|t| t.text.trim() == *glyph && main_area().contains(t.rect.center()))
                        .map(|t| t.rect.expand(7.0))
                });
            f.shot(
                "play",
                &[button.map_or(In("Dope sheet", main_area()), Area)],
            );
            f.key(Key::Space);
            // The Animation the Animate button made.
            let pad = find(&f.app, "Pad");
            if let Some(animation) = class_in(&f.app, pad, ClassName::Animation) {
                f.app.select_from_viewport(Some(animation));
            }
            f.draw(2);
            f.rest();
            f.shot(
                "autoplay",
                &[
                    In("Animator", explorer()),
                    Row("AutoPlay", properties(), 200.0),
                ],
            );
        },
    );
}

fn rigging(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "rigging";
    let studio = |app: &mut EditorApp| {
        app.layout.open(Pane::ModelStudio);
        tall(app);
        let model = crate::model_studio::rig_tests::humanoid_doc();
        app.model_studio.open(crate::model_studio::StudioDoc::new(
            String::new(),
            model,
            false,
        ));
    };
    flow(
        guide,
        "model-studio",
        Some("part"),
        &studio,
        nothing(),
        &|f| {
            f.click_in("Rig", main_area());
            f.rest();
            f.shot(
                "add-humanoid",
                &[In("Rig", main_area()), In("Add Humanoid", main_area())],
            );
            f.click_in("Add Humanoid", main_area());
            f.rest();
            // The inspector is docked on the right, the steps on the toolbar.
            let inspector = Rect::from_min_max(pos2(880.0, 140.0), pos2(1248.0, 900.0));
            let modes = Rect::from_min_max(pos2(380.0, 170.0), pos2(1248.0, 210.0));
            f.shot("bones", &[In("1 Skeleton", modes), In("Hips", inspector)]);
            f.click_in("2 Weights", modes);
            f.rest();
            f.scroll_until("Automatic Weights", pos2(1060.0, 760.0), 4);
            f.shot("automatic-weights", &[Text("Automatic Weights")]);
            f.click("Automatic Weights");
            f.rest();
            f.shot(
                "weights",
                &[
                    In("2 Weights", modes),
                    In("Add", inspector),
                    In("Subtract", inspector),
                ],
            );
            f.click_in("3 Test Pose", modes);
            f.rest();
            f.shot("pose", &[In("3 Test Pose", modes), Text("Reset Pose")]);
            f.shot("save", &[In("Save", main_area())]);
        },
    );
    flow(guide, "import", Some("part"), &|_| {}, nothing(), &|f| {
        f.click_in("File", menu_bar());
        f.rest();
        f.shot("import", &[In("File", menu_bar()), Text("Import…")]);
        f.key(Key::Escape);
    });
    // Retargeting: a clip of the default character's.
    flow(
        guide,
        "retarget",
        Some("animation"),
        &with_character,
        nothing(),
        &|f| {
            f.click_in("Animation", doc_tabs());
            f.rest();
            // Double-clicking a state opens its clip.
            let graph = Rect::from_min_max(pos2(220.0, 240.0), pos2(890.0, 870.0));
            f.shot("open-clip", &[In("Idle", graph)]);
            // As double-clicking it does (the graph's double-click needs real
            // time between the clicks).
            if let Some(idle) = f.rec.find_in("Idle", Some(graph)) {
                let at = idle.center();
                f.film_event(
                    serde_json::json!({ "click": [at.x, at.y], "right": false, "double": true }),
                );
            }
            let folder = folder_of(&f.app);
            let app: &mut EditorApp = &mut f.app;
            app.animation.open_state(
                &folder,
                &app.assets,
                "Idle",
                &mut app.world,
                &mut app.output,
            );
            f.draw(2);
            f.rest();
            f.shot("preview-on", &[In("Preview on", main_area())]);
            // The clip's settings, beside the preview. Retargeting is open while
            // the clip has no profile.
            let settings = Rect::from_min_max(pos2(975.0, 240.0), pos2(1248.0, 600.0));
            f.scroll_until("Retargeting", pos2(1100.0, 500.0), 4);
            f.scroll_at(pos2(1100.0, 500.0), 150.0);
            f.shot("retargeting", &[In("Retargeting", settings)]);
            f.click_in("None (defaults)", settings);
            f.rest();
            f.shot(
                "new-profile",
                &[In("Profile", settings), Text("New profile")],
            );
            f.click("New profile");
            f.rest();
            // With a profile the section starts closed: open it again.
            f.scroll_until("Retargeting", pos2(1100.0, 500.0), 4);
            f.click_in("Retargeting", settings);
            f.rest();
            f.scroll_until("Fingers", pos2(1100.0, 500.0), 4);
            f.shot(
                "profile",
                &[In("Match rest poses", settings), In("Hips", settings)],
            );
            f.shot(
                "feet",
                &[In("Plant feet", settings), In("Match hands", settings)],
            );
        },
    );
}

/// The animation sample with Axcenity's default character added and picked.
fn with_character(app: &mut EditorApp) {
    tall(app);
    let folder = folder_of(app);
    axcenity_project::add_default_humanoid(&folder).unwrap();
    let model = axcenity_project::default_character(&mut app.world, Vector3::new(4.0, 0.0, 0.0));
    let workspace = app.world.workspace();
    app.world.set_parent(model, Some(workspace)).unwrap();
    app.select_from_viewport(Some(model));
}

fn states(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "states";
    flow(
        guide,
        "sample",
        Some("animation"),
        &|app| tall(app),
        nothing(),
        &|f| {
            f.click_in("Noodle", explorer());
            f.rest();
            f.shot("select", &[In("Noodle", explorer())]);
            f.click_in("Animation", doc_tabs());
            f.click_in("States", main_area());
            f.rest();
            f.shot(
                "logic",
                &[In("Animation", doc_tabs()), In("States", main_area())],
            );
            // Over a state, its wires show.
            let graph = Rect::from_min_max(pos2(190.0, 240.0), pos2(800.0, 630.0));
            f.hover_in("Locomotion", graph);
            f.shot("wires", &[In("Locomotion", graph)]);
            f.shot("play", &[In("Play", top())]);
        },
    );
    flow(
        guide,
        "build",
        Some("animation"),
        &with_character,
        nothing(),
        &|f| {
            f.click_in("Animation", doc_tabs());
            f.rest();
            f.click_in("New", main_area());
            f.shot("new", &[In("New", main_area()), Text("State machine…")]);
            f.click("State machine…");
            f.draw(2);
            // The New state machine window: a name, and no states yet.
            let window = Rect::from_min_max(pos2(400.0, 200.0), pos2(1200.0, 700.0));
            if let Some(label) = f.rec.find_in("Name", Some(window)) {
                f.click_at(pos2(label.max.x + 60.0, label.center().y));
                f.select_all();
                f.type_text("Walker");
            }
            f.rest();
            f.shot(
                "make",
                &[
                    In("Name", window),
                    In("Add a state for each", window),
                    In("Make state machine", window),
                ],
            );
            f.click_in("Make state machine", window);
            f.draw(2);
            f.rest();
            let graph = Rect::from_min_max(pos2(200.0, 230.0), pos2(1000.0, 735.0));
            f.click_at(pos2(600.0, 600.0));
            f.rest();
            f.shot("parameters", &[Text("Number")]);
            f.click("Number");
            f.rest();
            f.press(
                Mark::Area(Rect::from_center_size(
                    pos2(500.0, 450.0),
                    egui::vec2(4.0, 4.0),
                )),
                PointerButton::Secondary,
            );
            f.rest();
            f.shot("add-state", &[Text("Add Empty State")]);
            f.click("Add Empty State");
            f.rest();
            f.shot("state", &[Area(graph)]);
        },
    );
    flow(
        guide,
        "blend",
        Some("animation"),
        &|app| {
            app.layout.open(Pane::Animation);
            tall(app);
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
        nothing(),
        &|f| {
            let graph = Rect::from_min_max(pos2(380.0, 200.0), pos2(1000.0, 735.0));
            f.click_in("Locomotion", graph);
            f.rest();
            f.shot("plays", &[Text("Plays")]);
            f.shot("thresholds", &[Text("Add Locomotion"), Text("Threshold")]);
            // The clips' header: Clip, Threshold, Speed, Share.
            let threshold = f.rec.find("Threshold").unwrap_or(Rect::NOTHING);
            let header = Rect::from_min_max(
                pos2(800.0, threshold.min.y - 4.0),
                pos2(1248.0, threshold.max.y + 4.0),
            );
            f.shot("clip-speed", &[In("Speed", header), In("Share", header)]);
            // Dragging the Speed parameter's slider moves the mix.
            f.scroll_at(pos2(1000.0, 600.0), 300.0);
            f.rest();
            let below = Rect::from_min_max(pos2(800.0, 600.0), pos2(1248.0, 900.0));
            if let Some(speed) = f.rec.find_in("Speed", Some(below)) {
                // The slider's knob sits just right of the value box.
                let row = Rect::from_min_max(
                    pos2(speed.max.x, speed.min.y - 4.0),
                    pos2(1248.0, speed.max.y + 4.0),
                );
                let value = f.rec.find_in("0.00", Some(row)).unwrap_or(speed);
                let knob = pos2(value.max.x + 37.0, speed.center().y);
                f.drag_points(knob, knob + egui::vec2(45.0, 0.0));
                f.rest();
            }
            let corner = Rect::from_min_max(pos2(205.0, 640.0), pos2(400.0, 865.0));
            f.shot("blend-preview", &[In("Speed", below), Area(corner)]);
        },
    );
}

fn sequencer(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "sequencer";
    let viewport = Rect::from_min_max(pos2(0.0, 170.0), pos2(1248.0, 735.0));

    // Step 1: place cameras.
    flow(
        guide,
        "cameras",
        Some("cutscene"),
        &|_| {},
        nothing(),
        &|f| {
            f.rest();
            f.shot("fly", &[Area(viewport)]);
            f.click_in("World", ribbon_tabs());
            f.click_in("Spawn", ribbon());
            f.shot(
                "insert-camera",
                &[
                    In("World", ribbon_tabs()),
                    In("Spawn", ribbon()),
                    Text("Camera"),
                ],
            );
            f.click("Camera");
            f.rest();
            f.key(Key::F2);
            f.select_all();
            f.type_text("CloseUp");
            f.shot("rename", &[In("CloseUp", explorer())]);
            f.key(Key::Enter);
            f.click_in("Create", ribbon_tabs());
            f.click_in("Filter properties", properties());
            f.type_text("Field");
            f.rest();
            f.shot(
                "move-and-lens",
                &[
                    In("Move", ribbon()),
                    In("Rotate", ribbon()),
                    Row("FieldOfView", properties(), 300.0),
                ],
            );
        },
    );

    // Step 2: make a sequence.
    flow(guide, "new", Some("cutscene"), &|_| {}, nothing(), &|f| {
        f.click_in("View", menu_bar());
        f.click("Animation & UI");
        f.shot(
            "open-tab",
            &[
                In("View", menu_bar()),
                Text("Animation & UI"),
                Text("Sequencer"),
            ],
        );
        f.click("Sequencer");
        f.rest();
        f.click_in("New name", main_area());
        f.type_text("Chase");
        let plus = f.rec.find_in("Chase", Some(main_area())).map(|r| {
            Rect::from_center_size(pos2(r.min.x + 106.0, r.center().y), egui::vec2(20.0, 20.0))
        });
        f.shot("name", &[Row("Chase", main_area(), 130.0)]);
        if let Some(plus) = plus {
            f.click_at(plus.center());
        }
        f.rest();
        f.shot("insert", &[In("Insert", main_area())]);
        f.click_in("Insert", main_area());
        f.rest();
        f.click_in("Filter properties", properties());
        f.type_text("Auto");
        f.rest();
        f.shot(
            "autoplay",
            &[
                In("Chase", explorer()),
                Row("AutoPlay", properties(), 200.0),
            ],
        );
    });

    // Step 3: cut between cameras; the Environment track.
    let open_intro = |app: &mut EditorApp| {
        app.open_sequence("assets/sequences/Intro.sequence.json");
        tall(app);
    };
    flow(
        guide,
        "cuts",
        Some("cutscene"),
        &open_intro,
        nothing(),
        &|f| {
            f.click_in("ShotWide", explorer());
            f.rest();
            f.shot("select-camera", &[In("ShotWide", explorer())]);
            f.click_in("Add", main_area());
            f.shot(
                "camera-cut",
                &[
                    In("Add", main_area()),
                    Text("Camera shot (the selected Camera)"),
                ],
            );
            f.key(Key::Escape);
            // The Explorer may need scrolling to show it.
            for _ in 0..4 {
                if f.rec.find_in("ShotDoor", Some(explorer())).is_some() {
                    break;
                }
                f.scroll_at(pos2(1420.0, 380.0), 60.0);
            }
            f.click_in("ShotDoor", explorer());
            f.rest();
            f.shot("next-camera", &[In("ShotDoor", explorer())]);
            f.app.sequencer.doc.as_mut().unwrap().keys.playhead = 4.0;
            f.draw(1);
            f.shot(
                "next-cut",
                &[In("0:04.00", main_area()), In("Add", main_area())],
            );
            f.app.sequencer.doc.as_mut().unwrap().keys.playhead = 10.0;
            f.draw(2);
            f.shot(
                "scrub",
                &[In("Preview", main_area()), In("0:10.00", main_area())],
            );
            // The Environment track.
            f.app.sequencer.doc.as_mut().unwrap().keys.playhead = 2.0;
            f.draw(1);
            f.click_in("Add", main_area());
            f.click("Sky (environment preset)");
            f.shot(
                "environment-key",
                &[Text("Sky (environment preset)"), Text("Evening")],
            );
            f.click("Evening");
            f.app.sequencer.doc.as_mut().unwrap().keys.playhead = 15.0;
            f.draw(1);
            f.click_in("Add", main_area());
            f.click("Sky (environment preset)");
            f.click("Storm");
            f.rest();
            f.shot(
                "environment-keys",
                &[In("Evening", main_area()), In("Storm", main_area())],
            );
            f.shot(
                "environment-blend",
                &[
                    Row("Blend", main_area(), 295.0),
                    Row("Clock", main_area(), 295.0),
                ],
            );
        },
    );
    flow(
        guide,
        "movie",
        Some("cutscene"),
        &open_intro,
        Box::new(|app| {
            if app.movie.open {
                app.movie.set_output(PathBuf::from("~/Videos/Intro"));
            }
        }),
        &|f| {
            f.shot("in-out", &[In("In", main_area()), In("Out", main_area())]);
            f.shot("render-movie", &[In("Render Movie", main_area())]);
            f.click_in("Render Movie", main_area());
            f.rest();
            let window = Rect::from_min_max(pos2(540.0, 80.0), pos2(1060.0, 820.0));
            f.shot(
                "picture",
                &[
                    Row("Resolution", window, 330.0),
                    Row("Shape", window, 330.0),
                    Row("Frame rate", window, 330.0),
                ],
            );
            f.shot("format", &[Row("Format", window, 400.0)]);
            f.shot(
                "quality",
                &[
                    Row("Graphics", window, 330.0),
                    Row("Ray tracing", window, 330.0),
                    Row("Motion blur", window, 330.0),
                    Row("Warm-up", window, 330.0),
                ],
            );
            f.shot("render", &[In("Render", window)]);
        },
    );
}

fn materials(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "materials";
    let scene = Rect::from_min_max(pos2(0.0, 170.0), pos2(640.0, 735.0));
    flow(guide, "quick", Some("part"), &|_| {}, nothing(), &|f| {
        f.click_in("Block", explorer());
        f.rest();
        f.shot("select", &[In("Block", explorer())]);
        f.key(Key::V);
        f.rest();
        f.shot("paint", &[In("Paint", scene), In("My Colors", scene)]);
        f.key(Key::Escape);
        f.key(Key::N);
        f.rest();
        f.shot(
            "material",
            &[In("Material", scene), In("Smooth Plastic", scene)],
        );
        f.key(Key::Escape);
    });
    flow(guide, "maps", Some("graphics"), &|_| {}, nothing(), &|f| {
        f.click_in("Filter", explorer());
        f.type_text("Tiled");
        f.rest();
        f.right_click_in(
            "Tiled",
            Rect::from_min_max(pos2(1248.0, 200.0), pos2(1600.0, 470.0)),
        );
        f.click("Insert");
        f.rest();
        f.shot("insert-surface", &[Text("Insert"), Text("All Objects")]);
        f.key(Key::Escape);
        f.key(Key::Escape);
        let part = find(&f.app, "Tiled");
        if let Some(look) = f.app.world.find_first_child(part, "SurfaceAppearance") {
            f.app.select_from_viewport(Some(look));
        }
        f.draw(2);
        f.click_in("Filter properties", properties());
        f.type_text("Tiling");
        f.rest();
        f.shot("tiling", &[Row("Tiling", properties(), 300.0)]);
    });
    flow(guide, "files", Some("graphics"), &|_| {}, nothing(), &|f| {
        f.click_in("Filter", explorer());
        f.type_text("Tiled");
        f.rest();
        f.right_click_in(
            "Tiled",
            Rect::from_min_max(pos2(1248.0, 200.0), pos2(1600.0, 470.0)),
        );
        f.rest();
        f.shot("save-as-material", &[Text("Save as Material")]);
        f.key(Key::Escape);
    });
    flow(
        guide,
        "graph",
        Some("material-graph"),
        &|app| {
            app.open_material("assets/materials/MossyStone.material.json");
            app.materials.view = crate::material_editor::MaterialView::Graph;
            tall(app);
        },
        nothing(),
        &|f| {
            f.shot("texture-samples", &[Text("Texture Sample")]);
            f.shot("add-node", &[In("Add node", main_area())]);
            f.click_in("Add node", main_area());
            f.rest();
            f.shot(
                "node-menu",
                &[In("Add node", main_area()), Text("Add a node")],
            );
            f.key(Key::Escape);
            f.shot("smooth-step", &[Text("Smooth Step")]);
            f.shot("mix", &[Text("Mix"), Text("Base Color")]);
        },
    );
}

fn terrain(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "terrain";
    flow(guide, "open", Some("door"), &|_| {}, nothing(), &|f| {
        f.click_in("World", ribbon_tabs());
        f.rest();
        f.shot(
            "terrain-group",
            &[In("World", ribbon_tabs()), In("Terrain", ribbon())],
        );
        f.click_in("Terrain", ribbon());
        f.rest();
        f.shot("create", &[Text("Create terrain")]);
    });
    flow(
        guide,
        "generate",
        Some("caves"),
        &|app| {
            app.layout.open(Pane::Terrain);
            if app.layout.is_open(Pane::Explorer) {
                app.layout.toggle(Pane::Explorer);
            }
            let id = find(app, "Terrain");
            select(app, id);
        },
        nothing(),
        &|f| {
            f.shot(
                "tabs",
                &[
                    In("Land", scene_bar()),
                    In("Ground", scene_bar()),
                    In("Plants", scene_bar()),
                    In("Water", scene_bar()),
                ],
            );
            f.app.terrain.pick(Some(TerrainTool::Generate));
            f.draw(2);
            f.rest();
            f.shot(
                "generate-tool",
                &[
                    In("Land", side()),
                    Glyph(crate::theme::icons::PLANET, side()),
                ],
            );
            f.shot(
                "presets",
                &[
                    In("Rolling Hills", side()),
                    In("Use this landscape", side()),
                ],
            );
            f.shot("seed", &[Row("Hill height", side(), 300.0)]);
            f.click_in("Island", side());
            f.wait_for("Hold to compare", 120);
            f.rest();
            f.shot("apply", &[In("Use this landscape", side())]);
        },
    );
    flow(
        guide,
        "scatter",
        Some("caves"),
        &|app| {
            app.layout.open(Pane::Scatter);
            if app.layout.is_open(Pane::Explorer) {
                app.layout.toggle(Pane::Explorer);
            }
        },
        nothing(),
        &|f| {
            f.shot("add-from-assets", &[Text("Add from Assets")]);
            // The brush's rows, not the Decals' further down.
            let items = f.rec.find_in("Items", Some(side())).unwrap_or(side());
            let brush = Rect::from_min_max(side().min, pos2(side().max.x, items.min.y));
            f.shot(
                "brush",
                &[
                    Row("Size", brush, 330.0),
                    Row("Density", brush, 330.0),
                    Row("Spacing", brush, 330.0),
                    In("Paint", brush),
                ],
            );
        },
    );
}

fn ui(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "ui";
    flow(
        guide,
        "menu",
        Some("part"),
        &|app| app.layout.open(Pane::UiDesigner),
        nothing(),
        &|f| {
            f.rest();
            f.shot("new-screengui", &[Text("New Screen")]);
            f.click("New Screen");
            f.rest();
            f.key(Key::F2);
            f.select_all();
            f.type_text("MainMenu");
            f.shot("rename", &[In("MainMenu", explorer())]);
            f.key(Key::Enter);
            f.rest();
            f.shot("frame", &[In("Panel", left())]);
            f.drag(In("Panel", left()), pos2(700.0, 450.0));
            f.rest();
            f.shot("dropped", &[Text("Position & anchor")]);
            f.shot(
                "text-and-buttons",
                &[In("Text", left()), In("Button", left())],
            );
            f.drag(In("Button", left()), pos2(700.0, 520.0));
            f.rest();
            f.shot(
                "preview",
                &[In("Preview", main_area()), In("Design size", main_area())],
            );
        },
    );
    flow(
        guide,
        "components",
        Some("menu"),
        &|app| {
            app.layout.open(Pane::UiDesigner);
            app.ui_designer
                .set_tab(crate::ui_designer::DesignerTab::Design);
            let id = find(app, "Menu");
            select(app, id);
        },
        nothing(),
        &|f| {
            f.rest();
            f.shot("components", &[In("Components", left())]);
            f.click_in("Components", left());
            f.rest();
            f.shot("theme", &[Text("Theme")]);
            f.shot("tone", &[Text("primary"), Text("Medium")]);
        },
    );
}

fn character(flow: &FlowFn) {
    let guide = "character";
    // The status line shows where characters are saved: a folder named as
    // the editor's own, relative to a temporary working folder.
    let scratch = std::env::temp_dir().join(format!("axcenity-guide-{}", std::process::id()));
    std::fs::create_dir_all(scratch.join("Character Studio")).unwrap();
    let cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(&scratch).unwrap();
    let studio =
        |app: &mut EditorApp| app.set_characters_folder(Some(PathBuf::from("Character Studio")));
    // Time for the preview's body and clothes to load.
    let slow = || -> Box<dyn Fn(&mut EditorApp)> {
        Box::new(|_| std::thread::sleep(std::time::Duration::from_millis(300)))
    };
    let sidebar = Rect::from_min_max(pos2(0.0, 60.0), pos2(260.0, 900.0));
    flow(guide, "start", None, &studio, slow(), &|f| {
        // The workspace's categories, down the left.
        let categories = Rect::from_min_max(pos2(0.0, 90.0), pos2(200.0, 860.0));
        f.click_in("Character Studio", sidebar);
        f.draw(2);
        f.rest();
        f.shot("start", &[In("Character Studio", sidebar)]);
        f.shot("new", &[Text("New Character"), Text("Start from this")]);
        f.click("New Character");
        // Opening prepares the preview's shaders on another thread: give
        // it the machine between frames.
        for _ in 0..80 {
            if f.rec.find("Body type").is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1500));
            f.input(Vec::new());
        }
        f.draw(2);
        f.rest();
        f.shot("name", &[Text("New Character")]);
        f.shot(
            "body",
            &[In("Body", categories), Text("Average"), Text("Body type")],
        );
        f.click_in("Face", categories);
        f.draw(2);
        f.rest();
        f.shot("face", &[In("Face", categories), Text("Nose")]);
        f.shot("save", &[Text("Save")]);
    });
    flow(guide, "packs", None, &studio, slow(), &|f| {
        f.click_in("Character Studio", sidebar);
        f.draw(2);
        f.rest();
        f.shot("packs", &[Text("New Pack…"), Text("Import Pack…")]);
    });
    flow(guide, "in-game", Some("part"), &studio, slow(), &|f| {
        f.click_in("World", ribbon_tabs());
        f.click_in("Character", ribbon());
        f.rest();
        f.shot(
            "insert",
            &[
                In("World", ribbon_tabs()),
                In("Character", ribbon()),
                Text("Character"),
            ],
        );
        f.click_in(
            "Character",
            Rect::from_min_max(pos2(380.0, 112.0), pos2(640.0, 160.0)),
        );
        f.draw(3);
        f.rest();
        f.right_click_in("Character", explorer());
        f.rest();
        f.shot("edit", &[Text("Edit in Character Studio")]);
        f.click("Edit in Character Studio");
        for _ in 0..80 {
            if f.rec.find("Done").is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1500));
            f.input(Vec::new());
        }
        f.draw(2);
        f.rest();
        f.shot("done", &[Text("Done"), Text("Cancel")]);
    });
    std::env::set_current_dir(cwd).unwrap();
}

fn collaborate(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "collaborate";
    flow(guide, "setup", Some("part"), &|_| {}, nothing(), &|f| {
        f.click_in("File", menu_bar());
        f.rest();
        f.shot(
            "setup-menu",
            &[In("File", menu_bar()), Text("Set Up Collaborate…")],
        );
        f.click("Set Up Collaborate…");
        f.rest();
        f.shot(
            "setup-choice",
            &[Text("Set up Tailscale"), Text("Same network only")],
        );
        f.click("Same network only");
        f.rest();
        f.shot("ready", &[In("Done", main_area())]);
        f.click_in("Done", main_area());
        f.rest();
        f.click_in("File", menu_bar());
        f.rest();
        f.shot(
            "start-menu",
            &[In("File", menu_bar()), Text("Start Collaborate Session…")],
        );
        f.click("Start Collaborate Session…");
        f.rest();
        f.shot("start-dialog", &[Text("Only look"), Text("Start Session")]);
        f.key(Key::Escape);
        f.click_in("File", menu_bar());
        f.rest();
        f.shot(
            "join-menu",
            &[In("File", menu_bar()), Text("Join Collaborate Session…")],
        );
        f.click("Join Collaborate Session…");
        f.rest();
        f.scroll_until("Join a session", pos2(1420.0, 820.0), 6);
        f.scroll_at(pos2(1420.0, 820.0), 200.0);
        f.rest();
        f.shot("join", &[Text("Join a session"), In("Join", side())]);
        f.key(Key::Escape);
    });
    flow(
        guide,
        "repository",
        Some("part"),
        &|app| {
            app.layout.open(Pane::TeamCreate);
            if app.layout.is_open(Pane::Explorer) {
                app.layout.toggle(Pane::Explorer);
            }
        },
        nothing(),
        &|f| {
            f.rest();
            f.shot("connect", &[Text("Connect a repository…")]);
            f.click("Connect a repository…");
            f.rest();
            f.shot("github", &[Text("GitHub")]);
        },
    );
    let _ = (select, folder_of, top, left);
}

fn weathering(flow: &FlowFn, nothing: &dyn Fn() -> Box<dyn Fn(&mut EditorApp)>) {
    let guide = "weathering";
    let house = Some("abandoned-house");
    flow(
        guide,
        "age",
        house,
        &|app| {
            house_view(app);
            // As a click in the Scene would: the Explorer opens the House.
            let id = house_weathering(app);
            app.select_from_viewport(Some(id));
        },
        nothing(),
        &|f| {
            f.shot("weathering", &[In("Weathering", explorer())]);
            f.shot("age", &[Row("Age", properties(), 330.0)]);
            // Just far enough that Damp to Rust all show.
            f.scroll_at(pos2(1420.0, 700.0), 150.0);
            f.rest();
            f.shot(
                "wear",
                &[
                    Row("Moss", properties(), 330.0),
                    Row("Damp", properties(), 330.0),
                    Row("Rust", properties(), 330.0),
                    Row("PeelingPaint", properties(), 330.0),
                    Row("Grime", properties(), 330.0),
                ],
            );
        },
    );
    flow(
        guide,
        "icicles",
        house,
        &|app| {
            let id = lighting_weather(app);
            select(app, id);
        },
        nothing(),
        &|f| {
            f.scroll_until("Icicles", pos2(1420.0, 700.0), 8);
            f.rest();
            f.shot("icicles", &[Row("Icicles", properties(), 330.0)]);
        },
    );
    flow(
        guide,
        "breakable",
        house,
        &|app| {
            house_view(app);
            let id = find(app, "House");
            select(app, id);
        },
        nothing(),
        &|f| {
            f.scroll_until("Breakable", pos2(1420.0, 700.0), 12);
            f.rest();
            f.shot("breakable", &[Row("Breakable", properties(), 330.0)]);
            f.shot("play", &[In("Play", top())]);
        },
    );
}
