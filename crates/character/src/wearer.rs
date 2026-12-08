//! A VR headset's wearer and the character that takes input (VR play,
//! VR3): where the character stands, the wearer's own steps about their
//! room walked by its body, and their gaze as its camera's turn.
//!
//! A host playing in a headset calls these before
//! [`Controllers::step`](crate::Controllers::step) each frame: the body
//! is walked to under the wearer's head, stopped by the walls any walk is
//! stopped by, and the keys or a stick then walk it from there the way
//! the wearer looks.

use axcenity_assets::Assets;
use axcenity_core::{Vector3, World};

use crate::{Body, Controllers, Eye, Limits, Mode, Orbit, flag, push, ragdolled, walls};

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

impl Controllers {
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
        let id = self.active_of(world)?;
        if self.seated.contains_key(&id)
            || ragdolled(world, id)
            || flag(world, id, "PlatformStand")
            || self.mode(world, id) == Mode::Custom
        {
            return None;
        }
        let mut body = Body::read(world, id)?;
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
