//! Balconies standing out from a house's wall (a PlanBalcony;
//! `floor_plan/balconies.rs`).

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::Vec3;

use crate::building::{Block, Look};
use crate::floor_plan::{BalconyKind, BalconyMisfit, balcony_blocks, balcony_misfit};
use crate::floor_plan_shaped_tests::read;
use crate::floor_plan_tests::{floor_plan, room, square};

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// The test house (a 20 by 20 square of walls 1 thick with a room; its
/// first wall along X at z 0, outside towards -Z) with a `kind` balcony
/// 10 along its first wall, set as `properties` say.
fn house(
    kind: BalconyKind,
    properties: &[(&str, Value)],
) -> (World, InstanceId, Vec<InstanceId>, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    room(&mut world, plan, (10.0, 10.0));
    let id = world.create(ClassName::PlanBalcony).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(walls[0]))),
        ("Offset", Value::Number(10.0)),
        ("Kind", item("PlanBalconyKind", kind.name())),
    ]
    .into_iter()
    .chain(properties.iter().cloned())
    {
        world.set_property(id, name, value).unwrap();
    }
    (world, plan, walls, id)
}

fn blocks_of(kind: BalconyKind, properties: &[(&str, Value)]) -> Vec<Block> {
    let (world, plan, _, id) = house(kind, properties);
    let (p, layout) = read(&world, plan);
    let balcony = p.balconies.iter().find(|b| b.id == id).unwrap();
    balcony_blocks(&p, &layout, balcony)
}

fn named<'a>(blocks: &'a [Block], name: &'a str) -> impl Iterator<Item = &'a Block> + 'a {
    blocks.iter().filter(move |b| b.name == name)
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
                .map(|k| {
                    let s = Vec3::new(
                        if k & 1 == 0 { -h.x } else { h.x },
                        if k & 2 == 0 { -h.y } else { h.y },
                        if k & 4 == 0 { -h.z } else { h.z },
                    );
                    block.center + block.rotation * s
                })
                .collect()
        }
    }
}

#[test]
fn each_kind_of_balcony_stands_out_from_the_wall_with_its_railing_round_it() {
    // The wall's outside face is at z -0.5.
    for kind in BalconyKind::ALL {
        let blocks = blocks_of(kind, &[]);
        let floor = match kind {
            BalconyKind::Slab => named(&blocks, "BalconySlab").count(),
            BalconyKind::Brackets => named(&blocks, "BalconyBoard").count(),
            BalconyKind::Juliet => 0,
        };
        assert_eq!(floor > 0, kind != BalconyKind::Juliet, "{kind:?}");
        assert!(
            named(&blocks, "Post").count() >= 2,
            "{kind:?}: its railing's posts"
        );
        // Walked into unseen guards along its railing's three sides (its
        // swept rails don't collide).
        assert_eq!(named(&blocks, "RailGuard").count(), 3, "{kind:?}");
        for block in &blocks {
            for p in corners(block) {
                assert!(
                    p.z < -0.49,
                    "{kind:?}: {} at z {} is in the wall",
                    block.name,
                    p.z
                );
                assert!(
                    (5.9..14.1).contains(&p.x),
                    "{kind:?}: {} at x {}",
                    block.name,
                    p.x
                );
            }
        }
        let reach = blocks
            .iter()
            .flat_map(corners)
            .map(|p| -0.5 - p.z)
            .fold(0.0, f32::max);
        match kind {
            // 4 out, and its drip and railing within it.
            BalconyKind::Slab | BalconyKind::Brackets => {
                assert!((3.9..4.05).contains(&reach), "{kind:?}: {reach}")
            }
            BalconyKind::Juliet => {
                assert!(reach < 1.0, "a Juliet rail is close to the wall: {reach}")
            }
        }
    }
    // A slab: its top a step under the floor, a drip groove under it.
    let slab = blocks_of(BalconyKind::Slab, &[]);
    let top = named(&slab, "BalconySlab")
        .flat_map(corners)
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    assert!((-0.15..-0.05).contains(&top), "{top}");
    assert_eq!(named(&slab, "BalconyDrip").count(), 3);
    // Brackets: at least two, each an arm, a strut and a plate.
    let hung = blocks_of(BalconyKind::Brackets, &[]);
    assert!(named(&hung, "BalconyBracket").count() >= 6);
}

#[test]
fn a_balcony_takes_the_railing_style_asked_for() {
    let glass = blocks_of(
        BalconyKind::Slab,
        &[("RailingStyle", item("PlanRailingStyle", "Glass"))],
    );
    assert!(named(&glass, "Glass").count() >= 1);
    let metal = blocks_of(BalconyKind::Slab, &[]);
    assert_eq!(named(&metal, "Glass").count(), 0);
    // One unseen guard a side either way: the railing kit's for metal,
    // the balcony's own for the glass railing it builds itself.
    for blocks in [&glass, &metal] {
        assert_eq!(named(blocks, "RailGuard").count(), 3);
    }
}

#[test]
fn a_balcony_cant_go_on_an_inside_wall_or_wider_than_its_wall() {
    let (mut world, plan, _, id) = house(BalconyKind::Slab, &[("Width", Value::Number(30.0))]);
    let (p, layout) = read(&world, plan);
    let wide = p.balconies.iter().find(|b| b.id == id).unwrap();
    assert!(matches!(
        balcony_misfit(&p, &layout, wide),
        Some(BalconyMisfit::TooWide { .. })
    ));
    // A wall with the room on both sides.
    let inner = world.create(ClassName::PlanWall).unwrap();
    world.set_parent(inner, Some(plan)).unwrap();
    world
        .set_property(inner, "Start", Value::Vector2(Vector2::new(10.0, 0.0)))
        .unwrap();
    world
        .set_property(inner, "End", Value::Vector2(Vector2::new(10.0, 20.0)))
        .unwrap();
    world
        .set_property(id, "Wall", Value::Instance(Some(inner)))
        .unwrap();
    world.set_property(id, "Width", Value::Number(6.0)).unwrap();
    let (p, layout) = read(&world, plan);
    let on_inner = p.balconies.iter().find(|b| b.id == id).unwrap();
    assert_eq!(
        balcony_misfit(&p, &layout, on_inner),
        Some(BalconyMisfit::NotOutside)
    );
}

/// A deck on brackets is boards on a steel frame (wood by default, the
/// balcony's own Material when it's wood or metal), hung on welded
/// triangles: each an arm, a leg, a strut and a plate, no deeper than
/// about a third of the deck's depth.
#[test]
fn a_bracketed_deck_is_boards_on_a_steel_frame_on_short_welded_brackets() {
    let hung = blocks_of(BalconyKind::Brackets, &[]);
    let boards: Vec<_> = named(&hung, "BalconyBoard").collect();
    // 4 deep in boards 0.4 wide with gaps.
    assert!((8..=10).contains(&boards.len()), "{}", boards.len());
    for board in &boards {
        let Look::Part { material, .. } = &board.look else {
            panic!("a board is a part");
        };
        assert_eq!(*material, axcenity_core::Material::Wood);
    }
    assert!(named(&hung, "BalconyFrame").count() >= 4);
    let brackets: Vec<_> = named(&hung, "BalconyBracket").collect();
    assert_eq!(brackets.len() % 4, 0);
    let low = brackets
        .iter()
        .flat_map(|b| corners(b))
        .map(|p| p.y)
        .fold(f32::MAX, f32::min);
    let top = boards
        .iter()
        .flat_map(|b| corners(b))
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    assert!(
        top - low < 4.0 * 0.35 + 0.8,
        "brackets reach {} down",
        top - low
    );
}

/// Scroll brackets are swept round bars (an arm, a leg, the curled brace
/// and a volute) on a wall plate, under the deck and out from the wall no
/// further than it.
#[test]
fn scroll_brackets_are_iron_scrolls_under_the_deck_out_from_the_wall() {
    let welded = blocks_of(BalconyKind::Brackets, &[]);
    let hung = blocks_of(
        BalconyKind::Brackets,
        &[("Brackets", item("PlanBalconyBrackets", "Scroll"))],
    );
    let brackets: Vec<_> = named(&hung, "BalconyBracket").collect();
    // As many brackets as welded ones, each 4 bars and a plate.
    assert_eq!(
        brackets.len() / 5,
        named(&welded, "BalconyBracket").count() / 4
    );
    assert_eq!(brackets.len() % 5, 0);
    let bars = brackets
        .iter()
        .filter(|b| matches!(b.look, Look::Swept(_)))
        .count();
    assert_eq!(bars, brackets.len() / 5 * 4);
    let under = named(&hung, "BalconyBoard")
        .flat_map(corners)
        .map(|p| p.y)
        .fold(f32::MAX, f32::min);
    let points: Vec<Vec3> = brackets.iter().flat_map(|b| corners(b)).collect();
    // The wall's outside face is at z -0.5; the deck is 4 deep.
    let face = -0.5;
    let out = points.iter().map(|p| face - p.z).fold(f32::MIN, f32::max);
    let back = points.iter().map(|p| face - p.z).fold(f32::MAX, f32::min);
    let top = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    assert!((3.0..4.0).contains(&out), "the arm reaches {out} out");
    assert!(back > -0.005, "a bracket goes {back} into the wall");
    assert!(
        top <= under + 0.005,
        "a bracket stands {} over the boards",
        top - under
    );
}

/// A Juliet rail in front of a door stands in the door's reveal, its posts
/// against the jambs, rather than out from the wall.
#[test]
fn a_juliet_rail_is_fixed_into_the_doors_reveal() {
    let (mut world, plan, walls, id) = house(BalconyKind::Juliet, &[]);
    let door = crate::floor_plan_tests::opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [("Offset", 10.0), ("Width", 3.0)] {
        world
            .set_property(door, name, Value::Number(value))
            .unwrap();
    }
    let (p, layout) = read(&world, plan);
    let balcony = p.balconies.iter().find(|b| b.id == id).unwrap();
    let blocks = balcony_blocks(&p, &layout, balcony);
    assert!(named(&blocks, "Post").count() >= 2);
    assert_eq!(
        named(&blocks, "RailGuard").count(),
        1,
        "across the doorway"
    );
    for block in &blocks {
        for c in corners(block) {
            // Inside the wall (its outside face at z -0.5) and between
            // the jambs (x 8.5 to 11.5).
            assert!(c.z > -0.5 && c.z < 0.5, "{} at z {}", block.name, c.z);
            assert!((8.5..=11.5).contains(&c.x), "{} at x {}", block.name, c.x);
        }
    }
}

/// A glass railing is slim round posts with a round handrail on them and
/// clamped panes between, not a frame round each pane.
#[test]
fn a_glass_railing_is_clamped_panes_between_slim_round_posts() {
    let glass = blocks_of(
        BalconyKind::Slab,
        &[("RailingStyle", item("PlanRailingStyle", "Glass"))],
    );
    let posts = named(&glass, "Post").count();
    let panes = named(&glass, "Glass").count();
    assert!(posts >= 4 && panes >= 3, "{posts} posts, {panes} panes");
    assert_eq!(named(&glass, "RailClamp").count(), 4 * panes);
    assert_eq!(named(&glass, "Handrail").count(), 1);
    assert_eq!(named(&glass, "BottomRail").count(), 0);
    for post in named(&glass, "Post") {
        assert!(post.size.x < 0.15 && post.size.z < 0.15, "{:?}", post.size);
    }
}
