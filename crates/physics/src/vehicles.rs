//! Vehicles (Phase 40): a VehicleSeat drives the body it's part of (its
//! assembly, the chassis) on the VehicleWheels parented to that body's
//! parts, with rapier's ray-cast vehicle controller, which stays stable at
//! speed. Each wheel is a spring along its -Y and a ray to the ground; no
//! wheel collider touches the ground.
//!
//! Like movers, vehicles are read from the world once a frame, after the
//! bodies are synced, and act before every fixed step. The controller is
//! made again each frame from the world, so a car that gains or loses a
//! part, or a driver, keeps driving; only how far each wheel has rolled and
//! steered is kept between frames ([`Rolling`]).
//!
//! The seat's `Throttle` pushes the Driven wheels, scaled by mass so
//! `Torque` is units a second squared whatever the car weighs, and less as
//! the car nears `MaxSpeed`. `Steer` turns the Steers wheels toward
//! `SteerAngle` at `TurnSpeed`. `HandBrake`, or an empty seat with no
//! throttle, holds the car with the Brakes wheels; otherwise a coasting car
//! slows by rolling resistance. After each step the wheel's `WheelPart` is
//! moved to the wheel, spinning as it rolls and turning as it steers.
//!
//! On top of that, each part of which is off on a Classic seat (the
//! class defaults), so cars made before drive as they did:
//! - `Gears` above 0 is an automatic gearbox: an engine between
//!   `IdleRpm` and `RedlineRpm` with a torque curve, the gears spread so
//!   the top one reaches `MaxSpeed` at the redline, shifting up and down by
//!   the engine's speed (a moment without push each shift), and a reverse
//!   gear as short as first. `Torque` is then the push in first gear at
//!   the curve's peak.
//! - `BrakeStrength` above 0 brakes every wheel when `Throttle` is against
//!   the way the car rolls; once it has all but stopped, it reverses.
//! - `Ackermann` turns each steering wheel round one point on the line of
//!   the wheels that don't steer, so the inside wheel turns tighter.
//! - `SteerAtSpeed` below 1 steers less the faster the car goes.
//! - `BodyRoll` above rapier's 0.1 lets the tyres' sideways grip lean
//!   the car in a turn as it would (1), and with it shift its weight.
//! - `AntiRoll` is a bar across each axle (two wheels side by side) that
//!   pushes the squashed side up and the other down, so the car leans less.
//!
//! Whatever the preset, each tyre's grip follows the ground under it: Ice
//! slides, Concrete grips (the ground's friction over Plastic's, from 0.02
//! to 1.4 times the wheel's `Friction`). And the weather's: a soaked road
//! leaves a tyre [`WET_GRIP`] of its grip and lying snow [`SNOW_GRIP`],
//! read at the car from the Weather and the WeatherVolumes there, unless a
//! roof is over it (a ray straight up from the chassis, [`ROOF_REACH`]). Physics writes the seat's
//! `Speed`, `Gear` and `Rpm` once a frame for scripts (a speedometer, an
//! engine sound).

use std::collections::{BTreeMap, HashSet};

use axcenity_core::weather::{WeatherTarget, weather_at};
use axcenity_core::{ClassName, InstanceId, Value, World};
use rapier3d::control::{DynamicRayCastVehicleController, WheelTuning};
use rapier3d::glamx::{Quat, Vec3};
use rapier3d::math::Pose;
use rapier3d::pipeline::{PhysicsWorld, QueryFilter};
use rapier3d::prelude::{ColliderHandle, Ray, RigidBodyHandle, RigidBodySet};

use crate::joints::local_pose;
use crate::{Body, Groups, STEP_SECONDS, quat_to_orientation, to_vector3};

/// How hard the braking wheels hold a car on its HandBrake, or an empty
/// one, in units a second squared: it stops from full speed in under a
/// second and stays put on a slope.
const HOLD_DECELERATION: f32 = 120.0;
/// Below this speed along the ground, in units a second, a held car stops.
const HOLD_SPEED: f32 = 1.0;
/// How fast a coasting car slows by itself, in units a second squared.
const ROLLING_DECELERATION: f32 = 8.0;
/// How much of the sideways slip rapier's tyres take out each step. Its
/// full amount overshoots on four wheels at these sizes, and the car
/// wobbles side to side more each step; half still grips in a turn.
const SIDE_GRIP: f32 = 0.5;
/// The most a wheel's spring pushes, in car weights: a hard landing is
/// caught without the spring launching the car.
const MAX_SPRING_WEIGHTS: f32 = 4.0;
/// Seconds each gear change takes, without push.
const SHIFT_SECONDS: f32 = 0.25;
/// The share of the redline the gearbox shifts up at, and down below.
const SHIFT_UP: f32 = 0.9;
const SHIFT_DOWN: f32 = 0.45;
/// How many times first gear's ratio is the top gear's, for each gear
/// above the first (capped at [`MOST_SPREAD`]).
const SPREAD_PER_GEAR: f32 = 0.55;
const MOST_SPREAD: f32 = 4.0;
/// The friction tyres grip as given on (Plastic's), and the least and
/// most share of a wheel's `Friction` the ground leaves it.
const PLASTIC_FRICTION: f32 = 0.5;
const LEAST_GRIP: f32 = 0.02;
const MOST_GRIP: f32 = 1.4;

/// The share of its grip a tyre keeps on a soaked road (Wetness 1), and
/// in lying snow (cover 1, [`SNOW_DEEP`] units or more deep): wet asphalt
/// grips about two thirds as well as dry (a friction of about 0.6 against
/// 0.9), packed snow about a fifth (about 0.2). Between them by how wet or
/// snowed it is; the worse of the two wins. A car's brakes and turns that
/// stay well inside its dry grip feel little of the wet, as on a real road;
/// hard braking and fast corners slide.
pub(crate) const WET_GRIP: f32 = 0.65;
pub(crate) const SNOW_GRIP: f32 = 0.22;
const SNOW_DEEP: f32 = 0.1;
/// How far up a ray from the chassis looks for a roof that keeps the
/// weather off the road under it, in units.
const ROOF_REACH: f32 = 64.0;

/// What the weather leaves a car's tyres of their grip, 0 to 1, from how
/// wet the road is and how much snow lies on it (`weather_at` at the car).
pub(crate) fn weather_grip(wetness: f32, snow: f32) -> f32 {
    let wet = 1.0 - (1.0 - WET_GRIP) * wetness.clamp(0.0, 1.0);
    let snowed = 1.0 - (1.0 - SNOW_GRIP) * snow.clamp(0.0, 1.0);
    wet.min(snowed)
}

/// The weather's grip at a car: [`weather_grip`] there, or 1 with no
/// weather. `roofed` says, once asked, whether a roof is over it.
#[derive(Clone, Copy, Debug)]
struct WeatherGrip {
    grip: f32,
    roofed: Option<bool>,
}

impl WeatherGrip {
    fn at(world: &World, target: Option<&WeatherTarget>, seat: &axcenity_core::Instance) -> Self {
        let grip = target
            .zip(seat.property("Position").and_then(Value::as_vector3))
            .map_or(1.0, |(target, at)| {
                let here = weather_at(world, target, at);
                let deep = (here.snow_thickness / SNOW_DEEP).clamp(0.0, 1.0);
                weather_grip(here.wetness, here.snow * deep)
            });
        Self { grip, roofed: None }
    }
}

/// One VehicleSeat's car this frame.
pub(crate) struct Vehicle {
    seat: InstanceId,
    chassis: RigidBodyHandle,
    controller: DynamicRayCastVehicleController,
    /// The controller's wheels, in the same order.
    wheels: Vec<Wheel>,
    /// The bodies of the wheels' parts, which the rays pass through.
    wheel_bodies: HashSet<RigidBodyHandle>,
    groups: Groups,
    drive: Drive,
    /// Where the wheels that don't steer are along the car (the line
    /// Ackermann steering turns round), and how far ahead of it the
    /// steering wheels are on average, in the first wheel's frame.
    pivot: f32,
    wheelbase: f32,
    /// Pairs of wheels side by side (indices into `wheels`, left first),
    /// for the anti-roll bars.
    axles: Vec<(usize, usize)>,
    /// What the weather leaves its tyres of their grip.
    weather: WeatherGrip,
    /// The seat's `SteeringWheel`, turned with the steering wheels.
    steering_wheel: Option<SteeringWheel>,
    /// Parts Mechanisms move on the car (a bus's door leaves), placed on
    /// it after each step so they don't trail it.
    riders: Vec<Rider>,
}

/// A part a Mechanism moves, whose Pivot is on the car: alone in its own
/// body (anchored and unwelded, as a wheel's part is), placed after each
/// step where its Mechanism has it on the car. The gameplay system still
/// works the Mechanism (its `Openness`); this only keeps the part on the
/// car between that system's steps.
struct Rider {
    part: InstanceId,
    body: RigidBodyHandle,
    /// The Mechanism's pivot on the chassis body, shut.
    pivot: Pose,
    /// How far it has moved the pivot now.
    moved: Pose,
    /// The part on the moved pivot.
    offset: Pose,
}

/// A VehicleSeat's `SteeringWheel`: a part alone in its body (as a
/// `WheelPart` is), placed on the car after each step where it was
/// first seen on it, turned round its own Z (the column, toward the
/// driver) `SteeringRatio` times as far as the steering wheels have
/// turned on average.
#[derive(Clone, Copy, Debug)]
struct SteeringWheel {
    part: InstanceId,
    body: RigidBodyHandle,
    /// Where it is on the chassis body, unturned.
    home: Pose,
    ratio: f32,
}

/// A VehicleSeat's settings, read once a frame.
#[derive(Clone, Copy, Debug)]
struct Drive {
    throttle: f32,
    /// Radians the steering wheels head for (positive turns left).
    steering: f32,
    /// Radians a second they turn.
    turn_speed: f32,
    max_speed: f32,
    torque: f32,
    hold: bool,
    gears: u32,
    idle_rpm: f32,
    redline_rpm: f32,
    ackermann: f32,
    steer_at_speed: f32,
    anti_roll: f32,
    body_roll: f32,
    brake_strength: f32,
}

/// One VehicleWheel.
struct Wheel {
    id: InstanceId,
    /// Its frame on the chassis body, at its middle with the spring at
    /// rest length.
    frame: Pose,
    steers: bool,
    driven: bool,
    brakes: bool,
    /// Its `SuspensionDamping`, before [`drive`] limits it.
    damping: f32,
    /// Its `Friction`, before the ground's grip scales it.
    friction: f32,
    /// Where it is on the car, in the first wheel's frame: to the right
    /// (+X) and along (-Z is forward).
    across: f32,
    along: f32,
    /// The part moved to it, and that part's body.
    part: Option<(InstanceId, RigidBodyHandle)>,
    /// How that part is turned on the wheel (`WheelPartOrientation`).
    part_turn: Quat,
}

/// How far a wheel has rolled and steered, in radians, and how much of its
/// `Friction` the ground under it last left it. Not saved.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rolling {
    rotation: f32,
    steering: f32,
    grip: f32,
    /// Where its spring was fixed on the car last step: a wheel moved on
    /// it (a bus kneeling) wakes a car that's asleep.
    fixed_at: Vec3,
}

impl Default for Rolling {
    fn default() -> Self {
        Self {
            rotation: 0.0,
            steering: 0.0,
            grip: 1.0,
            fixed_at: Vec3::ZERO,
        }
    }
}

/// A VehicleSeat's gearbox and engine between steps, and what the seat
/// shows. Not saved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Engine {
    /// -1 reverse, 0 none yet, 1 and up the forward gears.
    gear: i32,
    /// Seconds left of a gear change.
    shifting: f32,
    rpm: f32,
    /// Units a second along the way the car faces.
    speed: f32,
}

/// Every VehicleSeat in the Workspace whose part is in a moving body, with
/// the wheels on that body. A second seat in the same car does nothing.
pub(crate) fn read(
    world: &World,
    parts: &BTreeMap<InstanceId, Body>,
    bodies: &RigidBodySet,
    rolling: &BTreeMap<InstanceId, Rolling>,
    steering_homes: &mut BTreeMap<InstanceId, Pose>,
) -> Vec<Vehicle> {
    let wheels: Vec<InstanceId> =
        world.all_below(world.workspace(), |class| class == ClassName::VehicleWheel);
    let mechanisms: Vec<InstanceId> =
        world.all_below(world.workspace(), |class| class == ClassName::Mechanism);
    // Dry and bare roads need no look at the car.
    let target = Some(WeatherTarget::of(world))
        .filter(|target| target.wetness > 0.0 || target.cover > 0.0 || has_weather_volumes(world));
    let mut vehicles: Vec<Vehicle> = Vec::new();
    for seat in world.all_below(world.workspace(), |class| class == ClassName::VehicleSeat) {
        let Some(instance) = world.get(seat) else {
            continue;
        };
        let Some(body) = parts.get(&seat) else {
            continue;
        };
        let chassis = body.body;
        let moving = bodies.get(chassis).is_some_and(|b| b.is_dynamic());
        if !moving || vehicles.iter().any(|v| v.chassis == chassis) {
            continue;
        }
        let mut vehicle = Vehicle {
            seat,
            chassis,
            controller: DynamicRayCastVehicleController::new(chassis),
            wheels: Vec::new(),
            wheel_bodies: HashSet::new(),
            groups: body.seen.groups,
            drive: Drive::read(world, instance),
            pivot: 0.0,
            wheelbase: 0.0,
            axles: Vec::new(),
            weather: WeatherGrip::at(world, target.as_ref(), instance),
            steering_wheel: read_steering_wheel(instance, parts, bodies, chassis, steering_homes),
            riders: Vec::new(),
        };
        if let Some(wheel) = &vehicle.steering_wheel {
            vehicle.wheel_bodies.insert(wheel.body);
        }
        vehicle.riders = mechanisms
            .iter()
            .filter_map(|&id| read_rider(world, parts, bodies, chassis, id, steering_homes))
            .collect();
        for rider in &vehicle.riders {
            vehicle.wheel_bodies.insert(rider.body);
        }
        let mut found: Vec<Wheel> = wheels
            .iter()
            .filter_map(|&id| read_wheel(world, parts, chassis, id))
            .collect();
        place_on_car(&mut found);
        for wheel in found {
            let kept = rolling.get(&wheel.id).copied();
            vehicle.add(world, wheel, kept);
        }
        vehicle.measure();
        vehicles.push(vehicle);
    }
    vehicles
}

impl Drive {
    fn read(world: &World, seat: &axcenity_core::Instance) -> Self {
        let number = |name: &str| {
            seat.property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(0.0)
        };
        // A driver destroyed in the seat (a script took the character
        // away) leaves it empty, so its car is held again.
        let occupied = seat
            .property("Occupant")
            .and_then(Value::as_instance)
            .is_some_and(|driver| world.contains(driver));
        let throttle = number("Throttle").clamp(-1.0, 1.0);
        let steer = number("Steer").clamp(-1.0, 1.0);
        let hand_brake = seat.property("HandBrake").and_then(Value::as_bool) == Some(true);
        let idle_rpm = number("IdleRpm").max(0.0);
        Self {
            throttle,
            // Steer right (positive) turns the wheels clockwise from above.
            steering: -steer * number("SteerAngle").clamp(0.0, 89.0).to_radians(),
            turn_speed: number("TurnSpeed").max(0.0).to_radians(),
            max_speed: number("MaxSpeed").max(0.0),
            torque: number("Torque").max(0.0),
            hold: hand_brake || (!occupied && throttle == 0.0),
            gears: number("Gears").clamp(0.0, 12.0) as u32,
            idle_rpm,
            redline_rpm: number("RedlineRpm").max(idle_rpm + 1.0),
            ackermann: number("Ackermann").clamp(0.0, 1.0),
            // A seat made before it has none: steer fully at any speed.
            steer_at_speed: seat
                .property("SteerAtSpeed")
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(1.0)
                .clamp(0.0, 1.0),
            anti_roll: number("AntiRoll").max(0.0),
            // A seat made before it has none: rapier's own 0.1.
            body_roll: seat
                .property("BodyRoll")
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(0.1)
                .clamp(0.0, 1.0),
            brake_strength: number("BrakeStrength").max(0.0),
        }
    }
}

/// The seat's `SteeringWheel`, if it's a part alone in its own body; its
/// place on the chassis is the one it had when first seen there.
fn read_steering_wheel(
    seat: &axcenity_core::Instance,
    parts: &BTreeMap<InstanceId, Body>,
    bodies: &RigidBodySet,
    chassis: RigidBodyHandle,
    homes: &mut BTreeMap<InstanceId, Pose>,
) -> Option<SteeringWheel> {
    let part = seat
        .property("SteeringWheel")
        .and_then(Value::as_instance)?;
    let body = parts.get(&part).filter(|body| body.root)?.body;
    if body == chassis {
        return None;
    }
    let home = match homes.get(&part) {
        Some(home) => *home,
        None => {
            let on = bodies.get(chassis)?.position().inverse() * *bodies.get(body)?.position();
            homes.insert(part, on);
            on
        }
    };
    let ratio = seat
        .property("SteeringRatio")
        .and_then(Value::as_number)
        .map(|n| n as f32)
        .filter(|n| n.is_finite())
        .unwrap_or(0.0);
    Some(SteeringWheel {
        part,
        body,
        home,
        ratio,
    })
}

/// The part Mechanism `id` moves, if its Pivot is an Attachment on
/// `chassis` and the part is alone in its own body. Its place on the
/// moved pivot is the one it had when first seen there (kept in `homes`).
fn read_rider(
    world: &World,
    parts: &BTreeMap<InstanceId, Body>,
    bodies: &RigidBodySet,
    chassis: RigidBodyHandle,
    id: InstanceId,
    homes: &mut BTreeMap<InstanceId, Pose>,
) -> Option<Rider> {
    let mechanism = world.get(id)?;
    let part = mechanism.parent()?;
    let body = parts.get(&part).filter(|body| body.root)?.body;
    if body == chassis {
        return None;
    }
    let attachment = world.get(mechanism.property("Pivot").and_then(Value::as_instance)?)?;
    let on = parts
        .get(&attachment.parent()?)
        .filter(|on| on.body == chassis)?;
    let pivot = if on.root {
        local_pose(attachment)?
    } else {
        on.offset * local_pose(attachment)?
    };
    let number = |name: &str| {
        mechanism
            .property(name)
            .and_then(Value::as_number)
            .filter(|n| n.is_finite())
            .unwrap_or(0.0) as f32
    };
    let amount = number("Openness") * number("OpenAmount");
    let slide = matches!(
        mechanism.property("Motion"),
        Some(Value::EnumItem(item)) if item.item == "Slide"
    );
    // As the gameplay system moves it: round the pivot's X axis, or along it.
    let moved = if slide {
        Pose::from_parts(Vec3::X * amount, Quat::IDENTITY)
    } else {
        Pose::from_parts(Vec3::ZERO, Quat::from_rotation_x(amount.to_radians()))
    };
    let offset = match homes.get(&part) {
        Some(offset) => *offset,
        None => {
            let on_car = bodies.get(chassis)?.position().inverse() * *bodies.get(body)?.position();
            let offset = (pivot * moved).inverse() * on_car;
            homes.insert(part, offset);
            offset
        }
    };
    Some(Rider {
        part,
        body,
        pivot,
        moved,
        offset,
    })
}

/// A VehicleWheel on a part of `chassis`.
fn read_wheel(
    world: &World,
    parts: &BTreeMap<InstanceId, Body>,
    chassis: RigidBodyHandle,
    id: InstanceId,
) -> Option<Wheel> {
    let wheel = world.get(id)?;
    let on = parts.get(&wheel.parent()?)?;
    if on.body != chassis {
        return None;
    }
    let flag = |name| wheel.property(name).and_then(Value::as_bool) == Some(true);
    let part = wheel
        .property("WheelPart")
        .and_then(Value::as_instance)
        // A part alone in its body: one welded into the car moves with it
        // already, and one welded to others can't be placed by itself.
        .and_then(|part| Some((part, parts.get(&part).filter(|body| body.root)?.body)))
        .filter(|(_, body)| *body != chassis);
    let number = |name: &str| {
        wheel
            .property(name)
            .and_then(Value::as_number)
            .map(|n| n as f32)
            .filter(|n| n.is_finite())
            .unwrap_or(0.0)
            .max(0.0)
    };
    Some(Wheel {
        id,
        frame: on.offset * local_pose(wheel)?,
        friction: number("Friction"),
        across: 0.0,
        along: 0.0,
        steers: flag("Steers"),
        driven: flag("Driven"),
        brakes: flag("Brakes"),
        damping: number("SuspensionDamping"),
        part,
        part_turn: wheel
            .property("WheelPartOrientation")
            .and_then(Value::as_vector3)
            .filter(|v| crate::finite(*v))
            .map_or(Quat::IDENTITY, crate::orientation_to_quat),
    })
}

/// Sets each wheel's place on the car, in the first wheel's frame (the
/// car's own, since a car's wheels all face the same way).
fn place_on_car(wheels: &mut [Wheel]) {
    let Some(turn) = wheels.first().map(|wheel| wheel.frame.rotation.inverse()) else {
        return;
    };
    for wheel in wheels {
        let at = turn * wheel.frame.translation;
        wheel.across = at.x;
        wheel.along = at.z;
    }
}

impl Vehicle {
    /// Finds the line the car turns round and pairs the wheels into
    /// axles, once its wheels are added.
    fn measure(&mut self) {
        let average = |pick: &dyn Fn(&Wheel) -> bool| {
            let (sum, count) = self
                .wheels
                .iter()
                .filter(|wheel| pick(wheel))
                .fold((0.0, 0), |(sum, count), wheel| {
                    (sum + wheel.along, count + 1)
                });
            (count > 0).then(|| sum / count as f32)
        };
        let fixed = average(&|wheel| !wheel.steers);
        let all = average(&|_| true).unwrap_or(0.0);
        self.pivot = fixed.unwrap_or(all);
        // Forward is -Z, so the steering wheels ahead are further down Z.
        self.wheelbase = average(&|wheel| wheel.steers).map_or(0.0, |front| self.pivot - front);
        // Two wheels side by side: about the same distance along the car,
        // on either side of its middle. Each wheel is in one axle at most.
        let mut taken = vec![false; self.wheels.len()];
        for i in 0..self.wheels.len() {
            if taken[i] {
                continue;
            }
            let a = &self.wheels[i];
            let partner = (i + 1..self.wheels.len())
                .filter(|&j| !taken[j])
                .filter(|&j| {
                    let b = &self.wheels[j];
                    (a.along - b.along).abs() < 0.5 && (a.across * b.across) < 0.0
                })
                .min_by(|&j, &k| {
                    let d = |n: usize| (self.wheels[n].along - a.along).abs();
                    d(j).total_cmp(&d(k))
                });
            if let Some(j) = partner {
                taken[i] = true;
                taken[j] = true;
                let left_first = if a.across < self.wheels[j].across {
                    (i, j)
                } else {
                    (j, i)
                };
                self.axles.push(left_first);
            }
        }
    }

    /// The angle `wheel` heads for (radians, positive left) when the car
    /// as a whole steers `steering`: with Ackermann, round the point on
    /// the line of the fixed wheels that the middle of the car turns
    /// round, so a wheel nearer that point turns tighter.
    fn wheel_steering(&self, wheel: &Wheel, steering: f32) -> f32 {
        if !wheel.steers {
            return 0.0;
        }
        let ackermann = self.drive.ackermann;
        if ackermann == 0.0 || steering == 0.0 || self.wheelbase.abs() < 0.01 {
            return steering;
        }
        // The middle of the car turns round a point `wheelbase / tan`
        // to the left (right for negative steering) of the pivot line; a
        // wheel `across` to the right is that much further from it.
        let tan = steering.tan();
        let ahead = self.pivot - wheel.along;
        let out = self.wheelbase + wheel.across * tan;
        if out * self.wheelbase <= 0.0 {
            // Past the turning point: keep the plain angle.
            return steering;
        }
        let own = (ahead * tan / out).atan();
        steering + (own - steering) * ackermann
    }

    fn add(&mut self, world: &World, wheel: Wheel, rolling: Option<Rolling>) {
        let Some(instance) = world.get(wheel.id) else {
            return;
        };
        let number = |name: &str, min: f32| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(min)
                .max(min)
        };
        let radius = number("Radius", 0.05);
        let rest = number("SuspensionRestLength", 0.0);
        let damping = wheel.damping;
        let tuning = WheelTuning {
            suspension_stiffness: number("SuspensionStiffness", 0.0),
            suspension_compression: damping,
            suspension_damping: damping,
            // It may squash all the way up to where it's fixed on.
            max_suspension_travel: rest,
            side_friction_stiffness: SIDE_GRIP,
            friction_slip: number("Friction", 0.0),
            // Set from the car's weight before each step.
            max_suspension_force: 0.0,
        };
        let turn = wheel.frame.rotation;
        let up = turn * Vec3::Y;
        let added = self.controller.add_wheel(
            wheel.frame.translation + up * rest,
            -up,
            turn * Vec3::X,
            rest,
            radius,
            &tuning,
        );
        let rolling = rolling.unwrap_or_default();
        added.rotation = rolling.rotation;
        added.steering = rolling.steering;
        if let Some((_, body)) = wheel.part {
            self.wheel_bodies.insert(body);
        }
        self.wheels.push(wheel);
    }
}

/// Before a fixed step: pushes, steers and brakes each car's wheels and
/// lets the controller add their springs' and tyres' impulses to its body,
/// then its anti-roll bars'. Keeps each car's gearbox in `engines`.
pub(crate) fn drive(
    rapier: &mut PhysicsWorld,
    vehicles: &mut [Vehicle],
    rolling: &mut BTreeMap<InstanceId, Rolling>,
    engines: &mut BTreeMap<InstanceId, Engine>,
) {
    let dt = STEP_SECONDS as f32;
    let gravity = rapier.gravity.length();
    let pull = rapier.gravity * dt;
    for vehicle in vehicles {
        let respring =
            vehicle
                .controller
                .wheels()
                .iter()
                .zip(&vehicle.wheels)
                .any(|(state, wheel)| {
                    rolling
                        .get(&wheel.id)
                        .is_some_and(|r| r.fixed_at != state.chassis_connection_point_cs)
                });
        if respring && let Some(body) = rapier.bodies.get_mut(vehicle.chassis) {
            body.wake_up(true);
        }
        let Some(body) = rapier.bodies.get(vehicle.chassis) else {
            continue;
        };
        let drive = vehicle.drive;
        let rotation = body.position().rotation;
        let velocity = body.linvel();
        let frame = vehicle
            .wheels
            .first()
            .map_or(Quat::IDENTITY, |wheel| wheel.frame.rotation);
        let up = rotation * (frame * Vec3::Y);
        let forward = rotation * (frame * Vec3::NEG_Z);
        let speed = forward.dot(velocity);
        // Less steering the faster it goes, down to SteerAtSpeed's share at
        // MaxSpeed.
        let fast = if drive.max_speed > 0.0 {
            (speed.abs() / drive.max_speed).min(1.0)
        } else {
            0.0
        };
        let steering = drive.steering * (1.0 + (drive.steer_at_speed - 1.0) * fast);
        let targets: Vec<f32> = vehicle
            .wheels
            .iter()
            .map(|wheel| vehicle.wheel_steering(wheel, steering))
            .collect();
        let turning = vehicle
            .controller
            .wheels()
            .iter()
            .zip(&targets)
            .any(|(state, &target)| state.steering != target);
        let engine = engines.entry(vehicle.seat).or_default();
        let Some(body) = rapier.bodies.get_mut(vehicle.chassis) else {
            continue;
        };
        if drive.throttle != 0.0 || turning {
            body.wake_up(true);
        } else if body.is_sleeping() {
            // A car at rest stays asleep: its springs add nothing then.
            engine.speed = 0.0;
            engine.rpm = if drive.gears > 0 || drive.throttle != 0.0 {
                drive.idle_rpm
            } else {
                engine.rpm.min(drive.idle_rpm)
            };
            continue;
        }
        let mass = body.mass();
        // The tyres hold against the slope gravity is about to pull the
        // car down this step, not only against how fast it moves now, or a
        // braked car would creep downhill a step's pull at a time.
        let downhill = pull - up * pull.dot(up);
        body.set_linvel(velocity + downhill, false);
        // Throttle against the way it rolls is the brakes, with them.
        let braking =
            drive.brake_strength > 0.0 && drive.throttle * speed < 0.0 && speed.abs() > HOLD_SPEED;
        let push = if braking {
            engine.speed = speed;
            0.0
        } else {
            engine.push(&drive, speed, dt)
        };
        let count = |pick: fn(&Wheel) -> bool| vehicle.wheels.iter().filter(|w| pick(w)).count();
        let (driven, braking_wheels) = (count(|w| w.driven), count(|w| w.brakes));
        let all = vehicle.wheels.len();
        let (pose, center) = (*body.position(), body.center_of_mass());
        let inverse_inertia = body.mass_properties().effective_world_inv_inertia;
        for ((state, wheel), &target) in vehicle
            .controller
            .wheels_mut()
            .iter_mut()
            .zip(&vehicle.wheels)
            .zip(&targets)
        {
            // The springs' damping works a step at a time, so too much
            // overshoots and the car rocks harder each step. Each wheel
            // takes out at most its share of how fast the car moves along
            // its spring there: how much depends on how easily the car
            // turns about that point (a narrow car rolls easily).
            let along = rotation * state.direction_cs;
            let arm = (pose * state.chassis_connection_point_cs - center).cross(along);
            let give = 1.0 / mass + arm.dot(inverse_inertia * arm);
            let most = 1.0 / (all as f32 * mass * dt * give);
            state.damping_compression = wheel.damping.min(most);
            state.damping_relaxation = wheel.damping.min(most);
            let step = drive.turn_speed * dt;
            state.steering += (target - state.steering).clamp(-step, step);
            state.max_suspension_force = mass * gravity * MAX_SPRING_WEIGHTS;
            state.roll_influence = drive.body_roll;
            state.engine_force = 0.0;
            if wheel.driven && push != 0.0 {
                state.engine_force = push * mass / driven as f32;
            }
            state.brake = if braking {
                mass * drive.brake_strength * drive.throttle.abs() * dt / all as f32
            } else if drive.hold && wheel.brakes {
                mass * HOLD_DECELERATION * dt / braking_wheels as f32
            } else {
                mass * ROLLING_DECELERATION * dt / all as f32
            };
        }
        // Each tyre grips as the ground it was last on lets it, and the
        // weather on it unless a roof keeps the weather off.
        let weather = if vehicle.weather.grip < 1.0 {
            let roofed = *vehicle
                .weather
                .roofed
                .get_or_insert_with(|| roof_over(rapier, vehicle.chassis));
            if roofed { 1.0 } else { vehicle.weather.grip }
        } else {
            1.0
        };
        for (state, wheel) in vehicle
            .controller
            .wheels_mut()
            .iter_mut()
            .zip(&vehicle.wheels)
        {
            let grip = rolling.get(&wheel.id).map_or(1.0, |r| r.grip);
            state.friction_slip = wheel.friction * grip * weather;
        }
        let wheel_bodies = &vehicle.wheel_bodies;
        let predicate = |_, collider: &rapier3d::prelude::Collider| {
            collider
                .parent()
                .is_none_or(|body| !wheel_bodies.contains(&body))
        };
        let filter = QueryFilter::default()
            .exclude_rigid_body(vehicle.chassis)
            .exclude_sensors()
            .groups(vehicle.groups.interaction())
            .predicate(&predicate);
        let queries = rapier.broad_phase.as_query_pipeline_mut(
            rapier.narrow_phase.query_dispatcher(),
            &mut rapier.bodies,
            &mut rapier.colliders,
            filter,
        );
        vehicle.controller.update_vehicle(dt, queries);
        let grounded = vehicle
            .controller
            .wheels()
            .iter()
            .filter(|wheel| wheel.raycast_info().is_in_contact)
            .count();
        if let Some(body) = rapier.bodies.get_mut(vehicle.chassis) {
            let mut velocity = body.linvel();
            // The tyres only slow sliding; a held car that has all but
            // stopped with most of its wheels down stays where it is.
            let along_ground = velocity - up * velocity.dot(up);
            if drive.hold && grounded * 2 > all && along_ground.length() < HOLD_SPEED {
                velocity -= along_ground;
            }
            body.set_linvel(velocity - downhill, false);
            anti_roll(vehicle, body, mass, dt);
        }
        for (state, wheel) in vehicle.controller.wheels().iter().zip(&vehicle.wheels) {
            let info = state.raycast_info();
            let ground = info
                .ground_object
                .filter(|_| info.is_in_contact)
                .and_then(|collider| rapier.colliders.get(collider));
            let kept = rolling.get(&wheel.id).map_or(1.0, |r| r.grip);
            rolling.insert(
                wheel.id,
                Rolling {
                    rotation: state.rotation,
                    steering: state.steering,
                    // In the air it keeps the last ground's.
                    grip: ground.map_or(kept, |collider| surface_grip(collider.friction())),
                    fixed_at: state.chassis_connection_point_cs,
                },
            );
        }
    }
}

/// What a car's wheels press on: the ground's collider, where, and the
/// push on it (the spring's force, into the ground).
pub(crate) type GroundLoad = (ColliderHandle, Vec3, Vec3);

/// What each car's wheels press on in the last step, by seat, with its
/// chassis, for loads on what they drive over (destruction D1).
pub(crate) fn ground_loads(
    vehicles: &[Vehicle],
) -> Vec<(InstanceId, RigidBodyHandle, Vec<GroundLoad>)> {
    vehicles
        .iter()
        .map(|vehicle| {
            let mut loads = Vec::new();
            for state in vehicle.controller.wheels() {
                let info = state.raycast_info();
                let (Some(ground), true) = (info.ground_object, info.is_in_contact) else {
                    continue;
                };
                let force = state.wheel_suspension_force;
                if force.is_finite() && force > 0.0 {
                    loads.push((
                        ground,
                        info.contact_point_ws,
                        -info.contact_normal_ws * force,
                    ));
                }
            }
            (vehicle.seat, vehicle.chassis, loads)
        })
        .collect()
}

/// The chassis of every car, to wake them when what they stand on breaks.
pub(crate) fn chassis(vehicles: &[Vehicle]) -> impl Iterator<Item = RigidBodyHandle> + '_ {
    vehicles.iter().map(|vehicle| vehicle.chassis)
}

/// Whether something solid stands over `chassis`, within [`ROOF_REACH`]
/// straight up from its middle: a garage, a bridge, a carport.
fn roof_over(rapier: &PhysicsWorld, chassis: RigidBodyHandle) -> bool {
    let Some(at) = rapier.bodies.get(chassis).map(|body| body.center_of_mass()) else {
        return false;
    };
    // Only what's anchored is a roof: the driver, the car's wheels and
    // anything it carries aren't.
    let filter = QueryFilter::only_fixed().exclude_sensors();
    let queries = rapier.broad_phase.as_query_pipeline(
        rapier.narrow_phase.query_dispatcher(),
        &rapier.bodies,
        &rapier.colliders,
        filter,
    );
    queries
        .cast_ray(&Ray::new(at, Vec3::Y), ROOF_REACH, true)
        .is_some()
}

/// Whether the world has a WeatherVolume, which can wet or snow a road
/// under a Weather that's dry.
fn has_weather_volumes(world: &World) -> bool {
    !world
        .all_below(world.workspace(), |class| class == ClassName::WeatherVolume)
        .is_empty()
}

/// How much of a tyre's `Friction` ground of this friction leaves it.
fn surface_grip(friction: f32) -> f32 {
    if !friction.is_finite() {
        return 1.0;
    }
    (friction.max(0.0) / PLASTIC_FRICTION).clamp(LEAST_GRIP, MOST_GRIP)
}

/// Each axle's anti-roll bar: the side squashed more is pushed up at its
/// wheel, the other side down by as much, so the car leans less in a turn
/// and keeps the same weight on the ground.
fn anti_roll(vehicle: &Vehicle, body: &mut rapier3d::prelude::RigidBody, mass: f32, dt: f32) {
    let stiffness = vehicle.drive.anti_roll;
    if stiffness == 0.0 {
        return;
    }
    let states = vehicle.controller.wheels();
    for &(left, right) in &vehicle.axles {
        let (a, b) = (&states[left], &states[right]);
        if !a.raycast_info().is_in_contact && !b.raycast_info().is_in_contact {
            continue;
        }
        let squashed = |state: &rapier3d::control::Wheel| {
            state.suspension_rest_length - state.raycast_info().suspension_length
        };
        // Like the springs, no stiffer than the springs themselves, or it
        // pushes the car over the other way within a step.
        let stiffness = stiffness.min(a.suspension_stiffness.min(b.suspension_stiffness));
        let force = stiffness * mass * (squashed(a) - squashed(b));
        let up = -(body.position().rotation * a.direction_cs);
        let impulse = up * force * dt;
        body.apply_impulse_at_point(impulse, a.raycast_info().hard_point_ws, false);
        body.apply_impulse_at_point(-impulse, b.raycast_info().hard_point_ws, false);
    }
}

impl Engine {
    /// The push the driven wheels give this step, in units a second
    /// squared (negative backward), from the seat's Throttle at `speed`
    /// along the car, moving the gearbox on by `dt`.
    fn push(&mut self, drive: &Drive, speed: f32, dt: f32) -> f32 {
        self.speed = speed;
        let throttle = drive.throttle;
        let span = drive.redline_rpm - drive.idle_rpm;
        if drive.gears == 0 {
            // No gearbox: a steady push, less the closer it gets to
            // MaxSpeed (as cars always drove).
            self.gear = if speed > HOLD_SPEED || (throttle > 0.0 && speed > -HOLD_SPEED) {
                1
            } else if speed < -HOLD_SPEED || throttle < 0.0 {
                -1
            } else {
                0
            };
            let share = if drive.max_speed > 0.0 {
                (speed.abs() / drive.max_speed).min(1.0)
            } else {
                0.0
            };
            self.rpm = drive.idle_rpm + span * share.max(throttle.abs() * 0.3);
            if throttle == 0.0 {
                return 0.0;
            }
            // Pushing the way it rolls gives less near MaxSpeed.
            let room = if speed * throttle > 0.0 && drive.max_speed > 0.0 {
                (1.0 - speed.abs() / drive.max_speed).max(0.0)
            } else if drive.max_speed > 0.0 {
                1.0
            } else {
                0.0
            };
            return drive.torque * throttle * room;
        }
        let gears = drive.gears as i32;
        // Into gear: forward for forward Throttle unless it still rolls
        // back, reverse for backward Throttle once it has all but stopped.
        if throttle > 0.0 && self.gear <= 0 && speed > -HOLD_SPEED {
            self.gear = 1;
        } else if throttle < 0.0 && self.gear >= 0 && speed < HOLD_SPEED {
            self.gear = -1;
        } else if self.gear == 0 && speed.abs() > HOLD_SPEED {
            // Rolling without Throttle yet: the gear it rolls in.
            self.gear = if speed < 0.0 { -1 } else { 1 };
        }
        if self.gear == 0 {
            self.rpm = drive.idle_rpm;
            return 0.0;
        }
        let ratio = gear_ratio(drive.gears, self.gear);
        // The engine turns with the wheels, never slower than idle; at a
        // standstill with Throttle the clutch lets it rev up.
        let turning = if drive.max_speed > 0.0 {
            drive.redline_rpm * speed.abs() / drive.max_speed * ratio
        } else {
            drive.redline_rpm
        };
        let launch = drive.idle_rpm + span * 0.5 * throttle.abs();
        // Rolled faster than the gear goes (downhill, mid-shift), it stays
        // at the redline: the limiter holds it there.
        self.rpm = turning.max(launch).clamp(drive.idle_rpm, drive.redline_rpm);
        if self.shifting > 0.0 {
            self.shifting = (self.shifting - dt).max(0.0);
            return 0.0;
        }
        if self.gear >= 1 {
            let share = turning / drive.redline_rpm;
            if share > SHIFT_UP && self.gear < gears {
                self.gear += 1;
                self.shifting = SHIFT_SECONDS;
                return 0.0;
            }
            if share < SHIFT_DOWN && self.gear > 1 {
                self.gear -= 1;
                self.shifting = SHIFT_SECONDS;
                return 0.0;
            }
        }
        if throttle == 0.0 || (throttle > 0.0) != (self.gear > 0) {
            return 0.0;
        }
        // The rev limiter: no push at the redline.
        if turning >= drive.redline_rpm {
            return 0.0;
        }
        let first = gear_ratio(drive.gears, 1);
        drive.torque * torque_curve(self.rpm / drive.redline_rpm) * ratio / first * throttle
    }
}

/// How many times faster the engine turns than in the top gear, in `gear`
/// of `gears` (reverse is as short as first). The ratios are spread evenly
/// on a log scale, first gear [`SPREAD_PER_GEAR`] more for each gear.
fn gear_ratio(gears: u32, gear: i32) -> f32 {
    if gears <= 1 {
        return 1.0;
    }
    let spread = (1.0 + SPREAD_PER_GEAR * (gears - 1) as f32).min(MOST_SPREAD);
    let gear = gear.unsigned_abs().clamp(1, gears);
    spread.powf((gears - gear) as f32 / (gears - 1) as f32)
}

/// The engine's torque at `share` of its redline, as a share of its peak:
/// rising to the peak at 60% and falling a little toward the redline.
fn torque_curve(share: f32) -> f32 {
    let off = (share - 0.6) / 0.6;
    (1.0 - 0.45 * off * off).clamp(0.4, 1.0)
}

/// Once per frame, after the last step: writes each car's seat's `Speed`,
/// `Gear` and `Rpm` where they changed (Speed to a hundredth, Rpm to a
/// whole number, so a parked car writes nothing).
pub(crate) fn write_seats(
    world: &mut World,
    parts: &mut BTreeMap<InstanceId, Body>,
    vehicles: &[Vehicle],
    engines: &BTreeMap<InstanceId, Engine>,
) {
    for vehicle in vehicles {
        let Some(engine) = engines.get(&vehicle.seat) else {
            continue;
        };
        let Some(seat) = parts.get_mut(&vehicle.seat) else {
            continue;
        };
        let values = [
            ("Speed", (f64::from(engine.speed) * 100.0).round() / 100.0),
            ("Gear", f64::from(engine.gear)),
            ("Rpm", f64::from(engine.rpm).round()),
        ];
        let id = vehicle.seat;
        let changed = world.get(id).is_some_and(|instance| {
            values
                .iter()
                .any(|(name, n)| instance.property(name) != Some(&Value::Number(*n)))
        });
        if changed {
            crate::own_write(world, id, &mut seat.revision, |world| {
                for (name, n) in values {
                    let _ = world.set_property(id, name, Value::Number(n));
                }
            });
        }
    }
}

/// Each wheel's part and steering wheel, with its car's body.
pub(crate) fn wheel_parts(
    vehicles: &[Vehicle],
) -> impl Iterator<Item = (RigidBodyHandle, InstanceId)> + '_ {
    vehicles.iter().flat_map(|vehicle| {
        vehicle
            .wheels
            .iter()
            .filter_map(|wheel| wheel.part.map(|(part, _)| part))
            .chain(vehicle.steering_wheel.map(|wheel| wheel.part))
            .chain(vehicle.riders.iter().map(|rider| rider.part))
            .map(|part| (vehicle.chassis, part))
    })
}

/// After a fixed step: moves each wheel's body to where its wheel is now,
/// and notes the pose in `placed` (the last step's pose wins) for
/// [`write_wheels`] to copy into the world once the frame's steps are done.
pub(crate) fn place_wheels(
    bodies: &mut RigidBodySet,
    vehicles: &[Vehicle],
    placed: &mut BTreeMap<InstanceId, Pose>,
) {
    for vehicle in vehicles {
        let Some(chassis) = bodies.get(vehicle.chassis) else {
            continue;
        };
        let chassis = *chassis.position();
        let turn = chassis.rotation;
        for (state, wheel) in vehicle.controller.wheels().iter().zip(&vehicle.wheels) {
            let Some((part, handle)) = wheel.part else {
                continue;
            };
            // How long its spring is is only known once the controller has
            // run this frame; a sleeping car's wheels stay where they are.
            if state.raycast_info().hard_point_ws == Vec3::ZERO {
                continue;
            }
            // Where the car is after the step, not before it.
            let center = chassis * state.chassis_connection_point_cs
                + turn * state.direction_cs * state.raycast_info().suspension_length;
            // Rolling forward (-Z) turns the top of the wheel forward.
            let rotation = turn
                * wheel.frame.rotation
                * Quat::from_rotation_y(state.steering)
                * Quat::from_rotation_x(-state.rotation)
                * wheel.part_turn;
            let pose = Pose::from_parts(center, rotation);
            if let Some(body) = bodies.get_mut(handle)
                && *body.position() != pose
            {
                body.set_position(pose, false);
            }
            placed.insert(part, pose);
        }
        if let Some(steering_wheel) = &vehicle.steering_wheel {
            place_steering_wheel(bodies, vehicle, steering_wheel, chassis, placed);
        }
        for rider in &vehicle.riders {
            let pose = chassis * rider.pivot * rider.moved * rider.offset;
            if let Some(body) = bodies.get_mut(rider.body)
                && *body.position() != pose
            {
                body.set_position(pose, false);
            }
            placed.insert(rider.part, pose);
        }
    }
}

/// Turns a car's steering wheel to match its steering wheels (left, the
/// positive way, turns it anticlockwise as the driver sees it).
fn place_steering_wheel(
    bodies: &mut RigidBodySet,
    vehicle: &Vehicle,
    steering_wheel: &SteeringWheel,
    chassis: Pose,
    placed: &mut BTreeMap<InstanceId, Pose>,
) {
    let states = vehicle.controller.wheels();
    // A sleeping car's wheels stay where they are, and so does this.
    if states
        .iter()
        .all(|state| state.raycast_info().hard_point_ws == Vec3::ZERO)
    {
        return;
    }
    let (sum, count) = states
        .iter()
        .zip(&vehicle.wheels)
        .filter(|(_, wheel)| wheel.steers)
        .fold((0.0, 0u32), |(sum, count), (state, _)| {
            (sum + state.steering, count + 1)
        });
    let steering = if count > 0 { sum / count as f32 } else { 0.0 };
    let turn = Pose::from_parts(
        Vec3::ZERO,
        Quat::from_rotation_z(steering * steering_wheel.ratio),
    );
    let pose = chassis * steering_wheel.home * turn;
    if let Some(body) = bodies.get_mut(steering_wheel.body)
        && *body.position() != pose
    {
        body.set_position(pose, false);
    }
    placed.insert(steering_wheel.part, pose);
}

/// Once per frame, after the write-back: moves each wheel's part to the
/// pose [`place_wheels`] last gave it, and remembers what it wrote so the
/// move isn't taken for a script's.
pub(crate) fn write_wheels(
    world: &mut World,
    parts: &mut BTreeMap<InstanceId, Body>,
    placed: &BTreeMap<InstanceId, Pose>,
) {
    for (&part, pose) in placed {
        let Some(wheel_part) = parts.get_mut(&part) else {
            continue;
        };
        let (position, orientation) = (
            to_vector3(pose.translation),
            quat_to_orientation(pose.rotation),
        );
        let seen = &mut wheel_part.seen;
        if seen.position == position && seen.orientation == orientation {
            continue;
        }
        seen.position = position;
        seen.orientation = orientation;
        crate::own_write(world, part, &mut wheel_part.revision, |world| {
            let _ = world.set_property(part, "Position", Value::Vector3(position));
            let _ = world.set_property(part, "Orientation", Value::Vector3(orientation));
        });
    }
}
