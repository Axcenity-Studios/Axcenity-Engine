//! The dedicated server moves NPCs (engineering audit EA05-01): Humanoid
//! `MoveTo`, NavigationAgents and their behavior trees work in a game it
//! hosts, as they do in Play, with no player joined.

use std::path::Path;

use axcenity_core::{ClassName, InstanceId, Value, Vector3};

use super::*;

const FRAME: f64 = 1.0 / 60.0;

/// A server for `world` with `scripts` started, offline: what `main`
/// builds, without the network's socket.
fn server(world: World, scripts: ScriptRuntime, assets: Assets) -> Server {
    Server {
        sim: Sim::new(world, scripts, assets),
        network: Network::new(GameInfo {
            name: "Test".to_owned(),
            version: "1".to_owned(),
        }),
        evidence: None,
        about: crate::exchange::About {
            source: "Test (an unsecured server)".to_owned(),
            game: "Test".to_owned(),
            content: None,
            signature: None,
        },
        imports: std::sync::mpsc::channel(),
        room: None,
    }
}

fn frames(server: &mut Server, count: usize) {
    let schedule = Schedule::for_host(Hosts::SERVER);
    for _ in 0..count {
        let mut laps = Laps::start();
        schedule.run(&mut FrameCtx::new(FRAME, Hosts::SERVER, server), &mut laps);
    }
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

fn make(
    world: &mut World,
    class: ClassName,
    name: &str,
    parent: InstanceId,
    properties: &[(&str, Value)],
) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    for (property, value) in properties {
        world.set_property(id, property, value.clone()).unwrap();
    }
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn v(x: f32, y: f32, z: f32) -> Value {
    Value::Vector3(Vector3::new(x, y, z))
}

/// A server Script's `MoveTo` walks an NPC there and fires
/// `MoveToFinished(true)`, with nobody joined.
#[test]
fn a_humanoid_walks_its_move_to_on_the_server() {
    let mut world = World::new();
    let workspace = world.workspace();
    make(
        &mut world,
        ClassName::Part,
        "Floor",
        workspace,
        &[
            ("Size", v(60.0, 1.0, 60.0)),
            ("Position", v(0.0, -0.5, 0.0)),
            ("Anchored", Value::Bool(true)),
        ],
    );
    let npc = make(&mut world, ClassName::Model, "NPC", workspace, &[]);
    let body = make(
        &mut world,
        ClassName::Part,
        "Body",
        npc,
        &[("Size", v(2.0, 5.0, 1.0)), ("Position", v(0.0, 2.5, 10.0))],
    );
    make(
        &mut world,
        ClassName::ThirdPersonController,
        "ThirdPersonController",
        npc,
        &[],
    );
    make(&mut world, ClassName::Humanoid, "Humanoid", npc, &[]);
    let service = world.server_script_service();
    let script = make(&mut world, ClassName::Script, "Walk", service, &[]);
    let mut scripts = axcenity_sim::script_runtime();
    scripts.set_dedicated();
    scripts.start_script(
        &mut world,
        script,
        "scripts/walk.server.lua",
        r#"local humanoid = workspace.NPC.Humanoid
        humanoid.MoveToFinished:Connect(function(reached)
            if reached then workspace.NPC.Name = "Arrived" end
        end)
        humanoid:MoveTo(Vector3.new(0, 0, -10))"#,
    );
    let mut server = server(world, scripts, Assets::default());
    let start = position(&server.sim.world, body);
    let mut frames_run = 0;
    while server
        .sim
        .world
        .find_first_child(workspace, "Arrived")
        .is_none()
        && frames_run < 600
    {
        frames(&mut server, 1);
        frames_run += 1;
    }
    let at = position(&server.sim.world, body);
    assert!(
        server
            .sim
            .world
            .find_first_child(workspace, "Arrived")
            .is_some(),
        "MoveToFinished(true) never fired; the NPC went from {start:?} to {at:?}"
    );
    assert!(
        at.x.hypot(at.z + 10.0) <= 0.6,
        "it stands at the point: {at:?}"
    );
}

/// The behavior sample's Guard patrols on its behavior tree, on the server.
#[test]
fn the_behavior_samples_guard_patrols_on_the_server() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/behavior");
    let project = axcenity_project::load(&folder).unwrap();
    let mut world = project.world;
    let assets = Assets::new(&project.folder);
    let mut scripts = axcenity_sim::script_runtime();
    scripts.set_dedicated();
    scripts.set_assets(assets.clone());
    for script in &project.scripts {
        if world.get(script.instance).map(|i| i.class()) != Some(ClassName::LocalScript) {
            scripts.start_script(&mut world, script.instance, &script.path, &script.source);
        }
    }
    let workspace = world.workspace();
    let guard = world.find_first_child(workspace, "Guard").unwrap();
    let body = world.find_first_child(guard, "Body").unwrap();
    let character = world.find_first_child(workspace, "Character").unwrap();
    let standing = world.find_first_child(character, "Body").unwrap();
    let mut server = server(world, scripts, assets);
    let start = position(&server.sim.world, body);
    let still = position(&server.sim.world, standing);
    // Five seconds of game time.
    frames(&mut server, 300);
    let now = position(&server.sim.world, body);
    let moved = (now.x - start.x).hypot(now.z - start.z);
    assert!(
        moved > 5.0,
        "the Guard moved {moved} units in 5 s on the server, from {start:?} to {now:?}"
    );
    // The player's character waits for its player: nothing moves it here.
    let now = position(&server.sim.world, standing);
    assert!(
        (now.x - still.x).abs() < 1e-3 && (now.z - still.z).abs() < 1e-3,
        "{still:?} to {now:?}"
    );
}
