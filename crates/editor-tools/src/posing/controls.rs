//! A humanoid's controls in the preview (toolkit Phase 6): a handle at each
//! hand and foot that drags it where it goes, the arm or leg bending to
//! follow (IK, two bones), a ring round the hips that moves the body, and
//! rings round the chest and head that pick them to turn.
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
            ControlKind::Hand(_) | ControlKind::Foot(_) | ControlKind::Hips
        )
    }

    /// The tool its bone gets when it's picked.
    pub fn tool(self) -> Tool {
        if self.drags() {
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
    ]
    .into_iter()
    .filter_map(|(kind, bone)| bone.map(|bone| Control { kind, bone }))
    .collect()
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
            Some(Placed {
                control,
                joint,
                ring,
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
        ControlKind::Hand(Side::Left) | ControlKind::Foot(Side::Left) => {
            egui::Color32::from_rgb(90, 170, 255)
        }
        ControlKind::Hand(Side::Right) | ControlKind::Foot(Side::Right) => {
            egui::Color32::from_rgb(255, 110, 90)
        }
        _ => egui::Color32::from_rgb(240, 200, 70),
    }
}
