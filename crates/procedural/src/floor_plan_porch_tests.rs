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
fn a_porch_has_a_deck_at_the_floor_posts_a_beam_and_a_roof() {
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
    // Its roof falls from over the main roof's eave (where it meets the
    // main roof, flashed there: its own test below) out past the beam.
    assert_eq!(named(&made, "Roof").len(), 1);
    assert!(named(&made, "Flashing").len() == 2 && named(&made, "RakeBoard").len() == 2);
    // A gutter along its eave and a downspout past each end of the deck,
    // down to the ground beside it: down the outer side of an end post
    // (0.8 square, its middle 6.1 out), back from the eave to the post's
    // middle and clear of its base, not standing free in front of the
    // house.
    assert_eq!(named(&made, "Gutter").len(), 1);
    let spouts = named(&made, "Downspout");
    assert_eq!(spouts.len(), 2, "{made:?}");
    for (_, at, size, _) in &spouts {
        let (low, high) = (at.x - size.x / 2.0, at.x + size.x / 2.0);
        assert!(high < 4.0 || low > 16.0, "{at} {size}");
        let past_post = if high < 4.0 { 4.0 - high } else { low - 16.0 };
        assert!((0.1..0.25).contains(&past_post), "{at} {size}");
        let back = at.z + size.z / 2.0;
        assert!((back + 6.1).abs() < 0.15, "{at} {size}");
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

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn set(world: &mut World, id: InstanceId, settings: &[(&str, Value)]) {
    for (name, value) in settings {
        world.set_property(id, name, value.clone()).unwrap();
    }
}

#[test]
fn a_patio_lies_on_the_ground_with_no_skirt_steps_posts_or_roof() {
    let mut world = World::new();
    let (plan, _) = house(&mut world);
    // Level ground a step under the floor.
    terrain(&mut world, terrain_data(|_| -0.25));
    let id = porch(&mut world, plan, (4.0, 0.0), (16.0, 0.0));
    set(
        &mut world,
        id,
        &[
            ("Raised", Value::Bool(false)),
            ("Posts", Value::Bool(false)),
            ("Roof", Value::Bool(false)),
        ],
    );
    make(&mut world);
    let made = parts(&world, &[id]);
    let patio = named(&made, "Patio");
    assert_eq!(patio.len(), 1, "{made:?}");
    let (_, at, size, _) = patio[0];
    // Its top 0.1 over the ground, bedded into it, over the same ground a
    // deck would cover.
    assert!((at.y + size.y / 2.0 + 0.15).abs() < 1e-3, "{at} {size}");
    assert!(at.y - size.y / 2.0 < -0.25 - 0.2, "{at} {size}");
    assert!((at.z + size.z / 2.0 + 0.5).abs() < 1e-3, "{at} {size}");
    assert!((size.x - 12.0).abs() < 1e-3, "{size}");
    for name in [
        "Deck", "Skirt", "Pier", "Step", "Column", "Beam", "Roof", "Gutter",
    ] {
        assert!(named(&made, name).is_empty(), "{name}: {made:?}");
    }
    // A patio with a roof: its posts stand on the patio.
    set(
        &mut world,
        id,
        &[("Posts", Value::Bool(true)), ("Roof", Value::Bool(true))],
    );
    make(&mut world);
    let made = parts(&world, &[id]);
    assert_eq!(named(&made, "Roof").len(), 1);
    for (_, at, size, _) in named(&made, "ColumnBase") {
        assert!((at.y - size.y / 2.0 + 0.15).abs() < 1e-3, "{at} {size}");
    }
}

#[test]
fn a_raised_deck_gets_a_railing_round_its_open_sides_open_where_its_steps_go_down() {
    let mut world = World::new();
    let (plan, _) = house(&mut world);
    terrain(
        &mut world,
        terrain_data(|x| -0.25 - 0.4 * (x - 30.0).max(0.0)),
    );
    let id = porch(&mut world, plan, (30.0, 2.0), (30.0, 18.0));
    set(
        &mut world,
        id,
        &[
            ("Railings", Value::Bool(true)),
            ("Posts", Value::Bool(false)),
            ("Roof", Value::Bool(false)),
        ],
    );
    make(&mut world);
    let made = parts(&world, &[id]);
    assert!(named(&made, "Column").is_empty() && named(&made, "Beam").is_empty());
    assert!(!named(&made, "Step").is_empty(), "{made:?}");
    let balusters = named(&made, "Baluster");
    assert!(balusters.len() > 20, "{made:?}");
    // Over the deck (on the railing's bottom rail), inside its edges;
    // none across the steps' way down (4 wide in the middle of the
    // front, at Z 10).
    for (_, at, size, _) in &balusters {
        let foot = at.y - size.y / 2.0;
        assert!((-1e-3..0.5).contains(&foot), "{at} {size}");
        assert!(at.x > 30.5 && at.x < 36.6, "{at}");
        assert!(at.x < 36.0 || (at.z - 10.0).abs() > 2.0, "{at}");
    }
    // Its own posts at the front corners, the steps' sides and the ends
    // at the wall.
    assert_eq!(named(&made, "Post").len(), 6, "{made:?}");
    // A handrail over each run: up each end, and each side of the steps.
    assert!(!named(&made, "Handrail").is_empty(), "{made:?}");
}

#[test]
fn gable_and_hip_porch_roofs_stay_under_the_eaves_and_keep_the_headroom() {
    for shape in ["Gable", "Hip", "Flat"] {
        let mut world = World::new();
        let (plan, _) = house(&mut world);
        let id = porch(&mut world, plan, (4.0, 0.0), (16.0, 0.0));
        set(
            &mut world,
            id,
            &[("RoofShape", item("PlanPorchRoof", shape))],
        );
        make(&mut world);
        let made = parts(&world, &[id]);
        let roof = named(&made, "Roof");
        assert!(!roof.is_empty(), "{shape}: {made:?}");
        for (_, at, size, _) in &roof {
            assert!(at.y + size.y / 2.0 < 9.25, "{shape}: {at} {size}");
        }
        let beam = named(&made, "Beam");
        let beam_bottom = beam[0].1.y - beam[0].2.y / 2.0;
        assert!(
            beam_bottom >= crate::floor_plan::PORCH_HEADROOM - 1e-3,
            "{shape}: {beam_bottom}"
        );
        let gutters = named(&made, "Gutter").len();
        match shape {
            // Its ridge out from the wall, a gable over the beam, rake
            // boards up it, flashing up the wall each side and a gutter
            // along each end.
            "Gable" => {
                assert!(roof.len() >= 2, "{made:?}");
                assert!(!named(&made, "Gable").is_empty(), "{made:?}");
                assert_eq!(named(&made, "RakeBoard").len(), 2, "{made:?}");
                assert_eq!(named(&made, "Flashing").len(), 2, "{made:?}");
                assert_eq!(gutters, 2, "{made:?}");
            }
            // Three slopes, one gutter round them, no gable or rakes.
            "Hip" => {
                assert!(roof.len() >= 3, "{made:?}");
                assert!(named(&made, "Gable").is_empty() && named(&made, "RakeBoard").is_empty());
                assert_eq!(gutters, 1, "{made:?}");
            }
            // As a shed, nearly level.
            _ => {
                assert_eq!(roof.len(), 1, "{made:?}");
                assert_eq!(gutters, 1, "{made:?}");
                let rake = named(&made, "RakeBoard")[0];
                let slope = rake.2.z;
                assert!(slope < 7.0 + 0.2 * 2.0, "{rake:?}");
            }
        }
    }
}

#[test]
fn a_porch_roof_can_have_its_own_covering() {
    let mut world = World::new();
    let (plan, _) = house(&mut world);
    let id = porch(&mut world, plan, (4.0, 0.0), (16.0, 0.0));
    let variant = |world: &World| -> Vec<String> {
        world
            .get(id)
            .unwrap()
            .children()
            .iter()
            .filter_map(|&c| world.get(c))
            .filter(|part| part.name() == "Roof")
            .filter_map(|part| match part.property("MaterialVariant") {
                Some(Value::String(s)) => Some(s.clone()),
                _ => None,
            })
            .collect()
    };
    make(&mut world);
    assert!(
        variant(&world).iter().all(String::is_empty),
        "{:?}",
        variant(&world)
    );
    set(
        &mut world,
        id,
        &[
            ("MatchHouseRoof", Value::Bool(false)),
            ("RoofCovering", item("PlanRoofCovering", "StandingSeam")),
        ],
    );
    make(&mut world);
    let files = variant(&world);
    assert!(
        !files.is_empty() && files.iter().all(|f| f.contains("roofing")),
        "{files:?}"
    );
}

#[test]
fn behind_a_raised_deck_the_plinth_stops_at_the_floor_and_the_cladding_comes_down_to_it() {
    let mut world = World::new();
    let (plan, _) = house(&mut world);
    set(
        &mut world,
        plan,
        &[
            ("Cladding", Value::Bool(true)),
            ("PlinthHeight", Value::Number(1.5)),
        ],
    );
    let id = porch(&mut world, plan, (16.0, 0.0), (4.0, 0.0));
    make(&mut world);
    let walls: Vec<InstanceId> = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&c| world.get(c).unwrap().class() == ClassName::PlanWall)
        .collect();
    let made = parts(&world, &walls);
    // On the front wall's outside (Z under 0), over the deck (X 4 to 16).
    let over_deck = |name: &str| -> Vec<(Vec3, Vec3)> {
        named(&made, name)
            .into_iter()
            .filter(|(_, at, size, _)| {
                at.z < 0.0 && at.z > -1.5 && at.x - size.x / 2.0 < 15.9 && at.x + size.x / 2.0 > 4.1
            })
            .map(|(_, at, size, _)| (*at, *size))
            .collect()
    };
    let plinth = over_deck("Plinth");
    assert!(!plinth.is_empty(), "{made:?}");
    for (at, size) in &plinth {
        assert!(
            at.y + size.y / 2.0 < 0.01,
            "plinth over the deck: {at} {size}"
        );
    }
    let cladding = over_deck("Cladding");
    assert!(
        cladding
            .iter()
            .any(|(at, size)| (at.y - size.y / 2.0).abs() < 0.01 && size.x > 11.0),
        "{cladding:?}"
    );
    // Past the deck's ends the plinth stands its full height.
    assert!(
        named(&made, "Plinth")
            .iter()
            .any(|(_, at, size, _)| at.z < 0.0 && (at.y + size.y / 2.0 - 1.5).abs() < 0.01),
        "{made:?}"
    );
    let _ = id;
}

#[test]
fn a_pergola_has_a_ledger_rafters_over_the_beam_slats_on_them_and_knee_braces() {
    let mut world = World::new();
    let (plan, _) = house(&mut world);
    let id = porch(&mut world, plan, (4.0, 0.0), (16.0, 0.0));
    set(
        &mut world,
        id,
        &[("RoofShape", item("PlanPorchRoof", "Pergola"))],
    );
    make(&mut world);
    let made = parts(&world, &[id]);
    // Open: no covering, flashing, rakes or gutter.
    for name in ["Roof", "Flashing", "RakeBoard", "Gutter", "Downspout"] {
        assert!(named(&made, name).is_empty(), "{name}: {made:?}");
    }
    // The beam on the posts, 1 past the end ones (the porch's ends).
    let beam = named(&made, "Beam");
    assert_eq!(beam.len(), 1);
    let beam_top = beam[0].1.y + beam[0].2.y / 2.0;
    assert!((beam[0].2.x - 14.0).abs() < 1e-3, "{beam:?}");
    assert!((beam[0].1.x - 10.0).abs() < 1e-3, "{beam:?}");
    // The ledger on the wall's face (0.5 out), a 2x8 as long.
    let ledger = named(&made, "Ledger");
    assert_eq!(ledger.len(), 1, "{made:?}");
    let (_, at, size, _) = ledger[0];
    assert!((at.z + 0.5 + size.z / 2.0).abs() < 1e-3, "{at} {size}");
    assert!((size.x - 14.0).abs() < 1e-3, "{at} {size}");
    // Rafters at most 1.6 apart (10 over 14), from the ledger's face out
    // 1.1 past the beam's front (Depth 6), level, on the beam.
    let rafters = named(&made, "Rafter");
    assert_eq!(rafters.len(), 10, "{made:?}");
    let mut xs: Vec<f32> = rafters.iter().map(|(_, at, ..)| at.x).collect();
    xs.sort_by(f32::total_cmp);
    assert!(xs.windows(2).all(|w| w[1] - w[0] <= 1.6 + 1e-3), "{xs:?}");
    for (_, at, size, _) in &rafters {
        assert!(
            (at.y - size.y / 2.0 - beam_top).abs() < 1e-3,
            "{at} {size} {beam_top}"
        );
        assert!((at.z + size.x / 2.0 + 0.61).abs() < 1e-3, "{at} {size}");
        assert!((at.z - size.x / 2.0 + 7.6).abs() < 1e-3, "{at} {size}");
    }
    let rafter_top = rafters[0].1.y + rafters[0].2.y / 2.0;
    // Slats on the rafters, past the end ones, under the main roof's
    // soffit (9.25 up at the wall).
    let slats = named(&made, "Slat");
    assert!(slats.len() >= 10, "{made:?}");
    for (_, at, size, _) in &slats {
        assert!(
            (at.y - size.y / 2.0 - rafter_top).abs() < 1e-3,
            "{at} {size}"
        );
        assert!(at.y + size.y / 2.0 < 9.25, "{at} {size}");
        assert!((size.x - 14.0 - 1.2).abs() < 1e-3, "{at} {size}");
    }
    // A knee brace each side of the middle post, one inward at each end
    // post, their tops at the beam's bottom.
    let braces = named(&made, "KneeBrace");
    assert_eq!(braces.len(), 4, "{made:?}");
    let beam_bottom = beam[0].1.y - beam[0].2.y / 2.0;
    for (_, at, size, _) in &braces {
        assert!(
            (at.y + size.y / 2.0 - beam_bottom).abs() < 1e-3,
            "{at} {size}"
        );
        assert!(at.x > 4.0 && at.x < 16.0, "{at} {size}");
    }
    assert!(beam_bottom >= crate::floor_plan::PORCH_HEADROOM - 1e-3);

    // Each brace's foot against its post's side.
    let columns = named(&made, "Column");
    for (_, at, size, _) in &braces {
        let ends = [at.x - size.x / 2.0, at.x + size.x / 2.0];
        let touching = columns.iter().any(|(_, c, cs, _)| {
            let faces = [c.x - cs.x / 2.0, c.x + cs.x / 2.0];
            ends.iter()
                .any(|e| faces.iter().any(|f| (e - f).abs() < 1e-3))
        });
        assert!(touching, "{at} {size} {columns:?}");
    }

    // Without posts: a beam under the rafters on brackets from the wall.
    set(&mut world, id, &[("Posts", Value::Bool(false))]);
    make(&mut world);
    let made = parts(&world, &[id]);
    assert!(named(&made, "Column").is_empty());
    assert_eq!(named(&made, "Rafter").len(), 9);
    assert!((named(&made, "Ledger")[0].2.x - 12.0).abs() < 1e-3);
    let beam = named(&made, "Beam");
    assert_eq!(beam.len(), 1, "{made:?}");
    let rafter_bottom = {
        let (_, at, size, _) = named(&made, "Rafter")[0];
        at.y - size.y / 2.0
    };
    assert!((beam[0].1.y + beam[0].2.y / 2.0 - rafter_bottom).abs() < 1e-3);
    // Two or three sturdy brackets, their tops under the beam, at the
    // wall's face.
    let brackets = named(&made, "KneeBrace");
    assert!((2..=3).contains(&brackets.len()), "{brackets:?}");
    let beam_bottom = beam[0].1.y - beam[0].2.y / 2.0;
    for (_, at, size, _) in &brackets {
        assert!(
            (at.y + size.y / 2.0 - beam_bottom).abs() < 1e-3,
            "{at} {size}"
        );
        assert!((at.z + size.x / 2.0 + 0.5).abs() < 1e-3, "{at} {size}");
    }
}

#[test]
fn a_pergolas_wall_brackets_never_cover_a_window_or_door() {
    let mut world = World::new();
    let (plan, _) = house(&mut world);
    let front = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&c| {
            world.get(c).is_some_and(|i| {
                i.class() == ClassName::PlanWall
                    && i.property("Start") == Some(&Value::Vector2(Vector2::new(0.0, 0.0)))
            })
        })
        .unwrap();
    // Windows where the end brackets would go and one in the middle, and
    // a door.
    let holes = [
        (5.5, "Window"),
        (10.0, "Door"),
        (14.5, "Window"),
        (20.0, "Window"),
    ];
    let mut openings = Vec::new();
    for (offset, kind) in holes {
        let id = crate::floor_plan_tests::opening(&mut world, plan, front, kind);
        world
            .set_property(id, "Offset", Value::Number(offset))
            .unwrap();
        world.set_property(id, "Width", Value::Number(2.5)).unwrap();
        openings.push(id);
    }
    let id = porch(&mut world, plan, (4.0, 0.0), (26.0, 0.0));
    set(
        &mut world,
        id,
        &[
            ("RoofShape", item("PlanPorchRoof", "Pergola")),
            ("Posts", Value::Bool(false)),
        ],
    );
    make(&mut world);
    let made = parts(&world, &[id]);
    let brackets = named(&made, "KneeBrace");
    assert!(brackets.len() >= 2, "{made:?}");
    // Everything the openings are built of (frames, casings, sills,
    // heads), along the wall.
    let built = parts(&world, &openings);
    assert!(built.len() > 4, "{built:?}");
    for (_, at, size, _) in &brackets {
        // Across the wall it's `size.z` thick; a hand's width of wall
        // each side of it.
        let (a, b) = (at.x - size.z / 2.0 - 0.25, at.x + size.z / 2.0 + 0.25);
        for (name, p, s, _) in &built {
            // (Each laid along the wall: its X along it.)
            let half = s.x / 2.0;
            let (from, to) = (p.x - half, p.x + half);
            assert!(
                b <= from || a >= to,
                "{at} {size} by the opening's {name} at {p} {s}"
            );
        }
        assert!(at.x > 4.0 && at.x < 26.0, "{at}");
    }
}

#[test]
fn rain_falls_through_a_pergola_so_the_main_roofs_downspouts_go_on_down() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world);
    let id = porch(&mut world, plan, (0.0, 0.0), (30.0, 0.0));
    set(
        &mut world,
        id,
        &[("RoofShape", item("PlanPorchRoof", "Pergola"))],
    );
    make(&mut world);
    let spouts = named(&parts(&world, &[roof]), "Downspout").len();
    assert_eq!(spouts, 4);
}

/// On a two-storey house the roof is upstairs, and the ground floor's
/// porch is covered like it: before 2026-12-29 it had no main roof to
/// match and fell back to the built-in Slate, which reads as cobbles.
#[test]
fn a_ground_floor_porch_is_covered_like_the_roof_upstairs() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world);
    set(
        &mut world,
        roof,
        &[("Covering", item("PlanRoofCovering", "StandingSeam"))],
    );
    let upstairs = floor_plan(&mut world);
    world.set_parent(upstairs, Some(plan)).unwrap();
    world
        .set_property(
            upstairs,
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, 11.0, 0.0)),
        )
        .unwrap();
    for (a, b) in [
        ((0.0, 0.0), (30.0, 0.0)),
        ((30.0, 0.0), (30.0, 20.0)),
        ((30.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        wall(&mut world, upstairs, a, b);
    }
    world.set_parent(roof, Some(upstairs)).unwrap();
    let id = porch(&mut world, plan, (4.0, 0.0), (16.0, 0.0));
    make(&mut world);
    let variants = |of: InstanceId| -> Vec<String> {
        world
            .get(of)
            .unwrap()
            .children()
            .iter()
            .filter_map(|&c| world.get(c))
            .filter(|part| part.name() == "Roof")
            .filter_map(|part| match part.property("MaterialVariant") {
                Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
                _ => None,
            })
            .collect()
    };
    let porch_roof = variants(id);
    assert!(!porch_roof.is_empty(), "the porch's roof is in no roofing");
    assert!(
        porch_roof.iter().all(|f| f.contains("roofing")),
        "{porch_roof:?}"
    );
    // And its standing seams stand on it as the main roof's do, across
    // its length, each running down its slope (out from the wall).
    let seams: Vec<axcenity_core::Vector3> = world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&c| world.get(c))
        .filter(|part| part.name() == "Covering")
        .filter_map(|part| match part.property("Size") {
            Some(Value::Vector3(size)) => Some(*size),
            _ => None,
        })
        .collect();
    assert_eq!(seams.len(), 1, "the porch's roof has no seams");
    let size = seams[0];
    assert!(size.x > 10.0, "seams across only {} of its 12", size.x);
    assert!(size.z > 4.0, "seams only {} down its slope", size.z);
}

#[test]
fn under_a_level_above_a_porch_roof_ties_in_at_its_floor_band_under_its_windows() {
    let tie = |window_sill: Option<f32>, back: f32| {
        let mut world = World::new();
        let (plan, roof) = house(&mut world);
        let upstairs = floor_plan(&mut world);
        world.set_parent(upstairs, Some(plan)).unwrap();
        world
            .set_property(
                upstairs,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(0.0, 11.0, 0.0)),
            )
            .unwrap();
        let mut front = None;
        for (a, b) in [
            ((0.0, back), (30.0, back)),
            ((30.0, back), (30.0, 20.0)),
            ((30.0, 20.0), (0.0, 20.0)),
            ((0.0, 20.0), (0.0, back)),
        ] {
            let id = wall(&mut world, upstairs, a, b);
            front.get_or_insert(id);
        }
        world.set_parent(roof, Some(upstairs)).unwrap();
        if let Some(sill) = window_sill {
            let window = world.create(ClassName::PlanOpening).unwrap();
            set(
                &mut world,
                window,
                &[
                    ("Wall", Value::Instance(front)),
                    ("Kind", item("PlanOpeningKind", "Window")),
                    ("Offset", Value::Number(10.0)),
                    ("Sill", Value::Number(sill as f64)),
                ],
            );
            world.set_parent(window, Some(upstairs)).unwrap();
        }
        let id = porch(&mut world, plan, (4.0, 0.0), (16.0, 0.0));
        make(&mut world);
        let made = parts(&world, &[id]);
        let beam = named(&made, "Beam");
        let beam_bottom = beam[0].1.y - beam[0].2.y / 2.0;
        assert!(beam_bottom >= crate::floor_plan::PORCH_HEADROOM - 1e-3);
        let flashing = named(&made, "Flashing");
        assert_eq!(flashing.len(), 1, "{made:?}");
        let (_, at, size, _) = flashing[0];
        at.y + size.y / 2.0
    };
    // Up past the ground floor's wall top (10) to the band over the
    // floor above (11), as a real porch's ledger is.
    let free = tie(None, 0.0);
    assert!(
        free > 11.5 && free < 11.0 + crate::floor_plan::PORCH_UPPER_BAND + 0.5,
        "{free}"
    );
    // Kept under a low window's sill over it.
    let under = tie(Some(1.0), 0.0);
    assert!(under < free - 0.4 && under < 11.0 + 1.0, "{under} {free}");
    // A level set back from the porch's wall leaves it under this
    // wall's top, as before.
    let set_back = tie(None, 6.0);
    assert!(set_back <= 10.0 + 1e-3, "{set_back}");
}

#[test]
fn a_one_storey_porch_roof_rises_over_the_eave_to_meet_the_main_roofs_slope() {
    // At today's walls (10) and lower ones (7.75, 2.7 m), whose eaves
    // are too low to tuck a porch roof under with its headroom.
    for walls in [10.0, 7.75] {
        let mut world = World::new();
        let (plan, roof) = house(&mut world);
        set(&mut world, plan, &[("WallHeight", Value::Number(walls))]);
        let id = porch(&mut world, plan, (4.0, 0.0), (16.0, 0.0));
        make(&mut world);
        let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
        let layout = crate::floor_plan::Layout::of(&read);
        let placed = crate::floor_plan::place_porch(&read, &layout, &read.porches[0]).unwrap();
        let over = placed
            .over_eave()
            .expect("the porch roof stays under the eaves");
        // It meets the main roof inside the main roof's eaves' edge.
        assert!(over.meet < over.edge, "{over:?}");
        let made = parts(&world, &[id]);
        // Its headroom is kept without flattening it.
        let beam = named(&made, "Beam");
        let beam_bottom = beam[0].1.y - beam[0].2.y / 2.0;
        assert!(
            beam_bottom >= crate::floor_plan::PORCH_HEADROOM - 1e-3,
            "{walls}"
        );
        // Flashed along where they meet, a strip on each roof.
        let flashing = named(&made, "Flashing");
        assert_eq!(flashing.len(), 2, "{walls}: {made:?}");
        for (_, at, ..) in &flashing {
            assert!((-at.z - over.meet).abs() < 1.0, "{walls}: {at} {over:?}");
        }
        // The main roof's front gutter stops at its roof's sides (it
        // reaches 0.8 past the deck's ends, 4 to 16), and goes on beyond.
        let gutters: Vec<_> = parts(&world, &[roof])
            .into_iter()
            .filter(|(n, at, ..)| n == "Gutter" && at.z < -0.5)
            .collect();
        assert_eq!(gutters.len(), 2, "{walls}: {gutters:?}");
        for (_, at, size, _) in &gutters {
            let (low, high) = (at.x - size.x / 2.0, at.x + size.x / 2.0);
            assert!(high < 3.3 || low > 16.7, "{walls}: {at} {size}");
        }
        // Under the lower walls its underside stands clear of the main
        // roof over the eave: a cheek in the wall's look closes each end.
        let cheeks = named(&made, "Cheek");
        if walls < 9.0 {
            assert!(!cheeks.is_empty(), "no cheeks");
        }
    }
}
