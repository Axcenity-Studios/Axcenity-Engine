//! Strikes on the human base with the starter animations (Quaternius's
//! library, CC0): each attack's window is found from its motion where the
//! blow goes out, the fist or foot reaches out in front, and a swept fist
//! doesn't pass through an arm between frames.

use std::path::Path;

use axcenity_assets::{Assets, Model};
use glam::{Mat4, Vec3};

use crate::Clip;
use crate::body_capsules::{BodyCapsules, BodyPart, Capsule};
use crate::files::{ClipEvent, ClipFile, TakeLink};
use crate::retarget::Side;
use crate::strike::{StrikePath, closest_points, contact, swept_contact};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const TAKES: &str = "assets/models/Humanoid/HumanoidAnimations.glb";

fn assets() -> Assets {
    Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"))
}

fn model(assets: &Assets) -> std::sync::Arc<Model> {
    assets.model_blocking(MODEL).unwrap()
}

/// The take named `take` as a clip over its whole length, bound to the
/// human base, with `events`.
fn clip(assets: &Assets, model: &Model, take: &str, events: Vec<ClipEvent>) -> Clip {
    let takes = assets.takes(TAKES).expect("the starter animations");
    let duration = takes
        .iter()
        .find(|t| t.name == take)
        .unwrap_or_else(|| panic!("no take {take}"))
        .duration as f64;
    let file = ClipFile {
        format_version: 2,
        duration,
        looping: false,
        link: Some(TakeLink {
            source: TAKES.to_owned(),
            take: take.to_owned(),
            start: 0.0,
            end: duration,
            root_motion: false,
            retarget: None,
        }),
        tracks: Vec::new(),
        events,
    };
    Clip::bind(file, Some(takes), model.rig.as_deref()).unwrap()
}

fn path(take: &str, parts: &[BodyPart]) -> StrikePath {
    let assets = assets();
    let model = model(&assets);
    let shape = BodyCapsules::of(&model).unwrap();
    let clip = clip(&assets, &model, take, Vec::new());
    StrikePath::bake(&model, &shape, &clip, parts).unwrap()
}

const RIGHT_FIST: [BodyPart; 2] = [BodyPart::Hand(Side::Right), BodyPart::Forearm(Side::Right)];
const LEFT_FIST: [BodyPart; 2] = [BodyPart::Hand(Side::Left), BodyPart::Forearm(Side::Left)];

/// The leading part's far end at `time`, in the file's space (the human
/// base faces +Z, metres).
fn tip(path: &StrikePath, time: f32) -> Vec3 {
    path.capsules_at(time, Mat4::IDENTITY)[0].b
}

#[test]
fn a_punch_hits_only_while_its_fist_goes_out() {
    // Which fist each punch throws is the library's; try both and keep the
    // one that reaches out further.
    for take in ["PunchJab", "PunchCross", "BoxingJab", "BoxingCross"] {
        let right = path(take, &RIGHT_FIST);
        let left = path(take, &LEFT_FIST);
        let punch = if right.reach >= left.reach {
            right
        } else {
            left
        };
        let window = punch.window;
        assert!(!window.from_events);
        assert!(
            window.start > 0.0 && window.end < punch.duration,
            "{take}: window {window:?} of {}",
            punch.duration
        );
        assert!(
            (0.03..0.4).contains(&window.length()),
            "{take}: a punch is quick, window {window:?}"
        );
        // Out in front of the chest at the end of the window, and further
        // than at its start.
        let (start, end) = (tip(&punch, window.start), tip(&punch, window.end));
        assert!(end.z > 0.25, "{take}: fist at {end}");
        assert!(
            end.z > start.z,
            "{take}: the fist goes out, {start} -> {end}"
        );
        assert!(
            (0.4..0.95).contains(&punch.reach),
            "{take}: reach {} m",
            punch.reach
        );
        assert!(punch.speed > 2.0, "{take}: fist speed {} m/s", punch.speed);
        assert!(window.contains(punch.peak));
    }
}

#[test]
fn sword_slashes_and_a_zombie_scratch_have_windows_mid_swing() {
    for take in ["SwordSlashA", "SwordSlashB", "SwordAttack", "ZombieScratch"] {
        let swing = path(take, &RIGHT_FIST);
        let window = swing.window;
        assert!(
            window.start > 0.02 && window.end <= swing.duration,
            "{take}: {window:?} of {}",
            swing.duration
        );
        assert!(
            window.length() < swing.duration * 0.6,
            "{take}: the window is part of the swing, {window:?} of {}",
            swing.duration
        );
        assert!(swing.speed > 1.5, "{take}: {} m/s", swing.speed);
    }
}

#[test]
fn a_clip_that_names_its_window_keeps_it() {
    let assets = assets();
    let model = model(&assets);
    let shape = BodyCapsules::of(&model).unwrap();
    let events = vec![
        ClipEvent {
            time: 0.1,
            name: "HitStart".into(),
        },
        ClipEvent {
            time: 0.25,
            name: "HitEnd".into(),
        },
    ];
    let clip = clip(&assets, &model, "PunchJab", events);
    let punch = StrikePath::bake(&model, &shape, &clip, &RIGHT_FIST).unwrap();
    assert!(punch.window.from_events);
    assert!((punch.window.start - 0.1).abs() < 1e-6);
    assert!((punch.window.end - 0.25).abs() < 1e-6);
}

#[test]
fn a_placed_path_follows_the_character_and_its_hand_bone() {
    let punch = path("PunchJab", &RIGHT_FIST);
    let time = punch.peak;
    let place = Mat4::from_translation(Vec3::new(10.0, 0.0, -4.0))
        * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2)
        * Mat4::from_scale(Vec3::splat(2.0));
    let here = punch.capsules_at(time, Mat4::IDENTITY);
    let there = punch.capsules_at(time, place);
    assert_eq!(here.len(), 2);
    assert_eq!(there[0].bone, "RightHand");
    assert!((there[0].b - place.transform_point3(here[0].b)).length() < 1e-4);
    assert!((there[0].radius - here[0].radius * 2.0).abs() < 1e-5);
    // The hand bone is at the hand capsule's wrist end.
    let hand = punch.bone_at(0, time).unwrap().w_axis.truncate();
    assert!(
        hand.distance(here[0].a) < 0.06,
        "hand bone {hand}, capsule from {}",
        here[0].a
    );
}

fn capsule(a: Vec3, b: Vec3, radius: f32) -> Capsule {
    Capsule {
        bone: String::new(),
        a,
        b,
        radius,
    }
}

#[test]
fn closest_points_of_crossing_and_parallel_segments() {
    let (p, q) = closest_points(
        Vec3::new(-1.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, -1.0, 1.0),
        Vec3::new(0.0, 1.0, 1.0),
    );
    assert!(p.distance(Vec3::ZERO) < 1e-6 && q.distance(Vec3::Z) < 1e-6);
    // Parallel, overlapping: any pair one apart.
    let (p, q) = closest_points(Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Y + Vec3::X * 2.0);
    assert!((p.distance(q) - 1.0).abs() < 1e-6);
    // Points.
    let (p, q) = closest_points(Vec3::ZERO, Vec3::ZERO, Vec3::Z, Vec3::Z);
    assert_eq!((p, q), (Vec3::ZERO, Vec3::Z));
}

#[test]
fn contact_is_on_the_target_toward_the_striker() {
    let arm = capsule(Vec3::new(0.0, -0.2, 0.0), Vec3::new(0.0, 0.2, 0.0), 0.05);
    let fist = capsule(Vec3::new(0.08, 0.0, 0.0), Vec3::new(0.3, 0.0, 0.0), 0.04);
    let hit = contact(&fist, &arm).expect("overlapping");
    assert!(hit.point.distance(Vec3::new(0.05, 0.0, 0.0)) < 1e-5);
    assert!((hit.depth - 0.01).abs() < 1e-5);
    let apart = capsule(Vec3::new(0.2, 0.0, 0.0), Vec3::new(0.4, 0.0, 0.0), 0.04);
    assert!(contact(&apart, &arm).is_none());
}

#[test]
fn a_fast_fist_does_not_pass_through_a_thin_arm_between_frames() {
    let arm = capsule(Vec3::new(0.0, -0.2, 0.0), Vec3::new(0.0, 0.2, 0.0), 0.03);
    // Half a metre in one frame, from one side of the arm to the other.
    let before = capsule(Vec3::new(-0.4, 0.0, 0.0), Vec3::new(-0.25, 0.0, 0.0), 0.04);
    let after = capsule(Vec3::new(0.1, 0.0, 0.0), Vec3::new(0.25, 0.0, 0.0), 0.04);
    assert!(contact(&before, &arm).is_none() && contact(&after, &arm).is_none());
    let hit = swept_contact(&before, &after, &arm).expect("swept through");
    assert!(hit.direction.distance(Vec3::X) < 1e-5);
    assert!(hit.at > 0.0 && hit.at < 1.0);
    assert!(
        hit.point.x < 0.0,
        "first touched on the near side: {}",
        hit.point
    );
    // Passing well clear of it.
    let high = |c: &Capsule| capsule(c.a + Vec3::Y, c.b + Vec3::Y, c.radius);
    assert!(swept_contact(&high(&before), &high(&after), &arm).is_none());
}
