//! MM4: the Motion Matching state. With generated takes, it walks on while
//! asked to walk, picks the (mirrored) turn when the path turns right, and
//! a jump doesn't pop. With the CC0 Quaternius takes the samples ship, it
//! picks idle, walk and run frames by speed, and a planted foot doesn't
//! slide much under a controller moving at that speed.

use std::sync::Arc;

use axcenity_assets::{Pose, Rig, RigDefinitions};
use glam::{Mat4, Quat, Vec3};

use crate::files::{Motion, MotionMatching, StateDef, StateMachineFile};
use crate::motion_db::{MotionDatabase, trajectory_features};
use crate::motion_db_tests::{biped, loader, set, takes};
use crate::motion_match::Desired;
use crate::retarget::{HumanBone, HumanoidMap};
use crate::trajectory::{Simulated, Springs};
use crate::{ClipFile, Compiled, LoadedClip, Machine, Parameters};

const DT: f64 = 1.0 / 60.0;
const SET: &str = "assets/animations/walker/Moves.motionset.json";

/// A state machine of one Motion Matching state playing `db`.
fn matching(db: MotionDatabase, settings: MotionMatching, rig: &Rig) -> Compiled {
    let file = StateMachineFile {
        states: vec![StateDef::new(
            "Move",
            Motion::MotionMatching(settings),
            [0.0, 0.0],
        )],
        ..StateMachineFile::default()
    };
    let (mut compiled, problems) = Compiled::new(file, Some(rig), |_| Err("no clips".into()));
    assert_eq!(problems, Vec::<String>::new());
    let db = Arc::new(db);
    let problems = compiled.bind_motion_sets(&mut |set| {
        assert_eq!(set, SET);
        Ok(db.clone())
    });
    assert_eq!(problems, Vec::<String>::new());
    compiled
}

/// Drives the path the way the Animators do: a simulated character on
/// springs following `velocity` (in the model file's space, facing 0 is
/// -Z), its prediction made into a query.
struct Driver {
    sim: Simulated,
    facing: f32,
}

impl Driver {
    fn new() -> Self {
        Self {
            sim: Simulated::default(),
            facing: 0.0,
        }
    }

    fn desired(&mut self, velocity: Vec3, facing: f32) -> Desired {
        let springs = Springs::default();
        self.sim
            .step(velocity, self.facing, facing, DT as f32, springs);
        self.facing += self.sim.turn_rate * DT as f32;
        let points: Vec<(Vec3, f32)> = self
            .sim
            .predict(Vec3::ZERO, self.facing, velocity, facing, springs)
            .into_iter()
            .map(|point| (point.position, point.facing))
            .collect();
        // The character's own frame turns with it.
        let rotation = Quat::from_rotation_y(self.facing);
        Desired {
            path: trajectory_features(&points, rotation, Vec3::ONE, Mat4::IDENTITY),
            speed: Vec3::new(velocity.x, 0.0, velocity.z).length(),
        }
    }
}

/// The clip the matcher of `machine`'s state 0 plays, and whether mirrored.
fn playing<'a>(machine: &Machine, compiled: &'a Compiled) -> (&'a str, bool) {
    let matcher = machine.matcher(0).expect("a matcher");
    let (_, db) = compiled.matching(0).unwrap();
    let clip = &db.clips[matcher.clip];
    (clip.path.as_str(), clip.mirrored)
}

fn world_points(rig: &Rig, pose: &Pose) -> Vec<Vec3> {
    rig.world(pose)
        .iter()
        .map(|m| m.w_axis.truncate())
        .collect()
}

#[test]
fn it_walks_on_then_picks_the_mirrored_turn_when_the_path_turns_right() {
    let rig = biped();
    let mut file = set(&[("Walk", false), ("TurnLeft", true), ("Idle", false)]);
    file.frame_rate = 30.0;
    let (db, problems) =
        MotionDatabase::build(&file, &rig, &RigDefinitions::default(), loader(takes())).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let compiled = matching(db, MotionMatching::new(SET), &rig);
    let mut machine = Machine::new(&compiled);
    let parameters = Parameters::new();
    let mut driver = Driver::new();

    // Walking -Z at the walk's speed: the walk, played on, no jumps.
    let ahead = Vec3::new(0.0, 0.0, -1.5);
    for _ in 0..120 {
        machine.desired = Some(driver.desired(ahead, 0.0));
        machine.advance(&compiled, Some(&rig), &parameters, DT);
    }
    assert_eq!(
        playing(&machine, &compiled),
        (crate::motion_db_tests::clip_path("Walk").as_str(), false)
    );
    let jumps = machine.matcher(0).unwrap().jumps;
    for _ in 0..60 {
        machine.desired = Some(driver.desired(ahead, 0.0));
        machine.advance(&compiled, Some(&rig), &parameters, DT);
    }
    assert_eq!(
        machine.matcher(0).unwrap().jumps,
        jumps,
        "a steady walk plays on"
    );

    // The input turns right (+X, facing -90°): within a search or two, the
    // turn left mirrored, and the pose never pops on the way.
    let right = Vec3::new(1.5, 0.0, 0.0);
    let mut last = world_points(&rig, &machine.pose(&compiled, &rig, &parameters));
    let mut turned = false;
    for _ in 0..30 {
        machine.desired = Some(driver.desired(right, -std::f32::consts::FRAC_PI_2));
        machine.advance(&compiled, Some(&rig), &parameters, DT);
        let now = world_points(&rig, &machine.pose(&compiled, &rig, &parameters));
        for (a, b) in last.iter().zip(&now) {
            // The legs swing up to 0.05 m a frame; a jump between two
            // poses without inertialization moves a foot up to 0.7 m.
            assert!((*a - *b).length() < 0.1, "a bone jumped {a} -> {b}");
        }
        last = now;
        turned |= playing(&machine, &compiled)
            == (crate::motion_db_tests::clip_path("TurnLeft").as_str(), true);
    }
    assert!(turned, "{:?}", machine.matcher(0));
    // Standing: the idle.
    for _ in 0..90 {
        machine.desired = Some(driver.desired(Vec3::ZERO, driver.facing));
        machine.advance(&compiled, Some(&rig), &parameters, DT);
    }
    assert_eq!(
        playing(&machine, &compiled).0,
        crate::motion_db_tests::clip_path("Idle")
    );
}

#[test]
fn a_motion_matching_state_on_a_layer_or_without_its_set_is_reported() {
    let rig = biped();
    let file = StateMachineFile {
        states: vec![StateDef::new(
            "Move",
            Motion::MotionMatching(MotionMatching::new("")),
            [0.0, 0.0],
        )],
        ..StateMachineFile::default()
    };
    let (mut compiled, _) = Compiled::new(file, Some(&rig), |_| Err("no clips".into()));
    let problems = compiled.bind_motion_sets(&mut |_| Err("no".into()));
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("no Motion Set"), "{problems:?}");
    // Nothing to play: it holds the rest pose rather than failing.
    let mut machine = Machine::new(&compiled);
    machine.advance(&compiled, Some(&rig), &Parameters::new(), DT);
    assert!(machine.matchers.is_empty());
    assert_eq!(
        machine.pose(&compiled, &rig, &Parameters::new()),
        rig.rest_pose()
    );
}

/// The CC0 Quaternius takes (ADR-0049) on the human base's skeleton.
fn quaternius() -> (Rig, Arc<Vec<axcenity_assets::Take>>) {
    use axcenity_assets::{ModelFormat, Pick, load_models, load_takes};
    use std::path::Path;
    let human = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human");
    let takes = std::fs::read(human.join("HumanoidAnimations.glb")).unwrap();
    let takes = Arc::new(load_takes(&takes, ModelFormat::Gltf).unwrap());
    let bytes = std::fs::read(human.join("Humanoid.glb")).unwrap();
    let picks = [Pick::Objects(vec!["AxcenityHuman/Body".to_owned()])];
    let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap();
    (models[0].rig.clone().unwrap().as_ref().clone(), takes)
}

#[test]
fn real_takes_pick_idle_walk_and_run_by_speed_and_keep_planted_feet_still() {
    let (rig, takes) = quaternius();
    let clip = |take: &str| format!("assets/animations/human/{take}.anim.json");
    let names = ["Idle", "Walk_RootMotion", "Run_RootMotion"];
    let file = crate::motion_set::MotionSetFile {
        clips: names
            .iter()
            .map(|take| crate::motion_set::MotionClip::new(clip(take)))
            .collect(),
        ..Default::default()
    };
    let load = |path: &str| {
        let take = names
            .iter()
            .find(|take| clip(take) == path)
            .ok_or("no such clip")?;
        let length = takes
            .iter()
            .find(|t| t.name == *take)
            .map(|t| f64::from(t.duration))
            .ok_or("no such take")?;
        // One breath of the Idle (2.5 s), standing on one leg: the whole
        // take (2026-12-26) shifts the weight from leg to leg, its hips
        // moving as root motion, and four times the standing frames
        // weigh the database's features toward standing, so the walk's
        // planted foot slid 26% of the body's speed instead of 22%.
        let length = if *take == "Idle" {
            length.min(2.5)
        } else {
            length
        };
        let mut linked = ClipFile::linked("HumanoidAnimations.glb", take, 0.0, length);
        linked.link.as_mut().unwrap().root_motion = true;
        linked.looping = true;
        Ok(LoadedClip::new(linked, Some(takes.clone())))
    };
    let (db, problems) =
        MotionDatabase::build(&file, &rig, &RigDefinitions::default(), load).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    // Each moving clip's speed and way across the ground, from its path a
    // second ahead.
    let travel = |index: usize| {
        let clip = &db.clips[index];
        let frame = clip.first + clip.count / 2;
        let row = db.row(frame);
        Vec3::new(db.raw(4, row[4]), 0.0, db.raw(5, row[5]))
    };
    let (walk, run) = (travel(1), travel(2));
    assert!(
        walk.length() > 0.5 && run.length() > walk.length() * 1.5,
        "{walk} {run}"
    );
    let foot = HumanoidMap::for_skeleton(&rig.bones, &RigDefinitions::default())
        .0
        .get(HumanBone::LeftFoot)
        .unwrap();
    let compiled = matching(db, MotionMatching::new(SET), &rig);
    let mut machine = Machine::new(&compiled);
    let parameters = Parameters::new();
    let mut driver = Driver::new();
    // The path in the model file's own space, as the database has it
    // (the character's frame isn't turned).
    let facing = 0.0;

    // Stand, walk, run, stand; the controller moves the body at the speed
    // asked for (the springs' velocity), the animation plays in place.
    let mut body = Vec3::ZERO;
    let mut picked = Vec::new();
    for (velocity, seconds) in [
        (Vec3::ZERO, 1.5),
        (walk, 3.0),
        (run, 3.0),
        (Vec3::ZERO, 2.5),
    ] {
        let mut planted: Vec<(Vec3, Vec3)> = Vec::new();
        let frames = (seconds / DT).round() as usize;
        for frame in 0..frames {
            machine.desired = Some(driver.desired(velocity, facing));
            machine.advance(&compiled, Some(&rig), &parameters, DT);
            body += driver.sim.velocity * DT as f32;
            let pose = machine.pose(&compiled, &rig, &parameters);
            let at = rig.world(&pose)[foot].w_axis.truncate() + body;
            // The last second and a half, once it has settled.
            if frame + 90 >= frames {
                planted.push((at, driver.sim.velocity));
            }
        }
        let (name, _) = playing(&machine, &compiled);
        picked.push(name.rsplit('/').next().unwrap().to_owned());
        if velocity != Vec3::ZERO {
            // Where the foot is lowest it's on the ground: how far it slides
            // there, against how far the body goes.
            let low = planted
                .iter()
                .map(|(at, _)| at.y)
                .fold(f32::INFINITY, f32::min);
            let on_ground: Vec<usize> = (1..planted.len())
                .filter(|&i| planted[i].0.y < low + 0.04 && planted[i - 1].0.y < low + 0.04)
                .collect();
            assert!(on_ground.len() >= 4, "the foot lands: {on_ground:?}");
            let slide: f32 = on_ground
                .iter()
                .map(|&i| {
                    let step = planted[i].0 - planted[i - 1].0;
                    Vec3::new(step.x, 0.0, step.z).length()
                })
                .sum::<f32>()
                / on_ground.len() as f32
                / DT as f32;
            let speed = velocity.length();
            eprintln!("{name}: planted foot slides {slide:.3}/s at {speed:.3}/s");
            assert!(slide < speed * 0.25, "{name}: slides {slide} at {speed}");
        }
    }
    assert_eq!(
        picked,
        [
            "Idle.anim.json",
            "Walk_RootMotion.anim.json",
            "Run_RootMotion.anim.json",
            "Idle.anim.json"
        ]
    );
}

/// MM5: with no controller (the editor's preview), `Desired::ahead` moves
/// the way the set's clips travel: standing picks the idle, the walk's
/// speed the walk; and a frame's path reads back as the walk's.
#[test]
fn the_preview_moves_the_way_the_clips_travel_and_a_frames_path_reads_back() {
    let rig = biped();
    let mut file = set(&[("Walk", false), ("Idle", false)]);
    file.frame_rate = 30.0;
    let (db, problems) =
        MotionDatabase::build(&file, &rig, &RigDefinitions::default(), loader(takes())).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    // The generated walk goes -Z at 1.5 a second.
    let forward = db.forward();
    assert!(forward.dot(Vec3::NEG_Z) > 0.99, "{forward}");
    let walk = &db.clips[0];
    let path = db.path_of(walk.first + walk.count / 2);
    let ahead = Desired::ahead(&db, 1.5, 0.0);
    for (n, (read, asked)) in path.iter().zip(ahead.path).enumerate() {
        assert!(
            (read - asked).abs() < 0.05,
            "feature {n}: {read} against {asked}"
        );
    }
    // Turned left a quarter: it heads -X, facing that way by the end.
    let left = Desired::ahead(&db, 1.5, std::f32::consts::FRAC_PI_2);
    assert!((left.path[4] + 1.5).abs() < 1e-4 && left.path[5].abs() < 1e-4);
    assert!((left.path[10] + 1.0).abs() < 1e-4, "{:?}", left.path);

    let compiled = matching(db, MotionMatching::new(SET), &rig);
    let mut machine = Machine::new(&compiled);
    let parameters = Parameters::new();
    let mut picked = Vec::new();
    for speed in [0.0, 1.5, 0.0] {
        for _ in 0..90 {
            let (_, db) = compiled.matching(0).unwrap();
            machine.desired = Some(Desired::ahead(db, speed, 0.0));
            machine.advance(&compiled, Some(&rig), &parameters, DT);
        }
        picked.push(playing(&machine, &compiled).0.to_owned());
    }
    let clip = crate::motion_db_tests::clip_path;
    assert_eq!(picked, [clip("Idle"), clip("Walk"), clip("Idle")]);
}
