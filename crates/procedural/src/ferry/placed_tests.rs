//! A Ferry afloat on the water under it, and a FerrySlip whose ramp
//! reaches out along its front to the water there.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::Generators;
use crate::street_kit::m;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// Sea 600 units across, its surface at Y `top`.
fn sea(world: &mut World, top: f32) {
    let id = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(
        world,
        id,
        "Position",
        Value::Vector3(Vector3::new(0.0, top - 20.0, 0.0)),
    );
    set(
        world,
        id,
        "Size",
        Value::Vector3(Vector3::new(600.0, 40.0, 600.0)),
    );
}

fn place(world: &mut World, class: ClassName, at: Vector3, yaw: f32) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    set(
        world,
        id,
        "Orientation",
        Value::Vector3(Vector3::new(0.0, yaw, 0.0)),
    );
    id
}

/// The one part `id` made, past a ferry's details drawn only near and a
/// slip's gates.
fn made(world: &World, id: InstanceId) -> InstanceId {
    let children = world.get(id).unwrap().children().to_vec();
    let name = |c: &InstanceId| world.get(*c).unwrap().name().to_owned();
    let children: Vec<InstanceId> = children
        .into_iter()
        .filter(|c| !name(c).starts_with("SlipGate"))
        .collect();
    let (details, made): (Vec<&InstanceId>, Vec<&InstanceId>) =
        children.iter().partition(|c| name(c) == "FerryDetails");
    assert_eq!(made.len(), 1, "one part");
    assert!(details.len() <= 1);
    *made[0]
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .unwrap()
        .as_vector3()
        .unwrap()
}

#[test]
fn a_ferry_floats_on_the_water_under_it_its_length_along_its_front() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    sea(&mut world, 3.0);
    // Put a little over the water, turned a quarter.
    let ferry = place(
        &mut world,
        ClassName::Ferry,
        Vector3::new(10.0, 5.0, -20.0),
        90.0,
    );
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let part = made(&world, ferry);
    let at = vector(&world, part, "Position");
    let size = vector(&world, part, "Size");
    // Its keel its draught under the water.
    let keel = at.y - size.y / 2.0;
    let draught = (3.0 - keel) * 0.35;
    assert!(
        (f64::from(draught) - super::super::FERRY_DRAUGHT).abs() < 0.05,
        "{draught}"
    );
    // Its own length is the ferry's, along its front: turned a quarter,
    // that's along -X, so it stands about its Position.
    assert!(
        f64::from(size.x) >= m(super::super::FERRY_LENGTH) - 1.0,
        "{size:?}"
    );
    let turn = vector(&world, part, "Orientation");
    assert!(
        ((turn.y - 180.0).abs() < 0.01) || (turn.y + 180.0).abs() < 0.01,
        "{turn:?}"
    );
    assert!(
        (at.x - 10.0).abs() < 6.0 && (at.z + 20.0).abs() < 6.0,
        "{at:?}"
    );
    // Solid (as its decks and walls, the model's own pieces).
    assert_eq!(
        world.get(part).unwrap().property("CanCollide"),
        Some(&Value::Bool(true))
    );

    // It rises with the water.
    let mut higher = World::new();
    sea(&mut higher, 13.0);
    let ferry = place(
        &mut higher,
        ClassName::Ferry,
        Vector3::new(10.0, 15.0, -20.0),
        90.0,
    );
    Generators::default().update(&mut higher, &assets);
    let risen = vector(&higher, made(&higher, ferry), "Position");
    assert!(
        (risen.y - at.y - 10.0).abs() < 0.01,
        "{} vs {}",
        risen.y,
        at.y
    );
}

#[test]
fn a_slips_piles_reach_down_through_the_water_under_its_ramp() {
    let assets = Assets::new(std::env::temp_dir());
    let height = |water: Option<f32>| {
        let mut world = World::new();
        if let Some(top) = water {
            sea(&mut world, top);
        }
        let slip = place(
            &mut world,
            ClassName::FerrySlip,
            Vector3::new(0.0, 10.0, 0.0),
            0.0,
        );
        let problems = Generators::default().update(&mut world, &assets);
        assert!(problems.is_empty(), "{problems:?}");
        vector(&world, made(&world, slip), "Size").y
    };
    // On a quay 1.4 m over the water, as with none under it.
    let level = height(Some(10.0 - (1.4 / 0.35) as f32));
    assert!((level - height(None)).abs() < 0.01, "{level}");
    // Water 3 m down: the piles reach deeper.
    let low = height(Some(10.0 - (3.0 / 0.35) as f32));
    assert!(low > level + 1.0, "{low} vs {level}");
}

#[test]
fn a_ferry_put_near_a_slip_lies_in_its_berth_end_on_to_the_ramp() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    sea(&mut world, 4.0);
    let slip = place(
        &mut world,
        ClassName::FerrySlip,
        Vector3::new(0.0, 10.0, 0.0),
        30.0,
    );
    // Put a little off its berth and turned another way.
    let out = super::super::slip::RAMP_LENGTH + super::super::slip::APRON - 0.6
        + super::super::FERRY_LENGTH / 2.0;
    let way = |yaw: f32| {
        let yaw = f64::from(yaw).to_radians();
        // The slip's front (its ramp) is its -Z, turned by its yaw.
        (-yaw.sin(), -yaw.cos())
    };
    let (dx, dz) = way(30.0);
    let berth = (dx * m(out), dz * m(out));
    let ferry = place(
        &mut world,
        ClassName::Ferry,
        Vector3::new(berth.0 as f32 + 12.0, 6.0, berth.1 as f32 - 9.0),
        75.0,
    );
    // And one well away from it, which stays where it was put.
    let alone = place(
        &mut world,
        ClassName::Ferry,
        Vector3::new(400.0, 6.0, 400.0),
        75.0,
    );
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let docked = made(&world, ferry);
    let at = vector(&world, docked, "Position");
    assert!(
        (f64::from(at.x) - berth.0).abs() < 1.0 && (f64::from(at.z) - berth.1).abs() < 1.0,
        "{at:?} vs {berth:?}"
    );
    let ramp = vector(&world, made(&world, slip), "Orientation");
    let turn = vector(&world, docked, "Orientation");
    assert!((turn.y - ramp.y).abs() < 0.01, "{turn:?} vs {ramp:?}");
    let away = vector(&world, made(&world, alone), "Position");
    assert!(
        (away.x - 400.0).abs() < 6.0 && (away.z - 400.0).abs() < 6.0,
        "{away:?}"
    );
}

/// Insert ▸ Ferry puts a new ferry in a slip's berth: the nearest slip
/// no ferry lies at yet, so a second ferry goes to the other slip.
#[test]
fn a_free_berth_is_the_nearest_slip_no_ferry_lies_at() {
    let mut world = World::new();
    sea(&mut world, 4.0);
    let near = place(
        &mut world,
        ClassName::FerrySlip,
        Vector3::new(0.0, 10.0, 0.0),
        0.0,
    );
    let far = place(
        &mut world,
        ClassName::FerrySlip,
        Vector3::new(0.0, 10.0, -500.0),
        180.0,
    );
    let (slip, at, turn) = super::free_berth(&world, glam::DVec3::new(0.0, 0.0, 50.0)).unwrap();
    assert_eq!(slip, near);
    assert!((turn.y - 0.0).abs() < 0.01, "{turn:?}");
    // A ferry put there lies in it, so that slip is taken.
    place(
        &mut world,
        ClassName::Ferry,
        Vector3::new(at.x as f32, at.y as f32, at.z as f32),
        turn.y,
    );
    let (slip, ..) = super::free_berth(&world, glam::DVec3::new(0.0, 0.0, 50.0)).unwrap();
    assert_eq!(slip, far, "the other slip");
    let ferry = world.all_of(ClassName::Ferry).next().unwrap();
    assert_eq!(super::docked_at(&world, ferry), Some(near));
}

/// Play to watch it sail starts the camera standing on the quay beside
/// the slip, looking at the ship in its berth, not high over the sea.
#[test]
fn the_quay_view_stands_on_the_quay_and_looks_at_the_ship() {
    let mut world = World::new();
    sea(&mut world, 4.0);
    let slip = place(
        &mut world,
        ClassName::FerrySlip,
        Vector3::new(0.0, 10.0, 0.0),
        30.0,
    );
    let hinge = glam::DVec3::new(0.0, 10.0, 0.0);
    let (eye, target) = super::quay_view(&world, slip).unwrap();
    let (ship, _) = super::berth(&world, slip).unwrap();
    let flat = |p: glam::DVec3| p.with_y(0.0);
    assert!(
        (eye.y - hinge.y - m(1.7)).abs() < 1e-6,
        "eye height {eye:?}"
    );
    assert!(
        flat(eye).distance(flat(ship)) > flat(hinge).distance(flat(ship)),
        "behind the hinge, on the quay: {eye:?}"
    );
    assert!(flat(eye).distance(flat(hinge)) < m(12.0), "beside the slip");
    assert!(
        flat(target).distance(flat(ship)) < 1e-6,
        "looks at the ship"
    );
}
