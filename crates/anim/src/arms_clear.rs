//! Hands that hang clear of the body (2026-12-26). A clip is made on one
//! body: on a wider one (heavier, wider hips, a jacket over them) a hand
//! that hangs beside the thigh in the clip goes into it. After the
//! Animator's pose, each arm whose hand or forearm comes nearer the hips,
//! the waist or the thigh on its side than [`CLEAR`] turns out at the
//! shoulder, about the line ahead of it, by as much as it takes. The body
//! is its capsules ([`crate::body_capsules`]) fitted to the character as it
//! is: its identity's shape and the clothes it wears, each as wide as it
//! goes to the side there ([`BodyCapsules::side_radius`]). Only out of the body, never
//! in: an arm already clear is left as the clip has it, and the turn is
//! worked out from each frame's pose alone, so it grows and fades as the
//! hand nears and leaves the body, with no jump: the nearest approach is
//! taken over the whole forearm and hand, not one point that can jump
//! along it ([`worst`]). IKControls and a held
//! Tool's grip come after, so a hand that reaches still reaches.

use axcenity_assets::{Pose, Rig};
use glam::{Quat, Vec3};

use crate::body_capsules::{BodyCapsules, BodyPart, Capsule};
use crate::retarget::Side;

/// How far apart (metres, the model file's space) a hand's or forearm's
/// capsule and the body's side stay. A side is where nine tenths of the
/// skin and cloth there are nearer, and a hand's capsule is its middle
/// thickness: the room left is for the rest.
pub const CLEAR: f32 = 0.015;
/// The most an arm turns out, in radians.
const MOST: f32 = 0.6;
/// How fast a turn may grow, in radians a second ([`keep_clear`]'s
/// `eased`).
pub const EASE: f32 = 1.2;
/// Times the turn is worked out again from the moved arm.
const PASSES: usize = 5;

/// The least gap on each side (left, right) between the hand and forearm
/// capsules and the body's sides beside them, past [`CLEAR`]: below 0 the
/// arm is in the body. `placed` is [`BodyCapsules::place_parts`] of a pose
/// of the skeleton `capsules` were fitted to, in its file's space.
pub fn gaps(capsules: &BodyCapsules, placed: &[(BodyPart, usize, Capsule)]) -> [f32; 2] {
    [Side::Left, Side::Right]
        .map(|side| worst(capsules, placed, side).map_or(f32::MAX, |(gap, _, _)| gap))
}

/// Points tried along each of the hand and the forearm ([`worst`]).
const SAMPLES: usize = 16;
/// How much nearer (metres) than the rest a point on the arm must be for
/// the way out to be its alone ([`worst`]).
const SOFT: f32 = 0.003;

/// The arm on `side`'s nearest approach to the body: its gap, the point
/// on the arm and the way out from the body there.
///
/// The gap is the least of the gaps at points along the hand and forearm
/// and at their nearest points to each part. The point and the way out
/// are those points' weighted by how near each comes, within [`SOFT`] of
/// the least. (2026-12-30, Paul: an arm stuttering back and forth. A
/// forearm hanging nearly along the thigh has its nearest point jump
/// along it from one frame to the next, so the turn, its line and the
/// side's width there jumped with it, up to 0.03 radians, 1 to 2 cm at
/// the hand, in an idle's breath and once a stride walking.)
fn worst(
    capsules: &BodyCapsules,
    placed: &[(BodyPart, usize, Capsule)],
    side: Side,
) -> Option<(f32, Vec3, Vec3)> {
    let find = |part: BodyPart| {
        placed
            .iter()
            .find(|(p, _, _)| *p == part)
            .map(|(_, _, c)| c)
    };
    let limbs = [find(BodyPart::Hand(side)), find(BodyPart::Forearm(side))];
    // (gap, point on the arm, way out) at each point tried.
    let mut tried: Vec<(f32, Vec3, Vec3)> = Vec::new();
    for limb in limbs.into_iter().flatten() {
        for part in [BodyPart::Hips, BodyPart::Waist, BodyPart::Thigh(side)] {
            let Some(trunk) = find(part) else {
                continue;
            };
            let gap_at = |on_limb: Vec3| {
                let along = crate::body_capsules::along_segment(on_limb, trunk.a, trunk.b);
                let on_trunk = trunk.a + (trunk.b - trunk.a) * along;
                // As wide as the skin goes to the side there.
                let radius = capsules.side_radius(part, along).unwrap_or(trunk.radius);
                let apart = on_limb - on_trunk;
                (
                    apart.length() - limb.radius - radius - CLEAR,
                    on_limb,
                    apart.normalize_or_zero(),
                )
            };
            let (nearest, _) = crate::strike::closest_points(limb.a, limb.b, trunk.a, trunk.b);
            tried.push(gap_at(nearest));
            for i in 0..=SAMPLES {
                tried.push(gap_at(limb.a.lerp(limb.b, i as f32 / SAMPLES as f32)));
            }
        }
    }
    let least = tried.iter().map(|&(gap, _, _)| gap).reduce(f32::min)?;
    let (mut weight, mut on_arm, mut out) = (0.0, Vec3::ZERO, Vec3::ZERO);
    for &(gap, point, way) in &tried {
        let w = (-(gap - least) / SOFT).exp();
        weight += w;
        on_arm += point * w;
        out += way * w;
    }
    Some((least, on_arm / weight, out.normalize_or_zero()))
}

/// Turns each arm of `pose` out at the shoulder until its hand and
/// forearm are [`CLEAR`] of the hips, waist and thigh. `upper_arms` are
/// the left and right upper arm bones. `eased`, when given, is how far
/// each arm turned the frame before and the most a turn may grow by now
/// (radians): a body that widens at once (a jacket put on, a heavier
/// build chosen) moves the arms out over a few frames, not in one jolt.
/// Returns how far each turned, in radians.
pub fn keep_clear(
    rig: &Rig,
    capsules: &BodyCapsules,
    pose: &mut Pose,
    upper_arms: [usize; 2],
    eased: Option<([f32; 2], f32)>,
) -> [f32; 2] {
    let mut turned = [0.0; 2];
    for (k, side) in [Side::Left, Side::Right].into_iter().enumerate() {
        let shoulder = upper_arms[k];
        for _ in 0..PASSES {
            let world = rig.world(pose);
            let places: Vec<Vec3> = world.iter().map(|m| m.w_axis.truncate()).collect();
            let placed = capsules.place_parts(&places, glam::Mat4::IDENTITY);
            let Some((gap, on_arm, out)) = worst(capsules, &placed, side) else {
                break;
            };
            if gap >= 0.0 || out == Vec3::ZERO {
                break;
            }
            // Turn about the line through the shoulder square to the way
            // out and to the arm, so the point on it moves straight out.
            let pivot = places[shoulder];
            let arm = on_arm - pivot;
            let Some(axis) = arm.cross(out).try_normalize() else {
                break;
            };
            let reach = arm.length().max(1e-3);
            let most = eased.map_or(MOST, |(before, step)| MOST.min(before[k] + step));
            let angle = (-gap / reach).min(most - turned[k]);
            if angle <= 1e-5 {
                break;
            }
            crate::ik::turn_bone(
                rig,
                pose,
                &world,
                shoulder,
                Quat::from_axis_angle(axis, angle),
            );
            turned[k] += angle;
        }
    }
    turned
}
