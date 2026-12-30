//! World building stage 3: a PlanStair's steps (straight, L, U, spiral),
//! and a level above (a FloorPlan inside another) with stairwells over
//! the stairs below.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3, World};
use glam::Vec3;

use crate::floor_plan_tests::{floor_plan, make, parts, room, square, volume};

fn set(world: &mut World, id: InstanceId, properties: &[(&'static str, Value)]) {
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
}

fn point(x: f32, y: f32) -> Value {
    Value::Vector2(Vector2::new(x, y))
}

fn shape(name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanStairShape".to_owned(),
        item: name.to_owned(),
    })
}

fn stair(world: &mut World, plan: InstanceId, properties: &[(&'static str, Value)]) -> InstanceId {
    let id = world.create(ClassName::PlanStair).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    set(world, id, properties);
    id
}

fn named(made: &[(String, Vec3, Vec3, bool)], name: &str) -> Vec<(String, Vec3, Vec3, bool)> {
    made.iter().filter(|(n, ..)| n == name).cloned().collect()
}

/// The top of each of `steps`, lowest first.
fn tops(steps: &[(String, Vec3, Vec3, bool)]) -> Vec<f32> {
    let mut tops: Vec<f32> = steps.iter().map(|(_, c, s, _)| c.y + s.y / 2.0).collect();
    tops.sort_by(f32::total_cmp);
    tops
}

#[test]
fn straight_stairs_climb_to_the_floor_above_in_even_steps() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = stair(
        &mut world,
        plan,
        &[("Start", point(0.0, 0.0)), ("End", point(0.0, 12.0))],
    );
    make(&mut world);
    let steps = named(&parts(&world, &[id]), "Step");
    // 10 of wall and 1 of floor in risers of at most 0.75: 15 risers, the
    // last up onto the floor above, so 14 steps.
    assert_eq!(steps.len(), 14);
    let riser = 11.0 / 15.0;
    for (k, top) in tops(&steps).into_iter().enumerate() {
        assert!((top - riser * (k + 1) as f32).abs() < 1e-3, "{k}: {top}");
    }
    // Solid, standing on the floor, 4 wide over the 12 of the run.
    let run: f32 = steps.iter().map(|(_, _, s, _)| s.x).sum();
    assert!((run - 12.0).abs() < 1e-3, "{run}");
    for (_, center, size, _) in &steps {
        assert!((center.y - size.y / 2.0).abs() < 1e-3);
        assert!((size.z - 4.0).abs() < 1e-3, "{size}");
    }
}

#[test]
fn l_and_u_stairs_turn_at_a_landing_half_way_up() {
    for (name, turn) in [("L", "Left"), ("L", "Right"), ("U", "Left")] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let turn_value = Value::EnumItem(EnumItem {
            enum_name: "PlanStairTurn".to_owned(),
            item: turn.to_owned(),
        });
        let id = stair(
            &mut world,
            plan,
            &[
                ("Start", point(0.0, 0.0)),
                ("End", point(0.0, 6.0)),
                ("Shape", shape(name)),
                ("Turn", turn_value),
            ],
        );
        make(&mut world);
        let made = parts(&world, &[id]);
        let steps = named(&made, "Step");
        let landing = named(&made, "Landing");
        // 15 risers: 13 steps, the landing, and the last riser.
        assert_eq!((steps.len(), landing.len()), (13, 1), "{name} {turn}");
        let riser = 11.0 / 15.0;
        let landing_top = landing[0].1.y + landing[0].2.y / 2.0;
        assert!((landing_top - 7.0 * riser).abs() < 1e-3, "{landing_top}");
        // Going up +Y on the plan (down the screen), a left turn heads
        // to +X.
        let upper: Vec<_> = steps
            .iter()
            .filter(|(_, c, s, _)| c.y + s.y / 2.0 > landing_top)
            .collect();
        assert_eq!(upper.len(), 7);
        let sign = if turn == "Left" { 1.0 } else { -1.0 };
        for (_, center, ..) in upper {
            assert!(center.x * sign > 1.9, "{name} {turn}: {center}");
            if name == "U" {
                // Running back down beside the first flight.
                assert!(center.z < 6.0, "{center}");
            }
        }
    }
}

#[test]
fn a_spiral_winds_once_round_its_post() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(3.0, 0.0)),
            ("Shape", shape("Spiral")),
        ],
    );
    make(&mut world);
    let made = parts(&world, &[id]);
    let steps = named(&made, "Step");
    assert_eq!(steps.len(), 14);
    let post = &named(&made, "Post")[0];
    assert!((post.2.y - 11.0).abs() < 1e-3);
    for (_, center, size, _) in &steps {
        // Thin treads, reaching from the post to 3 out.
        assert!((size.y - 0.3).abs() < 1e-3, "{size}");
        let out = (center.x * center.x + center.z * center.z).sqrt();
        assert!((out - (0.3 + 3.0) / 2.0).abs() < 1e-3, "{out}");
    }
}

/// A square house with a room and straight stairs, and the level above
/// it, with its own square and room.
fn two_levels() -> (World, InstanceId, InstanceId, InstanceId, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let below = room(&mut world, plan, (10.0, 10.0));
    world
        .set_property(below, "Ceiling", Value::Bool(true))
        .unwrap();
    let id = stair(
        &mut world,
        plan,
        &[("Start", point(4.0, 4.0)), ("End", point(4.0, 16.0))],
    );
    let upper = floor_plan(&mut world);
    world.set_parent(upper, Some(plan)).unwrap();
    world
        .set_property(
            upper,
            "Position",
            Value::Vector3(Vector3::new(0.0, 11.0, 0.0)),
        )
        .unwrap();
    square(&mut world, upper);
    let above = room(&mut world, upper, (10.0, 10.0));
    make(&mut world);
    (world, below, above, id, upper)
}

#[test]
fn the_level_above_leaves_a_stairwell_over_the_stairs() {
    let (world, below, above, ..) = two_levels();
    // 19 x 19 inside the walls, less the stairs' 4 x 12, 1 thick.
    let floor = named(&parts(&world, &[above]), "Floor");
    assert!(
        (volume(&floor) - (361.0 - 48.0)).abs() < 0.05,
        "{}",
        volume(&floor)
    );
    for (_, center, ..) in &floor {
        assert!((center.y - 10.5).abs() < 1e-3, "{center}");
    }
    // The ceiling below has the same hole.
    let ceiling = named(&parts(&world, &[below]), "Ceiling");
    assert!(
        (volume(&ceiling) - (361.0 - 48.0)).abs() < 0.05,
        "{}",
        volume(&ceiling)
    );
    // The floor below has none.
    let floor = named(&parts(&world, &[below]), "Floor");
    assert!((volume(&floor) - 361.0).abs() < 0.05);
}

#[test]
fn the_walls_above_stand_on_the_walls_below() {
    let (world, ..) = two_levels();
    let plan = world.get(world.workspace()).unwrap().children()[0];
    let level = |plan: InstanceId| -> (f32, f32) {
        let walls: Vec<InstanceId> = world
            .get(plan)
            .unwrap()
            .children()
            .iter()
            .copied()
            .filter(|&id| world.get(id).unwrap().class() == ClassName::PlanWall)
            .collect();
        let made = parts(&world, &walls);
        made.iter().fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(low, high), (_, c, s, w)| {
                let tall = if *w { s.x } else { s.y };
                (low.min(c.y - tall / 2.0), high.max(c.y + tall / 2.0))
            },
        )
    };
    let upper = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).unwrap().class() == ClassName::FloorPlan)
        .unwrap();
    let (low, high) = level(plan);
    let (upper_low, upper_high) = level(upper);
    assert!(
        (low + 1.0).abs() < 1e-3 && (high - 10.0).abs() < 1e-3,
        "{low} {high}"
    );
    assert!((upper_low - 10.0).abs() < 1e-3 && (upper_high - 21.0).abs() < 1e-3);
}

#[test]
fn moving_the_stairs_moves_the_stairwell_above() {
    let (mut world, _, above, id, _) = two_levels();
    let before = world.get(above).unwrap().children().to_vec();
    set(
        &mut world,
        id,
        &[("Shape", shape("Spiral")), ("End", point(6.0, 4.0))],
    );
    make(&mut world);
    assert_ne!(world.get(above).unwrap().children(), before.as_slice());
    // A spiral 2 out from its post: a 4 x 4 hole.
    let floor = named(&parts(&world, &[above]), "Floor");
    assert!(
        (volume(&floor) - (361.0 - 16.0)).abs() < 0.05,
        "{}",
        volume(&floor)
    );
}

#[test]
fn flights_through_points_share_the_climb_with_landings_between() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    // Up 8, a quarter turn, across 8, a quarter turn back, up 8.
    let points = [(0.0, 0.0), (0.0, 8.0), (8.0, 8.0), (8.0, 16.0)];
    let flights: Vec<InstanceId> = points
        .windows(2)
        .map(|pair| {
            stair(
                &mut world,
                plan,
                &[
                    ("Start", point(pair[0].0, pair[0].1)),
                    ("End", point(pair[1].0, pair[1].1)),
                ],
            )
        })
        .collect();
    make(&mut world);
    let made = parts(&world, &flights);
    // 11 up in 15 risers all 11/15 tall, shared by the flights' runs (6,
    // 4 and 6 once the landings take their ends): 6, 4 and 5 risers, the
    // last of each up onto a landing or the floor above.
    let riser = 11.0 / 15.0;
    let steps = named(&made, "Step");
    assert_eq!(steps.len(), 5 + 3 + 4);
    let mut expected: Vec<f32> = (1..=5)
        .chain(7..=9)
        .chain(11..=14)
        .map(|k| k as f32 * riser)
        .collect();
    expected.sort_by(f32::total_cmp);
    for (top, want) in tops(&steps).into_iter().zip(expected) {
        assert!((top - want).abs() < 1e-3, "{top} {want}");
    }
    // A square landing 4 x 4 at each turn, filling the corner, as high as
    // the next flight's foot.
    let landings = named(&made, "Landing");
    let mut heights: Vec<f32> = landings
        .iter()
        .map(|(_, c, s, _)| c.y + s.y / 2.0)
        .collect();
    heights.sort_by(f32::total_cmp);
    heights.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    assert_eq!(heights.len(), 2, "{heights:?}");
    assert!((heights[0] - 6.0 * riser).abs() < 1e-3);
    assert!((heights[1] - 10.0 * riser).abs() < 1e-3);
    assert!(
        (volume(&landings) - 16.0 * (6.0 + 10.0) * riser).abs() < 0.05,
        "{}",
        volume(&landings)
    );
    // Nothing of a flight under the landing at its top.
    for (_, center, ..) in &steps {
        let at = glam::Vec2::new(center.x, center.z);
        for corner in [glam::Vec2::new(0.0, 8.0), glam::Vec2::new(8.0, 8.0)] {
            assert!((at - corner).abs().max_element() >= 2.0 - 1e-3, "{center}");
        }
    }
}

#[test]
fn a_flight_with_its_own_rise_keeps_it_and_the_rest_share_what_is_left() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let low = stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(0.0, 8.0)),
            ("Rise", Value::Number(3.0)),
        ],
    );
    let high = stair(
        &mut world,
        plan,
        &[("Start", point(0.0, 8.0)), ("End", point(0.0, 20.0))],
    );
    make(&mut world);
    // 3 in 4 risers of 0.75, then the other 8 in 11 of 8/11.
    let low_steps = tops(&named(&parts(&world, &[low]), "Step"));
    assert_eq!(low_steps.len(), 3);
    assert!((low_steps[2] - 2.25).abs() < 1e-3, "{low_steps:?}");
    let high_steps = tops(&named(&parts(&world, &[high]), "Step"));
    assert_eq!(high_steps.len(), 10);
    assert!(
        (high_steps[0] - (3.0 + 8.0 / 11.0)).abs() < 1e-3,
        "{high_steps:?}"
    );
    // The landing between is at the low flight's top, straight on, as
    // deep as the stairs are wide.
    let landing = named(&parts(&world, &[low]), "Landing");
    assert!(
        (volume(&landing) - 16.0 * 3.0).abs() < 0.01,
        "{}",
        volume(&landing)
    );
    // The floor above needs no hole over the low flight and its landing,
    // 8 under it: more headroom than anyone needs.
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let wells = |id: InstanceId| read.stairs.iter().find(|s| s.id == id).unwrap().wells();
    assert!(wells(low).is_empty());
    assert_eq!(wells(high).len(), 1);
}

#[test]
fn a_loop_of_flights_is_still_stairs() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let corners = [
        (0.0, 0.0),
        (0.0, 10.0),
        (10.0, 10.0),
        (10.0, 0.0),
        (0.0, 0.0),
    ];
    let flights: Vec<InstanceId> = corners
        .windows(2)
        .map(|pair| {
            stair(
                &mut world,
                plan,
                &[
                    ("Start", point(pair[0].0, pair[0].1)),
                    ("End", point(pair[1].0, pair[1].1)),
                ],
            )
        })
        .collect();
    make(&mut world);
    let steps = tops(&named(&parts(&world, &flights), "Step"));
    assert!(!steps.is_empty());
    assert!(*steps.last().unwrap() < 11.0);
}

fn railing(name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanStairRailing".to_owned(),
        item: name.to_owned(),
    })
}

#[test]
fn straight_stairs_railings_follow_the_steps_on_the_sides_asked() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(0.0, 12.0)),
            ("Railing", railing("Both")),
        ],
    );
    make(&mut world);
    let made = parts(&world, &[id]);
    // The steps are as they were.
    assert_eq!(named(&made, "Step").len(), 14);
    // A handrail up each side, 3 above the steps' front edges: from a
    // riser up at the foot to the floor above at the top.
    let rails = named(&made, "Handrail");
    assert_eq!(rails.len(), 2);
    let riser = 11.0 / 15.0;
    // Its line is the top of its cap; the rail (77 mm deep, square to
    // the slope) hangs under it.
    let slope = (11.0f32 - riser).atan2(12.0);
    let depth = 77.0 / 350.0 * slope.cos();
    // It runs from the middle of the post on the floor in front of the
    // first riser to the middle of the one on the top tread, each 0.25
    // (half a post's foot) from the steps' ends.
    let foot = 0.2 + 18.0 / 350.0;
    let nose = |z: f32| riser + z * slope.tan() + 3.0;
    for (_, center, size, _) in &rails {
        assert!(
            (center.y - (nose(-foot) + nose(12.0 - foot)) / 2.0 + depth / 2.0).abs() < 1e-2,
            "{center}"
        );
        // One cap rail 120 mm across, swept from end to end.
        assert!((size.z - 12.0).abs() < 0.3, "{size}");
        assert!((size.x - 120.0 / 350.0).abs() < 0.02, "{size}");
        // Half a post's foot (0.25) in from the side.
        assert!(
            (center.x.abs() - (2.0 - 0.2 - 18.0 / 350.0)).abs() < 1e-3,
            "{center}"
        );
    }
    // Two balusters on each of the 14 steps, each side, but where the
    // top post stands on the top step; a post at each end of each side.
    assert_eq!(named(&made, "Baluster").len(), (2 * 14 - 1) * 2);
    assert_eq!(named(&made, "Post").len(), 4);
    // Just the left: going up +Z with Y down on the plan, that's +X.
    set(&mut world, id, &[("Railing", railing("Left"))]);
    make(&mut world);
    let rails = named(&parts(&world, &[id]), "Handrail");
    assert_eq!(rails.len(), 1);
    assert!(rails[0].1.x > 0.0, "{}", rails[0].1);
    // None by default.
    set(&mut world, id, &[("Railing", railing("None"))]);
    make(&mut world);
    assert!(named(&parts(&world, &[id]), "Handrail").is_empty());
}

#[test]
fn a_turning_landing_is_railed_round_its_outside() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let both = [("Railing", railing("Both"))];
    let first = stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(0.0, 8.0)),
            both[0].clone(),
        ],
    );
    let second = stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 8.0)),
            ("End", point(8.0, 8.0)),
            both[0].clone(),
        ],
    );
    make(&mut world);
    // Turning towards +X is a left turn: the landing's two open edges are
    // on the right, its outside.
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let edges = &read.stairs[0].flight.landing_edges;
    assert_eq!(edges.len(), 2, "{edges:?}");
    assert!(edges.iter().all(|(_, _, left)| !left), "{edges:?}");
    // A rail up each side of each flight; the outside one carries on
    // round the landing's two open edges at its top, in one piece.
    let made = parts(&world, &[first]);
    let top = named(&made, "Landing")
        .iter()
        .map(|(_, c, s, _)| c.y + s.y / 2.0)
        .fold(0.0, f32::max);
    let paths = rail_paths(&crate::floor_plan::stair_blocks(&read.stairs[0]));
    assert_eq!(paths.len(), 2, "{paths:?}");
    let round = paths.iter().find(|path| path.len() > 2).unwrap();
    let level = round
        .iter()
        .filter(|p| (p.y - (top + 3.0)).abs() < 1e-3)
        .count();
    // Level from its flight's top on round the landing's corners.
    assert!(level >= 4, "{round:?}");
    assert_eq!(
        rail_paths(&crate::floor_plan::stair_blocks(&read.stairs[1])).len(),
        2
    );
    assert!(!named(&parts(&world, &[second]), "Handrail").is_empty());
}

#[test]
fn l_u_and_spiral_stairs_get_railings_too() {
    // Each flight's rails, the outside ones carrying on round the
    // landings in one piece with the flight below.
    for (name, rails) in [("L", 4), ("U", 4)] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let id = stair(
            &mut world,
            plan,
            &[
                ("Start", point(0.0, 0.0)),
                ("End", point(0.0, 6.0)),
                ("Shape", shape(name)),
                ("Railing", railing("Both")),
            ],
        );
        make(&mut world);
        assert!(!named(&parts(&world, &[id]), "Handrail").is_empty());
        let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
        let runs = rail_paths(&crate::floor_plan::stair_blocks(&read.stairs[0]));
        assert_eq!(runs.len(), rails, "{name}: {runs:?}");
    }
    // A spiral winding left has its post on the left going up: its
    // railing is round the outside, on the right.
    for (side, has) in [("Right", true), ("Left", false)] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let id = stair(
            &mut world,
            plan,
            &[
                ("Start", point(0.0, 0.0)),
                ("End", point(3.0, 0.0)),
                ("Shape", shape("Spiral")),
                ("Railing", railing(side)),
            ],
        );
        make(&mut world);
        let made = parts(&world, &[id]);
        assert_eq!(!named(&made, "Handrail").is_empty(), has, "{side}");
        if has {
            assert_eq!(named(&made, "Baluster").len(), named(&made, "Step").len());
        }
    }
}

#[test]
fn a_railing_of_its_own_stands_on_the_floor_and_shares_posts_where_railings_meet() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let railing = |world: &mut World, a: (f32, f32), b: (f32, f32)| {
        let id = world.create(ClassName::PlanRailing).unwrap();
        world.set_parent(id, Some(plan)).unwrap();
        set(
            world,
            id,
            &[("Start", point(a.0, a.1)), ("End", point(b.0, b.1))],
        );
        id
    };
    let first = railing(&mut world, (0.0, 0.0), (10.0, 0.0));
    let second = railing(&mut world, (10.0, 0.0), (10.0, 6.0));
    make(&mut world);
    let made = parts(&world, &[first]);
    // A level handrail 3 up (the top of its 77 mm deep cap rail), 10
    // long; balusters at most 0.39 apart, evenly between the posts.
    let depth = 77.0 / 350.0;
    let rails = named(&made, "Handrail");
    assert_eq!(rails.len(), 1);
    assert!(
        (rails[0].1.y - (3.0 - depth / 2.0)).abs() < 2e-3,
        "{}",
        rails[0].1
    );
    assert!((rails[0].2.x - 10.0).abs() < 1e-3, "{}", rails[0].2);
    // A post in the middle (no more than 8 ft between posts), and in
    // each bay every gap (posts' faces too) the same, and under 100 mm.
    let xs: Vec<f32> = named(&made, "Baluster").iter().map(|b| b.1.x).collect();
    assert_eq!(xs.len(), 24);
    let half = 19.0 / 350.0;
    for (from, to) in [(0.2, 4.8), (5.2, 9.8)] {
        let mut bay: Vec<f32> = xs.iter().copied().filter(|&x| x > from && x < to).collect();
        assert_eq!(bay.len(), 12);
        bay.sort_by(f32::total_cmp);
        bay.insert(0, from - half);
        bay.push(to + half);
        let gaps: Vec<f32> = bay
            .windows(2)
            .map(|w| (w[1] - w[0] - 2.0 * half) * 350.0)
            .collect();
        for gap in &gaps {
            assert!((gap - gaps[0]).abs() < 0.5 && *gap < 100.0, "{gaps:?} mm");
        }
    }
    // Its own posts at its Start and in its middle; the corner's post
    // is the second's.
    assert_eq!(named(&made, "Post").len(), 2);
    assert_eq!(named(&parts(&world, &[second]), "Post").len(), 2);
    // Up on a balcony, 4 up.
    set(&mut world, first, &[("Base", Value::Number(4.0))]);
    make(&mut world);
    let rails = named(&parts(&world, &[first]), "Handrail");
    assert!(
        (rails[0].1.y - (7.0 - depth / 2.0)).abs() < 2e-3,
        "{}",
        rails[0].1
    );
}

/// Every handrail end in `blocks` is at a post (within half a post,
/// seen from above, and no higher than its top), except those in `free`.
fn rails_end_at_posts(blocks: &[crate::building::Block]) -> Vec<Vec3> {
    let posts: Vec<&crate::building::Block> = blocks.iter().filter(|b| b.name == "Post").collect();
    let mut loose = Vec::new();
    for rail in blocks.iter().filter(|b| b.name == "Handrail") {
        let crate::building::Look::Swept(swept) = &rail.look else {
            panic!("a handrail is swept: {rail:?}");
        };
        let ends = [swept.path.first(), swept.path.last()];
        for end in ends.into_iter().flatten().map(|&p| rail.center + p) {
            let held = posts.iter().any(|post| {
                let flat = glam::Vec2::new(end.x - post.center.x, end.z - post.center.z);
                flat.abs().max_element() <= post.size.x / 2.0 + 0.05
                    && end.y <= post.center.y + post.size.y / 2.0 + 0.05
            });
            if !held {
                loose.push(end);
            }
        }
    }
    loose
}

#[test]
fn railings_meet_at_posts_round_landings() {
    let both = ("Railing", railing("Both"));
    // A run turning a quarter at a landing, and an L and a U.
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(0.0, 8.0)),
            both.clone(),
        ],
    );
    stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 8.0)),
            ("End", point(8.0, 8.0)),
            both.clone(),
        ],
    );
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let blocks: Vec<_> = read
        .stairs
        .iter()
        .flat_map(crate::floor_plan::stair_blocks)
        .collect();
    // The second flight's foot is the first's landing: its posts are the
    // first's, so look at both together.
    let loose = rails_end_at_posts(&blocks);
    assert!(loose.is_empty(), "{loose:?}");
    for name in ["L", "U"] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        stair(
            &mut world,
            plan,
            &[
                ("Start", point(0.0, 0.0)),
                ("End", point(0.0, 6.0)),
                ("Shape", shape(name)),
                both.clone(),
            ],
        );
        let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
        let loose = rails_end_at_posts(&crate::floor_plan::stair_blocks(&read.stairs[0]));
        assert!(loose.is_empty(), "{name}: {loose:?}");
    }
}

#[test]
fn open_stairs_are_treads_on_stringers_with_landings_on_posts() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let open = ("Solid", Value::Bool(false));
    let first = stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(0.0, 8.0)),
            open.clone(),
        ],
    );
    stair(
        &mut world,
        plan,
        &[("Start", point(0.0, 8.0)), ("End", point(8.0, 8.0)), open],
    );
    make(&mut world);
    let made = parts(&world, &[first]);
    // Each step just a tread, nothing under it to the floor.
    let steps = named(&made, "Step");
    assert!(!steps.is_empty());
    for (_, _, size, _) in &steps {
        assert!((size.y - 0.3).abs() < 1e-3, "{size}");
    }
    // A stringer each side under them, and the landing a slab on four
    // posts.
    assert_eq!(named(&made, "Stringer").len(), 2);
    let landing = named(&made, "Landing");
    assert!(
        landing.iter().all(|(_, _, s, _)| s.y <= 0.5 + 1e-3),
        "{landing:?}"
    );
    assert_eq!(named(&made, "Support").len(), 4);
}

#[test]
fn a_railing_sloping_up_to_its_end_keeps_its_balusters_upright_under_the_rail() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = world.create(ClassName::PlanRailing).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    set(
        &mut world,
        id,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(10.0, 0.0)),
            ("Rise", Value::Number(5.0)),
        ],
    );
    make(&mut world);
    let made = parts(&world, &[id]);
    // Its rail's middle is half way up, 3 over the slope there.
    // (Its line is the top of its cap rail, which hangs 77 mm under it.)
    let rail = &named(&made, "Handrail")[0];
    let sec = 5.0f32.hypot(10.0) / 10.0;
    let depth = 77.0 / 350.0;
    assert!(
        (rail.1.y - (2.5 + 3.0 - depth / sec / 2.0)).abs() < 2e-3,
        "{}",
        rail.1
    );
    // Each baluster stands upright on the bottom rail (38 mm, 64 mm over
    // the slope under it) and reaches up into the top rail, 3 mm into each.
    let bottom = (64.0 + 38.0 * sec - 3.0) / 350.0;
    let top = 3.0 - (depth * sec) + 3.0 / 350.0;
    let balusters = named(&made, "Baluster");
    assert!(balusters.len() > 20);
    for (_, at, size, _) in balusters {
        let floor = at.x / 10.0 * 5.0;
        assert!(
            (at.y - size.y / 2.0 - floor - bottom).abs() < 1e-3,
            "{at} {size}"
        );
        assert!((size.y - (top - bottom)).abs() < 1e-3);
    }
    // A bottom rail along it, and a post in its middle: no bay is long
    // enough to need a block holding the bottom rail up.
    assert_eq!(named(&made, "BottomRail").len(), 1);
    assert_eq!(named(&made, "Post").len(), 3);
    assert_eq!(named(&made, "RailSupport").len(), 0);
    // Its End's post stands 5 up.
    let posts = named(&made, "Post");
    let end = posts.iter().find(|(_, at, ..)| at.x > 5.0).unwrap();
    assert!((end.1.y - end.2.y / 2.0 - 5.0).abs() < 1e-3, "{:?}", end);
}

#[test]
fn stairs_on_a_base_start_up_there_and_climb_the_rest_to_the_floor_above() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(0.0, 8.0)),
            ("Base", Value::Number(3.0)),
        ],
    );
    make(&mut world);
    let steps = tops(&named(&parts(&world, &[id]), "Step"));
    // From 3 up to the floor above at 11: 8 in risers of at most 0.75 is
    // 11 risers, the last onto the floor.
    let riser = 8.0 / 11.0;
    assert_eq!(steps.len(), 10);
    assert!((steps[0] - (3.0 + riser)).abs() < 1e-3, "{steps:?}");
    assert!((steps[9] - (11.0 - riser)).abs() < 1e-3, "{steps:?}");
    // A spiral stands on its base too.
    set(&mut world, id, &[("Shape", shape("Spiral"))]);
    make(&mut world);
    let made = parts(&world, &[id]);
    let post = &named(&made, "Post")[0];
    assert!((post.1.y - post.2.y / 2.0 - 3.0).abs() < 1e-3, "{:?}", post);
}

#[test]
fn each_step_has_a_nosing_over_the_riser_below_and_open_stairs_can_close_their_risers() {
    let made = |properties: &[(&'static str, Value)]| {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let mut all = vec![("Start", point(0.0, 0.0)), ("End", point(0.0, 12.0))];
        all.extend_from_slice(properties);
        let id = stair(&mut world, plan, &all);
        make(&mut world);
        parts(&world, &[id])
    };
    // Solid: a lip 0.1 out from each of the 14 steps' fronts, flush with
    // its top.
    let solid = made(&[]);
    let (steps, nosings) = (named(&solid, "Step"), named(&solid, "Nosing"));
    assert_eq!(nosings.len(), 14);
    for (a, b) in tops(&nosings).into_iter().zip(tops(&steps)) {
        assert!((a - b).abs() < 1e-4, "{a} {b}");
    }
    for (_, center, size, _) in &nosings {
        assert!(
            (size.x - 0.1).abs() < 1e-3 && (size.y - 0.15).abs() < 1e-3,
            "{size}"
        );
        // In front of a riser: 12 / 14 apart from just behind the foot.
        let front = center.z + 0.05;
        let k = front / (12.0 / 14.0);
        assert!((k - k.round()).abs() < 1e-3, "{front}");
    }
    assert!(named(&made(&[("Nosing", Value::Number(0.0))]), "Nosing").is_empty());
    // Open: the treads themselves reach out, and nothing is between them
    // unless OpenRisers is off.
    let open = made(&[("Solid", Value::Bool(false))]);
    assert!(named(&open, "Nosing").is_empty() && named(&open, "Riser").is_empty());
    let run: f32 = named(&open, "Step").iter().map(|(_, _, s, _)| s.x).sum();
    assert!((run - (12.0 + 14.0 * 0.1)).abs() < 1e-3, "{run}");
    let closed = made(&[
        ("Solid", Value::Bool(false)),
        ("OpenRisers", Value::Bool(false)),
    ]);
    let risers = named(&closed, "Riser");
    assert_eq!(risers.len(), 14);
    // Each from the tread below (or the floor) up under the next.
    let riser = 11.0 / 15.0;
    let mut bottoms: Vec<f32> = risers.iter().map(|(_, c, s, _)| c.y - s.y / 2.0).collect();
    bottoms.sort_by(f32::total_cmp);
    for (k, bottom) in bottoms.into_iter().enumerate() {
        assert!((bottom - k as f32 * riser).abs() < 1e-3, "{k}: {bottom}");
    }
}

#[test]
fn a_flights_landing_depth_sets_how_deep_the_landing_at_its_top_is() {
    let landing = |depth: f64| {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let first = stair(
            &mut world,
            plan,
            &[
                ("Start", point(0.0, 0.0)),
                ("End", point(0.0, 12.0)),
                ("LandingDepth", Value::Number(depth)),
            ],
        );
        let second = stair(
            &mut world,
            plan,
            &[("Start", point(0.0, 12.0)), ("End", point(0.0, 24.0))],
        );
        make(&mut world);
        let landings = named(&parts(&world, &[first, second]), "Landing");
        let top = landings
            .iter()
            .map(|(_, c, s, _)| c.y + s.y / 2.0)
            .fold(0.0, f32::max);
        // Solid down to the floor, 4 wide: its depth.
        volume(&landings) / top / 4.0
    };
    assert!((landing(0.0) - 4.0).abs() < 0.01, "{}", landing(0.0));
    assert!((landing(6.0) - 6.0).abs() < 0.01, "{}", landing(6.0));
}

#[test]
fn the_level_above_rails_round_the_stairwell_but_where_the_stairs_come_up() {
    let (mut world, _, above, id, _) = two_levels();
    let made = parts(&world, &[above]);
    // The well is 2 to 6 across and 4 to 16 up the stairs, which come up
    // at 16: rails along its sides and its foot end, on the floor above.
    let rails = named(&made, "Handrail");
    assert_eq!(rails.len(), 3, "{rails:?}");
    for (_, center, size, _) in &rails {
        let long = size.x.max(size.z);
        let along_x = (center.z - 4.0).abs() < 0.5;
        if along_x {
            assert!(
                (center.x - 4.0).abs() < 0.3 && (long - 4.0).abs() < 0.6,
                "{center} {size}"
            );
        } else {
            assert!(
                (center.x - 2.0).abs() < 0.5 || (center.x - 6.0).abs() < 0.5,
                "{center}"
            );
            assert!(
                (center.z - 10.0).abs() < 0.3 && (long - 12.0).abs() < 0.6,
                "{center} {size}"
            );
        }
        // On the upper floor, at 11: its rail 3 above.
        assert!((center.y - 14.0).abs() < 0.5, "{center}");
    }
    // A post at each corner, and one in the middle of each 12 long side.
    assert_eq!(named(&made, "Post").len(), 6);
    // Off: none.
    world
        .set_property(id, "WellRailing", Value::Bool(false))
        .unwrap();
    make(&mut world);
    assert!(named(&parts(&world, &[above]), "Handrail").is_empty());
}

#[test]
fn smooth_stairs_are_walked_on_by_an_unseen_ramp_and_their_steps_dont_collide() {
    let collides = |world: &World, id: InstanceId, name: &str| -> Vec<bool> {
        world
            .get(id)
            .unwrap()
            .children()
            .iter()
            .map(|&c| world.get(c).unwrap())
            .filter(|part| part.name() == name)
            .map(|part| part.property("CanCollide") == Some(&Value::Bool(true)))
            .collect()
    };
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = stair(
        &mut world,
        plan,
        &[("Start", point(0.0, 0.0)), ("End", point(0.0, 12.0))],
    );
    make(&mut world);
    let ramps = named(&parts(&world, &[id]), "Ramp");
    assert_eq!(ramps.len(), 1);
    assert_eq!(collides(&world, id, "Ramp"), vec![true]);
    assert!(collides(&world, id, "Step").iter().all(|c| !c));
    let ramp = world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&c| world.get(c).unwrap().name() == "Ramp")
        .unwrap();
    assert_eq!(
        world.get(ramp).unwrap().property("Transparency"),
        Some(&Value::Number(1.0))
    );
    // Off: no ramp, and the steps collide.
    world
        .set_property(id, "SmoothCollision", Value::Bool(false))
        .unwrap();
    make(&mut world);
    assert!(named(&parts(&world, &[id]), "Ramp").is_empty());
    assert!(collides(&world, id, "Step").iter().all(|c| *c));
    // Steeper than 44°: steps, one by one.
    world
        .set_property(id, "SmoothCollision", Value::Bool(true))
        .unwrap();
    world.set_property(id, "End", point(0.0, 8.0)).unwrap();
    make(&mut world);
    assert!(named(&parts(&world, &[id]), "Ramp").is_empty());
}

fn ramp(world: &mut World, plan: InstanceId, properties: &[(&'static str, Value)]) -> InstanceId {
    let id = world.create(ClassName::PlanRamp).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    set(world, id, properties);
    id
}

/// Each sloped stretch's (units along, units up), and each landing's top.
fn ramp_parts(made: &[(String, Vec3, Vec3, bool)]) -> (Vec<(f32, f32)>, Vec<f32>) {
    let slopes = made
        .iter()
        .filter(|(n, _, _, wedge)| n == "Ramp" && *wedge)
        .map(|(_, _, s, _)| (s.z, s.y))
        .collect();
    let landings = tops(&named(made, "Landing"));
    (slopes, landings)
}

#[test]
fn a_ramp_climbs_no_steeper_than_its_slope_with_rest_landings_and_railings() {
    let made = |end: f32, rise: f64| {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let id = ramp(
            &mut world,
            plan,
            &[("End", point(0.0, end)), ("Rise", Value::Number(rise))],
        );
        make(&mut world);
        parts(&world, &[id])
    };
    // Up 2 along 30: one stretch, gentler than 1 in 12, railed both
    // sides.
    let porch = made(30.0, 2.0);
    let (slopes, landings) = ramp_parts(&porch);
    assert_eq!(slopes.len(), 1);
    assert!((slopes[0].0 - 30.0).abs() < 1e-3 && (slopes[0].1 - 2.0).abs() < 1e-3);
    assert!(landings.is_empty());
    assert_eq!(named(&porch, "Handrail").len(), 2);
    // Up 5 along 80: three stretches of 5/3, a 4.4 landing between each.
    let long = made(80.0, 5.0);
    let (slopes, landings) = ramp_parts(&long);
    assert_eq!(slopes.len(), 3, "{slopes:?}");
    for &(along, up) in &slopes {
        assert!(
            (up - 5.0 / 3.0).abs() < 1e-3 && along >= up * 12.0,
            "{along} {up}"
        );
    }
    assert_eq!(landings.len(), 2);
    assert!((landings[0] - 5.0 / 3.0).abs() < 1e-3 && (landings[1] - 10.0 / 3.0).abs() < 1e-3);
    let landing_lengths: Vec<f32> = named(&long, "Landing")
        .iter()
        .map(|(_, _, s, _)| s.x)
        .collect();
    assert!(
        landing_lengths.iter().all(|l| (l - 4.4).abs() < 1e-3),
        "{landing_lengths:?}"
    );
    // Up 5 along only 30: it climbs what fits at 1 in 12 (2.2, one
    // stretch), never steeper.
    let (slopes, _) = ramp_parts(&made(30.0, 5.0));
    assert_eq!(slopes.len(), 1);
    assert!((slopes[0].1 - 2.2).abs() < 1e-3, "{slopes:?}");
    assert!(slopes[0].0 >= slopes[0].1 * 12.0);
}

/// Each swept handrail's run in `blocks` (its pieces joined), on the plan.
fn rail_paths(blocks: &[crate::building::Block]) -> Vec<Vec<Vec3>> {
    crate::floor_plan_tests::rail_runs(blocks, "Handrail")
}

#[test]
fn stairs_beside_a_wall_get_a_handrail_on_it_that_returns_into_the_wall() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    // A wall 1 thick along x = -3: its face at -2.5, half a unit out from
    // the stairs' right side (x = -2, going up +Z).
    let wall = crate::floor_plan_tests::wall(&mut world, plan, (-3.0, -4.0), (-3.0, 20.0));
    let id = stair(
        &mut world,
        plan,
        &[("Start", point(0.0, 2.0)), ("End", point(0.0, 14.0))],
    );
    let read = |world: &World| {
        let plan = crate::floor_plan::Plan::of(world, plan).unwrap();
        crate::floor_plan::stair_blocks(&plan.stairs[0])
    };
    let blocks = read(&world);
    let paths = rail_paths(&blocks);
    assert_eq!(paths.len(), 1, "{paths:?}");
    let path = &paths[0];
    let flight = crate::floor_plan::Plan::of(&world, plan).unwrap().stairs[0]
        .flight
        .clone();
    let going = 12.0 / (flight.risers - 1) as f32;
    // From the wall, out 0.3 to the rail's line, down a tread past the
    // foot, up the steps and on 0.9 at the top, then back into the wall.
    assert_eq!(path.len(), 5, "{path:?}");
    for end in [path[0], path[4]] {
        assert!((end.x + 2.5).abs() < 1e-3, "{path:?}");
    }
    for p in &path[1..4] {
        assert!((p.x + 2.2).abs() < 1e-3, "{path:?}");
    }
    assert!((path[1].z - (2.0 - going)).abs() < 1e-3, "{path:?}");
    assert!((path[3].z - 14.9).abs() < 1e-3, "{path:?}");
    // 3 over the steps' front edges: at the foot's floor a tread out, and
    // level past the top.
    assert!((path[1].y - 3.0).abs() < 1e-3, "{path:?}");
    assert!((path[2].y - (flight.top() + 3.0)).abs() < 1e-3, "{path:?}");
    assert!((path[3].y - path[2].y).abs() < 1e-3);
    // Brackets from the wall's face to under the rail.
    let brackets: Vec<_> = blocks.iter().filter(|b| b.name == "Bracket").collect();
    assert!(brackets.len() >= 3, "{}", brackets.len());
    for bracket in brackets {
        assert!(
            (bracket.center.x + 2.35).abs() < 1e-3,
            "{:?}",
            bracket.center
        );
    }
    // Made, it's MeshParts of its own: the rail along the wall, and each
    // return into it (cut where it turns, so each collides as a rail).
    make(&mut world);
    let made = parts(&world, &[id]);
    assert_eq!(named(&made, "Handrail").len(), 3);
    // A railing on that side instead: no wall handrail there.
    set(&mut world, id, &[("Railing", railing("Right"))]);
    assert_eq!(rail_paths(&read(&world)).len(), 1);
    assert!(
        rail_paths(&read(&world))[0]
            .iter()
            .all(|p| (p.x + 2.0 - 0.2 - 18.0 / 350.0).abs() < 1e-3)
    );
    // Off, or the wall too far away: none.
    set(
        &mut world,
        id,
        &[
            ("Railing", railing("None")),
            ("WallHandrail", Value::Bool(false)),
        ],
    );
    assert!(rail_paths(&read(&world)).is_empty());
    set(&mut world, id, &[("WallHandrail", Value::Bool(true))]);
    set(
        &mut world,
        wall,
        &[("Start", point(-6.0, -4.0)), ("End", point(-6.0, 20.0))],
    );
    assert!(rail_paths(&read(&world)).is_empty());
}

/// How high the top of what's under `p` is among `blocks` (steps,
/// nosings, landings, ramps, treads and bottom rails: what a railing
/// stands on), if `p` is on one of them within a hair.
pub(crate) fn rests_on(blocks: &[crate::building::Block], p: Vec3) -> bool {
    use crate::building::Look;
    blocks.iter().any(|b| {
        if b.name == "BottomRail" {
            // A swept rail: its box, round it.
            let low = b.center - b.size / 2.0 - Vec3::splat(0.01);
            let high = b.center + b.size / 2.0 + Vec3::splat(0.01);
            return p.cmpge(low).all() && p.cmple(high).all();
        }
        if !matches!(b.name, "Step" | "Nosing" | "Landing" | "Ramp" | "Tread") {
            return false;
        }
        let local = b.rotation.inverse() * (p - b.center);
        let half = b.size / 2.0;
        if local.x.abs() > half.x + 1e-3 || local.z.abs() > half.z + 1e-3 {
            return false;
        }
        let wedge = matches!(b.look, Look::Part { wedge: true, .. });
        let top = if wedge {
            -half.y + b.size.y * (local.z / b.size.z + 0.5)
        } else {
            half.y
        };
        (local.y - top).abs() < 0.02
    })
}

/// The feet of every post (its four corners, a hair in) and baluster in
/// `blocks` that stand on nothing: not on the floor at `floor` nor on a
/// step, landing, ramp or bottom rail.
pub(crate) fn floating_feet(
    blocks: &[crate::building::Block],
    floor: f32,
) -> Vec<(&'static str, Vec3)> {
    let mut out = Vec::new();
    for b in blocks
        .iter()
        .filter(|b| matches!(b.name, "Post" | "Baluster"))
    {
        let foot = b.center - Vec3::Y * (b.size.y / 2.0);
        let corners: Vec<Vec3> = if b.name == "Post" {
            // Its base trim: 18 mm out from the 140 mm post, a hair in.
            let h = 0.2 + 18.0 / 350.0 - 0.01;
            [(-h, -h), (h, -h), (h, h), (-h, h)]
                .iter()
                .map(|&(x, z)| foot + b.rotation * Vec3::new(x, 0.0, z))
                .collect()
        } else {
            vec![foot]
        };
        for p in corners {
            if (p.y - floor).abs() > 0.02 && !rests_on(blocks, p) {
                out.push((b.name, p));
            }
        }
    }
    out
}

/// Every railing post and baluster stands on something, wholly (Paul,
/// 2026-12-25: a staircase's top post hung past its top step over
/// nothing): straight stairs with a level above and without, L, U and
/// spiral stairs, open stairs, a ramp and a railing of its own on a base.
#[test]
fn every_railing_post_and_baluster_stands_on_something() {
    let both = ("Railing", railing("Both"));
    let cases: Vec<(&str, Vec<(&'static str, Value)>)> = vec![
        ("straight", vec![("End", point(4.0, 16.0))]),
        (
            "open",
            vec![("End", point(4.0, 16.0)), ("Solid", Value::Bool(false))],
        ),
        ("L", vec![("End", point(4.0, 10.0)), ("Shape", shape("L"))]),
        ("U", vec![("End", point(4.0, 10.0)), ("Shape", shape("U"))]),
        (
            "spiral",
            vec![("End", point(4.0, 7.0)), ("Shape", shape("Spiral"))],
        ),
    ];
    for (above, style) in [false, true]
        .into_iter()
        .flat_map(|above| crate::floor_plan::RailingStyle::ALL.map(|style| (above, style)))
    {
        for (name, properties) in &cases {
            let mut world = World::new();
            let plan = floor_plan(&mut world);
            if above {
                square(&mut world, plan);
                room(&mut world, plan, (10.0, 10.0));
                let upper = floor_plan(&mut world);
                world.set_parent(upper, Some(plan)).unwrap();
                world
                    .set_property(
                        upper,
                        "Position",
                        Value::Vector3(Vector3::new(0.0, 11.0, 0.0)),
                    )
                    .unwrap();
                square(&mut world, upper);
                room(&mut world, upper, (10.0, 10.0));
            }
            let mut properties = properties.clone();
            properties.push(("Start", point(4.0, 4.0)));
            properties.push(both.clone());
            properties.push(("RailingStyle", railing_style(style)));
            stair(&mut world, plan, &properties);
            let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
            let blocks = crate::floor_plan::stair_blocks(&read.stairs[0]);
            assert!(blocks.iter().any(|b| b.name == "Post"), "{name}");
            let floating = floating_feet(&blocks, 0.0);
            assert!(
                floating.is_empty(),
                "{name} {style:?} (level above: {above}): {floating:?}"
            );
        }
    }
    // A ramp up 5 along 80 (three stretches and two landings), and a
    // railing of its own up on a balcony.
    for style in crate::floor_plan::RailingStyle::ALL {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        ramp(
            &mut world,
            plan,
            &[
                ("End", point(0.0, 80.0)),
                ("Rise", Value::Number(5.0)),
                ("RailingStyle", railing_style(style)),
            ],
        );
        let id = world.create(ClassName::PlanRailing).unwrap();
        world.set_parent(id, Some(plan)).unwrap();
        set(
            &mut world,
            id,
            &[
                ("Start", point(10.0, 0.0)),
                ("End", point(20.0, 0.0)),
                ("Base", Value::Number(4.0)),
                ("Style", railing_style(style)),
            ],
        );
        let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
        let blocks = crate::floor_plan::ramp_blocks(&read, &read.ramps[0]);
        let floating = floating_feet(&blocks, 0.0);
        assert!(floating.is_empty(), "ramp {style:?}: {floating:?}");
        let blocks = crate::floor_plan::railing_blocks(&read, &read.railings[0]);
        let floating = floating_feet(&blocks, 4.0);
        assert!(floating.is_empty(), "railing {style:?}: {floating:?}");
    }
}

/// `style` as a `PlanRailingStyle` property value.
pub(crate) fn railing_style(style: crate::floor_plan::RailingStyle) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanRailingStyle".into(),
        item: style.name().into(),
    })
}
