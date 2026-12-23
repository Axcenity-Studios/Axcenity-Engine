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
//! 2. **Where the elbow or knee points**: the pole given, or else where
//!    the pose it starts from has it (a clip's elbow stays the clip's), or
//!    for a limb that starts out nearly straight, the body's own way: an
//!    elbow down, out and back; a knee the way the foot points. The two
//!    blend as the limb unbends, so nothing jumps.
//! 3. **Within the limits**: if that would turn the shoulder or hip past
//!    its limits, or bend the wrist past its limits for a hand turned to a
//!    goal (`end_turn`), the elbow or knee turns about the line from the
//!    socket to the target, the least that fits (found by bisection, so it
//!    moves smoothly as the target does).
//! 4. **The hinge**: the forearm or shin is put on its hinge, and the
//!    upper bone rolled about its length so the hinge's axis lies across
//!    the planned bend; then it bends about that axis alone.
//! 5. **The end** takes its goal turn, and the three joints are clamped
//!    (the end not, when `keep_end_turn` says its turn wins).

use axcenity_assets::{BoneTransform, Rig};
use glam::{Mat4, Quat, Vec3};

use crate::anatomy::{Anatomy, Found, Joint, Range};
use crate::ik;
use crate::retarget::Side;

/// Past this share of a limb's length its reach is eased.
pub const SOFT_START: f32 = 0.97;
/// Swivels tried while looking for one that fits: this many steps of
/// `SWIVEL_STEP` degrees each way, then halved this many times.
const SWIVEL_STEPS: i32 = 18;
const SWIVEL_STEP: f32 = 10.0;
const HALVINGS: usize = 12;
/// Degrees past a limit that count as within it.
const WITHIN: f32 = 0.01;
/// Between these bends (degrees) of the pose it starts from, a limb's
/// pole moves from the body's own way to where the pose has its elbow.
const OWN_BEND: (f32, f32) = (3.0, 12.0);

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
    /// Keep `end_turn` even if no elbow turn brings the wrist or ankle
    /// within its limits (a hand fitted to a held Tool stays on it).
    pub keep_end_turn: bool,
}

impl Reach {
    /// A soft reach for `target`, the body's own pole, the end's turn kept.
    pub fn to(target: Vec3) -> Reach {
        Reach {
            target,
            pole: None,
            end_turn: None,
            soft: true,
            keep_end_turn: false,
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
        .unwrap_or_else(|| own_pole(anatomy, rig, pose, limb, reach.end_turn, target));
    // The elbow or knee turned about the line from the socket to the
    // target, `degrees` from the pole.
    let line = (target - top).try_normalize();
    let swivelled = |degrees: f32| match line {
        Some(line) => top + Quat::from_axis_angle(line, degrees.to_radians()) * (pole - top),
        None => pole,
    };
    // How far past its limits the socket is, and the end once turned to
    // its goal.
    let past = |pose: &[BoneTransform]| {
        let end_past = reach.end_turn.map_or(0.0, |hand| {
            let mut turned = pose.to_vec();
            let parent = ik::parent_turn(rig, &rig.world(&turned), end);
            turned[end].rotation = (parent.inverse() * hand).normalize();
            anatomy.clamped_by(rig, &turned, end)
        });
        anatomy.clamped_by(rig, pose, upper) + end_past
    };
    let start = pose.to_vec();
    let place_at = |pose: &mut [BoneTransform], degrees: f32| {
        pose.copy_from_slice(&start);
        place_limb(
            anatomy,
            rig,
            pose,
            [upper, lower, end],
            target,
            swivelled(degrees),
        );
        past(pose)
    };
    if place_at(pose, 0.0) > WITHIN {
        let degrees = least_swivel(|degrees| place_at(pose, degrees));
        place_at(pose, degrees);
    }
    if let Some(wanted) = reach.end_turn {
        let world = rig.world(pose);
        let parent = ik::parent_turn(rig, &world, end);
        pose[end].rotation = (parent.inverse() * wanted).normalize();
    }
    if reach.keep_end_turn && reach.end_turn.is_some() {
        anatomy.clamp(rig, pose, &[upper, lower]);
    } else {
        anatomy.clamp(rig, pose, &[upper, lower, end]);
    }
    if pose.iter().any(|bone| !bone.rotation.is_finite()) {
        pose.copy_from_slice(&before);
        return false;
    }
    let reached = place(&rig.world(pose), end);
    reached.distance(reach.target) <= total * 1e-3
}

/// The swivel (degrees) nearest 0 for which `past` (how far past its
/// limits the limb is) is within them: the first 10° step each way that
/// fits, then the edge between it and the step before, by halving. With
/// none that fits, the one that's least past. 0 itself is known not to fit.
fn least_swivel(mut past: impl FnMut(f32) -> f32) -> f32 {
    let mut least = (f32::INFINITY, 0.0);
    for step in 1..=SWIVEL_STEPS {
        let mut found: Option<f32> = None;
        for sign in [1.0f32, -1.0] {
            let degrees = sign * step as f32 * SWIVEL_STEP;
            let over = past(degrees);
            if over <= WITHIN {
                // The edge, between the last step that didn't fit and this.
                let (mut out, mut inside) = (sign * (step - 1) as f32 * SWIVEL_STEP, degrees);
                for _ in 0..HALVINGS {
                    let middle = (out + inside) * 0.5;
                    if past(middle) <= WITHIN {
                        inside = middle;
                    } else {
                        out = middle;
                    }
                }
                if found.is_none_or(|was| inside.abs() < was.abs()) {
                    found = Some(inside);
                }
            } else if over < least.0 {
                least = (over, degrees);
            }
        }
        if let Some(degrees) = found {
            return degrees;
        }
    }
    // Nothing fits: the least past, closer in by halving either side.
    let (mut low, mut high) = (least.1 - SWIVEL_STEP, least.1 + SWIVEL_STEP);
    for _ in 0..HALVINGS {
        let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if past(a) <= past(b) {
            high = b;
        } else {
            low = a;
        }
    }
    (low + high) * 0.5
}

/// Where a limb's elbow or knee points when the reach names no pole:
/// where `pose` has it, blending to the body's own way ([`default_pole`])
/// as the limb in `pose` is nearly straight (a straight limb's elbow could
/// be anywhere round it). `target` is where the end is going.
fn own_pole(
    anatomy: &Anatomy,
    rig: &Rig,
    pose: &[BoneTransform],
    limb: Limb,
    end_turn: Option<Quat>,
    target: Vec3,
) -> Vec3 {
    let body = default_pole(anatomy, rig, pose, limb, end_turn);
    let Some([upper, lower, end]) = bones(anatomy, limb) else {
        return body;
    };
    let world = rig.world(pose);
    let (top, middle, tip) = (
        place(&world, upper),
        place(&world, lower),
        place(&world, end),
    );
    let bend = (middle - top).angle_between(tip - middle).to_degrees();
    let share = ((bend - OWN_BEND.0) / (OWN_BEND.1 - OWN_BEND.0)).clamp(0.0, 1.0);
    let share = share * share * (3.0 - 2.0 * share);
    let Some(line) = (target - top).try_normalize() else {
        return body;
    };
    let across = |point: Vec3| {
        let off = point - top;
        (off - line * off.dot(line)).try_normalize()
    };
    match (across(body), across(middle)) {
        (Some(body_way), Some(own_way)) => {
            let way = body_way
                .lerp(own_way, share)
                .try_normalize()
                .unwrap_or(own_way);
            top + way * top.distance(middle).max(1e-3)
        }
        (None, Some(_)) => middle,
        _ => body,
    }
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
    // The forearm or shin with no bend: the rest of its turn now kept.
    let rest = rig.bones[lower].rest.rotation;
    let (_, kept) = hinge.hinge_parts(pose[lower].rotation, rest);
    let straight = upper_turn * (kept * hinge.rest_dir) * length;
    let bend = hinge_bend(hinge, middle - top, straight, axis, target.distance(top));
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
/// about its axis, keeping the rest of its turn now (its roll, and any
/// swing off the axis it has: a clip's carrying angle) within the joint's
/// limits. `rest` is its rotation at rest.
fn bent(hinge: &Found, now: Quat, rest: Quat, bend: f32) -> Quat {
    let (_, kept) = hinge.hinge_parts(now, rest);
    (Quat::from_axis_angle(hinge.neutral, bend.to_radians()) * kept * rest).normalize()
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
