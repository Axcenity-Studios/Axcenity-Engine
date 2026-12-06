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
//! next slow step, as for any body at rest. A body that keeps moving, even
//! slowly, leaves its pose behind and is left to rapier alone.

use rapier3d::dynamics::{IslandManager, RigidBodySet};
use rapier3d::glamx::{Quat, Vec3};

/// How far (in units, at a body's farthest point) a body may wander from
/// where it last moved and still count as at rest: 0.35 cm at the weapons
/// library's 2.857 units a metre.
pub(crate) const DRIFT: f32 = 0.01;

/// How long a body must stay within [`DRIFT`] to count as at rest. Longer
/// than rapier's own half second, so this only decides for bodies rapier
/// can't.
pub(crate) const SECONDS: f32 = 1.0;

/// Where an awake body last moved, and how long it has stayed near there.
#[derive(Clone, Copy)]
struct Anchor {
    generation: u32,
    at: Vec3,
    rotation: Quat,
    seconds: f32,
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
                }
                Some(_) => {}
                None => {
                    *slot = Some(Anchor {
                        generation,
                        at,
                        rotation,
                        seconds: 0.0,
                    })
                }
            }
        }
    }
}
