//! A road's separate streetlights (`road_lights`): StreetFixtures inside
//! it, each shining its own light, following the road, a deleted one
//! staying gone, all of them changing with the road's settings.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Color3, InstanceId, Value, Vector3, World};
use glam::DVec3;

use crate::Generators;
use crate::street_kit;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A road along X through `points` (at Y 0) with separate cobra-head
/// streetlights on both sides.
fn road(world: &mut World, points: &[(f32, f32)]) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, z)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    set(world, path, "Width", Value::Number(20.0));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(
        world,
        path,
        "StreetLights",
        item("TerrainPathLights", "Arm"),
    );
    set(world, path, "StreetLightsSeparate", Value::Bool(true));
    path
}

fn update(world: &mut World, generators: &mut Generators) {
    let assets = Assets::new(std::env::temp_dir());
    // Twice: once to stand them, once to see nothing more changes.
    generators.update(world, &assets);
    generators.update(world, &assets);
}

fn fixtures(world: &World, road: InstanceId) -> Vec<InstanceId> {
    let mut all: Vec<InstanceId> = world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::StreetFixture)
        .collect();
    all.sort_by(|a, b| {
        let (a, b) = (position(world, *a), position(world, *b));
        a.z.total_cmp(&b.z).then(a.x.total_cmp(&b.x))
    });
    all
}

fn position(world: &World, id: InstanceId) -> DVec3 {
    let v = world
        .get(id)
        .and_then(|i| i.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    DVec3::new(v.x.into(), v.y.into(), v.z.into())
}

/// Where `fixture`'s foot is: the origin of its piece's own space.
fn foot(world: &World, fixture: InstanceId) -> DVec3 {
    let standing = street_kit::standing::Standing::of(world.get(fixture).unwrap()).unwrap();
    let model = street_kit::make(&standing.piece).unwrap().model().unwrap();
    let v = |v: [f32; 3]| DVec3::new(v[0].into(), v[1].into(), v[2].into());
    standing
        .place(v(model.center), v(model.size))
        .point(DVec3::ZERO)
}

fn text(world: &World, id: InstanceId, name: &str) -> String {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The lights `fixture` shines: (class, colour).
fn shone(world: &World, fixture: InstanceId) -> Vec<(ClassName, Color3)> {
    axcenity_core::spline::made_children(world, fixture)
        .into_iter()
        .filter_map(|id| {
            let light = world.get(id)?;
            matches!(light.class(), ClassName::SpotLight | ClassName::PointLight).then(|| {
                (
                    light.class(),
                    light.property("Color").and_then(Value::as_color3).unwrap(),
                )
            })
        })
        .collect()
}

#[test]
fn separate_streetlights_stand_in_the_road_each_shining_its_own_light() {
    let mut world = World::new();
    let road = road(&mut world, &[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let lights = fixtures(&world, road);
    // 600 units long, 90 apart from half a spacing in, on both sides.
    assert_eq!(lights.len(), 14, "{lights:?}");
    // None drawn with the road, and no free light of its own.
    let drawn = axcenity_core::spline::made_children(&world, road);
    for &id in &drawn {
        let name = world.get(id).unwrap().name();
        assert!(
            !name.starts_with("StreetLight"),
            "{name} is drawn with the road"
        );
    }
    for &light in &lights {
        assert_eq!(text(&world, light, "Piece"), "StreetLightCobraHead");
        // Beside the road, its arm reaching over it.
        let at = foot(&world, light);
        assert!(at.z.abs() > 10.0, "{at:?}");
        let lamp = axcenity_core::spline::made_children(&world, light)
            .into_iter()
            .find(|&id| world.get(id).unwrap().class() == ClassName::SpotLight)
            .map(|id| position(&world, id))
            .expect("a cobra head shines a SpotLight");
        assert!(lamp.z.abs() < at.z.abs(), "{lamp:?} reaches over the road");
        // Its pole is galvanized steel, a MeshPart of its own.
        let galvanized = axcenity_core::spline::made_children(&world, light)
            .into_iter()
            .any(|id| {
                text(&world, id, "MaterialVariant") == crate::road_props::GALVANIZED_MATERIAL
            });
        assert!(galvanized);
        // Nothing strung to it.
        assert_eq!(
            world.get(light).unwrap().property("LinesTo"),
            Some(&Value::Instance(None))
        );
    }
    // The spots are the drawn streetlights' spots, both sides.
    let spots: Vec<String> = lights
        .iter()
        .map(|&l| text(&world, l, "RoadSpot"))
        .collect();
    assert!(
        spots
            .iter()
            .all(|s| s.starts_with("SR") || s.starts_with("SL"))
    );
}

#[test]
fn streetlights_follow_the_road_a_deleted_one_stays_gone_and_all_change_with_it() {
    let mut world = World::new();
    let road = road(&mut world, &[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let lights = fixtures(&world, road);
    let (kept, moved, gone) = (lights[1], lights[2], lights[3]);
    let before = position(&world, kept);
    let hand = position(&world, moved) + DVec3::new(3.0, 0.0, -2.0);
    set(
        &mut world,
        moved,
        "Position",
        Value::Vector3(Vector3::new(hand.x as f32, hand.y as f32, hand.z as f32)),
    );
    let hand_foot = foot(&world, moved);
    world.destroy(gone).unwrap();
    // The road moves 20 along Z.
    let spline = world.get(road).unwrap().parent().unwrap();
    for point in world.get(spline).unwrap().children().to_vec() {
        if let Some(Value::Vector3(p)) = world
            .get(point)
            .and_then(|i| i.property("Position"))
            .cloned()
        {
            set(
                &mut world,
                point,
                "Position",
                Value::Vector3(Vector3::new(p.x, p.y, p.z + 20.0)),
            );
        }
    }
    update(&mut world, &mut generators);
    assert_eq!(
        fixtures(&world, road).len(),
        13,
        "the deleted one stays gone"
    );
    let after = position(&world, kept);
    assert!(
        (after.z - before.z - 20.0).abs() < 0.01,
        "{before:?} -> {after:?}"
    );
    let carried = hand + DVec3::new(0.0, 0.0, 20.0);
    assert!(
        position(&world, moved).distance(carried) < 0.01,
        "{:?}, not {carried:?}",
        position(&world, moved)
    );
    // A new colour and kind for the road: every one of them, the moved
    // one too, still where it was put.
    let warm = Color3::new(1.0, 0.6, 0.3);
    set(&mut world, road, "StreetLightColor", Value::Color3(warm));
    set(
        &mut world,
        road,
        "StreetLights",
        item("TerrainPathLights", "Lantern"),
    );
    update(&mut world, &mut generators);
    let now = fixtures(&world, road);
    assert_eq!(now.len(), 13);
    for &light in &now {
        assert_eq!(text(&world, light, "Piece"), "StreetLightLantern");
        assert_eq!(shone(&world, light), vec![(ClassName::PointLight, warm)]);
    }
    assert!(now.contains(&moved));
    // On the same foot it was moved to.
    let moved_foot = foot(&world, moved);
    let foot_was = hand_foot + DVec3::new(0.0, 0.0, 20.0);
    assert!(
        moved_foot.with_y(0.0).distance(foot_was.with_y(0.0)) < 0.01,
        "{moved_foot:?}, not {foot_was:?}"
    );
}

#[test]
fn turning_separate_streetlights_off_draws_them_with_the_road_again() {
    let mut world = World::new();
    let road = road(&mut world, &[(-300.0, 0.0), (300.0, 0.0)]);
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    assert_eq!(fixtures(&world, road).len(), 14);
    set(&mut world, road, "StreetLightsSeparate", Value::Bool(false));
    update(&mut world, &mut generators);
    assert!(fixtures(&world, road).is_empty());
    let drawn = axcenity_core::spline::made_children(&world, road);
    let named = |name: &str| {
        drawn
            .iter()
            .filter(|&&id| world.get(id).unwrap().name() == name)
            .count()
    };
    assert!(named("StreetLightPoles") > 0);
    assert_eq!(named("StreetLight"), 14);
    assert_eq!(text(&world, road, "PlacedLights"), "");
}

#[test]
fn a_road_s_poles_and_streetlights_stand_apart() {
    let mut world = World::new();
    let workspace = world.workspace();
    let plate = world.create(ClassName::Part).unwrap();
    set(&mut world, plate, "Anchored", Value::Bool(true));
    set(
        &mut world,
        plate,
        "Position",
        Value::Vector3(Vector3::new(0.0, -0.5, 0.0)),
    );
    set(
        &mut world,
        plate,
        "Size",
        Value::Vector3(Vector3::new(1000.0, 1.0, 1000.0)),
    );
    world.set_parent(plate, Some(workspace)).unwrap();
    let road = road(&mut world, &[(-300.0, 0.0), (300.0, 0.0)]);
    set(
        &mut world,
        road,
        "UtilityPoles",
        item("TerrainPathUtilityPoles", "Wood"),
    );
    set(&mut world, road, "UtilityPolesSeparate", Value::Bool(true));
    let mut generators = Generators::default();
    update(&mut world, &mut generators);
    let all = fixtures(&world, road);
    let piece = |id| text(&world, id, "Piece");
    let poles: Vec<_> = all
        .iter()
        .copied()
        .filter(|&id| piece(id).contains("UtilityPole"))
        .collect();
    let lights: Vec<_> = all
        .iter()
        .copied()
        .filter(|&id| piece(id).starts_with("StreetLight"))
        .collect();
    assert_eq!(poles.len(), 5);
    assert_eq!(lights.len(), 14);
    assert_eq!(poles.len() + lights.len(), all.len());
    // The poles strung among themselves, never to a streetlight.
    let strung = poles
        .iter()
        .filter(|&&p| {
            matches!(
                world.get(p).unwrap().property("LinesTo"),
                Some(Value::Instance(Some(_)))
            )
        })
        .count();
    assert_eq!(strung, 4);
    for &pole in &poles {
        if let Some(Value::Instance(Some(to))) = world.get(pole).unwrap().property("LinesTo") {
            assert!(poles.contains(to));
        }
    }
    // Deleting a streetlight leaves the poles' run alone.
    world.destroy(lights[0]).unwrap();
    update(&mut world, &mut generators);
    assert_eq!(fixtures(&world, road).len(), 18);
}

#[test]
fn the_kit_s_streetlights_stand_on_their_foot_with_their_light_over_the_road() {
    for name in [
        "StreetLightCobraHead",
        "StreetLightCobraHeadPlate",
        "StreetLightHighMast",
        "StreetLightLantern",
    ] {
        let fixture = street_kit::make(name).unwrap_or_else(|| panic!("{name} in the kit"));
        let model = fixture.model().expect(name);
        // Its foot at the origin: the ground at Y 0, a little of it under.
        let bottom = model.center[1] - model.size[1] / 2.0;
        assert!(bottom < 0.0 && bottom > -4.0, "{name}: {bottom}");
        assert_eq!(fixture.lights.len(), 1, "{name}");
        let light = &fixture.lights[0];
        assert!(light.at.y > 5.0, "{name}: {:?}", light.at);
        assert_eq!(light.point, name == "StreetLightLantern");
        // A cobra head's arm reaches toward the road, along -X.
        if name.starts_with("StreetLightCobraHead") {
            assert!(light.at.x < -3.0, "{name}: {:?}", light.at);
            assert!(
                fixture
                    .parts
                    .iter()
                    .any(|p| p.variant == crate::road_props::GALVANIZED_MATERIAL),
                "{name} is galvanized"
            );
        }
    }
}
