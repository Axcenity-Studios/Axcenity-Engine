//! Posing a character's bones in the Animation tab: its Model stands for
//! its body (where its skeleton and Animator are), the body's bones can be
//! picked, turned and keyed, and the parts it wears follow in the preview.
//! And the Clips & Animations list's Delete, Duplicate and Rename.

use std::f32::consts::FRAC_PI_3;
use std::fs;

use axcenity_anim::PropertyName;
use axcenity_assets::Posed;
use axcenity_render::glam::Quat;

use super::tests::{copy_of_example, part};
use super::*;
use crate::animation::{Subject, animatable_of};

/// A project with the default humanoid's files and its character in the
/// Workspace, wearing a part made on the same skeleton (as a garment is).
/// Returns the app, the character's Model, its body and the part.
fn character(test: &str) -> (EditorApp, InstanceId, InstanceId, InstanceId) {
    let folder = copy_of_example("animation", test);
    axcenity_project::add_default_humanoid(&folder).unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let model = axcenity_project::default_character(&mut app.world, Vector3::new(4.0, 0.0, 0.0));
    let workspace = app.world.workspace();
    app.world.set_parent(model, Some(workspace)).unwrap();
    let body = app.world.find_first_child(model, "Body").unwrap();
    let worn = app.world.create(ClassName::MeshPart).unwrap();
    app.world.set_name(worn, "Shirt").unwrap();
    app.world
        .set_property(
            worn,
            "MeshId",
            Value::String(axcenity_project::DEFAULT_HUMANOID_MODEL_PATH.to_owned()),
        )
        .unwrap();
    app.world.set_parent(worn, Some(body)).unwrap();
    (app, model, body, worn)
}

/// Every corner of `posed`, at full detail.
fn corners(app: &EditorApp, posed: &Posed) -> Vec<[f32; 3]> {
    let model = app
        .assets
        .model_blocking(axcenity_project::DEFAULT_HUMANOID_MODEL_PATH)
        .unwrap();
    posed
        .primitives(&model)
        .into_iter()
        .flat_map(|primitive| primitive.positions.clone())
        .collect()
}

fn farthest(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max))
        .fold(0.0, f32::max)
}

#[test]
fn a_characters_model_animates_its_body_whose_bones_turn_key_and_lead_what_it_wears() {
    let (mut app, model, body, worn) = character("character-bones");
    // Selecting the character (or anything standing for it) follows its body.
    assert_eq!(animatable_of(&app.world, &app.assets, model), Some(body));
    let humanoid = app.world.find_first_child(model, "Avatar").unwrap();
    assert_eq!(animatable_of(&app.world, &app.assets, humanoid), None);
    // A Model that isn't a character is still itself.
    let crate_model = app.world.create(ClassName::Model).unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(crate_model, Some(workspace)).unwrap();
    assert_eq!(
        animatable_of(&app.world, &app.assets, crate_model),
        Some(crate_model)
    );

    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());
    let subject = Subject::of(&app.world, body).unwrap();
    assert_eq!(
        subject.animations.len(),
        1,
        "Animate put its Animation there"
    );

    let at_rest = {
        let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
        studio.pick_bone(assets, world, "LeftUpperArm");
        studio.set_playhead(0.0);
        studio.key_picked(assets, world).unwrap();
        studio.preview_poses(assets, world)
    };
    assert!(at_rest.contains_key(&body), "the body is posed");
    assert!(at_rest.contains_key(&worn), "what it wears follows it");
    {
        let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
        studio.set_playhead(1.0);
        studio
            .turn_bone(assets, world, Quat::from_rotation_x(FRAC_PI_3))
            .unwrap();
    }
    let tracks = app.animation.open_tracks();
    let [track] = tracks.as_slice() else {
        panic!("one track: {tracks:?}");
    };
    assert_eq!(track.property, PropertyName::Bone);
    assert!(
        track.target.ends_with("/LeftUpperArm"),
        "a bone path: {}",
        track.target
    );
    let times: Vec<f64> = track.keys.iter().map(|key| key.time).collect();
    assert_eq!(times, [0.0, 1.0]);

    let raised = app.animation.preview_poses(&app.assets, &app.world);
    let moved =
        |id: InstanceId| farthest(&corners(&app, &at_rest[&id]), &corners(&app, &raised[&id]));
    assert!(moved(body) > 0.1, "the arm turned: {}", moved(body));
    assert!(
        (moved(worn) - moved(body)).abs() < 1e-3,
        "the shirt moves with it: {} vs {}",
        moved(worn),
        moved(body)
    );
}

#[test]
fn the_clips_list_deletes_duplicates_and_renames_an_animation_with_undo() {
    let folder = copy_of_example("animation", "clips-list");
    let mut app = EditorApp::new(Some(&folder));
    let noodle = part(&app, "Noodle");
    app.animate(noodle);
    let animations = |app: &EditorApp| Subject::of(&app.world, noodle).unwrap().animations;
    let first = animations(&app)[0].clone();
    assert!(folder.join(&first.clip).is_file());

    // Duplicate: a copy of the clip, played by a new Animation beside it.
    app.duplicate_animation(first.id);
    let listed = animations(&app);
    assert_eq!(listed.len(), 2);
    let copy = listed[1].clone();
    assert_ne!(copy.clip, first.clip);
    assert!(folder.join(&copy.clip).is_file());
    assert_eq!(
        copy.name,
        axcenity_anim::files::clip_name(&copy.clip),
        "named after its clip"
    );

    // Delete: the Animation and its clip go; undo puts both back.
    app.delete_animation(copy.id);
    assert_eq!(animations(&app).len(), 1);
    assert!(!folder.join(&copy.clip).exists(), "its clip is deleted");
    app.undo();
    assert_eq!(animations(&app).len(), 2);
    assert!(folder.join(&copy.clip).is_file(), "undo puts the clip back");

    // A clip another Animation still plays is kept.
    app.world
        .set_property(copy.id, "Clip", Value::String(first.clip.clone()))
        .unwrap();
    app.delete_animation(copy.id);
    assert!(folder.join(&first.clip).is_file(), "still played: kept");

    // Rename: the Animation playing the clip (named after it) follows.
    let renamed = crate::animation::store::rename_clip(&folder, &first.clip, "Wave").unwrap();
    app.record_asset_files(
        "Rename".to_owned(),
        renamed.files,
        Some((first.clip.clone(), renamed.path.clone())),
    );
    let listed = animations(&app);
    assert_eq!(listed[0].clip, renamed.path);
    assert_eq!(listed[0].name, "Wave");
    app.undo();
    let listed = animations(&app);
    assert_eq!(listed[0].clip, first.clip);
    assert_eq!(listed[0].name, first.name);
    let _ = fs::remove_dir_all(&folder);
}

/// A preview 600 by 400 points.
fn preview_rect() -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))
}

#[test]
fn a_finger_can_be_picked_by_its_line_with_the_bones_hidden_once_f_frames_the_hand() {
    let (mut app, model, _body, _worn) = character("pick-a-finger");
    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());
    let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
    studio.pick_bone(assets, world, "LeftHand");
    let rect = preview_rect();
    let knuckle = |studio: &mut crate::animation::AnimationStudio| {
        studio
            .bone_on_screen(assets, world, rect, "LeftMiddleProximal")
            .unwrap()
    };
    let [a, b] = knuckle(studio);
    let far = a.distance(b);
    // F: the hand fills the preview, so a finger bone is long on screen.
    studio.frame_picked(assets, world);
    let [a, b] = knuckle(studio);
    assert!(
        a.distance(b) > far * 5.0 && a.distance(b) > 25.0,
        "framed: {far} -> {}",
        a.distance(b)
    );
    // Hovering the middle of that finger bone's line picks it, though the
    // bones aren't drawn.
    let middle = a + (b - a) * 0.5;
    assert_eq!(
        studio.bone_under(assets, world, rect, middle).as_deref(),
        Some("LeftMiddleProximal")
    );
}

#[test]
fn a_model_without_a_humanoid_previews_its_skinned_body_and_a_held_prop_keeps_its_size() {
    let (mut app, model, body, _worn) = character("posing-rig");
    // A hand-built posing rig: no Humanoid, the body and a skinned prop
    // (made on the same skeleton) with an Animator of its own.
    let humanoid = app.world.find_first_child(model, "Avatar").unwrap();
    app.world.destroy(humanoid).unwrap();
    assert_eq!(
        animatable_of(&app.world, &app.assets, model),
        Some(body),
        "its skinned body is what's animated"
    );
    let prop = app.world.create(ClassName::MeshPart).unwrap();
    app.world.set_name(prop, "Pistol").unwrap();
    app.world
        .set_property(
            prop,
            "MeshId",
            Value::String(axcenity_project::DEFAULT_HUMANOID_MODEL_PATH.to_owned()),
        )
        .unwrap();
    let small = Vector3::new(0.3, 0.2, 0.05);
    app.world
        .set_property(prop, "Size", Value::Vector3(small))
        .unwrap();
    app.world.set_parent(prop, Some(body)).unwrap();
    let animator = app.world.create(ClassName::Animator).unwrap();
    app.world.set_parent(animator, Some(prop)).unwrap();

    app.animate(body);
    let poses = {
        let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
        studio.pick_bone(assets, world, "LeftUpperArm");
        studio.preview_poses(assets, world)
    };
    assert!(poses.contains_key(&body));
    // It isn't fitted to the body like clothing: Play doesn't either.
    let size = app
        .animation
        .preview_world()
        .get(prop)
        .and_then(|i| i.property("Size"))
        .and_then(Value::as_vector3)
        .unwrap();
    assert_eq!(size, small, "the prop keeps its size");
}

#[test]
fn clicking_left_hand_in_the_drawer_selects_the_hand_and_its_fingers() {
    let (mut app, model, _body, _worn) = character("pick-a-region");
    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());
    let ctx = theme::test_context();
    let size = egui::vec2(1300.0, 900.0);
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let mut output = None;
        for events in [events, Vec::new()] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            }));
        }
        super::tests::drawn_texts(&output.unwrap())
    };
    let texts = frame(&mut app, Vec::new());
    let header = texts
        .iter()
        .find(|(text, _)| text.starts_with("Left hand  ("))
        .map(|(_, at)| *at + egui::vec2(4.0, 6.0))
        .unwrap_or_else(|| panic!("the drawer lists the regions: {texts:?}"));
    let click = |pressed| egui::Event::PointerButton {
        pos: header,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(&mut app, vec![egui::Event::PointerMoved(header)]);
    frame(&mut app, vec![click(true)]);
    let texts = frame(&mut app, vec![click(false)]);
    let selected = app.animation.selected_bone_names();
    assert_eq!(selected.first().map(String::as_str), Some("LeftHand"));
    assert!(
        selected.iter().any(|name| name == "LeftMiddleProximal") && selected.len() >= 16,
        "{selected:?}"
    );
    assert!(!selected.iter().any(|name| name.starts_with("Right")));
    // The region unfolded, listing its bones.
    assert!(
        texts.iter().any(|(text, _)| text.ends_with(" IndexDistal")),
        "{texts:?}"
    );
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("animation-bones-by-region.png"),
            size,
            vec![Vec::new(); 3],
            &mut |ui: &mut egui::Ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            },
        );
    }
}

#[test]
fn the_hands_panels_pistol_grip_keys_the_right_hand_and_mirror_gives_the_left_the_same_shape() {
    use axcenity_anim::Digit;
    use axcenity_editor_tools::posing::hands;
    let (mut app, model, _body, _worn) = character("hands-panel");
    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());
    let ctx = theme::test_context();
    let size = egui::vec2(1400.0, 1000.0);
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let mut output = None;
        for events in [events, Vec::new()] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            }));
        }
        super::tests::drawn_texts(&output.unwrap())
    };
    let press = |app: &mut EditorApp, label: &str| {
        let texts = frame(app, Vec::new());
        let at = texts
            .iter()
            .find(|(text, _)| text.ends_with(label))
            .map(|(_, at)| *at)
            .unwrap_or_else(|| panic!("{label} shows: {texts:?}"));
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(app, vec![egui::Event::PointerMoved(at)]);
        frame(app, vec![click(true)]);
        frame(app, vec![click(false)]);
    };
    press(&mut app, "Pistol grip");
    let keyed = |app: &EditorApp, name: &str| {
        app.animation
            .open_tracks()
            .iter()
            .any(|track| track.target.ends_with(name))
    };
    assert!(
        keyed(&app, "RightIndexProximal"),
        "Auto Key keyed the fingers"
    );
    assert!(!keyed(&app, "LeftIndexProximal"));
    let read = |app: &mut EditorApp, side| {
        let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
        let pose = studio.preview_bones(assets, world);
        let rig = studio.keyed_preview_rig().expect("a rig");
        let hand = hands::hands(&rig)
            .into_iter()
            .find(|hand| hand.side == side)
            .unwrap();
        let read = hand.read(&rig, &pose);
        [Digit::Index, Digit::Little].map(|digit| {
            let index = Digit::ALL.iter().position(|&d| d == digit).unwrap();
            read.fingers[index].curl(hand.finger(digit).unwrap())
        })
    };
    let [index, middle] = read(&mut app, axcenity_anim::Side::Right);
    assert!(
        (index - 0.08).abs() < 0.02,
        "trigger finger straight: {index}"
    );
    assert!(
        (middle - 0.9).abs() < 0.02,
        "the little finger wrapped: {middle}"
    );

    // Drawing the panel again changes nothing.
    let _ = frame(&mut app, Vec::new());
    assert_eq!(read(&mut app, axcenity_anim::Side::Right), [index, middle]);
    press(&mut app, "Mirror to left hand");
    assert!(keyed(&app, "LeftIndexProximal"));
    let [left_index, left_middle] = read(&mut app, axcenity_anim::Side::Left);
    assert!((left_index - index).abs() < 0.02 && (left_middle - middle).abs() < 0.02);
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("animation-hands-panel.png"),
            size,
            vec![Vec::new(); 3],
            &mut |ui: &mut egui::Ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            },
        );
    }
}

#[test]
fn mirror_flips_a_raised_arm_and_a_saved_pose_is_a_file_that_puts_it_back() {
    let (mut app, model, _body, _worn) = character("pose-library");
    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());
    let folder = app.project.as_ref().unwrap().folder.clone();
    {
        let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
        studio.pick_bone(assets, world, "LeftUpperArm");
        studio
            .turn_bone(assets, world, Quat::from_rotation_z(FRAC_PI_3))
            .unwrap();
    }
    let ctx = theme::test_context();
    let size = egui::vec2(1400.0, 1300.0);
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let mut output = None;
        for events in [events, Vec::new()] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            }));
        }
        super::tests::drawn_texts(&output.unwrap())
    };
    let find = |app: &mut EditorApp, label: &str| {
        let texts = frame(app, Vec::new());
        texts
            .iter()
            .find(|(text, _)| text.ends_with(label))
            .map(|(_, at)| *at)
            .unwrap_or_else(|| panic!("{label} shows: {texts:?}"))
    };
    let click_at = |app: &mut EditorApp, at: egui::Pos2| {
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(app, vec![egui::Event::PointerMoved(at)]);
        frame(app, vec![click(true)]);
        frame(app, vec![click(false)]);
    };
    let keyed = |app: &EditorApp, name: &str| {
        app.animation
            .open_tracks()
            .iter()
            .any(|track| track.target.ends_with(name))
    };
    assert!(keyed(&app, "LeftUpperArm") && !keyed(&app, "RightUpperArm"));
    let at = find(&mut app, " Mirror");
    click_at(&mut app, at);
    assert!(keyed(&app, "RightUpperArm"), "Mirror keyed the other arm");
    let turned = |app: &mut EditorApp, name: &str| {
        let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
        let pose = studio.preview_bones(assets, world);
        let rig = studio.keyed_preview_rig().unwrap();
        let bone = rig.bone(name).unwrap();
        pose[bone]
            .rotation
            .angle_between(rig.bones[bone].rest.rotation)
    };
    assert!(
        turned(&mut app, "RightUpperArm") > 0.9,
        "raised as the left was"
    );
    assert!(
        turned(&mut app, "LeftUpperArm") < 1e-3,
        "and the left is down"
    );

    // Save the pose as "Raised", then put it on again after changing it.
    // It's saved in the library's folder for the part of the body it's of.
    let field = find(&mut app, "Pose name");
    click_at(&mut app, field);
    frame(&mut app, vec![egui::Event::Text("Raised".into())]);
    let at = find(&mut app, "Save pose");
    click_at(&mut app, at);
    let poses = folder.join("assets/animations/Poses");
    let saved: Vec<_> = std::fs::read_dir(&poses)
        .unwrap()
        .flatten()
        .map(|folder| folder.path().join("Raised.anim.json"))
        .filter(|path| path.exists())
        .collect();
    assert_eq!(saved.len(), 1, "saved as a clip in a library folder");
    assert!(
        app.history.undo_labels().contains(&"Save pose Raised"),
        "saving it is an undo step: {:?}",
        app.history.undo_labels()
    );
    let at = find(&mut app, " Mirror");
    click_at(&mut app, at);
    assert!(turned(&mut app, "RightUpperArm") < 1e-3);
    // The selected arm was saved down; Mirror raises it, and the saved
    // pose puts it down again, leaving the other arm be.
    assert!(turned(&mut app, "LeftUpperArm") > 0.9);
    let at = find(&mut app, "Raised");
    click_at(&mut app, at);
    assert!(
        turned(&mut app, "LeftUpperArm") < 1e-3,
        "the saved pose is back"
    );

    // The built-in T-pose puts both arms out, on any humanoid.
    let at = find(&mut app, "T-pose");
    click_at(&mut app, at);
    assert!(keyed(&app, "LeftUpperArm") && keyed(&app, "RightUpperArm"));
    let level = |app: &mut EditorApp, upper: &str, hand: &str| {
        let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
        let pose = studio.preview_bones(assets, world);
        let rig = studio.keyed_preview_rig().unwrap();
        let world = rig.world(&pose);
        let at = |name: &str| world[rig.bone(name).unwrap()].w_axis.truncate();
        let arm = (at(hand) - at(upper)).normalize();
        let body = (at("Head") - at("Hips")).normalize();
        arm.dot(body).abs()
    };
    assert!(
        level(&mut app, "LeftUpperArm", "LeftHand") < 0.05,
        "left arm level"
    );
    assert!(
        level(&mut app, "RightUpperArm", "RightHand") < 0.05,
        "right arm level"
    );
}

#[test]
fn the_rig_tab_opens_the_characters_body_model_in_armature_mode_inside_the_animation_tab() {
    let (mut app, model, _body, _worn) = character("rig-tab");
    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());
    let ctx = theme::test_context();
    let size = egui::vec2(1400.0, 900.0);
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let mut output = None;
        for events in [events, Vec::new()] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            }));
        }
        super::tests::drawn_texts(&output.unwrap())
    };
    let texts = frame(&mut app, Vec::new());
    let tab = texts
        .iter()
        .find(|(text, _)| text.ends_with(" Rig"))
        .map(|(_, at)| *at)
        .unwrap_or_else(|| panic!("a Rig tab: {texts:?}"));
    assert!(texts.iter().any(|(text, _)| text.ends_with(" Animate")));
    let click = |pressed| egui::Event::PointerButton {
        pos: tab,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(&mut app, vec![egui::Event::PointerMoved(tab)]);
    frame(&mut app, vec![click(true)]);
    frame(&mut app, vec![click(false)]);
    frame(&mut app, Vec::new());
    let doc = app
        .model_studio
        .doc
        .as_ref()
        .expect("the body's model opened");
    assert_eq!(doc.path, axcenity_project::DEFAULT_HUMANOID_MODEL_PATH);
    assert_eq!(doc.mode, crate::model_studio::Mode::Armature);
    assert!(
        !app.layout.is_open(Pane::ModelStudio),
        "it's shown in the Animation tab, not the Model Studio's"
    );
    let texts = frame(&mut app, Vec::new());
    assert!(
        texts.iter().any(|(text, _)| text == "ARMATURE"),
        "the Model Studio's armature tools show: {texts:?}"
    );
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("animation-rig-tab.png"),
            size,
            vec![Vec::new(); 3],
            &mut |ui: &mut egui::Ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            },
        );
    }
}

/// Close until touching needs something held: with a block round the
/// right hand (a held prop, with its own Animator), pressing it moves the
/// fingers that were inside it out to its surface, keyed by Auto Key.
#[test]
fn close_until_touching_moves_the_fingers_to_a_held_props_surface() {
    use axcenity_editor_tools::posing::Skeleton;
    let (mut app, model, body, _worn) = character("close-until-touching");
    let folder = app.project.as_ref().unwrap().folder.clone();
    let rock = "assets/models/rock.glb";
    fs::create_dir_all(folder.join("assets/models")).unwrap();
    fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../samples/projects/roads/assets/models/rock.glb"),
        folder.join(rock),
    )
    .unwrap();
    let humanoid = app
        .assets
        .model_blocking(axcenity_project::DEFAULT_HUMANOID_MODEL_PATH)
        .unwrap();
    let rig = humanoid.rig.as_deref().unwrap();
    let rest = rig.rest_pose();
    let skeleton = Skeleton::on(&app.world, body, rig, &rest, &[]).unwrap();
    let joints = skeleton.joints();
    let hand = joints[rig.bone("RightHand").unwrap()];
    let tip = joints[rig.bone("RightMiddleDistal").unwrap()];
    // A block twice the hand's length across, round the fingers.
    let across = hand.distance(tip) * 2.0;
    let prop = app.world.create(ClassName::MeshPart).unwrap();
    app.world.set_name(prop, "Grip").unwrap();
    for (name, value) in [
        ("MeshId", Value::String(rock.into())),
        ("Size", Value::Vector3(Vector3::new(across, across, across))),
        (
            "Position",
            Value::Vector3(Vector3::new(tip.x, tip.y, tip.z)),
        ),
    ] {
        app.world.set_property(prop, name, value).unwrap();
    }
    app.world.set_parent(prop, Some(body)).unwrap();
    let animator = app.world.create(ClassName::Animator).unwrap();
    app.world.set_parent(animator, Some(prop)).unwrap();
    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());

    let ctx = theme::test_context();
    let size = egui::vec2(1400.0, 1000.0);
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let mut output = None;
        for events in [events, Vec::new()] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            }));
        }
        super::tests::drawn_texts(&output.unwrap())
    };
    let texts = frame(&mut app, Vec::new());
    let at = texts
        .iter()
        .find(|(text, _)| text.ends_with("Close until touching"))
        .map(|(_, at)| *at)
        .unwrap_or_else(|| panic!("Close until touching shows: {texts:?}"));
    let keyed = |app: &EditorApp| {
        app.animation
            .open_tracks()
            .iter()
            .any(|track| track.target.ends_with("RightMiddleProximal"))
    };
    assert!(!keyed(&app));
    let click = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(&mut app, vec![egui::Event::PointerMoved(at)]);
    frame(&mut app, vec![click(true)]);
    frame(&mut app, vec![click(false)]);
    assert!(
        keyed(&app),
        "the fingers inside the block moved, and were keyed"
    );
}

#[test]
fn animate_on_a_characters_model_animates_its_body_and_preview_on_leaves_out_what_it_wears() {
    let (mut app, model, body, worn) = character("animate-model");
    let prop = app.world.create(ClassName::MeshPart).unwrap();
    app.world.set_name(prop, "Pistol").unwrap();
    app.world
        .set_property(
            prop,
            "MeshId",
            Value::String(axcenity_project::DEFAULT_HUMANOID_MODEL_PATH.to_owned()),
        )
        .unwrap();
    app.world.set_parent(prop, Some(body)).unwrap();
    let animator = app.world.create(ClassName::Animator).unwrap();
    app.world.set_parent(animator, Some(prop)).unwrap();
    // Animate on the Model itself (as the Explorer's menu does).
    app.animate(model);
    let has_animator = |app: &EditorApp, id: InstanceId| {
        app.world.get(id).unwrap().children().iter().any(|child| {
            app.world
                .get(*child)
                .is_some_and(|c| c.class() == ClassName::Animator)
        })
    };
    assert!(has_animator(&app, body), "the body is animated");
    assert!(
        !has_animator(&app, model),
        "not the Model, which has no bones"
    );
    // Wait for the models to load: the list doesn't.
    app.assets
        .model_blocking(axcenity_project::DEFAULT_HUMANOID_MODEL_PATH)
        .unwrap();
    let listed: Vec<InstanceId> = crate::animation::skinned_near(&app.world, &app.assets, body)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert!(listed.contains(&body), "{listed:?}");
    assert!(
        listed.contains(&prop),
        "a prop with its own Animator: {listed:?}"
    );
    assert!(
        !listed.contains(&worn),
        "a worn part follows the body: {listed:?}"
    );
}

#[test]
fn a_body_with_covered_skin_previews_whole_keeping_its_identity() {
    use crate::animation::uncovered;
    let base = axcenity_project::DEFAULT_HUMANOID_MODEL_PATH;
    let hidden = axcenity_assets::hidden_mesh_id(base, 7);
    assert_eq!(uncovered(&hidden), base);
    let shaped = axcenity_assets::derived_mesh_id(&hidden, 9);
    assert_eq!(
        uncovered(&shaped),
        axcenity_assets::derived_mesh_id(base, 9)
    );
    assert_eq!(uncovered(base), base);
}

/// With `AXCENITY_SNAPSHOTS` set, the Animate view of the default
/// character as the GPU draws it: its controls (hands, feet, hips, chest,
/// head rings, and the elbow and knee knobs), saved as
/// `animation-controls.png`.
#[test]
fn snapshot_of_the_characters_controls() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let (mut app, model, _body, _worn) = character("controls-snapshot");
    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());
    {
        let (studio, assets, world) = (&mut app.animation, &app.assets, &app.world);
        studio.pick_bone(assets, world, "LeftHand");
    }
    crate::snapshot::snapshot_rendered(
        &std::path::PathBuf::from(folder).join("animation-controls.png"),
        egui::vec2(1280.0, 800.0),
        vec![Vec::new(); 4],
        |ui, render| {
            egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, Some(render)));
        },
    );
}

/// Toolkit P9: an AutoPlay Animation beside a state machine never shows in
/// Play, so the outline says so and **Add as a state** adds a state playing
/// its clip; states list the clip they play. A clip opened on its own
/// previews on what plays it, and stays open when something is selected.
#[test]
fn an_autoplay_clip_hidden_by_the_state_machine_is_added_as_a_state_and_a_clip_opened_alone_stays()
{
    let (mut app, model, body, _worn) = character("autoplay-state");
    let folder = app.project.as_ref().unwrap().folder.clone();
    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());
    let subject = Subject::of(&app.world, body).unwrap();
    assert!(
        !subject.state_machine.is_empty(),
        "the character has a state machine"
    );
    let animation = subject.animations[0].clone();
    app.world
        .set_property(animation.id, "AutoPlay", Value::Bool(true))
        .unwrap();
    // Its many states folded, so its Animations show under them.
    app.animation.fold_outline_states(true);
    let ctx = theme::test_context();
    let size = egui::vec2(1400.0, 1100.0);
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let mut output = None;
        for events in [events, Vec::new()] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            }));
        }
        super::tests::drawn_texts(&output.unwrap())
    };
    let texts = frame(&mut app, Vec::new());
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.ends_with("The state machine plays over it in Play.")),
        "the outline says the AutoPlay clip is hidden: {texts:?}"
    );
    let at = texts
        .iter()
        .find(|(t, _)| t.ends_with("Add as a state"))
        .map(|(_, at)| *at)
        .unwrap();
    let click = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(&mut app, vec![egui::Event::PointerMoved(at)]);
    frame(&mut app, vec![click(true)]);
    frame(&mut app, vec![click(false)]);
    let texts = frame(&mut app, Vec::new());
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.contains("plays it: give it a rule in States"))
            && !texts.iter().any(|(t, _)| t.ends_with("Add as a state")),
        "the warning gives way to where it plays: {texts:?}"
    );
    assert!(
        app.animation.open_state_clips().contains(&animation.clip),
        "a state plays it now: {:?}",
        app.animation.open_state_clips()
    );
    assert!(
        app.animation.showing_logic(),
        "and States shows the state machine"
    );

    // Opened from Open ▾ while the tab follows the Noodle, the character's
    // clip opens on its own: it previews on the body that plays it, and
    // selecting the character doesn't close it. Nothing tries to draw the
    // file of takes beside the body.
    let noodle = app
        .world
        .find_first_child(app.world.workspace(), "Noodle")
        .unwrap();
    app.selection = vec![noodle];
    app.selected = Some(noodle);
    frame(&mut app, Vec::new());
    let mut output = std::mem::take(&mut app.output);
    app.animation.pick_open(
        &folder,
        &app.assets,
        &animation.clip,
        &mut app.world,
        &mut output,
    );
    app.output = output;
    frame(&mut app, Vec::new());
    frame(&mut app, Vec::new());
    assert_eq!(app.animation.preview_root_name().as_deref(), Some("Body"));
    let errors = app.assets.take_errors();
    assert!(
        !errors.iter().any(|e| e.contains("no triangles")),
        "{errors:?}"
    );
    app.selection = vec![model];
    app.selected = Some(model);
    frame(&mut app, Vec::new());
    assert_eq!(
        app.animation.open_file().as_deref(),
        Some(animation.clip.as_str()),
        "still open"
    );
    // In Logic, the Noodle's state machine isn't kept: selecting the
    // character shows the character's.
    app.animation.show_logic();
    app.selection = vec![noodle];
    app.selected = Some(noodle);
    frame(&mut app, Vec::new());
    app.selection = vec![model];
    app.selected = Some(model);
    frame(&mut app, Vec::new());
    assert!(
        app.animation.open_state_clips().contains(&animation.clip),
        "States follows to the character's state machine: {:?}",
        app.animation.open_state_clips()
    );
    let _ = fs::remove_dir_all(&folder);
}

/// Paul's pistol swap: a prop the clip keys is deleted in the Explorer and
/// a new one is put in. The Objects list shows the new one without ↻, and
/// the old one's tracks can be pointed at it with "Point at…".
#[test]
fn a_prop_replaced_in_the_explorer_shows_and_its_tracks_point_at_the_new_one() {
    let (mut app, model, body, _worn) = character("prop-swap");
    let old = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(old, "PistolPreview").unwrap();
    app.world.set_parent(old, Some(body)).unwrap();
    app.animate(animatable_of(&app.world, &app.assets, model).unwrap());
    app.animation
        .move_in_preview(vec![axcenity_anim::EvaluatedProperty {
            target: "PistolPreview".into(),
            property: PropertyName::Position,
            value: vec![4.0, 1.0, 0.5],
        }]);
    assert!(
        app.animation
            .open_tracks()
            .iter()
            .any(|t| t.target == "PistolPreview")
    );
    let ctx = theme::test_context();
    let clock = std::cell::Cell::new(0.0);
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let mut output = None;
        for events in [events, Vec::new()] {
            clock.set(clock.get() + 0.05);
            let input = egui::RawInput {
                time: Some(clock.get()),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 1000.0),
                )),
                events,
                ..Default::default()
            };
            output = Some(crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.animation_pane(ui, None));
            }));
        }
        super::tests::drawn_texts(&output.unwrap())
    };
    frame(&mut app, Vec::new());

    // Swapped in the Explorer: the old one deleted, the new one put in.
    app.world.destroy(old).unwrap();
    let new = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(new, "Meshy1911").unwrap();
    app.world.set_parent(new, Some(body)).unwrap();
    let texts = frame(&mut app, Vec::new());
    let at = |texts: &[(String, egui::Pos2)], end: &str| {
        texts
            .iter()
            .find(|(t, _)| t.ends_with(end))
            .map(|(_, at)| *at)
            .unwrap_or_else(|| panic!("no {end}: {texts:?}"))
    };
    let _ = at(&texts, " Meshy1911");
    // The old one is listed as gone, with Point at… to move its tracks
    // (the menu itself is checked on the PC: egui's popups don't open in
    // this harness).
    let _ = at(&texts, " PistolPreview");
    let _ = at(&texts, "Point at…");
    assert!(
        app.animation
            .point_open_clip_at("PistolPreview", "Meshy1911"),
        "its Position track moves onto the new one"
    );
    let targets: Vec<String> = app
        .animation
        .open_tracks()
        .into_iter()
        .filter(|t| t.property == PropertyName::Position)
        .map(|t| t.target)
        .collect();
    assert_eq!(targets, ["Meshy1911"]);
    let _ = fs::remove_dir_all(app.project.as_ref().unwrap().folder.clone());
}
