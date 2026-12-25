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

#[test]
fn a_lamps_temperature_tints_its_color_warm_or_cool_and_6500_k_is_white() {
    let white = temperature_tint(NEUTRAL_KELVIN);
    for channel in white {
        assert!((channel - 1.0).abs() < 1e-9, "{white:?}");
    }
    // Warm: more red than blue; cool: more blue than red.
    let candle = temperature_tint(1900.0);
    assert!(candle[0] > candle[1] && candle[1] > candle[2], "{candle:?}");
    let sky = temperature_tint(12000.0);
    assert!(sky[2] > sky[1] && sky[1] > sky[0], "{sky:?}");
    // The same luminance however warm or cool.
    for kelvin in [1000.0, 1500.0, 2700.0, 4000.0, 9000.0, 20000.0] {
        let tint = temperature_tint(kelvin);
        let luminance = 0.2126 * tint[0] + 0.7152 * tint[1] + 0.0722 * tint[2];
        assert!((luminance - 1.0).abs() < 1e-9, "{kelvin}: {tint:?}");
        assert!(
            tint.iter().all(|c| c.is_finite() && *c >= 0.0),
            "{kelvin}: {tint:?}"
        );
    }
    // Cooler and cooler from 1000 K up, with no jump where the fit ends.
    let first = temperature_tint(1000.0);
    let (mut last_blue, mut last_green) = (first[2] / first[0], first[1] / first[0]);
    for kelvin in (1000..=20000).step_by(50) {
        let tint = temperature_tint(f64::from(kelvin));
        let (blue, green) = (tint[2] / tint[0], tint[1] / tint[0]);
        assert!(
            blue >= last_blue - 1e-9,
            "{kelvin}: blue {blue} after {last_blue}"
        );
        assert!(
            green >= last_green - 1e-9,
            "{kelvin}: green {green} after {last_green}"
        );
        assert!(green - last_green < 0.05, "{kelvin}: a jump in green");
        (last_blue, last_green) = (blue, green);
    }
    assert_eq!(temperature_tint(f64::NAN), [1.0; 3]);
}

#[test]
fn a_lamps_color_is_its_color_tinted_by_its_temperature() {
    let mut world = World::new();
    let lamp = world.create(ClassName::PointLight).unwrap();
    let color = |world: &World| lamp_color(world.get(lamp).unwrap()).unwrap();
    assert_eq!(color(&world), crate::Color3::new(1.0, 1.0, 1.0));
    world
        .set_property(lamp, "Temperature", Value::Number(2700.0))
        .unwrap();
    let warm = color(&world);
    assert!(warm.r > warm.g && warm.g > warm.b, "{warm:?}");
    // The tint is applied to the color's light, not its sRGB numbers: a
    // 3200 K lamp is a soft warm white, its blue about half its red as
    // shown, not the deep orange the sRGB numbers times the tint give.
    world
        .set_property(lamp, "Temperature", Value::Number(3200.0))
        .unwrap();
    let bulb = color(&world);
    let blue_share = bulb.b / bulb.r;
    assert!((0.4..0.6).contains(&blue_share), "{bulb:?}");
    let decode = |c: f32| ((c + 0.055) / 1.055).powf(2.4);
    let tint = temperature_tint(3200.0);
    assert!(
        (decode(bulb.r) - tint[0] as f32).abs() < 1e-4,
        "{bulb:?} {tint:?}"
    );
    assert!(
        (decode(bulb.b) - tint[2] as f32).abs() < 1e-4,
        "{bulb:?} {tint:?}"
    );
}
