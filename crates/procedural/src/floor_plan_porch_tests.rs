//! Porches (`floor_plan/porches.rs`): a deck at the floor on a skirt or
//! piers, steps to the ground, posts and a beam, and a shed roof under
//! the main roof's eaves with its own gutter and downspouts.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::Vec3;

use crate::floor_plan_foundation_tests::{terrain, terrain_data};
use crate::floor_plan_tests::{floor_plan, make, parts, wall};

/// A 30 by 20 house with a gable roof (eaves along its long walls).
fn house(world: &mut World) -> (InstanceId, InstanceId) {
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
    // Its porches' gutters too, as the house's roof has them: a gutter
    // on every eave with a downspout at each end.
    crate::floor_plan_roof_tests::at_every_end(world, roof);
    (plan, roof)
}

fn porch(world: &mut World, plan: InstanceId, from: (f32, f32), to: (f32, f32)) -> InstanceId {
    let id = world.create(ClassName::PlanPorch).unwrap();
    for (name, (x, y)) in [("Start", from), ("End", to)] {
        world
            .set_property(id, name, Value::Vector2(Vector2::new(x, y)))
            .unwrap();
    }
    world.set_parent(id, Some(plan)).unwrap();
    id
}

type Made = Vec<(String, Vec3, Vec3, bool)>;

fn named<'a>(made: &'a Made, name: &str) -> Vec<&'a (String, Vec3, Vec3, bool)> {
    made.iter().filter(|(n, ..)| n == name).collect()
}

#[test]
fn a_porch_has_a_deck_at_the_floor_posts_a_beam_and_a_roof_under_the_eaves() {
    let mut world = World::new();
    let (plan, _) = house(&mut world);
    // Along the front wall (Z 0; the house is towards +Z), drawn either
    // way along it.
    let id = porch(&mut world, plan, (16.0, 0.0), (4.0, 0.0));
    make(&mut world);
    let made = parts(&world, &[id]);
    let deck = named(&made, "Deck");
    assert_eq!(deck.len(), 1, "{made:?}");
    let (_, at, size, _) = deck[0];
    // Its top at the floor, from the wall's face (0.5 out) to its posts'
    // outside (Depth 6) and a little past them, along the porch.
    assert!((at.y + size.y / 2.0).abs() < 1e-3, "{at} {size}");
    assert!((at.z - size.z / 2.0 + 6.6).abs() < 1e-3, "{at} {size}");
    assert!((at.z + size.z / 2.0 + 0.5).abs() < 1e-3, "{at} {size}");
    assert!((size.x - 12.0).abs() < 1e-3 && (at.x - 10.0).abs() < 1e-3);
    // Level ground: no steps, a skirt (sunk in the ground) on its three
    // open sides.
    assert!(named(&made, "Step").is_empty());
    assert_eq!(named(&made, "Skirt").len(), 3);
    // Square posts at most 8 apart (two bays over 11.2), standing on the
    // deck up to the beam, which keeps the headroom.
    let posts = named(&made, "Column");
    assert_eq!(posts.len(), 3, "{made:?}");
    let beam = named(&made, "Beam");
    assert_eq!(beam.len(), 1);
    let beam_bottom = beam[0].1.y - beam[0].2.y / 2.0;
    for (_, at, ..) in &posts {
        assert!((at.z + 6.1).abs() < 1e-3, "{at}");
    }
    for (_, at, size, _) in named(&made, "ColumnCap") {
        assert!(
            (at.y + size.y / 2.0 - beam_bottom).abs() < 1e-3,
            "{at} {size}"
        );
    }
    for (_, at, size, _) in named(&made, "ColumnBase") {
        assert!((at.y - size.y / 2.0).abs() < 1e-3, "{at} {size}");
    }
    assert!(beam_bottom >= crate::floor_plan::PORCH_HEADROOM - 1e-3);
    // Its roof falls from under the main roof's eaves (the main roof's
    // soffit is 9.25 up at the wall) out past the beam.
    let roof = named(&made, "Roof");
    assert_eq!(roof.len(), 1);
    let (_, at, size, _) = roof[0];
    let top = at.y + size.y / 2.0;
    assert!(top < 9.25, "{at} {size}");
    assert!(named(&made, "Flashing").len() == 1 && named(&made, "RakeBoard").len() == 2);
    // A gutter along its eave and a downspout past each end of the deck,
    // down to the ground beside it.
    assert_eq!(named(&made, "Gutter").len(), 1);
    let spouts = named(&made, "Downspout");
    assert_eq!(spouts.len(), 2, "{made:?}");
    for (_, at, size, _) in &spouts {
        let (low, high) = (at.x - size.x / 2.0, at.x + size.x / 2.0);
        assert!(high < 4.0 || low > 16.0, "{at} {size}");
        assert!(at.y - size.y / 2.0 < 0.3, "{at} {size}");
    }
    // Off: no roof (nor its gutter); the deck on piers.
    world.set_property(id, "Roof", Value::Bool(false)).unwrap();
    world.set_property(id, "Skirt", Value::Bool(false)).unwrap();
    make(&mut world);
    let made = parts(&world, &[id]);
    assert!(named(&made, "Roof").is_empty() && named(&made, "Gutter").is_empty());
    assert!(named(&made, "Skirt").is_empty());
    assert_eq!(named(&made, "Pier").len(), 3);
}

#[test]
fn the_main_roofs_downspouts_stop_over_a_porch_roof() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world);
    make(&mut world);
    let spouts = |world: &World| -> Vec<Vec3> {
        named(&parts(world, &[roof]), "Downspout")
            .into_iter()
            .map(|(_, at, ..)| *at)
            .collect()
    };
    assert_eq!(spouts(&world).len(), 4);
    // A porch the whole front: the front two would come down through it.
    porch(&mut world, plan, (0.0, 0.0), (30.0, 0.0));
    make(&mut world);
    let left = spouts(&world);
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(left.iter().all(|at| at.z > 10.0), "{left:?}");
}

#[test]
fn on_falling_ground_a_porch_has_steps_down_from_its_middle_and_a_deeper_skirt() {
    let mut world = World::new();
    let (plan, _) = house(&mut world);
    // The ground falls away past the side wall at X 30.
    terrain(
        &mut world,
        terrain_data(|x| -0.25 - 0.4 * (x - 30.0).max(0.0)),
    );
    let id = porch(&mut world, plan, (30.0, 2.0), (30.0, 18.0));
    make(&mut world);
    let made = parts(&world, &[id]);
    // Out along +X: the deck from the wall's face to 36.6.
    let (_, at, size, _) = named(&made, "Deck")[0];
    assert!((at.x + size.z / 2.0 - 36.6).abs() < 1e-3, "{at} {size}");
    // The ground 2.6 under the deck's front edge and lower past it: steps
    // no taller than 0.6 down from the middle of the front, between two
    // posts (an odd number of bays).
    let steps = named(&made, "Step");
    assert!(steps.len() >= 4, "{made:?}");
    for (_, at, ..) in &steps {
        assert!((at.z - 10.0).abs() < 1e-3, "{at}");
        assert!(at.x > 36.6, "{at}");
    }
    let posts = named(&made, "Column");
    assert_eq!(posts.len() % 2, 0, "{posts:?}");
    let tops: Vec<f32> = steps
        .iter()
        .map(|(_, at, size, _)| at.y + size.y / 2.0)
        .collect();
    for pair in tops.windows(2) {
        assert!(
            pair[0] > pair[1] && pair[0] - pair[1] <= 0.6 + 1e-3,
            "{tops:?}"
        );
    }
    // The skirt along the front reaches below the ground there.
    let front = named(&made, "Skirt")
        .into_iter()
        .find(|(_, at, ..)| at.x > 36.0)
        .unwrap();
    assert!(
        front.1.y - front.2.y / 2.0 < -0.25 - 0.4 * 6.6 - 0.4,
        "{front:?}"
    );
}
