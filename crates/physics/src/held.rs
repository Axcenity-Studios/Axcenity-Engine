//! What a broken part rests on (destruction, 2026-12-20, from the round 5
//! showcase shoot: a blast took a shed's walls out and its roof and the
//! walls' tops stayed hanging in the air). A Progressive Fracture's
//! supports are the pieces that rested on another anchored part when its
//! pieces were made, and they held for good, whatever became of what
//! they rested on. Now a blast looks, before it breaks anything, at what
//! each support near it rests on, and again after: a support that rested
//! on something and now rests on nothing holds nothing up
//! ([`crate::progressive::Progressive::lose_supports`]), so the roof
//! falls, and what stood on the roof after it. A support that rested on
//! nothing to begin with (the lowest pieces of a part on Terrain) is left
//! as it is.
//!
//! And a support must rest on what's under it: a piece the pieces' maker
//! counted because it touched an anchored part from the side or above (a
//! post's top under the roof) isn't one ([`Holders::hold_from_below`],
//! when a Progressive Fracture's state starts). Otherwise the posts held
//! the roof and the roof held the posts' tops, and both hung.

use axcenity_core::{InstanceId, Value, World};
use rapier3d::glamx::{Quat, Vec3};

use crate::{orientation_to_quat, to_vec3};

/// How far from a support's ball what it rests on may be, in units: as
/// far as the pieces' maker counts a touch (`SUPPORT_REACH`), and a little
/// more for a piece's ball being rounder than its box.
const TOUCH: f32 = 0.15;
/// What a support rests on touches it this share of its height under its
/// middle, or lower.
const BELOW_SHARE: f32 = 0.25;

/// The anchored, colliding parts round a place: what a support can rest
/// on.
pub(crate) struct Holders {
    boxes: Vec<(InstanceId, Vec3, Quat, Vec3)>,
}

impl Holders {
    /// Every anchored part that collides within `reach` units of `center`
    /// (by its box).
    pub(crate) fn near(world: &World, center: Vec3, reach: f32) -> Self {
        let boxes = world
            .descendants_iter(world.workspace())
            .filter_map(|id| {
                let instance = world.get(id)?;
                if !instance.class().is_base_part() {
                    return None;
                }
                let flag = |name| instance.property(name).and_then(Value::as_bool);
                if flag("Anchored") != Some(true) || flag("CanCollide") == Some(false) {
                    return None;
                }
                let vector = |name| instance.property(name).and_then(Value::as_vector3);
                let position = to_vec3(vector("Position")?);
                let half = to_vec3(vector("Size")?).abs() * 0.5;
                if position.distance(center) > reach + half.length() {
                    return None;
                }
                let turn = orientation_to_quat(vector("Orientation").unwrap_or_default());
                Some((id, position, turn, half))
            })
            .collect();
        Self { boxes }
    }

    /// Whether something other than `own` is within a ball at `center` of
    /// `radius` (and a touch).
    pub(crate) fn hold(&self, center: Vec3, radius: f32, own: &[InstanceId]) -> bool {
        self.touching(center, radius, own).next().is_some()
    }

    /// Whether something other than `own` within that ball is under it:
    /// what a support rests on. What touches it only from the side or
    /// above (the roof on a post's top, the next wall at a corner) holds
    /// nothing up: counted, two walls and a roof held each other up in
    /// the air once what they stood on was gone.
    /// `height` is the support's own, up and down.
    pub(crate) fn hold_from_below(
        &self,
        center: Vec3,
        radius: f32,
        height: f32,
        own: &[InstanceId],
    ) -> bool {
        self.touching(center, radius, own)
            .any(|nearest| nearest.y < center.y - height * BELOW_SHARE)
    }

    /// Whether something other than `own` within that ball is beside it:
    /// not under it ([`hold_from_below`](Self::hold_from_below)) and not
    /// over it either (the roof on a wall's top).
    pub(crate) fn hold_beside(
        &self,
        center: Vec3,
        radius: f32,
        height: f32,
        own: &[InstanceId],
    ) -> bool {
        self.touching(center, radius, own)
            .any(|nearest| (nearest.y - center.y).abs() <= height * BELOW_SHARE)
    }

    /// Whether something other than `own` within that ball holds it up:
    /// under it or beside it, not only over it. What lies on a support
    /// holds nothing up: counted, a shed's roof and the lintel under it
    /// held each other in the air once the walls were blown out (the
    /// showcase's re-shoot, 2026-12-20).
    pub(crate) fn hold_up(
        &self,
        center: Vec3,
        radius: f32,
        height: f32,
        own: &[InstanceId],
    ) -> bool {
        self.touching(center, radius, own)
            .any(|nearest| nearest.y <= center.y + height * BELOW_SHARE)
    }

    /// The nearest point of each box other than `own` within the ball.
    fn touching<'a>(
        &'a self,
        center: Vec3,
        radius: f32,
        own: &'a [InstanceId],
    ) -> impl Iterator<Item = Vec3> + 'a {
        self.boxes
            .iter()
            .filter(move |(id, ..)| !own.contains(id))
            .filter_map(move |&(_, position, turn, half)| {
                let local = turn.inverse() * (center - position);
                let nearest = local.clamp(-half, half);
                (local.distance(nearest) <= radius + TOUCH).then(|| position + turn * nearest)
            })
    }
}
