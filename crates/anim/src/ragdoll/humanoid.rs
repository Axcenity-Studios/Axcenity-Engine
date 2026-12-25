//! A humanoid's ragdoll, built from its body capsules and the anatomy
//! table: sixteen bodies shaped like its skin, as heavy as a body's parts
//! are, joined where its joints are and limited as far as they turn.
//!
//! - **Bodies** ([`crate::body_capsules`]): the hips, the belly (on the
//!   spine's first bone), the chest, the head, and each side's upper arm,
//!   forearm, hand, thigh, shin and foot, each the capsule fitted to its
//!   skin. Each weighs its share of the whole ([`weight_share`]), the whole
//!   being what the capsules hold at Plastic's density.
//! - **Joints** ([`crate::anatomy`]): elbows, knees and ankles are hinges;
//!   the shoulders are ball sockets in a 110° cone a little ahead of out
//!   ([`SHOULDER_CONE`]: a shoulder reaches as far up as ahead or out,
//!   which ways on their own can't hold), the upper arm colliding with the
//!   chest away from the shoulder ([`beside`]); the rest
//!   are ball sockets with each way limited on its own (forward and back,
//!   out and in, and twist), measured from neutral about the same axes
//!   inverse kinematics clamps to, with the twist about the bone. The
//!   chest's joint is the chest's and upper chest's together, at the chest
//!   bone; the head's is the neck's and head's together, at the base of
//!   the neck, so the head and neck swing as one from there. Every joint
//!   is damped by how heavy the part it moves is ([`DAMPING`]), so a limb
//!   or the head doesn't flop, and the
//!   spine's and neck's have a little muscle tone ([`TONE`]): a spring
//!   back toward straight.
//!
//! [`build`] returns `None` for a skeleton without these parts (or a joint
//! the table can't find), and the ragdoll is built the older way.

use std::collections::HashMap;

use axcenity_assets::{Model, Rig};
use axcenity_core::{
    ClassName, EnumItem, InstanceId, PartType, PhysicalProperties, Value, Vector3, World,
};
use glam::{Mat4, Quat, Vec3};

use super::{BODY_PHYSICS, BONE_ATTACHMENT, clear, frame, local, make, orientation_of, to_vector3};
use crate::anatomy::{Anatomy, Found, Joint, Range};
use crate::body_capsules::{BodyCapsules, BodyPart};
use crate::retarget::Side;

/// How strongly each joint is damped: torque per radian a second, for each
/// unit of the moved part's moment of inertia about the joint. Its turn
/// against its parent slows by e (to about a third) in `1 / DAMPING`
/// seconds when nothing else pushes it: enough to stop a limb or the head
/// flopping and bouncing, not so much that a fall looks slowed.
pub(crate) const DAMPING: f32 = 6.0;

/// The spine's and the neck's muscle tone: how fast (radians a second) they
/// would spring back toward straight on their own. A fallen head rests on
/// the ground near straight on its neck instead of lolling to the end of
/// its reach, twisted, and the back doesn't fold like a hinge. Damped at
/// [`TONE_DAMPING`] of critical so it settles without bouncing.
pub(crate) const TONE: f32 = 10.0;
const TONE_DAMPING: f32 = 0.7;

/// The ragdoll's shoulder cone: its middle, level and this many degrees
/// ahead of straight out, and how far (degrees) the upper arm may lean
/// from it. Inverse kinematics' cone (`anatomy.rs`, 130° about half way
/// between ahead and out) lets an arm sweep down and across into the
/// chest, which a body's ribs stop. This one still reaches straight up,
/// ahead, out, down and 50° back from hanging, and across the chest to
/// about 10° past straight ahead, but less far in. What keeps an arm the
/// body falls on out of the chest is that the two collide away from the
/// shoulder ([`beside`]): joined parts don't otherwise (Paul's headset
/// test, 2026-12-24).
const SHOULDER_CENTRE: f32 = 25.0;
const SHOULDER_CONE: f32 = 110.0;

/// The bodies, parents first.
const PARTS: [BodyPart; 16] = [
    BodyPart::Hips,
    BodyPart::Waist,
    BodyPart::Chest,
    BodyPart::Head,
    BodyPart::UpperArm(Side::Left),
    BodyPart::Forearm(Side::Left),
    BodyPart::Hand(Side::Left),
    BodyPart::UpperArm(Side::Right),
    BodyPart::Forearm(Side::Right),
    BodyPart::Hand(Side::Right),
    BodyPart::Thigh(Side::Left),
    BodyPart::Shin(Side::Left),
    BodyPart::Foot(Side::Left),
    BodyPart::Thigh(Side::Right),
    BodyPart::Shin(Side::Right),
    BodyPart::Foot(Side::Right),
];

/// The share of a body's weight each part is (Dempster's segments, as
/// Winter's *Biomechanics and Motor Control of Human Movement* tabulates
/// them, rounded; the trunk split as thorax, abdomen and pelvis). They add
/// up to 1.
pub(crate) fn weight_share(part: BodyPart) -> f32 {
    match part {
        BodyPart::Hips => 0.142,
        BodyPart::Waist => 0.139,
        BodyPart::Chest => 0.216,
        BodyPart::Head => 0.081,
        BodyPart::UpperArm(_) => 0.028,
        BodyPart::Forearm(_) => 0.016,
        BodyPart::Hand(_) => 0.006,
        BodyPart::Thigh(_) => 0.100,
        BodyPart::Shin(_) => 0.0465,
        BodyPart::Foot(_) => 0.0145,
    }
}

/// The body each part hangs from (the chest from the hips when there's no
/// belly).
fn parent_of(part: BodyPart, has: impl Fn(BodyPart) -> bool) -> Option<BodyPart> {
    Some(match part {
        BodyPart::Hips => return None,
        BodyPart::Waist | BodyPart::Thigh(_) => BodyPart::Hips,
        BodyPart::Chest if has(BodyPart::Waist) => BodyPart::Waist,
        BodyPart::Chest => BodyPart::Hips,
        BodyPart::Head | BodyPart::UpperArm(_) => BodyPart::Chest,
        BodyPart::Forearm(side) => BodyPart::UpperArm(side),
        BodyPart::Hand(side) => BodyPart::Forearm(side),
        BodyPart::Shin(side) => BodyPart::Thigh(side),
        BodyPart::Foot(side) => BodyPart::Shin(side),
    })
}

/// The joint above a part: "Left" or "Right" in front for a limb's.
fn joint_name(part: BodyPart) -> String {
    let (side, name) = match part {
        BodyPart::Hips => (None, "Root"),
        BodyPart::Waist => (None, "Waist"),
        BodyPart::Chest => (None, "Chest"),
        BodyPart::Head => (None, "Neck"),
        BodyPart::UpperArm(side) => (Some(side), "Shoulder"),
        BodyPart::Forearm(side) => (Some(side), "Elbow"),
        BodyPart::Hand(side) => (Some(side), "Wrist"),
        BodyPart::Thigh(side) => (Some(side), "Hip"),
        BodyPart::Shin(side) => (Some(side), "Knee"),
        BodyPart::Foot(side) => (Some(side), "Ankle"),
    };
    match side {
        Some(Side::Left) => format!("Left{name}"),
        Some(Side::Right) => format!("Right{name}"),
        None => name.to_owned(),
    }
}

/// A ball socket's limits (degrees): forward, back, out, in, twist.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Swing {
    forward: f32,
    back: f32,
    out: f32,
    inward: f32,
    twist: f32,
}

/// What joins a body to its parent.
enum Kind {
    /// A ball socket about a joint's axes, `found` giving them.
    Swing(Found, Swing),
    /// The shoulder's cone ([`SHOULDER_CONE`]), with its twist (degrees).
    Shoulder(Found, f32),
    /// An elbow's or a knee's hinge, bending `bend.0..bend.1`.
    Hinge(Found, (f32, f32)),
}

/// The bones from below `top` down to `bone`, top first (empty if `top`
/// isn't above it).
fn chain(rig: &Rig, top: usize, bone: usize) -> Vec<usize> {
    let mut bones = vec![bone];
    let mut at = bone;
    while let Some(parent) = rig.bones[at].parent.filter(|&p| p < at) {
        if parent == top {
            bones.reverse();
            return bones;
        }
        bones.push(parent);
        at = parent;
    }
    Vec::new()
}

/// The joint above `bone` (below `top`, its parent body's bone), and the
/// bone it turns at. The trunk's and neck's joints are every joint between
/// added up, at the first of them; a limb's is its own.
fn joint_for(
    anatomy: &Anatomy,
    rig: &Rig,
    part: BodyPart,
    top: usize,
    bone: usize,
) -> Option<(usize, Kind)> {
    let summed = matches!(part, BodyPart::Waist | BodyPart::Chest | BodyPart::Head);
    if summed {
        let found: Vec<&Found> = chain(rig, top, bone)
            .into_iter()
            .filter_map(|b| anatomy.at_bone(b))
            .collect();
        let first = *found.first()?;
        let mut total = Swing::default();
        for joint in &found {
            let Range::Swing {
                forward,
                back,
                out,
                inward,
                twist,
            } = joint.joint.range()
            else {
                return None;
            };
            total.forward += forward;
            total.back += back;
            total.out += out;
            total.inward += inward;
            total.twist += twist;
        }
        return Some((first.bone, Kind::Swing(*first, total)));
    }
    let found = *anatomy.at_bone(bone)?;
    if let (Joint::Ankle(_), Range::Swing { forward, back, .. }) =
        (found.joint, found.joint.range())
    {
        // A hinge about the axis that tips the toes down: a foot planted
        // on the ground while the body falls over it held it by friction
        // against limits each way on their own, which gave way (rapier's
        // swing limits under a heavy contact), and the foot turned on its
        // side. Its little sideways give and tipping is left out.
        let axis = found.neutral.cross(found.forward).normalize_or_zero();
        let hinge = Found {
            neutral: axis,
            ..found
        };
        return Some((bone, Kind::Hinge(hinge, (-back, forward))));
    }
    let kind = match found.joint.range() {
        Range::Swing {
            forward,
            back,
            out,
            inward,
            twist,
        } => Kind::Swing(
            found,
            Swing {
                forward,
                back,
                out,
                inward,
                twist,
            },
        ),
        Range::Cone { twist, .. } => Kind::Shoulder(found, twist),
        Range::Hinge { bend, .. } => Kind::Hinge(found, bend),
    };
    Some((bone, kind))
}

/// A capsule body's volume, as physics makes it from its `Size`: a
/// cylinder `length` long between two half balls of `radius`.
fn capsule_volume(length: f32, radius: f32) -> f32 {
    std::f32::consts::PI * radius * radius * (length + 4.0 / 3.0 * radius)
}

/// Builds `ragdoll` (in a MeshPart showing `model`, whose file space
/// `place` puts in the world) as a humanoid's. Returns how many bodies it
/// made, or `None` (having changed nothing) when the skeleton isn't one.
pub(super) fn build(
    world: &mut World,
    ragdoll: InstanceId,
    model: &Model,
    rig: &Rig,
    place: Mat4,
) -> Option<usize> {
    let capsules = BodyCapsules::of(model)?;
    let anatomy = Anatomy::of(rig)?;
    let pieces: HashMap<BodyPart, (usize, Vec3, Vec3, f32)> = capsules
        .parts_at_rest(rig)
        .into_iter()
        .map(|(part, bone, capsule)| (part, (bone, capsule.a, capsule.b, capsule.radius)))
        .collect();
    let has = |part: BodyPart| pieces.contains_key(&part);
    let required = [
        BodyPart::Hips,
        BodyPart::Chest,
        BodyPart::Head,
        BodyPart::UpperArm(Side::Left),
        BodyPart::UpperArm(Side::Right),
        BodyPart::Forearm(Side::Left),
        BodyPart::Forearm(Side::Right),
        BodyPart::Thigh(Side::Left),
        BodyPart::Thigh(Side::Right),
        BodyPart::Shin(Side::Left),
        BodyPart::Shin(Side::Right),
    ];
    if !required.into_iter().all(has) {
        return None;
    }
    let parts: Vec<BodyPart> = PARTS.into_iter().filter(|&part| has(part)).collect();

    // Every joint first: nothing is made unless all are found.
    let mut joints = HashMap::new();
    for &part in &parts {
        let Some(parent) = parent_of(part, has) else {
            continue;
        };
        let (top, bone) = (pieces[&parent].0, pieces[&part].0);
        joints.insert(part, joint_for(&anatomy, rig, part, top, bone)?);
    }

    let rest = rig.world(&rig.rest_pose());
    let (scale, _, _) = place.to_scale_rotation_translation();
    let scale = (scale.x.abs() * scale.y.abs() * scale.z.abs()).cbrt();
    let point = |p: Vec3| place.transform_point3(p);
    let direction = |d: Vec3| place.transform_vector3(d).normalize_or(d);
    let up = direction(anatomy.up);
    let ahead = direction(anatomy.ahead);
    let turn_of = |m: &Mat4| m.to_scale_rotation_translation().1.normalize();
    // A joint's axis (in its parent bone's space at rest) in the world.
    let axis = |found: &Found, v: Vec3| {
        let parent = rig.bones[found.bone].parent.unwrap_or(found.bone);
        direction(turn_of(&rest[parent]) * v)
    };

    // The bodies: where they are, and how heavy all of them are now.
    struct Made {
        id: InstanceId,
        pose: Mat4,
        mass: f32,
        centre: Vec3,
        length: f32,
        radius: f32,
    }
    let shapes: Vec<(BodyPart, Vec3, Vec3, f32)> = parts
        .iter()
        .map(|&part| {
            let (_, a, b, radius) = pieces[&part];
            (part, point(a), point(b), radius * scale)
        })
        .collect();
    let volume_of = |a: Vec3, b: Vec3, r: f32| capsule_volume(a.distance(b), r);
    let total: f32 = shapes
        .iter()
        .map(|&(_, a, b, r)| volume_of(a, b, r) * BODY_PHYSICS.density)
        .sum();
    let shares: f32 = parts.iter().map(|&part| weight_share(part)).sum();

    clear(world, ragdoll);
    let mut made: HashMap<BodyPart, Made> = HashMap::new();
    for &(part, a, b, radius) in &shapes {
        let bone = pieces[&part].0;
        let length = a.distance(b);
        let mass = total * weight_share(part) / shares;
        let density = mass / capsule_volume(length, radius);
        let rotation = frame(b - a, ahead);
        let centre = (a + b) / 2.0;
        let pose = Mat4::from_rotation_translation(rotation, centre);
        let physics = PhysicalProperties::new(
            density,
            BODY_PHYSICS.friction,
            BODY_PHYSICS.elasticity,
            BODY_PHYSICS.friction_weight,
            BODY_PHYSICS.elasticity_weight,
        );
        let id = make(
            world,
            ClassName::Part,
            &rig.bones[bone].name,
            ragdoll,
            vec![
                ("Shape", Value::PartType(PartType::Capsule)),
                (
                    "Size",
                    Value::Vector3(Vector3::new(
                        length + 2.0 * radius,
                        2.0 * radius,
                        2.0 * radius,
                    )),
                ),
                ("Position", Value::Vector3(to_vector3(centre))),
                ("Orientation", Value::Vector3(orientation_of(rotation))),
                ("Anchored", Value::Bool(false)),
                (
                    "CustomPhysicalProperties",
                    Value::PhysicalProperties(Some(physics)),
                ),
                ("Transparency", Value::Number(1.0)),
                ("CastShadow", Value::Bool(false)),
            ],
        );
        let bone_world = place * rest[bone];
        let (_, bone_turn, bone_at) = bone_world.to_scale_rotation_translation();
        make(
            world,
            ClassName::Attachment,
            BONE_ATTACHMENT,
            id,
            local(pose, bone_turn.normalize(), bone_at),
        );
        made.insert(
            part,
            Made {
                id,
                pose,
                mass,
                centre,
                length,
                radius,
            },
        );
    }

    for &part in &parts {
        let (Some(parent), Some((pivot_bone, kind))) = (parent_of(part, has), joints.get(&part))
        else {
            continue;
        };
        let (parent_body, child) = (&made[&parent], &made[&part]);
        let pivot = point(rest[*pivot_bone].w_axis.truncate());
        // The two frames: Attachment0's on the parent, and Attachment1's,
        // which is Attachment0's at rest carried by the rest pose's turn
        // from neutral.
        let (frame0, rest_turn, mut properties, class) = match kind {
            Kind::Swing(found, swing) => {
                let x = axis(found, found.neutral);
                let y = axis(found, found.forward);
                let frame0 = frame(x, y);
                let z = frame0 * Vec3::Z;
                // Out is toward Z on one side and away on the other.
                let (right, left) = if axis(found, found.out).dot(z) > 0.0 {
                    (swing.out, swing.inward)
                } else {
                    (swing.inward, swing.out)
                };
                // Each way on its own, measured from neutral: the frames
                // aren't turned to each range's middle, so the twist axis
                // stays along the bone (a light axis: a twist axis off it
                // let the swing rows' push spin the limb past its twist
                // limit) and the spine's tone pulls toward neutral.
                let rest_dir = axis(found, found.rest_dir);
                let properties = vec![
                    ("SwingLimitsEnabled", Value::Bool(true)),
                    ("SwingUpAngle", number(swing.forward)),
                    ("SwingDownAngle", number(swing.back)),
                    ("SwingRightAngle", number(right)),
                    ("SwingLeftAngle", number(left)),
                    ("TwistLimitsEnabled", Value::Bool(true)),
                    ("TwistLowerAngle", number(-swing.twist)),
                    ("TwistUpperAngle", number(swing.twist)),
                ];
                (
                    frame0,
                    Quat::from_rotation_arc(x, rest_dir),
                    properties,
                    ClassName::BallSocketConstraint,
                )
            }
            Kind::Shoulder(found, twist) => {
                let left = direction(anatomy.left);
                let out = match found.joint {
                    Joint::Shoulder(Side::Right) => -left,
                    _ => left,
                };
                let x = (out * SHOULDER_CENTRE.to_radians().cos()
                    + ahead * SHOULDER_CENTRE.to_radians().sin())
                .normalize();
                let frame0 = frame(x, up);
                let rest_dir = axis(found, found.rest_dir);
                let properties = vec![
                    ("LimitsEnabled", Value::Bool(true)),
                    ("UpperAngle", number(SHOULDER_CONE)),
                    ("TwistLimitsEnabled", Value::Bool(true)),
                    ("TwistLowerAngle", number(-twist)),
                    ("TwistUpperAngle", number(*twist)),
                    (
                        "CollideBeyond",
                        number(beside(&shapes, parent, pivot, up, child.radius)),
                    ),
                ];
                (
                    frame0,
                    Quat::from_rotation_arc(x, rest_dir),
                    properties,
                    ClassName::BallSocketConstraint,
                )
            }
            Kind::Hinge(found, (lower, upper)) => {
                let x = axis(found, found.neutral);
                let rest_dir = axis(found, found.rest_dir);
                let properties = vec![
                    ("LimitsEnabled", Value::Bool(true)),
                    ("LowerAngle", number(*lower)),
                    ("UpperAngle", number(*upper)),
                ];
                (
                    frame(x, rest_dir),
                    Quat::IDENTITY,
                    properties,
                    ClassName::HingeConstraint,
                )
            }
        };
        // Damping by the moved part's moment of inertia about the joint (a
        // rod's across its length, carried out to the pivot).
        let reach = child.centre.distance(pivot);
        let across = child.length + 2.0 * child.radius;
        let inertia = child.mass * (reach * reach + across * across / 12.0);
        let toned = matches!(part, BodyPart::Waist | BodyPart::Chest | BodyPart::Head);
        let damping = if toned {
            properties.push(("AngularStiffness", number(TONE * TONE * inertia)));
            number(DAMPING.max(2.0 * TONE_DAMPING * TONE) * inertia)
        } else {
            number(DAMPING * inertia)
        };
        match class {
            ClassName::HingeConstraint => properties.extend([
                (
                    "ActuatorType",
                    Value::EnumItem(EnumItem {
                        enum_name: "ActuatorType".to_owned(),
                        item: "Spring".to_owned(),
                    }),
                ),
                ("AngularStiffness", Value::Number(0.0)),
                ("AngularDamping", damping),
            ]),
            _ => properties.push(("AngularDamping", damping)),
        }
        let name = joint_name(part);
        let attachment = format!("{name}Attachment");
        let a0 = make(
            world,
            ClassName::Attachment,
            &attachment,
            parent_body.id,
            local(parent_body.pose, frame0, pivot),
        );
        let a1 = make(
            world,
            ClassName::Attachment,
            &attachment,
            child.id,
            local(child.pose, (rest_turn * frame0).normalize(), pivot),
        );
        properties.extend([
            ("Attachment0", Value::Instance(Some(a0))),
            ("Attachment1", Value::Instance(Some(a1))),
        ]);
        make(world, class, &name, child.id, properties);
    }
    Some(made.len())
}

/// How far down from `pivot` an arm hanging straight there, `radius`
/// thick, still overlaps the capsule of `parent` in `shapes`: the chest's
/// capsule runs out across the shoulders, past the arm's top. Farther from
/// the shoulder than this, the arm and the chest collide (`CollideBeyond`),
/// so an arm a body falls on is pushed out of the chest instead of sinking
/// into it, and one hanging beside it isn't.
fn beside(
    shapes: &[(BodyPart, Vec3, Vec3, f32)],
    parent: BodyPart,
    pivot: Vec3,
    up: Vec3,
    radius: f32,
) -> f32 {
    let Some(&(_, a, b, parent_radius)) = shapes.iter().find(|shape| shape.0 == parent) else {
        return 0.0;
    };
    let along = b - a;
    let from_axis = |p: Vec3| {
        let t = (p - a).dot(along) / along.length_squared().max(f32::EPSILON);
        p.distance(a + along * t.clamp(0.0, 1.0))
    };
    let touching = parent_radius + radius;
    // Down in steps of a hundredth of the touching distance: the first
    // point whose arm no longer reaches the chest.
    let step = touching / 100.0;
    (0..=300)
        .map(|i| i as f32 * step)
        .find(|&down| from_axis(pivot - up * down) >= touching)
        .unwrap_or(3.0 * touching)
}

fn number(n: f32) -> Value {
    Value::Number(f64::from(n))
}
