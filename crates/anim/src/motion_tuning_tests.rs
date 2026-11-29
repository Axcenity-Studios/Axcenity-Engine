//! MM6: tag filters, the box search and tuning presets. A filter never
//! lets an untagged frame be picked (and leaves a clip it stops letting
//! through at once); the box search finds exactly what a search through
//! every frame finds; presets are named and found again.

use std::sync::Arc;

use axcenity_assets::{Rig, RigDefinitions};
use axcenity_core::Parameter;
use glam::{Mat4, Quat, Vec3};

use crate::files::{Motion, MotionMatching, ParameterDef, StateDef, StateMachineFile, TagFilter};
use crate::motion_db::{FEATURES, MotionDatabase, trajectory_features};
use crate::motion_db_tests::{biped, loader, set, takes};
use crate::motion_match::Desired;
use crate::motion_set::{FeatureWeights, MotionSetFile, SearchKind};
use crate::{Compiled, Machine, Parameters};

const DT: f64 = 1.0 / 60.0;
const SET: &str = "assets/animations/walker/Moves.motionset.json";

fn database(file: &MotionSetFile, rig: &Rig) -> MotionDatabase {
    let (db, problems) =
        MotionDatabase::build(file, rig, &RigDefinitions::default(), loader(takes())).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    db
}

/// One Motion Matching state over `db` with `settings`, and a Bool
/// parameter `Turning`. Returns the compile and bind problems too.
fn machine(db: MotionDatabase, settings: MotionMatching, rig: &Rig) -> (Compiled, Vec<String>) {
    let file = StateMachineFile {
        parameters: vec![ParameterDef::Bool {
            name: "Turning".into(),
            default: false,
        }],
        states: vec![StateDef::new(
            "Move",
            Motion::MotionMatching(settings),
            [0.0, 0.0],
        )],
        ..StateMachineFile::default()
    };
    let (mut compiled, mut problems) = Compiled::new(file, Some(rig), |_| Err("no clips".into()));
    let db = Arc::new(db);
    problems.extend(compiled.bind_motion_sets(&mut |_| Ok(db.clone())));
    (compiled, problems)
}

/// Walking -Z at the walk's speed, in the model file's space.
fn walking() -> Desired {
    let points: Vec<(Vec3, f32)> = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]
        .iter()
        .map(|t| (Vec3::new(0.0, 0.0, -1.5 * t), 0.0))
        .collect();
    Desired {
        path: trajectory_features(&points, Quat::IDENTITY, Vec3::ONE, Mat4::IDENTITY),
        speed: 1.5,
    }
}

/// The tags of the clip state 0's matcher plays.
fn playing_tags(machine: &Machine, compiled: &Compiled) -> Vec<String> {
    let matcher = machine.matcher(0).expect("a matcher");
    let (_, db) = compiled.matching(0).unwrap();
    db.clips[matcher.clip].tags.clone()
}

#[test]
fn a_tag_filter_never_picks_an_untagged_frame() {
    let rig = biped();
    let mut file = set(&[("Walk", false), ("TurnLeft", true), ("Idle", false)]);
    file.frame_rate = 30.0;
    let db = database(&file, &rig);
    let mut settings = MotionMatching::new(SET);
    settings.tags = vec![TagFilter {
        parameter: "Turning".into(),
        tag: "TurnLeft".into(),
    }];
    let (compiled, problems) = machine(db, settings, &rig);
    assert!(problems.is_empty(), "{problems:?}");
    let mut machine = Machine::new(&compiled);
    let mut parameters = Parameters::new();
    parameters.insert("Turning".into(), Parameter::Bool(false));
    for (turning, frames) in [(false, 60), (true, 60), (false, 60)] {
        parameters.insert("Turning".into(), Parameter::Bool(turning));
        for frame in 0..frames {
            machine.desired = Some(walking());
            machine.advance(&compiled, Some(&rig), &parameters, DT);
            let tags = playing_tags(&machine, &compiled);
            // Each frame, straight after the parameter changes too.
            assert_eq!(
                tags.contains(&"TurnLeft".to_owned()),
                turning,
                "frame {frame} with Turning {turning}: {tags:?}"
            );
        }
    }
}

#[test]
fn a_filter_by_a_missing_parameter_or_an_unused_tag_is_reported() {
    let rig = biped();
    let file = set(&[("Walk", false), ("Idle", false)]);
    let mut settings = MotionMatching::new(SET);
    settings.tags = vec![
        TagFilter {
            parameter: "Crouched".into(),
            tag: "Walk".into(),
        },
        TagFilter {
            parameter: "Turning".into(),
            tag: "Crouch".into(),
        },
    ];
    let (_, problems) = machine(database(&file, &rig), settings, &rig);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(
        problems[0].contains("`Crouched`, which isn't a parameter"),
        "{problems:?}"
    );
    assert!(problems[1].contains("tagged `Crouch`"), "{problems:?}");
}

#[test]
fn the_box_search_finds_what_every_frame_finds() {
    let rig = biped();
    let mut file = set(&[
        ("Walk", true),
        ("TurnLeft", true),
        ("Idle", false),
        ("Long 1", true),
    ]);
    file.frame_rate = 60.0;
    let db = database(&file, &rig);
    // A small, repeatable spread of queries: the database's own frames
    // nudged, and paths from standing to running every way round.
    let mut seed = 12345_u32;
    let mut next = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
    };
    let mut checked = 0;
    for n in 0..400 {
        let frame = (n * 37) % db.frames.len();
        let way = Quat::from_rotation_y(next() * std::f32::consts::PI) * Vec3::NEG_Z;
        let speed = (next() + 1.0) * 2.0;
        let points: Vec<(Vec3, f32)> = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]
            .iter()
            .map(|t| (way * speed * t, next() * t))
            .collect();
        let path = trajectory_features(&points, Quat::IDENTITY, Vec3::ONE, Mat4::IDENTITY);
        let mut query = db.query(frame, &path);
        for value in &mut query[12..FEATURES] {
            *value += next() * 0.5;
        }
        for only_walks in [false, true] {
            let allowed = |clip: &crate::motion_db::DbClip| {
                !only_walks || clip.tags.iter().any(|t| t == "Walk")
            };
            let every = db.search_every_frame(&query, allowed);
            let boxes = db.search_by_boxes(&query, allowed);
            assert_eq!(every, boxes, "query {n}, only walks {only_walks}");
            checked += 1;
        }
    }
    assert_eq!(checked, 800);
    // The set says which one `search` uses.
    file.search = SearchKind::Boxes;
    let db = database(&file, &rig);
    assert_eq!(db.search_kind, SearchKind::Boxes);
    let query = db.query(10, &[0.0; 12]);
    assert_eq!(
        db.search(&query, |_| true),
        db.search_every_frame(&query, |_| true)
    );
}

#[test]
fn presets_are_named_and_found_again() {
    assert_eq!(FeatureWeights::default().preset(), Some("Balanced"));
    for (name, weights) in FeatureWeights::PRESETS {
        assert_eq!(weights.preset(), Some(name));
    }
    let mut settings = MotionMatching::new(SET);
    assert_eq!(settings.preset(), Some("Balanced"));
    assert!(settings.use_preset("Responsive"));
    assert_eq!(settings.preset(), Some("Responsive"));
    assert!(settings.search_every < MotionMatching::new(SET).search_every);
    assert!(!settings.use_preset("Nonsense"));
    settings.blend = 0.42;
    assert_eq!(settings.preset(), None);
    // The new fields round-trip, and are left out at their defaults.
    let mut file = MotionSetFile::default();
    assert!(!file.to_json().contains("search"));
    file.search = SearchKind::Boxes;
    assert_eq!(MotionSetFile::from_json(&file.to_json()).unwrap(), file);
    let json = serde_json::to_string(&MotionMatching::new(SET)).unwrap();
    assert!(!json.contains("tags"), "{json}");
    settings.tags = vec![TagFilter {
        parameter: "Crouched".into(),
        tag: "Crouch".into(),
    }];
    let json = serde_json::to_string(&settings).unwrap();
    assert_eq!(
        serde_json::from_str::<MotionMatching>(&json).unwrap(),
        settings
    );
}
