//! Make Drivable: turns a Model of parts (an imported car, truck or cart
//! whose wheels are parts of their own) into a car the player can drive,
//! in one step. It finds the wheels by name, works out which way is
//! front, welds the rest to the biggest part (the chassis), and adds a
//! VehicleWheel for each wheel, a VehicleSeat where a driver sits, an
//! InteractPrompt to get in, an `Exit` Attachment beside the door and the
//! seat's `VehiclePreset`. Everything it makes is ordinary Instances,
//! tuned afterwards in Properties like any other car.
//!
//! Wheels are the parts whose names say wheel, tire or tyre (not a
//! steering wheel or a spare). Front is read from their names (FL, FR,
//! Front; RL, RR, Rear, Back), else from parts named like a headlight,
//! hood or windshield, else it's the way along the wheels nearest the
//! engine's forward (-Z), and the result says it guessed.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_render::glam::{Quat, Vec3};
use axcenity_scene::{orientation_from_rotation, rotation_from_orientation};

/// How far below the seat's top a driver's feet go, in units.
const DRIVER_FEET_BELOW: f32 = 1.0;

/// Which wheels push the car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveWheels {
    Front,
    Rear,
    All,
}

/// Which side the driver sits on, looking forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverSide {
    Left,
    Right,
}

/// The choices Make Drivable takes. [`MakeDrivable::for_model`] picks
/// them from the model's name.
#[derive(Clone, Debug, PartialEq)]
pub struct MakeDrivable {
    /// A name from `vehicle_preset::VEHICLE_PRESETS`.
    pub preset: String,
    pub drive: DriveWheels,
    pub driver: DriverSide,
    /// Front is the other way from the one found.
    pub flip_front: bool,
}

impl MakeDrivable {
    /// A Truck for a model named like a truck, pickup or van (rear-wheel
    /// drive), else a Car (front-wheel drive); the driver on the left.
    pub fn for_model(world: &World, model: InstanceId) -> Self {
        let name = world
            .get(model)
            .map(|m| m.name().to_ascii_lowercase())
            .unwrap_or_default();
        let truck = ["truck", "pickup", "van", "lorry", "jeep"]
            .iter()
            .any(|word| name.contains(word));
        Self {
            preset: if truck { "Truck" } else { "Car" }.to_owned(),
            drive: if truck {
                DriveWheels::Rear
            } else {
                DriveWheels::Front
            },
            driver: DriverSide::Left,
            flip_front: false,
        }
    }
}

/// What Make Drivable made.
#[derive(Clone, Debug, PartialEq)]
pub struct Drivable {
    pub chassis: InstanceId,
    pub seat: InstanceId,
    /// The VehicleWheels, front first.
    pub wheels: Vec<InstanceId>,
    /// Front came from neither the wheels' names nor the body's: check
    /// it, and make it again with `flip_front` if it's backwards.
    pub front_guessed: bool,
}

/// Why a model can't be made drivable, worded for Output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotDrivable(pub String);

/// One wheel part, where it is in the car's frame.
struct Found {
    part: InstanceId,
    center: Vec3,
    radius: f32,
    /// Along the car (forward positive) and across it (right positive).
    along: f32,
    across: f32,
    /// What its name says: 1 front, -1 rear, 0 nothing.
    hint: f32,
}

fn vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn vector3(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

/// The words of a name, split at anything not a letter or digit and
/// where a lower-case letter meets a capital: `Wheel_FL`, `WheelFrontLeft`
/// and `wheel.fl` give `wheel` and `fl` or `front`, `left`.
fn words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut last_lower = false;
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            last_lower = false;
            continue;
        }
        if c.is_ascii_uppercase() && last_lower && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        last_lower = c.is_ascii_lowercase();
        word.push(c.to_ascii_lowercase());
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// Whether a part's name makes it a road wheel.
fn is_wheel_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let wheel = ["wheel", "tire", "tyre"].iter().any(|w| lower.contains(w));
    let not = ["steering", "spare"].iter().any(|w| lower.contains(w));
    wheel && !not
}

/// 1 for a name that says front, -1 for rear, 0 for neither.
fn front_hint(name: &str) -> f32 {
    let words = words(name);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    if has(&["fl", "fr", "lf", "rf", "front"]) {
        1.0
    } else if has(&["rl", "rr", "bl", "br", "lb", "rb", "rear", "back"]) {
        -1.0
    } else {
        0.0
    }
}

/// 1 for a body part that's at the front of a car, by its name.
fn front_part(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        "headlight",
        "head_light",
        "hood",
        "bonnet",
        "grille",
        "grill",
        "windshield",
        "windscreen",
    ]
    .iter()
    .any(|w| lower.contains(w))
}

/// Where a part is, how it's turned and its size.
fn pose(world: &World, id: InstanceId) -> Option<(Vec3, Quat, Vec3)> {
    let instance = world.get(id)?;
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    Some((
        vec3(vector("Position")?),
        rotation_from_orientation(vector("Orientation")?),
        vec3(vector("Size")?).abs(),
    ))
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world
        .set_property(id, name, value)
        .expect("Make Drivable sets only properties its classes have");
}

fn make(world: &mut World, class: ClassName, name: &str, parent: InstanceId) -> InstanceId {
    let id = world.create(class).expect("not a service");
    world.set_name(id, name).expect("just made");
    world
        .set_parent(id, Some(parent))
        .expect("a part can hold it");
    id
}

/// Makes the Model `model` drivable (see the module docs). Nothing is
/// changed when it can't be.
pub fn make_drivable(
    world: &mut World,
    model: InstanceId,
    options: &MakeDrivable,
) -> Result<Drivable, NotDrivable> {
    let instance = world
        .get(model)
        .ok_or_else(|| NotDrivable("It's gone.".to_owned()))?;
    if instance.class() != ClassName::Model {
        return Err(NotDrivable(
            "Make Drivable works on a Model: group the car's parts first.".to_owned(),
        ));
    }
    if !world
        .all_below(model, |class| class == ClassName::VehicleSeat)
        .is_empty()
    {
        return Err(NotDrivable(
            "It already has a VehicleSeat: it's drivable.".to_owned(),
        ));
    }
    let parts = world.all_below(model, ClassName::is_base_part);
    let name_of = |id: InstanceId| {
        world
            .get(id)
            .map(|i| i.name().to_owned())
            .unwrap_or_default()
    };
    let (wheel_parts, body_parts): (Vec<InstanceId>, Vec<InstanceId>) = parts
        .iter()
        .copied()
        .partition(|&id| is_wheel_name(&name_of(id)));
    if wheel_parts.len() < 2 {
        return Err(NotDrivable(format!(
            "Found {} wheel{}: name each wheel a part of its own with Wheel, Tire or Tyre in its name \
             (Wheel_FL, Wheel_FR, Wheel_RL, Wheel_RR). A model whose wheels are one mesh with the \
             body needs them split into objects of their own first.",
            wheel_parts.len(),
            if wheel_parts.len() == 1 { "" } else { "s" },
        )));
    }
    // The chassis: the biggest part that isn't a wheel.
    let volume = |id: InstanceId| pose(world, id).map_or(0.0, |(_, _, s)| s.x * s.y * s.z);
    let chassis = body_parts
        .iter()
        .copied()
        .max_by(|&a, &b| volume(a).total_cmp(&volume(b)))
        .ok_or_else(|| {
            NotDrivable("It has only wheels: it needs a body part to be the chassis.".to_owned())
        })?;

    // The wheels, and the line they lie along.
    let mut found: Vec<Found> = Vec::new();
    for &part in &wheel_parts {
        let Some((center, _, size)) = pose(world, part) else {
            continue;
        };
        // A wheel is round across its axle: its largest size is across.
        let radius = size.max_element() / 2.0;
        found.push(Found {
            part,
            center,
            radius,
            along: 0.0,
            across: 0.0,
            hint: front_hint(&name_of(part)),
        });
    }
    let middle = found.iter().map(|w| w.center).sum::<Vec3>() / found.len() as f32;
    let (mut xx, mut zz, mut xz) = (0.0, 0.0, 0.0);
    for wheel in &found {
        let d = wheel.center - middle;
        xx += d.x * d.x;
        zz += d.z * d.z;
        xz += d.x * d.z;
    }
    let angle = 0.5 * (2.0 * xz).atan2(xx - zz);
    let axis = Vec3::new(angle.cos(), 0.0, angle.sin());
    // Which way along it is front.
    let named: f32 = found
        .iter()
        .map(|w| w.hint * (w.center - middle).dot(axis))
        .sum();
    let body_front: Vec<Vec3> = body_parts
        .iter()
        .filter(|&&id| front_part(&name_of(id)))
        .filter_map(|&id| pose(world, id).map(|(p, _, _)| p))
        .collect();
    let (mut forward, guessed) = if named.abs() > 1e-3 {
        (axis * named.signum(), false)
    } else if !body_front.is_empty() {
        let toward = body_front.iter().sum::<Vec3>() / body_front.len() as f32 - middle;
        let along = toward.dot(axis);
        if along.abs() > 1e-3 {
            (axis * along.signum(), false)
        } else {
            (axis, true)
        }
    } else {
        // Nearest the engine's forward, -Z (then -X).
        let toward = if axis.z.abs() > 1e-3 {
            -axis.z.signum()
        } else {
            -axis.x.signum()
        };
        (axis * toward, true)
    };
    if options.flip_front {
        forward = -forward;
    }
    let up = Vec3::Y;
    let right = forward.cross(up).normalize();
    // The car's turn: its -Z forward, its +Y up.
    let car_turn = Quat::from_rotation_y((-forward.x).atan2(-forward.z));
    for wheel in &mut found {
        let d = wheel.center - middle;
        wheel.along = d.dot(forward);
        wheel.across = d.dot(right);
    }
    found.sort_by(|a, b| b.along.total_cmp(&a.along));
    let front_along = found[0].along;
    let back_along = found[found.len() - 1].along;
    let radius = found.iter().map(|w| w.radius).sum::<f32>() / found.len() as f32;
    let same_axle = |a: f32, b: f32| (a - b).abs() < radius.max(0.01);
    let ground = found
        .iter()
        .map(|w| w.center.y - w.radius)
        .fold(f32::MAX, f32::min);

    // The body's box in the car's frame: for the seat, the prompt and the exit.
    let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for &id in &body_parts {
        let Some((at, turn, size)) = pose(world, id) else {
            continue;
        };
        for corner in 0..8 {
            let sign = |bit: i32| if corner & bit == 0 { -0.5 } else { 0.5 };
            let local = Vec3::new(size.x * sign(1), size.y * sign(2), size.z * sign(4));
            let p = at + turn * local - middle;
            let p = Vec3::new(p.dot(right), p.y + middle.y, p.dot(forward));
            low = low.min(p);
            high = high.max(p);
        }
    }

    // Weld the body to the chassis; the wheels are moved by their
    // VehicleWheels, so they're left out of it (and out of any welds).
    for weld in world.all_below(model, |class| class == ClassName::WeldConstraint) {
        let joins = |name: &str| {
            world
                .get(weld)
                .and_then(|w| w.property(name))
                .and_then(Value::as_instance)
                .is_some_and(|part| wheel_parts.contains(&part))
        };
        if joins("Part0") || joins("Part1") {
            world.destroy(weld).expect("a weld in the model");
        }
    }
    for &id in &body_parts {
        set(world, id, "Anchored", Value::Bool(false));
        if id == chassis {
            continue;
        }
        let weld = make(world, ClassName::WeldConstraint, "DriveWeld", id);
        set(world, weld, "Part0", Value::Instance(Some(chassis)));
        set(world, weld, "Part1", Value::Instance(Some(id)));
    }
    let (chassis_at, chassis_turn, _) = pose(world, chassis).expect("the chassis is a part");
    let to_chassis = |p: Vec3| chassis_turn.inverse() * (p - chassis_at);
    let turn_on_chassis = chassis_turn.inverse() * car_turn;

    // The wheels: springs as long as most of a radius, stiff enough that
    // the car's weight squashes them a third, so it sits where it was
    // modelled; damped short of bouncing.
    let gravity = world
        .get(world.workspace())
        .and_then(|w| w.property("Gravity"))
        .and_then(Value::as_number)
        .map_or(196.2, |g| g as f32);
    let count = found.len() as f32;
    let mut wheels = Vec::new();
    for wheel in &found {
        let rest = radius * 0.9;
        let squash = rest / 3.0;
        let stiffness = gravity / (count * squash);
        let damping = 2.0 * (stiffness / count).sqrt() * 0.6;
        let front = same_axle(wheel.along, front_along);
        let back = same_axle(wheel.along, back_along);
        let driven = match options.drive {
            DriveWheels::Front => front,
            DriveWheels::Rear => back,
            DriveWheels::All => true,
        };
        let side = if wheel.across < 0.0 { "Left" } else { "Right" };
        let end = if front {
            "Front"
        } else if back {
            "Back"
        } else {
            "Middle"
        };
        let id = make(
            world,
            ClassName::VehicleWheel,
            &format!("{end}{side}"),
            chassis,
        );
        let (_, part_turn, _) = pose(world, wheel.part).expect("a wheel part");
        set(
            world,
            id,
            "Position",
            // Squashed by `squash` at rest, the wheel rides that much
            // higher on the car than its Position: so it's set that much
            // lower, and the wheel stays where it was modelled.
            Value::Vector3(vector3(to_chassis(wheel.center - up * squash))),
        );
        set(
            world,
            id,
            "Orientation",
            Value::Vector3(orientation_from_rotation(turn_on_chassis)),
        );
        let number = |n: f32| Value::Number(f64::from(n));
        set(world, id, "Radius", number(wheel.radius));
        set(world, id, "SuspensionRestLength", number(rest));
        set(world, id, "SuspensionStiffness", number(stiffness));
        set(world, id, "SuspensionDamping", number(damping));
        set(world, id, "Steers", Value::Bool(front && !back));
        set(world, id, "Driven", Value::Bool(driven));
        set(world, id, "Brakes", Value::Bool(true));
        set(world, id, "WheelPart", Value::Instance(Some(wheel.part)));
        set(
            world,
            id,
            "WheelPartOrientation",
            Value::Vector3(orientation_from_rotation(car_turn.inverse() * part_turn)),
        );
        set(world, wheel.part, "Anchored", Value::Bool(true));
        set(world, wheel.part, "CanCollide", Value::Bool(false));
        wheels.push(id);
    }

    // The driver's seat: four tenths of the way back from the front axle,
    // a quarter of the body's width to the driver's side, its top half
    // way up the body.
    let width = (high.x - low.x).max(radius * 4.0);
    let side = match options.driver {
        DriverSide::Left => -1.0,
        DriverSide::Right => 1.0,
    };
    let along = if same_axle(front_along, back_along) {
        front_along
    } else {
        front_along - 0.4 * (front_along - back_along)
    };
    let across = side * width * 0.25;
    let seat_size = Vec3::new(2.0, 0.4, 2.0);
    let top = ground + (high.y - ground) * 0.47;
    let seat_at = middle + forward * along + right * across;
    let seat_at = Vec3::new(seat_at.x, top - seat_size.y / 2.0, seat_at.z);
    let seat = make(world, ClassName::VehicleSeat, "DriverSeat", model);
    set(world, seat, "Size", Value::Vector3(vector3(seat_size)));
    set(world, seat, "Position", Value::Vector3(vector3(seat_at)));
    set(
        world,
        seat,
        "Orientation",
        Value::Vector3(orientation_from_rotation(car_turn)),
    );
    set(world, seat, "Anchored", Value::Bool(false));
    set(world, seat, "CanCollide", Value::Bool(false));
    set(world, seat, "Transparency", Value::Number(1.0));
    // Got into with the prompt, not by walking into it.
    set(world, seat, "Disabled", Value::Bool(true));
    set(
        world,
        seat,
        "VehiclePreset",
        Value::String(options.preset.clone()),
    );
    let weld = make(world, ClassName::WeldConstraint, "SeatWeld", seat);
    set(world, weld, "Part0", Value::Instance(Some(chassis)));
    set(world, weld, "Part1", Value::Instance(Some(seat)));
    let prompt = make(world, ClassName::ProximityPrompt, "DrivePrompt", seat);
    let model_name = world
        .get(model)
        .map(|m| m.name().to_owned())
        .unwrap_or_default();
    set(
        world,
        prompt,
        "ActionText",
        Value::String("Drive".to_owned()),
    );
    set(world, prompt, "ObjectText", Value::String(model_name));
    set(world, prompt, "RequiresLineOfSight", Value::Bool(false));
    set(
        world,
        prompt,
        "MaxActivationDistance",
        Value::Number(f64::from(width * 0.5 + 6.0)),
    );
    // A sitting character's feet go at the seat's SeatOffset, else on its
    // top, where a driver's hips should be: a stud lower keeps a
    // 5-stud character's head under the roof (checked in the Desert
    // Homestead pickup).
    let feet = make(world, ClassName::Attachment, "DriverFeet", seat);
    set(
        world,
        feet,
        "Position",
        Value::Vector3(Vector3::new(
            0.0,
            seat_size.y / 2.0 - DRIVER_FEET_BELOW,
            0.0,
        )),
    );
    set(world, seat, "SeatOffset", Value::Instance(Some(feet)));
    // Out beside the driver's door, on the ground.
    let edge = if side < 0.0 { -low.x } else { high.x };
    let out = (edge - across.abs()).max(0.0) + 2.5;
    let exit = make(world, ClassName::Attachment, "Exit", seat);
    set(
        world,
        exit,
        "Position",
        Value::Vector3(Vector3::new(side * out, ground - seat_at.y + 0.1, 0.0)),
    );
    Ok(Drivable {
        chassis,
        seat,
        wheels,
        front_guessed: guessed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::PartType;

    fn part(world: &mut World, model: InstanceId, name: &str, at: Vec3, size: Vec3) -> InstanceId {
        let id = make(world, ClassName::Part, name, model);
        set(world, id, "Position", Value::Vector3(vector3(at)));
        set(world, id, "Size", Value::Vector3(vector3(size)));
        set(world, id, "Anchored", Value::Bool(true));
        id
    }

    /// A pickup facing +Z: a body and a cab, four wheels named by corner,
    /// the driver's side +X (left, looking toward +Z).
    fn pickup(world: &mut World) -> InstanceId {
        let model = world.create(ClassName::Model).unwrap();
        world.set_name(model, "Pickup").unwrap();
        world.set_parent(model, Some(world.workspace())).unwrap();
        part(
            world,
            model,
            "Truck_Body",
            Vec3::new(0.0, 3.0, 0.0),
            Vec3::new(6.0, 3.0, 14.0),
        );
        part(
            world,
            model,
            "Cab",
            Vec3::new(0.0, 5.0, 1.5),
            Vec3::new(5.5, 2.0, 4.0),
        );
        for (name, x, z) in [
            ("Wheel_FL", 2.5, 5.0),
            ("Wheel_FR", -2.5, 5.0),
            ("Wheel_RL", 2.5, -4.5),
            ("Wheel_RR", -2.5, -4.5),
        ] {
            let wheel = part(
                world,
                model,
                name,
                Vec3::new(x, 1.0, z),
                Vec3::new(0.6, 2.0, 2.0),
            );
            set(world, wheel, "Shape", Value::PartType(PartType::Cylinder));
        }
        model
    }

    fn number(world: &World, id: InstanceId, name: &str) -> f64 {
        world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_number)
            .unwrap()
    }

    fn flag(world: &World, id: InstanceId, name: &str) -> bool {
        world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_bool)
            .unwrap()
    }

    #[test]
    fn words_split_at_marks_and_case_and_names_say_front_or_rear() {
        assert_eq!(words("Wheel_FL"), ["wheel", "fl"]);
        assert_eq!(words("WheelFrontLeft"), ["wheel", "front", "left"]);
        assert_eq!(front_hint("Wheel_FR"), 1.0);
        assert_eq!(front_hint("rear tyre"), -1.0);
        assert_eq!(front_hint("Wheel1"), 0.0);
        assert!(is_wheel_name("Truck_Wheels"));
        assert!(!is_wheel_name("SteeringWheel"));
        assert!(!is_wheel_name("SpareTire"));
    }

    #[test]
    fn a_pickup_with_named_wheels_gets_a_seat_wheels_a_prompt_and_its_front_from_the_names() {
        let mut world = World::new();
        let model = pickup(&mut world);
        let options = MakeDrivable::for_model(&world, model);
        assert_eq!(options.preset, "Truck");
        let made = make_drivable(&mut world, model, &options).unwrap();
        assert!(!made.front_guessed);
        assert_eq!(world.get(made.chassis).unwrap().name(), "Truck_Body");
        assert_eq!(made.wheels.len(), 4);
        // Front first, and only the front ones steer; a truck's back ones drive.
        let names: Vec<&str> = made
            .wheels
            .iter()
            .map(|&w| world.get(w).unwrap().name())
            .collect();
        assert_eq!(
            names[..2].iter().filter(|n| n.starts_with("Front")).count(),
            2
        );
        for &wheel in &made.wheels {
            let front = world.get(wheel).unwrap().name().starts_with("Front");
            assert_eq!(flag(&world, wheel, "Steers"), front);
            assert_eq!(flag(&world, wheel, "Driven"), !front);
            assert!((number(&world, wheel, "Radius") - 1.0).abs() < 1e-4);
            // The wheel faces +Z: its Orientation is turned half round.
            let turn = world
                .get(wheel)
                .unwrap()
                .property("Orientation")
                .unwrap()
                .as_vector3()
                .unwrap();
            assert!((turn.y.abs() - 180.0).abs() < 0.01, "{turn:?}");
            // And the wheel part keeps the way it was made.
            let part_turn = world
                .get(wheel)
                .unwrap()
                .property("WheelPartOrientation")
                .unwrap()
                .as_vector3()
                .unwrap();
            assert!((part_turn.y.abs() - 180.0).abs() < 0.01, "{part_turn:?}");
        }
        // The seat is on the driver's side (left looking toward +Z is +X),
        // ahead of the middle, with a Drive prompt and an Exit outside.
        let seat = world.get(made.seat).unwrap();
        assert_eq!(seat.parent(), Some(model));
        let at = seat.property("Position").unwrap().as_vector3().unwrap();
        assert!(at.x > 1.0 && at.z > 0.0, "{at:?}");
        assert!(flag(&world, made.seat, "Disabled"));
        assert_eq!(
            seat.property("VehiclePreset"),
            Some(&Value::String("Truck".into()))
        );
        assert_eq!(number(&world, made.seat, "Gears"), 4.0);
        let prompt = world.find_first_child(made.seat, "DrivePrompt").unwrap();
        assert_eq!(
            world.get(prompt).unwrap().property("ActionText"),
            Some(&Value::String("Drive".into()))
        );
        let exit = world.find_first_child(made.seat, "Exit").unwrap();
        let out = world
            .get(exit)
            .unwrap()
            .property("Position")
            .unwrap()
            .as_vector3()
            .unwrap();
        // The seat's -X is the car's left: out past the body's side.
        assert!(out.x < -2.0, "{out:?}");
        // The driver's feet go a stud below the seat's top.
        let feet = world.find_first_child(made.seat, "DriverFeet").unwrap();
        assert_eq!(
            world.get(made.seat).unwrap().property("SeatOffset"),
            Some(&Value::Instance(Some(feet)))
        );
        let feet_y = world
            .get(feet)
            .unwrap()
            .property("Position")
            .unwrap()
            .as_vector3()
            .unwrap()
            .y;
        assert!(
            (feet_y - (0.2 - DRIVER_FEET_BELOW)).abs() < 1e-4,
            "{feet_y}"
        );
        // The body is welded to the chassis and loose; the wheels aren't.
        assert!(!flag(&world, made.chassis, "Anchored"));
        let cab = world.find_first_child(model, "Cab").unwrap();
        assert!(!flag(&world, cab, "Anchored"));
        assert!(world.find_first_child(cab, "DriveWeld").is_some());
        let wheel_part = world.find_first_child(model, "Wheel_FL").unwrap();
        assert!(flag(&world, wheel_part, "Anchored"));
        assert!(!flag(&world, wheel_part, "CanCollide"));
    }

    #[test]
    fn a_model_without_named_wheels_or_with_a_seat_is_refused_and_left_alone() {
        let mut world = World::new();
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(world.workspace())).unwrap();
        part(&mut world, model, "Body", Vec3::ZERO, Vec3::ONE);
        let options = MakeDrivable::for_model(&world, model);
        let err = make_drivable(&mut world, model, &options).unwrap_err();
        assert!(err.0.contains("Found 0 wheels"), "{err:?}");
        assert_eq!(world.get(model).unwrap().children().len(), 1);

        let model = pickup(&mut world);
        make_drivable(&mut world, model, &options).unwrap();
        let again = make_drivable(&mut world, model, &options).unwrap_err();
        assert!(again.0.contains("already"), "{again:?}");
    }

    #[test]
    fn with_no_names_to_go_by_front_is_toward_minus_z_and_said_to_be_a_guess() {
        let mut world = World::new();
        let model = world.create(ClassName::Model).unwrap();
        world.set_name(model, "Cart").unwrap();
        world.set_parent(model, Some(world.workspace())).unwrap();
        part(
            &mut world,
            model,
            "Body",
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(4.0, 1.0, 8.0),
        );
        for (i, (x, z)) in [(-2.0, -3.0), (2.0, -3.0), (-2.0, 3.0), (2.0, 3.0)]
            .iter()
            .enumerate()
        {
            part(
                &mut world,
                model,
                &format!("Wheel{i}"),
                Vec3::new(*x, 1.0, *z),
                Vec3::new(0.5, 2.0, 2.0),
            );
        }
        let options = MakeDrivable::for_model(&world, model);
        let made = make_drivable(&mut world, model, &options).unwrap();
        assert!(made.front_guessed);
        let front = made.wheels[0];
        let at = world
            .get(front)
            .unwrap()
            .property("Position")
            .unwrap()
            .as_vector3()
            .unwrap();
        assert!(at.z < 0.0, "{at:?}");
        assert!(flag(&world, front, "Steers"));
    }

    #[test]
    fn a_made_drivable_pickup_sits_where_it_was_modelled_and_drives_toward_its_front() {
        let mut world = World::new();
        let floor = world.create(ClassName::Part).unwrap();
        world.set_parent(floor, Some(world.workspace())).unwrap();
        set(
            &mut world,
            floor,
            "Position",
            Value::Vector3(Vector3::new(0.0, -0.5, 100.0)),
        );
        set(
            &mut world,
            floor,
            "Size",
            Value::Vector3(Vector3::new(200.0, 1.0, 400.0)),
        );
        set(&mut world, floor, "Anchored", Value::Bool(true));
        let model = pickup(&mut world);
        let options = MakeDrivable::for_model(&world, model);
        let made = make_drivable(&mut world, model, &options).unwrap();
        let mut physics = axcenity_physics::Physics::new();
        let run = |physics: &mut axcenity_physics::Physics, world: &mut World, seconds: f32| {
            for _ in 0..(seconds * 60.0) as usize {
                physics.step(world, 1.0 / 60.0);
            }
        };
        run(&mut physics, &mut world, 2.0);
        let at = |world: &World, id| {
            world
                .get(id)
                .unwrap()
                .property("Position")
                .unwrap()
                .as_vector3()
                .unwrap()
        };
        let rest = at(&world, made.chassis);
        assert!((rest.y - 3.0).abs() < 0.25, "sits as modelled: {rest:?}");
        assert!(rest.z.abs() < 0.2, "{rest:?}");
        // Drive it: the way it faces is +Z.
        set(&mut world, made.seat, "Throttle", Value::Number(1.0));
        run(&mut physics, &mut world, 3.0);
        let moved = at(&world, made.chassis);
        assert!(moved.z > 20.0 && moved.x.abs() < 1.5, "{moved:?}");
        // The wheel parts went with it, round side out as they were made.
        let wheel = world.find_first_child(model, "Wheel_FL").unwrap();
        let wheel_at = at(&world, wheel);
        assert!(
            (wheel_at.z - (moved.z + 5.0)).abs() < 0.6,
            "{wheel_at:?} {moved:?}"
        );
        assert!((wheel_at.x - 2.5).abs() < 0.3, "{wheel_at:?}");
        let speed = number(&world, made.seat, "Speed");
        assert!(speed > 10.0, "{speed}");
    }
}
