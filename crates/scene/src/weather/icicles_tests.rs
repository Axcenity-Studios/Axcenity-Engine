use super::*;
use crate::particles::Random;
use crate::weather::WeatherState;
use crate::weather::tests::{box_hits, set, view, world_with_weather};
use axcenity_core::{ClassName, InstanceId, Value};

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

/// A state run for a few seconds over the house with snow and `icicles`.
fn run(icicles: f64, climate: Option<f64>) -> (WeatherState, axcenity_core::World) {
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
    set(&mut world, weather, "SnowCover", Value::Number(1.0));
    set(&mut world, weather, "Icicles", Value::Number(icicles));
    set(&mut world, weather, "TransitionTime", Value::Number(0.0));
    if let Some(degrees) = climate {
        let climate = world.create(ClassName::Climate).unwrap();
        world.set_parent(climate, Some(world.lighting())).unwrap();
        set(&mut world, climate, "Temperature", Value::Number(degrees));
    }
    let mut surfaces =
        |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&HOUSE, paths);
    let mut random = Random::default();
    let mut state = WeatherState::default();
    state.note_camera(view(Vec3::new(0.0, 3.0, 14.0)));
    for _ in 0..200 {
        state.update(&world, 0.016, &mut random, &mut surfaces);
    }
    (state, world)
}

#[test]
fn icicles_hang_along_a_roofs_edge_and_nowhere_else() {
    let (state, _) = run(0.7, None);
    let items = state.icicles(Vec3::new(0.0, 3.0, 14.0));
    assert!(items.len() > 40, "{} icicles", items.len());
    for item in &items {
        let (scale, _, middle) = item.transform.to_scale_rotation_translation();
        let root = middle + Vec3::Y * (scale.y * 0.5);
        let tip = middle - Vec3::Y * (scale.y * 0.5);
        // On the roof's edge (found within a few hundredths, then a bit
        // in so the root is in the fascia, and jittered), under its top.
        let out = root.x.abs().max(root.z.abs());
        assert!((out - 5.8).abs() < 0.1, "root {root} isn't at the edge");
        assert!((root.y - (6.3 - ROOT_DOWN)).abs() < 0.01, "root {root}");
        // Clear of the ground, and no longer than the longest.
        assert!(tip.y > 1.0, "tip {tip}");
        assert!(scale.y <= LONGEST * 0.7 + 1e-4, "{scale}");
        assert!(scale.x <= THICKEST + 1e-4 && scale.x >= THINNEST - 1e-4);
    }
    // Some long, most short.
    let lengths: Vec<f32> = items
        .iter()
        .map(|item| item.transform.to_scale_rotation_translation().0.y)
        .collect();
    let long = lengths.iter().filter(|&&l| l > 0.5).count();
    assert!(
        long > 0 && long < lengths.len() / 2,
        "{long} of {}",
        lengths.len()
    );
}

#[test]
fn no_icicles_means_none_drawn_and_a_thaw_makes_them_drip() {
    let (state, _) = run(0.0, None);
    assert!(state.icicles(Vec3::new(0.0, 3.0, 14.0)).is_empty());
    // Frozen: icicles, no drips (no rain falls either).
    let (state, _) = run(0.6, Some(-4.0));
    assert!(!state.icicles(Vec3::new(0.0, 3.0, 14.0)).is_empty());
    assert!(state.drips.is_empty());
    // Thawing: drops fall from the tips.
    let (state, _) = run(0.6, Some(5.0));
    assert!(!state.drips.is_empty());
    for drip in &state.drips {
        assert!(
            drip.position.y < 6.3 && drip.floor <= 0.01,
            "{:?}",
            drip.position
        );
    }
}

#[test]
fn the_icicle_mesh_fits_the_unit_cube_and_closes() {
    let mesh = IcicleMesh::new();
    for p in &mesh.positions {
        assert!(p.iter().all(|v| v.abs() <= 0.5 + 1e-4), "{p:?}");
    }
    assert_eq!(mesh.indices.len() % 3, 0);
    assert!(
        mesh.indices
            .iter()
            .all(|&i| (i as usize) < mesh.positions.len())
    );
    assert_eq!(mesh.normals.len(), mesh.positions.len());
}
