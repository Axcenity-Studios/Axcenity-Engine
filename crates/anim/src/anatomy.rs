//! How far a human body's joints turn: one table of anatomical limits that
//! inverse kinematics clamps to and the ragdoll builds its constraints
//! from, so a solved pose and a fallen body bend the same way.
//!
//! Each joint is a bone and the parent it turns in. Its limits are read
//! about axes worked out from the skeleton at rest, so they mean the same
//! on any humanoid whatever its bones' own axes are, and mirror between
//! the sides:
//!
//! - **up** from the hips to the chest, **left** from the right thigh to
//!   the left one, **ahead** across them (the way the character faces);
//! - **out** is a limb's side: left on the left, right on the right.
//!
//! A joint is one of three kinds ([`Range`]):
//!
//! - **Swing**: the bone's direction as two angles from a neutral one, the
//!   first toward `forward` (and away from it, `back`), the second toward
//!   `out` (and away, `inward`), clamped each on its own, like the angles a
//!   physiotherapist measures. Hips, spine, neck, head, collarbones,
//!   wrists and ankles.
//! - **Cone**: the bone's direction within an angle of a centre. The
//!   shoulder, whose reach (overhead, across the chest, behind the back)
//!   no pair of angles holds without a pole where the arm can go.
//! - **Hinge**: a bend about one axis (elbows and knees), from straight
//!   (or a little past) to folded, with a little give off the axis (an
//!   elbow's carrying angle); more than that is taken out.
//!
//! Every kind also limits the bone's twist about its own length, from its
//! rest roll. Angles are degrees.
//!
//! The numbers are typical adult active ranges (the American Academy of
//! Orthopaedic Surgeons' table, rounded), split over the spine's bones,
//! with the shoulder's measured from the 45° the base model's arms rest
//! at. They are the edge of what a body does, not what it does
//! comfortably: a solved pose should rarely reach them.

use std::collections::HashMap;

use axcenity_assets::{BoneTransform, Rig};
use glam::{Mat4, Quat, Vec3};

use crate::retarget::{HumanBone, HumanoidMap, Side};
use crate::twist::twist_angle;

/// A joint of the body, named after what turns there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Joint {
    /// The spine's first bone on the hips.
    Spine,
    /// The chest on the spine.
    Chest,
    /// The upper chest on the chest.
    UpperChest,
    Neck,
    Head,
    /// The collarbone.
    Collarbone(Side),
    /// The upper arm in its socket.
    Shoulder(Side),
    Elbow(Side),
    Wrist(Side),
    Hip(Side),
    Knee(Side),
    Ankle(Side),
}

impl Joint {
    /// Every joint, parents first.
    pub const ALL: [Joint; 19] = [
        Joint::Spine,
        Joint::Chest,
        Joint::UpperChest,
        Joint::Neck,
        Joint::Head,
        Joint::Collarbone(Side::Left),
        Joint::Shoulder(Side::Left),
        Joint::Elbow(Side::Left),
        Joint::Wrist(Side::Left),
        Joint::Collarbone(Side::Right),
        Joint::Shoulder(Side::Right),
        Joint::Elbow(Side::Right),
        Joint::Wrist(Side::Right),
        Joint::Hip(Side::Left),
        Joint::Knee(Side::Left),
        Joint::Ankle(Side::Left),
        Joint::Hip(Side::Right),
        Joint::Knee(Side::Right),
        Joint::Ankle(Side::Right),
    ];

    /// The bone that turns at this joint.
    pub fn bone(self) -> HumanBone {
        use HumanBone as B;
        match self {
            Joint::Spine => B::Spine,
            Joint::Chest => B::Chest,
            Joint::UpperChest => B::UpperChest,
            Joint::Neck => B::Neck,
            Joint::Head => B::Head,
            Joint::Collarbone(Side::Left) => B::LeftShoulder,
            Joint::Collarbone(Side::Right) => B::RightShoulder,
            Joint::Shoulder(Side::Left) => B::LeftUpperArm,
            Joint::Shoulder(Side::Right) => B::RightUpperArm,
            Joint::Elbow(Side::Left) => B::LeftLowerArm,
            Joint::Elbow(Side::Right) => B::RightLowerArm,
            Joint::Wrist(Side::Left) => B::LeftHand,
            Joint::Wrist(Side::Right) => B::RightHand,
            Joint::Hip(Side::Left) => B::LeftUpperLeg,
            Joint::Hip(Side::Right) => B::RightUpperLeg,
            Joint::Knee(Side::Left) => B::LeftLowerLeg,
            Joint::Knee(Side::Right) => B::RightLowerLeg,
            Joint::Ankle(Side::Left) => B::LeftFoot,
            Joint::Ankle(Side::Right) => B::RightFoot,
        }
    }

    /// Its limits.
    pub fn range(self) -> Range {
        match self {
            Joint::Spine => swing(30.0, 15.0, 15.0, 15.0, 15.0),
            Joint::Chest => swing(25.0, 10.0, 12.0, 12.0, 15.0),
            Joint::UpperChest => swing(20.0, 8.0, 10.0, 10.0, 15.0),
            Joint::Neck => swing(40.0, 40.0, 30.0, 30.0, 45.0),
            Joint::Head => swing(25.0, 30.0, 15.0, 15.0, 35.0),
            // Pulled forward and back; raised (out is up) and lowered.
            Joint::Collarbone(_) => swing(20.0, 15.0, 30.0, 10.0, 15.0),
            Joint::Shoulder(_) => Range::Cone {
                angle: 130.0,
                twist: 90.0,
            },
            Joint::Elbow(_) => Range::Hinge {
                bend: (-5.0, 150.0),
                twist: 90.0,
                carry: 15.0,
            },
            // Flexed toward the palm and back; toward the thumb (out) and
            // the little finger. The twist is the forearm's turn, which
            // twist bones spread along it.
            Joint::Wrist(_) => swing(75.0, 70.0, 20.0, 35.0, 85.0),
            Joint::Hip(_) => swing(125.0, 20.0, 45.0, 30.0, 40.0),
            Joint::Knee(_) => Range::Hinge {
                bend: (-3.0, 145.0),
                twist: 20.0,
                carry: 5.0,
            },
            // Toes pointed down (forward) and pulled up; turned out and in;
            // the twist is the sole tipping in and out.
            Joint::Ankle(_) => swing(45.0, 20.0, 20.0, 20.0, 25.0),
        }
    }
}

const fn swing(forward: f32, back: f32, out: f32, inward: f32, twist: f32) -> Range {
    Range::Swing {
        forward,
        back,
        out,
        inward,
        twist,
    }
}

/// How far a joint turns (degrees). See the module's notes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Range {
    Swing {
        forward: f32,
        back: f32,
        out: f32,
        inward: f32,
        /// Either way about the bone from its rest roll.
        twist: f32,
    },
    Cone {
        angle: f32,
        twist: f32,
    },
    Hinge {
        /// From straight: a little past it (negative) to folded.
        bend: (f32, f32),
        twist: f32,
        /// How far the bone may swing off the axis.
        carry: f32,
    },
}

impl Range {
    /// How far the bone may twist either way about its length.
    pub fn twist(self) -> f32 {
        match self {
            Range::Swing { twist, .. } | Range::Cone { twist, .. } | Range::Hinge { twist, .. } => {
                twist
            }
        }
    }
}

/// One joint found on a skeleton: its bone and the axes its limits are
/// read about, all in the space of the bone's parent at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub joint: Joint,
    pub bone: usize,
    /// The bone's direction (its joint toward its child's) in its own space.
    pub along: Vec3,
    /// The bone's direction at rest.
    pub rest_dir: Vec3,
    /// A swing's neutral direction, a cone's centre, or a hinge's axis
    /// (turning about it by a positive angle bends the joint).
    pub neutral: Vec3,
    /// A swing's first direction (across `neutral`).
    pub forward: Vec3,
    /// A swing's second direction (across both).
    pub out: Vec3,
}

/// A skeleton's joints, found by their humanoid roles.
#[derive(Clone, Debug, PartialEq)]
pub struct Anatomy {
    pub joints: Vec<Found>,
    /// Up, the character's left, and ahead, at rest in the rig's file space.
    pub up: Vec3,
    pub left: Vec3,
    pub ahead: Vec3,
    /// The hips' bone and its rotation at rest (file space): their turn
    /// from rest carries the body's axes.
    pub hips: usize,
    pub hips_rest: Quat,
    by_bone: HashMap<usize, usize>,
}

/// A bone's rotation in the rig's file space.
fn turn_of(matrix: &Mat4) -> Quat {
    matrix.to_scale_rotation_translation().1.normalize()
}

fn place_of(matrix: &Mat4) -> Vec3 {
    matrix.w_axis.truncate()
}

/// `v` with its parts along the unit `axes` taken out, made unit length.
fn square(v: Vec3, axes: &[Vec3]) -> Option<Vec3> {
    let mut v = v;
    for axis in axes {
        v -= *axis * v.dot(*axis);
    }
    v.try_normalize()
}

impl Anatomy {
    /// Finds `rig`'s joints. `None` without hips, a chest (or spine) and
    /// both thighs, which give its axes. A joint whose bone (or the bone it
    /// points at) is missing is left out.
    pub fn of(rig: &Rig) -> Option<Anatomy> {
        let map = HumanoidMap::detect(&rig.bones);
        let rest = rig.world(&rig.rest_pose());
        let at = |role: HumanBone| map.get(role).map(|bone| place_of(&rest[bone]));
        let hips_bone = map.get(HumanBone::Hips)?;
        let hips = place_of(&rest[hips_bone]);
        let chest = at(HumanBone::Chest)
            .or_else(|| at(HumanBone::UpperChest))
            .or_else(|| at(HumanBone::Spine))?;
        let (left_leg, right_leg) = (at(HumanBone::LeftUpperLeg)?, at(HumanBone::RightUpperLeg)?);
        let up = (chest - hips).try_normalize()?;
        let left = square(left_leg - right_leg, &[up])?;
        let ahead = left.cross(up);
        let mut joints = Vec::new();
        for joint in Joint::ALL {
            let Some(bone) = map.get(joint.bone()) else {
                continue;
            };
            let Some(found) = find(rig, &map, &rest, joint, bone, up, left, ahead) else {
                continue;
            };
            joints.push(found);
        }
        let by_bone = joints
            .iter()
            .enumerate()
            .map(|(index, found)| (found.bone, index))
            .collect();
        Some(Anatomy {
            joints,
            up,
            left,
            ahead,
            hips: hips_bone,
            hips_rest: turn_of(&rest[hips_bone]),
            by_bone,
        })
    }

    /// The body's turn from rest in `world` (a [`Rig::world`]): the hips'.
    pub fn facing(&self, world: &[Mat4]) -> Quat {
        world.get(self.hips).map_or(Quat::IDENTITY, |hips| {
            (turn_of(hips) * self.hips_rest.inverse()).normalize()
        })
    }

    /// The joint at `bone`, if it's one.
    pub fn at_bone(&self, bone: usize) -> Option<&Found> {
        self.by_bone.get(&bone).map(|&index| &self.joints[index])
    }

    /// The joint `joint`, if the skeleton has it.
    pub fn get(&self, joint: Joint) -> Option<&Found> {
        self.joints.iter().find(|found| found.joint == joint)
    }

    /// Brings `bone` within its joint's limits in `pose`, if it's a joint.
    /// Returns how far (degrees) it had to turn.
    pub fn clamp_bone(&self, rig: &Rig, pose: &mut [BoneTransform], bone: usize) -> f32 {
        let Some(found) = self.at_bone(bone) else {
            return 0.0;
        };
        let rest = rig.bones[bone].rest.rotation;
        let Some(now) = pose.get(bone).map(|b| b.rotation) else {
            return 0.0;
        };
        let clamped = found.clamped(now, rest);
        let moved = angle_between(now, clamped);
        if moved > 1e-3 && clamped.is_finite() {
            pose[bone].rotation = clamped;
            moved
        } else {
            0.0
        }
    }

    /// How far (degrees) `bone` is past its joint's limits in `pose`: 0
    /// within them or for a bone that isn't a joint.
    pub fn clamped_by(&self, rig: &Rig, pose: &[BoneTransform], bone: usize) -> f32 {
        let (Some(found), Some(now)) = (self.at_bone(bone), pose.get(bone)) else {
            return 0.0;
        };
        let now = now.rotation;
        angle_between(now, found.clamped(now, rig.bones[bone].rest.rotation))
    }

    /// Brings every joint in `bones` within its limits, parents first.
    pub fn clamp(&self, rig: &Rig, pose: &mut [BoneTransform], bones: &[usize]) -> f32 {
        let mut most: f32 = 0.0;
        for found in &self.joints {
            if bones.contains(&found.bone) {
                most = most.max(self.clamp_bone(rig, pose, found.bone));
            }
        }
        most
    }

    /// How far past its limits each joint of `pose` is (degrees), the
    /// worst first. Joints within them are left out.
    pub fn violations(&self, rig: &Rig, pose: &[BoneTransform]) -> Vec<(Joint, f32)> {
        let mut out: Vec<(Joint, f32)> = self
            .joints
            .iter()
            .filter_map(|found| {
                let past = self.clamped_by(rig, pose, found.bone);
                (past > 0.01).then_some((found.joint, past))
            })
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out
    }
}

/// Works out `joint`'s axes on `rig` (whose rest world matrices are
/// `rest`).
#[allow(clippy::too_many_arguments)]
fn find(
    rig: &Rig,
    map: &HumanoidMap,
    rest: &[Mat4],
    joint: Joint,
    bone: usize,
    up: Vec3,
    left: Vec3,
    ahead: Vec3,
) -> Option<Found> {
    let parent = rig.bones[bone].parent?;
    let place = |b: usize| place_of(&rest[b]);
    // Where the bone points: at its role's child, else its first child.
    let child = joint
        .bone()
        .toward()
        .into_iter()
        .find_map(|role| map.get(role))
        .or_else(|| rig.bones.iter().position(|b| b.parent == Some(bone)));
    // The head points up the body: its children are the eyes and the jaw.
    let dir_world = match (joint, child) {
        (Joint::Head, _) => Some(up),
        (_, Some(child)) => (place(child) - place(bone)).try_normalize(),
        (_, None) => Some(turn_of(&rest[bone]) * Vec3::Y),
    }?;
    let into_parent = turn_of(&rest[parent]).inverse();
    let into_bone = turn_of(&rest[bone]).inverse();
    let out_of = |side: Side| match side {
        Side::Left => left,
        Side::Right => -left,
    };
    let (neutral, forward, out) = match joint {
        Joint::Spine | Joint::Chest | Joint::UpperChest | Joint::Neck | Joint::Head => {
            // From the way it stands at rest: a spine curves, so each bone
            // leans a little from straight up.
            let n = dir_world;
            let f = square(ahead, &[n])?;
            (n, f, square(left, &[n, f])?)
        }
        Joint::Collarbone(_) => {
            let n = dir_world;
            let f = square(ahead, &[n])?;
            (n, f, square(up, &[n, f])?)
        }
        Joint::Shoulder(side) => {
            // The cone's centre: level, half way between ahead and out.
            ((ahead + out_of(side)).normalize(), Vec3::ZERO, Vec3::ZERO)
        }
        Joint::Elbow(_) => {
            // Bending folds the forearm toward ahead (an arm hanging,
            // palm forward): the axis from it toward ahead.
            (
                dir_world.cross(ahead).try_normalize()?,
                Vec3::ZERO,
                Vec3::ZERO,
            )
        }
        Joint::Knee(_) => (
            dir_world.cross(-ahead).try_normalize()?,
            Vec3::ZERO,
            Vec3::ZERO,
        ),
        Joint::Wrist(side) => {
            let palm = palm_of(map, rest, side, dir_world)?;
            let f = square(palm, &[dir_world])?;
            // Toward the thumb's side.
            let thumb = match side {
                Side::Left => f.cross(dir_world),
                Side::Right => dir_world.cross(f),
            };
            (dir_world, f, square(thumb, &[dir_world, f])?)
        }
        Joint::Hip(side) => (-up, ahead, out_of(side)),
        Joint::Ankle(side) => {
            let n = dir_world;
            let f = square(-up, &[n])?;
            (n, f, square(out_of(side), &[n, f])?)
        }
    };
    let neutral = into_parent * neutral;
    let forward = into_parent * forward;
    let out = into_parent * out;
    Some(Found {
        joint,
        bone,
        along: into_bone * dir_world,
        rest_dir: into_parent * dir_world,
        neutral,
        forward,
        out,
    })
}

/// The way `side`'s palm faces at rest (file space), from its knuckles: as
/// `editor-tools`' hand posing works it out. `along` is the hand's
/// direction.
fn palm_of(map: &HumanoidMap, rest: &[Mat4], side: Side, along: Vec3) -> Option<Vec3> {
    use crate::retarget::{Digit, Segment};
    let knuckle = |digit| {
        map.get(HumanBone::Finger(side, digit, Segment::Proximal))
            .map(|bone| place_of(&rest[bone]))
    };
    let across = match (knuckle(Digit::Index), knuckle(Digit::Little)) {
        (Some(index), Some(little)) => index - little,
        _ => {
            let thumb = knuckle(Digit::Thumb)?;
            let middle = knuckle(Digit::Middle)?;
            thumb - middle
        }
    };
    let sign = match side {
        Side::Left => 1.0,
        Side::Right => -1.0,
    };
    (along.cross(across) * sign).try_normalize()
}

impl Found {
    /// A hinge's rotation `now` (in its parent's space; `rest` at rest) as
    /// its bend (degrees about its axis) and what's left once that's taken
    /// out, within the joint's limits: the bone's roll about its own
    /// length, then its swing off the axis. `now` is
    /// `axis turned by the bend * kept * rest` when within them.
    pub fn hinge_parts(&self, now: Quat, rest: Quat) -> (f32, Quat) {
        let Range::Hinge { twist, carry, .. } = self.joint.range() else {
            return (0.0, Quat::IDENTITY);
        };
        let turn = (now * rest.inverse()).normalize();
        let axis = self.neutral;
        let angle = twist_angle(turn, axis);
        let left_over = (Quat::from_axis_angle(axis, angle).inverse() * turn).normalize();
        let (swing, roll) = split(left_over, self.rest_dir, twist);
        let (swing_axis, swing_angle) = swing.to_axis_angle();
        let swing = if swing_angle.to_degrees() > carry {
            Quat::from_axis_angle(swing_axis, carry.to_radians())
        } else {
            swing
        };
        (angle.to_degrees(), (swing * roll).normalize())
    }

    /// `now` (the bone's rotation in its parent's space) brought within
    /// the joint's limits. `rest` is its rotation at rest.
    pub fn clamped(&self, now: Quat, rest: Quat) -> Quat {
        let range = self.joint.range();
        // The turn from rest, in the parent's space: swing after twist
        // about the rest direction.
        let turn = (now * rest.inverse()).normalize();
        match range {
            Range::Hinge { bend, .. } => {
                let (angle, kept) = self.hinge_parts(now, rest);
                let bent = angle.clamp(bend.0, bend.1);
                (Quat::from_axis_angle(self.neutral, bent.to_radians()) * kept * rest).normalize()
            }
            Range::Cone { angle, twist } => {
                let (swing, roll) = split(turn, self.rest_dir, twist);
                let dir = swing * self.rest_dir;
                let centre = self.neutral;
                let limit = angle.to_radians();
                let dir = if dir.angle_between(centre) > limit {
                    let side =
                        square(dir, &[centre]).unwrap_or_else(|| centre.any_orthonormal_vector());
                    centre * limit.cos() + side * limit.sin()
                } else {
                    dir
                };
                (Quat::from_rotation_arc(self.rest_dir, dir) * roll * rest).normalize()
            }
            Range::Swing {
                forward,
                back,
                out,
                inward,
                twist,
            } => {
                let (swing, roll) = split(turn, self.rest_dir, twist);
                let dir = swing * self.rest_dir;
                let (n, f, o) = (self.neutral, self.forward, self.out);
                let ahead = dir.dot(f).atan2(dir.dot(n));
                let aside = dir.dot(o).clamp(-1.0, 1.0).asin();
                let ahead_c = ahead.clamp(-back.to_radians(), forward.to_radians());
                let aside_c = aside.clamp(-inward.to_radians(), out.to_radians());
                let dir = if (ahead_c - ahead).abs() > 1e-6 || (aside_c - aside).abs() > 1e-6 {
                    ((n * ahead_c.cos() + f * ahead_c.sin()) * aside_c.cos() + o * aside_c.sin())
                        .normalize()
                } else {
                    dir
                };
                (Quat::from_rotation_arc(self.rest_dir, dir) * roll * rest).normalize()
            }
        }
    }
}

/// `turn` as its swing (taking `axis` to where `turn` takes it, the
/// shortest way) and its twist about `axis`, clamped to `twist` degrees
/// either way.
fn split(turn: Quat, axis: Vec3, twist: f32) -> (Quat, Quat) {
    let dir = turn * axis;
    let swing = Quat::from_rotation_arc(axis, dir.normalize_or(axis));
    let rolled = (swing.inverse() * turn).normalize();
    let roll = twist_angle(rolled, axis).to_degrees().clamp(-twist, twist);
    (swing, Quat::from_axis_angle(axis, roll.to_radians()))
}

/// The angle (degrees) between two rotations, exact for nearly equal ones
/// too (`Quat::angle_between`'s arc cosine reads 0.04° for a rotation equal
/// to the last bit).
fn angle_between(a: Quat, b: Quat) -> f32 {
    let turn = a.inverse() * b;
    let along = Vec3::new(turn.x, turn.y, turn.z).length();
    (2.0 * along.atan2(turn.w.abs())).to_degrees()
}
