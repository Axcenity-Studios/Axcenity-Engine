//! MM2 in the Animators: an Animator with an intent gets a predicted path
//! from where its MeshPart stands; without one it has none.

use std::path::Path;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, TrajectoryIntent, Value, Vector3, World};

use crate::Animators;

fn walker() -> (World, axcenity_core::InstanceId) {
    let mut world = World::new();
    let part = world.create(ClassName::MeshPart).unwrap();
    world
        .set_property(
            part,
            "Position",
            Value::Vector3(Vector3::new(4.0, 3.0, 0.0)),
        )
        .unwrap();
    let workspace = world.workspace();
    world.set_parent(part, Some(workspace)).unwrap();
    let animator = world.create(ClassName::Animator).unwrap();
    world.set_parent(animator, Some(part)).unwrap();
    (world, animator)
}

#[test]
fn an_intent_gives_a_path_from_where_the_part_stands() {
    let assets = Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("no-project"));
    let (mut world, animator) = walker();
    let mut animators = Animators::new();
    animators.update(&mut world, &assets, 1.0 / 60.0);
    assert_eq!(
        world.animator(animator).and_then(|l| l.trajectory.clone()),
        None
    );

    world.animator_mut(animator).unwrap().intent = Some(TrajectoryIntent {
        velocity: Vector3::new(0.0, 0.0, -3.0),
        facing: Some(0.0),
        from_script: true,
    });
    for _ in 0..180 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    let path = world
        .animator(animator)
        .unwrap()
        .trajectory
        .clone()
        .unwrap();
    assert_eq!(path.points.len(), 4);
    let now = path.points[0];
    assert_eq!(
        (now.position.x, now.position.y, now.position.z),
        (4.0, 3.0, 0.0)
    );
    let last = path.points[3];
    assert!((last.time - 1.0).abs() < 1e-6);
    // Three seconds of the same input: a straight line at its speed.
    assert!((last.position.z + 3.0).abs() < 0.01, "{last:?}");
    assert!((last.position.x - 4.0).abs() < 1e-4 && last.position.y == 3.0);

    world.animator_mut(animator).unwrap().intent = None;
    animators.update(&mut world, &assets, 1.0 / 60.0);
    assert_eq!(world.animator(animator).unwrap().trajectory, None);
}
