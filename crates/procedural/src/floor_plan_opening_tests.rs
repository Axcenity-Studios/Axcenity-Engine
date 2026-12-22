//! World building stage 2: a PlanOpening's door leaves, panes, ledge and
//! model, which side of its wall it opens into, and the editor's presets.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::Vec3;

use crate::floor_plan::{OpeningKind, PRESETS, Plan, Preset};
use crate::floor_plan_tests::{floor_plan, make, opening, parts, square};

type Made = Vec<(String, Vec3, Vec3, bool)>;

fn set(world: &mut World, id: InstanceId, properties: &[(&'static str, Value)]) {
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
}

fn number(n: f64) -> Value {
    Value::Number(n)
}

fn named<'a>(made: &'a Made, name: &str) -> Vec<&'a (String, Vec3, Vec3, bool)> {
    made.iter().filter(|(n, ..)| n == name).collect()
}

/// A square house 20 across with a door 10 along its first wall (the
/// one at z 0, with the house on its +z side).
fn house_with_door(properties: &[(&'static str, Value)]) -> (World, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    set(
        &mut world,
        door,
        &[
            ("Sill", number(0.0)),
            ("Height", number(7.5)),
            ("Offset", number(10.0)),
        ],
    );
    set(&mut world, door, properties);
    make(&mut world);
    (world, door)
}

#[test]
fn a_door_opens_into_the_house_and_flip_turns_it_out() {
    let (world, door) = house_with_door(&[("Open", number(90.0))]);
    let made = parts(&world, &[door]);
    let leaf = named(&made, "Leaf")[0];
    // Swung round to stand across the doorway's inside, 2 deep.
    assert!(leaf.1.z > 1.5, "{leaf:?}");
    // Hung on the left seen from outside, which looking in (+z) is +x.
    assert!(leaf.1.x > 11.0, "{leaf:?}");

    let (world, door) = house_with_door(&[("Open", number(90.0)), ("Flip", Value::Bool(true))]);
    let leaf = named(&parts(&world, &[door]), "Leaf")[0].clone();
    assert!(leaf.1.z < -1.5, "{leaf:?}");

    let right = Value::EnumItem(EnumItem {
        enum_name: "PlanOpeningHinge".to_owned(),
        item: "Right".to_owned(),
    });
    let (world, door) = house_with_door(&[("Open", number(90.0)), ("Hinge", right)]);
    let leaf = named(&parts(&world, &[door]), "Leaf")[0].clone();
    assert!(leaf.1.x < 9.0 && leaf.1.z > 1.5, "{leaf:?}");
}

#[test]
fn a_shut_door_fills_its_frame_flush_with_the_inside_face() {
    let (world, door) = house_with_door(&[]);
    let made = parts(&world, &[door]);
    let leaf = named(&made, "Leaf")[0];
    // 4 wide less two 0.3 jambs; from just over the floor to the head.
    assert!((leaf.2.x - 3.4).abs() < 1e-3, "{leaf:?}");
    assert!((leaf.2.y - (7.2 - 0.05)).abs() < 1e-3, "{leaf:?}");
    assert!((leaf.1.x - 10.0).abs() < 1e-3, "{leaf:?}");
    // The wall is 1 thick; the 0.2 leaf lies against its inside face.
    assert!((leaf.1.z - 0.4).abs() < 1e-3, "{leaf:?}");
    assert_eq!(named(&made, "Panel").len(), 4);
    assert_eq!(named(&made, "Handle").len(), 1);
}

#[test]
fn double_doors_hang_a_leaf_from_each_jamb() {
    let (world, door) = house_with_door(&[("Leaves", number(2.0)), ("Width", number(6.0))]);
    let made = parts(&world, &[door]);
    let leaves = named(&made, "Leaf");
    assert_eq!(leaves.len(), 2);
    for leaf in &leaves {
        assert!((leaf.2.x - 2.7).abs() < 1e-3, "{leaf:?}");
    }
    let middle = (leaves[0].1.x + leaves[1].1.x) / 2.0;
    assert!((middle - 10.0).abs() < 1e-3, "{leaves:?}");
    assert_eq!(named(&made, "Handle").len(), 2);

    let (world, door) = house_with_door(&[("Leaves", number(0.0))]);
    let made = parts(&world, &[door]);
    assert!(named(&made, "Leaf").is_empty());
    assert_eq!(named(&made, "Frame").len(), 3);
}

#[test]
fn a_glazed_door_has_its_glass_split_into_panes() {
    let (world, door) = house_with_door(&[("Glazed", Value::Bool(true)), ("PanesUp", number(3.0))]);
    let made = parts(&world, &[door]);
    assert_eq!(named(&made, "Glass").len(), 3);
    assert_eq!(named(&made, "Bar").len(), 2);
    // Two stiles and two rails round the glass.
    assert_eq!(named(&made, "Leaf").len(), 4);
}

#[test]
fn a_window_splits_into_panes_and_has_a_ledge_outside() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let front = opening(&mut world, plan, walls[0], "Window");
    let back = opening(&mut world, plan, walls[2], "Window");
    set(
        &mut world,
        front,
        &[("PanesAcross", number(3.0)), ("PanesUp", number(2.0))],
    );
    make(&mut world);
    let made = parts(&world, &[front]);
    assert_eq!(named(&made, "Glass").len(), 6);
    // Two bars all the way up, and one between each column's panes.
    assert_eq!(named(&made, "Bar").len(), 5);
    let ledge = named(&made, "Ledge")[0];
    assert!(ledge.1.z < -0.5, "{ledge:?}");
    // The back wall runs the other way; its ledge is still outside.
    let ledge = named(&parts(&world, &[back]), "Ledge")[0].clone();
    assert!(ledge.1.z > 20.5, "{ledge:?}");
}

#[test]
fn a_model_is_stretched_over_the_opening_instead() {
    let (world, door) =
        house_with_door(&[("Model", Value::String("assets/models/door.glb".to_owned()))]);
    let children = world.get(door).unwrap().children().to_vec();
    assert_eq!(children.len(), 1);
    let model = world.get(children[0]).unwrap();
    assert_eq!(model.class(), ClassName::MeshPart);
    assert_eq!(
        model.property("MeshId"),
        Some(&Value::String("assets/models/door.glb".to_owned()))
    );
    let made = parts(&world, &[door]);
    // As big as the hole, through the wall and its frames.
    assert!(
        (made[0].2 - Vec3::new(4.0, 7.5, 1.1)).length() < 1e-3,
        "{made:?}"
    );
}

#[test]
fn every_preset_sets_real_properties_and_is_told_apart_from_the_others() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    for preset in PRESETS {
        let id = opening(&mut world, plan, walls[0], "Window");
        set(&mut world, id, &preset.properties());
        let read = Plan::of(&world, plan).unwrap();
        let made = read.openings.iter().find(|o| o.id == id).unwrap();
        assert_eq!(made.kind, preset.kind, "{}", preset.name);
        let matching: Vec<&str> = PRESETS
            .iter()
            .filter(|other| other.matches(made))
            .map(|other| other.name)
            .collect();
        assert_eq!(matching, [preset.name]);
    }
    for kind in [OpeningKind::Door, OpeningKind::Window, OpeningKind::Opening] {
        let first = Preset::of_kind(kind).next().unwrap().1;
        let (width, height, sill) = kind.defaults();
        assert_eq!(
            (first.width, first.height, first.sill),
            (width, height, sill)
        );
    }
}
