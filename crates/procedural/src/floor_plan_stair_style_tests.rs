//! Stair styles and undersides: every style climbs in the same steps,
//! stands on the ground, and has what its Underside asks for under it;
//! stairs saved before styles keep their look; a column placed under
//! stairs reaches up to them.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::{Vec2, Vec3};

use crate::building::{Block, Look};
use crate::floor_plan::{
    Plan, StairShape, StairStyle, Underside, column_blocks, first_above, stair_blocks,
};
use crate::floor_plan_tests::floor_plan;

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn point(x: f32, y: f32) -> Value {
    Value::Vector2(Vector2::new(x, y))
}

fn stair(world: &mut World, plan: InstanceId, properties: &[(&'static str, Value)]) -> InstanceId {
    let id = world.create(ClassName::PlanStair).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
    id
}

/// The blocks the only stair in a fresh plan makes with `properties`.
fn made(properties: &[(&'static str, Value)]) -> Vec<Block> {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    stair(&mut world, plan, properties);
    let read = Plan::of(&world, plan).unwrap();
    stair_blocks(&read.stairs[0])
}

fn styled(style: StairStyle, underside: Underside) -> Vec<Block> {
    made(&[
        ("Start", point(0.0, 0.0)),
        ("End", point(0.0, 12.0)),
        ("Style", item("PlanStairStyle", style.name())),
        ("Underside", item("PlanUnderside", underside.name())),
    ])
}

fn named<'a>(blocks: &'a [Block], name: &str) -> Vec<&'a Block> {
    blocks.iter().filter(|b| b.name == name).collect()
}

/// The lowest any corner of `block` goes.
fn lowest(block: &Block) -> f32 {
    let half = block.size / 2.0;
    (0..8)
        .map(|i| {
            let corner = Vec3::new(
                if i & 1 == 0 { -half.x } else { half.x },
                if i & 2 == 0 { -half.y } else { half.y },
                if i & 4 == 0 { -half.z } else { half.z },
            );
            (block.center + block.rotation * corner).y
        })
        .fold(f32::INFINITY, f32::min)
}

fn tops(blocks: &[&Block]) -> Vec<f32> {
    let mut tops: Vec<f32> = blocks.iter().map(|b| b.center.y + b.size.y / 2.0).collect();
    tops.sort_by(f32::total_cmp);
    tops
}

#[test]
fn every_style_climbs_in_the_same_steps_as_basic_stairs() {
    let basic = tops(&named(&styled(StairStyle::Basic, Underside::Solid), "Step"));
    assert_eq!(basic.len(), 14);
    for style in StairStyle::ALL {
        for underside in Underside::ALL {
            let blocks = styled(style, underside);
            let steps = tops(&named(&blocks, "Step"));
            assert_eq!(steps.len(), basic.len(), "{style:?} {underside:?}");
            for (a, b) in steps.iter().zip(&basic) {
                assert!((a - b).abs() < 1e-3, "{style:?} {underside:?}: {a} vs {b}");
            }
        }
    }
}

#[test]
fn nothing_a_style_makes_goes_below_the_floor() {
    // Basic open stairs' stringers always reached a little into the floor;
    // they keep that.
    for style in StairStyle::ALL
        .into_iter()
        .filter(|&s| s != StairStyle::Basic)
    {
        for underside in Underside::ALL {
            // The unseen walking ramp isn't seen.
            for block in styled(style, underside)
                .into_iter()
                .filter(|b| b.name != "Ramp")
            {
                if let Look::Swept(swept) = &block.look {
                    let low = swept
                        .body
                        .positions
                        .iter()
                        .map(|p| block.center.y + p[1])
                        .fold(f32::INFINITY, f32::min);
                    assert!(low > -0.02, "{style:?} {underside:?} {}: {low}", block.name);
                    continue;
                }
                let low = lowest(&block);
                assert!(low > -0.02, "{style:?} {underside:?} {}: {low}", block.name);
            }
        }
    }
}

#[test]
fn supports_stand_on_the_ground_and_reach_the_stairs() {
    for style in StairStyle::ALL {
        let blocks = styled(style, Underside::Supports);
        let posts = named(&blocks, "Support");
        assert!(!posts.is_empty(), "{style:?} has no supports");
        for post in posts {
            let foot = post.center.y - post.size.y / 2.0;
            let on_plate = named(&blocks, "BasePlate").iter().any(|plate| {
                (plate.center.y + plate.size.y / 2.0 - foot).abs() < 1e-3
                    && Vec2::new(
                        plate.center.x - post.center.x,
                        plate.center.z - post.center.z,
                    )
                    .length()
                        < 0.05
            });
            assert!(
                foot.abs() < 1e-3 || on_plate,
                "{style:?}: a post's foot at {foot}"
            );
            // Something stands on its top: a beam across, or the stairs.
            let top = Vec3::new(
                post.center.x,
                post.center.y + post.size.y / 2.0 - 0.1,
                post.center.z,
            );
            let others: Vec<Block> = blocks
                .iter()
                .filter(|b| !std::ptr::eq(*b, post))
                .cloned()
                .collect();
            let gap = first_above(&others, top);
            assert!(
                gap.is_some_and(|g| g < 0.15),
                "{style:?}: nothing on a post ({gap:?})"
            );
        }
    }
}

#[test]
fn open_and_custom_stairs_have_nothing_under_them_but_their_own_underside() {
    for style in StairStyle::ALL {
        for underside in [Underside::Open, Underside::Custom] {
            let blocks = styled(style, underside);
            for name in ["Support", "SupportBeam", "Infill"] {
                assert!(
                    named(&blocks, name).is_empty(),
                    "{style:?} {underside:?} has {name}"
                );
            }
            // You can walk under the high end.
            let below = Vec3::new(0.0, 0.0, 10.0);
            let up = first_above(&blocks, below).unwrap_or(f32::MAX);
            assert!(up > 5.0, "{style:?} {underside:?}: only {up} of headroom");
        }
    }
}

#[test]
fn a_solid_underside_is_filled_down_to_the_ground() {
    for style in StairStyle::ALL {
        let blocks = styled(style, Underside::Solid);
        for z in [3.3, 6.3, 10.3] {
            let up = first_above(&blocks, Vec3::new(0.0, -0.1, z));
            assert!(
                up.is_some_and(|u| u < 0.15),
                "{style:?}: open under {z} ({up:?})"
            );
        }
    }
}

#[test]
fn an_open_residential_stair_shows_its_cut_stringers_and_the_backs_of_its_steps() {
    // Open underneath, as one is before it's plastered (the coordinator's
    // review, 2026-12-25): stringers between the skirts, and from below
    // the backs of the treads and risers between them.
    let blocks = styled(StairStyle::Residential, Underside::Open);
    assert!(named(&blocks, "Soffit").is_empty());
    let stringers = named(&blocks, "Stringer");
    assert!(stringers.len() >= 2, "{} stringers", stringers.len());
    let up = first_above(&blocks, Vec3::new(0.7, 0.0, 8.0)).unwrap();
    let shown: Vec<&str> = blocks
        .iter()
        .filter(|b| {
            first_above(std::slice::from_ref(*b), Vec3::new(0.7, 0.0, 8.0))
                .is_some_and(|u| (u - up).abs() < 1e-4)
        })
        .map(|b| b.name)
        .collect();
    assert!(
        shown.iter().any(|n| *n == "Step" || *n == "Riser"),
        "from below it shows {shown:?}"
    );
}

#[test]
fn masonry_stairs_look_finished_from_below_when_open() {
    // Seen from under the flight, a waist slab, not the backs of the steps.
    for (style, name) in [
        (StairStyle::Concrete, "Waist"),
        (StairStyle::Stone, "Waist"),
    ] {
        let blocks = styled(style, Underside::Open);
        assert!(!named(&blocks, name).is_empty(), "{style:?} has no {name}");
        let up = first_above(&blocks, Vec3::new(0.0, 0.0, 8.0)).unwrap();
        let hit: Vec<&Block> = blocks
            .iter()
            .filter(|b| {
                first_above(std::slice::from_ref(*b), Vec3::new(0.0, 0.0, 8.0))
                    .is_some_and(|u| (u - up).abs() < 1e-4)
            })
            .collect();
        assert!(
            hit.iter().any(|b| b.name == name),
            "{style:?} shows {:?}",
            hit[0].name
        );
    }
}

#[test]
fn each_style_draws_its_pieces_in_their_own_looks() {
    let blocks = made(&[
        ("Start", point(0.0, 0.0)),
        ("End", point(0.0, 12.0)),
        ("Style", item("PlanStairStyle", "Residential")),
        (
            "RiserMaterialVariant",
            Value::String("risers.material.json".into()),
        ),
        (
            "SideColor",
            Value::Color3(axcenity_core::Color3::new(0.1, 0.2, 0.3)),
        ),
    ]);
    let variant = |b: &Block| match &b.look {
        Look::Part { variant, .. } => variant.clone(),
        Look::Swept(swept) => swept.variant.clone(),
        _ => None,
    };
    let color = |b: &Block| match &b.look {
        Look::Part { color, .. } => *color,
        Look::Swept(swept) => swept.color,
        _ => unreachable!(),
    };
    assert!(
        named(&blocks, "Riser")
            .iter()
            .all(|b| variant(b).as_deref() == Some("risers.material.json"))
    );
    assert!(named(&blocks, "Step").iter().all(|b| variant(b).is_none()));
    let skirts = named(&blocks, "Skirt");
    assert_eq!(skirts.len(), 2);
    assert!(
        skirts
            .iter()
            .all(|b| color(b) == axcenity_core::Color3::new(0.1, 0.2, 0.3))
    );
}

#[test]
fn extruded_sides_are_closed_and_face_out() {
    for style in StairStyle::ALL {
        for block in styled(style, Underside::Open) {
            if let Look::Swept(swept) = &block.look {
                let volume = swept.body.volume();
                assert!(volume > 0.0, "{style:?} {} turned inside out", block.name);
                assert!(
                    !swept.body.pieces.is_empty(),
                    "{} has nothing to collide",
                    block.name
                );
            }
        }
    }
}

#[test]
fn stairs_saved_before_styles_keep_their_look() {
    // Solid off, no Style or Underside of their own: open treads on
    // stringers, posts under the landing and none under the flights.
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let low = stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(0.0, 8.0)),
            ("Solid", Value::Bool(false)),
        ],
    );
    stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 8.0)),
            ("End", point(8.0, 8.0)),
            ("Solid", Value::Bool(false)),
        ],
    );
    let read = Plan::of(&world, plan).unwrap();
    let first = read.stairs.iter().find(|s| s.id == low).unwrap();
    assert_eq!(first.style, StairStyle::Basic);
    assert_eq!(first.underside, Underside::Supports);
    assert!(first.legacy_open && !first.solid);
    let blocks = stair_blocks(first);
    assert_eq!(named(&blocks, "Stringer").len(), 2);
    assert_eq!(
        named(&blocks, "Support").len(),
        4,
        "the landing's corners only"
    );
    assert!(named(&blocks, "SupportBeam").is_empty());
    // Picking Supports on purpose adds posts under the flight too.
    world
        .set_property(low, "Underside", item("PlanUnderside", "Supports"))
        .unwrap();
    world.set_property(low, "Solid", Value::Bool(true)).unwrap();
    let read = Plan::of(&world, plan).unwrap();
    let first = read.stairs.iter().find(|s| s.id == low).unwrap();
    assert!(!first.legacy_open);
    assert!(named(&stair_blocks(first), "Support").len() >= 4);
}

#[test]
fn a_column_with_no_height_reaches_up_under_the_stairs() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(0.0, 12.0)),
            ("Style", item("PlanStairStyle", "Industrial")),
            ("Underside", item("PlanUnderside", "Custom")),
        ],
    );
    let column = world.create(ClassName::PlanColumn).unwrap();
    world.set_parent(column, Some(plan)).unwrap();
    // Under the channel on one side.
    world
        .set_property(column, "Point", point(1.9, 9.0))
        .unwrap();
    world
        .set_property(column, "Width", Value::Number(0.3))
        .unwrap();
    let read = Plan::of(&world, plan).unwrap();
    let col = &read.columns[0];
    let top = col.top(&read);
    let blocks = stair_blocks(&read.stairs[0]);
    let up = first_above(&blocks, Vec3::new(1.9, 0.0, 9.0)).unwrap();
    // It reaches the lowest of the underside across its top (the slope
    // drops toward the foot).
    assert!(
        top <= up + 1e-3 && top > up - 0.3,
        "column top {top}, stairs' underside {up}"
    );
    assert!(top < read.settings.wall_height - 1.0);
    // Under the open grating it still stops under the treads, not
    // between their bars.
    world
        .set_property(column, "Point", point(1.0, 9.0))
        .unwrap();
    let read = Plan::of(&world, plan).unwrap();
    let under_treads = read.columns[0].top(&read);
    assert!(
        under_treads < read.settings.wall_height - 1.0,
        "{under_treads}"
    );
    let pieces = column_blocks(&read, col);
    let highest = pieces
        .iter()
        .map(|b| b.center.y + b.size.y / 2.0)
        .fold(f32::MIN, f32::max);
    assert!((highest - top).abs() < 0.05, "{highest} vs {top}");
}

#[test]
fn turning_stairs_and_landings_take_their_style_too() {
    for style in StairStyle::ALL {
        for shape in [StairShape::L, StairShape::U] {
            let blocks = made(&[
                ("Start", point(0.0, 0.0)),
                ("End", point(0.0, 6.0)),
                ("Shape", item("PlanStairShape", shape.name())),
                ("Style", item("PlanStairStyle", style.name())),
                ("Underside", item("PlanUnderside", "Supports")),
            ]);
            assert!(!named(&blocks, "Landing").is_empty(), "{style:?} {shape:?}");
            assert!(!named(&blocks, "Support").is_empty(), "{style:?} {shape:?}");
        }
    }
}

/// The blocks a lone ramp 30 long climbing 2 makes with `underside`.
fn ramp_with(underside: &str) -> Vec<Block> {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let ramp = world.create(ClassName::PlanRamp).unwrap();
    world.set_parent(ramp, Some(plan)).unwrap();
    for (name, value) in [
        ("Start", point(0.0, 0.0)),
        ("End", point(0.0, 30.0)),
        ("Rise", Value::Number(2.0)),
        // No railings: their bottom rails stand on blocks named Support too.
        ("Railing", item("PlanStairRailing", "None")),
        ("Underside", item("PlanUnderside", underside)),
    ] {
        world.set_property(ramp, name, value).unwrap();
    }
    let read = Plan::of(&world, plan).unwrap();
    crate::floor_plan::ramp_blocks(&read, &read.ramps[0])
}

#[test]
fn ramps_take_the_same_underneath_choice() {
    let solid = ramp_with("Solid");
    let open = ramp_with("Open");
    let supports = ramp_with("Supports");
    // Solid is as ramps always were: filled down to the floor.
    let foot = |blocks: &[Block], z: f32| first_above(blocks, Vec3::new(0.0, -0.1, z));
    assert!(
        foot(&solid, 25.0).unwrap() < 0.15,
        "{:?}",
        foot(&solid, 25.0)
    );
    // Open: the walking surface up high, and nothing under it.
    let up_open = foot(&open, 25.0).unwrap();
    assert!(up_open > 1.0, "open ramp's underside at {up_open}");
    assert!(named(&open, "Support").is_empty());
    // Its top is where the solid ramp's is.
    let top = |blocks: &[Block]| {
        blocks
            .iter()
            .filter(|b| b.name == "Ramp" || b.name == "Landing")
            .map(|b| {
                let half = b.size / 2.0;
                (0..8)
                    .map(|i| {
                        let c = Vec3::new(
                            if i & 1 == 0 { -half.x } else { half.x },
                            if i & 2 == 0 { -half.y } else { half.y },
                            if i & 4 == 0 { -half.z } else { half.z },
                        );
                        (b.center + b.rotation * c).y
                    })
                    .fold(f32::MIN, f32::max)
            })
            .fold(f32::MIN, f32::max)
    };
    assert!(
        (top(&solid) - top(&open)).abs() < 0.05,
        "{} vs {}",
        top(&solid),
        top(&open)
    );
    // Supports: posts standing on the floor, reaching up to it.
    let posts = named(&supports, "Support");
    assert!(posts.len() >= 2, "{}", posts.len());
    for post in posts {
        assert!(lowest(post).abs() < 0.05, "post foot {}", lowest(post));
    }
}
