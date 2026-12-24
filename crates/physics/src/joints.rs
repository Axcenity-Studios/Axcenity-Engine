//! Joints (Phase 36): HingeConstraint, BallSocketConstraint,
//! PrismaticConstraint, CylindricalConstraint, SpringConstraint,
//! RopeConstraint and RodConstraint each join `Attachment0` to
//! `Attachment1` with one rapier impulse joint between their parts' bodies.
//!
//! The joint's frames are the attachments' frames on their bodies, so a
//! hinge turns and a prismatic slides along `Attachment0`'s X axis (its
//! `Axis`), rapier's free axis. A spring, rope or rod couples the three
//! linear axes, so its limits and motor act on the distance between the
//! attachments.
//!
//! A Spring actuator pulls a hinge back toward its `TargetAngle` (or a
//! slide toward its `TargetPosition`) with rapier's force-based spring, and
//! friction on a free axis is a still-standing motor with that much torque
//! or force at most (a door closer, a stiff drawer runner).
//!
//! A joint is made again when its bodies change (an assembly was rebuilt)
//! and updated in place when only its properties change. Servos and winches
//! are driven before every step: a servo holds a setpoint that moves toward
//! its target at its speed, and a winch pays the rope out at its speed, or
//! reels it in with a motor that pulls the load at its speed (with at most
//! its force) while the rope shortens behind it.
//!
//! Phase 42: a joint, or a WeldConstraint, with a `BreakForce` or
//! `BreakTorque` breaks when the force or torque holding it together goes
//! past it: physics turns it off and reports it for `Broken`. A breakable
//! weld isn't part of an assembly; it's a fixed joint between two bodies,
//! so there is a force to measure.
//!
//! A ball socket's two parts don't collide, unless its `CollideBeyond` is
//! above 0: then they do everywhere farther than that from the joint, so
//! an upper arm stays out of the chest it hangs from (see [`Apart`]).

use std::collections::{BTreeMap, HashMap};

use axcenity_core::{ClassName, Instance, InstanceId, Value, Vector3, World};
use rapier3d::dynamics::{
    GenericJoint, GenericJointBuilder, ImpulseJointHandle, JointAxesMask, JointAxis, MotorModel,
};
use rapier3d::glamx::Vec3;
use rapier3d::math::Pose;
use rapier3d::pipeline::PhysicsWorld;
use rapier3d::prelude::{ActiveHooks, ContactModificationContext, RigidBodyHandle};

use crate::{Body, STEP_SECONDS, orientation_to_quat, to_vec3};

/// How hard a motor holds its speed: rapier's velocity "damping". High
/// enough that a motor keeps its speed under load, up to its max torque.
const MOTOR_DAMPING: f32 = 1.0e8;

/// How stiffly a servo holds its setpoint, in force (or torque) per unit
/// (or radian): stiff enough to be a hard constraint, up to its max force.
/// With no damping it closes the whole gap each step, so a servo holding a
/// load sags by only a tenth of a degree or so.
const SERVO_STIFFNESS: f32 = 1.0e9;
const SERVO_DAMPING: f32 = 0.0;

/// How far a joint held by friction can be pushed from where it stopped
/// (radians, units) before it slips and the hold moves to where it is.
const SLIP_ANGLE: f32 = 0.01;
const SLIP_DISTANCE: f32 = 0.01;

/// How much shorter than its rope a winch's load can be and still count as
/// hanging on it, in units.
const WINCH_SLACK: f32 = 0.25;

/// One constraint's joint in the simulation.
pub(crate) struct Joint {
    handle: ImpulseJointHandle,
    bodies: (RigidBodyHandle, RigidBodyHandle),
    /// The joint as its properties describe it, before servos and winches
    /// change it each step. When the properties give something else, the
    /// joint is updated.
    built: GenericJoint,
    /// What to drive before each step.
    drive: Drive,
    /// Where its servos and winch are now.
    setpoints: Setpoints,
    /// What breaks it.
    strength: Strength,
    /// How near the joint its parts don't collide, in units, when they do
    /// farther away (a ball socket's `CollideBeyond`); 0 when they never do.
    apart: f32,
}

/// The most force (mass times units a second squared) and torque a joint
/// takes before it breaks: infinite for one that never does.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Strength {
    force: f32,
    torque: f32,
}

impl Strength {
    /// A constraint's `BreakForce` and `BreakTorque`, where 0 (or less, or
    /// NaN) is never.
    fn of(constraint: &Instance) -> Self {
        let limit = |name| match constraint.property(name).and_then(Value::as_number) {
            Some(n) if n > 0.0 => n as f32,
            _ => f32::INFINITY,
        };
        Self {
            force: limit("BreakForce"),
            torque: limit("BreakTorque"),
        }
    }

    fn breaks(self) -> bool {
        self.force.is_finite() || self.torque.is_finite()
    }
}

/// Where a joint's servos and winch have got to. A servo's setpoint moves
/// toward its target at its speed, and the joint holds it there; a winch's
/// rope length is reeled toward its target.
#[derive(Clone, Copy, Debug, Default)]
struct Setpoints {
    /// Radians, from where the joint was when the servo started.
    turn: Option<f32>,
    /// Units, likewise.
    slide: Option<f32>,
    /// Units, from the rope's `Length` when the winch started.
    reeled: Option<f32>,
}

/// What a joint's servos and winch want, read from its properties.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Drive {
    /// Turning to an angle (radians) at up to a speed (radians a second).
    turn: Option<Servo>,
    /// Sliding to a position (units) at up to a speed (units a second).
    slide: Option<Servo>,
    /// Holding still against turning, or sliding, with friction: the
    /// setpoint is where the joint stopped, and follows it while it slips.
    turn_held: bool,
    slide_held: bool,
    winch: Option<Winch>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Servo {
    target: f32,
    speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Winch {
    /// The rope's `Length`, where the winch starts.
    length: f32,
    target: f32,
    speed: f32,
    force: f32,
}

/// The joint a constraint describes, and what to drive on it.
struct Described {
    data: GenericJoint,
    drive: Drive,
    apart: f32,
}

/// The constraints in `world` that hold two parts with bodies, by ID:
/// joints, and welds that can break.
fn constraints(world: &World) -> Vec<InstanceId> {
    // Any order: `sync` sorts them by ID into its map.
    world
        .all_where(|class| class.is_joint() || class == ClassName::WeldConstraint)
        .filter(|&id| {
            world.is_descendant_of(id, world.workspace())
                && world
                    .get(id)
                    .is_some_and(|i| i.class().is_joint() || is_breakable_weld(i))
        })
        .collect()
}

/// True for a WeldConstraint with a `BreakForce` or `BreakTorque`: physics
/// holds its parts with a joint rather than in one assembly.
pub(crate) fn is_breakable_weld(constraint: &Instance) -> bool {
    constraint.class() == ClassName::WeldConstraint && Strength::of(constraint).breaks()
}

/// Makes, updates and removes joints to match the enabled constraints,
/// waking the bodies of each one that changed.
pub(crate) fn sync(
    world: &World,
    rapier: &mut PhysicsWorld,
    parts: &BTreeMap<InstanceId, Body>,
    joints: &mut BTreeMap<InstanceId, Joint>,
) {
    let mut wanted = BTreeMap::new();
    for id in constraints(world) {
        let constraint = world.get(id).expect("listed");
        let Some((bodies, frames)) = ends(world, constraint, parts) else {
            continue;
        };
        let strength = Strength::of(constraint);
        // A weld holds its parts where they were when it was made, not
        // where they've sagged to since.
        if let Some(joint) = joints.get(&id)
            && joint.bodies == bodies
            && constraint.class() == ClassName::WeldConstraint
        {
            let kept = Described {
                data: joint.built,
                drive: Drive::default(),
                apart: 0.0,
            };
            wanted.insert(id, (bodies, kept, strength));
            continue;
        }
        if let Some(described) = describe(constraint, frames) {
            wanted.insert(id, (bodies, described, strength));
        }
    }
    // Joints whose constraint is gone or disabled, or whose bodies changed.
    joints.retain(|id, joint| {
        let keep = wanted
            .get(id)
            .is_some_and(|(bodies, ..)| *bodies == joint.bodies)
            && rapier.impulse_joints.get(joint.handle).is_some();
        if !keep {
            // Its body may be gone already, taking the joint with it.
            rapier.impulse_joints.remove(joint.handle, true);
        }
        keep
    });
    for (id, (bodies, described, strength)) in wanted {
        match joints.get_mut(&id) {
            Some(joint) => {
                joint.strength = strength;
                joint.apart = described.apart;
                if joint.built != described.data {
                    if let Some(live) = rapier.impulse_joints.get_mut(joint.handle, true) {
                        live.data = described.data;
                    }
                    joint.built = described.data;
                }
                // A servo or winch that starts (again) starts from here.
                let (old, new) = (joint.drive, described.drive);
                let points = &mut joint.setpoints;
                if old.turn.is_some() != new.turn.is_some() || old.turn_held != new.turn_held {
                    points.turn = None;
                }
                if old.slide.is_some() != new.slide.is_some() || old.slide_held != new.slide_held {
                    points.slide = None;
                }
                if old.winch.map(|w| w.length) != new.winch.map(|w| w.length) {
                    points.reeled = new.winch.map(|winch| winch.length);
                }
                joint.drive = new;
            }
            None => {
                let handle = rapier
                    .impulse_joints
                    .insert(bodies.0, bodies.1, described.data, true);
                joints.insert(
                    id,
                    Joint {
                        handle,
                        bodies,
                        built: described.data,
                        drive: described.drive,
                        setpoints: Setpoints {
                            reeled: described.drive.winch.map(|winch| winch.length),
                            ..Setpoints::default()
                        },
                        strength,
                        apart: described.apart,
                    },
                );
            }
        }
    }
}

/// After a step: removes each joint that held with more than its
/// `BreakForce` or `BreakTorque`, turns its constraint off in `world`, and
/// returns the constraints that broke, in ID order.
///
/// rapier keeps the impulse each locked axis and limit gave in the step's
/// last substep, in the joint's own axes, so the force is the linear ones'
/// length over a substep's time, and the torque the angular ones'. Motors
/// don't count: a motor pushing at its max doesn't break its joint.
pub(crate) fn break_overloaded(
    world: &mut World,
    rapier: &mut PhysicsWorld,
    joints: &mut BTreeMap<InstanceId, Joint>,
) -> Vec<InstanceId> {
    let substeps = rapier.integration_parameters.num_solver_iterations.max(1);
    let dt = STEP_SECONDS as f32 / substeps as f32;
    let mut broken = Vec::new();
    for (&id, joint) in joints.iter() {
        if !joint.strength.breaks() {
            continue;
        }
        let Some(live) = rapier.impulse_joints.get(joint.handle) else {
            continue;
        };
        let mut impulse = [0.0f32; 6];
        for (axis, total) in impulse.iter_mut().enumerate() {
            *total = live.impulses[axis] + live.data.limits[axis].impulse;
        }
        let length = |axes: &[f32]| axes.iter().map(|a| a * a).sum::<f32>().sqrt();
        let force = length(&impulse[..3]) / dt;
        let torque = length(&impulse[3..]) / dt;
        if force > joint.strength.force || torque > joint.strength.torque {
            broken.push(id);
        }
    }
    for id in &broken {
        if let Some(joint) = joints.remove(id) {
            rapier.impulse_joints.remove(joint.handle, true);
        }
        // Off, so the next sync doesn't join it again.
        let _ = world.set_property(*id, "Enabled", Value::Bool(false));
    }
    broken
}

/// Moves each servo's setpoint and each winch's rope length on by a step,
/// and sets the joints to hold them.
pub(crate) fn drive(rapier: &mut PhysicsWorld, joints: &mut BTreeMap<InstanceId, Joint>) {
    let dt = STEP_SECONDS as f32;
    for joint in joints.values_mut() {
        let drive = joint.drive;
        if drive == Drive::default() {
            continue;
        }
        let Some(live) = rapier.impulse_joints.get(joint.handle) else {
            continue;
        };
        let (Some(body1), Some(body2)) = (
            rapier.bodies.get(joint.bodies.0),
            rapier.bodies.get(joint.bodies.1),
        ) else {
            continue;
        };
        let frame1 = body1.position() * live.data.local_frame1;
        let frame2 = body2.position() * live.data.local_frame2;
        let mut data = live.data;
        let points = &mut joint.setpoints;
        if let Some(servo) = drive.turn {
            let at = points.turn.unwrap_or_else(|| angle(frame1, frame2));
            let step = wrap(servo.target - at).clamp(-servo.speed * dt, servo.speed * dt);
            let at = wrap(at + step);
            points.turn = Some(at);
            let motor = &mut data.motors[JointAxis::AngX as usize];
            (motor.target_pos, motor.target_vel) = (at, step / dt);
        }
        if let Some(servo) = drive.slide {
            let at = points.slide.unwrap_or_else(|| offset(frame1, frame2));
            let step = (servo.target - at).clamp(-servo.speed * dt, servo.speed * dt);
            let at = at + step;
            points.slide = Some(at);
            let motor = &mut data.motors[JointAxis::LinX as usize];
            (motor.target_pos, motor.target_vel) = (at, step / dt);
        }
        if drive.turn_held {
            let at = angle(frame1, frame2);
            let held = points
                .turn
                .filter(|held| wrap(at - held).abs() < SLIP_ANGLE);
            let held = held.unwrap_or(at);
            points.turn = Some(held);
            let motor = &mut data.motors[JointAxis::AngX as usize];
            (motor.target_pos, motor.target_vel) = (held, 0.0);
        }
        if drive.slide_held {
            let at = offset(frame1, frame2);
            let held = points
                .slide
                .filter(|held| (at - held).abs() < SLIP_DISTANCE);
            let held = held.unwrap_or(at);
            points.slide = Some(held);
            let motor = &mut data.motors[JointAxis::LinX as usize];
            (motor.target_pos, motor.target_vel) = (held, 0.0);
        }
        if let (Some(winch), Some(reeled)) = (drive.winch, points.reeled.as_mut()) {
            let length = (frame2.translation - frame1.translation).length();
            let step = winch.speed * dt;
            let taut = length >= *reeled - WINCH_SLACK;
            let pulling = winch.target < *reeled && taut;
            if winch.target > *reeled {
                // Paying out.
                *reeled = (*reeled + step).min(winch.target);
            } else if taut {
                // Reeling in a load: the motor below pulls it, with at most
                // the winch's force, and the rope shortens as far as the
                // load has come, so it holds the load where it got to.
                *reeled = reeled.min(length.max(winch.target));
            } else {
                // Reeling in slack.
                *reeled = (*reeled - step).max(winch.target);
            }
            data.limits[JointAxis::LinX as usize].max = reeled.max(0.0);
            let motor = &mut data.motors[JointAxis::LinX as usize];
            if pulling {
                data.motor_axes |= JointAxesMask::LIN_X;
                (motor.target_vel, motor.damping) = (-winch.speed, MOTOR_DAMPING);
                (motor.max_force, motor.model) = (max_force(winch.force), MotorModel::ForceBased);
            } else {
                data.motor_axes.remove(JointAxesMask::LIN_X);
            }
        }
        if data != live.data
            && let Some(live) = rapier.impulse_joints.get_mut(joint.handle, true)
        {
            live.data = data;
        }
    }
}

impl Joint {
    /// The two bodies it joins.
    pub(crate) fn bodies(&self) -> (RigidBodyHandle, RigidBodyHandle) {
        self.bodies
    }

    /// Its frames on its two bodies, where they are in the world now.
    pub(crate) fn frames(&self, rapier: &PhysicsWorld) -> Option<(Pose, Pose)> {
        let live = rapier.impulse_joints.get(self.handle)?;
        let body1 = rapier.bodies.get(self.bodies.0)?;
        let body2 = rapier.bodies.get(self.bodies.1)?;
        Some((
            body1.position() * live.data.local_frame1,
            body2.position() * live.data.local_frame2,
        ))
    }
}

/// The bodies an enabled constraint joins, and its attachments' frames on
/// them. `None` if it's disabled, an attachment isn't on a part with a
/// body, or both are on the same body (welded together).
fn ends(
    world: &World,
    constraint: &Instance,
    parts: &BTreeMap<InstanceId, Body>,
) -> Option<((RigidBodyHandle, RigidBodyHandle), (Pose, Pose))> {
    if constraint.property("Enabled") != Some(&Value::Bool(true)) {
        return None;
    }
    if constraint.class() == ClassName::WeldConstraint {
        // The parts are held where they are now, about the point halfway
        // between their middles, which is where its torque is measured.
        let part = |name| parts.get(&constraint.property(name)?.as_instance()?);
        let (part0, part1) = (part("Part0")?, part("Part1")?);
        let (pose0, pose1) = (part0.seen.pose(), part1.seen.pose());
        let middle = Pose::from_parts(
            (pose0.translation + pose1.translation) / 2.0,
            pose0.rotation,
        );
        let frame0 = part0.offset * (pose0.inverse() * middle);
        let frame1 = part1.offset * (pose1.inverse() * middle);
        return (part0.body != part1.body).then_some(((part0.body, part1.body), (frame0, frame1)));
    }
    let end = |name| {
        let attachment = constraint.property(name)?.as_instance()?;
        let (part, local) = attachment_on_part(world, attachment)?;
        let body = parts.get(&part)?;
        Some((body.body, body.offset * local))
    };
    let (body0, frame0) = end("Attachment0")?;
    let (body1, frame1) = end("Attachment1")?;
    (body0 != body1).then_some(((body0, body1), (frame0, frame1)))
}

/// The part an Attachment is on, and its pose on the part.
pub(crate) fn attachment_on_part(world: &World, id: InstanceId) -> Option<(InstanceId, Pose)> {
    let attachment = world.get(id)?;
    if attachment.class() != ClassName::Attachment {
        return None;
    }
    let part = attachment.parent()?;
    let class = world.get(part)?.class();
    if !class.is_base_part() {
        return None;
    }
    Some((part, local_pose(attachment)?))
}

/// An Attachment's (or VehicleWheel's) `Position` and `Orientation` on
/// its part, if finite.
pub(crate) fn local_pose(attachment: &Instance) -> Option<Pose> {
    let vector = |name| attachment.property(name).and_then(Value::as_vector3);
    let (position, orientation) = (vector("Position")?, vector("Orientation")?);
    crate::finite(position).then_some(())?;
    crate::finite(orientation).then_some(())?;
    Some(Pose::from_parts(
        to_vec3(position),
        orientation_to_quat(orientation),
    ))
}

/// The angles (radians) a ball socket's motors aim for to hold the turn
/// `target` from Attachment0's frame to Attachment1's: its twist about X,
/// then its swing's ways about Y and Z with the twist taken out, as the
/// vendored solver reads a joint (`angle_parts`, `vendor/README.md`).
fn targets_of(target: rapier3d::glamx::Quat) -> [f32; 3] {
    let q = if target.w < 0.0 { -target } else { target };
    let (w, x, y, z) = (q.w, q.x, q.y, q.z);
    let angle = |sin: f32, cos: f32| 2.0 * sin.atan2(cos);
    [
        angle(x, w),
        angle(w * y - x * z, w * w + x * x),
        angle(w * z + x * y, w * w + x * x),
    ]
}

/// The joint a constraint's properties describe between `frames`, or
/// `None` for a class that isn't a joint.
fn describe(constraint: &Instance, (frame0, frame1): (Pose, Pose)) -> Option<Described> {
    let number = |name: &str| {
        constraint
            .property(name)
            .and_then(Value::as_number)
            .map(|n| n as f32)
            .filter(|n| !n.is_nan())
            .unwrap_or(0.0)
    };
    let flag = |name: &str| constraint.property(name).and_then(Value::as_bool) == Some(true);
    let actuator = |name: &str| match constraint.property(name) {
        Some(Value::EnumItem(item)) => item.item.as_str(),
        _ => "None",
    };
    let force = |name: &str| max_force(number(name));
    let locked = match constraint.class() {
        ClassName::HingeConstraint => JointAxesMask::LOCKED_REVOLUTE_AXES,
        ClassName::BallSocketConstraint => JointAxesMask::LOCKED_SPHERICAL_AXES,
        ClassName::PrismaticConstraint => JointAxesMask::LOCKED_PRISMATIC_AXES,
        ClassName::CylindricalConstraint => {
            JointAxesMask::LIN_Y
                | JointAxesMask::LIN_Z
                | JointAxesMask::ANG_Y
                | JointAxesMask::ANG_Z
        }
        ClassName::SpringConstraint | ClassName::RopeConstraint | ClassName::RodConstraint => {
            JointAxesMask::empty()
        }
        ClassName::WeldConstraint => JointAxesMask::LOCKED_FIXED_AXES,
        _ => return None,
    };
    let mut joint = GenericJointBuilder::new(locked)
        .local_frame1(frame0)
        .local_frame2(frame1)
        .build();
    let mut drive = Drive::default();
    let degrees = |name: &str| number(name).to_radians();

    // Turning around the axis: hinges, and cylindrical constraints.
    let turn_actuator = match constraint.class() {
        ClassName::HingeConstraint => Some(("LimitsEnabled", "ActuatorType")),
        ClassName::CylindricalConstraint => Some(("AngularLimitsEnabled", "AngularActuatorType")),
        _ => None,
    };
    if let Some((limits, actuator_name)) = turn_actuator {
        if flag(limits) {
            joint.set_limits(
                JointAxis::AngX,
                ordered(degrees("LowerAngle"), degrees("UpperAngle")),
            );
        }
        match actuator(actuator_name) {
            "Motor" => {
                joint
                    .set_motor_velocity(JointAxis::AngX, number("AngularVelocity"), MOTOR_DAMPING)
                    .set_motor_model(JointAxis::AngX, MotorModel::ForceBased)
                    .set_motor_max_force(JointAxis::AngX, force("MotorMaxTorque"));
            }
            "Servo" => {
                joint
                    .set_motor(JointAxis::AngX, 0.0, 0.0, SERVO_STIFFNESS, SERVO_DAMPING)
                    .set_motor_model(JointAxis::AngX, MotorModel::ForceBased)
                    .set_motor_max_force(JointAxis::AngX, force("ServoMaxTorque"));
                drive.turn = Some(Servo {
                    target: wrap(degrees("TargetAngle")),
                    speed: number("AngularSpeed").max(0.0),
                });
            }
            "Spring" => spring(
                &mut joint,
                JointAxis::AngX,
                wrap(degrees("TargetAngle")),
                [number("AngularStiffness"), number("AngularDamping")],
            ),
            _ => drive.turn_held = friction(&mut joint, JointAxis::AngX, number("AngularFriction")),
        }
    }

    // Sliding along the axis: prismatic and cylindrical constraints.
    if matches!(
        constraint.class(),
        ClassName::PrismaticConstraint | ClassName::CylindricalConstraint
    ) {
        if flag("LimitsEnabled") {
            joint.set_limits(
                JointAxis::LinX,
                ordered(number("LowerLimit"), number("UpperLimit")),
            );
        }
        match actuator("ActuatorType") {
            "Motor" => {
                joint
                    .set_motor_velocity(JointAxis::LinX, number("Velocity"), MOTOR_DAMPING)
                    .set_motor_model(JointAxis::LinX, MotorModel::ForceBased)
                    .set_motor_max_force(JointAxis::LinX, force("MotorMaxForce"));
            }
            "Servo" => {
                joint
                    .set_motor(JointAxis::LinX, 0.0, 0.0, SERVO_STIFFNESS, SERVO_DAMPING)
                    .set_motor_model(JointAxis::LinX, MotorModel::ForceBased)
                    .set_motor_max_force(JointAxis::LinX, force("ServoMaxForce"));
                drive.slide = Some(Servo {
                    target: number("TargetPosition"),
                    speed: number("Speed").max(0.0),
                });
            }
            "Spring" => spring(
                &mut joint,
                JointAxis::LinX,
                number("TargetPosition"),
                [number("Stiffness"), number("Damping")],
            ),
            _ => drive.slide_held = friction(&mut joint, JointAxis::LinX, number("Friction")),
        }
    }

    match constraint.class() {
        ClassName::BallSocketConstraint => {
            let swing = flag("SwingLimitsEnabled");
            if swing {
                // Each way on its own (a hip that swings far forward but
                // little back): rapier's two other angular axes, unlinked.
                // Leaning toward +Y is a positive turn about Z; toward +Z
                // a negative one about Y.
                let up_down = [-degrees("SwingDownAngle"), degrees("SwingUpAngle")];
                let right_left = [-degrees("SwingRightAngle"), degrees("SwingLeftAngle")];
                joint.set_limits(JointAxis::AngZ, ordered(up_down[0], up_down[1]));
                joint.set_limits(JointAxis::AngY, ordered(right_left[0], right_left[1]));
            } else if flag("LimitsEnabled") {
                // A real cone (Phase 41): the angle between the attachments'
                // X axes, not each of its two ways on its own, which let a
                // limb stick where both were near their limits.
                let lean = degrees("UpperAngle").abs().min(std::f32::consts::PI);
                joint.coupled_axes |= JointAxesMask::ANG_Y | JointAxesMask::ANG_Z;
                joint.set_limits(JointAxis::AngY, [0.0, lean]);
            }
            if flag("TwistLimitsEnabled") && swing {
                // Unlinked, rapier measures each axis from its range's
                // middle itself; turning the frame would turn the swing
                // limits' directions with it.
                joint.set_limits(
                    JointAxis::AngX,
                    ordered(degrees("TwistLowerAngle"), degrees("TwistUpperAngle")),
                );
            } else if flag("TwistLimitsEnabled") {
                // rapier measures the cone's two ways as parts of the whole
                // turn, so a twist far from 0 (a knee bent 140°) stretches
                // them and the cone fights it. The twist is measured from
                // the middle of its range instead, by turning Attachment0's
                // frame there (Phase 41).
                let [lower, upper] =
                    ordered(degrees("TwistLowerAngle"), degrees("TwistUpperAngle"));
                let middle = (lower + upper) / 2.0;
                joint.set_local_frame1(frame0 * Pose::rotation(Vec3::X * middle));
                joint.set_limits(JointAxis::AngX, [lower - middle, upper - middle]);
            }
            // Stiffness and damping: a force-based spring toward the frames
            // lined up (no turn), on each axis rapier can drive. It can't
            // drive the cone's two linked ones, so with the cone only the
            // twist has them.
            let stiffness = number("AngularStiffness").max(0.0);
            let damping = number("AngularDamping").max(0.0);
            if stiffness > 0.0 || damping > 0.0 {
                // The spring pulls toward `TargetOrientation`: Attachment1's
                // frame turned that far from Attachment0's, read each way as
                // the limits read it (twist about X, then the swing).
                let target = constraint
                    .property("TargetOrientation")
                    .and_then(Value::as_vector3)
                    .filter(|o| crate::finite(*o))
                    .map_or([0.0; 3], |o| targets_of(orientation_to_quat(o)));
                for (index, (axis, mask)) in [
                    (JointAxis::AngX, JointAxesMask::ANG_X),
                    (JointAxis::AngY, JointAxesMask::ANG_Y),
                    (JointAxis::AngZ, JointAxesMask::ANG_Z),
                ]
                .into_iter()
                .enumerate()
                {
                    if !joint.coupled_axes.contains(mask) {
                        joint
                            .set_motor(axis, target[index], 0.0, stiffness, damping)
                            .set_motor_model(axis, MotorModel::ForceBased);
                    }
                }
            }
        }
        ClassName::SpringConstraint => {
            joint.coupled_axes = JointAxesMask::LIN_AXES;
            joint
                .set_motor_position(
                    JointAxis::LinX,
                    number("FreeLength").max(0.0),
                    number("Stiffness").max(0.0),
                    number("Damping").max(0.0),
                )
                .set_motor_model(JointAxis::LinX, MotorModel::ForceBased);
            let min = number("MinLength").max(0.0);
            joint.set_limits(JointAxis::LinX, ordered(min, number("MaxLength").max(min)));
        }
        ClassName::RopeConstraint => {
            joint.coupled_axes = JointAxesMask::LIN_AXES;
            let length = number("Length").max(0.0);
            joint.set_limits(JointAxis::LinX, [0.0, length]);
            if flag("WinchEnabled") {
                drive.winch = Some(Winch {
                    length,
                    target: number("WinchTarget").max(0.0),
                    speed: number("WinchSpeed").max(0.0),
                    force: number("WinchForce").max(0.0),
                });
            }
        }
        ClassName::RodConstraint => {
            joint.coupled_axes = JointAxesMask::LIN_AXES;
            let length = number("Length").max(0.0);
            joint.set_limits(JointAxis::LinX, [length, length]);
        }
        _ => {}
    }
    // Parts on a hinge, ball socket, prismatic or cylindrical constraint
    // often overlap (an axle in a wheel, a door in its frame), so they
    // don't collide with each other. Ropes, rods and springs still do, and
    // a ball socket's parts away from it when it says so (see `Apart`).
    let apart = match constraint.class() {
        ClassName::BallSocketConstraint => number("CollideBeyond").max(0.0),
        _ => 0.0,
    };
    joint.set_contacts_enabled(locked.is_empty() || apart > 0.0);
    Some(Described {
        data: joint,
        drive,
        apart,
    })
}

/// A spring on `axis` toward `rest` with `[stiffness, damping]`: rapier's
/// force-based spring. Nothing when both are 0, since rapier would make
/// that a rigid lock rather than no spring at all.
fn spring(joint: &mut GenericJoint, axis: JointAxis, rest: f32, [stiffness, damping]: [f32; 2]) {
    let (stiffness, damping) = (stiffness.max(0.0), damping.max(0.0));
    if stiffness > 0.0 || damping > 0.0 {
        joint
            .set_motor_position(axis, rest, stiffness, damping)
            .set_motor_model(axis, MotorModel::ForceBased);
    }
}

/// Friction on a free axis: a stiff position motor with at most `amount`
/// torque (or force), held where the joint stopped ([`drive`] moves the
/// setpoint along while it slips). So it stays put until pushed harder
/// than that, then drags with that much while it moves. A velocity motor
/// wouldn't do: under a steady load (an arm's weight) it creeps. Returns
/// whether there is any (more than 0).
fn friction(joint: &mut GenericJoint, axis: JointAxis, amount: f32) -> bool {
    let held = amount > 0.0;
    if held {
        joint
            .set_motor(axis, 0.0, 0.0, SERVO_STIFFNESS, SERVO_DAMPING)
            .set_motor_model(axis, MotorModel::ForceBased)
            .set_motor_max_force(axis, max_force(amount));
    }
    held
}

/// `[a, b]` smallest first.
fn ordered(a: f32, b: f32) -> [f32; 2] {
    [a.min(b), a.max(b)]
}

/// A max force or torque: infinite (`math.huge`) is as much as there is,
/// and less than nothing is nothing.
fn max_force(n: f32) -> f32 {
    n.clamp(0.0, f32::MAX)
}

/// An angle in radians brought into -π..π.
pub(crate) fn wrap(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

/// How far `frame2` is turned from `frame1` around `frame1`'s X axis, in
/// radians from -π to π.
pub(crate) fn angle(frame1: Pose, frame2: Pose) -> f32 {
    let turn = frame1.rotation.inverse() * frame2.rotation;
    // The twist around X of the relative turn.
    wrap(2.0 * turn.x.atan2(turn.w))
}

/// How far `frame2` is from `frame1` along `frame1`'s X axis, in units.
pub(crate) fn offset(frame1: Pose, frame2: Pose) -> f32 {
    (frame2.translation - frame1.translation).dot(frame1.rotation * Vec3::X)
}

/// `CurrentAngle` (degrees), `CurrentPosition` and `CurrentLength` (units)
/// of the constraint `id`, worked out from where its attachments are now:
/// the name is one of [`CURRENT`], and the class has it. `None` otherwise,
/// and 0 while an attachment isn't on a part.
pub fn current(world: &World, id: InstanceId, name: &str) -> Option<f64> {
    let constraint = world.get(id)?;
    if !has_current(constraint.class(), name) {
        return None;
    }
    let frame = |name| {
        let attachment = constraint.property(name)?.as_instance()?;
        let (part, local) = attachment_on_part(world, attachment)?;
        let part = world.get(part)?;
        let vector = |name| part.property(name).and_then(Value::as_vector3);
        let pose = Pose::from_parts(
            to_vec3(vector("Position")?),
            orientation_to_quat(vector("Orientation")?),
        );
        Some(pose * local)
    };
    let (Some(frame0), Some(frame1)) = (frame("Attachment0"), frame("Attachment1")) else {
        return Some(0.0);
    };
    let value = match name {
        "CurrentAngle" => angle(frame0, frame1).to_degrees(),
        "CurrentPosition" => offset(frame0, frame1),
        _ => (frame1.translation - frame0.translation).length(),
    };
    Some(f64::from(value))
}

/// The read-only values scripts can read from joints (see [`current`]).
pub const CURRENT: [&str; 3] = ["CurrentAngle", "CurrentPosition", "CurrentLength"];

/// Whether constraints of `class` have the read-only value `name`.
pub fn has_current(class: ClassName, name: &str) -> bool {
    matches!(
        (class, name),
        (
            ClassName::HingeConstraint | ClassName::CylindricalConstraint,
            "CurrentAngle"
        ) | (
            ClassName::PrismaticConstraint | ClassName::CylindricalConstraint,
            "CurrentPosition"
        ) | (
            ClassName::SpringConstraint | ClassName::RopeConstraint | ClassName::RodConstraint,
            "CurrentLength"
        )
    )
}

/// Where each attachment of a constraint is in the world, for drawing:
/// `None` unless both are on parts.
pub fn attachment_points(world: &World, id: InstanceId) -> Option<(Vector3, Vector3)> {
    let constraint = world.get(id)?;
    let point = |name| attachment_point(world, constraint.property(name)?.as_instance()?);
    Some((point("Attachment0")?, point("Attachment1")?))
}

/// Where an Attachment is in the world: `None` unless it's on a part.
pub fn attachment_point(world: &World, attachment: InstanceId) -> Option<Vector3> {
    let (part, local) = attachment_on_part(world, attachment)?;
    let part = world.get(part)?;
    let vector = |name| part.property(name).and_then(Value::as_vector3);
    let pose = Pose::from_parts(
        to_vec3(vector("Position")?),
        orientation_to_quat(vector("Orientation")?),
    );
    Some(crate::to_vector3((pose * local).translation))
}

/// The pairs of bodies whose joint lets them collide away from it (a ball
/// socket's `CollideBeyond`), found again each frame: by the pair (in
/// handle order), the body the joint's point is on, that point on it, and
/// how near it they don't collide.
///
/// rapier only has the two bodies collide or not, so they do, and the
/// contact hook ([`Self::modify`]) drops each contact within that distance
/// of the joint. A capsule upper arm overlaps the capsule chest it hangs
/// from at the shoulder, and pushing it out of there would fling it; its
/// far end, folded into the chest, is pushed back out.
#[derive(Default)]
pub(crate) struct Apart {
    pairs: HashMap<(RigidBodyHandle, RigidBodyHandle), (RigidBodyHandle, Vec3, f32)>,
}

impl Apart {
    /// Finds the pairs again from `joints`, and turns the contact hook on
    /// for their colliders. It isn't turned off for colliders no longer in
    /// a pair (a collider with weights needs it too; see `material`): for
    /// those the hook finds nothing to do.
    pub(crate) fn refresh(
        &mut self,
        rapier: &mut PhysicsWorld,
        joints: &BTreeMap<InstanceId, Joint>,
    ) {
        self.pairs.clear();
        for joint in joints.values().filter(|joint| joint.apart > 0.0) {
            let (one, two) = joint.bodies;
            let pivot = joint.built.local_frame1.translation;
            self.pairs
                .insert(ordered_pair(one, two), (one, pivot, joint.apart));
            for body in [one, two] {
                let Some(body) = rapier.bodies.get(body) else {
                    continue;
                };
                for &handle in body.colliders() {
                    if let Some(collider) = rapier.colliders.get_mut(handle) {
                        let hooks = collider.active_hooks() | ActiveHooks::MODIFY_SOLVER_CONTACTS;
                        collider.set_active_hooks(hooks);
                    }
                }
            }
        }
    }

    /// The contact hook. Two capsules (a ragdoll's bodies) touch as the
    /// first one, and the part of the second's axis farther than the
    /// distance from the joint, with its full radius: one contact, between
    /// their nearest points. Other shapes keep only the contacts that far
    /// from it.
    ///
    /// rapier keeps a pair's contacts without calling the hook again while
    /// the pair barely moves (our patch, vendor/README.md), which is fine
    /// here: contacts that barely moved are as near the joint as they were.
    pub(crate) fn modify(&self, context: &mut ContactModificationContext) {
        let (Some(one), Some(two)) = (context.rigid_body1, context.rigid_body2) else {
            return;
        };
        let Some(&(first, pivot, apart)) = self.pairs.get(&ordered_pair(one, two)) else {
            return;
        };
        let Some(body) = context.bodies.get(first) else {
            return;
        };
        let pivot = body.position() * pivot;
        let axis = |collider| {
            let collider = context.colliders.get(collider)?;
            let capsule = collider.shape().as_capsule()?;
            let at = |p| collider.position().transform_point(p);
            Some((at(capsule.segment.a), at(capsule.segment.b), capsule.radius))
        };
        let capsules = axis(context.collider1).zip(axis(context.collider2));
        let Some(manifold) = context.rigid_mut() else {
            return;
        };
        let Some(((a1, b1, r1), (a2, b2, r2))) = capsules else {
            manifold.solver_contacts.retain(|contact| {
                contact.anchor1.distance(pivot) > apart && contact.anchor2.distance(pivot) > apart
            });
            return;
        };
        // Only the second part's axis is cut: the arm's, not the chest's.
        let nearest = if one == first {
            beyond(a2, b2, pivot, apart)
                .map(|two| nearest_points((a1, b1), two))
                .min_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1)))
        } else {
            beyond(a1, b1, pivot, apart)
                .map(|one| nearest_points(one, (a2, b2)))
                .min_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1)))
        };
        let Some((p1, p2)) = nearest else {
            manifold.solver_contacts.clear();
            return;
        };
        let gap = p1.distance(p2) - r1 - r2;
        manifold.solver_contacts.truncate(1);
        let Some(contact) = manifold.solver_contacts.first_mut() else {
            return;
        };
        // Apart by more than rapier's own prediction would be, or so close
        // the axes cross (no direction to push): no contact.
        let normal = (p2 - p1).normalize_or_zero();
        if gap > r1.min(r2) || normal == Vec3::ZERO {
            manifold.solver_contacts.clear();
            return;
        }
        *manifold.normal = normal;
        contact.anchor1 = p1 + normal * r1;
        contact.anchor2 = p2 - normal * r2;
        contact.dist = gap;
    }
}

/// The parts of the segment from `a` to `b` farther than `apart` from
/// `pivot`: none, one or two segments.
fn beyond(a: Vec3, b: Vec3, pivot: Vec3, apart: f32) -> impl Iterator<Item = (Vec3, Vec3)> {
    let along = b - a;
    let at = |t: f32| a + along * t;
    // Where the line meets the sphere of `apart` round `pivot`: t² q + 2t h + c = 0.
    let (q, h, c) = (
        along.length_squared(),
        along.dot(a - pivot),
        (a - pivot).length_squared() - apart * apart,
    );
    let root = h * h - q * c;
    let pieces = if q <= f32::EPSILON || root <= 0.0 {
        // A point, or a line that misses the sphere: all in, or all out.
        [(c > 0.0).then_some((a, b)), None]
    } else {
        let (t0, t1) = ((-h - root.sqrt()) / q, (-h + root.sqrt()) / q);
        [
            (t0 > 0.0).then(|| (a, at(t0.min(1.0)))),
            (t1 < 1.0).then(|| (at(t1.max(0.0)), b)),
        ]
    };
    pieces.into_iter().flatten()
}

/// The nearest points of two segments, one on each (Ericson's *Real-Time
/// Collision Detection*, 5.1.9).
fn nearest_points((p1, q1): (Vec3, Vec3), (p2, q2): (Vec3, Vec3)) -> (Vec3, Vec3) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    let (s, t) = if a <= f32::EPSILON && e <= f32::EPSILON {
        (0.0, 0.0)
    } else if a <= f32::EPSILON {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= f32::EPSILON {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let s = if denom > f32::EPSILON {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let t = (b * s + f) / e;
            if t < 0.0 {
                ((-c / a).clamp(0.0, 1.0), 0.0)
            } else if t > 1.0 {
                (((b - c) / a).clamp(0.0, 1.0), 1.0)
            } else {
                (s, t)
            }
        }
    };
    (p1 + d1 * s, p2 + d2 * t)
}

fn ordered_pair(a: RigidBodyHandle, b: RigidBodyHandle) -> (RigidBodyHandle, RigidBodyHandle) {
    if a.into_raw_parts() <= b.into_raw_parts() {
        (a, b)
    } else {
        (b, a)
    }
}
