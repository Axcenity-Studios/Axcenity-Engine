//! Shaped tops (`floor_plan/openings/shaped.rs`): arches and circles cut in
//! a wall exactly, filled back in round the shape, with a frame, glass,
//! bars and a door's casing that follow it.

use axcenity_core::{EnumItem, InstanceId, Value, World};
use glam::Vec2;

use crate::building::{Block, Look};
use crate::floor_plan::{Hole, Layout, OpeningTop, Plan, opening_blocks, wall_blocks};
use crate::floor_plan_tests::{floor_plan, make, opening, square};

pub(crate) fn top(name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanOpeningTop".to_owned(),
        item: name.to_owned(),
    })
}

/// A square house 20 across, its first wall (z 0, 1 thick, 8 tall) with
/// one opening of `kind` in it set as `properties` say.
pub(crate) fn house(kind: &str, properties: &[(&str, Value)]) -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let id = opening(&mut world, plan, walls[0], kind);
    world
        .set_property(id, "Offset", Value::Number(10.0))
        .unwrap();
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
    (world, plan, id)
}

pub(crate) fn read(world: &World, plan: InstanceId) -> (Plan, Layout) {
    let plan = Plan::of(world, plan).unwrap();
    let layout = Layout::of(&plan);
    (plan, layout)
}

/// How much solid `blocks` hold: boxes, wedges (half a box) and meshes.
pub(crate) fn solid(blocks: &[Block]) -> f32 {
    blocks
        .iter()
        .map(|block| match &block.look {
            Look::Swept(swept) => swept.body.volume() as f32,
            Look::Part { wedge, .. } => {
                let s = block.size;
                s.x * s.y * s.z * if *wedge { 0.5 } else { 1.0 }
            }
            Look::Model(_) => 0.0,
        })
        .sum()
}

pub(crate) fn meshes<'a>(blocks: &'a [Block], name: &str) -> Vec<&'a Block> {
    blocks
        .iter()
        .filter(|b| b.name == name && matches!(b.look, Look::Swept(_)))
        .collect()
}

pub(crate) fn area(points: &[Vec2]) -> f32 {
    let n = points.len();
    (0..n)
        .map(|i| points[i].perp_dot(points[(i + 1) % n]))
        .sum::<f32>()
        / 2.0
}

fn hole(shape: OpeningTop, rise: f32) -> Hole {
    Hole {
        from: 0.0,
        to: 4.0,
        sill: 3.0,
        top: 9.0,
        trim: 0.0,
        shape,
        rise,
        free: None,
        surround: Default::default(),
        drive_through: false,
        passage: false,
    }
}

#[test]
fn each_top_is_an_outline_inside_its_box_that_touches_its_top() {
    for (shape, rise) in [
        (OpeningTop::Segmental, 0.6),
        (OpeningTop::Round, 2.0),
        (OpeningTop::Pointed, 3.0),
        (OpeningTop::Pointed, 1.0),
        (OpeningTop::Circle, 0.0),
    ] {
        let hole = hole(shape, rise);
        let outline = hole.outline();
        assert!(area(&outline) > 0.0, "{shape:?} turns anticlockwise");
        for p in &outline {
            assert!(
                p.x >= -1e-4 && p.x <= 4.0 + 1e-4 && p.y >= 3.0 - 1e-4 && p.y <= 9.0 + 1e-4,
                "{shape:?} {p}"
            );
        }
        let highest = outline.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((highest - 9.0).abs() < 1e-4, "{shape:?} {highest}");
        // Its crown is in the middle.
        let crown = outline.iter().find(|p| (p.y - 9.0).abs() < 1e-4).unwrap();
        assert!((crown.x - 2.0).abs() < 0.2, "{shape:?} {crown}");
    }
    // A half round over straight sides: a box 4 by 4 and half a circle
    // of radius 2.
    let round = hole(OpeningTop::Round, 2.0).outline();
    let expected = 16.0 + std::f32::consts::PI * 2.0;
    assert!((area(&round) - expected).abs() < 0.05, "{}", area(&round));
    // A flat top is its box.
    assert_eq!(hole(OpeningTop::Flat, 0.0).outline().len(), 4);
    assert!(!hole(OpeningTop::Flat, 0.0).is_shaped());
}

#[test]
fn what_a_shape_leaves_of_its_box_is_the_box_less_the_shape() {
    use crate::floor_plan::openings_shaped_leftover as leftover;
    for (shape, rise, pieces) in [
        (OpeningTop::Round, 2.0, 2),
        (OpeningTop::Pointed, 3.0, 2),
        (OpeningTop::Segmental, 0.6, 2),
        (OpeningTop::Circle, 0.0, 4),
    ] {
        let hole = hole(shape, rise);
        let outline = hole.outline();
        let regions = leftover((0.0, 4.0, 3.0, 9.0), &outline);
        assert_eq!(regions.len(), pieces, "{shape:?}");
        let left: f32 = regions.iter().map(|r| area(r)).sum();
        assert!(
            regions.iter().all(|r| area(r) > 0.0),
            "{shape:?}: each region anticlockwise"
        );
        assert!(
            (left - (24.0 - area(&outline))).abs() < 1e-3,
            "{shape:?}: {left}"
        );
    }
    // A shape off the box's sides leaves the box with a hole in it.
    let small = [
        Vec2::new(1.0, 4.0),
        Vec2::new(3.0, 4.0),
        Vec2::new(2.0, 6.0),
    ];
    let regions = leftover((0.0, 4.0, 3.0, 9.0), &small);
    assert_eq!(regions.len(), 2);
    assert!(area(&regions[1]) < 0.0, "the hole turns clockwise");
}

#[test]
fn an_arched_hole_takes_only_its_shape_out_of_the_wall() {
    // A window 4 wide and 6 tall (3 to 9 up) in a wall 1 thick.
    let size = [("Height", Value::Number(6.0))];
    let (world, plan, _) = house("Window", &size);
    let (flat_plan, flat_layout) = read(&world, plan);
    let flat = solid(&wall_blocks(&flat_plan, &flat_layout, 0));
    for (shape, rise) in [
        ("Round", 2.0),
        ("Pointed", 3.0),
        ("Segmental", 0.6),
        ("Circle", 0.0),
    ] {
        let mut properties = size.to_vec();
        properties.push(("Top", top(shape)));
        properties.push(("TopRise", Value::Number(rise)));
        let (world, plan, id) = house("Window", &properties);
        let (p, layout) = read(&world, plan);
        let blocks = wall_blocks(&p, &layout, 0);
        let hole = p
            .hole(p.openings.iter().find(|o| o.id == id).unwrap())
            .unwrap();
        // What the box and the shape differ by, through the wall.
        let filled = 24.0 - area(&hole.outline());
        let made = solid(&blocks) - flat;
        assert!((made - filled).abs() < 0.01, "{shape}: {made} vs {filled}");
        assert!(!meshes(&blocks, "Wall").is_empty(), "{shape}");
    }
}

#[test]
fn an_arched_window_has_a_curved_frame_and_fixed_glass_over_its_transom() {
    let (world, plan, id) = house(
        "Window",
        &[
            ("Height", Value::Number(6.0)),
            ("Top", top("Round")),
            ("PanesAcross", Value::Number(3.0)),
            (
                "WindowType",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanWindowType".to_owned(),
                    item: "DoubleHung".to_owned(),
                }),
            ),
        ],
    );
    let (p, layout) = read(&world, plan);
    let opening = p.openings.iter().find(|o| o.id == id).unwrap();
    let hole = p.hole(opening).unwrap();
    // A half round over a hole 4 wide rises 2 (its own), springing at 7.
    assert!((hole.rise - 2.0).abs() < 1e-5);
    assert!((hole.spring() - 7.0).abs() < 1e-5);
    let blocks = opening_blocks(&p, &layout, opening);
    // The double hung sashes stay under the spring line.
    let sashes: Vec<&Block> = blocks.iter().filter(|b| b.name == "Sash").collect();
    assert!(!sashes.is_empty());
    for sash in &sashes {
        assert!(sash.center.y + sash.size.y / 2.0 <= 7.0 + 1e-3, "{sash:?}");
    }
    // A curved frame and one light of glass in the arch, above it.
    let frame = meshes(&blocks, "Frame");
    assert_eq!(frame.len(), 1);
    let glass = meshes(&blocks, "Glass");
    assert_eq!(glass.len(), 1);
    assert!(glass[0].center.y > 7.0 && glass[0].center.y < 9.0);
    // The arch's frame reaches the hole's top and both its sides.
    let f = frame[0];
    assert!((f.center.y + f.size.y / 2.0 - 9.0).abs() < 1e-3, "{f:?}");
    assert!((f.size.x - 4.0).abs() < 1e-3, "{f:?}");
    // The panes' two upright bars carry on up into the arch, inside it.
    let bars: Vec<&Block> = blocks
        .iter()
        .filter(|b| b.name == "Bar" && b.center.y > 7.0)
        .collect();
    assert_eq!(bars.len(), 2, "{bars:?}");
    for bar in bars {
        let top = bar.center.y + bar.size.y / 2.0;
        let x = bar.center.x - 10.0;
        // Under the frame's inner curve, 0.3 in from the arch.
        let under = 7.0 + (1.7f32.powi(2) - x * x).max(0.0).sqrt();
        assert!(top <= under + 0.05, "{x} {top} {under}");
    }
}

#[test]
fn a_circle_window_is_one_fixed_light_and_never_opens() {
    let (world, plan, id) = house(
        "Window",
        &[
            ("Top", top("Circle")),
            ("PanesAcross", Value::Number(2.0)),
            ("PanesUp", Value::Number(2.0)),
            (
                "WindowType",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanWindowType".to_owned(),
                    item: "Casement".to_owned(),
                }),
            ),
        ],
    );
    let (p, layout) = read(&world, plan);
    let opening = p.openings.iter().find(|o| o.id == id).unwrap();
    let blocks = opening_blocks(&p, &layout, opening);
    assert!(blocks.iter().all(|b| b.name != "Sash"));
    // Every mesh closes round its solid, its triangles facing out.
    for block in &blocks {
        if let Look::Swept(swept) = &block.look {
            assert!(swept.body.volume() > 0.0, "{}", block.name);
        }
    }
    assert_eq!(meshes(&blocks, "Frame").len(), 1);
    assert_eq!(meshes(&blocks, "Glass").len(), 1);
    // A cross of bars, one up and one across, inside the round frame.
    let bars: Vec<&Block> = blocks.iter().filter(|b| b.name == "Bar").collect();
    assert_eq!(bars.len(), 2, "{bars:?}");
    for bar in bars {
        assert!(bar.size.max_element() < 4.0 - 0.5, "{bar:?}");
    }
    // Its glass is see-through as a part's would be.
    let Look::Swept(swept) = &meshes(&blocks, "Glass")[0].look else {
        unreachable!()
    };
    assert!(swept.transparency > 0.0);
}

#[test]
fn a_door_keeps_its_leaf_under_its_arch_and_its_casing_follows_the_arch() {
    let (world, plan, id) = house(
        "Door",
        &[
            ("Sill", Value::Number(0.0)),
            ("Height", Value::Number(7.5)),
            ("Top", top("Round")),
            // More than a door may: half its height.
            ("TopRise", Value::Number(6.0)),
        ],
    );
    let (p, layout) = read(&world, plan);
    let opening = p.openings.iter().find(|o| o.id == id).unwrap();
    let hole = p.hole(opening).unwrap();
    assert!((hole.rise - 3.75).abs() < 1e-5, "{}", hole.rise);
    let blocks = opening_blocks(&p, &layout, opening);
    let spring = hole.spring();
    let leaf: Vec<&Block> = blocks.iter().filter(|b| b.name == "Leaf").collect();
    assert!(!leaf.is_empty());
    for piece in leaf {
        assert!(piece.center.y + piece.size.y / 2.0 < spring, "{piece:?}");
    }
    // A casing each face, swept up, round the arch and down: as tall as
    // the hole and more.
    let casing = meshes(&blocks, "Casing");
    assert_eq!(casing.len(), 2);
    for c in casing {
        assert!(c.center.y + c.size.y / 2.0 > hole.top, "{c:?}");
    }
    // A door can't be a circle: it takes a half round.
    let (world, plan, id) = house(
        "Door",
        &[("Sill", Value::Number(0.0)), ("Top", top("Circle"))],
    );
    let (p, _) = read(&world, plan);
    let hole = p
        .hole(p.openings.iter().find(|o| o.id == id).unwrap())
        .unwrap();
    assert_eq!(hole.shape, OpeningTop::Round);
}

#[test]
fn a_shallow_arch_rises_no_more_than_a_half_round() {
    let (world, plan, id) = house(
        "Window",
        &[("Top", top("Segmental")), ("TopRise", Value::Number(3.0))],
    );
    let (p, _) = read(&world, plan);
    let hole = p
        .hole(p.openings.iter().find(|o| o.id == id).unwrap())
        .unwrap();
    assert!((hole.rise - 2.0).abs() < 1e-5);
    // Its own rise is a sixth of its width.
    let (world, plan, id) = house("Window", &[("Top", top("Segmental"))]);
    let (p, _) = read(&world, plan);
    let hole = p
        .hole(p.openings.iter().find(|o| o.id == id).unwrap())
        .unwrap();
    assert!((hole.rise - 4.0 / 6.0).abs() < 1e-5);
}

#[test]
fn a_flat_top_makes_what_it_always_did() {
    let (mut world, plan, id) = house("Window", &[]);
    let (p, layout) = read(&world, plan);
    let before = opening_blocks(&p, &layout, &p.openings[0]);
    let walls_before = wall_blocks(&p, &layout, 0);
    world.set_property(id, "Top", top("Flat")).unwrap();
    world
        .set_property(id, "TopRise", Value::Number(2.0))
        .unwrap();
    let (p, layout) = read(&world, plan);
    assert_eq!(opening_blocks(&p, &layout, &p.openings[0]), before);
    assert_eq!(wall_blocks(&p, &layout, 0), walls_before);
}

#[test]
fn cladding_follows_an_arch_and_its_fill_carries_no_courses() {
    let (mut world, plan, _) = house(
        "Window",
        &[("Height", Value::Number(6.0)), ("Top", top("Pointed"))],
    );
    world
        .set_property(plan, "Cladding", Value::Bool(true))
        .unwrap();
    let (p, layout) = read(&world, plan);
    let blocks = wall_blocks(&p, &layout, 0);
    let fills = meshes(&blocks, "Cladding");
    assert_eq!(fills.len(), 1, "one fill on the outside face");
    // In the hole's box, over its spring line, on the outside face.
    let fill = fills[0];
    assert!(fill.center.y > 6.0 && fill.center.y < 9.0, "{fill:?}");
    assert!(fill.center.z < -0.3, "{fill:?}");
    // And the whole house still makes without trouble.
    make(&mut world);
}
