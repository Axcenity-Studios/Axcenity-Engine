use super::*;
use crate::EnumItem;

fn world_with_camera() -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let workspace = world.workspace();
    let target = world.create(ClassName::Part).unwrap();
    world.set_parent(target, Some(workspace)).unwrap();
    world
        .set_property(
            target,
            "Position",
            Value::Vector3(Vector3::new(10.0, 2.0, 0.0)),
        )
        .unwrap();
    let camera = world.create(ClassName::Camera).unwrap();
    world.set_parent(camera, Some(workspace)).unwrap();
    (world, camera, target)
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn a_camera_with_no_targets_stays_where_it_is_put() {
    let (mut world, camera, _) = world_with_camera();
    world
        .set_property(
            camera,
            "Position",
            Value::Vector3(Vector3::new(1.0, 2.0, 3.0)),
        )
        .unwrap();
    step(&mut world, Some(1.0));
    assert_eq!(
        vector(&world, camera, "Position"),
        Vector3::new(1.0, 2.0, 3.0)
    );
}

#[test]
fn following_catches_up_by_the_damping_however_the_time_is_split() {
    let (mut world, camera, target) = world_with_camera();
    world
        .set_property(camera, "FollowTarget", Value::Instance(Some(target)))
        .unwrap();
    world
        .set_property(
            camera,
            "FollowOffset",
            Value::Vector3(Vector3::new(0.0, 4.0, 10.0)),
        )
        .unwrap();
    world
        .set_property(camera, "FollowDamping", Value::Number(0.5))
        .unwrap();
    let mut split = world.clone();
    step(&mut world, Some(0.5));
    for _ in 0..10 {
        step(&mut split, Some(0.05));
    }
    let at = vector(&world, camera, "Position");
    // 1 − e⁻¹ of the way from (0, 0, 0) to (10, 6, 10).
    assert!((at.x - 6.3212).abs() < 1e-3, "{at:?}");
    assert!((at.y - 3.7927).abs() < 1e-3, "{at:?}");
    let split_at = vector(&split, camera, "Position");
    assert!((split_at.x - at.x).abs() < 1e-3 && (split_at.z - at.z).abs() < 1e-3);
    // Shown on its own (no time), it's there at once.
    step(&mut world, None);
    assert_eq!(
        vector(&world, camera, "Position"),
        Vector3::new(10.0, 6.0, 10.0)
    );
}

#[test]
fn looking_at_a_target_turns_the_camera_to_face_it_and_keeps_its_roll() {
    let (mut world, camera, target) = world_with_camera();
    world
        .set_property(
            camera,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 0.0, 5.0)),
        )
        .unwrap();
    world
        .set_property(camera, "LookAtTarget", Value::Instance(Some(target)))
        .unwrap();
    step(&mut world, Some(0.1));
    let turned = vector(&world, camera, "Orientation");
    // From the origin to (10, 2, 0): +X is a yaw of -90°.
    assert!((turned.y + 90.0).abs() < 1e-3, "{turned:?}");
    assert!((turned.x - (2.0f32 / 104f32.sqrt()).asin().to_degrees()).abs() < 1e-3);
    assert_eq!(turned.z, 5.0);
    // Straight ahead (-Z) is no turn at all.
    let ahead = orientation_toward(
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, -4.0),
        0.0,
    );
    assert!(ahead.unwrap().y.abs() < 1e-6);
}

#[test]
fn a_shake_is_the_same_at_the_same_time_and_differs_by_seed_and_profile() {
    let (mut world, camera, _) = world_with_camera();
    let rig = |world: &World| Rig::of(world, camera).unwrap();
    assert_eq!(
        rig(&world).shake_at(1.3),
        (Vector3::new(0.0, 0.0, 0.0), Vector3::new(0.0, 0.0, 0.0))
    );
    world
        .set_property(
            camera,
            "ShakeStyle",
            Value::EnumItem(EnumItem {
                enum_name: "CameraShake".to_owned(),
                item: "Handheld".to_owned(),
            }),
        )
        .unwrap();
    let handheld = rig(&world).shake_at(1.3);
    assert_eq!(handheld, rig(&world).shake_at(1.3));
    assert_ne!(handheld, rig(&world).shake_at(1.4));
    // A handheld camera turns by about a degree, not more.
    for t in 0..200 {
        let (moved, turned) = rig(&world).shake_at(t as f64 * 0.05);
        assert!(turned.x.abs() <= 0.71 && turned.y.abs() <= 0.91 && moved.y.abs() <= 0.041);
    }
    world
        .set_property(camera, "ShakeSeed", Value::Number(7.0))
        .unwrap();
    assert_ne!(handheld, rig(&world).shake_at(1.3));
    world
        .set_property(camera, "ShakeAmount", Value::Number(0.0))
        .unwrap();
    assert_eq!(rig(&world).shake_at(1.3).1, Vector3::new(0.0, 0.0, 0.0));
}
