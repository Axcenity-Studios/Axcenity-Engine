//! A room drawn onto a house (coordinator 2026-12-31, from the beginner
//! house walk): its side along a wall the house already has isn't laid a
//! second time over it, so the two share that wall and the new space
//! closes into a room of the plan; a doorway through the shared wall is
//! offered; and a room added beside a house with a floor above it gets a
//! roof of its own, tied in against the house's wall.

use axcenity_core::InstanceId;
use axcenity_locale::tr;
use axcenity_procedural::floor_plan::{OpeningKind, Plan};
use axcenity_render::glam::Vec2;

use super::*;
use crate::viewport::floor_plan::PlanAction;

/// How far off an existing wall's line a new side may be and still lie
/// along it, in units.
const ON_LINE: f32 = 0.05;
/// The shortest stretch of a new side kept as a wall of its own.
const SHORTEST: f32 = 0.1;

/// A wall the house already had that a new room's side lies along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shared {
    pub wall: InstanceId,
    /// Units along the wall from its Start to the middle of the stretch
    /// the new room shares, and that stretch's length.
    pub middle: f32,
    pub length: f32,
}

/// The parts of the side from `a` to `b` that no wall of `plan` already
/// lies along, and the walls it shares.
pub(super) fn unshared(plan: &Plan, a: Vec2, b: Vec2) -> (Vec<(Vec2, Vec2)>, Vec<Shared>) {
    let length = a.distance(b);
    if length < SHORTEST {
        return (Vec::new(), Vec::new());
    }
    let along = (b - a) / length;
    // The stretches of 0..length (along the new side) that walls cover.
    let mut covered: Vec<(f32, f32)> = Vec::new();
    let mut shared = Vec::new();
    for wall in &plan.walls {
        let w = wall.end - wall.start;
        let wall_length = w.length();
        if wall_length < SHORTEST {
            continue;
        }
        let d = w / wall_length;
        let off_line = |p: Vec2| (p - wall.start).perp_dot(d).abs();
        if off_line(a) > ON_LINE || off_line(b) > ON_LINE {
            continue;
        }
        // Where the wall's ends fall along the new side.
        let (s, e) = ((wall.start - a).dot(along), (wall.end - a).dot(along));
        let (from, to) = (s.min(e).max(0.0), s.max(e).min(length));
        if to - from < SHORTEST {
            continue;
        }
        covered.push((from, to));
        let middle_point = a + along * (from + to) / 2.0;
        shared.push(Shared {
            wall: wall.id,
            middle: (middle_point - wall.start).dot(d),
            length: to - from,
        });
    }
    covered.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut pieces = Vec::new();
    let mut at = 0.0;
    for (from, to) in covered {
        if from - at >= SHORTEST {
            pieces.push((a + along * at, a + along * from));
        }
        at = f32::max(at, to);
    }
    if length - at >= SHORTEST {
        pieces.push((a + along * at, b));
    }
    (pieces, shared)
}

impl EditorApp {
    /// Whether the house `plan` is a floor of has a floor above it.
    pub(super) fn has_floor_above(&self, plan: InstanceId) -> bool {
        let floors = self.floors_of(plan);
        floors
            .iter()
            .position(|&f| f == plan)
            .is_some_and(|i| i + 1 < floors.len())
    }

    /// After a room was drawn onto a house along `shared`: offers a
    /// doorway through the longest stretch they share.
    pub(super) fn offer_doorway(&mut self, plan: InstanceId, shared: &[Shared]) {
        let Some(best) = shared
            .iter()
            .filter(|s| s.length >= 3.5)
            .max_by(|a, b| a.length.total_cmp(&b.length))
        else {
            return;
        };
        if self.toasts.offer.is_some() {
            return;
        }
        self.toasts.offer = Some(crate::toast::Offer {
            action: crate::toast::OfferAction::Doorway {
                plan,
                wall: best.wall,
                offset: best.middle,
            },
            text: tr("The new room shares a wall with the house. Open a way through it?")
                .to_owned(),
            button: tr("Add an Opening").to_owned(),
            decline: Some(tr("Keep the wall").to_owned()),
        });
    }

    /// The doorway offer's button: an opening in the shared wall, as the
    /// Opening tool cuts one.
    pub(super) fn take_doorway_offer(&mut self, plan: InstanceId, wall: InstanceId, offset: f32) {
        self.toasts.offer = None;
        self.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind: OpeningKind::Opening,
            offset,
        });
    }
}
