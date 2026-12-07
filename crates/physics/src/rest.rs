//! Bodies that rock in place still come to rest (weapons POC L-POC-3).
//!
//! rapier lets a body sleep once it has gone slower than its sleep speed
//! (0.05 units a second at its farthest point) at every step for half a
//! second. A body whose contacts keep shifting can rock a fraction of a
//! degree back and forth for ever, going nowhere, with one step in every
//! few just over that speed. A MeshPart that collides as several `_COL`
//! pieces does: a pistol lying on its side rocked about 0.2° every four
//! steps as its pieces' contacts were refreshed, crept a few millimetres
//! a second and never slept.
//!
//! So each step this remembers where every awake body was when it last
//! moved. One that has stayed within [`DRIFT`] of that pose for
//! [`SECONDS`] has been still all that time, whatever its speed at single
//! steps said, and is told so: rapier then puts its island to sleep at its
//! next slow step, as for any body at rest. Until it leaves its place, its
//! sleep speed is held at [`STILL_SLEEP_SPEED`], so a body fast at every
//! other step (rocking in place) isn't started again at each fast one. A body that keeps moving, even
//! slowly (more than half rapier's sleep speed on average), leaves its
//! pose behind and is left to rapier alone.

use rapier3d::dynamics::{IslandManager, RigidBodySet};
use rapier3d::glamx::{Quat, Vec3};

/// rapier's sleep speed: 0.05 units a second at a body's farthest point
/// (`RigidBodyActivation::default_normalized_linear_threshold`, with the
/// engine's length unit of 1).
const SLEEP_SPEED: f32 = 0.05;

/// How far (in units, at a body's farthest point) a body may wander from
/// where it last moved over [`SECONDS`] and still count as at rest: half
/// what rapier's sleep speed would cover, so a body that goes on moving
/// at more than half that speed on average is left to rapier. 0.025
/// units is 8.75 mm at the weapons library's 2.857 units a metre. The
/// first value, 0.01, was too tight for the library's blockout pistol:
/// re-tested at engine 664fe5b3b it still crept 3.2 to 4.5 mm a second
/// (0.009 to 0.013 units) on its side and never slept.
pub(crate) const DRIFT: f32 = SLEEP_SPEED * 0.5 * SECONDS;

/// How long a body must stay within [`DRIFT`] to count as at rest. Longer
/// than rapier's own half second, so this only decides for bodies rapier
/// can't.
pub(crate) const SECONDS: f32 = 1.0;

/// The sleep speed (units a second at a body's farthest point) a body
/// [`Rest`] has found still is held to while it stays still: well over
/// the 0.4 to 0.46 the weapons library's pistol showed at its fast steps,
/// so those no longer start rapier's count again. It is given back the
/// step the body leaves its place.
const STILL_SLEEP_SPEED: f32 = 1.0;

/// Where an awake body last moved, and how long it has stayed near there.
#[derive(Clone, Copy)]
struct Anchor {
    generation: u32,
    at: Vec3,
    rotation: Quat,
    seconds: f32,
    /// Its own sleep speed, while [`STILL_SLEEP_SPEED`] stands in for it.
    raised: Option<f32>,
}

/// The awake bodies' anchors, by their handles' index (handles are dense,
/// so this is a lookup per body per step and no hashing).
#[derive(Default)]
pub(crate) struct Rest {
    anchors: Vec<Option<Anchor>>,
}

impl Rest {
    /// After a step of `dt` seconds: marks awake dynamic bodies that have
    /// stayed in place for [`SECONDS`] as ready to sleep.
    pub(crate) fn step(&mut self, islands: &IslandManager, bodies: &mut RigidBodySet, dt: f32) {
        for handle in islands.active_bodies() {
            let Some(body) = bodies.get(handle) else {
                continue;
            };
            if !body.is_dynamic() || body.is_sleeping() {
                continue;
            }
            let (index, generation) = handle.into_raw_parts();
            let index = index as usize;
            if self.anchors.len() <= index {
                self.anchors.resize(index + 1, None);
            }
            let at = body.translation();
            let rotation = *body.rotation();
            let extent = body.mass_properties().max_extent();
            let slot = &mut self.anchors[index];
            let still = match slot {
                Some(anchor) if anchor.generation == generation => {
                    let turned = rotation * anchor.rotation.inverse();
                    // The same measure rapier's sleep check uses: how far
                    // the body moved plus the chord its farthest point
                    // swept turning.
                    let drift = (at - anchor.at).length()
                        + 2.0 * Vec3::new(turned.x, turned.y, turned.z).length() * extent;
                    if drift <= DRIFT {
                        anchor.seconds += dt;
                        Some(anchor.seconds)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            match still {
                Some(seconds) if seconds >= SECONDS => {
                    let activation = bodies[handle].activation_mut();
                    activation.time_since_can_sleep = activation
                        .time_since_can_sleep
                        .max(activation.time_until_sleep);
                    // Marking it ready isn't enough for a body that is fast
                    // at every other step, as the weapons library's
                    // three-piece pistol was (finding 6, re-tested at engine
                    // aaa76e48e: a 2-step rock about 0.6 rad/s, then 0.05):
                    // rapier starts its count again at each fast step, so
                    // its island never sleeps. While it stays still, its
                    // fast steps count as slow.
                    if let Some(anchor) = slot.as_mut()
                        && anchor.raised.is_none()
                    {
                        anchor.raised = Some(activation.normalized_linear_threshold);
                        activation.normalized_linear_threshold = activation
                            .normalized_linear_threshold
                            .max(STILL_SLEEP_SPEED);
                    }
                }
                Some(_) => {}
                None => {
                    if let Some(Anchor {
                        generation: same,
                        raised: Some(speed),
                        ..
                    }) = *slot
                        && same == generation
                    {
                        bodies[handle].activation_mut().normalized_linear_threshold = speed;
                    }
                    *slot = Some(Anchor {
                        generation,
                        at,
                        rotation,
                        seconds: 0.0,
                        raised: None,
                    })
                }
            }
        }
    }
}
