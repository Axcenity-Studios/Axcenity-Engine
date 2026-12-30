//! Wear on buildings (`floor_plan/wear.rs`): stains a Weathering gives a
//! house, as projected decals named Wear.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::{Vec2, Vec3};

use crate::floor_plan::{STAIN_PICTURES, StainKind, stain_picture};
use crate::floor_plan_tests::{floor_plan, make, opening, room, square};
use crate::v3;

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// The test house (a 20 by 20 square of walls 1 thick with a room; its
/// first wall along X at z 0, outside towards -Z) in `finish`, with a
/// window 10 along its first wall on a sill of `sill`, and a Weathering
/// of `age` over it, if any.
fn house(finish: &str, sill: &str, age: Option<f64>) -> (World, Vec<InstanceId>, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    world
        .set_property(plan, "OutsideFinish", item("PlanWallFinish", finish))
        .unwrap();
    let walls = square(&mut world, plan);
    room(&mut world, plan, (10.0, 10.0));
    let window = opening(&mut world, plan, walls[0], "Window");
    for (name, value) in [
        ("Offset", Value::Number(10.0)),
        ("SillStyle", item("PlanOpeningSill", sill)),
    ] {
        world.set_property(window, name, value).unwrap();
    }
    if let Some(age) = age {
        let weathering = world.create(ClassName::Weathering).unwrap();
        world
            .set_parent(weathering, Some(world.workspace()))
            .unwrap();
        world
            .set_property(weathering, "Age", Value::Number(age))
            .unwrap();
        world
            .set_property(weathering, "FollowsClimate", Value::Bool(false))
            .unwrap();
    }
    make(&mut world);
    (world, walls, window)
}

/// The Wear decals `id` made: their picture, middle, size and
/// transparency.
fn stains(world: &World, id: InstanceId) -> Vec<(String, Vec3, Vec3, f64)> {
    world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&child| world.get(child))
        .filter(|decal| decal.class() == ClassName::ProjectedDecal && decal.name() == "Wear")
        .map(|decal| {
            let texture = match decal.property("Texture") {
                Some(Value::String(texture)) => texture.clone(),
                _ => String::new(),
            };
            let vector = |name| v3(decal.property(name).unwrap().as_vector3().unwrap());
            let transparency = decal
                .property("Transparency")
                .and_then(Value::as_number)
                .unwrap();
            (texture, vector("Position"), vector("Size"), transparency)
        })
        .collect()
}

#[test]
fn a_new_house_has_no_wear() {
    let (world, walls, window) = house("Stucco", "Ledge", None);
    for id in walls.into_iter().chain([window]) {
        assert!(stains(&world, id).is_empty());
    }
}

#[test]
fn an_old_house_is_streaked_under_its_sills_and_splashed_at_its_foot() {
    let (world, walls, window) = house("Stucco", "Ledge", Some(1.0));
    // Under the window's sill, on the wall's outside face, as wide as the
    // sill and running down from it.
    let under = stains(&world, window);
    let streaks: Vec<_> = under.iter().filter(|s| s.0.contains("streaks")).collect();
    assert_eq!(streaks.len(), 1, "{under:?}");
    let (_, middle, size, transparency) = streaks[0];
    assert!((middle.x - 10.0).abs() < 0.1, "{middle}");
    assert!(
        middle.z < -0.45 && middle.z > -0.8,
        "on the outside face: {middle}"
    );
    assert!(size.x > 2.0 && size.y > 1.0, "{size}");
    assert!(*transparency < 0.6, "{transparency}");
    // Stucco isn't masonry: no salt.
    assert!(under.iter().all(|s| !s.0.contains("salt")));
    // Every wall's foot is splashed, from just under the ground up.
    for &wall in &walls {
        let foot = stains(&world, wall);
        assert!(!foot.is_empty(), "every wall is splashed");
        for (texture, middle, size, _) in foot {
            assert!(texture.contains("splash"), "{texture}");
            let bottom = middle.y - size.y / 2.0;
            assert!(
                bottom < 0.0 && middle.y + size.y / 2.0 < 2.0,
                "{middle} {size}"
            );
        }
    }
}

#[test]
fn salt_blooms_on_brick_and_under_its_stone_sills() {
    let (world, walls, window) = house("Brick", "Stone", Some(1.0));
    let any_salt = walls
        .iter()
        .chain([&window])
        .flat_map(|&id| stains(&world, id))
        .any(|s| s.0.contains("salt"));
    assert!(any_salt);
}

#[test]
fn a_younger_house_is_stained_fainter() {
    let (old, _, window) = house("Stucco", "Ledge", Some(1.0));
    let (young, _, young_window) = house("Stucco", "Ledge", Some(0.25));
    let faint = |world: &World, id| stains(world, id).iter().map(|s| s.3).fold(0.0, f64::max);
    assert!(faint(&young, young_window) > faint(&old, window) + 0.1);
}

#[test]
fn stain_pictures_fade_out_at_their_sides() {
    for kind in StainKind::ALL {
        for index in 0..STAIN_PICTURES {
            let (w, h, pixels) = stain_picture(kind, index);
            assert_eq!(pixels.len(), (w * h * 4) as usize);
            let alpha = |x: u32, y: u32| pixels[((y * w + x) * 4 + 3) as usize];
            for y in 0..h {
                assert!(
                    alpha(0, y) < 16 && alpha(w - 1, y) < 16,
                    "{kind:?} {index} row {y}"
                );
            }
            // Something shows.
            assert!(
                (0..w * h).any(|i| pixels[(i * 4 + 3) as usize] > 128),
                "{kind:?}"
            );
        }
    }
}

#[test]
fn rust_hangs_from_an_air_conditioners_disconnect_box_not_its_conduit() {
    let (mut world, walls, window) = house("Stucco", "Ledge", Some(1.0));
    let plan = world.get(window).unwrap().parent().unwrap();
    let ac = world.create(ClassName::PlanFixture).unwrap();
    world.set_parent(ac, Some(plan)).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(walls[0]))),
        ("Offset", Value::Number(4.0)),
        ("Kind", item("PlanFixtureKind", "AirConditioner")),
    ] {
        world.set_property(ac, name, value).unwrap();
    }
    make(&mut world);
    let stained = stains(&world, ac);
    let rust: Vec<_> = stained.iter().filter(|s| s.0.contains("rust")).collect();
    assert_eq!(rust.len(), 1, "{stained:?}");
    let (_, middle, size, _) = rust[0];
    // From under the box, about a metre up the wall (the box is 1.15 m
    // up), as wide as the box: not from the conduit's foot down by the
    // unit, nor as wide as the conduit's run.
    let metre = 1.0 / 0.35;
    assert!(middle.y + size.y / 2.0 > 0.95 * metre, "{middle} {size}");
    assert!(size.x < 0.4 * metre, "{size}");
}

#[test]
fn streaks_hang_from_under_the_eave_beside_each_downspout_and_not_without_gutters() {
    let (mut world, _, window) = house("Stucco", "Ledge", Some(1.0));
    let plan = world.get(window).unwrap().parent().unwrap();
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    world
        .set_property(roof, "Shape", item("PlanRoofShape", "Gable"))
        .unwrap();
    make(&mut world);
    let spouts: Vec<Vec3> = crate::floor_plan_tests::parts(&world, &[roof])
        .into_iter()
        .filter(|(name, ..)| name == "Downspout")
        .map(|(_, at, ..)| at)
        .collect();
    assert!(!spouts.is_empty());
    let streaks: Vec<_> = stains(&world, roof)
        .into_iter()
        .filter(|s| s.0.contains("streaks"))
        .collect();
    assert!(!streaks.is_empty());
    for (_, middle, size, _) in &streaks {
        // Beside a downspout, from up under the eave.
        let beside = spouts
            .iter()
            .any(|s| Vec2::new(s.x - middle.x, s.z - middle.z).length() < 2.0);
        assert!(beside, "{middle} {spouts:?}");
        assert!(middle.y + size.y / 2.0 > 8.0, "{middle} {size}");
    }
    world
        .set_property(roof, "Gutters", Value::Bool(false))
        .unwrap();
    make(&mut world);
    assert!(
        stains(&world, roof)
            .iter()
            .all(|s| !s.0.contains("streaks"))
    );
}
