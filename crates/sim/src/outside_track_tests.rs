//! Toolkit P6: a keyed clip on a character's body moving a held prop and a
//! prop outside the body. A keyed `Position` on a prop hung on a socket
//! must not pull it off the hand, and a track whose target climbs out of
//! the clip's root (`../Crate`) moves that object.

use std::fs;
use std::path::{Path, PathBuf};

use axcenity_anim::{ClipFile, PropertyKeyframe, PropertyName, PropertyTrack};
use axcenity_assets::Assets;
use axcenity_core::bench::Laps;
use axcenity_core::{ClassName, Value, Vector3, World};

use crate::held_ik_tests::{child, set, world_position};
use crate::{FrameCtx, HostIo, Hosts, Schedule, Sim};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const CLIP: &str = "assets/animations/Hold.anim.json";
const FRAME: f64 = 1.0 / 60.0;

struct Host(Sim);

impl HostIo for Host {
    fn sim(&mut self) -> &mut Sim {
        &mut self.0
    }
}

/// A project folder with the humanoid model and `clip`.
fn project(name: &str, clip: &ClipFile) -> PathBuf {
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character");
    let folder = std::env::temp_dir().join(format!(
        "axcenity-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("assets/models/Humanoid")).unwrap();
    fs::create_dir_all(folder.join("assets/animations")).unwrap();
    fs::copy(samples.join(MODEL), folder.join(MODEL)).unwrap();
    fs::write(folder.join(CLIP), clip.to_json()).unwrap();
    folder
}

fn track(target: &str, property: PropertyName, values: [[f32; 3]; 2]) -> PropertyTrack {
    PropertyTrack {
        id: format!("{target}-{}", property.as_str()),
        target: target.into(),
        property,
        keys: values
            .iter()
            .enumerate()
            .map(|(index, value)| PropertyKeyframe {
                id: format!("k{index}"),
                time: index as f64,
                value: value.to_vec(),
                interp: Default::default(),
                easing: None,
                bezier: None,
            })
            .collect(),
    }
}

/// A character whose body plays `clip` (AutoPlay), holding a Pistol on its
/// right hand's socket, with a Crate beside it in the character's Model.
/// Returns the world after `frames`, and the pistol's grip, the socket and
/// the crate.
fn played(name: &str, clip: &ClipFile, frames: usize) -> (World, [axcenity_core::InstanceId; 3]) {
    let folder = project(name, clip);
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
    child(&mut world, ClassName::Animator, "Animator", body);
    let animation = child(&mut world, ClassName::Animation, "Hold", body);
    set(
        &mut world,
        animation,
        vec![
            ("Clip", Value::String(CLIP.into())),
            ("AutoPlay", Value::Bool(true)),
        ],
    );
    let socket = child(&mut world, ClassName::Attachment, "RightHandSocket", body);
    world
        .set_attribute(socket, "Bone", Some(Value::String("RightHand".into())))
        .unwrap();
    let pistol = child(&mut world, ClassName::Part, "Pistol", body);
    set(
        &mut world,
        pistol,
        vec![
            ("Size", Value::Vector3(Vector3::new(0.1, 0.3, 0.5))),
            ("Anchored", Value::Bool(true)),
            ("CanCollide", Value::Bool(false)),
        ],
    );
    let grip = child(&mut world, ClassName::Attachment, "RightHandSocket", pistol);
    let crate_part = child(&mut world, ClassName::Part, "Crate", character);
    set(
        &mut world,
        crate_part,
        vec![
            ("Position", Value::Vector3(Vector3::new(3.0, 0.5, 0.0))),
            ("Anchored", Value::Bool(true)),
        ],
    );

    let assets = Assets::new(&folder);
    let mut scripts = crate::script_runtime();
    scripts.set_assets(assets.clone());
    let mut host = Host(Sim::new(world, scripts, assets));
    let schedule = Schedule::for_host(Hosts::TEST);
    for _ in 0..frames {
        schedule.run(
            &mut FrameCtx::new(FRAME, Hosts::TEST, &mut host),
            &mut Laps::start(),
        );
    }
    let _ = fs::remove_dir_all(&folder);
    (host.0.world, [grip, socket, crate_part])
}

#[test]
fn a_keyed_position_on_a_prop_held_on_a_socket_leaves_it_on_the_hand() {
    let mut clip = ClipFile::new(1.0);
    clip.tracks.push(track(
        "Pistol",
        PropertyName::Position,
        [[5.0, 5.0, 5.0], [5.0, 6.0, 5.0]],
    ));
    let (world, [grip, socket, _]) = played("held-prop-key", &clip, 20);
    let off = world_position(&world, grip).distance(world_position(&world, socket));
    assert!(off < 1e-3, "the pistol stays on the hand: {off} off");
}

#[test]
fn a_track_that_climbs_out_of_the_body_moves_the_crate_beside_it() {
    let mut clip = ClipFile::new(1.0);
    clip.tracks.push(track(
        "../Crate",
        PropertyName::Position,
        [[3.0, 0.5, 0.0], [3.0, 2.5, 0.0]],
    ));
    let (world, [_, _, crate_part]) = played("outside-track", &clip, 31);
    let y = world_position(&world, crate_part).y;
    assert!((y - 1.5).abs() < 0.1, "half way up at 0.5 s: {y}");
}
