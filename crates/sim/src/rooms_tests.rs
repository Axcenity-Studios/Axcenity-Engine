//! Floor plan rooms, heard (`rooms.rs`): a room's echo comes from its real
//! size and surfaces, an open door or window shortens it, the listener in
//! a room hears its echo, and a sound in another room brings that room's
//! echo with it.

use axcenity_assets::Assets;
use axcenity_core::sound::SoundAction;
use axcenity_core::{ClassName, EnumItem, InstanceId, Material, Value, Vector2, Vector3, World};
use axcenity_procedural::Generators;

use crate::rooms::{PlanRooms, eyring};
use crate::{Acoustics, Portals};

fn assets() -> Assets {
    Assets::new(std::env::temp_dir())
}

fn enum_item(name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: name.to_owned(),
        item: item.to_owned(),
    })
}

fn wall(world: &mut World, plan: InstanceId, from: (f32, f32), to: (f32, f32)) -> InstanceId {
    let wall = world.create(ClassName::PlanWall).unwrap();
    world
        .set_property(wall, "Start", Value::Vector2(Vector2::new(from.0, from.1)))
        .unwrap();
    world
        .set_property(wall, "End", Value::Vector2(Vector2::new(to.0, to.1)))
        .unwrap();
    world.set_parent(wall, Some(plan)).unwrap();
    wall
}

/// A square floor plan house `side` across (from 0 on x and z) with walls
/// of `material`, a door 4 wide in its front wall (z 0) 5 from its corner,
/// and, with `split`, a wall across it at x 10 (two rooms, the door in
/// the first). Gives the world, the plan and the door.
fn house(side: f32, material: Material, split: bool) -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let service = world.sound_service();
    world
        .set_property(service, "AutoReverb", Value::Bool(true))
        .unwrap();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    world
        .set_property(plan, "WallMaterial", Value::Material(material))
        .unwrap();
    let corners = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)];
    let walls: Vec<InstanceId> = (0..4)
        .map(|i| wall(&mut world, plan, corners[i], corners[(i + 1) % 4]))
        .collect();
    if split {
        wall(&mut world, plan, (10.0, 0.0), (10.0, side));
    }
    let door = world.create(ClassName::PlanOpening).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(walls[0]))),
        ("Kind", enum_item("PlanOpeningKind", "Door")),
        ("Offset", Value::Number(5.0)),
        ("Width", Value::Number(4.0)),
        ("Height", Value::Number(7.5)),
    ] {
        world.set_property(door, name, value).unwrap();
    }
    world.set_parent(door, Some(plan)).unwrap();
    assert!(
        Generators::default()
            .update(&mut world, &assets())
            .is_empty()
    );
    (world, plan, door)
}

/// The rooms, with the door `open` (0 to 1).
fn rooms(world: &World, open: f32) -> PlanRooms {
    let mut portals = Portals::default();
    portals.refresh(world, &assets(), |_| Some(open));
    let mut rooms = PlanRooms::default();
    rooms.refresh(world, &assets(), portals.list());
    rooms
}

#[test]
fn eyring_is_sabine_for_a_live_room_and_shorter_for_a_dead_one() {
    // 100 m³, 130 m² of surfaces.
    let live = eyring(100.0, 130.0, 0.05);
    let sabine = 0.161 * 100.0 / (130.0 * 0.05);
    assert!((live - sabine).abs() / sabine < 0.03, "{live} vs {sabine}");
    let dead = eyring(100.0, 130.0, 0.6);
    assert!(dead < 0.161 * 100.0 / (130.0 * 0.6), "{dead}");
}

#[test]
fn a_plan_room_rings_by_its_real_size_and_walls() {
    let (world, plan, _) = house(20.0, Material::Concrete, false);
    let small = rooms(&world, 0.0);
    let [room] = small.list() else {
        panic!("one room: {:?}", small.list());
    };
    assert_eq!(room.plan, plan);
    // 20 units across within the walls' middles (7 m), 10 high (3.5 m),
    // brought in by half a wall.
    let expected = 19.0 * 19.0 * 10.0 * 0.35f32.powi(3);
    assert!(
        (room.volume - expected).abs() / expected < 0.05,
        "{} m³ vs {expected}",
        room.volume
    );
    // A bare concrete room with a wooden floor rings for a second or so.
    assert!(
        room.decay > 0.8 && room.decay < 3.0,
        "{} s, {}",
        room.decay,
        room.absorption
    );
    assert!(room.contains(Vector3::new(10.0, 4.0, 10.0)));
    assert!(!room.contains(Vector3::new(30.0, 4.0, 10.0)));
    assert!(!room.contains(Vector3::new(10.0, 40.0, 10.0)));

    let (world, ..) = house(40.0, Material::Concrete, false);
    let big = rooms(&world, 0.0).list()[0].decay;
    let (world, ..) = house(20.0, Material::Fabric, false);
    let soft = rooms(&world, 0.0).list()[0].decay;
    assert!(big > room.decay * 1.3, "{big} vs {}", room.decay);
    assert!(soft < room.decay * 0.4, "{soft} vs {}", room.decay);
}

#[test]
fn an_open_door_lets_the_echo_out() {
    let (world, _, _) = house(20.0, Material::Concrete, false);
    let shut = rooms(&world, 0.0).list()[0].clone();
    let open = rooms(&world, 1.0).list()[0].clone();
    assert!(open.absorption > shut.absorption, "{open:?} vs {shut:?}");
    assert!(open.decay < shut.decay, "{} vs {}", open.decay, shut.decay);
    // The same rooms, refreshed again with the door swung shut, ring
    // as before.
    let mut portals = Portals::default();
    portals.refresh(&world, &assets(), |_| Some(1.0));
    let mut kept = PlanRooms::default();
    kept.refresh(&world, &assets(), portals.list());
    portals.refresh(&world, &assets(), |_| Some(0.0));
    kept.refresh(&world, &assets(), portals.list());
    assert!((kept.list()[0].decay - shut.decay).abs() < 1e-9);
}

#[test]
fn the_listener_in_a_plan_room_hears_its_echo_under_a_ceiling() {
    let (mut world, _, _) = house(20.0, Material::Concrete, false);
    let ear = Vector3::new(14.0, 4.0, 14.0);
    let mut acoustics = Acoustics::default();
    acoustics.refresh_rooms(&world, &assets(), &[]);
    // No roof yet: the sky overhead ends it.
    assert_eq!(acoustics.step(&world, &assets(), ear).room, None);
    // A ceiling over it.
    let ceiling = world.create(ClassName::Part).unwrap();
    world.set_parent(ceiling, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(10.0, 10.5, 10.0))),
        ("Size", Value::Vector3(Vector3::new(22.0, 1.0, 22.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(ceiling, name, value).unwrap();
    }
    let mut acoustics = Acoustics::default();
    acoustics.refresh_rooms(&world, &assets(), &[]);
    let heard = acoustics
        .step(&world, &assets(), ear)
        .room
        .expect("a ceiling closes it");
    let room = &acoustics.rooms().list()[0];
    assert_eq!(heard.reverb, room.reverb);
    assert!((heard.blend - 1.0).abs() < 1e-9);
}

#[test]
fn a_sound_in_another_room_brings_its_echo() {
    let (mut world, ..) = house(20.0, Material::Concrete, true);
    let rooms = rooms(&world, 0.0);
    assert_eq!(rooms.list().len(), 2, "{:?}", rooms.list());
    let (first, second) = (Vector3::new(5.0, 4.0, 10.0), Vector3::new(15.0, 4.0, 10.0));
    let theirs = rooms.at(second).unwrap().reverb;
    // A radio in the second room.
    let speaker = world.create(ClassName::Part).unwrap();
    world.set_parent(speaker, Some(world.workspace())).unwrap();
    world
        .set_property(speaker, "Position", Value::Vector3(second))
        .unwrap();
    let sound = world.create(ClassName::Sound).unwrap();
    world.set_parent(sound, Some(speaker)).unwrap();
    for name in ["Spatial", "Playing"] {
        world.set_property(sound, name, Value::Bool(true)).unwrap();
    }
    assert_eq!(
        rooms.sounds_elsewhere(&world, first).get(&sound),
        Some(&theirs)
    );
    assert!(rooms.sounds_elsewhere(&world, second).is_empty());

    // A step in the second room, heard from the first, then from in it.
    let step = || SoundAction::PlayAt {
        sound_id: "step".to_owned(),
        position: Vector3::new(15.0, 0.0, 10.0),
        volume: 1.0,
        speed: 1.0,
        min_distance: 8.0,
        max_distance: 100.0,
        group: None,
        walls: 0.0,
        struck: None,
        reverb: None,
    };
    let reverb_of = |action: &SoundAction| match action {
        SoundAction::PlayAt { reverb, .. } => *reverb,
        _ => unreachable!(),
    };
    let mut actions = [step()];
    rooms.ring_one_shots(first, &mut actions);
    assert_eq!(reverb_of(&actions[0]), Some(theirs));
    let mut actions = [step()];
    rooms.ring_one_shots(second, &mut actions);
    assert_eq!(reverb_of(&actions[0]), None);
}
