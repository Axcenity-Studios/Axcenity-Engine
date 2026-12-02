//! Advanced physics AP2e: the Movement Playground sample does what it
//! says. Each lane's runner (a controller with no input, walking its
//! `MoveDirection`) shows its preset: Classic up a ladder onto the loft,
//! Shooter onto the box, Realistic over the thin wall, Arcade pushing the
//! crates across the ice, Platformer sliding down the steep slope while
//! Classic stands stuck on it; and standing on a pad gives the player's
//! character that preset.

use axcenity_core::{Value, Vector3};

use super::tests::start_example_in;
use super::*;

const FRAME: f32 = 1.0 / 60.0;

fn at(world: &World, model: &str) -> Vector3 {
    let model = world
        .find_first_child(world.workspace(), model)
        .unwrap_or_else(|| panic!("no {model}"));
    let body = world.find_first_child(model, "Body").unwrap();
    world
        .get(body)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

fn part_at(world: &World, name: &str) -> Vector3 {
    let id = world.find_first_child(world.workspace(), name).unwrap();
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

/// The host's frame order: characters, scripts, the kinematic hold,
/// physics, then touches and Heartbeat.
fn run(
    world: &mut World,
    scripts: &mut ScriptRuntime,
    characters: &mut Controllers,
    physics: &mut Physics,
    seconds: f32,
) {
    let assets = Assets::default();
    for _ in 0..(seconds / FRAME).round() as usize {
        characters.step(world, &assets, MoveInput::default(), FRAME);
        scripts.step(world, f64::from(FRAME));
        characters.keep_kinematic(world);
        physics.step(world, f64::from(FRAME));
        let touches = physics.take_touches();
        scripts.fire_touched(world, &touches);
        scripts.heartbeat(world, f64::from(FRAME));
        for line in scripts.take_output() {
            assert!(line.kind != OutputKind::Error, "{}", line.text);
        }
    }
}

#[test]
fn the_movement_playgrounds_runners_show_their_presets_and_a_pad_changes_the_players() {
    let (mut world, mut scripts, _folder) = start_example_in("movement");
    let mut characters = Controllers::default();
    let mut physics = Physics::new();
    let crates_start = part_at(&world, "Crate2").z;
    run(&mut world, &mut scripts, &mut characters, &mut physics, 8.0);

    // Up the ladder and along the loft (its top is at 12) to the wall.
    let ladder = at(&world, "LadderRunner");
    assert!((ladder.y - 2.5 - 12.0).abs() < 0.05, "{ladder:?}");
    assert!(ladder.z < -30.0, "{ladder:?}");
    // Onto the box 3.5 high.
    let mantle = at(&world, "MantleRunner");
    assert!((mantle.y - 2.5 - 3.5).abs() < 0.05, "{mantle:?}");
    assert!(mantle.z < -30.0, "{mantle:?}");
    // Over the thin wall and on to the far wall.
    let vault = at(&world, "VaultRunner");
    assert!((vault.y - 2.5).abs() < 0.05, "{vault:?}");
    assert!(vault.z < -30.0, "{vault:?}");
    // The crates went ahead of the push.
    let pushed = crates_start - part_at(&world, "Crate2").z;
    assert!(pushed > 10.0, "the crate went {pushed}");
    // Standing on the steep slope, the Platformer slid down it to the
    // floor at its foot (z = 1.6); the Classic one stands where it was.
    let slid = at(&world, "SlideRunner");
    assert!((slid.y - 2.5).abs() < 0.05, "{slid:?}");
    assert!(slid.z < 1.6 && slid.z > -3.0, "{slid:?}");
    let stuck = at(&world, "StuckRunner");
    assert!(stuck.y > 8.0 && (stuck.z - 6.0).abs() < 0.05, "{stuck:?}");

    // The player's character steps onto the Platformer pad.
    let character = world
        .find_first_child(world.workspace(), "Character")
        .unwrap();
    let controller = world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    let body = world.find_first_child(character, "Body").unwrap();
    let pad = part_at(&world, "PadPlatformer");
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(pad.x, 0.4 + 2.5, pad.z)),
        )
        .unwrap();
    run(&mut world, &mut scripts, &mut characters, &mut physics, 0.2);
    let preset = world.get(controller).unwrap();
    assert_eq!(
        preset.property("MovementPreset"),
        Some(&Value::String("Platformer".into()))
    );
    assert_eq!(preset.property("MaxJumps"), Some(&Value::Number(2.0)));
}
