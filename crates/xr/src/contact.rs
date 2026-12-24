//! Hands that never pass through each other. Hand tracking guesses at
//! fingers it can't see (one hand behind the other, fingers laced), and
//! the character's hands aren't the wearer's shape, so solved fingers can
//! sink into the other hand or into a neighbour. After the arms are
//! placed, each finger segment and the palm are taken as capsules (a line
//! with a radius, about as thick as the character's fingers), and
//! overlapping ones are pushed apart: fingers swing at their joints,
//! palms that meet move their wrists apart. It's a best guess: where the
//! tracking is unsure, the hands touch instead of merging.

use glam::{Mat4, Quat, Vec3};

use crate::frame::HandSide;
use crate::solve::{Solver, limits, position, rotation, segment_direction, set_world_rotation};
use axcenity_anim::{Digit, HumanBone};
use axcenity_assets::BoneTransform;

/// A finger's radius as a share of the character's hand length (wrist to
/// middle fingertip): about 9 mm on a 21 cm hand.
const FINGER_RADIUS: f32 = 0.042;
/// The thumb's, a little thicker.
const THUMB_RADIUS: f32 = 0.048;
/// The palm's, from the hand bone to each knuckle: half its thickness.
const PALM_RADIUS: f32 = 0.06;
/// Passes over every overlap; each pushes them apart, and a push can
/// start another, so a few settle a laced grip.
const PASSES: usize = 6;
/// The most a finger bone turns in one pass, radians: a big push is
/// shared out over the passes, so no finger snaps.
const MOST_TURN: f32 = 0.35;
/// A distal segment with no tip bone is taken as this share of the
/// segment before it.
const TIP_SHARE: f32 = 0.8;

/// What a capsule is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// A finger's segment (0 to 2), turned by its bone.
    Finger {
        finger: usize,
        segment: usize,
        bone: usize,
    },
    /// The palm from the hand bone to one finger's knuckle.
    Palm,
}

/// One capsule of a posed hand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Capsule {
    pub side: HandSide,
    pub part: Part,
    pub from: Vec3,
    pub to: Vec3,
    pub radius: f32,
}

impl Capsule {
    /// The closest points of two capsules' lines: on `self`, on `other`.
    fn closest(&self, other: &Capsule) -> (Vec3, Vec3) {
        closest_points(self.from, self.to, other.from, other.to)
    }
}

impl Solver {
    /// Whether overlapping fingers and palms are pushed apart (on by
    /// default; off is for comparing).
    pub fn set_keep_apart(&mut self, on: bool) {
        self.keep_apart = on;
    }

    /// The capsules of `side`'s hand posed as `world`: each finger
    /// segment, and the palm from the hand bone to each finger's knuckle.
    pub(crate) fn hand_capsules(&self, world: &[Mat4], side: HandSide) -> Vec<Capsule> {
        let Some(hand) = self.bone(match side {
            HandSide::Left => HumanBone::LeftHand,
            HandSide::Right => HumanBone::RightHand,
        }) else {
            return Vec::new();
        };
        let Some(length) = self.hand_length(side) else {
            return Vec::new();
        };
        let mut capsules = Vec::new();
        let wrist = position(world, hand);
        for (finger, digit) in Digit::ALL.into_iter().enumerate() {
            let chain = &self.fingers[side.index()][finger];
            let radius = length
                * if digit == Digit::Thumb {
                    THUMB_RADIUS
                } else {
                    FINGER_RADIUS
                };
            if digit != Digit::Thumb
                && let Some(knuckle) = chain.bones[0]
            {
                capsules.push(Capsule {
                    side,
                    part: Part::Palm,
                    from: wrist,
                    to: position(world, knuckle),
                    radius: length * PALM_RADIUS,
                });
            }
            for segment in 0..3 {
                let Some(bone) = chain.bones[segment] else {
                    continue;
                };
                let from = position(world, bone);
                let to = match chain.ends[segment] {
                    Some(end) => position(world, end),
                    None => {
                        // No tip bone: the segment points on as the bone
                        // turned it, as long as a share of the one before.
                        let Some(rest) = segment_direction(&self.rest_world, chain, segment) else {
                            continue;
                        };
                        let turn =
                            rotation(&world[bone]) * rotation(&self.rest_world[bone]).inverse();
                        from + turn * rest * TIP_SHARE
                    }
                };
                capsules.push(Capsule {
                    side,
                    part: Part::Finger {
                        finger,
                        segment,
                        bone,
                    },
                    from,
                    to,
                    radius,
                });
            }
        }
        capsules
    }

    /// How deep `pose`'s palms overlap and which way the left one should
    /// move to clear the right (file space), if they do.
    pub(crate) fn palms_overlap(&self, pose: &[BoneTransform]) -> Option<Vec3> {
        self.overlap(pose, |capsule| capsule.part == Part::Palm)
    }

    /// As [`Self::palms_overlap`], for every part of the hands: what is
    /// left after the fingers have closed round the other hand (two fists
    /// knuckle to knuckle, fingers pressed straight into the other palm)
    /// is cleared by moving the wrists apart, so the hands touch.
    pub(crate) fn hands_overlap(&self, pose: &[BoneTransform]) -> Option<Vec3> {
        self.overlap(pose, |_| true)
    }

    fn overlap(&self, pose: &[BoneTransform], counts: impl Fn(&Capsule) -> bool) -> Option<Vec3> {
        let world = self.rig.world(pose);
        let palms = |side| {
            self.hand_capsules(&world, side)
                .into_iter()
                .filter(|capsule| counts(capsule))
                .collect::<Vec<_>>()
        };
        let (left, right) = (palms(HandSide::Left), palms(HandSide::Right));
        let mut push = Vec3::ZERO;
        let mut deepest = 0.0_f32;
        for a in &left {
            for b in &right {
                let (pa, pb) = a.closest(b);
                let gap = pa.distance(pb);
                let depth = a.radius + b.radius - gap;
                if depth > 0.0 {
                    let away = (pa - pb)
                        .try_normalize()
                        .unwrap_or(Vec3::Y.cross(self.forward));
                    push += away * depth;
                    deepest = deepest.max(depth);
                }
            }
        }
        // The pushes' way, as deep as the deepest overlap.
        push.try_normalize().map(|away| away * deepest)
    }

    /// Pushes overlapping fingers apart, between the hands and between
    /// neighbours of one hand, by swinging finger bones at their joints.
    pub(crate) fn part_fingers(&self, pose: &mut [BoneTransform]) {
        for _ in 0..PASSES {
            let world = self.rig.world(pose);
            let capsules: Vec<Capsule> = HandSide::BOTH
                .into_iter()
                .flat_map(|side| self.hand_capsules(&world, side))
                .collect();
            // Each hand's palm middle: a finger pushed out of the other
            // hand goes back toward its own side, the same way every
            // frame, never through to the far side.
            let middle = |side: HandSide| {
                let ends: Vec<Vec3> = capsules
                    .iter()
                    .filter(|c| c.side == side && c.part == Part::Palm)
                    .flat_map(|c| [c.from, c.to])
                    .collect();
                (!ends.is_empty()).then(|| ends.iter().sum::<Vec3>() / ends.len() as f32)
            };
            let own_side = match (middle(HandSide::Left), middle(HandSide::Right)) {
                (Some(left), Some(right)) => (left - right).try_normalize(),
                _ => None,
            };
            // Each bone's wanted push: summed, then applied once a pass.
            let mut pushes: Vec<(HandSide, usize, usize, usize, Vec3, Vec3)> = Vec::new();
            for (i, a) in capsules.iter().enumerate() {
                for b in &capsules[i + 1..] {
                    // Fingers of one hand lie side by side as tracked
                    // (the runtime's own hand model keeps them apart):
                    // only the two hands are kept out of each other.
                    if a.side == b.side {
                        continue;
                    }
                    let (pa, pb) = a.closest(b);
                    let gap = pa.distance(pb);
                    let depth = a.radius + b.radius - gap;
                    if depth <= 0.0 {
                        continue;
                    }
                    let away = match (pa - pb).try_normalize() {
                        // `a` pushed toward its own hand's side.
                        // As far as it points across to the far side, it
                        // is bent back toward `a`'s own (smoothly, so it
                        // can't flip as the two lines cross).
                        Some(away) => match own_side {
                            Some(left) => {
                                let toward = if a.side == HandSide::Left {
                                    left
                                } else {
                                    -left
                                };
                                let back = (-away.dot(toward)).max(0.0) * 2.0;
                                (away + toward * back).try_normalize().unwrap_or(toward)
                            }
                            None => away,
                        },
                        // Crossing exactly: apart across both lines.
                        None => (a.to - a.from)
                            .cross(b.to - b.from)
                            .try_normalize()
                            .unwrap_or(Vec3::Y),
                    };
                    // Fingers share the push; against a palm the finger
                    // takes it all.
                    let (share_a, share_b) = match (a.part, b.part) {
                        (Part::Finger { .. }, Part::Finger { .. }) => (0.5, 0.5),
                        (Part::Finger { .. }, Part::Palm) => (1.0, 0.0),
                        (Part::Palm, Part::Finger { .. }) => (0.0, 1.0),
                        (Part::Palm, Part::Palm) => (0.0, 0.0),
                    };
                    if let Part::Finger {
                        finger,
                        bone,
                        segment,
                    } = a.part
                    {
                        let push = away * depth * share_a;
                        pushes.push((a.side, finger, bone, segment, lever(a, pa), push));
                    }
                    if let Part::Finger {
                        finger,
                        bone,
                        segment,
                    } = b.part
                    {
                        let push = -away * depth * share_b;
                        pushes.push((b.side, finger, bone, segment, lever(b, pb), push));
                    }
                }
            }
            if pushes.is_empty() {
                return;
            }
            // Parents first, so a child's turn is worked out from where
            // its parent left it... applied in one go from this pass's
            // world, then the next pass checks again.
            pushes.sort_by_key(|&(_, _, bone, _, _, _)| bone);
            let mut turned: Vec<(usize, Quat)> = Vec::new();
            for (side, finger, bone, segment, at, push) in pushes {
                let joint = position(&world, bone);
                let arm = at - joint;
                let Some(turn) = swing(arm, arm + push) else {
                    continue;
                };
                let turn = if Digit::ALL[finger] == Digit::Thumb {
                    // A thumb joint past the first gives way only about
                    // its hinge, never sideways.
                    if segment > 0 {
                        about(turn, world[bone].x_axis.truncate())
                    } else {
                        turn
                    }
                } else {
                    // A finger that meets the other hand closes around it,
                    // as a hand does: it curls further, never opens,
                    // bends backward or splays, and no further than its
                    // joint reaches. What a curl can't clear the wrists
                    // take ([`Solver::hands_overlap`]).
                    let Some((hinge, curl)) = self.finger_curl(&world, side, finger, segment)
                    else {
                        continue;
                    };
                    let reach = limits(Digit::ALL[finger], segment).curl.1.to_radians() - curl;
                    let closing = signed_angle(turn, hinge).min(reach);
                    if closing <= 0.0 {
                        continue;
                    }
                    Quat::from_axis_angle(hinge, closing)
                };
                match turned.iter_mut().find(|(b, _)| *b == bone) {
                    Some((_, sum)) => *sum = (turn * *sum).normalize(),
                    None => turned.push((bone, turn)),
                }
            }
            // Children's world turns follow their parents', so turn each
            // bone from the pose as its parents now are.
            for (bone, turn) in turned {
                let world = self.rig.world(pose);
                set_world_rotation(
                    &self.rig,
                    pose,
                    &world,
                    bone,
                    limit(turn, MOST_TURN) * rotation(&world[bone]),
                );
            }
        }
    }
}

impl Solver {
    /// A finger's curl hinge in `world` and how far it is curled there
    /// (radians, toward the palm, from where its parent carries it).
    pub(crate) fn finger_curl(
        &self,
        world: &[Mat4],
        side: HandSide,
        finger: usize,
        segment: usize,
    ) -> Option<(Vec3, f32)> {
        let chain = &self.fingers[side.index()][finger];
        let bone = chain.bones[segment]?;
        let rest = segment_direction(&self.rest_world, chain, segment)?;
        let turned =
            |bone: usize| rotation(&world[bone]) * rotation(&self.rest_world[bone]).inverse();
        let follow = self.rig.bones[bone].parent.map_or(Quat::IDENTITY, turned);
        let following = (follow * rest).try_normalize()?;
        let now = (turned(bone) * rest).try_normalize()?;
        let hinge = (follow * -self.rest_world[bone].x_axis.truncate()).try_normalize()?;
        let palm = hinge.cross(following);
        Some((hinge, now.dot(palm).atan2(now.dot(following))))
    }
}

/// Where on `capsule` to push it from: the closest point, but at least
/// half way along, so a push at the joint still turns the bone.
fn lever(capsule: &Capsule, at: Vec3) -> Vec3 {
    let along = capsule.to - capsule.from;
    let length = along.length_squared();
    if length <= 1e-12 {
        return capsule.to;
    }
    let t = ((at - capsule.from).dot(along) / length).clamp(0.5, 1.0);
    capsule.from + along * t
}

/// The turn that swings `from` onto `to`'s direction.
fn swing(from: Vec3, to: Vec3) -> Option<Quat> {
    let (from, to) = (from.try_normalize()?, to.try_normalize()?);
    Some(Quat::from_rotation_arc(from, to))
}

/// The part of `turn` about `axis` (its twist about it).
/// How far `turn` turns about `axis` (radians, by the right hand: its
/// twist about the axis, from -π to π).
fn signed_angle(turn: Quat, axis: Vec3) -> f32 {
    let twist = about(turn, axis);
    let along = twist.xyz().dot(axis.normalize_or_zero());
    let angle = 2.0 * along.atan2(twist.w);
    if angle > std::f32::consts::PI {
        angle - std::f32::consts::TAU
    } else if angle < -std::f32::consts::PI {
        angle + std::f32::consts::TAU
    } else {
        angle
    }
}

fn about(turn: Quat, axis: Vec3) -> Quat {
    let Some(axis) = axis.try_normalize() else {
        return Quat::IDENTITY;
    };
    let along = turn.xyz().dot(axis) * axis;
    let twist = Quat::from_xyzw(along.x, along.y, along.z, turn.w);
    if twist.length_squared() <= 1e-12 {
        Quat::IDENTITY
    } else {
        twist.normalize()
    }
}

/// `turn`, cut down to at most `most` radians.
fn limit(turn: Quat, most: f32) -> Quat {
    let (axis, angle) = turn.to_axis_angle();
    if angle <= most || !axis.is_finite() {
        turn
    } else {
        Quat::from_axis_angle(axis, most)
    }
}

/// The closest points between segments `a0`-`a1` and `b0`-`b1`.
pub(crate) fn closest_points(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3) -> (Vec3, Vec3) {
    let (d1, d2, r) = (a1 - a0, b1 - b0, a0 - b0);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    let eps = 1e-12;
    let (s, t) = if a <= eps && e <= eps {
        (0.0, 0.0)
    } else if a <= eps {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= eps {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s = if denom > eps {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    (a0 + d1 * s, b0 + d2 * t)
}
