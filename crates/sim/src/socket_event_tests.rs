//! Weapons POC E3 re-test: a part a script hangs on a character's socket
//! when it hears an animation event (a magazine taken into the hand at a
//! reload's clip event) is on the socket in the frame that fired it.

use std::path::Path;

use axcenity_assets::Assets;
use axcenity_core::bench::Laps;
use axcenity_core::{ClassName, Value, Vector3, World};

use crate::held_ik_tests::{child, set, world_position};
use crate::{FrameCtx, HostIo, Hosts, Schedule, Sim};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const STATE_MACHINE: &str = "assets/animations/Dummy/Dummy.statemachine.json";
const CLIP: &str = "assets/animations/Dummy/Idle.anim.json";
const FRAME: f64 = 1.0 / 60.0;

struct Host(Sim);

impl HostIo for Host {
    fn sim(&mut self) -> &mut Sim {
        &mut self.0
    }
}

/// How far the magazine's grip is from the hand's socket after the frame
/// whose animation event made a script hang it there. Before the sockets
/// were placed again after the handlers, it stayed where it waited (10
/// units off) for that frame.
fn magazine_off() -> f32 {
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
    let reload = child(&mut world, ClassName::Animation, "Reload", body);
    set(
        &mut world,
        reload,
        vec![("Clip", Value::String(CLIP.into()))],
    );
    // The magazine waits far from the hand, with its grip named after the
    // socket, as an accessory's is.
    let magazine = child(&mut world, ClassName::Part, "Magazine", workspace);
    set(
        &mut world,
        magazine,
        vec![
            ("Size", Value::Vector3(Vector3::new(0.1, 0.4, 0.1))),
            ("Position", Value::Vector3(Vector3::new(10.0, 1.0, 0.0))),
            ("Anchored", Value::Bool(true)),
            ("CanCollide", Value::Bool(false)),
        ],
    );
    let grip = child(
        &mut world,
        ClassName::Attachment,
        "LeftHandSocket",
        magazine,
    );
    set(
        &mut world,
        grip,
        vec![("Position", Value::Vector3(Vector3::new(0.0, -0.15, 0.0)))],
    );

    let assets = Assets::new(&folder);
    let mut scripts = crate::script_runtime();
    scripts.set_assets(assets.clone());
    let mut host = Host(Sim::new(world, scripts, assets));
    let schedule = Schedule::for_host(Hosts::TEST);
    let run = |host: &mut Host| {
        schedule.run(
            &mut FrameCtx::new(FRAME, Hosts::TEST, host),
            &mut Laps::start(),
        );
    };
    for _ in 0..5 {
        run(&mut host);
    }
    // A track that stops at once: its `Stopped` is heard in the next
    // frame's animation step, and the handler takes the magazine into
    // the hand.
    let script = host.0.world.create(ClassName::Script).unwrap();
    let service = host.0.world.server_script_service();
    host.0.world.set_parent(script, Some(service)).unwrap();
    let source = r#"
        local body = workspace.Character.Body
        local track = body.Animator:LoadAnimation(body.Reload)
        track.Stopped:Connect(function()
            workspace.Magazine.Parent = body
        end)
        track:Play(0)
        track:Stop(0)
    "#;
    let Sim { scripts, world, .. } = &mut host.0;
    scripts.start_script(world, script, "scripts/reload.server.lua", source);
    for _ in 0..30 {
        run(&mut host);
        let world = &host.0.world;
        if world.get(magazine).unwrap().parent() == Some(body) {
            return world_position(world, grip).distance(world_position(world, socket));
        }
    }
    panic!("the handler never ran");
}

#[test]
fn a_part_hung_on_a_socket_at_an_animation_event_is_there_that_frame() {
    let off = magazine_off();
    assert!(off < 1e-3, "on the hand in the event's frame: {off}");
}
