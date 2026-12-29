//! Door leaf styles (`DoorStyle`, the building list's group 6): raised
//! panels, Craftsman, plank and Dutch leaves, made as a joiner makes
//! them, and still swung, broken and made again like any leaf.

use axcenity_core::{EnumItem, Value, World};
use glam::{Quat, Vec3};

use crate::breakable::Kind;
use crate::building::{Block, Look};
use crate::floor_plan::{Layout, Opening, Plan, opening_blocks};
use crate::floor_plan_tests::{floor_plan, opening, square};

fn style(name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanDoorStyle".to_owned(),
        item: name.to_owned(),
    })
}

const STYLES: [&str; 8] = [
    "Shaker",
    "Slab",
    "TwoPanel",
    "FourPanel",
    "SixPanel",
    "Craftsman",
    "Plank",
    "Dutch",
];

/// The plan of a square house with a real-size door (2.95 by 6) 10 along
/// its first wall (at z 0, the house on its +z side), set as
/// `properties` say, and the door.
fn door(properties: &[(&str, Value)]) -> (Plan, Opening) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [
        ("Sill", Value::Number(0.0)),
        ("Width", Value::Number(2.95)),
        ("Height", Value::Number(6.0)),
        ("Offset", Value::Number(10.0)),
    ]
    .iter()
    .chain(properties)
    {
        world.set_property(door, name, value.clone()).unwrap();
    }
    let plan = Plan::of(&world, plan).unwrap();
    let door = plan.openings.iter().find(|o| o.id == door).unwrap().clone();
    (plan, door)
}

fn blocks(properties: &[(&str, Value)]) -> Vec<Block> {
    let (plan, door) = door(properties);
    opening_blocks(&plan, &Layout::of(&plan), &door)
}

fn named<'a>(blocks: &'a [Block], name: &str) -> Vec<&'a Block> {
    blocks.iter().filter(|b| b.name == name).collect()
}

fn swept(block: &Block) -> Option<&crate::building::Swept> {
    match &block.look {
        Look::Swept(swept) => Some(swept),
        _ => None,
    }
}

/// Where `block`'s solid's points are, on the plan.
fn points(block: &Block) -> Vec<Vec3> {
    let swept = swept(block).unwrap();
    swept
        .body
        .positions
        .iter()
        .map(|&p| block.center + block.rotation * Vec3::from(p))
        .collect()
}

/// How many leaves breakable doors read `blocks` as: a `Leaf` after a
/// leaf's other parts starts the next one.
fn leaves_read(blocks: &[Block]) -> usize {
    let (mut leaves, mut in_rest) = (0, true);
    for block in blocks {
        if Kind::of(block.name) != Some(Kind::Leaf) {
            continue;
        }
        let frame = block.name == "Leaf";
        if frame && in_rest {
            leaves += 1;
        }
        in_rest = !frame;
    }
    leaves
}

#[test]
fn a_door_saved_before_styles_is_made_as_it_was_a_shaker_leaf_of_four_flat_panels() {
    let old = blocks(&[]);
    let shaker = blocks(&[("DoorStyle", style("Shaker"))]);
    assert_eq!(old, shaker);
    let panels = named(&old, "Panel");
    assert_eq!(panels.len(), 4);
    assert!(panels.iter().all(|p| matches!(p.look, Look::Part { .. })));
}

#[test]
fn every_style_reads_as_one_leaf_or_two_and_keeps_its_parts_while_it_swings() {
    for name in STYLES {
        for leaves in [1.0, 2.0] {
            let width = if leaves > 1.0 { 5.6 } else { 2.95 };
            let set = [
                ("DoorStyle", style(name)),
                ("Leaves", Value::Number(leaves)),
                ("Width", Value::Number(width)),
            ];
            let (plan, mut door) = door(&set);
            let layout = Layout::of(&plan);
            let shut = opening_blocks(&plan, &layout, &door);
            assert_eq!(leaves_read(&shut), leaves as usize, "{name} x{leaves}");
            // The rig moves the parts it made, one by one: the same
            // count at every point of the swing.
            for opened in [0.3, 1.0] {
                door.opened = opened;
                let open = opening_blocks(&plan, &layout, &door);
                assert_eq!(open.len(), shut.len(), "{name} x{leaves} at {opened}");
                for (a, b) in shut.iter().zip(&open) {
                    assert_eq!(a.name, b.name, "{name}");
                }
            }
        }
    }
}

#[test]
fn raised_panels_are_bevelled_solids_that_face_out_and_turn_with_their_leaf() {
    for (name, count, sizes) in [("TwoPanel", 2, 2), ("FourPanel", 4, 2), ("SixPanel", 6, 3)] {
        // Ajar 40 degrees, a pair: each leaf turned its own way.
        let made = blocks(&[
            ("DoorStyle", style(name)),
            ("Leaves", Value::Number(2.0)),
            ("Width", Value::Number(5.6)),
            ("Open", Value::Number(40.0)),
        ]);
        let panels = named(&made, "Panel");
        // Two leaves, each wide enough for two columns.
        assert_eq!(panels.len(), count * 2, "{name}");
        let mut shared = Vec::new();
        for panel in &panels {
            let swept = swept(panel).expect("a raised panel is a solid");
            assert!(swept.body.volume() > 0.0, "{name}: a panel faces in");
            // Its field stands between a flat panel's thickness and the
            // leaf's, so its faces sit a little under the stiles'.
            assert!(
                panel.size.z > 0.15 && panel.size.z < 0.2,
                "{name}: {}",
                panel.size
            );
            if !shared.iter().any(|s| std::ptr::eq(*s, swept)) {
                shared.push(swept);
            }
        }
        // Panels the same size share one solid, a model of their own.
        assert_eq!(shared.len(), sizes * 2, "{name}");
        // Each panel turns as the leaf it's in: as the stiles made
        // before it, each leaf's parts coming together.
        let mut stile: Option<&Block> = None;
        for block in &made {
            if block.name == "Leaf" && block.size.y > 5.0 {
                stile = Some(block);
            }
            if block.name == "Panel" {
                let stile = stile.expect("a panel after its stiles");
                // (f32 acos: a few thousandths for the same turn.)
                assert!(
                    stile.rotation.angle_between(block.rotation) < 2e-3,
                    "{name}"
                );
                assert!(stile.rotation.angle_between(Quat::IDENTITY) > 0.1);
            }
        }
    }
}

#[test]
fn a_six_panel_leaf_has_short_panels_at_its_top_tall_ones_in_its_middle_and_its_foot_between() {
    let made = blocks(&[("DoorStyle", style("SixPanel"))]);
    let mut tall: Vec<(f32, f32)> = named(&made, "Panel")
        .iter()
        .map(|p| (p.center.y, p.size.y))
        .collect();
    tall.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(tall.len(), 6);
    let (foot, middle, top) = (tall[0].1, tall[2].1, tall[4].1);
    assert!(top < foot && foot < middle, "{tall:?}");
}

#[test]
fn a_craftsman_leaf_has_three_lights_over_a_dentil_shelf_and_two_tall_flat_panels() {
    let made = blocks(&[("DoorStyle", style("Craftsman"))]);
    let glass = named(&made, "Glass");
    assert_eq!(glass.len(), 3);
    let panels = named(&made, "Panel");
    assert_eq!(panels.len(), 2);
    let lowest_glass = glass
        .iter()
        .map(|g| g.center.y - g.size.y / 2.0)
        .fold(f32::MAX, f32::min);
    assert!(panels.iter().all(|p| p.center.y < lowest_glass));
    assert!(panels.iter().all(|p| p.size.y > 2.0), "the panels are tall");
    // The shelf: a Leaf box out past the leaf's outside face (the house
    // is on +z), its top at the glass's foot, with the dentils under it.
    let leaf_face = named(&made, "Leaf")
        .iter()
        .filter(|b| b.size.y > 5.0)
        .map(|b| b.center.z - b.size.z / 2.0)
        .fold(f32::MAX, f32::min);
    let shelf = named(&made, "Leaf")
        .into_iter()
        .find(|b| {
            matches!(b.look, Look::Part { .. }) && b.center.z + b.size.z / 2.0 <= leaf_face + 1e-3
        })
        .expect("a shelf outside");
    assert!((shelf.center.y + shelf.size.y / 2.0 - lowest_glass).abs() < 0.05);
    let dentils = named(&made, "Leaf")
        .into_iter()
        .find(|b| swept(b).is_some())
        .expect("dentils");
    let pieces = swept(dentils).unwrap().body.pieces.len();
    assert!((5..=12).contains(&pieces), "{pieces} dentils");
    assert!(dentils.center.y < shelf.center.y);
}

#[test]
fn a_plank_leaf_is_grooved_boards_ledged_and_braced_inside_its_braces_rising_from_its_hinges() {
    let made = blocks(&[("DoorStyle", style("Plank"))]);
    assert!(named(&made, "Panel").is_empty());
    let solids: Vec<&Block> = named(&made, "Leaf")
        .into_iter()
        .filter(|b| swept(b).is_some())
        .collect();
    // The boards (one solid of seven), then two braces.
    assert_eq!(solids.len(), 3);
    assert_eq!(swept(solids[0]).unwrap().body.pieces.len(), 7);
    let hinge = named(&made, "Hinge")[0].center;
    let boards_inside = points(solids[0])
        .iter()
        .map(|p| p.z)
        .fold(f32::MIN, f32::max);
    for brace in &solids[1..] {
        let points = points(brace);
        let low = points.iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        let high = points.iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        assert!(
            (low.x - hinge.x).abs() < (high.x - hinge.x).abs(),
            "a brace's foot is on the hinge side"
        );
        // Inside the boards, on the house's side.
        assert!(points.iter().all(|p| p.z > boards_inside - 1e-3), "{low}");
    }
    // Three ledges across inside, the middle one behind the handle.
    let ledges: Vec<&Block> = named(&made, "Leaf")
        .into_iter()
        .filter(|b| matches!(b.look, Look::Part { .. }))
        .collect();
    assert_eq!(ledges.len(), 3);
    let handle = named(&made, "Handle")
        .iter()
        .map(|h| h.center.y)
        .fold(0.0, f32::max);
    assert!(
        ledges
            .iter()
            .any(|l| (l.center.y - handle).abs() < l.size.y / 2.0)
    );
    // Each ledge stops short of the leaf's edges, so the leaf can close.
    let along: Vec<f32> = points(solids[0]).iter().map(|p| p.x).collect();
    let (from, to) = along
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    let latch_right = (to - hinge.x).abs() > (from - hinge.x).abs();
    for ledge in &ledges {
        let (low, high) = (
            ledge.center.x - ledge.size.x / 2.0,
            ledge.center.x + ledge.size.x / 2.0,
        );
        assert!(low > from + 0.04 && high < to - 0.04, "{ledge:?}");
        let latch_gap = if latch_right { to - high } else { low - from };
        assert!(latch_gap > 0.1, "{latch_gap}");
    }
}

#[test]
fn a_dutch_leaf_splits_over_its_handle_with_glass_above_and_a_shelf_over_the_joint() {
    // Its own panes left as they are: three lights across, two up.
    let made = blocks(&[("DoorStyle", style("Dutch"))]);
    let frame: Vec<&Block> = named(&made, "Leaf");
    let leaf_face = frame
        .iter()
        .filter(|b| b.size.y > 1.5)
        .map(|b| b.center.z - b.size.z / 2.0)
        .fold(f32::MAX, f32::min);
    let outside = |b: &&Block| b.center.z + b.size.z / 2.0 <= leaf_face + 1e-3;
    let covers = |b: &Block, y: f32| (b.center.y - y).abs() < b.size.y / 2.0;
    // Heights only the shelf covers: the joint between the two halves.
    let foot = frame
        .iter()
        .map(|b| b.center.y - b.size.y / 2.0)
        .fold(f32::MAX, f32::min);
    let top = frame
        .iter()
        .map(|b| b.center.y + b.size.y / 2.0)
        .fold(f32::MIN, f32::max);
    let joint: Vec<f32> = (0..6000)
        .map(|i| i as f32 * 0.001)
        .filter(|&y| y > foot && y < top)
        .filter(|&y| !frame.iter().filter(|b| !outside(b)).any(|b| covers(b, y)))
        .collect();
    assert!(!joint.is_empty(), "the halves are apart inside");
    let shelf = frame.iter().find(|b| outside(b)).expect("a shelf outside");
    assert!(
        joint.iter().all(|&y| covers(shelf, y)),
        "the shelf covers the joint"
    );
    let handle = named(&made, "Handle")
        .iter()
        .map(|h| h.center.y)
        .fold(0.0, f32::max);
    assert!(joint[0] > handle + 0.3);
    let glass = named(&made, "Glass");
    assert_eq!(glass.len(), 6);
    assert!(glass.iter().all(|g| g.center.y > joint[0]));
    assert_eq!(named(&made, "Panel").len(), 2);
    // Its bars are the door's own, in its colour, through to both faces.
    let bars = named(&made, "Bar");
    // Two up between the columns, one across each column.
    assert_eq!(bars.len(), 5);
    let stile = frame.iter().find(|b| b.size.y > 1.5).unwrap();
    for bar in &bars {
        assert_eq!(bar.look, stile.look);
        assert!((bar.size.z - stile.size.z).abs() < 1e-3);
    }
    // No deadbolt where the halves part.
    assert!(named(&made, "Deadbolt").is_empty());
    // Panes the door asks for still win.
    let made = blocks(&[
        ("DoorStyle", style("Dutch")),
        ("PanesAcross", Value::Number(2.0)),
        ("PanesUp", Value::Number(1.0)),
    ]);
    assert_eq!(named(&made, "Glass").len(), 2);
}

#[test]
fn an_outside_doors_handle_sits_in_from_its_edge_under_a_built_in_deadbolt() {
    for name in ["Shaker", "SixPanel", "Plank", "Slab"] {
        let made = blocks(&[("DoorStyle", style(name))]);
        let leaf: Vec<&Block> = named(&made, "Leaf");
        let (from, to) = leaf.iter().fold((f32::MAX, f32::MIN), |(a, b), l| {
            (
                a.min(l.center.x - l.size.x / 2.0),
                b.max(l.center.x + l.size.x / 2.0),
            )
        });
        let hinge = named(&made, "Hinge")[0].center.x;
        let latch = if (to - hinge).abs() > (from - hinge).abs() {
            to
        } else {
            from
        };
        // The handle's plate: the tallest handle piece on each face.
        let handles = named(&made, "Handle");
        let plate = handles
            .iter()
            .max_by(|a, b| a.size.y.total_cmp(&b.size.y))
            .unwrap();
        // 60 to 70 mm (0.17 to 0.2 units) from the edge to its middle.
        let backset = (plate.center.x - latch).abs();
        assert!(backset > 0.17 && backset < 0.2, "{name}: {backset}");
        // Its lever about 120 mm long.
        let lever = handles.iter().map(|h| h.size.x).fold(0.0, f32::max);
        assert!(lever > 0.3 && lever < 0.4, "{name}: {lever}");
        // A deadbolt rose on each face, over the handle, in line with it.
        let bolts = named(&made, "Deadbolt");
        assert_eq!(bolts.len(), 2, "{name}");
        for bolt in bolts {
            assert!(swept(bolt).unwrap().body.volume() > 0.0);
            assert!((bolt.center.y - plate.center.y) > 0.4, "{name}");
            assert!((bolt.center.x - latch).abs() - backset < 0.02, "{name}");
        }
    }
}

#[test]
fn a_flush_slab_is_one_piece_and_a_leaf_too_small_for_its_style_is_one_too() {
    for set in [
        vec![("DoorStyle", style("Slab"))],
        vec![
            ("DoorStyle", style("SixPanel")),
            ("Width", Value::Number(1.0)),
        ],
        vec![
            ("DoorStyle", style("Plank")),
            ("Height", Value::Number(2.5)),
        ],
    ] {
        let made = blocks(&set);
        assert_eq!(named(&made, "Leaf").len(), 1, "{set:?}");
        assert!(named(&made, "Panel").is_empty());
    }
}

#[test]
fn a_glazed_door_stays_glass_whatever_its_style() {
    let glazed = [("Glazed", Value::Bool(true))];
    let plain = blocks(&glazed);
    for name in STYLES {
        let styled = blocks(&[glazed[0].clone(), ("DoorStyle", style(name))]);
        assert_eq!(styled, plain, "{name}");
    }
}

#[test]
fn a_six_panel_doors_panels_are_models_that_swing_open_with_it_in_play() {
    use crate::floor_plan_tests::{assets, v3_of};
    use axcenity_core::ClassName;
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [
        ("Sill", Value::Number(0.0)),
        ("Width", Value::Number(2.95)),
        ("Height", Value::Number(6.0)),
        ("Offset", Value::Number(10.0)),
        ("DoorStyle", style("SixPanel")),
    ] {
        world.set_property(door, name, value).unwrap();
    }
    let mut generators = crate::Generators::default();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let panels = |world: &World| -> Vec<(Vec3, Vec3)> {
        world
            .get(door)
            .unwrap()
            .children()
            .iter()
            .map(|&id| world.get(id).unwrap())
            .filter(|part| part.name() == "Panel")
            .map(|part| {
                assert_eq!(part.class(), ClassName::MeshPart);
                (v3_of(part, "Position"), v3_of(part, "Orientation"))
            })
            .collect()
    };
    let shut = panels(&world);
    assert_eq!(shut.len(), 6);
    world
        .set_property(door, "IsOpen", Value::Bool(true))
        .unwrap();
    for _ in 0..120 {
        assert!(generators.update(&mut world, &assets()).is_empty());
        generators.swing_doors(&mut world, 1.0 / 60.0);
    }
    let open = panels(&world);
    for ((a, turn_a), (b, turn_b)) in shut.iter().zip(&open) {
        // Swung into the house, turned a quarter round.
        assert!(b.z > a.z + 0.5, "{a} {b}");
        assert!((turn_b.y - turn_a.y).abs() > 80.0, "{turn_a} {turn_b}");
    }
}
