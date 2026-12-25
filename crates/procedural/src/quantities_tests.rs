//! Quantity takeoff: a box room's walls, floor, openings and parts add up
//! to what its generators build, and the writers put them in real units.

use axcenity_core::units::{LengthUnit, METRES_PER_UNIT};
use axcenity_core::{ClassName, Material, PartType, Value, Vector2, Vector3, World};
use glam::Vec3;

use super::export::{self, Measure};
use super::{Quantities, shape_volume};
use crate::floor_plan_tests::{floor_plan, make, opening, room, wall};

/// A 20 by 10 room with walls 10 high and 1 thick (the defaults), a door
/// on its first wall and a window on its second.
fn box_room(world: &mut World) -> axcenity_core::InstanceId {
    let plan = floor_plan(world);
    let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)];
    let mut walls = Vec::new();
    for i in 0..4 {
        walls.push(wall(world, plan, corners[i], corners[(i + 1) % 4]));
    }
    for (index, kind) in [(0, "Door"), (1, "Window")] {
        let id = opening(world, plan, walls[index], kind);
        let middle = if index == 0 { 10.0 } else { 5.0 };
        world
            .set_property(id, "Offset", Value::Number(middle))
            .unwrap();
        if kind == "Door" {
            world
                .set_property(id, "Height", Value::Number(7.5))
                .unwrap();
            world.set_property(id, "Sill", Value::Number(0.0)).unwrap();
        }
    }
    room(world, plan, (10.0, 5.0));
    plan
}

fn near(a: f64, b: f64, within: f64) -> bool {
    (a - b).abs() <= within
}

#[test]
fn a_box_room_s_walls_floor_and_holes_add_up() {
    let mut world = World::new();
    box_room(&mut world);
    let q = Quantities::of(&world, world.workspace());
    assert_eq!(q.plans.len(), 1);
    let plan = &q.plans[0];
    assert_eq!(plan.walls.len(), 4);
    let length: f64 = plan.walls.iter().map(|w| w.length).sum();
    assert!(near(length, 60.0, 1e-4), "{length}");
    let totals = q.wall_totals();
    assert_eq!(totals.len(), 1);
    assert!(near(totals[0].gross_area, 600.0, 1e-3));
    // A door 4 by 7.5 and a window 4 by 4.
    assert!(near(totals[0].openings_area, 46.0, 1e-3), "{totals:?}");
    assert!(near(totals[0].net_area, 554.0, 1e-3));
    // In to the walls' faces: 19 by 9.
    let room = &plan.rooms[0];
    assert!(near(room.floor_area, 171.0, 1e-3), "{room:?}");
    assert!(near(room.perimeter, 56.0, 1e-3));
    assert_eq!(room.ceiling_area, 0.0, "no ceiling unless asked");
    assert!(near(q.floor_area(), 171.0, 1e-3));
}

#[test]
fn wall_volume_matches_the_parts_the_walls_build() {
    let mut world = World::new();
    box_room(&mut world);
    make(&mut world);
    let q = Quantities::of(&world, world.workspace());
    let takeoff: f64 = q.plans[0].walls.iter().map(|w| w.volume).sum();
    let built: f64 = q.plans[0]
        .walls
        .iter()
        .flat_map(|w| world.get(w.id).unwrap().children().to_vec())
        .map(|id| {
            let part = world.get(id).unwrap();
            let size = part.property("Size").and_then(Value::as_vector3).unwrap();
            let shape = match part.property("Shape") {
                Some(Value::PartType(shape)) => *shape,
                _ => PartType::Block,
            };
            shape_volume(shape, Vec3::new(size.x, size.y, size.z))
        })
        .sum();
    assert!(built > 0.0);
    assert!(
        (takeoff - built).abs() / built < 0.01,
        "takeoff {takeoff} vs built {built}"
    );
}

#[test]
fn alike_openings_share_a_schedule_line() {
    let mut world = World::new();
    let plan = box_room(&mut world);
    let walls: Vec<_> = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::PlanWall)
        .collect();
    let second = opening(&mut world, plan, walls[3], "Window");
    world
        .set_property(second, "Offset", Value::Number(5.0))
        .unwrap();
    world.set_name(second, "W2".to_owned()).unwrap();
    let q = Quantities::of(&world, world.workspace());
    let schedule = q.schedule();
    assert_eq!(schedule.len(), 2, "{schedule:?}");
    assert_eq!(schedule[0].kind.name(), "Door");
    assert_eq!(schedule[1].count, 2);
    assert!(schedule[1].marks.contains(&"W2".to_owned()));
}

#[test]
fn ordinary_parts_count_by_class_and_material_but_plan_parts_do_not() {
    let mut world = World::new();
    box_room(&mut world);
    make(&mut world);
    for (shape, material) in [
        (PartType::Block, Material::Brick),
        (PartType::Block, Material::Brick),
        (PartType::Ball, Material::Wood),
    ] {
        let id = world.create(ClassName::Part).unwrap();
        world
            .set_property(id, "Shape", Value::PartType(shape))
            .unwrap();
        world
            .set_property(id, "Material", Value::Material(material))
            .unwrap();
        world
            .set_property(id, "Size", Value::Vector3(Vector3::new(4.0, 2.0, 2.0)))
            .unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
    }
    let zone = world.create(ClassName::DamageZone).unwrap();
    world.set_parent(zone, Some(world.workspace())).unwrap();
    let q = Quantities::of(&world, world.workspace());
    assert_eq!(q.parts.len(), 2, "{:?}", q.parts);
    let brick = q.parts.iter().find(|p| p.material == "Brick").unwrap();
    assert_eq!(brick.count, 2);
    assert!(near(brick.volume, 32.0, 1e-6));
    let ball = q.parts.iter().find(|p| p.material == "Wood").unwrap();
    assert!(near(ball.volume, 4.0 / 3.0 * std::f64::consts::PI, 1e-6));
}

#[test]
fn stairs_count_their_risers_and_treads() {
    let mut world = World::new();
    let plan = box_room(&mut world);
    let stair = world.create(ClassName::PlanStair).unwrap();
    world
        .set_property(stair, "Start", Value::Vector2(Vector2::new(2.0, 2.0)))
        .unwrap();
    world
        .set_property(stair, "End", Value::Vector2(Vector2::new(16.0, 2.0)))
        .unwrap();
    world.set_parent(stair, Some(plan)).unwrap();
    let q = Quantities::of(&world, world.workspace());
    let stair = &q.plans[0].stairs[0];
    assert!(stair.risers >= 2, "{stair:?}");
    assert_eq!(stair.treads as u32 + 1, stair.risers, "{stair:?}");
    assert!(near(
        stair.riser * f64::from(stair.risers),
        stair.rise,
        1e-3
    ));
}

#[test]
fn the_writers_give_real_units() {
    let mut world = World::new();
    box_room(&mut world);
    let q = Quantities::of(&world, world.workspace());
    let metres = Measure::of(LengthUnit::Centimetres);
    assert_eq!(metres.name, "m");
    assert!(near(metres.length(60.0), 60.0 * METRES_PER_UNIT, 1e-3));
    let json: serde_json::Value =
        serde_json::from_str(&export::json(&q, LengthUnit::Metres)).expect("the JSON parses");
    assert_eq!(json["unit"], "m");
    let area = json["plans"][0]["rooms"][0]["floorArea"].as_f64().unwrap();
    assert!(near(area, 171.0 * METRES_PER_UNIT * METRES_PER_UNIT, 1e-3));
    let csv = export::csv(&q, LengthUnit::Feet);
    assert!(csv.starts_with("Walls by material\r\n"));
    assert!(csv.contains("Net area (ft2)"));
    assert!(csv.contains("\r\n\r\nDoor and window schedule\r\n"));
}

#[test]
fn csv_fields_are_quoted_and_never_formulas() {
    let mut world = World::new();
    let plan = box_room(&mut world);
    world
        .set_name(plan, "=HYPERLINK(\"x\"), house".to_owned())
        .unwrap();
    let q = Quantities::of(&world, world.workspace());
    let csv = export::csv(&q, LengthUnit::Metres);
    assert!(
        csv.contains("\"'=HYPERLINK(\"\"x\"\"), house\""),
        "{}",
        csv.lines().find(|l| l.contains("HYPERLINK")).unwrap_or("")
    );
}

#[test]
fn a_level_above_is_named_after_its_plan() {
    let mut world = World::new();
    let plan = box_room(&mut world);
    world.set_name(plan, "House".to_owned()).unwrap();
    let upper = world.create(ClassName::FloorPlan).unwrap();
    world.set_name(upper, "Level 2".to_owned()).unwrap();
    world.set_parent(upper, Some(plan)).unwrap();
    wall(&mut world, upper, (0.0, 0.0), (20.0, 0.0));
    let q = Quantities::of(&world, world.workspace());
    let names: Vec<&str> = q.plans.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["House", "House / Level 2"]);
    assert_eq!(Quantities::of_plan(&world, plan).plans.len(), 1);
}

#[test]
fn room_trims_and_paint_follow_its_finish() {
    let mut world = World::new();
    let plan = box_room(&mut world);
    let room = *world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .find(|&&id| world.get(id).unwrap().class() == ClassName::PlanRoom)
        .unwrap();
    for name in ["Baseboard", "PaintWalls"] {
        world.set_property(room, name, Value::Bool(true)).unwrap();
    }
    let q = Quantities::of(&world, world.workspace());
    let room = &q.plans[0].rooms[0];
    // Round the room's 56 less the door's 4 (the swept moulding stops a
    // little short of the casing at each side).
    assert!(near(room.baseboard, 52.0, 1.0), "{room:?}");
    assert!(
        room.paint_area > 400.0 && room.paint_area < 560.0,
        "{room:?}"
    );
    assert_eq!(room.crown, 0.0);
    assert!(near(q.plans[0].trims().0, room.baseboard, 1e-9));
}

#[test]
fn the_takeoff_adds_up_each_renovation_phase() {
    use axcenity_core::renovation::{ATTRIBUTE, Phase};
    let mut world = World::new();
    let plan = box_room(&mut world);
    make(&mut world);
    let mark = |world: &mut World, id, phase: &str| {
        let value = Some(Value::String(phase.to_owned()));
        world.set_attribute(id, ATTRIBUTE, value).unwrap();
    };
    let plain = Quantities::of(&world, world.workspace());
    assert!(!plain.has_phases());
    assert!(!export::csv(&plain, LengthUnit::Metres).contains("By renovation phase"));

    // The door's wall comes down, the door with it (it's its own
    // PlanOpening: marked too), and a new part goes up.
    let walls: Vec<_> = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::PlanWall)
        .collect();
    let door = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).unwrap().class() == ClassName::PlanOpening)
        .unwrap();
    mark(&mut world, walls[0], "Demolish");
    mark(&mut world, door, "Demolish");
    let part = world.create(ClassName::Part).unwrap();
    world
        .set_property(part, "Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0)))
        .unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    mark(&mut world, part, "New");
    make(&mut world);

    let q = Quantities::of(&world, world.workspace());
    assert!(q.has_phases());
    let totals = q.phase_totals();
    let phases: Vec<Phase> = totals.iter().map(|t| t.phase).collect();
    assert_eq!(phases, [Phase::Existing, Phase::Demolish, Phase::New]);
    let (existing, demolish, new) = (&totals[0], &totals[1], &totals[2]);
    assert_eq!((existing.walls, demolish.walls, new.walls), (3, 1, 0));
    assert!(near(demolish.wall_length, 20.0, 1e-4), "{demolish:?}");
    assert_eq!((existing.doors, demolish.doors), (0, 1));
    assert_eq!(existing.windows, 1);
    assert!(near(existing.floor_area, 171.0, 1e-3), "the room stays");
    assert_eq!((new.parts, existing.parts), (1, 0));
    assert!(near(new.part_volume, 8.0, 1e-6));

    let csv = export::csv(&q, LengthUnit::Metres);
    assert!(
        csv.contains("\r\nBy renovation phase\r\nPhase,Walls,"),
        "{csv}"
    );
    assert!(csv.contains("\r\nDemolish,1,"), "{csv}");
    assert!(csv.contains("Class,Material,Phase,Count"), "{csv}");
    let json = export::json_value(&q, LengthUnit::Metres);
    assert_eq!(json["plans"][0]["walls"][0]["phase"], "Demolish");
    assert_eq!(json["parts"][0]["phase"], "New");
    assert_eq!(json["phaseTotals"][1]["doors"], 1);
}
