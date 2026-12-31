//! The default humanoid (`assets/characters/human/Humanoid.glb`, shown by
//! `crates/samples/projects/humanoid`): its glTF animations play on its model, its
//! skeleton maps to every humanoid role with nothing to fix, and its head
//! carries the facial profile's shapes.

use axcenity_anim::{
    Digit, HumanBone, ROLE_COUNT, Segment, Severity, Side, check_pair, check_rig, rest_arm_angle,
};
use axcenity_core::Value;

use super::tests::start_example_in;
use super::*;

mod description;
mod description_lua;
mod on_the_ground;

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const ANIMATIONS: &str = "assets/models/Humanoid/HumanoidAnimations.glb";

#[test]
fn hello_humanoid_plays_its_glb_animations_on_each_humanoid() {
    let (mut world, _scripts, folder) = start_example_in("humanoid");
    let assets = Assets::new(&folder);
    let mut animators = Animators::new();
    let mut joints_at = |world: &mut World, seconds: u32| {
        for _ in 0..seconds * 30 {
            animators.update(world, &assets, 1.0 / 60.0);
        }
        assert_eq!(animators.take_errors(), Vec::<String>::new());
        let walker = world.find_first_child(world.workspace(), "Walk").unwrap();
        assert_eq!(animators.poses().len(), 3, "Idle, Walk and Dance are posed");
        animators.poses()[&walker].joints().to_vec()
    };
    let first = joints_at(&mut world, 1);
    let later = joints_at(&mut world, 1);
    assert_ne!(first, later, "the walk moves on");
    assert!(
        assets.take_errors().is_empty(),
        "{:?}",
        assets.take_errors()
    );
}

#[test]
fn the_default_humanoid_skeleton_maps_every_role_with_no_problems() {
    let (_world, _scripts, folder) = start_example_in("humanoid");
    let assets = Assets::new(&folder);
    let model = assets.model_blocking(MODEL).unwrap();
    let bones = &model.rig.as_ref().unwrap().bones;
    let report = check_rig(bones, None, &assets.rig_definitions());
    let problems: Vec<_> = report
        .problems
        .iter()
        .filter(|problem| problem.severity != Severity::Note)
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(report.map.roles().count(), ROLE_COUNT, "fingers included");
    assert!(
        report
            .map
            .get(HumanBone::Finger(Side::Left, Digit::Index, Segment::Distal))
            .is_some()
    );
    // A relaxed A-pose: the upper arms 45° below level.
    let angle = rest_arm_angle(bones, &report.map).unwrap();
    assert!((angle - 45.0).abs() < 1.0, "{angle}");
    // Every starter animation is a take for the same skeleton.
    let takes = assets.takes(ANIMATIONS).unwrap();
    // The library's 84 takes, the walk's and the jog's root-motion
    // versions, and the ones made from its own (`DEFAULT_HUMANOID_ANIMATIONS`;
    // the last three: `BoxingBlocked` and `BoxingHitBody` from
    // `contact_reactions.py`, `FightStanceEasy` from `stance_breath.py`).
    assert_eq!(takes.len(), 117);
    for take in takes.iter() {
        let problems = check_pair(&take.skeleton, bones, &assets.rig_definitions());
        assert!(problems.is_empty(), "{}: {problems:?}", take.name);
    }
}

#[test]
fn the_default_humanoid_head_has_the_facial_profile_shapes_at_rest() {
    let (_world, _scripts, folder) = start_example_in("humanoid");
    let assets = Assets::new(&folder);
    let model = assets.model_blocking(MODEL).unwrap();
    let names: Vec<&str> = model
        .morph_targets
        .iter()
        .map(|target| target.name.as_str())
        .collect();
    for name in [
        "Blink_Left",
        "Blink_Right",
        "Eye_Squint_Left",
        "Eye_Wide_Right",
        "Brow_Raise_Left",
        "Brow_Lower_Right",
        "Mouth_Smile_Left",
        "Mouth_Frown_Right",
        "Mouth_Open",
        "Mouth_Pucker",
        "Nose_Sneer_Left",
    ] {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
    // The 41 face control shapes (`face.py` and `face_shapes.py`: every
    // standard control but the tongue's, the eyes' looks and the jaw's
    // turns, which are bones) besides the pose correctives, all at rest;
    // the body's identity shapes are left out of the built-in model, and it
    // hides nothing by mask shapes.
    let face = names
        .iter()
        .filter(|name| !name.starts_with("Corrective_"))
        .count();
    assert_eq!(face, 41, "{names:?}");
    assert!(model.morph_targets.iter().all(|t| t.default_weight == 0.0));
    assert!(!names.iter().any(|name| name.starts_with("Mask_")));
}

/// A new Ground project in a temporary folder, its player spawned as
/// the default humanoid, stepped frame by frame as the player steps it.
struct Game {
    parent: std::path::PathBuf,
    folder: std::path::PathBuf,
    world: World,
    assets: Assets,
    scripts: axcenity_script::ScriptRuntime,
    characters: Controllers,
    physics: Physics,
    animators: Animators,
}

impl Game {
    fn new(name: &str) -> Self {
        Self::start(name, false)
    }

    /// As a new project's player is, in the clothes and body its
    /// `HumanoidDescription` gives it.
    fn dressed(name: &str) -> Self {
        Self::start(name, true)
    }

    fn start(name: &str, dressed: bool) -> Self {
        let parent = std::env::temp_dir().join(format!(
            "axcenity-player-default-humanoid-{name}-{}",
            axcenity_platform::process_id()
        ));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();
        let folder = axcenity_project::create_project_from(
            &parent,
            "Humanoid Test",
            axcenity_project::Template::Ground,
        )
        .unwrap();
        let mut world = axcenity_project::load(&folder).unwrap().world;
        let starter = axcenity_project::load_starter_character(&folder, &mut world)
            .unwrap()
            .expect("the template names the Character prefab");
        // These tests are about the default humanoid as it is (its model,
        // sockets and sliders). A new project's players wear the human
        // base's description: taking it out gives the default humanoid
        // underneath.
        let humanoid = world.find_first_child(starter, "Avatar").unwrap();
        let kept: Vec<InstanceId> = world.get(humanoid).unwrap().children().to_vec();
        for id in kept.into_iter().filter(|_| !dressed) {
            if world.get(id).map(|i| i.class())
                == Some(axcenity_core::ClassName::HumanoidDescription)
            {
                world.destroy(id).unwrap();
            }
        }
        let assets = Assets::new(&folder);
        let mut scripts = axcenity_sim::script_runtime();
        scripts.set_assets(assets.clone());
        let physics = Physics::with_assets(assets.clone());
        Self {
            parent,
            folder,
            world,
            assets,
            scripts,
            characters: Controllers::default(),
            physics,
            animators: Animators::new(),
        }
    }

    fn frames(&mut self, count: usize, input: MoveInput) {
        let seconds = 1.0 / 60.0;
        for _ in 0..count {
            let world = &mut self.world;
            self.characters
                .step(world, &self.assets, input, seconds as f32);
            axcenity_gameplay::step_humanoids(&mut self.scripts, world, &self.characters, seconds);
            self.scripts.step_players(world, seconds);
            self.scripts.step(world, seconds);
            self.characters.keep_kinematic(world);
            self.physics.step(world, seconds);
            self.animators.update(world, &self.assets, seconds);
        }
    }

    /// The player's character Model.
    fn character(&self) -> InstanceId {
        let players = self.world.players();
        let player = self.world.get(players).unwrap().children()[0];
        self.world
            .get(player)
            .unwrap()
            .property("Character")
            .and_then(Value::as_instance)
            .unwrap()
    }

    fn vector(&self, id: InstanceId, name: &str) -> axcenity_core::Vector3 {
        self.world
            .get(id)
            .unwrap()
            .property(name)
            .unwrap()
            .as_vector3()
            .unwrap()
    }

    fn no_errors(&mut self) {
        assert_eq!(self.animators.take_errors(), Vec::<String>::new());
        let errors = self.assets.take_errors();
        assert!(errors.is_empty(), "{errors:?}");
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.parent);
    }
}

fn walk() -> MoveInput {
    MoveInput {
        forward: true,
        ..MoveInput::default()
    }
}

/// A new Ground project's player spawns as the default humanoid, which
/// walks on its root part and animates through the Humanoid's states.
#[test]
fn a_new_baseplate_projects_player_is_the_default_humanoid_and_walks_animated() {
    let mut game = Game::new("walks");
    game.frames(30, MoveInput::default());
    let character = game.character();
    let root = game
        .world
        .find_first_child(character, "HumanoidRootPart")
        .unwrap();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let start = game.vector(root, "Position");
    // On the template's spawn pad, one unit above the ground plate.
    assert!(
        start.y > 3.0 && start.y < 4.0,
        "standing on the spawn pad: {start:?}"
    );
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let state = |game: &Game| game.world.animator(animator).unwrap().current_state.clone();
    assert_eq!(state(&game), "Idle");
    let idle = game.animators.poses()[&body].joints().to_vec();
    game.frames(30, walk());
    let moved = game.vector(root, "Position");
    // Half a second at the Natural preset's walk (5 units a second, a
    // person's 1.75 m/s) less the ease in.
    assert!(
        moved.z < start.z - 1.5,
        "walked forward: {start:?} → {moved:?}"
    );
    assert!(
        (game.vector(body, "Position").z - moved.z).abs() < 0.5,
        "the mesh came along"
    );
    assert_eq!(state(&game), "Walk");
    assert_ne!(game.animators.poses()[&body].joints(), idle.as_slice());
    // Crouched, the root squashes (the mesh doesn't) and it plays
    // CrouchWalk, then Crouch standing still.
    let crouch = MoveInput {
        crouch: true,
        ..walk()
    };
    game.frames(10, crouch);
    assert_eq!(state(&game), "CrouchWalk");
    let root_size = game.vector(root, "Size");
    assert!(root_size.y < 4.0, "{root_size:?}");
    assert!((game.vector(body, "Size").y - 5.0).abs() < 0.1);
    game.frames(
        10,
        MoveInput {
            forward: false,
            ..crouch
        },
    );
    assert_eq!(state(&game), "Crouch");
    game.no_errors();
}

/// The hairstyle and the outfit a new project's library has (the default
/// game character's), as `MeshId`s: parts on the default humanoid's
/// skeleton.
const HAIR: &str = "assets/characters/human/hair/short02/HairShort02.glb#AxcenityHuman/HairShort02";
const SUIT: &str = "assets/characters/human/wardrobe/male-casualsuit01-shirt/MaleCasualsuit01Shirt.glb#AxcenityHuman/MaleCasualsuit01Shirt";

/// A MeshPart named `name` drawing `mesh` inside the skinned MeshPart
/// `body`: it takes its pose and its place from `body` (`anim`'s
/// followers), and doesn't collide.
fn part_inside(world: &mut World, body: InstanceId, name: &str, mesh: &str) -> InstanceId {
    let part = world.create(axcenity_core::ClassName::MeshPart).unwrap();
    world.set_name(part, name).unwrap();
    for (property, value) in [
        ("MeshId", Value::String(mesh.to_owned())),
        ("CanCollide", Value::Bool(false)),
        ("CanQuery", Value::Bool(false)),
        ("CanTouch", Value::Bool(false)),
        ("Massless", Value::Bool(true)),
    ] {
        world.set_property(part, property, value).unwrap();
    }
    world.set_parent(part, Some(body)).unwrap();
    part
}

/// HD4: a part on the same skeleton put inside the default character's
/// Body follows its pose (each bone where the Body's is) and is placed
/// where the Body's skeleton puts it, moving and turning with it.
#[test]
fn a_part_inside_the_body_follows_its_pose_and_place() {
    let mut game = Game::new("parts");
    game.frames(10, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let hair = part_inside(&mut game.world, body, "Hair", HAIR);
    let hair_mesh = HAIR.to_owned();
    let _ = game.assets.model_blocking(&hair_mesh);
    game.frames(40, walk());
    // Turn it too, so the place is checked off the axes.
    game.frames(
        20,
        MoveInput {
            right: true,
            ..walk()
        },
    );
    assert!(
        game.animators.poses().contains_key(&hair),
        "the hair is posed"
    );
    assert_eq!(
        game.vector(hair, "Orientation"),
        game.vector(body, "Orientation")
    );
    let hair_size = game.vector(hair, "Size");
    assert!(
        hair_size.y > 0.2 && hair_size.y < 2.5,
        "hair is a small part of a 5-unit body: {hair_size:?}"
    );
    // The head bone is in the same place in the world in both, posed.
    let bone_at = |game: &Game, part: InstanceId, mesh: &str| {
        let rig = game
            .assets
            .model_blocking(mesh)
            .unwrap()
            .rig
            .clone()
            .unwrap();
        let bone = rig.bone("Head").unwrap();
        let posed = game.animators.poses().get(&part).cloned();
        axcenity_anim::ragdoll::bone_in_world(&game.world, part, &rig, posed.as_deref(), bone)
            .unwrap()
            .w_axis
    };
    let body_head = bone_at(&game, body, MODEL);
    let hair_head = bone_at(&game, hair, &hair_mesh);
    assert!(
        (body_head - hair_head).length() < 1e-3,
        "{body_head:?} vs {hair_head:?}"
    );
    // And the hair's mesh sits around that head: its box's top is near
    // the top of the body.
    let top = |game: &Game, id| game.vector(id, "Position").y + game.vector(id, "Size").y * 0.5;
    assert!(
        (top(&game, hair) - top(&game, body)).abs() < 0.3,
        "{} vs {}",
        top(&game, hair),
        top(&game, body)
    );
    // Swapping is setting the MeshId: the outfit is placed anew.
    let short = SUIT.to_owned();
    game.world
        .set_property(hair, "MeshId", Value::String(short.clone()))
        .unwrap();
    let _ = game.assets.model_blocking(&short);
    game.frames(2, MoveInput::default());
    assert_ne!(game.vector(hair, "Size"), hair_size);
    assert!(game.animators.poses().contains_key(&hair));
    assert!(
        (bone_at(&game, hair, &short) - bone_at(&game, body, MODEL)).length() < 1e-3,
        "the outfit's head is the body's"
    );
    game.no_errors();
}

/// Where bone `name` of the skinned MeshPart `part` is in the world, as
/// posed now.
fn bone_world(
    game: &Game,
    part: InstanceId,
    mesh: &str,
    name: &str,
) -> axcenity_render::glam::Vec3 {
    let rig = game
        .assets
        .model_blocking(mesh)
        .unwrap()
        .rig
        .clone()
        .unwrap();
    let bone = rig.bone(name).unwrap();
    let posed = game.animators.poses().get(&part).cloned();
    let matrix =
        axcenity_anim::ragdoll::bone_in_world(&game.world, part, &rig, posed.as_deref(), bone)
            .unwrap();
    matrix.w_axis.truncate()
}

/// A Part's or Attachment's Position and Orientation as one transform.
fn frame_of(game: &Game, id: InstanceId) -> axcenity_render::glam::Mat4 {
    let orientation = game.vector(id, "Orientation");
    let rotation = axcenity_render::glam::Quat::from_euler(
        axcenity_render::glam::EulerRot::YXZ,
        orientation.y.to_radians(),
        orientation.x.to_radians(),
        orientation.z.to_radians(),
    );
    let position = game.vector(id, "Position");
    axcenity_render::glam::Mat4::from_rotation_translation(
        rotation,
        axcenity_render::glam::Vec3::new(position.x, position.y, position.z),
    )
}

/// HD4: the default character's sockets follow their bones, and an
/// accessory with an Attachment named like one hangs from it.
#[test]
fn the_default_characters_sockets_follow_their_bones_and_carry_accessories() {
    let mut game = Game::new("sockets");
    game.frames(10, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    // A hat: a Part whose Attachment named HeadSocket is 0.4 units below
    // its middle.
    let hat = game.world.create(ClassName::Part).unwrap();
    game.world.set_name(hat, "Hat").unwrap();
    game.world
        .set_property(hat, "CanCollide", Value::Bool(false))
        .unwrap();
    game.world
        .set_property(
            hat,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(1.0, 0.8, 1.0)),
        )
        .unwrap();
    let grip = game.world.create(ClassName::Attachment).unwrap();
    game.world.set_name(grip, "HeadSocket").unwrap();
    game.world
        .set_property(
            grip,
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, -0.4, 0.0)),
        )
        .unwrap();
    game.world.set_parent(grip, Some(hat)).unwrap();
    game.world.set_parent(hat, Some(body)).unwrap();
    game.frames(40, walk());
    game.frames(
        20,
        MoveInput {
            right: true,
            ..walk()
        },
    );
    let checks = [
        ("HeadSocket", "Head"),
        ("RightHandSocket", "RightHand"),
        ("LeftFootSocket", "LeftFoot"),
    ];
    let body_frame = frame_of(&game, body);
    for (socket_name, bone) in checks {
        let socket = game.world.find_first_child(body, socket_name).unwrap();
        let at = body_frame.transform_point3(frame_of(&game, socket).w_axis.truncate());
        let expected = bone_world(&game, body, MODEL, bone);
        assert!(
            at.distance(expected) < 1e-3,
            "{socket_name}: {at:?} vs {expected:?}"
        );
    }
    // The hat's Attachment is on the head socket.
    let socket = game.world.find_first_child(body, "HeadSocket").unwrap();
    let socket_world = body_frame * frame_of(&game, socket);
    let grip_world = frame_of(&game, hat) * frame_of(&game, grip);
    assert!(
        socket_world.abs_diff_eq(grip_world, 1e-3),
        "{socket_world:?} vs {grip_world:?}"
    );
    // At rest a socket faces the way the character does: the hat's up is
    // about up, and the head socket is near the top of the body.
    let up = frame_of(&game, hat).transform_vector3(axcenity_render::glam::Vec3::Y);
    assert!(up.y > 0.8, "{up:?}");
    game.no_errors();
}

/// HD4: body sliders reshape the skeleton: longer legs keep the feet on
/// the ground, a bigger head grows what's on it, and a part inside the
/// body (hair) is shaped the same.
#[test]
fn body_sliders_reshape_the_default_character_and_its_parts() {
    let mut plain = Game::new("plain");
    let mut shaped = Game::new("shaped");
    let setup = |game: &mut Game, sliders: &[(&str, f64)]| {
        game.frames(5, MoveInput::default());
        let body = game
            .world
            .find_first_child(game.character(), "Body")
            .unwrap();
        for (name, value) in sliders {
            game.world
                .set_attribute(body, name, Some(Value::Number(*value)))
                .unwrap();
        }
        let hair = part_inside(&mut game.world, body, "Hair", HAIR);
        let _ = game.assets.model_blocking(HAIR);
        game.frames(20, MoveInput::default());
        (body, hair)
    };
    let (plain_body, _) = setup(&mut plain, &[]);
    let (body, hair) = setup(&mut shaped, &[("LegLength", 1.3), ("HeadSize", 1.4)]);
    let ground = |game: &Game, body| {
        let feet = bone_world(game, body, MODEL, "LeftFoot");
        feet.y - (game.vector(body, "Position").y - game.vector(body, "Size").y * 0.5)
    };
    let hips = |game: &Game, body| bone_world(game, body, MODEL, "Hips").y;
    assert!(
        (ground(&shaped, body) - ground(&plain, plain_body)).abs() < 0.05,
        "the ankle stays as high: {} vs {}",
        ground(&shaped, body),
        ground(&plain, plain_body)
    );
    assert!(
        hips(&shaped, body) > hips(&plain, plain_body) + 0.4,
        "longer legs raise the hips"
    );
    let eye_from_head = |game: &Game, body| {
        bone_world(game, body, MODEL, "LeftEye").distance(bone_world(game, body, MODEL, "Head"))
    };
    let grew = eye_from_head(&shaped, body) / eye_from_head(&plain, plain_body);
    assert!((grew - 1.4).abs() < 0.02, "{grew}");
    // The hair takes the same head: its Head bone and its scale match.
    let hair_mesh = HAIR.to_owned();
    let head = |part, mesh: &str| {
        let rig = shaped
            .assets
            .model_blocking(mesh)
            .unwrap()
            .rig
            .clone()
            .unwrap();
        let bone = rig.bone("Head").unwrap();
        let posed = shaped.animators.poses().get(&part).cloned();
        axcenity_anim::ragdoll::bone_in_world(&shaped.world, part, &rig, posed.as_deref(), bone)
            .unwrap()
    };
    assert!(
        head(body, MODEL).abs_diff_eq(head(hair, &hair_mesh), 1e-3),
        "the hair's head is the body's, scaled the same"
    );
    plain.no_errors();
    shaped.no_errors();
}

/// MM4: the default humanoid playing one Motion Matching state over the
/// starter walk, run and idle (CC0 Quaternius takes). The Humanoid's
/// controller moves it; standing picks idle frames, walking forward walk
/// frames, and nothing is reported.
#[test]
fn the_default_humanoid_motion_matches_its_walk_from_the_controller() {
    use axcenity_anim::motion_set::{MotionClip, MotionSetFile};
    use axcenity_anim::{ClipFile, Motion, MotionMatching, StateDef, StateMachineFile};

    let mut game = Game::new("motion-matching");
    let folder = game.folder.join("assets/animations/Locomotion");
    std::fs::create_dir_all(&folder).unwrap();
    let mut set = MotionSetFile::default();
    for (take, seconds) in [
        ("Idle", 2.5),
        ("Walk_RootMotion", 1.3333),
        ("Run_RootMotion", 0.9333),
    ] {
        let mut clip = ClipFile::linked(ANIMATIONS, take, 0.0, seconds);
        clip.looping = true;
        clip.link.as_mut().unwrap().root_motion = true;
        let path = format!("assets/animations/Locomotion/{take}.anim.json");
        std::fs::write(game.folder.join(&path), clip.to_json()).unwrap();
        set.clips.push(MotionClip::new(path));
    }
    let set_path = "assets/animations/Locomotion/Locomotion.motionset.json";
    std::fs::write(game.folder.join(set_path), set.to_json()).unwrap();
    let machine = StateMachineFile {
        // The Humanoid sets Speed on every state machine with one.
        parameters: vec![axcenity_anim::ParameterDef::Number {
            name: "Speed".into(),
            default: 0.0,
        }],
        states: vec![StateDef::new(
            "Locomotion",
            Motion::MotionMatching(MotionMatching::new(set_path)),
            [0.0, 0.0],
        )],
        ..StateMachineFile::default()
    };
    let machine_path = "assets/animations/Locomotion/Locomotion.statemachine.json";
    std::fs::write(game.folder.join(machine_path), machine.to_json()).unwrap();

    game.frames(1, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    game.world
        .set_property(animator, "StateMachine", Value::String(machine_path.into()))
        .unwrap();
    let playing = |game: &Game| {
        let view = game.animators.inspect(&game.world, animator).unwrap();
        let matching = view
            .machine
            .unwrap()
            .matching
            .expect("a Motion Matching state");
        matching.clip.rsplit('/').next().unwrap().to_owned()
    };
    game.frames(60, MoveInput::default());
    assert_eq!(playing(&game), "Idle.anim.json");
    game.frames(90, walk());
    assert!(
        playing(&game).starts_with("Walk") || playing(&game).starts_with("Run"),
        "{}",
        playing(&game)
    );
    // MM5: the walk frame's path, put back in the world, heads the way the
    // predicted path does (the Skeletons overlay draws the two together).
    let live = game.world.animator(animator).unwrap();
    let (predicted, matched) = (
        live.trajectory.as_ref().expect("a predicted path"),
        live.matched.as_ref().expect("the matched frame's path"),
    );
    let way = |path: &axcenity_core::Trajectory| {
        let (first, last) = (
            path.points[0].position,
            path.points.last().unwrap().position,
        );
        (last.x - first.x, last.z - first.z)
    };
    let (predicted, matched) = (way(predicted), way(matched));
    let length = |(x, z): (f32, f32)| x.hypot(z);
    let cosine = (predicted.0 * matched.0 + predicted.1 * matched.1)
        / (length(predicted) * length(matched)).max(1e-6);
    assert!(
        length(matched) > 0.5 && cosine > 0.8,
        "predicted {predicted:?}, matched {matched:?}"
    );
    // The controller moved it; the animation didn't move it as well.
    let root = game
        .world
        .find_first_child(character, "HumanoidRootPart")
        .unwrap();
    assert!(
        (game.vector(body, "Position").z - game.vector(root, "Position").z).abs() < 0.5,
        "the mesh stays with the root part"
    );
    game.frames(120, MoveInput::default());
    assert_eq!(playing(&game), "Idle.anim.json");
    game.no_errors();
}

/// Movement stage 4 (2026-12-26): in first person, where the body faces
/// the camera, a strafe turns the hips toward the way it goes while the
/// shoulders face ahead, and walking backward plays the backward walk.
#[test]
fn in_first_person_a_strafe_turns_the_hips_and_backing_away_walks_backward() {
    let mut game = Game::new("strafe");
    game.frames(5, MoveInput::default());
    let character = game.character();
    let controller = game
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    game.world
        .set_property(controller, "CameraDistance", Value::Number(0.5))
        .unwrap();
    game.frames(30, MoveInput::default());
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let state = |game: &Game| game.world.animator(animator).unwrap().current_state.clone();
    // How far the line across the hips is turned from the line across
    // the shoulders, degrees about up (positive: hips turned left).
    let twist = |game: &Game| {
        let across = |left: &str, right: &str| {
            let line = bone_world(game, body, MODEL, left) - bone_world(game, body, MODEL, right);
            line.z.atan2(line.x)
        };
        let turn =
            across("RightUpperLeg", "LeftUpperLeg") - across("RightUpperArm", "LeftUpperArm");
        let turn =
            (turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        -turn.to_degrees()
    };
    game.frames(40, walk());
    assert_eq!(state(&game), "Walk");
    let ahead = twist(&game);
    let right = MoveInput {
        right: true,
        ..MoveInput::default()
    };
    game.frames(40, right);
    assert_eq!(state(&game), "Walk");
    let strafing = twist(&game);
    // Hips 60° to the right of the shoulders (a walk's own sway is a few
    // degrees either way).
    assert!(
        strafing - ahead < -40.0,
        "{ahead}° walking ahead, {strafing}° strafing right"
    );
    let back = MoveInput {
        back: true,
        ..MoveInput::default()
    };
    game.frames(40, back);
    assert_eq!(state(&game), "WalkBack");
    let backing = twist(&game);
    assert!(
        (backing - ahead).abs() < 20.0,
        "{backing}° backing, {ahead}° ahead"
    );
    game.frames(30, MoveInput::default());
    assert_eq!(state(&game), "Idle");
    game.no_errors();
}

/// Stage 4b (2026-12-26): another player's character, which this device
/// only sees moved, strafes and backs away as it does on its own device:
/// the Humanoid makes its movement record from the replicated motion.
#[test]
fn another_players_character_strafes_and_walks_backward_from_its_replicated_motion() {
    let mut game = Game::new("replica");
    game.frames(30, MoveInput::default());
    let character = game.character();
    let root = game
        .world
        .find_first_child(character, "HumanoidRootPart")
        .unwrap();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    // Nothing steps its controller here: a following device's.
    let nobody = Controllers::default();
    let seconds = 1.0 / 60.0;
    // Moved `(x, z)` units a second, facing -Z as it spawned.
    let moved = |game: &mut Game, x: f32, z: f32, frames: usize| {
        for _ in 0..frames {
            let at = game.vector(root, "Position");
            let to = axcenity_core::Vector3::new(at.x + x * seconds, at.y, at.z + z * seconds);
            game.world
                .set_property(root, "Position", Value::Vector3(to))
                .unwrap();
            axcenity_gameplay::animate_humanoids_following(
                &mut game.scripts,
                &mut game.world,
                &nobody,
                f64::from(seconds),
            );
            game.animators
                .update(&mut game.world, &game.assets, f64::from(seconds));
        }
    };
    let record = |game: &Game| game.world.animator(animator).unwrap().movement.unwrap();
    let state = |game: &Game| game.world.animator(animator).unwrap().current_state.clone();
    moved(&mut game, 5.0, 0.0, 40);
    let strafing = record(&game);
    assert!(
        (strafing.heading.unwrap() + std::f32::consts::FRAC_PI_2).abs() < 0.1,
        "{strafing:?}"
    );
    assert!(!strafing.backward);
    assert_eq!(state(&game), "Walk");
    moved(&mut game, 0.0, 5.0, 40);
    assert!(record(&game).backward);
    assert_eq!(state(&game), "WalkBack");
    moved(&mut game, 0.0, 0.0, 40);
    assert_eq!(record(&game).heading, None);
    assert_eq!(state(&game), "Idle");
}

/// Stage 4b (2026-12-26, `anim::steps`): setting off from standing, the
/// walk starts where the feet pass each other, so the legs don't fly apart
/// over the blend; stopping from a jog, standing blends in as the feet
/// come together, so they don't slide together after the body stops.
#[test]
fn a_walk_starts_from_the_feet_together_and_a_stop_lands_on_a_step() {
    let (mut starts, mut stops) = (0.0, 0.0);
    for extra in 0..8 {
        let mut game = Game::new("steps");
        game.frames(40 + extra * 3, MoveInput::default());
        let character = game.character();
        let body = game.world.find_first_child(character, "Body").unwrap();
        let root = game
            .world
            .find_first_child(character, "HumanoidRootPart")
            .unwrap();
        let feet = |game: &Game| {
            [
                bone_world(game, body, MODEL, "LeftFoot"),
                bone_world(game, body, MODEL, "RightFoot"),
            ]
        };
        let flat = |a: axcenity_render::glam::Vec3, b: axcenity_render::glam::Vec3| {
            (a.x - b.x).hypot(a.z - b.z)
        };
        let place = |game: &Game| {
            let at = game.vector(root, "Position");
            axcenity_render::glam::Vec3::new(at.x, at.y, at.z)
        };
        // Starting: how far the foot that should stay planted slides
        // against the ground in the first 0.3 s.
        let mut was = feet(&game);
        let mut moved = [0.0f32; 2];
        for _ in 0..18 {
            game.frames(1, walk());
            let now = feet(&game);
            for k in 0..2 {
                moved[k] += flat(now[k], was[k]);
            }
            was = now;
        }
        starts += moved[0].min(moved[1]);
        let jog = MoveInput {
            run: true,
            ..walk()
        };
        game.frames(60 + extra * 7, jog);
        // Stopping: how far the feet move once the body has stopped.
        let mut at = place(&game);
        let mut was = feet(&game);
        for _ in 0..60 {
            game.frames(1, MoveInput::default());
            let (here, now) = (place(&game), feet(&game));
            if flat(here, at) < 0.5 / 60.0 {
                stops += flat(now[0], was[0]) + flat(now[1], was[1]);
            }
            at = here;
            was = now;
        }
        game.no_errors();
    }
    // Over eight runs, the planted foot slid 6.1 units setting off and the
    // feet 2.8 once the body had stopped before the walk kept in step.
    assert!(starts < 5.0, "the planted foot slid {starts} setting off");
    assert!(stops < 2.2, "the feet slid {stops} after the body stopped");
}

/// Stopping from a jog (2026-12-26, `jog_stop.py`): let go of, the
/// character brakes on the foot that comes down next (either, by where
/// its stride was), takes a moment to stand, and moving again cuts the
/// stop short at once.
#[test]
fn a_jog_let_go_of_brakes_on_its_next_step_and_moving_again_cuts_it_short() {
    let mut braked_on = std::collections::BTreeSet::new();
    for extra in 0..6 {
        let mut game = Game::new("jog-stop");
        // The template's ground is 40 units across: two jogs run off it.
        let ground = game
            .world
            .find_first_child(game.world.workspace(), "Ground")
            .unwrap();
        game.world
            .set_property(
                ground,
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
            )
            .unwrap();
        game.frames(30, MoveInput::default());
        let character = game.character();
        let body = game.world.find_first_child(character, "Body").unwrap();
        let animator = game.world.find_first_child(body, "Animator").unwrap();
        let state = |game: &Game| game.world.animator(animator).unwrap().current_state.clone();
        let jog = MoveInput {
            run: true,
            ..walk()
        };
        game.frames(50 + extra * 5, jog);
        game.frames(2, MoveInput::default());
        let stop = state(&game);
        assert!(
            stop == "JogStop" || stop == "JogStopRight",
            "let go of, it plays {stop}"
        );
        // The foot it brakes on is the lower once the blend is done.
        game.frames(12, MoveInput::default());
        let left = bone_world(&game, body, MODEL, "LeftFoot").y;
        let right = bone_world(&game, body, MODEL, "RightFoot").y;
        braked_on.insert(if left < right { "left" } else { "right" });
        let mut stood = None;
        for frame in 14..90 {
            game.frames(1, MoveInput::default());
            let now = state(&game);
            assert!(
                now == stop || now == "Idle",
                "stopping, it plays {now} at {frame}"
            );
            if now == "Idle" && stood.is_none() {
                stood = Some(frame);
            }
        }
        // It brakes and settles for most of a second: no snap to standing.
        assert!(
            stood.is_some_and(|frame| frame > 40),
            "it stood at {stood:?}"
        );
        // Moving again a moment into a stop goes straight to the walk.
        game.frames(40, jog);
        game.frames(8, MoveInput::default());
        assert_ne!(state(&game), "Idle");
        game.frames(1, walk());
        assert_eq!(state(&game), "Walk");
        game.no_errors();
    }
    assert_eq!(braked_on.len(), 2, "it braked only on {braked_on:?}");
}

/// Sliding from a run (2026-12-29): a new project's player (Natural,
/// so `RunSlide` is on) pressing Crouch at a jog goes down into the slide
/// (`SlideStart`, then the `Slide` loop) and, standing still once it
/// ends, gets up (`SlideEnd`) and stands.
#[test]
fn crouch_at_a_jog_slides_and_standing_still_after_gets_up() {
    let mut game = Game::new("run-slide");
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world
        .set_property(
            ground,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
        )
        .unwrap();
    game.frames(30, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let controller = game
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    let state = |game: &Game| game.world.animator(animator).unwrap().current_state.clone();
    let jog = MoveInput {
        run: true,
        ..walk()
    };
    game.frames(60, jog);
    let slide = MoveInput {
        crouch: true,
        ..jog
    };
    game.frames(1, slide);
    assert!(game.characters.run_sliding(controller));
    // The hands and feet stay on top of the floor (2026-12-29: the drop
    // put both feet 18 cm in and the hand slid on 6 cm): the wrists and
    // ankles no lower than this over the ground's top.
    let floor = game.vector(ground, "Position").y + 0.5;
    let lowest = |game: &Game| {
        ["LeftHand", "RightHand", "LeftFoot", "RightFoot"]
            .map(|bone| bone_world(game, body, MODEL, bone).y - floor)
    };
    let mut low = [f32::INFINITY; 4];
    let mut seen = Vec::new();
    let mut frames = 0;
    while game.characters.run_sliding(controller) && frames < 120 {
        game.frames(1, MoveInput::default());
        let now = state(&game);
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        for (low, now) in low.iter_mut().zip(lowest(&game)) {
            *low = low.min(now);
        }
        frames += 1;
    }
    // A second of Run builds to the 17 sprint: from there, slowing by 14
    // a second each second to a crouched walk's 2.25, about a second.
    assert!((55..70).contains(&frames), "slid {frames} frames");
    assert_eq!(
        seen.first().map(String::as_str),
        Some("SlideStart"),
        "{seen:?}"
    );
    for _ in 0..60 {
        game.frames(1, MoveInput::default());
        let now = state(&game);
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        for (low, now) in low.iter_mut().zip(lowest(&game)) {
            *low = low.min(now);
        }
    }
    // Without the floor pass the left wrist went to -0.13, the right
    // ankle to -0.20.
    assert!(low.iter().all(|&low| low >= 0.1), "lowest {low:?}");
    let seen: Vec<&str> = seen.iter().map(String::as_str).collect();
    assert!(seen.ends_with(&["SlideEnd", "Idle"]), "it played {seen:?}");
    game.no_errors();
}

/// Sliding from a run with Crouch held (2026-12-29): it ends crouched,
/// gets up with `SlideEnd` as far as the take's crouch and crouches from
/// there (a blend from lying straight into `Crouch` sat it in the air
/// halfway), never passing through a crouched walk while the slide still
/// creeps (that blend started over and jumped, a shoe 30 cm into the
/// floor), its hands and feet on top of the floor the whole way.
#[test]
fn a_slide_ended_crouched_settles_straight_into_the_crouch() {
    let mut game = Game::new("run-slide-crouched");
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world
        .set_property(
            ground,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
        )
        .unwrap();
    game.frames(30, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let controller = game
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5;
    let jog = MoveInput {
        run: true,
        ..walk()
    };
    game.frames(60, jog);
    game.frames(
        1,
        MoveInput {
            crouch: true,
            ..jog
        },
    );
    let crouch = MoveInput {
        crouch: true,
        ..MoveInput::default()
    };
    let mut seen: Vec<String> = Vec::new();
    let mut low = f32::INFINITY;
    for _ in 0..150 {
        game.frames(1, crouch);
        let now = game.world.animator(animator).unwrap().current_state.clone();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        for bone in ["LeftHand", "RightHand", "LeftFoot", "RightFoot"] {
            low = low.min(bone_world(&game, body, MODEL, bone).y - floor);
        }
    }
    let seen: Vec<&str> = seen.iter().map(String::as_str).collect();
    assert_eq!(seen, ["SlideStart", "Slide", "SlideEnd", "Crouch"]);
    assert!(low >= 0.1, "lowest {low}");
    assert!(game.characters.crouched(controller));
    game.no_errors();
}

/// Stage 4b (2026-12-26): turning round in third person, the character
/// walks round to its new way: no blink of standing as its speed passes
/// nothing, and no backward walk while its body turns.
#[test]
fn turning_round_walks_round_without_stopping_or_backing_away() {
    let mut game = Game::new("reverse");
    game.frames(30, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    game.frames(60, walk());
    let back = MoveInput {
        back: true,
        ..MoveInput::default()
    };
    for frame in 0..50 {
        game.frames(1, back);
        let live = game.world.animator(animator).unwrap();
        assert_eq!(live.current_state, "Walk", "at {frame}");
        assert!(!live.movement.unwrap().backward, "at {frame}");
    }
    game.no_errors();
}

/// The default walk at the Natural preset's 5 units a second is a walk,
/// not a slow jog (2026-12-30): setting off from standing, walking on,
/// stopping and setting off again, one foot is always on the ground (it
/// had both off for 0.18 s of every step, up to 12 cm, and the first steps
/// of a start hopped), at about two steps a second. So too on a short
/// body, whose strides are paced by its legs' length.
#[test]
fn walking_and_setting_off_one_foot_is_always_down() {
    let metre = axcenity_project::STUDS_PER_METRE;
    for height in [1.0, 0.82] {
        let mut game = Game::new(&format!("one-foot-down-{height}"));
        game.animators = Animators::with_ground(axcenity_character::foot_ground);
        game.frames(30, MoveInput::default());
        for pad in game.world.all_below(game.world.workspace(), |c| {
            c == axcenity_core::ClassName::SpawnLocation
        }) {
            game.world.destroy(pad).unwrap();
        }
        let ground = game
            .world
            .find_first_child(game.world.workspace(), "Ground")
            .unwrap();
        let floor = game.vector(ground, "Position").y + 0.5 * game.vector(ground, "Size").y;
        assert!(game.characters.teleport(
            &mut game.world,
            axcenity_core::Vector3::new(0.0, floor, 0.0)
        ));
        let body = game
            .world
            .find_first_child(game.character(), "Body")
            .unwrap();
        if height != 1.0 {
            game.world
                .set_attribute(body, "BodyHeight", Some(Value::Number(height)))
                .unwrap();
        }
        let Some(Value::String(mesh)) = game.world.get(body).unwrap().property("MeshId").cloned()
        else {
            panic!("no mesh");
        };
        let points = ["LeftFoot", "LeftToes", "RightFoot", "RightToes"];
        let at = |game: &Game| points.map(|bone| bone_world(game, body, &mesh, bone).y);
        game.frames(40, MoveInput::default());
        let rest = at(&game);
        // How high each foot is: by its heel or its ball, the lower.
        let feet = |game: &Game| {
            let now = at(game);
            [0, 1].map(|side| {
                (now[2 * side] - rest[2 * side]).min(now[2 * side + 1] - rest[2 * side + 1])
            })
        };
        let (mut highest, mut when) = (0.0f32, 0);
        let (mut strikes, mut down) = (0, [true; 2]);
        let mut frame = 0;
        for (frames, input) in [(150, walk()), (60, MoveInput::default()), (90, walk())] {
            for _ in 0..frames {
                game.frames(1, input);
                frame += 1;
                let up = feet(&game);
                if up[0].min(up[1]) > highest {
                    (highest, when) = (up[0].min(up[1]), frame);
                }
                // The steps of the second second's steady walk.
                for side in 0..2 {
                    if up[side] > 0.1 * metre {
                        down[side] = false;
                    } else if up[side] < 0.03 * metre && !down[side] {
                        down[side] = true;
                        strikes += usize::from((90..150).contains(&frame));
                    }
                }
            }
        }
        // 3 cm: a foot rolling off its toes, not one through the air.
        assert!(
            highest < 0.03 * metre,
            "height {height}: both feet {:.1} cm up at frame {when}",
            highest / metre * 100.0
        );
        assert!(strikes >= 2, "height {height}: {strikes} steps in a second");
        game.no_errors();
    }
}

/// Walking on, the hands swing smoothly: their speed against the chest
/// changes by no more than 15 m/s² from one thirtieth of a second to the
/// next (the most in 99 of 100; a person's at this pace is about 10, a
/// 40 cm swing once a second at least 8). The brisk walk's hands swung
/// through the hips, so keeping them clear shoved each arm out 5 cm in a
/// few frames and let it drop back, twice a stride (2026-12-30, Paul: "his
/// arm is stuttering back and forth"): 47.
#[test]
fn walking_the_hands_swing_smoothly() {
    let mut game = Game::new("hands-swing-smoothly");
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    game.frames(30, MoveInput::default());
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world
        .set_property(
            ground,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
        )
        .unwrap();
    let body = game
        .world
        .find_first_child(game.character(), "Body")
        .unwrap();
    let Some(Value::String(mesh)) = game.world.get(body).unwrap().property("MeshId").cloned()
    else {
        panic!("no mesh");
    };
    // A second to get going, then three walking on.
    game.frames(60, walk());
    let mut hands: [Vec<axcenity_render::glam::Vec3>; 2] = [Vec::new(), Vec::new()];
    for _ in 0..90 {
        game.frames(2, walk());
        let chest = bone_world(&game, body, &mesh, "Chest");
        for (side, hand) in ["LeftHand", "RightHand"].into_iter().enumerate() {
            hands[side].push(
                (bone_world(&game, body, &mesh, hand) - chest) / axcenity_project::STUDS_PER_METRE,
            );
        }
    }
    let step: f32 = 2.0 / 60.0;
    for (side, places) in hands.iter().enumerate() {
        let mut changes: Vec<f32> = places
            .windows(3)
            .map(|w| (w[2] - 2.0 * w[1] + w[0]).length() / (step * step))
            .collect();
        changes.sort_by(f32::total_cmp);
        let most = changes[changes.len() * 99 / 100];
        assert!(most < 15.0, "hand {side}: {most:.1} m/s²");
    }
    game.no_errors();
}

/// Foot placement never snaps or hangs a planted foot (2026-12-29):
/// walking and turning back, and jogging and stopping, no foot on the
/// ground moves more than 12 cm in a frame, and no foot that stays where it
/// is hangs more than 5 cm up (its heel, its ball or the tips of its toes,
/// so a foot rising on its toes isn't hanging). It used to jump 22 to 33 cm
/// in one frame in every such move (a foot let go while still down was put
/// down again at once where the animation had gone on to), and a first fix
/// held a foot out of its leg's reach 10 to 14 cm up at the turn.
#[test]
fn a_planted_foot_never_jumps_turning_back_or_stopping() {
    for (name, plan) in [
        (
            "turn-back",
            [
                (40, MoveInput::default()),
                (120, walk()),
                (
                    120,
                    MoveInput {
                        back: true,
                        ..MoveInput::default()
                    },
                ),
                (60, MoveInput::default()),
            ],
        ),
        (
            "jog-stop",
            [
                (40, MoveInput::default()),
                (60, walk()),
                (
                    120,
                    MoveInput {
                        run: true,
                        ..walk()
                    },
                ),
                (120, MoveInput::default()),
            ],
        ),
    ] {
        let mut game = Game::new(&format!("planted-{name}"));
        // Feet find the ground under them, as in the player.
        game.animators = Animators::with_ground(axcenity_character::foot_ground);
        game.frames(30, MoveInput::default());
        // Off the spawn pad, onto flat ground.
        for pad in game.world.all_below(game.world.workspace(), |c| {
            c == axcenity_core::ClassName::SpawnLocation
        }) {
            game.world.destroy(pad).unwrap();
        }
        let ground = game
            .world
            .find_first_child(game.world.workspace(), "Ground")
            .unwrap();
        let floor = game.vector(ground, "Position").y + 0.5 * game.vector(ground, "Size").y;
        assert!(game.characters.teleport(
            &mut game.world,
            axcenity_core::Vector3::new(0.0, floor, 0.0)
        ));
        let body = game
            .world
            .find_first_child(game.character(), "Body")
            .unwrap();
        let Some(Value::String(mesh)) = game.world.get(body).unwrap().property("MeshId").cloned()
        else {
            panic!("no mesh");
        };
        let points = ["LeftFoot", "LeftToes", "RightFoot", "RightToes"];
        let at = |game: &Game| points.map(|bone| bone_world(game, body, &mesh, bone));
        game.frames(20, MoveInput::default());
        let rest = at(&game).map(|point| point.y - floor);
        // The tips of the toes: along the toe bone (its +Y) from the ball, as
        // far as the foot's ball is from its ankle, nearly half.
        let rig = game
            .assets
            .model_blocking(&mesh)
            .unwrap()
            .rig
            .clone()
            .unwrap();
        let toes_long = {
            let stood = at(&game);
            [0, 1].map(|side| {
                let along = stood[2 * side + 1] - stood[2 * side];
                0.45 * (along.x * along.x + along.z * along.z).sqrt()
            })
        };
        let tips = |game: &Game| {
            let posed = game.animators.poses().get(&body).cloned();
            [0, 1].map(|side| {
                let toe = rig.bone(points[2 * side + 1]).unwrap();
                let toe = axcenity_anim::ragdoll::bone_in_world(
                    &game.world,
                    body,
                    &rig,
                    posed.as_deref(),
                    toe,
                )
                .unwrap();
                toe.w_axis.truncate().y + toe.y_axis.truncate().normalize().y * toes_long[side]
            })
        };
        let rest_tips = tips(&game).map(|tip| tip - floor);
        let mut was = at(&game);
        let mut frame = 0;
        for (count, input) in plan {
            for _ in 0..count {
                game.frames(1, input);
                let now = at(&game);
                let tips_now = tips(&game);
                for side in 0..2 {
                    // The heel or the ball on the ground in both frames,
                    // whichever moved less.
                    let moved = (2 * side..2 * side + 2)
                        .filter(|&i| {
                            [was[i], now[i]]
                                .iter()
                                .all(|point| point.y - floor - rest[i] < 0.06)
                        })
                        .map(|i| {
                            let d = now[i] - was[i];
                            (d.x * d.x + d.z * d.z).sqrt()
                        })
                        .reduce(f32::min);
                    // (A jog's low swinging foot moves fast near the ground.)
                    // A foot that stays where it is is on the ground, not
                    // hanging in the air.
                    let still = (2 * side..2 * side + 2)
                        .map(|i| {
                            let d = now[i] - was[i];
                            (d.x * d.x + d.z * d.z).sqrt()
                        })
                        .all(|d| d < 0.3 / 35.0);
                    let lowest = (2 * side..2 * side + 2)
                        .map(|i| now[i].y - floor - rest[i])
                        .fold(tips_now[side] - floor - rest_tips[side], f32::min);
                    assert!(
                        !still || input.run || lowest < 5.0 / 35.0,
                        "{name}: the {} foot hangs {:.1} cm up at frame {frame}",
                        points[2 * side],
                        lowest * 35.0
                    );
                    if let Some(moved) = moved.filter(|_| !input.run) {
                        assert!(
                            moved < 12.0 / 35.0,
                            "{name}: the {} foot jumped {:.1} cm on the ground at frame {frame}",
                            points[2 * side],
                            moved * 35.0
                        );
                    }
                }
                was = now;
                frame += 1;
            }
        }
        game.no_errors();
    }
}

/// A foot held on a slope stays on it (2026-12-30): walking down a 15°
/// slope, no heel or ball of the foot on the ground goes more than 5 cm
/// into it. The ground was looked at where the animation had the foot,
/// carried on with the body, not where it was held, and eased behind the
/// box as it went down: a held foot sank up to 9 cm into the slope.
#[test]
fn a_foot_held_on_a_slope_stays_on_it() {
    use axcenity_core::{ClassName, PartType, Vector3};
    let mut game = Game::new("held-on-a-slope");
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5 * game.vector(ground, "Size").y;
    // A platform 40 sin 15° high, and a 40-long slope down from it to -Z.
    let angle = 15.0_f32;
    let turn = angle.to_radians();
    let high = 40.0 * turn.sin();
    let mut solid = |size: Vector3, at: Vector3, tilt: f32| {
        let part = game.world.create(ClassName::Part).unwrap();
        for (key, value) in [
            ("Anchored", Value::Bool(true)),
            ("Shape", Value::PartType(PartType::Block)),
            ("Size", Value::Vector3(size)),
            ("Position", Value::Vector3(at)),
            ("Orientation", Value::Vector3(Vector3::new(tilt, 0.0, 0.0))),
        ] {
            game.world.set_property(part, key, value).unwrap();
        }
        game.world
            .set_parent(part, Some(game.world.workspace()))
            .unwrap();
    };
    solid(
        Vector3::new(12.0, 2.0, 40.0),
        Vector3::new(
            0.0,
            floor - turn.cos() + 20.0 * turn.sin(),
            -2.0 - 20.0 * turn.cos(),
        ),
        -angle,
    );
    solid(
        Vector3::new(12.0, high, 12.6),
        Vector3::new(0.0, floor + high / 2.0, 3.7),
        0.0,
    );
    game.frames(30, MoveInput::default());
    for pad in game
        .world
        .all_below(game.world.workspace(), |c| c == ClassName::SpawnLocation)
    {
        game.world.destroy(pad).unwrap();
    }
    assert!(
        game.characters
            .teleport(&mut game.world, Vector3::new(0.0, floor + high, 2.0))
    );
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let Some(Value::String(mesh)) = game.world.get(body).unwrap().property("MeshId").cloned()
    else {
        panic!("no mesh");
    };
    let skip = game.world.all_below(character, |c| c.is_a("BasePart"));
    let points = ["LeftFoot", "LeftToes", "RightFoot", "RightToes"];
    // How high each point is over the ground under it.
    let over = |game: &Game| {
        points.map(|bone| {
            let at = bone_world(game, body, &mesh, bone);
            let hit = axcenity_character::foot_ground(
                &game.world,
                &game.assets,
                Vector3::new(at.x, at.y + 1.5, at.z),
                Vector3::new(0.0, -4.0, 0.0),
                &skip,
            )
            .expect("ground under the foot");
            at.y - hit.position.y
        })
    };
    game.frames(30, MoveInput::default());
    let rest = over(&game);
    let mut deepest = 0.0f32;
    for frame in 0..240 {
        game.frames(1, walk());
        // Past the first steps, on the slope.
        if frame < 60 {
            continue;
        }
        for (now, rest) in over(&game).into_iter().zip(rest) {
            deepest = deepest.max(rest - now);
        }
    }
    // 5 cm, at 0.35 m a unit.
    assert!(
        deepest * 0.35 < 0.05,
        "a foot {} cm into the slope",
        deepest * 35.0
    );
    game.no_errors();
}

/// Jogging up stairs, no foot goes into a step (2026-12-30): the box
/// climbs a step every 0.05 s, faster than a foot's ground was eased
/// (0.06 s), so the landing foot came down up to 20 cm inside the step
/// for 0.2 s. Now no heel or ball of the foot goes more than 5 cm in.
#[test]
fn jogging_up_stairs_no_foot_goes_into_a_step() {
    use axcenity_core::{ClassName, PartType, Vector3};
    let mut game = Game::new("jog-up-stairs");
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5 * game.vector(ground, "Size").y;
    // 8 steps up (rise 0.5, tread 0.8) from z -4, and a landing.
    let mut solid = |size: Vector3, at: Vector3| {
        let part = game.world.create(ClassName::Part).unwrap();
        for (key, value) in [
            ("Anchored", Value::Bool(true)),
            ("Shape", Value::PartType(PartType::Block)),
            ("Size", Value::Vector3(size)),
            ("Position", Value::Vector3(at)),
        ] {
            game.world.set_property(part, key, value).unwrap();
        }
        game.world
            .set_parent(part, Some(game.world.workspace()))
            .unwrap();
    };
    for k in 0..8 {
        let high = 0.5 * (k + 1) as f32;
        solid(
            Vector3::new(8.0, high, 0.8),
            Vector3::new(0.0, floor + high / 2.0, -4.4 - 0.8 * k as f32),
        );
    }
    solid(
        Vector3::new(8.0, 4.0, 8.0),
        Vector3::new(0.0, floor + 2.0, -10.4 - 4.0),
    );
    game.frames(30, MoveInput::default());
    for pad in game
        .world
        .all_below(game.world.workspace(), |c| c == ClassName::SpawnLocation)
    {
        game.world.destroy(pad).unwrap();
    }
    assert!(
        game.characters
            .teleport(&mut game.world, Vector3::new(0.0, floor, 0.0))
    );
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let Some(Value::String(mesh)) = game.world.get(body).unwrap().property("MeshId").cloned()
    else {
        panic!("no mesh");
    };
    let skip = game.world.all_below(character, |c| c.is_a("BasePart"));
    let points = ["LeftFoot", "LeftToes", "RightFoot", "RightToes"];
    let over = |game: &Game| {
        points.map(|bone| {
            let at = bone_world(game, body, &mesh, bone);
            axcenity_character::foot_ground(
                &game.world,
                &game.assets,
                Vector3::new(at.x, at.y + 1.5, at.z),
                Vector3::new(0.0, -4.0, 0.0),
                &skip,
            )
            .map(|hit| at.y - hit.position.y)
        })
    };
    game.frames(30, MoveInput::default());
    let rest = over(&game).map(|over| over.expect("ground under the foot"));
    let jog = MoveInput {
        run: true,
        ..walk()
    };
    let mut deepest = 0.0f32;
    for _ in 0..150 {
        game.frames(1, jog);
        for (now, rest) in over(&game).into_iter().zip(rest) {
            // (A foot kicked up high behind has no ground within the ray.)
            if let Some(now) = now {
                deepest = deepest.max(rest - now);
            }
        }
    }
    assert!(
        deepest * 0.35 < 0.05,
        "a foot {} cm into a step",
        deepest * 35.0
    );
    game.no_errors();
}

/// The review film of the character reactions (an ignored test).
mod film;

/// Vaulting at a run (2026-12-29): a new project's player (Natural, so
/// `MantleHeight` is 4) running at a hip-high wall 20 cm thick goes over
/// it with the `Vault` take, one hand on the top and nothing in the wall,
/// and runs on.
#[test]
fn running_at_a_hip_high_wall_vaults_it_one_hand_on_the_top() {
    let mut game = Game::new("vault");
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world
        .set_property(
            ground,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
        )
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5;
    // 3 high (1 m) and 0.6 thick, its near face 30 ahead.
    let (top, near, far) = (floor + 3.0, -30.0_f32, -30.6_f32);
    let wall = game.world.create(ClassName::Part).unwrap();
    game.world
        .set_property(wall, "Anchored", Value::Bool(true))
        .unwrap();
    game.world
        .set_property(
            wall,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(20.0, 3.0, 0.6)),
        )
        .unwrap();
    game.world
        .set_property(
            wall,
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, floor + 1.5, -30.3)),
        )
        .unwrap();
    game.world
        .set_parent(wall, Some(game.world.workspace()))
        .unwrap();
    game.frames(30, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let controller = game
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    let jog = MoveInput {
        run: true,
        ..walk()
    };
    let joints = [
        "Hips",
        "LeftUpperLeg",
        "RightUpperLeg",
        "LeftLowerLeg",
        "RightLowerLeg",
        "LeftFoot",
        "RightFoot",
        "LeftHand",
        "RightHand",
    ];
    let (mut vaulted, mut seen, mut on_top) = (0, Vec::new(), false);
    // How far the deepest joint got into the wall (0: none did).
    let mut deepest = 0.0_f32;
    for _ in 0..200 {
        game.frames(1, jog);
        if !game.characters.vaulting(controller) {
            continue;
        }
        vaulted += 1;
        let now = game.world.animator(animator).unwrap().current_state.clone();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        for name in joints {
            let at = bone_world(&game, body, MODEL, name);
            let inside = (top - at.y).min(near - at.z).min(at.z - far);
            deepest = deepest.max(inside);
            let over = (far..near).contains(&at.z) && (at.y - top).abs() < 0.3;
            on_top |= name.ends_with("Hand") && over;
        }
    }
    assert!((35..42).contains(&vaulted), "vaulted {vaulted} frames");
    assert_eq!(seen, ["Vault"]);
    assert!(on_top, "a hand on the top");
    assert!(deepest <= 0.0, "a joint {deepest} into the wall");
    // Over it and running on.
    let at = game.vector(body, "Position");
    assert!(at.z < far - 5.0, "{at:?}");
    game.frames(10, jog);
    let now = game.world.animator(animator).unwrap().current_state.clone();
    assert!(matches!(now.as_str(), "Walk" | "Run"), "then {now}");
    game.no_errors();
}

/// Stepping over a box at a walk (2026-12-31): a new project's player
/// walking at a box 0.83 m high and 0.52 m deep (a motion capture's, as a
/// reference) steps over it with the `StepVault` take: the left foot on
/// the top, the right hand on it just past the near edge, the hips about
/// half a metre over it, no joint in the box, and walks on. With its feet
/// placed on the ground, as a player's are: placed again on the top, the
/// foot stepped onto it went the top's height higher.
#[test]
fn walking_at_a_box_steps_over_it_a_foot_and_a_hand_on_the_top() {
    let mut game = Game::new("step-over");
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world
        .set_property(
            ground,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
        )
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5;
    // 2.36 high and 1.5 deep, its near face 20 ahead.
    let (top, near, far) = (floor + 2.357, -20.0_f32, -21.5_f32);
    let wall = game.world.create(ClassName::Part).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        (
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(20.0, 2.357, 1.5)),
        ),
        (
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, floor + 1.1785, -20.75)),
        ),
    ] {
        game.world.set_property(wall, name, value).unwrap();
    }
    game.world
        .set_parent(wall, Some(game.world.workspace()))
        .unwrap();
    game.frames(30, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let controller = game
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    let joints = [
        "Hips",
        "LeftUpperLeg",
        "RightUpperLeg",
        "LeftLowerLeg",
        "RightLowerLeg",
        "LeftFoot",
        "RightFoot",
        "LeftToes",
        "RightToes",
        "LeftHand",
        "RightHand",
    ];
    let (mut frames, mut seen) = (0, Vec::new());
    let (mut foot_on, mut hand_on, mut hips) = (0, 0, 0.0_f32);
    let (mut deepest, mut deepest_at) = (0.0_f32, ("", 0.0_f32));
    // The frames nothing carries it (no foot on the ground or the top, no
    // hand on the top), and the hips' height from pushing off the top to
    // the right foot coming down beyond.
    let (mut unsupported, mut drop, mut landed) = (Vec::new(), Vec::new(), false);
    // 5 units a second: at the box in about 3.5 s, over it by 4.8.
    for _ in 0..320 {
        game.frames(1, walk());
        if !game.characters.vaulting(controller) {
            continue;
        }
        assert!(game.characters.stepping_over(controller));
        frames += 1;
        let now = game.world.animator(animator).unwrap().current_state.clone();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        // On what's under it: the toes within 4 cm, the tips of the toes
        // (5 cm on along the foot) within 2, or the ankle within 11 (about 2
        // cm under a foot flat on it); a hand's wrist within 10. The left
        // foot rolls up onto the tips of its toes as the body goes down off
        // the top.
        let under = |at: Vec3| {
            if (far..near).contains(&at.z) {
                top
            } else {
                floor
            }
        };
        let on = |name: &str, within: f32| {
            let at = bone_world(&game, body, MODEL, name);
            at.y - under(at) < within / 0.35
        };
        let tip_on = |side: &str| {
            let (ankle, toes) = (
                bone_world(&game, body, MODEL, &format!("{side}Foot")),
                bone_world(&game, body, MODEL, &format!("{side}Toes")),
            );
            let tip = toes + (toes - ankle).normalize_or_zero() * (0.05 / 0.35);
            tip.y - under(tip) < 0.02 / 0.35
        };
        let feet = ["Left", "Right"].map(|side| {
            on(&format!("{side}Toes"), 0.04) || on(&format!("{side}Foot"), 0.11) || tip_on(side)
        });
        let hand = {
            let at = bone_world(&game, body, MODEL, "RightHand");
            (far..near + 0.15).contains(&at.z) && at.y - top < 0.1 / 0.35
        };
        let phase = game
            .characters
            .movement(controller)
            .and_then(|frame| frame.phase)
            .unwrap_or(0.0);
        if !feet.contains(&true) && !hand {
            unsupported.push(phase);
        }
        if phase >= axcenity_character::vault::STEP_OFF_PHASE && !landed {
            landed = feet[1] && !drop.is_empty();
            if !landed {
                drop.push(bone_world(&game, body, MODEL, "Hips").y);
            }
        }
        for name in joints {
            let at = bone_world(&game, body, MODEL, name);
            let inside = (top - at.y).min(near - at.z).min(at.z - far);
            if inside > deepest {
                (deepest, deepest_at) = (inside, (name, phase));
            }
            let over = (far..near).contains(&at.z);
            // The ankle's joint and the wrist's sit about 9 and 6 cm over
            // what the sole and the palm are on.
            if name == "LeftFoot" && over && at.y - top < 0.12 / 0.35 {
                foot_on += 1;
            }
            if name == "RightHand" && over && at.y - top < 0.1 / 0.35 {
                hand_on += 1;
            }
            if name == "Hips" {
                hips = hips.max(at.y - top);
            }
        }
    }
    // About 1.2 s at the Natural walk (1.75 m/s).
    assert!(
        (65..80).contains(&frames),
        "stepped over for {frames} frames"
    );
    assert_eq!(seen, ["StepVault"]);
    assert!(foot_on >= 15, "the left foot on the top {foot_on} frames");
    assert!(hand_on >= 10, "the right hand on the top {hand_on} frames");
    assert!(
        (0.4..0.6).contains(&(hips * 0.35)),
        "the hips {:.2} m over the top",
        hips * 0.35
    );
    assert!(
        deepest <= 0.0,
        "{} {deepest} into the box at phase {}",
        deepest_at.0,
        deepest_at.1
    );
    // Always on a foot or the hand: the back foot pushes on the ground
    // until the leading one is on the top, the hand stays on it until the
    // right foot is down beyond.
    assert!(
        unsupported.is_empty(),
        "nothing carries it at phases {unsupported:?}"
    );
    // Coming down it quickens: the second half of the drop faster than
    // the first.
    let half = drop.len() / 2;
    assert!(half >= 4, "{drop:?}");
    let (first, second) = (drop[0] - drop[half], drop[half] - drop[drop.len() - 1]);
    assert!(
        second > first * 1.3,
        "came down {first} then {second}: {drop:?}"
    );
    // Over it and walking on.
    let at = game.vector(body, "Position");
    assert!(at.z < far - 2.0, "{at:?}");
    game.frames(10, walk());
    let now = game.world.animator(animator).unwrap().current_state.clone();
    assert_eq!(now, "Walk");
    game.no_errors();
}

/// Hanging from a ledge (2026-12-29): a new project's player (Natural, so
/// `LedgeGrab` on and `ShimmySpeed` 2) hangs from a wall's top with the
/// `Hang` take, goes along it with `ShimmyLeft`, each hand holding still
/// on the top while the body goes past it and then reaching on, and hangs
/// again, no joint in the wall.
#[test]
fn hanging_from_a_ledge_shimmies_hand_over_hand_clear_of_the_wall() {
    let mut game = Game::new("hang");
    // Hands go on what's beside them by the controller's rays.
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world
        .set_property(
            ground,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
        )
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5;
    // 12 high (4.1 m), its face at z = -3.
    let (top, face) = (floor + 12.0, -3.0_f32);
    let wall = game.world.create(ClassName::Part).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        (
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(20.0, 12.0, 10.0)),
        ),
        (
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, floor + 6.0, face - 5.0)),
        ),
    ] {
        game.world.set_property(wall, name, value).unwrap();
    }
    game.world
        .set_parent(wall, Some(game.world.workspace()))
        .unwrap();
    game.frames(30, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let controller = game
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    game.world
        .set_property(controller, "HandPlacement", Value::Bool(true))
        .unwrap();
    // Just under the top, against the wall: it hangs.
    assert!(game.characters.teleport(
        &mut game.world,
        axcenity_core::Vector3::new(0.0, top - 4.2, face + 0.6)
    ));
    let ahead = MoveInput {
        forward: true,
        ..MoveInput::default()
    };
    game.frames(1, ahead);
    assert_eq!(
        game.characters.hold(controller),
        Some(axcenity_character::climb::HoldKind::Hang)
    );
    let left = MoveInput {
        left: true,
        ..MoveInput::default()
    };
    let joints = [
        "Hips",
        "UpperChest",
        "Head",
        "LeftLowerArm",
        "RightLowerArm",
        "LeftHand",
        "RightHand",
        "LeftLowerLeg",
        "RightLowerLeg",
        "LeftFoot",
        "RightFoot",
    ];
    let (mut seen, mut deepest) = (Vec::new(), 0.0_f32);
    let mut was: Option<[axcenity_render::glam::Vec3; 2]> = None;
    let (mut held, mut reached) = ([0; 2], [0; 2]);
    for frame in 0..140 {
        game.frames(
            1,
            if (30..90).contains(&frame) {
                left
            } else {
                MoveInput::default()
            },
        );
        assert_eq!(
            game.characters.hold(controller),
            Some(axcenity_character::climb::HoldKind::Hang),
            "frame {frame}"
        );
        let now = game.world.animator(animator).unwrap().current_state.clone();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        for name in joints {
            let at = bone_world(&game, body, MODEL, name);
            deepest = deepest.max((top - at.y).min(face - at.z));
        }
        let hands = ["LeftHand", "RightHand"].map(|name| bone_world(&game, body, MODEL, name));
        // On the top once the hang has blended in.
        for hand in hands.iter().filter(|_| frame >= 20) {
            assert!(
                (hand.y - top).abs() < 0.3,
                "frame {frame}: a hand at {hand:?}"
            );
        }
        if let (Some(was), true) = (was, (35..90).contains(&frame)) {
            for side in 0..2 {
                let moved = (hands[side] - was[side]).length();
                if moved < 0.005 {
                    held[side] += 1;
                } else if moved > 0.03 {
                    reached[side] += 1;
                }
            }
        }
        was = Some(hands);
    }
    assert_eq!(seen, ["Hang", "ShimmyLeft", "Hang"]);
    // Going 2 units along in a second each hand holds most of the time and
    // reaches on a few times.
    for side in 0..2 {
        assert!(held[side] >= 25, "hand {side} held {} frames", held[side]);
        assert!(
            reached[side] >= 6,
            "hand {side} reached {} frames",
            reached[side]
        );
    }
    assert!(deepest <= 0.0, "a joint {deepest} into the wall");
    game.no_errors();
}

/// A new project's player run and walked off a ledge 10 high (3.5 m,
/// over its Natural preset's `HardLandingHeight` of 6): at a run it rolls
/// (`LandRoll`) and comes up running, no joint under the floor; walking,
/// it lands hard (`LandHard`) and walks on.
#[test]
fn off_a_high_ledge_a_run_rolls_on_and_a_walk_lands_hard() {
    for (rolls, input) in [
        (
            true,
            MoveInput {
                run: true,
                ..walk()
            },
        ),
        (false, walk()),
    ] {
        let mut game = Game::new("landing");
        let ground = game
            .world
            .find_first_child(game.world.workspace(), "Ground")
            .unwrap();
        game.world
            .set_property(
                ground,
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
            )
            .unwrap();
        let floor = game.vector(ground, "Position").y + 0.5;
        // A ledge 10 high, from 10 behind the start to 4 ahead of it.
        let ledge = game.world.create(ClassName::Part).unwrap();
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            (
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(20.0, 10.0, 14.0)),
            ),
            (
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(0.0, floor + 5.0, 3.0)),
            ),
        ] {
            game.world.set_property(ledge, name, value).unwrap();
        }
        game.world
            .set_parent(ledge, Some(game.world.workspace()))
            .unwrap();
        game.frames(30, MoveInput::default());
        let character = game.character();
        let body = game.world.find_first_child(character, "Body").unwrap();
        assert!(game.characters.teleport(
            &mut game.world,
            axcenity_core::Vector3::new(0.0, floor + 10.0, 0.0)
        ));
        game.frames(40, MoveInput::default());
        let animator = game.world.find_first_child(body, "Animator").unwrap();
        let controller = game
            .world
            .find_first_child(character, "ThirdPersonController")
            .unwrap();
        let joints = [
            "Hips",
            "LeftHand",
            "RightHand",
            "LeftFoot",
            "RightFoot",
            "Head",
        ];
        let (mut seen, mut lowest, mut landed) = (Vec::new(), f32::INFINITY, 0);
        for _ in 0..150 {
            game.frames(1, input);
            if game.characters.landing(controller).is_none() {
                continue;
            }
            landed += 1;
            let now = game.world.animator(animator).unwrap().current_state.clone();
            if seen.last() != Some(&now) {
                seen.push(now);
            }
            for name in joints {
                let y = bone_world(&game, body, MODEL, name).y - floor;
                lowest = lowest.min(y);
            }
        }
        let what = if rolls { "roll" } else { "hard landing" };
        assert!(landed > 20, "{what}: {landed} frames");
        assert_eq!(
            seen,
            [if rolls { "LandRoll" } else { "LandHard" }],
            "{what}"
        );
        assert!(lowest > 0.1, "{what}: a joint {lowest} at the floor");
        game.frames(10, input);
        let now = game.world.animator(animator).unwrap().current_state.clone();
        assert!(matches!(now.as_str(), "Walk" | "Run"), "{what}: then {now}");
        game.no_errors();
    }
}

/// Off an edge walking or running (2026-12-30): a new project's player
/// (Natural) holds its stride in the air, a foot out ahead, for 0.45 s
/// before it falls. Run off a 1.4 m drop (4 units) it lands in the stride
/// and runs on, never playing the upright `Fall`; walked off a 2.45 m wall
/// (7 units) it falls only after the stride has held. No foot stays held
/// on the edge above the falling hips.
#[test]
fn off_an_edge_the_stride_holds_before_the_fall() {
    let run = MoveInput {
        run: true,
        ..walk()
    };
    // Walking, from a few places along a stride, so the edge comes at each
    // point of it.
    for (high, input, start) in [
        (4.0_f32, run, 0.0),
        (7.0, walk(), 0.0),
        (7.0, walk(), 0.5),
        (7.0, walk(), 1.0),
        (7.0, walk(), 1.5),
    ] {
        let mut game = Game::new("off-an-edge");
        game.animators = Animators::with_ground(axcenity_character::foot_ground);
        let ground = game
            .world
            .find_first_child(game.world.workspace(), "Ground")
            .unwrap();
        game.world
            .set_property(
                ground,
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
            )
            .unwrap();
        let floor = game.vector(ground, "Position").y + 0.5;
        // A ledge, from 10 behind the start to 14 ahead of it.
        let ledge = game.world.create(ClassName::Part).unwrap();
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            (
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(20.0, high, 24.0)),
            ),
            (
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(0.0, floor + high / 2.0, -2.0)),
            ),
        ] {
            game.world.set_property(ledge, name, value).unwrap();
        }
        game.world
            .set_parent(ledge, Some(game.world.workspace()))
            .unwrap();
        game.frames(30, MoveInput::default());
        let character = game.character();
        let body = game.world.find_first_child(character, "Body").unwrap();
        let root = game
            .world
            .find_first_child(character, "HumanoidRootPart")
            .unwrap();
        let controller = game
            .world
            .find_first_child(character, "ThirdPersonController")
            .unwrap();
        game.world
            .set_property(controller, "FootPlacement", Value::Bool(true))
            .unwrap();
        assert!(game.characters.teleport(
            &mut game.world,
            axcenity_core::Vector3::new(0.0, floor + high, start)
        ));
        game.frames(40, MoveInput::default());
        let animator = game.world.find_first_child(body, "Animator").unwrap();
        let top = game.vector(root, "Position").y;
        let hips_on_top = bone_world(&game, body, MODEL, "Hips").y;
        let (mut seen, mut air, mut held_in_air, mut feet_over) =
            (Vec::new(), 0, None, f32::NEG_INFINITY);
        for _ in 0..240 {
            game.frames(1, input);
            let at = game.vector(root, "Position").y;
            let falling = at < top - 0.05;
            if !falling && seen.is_empty() {
                continue;
            }
            let now = game.world.animator(animator).unwrap().current_state.clone();
            if seen.last() != Some(&now) {
                seen.push(now.clone());
            }
            if at > floor + 3.0 {
                air += 1;
                if now == "Fall" && held_in_air.is_none() {
                    held_in_air = Some(air);
                }
                // Once the hips are well down past the edge, no foot is
                // still up by it.
                let hips = bone_world(&game, body, MODEL, "Hips").y;
                if high > 5.0 && hips < hips_on_top - 1.5 {
                    for foot in ["LeftFoot", "RightFoot"] {
                        let y = bone_world(&game, body, MODEL, foot).y - (floor + high);
                        feet_over = feet_over.max(y);
                    }
                }
            }
            if at < floor + 3.0 {
                break;
            }
        }
        game.frames(30, input);
        let now = game.world.animator(animator).unwrap().current_state.clone();
        assert!(
            feet_over < 0.3,
            "{high} high: a foot {feet_over} above the edge, the hips past it"
        );
        if high < 5.0 {
            assert!(!seen.iter().any(|state| state == "Fall"), "{seen:?}");
        } else {
            // 0.45 s at 60 frames a second.
            let held = held_in_air.unwrap_or_else(|| panic!("never fell: {seen:?}"));
            assert!(held >= 26, "fell after {held} frames: {seen:?}");
        }
        assert!(
            matches!(now.as_str(), "Walk" | "Run"),
            "{high} high: then {now}, {seen:?}"
        );
        game.no_errors();
    }
}

/// Pulling up from a hang (2026-12-29): a new project's player (Natural, so
/// `PullUpSpeed` 3.5) hanging from a wall's top pulls up onto it with the
/// `PullUp` take, played by how far it has risen, and stands on the top:
/// no joint goes into the wall, and the hips don't jump when the box steps
/// onto the top and the idle takes over.
#[test]
fn pulling_up_from_a_hang_climbs_over_the_edge_clear_of_the_wall() {
    let mut game = Game::new("pull-up");
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world
        .set_property(
            ground,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
        )
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5;
    let (top, face) = (floor + 12.0, -3.0_f32);
    let wall = game.world.create(ClassName::Part).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        (
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(20.0, 12.0, 10.0)),
        ),
        (
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, floor + 6.0, face - 5.0)),
        ),
    ] {
        game.world.set_property(wall, name, value).unwrap();
    }
    game.world
        .set_parent(wall, Some(game.world.workspace()))
        .unwrap();
    game.frames(30, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let controller = game
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    game.world
        .set_property(controller, "HandPlacement", Value::Bool(true))
        .unwrap();
    assert!(game.characters.teleport(
        &mut game.world,
        axcenity_core::Vector3::new(0.0, top - 4.2, face + 0.6)
    ));
    let ahead = MoveInput {
        forward: true,
        ..MoveInput::default()
    };
    // Just under the top, against the wall: it hangs, and settles.
    game.frames(1, ahead);
    game.frames(40, MoveInput::default());
    assert_eq!(
        game.characters.hold(controller),
        Some(axcenity_character::climb::HoldKind::Hang)
    );
    let joints = [
        "Hips",
        "UpperChest",
        "Head",
        "LeftLowerArm",
        "RightLowerArm",
        "LeftHand",
        "RightHand",
        "LeftLowerLeg",
        "RightLowerLeg",
        "LeftFoot",
        "RightFoot",
    ];
    let (mut seen, mut deepest, mut jump) = (Vec::new(), 0.0_f32, 0.0_f32);
    let mut hips_was = bone_world(&game, body, MODEL, "Hips");
    for frame in 0..160 {
        // Toward the wall for a moment starts it; it goes on by itself.
        game.frames(
            1,
            if frame < 20 {
                ahead
            } else {
                MoveInput::default()
            },
        );
        let now = game.world.animator(animator).unwrap().current_state.clone();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        for name in joints {
            let at = bone_world(&game, body, MODEL, name);
            deepest = deepest.max((top - at.y).min(face - at.z));
        }
        // Rising and going on along the top at 3.5 units a second, the
        // hips go at most about 0.12 a frame, none jumping.
        let hips = bone_world(&game, body, MODEL, "Hips");
        jump = jump.max((hips - hips_was).length());
        hips_was = hips;
    }
    assert!(seen.iter().any(|state| state == "PullUp"), "{seen:?}");
    assert_eq!(seen.last().map(String::as_str), Some("Idle"), "{seen:?}");
    assert!(game.characters.hold(controller).is_none());
    // A joint's middle at most 2 cm (0.06 units) behind the face below the
    // top: skin touches, nothing goes in.
    assert!(deepest < 0.06, "a joint {deepest} into the wall");
    assert!(jump < 0.2, "the hips jumped {jump} in a frame");
    let feet = bone_world(&game, body, MODEL, "LeftFoot").y;
    assert!(
        feet > top && feet < top + 0.6,
        "standing on the top: {feet}"
    );
    game.no_errors();
}

/// Over a wall and down its far side (2026-12-30): a player who pulls up
/// onto a wall's top, walks on across it and drops off the back lands with
/// the hands by the sides. They held the near edge on the way up, and the
/// far side is behind that edge's face, so they used to go on being kept
/// "out of the wall" there: up over the head, for good.
#[test]
fn down_the_far_side_of_a_climbed_wall_the_hands_come_down() {
    let mut game = Game::new("over-the-wall");
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    game.world
        .set_property(
            ground,
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(600.0, 1.0, 600.0)),
        )
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5;
    let (top, face, deep) = (floor + 7.0, -3.0_f32, 4.0_f32);
    let wall = game.world.create(ClassName::Part).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        (
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(20.0, 7.0, deep)),
        ),
        (
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(
                0.0,
                floor + 3.5,
                face - deep / 2.0,
            )),
        ),
    ] {
        game.world.set_property(wall, name, value).unwrap();
    }
    game.world
        .set_parent(wall, Some(game.world.workspace()))
        .unwrap();
    game.frames(30, MoveInput::default());
    let character = game.character();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let root = game
        .world
        .find_first_child(character, "HumanoidRootPart")
        .unwrap();
    let controller = game
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    game.world
        .set_property(controller, "HandPlacement", Value::Bool(true))
        .unwrap();
    assert!(game.characters.teleport(
        &mut game.world,
        axcenity_core::Vector3::new(0.0, top - 4.2, face + 0.6)
    ));
    let ahead = MoveInput {
        forward: true,
        ..MoveInput::default()
    };
    game.frames(1, ahead);
    game.frames(40, MoveInput::default());
    assert_eq!(
        game.characters.hold(controller),
        Some(axcenity_character::climb::HoldKind::Hang)
    );
    // Up, across the top and off the back, then standing a while.
    let mut frames = 0;
    while game.vector(root, "Position").y > floor + 3.0 {
        game.frames(1, ahead);
        frames += 1;
        assert!(frames < 600, "never got down the far side");
    }
    assert!(game.vector(root, "Position").z < face - deep);
    game.frames(120, MoveInput::default());
    let chest = bone_world(&game, body, MODEL, "UpperChest").y;
    for hand in ["LeftHand", "RightHand"] {
        let at = bone_world(&game, body, MODEL, hand).y;
        assert!(at < chest - 1.0, "{hand} {at} up by the chest {chest}");
    }
    game.no_errors();
}

/// A foot asked to step (`Animators::step_foot`, a punch's step-in) skims
/// across to where the animation has it, and one foot steps at a time:
/// with both asked at once, the foot leading the way the body moved goes
/// first and the other waits for it to land (2026-12-29, for hand combat).
#[test]
fn feet_asked_to_step_skim_the_floor_one_at_a_time() {
    use axcenity_anim::ragdoll::Side as Foot;
    let mut game = Game::new("step-foot");
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    game.frames(30, MoveInput::default());
    for pad in game.world.all_below(game.world.workspace(), |c| {
        c == axcenity_core::ClassName::SpawnLocation
    }) {
        game.world.destroy(pad).unwrap();
    }
    let ground = game
        .world
        .find_first_child(game.world.workspace(), "Ground")
        .unwrap();
    let floor = game.vector(ground, "Position").y + 0.5 * game.vector(ground, "Size").y;
    assert!(game.characters.teleport(
        &mut game.world,
        axcenity_core::Vector3::new(0.0, floor, 0.0)
    ));
    let body = game
        .world
        .find_first_child(game.character(), "Body")
        .unwrap();
    let Some(Value::String(mesh)) = game.world.get(body).unwrap().property("MeshId").cloned()
    else {
        panic!("no mesh");
    };
    let feet = ["LeftFoot", "RightFoot"];
    let at = |game: &Game| feet.map(|bone| bone_world(game, body, &mesh, bone));
    game.frames(40, MoveInput::default());
    let rest = at(&game).map(|foot| foot.y - floor);
    // Moved a little forward (not far enough to let the feet go): both are
    // held behind where the standing animation has them.
    let start = at(&game);
    assert!(game.characters.teleport(
        &mut game.world,
        axcenity_core::Vector3::new(0.0, floor, -0.3)
    ));
    game.frames(1, MoveInput::default());
    let held = at(&game);
    for side in 0..2 {
        let moved = (held[side] - start[side]).length();
        assert!(moved < 0.05, "the {} foot is held ({moved:.3})", feet[side]);
    }
    game.animators.step_foot(body, Foot::Left);
    game.animators.step_foot(body, Foot::Right);
    let mut was = held;
    let mut first_done: [Option<u32>; 2] = [None; 2];
    let mut highest = [0.0f32; 2];
    for frame in 0..60u32 {
        game.frames(1, MoveInput::default());
        let now = at(&game);
        let moving = [0, 1].map(|side| {
            let d = now[side] - was[side];
            (d.x * d.x + d.z * d.z).sqrt() > 0.2 / 35.0
        });
        assert!(
            !(moving[0] && moving[1]),
            "both feet step at once at frame {frame}"
        );
        for side in 0..2 {
            highest[side] = highest[side].max(now[side].y - floor - rest[side]);
            if moving[side] {
                first_done[side].get_or_insert(frame);
            }
        }
        was = now;
    }
    let end = at(&game);
    for side in 0..2 {
        let moved = (end[side] - held[side]) * axcenity_render::glam::Vec3::new(1.0, 0.0, 1.0);
        assert!(
            moved.z < -0.2,
            "the {} foot stepped across ({:.2})",
            feet[side],
            moved.z
        );
        assert!(
            highest[side] * 35.0 < 3.5,
            "the {} foot skims the floor ({:.1} cm up)",
            feet[side],
            highest[side] * 35.0
        );
    }
    let (Some(left), Some(right)) = (first_done[0], first_done[1]) else {
        panic!("both feet step: {first_done:?}");
    };
    assert!(
        left.abs_diff(right) >= 10,
        "one after the other: {left} and {right}"
    );
}
