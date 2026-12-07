//! E2: a support hand reaching into a held Tool is on the Tool as the
//! frame draws it, while the character moves.

use std::path::Path;

use axcenity_assets::Assets;
use axcenity_core::bench::Laps;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::{FrameCtx, HostIo, Hosts, Schedule, Sim};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const STATE_MACHINE: &str = "assets/animations/Dummy/Dummy.statemachine.json";
const FRAME: f64 = 1.0 / 60.0;

struct Host(Sim);

impl HostIo for Host {
    fn sim(&mut self) -> &mut Sim {
        &mut self.0
    }
}

pub(crate) fn child(
    world: &mut World,
    class: ClassName,
    name: &str,
    parent: InstanceId,
) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

pub(crate) fn set(world: &mut World, id: InstanceId, properties: Vec<(&str, Value)>) {
    for (name, value) in properties {
        world.set_property(id, name, value).unwrap();
    }
}

/// Where a Part or Attachment is in the world.
pub(crate) fn world_position(world: &World, id: InstanceId) -> glam::Vec3 {
    let instance = world.get(id).unwrap();
    let vector = |id: InstanceId, name| {
        let v = world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_vector3)
            .unwrap();
        glam::Vec3::new(v.x, v.y, v.z)
    };
    if instance.class() == ClassName::Attachment {
        let part = instance.parent().unwrap();
        let o = vector(part, "Orientation") * (std::f32::consts::PI / 180.0);
        let turn = glam::Quat::from_euler(glam::EulerRot::YXZ, o.y, o.x, o.z);
        vector(part, "Position") + turn * vector(id, "Position")
    } else {
        vector(id, "Position")
    }
}

/// A character holding a Tool with an IKControl putting its left hand on
/// the Tool's `SupportGrip`, standing for half a second, then walking for
/// a second. Returns how far the hand's socket is from the grip after the
/// frames standing, and at most while walking.
fn support_hand_off(defer: bool) -> (f32, f32) {
    let (standing, walking, _) = support_hand_on(defer, Reach::IkControl);
    (standing, walking)
}

/// How the left hand is put on the grip.
#[derive(Clone, Copy, PartialEq)]
enum Reach {
    /// An IKControl in the Body whose Target is the Tool's Attachment.
    IkControl,
    /// The Tool's own `SupportGrip` (E1), with no IKControl.
    SupportGrip,
    /// The Tool's `SupportGrip`, turned, with `SupportGripTurns` on.
    SupportGripTurned,
}

/// Also returns how far (in degrees) the hand's socket is turned from the
/// grip's turn (a socket faces the character's way at rest, 180° round Y
/// from the model's axes).
fn support_hand_on(defer: bool, reach: Reach) -> (f32, f32, f32) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character");
    let mut world = World::new();
    let workspace = world.workspace();
    let character = child(&mut world, ClassName::Model, "Character", workspace);
    let body = child(&mut world, ClassName::MeshPart, "Body", character);
    set(
        &mut world,
        body,
        vec![
            ("MeshId", Value::String(MODEL.into())),
            ("Size", Value::Vector3(Vector3::new(2.88, 3.78, 0.69))),
            ("Position", Value::Vector3(Vector3::new(0.0, 1.89, 0.0))),
            ("Anchored", Value::Bool(true)),
        ],
    );
    let animator = child(&mut world, ClassName::Animator, "Animator", body);
    set(
        &mut world,
        animator,
        vec![("StateMachine", Value::String(STATE_MACHINE.into()))],
    );
    let socket = child(&mut world, ClassName::Attachment, "LeftHandSocket", body);
    world
        .set_attribute(socket, "Bone", Some(Value::String("LeftHand".into())))
        .unwrap();
    let inventory = child(&mut world, ClassName::Inventory, "Inventory", character);
    let tool = child(&mut world, ClassName::Tool, "Pistol", inventory);
    let handle = child(&mut world, ClassName::Part, "Handle", tool);
    set(
        &mut world,
        handle,
        vec![
            ("Size", Value::Vector3(Vector3::new(0.1, 0.3, 0.5))),
            ("CanCollide", Value::Bool(false)),
            ("Anchored", Value::Bool(true)),
        ],
    );
    // In front of the right hand, toward the left: where a support hand
    // goes on a pistol held in front of the body.
    let grip_name = match reach {
        Reach::IkControl => "SupportTarget",
        Reach::SupportGrip | Reach::SupportGripTurned => "SupportGrip",
    };
    let support = child(&mut world, ClassName::Attachment, grip_name, handle);
    set(
        &mut world,
        tool,
        vec![("HoldBlendTime", Value::Number(0.0))],
    );
    set(
        &mut world,
        support,
        vec![("Position", Value::Vector3(Vector3::new(-0.15, 0.0, 0.0)))],
    );
    if reach == Reach::SupportGripTurned {
        set(
            &mut world,
            support,
            vec![("Orientation", Value::Vector3(Vector3::new(30.0, 60.0, 0.0)))],
        );
        set(
            &mut world,
            tool,
            vec![("SupportGripTurns", Value::Bool(true))],
        );
    }
    set(
        &mut world,
        inventory,
        vec![("Equipped", Value::Instance(Some(tool)))],
    );
    let ik = (reach == Reach::IkControl).then(|| {
        let ik = child(&mut world, ClassName::IKControl, "SupportHand", body);
        set(
            &mut world,
            ik,
            vec![
                ("Type", Value::String("Position".into())),
                ("EndEffector", Value::String("LeftHand".into())),
                ("Target", Value::Instance(Some(support))),
                ("SmoothTime", Value::Number(0.0)),
            ],
        );
        ik
    });
    // Off while the grip is put where the left hand hangs.
    let reaching = |world: &mut World, on: bool| match ik {
        Some(ik) => world.set_property(ik, "Enabled", Value::Bool(on)).unwrap(),
        None => world
            .set_property(
                tool,
                "SupportHand",
                Value::Number(if on { 1.0 } else { 0.0 }),
            )
            .unwrap(),
    };

    let assets = Assets::new(&folder);
    let mut scripts = crate::script_runtime();
    scripts.set_assets(assets.clone());
    let mut host = Host(Sim::new(world, scripts, assets));
    host.0.animators.set_defer_held_ik(defer);
    let schedule = Schedule::for_host(Hosts::TEST);
    // What the frame draws: the hand's socket against the Tool's grip
    // where the Tool is now.
    let off_at = |host: &mut Host, x: f32| {
        // The body moves before the frame, as physics would move it.
        host.0
            .world
            .set_property(body, "Position", Value::Vector3(Vector3::new(x, 1.89, 0.0)))
            .unwrap();
        schedule.run(
            &mut FrameCtx::new(FRAME, Hosts::TEST, host),
            &mut Laps::start(),
        );
        let world = &host.0.world;
        world_position(world, socket).distance(world_position(world, support))
    };
    // Put the grip a little in front of where the left hand hangs, so it
    // can be reached, then turn the control on.
    reaching(&mut host.0.world, false);
    for _ in 0..5 {
        off_at(&mut host, 0.0);
    }
    let world = &mut host.0.world;
    let hangs = world_position(world, socket);
    let o = world
        .get(handle)
        .unwrap()
        .property("Orientation")
        .and_then(Value::as_vector3)
        .unwrap();
    let turn = glam::Quat::from_euler(
        glam::EulerRot::YXZ,
        o.y.to_radians(),
        o.x.to_radians(),
        o.z.to_radians(),
    );
    let local =
        turn.inverse() * (hangs + glam::Vec3::new(0.0, 0.3, 0.3) - world_position(world, handle));
    world
        .set_property(
            support,
            "Position",
            Value::Vector3(Vector3::new(local.x, local.y, local.z)),
        )
        .unwrap();
    reaching(world, true);
    let mut standing = 0.0;
    for _ in 0..30 {
        standing = off_at(&mut host, 0.0);
    }
    // Walking pace, 6 units a second along X.
    let walking = (1..=60)
        .map(|frame| off_at(&mut host, frame as f32 * 0.1))
        .fold(0.0f32, f32::max);
    let world = &host.0.world;
    let turn = world_rotation(world, socket)
        .angle_between(
            world_rotation(world, support) * glam::Quat::from_rotation_y(std::f32::consts::PI),
        )
        .to_degrees();
    (standing, walking, turn)
}

/// How an Attachment is turned in the world.
fn world_rotation(world: &World, id: InstanceId) -> glam::Quat {
    let turn = |id: InstanceId| {
        let o = world
            .get(id)
            .unwrap()
            .property("Orientation")
            .and_then(Value::as_vector3)
            .unwrap();
        glam::Quat::from_euler(
            glam::EulerRot::YXZ,
            o.y.to_radians(),
            o.x.to_radians(),
            o.z.to_radians(),
        )
    };
    let part = world.get(id).unwrap().parent().unwrap();
    turn(part) * turn(id)
}

#[test]
fn a_walking_characters_support_hand_is_on_the_held_tool_in_the_frame_it_draws() {
    let (standing, walking) = support_hand_off(true);
    assert!(standing < 0.02, "the hand reaches the grip: {standing}");
    assert!(
        walking < standing + 0.005,
        "walking it stays on the grip: {walking} against {standing} standing"
    );
}

#[test]
fn solved_before_the_tool_is_placed_the_support_hand_trails_a_frame_behind() {
    // L-POC-2, as hosts did before E2: 0.1 units a frame behind.
    let (standing, walking) = support_hand_off(false);
    assert!(
        walking > standing + 0.05,
        "a frame behind: {walking} against {standing} standing"
    );
}

#[test]
fn a_tools_support_grip_puts_the_left_hand_on_it_in_the_frame_it_draws() {
    // E1: no IKControl, only the Tool's SupportGrip.
    let (standing, walking, _) = support_hand_on(true, Reach::SupportGrip);
    assert!(standing < 0.02, "the hand reaches the grip: {standing}");
    assert!(
        walking < standing + 0.005,
        "walking it stays on the grip: {walking} against {standing} standing"
    );
}

#[test]
fn a_turned_support_grip_turns_the_left_hand_as_it_is_turned() {
    // Paul's two-handed grip: the support palm lies over the firing hand
    // where the Tool says, not however the arms' clip left it.
    let (standing, walking, turn) = support_hand_on(true, Reach::SupportGripTurned);
    assert!(standing < 0.02, "the hand reaches the grip: {standing}");
    assert!(walking < standing + 0.005, "and stays: {walking}");
    assert!(turn < 1.0, "turned as the grip is: {turn} degrees off");
    // Without SupportGripTurns the hand keeps the clip's turn.
    let (_, _, kept) = support_hand_on(true, Reach::SupportGrip);
    assert!(
        kept > 10.0,
        "the clip's turn: {kept} degrees from the grip's"
    );
}
