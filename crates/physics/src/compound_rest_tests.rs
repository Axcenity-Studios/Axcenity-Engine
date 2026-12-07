//! E4 (weapons POC L-POC-3): a MeshPart colliding as several `_COL`
//! pieces comes to rest on the ground.

use axcenity_assets::{Assets, Model, ModelMaterial, Primitive};
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::Physics;

/// The corners of the box from `min` to `max`.
fn box_corners(min: [f32; 3], max: [f32; 3]) -> Vec<[f32; 3]> {
    (0..8)
        .map(|i| {
            let pick = |axis: usize| {
                if i & (1 << axis) == 0 {
                    min[axis]
                } else {
                    max[axis]
                }
            };
            [pick(0), pick(1), pick(2)]
        })
        .collect()
}

/// A pistol-like model filling its box: a slide along the top and a grip
/// below its back, as two collision pieces.
fn pistol() -> Model {
    let corners = box_corners([-0.5; 3], [0.5; 3]);
    let primitive = Primitive::new(
        corners,
        vec![[0.0, 1.0, 0.0]; 8],
        Vec::new(),
        vec![
            0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4,
            6, 1, 3, 5, 3, 7, 5,
        ],
        ModelMaterial::default(),
    );
    let mut model = Model::from_primitives(vec![primitive]).unwrap();
    model.collision = vec![
        // The slide: the whole length, the top 40%.
        box_corners([-0.5, 0.1, -0.5], [0.5, 0.5, 0.5]),
        // The grip: the back third, from the bottom up into the slide.
        box_corners([-0.4, -0.5, 0.15], [0.4, 0.15, 0.5]),
    ];
    model
}

/// A floor and the pistol (0.1 wide, 0.4 tall, 0.6 long: about 3.5, 14
/// and 21 cm at the weapons library's 2.857 units a metre), dropped just
/// above it turned by `orientation`.
fn dropped(orientation: Vector3) -> (World, Assets, InstanceId) {
    let assets = Assets::default();
    let model = pistol();
    assets.insert("pistol.glb", model);
    let mut world = World::new();
    let floor = world.create(ClassName::Part).unwrap();
    world.set_parent(floor, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Value::Vector3(Vector3::new(40.0, 1.0, 40.0))),
        ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(floor, name, value).unwrap();
    }
    let gun = world.create(ClassName::MeshPart).unwrap();
    world.set_parent(gun, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("MeshId", Value::String("pistol.glb".into())),
        ("Size", Value::Vector3(Vector3::new(0.1, 0.4, 0.6))),
        ("Position", Value::Vector3(Vector3::new(0.0, 0.5, 0.0))),
        ("Orientation", Value::Vector3(orientation)),
    ] {
        world.set_property(gun, name, value).unwrap();
    }
    (world, assets, gun)
}

fn position(world: &World, id: InstanceId) -> glam::Vec3 {
    let v = world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    glam::Vec3::new(v.x, v.y, v.z)
}

/// Drops the pistol turned by `orientation`, lets it settle for 4 s, and
/// returns how far it moved in the 2 s after, and whether it's asleep.
/// Before `rest`, it rocked about 0.2° every few steps, crept 0.3 to 3.7
/// mm in those 2 s and never slept.
fn settle(orientation: Vector3) -> (f32, bool) {
    let (mut world, assets, gun) = dropped(orientation);
    let mut physics = Physics::with_assets(assets);
    for _ in 0..240 {
        physics.step(&mut world, 1.0 / 60.0);
    }
    let at = position(&world, gun);
    for _ in 0..120 {
        physics.step(&mut world, 1.0 / 60.0);
    }
    let moved = position(&world, gun).distance(at);
    let view = physics.debug_view();
    let asleep = view
        .bodies
        .iter()
        .any(|body| body.part == gun && body.sleeping);
    (moved, asleep)
}

#[test]
fn a_pistol_of_two_collision_pieces_comes_to_rest_on_its_side() {
    for (label, orientation) in [
        (
            "dropped upright (it falls over)",
            Vector3::new(0.0, 0.0, 0.0),
        ),
        ("on its left side", Vector3::new(0.0, 0.0, 90.0)),
        ("on its right side", Vector3::new(0.0, 0.0, -90.0)),
    ] {
        let (moved, asleep) = settle(orientation);
        assert!(
            moved < 1e-3,
            "{label}: still creeping, {moved} units in 2 s"
        );
        assert!(asleep, "{label}: never sleeps");
    }
}

/// A body that rapier sees moving slowly but steadily (`speed` units a
/// second, under rapier's own sleep speed) as `rest` would after `seconds`:
/// whether `rest` called it still.
fn rest_calls_still(speed: f32, rocking: f32, seconds: f32) -> bool {
    use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};
    let mut rapier = rapier3d::pipeline::PhysicsWorld::new();
    rapier.gravity = rapier3d::glamx::Vec3::ZERO;
    let handle = rapier
        .bodies
        .insert(RigidBodyBuilder::dynamic().can_sleep(false));
    rapier.colliders.insert_with_parent(
        ColliderBuilder::cuboid(0.05, 0.2, 0.3),
        handle,
        &mut rapier.bodies,
    );
    rapier.step();
    let mut rest = crate::rest::Rest::default();
    let dt = 1.0 / 60.0;
    let steps = (seconds / dt) as usize;
    for step in 0..steps {
        let t = step as f32 * dt;
        let wobble = if step % 4 == 0 { rocking } else { 0.0 };
        let body = &mut rapier.bodies[handle];
        body.set_translation(
            rapier3d::glamx::Vec3::new(speed * t + wobble, 0.0, 0.0),
            false,
        );
        body.activation_mut().time_since_can_sleep = 0.0;
        rest.step(&rapier.islands, &mut rapier.bodies, dt);
    }
    let activation = rapier.bodies[handle].activation();
    activation.time_since_can_sleep >= activation.time_until_sleep
}

#[test]
fn rocking_in_place_is_rest_but_slow_steady_movement_is_not() {
    // Rocking a millimetre every fourth step, going nowhere: still.
    assert!(rest_calls_still(0.0, 0.003, 1.5));
    // Not before a second has passed.
    assert!(!rest_calls_still(0.0, 0.003, 0.8));
    // Creeping as the weapons library's blockout pistol did on its side
    // (4.5 mm a second at 2.857 units a metre), rocking as it goes: still.
    assert!(rest_calls_still(0.013, 0.003, 1.5));
    // Sliding 4 units a hundred a second, under rapier's 5 but over half
    // of it: rapier's own business.
    assert!(!rest_calls_still(0.04, 0.0, 3.0));
    assert!(!rest_calls_still(0.03, 0.0, 3.0));
}
