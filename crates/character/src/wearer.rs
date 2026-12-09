//! A VR headset's wearer and the character that takes input (VR play,
//! VR3 and VR5): where the character stands, the wearer's own steps about
//! their room walked by its body, their gaze as its camera's turn, and
//! teleporting: where an arc pointed from a hand lands, and standing the
//! body there.
//!
//! A host playing in a headset calls these before
//! [`Controllers::step`](crate::Controllers::step) each frame: the body
//! is walked to under the wearer's head, stopped by the walls any walk is
//! stopped by, and the keys or a stick then walk it from there the way
//! the wearer looks.

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Vector3, World};

use crate::{
    Body, Controllers, Eye, Limits, Mode, Orbit, SKIN, flag, movement, push, ragdolled, solid_hit,
    walls,
};

/// Where the character that takes input stands
/// ([`Controllers::standing`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    /// The middle of its feet.
    pub feet: Vector3,
    /// How tall its body is now (less while it crouches), in units.
    pub height: f32,
    /// Whether it stands on something, rather than falling, jumping,
    /// swimming or climbing.
    pub grounded: bool,
}

/// Where an arc pointed from a wearer's hand comes down
/// ([`Controllers::arc_landing`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Landing {
    /// The arc from the hand to where it ends, as points along it.
    pub path: Vec<Vector3>,
    /// Where the arc ends: on the first solid thing it met, or in the air
    /// where it ran out.
    pub point: Vector3,
    /// Whether the character can go and stand at `point`: it's ground it
    /// can walk on, within reach, with room for its body.
    pub open: bool,
}

/// How long each straight piece of a pointed arc flies, in seconds, and
/// how many pieces it has before it gives up.
const ARC_PIECE: f32 = 0.04;
const ARC_PIECES: usize = 60;

impl Controllers {
    /// The character that takes input, when its body is the controller's
    /// to move: not seated, ragdolled, PlatformStanding or moved by
    /// scripts (a custom `Movement`).
    fn free_body(&self, world: &World) -> Option<(InstanceId, Body)> {
        let id = self.active_of(world)?;
        if self.seated.contains_key(&id)
            || ragdolled(world, id)
            || flag(world, id, "PlatformStand")
            || movement(world, id) == Some(Mode::Custom)
        {
            return None;
        }
        Some((id, Body::read(world, id)?))
    }

    /// Where an arc thrown from `origin` at `velocity` (units a second),
    /// dropping at `drop` units a second squared, comes down, and whether
    /// the character that takes input could stand there: on ground no
    /// steeper than its `MaxSlopeAngle`, no further than `reach` units
    /// across the ground from where it stands, with nothing solid where
    /// its body would be. The arc passes through what the character
    /// passes through (parts that don't collide, its own body). `None`
    /// when there's no such character, or it's held where it is.
    pub fn arc_landing(
        &self,
        world: &World,
        assets: &Assets,
        origin: Vector3,
        velocity: Vector3,
        drop: f32,
        reach: f32,
    ) -> Option<Landing> {
        let (id, body) = self.free_body(world)?;
        let numbers = [
            origin.x, origin.y, origin.z, velocity.x, velocity.y, velocity.z,
        ];
        if numbers.iter().any(|number| !number.is_finite()) || !drop.is_finite() {
            return None;
        }
        let limits = Limits::read(world, id);
        let mut path = vec![origin];
        let mut at = origin;
        let mut rising = velocity.y;
        for _ in 0..ARC_PIECES {
            let fall = rising - drop.max(0.0) * ARC_PIECE;
            let piece = Vector3::new(
                velocity.x * ARC_PIECE,
                (rising + fall) * 0.5 * ARC_PIECE,
                velocity.z * ARC_PIECE,
            );
            rising = fall;
            if let Some(hit) = solid_hit(world, assets, &body, at, piece) {
                let point = hit.position;
                path.push(point);
                let across = (point.x - body.pivot_x).hypot(point.z - body.pivot_z);
                let open = hit.distance > 0.0
                    && limits.walkable(hit.normal)
                    && across <= reach
                    && room_at(world, assets, &body, &limits, point);
                return Some(Landing { path, point, open });
            }
            at = Vector3::new(at.x + piece.x, at.y + piece.y, at.z + piece.z);
            path.push(at);
        }
        Some(Landing {
            path,
            point: at,
            open: false,
        })
    }

    /// Stands the character that takes input with its feet at `feet`, at
    /// rest: a teleport. Whatever it was doing in the air is over; the
    /// next [`step`](Self::step) settles it on the ground there. False
    /// when there's no such character, or it's held where it is.
    pub fn stand_at(&mut self, world: &mut World, feet: Vector3) -> bool {
        if ![feet.x, feet.y, feet.z]
            .iter()
            .all(|number| number.is_finite())
        {
            return false;
        }
        let Some((id, mut body)) = self.free_body(world) else {
            return false;
        };
        body.shift(
            world,
            feet.x - body.pivot_x,
            feet.y + SKIN - body.feet_y,
            feet.z - body.pivot_z,
        );
        if let Some(fall) = self.falls.get_mut(&id) {
            fall.velocity = 0.0;
            fall.run = [0.0, 0.0];
        }
        true
    }

    /// How far a wearer's head at `head` has gone into something solid
    /// its body couldn't follow it through, in units: the length of the
    /// line from the body (its middle, at the head's height or its own
    /// top) to `margin` past the head that lies beyond the first solid
    /// thing on it. 0 when nothing is in the way, as when they lean over
    /// a table. A host fades the view by it, so nobody sees through
    /// walls.
    pub fn head_past(&self, world: &World, assets: &Assets, head: Vector3, margin: f32) -> f32 {
        let Some(body) = self.active_of(world).and_then(|id| Body::read(world, id)) else {
            return 0.0;
        };
        let top = body.feet_y + body.height - SKIN;
        let origin = Vector3::new(
            body.pivot_x,
            head.y
                .clamp(body.feet_y + SKIN, top.max(body.feet_y + SKIN)),
            body.pivot_z,
        );
        let line = Vector3::new(head.x - origin.x, head.y - origin.y, head.z - origin.z);
        let length = (line.x * line.x + line.y * line.y + line.z * line.z).sqrt();
        if !length.is_finite() || length < 1e-4 || !margin.is_finite() {
            return 0.0;
        }
        let reach = length + margin.max(0.0);
        let scale = reach / length;
        let line = Vector3::new(line.x * scale, line.y * scale, line.z * scale);
        solid_hit(world, assets, &body, origin, line)
            .map_or(0.0, |hit| (reach - hit.distance).max(0.0))
    }

    /// Where the character that takes input stands. `None` when no
    /// controller has a body.
    pub fn standing(&self, world: &World) -> Option<Standing> {
        let id = self.active_of(world)?;
        let body = Body::read(world, id)?;
        Some(Standing {
            feet: Vector3::new(body.pivot_x, body.feet_y, body.pivot_z),
            height: body.height,
            grounded: self
                .falls
                .get(&id)
                .is_some_and(|fall| fall.grounded && fall.climb.is_none()),
        })
    }

    /// Walks the character that takes input `(dx, dz)` units across the
    /// ground, as far as walls let it (it slides along them, climbs what
    /// it can step onto and pushes nothing), and answers how far it went.
    /// The next [`step`](Self::step) settles it on the ground there, or
    /// drops it off an edge. `None` when there's no such character, or
    /// it's held where it is: seated, ragdolled, PlatformStanding, or
    /// moved by scripts (a custom `Movement`).
    pub fn walk_by(
        &mut self,
        world: &mut World,
        assets: &Assets,
        dx: f32,
        dz: f32,
    ) -> Option<(f32, f32)> {
        let (id, mut body) = self.free_body(world)?;
        if !dx.is_finite() || !dz.is_finite() || (dx == 0.0 && dz == 0.0) {
            return Some((0.0, 0.0));
        }
        let (dx, dz) = if self.noclip {
            (dx, dz)
        } else {
            let limits = Limits::read(world, id);
            // Without a force, what it meets is a wall, not something to
            // push.
            let mut pushing = push::Pushing::new(0.0);
            walls(world, assets, &body, &limits, &mut pushing, dx, dz)
        };
        body.shift(world, dx, 0.0, dz);
        Some((dx, dz))
    }

    /// Turns the camera of the character that takes input to look `yaw`
    /// round (radians about up, 0 toward -Z, growing to the left) and
    /// `pitch` up: a wearer's gaze, which the next [`step`](Self::step)
    /// walks by (forward is the way they look) and, with a camera at the
    /// eyes, turns the body to at once.
    pub fn look(&mut self, world: &World, yaw: f32, pitch: f32) {
        if !yaw.is_finite() || !pitch.is_finite() {
            return;
        }
        let Some(id) = self.active_of(world) else {
            return;
        };
        let kind = Eye::of(world, id).unwrap_or(Eye::Follow);
        let orbit = self.orbits.entry(id).or_insert_with(|| Orbit::start(kind));
        orbit.yaw = yaw;
        orbit.pitch = pitch.clamp(-crate::MAX_PITCH, crate::MAX_PITCH);
    }
}

/// Whether `body` would have room standing with its feet at `feet`:
/// nothing solid from a step above the ground to the top of its head,
/// under its middle or round its edge.
fn room_at(world: &World, assets: &Assets, body: &Body, limits: &Limits, feet: Vector3) -> bool {
    let from = limits.step + SKIN;
    let up = body.height - from;
    if up <= 0.0 {
        return true;
    }
    let edge = (body.radius - SKIN).max(0.0);
    let spots = [
        (0.0, 0.0),
        (edge, 0.0),
        (-edge, 0.0),
        (0.0, edge),
        (0.0, -edge),
    ];
    spots.iter().all(|(dx, dz)| {
        let origin = Vector3::new(feet.x + dx, feet.y + from, feet.z + dz);
        solid_hit(world, assets, body, origin, Vector3::new(0.0, up, 0.0)).is_none()
    })
}
