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
    assert_eq!(animatable_of(&app.world, model), Some(body));
    let humanoid = app.world.find_first_child(model, "Humanoid").unwrap();
    assert_eq!(animatable_of(&app.world, humanoid), None);
    // A Model that isn't a character is still itself.
    let crate_model = app.world.create(ClassName::Model).unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(crate_model, Some(workspace)).unwrap();
    assert_eq!(animatable_of(&app.world, crate_model), Some(crate_model));

    app.animate(animatable_of(&app.world, model).unwrap());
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
