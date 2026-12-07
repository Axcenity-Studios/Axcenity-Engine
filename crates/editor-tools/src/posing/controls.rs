//! A humanoid's controls in the preview (toolkit Phase 6): a handle at each
//! hand and foot that drags it where it goes, the arm or leg bending to
//! follow (IK, two bones), a ring round the hips that moves the body, and
//! rings round the chest and head that pick them to turn, and a knob
//! out from each elbow and knee that swings it round (the limb's
//! direction), the hand or foot staying where it is.
//!
//! They're found by bone role ([`HumanoidMap::detect`]), drawn over the
//! model, and never saved: what they do is ordinary bone keys.

use axcenity_anim::{HumanBone, HumanoidMap, Side};
use axcenity_assets::Rig;
use axcenity_render::glam::Vec3;
use eframe::egui;

use crate::gizmo::Tool;
use crate::screen::Screen;

/// How close (in points) the mouse must be to a control to grab it.
const GRAB: f32 = 8.0;
/// Half a hand or foot handle's side, in points.
pub(super) const HANDLE: f32 = 7.0;
/// How many points a ring is drawn with.
const RING_POINTS: usize = 40;

/// What a control does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKind {
    /// Drags the hand; the forearm and upper arm turn to follow.
    Hand(Side),
    /// Drags the foot; the lower and upper leg turn to follow.
    Foot(Side),
    /// Moves the hips, and so the body.
    Hips,
    /// Picks the chest to turn.
    Chest,
    /// Picks the head to turn.
    Head,
    /// Swings the arm round the line from its shoulder to its hand, so the
    /// elbow points another way; the hand stays put.
    Elbow(Side),
    /// Swings the leg round the line from its hip to its foot (the knee's
    /// direction); the foot stays put.
    Knee(Side),
}

impl ControlKind {
    pub fn label(self) -> &'static str {
        match self {
            ControlKind::Hand(Side::Left) => "Left hand",
            ControlKind::Hand(Side::Right) => "Right hand",
            ControlKind::Foot(Side::Left) => "Left foot",
            ControlKind::Foot(Side::Right) => "Right foot",
            ControlKind::Hips => "Hips",
            ControlKind::Chest => "Chest",
            ControlKind::Head => "Head",
            ControlKind::Elbow(Side::Left) => "Left elbow direction",
            ControlKind::Elbow(Side::Right) => "Right elbow direction",
            ControlKind::Knee(Side::Left) => "Left knee direction",
            ControlKind::Knee(Side::Right) => "Right knee direction",
        }
    }

    /// How many bones above it a drag turns, for a control that drags a
    /// joint by turning the bones above it.
    pub fn chain(self) -> Option<usize> {
        match self {
            ControlKind::Hand(_) | ControlKind::Foot(_) => Some(2),
            _ => None,
        }
    }

    /// Whether pressing it starts dragging its joint (rather than only
    /// picking its bone).
    pub fn drags(self) -> bool {
        matches!(
            self,
            ControlKind::Hand(_)
                | ControlKind::Foot(_)
                | ControlKind::Hips
                | ControlKind::Elbow(_)
                | ControlKind::Knee(_)
        )
    }

    /// An elbow or knee knob, which swings its limb.
    pub fn is_pole(self) -> bool {
        matches!(self, ControlKind::Elbow(_) | ControlKind::Knee(_))
    }

    /// The tool its bone gets when it's picked.
    pub fn tool(self) -> Tool {
        if self.drags() && !self.is_pole() {
            Tool::Move
        } else {
            Tool::Rotate
        }
    }

    /// A ring round the body, rather than a handle on a joint.
    pub fn is_ring(self) -> bool {
        matches!(
            self,
            ControlKind::Hips | ControlKind::Chest | ControlKind::Head
        )
    }
}

/// A control and the bone it works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    pub kind: ControlKind,
    pub bone: usize,
}

/// `rig`'s controls, if it's a humanoid (hips, a hand or a foot, and a
/// head found by name): hips, chest and head, then hands, then feet.
pub fn controls(rig: &Rig) -> Vec<Control> {
    let map = HumanoidMap::detect(&rig.bones);
    if map.get(HumanBone::Hips).is_none() || map.get(HumanBone::Head).is_none() {
        return Vec::new();
    }
    let chest = [HumanBone::UpperChest, HumanBone::Chest, HumanBone::Spine]
        .into_iter()
        .find_map(|role| map.get(role));
    [
        (ControlKind::Hips, map.get(HumanBone::Hips)),
        (ControlKind::Chest, chest),
        (ControlKind::Head, map.get(HumanBone::Head)),
        (ControlKind::Hand(Side::Left), map.get(HumanBone::LeftHand)),
        (
            ControlKind::Hand(Side::Right),
            map.get(HumanBone::RightHand),
        ),
        (ControlKind::Foot(Side::Left), map.get(HumanBone::LeftFoot)),
        (
            ControlKind::Foot(Side::Right),
            map.get(HumanBone::RightFoot),
        ),
        (
            ControlKind::Elbow(Side::Left),
            map.get(HumanBone::LeftLowerArm),
        ),
        (
            ControlKind::Elbow(Side::Right),
            map.get(HumanBone::RightLowerArm),
        ),
        (
            ControlKind::Knee(Side::Left),
            map.get(HumanBone::LeftLowerLeg),
        ),
        (
            ControlKind::Knee(Side::Right),
            map.get(HumanBone::RightLowerLeg),
        ),
    ]
    .into_iter()
    .filter_map(|(kind, bone)| bone.map(|bone| Control { kind, bone }))
    .collect()
}

/// An elbow or knee knob's limb in `rig`: its upper bone, the bone the
/// knob is on (forearm or shin) and the hand or foot at its end.
pub fn limb(rig: &Rig, kind: ControlKind) -> Option<(usize, usize, usize)> {
    use HumanBone::*;
    let roles = match kind {
        ControlKind::Elbow(Side::Left) => (LeftUpperArm, LeftLowerArm, LeftHand),
        ControlKind::Elbow(Side::Right) => (RightUpperArm, RightLowerArm, RightHand),
        ControlKind::Knee(Side::Left) => (LeftUpperLeg, LeftLowerLeg, LeftFoot),
        ControlKind::Knee(Side::Right) => (RightUpperLeg, RightLowerLeg, RightFoot),
        _ => return None,
    };
    let map = HumanoidMap::detect(&rig.bones);
    Some((map.get(roles.0)?, map.get(roles.1)?, map.get(roles.2)?))
}

/// Which way a limb bends: from the line between its top and end joints
/// out to its middle joint (square to that line). A straight limb bends
/// `fallback`'s way.
pub fn bend(top: Vec3, middle: Vec3, end: Vec3, fallback: Vec3) -> Vec3 {
    let axis = (end - top).normalize_or_zero();
    let off = middle - top;
    let out = off - axis * off.dot(axis);
    if out.length() > 1e-4 {
        return out.normalize();
    }
    let fallback = fallback - axis * fallback.dot(axis);
    if fallback.length() > 1e-4 {
        fallback.normalize()
    } else {
        axis.any_orthonormal_vector()
    }
}

/// The feet among `controls`.
pub fn feet(controls: &[Control]) -> Vec<usize> {
    controls
        .iter()
        .filter(|control| matches!(control.kind, ControlKind::Foot(_)))
        .map(|control| control.bone)
        .collect()
}

/// A control where it is in the preview's world.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub control: Control,
    /// Its joint.
    pub joint: Vec3,
    /// A ring's points round the body (closed), empty for a handle.
    pub ring: Vec<Vec3>,
    /// An elbow or knee knob's joint, which a line joins it to.
    pub anchor: Option<Vec3>,
}

/// `controls` placed on a skeleton whose joints are at `joints` (in the
/// world). Rings lie across the body, square to the line from the hips to
/// the head, sized by the shoulders and hips.
pub fn place(rig: &Rig, controls: &[Control], joints: &[Vec3]) -> Vec<Placed> {
    let map = HumanoidMap::detect(&rig.bones);
    let at = |role| map.get(role).and_then(|bone| joints.get(bone).copied());
    let (Some(hips), Some(head)) = (at(HumanBone::Hips), at(HumanBone::Head)) else {
        return Vec::new();
    };
    let height = hips.distance(head).max(1e-4);
    let up = (head - hips) / height;
    let across = |left, right| match (at(left), at(right)) {
        (Some(left), Some(right)) => left.distance(right),
        _ => 0.0,
    };
    let shoulders = across(HumanBone::LeftUpperArm, HumanBone::RightUpperArm);
    // Which way the body faces: its right leg is on its right.
    let forward = match (at(HumanBone::LeftUpperLeg), at(HumanBone::RightUpperLeg)) {
        (Some(left), Some(right)) => up.cross(right - left).normalize_or_zero(),
        _ => Vec3::ZERO,
    };
    let legs = across(HumanBone::LeftUpperLeg, HumanBone::RightUpperLeg);
    controls
        .iter()
        .filter_map(|&control| {
            let joint = *joints.get(control.bone)?;
            let radius = match control.kind {
                ControlKind::Hips => (legs * 1.1).max(height * 0.28),
                ControlKind::Chest => (shoulders * 0.6).max(height * 0.25),
                ControlKind::Head => height * 0.16,
                _ => 0.0,
            };
            let ring = if control.kind.is_ring() {
                ring(joint, up, radius)
            } else {
                Vec::new()
            };
            if let Some((top, _, end)) = limb(rig, control.kind) {
                // The knob stands out from the elbow or knee the way it
                // bends, a third of the upper bone's length away.
                let (top, end) = (*joints.get(top)?, *joints.get(end)?);
                // A straight arm bends back, a straight leg forward.
                let fallback = match control.kind {
                    ControlKind::Knee(_) => forward,
                    _ => -forward,
                };
                let out = bend(top, joint, end, fallback);
                return Some(Placed {
                    control,
                    joint: joint + out * top.distance(joint).max(1e-3) * 0.35,
                    ring,
                    anchor: Some(joint),
                });
            }
            Some(Placed {
                control,
                joint,
                ring,
                anchor: None,
            })
        })
        .collect()
}

/// A circle of `radius` round `centre`, square to `up`.
fn ring(centre: Vec3, up: Vec3, radius: f32) -> Vec<Vec3> {
    let (a, b) = up.any_orthonormal_pair();
    (0..RING_POINTS)
        .map(|step| {
            let angle = step as f32 / RING_POINTS as f32 * std::f32::consts::TAU;
            centre + (a * angle.cos() + b * angle.sin()) * radius
        })
        .collect()
}

/// A ring's lines as drawn on `screen` (those in front of the camera).
pub fn ring_lines(placed: &Placed, screen: &Screen) -> Vec<[egui::Pos2; 2]> {
    let count = placed.ring.len();
    (0..count)
        .filter_map(|step| screen.line(placed.ring[step], placed.ring[(step + 1) % count]))
        .collect()
}

/// The control in `placed` under `pointer`: a hand or foot handle first
/// (they sit inside the rings), then the nearest ring.
pub fn hit(placed: &[Placed], screen: &Screen, pointer: egui::Pos2) -> Option<usize> {
    let handle = placed
        .iter()
        .enumerate()
        .filter(|(_, placed)| !placed.control.kind.is_ring())
        .filter_map(|(index, placed)| {
            let at = screen.point(placed.joint)?;
            let off = at - pointer;
            (off.x.abs().max(off.y.abs()) <= HANDLE + 2.0).then_some((index, off.length()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((index, _)) = handle {
        return Some(index);
    }
    placed
        .iter()
        .enumerate()
        .filter(|(_, placed)| placed.control.kind.is_ring())
        .filter_map(|(index, placed)| {
            let near = ring_lines(placed, screen)
                .into_iter()
                .map(|[a, b]| super::to_segment(pointer, a, b).0)
                .fold(f32::INFINITY, f32::min);
            (near <= GRAB).then_some((index, near))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

/// A control's colour: the left side's blue, the right's red, the body's
/// gold, as most rigs colour them.
pub fn colour(kind: ControlKind) -> egui::Color32 {
    match kind {
        ControlKind::Hand(Side::Left)
        | ControlKind::Foot(Side::Left)
        | ControlKind::Elbow(Side::Left)
        | ControlKind::Knee(Side::Left) => egui::Color32::from_rgb(90, 170, 255),
        ControlKind::Hand(Side::Right)
        | ControlKind::Foot(Side::Right)
        | ControlKind::Elbow(Side::Right)
        | ControlKind::Knee(Side::Right) => egui::Color32::from_rgb(255, 110, 90),
        _ => egui::Color32::from_rgb(240, 200, 70),
    }
}
