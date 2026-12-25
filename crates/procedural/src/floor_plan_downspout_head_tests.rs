//! Downspout heads and straps (`floor_plan/hoppers.rs`): a PlanRoof's
//! DownspoutHead, DownspoutHeadModel and DownspoutStrapModel, a
//! PlanDownspout's own Head, and the head a parapet's scupper spills into.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::Vec3;

use crate::Generators;
use crate::floor_plan_bracket_tests::block_model;
use crate::floor_plan_tests::{assets, floor_plan, make, parts, wall};

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A 30 by 20 house under a roof of `shape`.
fn house(world: &mut World, shape: &str) -> (InstanceId, InstanceId) {
    let plan = floor_plan(world);
    for (a, b) in [
        ((0.0, 0.0), (30.0, 0.0)),
        ((30.0, 0.0), (30.0, 20.0)),
        ((30.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        wall(world, plan, a, b);
    }
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(roof, "Shape", item("PlanRoofShape", shape))
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    (plan, roof)
}

fn named(world: &World, roof: InstanceId, name: &str) -> Vec<(Vec3, Vec3)> {
    parts(world, &[roof])
        .into_iter()
        .filter(|(n, ..)| n == name)
        .map(|(_, at, size, _)| (at, size))
        .collect()
}

#[test]
fn a_plain_head_tops_each_downspouts_run_down_the_wall_with_the_pipe_into_it_and_out() {
    let mut world = World::new();
    let (_, roof) = house(&mut world, "Gable");
    make(&mut world);
    // None by default: one pipe a downspout, no heads.
    let spouts = named(&world, roof, "Downspout").len();
    assert!(spouts >= 1);
    assert!(named(&world, roof, "DownspoutHead").is_empty());
    world
        .set_property(
            roof,
            "DownspoutHead",
            item("PlanRoofDownspoutHead", "Plain"),
        )
        .unwrap();
    make(&mut world);
    let heads = named(&world, roof, "DownspoutHead");
    assert_eq!(heads.len(), spouts);
    // Each pipe in two: down from the gutter into the head, and on down
    // from its foot.
    assert_eq!(named(&world, roof, "Downspout").len(), 2 * spouts);
    let straps = named(&world, roof, "DownspoutStrap");
    for (at, size) in &heads {
        // On the wall (its faces at z -0.5 and 20.5), under the eaves
        // (the walls 10 high) and well over the ground.
        let back = if at.z < 10.0 {
            at.z + size.z / 2.0
        } else {
            at.z - size.z / 2.0
        };
        assert!(
            (back.abs() - 0.5).abs() < 0.03 || (back - 20.5).abs() < 0.03,
            "{at} {size}"
        );
        assert!(at.y + size.y / 2.0 < 10.0 && at.y > 5.0, "{at}");
        // Every strap on its pipe is under it.
        for (strap, _) in straps.iter().filter(|(s, _)| (s.x - at.x).abs() < 0.5) {
            assert!(strap.y < at.y - size.y / 2.0, "{strap} {at}");
        }
    }
}

#[test]
fn a_parapets_scupper_is_an_open_channel_spilling_into_a_head_joined_to_its_downspout() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Flat");
    make(&mut world);
    // A floor and two sides, open on top, through the parapet.
    let scupper = named(&world, roof, "Scupper");
    assert_eq!(scupper.len(), 3);
    let floor = scupper
        .iter()
        .min_by(|a, b| a.0.y.total_cmp(&b.0.y))
        .unwrap();
    let deck = floor.0.y - floor.1.y / 2.0;
    // Walls 10 high, the deck 0.5 thick.
    assert!((deck - 10.5).abs() < 0.01, "{deck}");
    // Nothing of the parapet in the channel: its middle, at the wall's
    // middle line, is open.
    let mouth = Vec3::new(floor.0.x, deck + 0.15, floor.0.z);
    let in_channel = Vec3::new(mouth.x, mouth.y, if mouth.z < 10.0 { 0.0 } else { 20.0 });
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let roofed = &read.roofs[0];
    let made = crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, roofed), roofed);
    for piece in made.iter().filter(|b| b.name == "Parapet") {
        let local = piece.rotation.inverse() * (in_channel - piece.center);
        let inside = (local.abs() - piece.size / 2.0).max_element() < 0.0;
        assert!(
            !inside,
            "a parapet piece at {} {} fills the scupper",
            piece.center, piece.size
        );
    }
    // Square corners: each parapet piece a plain box (no wedge pairs, so
    // its bricks lie level), none overlapping another.
    let pieces: Vec<_> = made.iter().filter(|b| b.name == "Parapet").collect();
    assert!(pieces.len() >= 4 + 3, "{}", pieces.len());
    for piece in &pieces {
        assert!(
            matches!(piece.look, crate::building::Look::Part { wedge: false, .. }),
            "{piece:?}"
        );
    }
    let volume: f32 = pieces.iter().map(|b| b.size.x * b.size.y * b.size.z).sum();
    let tall = pieces
        .iter()
        .map(|b| b.center.y + b.size.y / 2.0)
        .fold(f32::MIN, f32::max)
        - 10.0;
    let thick = read.settings.wall_thickness;
    // Round the outside, less the channel's opening.
    let ring = (2.0 * (30.0 + thick) + 2.0 * (20.0 - thick)) * thick * tall;
    assert!(
        volume < ring && volume > ring - 0.8 * thick * tall,
        "{volume} {ring}"
    );
    // A head under its lip, though the roof asks for none, the pipe on
    // down from it.
    let heads = named(&world, roof, "DownspoutHead");
    assert_eq!(heads.len(), 1);
    let (head, size) = heads[0];
    let top = head.y + size.y / 2.0;
    assert!(top <= deck && top > deck - 0.2, "{top} {deck}");
    assert!((head.x - floor.0.x).abs() < 0.05, "{head} {}", floor.0);
    let pipes = named(&world, roof, "Downspout");
    assert_eq!(pipes.len(), 1);
    let (pipe, tall) = pipes[0];
    assert!(
        pipe.y + tall.y / 2.0 > head.y - size.y / 2.0,
        "{pipe} {tall}"
    );
    // Gutters off: still the channel, but no head or downspout.
    world
        .set_property(roof, "Gutters", Value::Bool(false))
        .unwrap();
    make(&mut world);
    assert_eq!(named(&world, roof, "Scupper").len(), 3);
    assert!(named(&world, roof, "DownspoutHead").is_empty());
}

#[test]
fn a_parapet_round_an_angled_corner_is_still_boxes_with_level_bricks() {
    // A flat roof over a house with a 45° bay corner: five corners.
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    for (a, b) in [
        ((0.0, 0.0), (30.0, 0.0)),
        ((30.0, 0.0), (30.0, 20.0)),
        ((30.0, 20.0), (6.0, 20.0)),
        ((6.0, 20.0), (0.0, 14.0)),
        ((0.0, 14.0), (0.0, 0.0)),
    ] {
        wall(&mut world, plan, a, b);
    }
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(roof, "Shape", item("PlanRoofShape", "Flat"))
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let roofed = &read.roofs[0];
    let made = crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, roofed), roofed);
    let pieces: Vec<_> = made.iter().filter(|b| b.name == "Parapet").collect();
    assert!(pieces.len() >= 5, "{}", pieces.len());
    for piece in &pieces {
        assert!(
            matches!(piece.look, crate::building::Look::Part { wedge: false, .. }),
            "{piece:?}"
        );
    }
    // The ring is closed: a point just inside the outer face at each
    // corner is in a piece.
    let top = pieces[0].center.y;
    let thick = read.settings.wall_thickness;
    for (corner, inward) in [
        ((0.0, 0.0), (1.0, 1.0)),
        ((30.0, 0.0), (-1.0, 1.0)),
        ((30.0, 20.0), (-1.0, -1.0)),
        ((6.0, 20.0), (0.0, -1.0)),
        ((0.0, 14.0), (1.0, 0.0)),
    ] {
        let corner = glam::Vec2::from(corner);
        let inward = glam::Vec2::from(inward);
        let mut points = vec![corner + inward.normalize() * 0.1 * thick];
        // And right in a square corner's outside corner.
        if inward.x != 0.0 && inward.y != 0.0 {
            points.push(corner - inward * (thick / 2.0 - 0.02));
        }
        for at in points {
            let point = Vec3::new(at.x, top, at.y);
            let covered = pieces.iter().any(|piece| {
                let local = piece.rotation.inverse() * (point - piece.center);
                (local.abs() - piece.size / 2.0).max_element() < 0.0
            });
            assert!(covered, "a hole in the parapet at {at}");
        }
    }
}

#[test]
fn head_and_strap_models_stand_in_at_their_own_size() {
    const HEAD: &str = "assets/models/gutters/HopperHead.glb";
    const STRAP: &str = "assets/models/gutters/PipeStrap.glb";
    let assets = assets();
    assets.insert(HEAD, block_model(Vec3::new(0.9, 1.0, 0.6)));
    assets.insert(STRAP, block_model(Vec3::new(0.5, 0.2, 0.3)));
    let mut world = World::new();
    let (_, roof) = house(&mut world, "Gable");
    world
        .set_property(roof, "DownspoutHeadModel", Value::String(HEAD.into()))
        .unwrap();
    world
        .set_property(roof, "DownspoutStrapModel", Value::String(STRAP.into()))
        .unwrap();
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let heads = named(&world, roof, "DownspoutHead");
    assert!(!heads.is_empty());
    for (_, size) in &heads {
        assert!((*size - Vec3::new(0.9, 1.0, 0.6)).length() < 1e-3, "{size}");
    }
    let straps = named(&world, roof, "DownspoutStrap");
    assert!(!straps.is_empty());
    for (at, size) in &straps {
        // At its own size (made real size round a downspout), but reaching
        // out to the pipe under this block head's outlet (its foot's
        // middle, 0.3 out rather than 0.09: 0.21 farther), its back on the
        // wall's face (z -0.5 or 20.5 on this house).
        assert!(
            (*size - Vec3::new(0.5, 0.2, 0.51)).length() < 1e-3,
            "{size}"
        );
        let back = if at.z < 10.0 {
            at.z + size.z / 2.0
        } else {
            at.z - size.z / 2.0
        };
        assert!(
            (back + 0.5).abs() < 0.03 || (back - 20.5).abs() < 0.03,
            "{at} {size}"
        );
    }
}

/// A box from `low` to `high`, as one part of a model.
fn box_primitive(low: Vec3, high: Vec3) -> axcenity_assets::Primitive {
    let corners: Vec<[f32; 3]> = (0..8)
        .map(|i| {
            let pick = |bit: u32, a: f32, b: f32| if i & bit == 0 { a } else { b };
            [
                pick(1, low.x, high.x),
                pick(2, low.y, high.y),
                pick(4, low.z, high.z),
            ]
        })
        .collect();
    let indices = vec![
        0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6,
        1, 3, 5, 3, 7, 5,
    ];
    axcenity_assets::Primitive::new(
        corners,
        vec![[0.0, 1.0, 0.0]; 8],
        vec![[0.0, 0.0]; 8],
        indices,
        axcenity_assets::ModelMaterial::default(),
    )
}

/// How far each strap reaches out from the wall's face, and where its
/// back is (on this house's long walls, z -0.5 and 20.5).
fn straps_reach(world: &World, roof: InstanceId) -> Vec<(f32, f32)> {
    named(world, roof, "DownspoutStrap")
        .into_iter()
        .map(|(at, size)| {
            let (face, front, back) = if at.z < 10.0 {
                (-0.5, at.z - size.z / 2.0, at.z + size.z / 2.0)
            } else {
                (20.5, at.z + size.z / 2.0, at.z - size.z / 2.0)
            };
            ((front - face).abs(), back - face)
        })
        .collect()
}

#[test]
fn the_pipe_below_a_head_model_hangs_from_its_spigot() {
    // A head's body against the wall (its back the box's +Z face) and a
    // spigot under it 0.2 out from its back, as a model file loads.
    const HEAD: &str = "assets/models/gutters/OrnateHead.glb";
    let model = axcenity_assets::Model::from_primitives_with_collision(
        vec![
            box_primitive(Vec3::new(-0.4, 0.0, -0.6), Vec3::new(0.4, 0.9, 0.0)),
            box_primitive(Vec3::new(-0.05, -0.2, -0.25), Vec3::new(0.05, 0.0, -0.15)),
        ],
        Vec::new(),
    )
    .unwrap();
    let assets = assets();
    assets.insert(HEAD, model);
    let mut world = World::new();
    let (_, roof) = house(&mut world, "Gable");
    world
        .set_property(
            roof,
            "DownspoutHead",
            item("PlanRoofDownspoutHead", "Plain"),
        )
        .unwrap();
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let plain = straps_reach(&world, roof);
    assert!(!plain.is_empty());
    world
        .set_property(roof, "DownspoutHeadModel", Value::String(HEAD.into()))
        .unwrap();
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let model = straps_reach(&world, roof);
    assert_eq!(model.len(), plain.len());
    // Under the spigot, 0.2 off the wall rather than the plain pipe's
    // 0.09: the straps reach 0.11 farther out, their backs still on the
    // wall's face.
    for ((was, _), (now, back)) in plain.iter().zip(&model) {
        assert!((now - was - 0.11).abs() < 0.01, "{was} {now}");
        assert!(back.abs() < 0.03, "{back}");
    }
    // A strap model reaches out as much farther, round the pipe.
    const STRAP: &str = "assets/models/gutters/PipeStrap.glb";
    assets.insert(STRAP, block_model(Vec3::new(0.5, 0.2, 0.3)));
    world
        .set_property(roof, "DownspoutStrapModel", Value::String(STRAP.into()))
        .unwrap();
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let straps = straps_reach(&world, roof);
    assert!(!straps.is_empty());
    for (front, back) in straps {
        assert!(
            (front - 0.41).abs() < 0.01 && back.abs() < 0.03,
            "{front} {back}"
        );
    }
}

#[test]
fn a_downspout_placed_by_hand_can_have_its_own_head() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Gable");
    world
        .set_property(roof, "GutterLayout", item("PlanRoofGutterLayout", "ByHand"))
        .unwrap();
    world
        .set_property(
            roof,
            "DownspoutHead",
            item("PlanRoofDownspoutHead", "Plain"),
        )
        .unwrap();
    let mark = |world: &mut World, class, (x, y): (f32, f32)| {
        let id = world.create(class).unwrap();
        world
            .set_property(id, "Point", Value::Vector2(Vector2::new(x, y)))
            .unwrap();
        world.set_parent(id, Some(plan)).unwrap();
        id
    };
    mark(&mut world, ClassName::PlanGutter, (15.0, -1.0));
    mark(&mut world, ClassName::PlanDownspout, (2.0, -1.0));
    let own = mark(&mut world, ClassName::PlanDownspout, (28.0, -1.0));
    make(&mut world);
    assert_eq!(named(&world, roof, "DownspoutHead").len(), 2);
    // The one at the right end without, the other as its roof has it.
    world
        .set_property(own, "Head", item("PlanDownspoutHead", "None"))
        .unwrap();
    make(&mut world);
    let heads = named(&world, roof, "DownspoutHead");
    assert_eq!(heads.len(), 1);
    assert!(heads[0].0.x < 15.0, "{}", heads[0].0);
}
