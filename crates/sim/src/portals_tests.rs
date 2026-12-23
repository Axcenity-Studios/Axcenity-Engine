//! Sound through doorways and windows (`portals.rs`): a floor plan door
//! lets a sound in the house round its edge when it's open and keeps it
//! back when it's shut, and the sound is heard from the door's side; a
//! part with a `SoundPortal` attribute does the same for a hand-built
//! door.

use axcenity_assets::Assets;
use axcenity_core::sound::SoundAction;
use axcenity_core::{ClassName, EnumItem, InstanceId, Material, Value, Vector2, Vector3, World};
use axcenity_procedural::Generators;

use crate::{Occlusion, hear_one_shots};

/// Outside the house, off to the side of its door: the straight way to
/// the radio crosses the front wall beside the door.
const EAR: Vector3 = Vector3::new(-2.0, 4.0, -8.0);
/// Inside, in the far corner.
const RADIO: Vector3 = Vector3::new(16.0, 4.0, 10.0);

fn assets() -> Assets {
    Assets::new(std::env::temp_dir())
}

fn enum_item(name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: name.to_owned(),
        item: item.to_owned(),
    })
}

/// A square floor plan house 20 across (from 0 to 20 on x and z), with a
/// `kind` opening 4 wide in the middle of its front wall (z 0), made.
fn house(kind: &str, properties: &[(&str, Value)]) -> (World, InstanceId) {
    let mut world = World::new();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
    let mut walls = Vec::new();
    for i in 0..4 {
        let (from, to) = (corners[i], corners[(i + 1) % 4]);
        let wall = world.create(ClassName::PlanWall).unwrap();
        world
            .set_property(wall, "Start", Value::Vector2(Vector2::new(from.0, from.1)))
            .unwrap();
        world
            .set_property(wall, "End", Value::Vector2(Vector2::new(to.0, to.1)))
            .unwrap();
        world.set_parent(wall, Some(plan)).unwrap();
        walls.push(wall);
    }
    let door = world.create(ClassName::PlanOpening).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(walls[0]))),
        ("Kind", enum_item("PlanOpeningKind", kind)),
        ("Offset", Value::Number(10.0)),
        ("Width", Value::Number(4.0)),
        ("Height", Value::Number(7.5)),
        (
            "Sill",
            Value::Number(if kind == "Window" { 2.0 } else { 0.0 }),
        ),
    ]
    .iter()
    .chain(properties)
    {
        world.set_property(door, name, value.clone()).unwrap();
    }
    world.set_parent(door, Some(plan)).unwrap();
    assert!(
        Generators::default()
            .update(&mut world, &assets())
            .is_empty()
    );
    (world, door)
}

/// A playing spatial Sound in a small loose part at `at`.
fn radio(world: &mut World, at: Vector3) -> InstanceId {
    let speaker = world.create(ClassName::Part).unwrap();
    world.set_parent(speaker, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(at)),
        ("Size", Value::Vector3(Vector3::new(1.0, 1.0, 1.0))),
        ("Anchored", Value::Bool(false)),
    ] {
        world.set_property(speaker, name, value).unwrap();
    }
    let sound = world.create(ClassName::Sound).unwrap();
    world.set_parent(sound, Some(speaker)).unwrap();
    for name in ["Spatial", "Playing"] {
        world.set_property(sound, name, Value::Bool(true)).unwrap();
    }
    sound
}

/// The walls the radio is heard through from [`EAR`], and where from,
/// with portals or without.
fn heard(world: &World, portals: bool) -> (f32, Option<Vector3>) {
    let mut world = world.clone();
    let sound = radio(&mut world, RADIO);
    let mut occlusion = Occlusion::default();
    if portals {
        occlusion.refresh_portals(&world, &assets(), |_| None);
    }
    let walls = occlusion.step(&world, &assets(), EAR)[&sound];
    (walls, occlusion.heard_from().get(&sound).copied())
}

#[test]
fn an_open_doorway_lets_the_sound_round_its_edge_and_from_its_side() {
    let (world, _) = house("Opening", &[]);
    let (straight, none) = heard(&world, false);
    assert!(straight >= 0.9, "the front wall is in the way: {straight}");
    assert_eq!(none, None);
    let (through, from) = heard(&world, true);
    assert!(
        through < straight * 0.6,
        "round through the doorway: {through} vs {straight}"
    );
    // It's heard from the doorway's way (x 10, z 0), as far as the way
    // round is long.
    let from = from.expect("heard from the doorway");
    let (dx, dz) = (from.x - EAR.x, from.z - EAR.z);
    let toward = (10.0 - EAR.x, 0.0 - EAR.z);
    let cos = (dx * toward.0 + dz * toward.1)
        / ((dx * dx + dz * dz).sqrt() * (toward.0 * toward.0 + toward.1 * toward.1).sqrt());
    assert!(cos > 0.99, "toward the door: {from:?}");
    let round = ((10.0 - EAR.x).powi(2) + 8.0f32.powi(2)).sqrt()
        + ((RADIO.x - 10.0).powi(2) + RADIO.z.powi(2)).sqrt();
    let far =
        ((from.x - EAR.x).powi(2) + (from.y - EAR.y).powi(2) + (from.z - EAR.z).powi(2)).sqrt();
    assert!((far - round).abs() < 1.0, "{far} vs {round}");
}

#[test]
fn a_shut_door_keeps_the_sound_back_and_an_open_one_lets_it_through() {
    let (shut_house, _) = house("Door", &[]);
    let (open_house, _) = house("Door", &[("IsOpen", Value::Bool(true))]);
    let (straight, _) = heard(&shut_house, false);
    let (shut, _) = heard(&shut_house, true);
    let (open, from) = heard(&open_house, true);
    assert!(open < shut, "open {open}, shut {shut}");
    assert!(open < straight * 0.6, "open {open}, straight {straight}");
    assert!(from.is_some());
    // Shut, the leaf is in the way: no better than the wall (a wooden
    // leaf is thinner, so it can be a little better, never as open).
    assert!(shut > open + 0.1, "shut {shut}, open {open}");
}

#[test]
fn a_shut_window_keeps_the_sound_back_and_an_open_casement_lets_it_through() {
    let (shut_house, _) = house("Window", &[]);
    let casement = enum_item("PlanWindowType", "Casement");
    let (open_house, _) = house(
        "Window",
        &[("WindowType", casement), ("Open", Value::Number(90.0))],
    );
    let (shut, _) = heard(&shut_house, true);
    let (open, _) = heard(&open_house, true);
    // Its glass and sashes close it.
    assert!(shut > open + 0.1, "shut {shut}, open {open}");
}

#[test]
fn a_door_swinging_open_lets_more_through_as_it_goes() {
    let (world, door) = house("Door", &[]);
    let walls_at = |openness: f32| {
        let mut world = world.clone();
        let sound = radio(&mut world, RADIO);
        let mut occlusion = Occlusion::default();
        occlusion.refresh_portals(&world, &assets(), |id| (id == door).then_some(openness));
        occlusion.step(&world, &assets(), EAR)[&sound]
    };
    let (shut, half, open) = (walls_at(0.0), walls_at(0.3), walls_at(1.0));
    assert!(shut > half && half > open, "{shut} {half} {open}");
}

#[test]
fn a_part_with_the_sound_portal_attribute_is_a_hand_built_doorway() {
    let mut world = World::new();
    // A brick wall across z 0 with a gap from x 8 to 12, and a door part
    // standing in the gap.
    let wall = |world: &mut World, x: f32, width: f32| {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Position", Value::Vector3(Vector3::new(x, 5.0, 0.0))),
            ("Size", Value::Vector3(Vector3::new(width, 10.0, 1.0))),
            ("Anchored", Value::Bool(true)),
            ("Material", Value::Material(Material::Brick)),
        ] {
            world.set_property(part, name, value).unwrap();
        }
        part
    };
    wall(&mut world, -12.0, 40.0);
    wall(&mut world, 32.0, 40.0);
    let door = wall(&mut world, 10.0, 4.0);
    world
        .set_property(door, "Material", Value::Material(Material::Wood))
        .unwrap();
    let walls_with = |open: Option<f64>| {
        let mut world = world.clone();
        if let Some(open) = open {
            world
                .set_attribute(door, crate::SOUND_PORTAL, Some(Value::Number(open)))
                .unwrap();
        }
        heard(&world, true).0
    };
    let (plain, shut, open) = (
        walls_with(None),
        walls_with(Some(0.0)),
        walls_with(Some(1.0)),
    );
    assert!(open < shut && open < plain * 0.6, "{plain} {shut} {open}");
}

#[test]
fn a_footstep_inside_is_heard_through_the_open_doorway() {
    let (world, _) = house("Opening", &[]);
    let step = || SoundAction::PlayAt {
        sound_id: "step.ogg".into(),
        position: Vector3::new(RADIO.x, 0.0, RADIO.z),
        volume: 1.0,
        speed: 1.0,
        min_distance: 8.0,
        max_distance: 100.0,
        group: None,
        walls: 0.0,
        struck: None,
        reverb: None,
    };
    let mut occlusion = Occlusion::default();
    occlusion.refresh_portals(&world, &assets(), |_| None);
    let mut straight = [step()];
    hear_one_shots(&world, &assets(), EAR, &[], &mut straight);
    let mut round = [step()];
    hear_one_shots(&world, &assets(), EAR, occlusion.portals(), &mut round);
    let (
        SoundAction::PlayAt { walls: a, .. },
        SoundAction::PlayAt {
            walls: b, position, ..
        },
    ) = (&straight[0], &round[0])
    else {
        unreachable!()
    };
    assert!(*b < *a * 0.6, "{b} vs {a}");
    // Played out along the way to the doorway (x 10, z 0).
    let (dx, dz) = (position.x - EAR.x, position.z - EAR.z);
    let toward = (10.0 - EAR.x, 0.0 - EAR.z);
    let cos = (dx * toward.0 + dz * toward.1)
        / ((dx * dx + dz * dz).sqrt() * (toward.0 * toward.0 + toward.1 * toward.1).sqrt());
    assert!(cos > 0.99, "played from the doorway's side: {position:?}");
}
