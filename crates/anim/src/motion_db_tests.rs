//! MM3: a Motion Set's database. Features of generated takes match values
//! worked out by hand, mirrored copies turn the other way, searches find
//! the frame that fits, and the cache builds again only when a file changes.

use std::sync::Arc;

use axcenity_assets::{Assets, BoneTransform, Keys, Rig, RigDefinitions, Take, Track};
use glam::{Mat4, Quat, Vec3};

use crate::motion_db::{FEATURES, MotionDatabase, MotionDatabases, trajectory_features};
use crate::motion_set::{MotionClip, MotionSetFile};
use crate::{ClipFile, LoadedClip};

const MODEL: &str = "assets/models/walker.fbx";

/// Hips a metre up, two legs (thigh, shin, foot) and a spine.
pub(crate) fn biped() -> Rig {
    let bone = |name: &str, parent: Option<usize>, at: Vec3| axcenity_assets::Bone {
        name: name.into(),
        parent,
        rest: BoneTransform {
            translation: at,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        },
    };
    Rig {
        bones: vec![
            bone("Hips", None, Vec3::new(0.0, 1.0, 0.0)),
            bone("LeftUpperLeg", Some(0), Vec3::new(-0.2, 0.0, 0.0)),
            bone("LeftLowerLeg", Some(1), Vec3::new(0.0, -0.5, 0.0)),
            bone("LeftFoot", Some(2), Vec3::new(0.0, -0.45, 0.0)),
            bone("RightUpperLeg", Some(0), Vec3::new(0.2, 0.0, 0.0)),
            bone("RightLowerLeg", Some(4), Vec3::new(0.0, -0.5, 0.0)),
            bone("RightFoot", Some(5), Vec3::new(0.0, -0.45, 0.0)),
            bone("Spine", Some(0), Vec3::new(0.0, 0.2, 0.0)),
            bone("Head", Some(7), Vec3::new(0.0, 0.5, 0.0)),
        ],
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    }
}

fn track(bone: &str, translation: Keys<Vec3>, rotation: Keys<Quat>) -> Track {
    Track {
        bone: bone.into(),
        translation,
        rotation,
        scale: Keys::default(),
    }
}

/// Legs swinging (each the other way round) over `seconds`, `steps` times.
fn legs(seconds: f32, steps: usize) -> Vec<Track> {
    let count = steps * 4;
    let times: Vec<f32> = (0..=count)
        .map(|i| i as f32 / count as f32 * seconds)
        .collect();
    let swing = |sign: f32| Keys {
        times: times.clone(),
        values: (0..=count)
            .map(|i| {
                let s = [0.0, 1.0, 0.0, -1.0][i % 4];
                Quat::from_rotation_x(sign * s * 0.4)
            })
            .collect(),
    };
    vec![
        track("LeftUpperLeg", Keys::default(), swing(1.0)),
        track("RightUpperLeg", Keys::default(), swing(-1.0)),
    ]
}

fn take(name: &str, seconds: f32, hips: Track, steps: usize) -> Take {
    let mut tracks = vec![hips];
    tracks.extend(legs(seconds, steps));
    Take {
        skeleton: Default::default(),
        clip: Default::default(),
        name: name.into(),
        duration: seconds,
        frame_rate: 30.0,
        tracks,
    }
}

/// `Walk`: a second, -Z at 1.5 m/s. `TurnLeft`: a second, a quarter
/// circle of radius 1 m turning left (to face -X). `Idle`: standing.
/// `Long n`: a walk of `n` seconds, for the bench.
pub(crate) fn takes() -> Arc<Vec<Take>> {
    let up = Vec3::new(0.0, 1.0, 0.0);
    let walk = take(
        "Walk",
        1.0,
        track(
            "Hips",
            Keys {
                times: vec![0.0, 1.0],
                values: vec![up, up + Vec3::new(0.0, 0.0, -1.5)],
            },
            Keys::default(),
        ),
        2,
    );
    let steps = 30;
    let angle = |i: usize| i as f32 / steps as f32 * std::f32::consts::FRAC_PI_2;
    let turn = take(
        "TurnLeft",
        1.0,
        track(
            "Hips",
            Keys {
                times: (0..=steps).map(|i| i as f32 / steps as f32).collect(),
                values: (0..=steps)
                    .map(|i| up + Vec3::new(angle(i).cos() - 1.0, 0.0, -angle(i).sin()))
                    .collect(),
            },
            Keys {
                times: (0..=steps).map(|i| i as f32 / steps as f32).collect(),
                values: (0..=steps)
                    .map(|i| Quat::from_rotation_y(angle(i)))
                    .collect(),
            },
        ),
        2,
    );
    let idle = take(
        "Idle",
        1.0,
        track(
            "Hips",
            Keys {
                times: vec![0.0, 0.5, 1.0],
                values: vec![up, up + Vec3::new(0.0, -0.02, 0.0), up],
            },
            Keys::default(),
        ),
        0,
    );
    let mut all = vec![walk, turn, idle];
    for n in 1..=10 {
        let seconds = 30.0;
        all.push(take(
            &format!("Long {n}"),
            seconds,
            track(
                "Hips",
                Keys {
                    times: vec![0.0, seconds],
                    values: vec![up, up + Vec3::new(0.1 * n as f32, 0.0, -seconds)],
                },
                Keys {
                    times: vec![0.0, seconds],
                    values: vec![Quat::IDENTITY, Quat::from_rotation_y(0.05 * n as f32)],
                },
            ),
            30,
        ));
    }
    Arc::new(all)
}

pub(crate) fn clip_path(take: &str) -> String {
    format!("assets/animations/walker/{take}.anim.json")
}

pub(crate) fn clip_file(take: &str) -> ClipFile {
    let seconds = if take.starts_with("Long") { 30.0 } else { 1.0 };
    let mut file = ClipFile::linked(MODEL, take, 0.0, seconds);
    file.looping = take != "TurnLeft";
    file.link.as_mut().unwrap().root_motion = take != "Idle";
    file
}

pub(crate) fn loader(takes: Arc<Vec<Take>>) -> impl FnMut(&str) -> Result<LoadedClip, String> {
    move |path: &str| {
        let name = path
            .strip_prefix("assets/animations/walker/")
            .and_then(|rest| rest.strip_suffix(".anim.json"))
            .ok_or("no such clip")?;
        Ok(LoadedClip::new(clip_file(name), Some(takes.clone())))
    }
}

pub(crate) fn set(clips: &[(&str, bool)]) -> MotionSetFile {
    MotionSetFile {
        clips: clips
            .iter()
            .map(|(take, mirror)| {
                let mut clip = MotionClip::new(clip_path(take));
                clip.mirror = *mirror;
                clip.tags = vec![take.to_string()];
                clip
            })
            .collect(),
        ..MotionSetFile::default()
    }
}

fn build(clips: &[(&str, bool)]) -> MotionDatabase {
    let (db, problems) = MotionDatabase::build(
        &set(clips),
        &biped(),
        &RigDefinitions::default(),
        loader(takes()),
    )
    .unwrap();
    assert_eq!(problems, Vec::<String>::new());
    db
}

/// Frame `frame`'s raw features.
fn raw(db: &MotionDatabase, frame: usize) -> Vec<f32> {
    db.row(frame)
        .iter()
        .enumerate()
        .map(|(n, value)| db.raw(n, *value))
        .collect()
}

fn near(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn a_walks_features_match_its_path_and_speed() {
    let db = build(&[("Walk", false), ("Idle", false)]);
    let walk = &db.clips[0];
    assert_eq!(walk.count, 30, "a looping second at 30 fps");
    for frame in walk.first..walk.first + walk.count {
        let f = raw(&db, frame);
        // A third, two thirds and a second ahead: 0.5, 1 and 1.5 m forward
        // (-Z), still facing the same way.
        for (k, ahead) in [0.5, 1.0, 1.5].into_iter().enumerate() {
            assert!(near(f[k * 2], 0.0, 1e-3), "{f:?}");
            assert!(near(f[k * 2 + 1], -ahead, 1e-3), "frame {frame}: {f:?}");
            assert!(near(f[6 + k * 2], 0.0, 1e-4) && near(f[6 + k * 2 + 1], -1.0, 1e-4));
        }
        // The hips move with the walk: 1.5 m/s forward.
        assert!(near(f[24], 0.0, 1e-3) && near(f[25], 0.0, 1e-3), "{f:?}");
        assert!(near(f[26], -1.5, 1e-2), "frame {frame}: {f:?}");
    }
    // The feet are under the hips, a metre less 5 cm down at rest.
    let idle = &db.clips[1];
    let f = raw(&db, idle.first);
    assert!(
        near(f[12], -0.2, 1e-3) && near(f[13], 0.05, 1e-3) && near(f[14], 0.0, 1e-3),
        "{f:?}"
    );
    assert!(near(f[15], 0.2, 1e-3), "{f:?}");
    // Standing still, nothing ahead.
    assert!(near(f[5], 0.0, 1e-4) && near(f[26], 0.0, 1e-3));
}

#[test]
fn a_turn_faces_round_and_its_mirror_turns_the_other_way() {
    let db = build(&[("TurnLeft", true)]);
    let (turn, mirrored) = (&db.clips[0], &db.clips[1]);
    assert!(!turn.mirrored && mirrored.mirrored);
    assert_eq!(turn.count, 31, "a second that doesn't loop, both ends");
    let f = raw(&db, turn.first);
    // A second on, the quarter circle ends a metre left and a metre on,
    // facing left (-X).
    assert!(near(f[4], -1.0, 0.02) && near(f[5], -1.0, 0.02), "{f:?}");
    assert!(near(f[10], -1.0, 0.01) && near(f[11], 0.0, 0.02), "{f:?}");
    let m = raw(&db, mirrored.first);
    assert!(near(m[4], 1.0, 0.02) && near(m[5], -1.0, 0.02), "{m:?}");
    assert!(near(m[10], 1.0, 0.01) && near(m[11], 0.0, 0.02), "{m:?}");
    // Its end looks no further: the path stays where the clip ends.
    let last = raw(&db, turn.first + turn.count - 1);
    assert!(
        near(last[4], 0.0, 1e-3) && near(last[5], 0.0, 1e-3),
        "{last:?}"
    );
}

#[test]
fn a_search_finds_the_frame_whose_path_fits() {
    let db = build(&[("Walk", false), ("TurnLeft", true), ("Idle", false)]);
    let walk = db.clips[0].first + 10;
    // Asked to walk on: a walk frame, almost exactly.
    let ahead: Vec<(Vec3, f32)> = [0.0_f32, 0.5, 1.0, 1.5]
        .iter()
        .map(|d| (Vec3::new(0.0, 0.0, -d), 0.0))
        .collect();
    let path = trajectory_features(&ahead, Quat::IDENTITY, Vec3::ONE, Mat4::IDENTITY);
    let found = db.search(&db.query(walk, &path), |_| true).unwrap();
    assert_eq!(db.frames[found.frame].clip, 0, "{found:?}");
    assert!(found.cost < 0.05, "{found:?}");
    // Asked to turn right: the mirrored turn, from its start.
    let right: Vec<(Vec3, f32)> = (0..4)
        .map(|k| {
            let a = k as f32 / 3.0 * std::f32::consts::FRAC_PI_2;
            (Vec3::new(1.0 - a.cos(), 0.0, -a.sin()), -a)
        })
        .collect();
    let path = trajectory_features(&right, Quat::IDENTITY, Vec3::ONE, Mat4::IDENTITY);
    let found = db.search(&db.query(walk, &path), |_| true).unwrap();
    let clip = &db.clips[db.frames[found.frame].clip as usize];
    assert!(
        clip.path.ends_with("TurnLeft.anim.json") && clip.mirrored,
        "{found:?}"
    );
    assert!(
        db.frames[found.frame].time < 0.2,
        "{:?}",
        db.frames[found.frame]
    );
    // Only the clips let through are searched.
    let found = db
        .search(&db.query(walk, &path), |clip| {
            clip.tags.iter().any(|t| t == "Idle")
        })
        .unwrap();
    assert_eq!(db.frames[found.frame].clip, 3);
    // The breakdown adds up to the cost.
    let costs = db.costs(&db.query(walk, &path), found.frame);
    assert!(near(costs.iter().sum::<f32>(), found.cost, 1e-3));
}

#[test]
fn a_path_turned_with_the_part_reads_the_same_in_its_own_frame() {
    // The part faces -X (turned 90° left) and walks that way, twice as big
    // as its file: the same features as walking -Z at half the speed.
    let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let start = Vec3::new(10.0, 2.0, 5.0);
    let points: Vec<(Vec3, f32)> = [0.0_f32, 1.0, 2.0, 3.0]
        .iter()
        .map(|d| (start + Vec3::new(-d, 0.0, 0.0), std::f32::consts::FRAC_PI_2))
        .collect();
    let path = trajectory_features(&points, turn, Vec3::splat(2.0), Mat4::IDENTITY);
    let want = [
        0.0, -0.5, 0.0, -1.0, 0.0, -1.5, 0.0, -1.0, 0.0, -1.0, 0.0, -1.0,
    ];
    for (got, want) in path.iter().zip(want) {
        assert!(near(*got, want, 1e-5), "{path:?}");
    }
}

#[test]
fn left_out_ranges_are_never_picked_and_bad_clips_are_reported() {
    let mut file = set(&[("Walk", false), ("Missing", false)]);
    file.clips[0].exclude = vec![[0.0, 0.5]];
    let (db, problems) =
        MotionDatabase::build(&file, &biped(), &RigDefinitions::default(), loader(takes()))
            .unwrap();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("Missing"), "{problems:?}");
    let walk = &db.clips[0];
    for frame in &db.frames[walk.first..walk.first + walk.count] {
        assert_eq!(frame.usable, frame.time > 0.5, "{frame:?}");
    }
    let query = db.query(walk.first, &[0.0; 12]);
    let found = db.search(&query, |_| true).unwrap();
    assert!(db.frames[found.frame].time > 0.5);
    // A skeleton with no feet can't have a database.
    let mut footless = biped();
    for bone in &mut footless.bones {
        bone.name = bone.name.replace("Foot", "Paw");
    }
    let err = MotionDatabase::build(
        &file,
        &footless,
        &RigDefinitions::default(),
        loader(takes()),
    )
    .unwrap_err();
    assert!(err.contains("LeftFoot"), "{err}");
}

#[test]
fn the_cache_builds_again_only_when_a_file_changes() {
    // Keyed clips in a project folder (no model file needed).
    let root = std::env::temp_dir().join(format!(
        "axcenity-motion-db-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("assets/animations/walker");
    std::fs::create_dir_all(&folder).unwrap();
    let rig = biped();
    let paths = crate::bone_paths(&rig);
    let keyed = |lean: f32| {
        let mut file = ClipFile::new(1.0);
        file.looping = true;
        file.tracks.push(crate::files::PropertyTrack {
            id: "hips".into(),
            target: paths[0].clone(),
            property: crate::files::PropertyName::Bone,
            keys: [0.0, 1.0]
                .iter()
                .map(|&t| {
                    let transform = BoneTransform {
                        translation: Vec3::new(0.0, 1.0, 0.0),
                        rotation: Quat::from_rotation_x(lean * t as f32),
                        scale: Vec3::ONE,
                    };
                    crate::files::PropertyKeyframe::new(
                        format!("k{t}"),
                        t,
                        crate::bone_numbers(&transform),
                    )
                })
                .collect(),
        });
        file.to_json()
    };
    std::fs::write(folder.join("Sway.anim.json"), keyed(0.1)).unwrap();
    let mut file = MotionSetFile::default();
    let mut clip = MotionClip::new("assets/animations/walker/Sway.anim.json");
    clip.mirror = true;
    file.clips.push(clip);
    let set_path = "assets/animations/walker/walker.motionset.json";
    std::fs::write(root.join(set_path), file.to_json()).unwrap();

    let assets = Assets::new(&root);
    let mut cache = MotionDatabases::default();
    let (first, problems) = cache.get(&assets, set_path, &rig, 7).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let (again, _) = cache.get(&assets, set_path, &rig, 7).unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!((cache.builds, cache.reads), (1, 0));
    assert_eq!(first.frames.len(), 60, "mirrored too");

    // Another run of the game reads it from the project's cache.
    let mut later = MotionDatabases::default();
    let (read, _) = later.get(&assets, set_path, &rig, 7).unwrap();
    assert_eq!((later.builds, later.reads), (0, 1));
    assert_eq!(read.frames, first.frames);
    for frame in 0..first.frames.len() {
        assert_eq!(read.row(frame), first.row(frame));
    }

    // A clip changes: built again, once.
    std::fs::write(folder.join("Sway.anim.json"), keyed(0.3)).unwrap();
    let assets = Assets::new(&root);
    let (changed, _) = cache.get(&assets, set_path, &rig, 7).unwrap();
    assert!(!Arc::ptr_eq(&first, &changed));
    cache.get(&assets, set_path, &rig, 7).unwrap();
    assert_eq!(cache.builds, 2);
    let _ = std::fs::remove_dir_all(&root);
}

/// The bench (MM3): ten 30-second walks with their mirrors (18,000 frames,
/// as the plan's five minutes at 30 fps with mirrored copies), built once
/// and searched 1,000 times. Run with `--ignored --nocapture` in release.
#[test]
#[ignore]
fn bench_build_and_search() {
    let names: Vec<String> = (1..=10).map(|n| format!("Long {n}")).collect();
    let clips: Vec<(&str, bool)> = names.iter().map(|n| (n.as_str(), true)).collect();
    let started = web_time::Instant::now();
    let db = build(&clips);
    let built = started.elapsed();
    assert_eq!(db.frames.len(), 18_000);
    let path = [0.0; 12];
    let started = web_time::Instant::now();
    let mut total = 0.0;
    for n in 0..1000 {
        let query = db.query((n * 17) % db.frames.len(), &path);
        total += db.search(&query, |_| true).unwrap().cost;
    }
    let searched = started.elapsed() / 1000;
    // MM6: the same searches by boxes, which must find the same frames.
    let started = web_time::Instant::now();
    let mut boxed = 0.0;
    for n in 0..1000 {
        let query = db.query((n * 17) % db.frames.len(), &path);
        boxed += db.search_by_boxes(&query, |_| true).unwrap().cost;
    }
    let by_boxes = started.elapsed() / 1000;
    assert_eq!(total, boxed);
    println!(
        "motion database: {} frames, {} features, {:.1} MB; built in {:.2?}; one search {:.1?}, by boxes {:.1?} ({total:.1})",
        db.frames.len(),
        FEATURES,
        db.bytes() as f64 / 1e6,
        built,
        searched,
        by_boxes
    );
}
