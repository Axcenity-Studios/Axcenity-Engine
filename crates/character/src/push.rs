//! Characters push loose parts (advanced physics AP2a, EA05-05). A
//! character's parts are held still for physics, so a crate it walks into
//! is a wall: the controller stops at it and nothing moves. With a
//! `PushForce` above 0 (0 by default, so games made before keep their
//! walls), each step the character walks into an unanchored part it gives
//! that part's assembly the push's share of speed, `PushForce` × the
//! step's seconds ÷ its mass, along the way it walks into it, never faster
//! than the character comes at it. A light crate slides ahead at walking
//! speed; one far heavier than the push holds, as friction keeps it.

use std::collections::BTreeMap;

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Value, Vector3, World};
use axcenity_physics::{Mass, RayHit, assembly};

/// What one character walked into this step: each pushed assembly (by its
/// root part) with the way across the ground into it and how much of the
/// character's walk goes that way (0 to 1).
#[derive(Default)]
pub(crate) struct Pushing {
    /// `PushForce`, in force units (mass × units a second²).
    force: f32,
    met: BTreeMap<InstanceId, (f32, f32, f32)>,
}

impl Pushing {
    pub(crate) fn new(force: f32) -> Self {
        Self {
            force: if force.is_finite() {
                force.max(0.0)
            } else {
                0.0
            },
            met: BTreeMap::new(),
        }
    }

    /// Whether this character pushes `part`: it pushes, and `part` is
    /// loose. Then a low one is pushed rather than stepped onto.
    pub(crate) fn takes(&self, world: &World, part: InstanceId) -> bool {
        self.force > 0.0 && loose(world, part)
    }

    /// Notes a wall `hit` the character walked into going `(dx, dz)`, if
    /// it's a loose part and this character pushes.
    pub(crate) fn note(&mut self, world: &World, hit: &RayHit, dx: f32, dz: f32) {
        if !self.takes(world, hit.instance) {
            return;
        }
        let (nx, nz) = (-hit.normal.x, -hit.normal.z);
        let (across, walked) = (nx.hypot(nz), dx.hypot(dz));
        if across < 1e-4 || walked < 1e-6 {
            return;
        }
        let (nx, nz) = (nx / across, nz / across);
        let share = (dx * nx + dz * nz) / walked;
        if share <= 0.0 {
            return;
        }
        let root = assembly::root_part(world, hit.instance);
        let entry = self.met.entry(root).or_insert((nx, nz, share));
        if share > entry.2 {
            *entry = (nx, nz, share);
        }
    }

    /// Pushes what was met, for a character that meant to walk at `speed`
    /// units a second for `dt` seconds. Returns each part whose velocity
    /// changed and by how much.
    pub(crate) fn push(
        self,
        world: &mut World,
        assets: &Assets,
        speed: f32,
        dt: f32,
    ) -> Vec<(InstanceId, Vector3)> {
        let mut pushed = Vec::new();
        if self.force <= 0.0 || !positive(dt) || !positive(speed) {
            return pushed;
        }
        for (root, (nx, nz, share)) in self.met {
            let Some(mass) = Mass::of_assembly(world, assets, root) else {
                continue;
            };
            if !positive(mass.mass) {
                continue;
            }
            let now = velocity(world, root);
            let along = now.x * nx + now.z * nz;
            let most = speed * share;
            let gain = (self.force * dt / mass.mass).min(most - along);
            if !positive(gain) {
                continue;
            }
            let change = Vector3::new(nx * gain, 0.0, nz * gain);
            let new = Vector3::new(now.x + change.x, now.y, now.z + change.z);
            if world
                .set_property(root, "AssemblyLinearVelocity", Value::Vector3(new))
                .is_ok()
            {
                pushed.push((root, change));
            }
        }
        pushed
    }
}

/// An unanchored part physics moves: not anchored, and not a carried Tool
/// or another character's part (those are anchored while they're moved).
pub(crate) fn loose(world: &World, part: InstanceId) -> bool {
    world.get(part).is_some_and(|instance| {
        instance.class().is_base_part()
            && instance.property("Anchored").and_then(Value::as_bool) == Some(false)
    })
}

fn velocity(world: &World, part: InstanceId) -> Vector3 {
    world
        .get(part)
        .and_then(|instance| instance.property("AssemblyLinearVelocity"))
        .and_then(Value::as_vector3)
        .filter(|v| v.x.is_finite() && v.y.is_finite() && v.z.is_finite())
        .unwrap_or_default()
}

/// A finite number above 0.
fn positive(x: f32) -> bool {
    x.is_finite() && x > 0.0
}
