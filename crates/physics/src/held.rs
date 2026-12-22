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
//!
//! What touches a piece is looked for round its box (2026-12-21). It was
//! a ball as wide as the piece's diagonal: round a flat roof piece that
//! reached nearly two units down, past the gap under it.

use axcenity_core::{InstanceId, Value, World};
use rapier3d::glamx::{Quat, Vec3};

use crate::{orientation_to_quat, to_vec3};

/// How far from a support's box what it rests on may be, in units: as
/// far as the pieces' maker counts a touch (`SUPPORT_REACH`), and a little
/// more for pieces being cut a little rough.
pub(crate) const TOUCH: f32 = 0.15;
/// What a support rests on touches it this share of its height under its
/// middle, or lower.
const BELOW_SHARE: f32 = 0.25;
/// How many times the nearest points of two boxes are worked towards
/// each other: from one box to the other and back.
const NEAREST_PASSES: usize = 6;

/// A piece's box in the world: its middle, how it's turned and half its
/// size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PieceBox {
    pub(crate) center: Vec3,
    pub(crate) turn: Quat,
    pub(crate) half: Vec3,
}

impl PieceBox {
    /// The box of size `size` at `center`, turned by `turn`.
    pub(crate) fn new(center: Vec3, turn: Quat, size: Vec3) -> Self {
        Self {
            center,
            turn,
            half: size.abs() * 0.5,
        }
    }

    /// Its height, up and down.
    pub(crate) fn height(&self) -> f32 {
        (self.turn * Vec3::X * self.half.x).y.abs() * 2.0
            + (self.turn * Vec3::Y * self.half.y).y.abs() * 2.0
            + (self.turn * Vec3::Z * self.half.z).y.abs() * 2.0
    }

    /// The point of this box nearest `point`.
    fn nearest(&self, point: Vec3) -> Vec3 {
        self.center
            + self.turn * (self.turn.inverse() * (point - self.center)).clamp(-self.half, self.half)
    }
}

/// The anchored, colliding parts round a place: what a support can rest
/// on.
pub(crate) struct Holders {
    boxes: Vec<(InstanceId, PieceBox)>,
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
                let size = to_vec3(vector("Size")?);
                if position.distance(center) > reach + size.abs().length() * 0.5 {
                    return None;
                }
                let turn = orientation_to_quat(vector("Orientation").unwrap_or_default());
                Some((id, PieceBox::new(position, turn, size)))
            })
            .collect();
        Self { boxes }
    }

    /// Whether something other than `own` is within `reach` of `piece`.
    pub(crate) fn hold(&self, piece: &PieceBox, reach: f32, own: &[InstanceId]) -> bool {
        self.touching(piece, reach, own).next().is_some()
    }

    /// Whether something other than `own` within `reach` of `piece` is
    /// under it: what a support rests on. What touches it only from the
    /// side or above (the roof on a post's top, the next wall at a corner)
    /// holds nothing up: counted, two walls and a roof held each other up
    /// in the air once what they stood on was gone.
    pub(crate) fn hold_from_below(&self, piece: &PieceBox, reach: f32, own: &[InstanceId]) -> bool {
        let low = piece.center.y - piece.height() * BELOW_SHARE;
        self.touching(piece, reach, own)
            .any(|nearest| nearest.y < low)
    }

    /// The boxes other than `own` within `reach` of `piece` and under it
    /// ([`hold_from_below`](Self::hold_from_below)).
    pub(crate) fn under(&self, piece: &PieceBox, reach: f32, own: &[InstanceId]) -> Vec<PieceBox> {
        let low = piece.center.y - piece.height() * BELOW_SHARE;
        self.touching_boxes(piece, reach, own)
            .filter(|(_, nearest)| nearest.y < low)
            .map(|(holder, _)| *holder)
            .collect()
    }

    /// Whether something other than `own` touching `piece` is beside it:
    /// not under it ([`hold_from_below`](Self::hold_from_below)) and not
    /// over it either (the roof on a wall's top).
    pub(crate) fn hold_beside(&self, piece: &PieceBox, own: &[InstanceId]) -> bool {
        let share = piece.height() * BELOW_SHARE;
        self.touching(piece, TOUCH, own)
            .any(|nearest| (nearest.y - piece.center.y).abs() <= share)
    }

    /// Whether something other than `own` touching `piece` holds it up:
    /// under it or beside it, not only over it (a piece held from the
    /// side, [`crate::progressive::Progressive::held_beside`]). What lies on a support
    /// holds nothing up: counted, a shed's roof and the lintel under it
    /// held each other in the air once the walls were blown out (the
    /// showcase's re-shoot, 2026-12-20).
    pub(crate) fn hold_up(&self, piece: &PieceBox, own: &[InstanceId]) -> bool {
        let high = piece.center.y + piece.height() * BELOW_SHARE;
        self.touching(piece, TOUCH, own)
            .any(|nearest| nearest.y <= high)
    }

    /// Whether a support's `piece` is still held: from below, or for one
    /// held `beside`, from below or the side ([`hold_up`](Self::hold_up)).
    pub(crate) fn hold_support(&self, piece: &PieceBox, beside: bool, own: &[InstanceId]) -> bool {
        if beside {
            self.hold_up(piece, own)
        } else {
            self.hold_from_below(piece, TOUCH, own)
        }
    }

    /// For each box other than `own` within `reach` of `piece`, its point
    /// nearest the piece's middle: whether that is under, beside or over
    /// the piece says how it holds it.
    fn touching<'a>(
        &'a self,
        piece: &'a PieceBox,
        reach: f32,
        own: &'a [InstanceId],
    ) -> impl Iterator<Item = Vec3> + 'a {
        self.touching_boxes(piece, reach, own)
            .map(|(_, nearest)| nearest)
    }

    /// [`touching`](Self::touching), with each box.
    fn touching_boxes<'a>(
        &'a self,
        piece: &'a PieceBox,
        reach: f32,
        own: &'a [InstanceId],
    ) -> impl Iterator<Item = (&'a PieceBox, Vec3)> + 'a {
        self.boxes
            .iter()
            .filter(move |(id, ..)| !own.contains(id))
            .filter_map(move |(_, holder)| {
                let far = holder.half.length() + piece.half.length() + reach;
                if holder.center.distance(piece.center) > far {
                    return None;
                }
                // Each box is convex, so going from one to the other's
                // nearest point and back closes in on the two nearest
                // points.
                let mut on_holder = holder.nearest(piece.center);
                let mut on_piece = piece.nearest(on_holder);
                for _ in 0..NEAREST_PASSES {
                    on_holder = holder.nearest(on_piece);
                    on_piece = piece.nearest(on_holder);
                }
                (on_holder.distance(on_piece) <= reach)
                    .then(|| (holder, holder.nearest(piece.center)))
            })
    }
}
