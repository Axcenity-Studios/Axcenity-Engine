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
        // At its own size (made real size round a downspout), its back on
        // the wall's face (z -0.5 or 20.5 on this house).
        assert!((*size - Vec3::new(0.5, 0.2, 0.3)).length() < 1e-3, "{size}");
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
