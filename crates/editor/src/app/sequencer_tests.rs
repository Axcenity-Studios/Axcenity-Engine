//! Phase 51: the Sequencer tab on copies of the cutscene example:
//! its preview against Play, edits written as undo steps, and New and
//! Insert.

use axcenity_anim::sequence::{OVERLAY_NAME, SequenceFile};

use super::tests::{copy_of_example, drawn_texts, play_for};
use super::*;
use crate::sequencer::Row;

const INTRO: &str = "assets/sequences/Intro.sequence.json";

fn find(world: &World, path: &[&str]) -> InstanceId {
    let mut at = world.workspace();
    for name in path {
        at = world.find_first_child(at, name).unwrap();
    }
    at
}

fn vector(world: &World, path: &[&str], name: &str) -> Vector3 {
    world
        .get(find(world, path))
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap()
}

fn close(a: Vector3, b: Vector3, what: &str) {
    let gap = (a.x - b.x)
        .abs()
        .max((a.y - b.y).abs())
        .max((a.z - b.z).abs());
    assert!(gap < 0.01, "{what}: {a:?} vs {b:?}");
}

/// What a frame shows: the door, the hero's torso and left leg, the
/// camera, and the subtitle's key.
#[derive(Debug)]
struct Shown {
    door: Vector3,
    torso: Vector3,
    leg: Vector3,
    camera: (Vector3, Vector3, f32),
    subtitle: String,
}

fn shown_in(world: &World, camera: (Vector3, Vector3, f32)) -> Shown {
    let subtitle = world
        .find_first_child(world.workspace(), OVERLAY_NAME)
        .and_then(|gui| world.find_first_child(gui, "Subtitle"))
        .and_then(|label| {
            let label = world.get(label)?;
            (label.property("Visible") == Some(&Value::Bool(true)))
                .then(|| {
                    label
                        .property("TextKey")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .flatten()
        })
        .unwrap_or_default();
    Shown {
        door: vector(world, &["Door"], "Position"),
        torso: vector(world, &["Hero", "Torso"], "Position"),
        leg: vector(world, &["Hero", "LeftLeg"], "Orientation"),
        camera,
        subtitle,
    }
}

fn same(a: &Shown, b: &Shown, at: f64) {
    close(a.door, b.door, &format!("door at {at:.2}s"));
    close(a.torso, b.torso, &format!("torso at {at:.2}s"));
    close(a.leg, b.leg, &format!("leg at {at:.2}s"));
    close(a.camera.0, b.camera.0, &format!("camera at {at:.2}s"));
    close(a.camera.1, b.camera.1, &format!("camera turn at {at:.2}s"));
    assert!((a.camera.2 - b.camera.2).abs() < 0.01, "lens at {at:.2}s");
    assert_eq!(a.subtitle, b.subtitle, "subtitle at {at:.2}s");
}

#[test]
fn the_preview_scrubs_without_play_and_shows_what_play_shows() {
    let folder = copy_of_example("cutscene", "sequencer-preview");
    let mut app = EditorApp::new(Some(&folder));
    app.open_sequence(INTRO);
    assert!(app.layout.is_open(Pane::Sequencer));
    assert!(app.sequencer.preview_on);
    let door_before = vector(&app.world, &["Door"], "Position");

    let frames = [60_u32, 240, 600, 840, 1000];
    let seconds = |frame: u32| f64::from(frame) / 60.0;
    let mut previewed = Vec::new();
    for &frame in &frames {
        app.sequencer.doc.as_mut().unwrap().keys.playhead = seconds(frame);
        assert!(app.update_sequence_preview());
        let preview = app.sequencer.shown().unwrap();
        let shot = preview.camera.expect("a cut is in charge");
        previewed.push(shown_in(
            &preview.world,
            (shot.position, shot.orientation, shot.field_of_view),
        ));
    }
    // Scrubbing never touched the world being edited.
    assert_eq!(vector(&app.world, &["Door"], "Position"), door_before);
    assert!(
        app.world
            .find_first_child(app.world.workspace(), OVERLAY_NAME)
            .is_none()
    );
    assert_eq!(previewed[1].subtitle, "intro.line1");
    assert!(previewed[2].door.x > 3.0, "the door is open at 10 s");

    // Play shows the same at the same times (the Intro plays by itself).
    app.play();
    assert!(!app.update_sequence_preview(), "Play hides the preview");
    let mut played = 0;
    for (index, &frame) in frames.iter().enumerate() {
        play_for(&mut app, f64::from(frame - played) / 60.0);
        played = frame;
        let session = app.play.as_ref().unwrap();
        let view = session.shown_camera(axcenity_script::CameraState::default());
        let shown = shown_in(
            session.world(),
            (view.position, view.orientation, view.field_of_view),
        );
        same(&shown, &previewed[index], seconds(frame));
    }
    app.stop();
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_edit_is_written_once_the_mouse_is_up_as_one_undo_step() {
    let folder = copy_of_example("cutscene", "sequencer-edit");
    let mut app = EditorApp::new(Some(&folder));
    app.open_sequence(INTRO);
    let read = |app: &EditorApp| {
        let text = std::fs::read_to_string(folder.join(INTRO)).unwrap();
        let _ = app;
        SequenceFile::from_json(&text).unwrap()
    };
    assert_eq!(read(&app).subtitles.len(), 2);
    let doc = app.sequencer.doc.as_mut().unwrap();
    doc.keys.playhead = 15.0;
    doc.add(Row::Subtitle, String::new(), "intro.line1");
    doc.set_duration(25.0);
    let ctx = theme::test_context();
    app.flush_sequence(&ctx);
    let written = read(&app);
    assert_eq!(written.subtitles.len(), 3);
    assert_eq!(written.subtitles[2].start, 15.0);
    assert_eq!(written.duration, 25.0);
    assert_eq!(app.history.undo_label(), Some("Edit Intro"));

    app.undo();
    assert_eq!(read(&app).subtitles.len(), 2);
    let doc = app.sequencer.doc.as_ref().unwrap();
    assert_eq!(
        doc.file.subtitles.len(),
        2,
        "the tab shows the file as it is"
    );
    assert_eq!(doc.duration(), 20.0);
    app.redo();
    assert_eq!(app.sequencer.doc.as_ref().unwrap().file.subtitles.len(), 3);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn new_makes_a_sequence_and_insert_puts_a_sequence_that_plays_it_in_the_workspace() {
    let folder = copy_of_example("cutscene", "sequencer-new");
    let mut app = EditorApp::new(Some(&folder));
    app.new_sequence("Outro");
    let path = "assets/sequences/Outro.sequence.json";
    assert!(folder.join(path).exists());
    assert!(app.sequencer.is_open(path));
    app.insert_sequence(path);
    let id = app
        .world
        .find_first_child(app.world.workspace(), "Outro")
        .unwrap();
    let sequence = app.world.get(id).unwrap();
    assert_eq!(sequence.class(), ClassName::Sequence);
    assert_eq!(
        sequence.property("SequenceId"),
        Some(&Value::String(path.to_owned()))
    );
    app.undo();
    assert!(
        app.world
            .find_first_child(app.world.workspace(), "Outro")
            .is_none()
    );
    app.undo();
    assert!(!folder.join(path).exists(), "undoing New removes the file");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_tab_and_the_preview_draw() {
    let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = copy_of_example("cutscene", "sequencer-draw");
    let mut app = EditorApp::new(Some(&folder));
    app.open_sequence(INTRO);
    app.sequencer.doc.as_mut().unwrap().keys.playhead = 10.0;
    let folder_out = std::path::PathBuf::from(snapshots);
    // Wide, and narrow enough that the transport bar takes two rows.
    for (name, size) in [
        ("sequencer-tab.png", egui::vec2(900.0, 700.0)),
        ("sequencer-tab-narrow.png", egui::vec2(420.0, 700.0)),
    ] {
        crate::snapshot::snapshot(&folder_out.join(name), size, vec![Vec::new(); 3], |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.sequencer_pane(ui));
        });
    }
    for (time, name) in [
        (4.0, "sequencer-preview-4s.png"),
        (10.0, "sequencer-preview-10s.png"),
        (15.0, "sequencer-preview-15s.png"),
    ] {
        // A new app each time: each snapshot has a GPU of its own, and
        // the viewport keeps its texture.
        let mut app = EditorApp::new(Some(&folder));
        app.open_sequence(INTRO);
        app.sequencer.doc.as_mut().unwrap().keys.playhead = time;
        crate::snapshot::snapshot_rendered(
            &folder_out.join(name),
            egui::vec2(800.0, 450.0),
            vec![Vec::new(); 3],
            |ui, render| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = app.scene_pane(ui, Some(render));
                });
            },
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// Over the preview, the Sequencer says how to change things: a line above
/// the lanes while previewing, and an empty dope sheet says to key.
#[test]
fn the_sequencer_says_how_to_try_changes_over_the_preview() {
    let folder = copy_of_example("cutscene", "sequencer-hints");
    let mut app = EditorApp::new(Some(&folder));
    app.new_sequence("Outro");
    let ctx = crate::theme::test_context();
    let texts = |app: &mut EditorApp| {
        let mut output = None;
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 700.0),
                )),
                ..Default::default()
            };
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.sequencer_pane(ui));
            }));
        }
        drawn_texts(&output.unwrap())
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>()
    };
    let has = |texts: &[String], part: &str| texts.iter().any(|t| t.contains(part));
    // The keys in detail (shut at first) say it too when empty.
    app.sequencer.keys_open = true;
    assert!(app.sequencer.preview_on);
    let shown = texts(&mut app);
    assert!(has(&shown, "Move things in the Scene view"), "{shown:?}");
    assert!(has(&shown, "move it, and press K"), "{shown:?}");
    assert!(has(&shown, "Record"), "{shown:?}");
    app.sequencer.preview_on = false;
    let shown = texts(&mut app);
    assert!(!has(&shown, "Move things in the Scene view"), "{shown:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A change made over the preview is tried on its copy of the world, not
/// the edited one: temporary (amber) until it's keyed or discarded, or,
/// with Record on, keyed at the playhead.
#[test]
fn changes_over_the_preview_are_temporary_until_keyed_or_recorded() {
    let folder = copy_of_example("cutscene", "sequencer-temporary");
    let mut app = EditorApp::new(Some(&folder));
    app.open_sequence(INTRO);
    let ctx = crate::theme::test_context();
    let texts = |app: &mut EditorApp| {
        let mut output = None;
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 700.0),
                )),
                ..Default::default()
            };
            // The Scene view (drawn each frame) shows the preview.
            app.update_sequence_preview();
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.sequencer_pane(ui));
            }));
        }
        drawn_texts(&output.unwrap())
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>()
    };
    let has = |texts: &[String], part: &str| texts.iter().any(|t| t.contains(part));
    let read = |app: &EditorApp| {
        let folder = &app.project.as_ref().unwrap().folder;
        std::fs::read_to_string(folder.join(INTRO)).unwrap()
    };
    let before = read(&app);
    let door = find(&app.world, &["Door"]);
    let at_rest = vector(&app.world, &["Door"], "Position");
    app.sequencer.doc.as_mut().unwrap().keys.playhead = 2.0;
    texts(&mut app);
    assert!(app.sequence_previewing());
    let previewed =
        |app: &EditorApp| vector(&app.sequencer.shown().unwrap().world, &["Door"], "Position");
    let shown_at_2 = previewed(&app);
    let moved = Vector3::new(shown_at_2.x + 3.0, shown_at_2.y, shown_at_2.z);

    // Moved over the preview: only the copy moves, and it's temporary.
    app.selected = Some(door);
    app.selection = vec![door];
    app.sequence_edit(
        vec![(door, vec![("Position", Value::Vector3(moved))])],
        &[door],
    );
    let shown = texts(&mut app);
    close(previewed(&app), moved, "the preview shows the change");
    close(
        vector(&app.world, &["Door"], "Position"),
        at_rest,
        "the edited world",
    );
    assert!(has(&shown, "1 temporary change"), "{shown:?}");
    assert!(
        has(&shown, "Key them") && has(&shown, "Discard"),
        "{shown:?}"
    );
    assert_eq!(read(&app), before, "nothing written");

    // Discard: the preview is the sequence again.
    app.sequencer.doc.as_mut().unwrap().keys.discard_pending();
    let shown = texts(&mut app);
    close(previewed(&app), shown_at_2, "discarded");
    assert!(!has(&shown, "temporary change"), "{shown:?}");

    // Moving the playhead drops a temporary change too.
    app.sequence_edit(
        vec![(door, vec![("Position", Value::Vector3(moved))])],
        &[door],
    );
    texts(&mut app);
    app.sequencer.doc.as_mut().unwrap().keys.playhead = 2.5;
    texts(&mut app);
    let doc = app.sequencer.doc.as_ref().unwrap();
    assert!(doc.keys.pending().is_empty());
    app.sequencer.doc.as_mut().unwrap().keys.playhead = 2.0;
    texts(&mut app);
    close(previewed(&app), shown_at_2, "dropped as the playhead moved");

    // Key them: a key at the playhead, written as an undo step.
    app.sequence_edit(
        vec![(door, vec![("Position", Value::Vector3(moved))])],
        &[door],
    );
    texts(&mut app);
    assert_eq!(app.sequencer.doc.as_mut().unwrap().keys.key_pending(), 1);
    texts(&mut app);
    assert_ne!(read(&app), before, "keyed and written");
    close(previewed(&app), moved, "keyed");
    assert_eq!(app.history.undo_label(), Some("Edit Intro"));
    app.undo();
    assert_eq!(read(&app), before);

    // Record: a change keys at once.
    app.sequencer.doc.as_mut().unwrap().keys.recording = true;
    let shown = texts(&mut app);
    assert!(
        has(&shown, "Recording: changes in the Scene view"),
        "{shown:?}"
    );
    app.sequencer.doc.as_mut().unwrap().keys.playhead = 2.0;
    app.sequence_edit(
        vec![(door, vec![("Position", Value::Vector3(moved))])],
        &[door],
    );
    texts(&mut app);
    assert!(
        app.sequencer
            .doc
            .as_ref()
            .unwrap()
            .keys
            .pending()
            .is_empty()
    );
    assert_ne!(read(&app), before, "recorded");
    close(previewed(&app), moved, "recorded");
    close(
        vector(&app.world, &["Door"], "Position"),
        at_rest,
        "the edited world",
    );
    // The file names the World by its old name: the key joins the Door's
    // track rather than starting a second lane for it.
    let doc = app.sequencer.doc.as_ref().unwrap();
    let doors: Vec<&str> = doc
        .keys
        .file
        .tracks
        .iter()
        .filter(|t| t.target.ends_with("/Door"))
        .map(|t| t.target.as_str())
        .collect();
    assert!(doors.iter().all(|t| *t == "Workspace/Door"), "{doors:?}");
    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) {
        app.sequencer.doc.as_mut().unwrap().keys.recording = false;
        app.sequence_edit(
            vec![(door, vec![("Position", Value::Vector3(shown_at_2))])],
            &[door],
        );
        crate::snapshot::snapshot(
            &snapshots.join("sequencer-temporary.png"),
            egui::vec2(1100.0, 600.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.sequencer_pane(ui));
            },
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// The Sequencer docks its keys at the bottom and the section's settings
/// on the right, and both grow as far as their edges are dragged, as the
/// Animate view's panels do.
#[test]
fn the_sequencers_keys_and_settings_grow_as_their_edges_are_dragged() {
    use egui::containers::panel::PanelState;
    let folder = copy_of_example("cutscene", "sequencer-panels");
    let mut app = EditorApp::new(Some(&folder));
    app.new_sequence("Outro");
    // The keys in detail are shut at first.
    assert!(!app.sequencer.keys_open);
    app.sequencer.keys_open = true;
    let ctx = crate::theme::test_context();
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let _ = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.sequencer_pane(ui));
        });
    };
    let rect = |name: &str| {
        PanelState::load(&ctx, egui::Id::new(name))
            .unwrap_or_else(|| panic!("no {name} panel"))
            .outer_rect
    };
    for _ in 0..3 {
        frame(&mut app, Vec::new());
    }
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    // Drags from `at` by `by` in ten steps.
    let drag = |app: &mut EditorApp, mut at: egui::Pos2, by: egui::Vec2| {
        frame(app, vec![egui::Event::PointerMoved(at)]);
        frame(app, vec![press(at, true)]);
        for _ in 0..10 {
            at += by / 10.0;
            frame(app, vec![egui::Event::PointerMoved(at)]);
        }
        frame(app, vec![press(at, false)]);
        frame(app, Vec::new());
    };

    let settings = rect("sequencer section settings");
    let at = egui::pos2(settings.left() + 1.0, settings.center().y);
    drag(&mut app, at, egui::vec2(-150.0, 0.0));
    let wider = rect("sequencer section settings");
    assert!(
        wider.width() > settings.width() + 100.0,
        "the settings went from {settings:?} to {wider:?}"
    );

    let keys = rect("sequencer keys");
    let at = egui::pos2(keys.center().x, keys.top() + 1.0);
    drag(&mut app, at, egui::vec2(0.0, -120.0));
    let taller = rect("sequencer keys");
    assert!(
        taller.height() > keys.height() + 80.0,
        "the keys went from {keys:?} to {taller:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Shown in two places in one frame (the Animation tab's Sequencer view
/// beside the Sequencer tab), the Sequencer draws in the first and the
/// second says where it is, so egui never sees a widget or panel twice.
#[test]
fn the_sequencer_draws_once_a_frame_and_a_second_place_says_where_it_is() {
    let folder = copy_of_example("cutscene", "sequencer-twice");
    let mut app = EditorApp::new(Some(&folder));
    app.open_sequence(INTRO);
    let ctx = crate::theme::test_context();
    let mut output = None;
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 900.0),
            )),
            ..Default::default()
        };
        output = Some(crate::theme::run(&ctx, input, |ui| {
            egui::Panel::top("first place")
                .exact_size(450.0)
                .show(ui, |ui| app.sequencer_pane(ui));
            egui::CentralPanel::default().show(ui, |ui| app.sequencer_pane(ui));
        }));
    }
    let texts: Vec<String> = drawn_texts(&output.unwrap())
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    let count = |part: &str| texts.iter().filter(|t| t.contains(part)).count();
    assert_eq!(count("Render Movie"), 1, "{texts:?}");
    assert_eq!(count("shown in another place too"), 1, "{texts:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A title and one of the game's menus on the timeline: the preview shows
/// them while their clips run, and the edited world keeps the menu as it was.
#[test]
fn the_preview_shows_text_and_the_games_ui_while_their_clips_run() {
    let folder = copy_of_example("cutscene", "sequencer-text-ui");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let menu = app.world.create(ClassName::ScreenGui).unwrap();
    app.world.set_name(menu, "PauseMenu").unwrap();
    app.world.set_parent(menu, Some(workspace)).unwrap();
    let card = app.world.create(ClassName::TextLabel).unwrap();
    app.world.set_name(card, "Card").unwrap();
    app.world
        .set_property(card, "Text", Value::String("Paused".into()))
        .unwrap();
    app.world
        .set_property(
            card,
            "Size",
            Value::UDim2(axcenity_core::UDim2::new(0.3, 0.0, 0.2, 0.0)),
        )
        .unwrap();
    app.world.set_parent(card, Some(menu)).unwrap();
    app.open_sequence(INTRO);
    let doc = app.sequencer.doc.as_mut().unwrap();
    doc.keys.playhead = 1.0;
    let title = doc.add(Row::Text, String::new(), "Chapter One");
    doc.file.texts[title.index].position = [0.5, 0.2];
    doc.file.texts[title.index].fade_in = 0.0;
    doc.keys.playhead = 2.0;
    doc.add(Row::Ui, "World/PauseMenu".into(), "");
    let shown = |app: &mut EditorApp, at: f64| {
        app.sequencer.doc.as_mut().unwrap().keys.playhead = at;
        assert!(app.update_sequence_preview());
        let world = &app.sequencer.shown().unwrap().world;
        let overlay = world
            .find_first_child(world.workspace(), axcenity_anim::sequence::OVERLAY_NAME)
            .unwrap();
        let label = world
            .find_first_child(
                overlay,
                &format!("{}title1", axcenity_anim::sequence::TEXT_PREFIX),
            )
            .unwrap();
        let on = |id, name| world.get(id).unwrap().property(name) == Some(&Value::Bool(true));
        (on(label, "Visible"), on(menu, "Enabled"))
    };
    assert_eq!(shown(&mut app, 0.5), (false, false));
    assert_eq!(shown(&mut app, 2.5), (true, true));
    assert_eq!(shown(&mut app, 4.5), (false, false));
    // The edited world's menu is as it was.
    assert_eq!(
        app.world.get(menu).unwrap().property("Enabled"),
        Some(&Value::Bool(true))
    );
    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) {
        app.sequencer.doc.as_mut().unwrap().keys.playhead = 2.5;
        app.sequencer.doc.as_mut().unwrap().selected = Some(title);
        crate::snapshot::snapshot(
            &snapshots.join("sequencer-text.png"),
            egui::vec2(1100.0, 650.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.sequencer_pane(ui));
            },
        );
        crate::snapshot::snapshot_rendered(
            &snapshots.join("sequencer-text-preview.png"),
            egui::vec2(800.0, 450.0),
            vec![Vec::new(); 3],
            |ui, render| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = app.scene_pane(ui, Some(render));
                });
            },
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
}
