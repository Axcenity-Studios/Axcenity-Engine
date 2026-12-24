//! Phase 41: ragdolls built from the default humanoid, collapsing, knocked
//! over and blending back to the animation.

use std::path::Path;

use axcenity_anim::ragdoll;
use axcenity_core::{ClassName, PartType, Value, Vector3};
use axcenity_render::glam::{EulerRot, Quat};

use super::*;

const FRAME: f32 = 1.0 / 60.0;

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../samples/projects")
        .join(name)
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vec3 {
    let v = world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap();
    Vec3::new(v.x, v.y, v.z)
}

fn rotation(world: &World, id: InstanceId) -> Quat {
    let o = vector(world, id, "Orientation");
    Quat::from_euler(
        EulerRot::YXZ,
        o.y.to_radians(),
        o.x.to_radians(),
        o.z.to_radians(),
    )
}

/// An Instance made with these properties, in `parent`.
fn make(
    world: &mut World,
    class: ClassName,
    name: &str,
    parent: InstanceId,
    properties: Vec<(&str, Value)>,
) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    for (property, value) in properties {
        world.set_property(id, property, value).unwrap();
    }
    world.set_parent(id, Some(parent)).unwrap();
    id
}

/// A floor, and the default humanoid standing on it
/// (anchored) with a Ragdoll built in it. Returns the world, the
/// example's assets, the MeshPart and the Ragdoll.
fn dummy() -> (World, Assets, InstanceId, InstanceId) {
    let assets = Assets::new(example("character"));
    let mut world = World::new();
    let workspace = world.workspace();
    make(
        &mut world,
        ClassName::Part,
        "Floor",
        workspace,
        vec![
            ("Size", Value::Vector3(Vector3::new(60.0, 1.0, 60.0))),
            ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
            ("Anchored", Value::Bool(true)),
        ],
    );
    let dummy = make(
        &mut world,
        ClassName::MeshPart,
        "Dummy",
        workspace,
        vec![
            (
                "MeshId",
                Value::String("assets/models/Humanoid/Humanoid.glb".into()),
            ),
            (
                "Size",
                Value::Vector3(Vector3::new(2.8823, 3.784847, 0.6858)),
            ),
            (
                "Position",
                Value::Vector3(Vector3::new(0.0, 1.8924235, 0.0)),
            ),
            ("Anchored", Value::Bool(true)),
        ],
    );
    let ragdoll = make(&mut world, ClassName::Ragdoll, "Ragdoll", dummy, Vec::new());
    let bodies = ragdoll::build(&mut world, &assets, ragdoll).unwrap();
    assert_eq!(bodies, 16);
    (world, assets, dummy, ragdoll)
}

/// Physics, then Animators, as the player's frame runs them.
struct Sim {
    world: World,
    assets: Assets,
    physics: Physics,
    animators: Animators,
}

impl Sim {
    fn new(world: World, assets: Assets) -> Self {
        Self {
            physics: Physics::with_assets(assets.clone()),
            world,
            assets,
            animators: Animators::new(),
        }
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.physics.step(&mut self.world, f64::from(FRAME));
            self.animators
                .update(&mut self.world, &self.assets, f64::from(FRAME));
        }
    }

    fn body(&self, ragdoll: InstanceId, bone: &str) -> InstanceId {
        ragdoll::body_of(&self.world, ragdoll, bone).unwrap()
    }
}

/// Each joint's turn as `physics` limits it, in degrees: around
/// Attachment0's X (a ball socket's twist, a hinge's angle), measured from
/// the middle of a ball socket's twist range; then how far the attachments'
/// X axes are apart (a ball socket's cone; 0 on a hinge, whose other axes
/// are locked).
fn joint_angles(world: &World, joint: InstanceId) -> (f32, f32) {
    let instance = world.get(joint).unwrap();
    let number = |name| instance.property(name).and_then(Value::as_number).unwrap() as f32;
    let middle = match instance.class() {
        ClassName::BallSocketConstraint => {
            (number("TwistLowerAngle") + number("TwistUpperAngle")) / 2.0
        }
        _ => 0.0,
    };
    let frame = |name| {
        let attachment = instance
            .property(name)
            .and_then(Value::as_instance)
            .unwrap();
        let part = world.get(attachment).unwrap().parent().unwrap();
        rotation(world, part) * rotation(world, attachment)
    };
    let (frame0, frame1) = (frame("Attachment0"), frame("Attachment1"));
    let q = (frame0 * Quat::from_rotation_x(middle.to_radians())).inverse() * frame1;
    let q = if q.w < 0.0 { -q } else { q };
    let turn = (2.0 * q.x.atan2(q.w)).to_degrees() + middle;
    let apart = (frame0 * Vec3::X)
        .angle_between(frame1 * Vec3::X)
        .to_degrees();
    (turn, apart)
}

/// A ball socket with swing limits: how far past them it is, in degrees,
/// each axis measured as physics measures it (the turn from Attachment0's
/// frame to Attachment1's, its X, Y and Z parts on their own).
fn past_swing_limits(world: &World, joint: InstanceId) -> f32 {
    let instance = world.get(joint).unwrap();
    let number = |name| instance.property(name).and_then(Value::as_number).unwrap() as f32;
    let frame = |name| {
        let attachment = instance
            .property(name)
            .and_then(Value::as_instance)
            .unwrap();
        let part = world.get(attachment).unwrap().parent().unwrap();
        rotation(world, part) * rotation(world, attachment)
    };
    let q = frame("Attachment0").inverse() * frame("Attachment1");
    let q = if q.w < 0.0 { -q } else { q };
    // The twist is the turn's own about X; each swing way is read on the
    // turn with that twist taken out (`q = swing * twist`), as the physics
    // reads it.
    let (w, x, y, z) = (q.w, q.x, q.y, q.z);
    let angle = |sin: f32, cos: f32| (2.0 * sin.atan2(cos)).to_degrees();
    let ways = [
        (
            angle(x, w),
            number("TwistLowerAngle"),
            number("TwistUpperAngle"),
        ),
        (
            angle(w * y - x * z, w * w + x * x),
            -number("SwingRightAngle"),
            number("SwingLeftAngle"),
        ),
        (
            angle(w * z + x * y, w * w + x * x),
            -number("SwingDownAngle"),
            number("SwingUpAngle"),
        ),
    ];
    ways.into_iter()
        .map(|(at, lower, upper)| (lower - at).max(at - upper))
        .fold(0.0f32, f32::max)
}

/// How far past its limits each joint of the ragdoll is now, in degrees,
/// with its name, worst first.
fn past_limits(world: &World, ragdoll: InstanceId) -> Vec<(f32, String)> {
    let mut past = Vec::new();
    for id in world.descendants(ragdoll) {
        let joint = world.get(id).unwrap();
        let number = |name| joint.property(name).and_then(Value::as_number).unwrap() as f32;
        let swing = joint.property("SwingLimitsEnabled") == Some(&Value::Bool(true));
        let ((lower, upper), cone) = match joint.class() {
            ClassName::BallSocketConstraint if swing => {
                past.push((past_swing_limits(world, id), joint.name().to_owned()));
                continue;
            }
            ClassName::BallSocketConstraint => (
                (number("TwistLowerAngle"), number("TwistUpperAngle")),
                number("UpperAngle"),
            ),
            ClassName::HingeConstraint => ((number("LowerAngle"), number("UpperAngle")), 0.0),
            _ => continue,
        };
        let (turn, apart) = joint_angles(world, id);
        let over = [lower - turn, turn - upper, apart - cone]
            .into_iter()
            .fold(0.0f32, f32::max);
        past.push((over, joint.name().to_owned()));
    }
    past.sort_by(|a, b| b.0.total_cmp(&a.0));
    past
}

#[test]
fn build_makes_sixteen_capsules_and_a_limited_damped_joint_between_each() {
    let (world, _, _, ragdoll) = dummy();
    let parts: Vec<&str> = world
        .get(ragdoll)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap().name())
        .collect();
    assert_eq!(
        parts,
        [
            "Hips",
            "Spine",
            "UpperChest",
            "Head",
            "LeftUpperArm",
            "LeftLowerArm",
            "LeftHand",
            "RightUpperArm",
            "RightLowerArm",
            "RightHand",
            "LeftUpperLeg",
            "LeftLowerLeg",
            "LeftFoot",
            "RightUpperLeg",
            "RightLowerLeg",
            "RightFoot",
        ]
    );
    let mut joints = Vec::new();
    for id in world.descendants(ragdoll) {
        let instance = world.get(id).unwrap();
        match instance.class() {
            ClassName::Part => {
                assert_eq!(
                    instance.property("Shape"),
                    Some(&Value::PartType(PartType::Capsule))
                );
                assert!(
                    world
                        .find_first_child(id, ragdoll::BONE_ATTACHMENT)
                        .is_some()
                );
            }
            ClassName::BallSocketConstraint | ClassName::HingeConstraint => {
                let on = |name| instance.property(name) == Some(&Value::Bool(true));
                assert!(
                    on("LimitsEnabled") || on("SwingLimitsEnabled"),
                    "{} is limited",
                    instance.name()
                );
                let damping = instance
                    .property("AngularDamping")
                    .and_then(Value::as_number);
                assert!(damping.unwrap() > 0.0, "{} is damped", instance.name());
                let hinge = instance.class() == ClassName::HingeConstraint;
                let bends = ["Elbow", "Knee", "Ankle"]
                    .iter()
                    .any(|n| instance.name().ends_with(n));
                assert_eq!(hinge, bends, "{}", instance.name());
                joints.push(instance.name().to_owned());
            }
            _ => {}
        }
    }
    joints.sort();
    assert_eq!(
        joints,
        [
            "Chest",
            "LeftAnkle",
            "LeftElbow",
            "LeftHip",
            "LeftKnee",
            "LeftShoulder",
            "LeftWrist",
            "Neck",
            "RightAnkle",
            "RightElbow",
            "RightHip",
            "RightKnee",
            "RightShoulder",
            "RightWrist",
            "Waist",
        ]
    );
    // Built where the bones rest, every joint is within its limits.
    assert!(past_limits(&world, ragdoll)[0].0 <= 0.01);
}

#[test]
fn an_enabled_ragdoll_collapses_without_bending_a_joint_past_its_limit() {
    let (mut world, assets, dummy, ragdoll) = dummy();
    world
        .set_property(ragdoll, "Enabled", Value::Bool(true))
        .unwrap();
    let mut sim = Sim::new(world, assets);
    let head = sim.body(ragdoll, "Head");
    let hips = sim.body(ragdoll, "Hips");
    let head_before = vector(&sim.world, head, "Position");
    let snapshots = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from);
    let look = |sim: &Sim, name: &str| {
        if let Some(folder) = &snapshots {
            snapshot(
                sim,
                head_before,
                &folder.join(format!("ragdoll-{name}.png")),
            );
        }
    };
    look(&sim, "standing");
    // Landing hard, a joint can be knocked past its limit for a few frames
    // (rapier pushes it back at up to 30 radians a second): a light hand
    // landed on bends back furthest, as the solver can't fully hold the
    // whole body's weight on it. Once the ragdoll lies still every joint
    // is within its limits (resting on one, a degree or so past it).
    let (mut worst, mut frames_far_past, mut settled) = (0.0f32, 0, 0.0f32);
    for frame in 0..4 * 60 {
        sim.frames(1);
        let past = past_limits(&sim.world, ragdoll)[0].0;
        worst = worst.max(past);
        if past > 10.0 {
            frames_far_past += 1;
        }
        if frame >= 3 * 60 {
            settled = settled.max(past);
        }
        if frame == 20 {
            look(&sim, "falling");
        }
    }
    look(&sim, "lying");
    let head_after = vector(&sim.world, head, "Position");
    let hips_after = vector(&sim.world, hips, "Position");
    assert!(
        head_after.y < 0.8,
        "the head ends near the floor: {head_after}"
    );
    assert!(hips_after.y < 0.8, "so do the hips: {hips_after}");
    assert!(head_after.y > -0.1, "nothing falls through the floor");
    assert!(
        head_before.distance(head_after) < 6.0,
        "it collapses where it stood: {head_before} -> {head_after}"
    );
    assert!(
        settled < 2.0,
        "lying still: {:?}",
        past_limits(&sim.world, ragdoll)
    );
    assert!(worst < 70.0, "never far past a limit: {worst}");
    assert!(
        frames_far_past <= 15,
        "and only for moments: {frames_far_past} frames more than 10° past"
    );
    // It lies still, and the MeshPart is posed by the bodies.
    let still = vector(&sim.world, hips, "AssemblyLinearVelocity");
    assert!(still.length() < 0.5, "{still}");
    assert!(sim.animators.poses().contains_key(&dummy));
}

/// Draws the ragdoll's MeshPart as posed by its bodies, from the side and
/// a little above `at`, into `path`, when there's a GPU.
fn snapshot(sim: &Sim, at: Vec3, path: &Path) {
    use axcenity_render::{Camera, TextureRenderer};
    const VIEW: (u32, u32) = (480, 360);
    let instance = axcenity_render::adapters::instance();
    let Ok(adapter) = pollster::block_on(axcenity_render::adapters::adapter(&instance, None))
    else {
        return;
    };
    let Ok((device, queue)) = pollster::block_on(adapter.request_device(&Default::default()))
    else {
        return;
    };
    let target = Vec3::new(at.x, 1.0, at.z);
    let camera = Camera {
        position: target + Vec3::new(4.5, 2.5, 4.5),
        look_at: target,
        fov_y_degrees: 60.0,
    };
    let mut renderer = TextureRenderer::new(&device, &queue, VIEW.0, VIEW.1);
    let mut terrain = axcenity_scene::TerrainCache::new();
    for _ in 0..2 {
        let list = axcenity_scene::build_draw_list_posed(
            &sim.world,
            &sim.assets,
            camera,
            sim.animators.poses(),
            &mut terrain,
        );
        renderer.render(&list).unwrap();
    }
    let pixels = renderer.read_pixels();
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, VIEW.0, VIEW.1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
}

/// character running in the player's frame order, from its start:
/// scripts get the assets and Animators start before any script runs.
pub(super) struct Game {
    pub world: World,
    scripts: ScriptRuntime,
    assets: Assets,
    characters: Controllers,
    agents: Agents,
    physics: Physics,
    animators: Animators,
    /// The example's copy, which its assets load from.
    _copy: super::tests::TempCopy,
}

impl Game {
    pub fn start() -> Self {
        let folder = super::tests::TempCopy::of(
            &example("character"),
            &format!(
                "axcenity-player-ragdoll-{}-{:?}",
                axcenity_platform::process_id(),
                std::thread::current().id()
            ),
        );
        let project = axcenity_project::load(&folder).unwrap();
        let mut world = project.world;
        let assets = Assets::new(&folder);
        let mut scripts = axcenity_sim::script_runtime();
        scripts.set_assets(assets.clone());
        let mut animators = Animators::new();
        animators.update(&mut world, &assets, 0.0);
        start_scripts(&mut scripts, &mut world, &project.scripts);
        Self {
            world,
            scripts,
            physics: Physics::with_assets(assets.clone()),
            assets,
            characters: Controllers::default(),
            agents: Agents::default(),
            animators,
            _copy: folder,
        }
    }

    pub fn frames(&mut self, count: usize) {
        for _ in 0..count {
            let seconds = FRAME;
            self.characters
                .step(&mut self.world, &self.assets, MoveInput::default(), seconds);
            fire_seated(&mut self.scripts, &mut self.world, &mut self.characters);
            self.agents.step(&mut self.world, &self.assets, seconds);
            self.scripts.step(&mut self.world, f64::from(seconds));
            self.scripts.stepped(&mut self.world, f64::from(seconds));
            self.characters.keep_kinematic(&mut self.world);
            self.agents.keep_kinematic(&mut self.world);
            self.physics.step(&mut self.world, f64::from(seconds));
            let touches = self.physics.take_touches();
            self.scripts.fire_touched(&mut self.world, &touches);
            let ends = self.physics.take_touch_ends();
            self.scripts.fire_touch_ended(&mut self.world, &ends);
            self.scripts.heartbeat(&mut self.world, f64::from(seconds));
            self.animators
                .update(&mut self.world, &self.assets, f64::from(seconds));
            for line in self.scripts.take_output() {
                assert!(line.kind != OutputKind::Error, "{}", line.text);
            }
        }
    }
}

/// The Dummy's MeshPart and Ragdoll in `world`.
pub(super) fn the_dummy(world: &World) -> (InstanceId, InstanceId) {
    let dummy = world.find_first_child(world.workspace(), "Dummy").unwrap();
    (dummy, world.find_first_child(dummy, "Ragdoll").unwrap())
}

/// Each body of the Dummy's ragdoll by name, where it is relative to the
/// Dummy's MeshPart.
fn body_offsets(world: &World) -> Vec<(String, Vec3)> {
    let (dummy, ragdoll) = the_dummy(world);
    let at = vector(world, dummy, "Position");
    world
        .get(ragdoll)
        .unwrap()
        .children()
        .iter()
        .map(|&id| {
            (
                world.get(id).unwrap().name().to_owned(),
                vector(world, id, "Position") - at,
            )
        })
        .collect()
}

#[test]
fn an_impulse_on_the_head_knocks_the_dummy_down_and_it_blends_back_to_idle() {
    let mut game = Game::start();
    let (_, ragdoll) = the_dummy(&game.world);
    let head = ragdoll::body_of(&game.world, ragdoll, "Head").unwrap();

    // Standing idle, the bodies follow the animation.
    game.frames(110);
    assert_eq!(
        game.world.get(ragdoll).unwrap().property("Enabled"),
        Some(&Value::Bool(false))
    );
    let idle = body_offsets(&game.world);
    let standing = vector(&game.world, head, "Position");
    assert!(standing.y > 3.0, "{standing}");

    // At 2 seconds the script turns it on and pushes the head back. Which
    // way a limp body ends up folding is chaotic (the knees buckle under
    // it, and a hair's difference in its pose turns a fall back into a
    // slump forward), so only the fall is checked, not its direction.
    game.frames(10 + 90);
    assert_eq!(
        game.world.get(ragdoll).unwrap().property("Enabled"),
        Some(&Value::Bool(true))
    );
    let fallen = vector(&game.world, head, "Position");
    assert!(fallen.y < 0.8, "the head lies near the floor: {fallen}");
    // Once it's lain still a second, every joint is within its limits.
    game.frames(60);
    assert!(
        past_limits(&game.world, ragdoll)[0].0 < 2.0,
        "{:?}",
        past_limits(&game.world, ragdoll)
    );

    // At 5 seconds it's turned off: from where it lies, it blends back to
    // the idle pose over BlendTime (half a second, 30 frames), with no jump.
    let enabled = |game: &Game| {
        game.world.get(ragdoll).unwrap().property("Enabled") == Some(&Value::Bool(true))
    };
    let mut before = body_offsets(&game.world);
    let mut lying = before.clone();
    let hips = ragdoll::body_of(&game.world, ragdoll, "Hips").unwrap();
    let mut hips_lying = vector(&game.world, hips, "Position");
    for _ in 0..2 * 60 {
        lying = before;
        hips_lying = vector(&game.world, hips, "Position");
        game.frames(1);
        before = body_offsets(&game.world);
        if !enabled(&game) {
            break;
        }
    }
    assert!(!enabled(&game), "the script turns it off");
    let far = |a: &[(String, Vec3)], b: &[(String, Vec3)]| {
        a.iter()
            .zip(b)
            .map(|((_, a), (_, b))| a.distance(*b))
            .fold(0.0f32, f32::max)
    };
    let mut biggest_step = far(&lying, &before);
    let mut back_at = None;
    for frame in 1..60 {
        game.frames(1);
        let now = body_offsets(&game.world);
        biggest_step = biggest_step.max(far(&before, &now));
        if back_at.is_none() && far(&idle, &now) < 0.01 {
            back_at = Some(frame);
        }
        before = now;
    }
    assert!(far(&lying, &idle) > 2.0, "it was lying down");
    let back_at = back_at.expect("it gets back to idle");
    assert!((29..=31).contains(&back_at), "back at frame {back_at}");
    // The hands travel furthest: about a fifth of their way a frame at
    // the blend's fastest, half a unit; a snap is the whole way at once.
    assert!(biggest_step < 0.5, "no snap: {biggest_step}");
    // It stands up where it fell: over where its hips lay. (How far it
    // moved says little: a fall can slump almost in place.)
    let moved = vector(&game.world, head, "Position") - standing;
    let at = vector(&game.world, the_dummy(&game.world).0, "Position");
    let from_hips = Vec3::new(at.x - hips_lying.x, 0.0, at.z - hips_lying.z);
    assert!(from_hips.length() < 0.5, "{at} stands over {hips_lying}");
    assert!(moved.y.abs() < 0.01, "standing again: {moved}");
}

#[test]
fn a_hit_while_standing_jolts_the_dummys_head_back_and_it_recovers() {
    // Two runs of the sample, one hit on the head from the front at 1
    // second: the head goes back with the blow, the ragdoll stays off, and
    // half a second later the two runs stand alike again.
    let mut plain = Game::start();
    let mut hit = Game::start();
    let (dummy, ragdoll) = the_dummy(&hit.world);
    let head = ragdoll::body_of(&hit.world, ragdoll, "Head").unwrap();
    let plain_head = ragdoll::body_of(&plain.world, the_dummy(&plain.world).1, "Head").unwrap();
    let back = -(rotation(&hit.world, dummy) * Vec3::Z);
    plain.frames(60);
    hit.frames(60);
    let impulse = back * 2.0;
    hit.world
        .ragdoll_mut(ragdoll)
        .unwrap()
        .hits
        .push(axcenity_core::RagdollHit {
            body: head,
            impulse: Vector3::new(impulse.x, impulse.y, impulse.z),
            point: None,
        });
    let mut furthest = 0.0f32;
    for _ in 0..12 {
        plain.frames(1);
        hit.frames(1);
        let apart =
            vector(&hit.world, head, "Position") - vector(&plain.world, plain_head, "Position");
        furthest = furthest.max(apart.dot(back));
    }
    assert!(
        furthest > 0.15,
        "the head goes back with the blow: {furthest}"
    );
    assert_eq!(
        hit.world.get(ragdoll).unwrap().property("Enabled"),
        Some(&Value::Bool(false))
    );
    plain.frames(48);
    hit.frames(48);
    let apart =
        vector(&hit.world, head, "Position").distance(vector(&plain.world, plain_head, "Position"));
    assert!(apart < 0.02, "and is back where it would be: {apart}");
}

/// The knees' bend (degrees, the worse of the two) of the Dummy's ragdoll.
fn knee_bend(world: &World, ragdoll: InstanceId) -> f32 {
    world
        .descendants(ragdoll)
        .into_iter()
        .filter(|&id| {
            let joint = world.get(id).unwrap();
            joint.class() == ClassName::HingeConstraint && joint.name().ends_with("Knee")
        })
        .map(|id| joint_angles(world, id).0.abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_powered_ragdoll_keeps_its_legs_straight_and_stays_up_where_a_limp_one_folds() {
    // The sample turns the Dummy's ragdoll on at 2 seconds and pushes its
    // head. Limp, its knees fold under it; at full Strength its joints hold
    // the idle's pose, so it topples whole.
    let fall = |strength: f64| {
        let mut game = Game::start();
        let (_, ragdoll) = the_dummy(&game.world);
        let head = ragdoll::body_of(&game.world, ragdoll, "Head").unwrap();
        game.world
            .set_property(ragdoll, "Strength", Value::Number(strength))
            .unwrap();
        game.frames(110);
        let standing = vector(&game.world, head, "Position");
        let mut most_bend = 0.0f32;
        for _ in 0..30 {
            game.frames(1);
            most_bend = most_bend.max(knee_bend(&game.world, ragdoll));
        }
        game.frames(60);
        (
            most_bend,
            vector(&game.world, head, "Position").y,
            standing.y,
        )
    };
    let (limp_bend, _, _) = fall(0.0);
    let (bend, _, _) = fall(1.0);
    assert!(
        bend < 20.0,
        "the knees stay near straight: {bend}° (limp {limp_bend}°)"
    );
    assert!(limp_bend > 3.0 * bend, "and fold limp: {limp_bend}°");
}

/// A body's capsule in the world: its two end points' middles and radius.
fn capsule(world: &World, body: InstanceId) -> (Vec3, Vec3, f32) {
    let size = vector(world, body, "Size");
    let radius = size.y / 2.0;
    let half = (size.x / 2.0 - radius).max(0.0);
    let centre = vector(world, body, "Position");
    let along = rotation(world, body) * Vec3::X;
    (centre - along * half, centre + along * half, radius)
}

/// The closest points' distance between segments `a0 a1` and `b0 b1`.
fn segment_distance(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3) -> f32 {
    let (d1, d2, r) = (a1 - a0, b1 - b0, a0 - b0);
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    let (s, t);
    if a <= 1e-9 && e <= 1e-9 {
        return r.length();
    }
    if a <= 1e-9 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= 1e-9 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s0 = if denom > 1e-9 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                t0 = 0.0;
                s0 = (-c / a).clamp(0.0, 1.0);
            } else if t0 > 1.0 {
                t0 = 1.0;
                s0 = ((b - c) / a).clamp(0.0, 1.0);
            }
            s = s0;
            t = t0;
        }
    }
    ((a0 + d1 * s) - (b0 + d2 * t)).length()
}

/// How deep each pair of the ragdoll's bodies is inside each other, the
/// deepest first. Two bodies on one joint overlap at the joint by design,
/// so for them only the child's far half counts.
fn overlaps(world: &World, ragdoll: InstanceId) -> Vec<(f32, String, String)> {
    let bodies: Vec<InstanceId> = world
        .get(ragdoll)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).map(|i| i.class()) == Some(ClassName::Part))
        .collect();
    let joined: Vec<(InstanceId, InstanceId)> = world
        .descendants(ragdoll)
        .into_iter()
        .filter_map(|id| {
            let instance = world.get(id)?;
            if !matches!(
                instance.class(),
                ClassName::BallSocketConstraint | ClassName::HingeConstraint
            ) {
                return None;
            }
            let body = |name| match instance.property(name) {
                Some(Value::Instance(Some(a))) => world.get(*a).and_then(|a| a.parent()),
                _ => None,
            };
            Some((body("Attachment0")?, body("Attachment1")?))
        })
        .collect();
    let name = |id| world.get(id).unwrap().name().to_owned();
    let mut out = Vec::new();
    for (i, &a) in bodies.iter().enumerate() {
        for &b in &bodies[i + 1..] {
            let (a0, a1, ra) = capsule(world, a);
            let (b0, b1, rb) = capsule(world, b);
            let depth = if let Some(&(parent, _)) = joined
                .iter()
                .find(|(p, c)| (*p == a && *c == b) || (*p == b && *c == a))
            {
                let ((p0, p1, rp), (c0, c1, rc)) = if parent == a {
                    ((a0, a1, ra), (b0, b1, rb))
                } else {
                    ((b0, b1, rb), (a0, a1, ra))
                };
                // The child's half away from the parent.
                let near0 = segment_distance(c0, c0, p0, p1);
                let near1 = segment_distance(c1, c1, p0, p1);
                let middle = (c0 + c1) / 2.0;
                let far = if near0 > near1 { c0 } else { c1 };
                rp + rc - segment_distance(middle, far, p0, p1)
            } else {
                ra + rb - segment_distance(a0, a1, b0, b1)
            };
            if depth > 0.0 {
                out.push((depth, name(a), name(b)));
            }
        }
    }
    out.sort_by(|x, y| y.0.total_cmp(&x.0));
    out
}

/// How far into the chest either upper arm's elbow half gets over `frames`
/// frames of `step`, the most: standing, it's 0.12 (the chest's capsule
/// is round and wide, so a hanging arm's top overlaps it).
fn arm_in_chest(world: &World, ragdoll: InstanceId) -> f32 {
    overlaps(world, ragdoll)
        .into_iter()
        .filter(|(_, a, b)| a == "UpperChest" && b.ends_with("UpperArm"))
        .map(|(depth, _, _)| depth)
        .fold(0.0, f32::max)
}

#[test]
fn hard_falls_end_with_the_arms_out_of_the_chest_and_every_joint_within_its_limits() {
    // Paul's headset test (2026-12-24): the knocked Dummy lay with an arm
    // inside its torso. An upper arm and the chest it hangs from are
    // joined, and joined parts didn't collide, so a body lying on its arm
    // pressed it into the chest. Now they collide away from the shoulder
    // (`CollideBeyond`). A hanging arm already overlaps the chest's capsule
    // by 0.12 standing; before, a fall here could leave one 0.22 in.
    //
    // And joints were pushed back past their limits at only 3 radians a
    // second, slower than a fallen body's weight pushed them on: 15 of
    // these falls ended with a hip, wrist or elbow stuck up to 74° past
    // its limit, and joints were more than 10° past one in over a third of
    // the frames. Now they're pushed back at 30 (vendor/README.md).
    let mut game = Game::start();
    let (_, ragdoll) = the_dummy(&game.world);
    game.frames(110 + 170);
    let knocked = arm_in_chest(&game.world, ragdoll);
    assert!(
        knocked < 0.15,
        "the sample's knock: an arm lies {knocked} into the chest"
    );

    let (mut frames, mut far_past) = (0, 0);
    for bone in ["Head", "UpperChest", "Hips"] {
        for k in 0..12 {
            let (mut world, assets, _, ragdoll) = dummy();
            world
                .set_property(ragdoll, "Enabled", Value::Bool(true))
                .unwrap();
            let mut sim = Sim::new(world, assets);
            let body = sim.body(ragdoll, bone);
            let way = k as f32 * std::f32::consts::TAU / 12.0;
            let speed = if bone == "Hips" { 8.0 } else { 6.0 };
            let v = Vector3::new(speed * way.cos(), 0.0, speed * way.sin());
            sim.world
                .set_property(body, "AssemblyLinearVelocity", Value::Vector3(v))
                .unwrap();
            for _ in 0..4 * 60 {
                sim.frames(1);
                frames += 1;
                if past_limits(&sim.world, ragdoll)[0].0 > 10.0 {
                    far_past += 1;
                }
            }
            let arm = arm_in_chest(&sim.world, ragdoll);
            assert!(
                arm < 0.15,
                "pushed at the {bone} {v:?}: an arm lies {arm} into the chest"
            );
            let past = &past_limits(&sim.world, ragdoll)[0];
            assert!(
                past.0 < 3.0,
                "pushed at the {bone} {v:?}, it lies with {past:?} past"
            );
        }
    }
    assert!(
        far_past * 100 < frames,
        "joints more than 10° past a limit in {far_past} of {frames} frames"
    );
}
