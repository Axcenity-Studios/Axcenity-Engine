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
        free > sim.radius.len() / 25,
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
    // (Its loosest corners may swing 0.16 units, 5.6 cm on this body.)
    assert!(
        followed - lagging > 0.03,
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
fn no_looseness_leaves_the_garment_on_the_body_folding_only() {
    let assets = assets();
    let mut world = World::new();
    let (_, pants, simulation) = dressed(&mut world, &assets);
    set(&mut world, simulation, "Looseness", Value::Number(0.0));
    let mut animators = Animators::new();
    for _ in 0..5 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    // Nothing is free; it still folds, so it's drawn where the folds put
    // it, and at rest that's where the body has it.
    let sim = animators.garments.sim(pants).expect("simulated");
    assert!(sim.radius.iter().all(|&r| r == 0.0));
    let folds = sim.folds.as_ref().expect("it folds");
    assert!(folds.depth.iter().all(|&d| d < 1e-3));
    assert!(world.soft_shape(pants).is_some());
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
    assert_eq!(swing(0.32), 0.0, "close fitting");
    assert!((swing(0.6) - 1.08).abs() < 1e-4, "{}", swing(0.6));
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
    set(&mut world, simulation, "Folds", Value::Number(0.0));
    let unfolded = time(&mut world, true);
    let off_again = time(&mut world, false);
    eprintln!(
        "update: {off:.3} ms off, {on:.3} ms on ({unfolded:.3} ms without folds), {off_again:.3} ms off again"
    );
}

/// Wool trousers on their own skeleton, posed by `pose` (the rest pose
/// with `bend` radians at the left knee), in its file's space (metres),
/// worn on a body 1.8 tall.
fn trousers(assets: &Assets, bend: f32) -> crate::garment_cloth::Worn {
    use crate::body_capsules::Capsule;
    let model = assets
        .model_blocking("assets/characters/human/wardrobe/pants_wool/PantsWool.glb")
        .expect("the trousers load");
    let rig = model.rig.clone().expect("a skeleton");
    let mut pose = rig.rest_pose();
    let knee = rig.bone("LeftLowerLeg").expect("a left knee");
    pose[knee].rotation *= glam::Quat::from_rotation_x(bend);
    let posed = model.pose(&pose).expect("posed");
    crate::garment_cloth::Worn {
        garment: InstanceId::from_bits(1),
        settings: crate::garment_cloth::GarmentSettings {
            enabled: true,
            looseness: 0.5,
            stiffness: 0.8,
            damping: 0.15,
            wind_affected: false,
            folds: 1.0,
        },
        model,
        posed: std::sync::Arc::new(posed),
        place: rig.fit.inverse(),
        body: vec![Capsule {
            bone: "Spine".into(),
            a: Vec3::ZERO,
            b: Vec3::new(0.0, 1.8, 0.0),
            radius: 0.1,
        }],
        skin: None,
        tie: 1.0,
        shape: None,
        on: InstanceId::from_bits(2),
        order: None,
    }
}

/// How deep each particle of `worn` folds, and where it is.
fn folded(worn: &crate::garment_cloth::Worn) -> (Vec<f32>, Vec<Vec3>) {
    let mut sim = crate::garment_cloth::Sim::new(worn).expect("simulated");
    let mut targets = sim.targets(worn);
    let at = targets.clone();
    sim.fold(&mut targets, worn, 1.0 / 60.0);
    let depth = sim.folds.as_ref().expect("it folds").depth.clone();
    for ((folded, was), depth) in targets.iter().zip(&at).zip(&depth) {
        assert!(folded.is_finite());
        // Out from the body, never into it: up to twice its depth.
        assert!(folded.distance(*was) <= depth * 2.0 + 1e-5);
    }
    (depth, at)
}

#[test]
fn cloth_folds_where_the_body_squeezes_it_and_nowhere_else() {
    let assets = assets();
    let (still, _) = folded(&trousers(&assets, 0.0));
    let most_still = still.iter().copied().fold(0.0, f32::max);
    assert!(
        most_still < 1e-3,
        "nothing is squeezed at rest: {most_still}"
    );

    let worn = trousers(&assets, 1.6);
    let (bent, at) = folded(&worn);
    let most = bent.iter().copied().fold(0.0, f32::max);
    // A fold is a few millimetres to a few centimetres deep.
    assert!(
        (0.002..0.05).contains(&most),
        "folds behind the knee: {most}"
    );
    // The deep folds are at the bent knee, not the other leg.
    let rig = worn.model.rig.as_ref().unwrap();
    let bones = worn.posed.bones();
    let head = |name: &str| {
        worn.place
            .transform_point3(bones[rig.bone(name).unwrap()].position)
    };
    let (left, right) = (head("LeftLowerLeg"), head("RightLowerLeg"));
    let deep: Vec<Vec3> = at
        .iter()
        .zip(&bent)
        .filter(|(_, depth)| **depth > most * 0.5)
        .map(|(at, _)| *at)
        .collect();
    assert!(!deep.is_empty());
    for at in &deep {
        assert!(
            at.distance(left) < at.distance(right) && at.distance(left) < 0.25,
            "a deep fold at {at}, the knee at {left}"
        );
    }
}

#[test]
fn no_folds_and_no_looseness_leave_the_garment_skinned() {
    let assets = assets();
    let mut world = World::new();
    let (_, pants, simulation) = dressed(&mut world, &assets);
    set(&mut world, simulation, "Looseness", Value::Number(0.0));
    set(&mut world, simulation, "Folds", Value::Number(0.0));
    let mut animators = Animators::new();
    for _ in 0..5 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    assert!(world.soft_shape(pants).is_none());
}

#[test]
fn a_garment_far_from_the_viewer_is_drawn_skinned() {
    use crate::garment_cloth::{NEAR, near};
    assert!(near(NEAR, false));
    assert!(!near(NEAR + 1.0, false), "starts within NEAR");
    assert!(near(NEAR + 1.0, true), "keeps going a little past it");
    let assets = assets();
    let mut world = World::new();
    let (_, pants, _) = dressed(&mut world, &assets);
    let mut animators = Animators::new();
    animators.set_viewer(Some(Vector3::new(0.0, 2.5, 200.0)), None);
    for _ in 0..5 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    assert!(world.soft_shape(pants).is_none(), "too far to simulate");
    animators.set_viewer(Some(Vector3::new(0.0, 2.5, 10.0)), None);
    animators.update(&mut world, &assets, 1.0 / 60.0);
    assert!(world.soft_shape(pants).is_some(), "near enough");
}

/// The game's default shirt on the human base in `pose` (bone name, turn),
/// in the file's space (metres), with its body capsules.
fn shirt_on_body(assets: &Assets, pose: &[(&str, glam::Quat)]) -> crate::garment_cloth::Worn {
    worn_on_body(assets, SHIRT, &|rig: &axcenity_assets::Rig| {
        let mut bones = rig.rest_pose();
        for (name, turn) in pose {
            if let Some(bone) = rig.bone(name) {
                bones[bone].rotation *= *turn;
            }
        }
        bones
    })
}

const SHIRT: &str =
    "assets/characters/human/wardrobe/male-casualsuit01-shirt/MaleCasualsuit01Shirt.glb";
const JEANS: &str =
    "assets/characters/human/wardrobe/male-casualsuit01-jeans/MaleCasualsuit01Jeans.glb";

/// The garment at `path` on the human base, both posed by `pose`, in the
/// file's space (metres), with the body's capsules and skin.
fn worn_on_body(
    assets: &Assets,
    path: &str,
    pose: &dyn Fn(&axcenity_assets::Rig) -> Vec<axcenity_assets::BoneTransform>,
) -> crate::garment_cloth::Worn {
    let garment = assets.model_blocking(path).expect("the garment loads");
    let body = assets.model_blocking(BODY).expect("the body loads");
    let garment_rig = garment.rig.clone().expect("a skeleton");
    let garment_pose = pose(&garment_rig);
    let mut posed = garment.pose(&garment_pose).expect("posed");
    // Its own corrective shapes, as the Animator leans a worn garment on them.
    crate::correctives::drive_own(&garment, &garment_rig, &garment_pose, &mut posed);
    let body_rig = body.rig.clone().expect("a skeleton");
    let body_pose = pose(&body_rig);
    let places: Vec<Vec3> = body_rig
        .world(&body_pose)
        .iter()
        .map(|m| m.w_axis.truncate())
        .collect();
    let capsules = crate::body_capsules::BodyCapsules::of(&body)
        .expect("capsules")
        .place(&places, glam::Mat4::IDENTITY);
    let body_posed = body.pose(&body_pose).expect("posed");
    let skin = crate::garment_cloth::Skin {
        model: body.clone(),
        posed: std::sync::Arc::new(body_posed),
        place: body_rig.fit.inverse(),
        whole: None,
    };
    crate::garment_cloth::Worn {
        garment: InstanceId::from_bits(1),
        settings: crate::garment_cloth::GarmentSettings {
            enabled: true,
            looseness: 0.5,
            stiffness: 0.8,
            damping: 0.15,
            wind_affected: false,
            folds: 1.0,
        },
        model: garment,
        posed: std::sync::Arc::new(posed),
        place: garment_rig.fit.inverse(),
        body: capsules,
        skin: Some(skin),
        tie: 1.0,
        shape: None,
        on: InstanceId::from_bits(2),
        order: None,
    }
}

/// [`worn_on_body`], on the human base's body as a game draws it with
/// the garment at `path` on: the skin its cover map hides left out, and
/// the whole body for its ties ([`crate::garment_cloth::Skin::whole`]).
fn on_drawn_body(
    assets: &Assets,
    path: &str,
    pose: &dyn Fn(&axcenity_assets::Rig) -> Vec<axcenity_assets::BoneTransform>,
) -> crate::garment_cloth::Worn {
    const PARTS_BODY: &str = "assets/characters/human/HumanParts.glb#AxcenityHuman/Body";
    let body = assets.model_blocking(PARTS_BODY).expect("the body loads");
    let rig = body.rig.clone().expect("a skeleton");
    let mut hiding = axcenity_assets::RegionHiding::regions(String::new(), Vec::new());
    hiding.covers = vec![path.replace(".glb", ".cover.png")];
    let id = assets.hide_regions(PARTS_BODY, &std::sync::Arc::new(hiding));
    let hidden = assets.model_blocking(&id).expect("the covered body loads");
    let mut worn = worn_on_body(assets, path, pose);
    worn.skin = Some(crate::garment_cloth::Skin {
        model: hidden.clone(),
        posed: std::sync::Arc::new(hidden.pose(&pose(&rig)).expect("posed")),
        place: rig.fit.inverse(),
        whole: Some(body),
    });
    worn
}

/// The starter animations' take `name` at `time` seconds, as a pose of
/// `rig`.
fn take_pose(
    name: &str,
    time: f32,
    rig: &axcenity_assets::Rig,
) -> Vec<axcenity_assets::BoneTransform> {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/human/HumanoidAnimations.glb"),
    )
    .unwrap();
    let takes = axcenity_assets::load_takes(&bytes, axcenity_assets::ModelFormat::Gltf).unwrap();
    let take = takes.iter().find(|t| t.name == name).expect("the take");
    let mut pose = rig.rest_pose();
    take.sample(time % take.duration, &take.bind(rig), rig, &mut pose);
    pose
}

/// How far the shirt's cloth ends up from where skinning puts it after a
/// second: (95th percentile, most), metres.
fn shirt_offsets(worn: &crate::garment_cloth::Worn, gravity: f32) -> (f32, f32, usize) {
    let mut sim = crate::garment_cloth::Sim::new(worn).expect("simulated");
    let skinned = sim.targets(worn);
    for _ in 0..60 {
        let mut targets = sim.targets(worn);
        sim.fold(&mut targets, worn, 1.0 / 60.0);
        sim.step(
            &targets,
            worn,
            Vec3::new(0.0, -gravity, 0.0),
            Vec3::ZERO,
            1.0 / 60.0,
        );
    }
    let mut offsets: Vec<f32> = sim
        .x
        .iter()
        .zip(&skinned)
        .map(|(x, t)| x.distance(*t))
        .collect();
    offsets.sort_by(f32::total_cmp);
    let free = sim.radius.iter().filter(|&&r| r > 0.0).count();
    (
        offsets[offsets.len() * 95 / 100],
        offsets[offsets.len() - 1],
        free,
    )
}

/// The game's default shirt fits: hung off the body's own skin (not its
/// capsules, which sit well inside the back and belly), none of it swings
/// or sags, and in a forward lean it only folds, no ridge more than
/// about twice `MOST_FOLD` off the body (Paul, 2026-12-24: in a run the
/// shirt ballooned at the belly and back, its folds lumpy and its collar
/// off the neck). Measured from the capsules alone, 414 of its corners
/// swung and sagged by up to 3.3 cm; its folds stood up to 1.9 cm off.
/// Now 51 of its 4,096 hang loose enough to swing (by its hem), at most
/// 1.1 cm at rest.
#[test]
fn a_fitted_shirt_hangs_off_the_skin_and_only_folds() {
    let assets = assets();
    let lean = [
        ("Spine", glam::Quat::from_rotation_x(0.35)),
        ("Chest", glam::Quat::from_rotation_x(0.2)),
        ("LeftUpperArm", glam::Quat::from_rotation_x(0.6)),
        ("RightUpperArm", glam::Quat::from_rotation_x(-0.6)),
        ("LeftLowerArm", glam::Quat::from_rotation_x(1.2)),
        ("RightLowerArm", glam::Quat::from_rotation_x(1.2)),
    ];
    let rest = shirt_on_body(&assets, &[]);
    let corners = rest
        .model
        .primitives
        .iter()
        .map(|p| p.positions.len())
        .sum::<usize>();
    let (p95, most, free) = shirt_offsets(&rest, 9.81);
    assert!(free * 25 <= corners, "{free} of {corners} corners swing");
    assert!(p95 < 1e-4, "at rest it stays put: {p95}");
    assert!(most < 0.015, "its loosest corners hang a little: {most}");
    let leaning = shirt_on_body(&assets, &lean);
    let (p95, most, _) = shirt_offsets(&leaning, 9.81);
    assert!(p95 > 0.003, "it folds: {p95}");
    assert!(
        most < 0.015,
        "folds no deeper than a centimetre or so: {most}"
    );
}

/// The cloth goes with the body where it can't follow it (Paul's engine
/// check, 2026-12-24: the jeans threw spikes a leg long when the capture
/// set a running pose with no time passing, and stretched back to their
/// old place): with no time passing, after a cut to another pose and after
/// a long frame, every corner is within its swing of where the body has
/// it.
#[test]
fn cloth_goes_with_the_body_where_it_cannot_follow_it() {
    let assets = assets();
    let within = |sim: &crate::garment_cloth::Sim, targets: &[Vec3]| {
        sim.x
            .iter()
            .zip(targets)
            .zip(&sim.radius)
            .map(|((x, t), r)| x.distance(*t) - r)
            .fold(f32::MIN, f32::max)
    };
    let gravity = Vec3::new(0.0, -9.81, 0.0);
    for dt in [0.0, 1.0 / 60.0, 0.5] {
        let rest = worn_on_body(&assets, JEANS, &|rig| rig.rest_pose());
        let mut sim = crate::garment_cloth::Sim::new(&rest).expect("simulated");
        for _ in 0..30 {
            let targets = sim.targets(&rest);
            sim.step(&targets, &rest, gravity, Vec3::ZERO, 1.0 / 60.0);
        }
        // At once the run, a third of a second in, three times over.
        for time in [0.3, 0.45, 0.6] {
            let run = worn_on_body(&assets, JEANS, &|rig| take_pose("Run", time, rig));
            let targets = sim.targets(&run);
            sim.step(&targets, &run, gravity, Vec3::ZERO, dt);
            let out = within(&sim, &targets);
            assert!(out < 1e-4, "{dt} s: a corner {out} past its swing");
        }
    }
}

/// Running folds are rounded ridges, not bumps a corner wide (Paul's
/// engine check, 2026-12-24: the sleeves looked lumpy when running). How
/// far each corner's push off the skin differs from its neighbours'
/// average, against the push: 0.63 when a fold's wave was three edges.
#[test]
fn running_folds_are_rounded_ridges() {
    let assets = assets();
    for path in [SHIRT, JEANS] {
        let first = worn_on_body(&assets, path, &|rig| take_pose("Run", 0.0, rig));
        let mut sim = crate::garment_cloth::Sim::new(&first).expect("simulated");
        let (mut bumps, mut frames) = (0.0f32, 0.0f32);
        for frame in 0..60 {
            let worn = worn_on_body(&assets, path, &|rig| {
                take_pose("Run", frame as f32 / 60.0, rig)
            });
            let skinned = sim.targets(&worn);
            let mut targets = skinned.clone();
            sim.fold(&mut targets, &worn, 1.0 / 60.0);
            sim.step(
                &targets,
                &worn,
                Vec3::new(0.0, -9.81, 0.0),
                Vec3::ZERO,
                1.0 / 60.0,
            );
            if frame < 20 {
                continue;
            }
            let push: Vec<f32> = sim
                .x
                .iter()
                .zip(&skinned)
                .map(|(x, t)| x.distance(*t))
                .collect();
            let mut around = vec![(0.0f32, 0.0f32); push.len()];
            for &[a, b] in sim.side_pairs() {
                let (a, b) = (a as usize, b as usize);
                around[a].0 += push[b];
                around[a].1 += 1.0;
                around[b].0 += push[a];
                around[b].1 += 1.0;
            }
            let bump: f32 = push
                .iter()
                .zip(&around)
                .filter(|(_, (_, count))| *count > 0.0)
                .map(|(p, (sum, count))| (p - sum / count).abs())
                .sum();
            bumps += bump / push.iter().sum::<f32>().max(1e-9);
            frames += 1.0;
        }
        let bumps = bumps / frames;
        assert!(bumps < 0.52, "{path}: folds {bumps} bumpy");
    }
}

/// The default shirt's corners at the back of its upper body (between the
/// shoulder blades, standing as at rest), by where `worn` puts them.
fn upper_back(targets: &[Vec3]) -> Vec<usize> {
    let middle = {
        let mut z: Vec<f32> = targets
            .iter()
            .filter(|t| (1.15..1.45).contains(&t.y))
            .map(|t| t.z)
            .collect();
        z.sort_by(f32::total_cmp);
        z[z.len() / 2]
    };
    (0..targets.len())
        .filter(|&i| {
            let t = targets[i];
            (1.15..1.45).contains(&t.y) && t.z < middle - 0.03 && t.x.abs() < 0.17
        })
        .collect()
}

/// How far each of `points` is from the nearest corner of `worn`'s body.
fn off_skin(worn: &crate::garment_cloth::Worn, points: &[Vec3]) -> Vec<f32> {
    let skin = worn.skin.as_ref().expect("a skin");
    let body: Vec<Vec3> = (0..skin.model.primitives.len())
        .flat_map(|i| skin.posed.primitive(&skin.model, i, 0).positions.clone())
        .map(|p| skin.place.transform_point3(Vec3::from_array(p)))
        .collect();
    points
        .iter()
        .map(|p| {
            body.iter()
                .map(|b| b.distance_squared(*p))
                .fold(f32::INFINITY, f32::min)
                .sqrt()
        })
        .collect()
}

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}

/// Cloth the body's moves stretch is pulled taut over the skin (Paul,
/// 2026-12-24: from the third-person camera the default shirt's back
/// looked lumpy in a sprint and a landing, with a bulge between the
/// shoulder blades). The shirt hangs 2 to 5 cm off the back at rest; in
/// the landing crouch its own skinning stretched its back by a twentieth
/// (a third in places) and left it standing as far off in lumps and a
/// diagonal ridge. Standing as at rest, the cloth goes where its own
/// skinning puts it.
#[test]
fn cloth_far_from_the_viewer_is_left_untied() {
    let assets = assets();
    let mut far = worn_on_body(&assets, SHIRT, &|rig| rig.rest_pose());
    far.tie = crate::garment_cloth::tie_for(40.0);
    assert_eq!(far.tie, 0.0);
    assert_eq!(crate::garment_cloth::tie_for(12.0), 1.0);
    let halfway = crate::garment_cloth::tie_for(20.0);
    assert!(halfway > 0.3 && halfway < 0.7, "{halfway} tied halfway out");
    let mut sim = crate::garment_cloth::Sim::new(&far).expect("simulated");
    let landing = |tie| {
        let mut worn = worn_on_body(&assets, SHIRT, &|rig| take_pose("Land", 0.35, rig));
        worn.tie = tie;
        worn
    };
    let away = landing(0.0);
    assert_eq!(
        sim.targets(&away),
        sim.skinned(&away),
        "a far garment is drawn as skinned"
    );
    let near = landing(1.0);
    sim.tie(&near);
    let moved = sim
        .targets(&near)
        .iter()
        .zip(sim.skinned(&near))
        .map(|(t, s)| t.distance(s))
        .fold(0.0, f32::max);
    assert!(moved > 0.005, "tied once it comes near: moved {moved} m");
}

#[test]
fn stretched_cloth_is_pulled_taut_over_the_skin() {
    let assets = assets();
    let rest = worn_on_body(&assets, SHIRT, &|rig| rig.rest_pose());
    let sim = crate::garment_cloth::Sim::new(&rest).expect("simulated");
    let skinned = sim.skinned(&rest);
    let back = upper_back(&skinned);
    assert!(back.len() > 200, "{} corners on the upper back", back.len());
    let moved = |sim: &crate::garment_cloth::Sim, worn| {
        let mut moved: Vec<f32> = sim
            .targets(worn)
            .iter()
            .zip(sim.skinned(worn))
            .map(|(t, s)| t.distance(s))
            .collect();
        moved.sort_by(f32::total_cmp);
        (moved[moved.len() / 2], moved[moved.len() * 99 / 100])
    };
    let (_, most) = moved(&sim, &rest);
    assert!(
        most < 0.002,
        "at rest the cloth moved {most} m off its skinning"
    );
    let idle = worn_on_body(&assets, SHIRT, &|rig| take_pose("Idle", 0.0, rig));
    let (middle, most) = moved(&sim, &idle);
    eprintln!("idle: moved {middle} m (99th percentile {most} m)");
    assert!(
        middle < 0.002 && most < 0.02,
        "standing, the cloth moved {middle} m, {most} m"
    );
    let landing = worn_on_body(&assets, SHIRT, &|rig| take_pose("Land", 0.35, rig));
    let at = |targets: Vec<Vec3>| back.iter().map(|&i| targets[i]).collect::<Vec<_>>();
    let own = median(off_skin(&landing, &at(sim.skinned(&landing))));
    let taut = off_skin(&landing, &at(sim.targets(&landing)));
    let nearest = taut.iter().copied().fold(f32::INFINITY, f32::min);
    let taut = median(taut);
    eprintln!("landing: the back {own} m off the skin skinned, {taut} m taut, nearest {nearest} m");
    assert!(
        taut < own * 0.85,
        "the back stood {taut} m off the skin, skinned {own} m"
    );
    assert!(nearest > 0.004, "a corner went {nearest} m from the skin");
}

/// What the ties cost on the game's default outfit (shirt and jeans) in
/// a sprint, an update, with and without.
#[test]
#[ignore]
fn ties_cost() {
    let assets = assets();
    let gravity = Vec3::new(0.0, -9.81, 0.0);
    for path in [SHIRT, JEANS] {
        let frames: Vec<_> = (0..60)
            .map(|f| {
                worn_on_body(&assets, path, &|rig| {
                    take_pose("Sprint", f as f32 / 60.0, rig)
                })
            })
            .collect();
        let mut times = Vec::new();
        for tie in [1.0, 0.0] {
            let mut worn = worn_on_body(&assets, path, &|rig| take_pose("Sprint", 0.0, rig));
            worn.tie = tie;
            let start = std::time::Instant::now();
            let _ = crate::garment_cloth::Sim::new(&worn);
            eprintln!("{path}: starting, tie {tie}: {:?}", start.elapsed());
        }
        for tied in [true, false, true, false] {
            let mut sim = crate::garment_cloth::Sim::new(&frames[0]).expect("simulated");
            if !tied {
                sim.untie();
            }
            let start = std::time::Instant::now();
            for round in 0..5 {
                for worn in &frames {
                    let mut t = sim.targets(worn);
                    sim.fold(&mut t, worn, 1.0 / 60.0);
                    sim.step(&t, worn, gravity, Vec3::ZERO, 1.0 / 60.0);
                    let _ = round;
                }
            }
            times.push((tied, start.elapsed().as_secs_f64() * 1000.0 / 300.0));
        }
        eprintln!("{path}: {times:?} ms an update (tied, ms)");
    }
}

/// How many pairs of `worn`'s triangles that share a side face more
/// than about a quarter turn past opposite ways, with its corners at
/// `points` (one per particle): cloth folded over on itself.
fn folded_over(
    sim: &crate::garment_cloth::Sim,
    worn: &crate::garment_cloth::Worn,
    points: &[Vec3],
) -> usize {
    let particle_of = sim.particle_of();
    let mut first = 0;
    let mut faces: std::collections::HashMap<[u32; 2], Vec<Vec3>> =
        std::collections::HashMap::new();
    for primitive in &worn.model.primitives {
        for triangle in primitive.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| particle_of[first + triangle[k] as usize]);
            let [pa, pb, pc] = [a, b, c].map(|p| points[p as usize]);
            let Some(normal) = (pb - pa).cross(pc - pa).try_normalize() else {
                continue;
            };
            for (x, y) in [(a, b), (b, c), (c, a)] {
                faces.entry([x.min(y), x.max(y)]).or_default().push(normal);
            }
        }
        first += primitive.positions.len();
    }
    faces
        .values()
        .filter(|normals| normals.len() == 2 && normals[0].dot(normals[1]) < -0.2)
        .count()
}

/// Where its own skinning squeezes a garment, it folds over on itself:
/// in the jog, as the left arm swings back, the default shirt folded
/// into sharp flaps behind the armpit (Paul, 2026-12-24, "the left rear
/// shoulder seam still pinches"). The squeezed cloth is smoothed.
#[test]
fn squeezed_cloth_is_smoothed_where_it_would_fold_over_itself() {
    let assets = assets();
    for (take, time) in [("Run", 1.0 / 6.0), ("Run", 0.25), ("Sprint", 0.4)] {
        // On the body as the game draws it, the skin under the shirt
        // hidden: the smoothing keeps cloth off the skin that is drawn.
        let worn = on_drawn_body(&assets, SHIRT, &|rig| take_pose(take, time, rig));
        let mut sim = crate::garment_cloth::Sim::new(&worn).expect("simulated");
        sim.tie(&worn);
        let skinned = folded_over(&sim, &worn, &sim.skinned(&worn));
        let placed = folded_over(&sim, &worn, &sim.targets(&worn));
        // Tied without smoothing, 142 of the jog's sides were folded over
        // (107 skinned alone); smoothed, 60.
        assert!(
            placed * 4 < skinned * 3,
            "{take} at {time} s: {placed} sides folded over, {skinned} as skinned"
        );
    }
}

/// The engine draws the body without the skin its clothes cover
/// (`Assets::hide_regions`), so the ties find the skin under the cloth on
/// the same body whole (`Skin::whole`). Tied to the drawn body alone, the
/// shirt found almost none of the skin under it and was left as its
/// skinning put it (the engine film of 2026-12-24 showed no change).
#[test]
fn cloth_is_tied_to_the_skin_its_body_hides_under_it() {
    let assets = assets();
    // The body as a game's character wears it (the human base's own).
    const PARTS_BODY: &str = "assets/characters/human/HumanParts.glb#AxcenityHuman/Body";
    let body = assets.model_blocking(PARTS_BODY).expect("the body loads");
    let rig = body.rig.clone().expect("a skeleton");
    let mut hiding = axcenity_assets::RegionHiding::regions(String::new(), Vec::new());
    hiding.covers = [SHIRT, JEANS]
        .map(|path| path.replace(".glb", ".cover.png"))
        .to_vec();
    let id = assets.hide_regions(PARTS_BODY, &std::sync::Arc::new(hiding));
    let hidden = assets.model_blocking(&id).expect("the covered body loads");
    let drawn = |a: usize| hidden.primitives[a].indices.len();
    assert!(
        drawn(0) < body.primitives[0].indices.len() * 9 / 10,
        "the clothes hide the skin under them: {} of {} left",
        drawn(0),
        body.primitives[0].indices.len()
    );
    let on_drawn_body =
        |pose: &dyn Fn(&axcenity_assets::Rig) -> Vec<axcenity_assets::BoneTransform>,
         whole: bool| {
            let mut worn = worn_on_body(&assets, SHIRT, pose);
            worn.skin = Some(crate::garment_cloth::Skin {
                model: hidden.clone(),
                posed: std::sync::Arc::new(hidden.pose(&pose(&rig)).expect("posed")),
                place: rig.fit.inverse(),
                whole: whole.then(|| body.clone()),
            });
            worn
        };
    let landing_on = |whole: bool| {
        let rest = on_drawn_body(&|rig| rig.rest_pose(), whole);
        let sim = crate::garment_cloth::Sim::new(&rest).expect("simulated");
        let back = upper_back(&sim.skinned(&rest));
        let landing = on_drawn_body(&|rig| take_pose("Land", 0.35, rig), whole);
        let at = |targets: Vec<Vec3>| back.iter().map(|&i| targets[i]).collect::<Vec<_>>();
        let own = median(off_skin(&landing, &at(sim.skinned(&landing))));
        let taut = median(off_skin(&landing, &at(sim.targets(&landing))));
        (own, taut)
    };
    let (own, taut) = landing_on(true);
    eprintln!("hidden body, tied whole: the back {own} m off the skin skinned, {taut} m taut");
    assert!(
        taut < own * 0.85,
        "the back stood {taut} m off the skin, skinned {own} m"
    );
    let (own, untied) = landing_on(false);
    eprintln!("hidden body, tied to what's drawn: {own} m skinned, {untied} m");
    assert!(
        untied > taut,
        "the drawn body alone ties less: {untied} m against {taut} m"
    );
}

/// Where the body squeezes cloth, the garment's skinning and its folds
/// turn some of it inside out: in the landing, the default shirt's side
/// under the arm stood off in a jagged flap, and the jeans' fly in a
/// flap at the crotch (Paul, 2026-12-25). Those corners are smoothed
/// toward their neighbours until they face out again: 86 of the shirt's
/// sides folded over 15 hundredths of a second into the landing, 25
/// after; the jeans', 118 and 30.
#[test]
fn cloth_turned_inside_out_is_smoothed_flat() {
    let assets = assets();
    for path in [SHIRT, JEANS] {
        for (take, time) in [("Land", 0.15), ("Land", 0.35), ("Run", 1.0 / 6.0)] {
            let worn = worn_on_body(&assets, path, &|rig| take_pose(take, time, rig));
            let mut sim = crate::garment_cloth::Sim::new(&worn).expect("simulated");
            sim.tie(&worn);
            let mut targets = sim.targets(&worn);
            sim.fold(&mut targets, &worn, 1.0 / 60.0);
            let tangled = folded_over(&sim, &worn, &targets);
            sim.untangle(&mut targets, &worn);
            let smoothed = folded_over(&sim, &worn, &targets);
            assert!(targets.iter().all(|p| p.is_finite()));
            assert!(
                smoothed * 2 < tangled,
                "{take} at {time} s: {smoothed} sides folded over, {tangled} before"
            );
        }
    }
}

/// The default shirt's back is pulled taut, its folds flattened, as the
/// chest bends forward (`back_bent.py`'s `Corrective_Back_Bent`): in a
/// landing its modelled folds stayed, and one showed as a diagonal crease
/// from the right shoulder blade (Paul, 2026-12-25). Tied to the skin as it
/// is near the viewer, the cloth takes the shape too: the ties move by it,
/// before the pull taut, and read the stretch without it.
#[test]
fn a_bent_back_pulls_the_shirts_folds_flat() {
    let assets = assets();
    let idle = worn_on_body(&assets, SHIRT, &|rig| take_pose("Idle", 0.0, rig));
    let sim = crate::garment_cloth::Sim::new(&idle).expect("simulated");
    let shirt = assets.model_blocking(SHIRT).expect("the shirt loads");
    let shape = shirt
        .morph_targets
        .iter()
        .position(|target| target.name == "Corrective_Back_Bent")
        .expect("the shirt's own shape");
    assert_eq!(
        idle.posed.morph_weights()[shape],
        0.0,
        "standing, it isn't on"
    );
    // Each particle's neighbours.
    let particle_of = sim.particle_of();
    let count = particle_of.iter().max().map_or(0, |&p| p as usize + 1);
    let mut around = vec![Vec::new(); count];
    let mut first = 0;
    for primitive in &shirt.primitives {
        for triangle in primitive.indices.chunks_exact(3) {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let pa = particle_of[first + triangle[a] as usize] as usize;
                let pb = particle_of[first + triangle[b] as usize] as usize;
                if pa != pb && !around[pa].contains(&pb) {
                    around[pa].push(pb);
                    around[pb].push(pa);
                }
            }
        }
        first += primitive.positions.len();
    }
    let back = upper_back(&sim.skinned(&idle));
    // Each particle's normal as the triangles round it face at `points`.
    let faces = |points: &[Vec3]| {
        let mut normals = vec![Vec3::ZERO; count];
        let mut first = 0;
        for primitive in &shirt.primitives {
            for triangle in primitive.indices.chunks_exact(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|k| particle_of[first + triangle[k] as usize] as usize);
                let face = (points[b] - points[a]).cross(points[c] - points[a]);
                for k in [a, b, c] {
                    normals[k] += face;
                }
            }
            first += primitive.positions.len();
        }
        normals
            .iter()
            .map(|n| n.normalize_or_zero())
            .collect::<Vec<_>>()
    };
    // How far the back's normals, as the scene draws them, turn from their
    // neighbours', in degrees: how sharply its folds catch the light. The
    // scene draws each corner with the normal skinning gives it (the
    // shirt's own, with its shapes'), turned as far as the cloth round it
    // turned from where skinning put it (`scene` `garment_cloth::mesh`).
    let folds = |worn: &crate::garment_cloth::Worn, targets: &[Vec3]| {
        let mut own = vec![Vec3::ZERO; count];
        let turn = glam::Mat3::from_mat4(worn.place).inverse().transpose();
        let mut first = 0;
        for (index, primitive) in shirt.primitives.iter().enumerate() {
            let posed = worn.posed.primitive(&worn.model, index, 0);
            for (corner, normal) in posed.normals.iter().enumerate() {
                let particle = particle_of[first + corner] as usize;
                own[particle] = turn * Vec3::from_array(*normal);
            }
            first += primitive.positions.len();
        }
        let (skinned, simulated) = (faces(&sim.skinned(worn)), faces(targets));
        let drawn: Vec<Vec3> = (0..count)
            .map(|i| {
                glam::Quat::from_rotation_arc(skinned[i], simulated[i]) * own[i].normalize_or_zero()
            })
            .collect();
        // At the scale of a fold, not of a corner: the normals averaged with
        // their neighbours twice, against the same averaged twelve times.
        let averaged = |normals: &[Vec3], rounds: usize| {
            let mut out = normals.to_vec();
            for _ in 0..rounds {
                out = (0..count)
                    .map(|i| {
                        (out[i] + around[i].iter().map(|&j| out[j]).sum::<Vec3>())
                            .normalize_or_zero()
                    })
                    .collect();
            }
            out
        };
        let (fold, cloth) = (averaged(&drawn, 2), averaged(&drawn, 12));
        let turns: Vec<f32> = back
            .iter()
            .map(|&i| fold[i].angle_between(cloth[i]).to_degrees())
            .collect();
        turns.iter().sum::<f32>() / turns.len() as f32
    };
    let landing = worn_on_body(&assets, SHIRT, &|rig| take_pose("Land", 0.35, rig));
    assert!(
        landing.posed.morph_weights()[shape] > 0.95,
        "in the landing it is on"
    );
    let mut plain = worn_on_body(&assets, SHIRT, &|rig| take_pose("Land", 0.35, rig));
    let mut weights = plain.posed.morph_weights().to_vec();
    weights[shape] = 0.0;
    std::sync::Arc::make_mut(&mut plain.posed).set_morph_weights(&weights);
    for tied in [false, true] {
        let of = |worn| {
            if tied {
                sim.targets(worn)
            } else {
                sim.skinned(worn)
            }
        };
        let what = if tied { "tied" } else { "skinned" };
        let (with, without) = (folds(&landing, &of(&landing)), folds(&plain, &of(&plain)));
        eprintln!(
            "{what}: the back's corners turn {with:.2}° from their neighbours with the shape, {without:.2}° without"
        );
        assert!(
            with < without * 0.9,
            "{what}: {with}° with the shape, {without}° without"
        );
    }
}

/// `path` worn on the human base at rest, both shaped by the body sliders
/// `shape` (as the Animator shapes a body and the clothes it wears), with
/// the body's capsules and skin.
fn worn_shaped(assets: &Assets, path: &str, shape: crate::BodyShape) -> crate::garment_cloth::Worn {
    let shaped = |model: &axcenity_assets::Model| {
        let rig = model.rig.clone().expect("a skeleton");
        let mut pose = rig.rest_pose();
        let scales = shape.apply(&rig, &mut pose);
        (model.pose_shaped(&pose, &scales).expect("posed"), pose)
    };
    let mut worn = worn_on_body(assets, path, &|rig| rig.rest_pose());
    let (posed, _) = shaped(&worn.model);
    worn.posed = std::sync::Arc::new(posed);
    let skin = worn.skin.as_mut().expect("a skin");
    let (body_posed, body_pose) = shaped(&skin.model);
    skin.posed = std::sync::Arc::new(body_posed);
    let rig = skin.model.rig.clone().expect("a skeleton");
    let places: Vec<Vec3> = rig
        .world(&body_pose)
        .iter()
        .map(|m| m.w_axis.truncate())
        .collect();
    worn.body = crate::body_capsules::BodyCapsules::of(&skin.model)
        .expect("capsules")
        .place(&places, glam::Mat4::IDENTITY);
    worn.shape = Some(shape);
    worn
}

/// On a body its sliders make short (`BodyHeight` 0.82, `LegLength`
/// 0.85: the thighs and shins 0.7 as long), trousers standing at rest stay
/// where their skinning puts them. Measured at the file's own rest, the
/// whole of each leg read as squeezed by a third, the ties smoothed it and
/// pulled it into the hips and thighs, and the skin showed through in
/// holes a hand wide (Paul, 2026-12-29).
#[test]
fn trousers_on_short_legs_stay_off_the_skin() {
    let assets = assets();
    const WOOL: &str = "assets/characters/human/wardrobe/pants_wool/PantsWool.glb";
    let short = crate::BodyShape::from_values(|name| match name {
        "BodyHeight" => Some(0.82),
        "LegLength" => Some(0.85),
        _ => None,
    });
    let moved = |worn: &crate::garment_cloth::Worn| {
        let mut sim = crate::garment_cloth::Sim::new(worn).expect("simulated");
        sim.tie(worn);
        let mut moved: Vec<f32> = sim
            .targets(worn)
            .iter()
            .zip(sim.skinned(worn))
            .map(|(t, s)| t.distance(s))
            .collect();
        moved.sort_by(f32::total_cmp);
        moved[moved.len() * 99 / 100]
    };
    let shaped = worn_shaped(&assets, WOOL, short);
    let most = moved(&shaped);
    assert!(
        most < 0.001,
        "99% of corners within {most} m of their skinning"
    );
    // Measured on the unshaped body, as before, they were pulled far in.
    let mut unshaped = shaped;
    unshaped.shape = None;
    let was = moved(&unshaped);
    assert!(was > 0.01, "measured at the file's rest: {was} m");
}

const TSHIRT: &str =
    "assets/characters/human/wardrobe/male-casualsuit06-tshirt/MaleCasualsuit06Tshirt.glb";

/// A T-shirt over jeans on the human base, walking for two seconds at 60
/// updates a second, stepped as the Animator steps a character's
/// garments, with or without their wearing order. Returns, over the last
/// second and a half: the most T-shirt corners inside the jeans' cloth
/// (by more than a millimetre) in an update, how deep the deepest lies
/// (metres), how many corners are kept out, and the mean time of a step
/// (milliseconds).
fn walk_layered(assets: &Assets, ordered: bool) -> (usize, f32, usize, f64) {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/human/HumanoidAnimations.glb"),
    )
    .unwrap();
    let takes = axcenity_assets::load_takes(&bytes, axcenity_assets::ModelFormat::Gltf).unwrap();
    let walk = takes.iter().find(|t| t.name == "Walk").expect("the walk");
    let mut world = World::new();
    let body = world.create(ClassName::MeshPart).unwrap();
    let shirt = world.create(ClassName::MeshPart).unwrap();
    let jeans = world.create(ClassName::MeshPart).unwrap();
    let mut garments = crate::garment_cloth::Garments::default();
    let (mut most, mut deepest, mut kept, mut spent) = (0, 0.0f32, 0, 0.0);
    const FRAMES: usize = 120;
    for frame in 0..FRAMES {
        let time = frame as f32 / 60.0;
        let pose = |rig: &axcenity_assets::Rig| {
            let mut pose = rig.rest_pose();
            walk.sample(time % walk.duration, &walk.bind(rig), rig, &mut pose);
            pose
        };
        let mut worn = Vec::new();
        for (path, garment, order) in [(TSHIRT, shirt, 13.0), (JEANS, jeans, 12.0)] {
            let mut on = worn_on_body(assets, path, &pose);
            on.garment = garment;
            on.on = body;
            on.order = ordered.then_some(order);
            worn.push(on);
        }
        let start = std::time::Instant::now();
        garments.step(&mut world, worn, 1.0 / 60.0);
        if frame < 30 {
            continue;
        }
        spent += start.elapsed().as_secs_f64() * 1000.0;
        let under = garments.sim(jeans).expect("the jeans").layer();
        let over = garments.sim(shirt).expect("the T-shirt");
        let inside = crate::garment_layers::inside(&over.x, &[&under], 0.03);
        most = most.max(inside.iter().filter(|&&d| d > 0.001).count());
        deepest = inside.iter().copied().fold(deepest, f32::max);
        kept = over.kept_out();
    }
    (most, deepest, kept, spent / (FRAMES - 30) as f64)
}

/// A T-shirt worn over jeans stays outside the jeans' cloth as the body
/// walks. Each garment's cloth moved on its own, and the jeans' waist
/// came through the T-shirt's back hem in every stride (Paul, 2026-12-29).
#[test]
fn a_top_stays_outside_the_trousers_under_it() {
    let assets = assets();
    let (most, deepest, kept, _) = walk_layered(&assets, true);
    let (was, was_deepest, _, _) = walk_layered(&assets, false);
    eprintln!(
        "T-shirt corners inside the jeans: {most} (deepest {deepest} m, {kept} kept out), unordered {was} ({was_deepest} m)"
    );
    // Measured 88 corners inside, as deep as 3 cm, without the order; 16,
    // at most 9 mm deep, with it (where the T-shirt's file sits inside
    // the jeans at the hips).
    assert!(
        was >= 60,
        "without a wearing order the jeans come through: {was}"
    );
    assert!(kept > 300, "corners near the jeans are kept out: {kept}");
    assert!(most <= 25, "{most} corners inside the jeans");
    assert!(deepest < 0.015, "{deepest} m inside the jeans");
}

/// The time a step of a T-shirt over jeans takes, with and without
/// keeping one outside the other.
#[test]
#[ignore]
fn layered_cloth_cost() {
    let assets = assets();
    let (_, _, _, before) = walk_layered(&assets, false);
    let (_, _, _, after) = walk_layered(&assets, true);
    eprintln!("a step of both garments: {before:.3} ms on their own, {after:.3} ms kept apart");
}

/// A fold or the cloth's swing never takes a tied corner nearer the skin
/// than 4 mm, nor nearer than its target lay if that was nearer (a
/// garment's own file that close, or inside, is left as it was), and
/// leaves a corner that has slid far along the skin alone. Where the body
/// squeezed a T-shirt's sleeve in a stride the folds pushed it along its
/// own normals, which pointed into the arm there, up to 8 mm into it, and
/// the arm showed through in specks (2026-12-29).
#[test]
fn folds_never_take_cloth_into_the_skin() {
    use crate::garment_cloth::SkinFloor;
    let out = Vec3::Y;
    // On the skin at the origin: 2 cm off, 1 mm off, 3 mm inside, and 2 cm
    // off but 5 cm along the skin from its tie.
    let targets = [
        Vec3::new(0.0, 0.02, 0.0),
        Vec3::new(0.0, 0.001, 0.0),
        Vec3::new(0.0, -0.003, 0.0),
        Vec3::new(0.05, 0.02, 0.0),
    ];
    let under: Vec<_> = (0..4).map(|i| (i as u32, Vec3::ZERO, out)).collect();
    let mut floor = SkinFloor::default();
    floor.set(&targets, &under, 1.0);
    // Each pushed 2.5 cm in toward the body.
    let mut points: Vec<Vec3> = targets.iter().map(|t| *t - out * 0.025).collect();
    let mut previous = points.clone();
    floor.keep_off(&mut points, Some(&mut previous));
    let height: Vec<f32> = points.iter().map(|p| p.y).collect();
    assert!((height[0] - 0.004).abs() < 1e-6, "{height:?}");
    assert!((height[1] - 0.001).abs() < 1e-6, "{height:?}");
    assert!((height[2] + 0.003).abs() < 1e-6, "{height:?}");
    assert!((height[3] + 0.005).abs() < 1e-6, "{height:?}");
    // Moved with it, the last place adds no speed.
    for (point, was) in points.iter().zip(&previous) {
        assert!(point.distance(*was) < 1e-6);
    }
}

const SWEATER: &str = "assets/characters/human/wardrobe/sweater_fisherman/SweaterFisherman.glb";

/// How near a drawn triangle of the skin a point must be to be measured
/// against it (metres).
const SKIN_REACH: f32 = 0.01;

/// How many of `points` lie inside the posed body of `worn`, or less than
/// `within` (metres) off its skin: each against the nearest of the body's
/// triangles, inside where it is behind that triangle's face. Only points
/// within [`SKIN_REACH`] of a drawn triangle count: farther, the skin
/// under them is hidden and nothing of it can show, and measured against
/// a far triangle a point read as inside it.
fn on_or_in_the_skin(worn: &crate::garment_cloth::Worn, points: &[Vec3], within: f32) -> usize {
    let skin = worn.skin.as_ref().expect("the skin");
    const CELL: f32 = 0.03;
    let cell = |p: Vec3| (p / CELL).floor().as_ivec3();
    let mut triangles: Vec<([Vec3; 3], Vec3)> = Vec::new();
    let mut cells: std::collections::HashMap<glam::IVec3, Vec<usize>> = Default::default();
    for index in 0..skin.model.primitives.len() {
        let posed = skin.posed.primitive(&skin.model, index, 0);
        let at: Vec<Vec3> = posed
            .positions
            .iter()
            .map(|p| skin.place.transform_point3(Vec3::from_array(*p)))
            .collect();
        for corners in skin.model.primitives[index].indices.chunks_exact(3) {
            let triangle = [0, 1, 2].map(|k| at[corners[k] as usize]);
            let out = corners
                .iter()
                .map(|&k| {
                    skin.place
                        .transform_vector3(Vec3::from_array(posed.normals[k as usize]))
                })
                .sum::<Vec3>();
            cells
                .entry(cell((triangle[0] + triangle[1] + triangle[2]) / 3.0))
                .or_default()
                .push(triangles.len());
            triangles.push((triangle, out));
        }
    }
    points
        .iter()
        .filter(|&&point| {
            let at = cell(point);
            let mut nearest = (f32::INFINITY, 0.0f32);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let around = at + glam::IVec3::new(dx, dy, dz);
                        for &t in cells.get(&around).into_iter().flatten() {
                            let ([a, b, c], out) = triangles[t];
                            let share = crate::garment_cloth::closest_on_triangle(point, a, b, c);
                            let on = a * share.x + b * share.y + c * share.z;
                            let distance = on.distance(point);
                            if distance < nearest.0 {
                                nearest = (distance, (point - on).dot(out));
                            }
                        }
                    }
                }
            }
            nearest.0 < SKIN_REACH && (nearest.1 < 0.0 || nearest.0 < within)
        })
        .count()
}

/// Where the elbow bends a sleeve, its skinning squeezes the cloth inside
/// the bend, and the smoothing that keeps it from folding over itself
/// ([`squeezed_cloth_is_smoothed_where_it_would_fold_over_itself`])
/// rounds it in toward the forearm, which is round there too. A fisherman
/// sweater's sleeve went from 7 mm off the forearm to 1, and in a run the
/// forearm showed through it in specks (2026-12-30).
#[test]
fn a_sleeve_bent_at_the_elbow_stays_off_the_forearm() {
    let assets = assets();
    let body = assets.model_blocking(BODY).expect("the body loads");
    let rig = body.rig.clone().expect("a skeleton");
    let bone = |name: &str| {
        rig.bones
            .iter()
            .position(|bone| bone.name.ends_with(name))
            .expect("the bone")
    };
    let arms = [
        (bone("LeftLowerArm"), bone("LeftHand")),
        (bone("RightLowerArm"), bone("RightHand")),
    ];
    let (mut skinned, mut placed) = (0, 0);
    for step in 0..14 {
        let time = step as f32 / 20.0;
        let pose = take_pose("Run", time, &rig);
        let places: Vec<Vec3> = rig
            .world(&pose)
            .iter()
            .map(|m| m.w_axis.truncate())
            .collect();
        // The sleeve's corners round either forearm.
        let on_forearms = |points: Vec<Vec3>| -> Vec<Vec3> {
            points
                .into_iter()
                .filter(|&p| {
                    arms.iter().any(|&(elbow, wrist)| {
                        let (a, b) = (places[elbow], places[wrist]);
                        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                        t > 0.0 && t < 0.6 && p.distance(a + (b - a) * t) < 0.07
                    })
                })
                .collect()
        };
        // Its cover map hides the skin well inside the sleeve (since PR
        // 2147), so what is measured is the cloth near the drawn skin: by
        // the cuff and inside the elbow.
        let worn = on_drawn_body(&assets, SWEATER, &|rig| take_pose("Run", time, rig));
        let mut sim = crate::garment_cloth::Sim::new(&worn).expect("simulated");
        sim.tie(&worn);
        skinned += on_or_in_the_skin(&worn, &on_forearms(sim.skinned(&worn)), 0.002);
        placed += on_or_in_the_skin(&worn, &on_forearms(sim.targets(&worn)), 0.002);
    }
    // Smoothed in, 345 corners (104 as skinned); kept off, 93. With the
    // skin inside the sleeve hidden (2026-12-30), 86 (106 as skinned).
    assert!(
        placed <= skinned,
        "{placed} corners in or within 2 mm of the skin, {skinned} as skinned"
    );
}

/// `dressed`, standing at `x` along the X axis.
fn dressed_at(world: &mut World, assets: &Assets, x: f32) -> InstanceId {
    let (body, pants, _) = dressed(world, assets);
    set(
        world,
        body,
        "Position",
        Value::Vector3(Vector3::new(x, 2.5, 0.0)),
    );
    pants
}

/// The most any corner of `a` is from the same corner of `b`.
fn farthest_apart(a: &[Vec3], b: &[Vec3]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f32::max)
}

#[test]
fn a_garment_back_in_reach_keeps_its_cloth_and_starts_again_where_the_body_is() {
    // Walking away from a character and back made its clothes' cloth
    // again, 30 to 45 ms each on the frame (the owner's forest,
    // 2026-12-31): it's kept, and starts where a new one would.
    let assets = assets();
    let near = Some(Vector3::new(0.0, 2.5, 10.0));
    let far = Some(Vector3::new(0.0, 2.5, 200.0));
    let mut world = World::new();
    let pants = dressed_at(&mut world, &assets, 0.0);
    let mut animators = Animators::new();
    animators.set_viewer(near, None);
    for _ in 0..20 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    assert_eq!(animators.garments.made(), (1, 0));
    animators.set_viewer(far, None);
    for _ in 0..20 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    assert!(world.soft_shape(pants).is_none(), "skinned while far");
    animators.set_viewer(near, None);
    animators.update(&mut world, &assets, 1.0 / 60.0);
    let back = points(&world, pants);
    assert_eq!(animators.garments.made(), (1, 0), "kept, not made again");
    // A renderer that never saw it before, at the same update.
    let mut fresh_world = World::new();
    let fresh_pants = dressed_at(&mut fresh_world, &assets, 0.0);
    let mut fresh = Animators::new();
    fresh.set_viewer(far, None);
    for _ in 0..40 {
        fresh.update(&mut fresh_world, &assets, 1.0 / 60.0);
    }
    fresh.set_viewer(near, None);
    fresh.update(&mut fresh_world, &assets, 1.0 / 60.0);
    let apart = farthest_apart(&back, &points(&fresh_world, fresh_pants));
    assert!(apart < 1e-3, "starts as new cloth would: {apart} apart");
}

#[test]
fn cloth_made_off_the_frame_starts_as_on_the_frame_and_many_at_once_wait_on_none() {
    // Four characters coming in reach together: each one's cloth is made
    // on a thread of its own, two at a time, the update that wants them
    // makes none, and
    // each is drawn skinned until its cloth is made, then starts as cloth
    // made on the frame that update would (no jump or drop).
    let assets = assets();
    let far = Some(Vector3::new(6.0, 2.5, 200.0));
    let near = Some(Vector3::new(6.0, 2.5, 12.0));
    let mut world = World::new();
    let garments: Vec<InstanceId> = (0..4)
        .map(|i| dressed_at(&mut world, &assets, i as f32 * 4.0))
        .collect();
    let mut animators = Animators::new();
    animators.set_cloth_made_in_background(true);
    animators.set_viewer(far, None);
    for _ in 0..5 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    animators.set_viewer(near, None);
    let started = std::time::Instant::now();
    animators.update(&mut world, &assets, 1.0 / 60.0);
    println!("the update they came in reach: {:?}", started.elapsed());
    assert_eq!(
        animators.garments.made(),
        (2, 2),
        "two made off the frame at a time"
    );
    assert!(garments.iter().all(|&g| world.soft_shape(g).is_none()));
    // How many updates after that each one's cloth came in, and its
    // corners then.
    let mut first: Vec<Option<(usize, Vec<Vec3>)>> = vec![None; garments.len()];
    for late in 1..2000 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
        for (i, &garment) in garments.iter().enumerate() {
            if first[i].is_none() && world.soft_shape(garment).is_some() {
                first[i] = Some((late, points(&world, garment)));
            }
        }
        if first.iter().all(Option::is_some) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(animators.garments.made(), (4, 0), "made once each");
    for (i, made) in first.into_iter().enumerate() {
        let (late, corners) = made.expect("its cloth came in");
        // The same character with its cloth made on the frame, coming in
        // reach on the update this one's cloth came in.
        let mut on_frame_world = World::new();
        let on_frame_pants = dressed_at(&mut on_frame_world, &assets, i as f32 * 4.0);
        let mut on_frame = Animators::new();
        on_frame.set_viewer(far, None);
        for _ in 0..5 + late {
            on_frame.update(&mut on_frame_world, &assets, 1.0 / 60.0);
        }
        on_frame.set_viewer(near, None);
        on_frame.update(&mut on_frame_world, &assets, 1.0 / 60.0);
        let apart = farthest_apart(&corners, &points(&on_frame_world, on_frame_pants));
        println!("character {i}: cloth {late} updates late, {apart} from cloth made on the frame");
        assert!(apart < 2e-3, "character {i}: {apart} apart");
    }
}
