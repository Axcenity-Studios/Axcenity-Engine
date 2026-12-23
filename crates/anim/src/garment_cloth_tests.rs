//! Clothing as cloth (`ClothSimulation`): a loose garment on the human base
//! swings off the body where it hangs loose, stays on it where it fits,
//! lags when the body moves and settles back, and goes back to skinning
//! when its ClothSimulation is turned off.

use std::path::Path;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::Vec3;

use crate::Animators;

const BODY: &str = "assets/characters/human/Humanoid.glb";
const PANTS: &str = "assets/characters/human/wardrobe/pants_harem/PantsHarem.glb";

fn assets() -> Assets {
    Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// The human base at `x`, posed at rest by an Animator, wearing harem
/// pants with a ClothSimulation inside. Returns the body, the pants and
/// the ClothSimulation.
fn dressed(world: &mut World, assets: &Assets) -> (InstanceId, InstanceId, InstanceId) {
    assets.model_blocking(BODY).expect("the human base loads");
    assets.model_blocking(PANTS).expect("the pants load");
    let body = world.create(ClassName::MeshPart).unwrap();
    set(world, body, "MeshId", Value::String(BODY.into()));
    set(
        world,
        body,
        "Size",
        Value::Vector3(Vector3::new(2.88, 5.0, 0.69)),
    );
    set(
        world,
        body,
        "Position",
        Value::Vector3(Vector3::new(0.0, 2.5, 0.0)),
    );
    world.set_parent(body, Some(world.workspace())).unwrap();
    let animator = world.create(ClassName::Animator).unwrap();
    world.set_parent(animator, Some(body)).unwrap();
    let pants = world.create(ClassName::MeshPart).unwrap();
    set(world, pants, "MeshId", Value::String(PANTS.into()));
    world.set_parent(pants, Some(body)).unwrap();
    let simulation = world.create(ClassName::ClothSimulation).unwrap();
    world.set_parent(simulation, Some(pants)).unwrap();
    (body, pants, simulation)
}

fn points(world: &World, id: InstanceId) -> Vec<Vec3> {
    world
        .soft_shape(id)
        .expect("simulated")
        .points
        .iter()
        .map(|p| Vec3::new(p.x, p.y, p.z))
        .collect()
}

#[test]
fn loose_cloth_swings_off_the_body_and_what_fits_stays_on_it() {
    let assets = assets();
    let mut world = World::new();
    let (body, pants, simulation) = dressed(&mut world, &assets);
    let mut animators = Animators::new();
    for _ in 0..30 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    assert!(
        animators.poses().contains_key(&pants),
        "the pants follow the body"
    );
    let sim = animators.garments.sim(pants).expect("simulated");
    let free = sim.radius.iter().filter(|&&r| r > 0.0).count();
    let tight = sim.radius.len() - free;
    // Harem pants: loose round the legs, tight at the waist and ankles.
    assert!(
        free > sim.radius.len() / 10,
        "{free} of {} loose",
        sim.radius.len()
    );
    assert!(tight > sim.radius.len() / 20, "{tight} tight");
    let model = assets.model_blocking(PANTS).unwrap();
    let corners: usize = model.primitives.iter().map(|p| p.positions.len()).sum();
    let rest = points(&world, pants);
    assert_eq!(rest.len(), corners);
    assert!(rest.iter().all(|p| p.is_finite()));

    // The body steps a unit sideways at once: the loose cloth lags behind,
    // then settles back on it.
    let moved = |world: &mut World, x: f32| {
        set(
            world,
            body,
            "Position",
            Value::Vector3(Vector3::new(x, 2.5, 0.0)),
        )
    };
    moved(&mut world, 0.4);
    animators.update(&mut world, &assets, 1.0 / 60.0);
    let sim = animators.garments.sim(pants).unwrap();
    // Average x of the particles that may swing `wide` or not at all.
    let mean_x = |wide: fn(f32) -> bool| {
        let xs: Vec<f32> = sim
            .x
            .iter()
            .zip(&sim.radius)
            .filter(|(_, r)| wide(**r))
            .map(|(x, _)| x.x)
            .collect();
        xs.iter().sum::<f32>() / xs.len() as f32
    };
    let lagging = mean_x(|r| r > 0.1);
    let followed = mean_x(|r| r <= 0.0);
    assert!(
        followed - lagging > 0.1,
        "loose cloth lags: {lagging} vs {followed}"
    );
    for _ in 0..120 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    let settled = points(&world, pants);
    let shift: f32 = settled
        .iter()
        .zip(&rest)
        .map(|(now, was)| (*now - *was - Vec3::new(0.4, 0.0, 0.0)).length())
        .fold(0.0, f32::max);
    assert!(shift < 0.6, "settles back where it hung: {shift}");
    assert!(settled.iter().all(|p| p.is_finite()));

    // Off: drawn skinned again.
    set(&mut world, simulation, "Enabled", Value::Bool(false));
    animators.update(&mut world, &assets, 1.0 / 60.0);
    assert!(world.soft_shape(pants).is_none());
}

#[test]
fn no_looseness_leaves_the_garment_on_the_body() {
    let assets = assets();
    let mut world = World::new();
    let (_, pants, simulation) = dressed(&mut world, &assets);
    set(&mut world, simulation, "Looseness", Value::Number(0.0));
    let mut animators = Animators::new();
    for _ in 0..5 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    // Nothing is free, so nothing's written: it's drawn skinned.
    assert!(world.soft_shape(pants).is_none());
}

#[test]
fn a_corner_swings_by_how_far_it_hangs_off_the_body() {
    use crate::body_capsules::Capsule;
    let body = [Capsule {
        bone: "LeftUpperLeg".into(),
        a: Vec3::ZERO,
        b: Vec3::new(0.0, -2.0, 0.0),
        radius: 0.3,
    }];
    let swing = |x: f32| crate::garment_cloth::swing(Vec3::new(x, -1.0, 0.0), &body, 1.0);
    assert_eq!(swing(0.3), 0.0, "on the skin");
    assert_eq!(swing(0.34), 0.0, "close fitting");
    assert!((swing(0.6) - 1.0).abs() < 1e-4, "{}", swing(0.6));
    assert_eq!(swing(10.0), 1.5, "at most");
    assert_eq!(
        crate::garment_cloth::swing(Vec3::X, &[], 1.0),
        0.0,
        "no body"
    );
}

/// What a simulated garment adds to an update (release:
/// `cargo test --release -p axcenity-anim garment_cloth_cost -- --ignored --nocapture`).
#[test]
#[ignore]
fn garment_cloth_cost() {
    let assets = assets();
    let mut world = World::new();
    let (body, _, simulation) = dressed(&mut world, &assets);
    let mut animators = Animators::new();
    let mut time = |world: &mut World, on: bool| {
        set(world, simulation, "Enabled", Value::Bool(on));
        let mut total = std::time::Duration::ZERO;
        for frame in 0..300 {
            let x = (frame as f32 * 0.05).sin();
            set(
                world,
                body,
                "Position",
                Value::Vector3(Vector3::new(x, 2.5, 0.0)),
            );
            let start = std::time::Instant::now();
            animators.update(world, &assets, 1.0 / 60.0);
            if frame >= 60 {
                total += start.elapsed();
            }
        }
        total.as_secs_f64() * 1000.0 / 240.0
    };
    let off = time(&mut world, false);
    let on = time(&mut world, true);
    let off_again = time(&mut world, false);
    eprintln!("update: {off:.3} ms off, {on:.3} ms on, {off_again:.3} ms off again");
}
