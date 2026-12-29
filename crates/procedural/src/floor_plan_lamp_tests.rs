//! Lamps that shine: a PlanFixture's WallLantern and WallSconce, and a
//! PlanCeilingLight (`floor_plan/lamps.rs`).

use axcenity_core::{ClassName, EnumItem, InstanceId, Material, Value, World};
use glam::Vec3;

use crate::building::{Block, Look};
use crate::floor_plan::{CeilingKind, FixtureKind, ceiling_light_blocks, fixture_blocks};
use crate::floor_plan_shaped_tests::read;
use crate::floor_plan_tests::{assets, floor_plan, square};

/// Units in a centimetre.
const CM: f32 = 0.01 / 0.35;

fn item(enum_name: &str, name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: name.to_owned(),
    })
}

fn switch(name: &str) -> (&'static str, Value) {
    ("Switch", item("PlanLightSwitch", name))
}

/// The test house (a 20 by 20 square of walls 1 thick; its first wall
/// along X at z 0, outside towards -Z) with a `kind` lamp 10 along its
/// first wall, set as `properties` say.
fn wall_lamp(kind: FixtureKind, properties: &[(&str, Value)]) -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let id = world.create(ClassName::PlanFixture).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    world
        .set_property(id, "Wall", Value::Instance(Some(walls[0])))
        .unwrap();
    world
        .set_property(id, "Offset", Value::Number(10.0))
        .unwrap();
    world
        .set_property(id, "Kind", item("PlanFixtureKind", kind.name()))
        .unwrap();
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
    (world, plan, id)
}

/// The test house with a `kind` ceiling light in the middle of its room.
fn ceiling_light(
    kind: CeilingKind,
    properties: &[(&str, Value)],
) -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let id = world.create(ClassName::PlanCeilingLight).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    world
        .set_property(
            id,
            "Point",
            Value::Vector2(axcenity_core::Vector2::new(10.0, 10.0)),
        )
        .unwrap();
    world
        .set_property(id, "Kind", item("PlanCeilingLightKind", kind.name()))
        .unwrap();
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
    (world, plan, id)
}

/// `id`'s lights once made, and their properties.
fn lights_of(world: &mut World, id: InstanceId) -> Vec<axcenity_core::Instance> {
    let mut generators = crate::Generators::default();
    assert!(generators.update(world, &assets()).is_empty());
    world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .map(|&c| world.get(c).unwrap())
        .filter(|c| matches!(c.class(), ClassName::PointLight | ClassName::SpotLight))
        .cloned()
        .collect()
}

fn number(light: &axcenity_core::Instance, name: &str) -> f64 {
    match light.property(name) {
        Some(Value::Number(n)) => *n,
        other => panic!("{name}: {other:?}"),
    }
}

fn position(light: &axcenity_core::Instance) -> Vec3 {
    match light.property("Position") {
        Some(Value::Vector3(v)) => Vec3::new(v.x, v.y, v.z),
        other => panic!("Position: {other:?}"),
    }
}

fn material(block: &Block) -> Option<Material> {
    match &block.look {
        Look::Part { material, .. } => Some(*material),
        Look::Swept(swept) => Some(swept.material),
        _ => None,
    }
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
    blocks
        .iter()
        .filter(|b| b.name.starts_with(name))
        .flat_map(corners)
        .fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(low, high), p| (low.min(p), high.max(p)),
        )
}

#[test]
fn a_wall_lantern_and_sconce_shine_warm_lights_outside_the_wall_when_on() {
    let (mut world, _, id) = wall_lamp(FixtureKind::WallLantern, &[switch("On")]);
    let lights = lights_of(&mut world, id);
    assert_eq!(lights.len(), 1);
    let lantern = &lights[0];
    assert_eq!(lantern.class(), ClassName::PointLight);
    assert_eq!(lantern.name(), "LampLight");
    assert_eq!(number(lantern, "Temperature"), 2700.0);
    assert_eq!(number(lantern, "Lumens"), 450.0);
    assert_eq!(lantern.property("Shadows"), Some(&Value::Bool(true)));
    // Out of the wall's face (z -0.5), about 1.75 m up, in its glass.
    let at = position(lantern);
    assert!(at.z < -0.6 && at.z > -1.2, "{at}");
    assert!((at.y * 0.35 - 1.75).abs() < 0.1, "{at}");
    assert!((at.x - 10.0).abs() < 0.1, "{at}");

    let (mut world, _, id) = wall_lamp(FixtureKind::WallSconce, &[switch("On")]);
    let lights = lights_of(&mut world, id);
    assert_eq!(lights.len(), 2);
    assert!(lights.iter().all(|l| l.class() == ClassName::SpotLight));
}

#[test]
fn a_lamp_switched_off_shines_nothing_and_its_glass_stops_glowing() {
    for kind in [FixtureKind::WallLantern, FixtureKind::WallSconce] {
        let (mut world, plan, id) = wall_lamp(kind, &[switch("Off")]);
        assert!(lights_of(&mut world, id).is_empty(), "{kind:?}");
        let (p, layout) = read(&world, plan);
        let blocks = fixture_blocks(&p, &layout, &p.fixtures[0]);
        assert!(blocks.len() > 3);
        assert!(
            blocks.iter().all(|b| material(b) != Some(Material::Neon)),
            "{kind:?}"
        );
        // On, its lens or filament glows.
        world.set_property(id, "Switch", switch("On").1).unwrap();
        let (p, layout) = read(&world, plan);
        let blocks = fixture_blocks(&p, &layout, &p.fixtures[0]);
        assert!(
            blocks.iter().any(|b| material(b) == Some(Material::Neon)),
            "{kind:?}"
        );
    }
}

#[test]
fn a_lamp_left_dusk_to_dawn_is_made_again_lit_at_night_and_dark_by_day() {
    let (mut world, _, id) = wall_lamp(FixtureKind::WallLantern, &[]);
    let lighting = world.lighting();
    let mut generators = crate::Generators::default();
    for (clock, on) in [(12.0, false), (21.5, true), (5.0, true), (8.0, false)] {
        world
            .set_property(lighting, "ClockTime", Value::Number(clock))
            .unwrap();
        assert!(generators.update(&mut world, &assets()).is_empty());
        let lights = world
            .get(id)
            .unwrap()
            .children()
            .iter()
            .filter(|&&c| world.get(c).unwrap().name() == "LampLight")
            .count();
        assert_eq!(lights, usize::from(on), "{clock}");
    }
}

#[test]
fn brightness_and_temperature_set_its_light_and_its_glow() {
    let (mut world, _, id) = ceiling_light(
        CeilingKind::Flush,
        &[
            switch("On"),
            ("Brightness", Value::Number(2.0)),
            ("Temperature", Value::Number(4000.0)),
        ],
    );
    let lights = lights_of(&mut world, id);
    assert_eq!(lights.len(), 1);
    assert_eq!(number(&lights[0], "Lumens"), 3200.0);
    assert_eq!(number(&lights[0], "Temperature"), 4000.0);
    // Its diffuser glows a cooler white than a warm one's.
    let glow = |world: &World, plan| {
        let (p, layout) = read(world, plan);
        let blocks = ceiling_light_blocks(&p, &layout, &p.ceiling_lights[0]);
        let diffuser = blocks
            .iter()
            .find(|b| b.name == "CeilingLightDiffuser")
            .unwrap();
        match &diffuser.look {
            Look::Swept(swept) => (swept.material, swept.color),
            Look::Part {
                material, color, ..
            } => (*material, *color),
            _ => panic!(),
        }
    };
    let plan = world.get(id).unwrap().parent().unwrap();
    let (material, cool) = glow(&world, plan);
    assert_eq!(material, Material::Neon);
    world
        .set_property(id, "Temperature", Value::Number(2700.0))
        .unwrap();
    let (_, warm) = glow(&world, plan);
    assert!(cool.b / cool.r > warm.b / warm.r + 0.1, "{cool:?} {warm:?}");
}

#[test]
fn a_flush_light_sits_under_the_ceiling_and_a_pendant_hangs_on_its_cord() {
    let (world, plan, _) = ceiling_light(CeilingKind::Flush, &[switch("On")]);
    let (p, layout) = read(&world, plan);
    // No room ceiling: under the walls' top.
    let top = p.settings.wall_height;
    let blocks = ceiling_light_blocks(&p, &layout, &p.ceiling_lights[0]);
    let (low, high) = span(&blocks, "");
    // 33 cm across, 11 cm deep, its base just under the ceiling.
    assert!(((high.x - low.x) / CM - 33.0).abs() < 0.5, "{low} {high}");
    assert!(
        (top - high.y) / CM < 0.5 && (top - high.y) / CM > 0.0,
        "{high}"
    );
    assert!(((high.y - low.y) / CM - 11.0).abs() < 0.5, "{low} {high}");
    assert!(((low.x + high.x) / 2.0 - 10.0).abs() < 0.01);

    let (mut world, plan, id) = ceiling_light(
        CeilingKind::Pendant,
        &[switch("On"), ("Drop", Value::Number(2.0))],
    );
    let (p, layout) = read(&world, plan);
    let blocks = ceiling_light_blocks(&p, &layout, &p.ceiling_lights[0]);
    // The shade 38 cm across, its lip 2 units and 18 cm under the
    // ceiling, the rod up to the canopy on the ceiling.
    let (low, high) = span(&blocks, "PendantShade");
    assert!(((high.x - low.x) / CM - 38.0).abs() < 0.5, "{low} {high}");
    assert!((top - 2.0 - 18.0 * CM - low.y).abs() < 0.5 * CM, "{low}");
    let (_, canopy) = span(&blocks, "PendantCanopy");
    assert!((top - canopy.y) / CM < 0.5);
    let (cord_low, cord_high) = span(&blocks, "PendantRod");
    assert!(cord_high.y > top - 3.0 * CM && cord_low.y < top - 2.0 + CM);
    // The bulb inside the shade, out of sight from the side.
    let (bulb_low, _) = span(&blocks, "PendantBulb");
    assert!(bulb_low.y > low.y + 1.0 * CM, "{bulb_low} {low}");
    // Its light at the bulb, under its shade.
    let lights = lights_of(&mut world, id);
    assert_eq!(lights.len(), 1);
    let at = position(&lights[0]);
    assert!(at.y < top - 2.0 && at.y > low.y, "{at}");
}

#[test]
fn a_pendant_hung_too_low_stops_short_of_the_floor_and_a_rooms_ceiling_or_height_sets_where_it_hangs()
 {
    let (world, plan, _) = ceiling_light(CeilingKind::Pendant, &[("Drop", Value::Number(100.0))]);
    let (p, layout) = read(&world, plan);
    let (low, _) = span(&ceiling_light_blocks(&p, &layout, &p.ceiling_lights[0]), "");
    assert!(low.y >= 30.0 * CM - 0.01, "{low}");
    // Under a room's own ceiling, a floor's thickness under the walls' top.
    let (mut world, plan, _) = ceiling_light(CeilingKind::Flush, &[]);
    let room = world.create(ClassName::PlanRoom).unwrap();
    world.set_parent(room, Some(plan)).unwrap();
    world
        .set_property(
            room,
            "Point",
            Value::Vector2(axcenity_core::Vector2::new(5.0, 5.0)),
        )
        .unwrap();
    world
        .set_property(room, "Ceiling", Value::Bool(true))
        .unwrap();
    let (p, layout) = read(&world, plan);
    let (_, high) = span(&ceiling_light_blocks(&p, &layout, &p.ceiling_lights[0]), "");
    let under = p.settings.wall_height - p.settings.floor_thickness;
    assert!((high.y - under).abs() < 0.5 * CM, "{high} {under}");
    let (world, plan, _) = ceiling_light(CeilingKind::Flush, &[("Height", Value::Number(5.0))]);
    let (p, layout) = read(&world, plan);
    let (_, high) = span(&ceiling_light_blocks(&p, &layout, &p.ceiling_lights[0]), "");
    assert!((high.y - 5.0).abs() < 0.5 * CM, "{high}");
}

#[test]
fn a_wall_lantern_is_a_big_lantern_its_light_in_its_glass_and_its_sconce_beams_wide() {
    let (mut world, plan, id) = wall_lamp(FixtureKind::WallLantern, &[switch("On")]);
    let (p, layout) = read(&world, plan);
    let blocks = fixture_blocks(&p, &layout, &p.fixtures[0]);
    // Its glass about 25 cm across, its cage about 40 cm tall.
    let (low, high) = span(&blocks, "LanternGlass");
    assert!(((high.x - low.x) / CM - 23.0).abs() < 1.0, "{low} {high}");
    let (low, high) = span(&blocks, "LanternFrame");
    assert!((high.y - low.y) / CM > 40.0, "{low} {high}");
    // Its light inside the glass, near the middle.
    let lights = lights_of(&mut world, id);
    let at = position(&lights[0]);
    let (glass_low, glass_high) = span(&blocks, "LanternGlass");
    assert!(
        at.cmpgt(glass_low).all() && at.cmplt(glass_high).all(),
        "{at} {glass_low} {glass_high}"
    );

    let (mut world, _, id) = wall_lamp(FixtureKind::WallSconce, &[switch("On")]);
    for light in lights_of(&mut world, id) {
        assert!(number(&light, "Angle") >= 90.0);
        assert_eq!(number(&light, "ConeSoftness"), 1.0);
    }
}
