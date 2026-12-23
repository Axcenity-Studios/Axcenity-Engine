use super::*;
use crate::{EnumItem, World};

#[test]
fn the_default_sun_is_a_clear_days_high_sun_and_lumens_go_both_ways() {
    assert!((lux(SUN_LIGHT) - 100_000.0).abs() < 1e-6);
    assert!((foot_candles(10.763_910_4) - 1.0).abs() < 1e-6);
    // An 800 lumen bulb is about 64 candela: 64 lux a metre away, so
    // 64 / 0.35² lux a unit away.
    let brightness = brightness_for_lumens(ClassName::PointLight, 800.0);
    let at_a_unit = lux(brightness * LIGHT_PER_BRIGHTNESS / 2.0) * 2.0;
    let candela = 800.0 / (4.0 * std::f64::consts::PI);
    assert!(
        (at_a_unit * METRES_PER_UNIT * METRES_PER_UNIT - candela).abs() < 1e-6,
        "{at_a_unit}"
    );
    for class in [
        ClassName::PointLight,
        ClassName::SpotLight,
        ClassName::RectLight,
    ] {
        let back = lumens_for_brightness(class, brightness_for_lumens(class, 1234.0));
        assert!((back - 1234.0).abs() < 1e-6);
    }
    // A rect light puts its lumens out of one side.
    assert!(
        brightness_for_lumens(ClassName::RectLight, 800.0)
            > 3.9 * brightness_for_lumens(ClassName::PointLight, 800.0)
    );
}

#[test]
fn physical_units_take_lamps_from_lumens_and_the_sun_from_its_lux() {
    let mut world = World::new();
    let lamp = world.create(ClassName::PointLight).unwrap();
    world
        .set_property(lamp, "Brightness", Value::Number(2.0))
        .unwrap();
    world
        .set_property(lamp, "Lumens", Value::Number(1600.0))
        .unwrap();
    assert_eq!(LightUnits::of(&world), LightUnits::Artistic);
    let lighting = world.lighting();
    let brightness =
        |world: &World| lamp_brightness(LightUnits::of(world), world.get(lamp).unwrap()).unwrap();
    assert_eq!(brightness(&world), 2.0);
    assert_eq!(sun_light(world.get(lighting).unwrap()), SUN_LIGHT);
    world
        .set_property(
            lighting,
            "LightUnits",
            Value::EnumItem(EnumItem {
                enum_name: "LightUnits".to_owned(),
                item: "Physical".to_owned(),
            }),
        )
        .unwrap();
    world
        .set_property(lighting, "SunIlluminance", Value::Number(50_000.0))
        .unwrap();
    assert_eq!(LightUnits::of(&world), LightUnits::Physical);
    let expected = brightness_for_lumens(ClassName::PointLight, 1600.0);
    assert!((brightness(&world) - expected).abs() < 1e-12);
    let sun = sun_light(world.get(lighting).unwrap());
    assert!((sun - 1.5).abs() < 1e-9, "{sun}");
}
