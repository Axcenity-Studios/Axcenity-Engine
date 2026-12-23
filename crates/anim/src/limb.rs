//! Reaching with a humanoid arm or leg the way a body does: the two-bone
//! solve of [`crate::ik`], then the elbow or knee bent as a hinge about its
//! own axis, the limb's twist where the anatomy puts it, and every joint
//! held to its limits ([`crate::anatomy`]).
//!
//! Plain two-bone IK only swings bones, so whatever roll the clip left on
//! the upper arm decides which way the elbow's own axis lies: a forearm
//! could fold sideways off its hinge, and an elbow or knee left to bend
//! "the way it already bends" could flip. Here:
//!
//! 1. **Soft reach**: a target near or past the limb's length is eased
//!    toward it (`SOFT_START`), so a knee or elbow straightens smoothly
//!    instead of snapping at full stretch.
//! 2. **Where the elbow or knee points**: the pole given, or else the
//!    body's own: an elbow down, out and back; a knee the way the foot
//!    points (the foot's goal turn when there is one). An arm whose hand
//!    is turned to a goal (`end_turn`) and has no pole tries elbow turns
//!    about the line from shoulder to hand and keeps the one that leaves
//!    the wrist least wrung, as a real arm turns its elbow for a turned
//!    palm.
//! 3. **The hinge**: the forearm or shin is put on its hinge, and the
//!    upper bone rolled about its length so the hinge's axis lies across
//!    the planned bend; then it bends about that axis alone.
//! 4. **The end** takes its goal turn, and the three joints are clamped.

use axcenity_assets::{BoneTransform, Rig};
use glam::{Mat4, Quat, Vec3};

use crate::anatomy::{Anatomy, Found, Joint, Range};
use crate::ik;
use crate::retarget::Side;
use crate::twist::twist_angle;

/// Past this share of a limb's length its reach is eased.
pub const SOFT_START: f32 = 0.97;
/// Elbow turns tried for a turned hand: this many steps of `ELBOW_STEP`
/// degrees each way.
const ELBOW_STEPS: i32 = 6;
const ELBOW_STEP: f32 = 10.0;
/// What a degree of elbow turn costs against a degree of wrist twist.
const ELBOW_COST: f32 = 0.3;
/// Swivels tried, of `ELBOW_STEP` each way, when the pole would turn the
/// socket past its limits.
const SWIVEL_STEPS: i32 = 18;
/// What a degree past the socket's limits costs.
const SOCKET_COST: f32 = 1000.0;

/// An arm or a leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Limb {
    Arm(Side),
    Leg(Side),
}

impl Limb {
    /// Its three joints: the socket, the hinge and the end.
    pub fn joints(self) -> [Joint; 3] {
        match self {
            Limb::Arm(side) => [
                Joint::Shoulder(side),
                Joint::Elbow(side),
                Joint::Wrist(side),
            ],
            Limb::Leg(side) => [Joint::Hip(side), Joint::Knee(side), Joint::Ankle(side)],
        }
    }

    fn side(self) -> Side {
        match self {
            Limb::Arm(side) | Limb::Leg(side) => side,
        }
    }
}

/// What a limb reaches for, in the rig's file space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// Where the hand's or the foot's joint goes.
    pub target: Vec3,
    /// Where the elbow or knee points, or `None` for the body's own way.
    pub pole: Option<Vec3>,
    /// How the hand or foot is turned (its rotation in the file space), or
    /// `None` to keep the turn it has from its forearm or shin.
    pub end_turn: Option<Quat>,
    /// Ease a reach near full stretch ([`SOFT_START`]).
    pub soft: bool,
}

impl Reach {
    /// A soft reach for `target`, the body's own pole, the end's turn kept.
    pub fn to(target: Vec3) -> Reach {
        Reach {
            target,
            pole: None,
            end_turn: None,
            soft: true,
        }
    }
}

/// The limb whose end is `bone`, with its socket and hinge bones, if
/// `anatomy` has all three.
pub fn limb_ending_at(anatomy: &Anatomy, bone: usize) -> Option<Limb> {
    let found = anatomy.at_bone(bone)?;
    let limb = match found.joint {
        Joint::Wrist(side) => Limb::Arm(side),
        Joint::Ankle(side) => Limb::Leg(side),
        _ => return None,
    };
    bones(anatomy, limb).map(|_| limb)
}

/// `limb`'s socket, hinge and end bones.
pub fn bones(anatomy: &Anatomy, limb: Limb) -> Option<[usize; 3]> {
    let [a, b, c] = limb.joints();
    Some([
        anatomy.get(a)?.bone,
        anatomy.get(b)?.bone,
        anatomy.get(c)?.bone,
    ])
}

fn place(world: &[Mat4], bone: usize) -> Vec3 {
    world[bone].w_axis.truncate()
}

fn turn(world: &[Mat4], bone: usize) -> Quat {
    world[bone].to_scale_rotation_translation().1.normalize()
}

/// Puts `limb`'s end at `reach.target` in `pose` (see the module's notes).
/// Returns whether it got there (within a thousandth of the limb's length;
/// a soft reach near full stretch stops short on purpose and says no).
pub fn reach_limb(
    anatomy: &Anatomy,
    rig: &Rig,
    pose: &mut [BoneTransform],
    limb: Limb,
    reach: Reach,
) -> bool {
    let Some([upper, lower, end]) = bones(anatomy, limb) else {
        return false;
    };
    if !reach.target.is_finite() {
        return false;
    }
    let world = rig.world(pose);
    let top = place(&world, upper);
    let total =
        top.distance(place(&world, lower)) + place(&world, lower).distance(place(&world, end));
    if total <= f32::EPSILON {
        return false;
    }
    let target = if reach.soft {
        soften(top, reach.target, total)
    } else {
        reach.target
    };
    let before = pose.to_vec();
    let pole = reach
        .pole
        .unwrap_or_else(|| default_pole(anatomy, rig, pose, limb, reach.end_turn));
    // The elbow or knee turned about the line from the socket to the
    // target, `degrees` from the pole.
    let line = (target - top).try_normalize();
    let swivelled = |degrees: f32| match line {
        Some(line) => top + Quat::from_axis_angle(line, degrees.to_radians()) * (pole - top),
        None => pole,
    };
    // A hand turned to a goal with no pole of its own tries turns of its
    // elbow; any limb whose socket the pole would wrench past its limits
    // tries turns away from it, the smallest that fits first.
    let search_wrist =
        matches!(limb, Limb::Arm(_)) && reach.pole.is_none() && reach.end_turn.is_some();
    let socket_past = |pose: &[BoneTransform]| {
        let past = anatomy.clamped_by(rig, pose, upper);
        if past > 0.01 { past } else { 0.0 }
    };
    let cost = |pose: &[BoneTransform], degrees: f32| {
        let (wrung, wrist_past) = match reach.end_turn {
            Some(hand) if search_wrist => {
                // The hand put in its turn: how far that bends the wrist
                // past its limits.
                let mut turned = pose.to_vec();
                let parent = ik::parent_turn(rig, &rig.world(&turned), end);
                turned[end].rotation = (parent.inverse() * hand).normalize();
                (
                    wrist_twist(rig, pose, lower, end, hand).abs().to_degrees(),
                    anatomy.clamped_by(rig, &turned, end),
                )
            }
            _ => (0.0, 0.0),
        };
        SOCKET_COST * (socket_past(pose) + wrist_past) + wrung + ELBOW_COST * degrees.abs()
    };
    let start = pose.to_vec();
    place_limb(anatomy, rig, pose, [upper, lower, end], target, pole);
    if search_wrist || socket_past(pose) > 0.0 {
        let mut best = (cost(pose, 0.0), 0.0);
        let try_steps = |steps: std::ops::RangeInclusive<i32>,
                         pose: &mut [BoneTransform],
                         best: &mut (f32, f32)| {
            for step in steps.filter(|step| *step != 0) {
                let degrees = step as f32 * ELBOW_STEP;
                pose.copy_from_slice(&start);
                place_limb(
                    anatomy,
                    rig,
                    pose,
                    [upper, lower, end],
                    target,
                    swivelled(degrees),
                );
                let cost = cost(pose, degrees);
                if cost < best.0 {
                    *best = (cost, degrees);
                }
            }
        };
        // A turned hand tries near turns of its elbow first; anything
        // still past its limits tries all the way round.
        let near = if search_wrist { ELBOW_STEPS } else { 0 };
        try_steps(-near..=near, pose, &mut best);
        if best.0 >= SOCKET_COST * 0.01 {
            try_steps(-SWIVEL_STEPS..=-(near + 1), pose, &mut best);
            try_steps(near + 1..=SWIVEL_STEPS, pose, &mut best);
        }
        pose.copy_from_slice(&start);
        place_limb(
            anatomy,
            rig,
            pose,
            [upper, lower, end],
            target,
            swivelled(best.1),
        );
    }
    if let Some(wanted) = reach.end_turn {
        let world = rig.world(pose);
        let parent = ik::parent_turn(rig, &world, end);
        pose[end].rotation = (parent.inverse() * wanted).normalize();
    }
    anatomy.clamp(rig, pose, &[upper, lower, end]);
    if pose.iter().any(|bone| !bone.rotation.is_finite()) {
        pose.copy_from_slice(&before);
        return false;
    }
    let reached = place(&rig.world(pose), end);
    reached.distance(reach.target) <= total * 1e-3
}

/// `target` eased in from `top` once it's past [`SOFT_START`] of `total`:
/// it nears full stretch but never reaches it, and its distance changes
/// smoothly as the target moves away.
pub fn soften(top: Vec3, target: Vec3, total: f32) -> Vec3 {
    let offset = target - top;
    let distance = offset.length();
    let start = total * SOFT_START;
    if distance <= start {
        return target;
    }
    let room = total - start;
    let eased = start + room * (1.0 - (-(distance - start) / room).exp());
    top + offset * (eased / distance)
}

/// Places the limb's three joints for `target` with the hinge pointing at
/// `pole` (steps 2 and 3 of the module's notes). A ball socket and a hinge
/// reach any point whose distance the hinge can make, so this is exact:
///
/// 1. the hinge alone sets how far the end is from the socket (a bend
///    about its own axis, solved in closed form);
/// 2. the socket turns the limb so the end lies on the target;
/// 3. the socket swivels the limb about the line from itself to the
///    target, which keeps the end there, until the elbow or knee is on the
///    pole's side.
fn place_limb(
    anatomy: &Anatomy,
    rig: &Rig,
    pose: &mut [BoneTransform],
    [upper, lower, end]: [usize; 3],
    target: Vec3,
    pole: Vec3,
) {
    let hinge = anatomy
        .at_bone(lower)
        .filter(|found| matches!(found.joint.range(), Range::Hinge { .. }));
    let Some(hinge) = hinge else {
        ik::reach_toward(rig, pose, &[lower, upper], end, target, Some(pole));
        return;
    };
    let world = rig.world(pose);
    let top = place(&world, upper);
    let middle = place(&world, lower);
    let length = place(&world, end).distance(middle);
    // 1. The bend that puts the end `target`'s distance from the socket.
    let upper_turn = turn(&world, upper);
    let axis = (upper_turn * hinge.neutral).normalize();
    let straight = upper_turn * hinge.rest_dir * length;
    let bend = hinge_bend(hinge, middle - top, straight, axis, target.distance(top));
    let rest = rig.bones[lower].rest.rotation;
    pose[lower].rotation = bent(hinge, pose[lower].rotation, rest, bend);
    // 2. Turn the limb onto the target.
    let world = rig.world(pose);
    if let (Some(from), Some(to)) = (
        (place(&world, end) - top).try_normalize(),
        (target - top).try_normalize(),
    ) {
        ik::turn_bone(rig, pose, &world, upper, Quat::from_rotation_arc(from, to));
    }
    // 3. Swivel the elbow or knee toward the pole.
    let world = rig.world(pose);
    let Some(line) = (target - top).try_normalize() else {
        return;
    };
    let across = |point: Vec3| {
        let off = point - top;
        (off - line * off.dot(line)).try_normalize()
    };
    if let (Some(from), Some(to)) = (across(place(&world, lower)), across(pole)) {
        let angle = line.dot(from.cross(to)).atan2(from.dot(to));
        ik::turn_bone(rig, pose, &world, upper, Quat::from_axis_angle(line, angle));
    }
}

/// The hinge's bend (degrees, within its range) that puts the limb's end
/// `distance` from the socket. `upper` runs from the socket to the hinge,
/// `straight` from the hinge to the end with no bend, and the hinge turns
/// about `axis`; all three in the file space.
fn hinge_bend(hinge: &Found, upper: Vec3, straight: Vec3, axis: Vec3, distance: f32) -> f32 {
    let Range::Hinge {
        bend: (low, high), ..
    } = hinge.joint.range()
    else {
        return 0.0;
    };
    // The end's distance squared is |upper + turned(straight)|², and
    // upper · turned(straight) = a + b cos(bend) + c sin(bend).
    let along = axis * axis.dot(straight);
    let square = straight - along;
    let a = upper.dot(along);
    let (b, c) = (upper.dot(square), upper.dot(axis.cross(square)));
    let wanted =
        (distance * distance - upper.length_squared() - straight.length_squared()) * 0.5 - a;
    let size = b.hypot(c);
    let reached = |bend: f32| {
        let bend = bend.to_radians();
        (a + b * bend.cos() + c * bend.sin() - wanted).abs()
    };
    if size <= f32::EPSILON {
        return 0.0f32.clamp(low, high);
    }
    let middle = c.atan2(b);
    let spread = (wanted / size).clamp(-1.0, 1.0).acos();
    [middle + spread, middle - spread]
        .map(|angle| {
            let angle = (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            angle.to_degrees().clamp(low, high)
        })
        .into_iter()
        .min_by(|x, y| reached(*x).total_cmp(&reached(*y)))
        .unwrap_or(0.0)
}

/// The hinge bone's rotation (in its parent's space) bent `bend` degrees
/// about its axis, keeping the roll about its length that it has now
/// (within the joint's twist limit). `rest` is its rotation at rest.
fn bent(hinge: &Found, now: Quat, rest: Quat, bend: f32) -> Quat {
    let axis = hinge.neutral;
    let turn = (now * rest.inverse()).normalize();
    let left_over =
        (Quat::from_axis_angle(axis, twist_angle(turn, axis)).inverse() * turn).normalize();
    let twist = hinge.joint.range().twist();
    let roll = twist_angle(left_over, hinge.rest_dir)
        .to_degrees()
        .clamp(-twist, twist);
    (Quat::from_axis_angle(axis, bend.to_radians())
        * Quat::from_axis_angle(hinge.rest_dir, roll.to_radians())
        * rest)
        .normalize()
}

/// Where `limb`'s elbow or knee points with nothing saying otherwise, in
/// the file space: an elbow down, out and back from the shoulder as the
/// hips face; a knee ahead the way the foot points (`end_turn`, else as it
/// is now), from half way down the leg.
pub fn default_pole(
    anatomy: &Anatomy,
    rig: &Rig,
    pose: &[BoneTransform],
    limb: Limb,
    end_turn: Option<Quat>,
) -> Vec3 {
    let world = rig.world(pose);
    let Some([upper, lower, end]) = bones(anatomy, limb) else {
        return Vec3::ZERO;
    };
    let facing = anatomy.facing(&world);
    let (up, ahead) = (facing * anatomy.up, facing * anatomy.ahead);
    let out = match limb.side() {
        Side::Left => facing * anatomy.left,
        Side::Right => -(facing * anatomy.left),
    };
    let top = place(&world, upper);
    let length =
        top.distance(place(&world, lower)) + place(&world, lower).distance(place(&world, end));
    match limb {
        Limb::Arm(_) => top + (-up * 0.6 + out * 0.3 - ahead * 0.5) * length,
        Limb::Leg(_) => {
            // The foot's way: its rest direction carried by its turn.
            let foot_turn = end_turn.unwrap_or_else(|| turn(&world, end));
            let toes = anatomy
                .at_bone(end)
                .map(|found| foot_turn * found.along)
                .unwrap_or(ahead);
            let flat = toes - up * toes.dot(up);
            let way = flat.try_normalize().unwrap_or(ahead);
            let middle = (top + place(&world, end)) * 0.5;
            middle + way * length
        }
    }
}

/// How far (radians) a hand turned to `hand` (file space) is wrung against
/// its forearm in `pose`: its twist about the forearm from where the
/// forearm would carry it at rest.
fn wrist_twist(rig: &Rig, pose: &[BoneTransform], lower: usize, end: usize, hand: Quat) -> f32 {
    let world = rig.world(pose);
    let rest = rig.world(&rig.rest_pose());
    let carried = turn(&world, lower) * turn(&rest, lower).inverse() * turn(&rest, end);
    let Some(along) = (place(&world, end) - place(&world, lower)).try_normalize() else {
        return 0.0;
    };
    twist_angle((hand * carried.inverse()).normalize(), along)
}
