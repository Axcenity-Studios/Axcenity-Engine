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

/// The middle of the parts named Leaf (a leaf's stiles and rails) and,
/// shut, how far they reach across and up.
fn leaf(made: &Made) -> (Vec3, Vec3) {
    let pieces = named(made, "Leaf");
    let middle = pieces.iter().map(|(_, p, ..)| *p).sum::<Vec3>() / pieces.len() as f32;
    let low = pieces
        .iter()
        .map(|(_, p, s, _)| *p - *s / 2.0)
        .fold(Vec3::MAX, Vec3::min);
    let high = pieces
        .iter()
        .map(|(_, p, s, _)| *p + *s / 2.0)
        .fold(Vec3::MIN, Vec3::max);
    (middle, high - low)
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
    let (middle, _) = leaf(&parts(&world, &[door]));
    // Swung round to stand across the doorway's inside, 2 deep.
    assert!(middle.z > 1.5, "{middle:?}");
    // Hung on the left seen from outside, which looking in (+z) is +x.
    assert!(middle.x > 11.0, "{middle:?}");

    let (world, door) = house_with_door(&[("Open", number(90.0)), ("Flip", Value::Bool(true))]);
    let (middle, _) = leaf(&parts(&world, &[door]));
    assert!(middle.z < -1.5, "{middle:?}");

    let right = Value::EnumItem(EnumItem {
        enum_name: "PlanOpeningHinge".to_owned(),
        item: "Right".to_owned(),
    });
    let (world, door) = house_with_door(&[("Open", number(90.0)), ("Hinge", right)]);
    let (middle, _) = leaf(&parts(&world, &[door]));
    assert!(middle.x < 9.0 && middle.z > 1.5, "{middle:?}");
}

#[test]
fn a_shut_door_fills_its_frame_flush_with_the_inside_face() {
    let (world, door) = house_with_door(&[]);
    let made = parts(&world, &[door]);
    let (middle, size) = leaf(&made);
    // 4 wide less two 0.12 jambs and a 0.03 gap at each; from just over
    // the threshold to just under the head.
    assert!((size.x - 3.7).abs() < 1e-3, "{size:?}");
    assert!(
        (size.y - (7.5 - 0.12 - 0.03 - 0.08 - 0.03)).abs() < 1e-3,
        "{size:?}"
    );
    assert!((middle.x - 10.0).abs() < 1e-3, "{middle:?}");
    // The wall is 1 thick; the 0.2 leaf lies against its inside face.
    assert!((middle.z - 0.4).abs() < 1e-3, "{middle:?}");
    // Stiles, three rails and a middle stile between each pair of
    // panels, two columns of two; recessed, inside the leaf.
    assert_eq!(named(&made, "Leaf").len(), 7);
    let panels = named(&made, "Panel");
    assert_eq!(panels.len(), 4);
    for (_, at, size, _) in panels {
        assert!(size.z < 0.2 && (at.z - 0.4).abs() < 1e-3, "{at:?} {size:?}");
    }
    // A lever each side on a plate and a spindle; three hinges.
    assert_eq!(named(&made, "Handle").len(), 4);
    assert_eq!(named(&made, "Hinge").len(), 3);
    // Casing round it on both faces: one moulding up a jamb, over the
    // head and down the other, mitred at the corners.
    assert_eq!(named(&made, "Casing").len(), 2);
}

#[test]
fn a_doors_casing_is_one_moulding_round_it_on_each_face_of_its_wall() {
    let (world, door) = house_with_door(&[]);
    let plan =
        crate::floor_plan::Plan::of(&world, world.get(door).unwrap().parent().unwrap()).unwrap();
    let layout = crate::floor_plan::Layout::of(&plan);
    let blocks = crate::floor_plan::opening_blocks(&plan, &layout, &plan.openings[0]);
    let casings: Vec<_> = blocks.iter().filter(|b| b.name == "Casing").collect();
    assert_eq!(casings.len(), 2);
    // The wall runs along x at z 0, 1 thick; the door is 8 to 12 wide and
    // 7.5 tall. Each casing stands out of its face, round the doorway but
    // never over it, from the floor to 0.38 over the head.
    let mut faces = Vec::new();
    for casing in casings {
        let crate::building::Look::Swept(swept) = &casing.look else {
            panic!("a casing is swept: {casing:?}");
        };
        let points: Vec<Vec3> = swept
            .body
            .positions
            .iter()
            .map(|&p| casing.center + Vec3::from(p))
            .collect();
        let side = casing.center.z.signum();
        faces.push(side);
        for p in &points {
            assert!(p.z * side >= 0.5 - 1e-3, "{p}");
            assert!(p.z * side <= 0.5 + 0.08, "{p}");
            let over_doorway = p.x > 8.0 + 0.1 && p.x < 12.0 - 0.1 && p.y < 7.5 - 0.15;
            assert!(!over_doorway, "{p}");
        }
        let low = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let high = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let left = points.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        assert!(low.abs() < 1e-3, "{low}");
        assert!((high - (7.5 - 0.12 + 0.03 + 0.35)).abs() < 1e-2, "{high}");
        assert!((left - (8.0 - 0.26)).abs() < 1e-3, "{left}");
    }
    faces.sort_by(f32::total_cmp);
    assert_eq!(faces, [-1.0, 1.0]);
}

#[test]
fn double_doors_hang_a_leaf_from_each_jamb() {
    let (world, door) = house_with_door(&[("Leaves", number(2.0)), ("Width", number(6.0))]);
    let made = parts(&world, &[door]);
    let (left, right): (Made, Made) = made
        .iter()
        .filter(|(name, ..)| name == "Leaf")
        .cloned()
        .partition(|(_, at, ..)| at.x < 10.0);
    for half in [&left, &right] {
        let (_, size) = leaf(half);
        // 6 less two jambs and three gaps, halved.
        assert!(
            (size.x - (6.0 - 0.24 - 0.09) / 2.0).abs() < 1e-3,
            "{size:?}"
        );
    }
    let middle = (leaf(&left).0.x + leaf(&right).0.x) / 2.0;
    assert!((middle - 10.0).abs() < 1e-3, "{middle}");
    assert_eq!(named(&made, "Handle").len(), 8);
    assert_eq!(named(&made, "Hinge").len(), 6);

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

#[test]
fn a_door_pushed_into_a_corner_stops_at_the_other_walls_face_with_room_for_its_casing() {
    // Wall 0 runs along x to 20, where wall 1 (1 thick) meets it: its
    // inside face is at x 19.5.
    let (world, door) = house_with_door(&[("Offset", number(19.0))]);
    let made = parts(&world, &[door]);
    let reach = |name: &str| {
        named(&made, name)
            .iter()
            .map(|(_, at, size, _)| at.x + size.x / 2.0)
            .fold(f32::MIN, f32::max)
    };
    assert!((reach("Casing") - 19.5).abs() < 1e-3, "{}", reach("Casing"));
    assert!(reach("Frame") < 19.3, "{}", reach("Frame"));
    // Still 4 wide.
    let (_, size) = leaf(&made);
    assert!((size.x - 3.7).abs() < 1e-3, "{size:?}");
}

#[test]
fn a_hinged_leaf_swings_about_its_hinge_on_the_inside_face_as_its_parts_are_hung() {
    let (world, door) = house_with_door(&[]);
    let plan = world.get(door).unwrap().parent().unwrap();
    let read = Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let opening = read.openings.iter().find(|o| o.id == door).unwrap();
    let swings = crate::floor_plan::swings(&read, &layout, opening);
    assert_eq!(swings.len(), 1);
    let swing = swings[0];
    // Hung on the left seen from outside (+x looking in), on the inside
    // face (z 0.5), reaching back across the doorway.
    assert!(
        (swing.hinge - glam::Vec2::new(11.85, 0.5)).length() < 1e-3,
        "{swing:?}"
    );
    assert!(
        (swing.shut - glam::Vec2::NEG_X).length() < 1e-3,
        "{swing:?}"
    );
    assert!((swing.n - glam::Vec2::Y).length() < 1e-3, "{swing:?}");
    assert!((swing.inner.0 - 8.12).abs() < 1e-3 && (swing.inner.1 - 11.88).abs() < 1e-3);
    // The leaf made spans exactly what the swing says.
    let (middle, size) = leaf(&parts(&world, &[door]));
    assert!((size.x - swing.width).abs() < 1e-3, "{size:?}");
    assert!((middle.x - (swing.hinge.x - swing.width / 2.0)).abs() < 1e-3);
    // A pair is two, a sliding door none.
    let (world, door) = house_with_door(&[("Leaves", number(2.0))]);
    let plan = world.get(door).unwrap().parent().unwrap();
    let read = Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let opening = read.openings.iter().find(|o| o.id == door).unwrap();
    assert_eq!(crate::floor_plan::swings(&read, &layout, opening).len(), 2);
}

#[test]
fn each_leafs_leaf_pieces_come_before_its_other_parts() {
    // Breakable doors group a leaf's parts by this order.
    let (world, door) = house_with_door(&[("Leaves", number(2.0)), ("Width", number(6.0))]);
    let names: Vec<String> = parts(&world, &[door])
        .into_iter()
        .map(|(n, ..)| n)
        .collect();
    let leaf_parts = ["Leaf", "Panel", "Handle", "Hinge", "Astragal"];
    // A run of Leaf pieces starts each leaf; a leaf's other parts follow.
    let leaves = names
        .iter()
        .zip(std::iter::once(None).chain(names.iter().map(Some)))
        .filter(|(name, before)| *name == "Leaf" && before.is_none_or(|b| b != "Leaf"))
        .count();
    assert_eq!(leaves, 2, "{names:?}");
    let first = names.iter().position(|n| n == "Leaf").unwrap();
    assert!(
        names[first..]
            .iter()
            .all(|n| leaf_parts.contains(&n.as_str())),
        "only leaf parts after the first leaf: {names:?}"
    );
}
