//! Blueprint-style state machines in the Animation tab: a transition wired
//! from Idle's output pin to Walk, with "Speed > 0.1" on its wire's label,
//! plays in the live preview and in Play.

use std::fs;

use axcenity_anim::{Motion, ParameterDef, StateDef, StateMachineFile};
use axcenity_core::Parameter;

use super::tests::{copy_of_example, part, play_for};
use super::*;
use crate::animation::{Node, click_frames, drag_frames, when_words};

const NOODLE: &str = "assets/models/noodle.fbx";
const STEPS: &str = "assets/animations/noodle/Steps.statemachine.json";
const SIZE: egui::Vec2 = egui::vec2(1100.0, 700.0);

/// Draws the Animation tab once for each frame of input.
fn draw_tab(app: &mut EditorApp, ctx: &egui::Context, frames: Vec<Vec<egui::Event>>) {
    for events in frames {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let _ = crate::theme::run(ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
        });
    }
}

#[test]
fn a_wire_from_idle_to_walk_saying_speed_over_0_1_plays_in_the_preview_and_in_play() {
    let folder = copy_of_example("animation", "blueprint-machine");
    let machine = StateMachineFile {
        parameters: vec![ParameterDef::Number {
            name: "Speed".into(),
            default: 0.0,
        }],
        default_state: "Idle".into(),
        states: vec![
            StateDef::new(
                "Idle",
                Motion::Clip("assets/animations/noodle/Idle.anim.json".into()),
                [0.0, 0.0],
            ),
            StateDef::new(
                "Walk",
                Motion::Clip("assets/animations/noodle/Walk.anim.json".into()),
                [260.0, 0.0],
            ),
        ],
        ..StateMachineFile::default()
    };
    fs::write(folder.join(STEPS), machine.to_json()).unwrap();
    // The example's keys set Speed every frame; here the test sets it.
    fs::write(
        folder.join("scripts/Keys.client.blocks.json"),
        r#"{ "blocks": [] }"#,
    )
    .unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let noodle = part(&app, "Noodle");
    let animator = crate::animation::animator_of(&app.world, noodle).unwrap();
    app.world
        .set_property(animator, "StateMachine", Value::String(STEPS.into()))
        .unwrap();
    app.animation.open_controller(
        &folder,
        &app.assets,
        STEPS,
        Some(NOODLE.into()),
        &mut app.output,
    );
    app.animation.show_graph();

    // Drag from Idle's output pin to Walk, then the Speed chip onto the
    // wire, and open its label.
    let ctx = theme::test_context();
    draw_tab(&mut app, &ctx, vec![Vec::new(); 3]);
    let doc = app.animation.machine_doc();
    let view = &doc.view;
    let from = view.pin(view.rect, &doc.file, Node::State(0), true);
    let to = view
        .node_rect(view.rect, &doc.file, Node::State(1))
        .center();
    draw_tab(&mut app, &ctx, drag_frames(from, to));
    let doc = app.animation.machine_doc();
    assert_eq!(doc.file.transitions.len(), 1, "{:?}", doc.file.transitions);
    let chip = doc.view.chips[0].1.center();
    let label = doc.view.labels[0].1.center();
    draw_tab(&mut app, &ctx, drag_frames(chip, label));
    let label = app.animation.machine_doc().view.labels[0].1.center();
    draw_tab(&mut app, &ctx, click_frames(label));
    let doc = app.animation.machine_doc();
    assert_eq!(doc.view.editing, Some(0), "the label's editor is open");
    let transition = &doc.file.transitions[0];
    assert_eq!(
        (transition.from.as_str(), transition.to.as_str()),
        ("Idle", "Walk")
    );
    assert_eq!(when_words(transition), "Speed > 0.1");
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(folder).join("state-machine-wire-editor.png");
        crate::snapshot::snapshot(
            &path,
            SIZE,
            vec![Vec::new(); 3],
            &mut |ui: &mut egui::Ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            },
        );
    }

    // The live preview: Idle until the Speed slider passes 0.1, then Walk.
    let playing_after = |app: &mut EditorApp, speed: f64| {
        let assets = app.assets.clone();
        let doc = app.animation.machine_doc();
        doc.set_live_parameter("Speed", Parameter::Number(speed));
        for _ in 0..10 {
            doc.tick(&assets, 1.0 / 60.0).unwrap();
        }
        doc.live().state.map(|(state, _)| state)
    };
    assert_eq!(playing_after(&mut app, 0.05), Some(0), "Idle below 0.1");
    assert_eq!(playing_after(&mut app, 0.2), Some(1), "Walk past 0.1");

    // In Play, with the file as written.
    let _ = app.animation.write_all(&folder, &mut app.output);
    let written =
        StateMachineFile::from_json(&fs::read_to_string(folder.join(STEPS)).unwrap()).unwrap();
    assert_eq!(when_words(&written.transitions[0]), "Speed > 0.1");
    app.play();
    let state_after = |app: &mut EditorApp, speed: f64| {
        let world = app.play.as_mut().expect("playing").world_mut();
        world
            .animator_mut(animator)
            .unwrap()
            .parameters
            .insert("Speed".into(), Parameter::Number(speed));
        play_for(app, 0.2);
        let world = app.play.as_ref().unwrap().world();
        world.animator(animator).unwrap().current_state.clone()
    };
    assert_eq!(state_after(&mut app, 0.05), "Idle");
    assert_eq!(state_after(&mut app, 0.2), "Walk");
    app.stop();
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_wire_drawn_in_the_graph_is_one_undo_step_and_undo_takes_it_out_of_the_open_graph() {
    let folder = copy_of_example("animation", "machine-undo");
    let machine = StateMachineFile {
        default_state: "Idle".into(),
        states: vec![
            StateDef::new(
                "Idle",
                Motion::Clip("assets/animations/noodle/Idle.anim.json".into()),
                [0.0, 0.0],
            ),
            StateDef::new(
                "Walk",
                Motion::Clip("assets/animations/noodle/Walk.anim.json".into()),
                [260.0, 0.0],
            ),
        ],
        ..StateMachineFile::default()
    };
    fs::write(folder.join(STEPS), machine.to_json()).unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.animation.open_controller(
        &folder,
        &app.assets,
        STEPS,
        Some(NOODLE.into()),
        &mut app.output,
    );
    app.animation.show_graph();
    let ctx = theme::test_context();
    draw_tab(&mut app, &ctx, vec![Vec::new(); 3]);
    let doc = app.animation.machine_doc();
    let view = &doc.view;
    let from = view.pin(view.rect, &doc.file, Node::State(0), true);
    let to = view
        .node_rect(view.rect, &doc.file, Node::State(1))
        .center();
    draw_tab(&mut app, &ctx, drag_frames(from, to));
    // The tab writes once the drag ends, as one step.
    draw_tab(&mut app, &ctx, vec![Vec::new(); 2]);
    let on_disk = |folder: &std::path::Path| {
        StateMachineFile::from_json(&fs::read_to_string(folder.join(STEPS)).unwrap())
            .unwrap()
            .transitions
            .len()
    };
    assert_eq!(on_disk(&folder), 1, "the wire is written");
    assert_eq!(
        app.history.undo_labels().last().copied(),
        Some("Edit Steps"),
        "{:?}",
        app.history.undo_labels()
    );

    app.undo();
    assert_eq!(on_disk(&folder), 0, "undo writes the file as it was");
    assert!(
        app.animation.machine_doc().file.transitions.is_empty(),
        "and the open graph shows it"
    );
    draw_tab(&mut app, &ctx, vec![Vec::new(); 2]);
    assert!(
        app.history.redo_labels().contains(&"Edit Steps"),
        "showing the tab again doesn't write a new step over the redo"
    );
    app.redo();
    assert_eq!(on_disk(&folder), 1);
    assert_eq!(app.animation.machine_doc().file.transitions.len(), 1);
}

/// Logic opens on Rules: each state's card with what it plays and its
/// rules in words. Add a rule, say when in its editor, and it's one undo
/// step written to the same file the graph shows.
#[test]
fn the_rules_view_says_each_states_rules_in_words_and_adds_one_as_an_undo_step() {
    let folder = copy_of_example("animation", "machine-rules");
    let machine = StateMachineFile {
        parameters: vec![ParameterDef::Number {
            name: "Speed".into(),
            default: 0.0,
        }],
        default_state: "Idle".into(),
        states: vec![
            StateDef::new(
                "Idle",
                Motion::Clip("assets/animations/noodle/Idle.anim.json".into()),
                [0.0, 0.0],
            ),
            StateDef::new(
                "Walk",
                Motion::Clip("assets/animations/noodle/Walk.anim.json".into()),
                [260.0, 0.0],
            ),
        ],
        transitions: vec![{
            let mut walk = axcenity_anim::files::TransitionDef::new("Idle", "Walk");
            walk.conditions.push(axcenity_anim::files::Condition {
                parameter: "Speed".into(),
                test: axcenity_anim::files::Test::Greater,
                value: 0.1,
            });
            walk
        }],
        ..StateMachineFile::default()
    };
    fs::write(folder.join(STEPS), machine.to_json()).unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.animation.open_controller(
        &folder,
        &app.assets,
        STEPS,
        Some(NOODLE.into()),
        &mut app.output,
    );
    let ctx = theme::test_context();
    let mut texts = Vec::new();
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
        });
        super::tests::drawn_texts(&output)
    };
    for _ in 0..3 {
        texts = frame(&mut app, Vec::new());
    }
    let has = |texts: &[(String, egui::Pos2)], wanted: &str| texts.iter().any(|(t, _)| t == wanted);
    // The chain: Start ▸ Idle → Speed > 0.1 ▸ Walk, then it stays.
    let ends = |texts: &[(String, egui::Pos2)], wanted: &str| {
        texts.iter().any(|(t, _)| t.ends_with(wanted))
    };
    for wanted in [" Idle", " Walk", "→ Speed > 0.1", " stays"] {
        assert!(ends(&texts, wanted), "{wanted} in {texts:?}");
    }
    assert!(
        texts.iter().any(|(t, _)| t.ends_with(" Start")),
        "Idle is marked Start"
    );
    let at = |texts: &[(String, egui::Pos2)], wanted: &str| {
        texts
            .iter()
            .rev()
            .find(|(t, _)| t.ends_with(wanted))
            .unwrap_or_else(|| panic!("{wanted} in {texts:?}"))
            .1
    };
    let click = |app: &mut EditorApp, pos: egui::Pos2| {
        let mut last = Vec::new();
        for events in click_frames(pos) {
            last = frame(app, events);
        }
        last
    };
    // Walk's card (click it in the chain) adds a rule back to Idle.
    texts = click(&mut app, at(&texts, " Walk"));
    texts = click(&mut app, at(&texts, " Add a rule"));
    texts = click(&mut app, at(&texts, "Idle"));
    let doc = app.animation.machine_doc();
    assert_eq!(doc.file.transitions.len(), 2);
    let back = &doc.file.transitions[1];
    assert_eq!((back.from.as_str(), back.to.as_str()), ("Walk", "Idle"));
    // A new rule opens its editor, which says it never happens yet.
    assert!(has(&texts, "Wait for the clip to finish"), "{texts:?}");
    texts = click(&mut app, at(&texts, "Wait for the clip to finish"));
    assert_eq!(
        app.animation.machine_doc().file.transitions[1].exit_time,
        Some(1.0)
    );
    assert!(
        texts.iter().any(|(t, _)| t == "when Walk finishes"),
        "the rule says it in words: {texts:?}"
    );
    for _ in 0..2 {
        frame(&mut app, Vec::new());
    }
    let on_disk = || {
        StateMachineFile::from_json(&fs::read_to_string(folder.join(STEPS)).unwrap())
            .unwrap()
            .transitions
            .len()
    };
    assert_eq!(on_disk(), 2, "written to the same file the graph shows");
    assert!(app.history.undo_labels().contains(&"Edit Steps"));
    app.undo();
    app.undo();
    assert_eq!(on_disk(), 1);
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        app.redo();
        app.redo();
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("animation-states-rules.png"),
            SIZE,
            vec![Vec::new(); 3],
            &mut |ui: &mut egui::Ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            },
        );
    }
}

/// Paul's chain: Wave, then Hop when Wave finishes, and nothing after Hop.
/// The Rules view reads Start ▸ Wave → when it finishes ▸ Hop, and the
/// preview plays Hop through, then the whole chain again from Start
/// instead of standing still on Hop's last frame.
#[test]
fn the_preview_plays_the_chain_again_after_the_last_clip() {
    let folder = copy_of_example("animation", "chain-replay");
    let machine = StateMachineFile {
        default_state: "Wave".into(),
        states: vec![
            StateDef::new(
                "Wave",
                Motion::Clip("assets/animations/noodle/Wave.anim.json".into()),
                [0.0, 0.0],
            ),
            StateDef::new(
                "Hop",
                Motion::Clip("assets/animations/noodle/Hop.anim.json".into()),
                [260.0, 0.0],
            ),
        ],
        transitions: vec![axcenity_anim::TransitionDef {
            exit_time: Some(1.0),
            ..axcenity_anim::TransitionDef::new("Wave", "Hop")
        }],
        ..StateMachineFile::default()
    };
    fs::write(folder.join(STEPS), machine.to_json()).unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.animation.open_controller(
        &folder,
        &app.assets,
        STEPS,
        Some(NOODLE.into()),
        &mut app.output,
    );
    let ctx = theme::test_context();
    let mut texts = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            ..Default::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
        });
        texts = super::tests::drawn_texts(&output);
    }
    let has = |part: &str| texts.iter().any(|(t, _)| t.contains(part));
    assert!(has("Start") && has(" Wave") && has(" Hop"), "{texts:?}");
    assert!(has("→ when Wave finishes"), "{texts:?}");
    assert!(has("Stay on the last clip"), "{texts:?}");

    let assets = app.assets.clone();
    let doc = app.animation.machine_doc();
    let mut seen = Vec::new();
    for _ in 0..(60 * 4) {
        doc.tick(&assets, 1.0 / 60.0).unwrap();
        let state = doc.live().state.map(|(state, _)| state);
        if seen.last() != Some(&state) {
            seen.push(state);
        }
    }
    assert_eq!(
        &seen[..3],
        [Some(0), Some(1), Some(0)],
        "Wave, Hop, then Wave again"
    );
    let _ = fs::remove_dir_all(&folder);
}

/// Then play… takes typing: "hop" and Enter adds Hop after the last clip,
/// and the search is empty the next time the menu opens.
#[test]
fn then_play_adds_the_first_clip_matching_the_search_on_enter() {
    let folder = copy_of_example("animation", "then-play-enter");
    let machine = StateMachineFile {
        default_state: "Idle".into(),
        states: vec![StateDef::new(
            "Idle",
            Motion::Clip("assets/animations/noodle/Idle.anim.json".into()),
            [0.0, 0.0],
        )],
        ..StateMachineFile::default()
    };
    fs::write(folder.join(STEPS), machine.to_json()).unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.animation.open_controller(
        &folder,
        &app.assets,
        STEPS,
        Some(NOODLE.into()),
        &mut app.output,
    );
    let ctx = theme::test_context();
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
        });
        super::tests::drawn_texts(&output)
    };
    let mut texts = Vec::new();
    for _ in 0..3 {
        texts = frame(&mut app, Vec::new());
    }
    let at = |texts: &[(String, egui::Pos2)], wanted: &str| {
        texts
            .iter()
            .rev()
            .find(|(t, _)| t.ends_with(wanted))
            .unwrap_or_else(|| panic!("{wanted} in {texts:?}"))
            .1
    };
    for events in click_frames(at(&texts, "Then play…")) {
        frame(&mut app, events);
    }
    frame(&mut app, vec![egui::Event::Text("hop".into())]);
    let key = |pressed| egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&mut app, vec![key(true)]);
    frame(&mut app, vec![key(false)]);
    texts = frame(&mut app, Vec::new());
    let doc = app.animation.machine_doc();
    let chain: Vec<&str> = doc
        .chain()
        .into_iter()
        .map(|state| doc.file.states[state].name.as_str())
        .collect();
    assert_eq!(chain, ["Idle", "Hop"], "{texts:?}");
    assert!(
        !texts.iter().any(|(t, _)| t == "hop"),
        "the search is cleared: {texts:?}"
    );
}

/// The round 5 shoot: with the 3D preview popped out into its floating
/// window, a state's Clip box in the inspector wouldn't open.
#[test]
fn a_states_clip_box_opens_while_the_preview_floats() {
    let folder = copy_of_example("animation", "floating-preview-combo");
    let machine = StateMachineFile {
        default_state: "Idle".into(),
        states: vec![StateDef::new(
            "Idle",
            Motion::Clip("assets/animations/noodle/Idle.anim.json".into()),
            [0.0, 0.0],
        )],
        ..StateMachineFile::default()
    };
    fs::write(folder.join(STEPS), machine.to_json()).unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.animation.open_controller(
        &folder,
        &app.assets,
        STEPS,
        Some(NOODLE.into()),
        &mut app.output,
    );
    app.animation.show_graph();
    app.animation.machine_doc().selected = crate::animation::Selected::Node(Node::State(0));
    let ctx = theme::test_context();
    ctx.enable_accesskit();
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
        })
    };
    // Where the Clip box is: the combo box showing the state's clip.
    let clip_box = |output: &egui::FullOutput| {
        let update = output.platform_output.accesskit_update.as_ref()?;
        update.nodes.iter().find_map(|(_, node)| {
            (node.role() == egui::accesskit::Role::ComboBox
                && node.value().or(node.label()) == Some("Idle"))
            .then(|| node.bounds())
            .flatten()
            .map(|b| egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))
        })
    };
    let opens = |app: &mut EditorApp| {
        let mut at = None;
        for _ in 0..3 {
            at = clip_box(&frame(app, Vec::new())).or(at);
        }
        let at = at.expect("the inspector shows the state's Clip box");
        for events in click_frames(at) {
            frame(app, events);
        }
        egui::Popup::is_any_open(&ctx)
    };
    assert!(opens(&mut app), "docked preview");
    // Closed again with Escape.
    frame(
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    frame(&mut app, Vec::new());
    assert!(!egui::Popup::is_any_open(&ctx));
    app.animation.undock_machine_preview();
    assert!(opens(&mut app), "floating preview");
    let _ = fs::remove_dir_all(folder);
}
