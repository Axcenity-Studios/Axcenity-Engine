//! A Sound's level at a place (`hearing.rs`): quieter farther off, behind
//! a wall and out of earshot, and round through an open doorway.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Material, Value, Vector3, World};

use crate::{Hearing, SILENT_DB};

fn assets() -> Assets {
    Assets::new(std::env::temp_dir())
}

fn part(world: &mut World, at: Vector3, size: Vector3, anchored: bool) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(at)),
        ("Size", Value::Vector3(size)),
        ("Anchored", Value::Bool(anchored)),
        ("Material", Value::Material(Material::Concrete)),
    ] {
        world.set_property(part, name, value).unwrap();
    }
    part
}

#[test]
fn a_sound_is_quieter_farther_off_behind_a_wall_and_silent_out_of_earshot() {
    let mut world = World::new();
    let speaker = part(
        &mut world,
        Vector3::new(0.0, 4.0, 0.0),
        Vector3::new(1.0, 1.0, 1.0),
        false,
    );
    let sound = world.create(ClassName::Sound).unwrap();
    world.set_parent(sound, Some(speaker)).unwrap();
    let mut hearing = Hearing::default();
    let mut at = |world: &World, x: f32| {
        hearing
            .level_at(world, &assets(), &[], sound, Vector3::new(x, 4.0, 0.0))
            .0
    };
    // Inverse roll-off from 10 units: full within, -6 dB at 20, -12 at 40.
    assert!(at(&world, 5.0).abs() < 0.01);
    assert!(
        (at(&world, 20.0) + 6.02).abs() < 0.1,
        "{}",
        at(&world, 20.0)
    );
    assert!((at(&world, 40.0) + 12.04).abs() < 0.1);
    assert_eq!(at(&world, 200.0), SILENT_DB);
    // A concrete wall a unit thick between, at x 10.
    let open = at(&world, 20.0);
    part(
        &mut world,
        Vector3::new(10.0, 4.0, 0.0),
        Vector3::new(1.0, 20.0, 20.0),
        true,
    );
    let behind = at(&world, 20.0);
    assert!(behind < open - 6.0, "{behind} vs {open}");
    // Half the Volume is 6 dB down.
    world
        .set_property(sound, "Volume", Value::Number(0.5))
        .unwrap();
    assert!((at(&world, 5.0) + 6.02).abs() < 0.1);
}
