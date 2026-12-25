//! Ramps that join up into one run: each carries on from the one before's
//! top, with a level landing round every turn, and the run railed along
//! its sides as one (Paul 2026-12-25).

use axcenity_core::{ClassName, InstanceId, Value, Vector2, World};
use glam::{Vec2, Vec3};

use crate::building::{Block, Look};
use crate::floor_plan::{Plan, ramp_blocks, ramp_pieces, ramp_run};
use crate::floor_plan_tests::{floor_plan, make, parts};

fn point(x: f32, y: f32) -> Value {
    Value::Vector2(Vector2::new(x, y))
}

/// A ramp from `from` to `to` asked to climb `rise`.
fn ramp(
    world: &mut World,
    plan: InstanceId,
    from: (f32, f32),
    to: (f32, f32),
    rise: f64,
) -> InstanceId {
    let id = world.create(ClassName::PlanRamp).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    for (name, value) in [
        ("Start", point(from.0, from.1)),
        ("End", point(to.0, to.1)),
        ("Rise", Value::Number(rise)),
    ] {
        world.set_property(id, name, value).unwrap();
    }
    id
}

/// Every block the plan's ramps make.
fn blocks(world: &World, plan: InstanceId) -> Vec<Block> {
    let plan = Plan::of(world, plan).unwrap();
    plan.ramps
        .iter()
        .flat_map(|r| ramp_blocks(&plan, r))
        .collect()
}

/// Each swept handrail's path, on the plan with heights.
fn rail_paths(blocks: &[Block]) -> Vec<Vec<Vec3>> {
    blocks
        .iter()
        .filter(|b| b.name == "Handrail")
        .filter_map(|b| match &b.look {
            Look::Swept(swept) => Some(swept.path.iter().map(|&p| b.center + p).collect()),
            _ => None,
        })
        .collect()
}

/// The top of each landing block, by its middle on the plan.
fn landings(blocks: &[Block]) -> Vec<(Vec2, f32)> {
    blocks
        .iter()
        .filter(|b| b.name == "Landing")
        .map(|b| {
            (
                Vec2::new(b.center.x, b.center.z),
                b.center.y + b.size.y / 2.0,
            )
        })
        .collect()
}

#[test]
fn a_ramp_drawn_on_from_another_climbs_on_from_its_top_round_a_landing() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    // Up +Z for 30, then turning right along +X for 30.
    let first = ramp(&mut world, plan, (0.0, 0.0), (0.0, 30.0), 10.0);
    let second = ramp(&mut world, plan, (0.0, 30.0), (30.0, 30.0), 10.0);
    let drawn = Plan::of(&world, plan).unwrap();
    let pieces = ramp_pieces(&drawn.ramps);
    assert_eq!(pieces[0].after, Some(1));
    assert_eq!(pieces[1].before, Some(0));
    assert_eq!(ramp_run(&pieces, 1), vec![0, 1]);
    // Each climbs what fits at 1 in 12 less the shared landing, the
    // second from the first's top.
    assert!(
        pieces[0].climb > 2.0 && pieces[0].climb <= 2.2 + 1e-4,
        "{:?}",
        pieces[0]
    );
    assert!((pieces[1].foot - pieces[0].top()).abs() < 1e-4);
    // The landing at the turn: at least a landing's length (4.4) each way
    // it's walked, reaching to the corner's outside (2 past the point).
    let level = |p: &crate::floor_plan::RampPiece, at_end: bool| {
        let s = if at_end {
            p.stretches.last()
        } else {
            p.stretches.first()
        };
        s.map(|s| s.to - s.from).unwrap()
    };
    assert!(
        level(&pieces[0], true) >= 4.4 - 1e-3,
        "{:?}",
        pieces[0].stretches
    );
    assert!(
        level(&pieces[1], false) >= 4.4 - 1e-3,
        "{:?}",
        pieces[1].stretches
    );
    assert!((pieces[0].past_end - 2.0).abs() < 1e-3);
    // Never steeper than 1 in 12 anywhere.
    for piece in &pieces {
        for s in &piece.stretches {
            assert!(s.high - s.low <= (s.to - s.from) / 12.0 + 1e-4, "{s:?}");
        }
    }
    let made = blocks(&world, plan);
    let turn = landings(&made);
    assert!(
        turn.iter()
            .any(|(_, top)| (top - pieces[0].top()).abs() < 0.01),
        "{turn:?}"
    );
    // One railing a side through the turn: the outside round the corner
    // (at x -1.75 up to z 31.75, then along z 31.75), the inside cut short
    // at its corner (x 1.75, z 28.25); none across where people walk on.
    let paths = rail_paths(&made);
    assert_eq!(paths.len(), 2, "{paths:?}");
    let near = |p: Vec3, x: f32, z: f32| (p.x - x).abs() < 1e-2 && (p.z - z).abs() < 1e-2;
    assert!(
        paths
            .iter()
            .any(|path| path.iter().any(|&p| near(p, -1.75, 31.75))),
        "{paths:?}"
    );
    assert!(
        paths
            .iter()
            .any(|path| path.iter().any(|&p| near(p, 1.75, 28.25))),
        "{paths:?}"
    );
    // Made in the world: both are generators of their own pieces.
    make(&mut world);
    assert!(!parts(&world, &[first]).is_empty());
    assert!(!parts(&world, &[second]).is_empty());
}

#[test]
fn a_switchback_shares_one_railing_between_its_runs() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    // Up +Z, a short turn along +X as wide as the ramp, back down -Z
    // beside the first run.
    ramp(&mut world, plan, (0.0, 0.0), (0.0, 30.0), 10.0);
    ramp(&mut world, plan, (0.0, 30.0), (4.0, 30.0), 10.0);
    ramp(&mut world, plan, (4.0, 30.0), (4.0, 0.0), 10.0);
    let drawn = Plan::of(&world, plan).unwrap();
    let pieces = ramp_pieces(&drawn.ramps);
    // The short piece is all landing, at the first run's top; the last
    // run climbs on from there.
    assert!(pieces[1].climb.abs() < 1e-4);
    assert_eq!(pieces[1].stretches.len(), 1);
    assert!((pieces[2].foot - pieces[0].top()).abs() < 1e-4);
    assert!(pieces[2].top() > pieces[0].top() + 2.0);
    let made = blocks(&world, plan);
    let paths = rail_paths(&made);
    // No rail along the first run's inside (x 1.75): the higher run's
    // (x 2.25) is the one between them.
    let along = |x: f32| {
        paths
            .iter()
            .flatten()
            .filter(|p| (p.x - x).abs() < 1e-2 && p.z < 25.0)
            .count()
    };
    assert_eq!(along(1.75), 0, "{paths:?}");
    assert!(along(2.25) > 0, "{paths:?}");
    // The outside runs round the turn's far end in one railing.
    assert!(
        paths.iter().any(|path| {
            path.iter().any(|p| (p.x + 1.75).abs() < 1e-2)
                && path.iter().any(|p| (p.x - 5.75).abs() < 1e-2)
        }),
        "{paths:?}"
    );
    // No two posts side by side, at the turn's inside either.
    let posts: Vec<Vec3> = made
        .iter()
        .filter(|b| b.name == "Post")
        .map(|b| b.center)
        .collect();
    for (i, a) in posts.iter().enumerate() {
        for b in &posts[i + 1..] {
            assert!(
                Vec2::new(a.x - b.x, a.z - b.z).length() >= 1.0,
                "{a} {b}"
            );
        }
    }
}

#[test]
fn a_ramp_on_its_own_is_as_it_was() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    ramp(&mut world, plan, (0.0, 0.0), (0.0, 80.0), 5.0);
    let drawn = Plan::of(&world, plan).unwrap();
    let pieces = ramp_pieces(&drawn.ramps);
    assert_eq!(pieces[0].stretches, drawn.ramps[0].stretches());
    assert_eq!((pieces[0].past_start, pieces[0].past_end), (0.0, 0.0));
    let made = blocks(&world, plan);
    assert_eq!(rail_paths(&made).len(), 2);
}

#[test]
fn a_ramp_drawn_up_from_the_ground_stops_level_with_the_floor() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    // A first run from 3 below the floor: 2.2 up over 30 at 1 in 12.
    let first = ramp(&mut world, plan, (0.0, 0.0), (0.0, 30.0), 2.2);
    world
        .set_property(first, "Base", Value::Number(-3.0))
        .unwrap();
    let drawn = Plan::of(&world, plan).unwrap();
    // Drawn on round a right turn: it climbs only what's left to the
    // floor, and the run climbs 3 in all.
    let on = crate::floor_plan::draw_ramp_on(
        &drawn,
        plan,
        Vec2::new(0.0, 30.0),
        Vec2::new(30.0, 30.0),
        0.0,
    );
    let pieces = ramp_pieces(&drawn.ramps);
    let left = 3.0 - pieces[0].climb;
    assert!(on.climb > 0.0 && on.rise <= left + 1e-3, "{on:?}");
    assert!(on.along >= 12.0 - 1e-3, "{on:?}");
    assert!(on.total <= 3.0 + 1e-3, "{on:?}");
    // From the floor, it climbs what fits.
    let fresh = crate::floor_plan::draw_ramp_on(
        &drawn,
        plan,
        Vec2::new(50.0, 0.0),
        Vec2::new(50.0, 30.0),
        0.0,
    );
    assert!(
        (fresh.climb - 2.2).abs() < 1e-3 && (fresh.total - 2.2).abs() < 1e-3,
        "{fresh:?}"
    );
}
