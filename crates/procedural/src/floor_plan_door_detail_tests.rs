//! What's by a door outside (`PorchLight`, `Doorbell`, `HouseNumber`,
//! `Mailbox`, `FixtureColor`; `floor_plan/door_details.rs`).

use axcenity_core::{ClassName, Color3, EnumItem, Value};
use glam::{Vec2, Vec3};

use crate::building::{Block, Look};
use crate::floor_plan::{door_lights, opening_blocks};
use crate::floor_plan_shaped_tests::{house, read};
use crate::floor_plan_tests::assets;

/// Units in a metre.
const M: f32 = 1.0 / 0.35;

fn item(enum_name: &str, name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: name.to_owned(),
    })
}

fn light(name: &str) -> Value {
    item("PlanPorchLight", name)
}

fn bell(name: &str) -> Value {
    item("PlanDoorbell", name)
}

/// Everything by a door of the test house (in its first wall at z 0, 1
/// thick, outside towards -Z; the door 2.95 wide and 6 tall, its middle
/// 10 along), set as `properties` say: its blocks and its lights.
fn by_door_of(
    kind: &str,
    properties: &[(&str, Value)],
) -> (Vec<Block>, Vec<crate::floor_plan::DoorLight>) {
    let mut all = vec![
        ("Width", Value::Number(2.95)),
        ("Height", Value::Number(6.0)),
        ("Sill", Value::Number(0.0)),
    ];
    all.extend(properties.iter().cloned());
    let (world, plan, id) = house(kind, &all);
    let (p, layout) = read(&world, plan);
    let opening = p.openings.iter().find(|o| o.id == id).unwrap();
    let blocks = opening_blocks(&p, &layout, opening)
        .into_iter()
        .filter(|b| is_detail(b.name))
        .collect();
    (blocks, door_lights(&p, &layout, opening))
}

fn by_door(properties: &[(&str, Value)]) -> Vec<Block> {
    by_door_of("Door", properties).0
}

fn is_detail(name: &str) -> bool {
    ["Lantern", "WallLight", "Doorbell", "HouseNumber", "Mailbox"]
        .iter()
        .any(|start| name.starts_with(start))
}

/// Every corner of `block`, where it is.
fn corners(block: &Block) -> Vec<Vec3> {
    match &block.look {
        Look::Swept(swept) => swept
            .body
            .positions
            .iter()
            .map(|&p| block.center + block.rotation * Vec3::from(p))
            .collect(),
        _ => {
            let h = block.size / 2.0;
            [-1.0, 1.0]
                .into_iter()
                .flat_map(|x| [-1.0, 1.0].into_iter().map(move |y| (x, y)))
                .flat_map(|(x, y)| [-1.0, 1.0].into_iter().map(move |z| Vec3::new(x, y, z)))
                .map(|s| block.center + block.rotation * (h * s))
                .collect()
        }
    }
}

/// The box round the blocks named starting `name`: its low and high
/// corners.
fn span(blocks: &[Block], name: &str) -> (Vec3, Vec3) {
    let points: Vec<Vec3> = blocks
        .iter()
        .filter(|b| b.name.starts_with(name))
        .flat_map(corners)
        .collect();
    assert!(!points.is_empty(), "no {name}");
    points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p), high.max(p)),
    )
}

fn everything() -> Vec<(&'static str, Value)> {
    vec![
        ("PorchLight", light("Lanterns")),
        ("Doorbell", bell("Button")),
        ("HouseNumber", Value::String("1428".to_owned())),
        ("Mailbox", Value::Bool(true)),
    ]
}

#[test]
fn nothing_is_by_a_door_until_asked_for_nor_by_a_window() {
    assert!(by_door(&[]).is_empty());
    let (blocks, lights) = by_door_of("Window", &everything());
    assert!(blocks.is_empty() && lights.is_empty());
    // A house number of no figures draws nothing.
    assert!(by_door(&[("HouseNumber", Value::String("-".to_owned()))]).is_empty());
}

#[test]
fn every_piece_is_on_the_outside_face_beside_the_casing() {
    for light_name in ["Lanterns", "Cylinders"] {
        for bell_name in ["Button", "Video"] {
            let mut properties = everything();
            properties[0].1 = light(light_name);
            properties[1].1 = bell(bell_name);
            let blocks = by_door(&properties);
            for name in ["Doorbell", "HouseNumber", "Mailbox"] {
                span(&blocks, name);
            }
            for block in &blocks {
                for p in corners(block) {
                    assert!(p.is_finite(), "{}", block.name);
                    // Out of the wall's outside face (z -0.5), never in it.
                    assert!(p.z <= -0.5 + 1e-3, "{} in the wall: {p}", block.name);
                    assert!(p.z >= -0.5 - 0.3 * M, "{} far out: {p}", block.name);
                    // Clear of the door (8.525 to 11.475) and its casing.
                    assert!(p.x < 8.4 || p.x > 11.6, "{} over the door: {p}", block.name);
                    assert!(p.y >= 0.6 * M && p.y < 6.0, "{}: {p}", block.name);
                }
            }
        }
    }
}

#[test]
fn the_bell_and_a_lone_light_go_on_the_lock_side_the_number_and_mailbox_across() {
    // Hinged on the left (seen from outside), it opens from the right:
    // seen from outside (looking towards +Z), right is -X.
    let mut properties = everything();
    properties[0].1 = light("Lantern");
    for (hinge, lock_low_x) in [("Left", true), ("Right", false)] {
        let mut properties = properties.clone();
        properties.push(("Hinge", item("PlanOpeningHinge", hinge)));
        let blocks = by_door(&properties);
        let side = |name| {
            let (low, high) = span(&blocks, name);
            (low.x + high.x) / 2.0 < 10.0
        };
        assert_eq!(side("Doorbell"), lock_low_x, "{hinge}");
        assert_eq!(side("LanternCap"), lock_low_x, "{hinge}");
        assert_eq!(side("HouseNumber"), !lock_low_x, "{hinge}");
        assert_eq!(side("Mailbox"), !lock_low_x, "{hinge}");
    }
}

#[test]
fn pieces_stand_at_their_real_heights() {
    let blocks = by_door(&everything());
    // The doorbell's middle 1.22 m (48 in) up, 8 cm tall.
    let (low, high) = span(&blocks, "Doorbell");
    assert!(((low.y + high.y) / 2.0 - 1.22 * M).abs() < 0.02);
    assert!((high.y - low.y - 0.08 * M).abs() < 0.03);
    // A lantern 42 cm from its finial to its wall plate's top, which is
    // just under the door's top (6).
    let (low, high) = span(&blocks, "Lantern");
    assert!((high.y - low.y - 0.42 * M).abs() < 0.05, "{low} {high}");
    assert!(high.y < 6.0 && high.y > 6.0 - 0.1 * M, "{high}");
    // The figures 5 in (12.7 cm) tall over the mailbox, which is 38 cm
    // wide, its lid and hinge 39.
    let (number_low, number_high) = span(&blocks, "HouseNumber");
    assert!(
        (number_high.y - number_low.y - 0.127 * M).abs() < 0.02,
        "{}",
        (number_high.y - number_low.y) / M
    );
    let (box_low, box_high) = span(&blocks, "Mailbox");
    assert!(box_high.y < number_low.y);
    assert!(
        (box_high.x - box_low.x - 0.395 * M).abs() < 0.02,
        "{} {:?}",
        (box_high.x - box_low.x) / M,
        blocks.iter().map(|b| b.name).collect::<Vec<_>>()
    );
    // Four figures 2.4 cm apart: some 35 cm across.
    let wide = number_high.x - number_low.x;
    assert!(wide > 0.3 * M && wide < 0.4 * M, "{}", wide / M);
}

/// The boxes round `blocks` that touch, in groups: one group means every
/// piece is joined to the rest.
fn joined_groups(blocks: &[&Block]) -> usize {
    let boxes: Vec<(Vec3, Vec3)> = blocks
        .iter()
        .map(|b| {
            corners(b).iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(low, high), &p| (low.min(p), high.max(p)),
            )
        })
        .collect();
    let touch = |a: &(Vec3, Vec3), b: &(Vec3, Vec3)| {
        a.0.cmple(b.1 + 1e-4).all() && b.0.cmple(a.1 + 1e-4).all()
    };
    let mut group: Vec<usize> = (0..boxes.len()).collect();
    let root = |group: &Vec<usize>, mut i: usize| {
        while group[i] != i {
            i = group[i];
        }
        i
    };
    for i in 0..boxes.len() {
        for j in i + 1..boxes.len() {
            if touch(&boxes[i], &boxes[j]) {
                let (a, b) = (root(&group, i), root(&group, j));
                group[a] = b;
            }
        }
    }
    (0..boxes.len()).filter(|&i| root(&group, i) == i).count()
}

#[test]
fn every_fixture_is_one_piece_held_on_the_wall() {
    let wall_face = -0.5;
    for (light_name, start) in [("Lantern", "Lantern"), ("Cylinder", "WallLight")] {
        let blocks = by_door(&[("PorchLight", light(light_name))]);
        let pieces: Vec<&Block> = blocks
            .iter()
            .filter(|b| b.name.starts_with(start))
            .collect();
        assert_eq!(joined_groups(&pieces), 1, "{light_name}");
        // Its plate flat on the wall.
        let (_, high) = span(&blocks, &format!("{start}Plate"));
        // (The face sits a hair out of the wall, so they never flicker.)
        assert!((high.z - wall_face).abs() < 0.005, "{light_name} {high}");
    }
    let blocks = by_door(&[("PorchLight", light("Lantern"))]);
    // The lantern's cage stands a hand off the wall.
    let (_, back) = span(&blocks, "LanternGlass");
    assert!(back.z < -0.5 - 0.05 * M, "{back}");
    let blocks = by_door(&[("Mailbox", Value::Bool(true))]);
    let pieces: Vec<&Block> = blocks.iter().collect();
    assert_eq!(joined_groups(&pieces), 1);
}

#[test]
fn lanterns_shine_from_inside_their_glass_and_cylinders_up_and_down_the_wall() {
    let (blocks, lights) = by_door_of("Door", &[("PorchLight", light("Lanterns"))]);
    assert_eq!(lights.len(), 2);
    let (low, high) = span(&blocks, "LanternGlass");
    for light in &lights {
        assert!(light.toward.is_none());
        assert!(light.lumens > 300.0 && light.lumens < 900.0);
    }
    // One inside each lantern's glass.
    let inside = |p: Vec3| p.y > low.y && p.y < high.y && p.z > low.z && p.z < high.z;
    assert!(lights.iter().all(|l| inside(l.at)));
    assert!(lights.iter().any(|l| l.at.x < 10.0) && lights.iter().any(|l| l.at.x > 10.0));
    // Each lantern's own cap, pan and arm cast it no shadow (they'd throw
    // hard wedges and stripes up and down the wall), but a mailbox under
    // it does.
    let (blocks, lights) = by_door_of("Door", &everything());
    let nearest = |at: Vec3, name: &str| {
        blocks
            .iter()
            .filter(|b| b.name.starts_with(name))
            .map(|b| {
                let local = b.rotation.inverse() * (at - b.center);
                (local - local.clamp(-b.size / 2.0, b.size / 2.0)).length()
            })
            .fold(f32::MAX, f32::min)
    };
    let farthest = |at: Vec3, name: &str| {
        blocks
            .iter()
            .filter(|b| b.name == name)
            .flat_map(corners)
            .map(|c| c.distance(at))
            .filter(|&d| d < 1.0)
            .fold(0.0, f32::max)
    };
    let under_mailbox = lights
        .iter()
        .filter(|l| nearest(l.at, "Mailbox") < 2.0)
        .count();
    let gaps: Vec<f32> = lights.iter().map(|l| nearest(l.at, "Mailbox")).collect();
    assert_eq!(under_mailbox, 1, "{gaps:?}");
    for light in &lights {
        let start = light.shadow_start as f32;
        assert!(start > farthest(light.at, "LanternCap"), "{start}");
        // Nor its arm over it, which would throw a stripe up the wall.
        assert!(start > farthest(light.at, "LanternArm"), "{start}");
        assert!(start < nearest(light.at, "Mailbox"), "{start}");
    }
    let (blocks, lights) = by_door_of("Door", &[("PorchLight", light("Cylinder"))]);
    assert_eq!(lights.len(), 2);
    // Its own rim, round each lens, casts no shadow (it cut a hard V out
    // of each beam), but the wall behind it still does.
    let (low, high) = span(&blocks, "WallLight");
    for light in &lights {
        let start = light.shadow_start as f32;
        let end = if light.at.y > (low.y + high.y) / 2.0 {
            high.y
        } else {
            low.y
        };
        let rim = Vec2::new((high.x - low.x) / 2.0, end - light.at.y).length();
        assert!(start > rim, "{start} {rim}");
        assert!(start < (light.at.z - -0.5).abs(), "{start} {}", light.at.z);
    }
    // Up and down, leant a little into the wall (+Z).
    let ways: Vec<Vec3> = lights.iter().map(|l| l.toward.unwrap()).collect();
    assert!(
        ways.iter().any(|w| w.y > 0.9) && ways.iter().any(|w| w.y < -0.9),
        "{ways:?}"
    );
    assert!(ways.iter().all(|w| w.z > 0.25 && w.z < 0.45), "{ways:?}");
    assert!(lights.iter().all(|l| l.at.z < -0.5));
}

#[test]
fn a_piece_that_would_run_into_another_opening_is_left_out() {
    let (mut world, plan, id) = house(
        "Door",
        &[
            ("Width", Value::Number(2.95)),
            ("Height", Value::Number(6.0)),
            ("Sill", Value::Number(0.0)),
        ],
    );
    for (name, value) in everything() {
        world.set_property(id, name, value).unwrap();
    }
    // A window just past the casing on the door's hinge side (+X).
    let wall = world.get(id).unwrap().property("Wall").cloned().unwrap();
    let window = world.create(ClassName::PlanOpening).unwrap();
    world.set_parent(window, Some(plan)).unwrap();
    for (name, value) in [
        ("Wall", wall),
        ("Offset", Value::Number(13.0)),
        ("Width", Value::Number(2.0)),
    ] {
        world.set_property(window, name, value).unwrap();
    }
    let (p, layout) = read(&world, plan);
    let opening = p.openings.iter().find(|o| o.id == id).unwrap();
    let blocks: Vec<Block> = opening_blocks(&p, &layout, opening)
        .into_iter()
        .filter(|b| is_detail(b.name))
        .collect();
    assert!(
        blocks
            .iter()
            .all(|b| !b.name.starts_with("HouseNumber") && !b.name.starts_with("Mailbox"))
    );
    // The lock side's lantern and bell are still there; the hinge side's
    // lantern is not.
    span(&blocks, "Doorbell");
    let (low, high) = span(&blocks, "LanternCap");
    assert!(high.x < 10.0 && low.x < 10.0);
    assert_eq!(door_lights(&p, &layout, opening).len(), 1);
}

#[test]
fn the_fixtures_take_fixture_color_and_a_moving_door_keeps_its_pieces() {
    let mut properties = everything();
    let brass = Color3::new(0.6, 0.45, 0.2);
    properties.push(("FixtureColor", Value::Color3(brass)));
    let blocks = by_door(&properties);
    for name in ["LanternCap", "HouseNumber", "Mailbox"] {
        let block = blocks.iter().find(|b| b.name == name).unwrap();
        let color = match &block.look {
            Look::Swept(swept) => swept.color,
            Look::Part { color, .. } => *color,
            Look::Model(_) => unreachable!(),
        };
        assert_eq!(color, brass, "{name}");
    }
    // A door moving in Play is made again as it moves, its parts matched
    // one by one: open or shut, it has as many.
    let mut all = vec![
        ("Width", Value::Number(2.95)),
        ("Height", Value::Number(6.0)),
        ("Sill", Value::Number(0.0)),
    ];
    all.extend(everything());
    let (world, plan, id) = house("Door", &all);
    let (p, layout) = read(&world, plan);
    let mut opening = p.openings.iter().find(|o| o.id == id).unwrap().clone();
    let shut = opening_blocks(&p, &layout, &opening).len();
    opening.opened = 0.5;
    assert_eq!(opening_blocks(&p, &layout, &opening).len(), shut);
}

#[test]
fn a_doors_porch_lights_are_real_lights_beside_its_parts() {
    let mut generators = crate::Generators::default();
    let mut all = vec![
        ("Width", Value::Number(2.95)),
        ("Height", Value::Number(6.0)),
        ("Sill", Value::Number(0.0)),
    ];
    all.extend(everything());
    let (mut world, _, id) = house("Door", &all);
    assert!(generators.update(&mut world, &assets()).is_empty());
    let lights: Vec<_> = world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .map(|&c| world.get(c).unwrap())
        .filter(|c| c.name() == "PorchLight")
        .collect();
    assert_eq!(lights.len(), 2);
    assert!(lights.iter().all(|l| l.class() == ClassName::PointLight));
    for light in lights {
        let Some(Value::Vector3(at)) = light.property("Position") else {
            panic!("no Position");
        };
        assert!(at.z < -0.5 && at.y > 4.0 && at.y < 6.0, "{at:?}");
    }
    // The door still has its pieces as parts. Its house number casts no
    // shadow (3 mm off the wall, a shadow map draws only a box round it).
    let door = world.get(id).unwrap();
    assert!(door.children().len() > 20);
    let number = door
        .children()
        .iter()
        .map(|&c| world.get(c).unwrap())
        .find(|c| c.name() == "HouseNumber")
        .unwrap();
    assert_eq!(number.property("CastShadow"), Some(&Value::Bool(false)));
}

#[test]
fn porch_lights_come_on_at_dusk_and_go_off_by_day() {
    let mut generators = crate::Generators::default();
    let mut all = vec![
        ("Width", Value::Number(2.95)),
        ("Height", Value::Number(6.0)),
        ("Sill", Value::Number(0.0)),
    ];
    all.extend(everything());
    let (mut world, _, id) = house("Door", &all);
    let lighting = world.lighting();
    let enabled = |world: &axcenity_core::World| -> Vec<Option<Value>> {
        world
            .get(id)
            .unwrap()
            .children()
            .iter()
            .map(|&c| world.get(c).unwrap())
            .filter(|c| c.name() == "PorchLight")
            .map(|c| c.property("Enabled").cloned())
            .collect()
    };
    for (clock, on) in [(12.0, false), (21.5, true), (5.0, true), (8.0, false)] {
        world
            .set_property(lighting, "ClockTime", Value::Number(clock))
            .unwrap();
        assert!(generators.update(&mut world, &assets()).is_empty());
        let lights = enabled(&world);
        assert_eq!(lights.len(), 2);
        assert!(
            lights.iter().all(|e| *e == Some(Value::Bool(on))),
            "{clock}: {lights:?}"
        );
    }
}
