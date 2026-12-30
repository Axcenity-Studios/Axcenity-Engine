//! A humanoid's body as a few capsules fitted to its skin: the hips, the
//! belly, the chest, the head, and the upper arm, forearm, hand, thigh,
//! shin and foot of each side. Cloth collides with them and the ragdoll
//! is built from them.
//!
//! - [`BodyCapsules::of`] works the capsules out once per model. Each capsule
//!   runs between two points made from the skeleton's joints (a hand's
//!   from the wrist out past the middle knuckle, the hips' across from one
//!   hip joint to the other), so it needs only where the bones are. Its
//!   radius is the middle distance of the skin it covers from its line: the
//!   corners weighted mostly to its bones, in the rest pose.
//! - [`BodyCapsules::place`] puts them where a pose has the bones, as
//!   [`Capsule`]s in whatever space it's given.
//! - [`crate::Animators::body_capsules`] does both for a MeshPart as it was
//!   posed this frame, in the world.

use axcenity_assets::{LiveIdentity, Model, Rig};
use glam::{Mat4, Vec3};

use crate::retarget::{Digit, HumanBone, HumanoidMap, Segment, Side};

/// One capsule of a body: the segment from `a` to `b`, swept by `radius`.
#[derive(Clone, Debug, PartialEq)]
pub struct Capsule {
    /// The bone it moves with (its body's main bone, such as
    /// `LeftUpperArm`).
    pub bone: String,
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

/// The part of the body a capsule stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyPart {
    Hips,
    Waist,
    Chest,
    Head,
    UpperArm(Side),
    Forearm(Side),
    Hand(Side),
    Thigh(Side),
    Shin(Side),
    Foot(Side),
}

/// A point made from bones: the sum of their places times their weights
/// (weights adding up to 1; outside 0..1 it lies past them).
type Mix = Vec<(usize, f32)>;

/// One capsule of a [`BodyCapsules`], in the model file's space.
#[derive(Clone, Debug, PartialEq)]
pub struct CapsuleShape {
    pub part: BodyPart,
    /// The bone it moves with.
    pub bone: usize,
    a: Mix,
    b: Mix,
    /// In the model file's space.
    pub radius: f32,
    /// How far out its skin goes to either side (nine tenths of the skin
    /// across from its line nearer), in [`SIDE_BANDS`] bands from `a` to
    /// `b`, in the model file's space: what a hand hanging beside it keeps
    /// clear of ([`BodyCapsules::side_radius`]). A belly or a seat further
    /// out ahead or behind doesn't count; a thigh's narrowing to the knee
    /// and the hips' flare do.
    pub sides: [f32; SIDE_BANDS],
}

/// How many bands along its line a capsule's [`CapsuleShape::sides`] has.
pub const SIDE_BANDS: usize = 8;
/// The share of a band's skin to the side nearer its line than its side
/// radius.
const OUTER_SHARE: f32 = 0.9;
/// How much of the way from a capsule's line to its skin goes across the
/// body (the file's x) for the skin to count as at its side: within about
/// 45 degrees of straight across.
const SIDEWAYS: f32 = 0.7;

/// A model's body capsules, worked out once ([`BodyCapsules::of`]).
#[derive(Clone, Debug, PartialEq)]
pub struct BodyCapsules {
    pub capsules: Vec<CapsuleShape>,
    names: Vec<String>,
}

/// The share of a capsule's skin closer to its line than its radius: half,
/// but less for a hand, which is flat.
fn radius_share(part: BodyPart) -> f32 {
    match part {
        BodyPart::Hand(_) => 0.3,
        _ => 0.5,
    }
}

fn side_role(side: Side, left: HumanBone, right: HumanBone) -> HumanBone {
    match side {
        Side::Left => left,
        Side::Right => right,
    }
}

/// Where each capsule runs (as mixes of roles) and which roles' bones are
/// its own.
fn layout(map: &HumanoidMap) -> Vec<(BodyPart, HumanBone, Mix, Mix)> {
    use HumanBone::*;
    let at = |role: HumanBone| map.get(role);
    let mut out = Vec::new();
    let mut push = |segment, owner: HumanBone, a: Option<Mix>, b: Option<Mix>| {
        if let (Some(a), Some(b)) = (a, b) {
            out.push((segment, owner, a, b));
        }
    };
    let mix = |parts: &[(HumanBone, f32)]| -> Option<Mix> {
        parts
            .iter()
            .map(|&(role, weight)| Some((at(role)?, weight)))
            .collect()
    };
    let chest = if at(UpperChest).is_some() {
        UpperChest
    } else {
        Chest
    };
    // The hips: across, from one hip joint to the other, raised a little
    // toward the spine.
    push(
        BodyPart::Hips,
        Hips,
        mix(&[(LeftUpperLeg, 0.75), (Spine, 0.25)]),
        mix(&[(RightUpperLeg, 0.75), (Spine, 0.25)]),
    );
    // The waist: across, between the spine and chest joints, as wide as
    // the hip joints are apart.
    push(
        BodyPart::Waist,
        Spine,
        mix(&[
            (Spine, 0.5),
            (chest, 0.5),
            (LeftUpperLeg, 0.3),
            (RightUpperLeg, -0.3),
        ]),
        mix(&[
            (Spine, 0.5),
            (chest, 0.5),
            (RightUpperLeg, 0.3),
            (LeftUpperLeg, -0.3),
        ]),
    );
    // The chest: across, from armpit to armpit.
    push(
        BodyPart::Chest,
        chest,
        mix(&[(LeftUpperArm, 0.6), (chest, 0.4)]),
        mix(&[(RightUpperArm, 0.6), (chest, 0.4)]),
    );
    // The head: from the neck out past the head joint to the crown.
    let neck = if at(Neck).is_some() { Neck } else { chest };
    push(
        BodyPart::Head,
        Head,
        mix(&[(Head, 0.6), (neck, 0.4)]),
        mix(&[(Head, 1.9), (neck, -0.9)]),
    );
    for side in [Side::Left, Side::Right] {
        let upper = side_role(side, LeftUpperArm, RightUpperArm);
        let lower = side_role(side, LeftLowerArm, RightLowerArm);
        let hand = side_role(side, LeftHand, RightHand);
        let knuckle = Finger(side, Digit::Middle, Segment::Proximal);
        push(
            BodyPart::UpperArm(side),
            upper,
            mix(&[(upper, 1.0)]),
            mix(&[(lower, 1.0)]),
        );
        push(
            BodyPart::Forearm(side),
            lower,
            mix(&[(lower, 1.0)]),
            mix(&[(hand, 1.0)]),
        );
        push(
            BodyPart::Hand(side),
            hand,
            mix(&[(hand, 0.8), (knuckle, 0.2)]),
            mix(&[(knuckle, 1.6), (hand, -0.6)]),
        );
        let thigh = side_role(side, LeftUpperLeg, RightUpperLeg);
        let shin = side_role(side, LeftLowerLeg, RightLowerLeg);
        let foot = side_role(side, LeftFoot, RightFoot);
        let toes = side_role(side, LeftToes, RightToes);
        push(
            BodyPart::Thigh(side),
            thigh,
            mix(&[(thigh, 1.0)]),
            mix(&[(shin, 1.0)]),
        );
        push(
            BodyPart::Shin(side),
            shin,
            mix(&[(shin, 1.0)]),
            mix(&[(foot, 1.0)]),
        );
        push(
            BodyPart::Foot(side),
            foot,
            mix(&[(foot, 0.85), (toes, 0.15)]),
            mix(&[(toes, 1.3), (foot, -0.3)]),
        );
    }
    out
}

fn is_trunk(part: BodyPart) -> bool {
    matches!(part, BodyPart::Hips | BodyPart::Waist | BodyPart::Chest)
}

fn point(mix: &[(usize, f32)], places: &[Vec3]) -> Vec3 {
    mix.iter()
        .map(|&(bone, weight)| places[bone] * weight)
        .sum()
}

/// The distance from `p` to the segment `a`-`b`.
fn from_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    p.distance(a + (b - a) * along_segment(p, a, b))
}

/// How far along the segment from `a` to `b` (0 to 1) its point nearest
/// `p` is.
pub(crate) fn along_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    if ab.length_squared() > 0.0 {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// `primitive`'s corners with the blend shapes of `weights` (each shape's
/// index in the model's morph targets and its weight) added in.
fn shaped(primitive: &axcenity_assets::Primitive, weights: &[(usize, f32)]) -> Vec<[f32; 3]> {
    let mut positions = primitive.positions.clone();
    for morph in &primitive.morphs {
        let Some(&(_, weight)) = weights
            .iter()
            .find(|(index, _)| *index == usize::from(morph.target))
        else {
            continue;
        };
        for (corner, delta) in morph.corners.iter().zip(&morph.positions) {
            if let Some(at) = positions.get_mut(*corner as usize) {
                for axis in 0..3 {
                    at[axis] += delta[axis] * weight;
                }
            }
        }
    }
    positions
}

/// The band of [`CapsuleShape::sides`] at `along` (0 to 1) its line.
fn band(along: f32) -> usize {
    ((along * SIDE_BANDS as f32) as usize).min(SIDE_BANDS - 1)
}

impl BodyCapsules {
    /// The capsules of `model`'s body, or `None` if it has no humanoid
    /// skeleton.
    pub fn of(model: &Model) -> Option<BodyCapsules> {
        Self::of_worn(model, None)
    }

    /// The capsules of `model`'s body as it wears `identity` live (its
    /// shape weights in the skin, its bone changes in the skeleton): a
    /// heavier or wider-hipped character's own, where [`Self::of`] gives
    /// the base body's.
    pub fn of_worn(model: &Model, identity: Option<&LiveIdentity>) -> Option<BodyCapsules> {
        Self::of_dressed(model, identity, &[])
    }

    /// [`Self::of_worn`], with what the body wears over it (each a model
    /// made on the same skeleton, and the identity it wears live) counted
    /// in each capsule's [`CapsuleShape::sides`]: a jacket's hem stands
    /// out past the hips, and a hand hanging beside them keeps clear of it.
    /// The middle radii are the skin's alone.
    pub fn of_dressed(
        model: &Model,
        identity: Option<&LiveIdentity>,
        clothes: &[(&Model, Option<&LiveIdentity>)],
    ) -> Option<BodyCapsules> {
        let rig = model.rig.as_deref()?;
        let map = HumanoidMap::detect(&rig.bones);
        let layout = layout(&map);
        if layout.is_empty() {
            return None;
        }
        let mut rest = rig.rest_pose();
        if let Some(identity) = identity {
            // The skeleton moved by the identity; the skin stays as its
            // shapes put it (the bind goes with the bones).
            identity.settle(&mut rest);
        }
        // In the file's own space: the fitted one is squashed into a cube,
        // which would make a round arm flat.
        let places: Vec<Vec3> = rig
            .world(&rest)
            .iter()
            .map(|m| m.w_axis.truncate())
            .collect();
        // The bones whose skin each capsule covers: its own, and the neck's
        // for the head.
        let mut owners: Vec<(usize, usize)> = layout
            .iter()
            .enumerate()
            .filter_map(|(index, (_, owner, ..))| Some((map.get(*owner)?, index)))
            .collect();
        if let (Some(neck), Some(head)) = (
            map.get(HumanBone::Neck),
            layout.iter().position(|(part, ..)| *part == BodyPart::Head),
        ) {
            owners.push((neck, head));
        }
        // Each bone's capsule: its own, or the nearest above it that is
        // one's (a twist bone's, a finger's, the eyes'; a collarbone's is
        // the chest's).
        let owner_of: Vec<Option<usize>> = (0..rig.bones.len())
            .map(|bone| {
                let mut at = Some(bone);
                while let Some(b) = at {
                    if let Some(&(_, index)) = owners.iter().find(|(owner, _)| *owner == b) {
                        return Some(index);
                    }
                    at = rig.bones[b].parent.filter(|&p| p < b);
                }
                None
            })
            .collect();
        let lines: Vec<(Vec3, Vec3)> = layout
            .iter()
            .map(|(_, _, a, b)| (point(a, &places), point(b, &places)))
            .collect();
        let trunk: Vec<usize> = (0..layout.len())
            .filter(|&i| is_trunk(layout[i].0))
            .collect();
        let mut distances: Vec<Vec<f32>> = vec![Vec::new(); layout.len()];
        // The skin to either side of each line (across the body, where a
        // hanging arm meets it), for its outer radius.
        let mut sides: Vec<[Vec<f32>; SIDE_BANDS]> = vec![Default::default(); layout.len()];
        // The body's skin, then each garment's over it (its bones found in
        // the body's skeleton by name).
        let skins = std::iter::once((model, identity, true)).chain(
            clothes
                .iter()
                .map(|&(model, identity)| (model, identity, false)),
        );
        for (worn, identity, skin) in skins {
            let Some(own) = worn.rig.as_deref() else {
                continue;
            };
            let body_bone: Vec<Option<usize>> = if skin {
                (0..own.bones.len()).map(Some).collect()
            } else {
                own.bones.iter().map(|bone| rig.bone(&bone.name)).collect()
            };
            let joints = own.joint_matrices(&own.rest_pose());
            let unfit = own.fit.inverse();
            let weights: &[(usize, f32)] = identity.map_or(&[], |identity| identity.weights());
            for primitive in &worn.primitives {
                if primitive.weights.len() != primitive.positions.len() {
                    continue;
                }
                let positions = shaped(primitive, weights);
                for ((position, joint), weight) in positions
                    .iter()
                    .zip(&primitive.joints)
                    .zip(&primitive.weights)
                {
                    let Some((most, _)) = joint
                        .iter()
                        .zip(weight)
                        .max_by(|a, b| a.1.total_cmp(b.1))
                        .filter(|(_, w)| **w > 0.0)
                    else {
                        continue;
                    };
                    let Some(bone) = own
                        .joints
                        .get(usize::from(*most))
                        .and_then(|j| body_bone.get(j.bone).copied().flatten())
                    else {
                        continue;
                    };
                    let Some(index) = owner_of.get(bone).copied().flatten() else {
                        continue;
                    };
                    let corner = Vec3::from(*position);
                    let at: Vec3 = joint
                        .iter()
                        .zip(weight)
                        .filter_map(|(j, w)| {
                            let matrix = joints.get(usize::from(*j))?;
                            Some(matrix.transform_point3(corner) * *w)
                        })
                        .sum();
                    let at = unfit.transform_point3(at);
                    // The trunk's three lie across it, one over another: its
                    // skin goes to the nearest.
                    let index = if is_trunk(layout[index].0) {
                        trunk
                            .iter()
                            .copied()
                            .min_by(|x, y| {
                                let (a, b) = lines[*x];
                                let (c, d) = lines[*y];
                                from_segment(at, a, b).total_cmp(&from_segment(at, c, d))
                            })
                            .unwrap_or(index)
                    } else {
                        index
                    };
                    let (a, b) = lines[index];
                    let along = along_segment(at, a, b);
                    let off = at - (a + (b - a) * along);
                    if skin {
                        distances[index].push(off.length());
                    }
                    if off.x.abs() >= SIDEWAYS * off.length() {
                        sides[index][band(along)].push(off.length());
                    }
                }
            }
        }
        let capsules = layout
            .iter()
            .zip(&lines)
            .zip(distances.into_iter().zip(sides))
            .filter_map(
                |(((segment, owner, a, b), (start, end)), (mut found, mut side))| {
                    let bone = map.get(*owner)?;
                    let share = |found: &mut Vec<f32>, share: f32| {
                        let at = ((found.len() - 1) as f32 * share) as usize;
                        *found.select_nth_unstable_by(at, f32::total_cmp).1
                    };
                    let radius = if found.len() >= 8 {
                        share(&mut found, radius_share(*segment))
                    } else {
                        // No skin weighted to it: a quarter of its length.
                        start.distance(*end) * 0.25
                    };
                    // A band with too little skin to tell takes the whole
                    // side's, or the middle radius.
                    let mut all: Vec<f32> = side.iter().flatten().copied().collect();
                    let whole = if all.len() >= 8 {
                        share(&mut all, OUTER_SHARE)
                    } else {
                        radius
                    };
                    let sides = std::array::from_fn(|k| {
                        if side[k].len() >= 8 {
                            share(&mut side[k], OUTER_SHARE)
                        } else {
                            whole
                        }
                    });
                    Some(CapsuleShape {
                        part: *segment,
                        bone,
                        a: a.clone(),
                        b: b.clone(),
                        radius,
                        sides,
                    })
                },
            )
            .collect();
        let names = rig.bones.iter().map(|bone| bone.name.clone()).collect();
        Some(BodyCapsules { capsules, names })
    }

    /// How far `part`'s skin goes out to the side `along` its line (0 at
    /// its `a`, 1 at its `b`), in the model file's space
    /// ([`CapsuleShape::sides`]), or `None` when it has no such part.
    pub fn side_radius(&self, part: BodyPart, along: f32) -> Option<f32> {
        let shape = self.capsules.iter().find(|shape| shape.part == part)?;
        // Between the middles of the bands, so the width doesn't step as
        // the nearest point moves along (2026-12-30: an arm kept clear of
        // the thigh jolted 1 to 2 cm where it crossed into the next band).
        let at =
            (along.clamp(0.0, 1.0) * SIDE_BANDS as f32 - 0.5).clamp(0.0, (SIDE_BANDS - 1) as f32);
        let low = (at as usize).min(SIDE_BANDS - 2);
        let share = at - low as f32;
        Some(shape.sides[low] + (shape.sides[low + 1] - shape.sides[low]) * share)
    }

    /// The capsules where `places` has the bones (each bone's origin, in
    /// the model file's space, as [`Rig::world`] gives them), carried into
    /// another space by `to_space` (for the world, a MeshPart's placement
    /// of its file's space). A radius is scaled by how `to_space` scales
    /// on average.
    pub fn place(&self, places: &[Vec3], to_space: Mat4) -> Vec<Capsule> {
        let (scale, _, _) = to_space.to_scale_rotation_translation();
        let scale = (scale.x.abs() * scale.y.abs() * scale.z.abs()).cbrt();
        self.capsules
            .iter()
            .filter(|shape| {
                shape
                    .a
                    .iter()
                    .chain(&shape.b)
                    .all(|(bone, _)| *bone < places.len())
            })
            .map(|shape| Capsule {
                bone: self.names.get(shape.bone).cloned().unwrap_or_default(),
                a: to_space.transform_point3(point(&shape.a, places)),
                b: to_space.transform_point3(point(&shape.b, places)),
                radius: shape.radius * scale,
            })
            .collect()
    }

    /// The capsules in the rest pose of `rig`, in its file's space.
    pub fn at_rest(&self, rig: &Rig) -> Vec<Capsule> {
        self.parts_at_rest(rig)
            .into_iter()
            .map(|(_, _, capsule)| capsule)
            .collect()
    }

    /// Each capsule in the rest pose of `rig` (file space) with the part it
    /// stands for and its bone's index: what the ragdoll builds from.
    pub fn parts_at_rest(&self, rig: &Rig) -> Vec<(BodyPart, usize, Capsule)> {
        let places: Vec<Vec3> = rig
            .world(&rig.rest_pose())
            .iter()
            .map(|m| m.w_axis.truncate())
            .collect();
        self.place_parts(&places, Mat4::IDENTITY)
    }

    /// [`place`](Self::place), with each capsule's part and its bone's
    /// index: what a strike ([`crate::strike`]) bakes.
    pub fn place_parts(&self, places: &[Vec3], to_space: Mat4) -> Vec<(BodyPart, usize, Capsule)> {
        let kept = self.capsules.iter().filter(|shape| {
            shape
                .a
                .iter()
                .chain(&shape.b)
                .all(|(bone, _)| *bone < places.len())
        });
        kept.zip(self.place(places, to_space))
            .map(|(shape, capsule)| (shape.part, shape.bone, capsule))
            .collect()
    }
}
