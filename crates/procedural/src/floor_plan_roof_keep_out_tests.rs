//! A roof keeps out of a chimney's stack (`floor_plan/roof_keep_out.rs`):
//! its slabs are cut round it, and its eaves stop short of it.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::{Vec2, Vec3};

use crate::building::Block;
use crate::floor_plan::{Layout, Plan, chimney_footprint, roof_blocks};
use crate::floor_plan_tests::{floor_plan, wall};
use crate::roof_sweep_tests::triangles;

/// A 30 by 20 house with a gable roof whose ridge runs along X (the
/// eaves along Z 0 and 20, the gables at X 0 and 30), and a chimney at
/// `at` unless it's None.
fn house(at: Option<(f32, f32)>) -> (World, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    for (a, b) in [
        ((0.0, 0.0), (30.0, 0.0)),
        ((30.0, 0.0), (30.0, 20.0)),
        ((30.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        wall(&mut world, plan, a, b);
    }
    let roof = world.create(ClassName::PlanRoof).unwrap();
    let gable = Value::EnumItem(EnumItem {
        enum_name: "PlanRoofShape".to_owned(),
        item: "Gable".to_owned(),
    });
    world.set_property(roof, "Shape", gable).unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    if let Some((x, z)) = at {
        let chimney = world.create(ClassName::PlanChimney).unwrap();
        world
            .set_property(chimney, "Point", Value::Vector2(Vector2::new(x, z)))
            .unwrap();
        world.set_parent(chimney, Some(plan)).unwrap();
    }
    (world, plan)
}

/// The roof's blocks and the chimney's stack on the plan (none without
/// one).
fn made(at: Option<(f32, f32)>) -> (Vec<Block>, Vec<Vec2>) {
    let (world, plan) = house(at);
    let read = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&read);
    let roof = &read.roofs[0];
    let blocks = roof_blocks(&read, &layout.roof_outlines(&read, roof), roof);
    let stack = read
        .chimneys
        .first()
        .and_then(|chimney| chimney_footprint(&read, &layout, chimney))
        .map(|(corners, _)| corners.to_vec())
        .unwrap_or_default();
    (blocks, stack)
}

/// Whether a ray straight down at `p` on the plan meets any block named
/// `name`.
fn covered(blocks: &[Block], name: &str, p: Vec2) -> bool {
    blocks
        .iter()
        .filter(|b| b.name == name)
        .flat_map(triangles)
        .any(|[a, b, c]| {
            let flat = |v: Vec3| Vec2::new(v.x, v.z);
            let (a, b, c) = (flat(a), flat(b), flat(c));
            let side = |p0: Vec2, p1: Vec2| (p1 - p0).perp_dot(p - p0);
            let (x, y, z) = (side(a, b), side(b, c), side(c, a));
            let twice = (b - a).perp_dot(c - a).abs();
            twice > 1e-6
                && ((x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0))
        })
}

/// The stack's middle, and its box (least and most corner) on the plan.
fn box_of(stack: &[Vec2]) -> (Vec2, Vec2, Vec2) {
    let low = stack.iter().copied().fold(Vec2::MAX, Vec2::min);
    let high = stack.iter().copied().fold(Vec2::MIN, Vec2::max);
    ((low + high) / 2.0, low, high)
}

/// The points along the edges of `name`'s pieces (a long straight one
/// has no corner where it would pass through) that are inside the
/// stack's box, more than `margin` in from its sides.
fn inside(blocks: &[Block], name: &str, stack: &[Vec2], margin: f32) -> usize {
    let (_, low, high) = box_of(stack);
    blocks
        .iter()
        .filter(|b| b.name == name)
        .flat_map(triangles)
        .flat_map(|t| {
            (0..3).flat_map(move |i| {
                (0..=16).map(move |k| t[i].lerp(t[(i + 1) % 3], k as f32 / 16.0))
            })
        })
        .filter(|p| {
            p.x > low.x + margin
                && p.x < high.x - margin
                && p.z > low.y + margin
                && p.z < high.y - margin
        })
        .count()
}

fn count(blocks: &[Block], name: &str) -> usize {
    blocks.iter().filter(|b| b.name == name).count()
}

#[test]
fn a_roof_is_cut_round_a_chimney_coming_up_through_it() {
    // On the front slope, well up from the eave.
    let (blocks, stack) = made(Some((10.0, 6.0)));
    let (middle, low, high) = box_of(&stack);
    assert!(
        !covered(&blocks, "Roof", middle),
        "a slab runs on through the stack"
    );
    assert!(!covered(&blocks, "RoofLining", middle));
    // Just outside each side it's roofed as before.
    for p in [
        Vec2::new(low.x - 0.1, middle.y),
        Vec2::new(high.x + 0.1, middle.y),
        Vec2::new(middle.x, low.y - 0.1),
        Vec2::new(middle.x, high.y + 0.1),
    ] {
        assert!(covered(&blocks, "Roof", p), "no slab at {p}");
    }
    // The eaves don't come near it, so they're as they were.
    let (plain, _) = made(None);
    for name in ["Fascia", "Gutter", "GutterCap", "Soffit", "Downspout"] {
        assert_eq!(count(&blocks, name), count(&plain, name), "{name}");
    }
}

#[test]
fn the_eaves_stop_at_the_sides_of_a_chimney_against_an_eave_wall() {
    // Outside the front wall, under its eave.
    let (blocks, stack) = made(Some((15.0, -1.0)));
    let (plain, _) = made(None);
    let (middle, low, high) = box_of(&stack);
    // Nothing runs on through the brick.
    for name in [
        "Fascia",
        "DripEdge",
        "Gutter",
        "GutterHanger",
        "Soffit",
        "Rafter",
    ] {
        assert_eq!(
            inside(&blocks, name, &stack, 0.05),
            0,
            "{name} runs through the stack"
        );
    }
    assert!(
        !covered(&blocks, "Roof", middle),
        "the eave's slab runs through the stack"
    );
    // The front eave is two runs now, either side of it, each gutter
    // capped where it ends against the brick.
    let on_front = |name: &str, side: f32| {
        blocks
            .iter()
            .filter(|b| b.name == name)
            .flat_map(triangles)
            .flatten()
            .any(|p| p.z < -0.5 && (p.x - middle.x) * side > (high.x - low.x) / 2.0)
    };
    for name in ["Fascia", "Gutter", "Soffit"] {
        assert!(
            on_front(name, -1.0) && on_front(name, 1.0),
            "{name} on both sides"
        );
    }
    assert_eq!(count(&blocks, "GutterCap"), count(&plain, "GutterCap") + 2);
    // The back eave is as it was.
    let back = |blocks: &[Block]| {
        blocks
            .iter()
            .filter(|b| b.name == "Fascia")
            .flat_map(triangles)
            .flatten()
            .filter(|p| p.z > 20.0)
            .count()
    };
    assert_eq!(back(&blocks), back(&plain));
}

#[test]
fn a_rake_board_stops_at_the_sides_of_a_chimney_against_a_gable_wall() {
    // Outside the left gable wall, part way up the front slope.
    let (blocks, stack) = made(Some((-1.0, 6.0)));
    let (plain, _) = made(None);
    let (_, low, high) = box_of(&stack);
    // Without the chimney the board runs where its stack stands.
    assert!(inside(&plain, "Rake", &stack, 0.05) > 0);
    assert_eq!(
        inside(&blocks, "Rake", &stack, 0.05),
        0,
        "the rake board runs through the stack"
    );
    // It's there either side of it, up and down the slope.
    let beside = |below: bool| {
        blocks
            .iter()
            .filter(|b| b.name == "Rake")
            .flat_map(triangles)
            .flatten()
            .any(|p| p.x < 0.5 && if below { p.z < low.y } else { p.z > high.y })
    };
    assert!(beside(true) && beside(false), "a rake board each side");
    assert_eq!(count(&blocks, "Rake"), count(&plain, "Rake") + 1);
}
