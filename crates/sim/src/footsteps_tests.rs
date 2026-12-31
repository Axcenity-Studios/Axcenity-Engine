//! Footsteps: when feet land, what is heard for the ground and the weather.

use axcenity_assets::Assets;
use axcenity_character::Controllers;
use axcenity_core::sound::SoundAction;
use axcenity_core::weather::weather_preset;
use axcenity_core::{ClassName, InstanceId, Material, PartType, Value, Vector3, World};

use crate::footsteps::Footsteps;

const FRAME: f32 = 1.0 / 60.0;

/// An anchored block in the Workspace.
fn block(world: &mut World, size: Vector3, position: Vector3, material: Material) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        ("Shape", Value::PartType(PartType::Block)),
        ("Size", Value::Vector3(size)),
        ("Position", Value::Vector3(position)),
        ("Material", Value::Material(material)),
    ] {
        world.set_property(part, name, value).unwrap();
    }
    part
}

/// A floor of `material` with its top at y = 0, and a character standing
/// on it: a Model with a controller and a 2×5×1 `HumanoidRootPart`.
fn floor_of(material: Material) -> (World, InstanceId, InstanceId, InstanceId) {
    let mut world = World::new();
    let floor = block(
        &mut world,
        Vector3::new(400.0, 1.0, 400.0),
        Vector3::new(0.0, -0.5, 0.0),
        material,
    );
    let model = world.create(ClassName::Model).unwrap();
    world.set_name(model, "Character").unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let root = world.create(ClassName::Part).unwrap();
    world.set_name(root, "HumanoidRootPart").unwrap();
    world.set_parent(root, Some(model)).unwrap();
    world
        .set_property(root, "Size", Value::Vector3(Vector3::new(2.0, 5.0, 1.0)))
        .unwrap();
    world
        .set_property(
            root,
            "Position",
            Value::Vector3(Vector3::new(0.0, 2.5, 0.0)),
        )
        .unwrap();
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(controller, Some(model)).unwrap();
    (world, floor, model, root)
}

struct Walk {
    footsteps: Footsteps,
    characters: Controllers,
    assets: Assets,
    x: f32,
}

impl Walk {
    fn new() -> Self {
        Self {
            footsteps: Footsteps::default(),
            characters: Controllers::default(),
            assets: Assets::default(),
            x: 0.0,
        }
    }

    /// Walks `root` along +X at `speed` for `seconds`, and returns what
    /// the steps played.
    fn walk(
        &mut self,
        world: &mut World,
        root: InstanceId,
        speed: f32,
        seconds: f32,
    ) -> Vec<SoundAction> {
        let frames = (seconds / FRAME).round() as usize;
        for _ in 0..frames {
            self.x += speed * FRAME;
            world
                .set_property(
                    root,
                    "Position",
                    Value::Vector3(Vector3::new(self.x, 2.5, 0.0)),
                )
                .unwrap();
            self.footsteps
                .step(world, &self.assets, &self.characters, None, FRAME);
        }
        self.footsteps.take_actions()
    }
}

fn takes(actions: &[SoundAction]) -> Vec<String> {
    actions
        .iter()
        .map(|action| match action {
            SoundAction::PlayAt { sound_id, .. } => sound_id.clone(),
            other => panic!("not a footstep: {other:?}"),
        })
        .collect()
}

fn count(actions: &[SoundAction], set: &str) -> usize {
    takes(actions)
        .iter()
        .filter(|id| id.starts_with(&format!("builtin:footsteps/{set}_")))
        .count()
}

fn weather(world: &mut World, preset: &str) {
    let weather = world.create(ClassName::Weather).unwrap();
    world.set_parent(weather, Some(world.lighting())).unwrap();
    weather_preset(preset)
        .unwrap()
        .apply(world, weather, Some(0.0))
        .unwrap();
}

#[test]
fn walking_on_wood_steps_each_stride_on_the_wood_where_the_feet_are() {
    let (mut world, _, _, root) = floor_of(Material::WoodPlanks);
    let mut walk = Walk::new();
    // 16 units a second for 2 seconds; a stride is 0.4 of 5 units.
    let actions = walk.walk(&mut world, root, 16.0, 2.0);
    let steps = walk.footsteps.steps();
    assert!((14..=17).contains(&steps), "{steps} steps");
    assert_eq!(
        count(&actions, "wood"),
        actions.len(),
        "{:?}",
        takes(&actions)
    );
    for action in &actions {
        let SoundAction::PlayAt {
            position, volume, ..
        } = action
        else {
            unreachable!()
        };
        assert!(position.y.abs() < 1e-3, "on the floor: {position:?}");
        assert!(position.x > 0.0 && position.x <= walk.x + 0.1);
        assert!(*volume > 0.1 && *volume < 1.5, "{volume}");
    }
    // No take plays twice running.
    let ids = takes(&actions);
    assert!(ids.windows(2).all(|pair| pair[0] != pair[1]));

    // Standing still is silent.
    assert!(walk.walk(&mut world, root, 0.0, 1.0).is_empty());
}

#[test]
fn rain_wets_the_steps_snow_crunches_them_and_a_roof_keeps_them_dry() {
    let (mut world, _, _, root) = floor_of(Material::Concrete);
    weather(&mut world, "Storm");
    let mut walk = Walk::new();
    let rain = walk.walk(&mut world, root, 16.0, 2.0);
    assert!(count(&rain, "concrete") > 0);
    assert!(count(&rain, "wet") > 0, "{:?}", takes(&rain));
    assert!(
        count(&rain, "splash") > 0,
        "puddles in a storm: {:?}",
        takes(&rain)
    );

    let (mut world, _, _, root) = floor_of(Material::Concrete);
    weather(&mut world, "Heavy Snow");
    let mut walk = Walk::new();
    let snow = walk.walk(&mut world, root, 16.0, 2.0);
    assert!(count(&snow, "snow") > 0, "{:?}", takes(&snow));
    assert_eq!(count(&snow, "wet"), 0);

    // A roof over the path: dry concrete underneath.
    block(
        &mut world,
        Vector3::new(400.0, 1.0, 40.0),
        Vector3::new(0.0, 20.0, 0.0),
        Material::Slate,
    );
    let sheltered = walk.walk(&mut world, root, 16.0, 2.0);
    assert!(!sheltered.is_empty());
    assert_eq!(
        count(&sheltered, "concrete"),
        sheltered.len(),
        "{:?}",
        takes(&sheltered)
    );
}

#[test]
fn posed_feet_step_as_they_land() {
    let (mut world, _, model, root) = floor_of(Material::Concrete);
    // Foot sockets on the root, posed in its space (its middle is 2.5 up).
    let socket = |world: &mut World, bone: &str| {
        let id = world.create(ClassName::Attachment).unwrap();
        world.set_parent(id, Some(root)).unwrap();
        world
            .set_attribute(id, "Bone", Some(Value::String(bone.to_owned())))
            .unwrap();
        id
    };
    let left = socket(&mut world, "LeftFoot");
    let right = socket(&mut world, "RightFoot");
    let mut footsteps = Footsteps::default();
    let (characters, assets) = (Controllers::default(), Assets::default());
    let mut x = 0.0;
    // A one-second gait cycle: each foot lifts 1 unit for half of it. Slow
    // enough (3 units a second) that strides alone would step twice.
    for frame in 0..180 {
        x += 3.0 * FRAME;
        let phase = (frame as f32 * FRAME).fract();
        let lift = |offset: f32| {
            let t = (phase + offset).fract();
            if t < 0.5 {
                (t * std::f32::consts::TAU).sin().max(0.0)
            } else {
                0.0
            }
        };
        world
            .set_property(root, "Position", Value::Vector3(Vector3::new(x, 2.5, 0.0)))
            .unwrap();
        for (id, offset, side) in [(left, 0.0, -0.3), (right, 0.5, 0.3)] {
            let at = Vector3::new(side, -2.4 + lift(offset), 0.0);
            world
                .set_property(id, "Position", Value::Vector3(at))
                .unwrap();
        }
        footsteps.step(&world, &assets, &characters, None, FRAME);
    }
    // Three seconds, two steps a second (the first lift of each foot sets
    // where it lands from, so the first may be missed).
    let steps = footsteps.steps();
    assert!((5..=6).contains(&steps), "{steps} steps");
    let actions = footsteps.take_actions();
    assert_eq!(count(&actions, "concrete"), actions.len());

    // Feet that don't move as it walks: a step every two strides (4 units).
    for _ in 0..180 {
        x += 3.0 * FRAME;
        world
            .set_property(root, "Position", Value::Vector3(Vector3::new(x, 2.5, 0.0)))
            .unwrap();
        footsteps.step(&world, &assets, &characters, None, FRAME);
    }
    let made_up = footsteps.steps() - steps;
    assert!((2..=3).contains(&made_up), "{made_up} steps");
    footsteps.take_actions();

    // A silent character.
    world
        .set_attribute(model, "Footsteps", Some(Value::Bool(false)))
        .unwrap();
    let mut walk = Walk::new();
    walk.x = x;
    assert!(walk.walk(&mut world, root, 16.0, 1.0).is_empty());
}

#[test]
fn a_game_can_turn_footsteps_off_or_give_them_its_own_sounds() {
    let (mut world, _, _, root) = floor_of(Material::Metal);
    let service = world.sound_service();
    let folder = world.create(ClassName::Folder).unwrap();
    world.set_name(folder, "Footsteps").unwrap();
    world.set_parent(folder, Some(service)).unwrap();
    let sound = world.create(ClassName::Sound).unwrap();
    world.set_name(sound, "Metal").unwrap();
    world.set_parent(sound, Some(folder)).unwrap();
    world
        .set_property(
            sound,
            "SoundId",
            Value::String("assets/clang.ogg".to_owned()),
        )
        .unwrap();
    let group = world.create(ClassName::SoundGroup).unwrap();
    world.set_name(group, "Footsteps").unwrap();
    world.set_parent(group, Some(service)).unwrap();
    world
        .set_property(service, "FootstepVolume", Value::Number(0.5))
        .unwrap();

    let mut walk = Walk::new();
    let actions = walk.walk(&mut world, root, 16.0, 1.0);
    assert!(!actions.is_empty());
    for action in &actions {
        let SoundAction::PlayAt {
            sound_id,
            group: through,
            volume,
            ..
        } = action
        else {
            unreachable!()
        };
        assert_eq!(sound_id, "assets/clang.ogg");
        assert_eq!(*through, Some(group));
        assert!(*volume < 0.6, "{volume}");
    }

    world
        .set_property(service, "Footsteps", Value::Bool(false))
        .unwrap();
    assert!(walk.walk(&mut world, root, 16.0, 1.0).is_empty());
}

#[test]
fn a_parts_name_or_attribute_says_what_it_sounds_like() {
    let (mut world, floor, _, root) = floor_of(Material::Plastic);
    world
        .set_property(
            floor,
            "MaterialVariant",
            Value::String("Gravel022".to_owned()),
        )
        .unwrap();
    let mut walk = Walk::new();
    let gravel = walk.walk(&mut world, root, 16.0, 1.0);
    assert_eq!(
        count(&gravel, "gravel"),
        gravel.len(),
        "{:?}",
        takes(&gravel)
    );
    world
        .set_attribute(
            floor,
            "FootstepSurface",
            Some(Value::String("Sand".to_owned())),
        )
        .unwrap();
    let sand = walk.walk(&mut world, root, 16.0, 1.0);
    assert_eq!(count(&sand, "sand"), sand.len(), "{:?}", takes(&sand));
}

/// Input that follows a plan: what is held how many seconds in.
struct Planned {
    sim: crate::Sim,
    time: f32,
    plan: fn(f32) -> axcenity_character::MoveInput,
}

impl crate::HostIo for Planned {
    fn sim(&mut self) -> &mut crate::Sim {
        &mut self.sim
    }

    fn character_motion(&mut self, _seconds: f32) -> axcenity_character::MoveInput {
        (self.plan)(self.time)
    }
}

/// When the default character stepped (seconds in) as it followed `plan`
/// across a wooden floor for `seconds`, its own animations posing its
/// feet.
fn default_character_plays(
    plan: fn(f32) -> axcenity_character::MoveInput,
    seconds: f32,
) -> Vec<f32> {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-footsteps-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    axcenity_project::add_default_humanoid(&folder).unwrap();
    let mut world = World::new();
    block(
        &mut world,
        Vector3::new(1000.0, 1.0, 1000.0),
        Vector3::new(0.0, -0.5, 0.0),
        Material::WoodPlanks,
    );
    let character = axcenity_project::default_character(&mut world, Vector3::default());
    world
        .set_parent(character, Some(world.workspace()))
        .unwrap();
    let assets = Assets::new(&folder);
    let mut scripts = crate::script_runtime();
    scripts.set_assets(assets.clone());
    let mut host = Planned {
        sim: crate::Sim::new(world, scripts, assets),
        time: 0.0,
        plan,
    };
    let schedule = crate::Schedule::for_host(crate::Hosts::TEST);
    let mut times = Vec::new();
    let mut heard = 0;
    for frame in 0..(seconds / FRAME) as usize {
        host.time = frame as f32 * FRAME;
        schedule.run(
            &mut crate::FrameCtx::new(f64::from(FRAME), crate::Hosts::TEST, &mut host),
            &mut axcenity_core::bench::Laps::start(),
        );
        let steps = host.sim.footsteps.steps();
        for _ in heard..steps {
            times.push(host.time);
        }
        heard = steps;
        host.sim.footsteps.take_actions();
    }
    let _ = std::fs::remove_dir_all(&folder);
    times
}

/// The seconds between the default character's steps as it walks or runs
/// forward for `seconds`.
fn default_character_steps(run: bool, seconds: f32) -> Vec<f32> {
    let plan = if run {
        |_| axcenity_character::MoveInput {
            forward: true,
            run: true,
            ..axcenity_character::MoveInput::default()
        }
    } else {
        |_| axcenity_character::MoveInput {
            forward: true,
            ..axcenity_character::MoveInput::default()
        }
    };
    gaps(&default_character_plays(plan, seconds))
}

fn gaps(times: &[f32]) -> Vec<f32> {
    times.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

#[test]
fn the_default_character_steps_evenly_as_it_walks_and_runs() {
    // Since 2026-12-25 the default character moves at a person's pace (the
    // Natural preset): its walk (5 units a second) lands a foot every
    // 0.5 s (the brisk walk, 120 steps a minute, since 2026-12-30; 0.63 s
    // before), its run (building to a 17 unit sprint) every 0.43 s. Steps
    // made up by stride between the landings came 0.1 s and 0.13 s apart
    // as it ran: a gallop.
    for (run, every) in [(false, 0.5), (true, 0.43)] {
        let gaps = default_character_steps(run, 4.0);
        assert!(gaps.len() >= 4, "run {run}: {gaps:?}");
        for gap in &gaps {
            assert!(
                (gap - every).abs() <= 0.15 * every,
                "run {run}: a step {gap} s after the last, not about {every} s: {gaps:?}"
            );
        }
    }
}

#[test]
fn the_default_character_makes_no_steps_standing_turning_or_nudged() {
    use axcenity_character::MoveInput;
    // Standing 5 s, turning the view round 3 s, then nudged: a tap forward
    // each second, then little taps left and right. No foot lifts and
    // lands as it walks, so nothing is heard (2026-12-25: steps made up by
    // stride were heard at such times).
    let plays = default_character_plays(
        |t| match t {
            t if t < 5.0 => MoveInput::default(),
            t if t < 8.0 => MoveInput {
                look_dx: 4.0,
                ..MoveInput::default()
            },
            t if t < 13.0 => MoveInput {
                forward: t % 1.0 < 0.12,
                ..MoveInput::default()
            },
            t => MoveInput {
                left: t % 0.6 < 0.08,
                right: (0.3..0.38).contains(&(t % 0.6)),
                ..MoveInput::default()
            },
        },
        18.0,
    );
    assert!(plays.is_empty(), "steps at {plays:?} s");
}

#[test]
fn setting_off_again_steps_when_a_foot_lands_not_at_once() {
    use axcenity_character::MoveInput;
    // Walks, stops mid-stride, stands, sets off again: a step was made up
    // the frame it set off (the walk before the stop counted toward a
    // stride), 0.45 s before its first foot came down.
    let plays = default_character_plays(
        |t| MoveInput {
            forward: (1.0..2.6).contains(&t) || (5.0..7.5).contains(&t),
            ..MoveInput::default()
        },
        8.0,
    );
    let first = plays.iter().find(|&&t| t >= 4.0).copied();
    assert!(
        first.is_some_and(|t| t >= 5.3),
        "first step after setting off at 5.0 s came at {first:?}: {plays:?}"
    );
    // None while it stood, and none twice for one landing as it stopped.
    assert!(
        plays.iter().all(|t| !(2.75..5.0).contains(t)),
        "a step while standing: {plays:?}"
    );
    for gap in gaps(&plays) {
        assert!(gap >= 0.3, "two steps {gap} s apart: {plays:?}");
    }
}

#[test]
fn a_slow_walk_steps_evenly_in_time_with_its_feet() {
    use axcenity_character::MoveInput;
    // A stick pushed part way walks it slower, on the stroll blend: the
    // steps still come as its feet land, evenly, slower than the walk's
    // 0.63 s.
    let plays = default_character_plays(
        |_| MoveInput {
            stick: [0.0, 0.4],
            ..MoveInput::default()
        },
        6.0,
    );
    let gaps = gaps(&plays);
    assert!(gaps.len() >= 4, "{plays:?}");
    let every = gaps.iter().sum::<f32>() / gaps.len() as f32;
    assert!(every > 0.7, "a step every {every} s: {gaps:?}");
    for gap in &gaps {
        assert!(
            (gap - every).abs() <= 0.15 * every,
            "a step {gap} s after the last, not about {every} s: {gaps:?}"
        );
    }
}

#[test]
fn a_body_shaking_on_the_spot_makes_no_steps() {
    // A character jostled a little each frame (physics settling, standing
    // on something uneven) isn't walking: per frame it moves 2.4 units a
    // second, but goes nowhere.
    let (mut world, _, _, root) = floor_of(Material::WoodPlanks);
    let mut walk = Walk::new();
    let characters = Controllers::default();
    for frame in 0..300 {
        let x = if frame % 2 == 0 { 0.0 } else { 0.04 };
        world
            .set_property(root, "Position", Value::Vector3(Vector3::new(x, 2.5, 0.0)))
            .unwrap();
        walk.footsteps
            .step(&world, &walk.assets, &characters, None, FRAME);
    }
    assert_eq!(walk.footsteps.steps(), 0);
    // Then it walks off: steps again within a stride or two.
    walk.walk(&mut world, root, 16.0, 0.5);
    assert!(walk.footsteps.steps() >= 2, "{}", walk.footsteps.steps());
}

/// Each of the default character's steps is heard within a frame or two
/// of its foot coming down, walking and running: until 2026-12-26 a walk
/// at its new slower pace stepped 0.15 to 0.2 s before the foot touched
/// the ground, and a run 0.07 s.
#[test]
fn the_default_characters_steps_land_with_its_feet() {
    use axcenity_character::MoveInput;
    for run in [false, true] {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-footsteps-landing-{}-{run}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        axcenity_project::add_default_humanoid(&folder).unwrap();
        let mut world = World::new();
        block(
            &mut world,
            Vector3::new(1000.0, 1.0, 1000.0),
            Vector3::new(0.0, -0.5, 0.0),
            Material::WoodPlanks,
        );
        let character = axcenity_project::default_character(&mut world, Vector3::default());
        world
            .set_parent(character, Some(world.workspace()))
            .unwrap();
        let assets = Assets::new(&folder);
        let mut scripts = crate::script_runtime();
        scripts.set_assets(assets.clone());
        let plan: fn(f32) -> MoveInput = if run {
            |_| MoveInput {
                forward: true,
                run: true,
                ..MoveInput::default()
            }
        } else {
            |_| MoveInput {
                forward: true,
                ..MoveInput::default()
            }
        };
        let mut host = Planned {
            sim: crate::Sim::new(world, scripts, assets),
            time: 0.0,
            plan,
        };
        let schedule = crate::Schedule::for_host(crate::Hosts::TEST);
        // Each foot socket's height, and when steps were heard.
        let (mut feet, mut heard, mut steps) = (Vec::new(), 0, Vec::new());
        for frame in 0..(4.0 / FRAME) as usize {
            host.time = frame as f32 * FRAME;
            schedule.run(
                &mut crate::FrameCtx::new(f64::from(FRAME), crate::Hosts::TEST, &mut host),
                &mut axcenity_core::bench::Laps::start(),
            );
            let world = &host.sim.world;
            let body = world.find_first_child(character, "Body").unwrap();
            let height = |name: &str| {
                let socket = world.find_first_child(body, name).unwrap();
                world
                    .get(socket)
                    .unwrap()
                    .property("Position")
                    .unwrap()
                    .as_vector3()
                    .unwrap()
                    .y
            };
            feet.push([height("LeftFootSocket"), height("RightFootSocket")]);
            if host.sim.footsteps.steps() > heard {
                steps.push(frame);
            }
            heard = host.sim.footsteps.steps();
            host.sim.footsteps.take_actions();
        }
        let _ = std::fs::remove_dir_all(&folder);
        // Where a foot came down: where it stops coming down after
        // swinging down (on the ground it still sinks a little, slowly, as
        // the body rides over it, for up to 0.3 s).
        let settled = 0.01;
        let low = |side: usize, frame: usize| {
            frame > 0
                && frame + 1 < feet.len()
                && feet[frame - 1][side] - feet[frame][side] > settled
                && feet[frame][side] - feet[frame + 1][side] <= settled
                && (frame.saturating_sub(20)..frame)
                    .any(|before| feet[before][side] - feet[frame][side] > 0.2)
        };
        assert!(steps.len() >= 5, "run {run}: {steps:?}");
        for &step in &steps {
            let near = (step.saturating_sub(4)..step + 5)
                .filter(|&frame| low(0, frame) || low(1, frame))
                .map(|frame| frame.abs_diff(step))
                .min();
            assert!(
                near.is_some_and(|frames| frames <= 2),
                "run {run}: a step at frame {step}, its foot down {near:?} frames off"
            );
        }
    }
}
