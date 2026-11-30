//! MM5: the Motion Set section of a Motion Matching state. A set made
//! from the state machine's clips, a Build of the CC0 Quaternius takes on
//! the human base, an edit written once the gesture ends, and the
//! controller editor's preview playing the set as Preview moving says.

use std::path::PathBuf;

use axcenity_anim::files::{Motion, StateDef, StateMachineFile};
use axcenity_anim::{ClipFile, MotionMatching};

use super::*;
use crate::animation::ControllerDoc;
use crate::animation::graph::{Node, Selected};
use crate::animation::store;

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const TAKES: &str = "assets/models/Humanoid/HumanoidAnimations.glb";
const MACHINE: &str = "assets/animations/hero/Hero.statemachine.json";

fn clip(take: &str) -> String {
    format!("assets/animations/hero/{take}.anim.json")
}

/// A project with the human base, its takes, and looping Idle, Walk and
/// Run clips linked to them, in a folder of its own.
fn project(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "axcenity-motion-set-panel-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let human = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human");
    std::fs::create_dir_all(root.join("assets/models/Humanoid")).unwrap();
    std::fs::create_dir_all(root.join("assets/animations/hero")).unwrap();
    std::fs::copy(human.join("Humanoid.glb"), root.join(MODEL)).unwrap();
    std::fs::copy(human.join("HumanoidAnimations.glb"), root.join(TAKES)).unwrap();
    for (take, seconds) in [
        ("Idle", 2.5),
        ("Walk_RootMotion", 1.3333),
        ("Run_RootMotion", 0.9333),
    ] {
        let mut file = ClipFile::linked(TAKES, take, 0.0, seconds);
        file.looping = true;
        file.link.as_mut().unwrap().root_motion = true;
        std::fs::write(root.join(clip(take)), file.to_json()).unwrap();
    }
    root
}

#[test]
fn a_new_set_is_made_from_the_clips_mirrored_and_tagged_at_a_free_path() {
    let root = project("new");
    let set = set_from_clips(&[clip("Idle"), clip("Walk_RootMotion"), clip("Idle")]);
    assert_eq!(set.clips.len(), 2, "each clip once");
    assert!(set.clips.iter().all(|c| c.mirror));
    assert_eq!(set.clips[1].tags, ["Walk_RootMotion"]);
    let path = new_set_path(&root, MACHINE);
    assert_eq!(path, "assets/animations/hero/Hero.motionset.json");
    write_set(&root, &path, &set).unwrap();
    assert_eq!(read_set(&root, &path).unwrap(), set);
    assert_eq!(
        new_set_path(&root, MACHINE),
        "assets/animations/hero/Hero 2.motionset.json"
    );
    let files = store::scan(&root);
    assert_eq!(files.motion_sets, [path]);
}

#[test]
fn a_build_shows_each_clip_its_frames_and_tags() {
    let root = project("build");
    let assets = Assets::new(&root);
    let rig = assets.model_blocking(MODEL).unwrap().rig.clone().unwrap();
    let mut set = set_from_clips(&[clip("Idle"), clip("Walk_RootMotion")]);
    set.clips[0].mirror = false;
    set.clips[1].exclude = vec![[0.0, 0.5]];
    let built = build(&assets, &set, &rig).unwrap();
    assert!(built.problems.is_empty(), "{:?}", built.problems);
    let names: Vec<(&str, bool)> = built
        .clips
        .iter()
        .map(|clip| (clip.name.as_str(), clip.mirrored))
        .collect();
    assert_eq!(
        names,
        [
            ("Idle", false),
            ("Walk_RootMotion", false),
            ("Walk_RootMotion", true)
        ]
    );
    assert_eq!(
        built.frames,
        built.clips.iter().map(|c| c.frames).sum::<usize>()
    );
    // Idle loops, so every frame may be picked; the walk leaves out its
    // first half second.
    assert_eq!(built.clips[0].usable, built.clips[0].frames);
    let walk = &built.clips[1];
    assert!(
        walk.usable < walk.frames && walk.usable > walk.frames / 3,
        "{walk:?}"
    );
    assert_eq!(walk.tags, ["Walk_RootMotion"]);
    assert!(built.bytes > 0);
}

/// A state machine of one Motion Matching state over `set`, open with that
/// state selected and the human base to preview on.
fn open(set: &str) -> ControllerDoc {
    let file = StateMachineFile {
        states: vec![StateDef::new(
            "Locomotion",
            Motion::MotionMatching(MotionMatching::new(set)),
            [0.0, 0.0],
        )],
        ..StateMachineFile::default()
    };
    let mut doc = ControllerDoc::open(MACHINE.to_owned(), file, Some(MODEL.to_owned()));
    doc.selected = Selected::Node(Node::State(0));
    doc
}

/// Draws the state's inspector and its Motion Set section once.
fn draw(ctx: &egui::Context, doc: &mut ControllerDoc, root: &Path, assets: &Assets) {
    let files = store::scan(root);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(320.0, 900.0),
        )),
        ..Default::default()
    };
    let _ = crate::theme::run(ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            doc.inspector(ui, &files.clips);
            doc.motion_set_section(ui, root, assets, &files).unwrap();
        });
    });
}

#[test]
fn an_edit_is_written_once_settled_and_the_preview_plays_the_set_as_asked() {
    let root = project("preview");
    let assets = Assets::new(&root);
    let set_path = "assets/animations/hero/Hero.motionset.json";
    write_set(
        &root,
        set_path,
        &set_from_clips(&[clip("Idle"), clip("Walk_RootMotion")]),
    )
    .unwrap();
    let mut doc = open(set_path);
    let ctx = crate::theme::test_context();
    draw(&ctx, &mut doc, &root, &assets);

    // A tag added in the section is on disk after the next frame.
    doc.motion_set.edit().unwrap().clips[1]
        .tags
        .push("Moving".into());
    let written = doc.motion_set.written;
    draw(&ctx, &mut doc, &root, &assets);
    assert_eq!(doc.motion_set.written, written + 1);
    let on_disk = read_set(&root, set_path).unwrap();
    assert_eq!(on_disk.clips[1].tags, ["Walk_RootMotion", "Moving"]);

    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = PathBuf::from(folder).join("motion-set-section.png");
        let files = store::scan(&root);
        let rig = assets.model_blocking(MODEL).unwrap().rig.clone().unwrap();
        doc.motion_set.built = Some((set_path.to_owned(), build(&assets, &on_disk, &rig)));
        crate::snapshot::snapshot(
            &path,
            egui::vec2(320.0, 1500.0),
            vec![Vec::new(); 2],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    doc.inspector(ui, &files.clips);
                    doc.motion_set_section(ui, &root, &assets, &files).unwrap();
                });
            },
        );
    }

    // The preview binds the set: standing it plays the idle; asked to move
    // at the walk's speed, the walk.
    for _ in 0..30 {
        doc.tick(&assets, 1.0 / 30.0).unwrap();
    }
    assert!(
        doc.preview_problems().is_empty(),
        "{:?}",
        doc.preview_problems()
    );
    assert_eq!(doc.preview_matched_clip(), Some(clip("Idle")));
    doc.motion_set.walk_speed = 1.0;
    for _ in 0..30 {
        doc.tick(&assets, 1.0 / 30.0).unwrap();
    }
    let playing = doc.preview_matched_clip().unwrap();
    assert!(playing == clip("Walk_RootMotion"), "{playing}");
}

#[test]
fn a_state_without_a_set_or_with_one_that_cant_be_read_says_so() {
    let root = project("missing");
    let assets = Assets::new(&root);
    let ctx = crate::theme::test_context();
    let mut doc = open("");
    draw(&ctx, &mut doc, &root, &assets);
    doc.tick(&assets, 0.1).unwrap();
    assert!(
        doc.preview_problems()
            .iter()
            .any(|problem| problem.contains("has no Motion Set")),
        "{:?}",
        doc.preview_problems()
    );
    let mut doc = open("assets/animations/hero/Missing.motionset.json");
    draw(&ctx, &mut doc, &root, &assets);
    doc.tick(&assets, 0.1).unwrap();
    assert!(
        doc.preview_problems()
            .iter()
            .any(|problem| problem.contains("Missing.motionset.json")),
        "{:?}",
        doc.preview_problems()
    );
}

/// MM6: a tag filter in the preview. With `Moving` on, only walk frames
/// play, even standing still; off, never those. The state's settings
/// (presets, filters) and the set's (presets, search) draw.
#[test]
fn a_tag_filter_picks_by_a_parameter_in_the_preview() {
    let root = project("tags");
    let assets = Assets::new(&root);
    let set_path = "assets/animations/hero/Hero.motionset.json";
    let mut set = set_from_clips(&[clip("Idle"), clip("Walk_RootMotion")]);
    set.search = axcenity_anim::motion_set::SearchKind::Boxes;
    write_set(&root, set_path, &set).unwrap();
    let mut doc = open(set_path);
    doc.file.parameters.push(axcenity_anim::ParameterDef::Bool {
        name: "Moving".into(),
        default: false,
    });
    if let Motion::MotionMatching(matching) = &mut doc.file.states[0].motion {
        matching.use_preset("Responsive");
        matching.tags.push(axcenity_anim::TagFilter {
            parameter: "Moving".into(),
            tag: "Walk_RootMotion".into(),
        });
    }
    let ctx = crate::theme::test_context();
    draw(&ctx, &mut doc, &root, &assets);
    for _ in 0..10 {
        doc.tick(&assets, 1.0 / 30.0).unwrap();
    }
    assert!(
        doc.preview_problems().is_empty(),
        "{:?}",
        doc.preview_problems()
    );
    assert_eq!(doc.preview_matched_clip(), Some(clip("Idle")));
    doc.set_live_parameter("Moving", axcenity_core::Parameter::Bool(true));
    doc.tick(&assets, 1.0 / 30.0).unwrap();
    assert_eq!(doc.preview_matched_clip(), Some(clip("Walk_RootMotion")));
    doc.set_live_parameter("Moving", axcenity_core::Parameter::Bool(false));
    doc.tick(&assets, 1.0 / 30.0).unwrap();
    assert_eq!(doc.preview_matched_clip(), Some(clip("Idle")));
}
