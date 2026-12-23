use super::*;
use crate::particles::Random;
use crate::weather::WeatherState;
use crate::weather::tests::{box_hits, set, view, world_with_weather};
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

/// The ground, a house's walls 10 across and 6 high, and its flat roof
/// overhanging them by 0.8 on every side.
const HOUSE: [(Vec3, Vec3); 3] = [
    (
        Vec3::new(-200.0, -1.0, -200.0),
        Vec3::new(200.0, 0.0, 200.0),
    ),
    (Vec3::new(-5.0, 0.0, -5.0), Vec3::new(5.0, 6.0, 5.0)),
    (Vec3::new(-5.8, 6.0, -5.8), Vec3::new(5.8, 6.3, 5.8)),
];

const CAMERA: Vec3 = Vec3::new(0.0, 3.0, 14.0);

/// Snow lying (no icicles) and a Climate at `degrees`.
fn world(degrees: f64) -> (World, InstanceId) {
    let (mut world, weather) = world_with_weather();
    set(
        &mut world,
        weather,
        "Precipitation",
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "Precipitation".to_owned(),
            item: "None".to_owned(),
        }),
    );
    set(&mut world, weather, "SnowCover", Value::Number(0.8));
    set(&mut world, weather, "TransitionTime", Value::Number(0.0));
    let climate = world.create(ClassName::Climate).unwrap();
    world.set_parent(climate, Some(world.lighting())).unwrap();
    set(&mut world, climate, "Temperature", Value::Number(degrees));
    (world, climate)
}

/// Runs `state` over the house for `seconds` in steps of a second.
fn run(state: &mut WeatherState, world: &World, seconds: usize) {
    let mut surfaces =
        |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&HOUSE, paths);
    let mut random = Random::default();
    for _ in 0..seconds {
        state.update(world, 1.0, &mut random, &mut surfaces);
    }
}

#[test]
fn a_thaw_wets_a_soft_line_under_the_eaves_and_it_dries_slowly() {
    // Frozen: no meltwater.
    let (mut world, climate) = world(-6.0);
    let mut state = WeatherState::default();
    state.note_camera(view(CAMERA));
    run(&mut state, &world, 60);
    assert!(state.meltwater(CAMERA).is_empty());

    // A thaw: a line under each edge the camera is near, wetter with time.
    set(&mut world, climate, "Temperature", Value::Number(6.0));
    run(&mut state, &world, 30);
    let early = state.meltwater(CAMERA);
    assert!(!early.is_empty());
    run(&mut state, &world, 120);
    let decals = state.meltwater(CAMERA);
    assert!(decals.len() > 20, "{} decals", decals.len());
    let most = |decals: &[axcenity_render::Decal]| {
        decals.iter().map(|d| d.opacity).fold(0.0_f32, f32::max)
    };
    assert!(most(&decals) > most(&early));
    for decal in &decals {
        let (scale, _, middle) = decal.transform.to_scale_rotation_translation();
        // On the ground (it's at 0), just outside the roof's edge (5.8),
        // not against the walls (5.0) or out in the yard.
        assert!(middle.y.abs() < 0.05, "{middle}");
        let out = middle.x.abs().max(middle.z.abs());
        assert!((5.8..6.1).contains(&out), "{middle}");
        // Facing up: its box's Z goes down, and it isn't mirrored.
        assert!(decal.transform.z_axis.truncate().normalize().y < -0.99);
        assert!(decal.transform.determinant() > 0.0);
        assert!(scale.x > 1.0 && scale.y < 1.0, "{scale}");
        assert!(decal.opacity <= 0.85 + 1e-4);
    }
    // Both wet ground and slush where snow lies.
    assert!(decals.iter().any(|d| d.only_on_snow));
    assert!(decals.iter().any(|d| !d.only_on_snow));

    // Frozen again: still wet a while, drier, and dry after a quarter hour.
    set(&mut world, climate, "Temperature", Value::Number(-6.0));
    run(&mut state, &world, 120);
    let drying = state.meltwater(CAMERA);
    assert!(!drying.is_empty());
    assert!(most(&drying) < most(&decals));
    run(&mut state, &world, 900);
    assert!(state.meltwater(CAMERA).is_empty());
}

#[test]
fn the_picture_is_soft_at_its_sides_and_ends() {
    // None at the sides and ends, most in the middle.
    for u in [0.0, 0.5, 1.0] {
        assert!(drip_alpha(u, 0.0) < 0.02 && drip_alpha(u, 1.0) < 0.02);
    }
    for v in [0.0, 0.5, 1.0] {
        assert!(drip_alpha(0.0, v) < 0.02 && drip_alpha(1.0, v) < 0.02);
    }
    let middle: f32 = (0..20)
        .map(|i| drip_alpha(0.2 + 0.03 * i as f32, 0.5))
        .sum::<f32>()
        / 20.0;
    assert!(middle > 0.5, "{middle}");
    // Not an even band: the drops' marks vary along it.
    let row: Vec<f32> = (0..64)
        .map(|i| drip_alpha(0.15 + 0.011 * i as f32, 0.5))
        .collect();
    let (low, high) = row
        .iter()
        .fold((1.0_f32, 0.0_f32), |(l, h), &a| (l.min(a), h.max(a)));
    assert!(high - low > 0.15, "{low}..{high}");
}

#[test]
fn wetting_and_drying_take_their_time() {
    assert!((wet_after(0.0, 1.0, WETS_IN) - 1.0).abs() < 1e-5);
    assert!((wet_after(0.0, 1.0, 1.0) - 1.0 / WETS_IN).abs() < 1e-5);
    // No wetter than what drips.
    assert_eq!(wet_after(0.0, 0.3, WETS_IN), 0.3);
    assert!((wet_after(1.0, 0.0, DRIES_IN / 2.0) - 0.5).abs() < 1e-4);
    assert_eq!(wet_after(0.2, 0.0, DRIES_IN), 0.0);
}
