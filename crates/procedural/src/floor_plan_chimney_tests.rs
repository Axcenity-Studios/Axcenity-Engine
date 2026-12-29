//! Chimneys (`floor_plan/chimneys.rs`): outside against a wall or up
//! through the roof, as tall as building codes ask, with flashing and a
//! cricket where the roof meets them.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::Vec2;

use crate::building::{Block, Look};
use crate::floor_plan::{FaceKind, Layout, Plan, chimney_blocks, chimney_footprint, roof_faces};
use crate::floor_plan_tests::{floor_plan, wall};

/// Units in a foot.
const FOOT: f32 = 0.3048 / 0.35;

/// A 30 by 20 house with walls round it and a gable roof whose ridge runs
/// along X at Y 10 (the short ends, X 0 and 30, are gables).
fn house(world: &mut World) -> InstanceId {
    house_of(world, 30.0, 20.0)
}

/// The same, `wide` along X and `deep` from front to back (its ridge
/// along the longer way).
fn house_of(world: &mut World, wide: f32, deep: f32) -> InstanceId {
    let plan = floor_plan(world);
    for (a, b) in [
        ((0.0, 0.0), (wide, 0.0)),
        ((wide, 0.0), (wide, deep)),
        ((wide, deep), (0.0, deep)),
        ((0.0, deep), (0.0, 0.0)),
    ] {
        wall(world, plan, a, b);
    }
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            roof,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: "Gable".to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    plan
}

fn chimney(world: &mut World, plan: InstanceId, at: (f32, f32), settings: &[(&str, Value)]) {
    let id = world.create(ClassName::PlanChimney).unwrap();
    world
        .set_property(id, "Point", Value::Vector2(Vector2::new(at.0, at.1)))
        .unwrap();
    for (name, value) in settings {
        world.set_property(id, name, value.clone()).unwrap();
    }
    world.set_parent(id, Some(plan)).unwrap();
}

/// The plan's first chimney's blocks, its footprint and top, and the
/// roof's highest point.
fn made(world: &World, plan: InstanceId) -> (Vec<Block>, [Vec2; 4], f32, f32) {
    let read = Plan::of(world, plan).unwrap();
    let layout = Layout::of(&read);
    let chimney = &read.chimneys[0];
    let (corners, top) = chimney_footprint(&read, &layout, chimney).unwrap();
    let ridge = read
        .roofs
        .iter()
        .flat_map(|roof| roof_faces(&read, &layout.roof_outlines(&read, roof), roof))
        .filter(|face| face.kind != FaceKind::GableEnd)
        .flat_map(|face| face.corners)
        .map(|c| c.y)
        .fold(f32::MIN, f32::max);
    (chimney_blocks(&read, &layout, chimney), corners, top, ridge)
}

fn count(blocks: &[Block], name: &str) -> usize {
    blocks.iter().filter(|b| b.name == name).count()
}

fn top_of(blocks: &[Block], name: &str) -> f32 {
    blocks
        .iter()
        .filter(|b| b.name == name)
        .map(|b| b.center.y + b.size.y / 2.0)
        .fold(f32::MIN, f32::max)
}

#[test]
fn a_chimney_inside_comes_up_through_the_roof_two_feet_over_the_ridge_near_it() {
    let mut world = World::new();
    let plan = house(&mut world);
    // On the front slope, 2 from the ridge: the ridge is within 10 ft.
    chimney(&mut world, plan, (15.0, 8.0), &[]);
    let (blocks, corners, top, ridge) = made(&world, plan);
    // 2 ft over the ridge, or 3 ft over where it comes through just under
    // the ridge, whichever is higher.
    assert!(
        top >= ridge + 2.0 * FOOT - 1e-3 && top <= ridge + 3.0 * FOOT,
        "{top} {ridge}"
    );
    // Its crown's top is its top, with 3 corbel courses and 2 pots.
    assert!((top_of(&blocks, "ChimneyCrown") - top).abs() < 1e-3);
    assert_eq!(count(&blocks, "ChimneyCorbel"), 3);
    assert_eq!(count(&blocks, "ChimneyPot"), 2);
    assert_eq!(count(&blocks, "ChimneyBase"), 0);
    assert_eq!(count(&blocks, "ChimneyFlashing"), 1);
    // Its stack starts under the roof and stands where it was put, 2.6
    // by 1.8.
    let stack = blocks.iter().find(|b| b.name == "ChimneyStack").unwrap();
    assert!((stack.center.x - 15.0).abs() < 1e-3 && (stack.center.z - 8.0).abs() < 1e-3);
    assert!((stack.size.x - 2.6).abs() < 1e-3 && (stack.size.z - 1.8).abs() < 1e-3);
    let middle = corners.iter().copied().sum::<Vec2>() / 4.0;
    assert!(middle.distance(Vec2::new(15.0, 8.0)) < 1e-3);
    // The pots stand on the crown.
    for pot in blocks.iter().filter(|b| b.name == "ChimneyPot") {
        assert!((pot.center.y - pot.size.y / 2.0 - top).abs() < 0.01);
    }
}

#[test]
fn a_chimney_low_on_a_slope_stands_two_feet_over_the_roof_ten_feet_up_from_it() {
    let mut world = World::new();
    // A deep house: its ridge, at Y 20, is more than 10 ft from a chimney
    // low on the front slope.
    let plan = house_of(&mut world, 60.0, 40.0);
    chimney(&mut world, plan, (30.0, 4.0), &[]);
    let (blocks, _, top, ridge) = made(&world, plan);
    assert!(
        top < ridge,
        "lower than the ridge, far from it: {top} {ridge}"
    );
    // The roof's highest point at the stack, along its uphill side: where
    // the cricket there starts.
    let cricket = blocks.iter().find(|b| b.name == "ChimneyCricket").unwrap();
    let roof_high = cricket.center.y - cricket.size.y / 2.0;
    // The flashing turns up the stack at least 150 mm over it there.
    let flashing = blocks.iter().find(|b| b.name == "ChimneyFlashing").unwrap();
    assert!(flashing.center.y + flashing.size.y / 2.0 >= roof_high + 0.15 / 0.35 - 1e-3);
    // At least 3 ft over that; on a slope, the roof 10 ft up from it
    // with 2 ft over it is what sets it here.
    assert!(top >= roof_high + 3.0 * FOOT - 0.05, "{top} {roof_high}");
    let rise = (ridge - roof_high) / (20.0 - 4.9);
    let up_there = roof_high + rise * 10.0 * FOOT;
    // Up to the next brick course over that.
    let over = top - (up_there + 2.0 * FOOT);
    assert!(over > -0.05 && over < 4.0 / 28.0 + 0.05, "{top} {up_there}");
}

#[test]
fn a_chimney_outside_stands_on_the_gable_wall_from_the_ground_with_shoulders() {
    let mut world = World::new();
    let plan = house(&mut world);
    // Just outside the west gable wall, near its middle.
    chimney(&mut world, plan, (-1.0, 9.0), &[]);
    let (blocks, corners, top, ridge) = made(&world, plan);
    let read = Plan::of(&world, plan).unwrap();
    let half = read.walls[0].thickness / 2.0;
    // Its back is on the wall's outside face, its front 1.8 out.
    let xs: Vec<f32> = corners.iter().map(|c| c.x).collect();
    let back = xs.iter().copied().fold(f32::MIN, f32::max);
    let front = xs.iter().copied().fold(f32::MAX, f32::min);
    assert!((back + half).abs() < 1e-3, "{back} {half}");
    assert!((back - front - 1.8).abs() < 1e-3);
    // From under the ground, wide at the foot, with a shoulder each side.
    let base = blocks.iter().find(|b| b.name == "ChimneyBase").unwrap();
    assert!(base.center.y - base.size.y / 2.0 < 0.0);
    assert!(base.size.x > 2.6 + 1.0, "{:?}", base.size);
    assert_eq!(count(&blocks, "ChimneyShoulder"), 2);
    // It comes up through the rake's overhang right under the ridge's
    // end: 3 ft over that.
    // (Up to the next brick course.)
    let over = top - (ridge + 3.0 * FOOT);
    assert!(over > -0.05 && over < COURSE + 0.05, "{top} {ridge}");
    // The stack runs from the shoulders up to the crown.
    let stack = blocks.iter().find(|b| b.name == "ChimneyStack").unwrap();
    assert!(
        (stack.center.y - stack.size.y / 2.0 - (base.center.y + base.size.y / 2.0)).abs() < 1e-3
    );
}

/// One course of the built-in Brick (`chimneys::COURSE`): its photo's 28
/// courses to a `TileSize` of 8 units.
const COURSE: f32 = 8.0 / 28.0;
/// Where its bed joints' middles are in the photo, down from its top.
const JOINT: f32 = 8.9 / 1024.0 * 8.0;

/// Where the brick photo is, up and down, on `block`'s sides at height
/// `y`: units down the photo from a copy's top (the renderer starts a
/// part's texture at the top of each side, plus its offset).
fn photo_at(block: &Block, y: f32) -> f32 {
    let Look::Part { place, .. } = &block.look else {
        panic!("{} is a part", block.name);
    };
    let top = block.center.y + block.size.y / 2.0;
    (top - y + place.map_or(0.0, |p| p.offset.y)).rem_euclid(8.0)
}

#[test]
fn its_corbel_courses_are_whole_courses_of_the_stacks_bricks() {
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(&mut world, plan, (15.0, 8.0), &[]);
    let (blocks, ..) = made(&world, plan);
    let stack = blocks.iter().find(|b| b.name == "ChimneyStack").unwrap();
    let corbels: Vec<&Block> = blocks
        .iter()
        .filter(|b| b.name == "ChimneyCorbel")
        .collect();
    assert_eq!(corbels.len(), 3);
    for corbel in corbels {
        // As tall as one of the stack's courses (the PC's pictures showed
        // them half as tall), its foot and top on bed joints...
        assert!((corbel.size.y - COURSE).abs() < 1e-4, "{}", corbel.size.y);
        let (foot, top) = (
            corbel.center.y - corbel.size.y / 2.0,
            corbel.center.y + corbel.size.y / 2.0,
        );
        for y in [foot, top] {
            let joints = (photo_at(corbel, y) - JOINT) / COURSE;
            assert!((joints - joints.round()).abs() < 1e-3, "{joints}");
        }
        // ...and its bricks the stack's: the photo at the same place at
        // the same height, so the joints run on round the step.
        let (a, b) = (photo_at(corbel, foot), photo_at(stack, foot));
        assert!(
            (a - b).abs() < 1e-3 || (a - b).abs() > 8.0 - 1e-3,
            "{a} {b}"
        );
    }
}

#[test]
fn a_chimney_against_a_wall_moves_along_it_clear_of_a_window() {
    let mut world = World::new();
    let plan = house(&mut world);
    // A window 4 wide in the west wall (which runs from Y 20 to Y 0), its
    // middle at Y 9.5, right behind where the chimney is asked for.
    let west = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| {
            world.get(id).unwrap().property("Start")
                == Some(&Value::Vector2(Vector2::new(0.0, 20.0)))
        })
        .unwrap();
    let window = crate::floor_plan_tests::opening(&mut world, plan, west, "Window");
    world
        .set_property(window, "Offset", Value::Number(10.5))
        .unwrap();
    world
        .set_property(window, "Width", Value::Number(4.0))
        .unwrap();
    chimney(&mut world, plan, (-1.0, 9.0), &[]);
    let (blocks, ..) = made(&world, plan);
    // Its base (the widest part) misses the window (Y 7.5 to 11.5) and
    // keeps a unit of brick from it.
    let base = blocks.iter().find(|b| b.name == "ChimneyBase").unwrap();
    let (low, high) = (
        base.center.z - base.size.x / 2.0,
        base.center.z + base.size.x / 2.0,
    );
    assert!(high <= 6.5 + 1e-3 || low >= 12.5 - 1e-3, "{low} {high}");
    // The nearer way: below it.
    assert!((high - 6.5).abs() < 1e-3, "{low} {high}");
}

#[test]
fn a_chimney_on_a_level_above_keeps_clear_of_a_window_on_the_level_below() {
    let mut world = World::new();
    let lower = floor_plan(&mut world);
    let mut west = None;
    for (a, b) in [
        ((0.0, 0.0), (30.0, 0.0)),
        ((30.0, 0.0), (30.0, 20.0)),
        ((30.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        let id = wall(&mut world, lower, a, b);
        if a == (0.0, 20.0) {
            west = Some(id);
        }
    }
    let window = crate::floor_plan_tests::opening(&mut world, lower, west.unwrap(), "Window");
    world
        .set_property(window, "Offset", Value::Number(10.5))
        .unwrap();
    world
        .set_property(window, "Width", Value::Number(4.0))
        .unwrap();
    // The level above: the same walls and a gable roof, the chimney on it.
    let upper = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(upper, Some(lower)).unwrap();
    for (a, b) in [
        ((0.0, 0.0), (30.0, 0.0)),
        ((30.0, 0.0), (30.0, 20.0)),
        ((30.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        wall(&mut world, upper, a, b);
    }
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            roof,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: "Gable".to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(roof, Some(upper)).unwrap();
    chimney(&mut world, upper, (-1.0, 9.0), &[]);
    let (blocks, ..) = made(&world, upper);
    let base = blocks.iter().find(|b| b.name == "ChimneyBase").unwrap();
    let (low, high) = (
        base.center.z - base.size.x / 2.0,
        base.center.z + base.size.x / 2.0,
    );
    assert!((high - 6.5).abs() < 1e-3, "{low} {high}");
}

#[test]
fn a_stacks_flashing_and_cricket_are_galvanized_sheet_metal_laid_on_each_face() {
    // The coordinator's look at the step flashing: a flat grey read as
    // plastic. They're drawn in the roadside steel's galvanized file now,
    // its texture laid on each face from where it is.
    let mut world = World::new();
    let plan = house(&mut world);
    // Wide across the slope, so it has a cricket behind it.
    chimney(
        &mut world,
        plan,
        (15.0, 5.0),
        &[("Width", Value::Number(4.0))],
    );
    let (blocks, ..) = made(&world, plan);
    for name in ["ChimneyFlashing", "ChimneyCricket"] {
        let block = blocks.iter().find(|b| b.name == name).unwrap();
        let Look::Swept(swept) = &block.look else {
            panic!("{name} is one model");
        };
        assert_eq!(
            swept.variant.as_deref(),
            Some(crate::road_props::GALVANIZED_MATERIAL),
            "{name}"
        );
        // Its texture is laid in units: a corner's U and V are where it
        // is along its face, one copy every TILE_SIZE.
        let body = &swept.body;
        for ((p, n), uv) in body.positions.iter().zip(&body.normals).zip(&body.uvs) {
            let (p, n) = (block.center + glam::Vec3::from(*p), glam::Vec3::from(*n));
            let u = glam::Vec3::Y
                .cross(n)
                .try_normalize()
                .unwrap_or(glam::Vec3::X);
            assert!(
                (uv[0] * crate::building::TILE_SIZE - p.dot(u)).abs() < 1e-3,
                "{name}"
            );
        }
        let spread = body
            .uvs
            .iter()
            .map(|uv| uv[0])
            .fold((f32::MAX, f32::MIN), |(lo, hi), u| (lo.min(u), hi.max(u)));
        assert!(spread.1 - spread.0 > 0.1, "{name}: {spread:?}");
    }
}

#[test]
fn a_wide_stack_gets_a_cricket_on_its_high_side_and_a_narrow_one_doesnt() {
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(
        &mut world,
        plan,
        (15.0, 5.0),
        &[("Width", Value::Number(4.0))],
    );
    let (blocks, ..) = made(&world, plan);
    let cricket = blocks
        .iter()
        .find(|b| b.name == "ChimneyCricket")
        .expect("a cricket");
    // Up the slope from the stack (the ridge is at Y 10, so +Z).
    assert!(cricket.center.z > 5.0 + 0.9, "{:?}", cricket.center);
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(
        &mut world,
        plan,
        (15.0, 5.0),
        &[("Width", Value::Number(2.0))],
    );
    let (blocks, ..) = made(&world, plan);
    assert_eq!(count(&blocks, "ChimneyCricket"), 0);
}

#[test]
fn no_pots_shows_the_flue_tile_and_a_cap_covers_each_flue() {
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(
        &mut world,
        plan,
        (15.0, 8.0),
        &[
            ("Pots", Value::Number(0.0)),
            ("Cap", Value::Bool(true)),
            ("Corbel", Value::Bool(false)),
        ],
    );
    let (blocks, _, top, _) = made(&world, plan);
    assert_eq!(count(&blocks, "ChimneyPot"), 0);
    assert_eq!(count(&blocks, "ChimneyCorbel"), 0);
    // The tile and its dark hole, then a screen and a lid over it.
    assert_eq!(count(&blocks, "ChimneyFlue"), 2);
    assert_eq!(count(&blocks, "ChimneyCap"), 2);
    assert!(top_of(&blocks, "ChimneyCap") > top + 0.3);
    let flue = blocks.iter().find(|b| b.name == "ChimneyFlue").unwrap();
    assert!(flue.center.y > top, "{} {top}", flue.center.y);
}

#[test]
fn a_chimney_model_is_drawn_above_the_roof_at_the_stacks_size() {
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(
        &mut world,
        plan,
        (15.0, 8.0),
        &[(
            "Model",
            Value::String("assets/models/chimney.glb".to_owned()),
        )],
    );
    let (blocks, _, top, _) = made(&world, plan);
    let model = blocks.iter().find(|b| b.name == "Chimney").unwrap();
    assert!((model.center.y + model.size.y / 2.0 - top).abs() < 1e-3);
    assert!((model.size.x - 2.6).abs() < 1e-3 && (model.size.z - 1.8).abs() < 1e-3);
    assert_eq!(count(&blocks, "ChimneyCrown"), 0);
    assert_eq!(count(&blocks, "ChimneyFlashing"), 1);
}

#[test]
fn three_pots_widen_a_default_stack_to_fit_them() {
    let mut world = World::new();
    let plan = house(&mut world);
    chimney(
        &mut world,
        plan,
        (15.0, 8.0),
        &[("Pots", Value::Number(3.0))],
    );
    let (blocks, ..) = made(&world, plan);
    assert_eq!(count(&blocks, "ChimneyPot"), 3);
    let stack = blocks.iter().find(|b| b.name == "ChimneyStack").unwrap();
    // 2.6 asked for, but three pots need 2.89.
    assert!(stack.size.x > 2.85, "{}", stack.size.x);
}

/// The corners of `name`'s triangles, where they are in the world.
fn points_of(blocks: &[Block], name: &str) -> Vec<glam::Vec3> {
    blocks
        .iter()
        .filter(|b| b.name == name)
        .flat_map(|b| match &b.look {
            Look::Swept(swept) => swept
                .body
                .positions
                .iter()
                .map(|p| b.center + b.rotation * glam::Vec3::from(*p))
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn up_a_slope_a_stack_has_step_flashing_under_counter_flashing_stepped_on_the_bed_joints() {
    let mut world = World::new();
    let plan = house(&mut world);
    // On the front slope: its left and right sides (X 13.7 and 16.3) run
    // up the roof, from Z 5.9 up to 4.1.
    chimney(&mut world, plan, (15.0, 5.0), &[]);
    let (blocks, corners, _, _) = made(&world, plan);
    let left = corners.iter().map(|c| c.x).fold(f32::MAX, f32::min);
    let points = points_of(&blocks, "ChimneyFlashing");
    let beside = |p: &glam::Vec3| p.z > 4.2 && p.z < 5.8;
    // Up the sides, nothing lies out over the roof: the step pieces' feet
    // are under the covering's courses.
    assert!(
        points
            .iter()
            .filter(|p| beside(p))
            .all(|p| (p.x - left).abs() < 0.06 || (p.x - left).abs() > 2.5),
        "a sheet lies out on the roof beside the stack"
    );
    // Step flashing: a piece every course (5 in on a plain roof) up the
    // 1.8 the side climbs, each its own four corners.
    let step_off = (0.005 / 0.35, 0.008 / 0.35);
    let legs = points
        .iter()
        .filter(|p| {
            let off = left - p.x;
            off > step_off.0 - 1e-3 && off < step_off.1 + 1e-3
        })
        .count();
    let courses = (1.8 / (0.127 / 0.35)) as usize;
    assert!(
        legs / 4 >= courses,
        "{} pieces for {courses} courses",
        legs / 4
    );
    // Counter flashing over them, its top on the brick's bed joints (28
    // courses to 8 units, each joint's middle 8.9/1024 of a copy down),
    // stepping up as the roof climbs.
    let course = 8.0 / 28.0;
    let joint = 8.9 / 1024.0 * 8.0;
    let counter: Vec<f32> = points
        .iter()
        .filter(|p| ((left - p.x) - 0.01 / 0.35).abs() < 1e-3 && beside(p))
        .map(|p| p.y)
        .collect();
    let mut tops: Vec<f32> = Vec::new();
    for &y in &counter {
        let on_joint = ((y + joint) / course - ((y + joint) / course).round()).abs() < 1e-3;
        if on_joint && !tops.iter().any(|t| (t - y).abs() < 1e-3) {
            tops.push(y);
        }
    }
    assert!(tops.len() >= 3, "steps on the joints: {tops:?}");
}

#[test]
fn a_slope_cut_round_a_stack_tips_its_shingles_bumps_the_way_its_courses_run() {
    // Paul's close-up showed a straight break in the shingles beside a
    // stack: the slabs mitred where slopes meet are models of their own,
    // and their corners took no direction for the covering's normal map,
    // so where its U runs against +X they lit their courses' edges the
    // other way round from the wedges beside them.
    let mut world = World::new();
    let plan = house_of(&mut world, 16.0, 10.0);
    let roof = world
        .descendants(plan)
        .into_iter()
        .find(|&id| world.get(id).unwrap().class() == ClassName::PlanRoof)
        .unwrap();
    world
        .set_property(
            roof,
            "Covering",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofCovering".to_owned(),
                item: "AsphaltShingles".to_owned(),
            }),
        )
        .unwrap();
    chimney(&mut world, plan, (5.0, 3.0), &[]);
    let read = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&read);
    let roof = &read.roofs[0];
    let blocks = crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, roof), roof);
    let mut checked = 0;
    for block in blocks.iter().filter(|block| block.name == "Roof") {
        let Look::Swept(swept) = &block.look else {
            continue;
        };
        assert!(swept.variant.is_some(), "a covering's slab draws its file");
        let body = &swept.body;
        // The way U grows along the eave (X) on this slab's top.
        let top = body.normals.iter().map(|n| n[1]).fold(f32::MIN, f32::max);
        let corners: Vec<usize> = (0..body.positions.len())
            .filter(|&i| body.normals[i][1] > top - 1e-3)
            .collect();
        let (a, b) = corners
            .iter()
            .flat_map(|&i| corners.iter().map(move |&j| (i, j)))
            .max_by(|&(i, j), &(k, l)| {
                let span = |p: usize, q: usize| body.positions[q][0] - body.positions[p][0];
                span(i, j).total_cmp(&span(k, l))
            })
            .unwrap();
        let grows = (body.uvs[b][0] - body.uvs[a][0]).signum();
        let model = crate::swept_model(swept, false).unwrap();
        let primitive = &model.primitives[0];
        assert_eq!(primitive.tangents.len(), primitive.positions.len());
        for &i in &corners {
            let tangent = primitive.tangents[i];
            assert!(tangent[0] * grows > 0.99, "{tangent:?} against U {grows}");
            checked += 1;
        }
    }
    assert!(checked > 0);
}
