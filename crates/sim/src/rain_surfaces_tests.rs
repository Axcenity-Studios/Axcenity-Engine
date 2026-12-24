//! What the rain round the listener falls on (`rain_surfaces.rs`, Paul
//! 2026-12-24: rain on metal or glass should sound different).

use axcenity_assets::Assets;
use axcenity_core::sound::rain::{RainMix, RainSurface};
use axcenity_core::{ClassName, Material, Value, Vector3, World};

use crate::RainSurfaces;

fn assets() -> Assets {
    Assets::new(std::env::temp_dir())
}

/// An anchored slab of `material`, `size` big, centred at `at`.
fn slab(world: &mut World, material: Material, at: Vector3, size: Vector3) {
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(at)),
        ("Size", Value::Vector3(size)),
        ("Anchored", Value::Bool(true)),
        ("Material", Value::Material(material)),
    ] {
        world.set_property(part, name, value).unwrap();
    }
}

fn heard(world: &World, ear: Vector3) -> RainMix {
    RainSurfaces::default().step(world, &assets(), ear)
}

#[test]
fn rain_is_heard_on_what_lies_round_the_listener() {
    let ear = Vector3::new(0.0, 4.0, 0.0);
    let ground = Vector3::new(200.0, 1.0, 200.0);
    let floor = Vector3::new(0.0, -0.5, 0.0);

    // A concrete yard: hard ground.
    let mut world = World::new();
    slab(&mut world, Material::Concrete, floor, ground);
    let yard = heard(&world, ear);
    assert!(yard.share(RainSurface::Hard) > 0.99, "{yard:?}");

    // Grass: soft. A glass roof (a greenhouse) overhead counts most.
    let mut world = World::new();
    slab(&mut world, Material::Fabric, floor, ground);
    let lawn = heard(&world, ear);
    assert!(lawn.share(RainSurface::Soft) > 0.99, "{lawn:?}");
    slab(
        &mut world,
        Material::Glass,
        Vector3::new(0.0, 8.0, 0.0),
        Vector3::new(4.0, 0.2, 4.0),
    );
    let greenhouse = heard(&world, ear);
    assert!(
        greenhouse.share(RainSurface::Glass) > 0.4,
        "the roof over the head: {greenhouse:?}"
    );

    // Half the yard under a tin roof off to one side: some metal, and more
    // the nearer it is.
    let mut world = World::new();
    slab(&mut world, Material::Concrete, floor, ground);
    slab(
        &mut world,
        Material::Metal,
        Vector3::new(10.0, 6.0, 0.0),
        Vector3::new(12.0, 0.2, 30.0),
    );
    let beside = heard(&world, ear);
    let near = heard(&world, Vector3::new(3.0, 4.0, 0.0));
    assert!(
        beside.share(RainSurface::Metal) > 0.1 && beside.share(RainSurface::Hard) > 0.3,
        "{beside:?}"
    );
    assert!(
        near.share(RainSurface::Metal) > beside.share(RainSurface::Metal),
        "{near:?} vs {beside:?}"
    );

    // A pool: water lying over the floor.
    let mut world = World::new();
    slab(&mut world, Material::Concrete, floor, ground);
    let water = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(water, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Vector3::new(100.0, 2.0, 100.0)),
        ("Position", Vector3::new(0.0, 1.0, 0.0)),
    ] {
        world
            .set_property(water, name, Value::Vector3(value))
            .unwrap();
    }
    let pool = heard(&world, ear);
    assert!(pool.share(RainSurface::Water) > 0.99, "{pool:?}");
}

#[test]
fn a_few_rays_a_frame_after_the_first() {
    let mut world = World::new();
    slab(
        &mut world,
        Material::Wood,
        Vector3::new(0.0, -0.5, 0.0),
        Vector3::new(50.0, 1.0, 50.0),
    );
    let mut surfaces = RainSurfaces::default();
    let deck = surfaces.step(&world, &assets(), Vector3::new(0.0, 4.0, 0.0));
    assert_eq!(surfaces.rays(), crate::rain_surfaces::SAMPLES);
    assert!(deck.share(RainSurface::Wood) > 0.99, "{deck:?}");
    surfaces.step(&world, &assets(), Vector3::new(0.0, 4.0, 0.0));
    assert_eq!(surfaces.rays(), crate::rain_surfaces::RAYS_PER_FRAME);
}

/// Paul (2026-12-24): rain on glass "could work on interior windows".
/// Under a roof, a window with the rain on its far side is heard; a wall,
/// or a pane into another roofed room, isn't.
#[test]
fn under_a_roof_the_rain_on_its_windows_is_heard() {
    let ear = Vector3::new(0.0, 2.0, 0.0);
    // A small wooden room, 8 across, its east side `east`.
    let room = |east: Material, roofed_beyond: bool| {
        let mut world = World::new();
        let floor = Vector3::new(0.0, -0.5, 0.0);
        slab(
            &mut world,
            Material::Concrete,
            floor,
            Vector3::new(200.0, 1.0, 200.0),
        );
        slab(
            &mut world,
            Material::Wood,
            Vector3::new(0.0, 4.2, 0.0),
            Vector3::new(8.4, 0.2, 8.4),
        );
        slab(
            &mut world,
            Material::Brick,
            Vector3::new(-4.1, 2.0, 0.0),
            Vector3::new(0.2, 4.0, 8.0),
        );
        for z in [-4.1, 4.1] {
            slab(
                &mut world,
                Material::Brick,
                Vector3::new(0.0, 2.0, z),
                Vector3::new(8.0, 4.0, 0.2),
            );
        }
        slab(
            &mut world,
            east,
            Vector3::new(4.1, 2.0, 0.0),
            Vector3::new(0.2, 4.0, 8.0),
        );
        if roofed_beyond {
            slab(
                &mut world,
                Material::Wood,
                Vector3::new(9.0, 4.2, 0.0),
                Vector3::new(10.0, 0.2, 10.0),
            );
        }
        let mut surfaces = RainSurfaces::default();
        let mut mix = RainMix::default();
        for _ in 0..crate::rain_surfaces::WINDOWS {
            mix = surfaces.step(&world, &assets(), ear);
        }
        mix
    };
    let window = room(Material::Glass, false);
    assert!(window.share(RainSurface::Glass) > 0.1, "{window:?}");
    let wall = room(Material::Brick, false);
    assert_eq!(wall.share(RainSurface::Glass), 0.0, "{wall:?}");
    let next_room = room(Material::Glass, true);
    assert_eq!(next_room.share(RainSurface::Glass), 0.0, "{next_room:?}");
}
