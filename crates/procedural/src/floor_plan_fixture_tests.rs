//! Fixtures on a house's walls outside (a PlanFixture;
//! `floor_plan/wall_fixtures.rs`).

use axcenity_core::{ClassName, EnumItem, InstanceId, Material, Value, World};
use glam::Vec3;

use crate::building::{Block, Look};
use crate::floor_plan::{FixtureKind, fixture_blocks};
use crate::floor_plan_shaped_tests::read;
use crate::floor_plan_tests::{assets, floor_plan, square};

/// Units in a metre.
const M: f32 = 1.0 / 0.35;

/// The test house (a 20 by 20 square of walls 1 thick; its first wall
/// along X at z 0, outside towards -Z) with a `kind` fixture 10 along its
/// first wall, set as `properties` say.
fn house(kind: FixtureKind, properties: &[(&str, Value)]) -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let id = world.create(ClassName::PlanFixture).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(walls[0]))),
        ("Offset", Value::Number(10.0)),
        (
            "Kind",
            Value::EnumItem(EnumItem {
                enum_name: "PlanFixtureKind".to_owned(),
                item: kind.name().to_owned(),
            }),
        ),
    ] {
        world.set_property(id, name, value).unwrap();
    }
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
    (world, plan, id)
}

fn blocks_of(kind: FixtureKind, properties: &[(&str, Value)]) -> Vec<Block> {
    let (world, plan, id) = house(kind, properties);
    let (p, layout) = read(&world, plan);
    let fixture = p.fixtures.iter().find(|f| f.id == id).unwrap();
    fixture_blocks(&p, &layout, fixture)
}

/// Every corner of `block`, where it is.
fn corners(block: &Block) -> Vec<Vec3> {
    match &block.look {
        Look::Swept(swept) => swept
            .body
            .positions
            .iter()
            .map(|&p| block.center + block.rotation * Vec3::from(p))
            .collect(),
        _ => {
            let h = block.size / 2.0;
            (0..8)
                .map(|i| {
                    let s = Vec3::new(
                        if i & 1 == 0 { -1.0 } else { 1.0 },
                        if i & 2 == 0 { -1.0 } else { 1.0 },
                        if i & 4 == 0 { -1.0 } else { 1.0 },
                    );
                    block.center + block.rotation * (h * s)
                })
                .collect()
        }
    }
}

/// The box round the blocks named starting `name`.
fn span(blocks: &[Block], name: &str) -> (Vec3, Vec3) {
    let points: Vec<Vec3> = blocks
        .iter()
        .filter(|b| b.name.starts_with(name))
        .flat_map(corners)
        .collect();
    assert!(!points.is_empty(), "no {name}");
    points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p), high.max(p)),
    )
}

#[test]
fn every_kind_stands_on_the_walls_outside_face_at_its_place() {
    for kind in FixtureKind::ALL {
        let blocks = blocks_of(kind, &[]);
        assert!(blocks.len() > 3, "{kind:?}");
        let (low, high) = span(&blocks, "");
        // Outside the wall's face (z -0.5), but for the pipes into it.
        let into: Vec<&Block> = blocks
            .iter()
            .filter(|b| corners(b).iter().any(|c| c.z > -0.49))
            .collect();
        assert!(
            into.iter()
                .all(|b| b.name == "AcLines" || b.name == "MeterConduit"),
            "{kind:?}: {:?}",
            into.iter().map(|b| b.name).collect::<Vec<_>>()
        );
        assert!(high.z < 0.0, "{kind:?} {high}");
        // Round its middle along the wall.
        let middle = (low.x + high.x) / 2.0;
        assert!((middle - 10.0).abs() < 2.0, "{kind:?} {middle}");
    }
}

#[test]
fn each_kind_is_its_real_size_at_its_usual_height() {
    // A meter's glass 17 cm across, its middle 1.5 m up, its conduit to
    // the ground and below.
    let meter = blocks_of(FixtureKind::ElectricMeter, &[]);
    let (low, high) = span(&meter, "MeterGlass");
    assert!(((high.x - low.x) / M - 0.17).abs() < 0.01, "{low} {high}");
    assert!(((low.y + high.y) / 2.0 / M - 1.5).abs() < 0.02);
    let (low, _) = span(&meter, "MeterConduit");
    assert!(low.y < 0.0);
    // A tap and a vent 45 cm up.
    for (kind, name) in [
        (FixtureKind::HoseTap, "HoseTap"),
        (FixtureKind::DryerVent, "DryerVent"),
    ] {
        let (low, high) = span(&blocks_of(kind, &[]), name);
        assert!(
            ((low.y + high.y) / 2.0 / M - 0.45).abs() < 0.04,
            "{kind:?} {low} {high}"
        );
    }
    // The vent's flange is 22.5 cm square.
    let (low, high) = span(&blocks_of(FixtureKind::DryerVent, &[]), "DryerVent");
    assert!(((high.x - low.x) / M - 0.225).abs() < 0.005);
    // Height moves it: its middle so far over the ground.
    let (low, high) = span(
        &blocks_of(FixtureKind::HoseTap, &[("Height", Value::Number(3.0))]),
        "HoseTap",
    );
    assert!(((low.y + high.y) / 2.0 - 3.0).abs() < 0.15, "{low} {high}");
}

#[test]
fn an_air_conditioner_stands_on_its_pad_clear_of_the_wall_its_pipes_going_in() {
    let blocks = blocks_of(FixtureKind::AirConditioner, &[]);
    let (pad_low, pad_high) = span(&blocks, "AcPad");
    assert!(pad_low.y < 0.0 && pad_high.y > 0.0 && pad_high.y < 0.2);
    let (low, high) = span(&blocks, "AcCasing");
    // 72 cm square, 30 cm out from the wall's face, about 76 cm tall.
    assert!(((high.x - low.x) / M - 0.74).abs() < 0.02, "{low} {high}");
    assert!(((-0.5 - high.z) / M - 0.3).abs() < 0.02, "{high}");
    assert!((high.y / M - 0.78).abs() < 0.03);
    // Its pipes reach into the wall at 60 cm, and the disconnect box is
    // on the wall beside it.
    let (low, high) = span(&blocks, "AcLines");
    assert!(
        high.z > -0.5 && (high.y / M - 0.62).abs() < 0.05,
        "{low} {high}"
    );
    let (low, high) = span(&blocks, "AcDisconnect");
    assert!(high.y / M > 1.2 && low.z > high.z - 1.6, "{low} {high}");
}

#[test]
fn flip_puts_it_on_the_walls_other_side_and_without_a_wall_it_makes_nothing() {
    let blocks = blocks_of(FixtureKind::DryerVent, &[("Flip", Value::Bool(true))]);
    let (low, _) = span(&blocks, "DryerVent");
    assert!(low.z > 0.49, "{low}");
    assert!(
        blocks_of(
            FixtureKind::ElectricMeter,
            &[("Wall", Value::Instance(None))]
        )
        .is_empty()
    );
}

#[test]
fn color_paints_its_body_and_a_tap_stays_brass() {
    let red = axcenity_core::Color3::new(0.6, 0.1, 0.1);
    let color = |b: &Block| match &b.look {
        Look::Swept(s) => s.color,
        Look::Part { color, .. } => *color,
        Look::Model(_) => unreachable!(),
    };
    let blocks = blocks_of(FixtureKind::ElectricMeter, &[("Color", Value::Color3(red))]);
    assert!(
        blocks
            .iter()
            .filter(|b| b.name == "MeterSocket")
            .all(|b| color(b) == red)
    );
    let blocks = blocks_of(FixtureKind::HoseTap, &[("Color", Value::Color3(red))]);
    assert!(blocks.iter().all(|b| color(b) != red));
}

#[test]
fn a_plan_fixture_makes_its_parts_as_its_children() {
    let (mut world, _, id) = house(FixtureKind::AirConditioner, &[]);
    let mut generators = crate::Generators::default();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let children = world.get(id).unwrap().children().len();
    assert!(children > 10, "{children}");
}

#[test]
fn an_air_conditioners_painted_casing_ages_as_steel_and_its_pad_as_concrete() {
    use axcenity_core::weathering::UNDER_PAINT;
    let (mut world, _, id) = house(FixtureKind::AirConditioner, &[]);
    let mut generators = crate::Generators::default();
    assert!(generators.update(&mut world, &assets()).is_empty());
    // What's under the paint of each of its pieces named `name`.
    let under = |name: &str| -> Vec<Option<Value>> {
        let parts = world.get(id).unwrap().children().iter();
        parts
            .filter_map(|&c| world.get(c).filter(|c| c.name() == name))
            .filter(|c| {
                c.property("Material").and_then(Value::as_material) != Some(Material::Metal)
            })
            .map(|c| c.attribute(UNDER_PAINT).cloned())
            .collect()
    };
    let steel = Some(Value::String("Steel".into()));
    // Its painted casing and its guards' swept slats: their paint holds
    // and rusts a little at the foot, no flakes.
    for name in ["AcCasing", "AcGuard"] {
        let pieces = under(name);
        assert!(
            !pieces.is_empty() && pieces.iter().all(|u| *u == steel),
            "{name}: {pieces:?}"
        );
    }
    assert_eq!(under("AcPad"), vec![None], "concrete has no paint");
}

#[test]
fn a_taps_brass_is_satin_yellow_and_drawn_in_its_own_colour() {
    let blocks = blocks_of(FixtureKind::HoseTap, &[]);
    let brass: Vec<_> = blocks
        .iter()
        .filter(|b| b.name == "HoseTap")
        .filter_map(|b| match &b.look {
            Look::Swept(swept) if swept.material == axcenity_core::Material::Metal => Some(swept),
            _ => None,
        })
        .collect();
    assert!(!brass.is_empty());
    for swept in brass {
        // Dull: not the built-in Metal's grey steel look over its colour.
        assert!(swept.dull, "{:?}", swept.color);
        let c = swept.color;
        assert!(c.r > 0.75 && c.r > c.g && c.g > c.b * 1.6, "yellow: {c:?}");
    }
}

#[test]
fn an_acs_conduit_ends_square_in_its_connector_at_the_service_panel() {
    let blocks = blocks_of(FixtureKind::AirConditioner, &[]);
    let pieces: Vec<_> = blocks.iter().filter(|b| b.name == "AcDisconnect").collect();
    // The box, its hood, its switch, the conduit and the connector.
    assert_eq!(pieces.len(), 5);
    let (conduit, connector) = (corners(pieces[3]), corners(pieces[4]));
    let (low, high) = connector.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(l, h), &p| (l.min(p), h.max(p)),
    );
    // The conduit's end lies inside the connector, which is round, square
    // to the panel.
    let ends: Vec<Vec3> = conduit
        .iter()
        .copied()
        .filter(|p| p.x >= low.x - 1e-3 && p.x <= high.x + 1e-3)
        .collect();
    assert!(!ends.is_empty());
    // Round there, not pinched flat (it was, its section's up along it).
    let (end_low, end_high) = ends.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(l, h), &p| (l.min(p), h.max(p)),
    );
    let across = 2.2 / 35.0;
    assert!(
        end_high.y - end_low.y > across * 0.9 && end_high.z - end_low.z > across * 0.9,
        "pinched: {end_low} {end_high}"
    );
    for p in ends {
        assert!(
            p.y > low.y - 1e-3 && p.y < high.y + 1e-3 && p.z > low.z - 1e-3 && p.z < high.z + 1e-3,
            "{p} outside {low} {high}"
        );
    }
}
