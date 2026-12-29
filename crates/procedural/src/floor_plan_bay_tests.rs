//! Bay windows standing out from a house's wall (a PlanBay;
//! `floor_plan/bays.rs`).

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::Vec3;

use crate::building::{Block, Look};
use crate::floor_plan::{BayMisfit, BayShape, bay_blocks, bay_misfit};
use crate::floor_plan_shaped_tests::read;
use crate::floor_plan_tests::{floor_plan, room, square};

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// The test house (a 20 by 20 square of walls 1 thick with a room and a
/// hipped roof; its first wall along X at z 0, outside towards -Z) with a
/// `shape` bay 10 along its first wall, set as `properties` say.
fn house(
    shape: BayShape,
    properties: &[(&str, Value)],
) -> (World, InstanceId, Vec<InstanceId>, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    room(&mut world, plan, (10.0, 10.0));
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    let id = world.create(ClassName::PlanBay).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(walls[0]))),
        ("Offset", Value::Number(10.0)),
        ("Shape", item("PlanBayShape", shape.name())),
    ] {
        world.set_property(id, name, value).unwrap();
    }
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
    (world, plan, walls, id)
}

fn blocks_of(shape: BayShape, properties: &[(&str, Value)]) -> Vec<Block> {
    let (world, plan, _, id) = house(shape, properties);
    let (p, layout) = read(&world, plan);
    let bay = p.bays.iter().find(|b| b.id == id).unwrap();
    bay_blocks(&p, &layout, bay)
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
            (0..8)
                .map(|i| {
                    let s = Vec3::new(
                        if i & 1 == 0 { -1.0 } else { 1.0 },
                        if i & 2 == 0 { -1.0 } else { 1.0 },
                        if i & 4 == 0 { -1.0 } else { 1.0 },
                    );
                    block.center + block.rotation * (h * s)
                })
                .collect()
        }
    }
}

fn named<'a>(blocks: &'a [Block], name: &'a str) -> impl Iterator<Item = &'a Block> + 'a {
    blocks.iter().filter(move |b| b.name == name)
}

/// Lights: the glass panes (one each, for a fixed or casement window).
fn lights(blocks: &[Block]) -> usize {
    named(blocks, "Glass").count()
}

#[test]
fn the_house_wall_opens_between_the_bays_faces() {
    let (world, plan, walls, _) = house(BayShape::Angled, &[]);
    let (p, _) = read(&world, plan);
    let index = p.wall_index(walls[0]).unwrap();
    let holes = p.holes(index);
    assert_eq!(holes.len(), 1);
    let hole = &holes[0];
    // 8 wide outside its faces, so a little under 8 between their
    // insides, round its middle at 10; on the ground, from the floor.
    assert!(hole.from > 6.0 && hole.from < 6.6, "{}", hole.from);
    assert!(hole.to > 13.4 && hole.to < 14.0, "{}", hole.to);
    assert_eq!(hole.sill, 0.0);
}

#[test]
fn each_face_gets_a_window_and_a_wide_sash_face_is_split_into_units() {
    let fixed = [
        ("MatchHouseWindows", Value::Bool(false)),
        ("WindowType", item("PlanWindowType", "Fixed")),
    ];
    let casement = [
        ("MatchHouseWindows", Value::Bool(false)),
        ("WindowType", item("PlanWindowType", "Casement")),
    ];
    let wide = [("Width", Value::Number(9.0)), ("Depth", Value::Number(2.2))];
    assert_eq!(lights(&blocks_of(BayShape::Angled, &fixed)), 3);
    fn with(
        a: &[(&'static str, Value)],
        b: &[(&'static str, Value)],
    ) -> Vec<(&'static str, Value)> {
        [a, b].concat()
    }
    // A box's wide front: one fixed pane, or three casements side by side.
    assert_eq!(lights(&blocks_of(BayShape::Box, &with(&fixed, &wide))), 3);
    assert_eq!(
        lights(&blocks_of(BayShape::Box, &with(&casement, &wide))),
        5
    );
    // A bow: one light a face round its curve, none in its returns.
    let bow = [
        ("Lights", Value::Number(5.0)),
        ("Width", Value::Number(12.0)),
    ];
    assert_eq!(lights(&blocks_of(BayShape::Bow, &with(&casement, &bow))), 5);
}

#[test]
fn a_bows_end_windows_start_at_the_house_wall() {
    let blocks = blocks_of(
        BayShape::Bow,
        &[
            ("Width", Value::Number(12.0)),
            ("Depth", Value::Number(1.6)),
            ("MatchHouseWindows", Value::Bool(false)),
            ("WindowType", item("PlanWindowType", "Casement")),
        ],
    );
    // The house wall's face is at z -0.5; the bay stands out to -Z, its
    // ends at x 4 and 16. Its end panes reach within a short return and
    // their frames of the wall, not a wide blank strip in from it.
    let glass: Vec<Vec3> = named(&blocks, "Glass").flat_map(corners).collect();
    let nearest_end = glass
        .iter()
        .map(|p| (p.x - 4.0).min(16.0 - p.x))
        .fold(f32::MAX, f32::min);
    assert!(
        nearest_end < 0.9,
        "end panes start {nearest_end} in from the bay's ends"
    );
}

#[test]
fn a_roofless_bay_closes_against_the_soffit_and_a_hung_one_stands_off_the_ground() {
    let blocks = blocks_of(
        BayShape::Bow,
        &[
            ("Roof", item("PlanBayRoof", "None")),
            ("Base", item("PlanBayBase", "Brackets")),
        ],
    );
    let top = named(&blocks, "BayCap")
        .flat_map(corners)
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    let walls_top = named(&blocks, "Wall")
        .flat_map(corners)
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    assert!(top > walls_top + 0.1, "its head board caps its walls");
    assert!(named(&blocks, "BayBracket").count() >= 2);
    // Base None: hung with no brackets, nothing down to the ground.
    let hung = blocks_of(
        BayShape::Angled,
        &[
            ("Base", item("PlanBayBase", "None")),
            ("Sill", Value::Number(3.4)),
            ("Knee", Value::Number(1.6)),
        ],
    );
    assert_eq!(named(&hung, "BayBracket").count(), 0);
    let low = hung
        .iter()
        .flat_map(corners)
        .map(|p| p.y)
        .fold(f32::MAX, f32::min);
    assert!(low > 0.5, "its lowest part is {low} over the ground");
    // Its base is panelled.
    assert!(named(&hung, "BayPanel").count() >= 4);
}

#[test]
fn a_bay_on_brick_is_plain_brick_under_its_sill_unless_painted_panels_are_asked_for() {
    let base = |panels: &str, brick: bool| {
        let (mut world, plan, _, id) =
            house(BayShape::Box, &[("Panels", item("PlanBayPanels", panels))]);
        if brick {
            world
                .set_property(plan, "Cladding", Value::Bool(true))
                .unwrap();
            world
                .set_property(
                    plan,
                    "CladdingMaterial",
                    Value::Material(axcenity_core::Material::Brick),
                )
                .unwrap();
        }
        let (p, layout) = read(&world, plan);
        let bay = p.bays.iter().find(|b| b.id == id).unwrap();
        bay_blocks(&p, &layout, bay)
    };
    let panels = |blocks: &[Block]| named(blocks, "BayPanel").count();
    // A box's three faces, each a frame of four mouldings.
    assert_eq!(
        panels(&base("Auto", false)),
        12,
        "a frame on each face off brick"
    );
    assert_eq!(panels(&base("Auto", true)), 0, "plain brick");
    assert_eq!(panels(&base("None", false)), 0);
    assert_eq!(panels(&base("Moulding", true)), 12);
    // Painted: a board under each frame.
    let painted = base("Painted", true);
    assert_eq!(panels(&painted), 15);
    let boards = named(&painted, "BayPanel")
        .filter(|b| b.size.x > 1.0 && b.size.y > 1.0)
        .count();
    assert_eq!(boards, 3);
}

#[test]
fn a_bell_roof_flares_at_its_foot_with_rolled_hips() {
    let bell = blocks_of(
        BayShape::Angled,
        &[
            ("Roof", item("PlanBayRoof", "Bell")),
            ("RoofPitch", Value::Number(50.0)),
            ("MatchHouseRoof", Value::Bool(false)),
            ("RoofCovering", item("PlanRoofCovering", "Copper")),
        ],
    );
    let hip = blocks_of(BayShape::Angled, &[("RoofPitch", Value::Number(50.0))]);
    assert!(named(&bell, "HipRoll").count() >= 2);
    assert_eq!(named(&hip, "HipRoll").count(), 0);
    // Its hips bend: flat at the foot, steeper up to the wall (here
    // flattened as a whole to fit under the eaves).
    let slopes: Vec<f32> = named(&bell, "HipRoll")
        .map(|b| (b.rotation * Vec3::X).y.abs().asin().to_degrees())
        .collect();
    let (flattest, steepest) = slopes
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &t| (lo.min(t), hi.max(t)));
    assert!(steepest > flattest * 2.5, "{flattest}..{steepest}");
}

#[test]
fn a_bay_cant_go_over_a_window_on_an_inside_wall_or_wider_than_its_wall() {
    let (mut world, plan, walls, id) = house(BayShape::Angled, &[]);
    let check = |world: &World| {
        let (p, layout) = read(world, plan);
        let bay = p.bays.iter().find(|b| b.id == id).unwrap().clone();
        bay_misfit(&p, &layout, &bay)
    };
    assert_eq!(check(&world), None);
    world
        .set_property(id, "Width", Value::Number(40.0))
        .unwrap();
    assert!(matches!(check(&world), Some(BayMisfit::TooWide { .. })));
    world.set_property(id, "Width", Value::Number(8.0)).unwrap();
    let window = world.create(ClassName::PlanOpening).unwrap();
    world.set_parent(window, Some(plan)).unwrap();
    world
        .set_property(window, "Wall", Value::Instance(Some(walls[0])))
        .unwrap();
    world
        .set_property(window, "Offset", Value::Number(12.0))
        .unwrap();
    assert_eq!(check(&world), Some(BayMisfit::Overlaps(window)));
    world
        .set_property(window, "Offset", Value::Number(3.0))
        .unwrap();
    assert_eq!(check(&world), None);
}
