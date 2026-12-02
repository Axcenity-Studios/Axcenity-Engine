//! Loose parts a player's character pushes (advanced physics AP2a). Under
//! `CharacterAuthority` "Client" the device moves its character, but the
//! server moves the parts it walks into (the device holds them still), so
//! the device sends what it pushed (`Owned::pushes`) and the server makes
//! the same push within what the character could do: a part it may push,
//! near the character, no more speed than `PushForce` gives that part's
//! mass in the time since the last push, and no faster across the ground
//! than the character goes. Under "Server" the server steps the character
//! itself, so its own controller pushes and nothing is sent.

use std::collections::{BTreeMap, BTreeSet};

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Value, Vector3, World};
use axcenity_physics::{Mass, assembly};

use crate::ownership::{character_of, controller_of, root_of};

/// How far beyond touching a pushed part may be from the character's
/// root, in units: the device shows parts behind the server.
pub(crate) const PUSH_REACH: f32 = 4.0;
/// Pushes are let through this much stronger and faster than the
/// character can push, for timing.
const SLACK: f32 = 1.15;
/// The most time one packet's pushes count for, in seconds.
const MOST_SECONDS: f64 = 0.25;
/// The least, for packets that arrive together.
const LEAST_SECONDS: f64 = 1.0 / 60.0;

/// When each player's pushes last came, by peer.
#[derive(Default)]
pub(crate) struct Pushes {
    last: BTreeMap<u32, f64>,
}

impl Pushes {
    /// Makes the pushes player `from` (whose Player is `player`) sent at
    /// `now`, leaving out any it couldn't have made. `owned` are the parts
    /// players' devices move, which are theirs to push. Returns how many
    /// went through.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn receive(
        &mut self,
        world: &mut World,
        assets: &Assets,
        from: u32,
        player: InstanceId,
        pushes: &[(u64, [f32; 2])],
        owned: &BTreeSet<InstanceId>,
        now: f64,
    ) -> usize {
        if pushes.is_empty() {
            return 0;
        }
        let seconds = self
            .last
            .insert(from, now)
            .map_or(LEAST_SECONDS, |last| now - last)
            .clamp(LEAST_SECONDS, MOST_SECONDS) as f32;
        let Some(pusher) = Pusher::of(world, player) else {
            return 0;
        };
        let mut seen = BTreeSet::new();
        let mut done = 0;
        for &(id, [x, z]) in pushes {
            let part = InstanceId::from_bits(id);
            if !(x.is_finite() && z.is_finite())
                || owned.contains(&part)
                || !pushable(world, part)
                || !pusher.reaches(world, part)
            {
                continue;
            }
            let root = assembly::root_part(world, part);
            if owned.contains(&root) || !seen.insert(root) {
                continue;
            }
            if pusher.push(world, assets, root, Vector3::new(x, 0.0, z), seconds) {
                done += 1;
            }
        }
        done
    }

    /// Forgets a player who left.
    pub(crate) fn forget(&mut self, from: u32) {
        self.last.remove(&from);
    }
}

/// A player's character as the server has it, for its pushes.
struct Pusher {
    root: Vector3,
    root_size: f32,
    force: f32,
    speed: f32,
}

impl Pusher {
    fn of(world: &World, player: InstanceId) -> Option<Self> {
        let character = character_of(world, player)?;
        let controller = controller_of(world, character)?;
        let root = root_of(world, character)?;
        let number = |name: &str| {
            world
                .get(controller)?
                .property(name)?
                .as_number()
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
        };
        let force = number("PushForce").unwrap_or(0.0);
        if force <= 0.0 {
            return None;
        }
        let speed = ["WalkSpeed", "RunSpeed", "SwimSpeed"]
            .into_iter()
            .filter_map(number)
            .fold(0.0_f32, f32::max);
        Some(Self {
            root: vector(world, root, "Position")?,
            root_size: length(vector(world, root, "Size")?),
            force,
            speed,
        })
    }

    /// Whether `part` is near enough to have been pushed: no further from
    /// the root, across the ground, than the two touching plus
    /// [`PUSH_REACH`].
    fn reaches(&self, world: &World, part: InstanceId) -> bool {
        let (Some(at), Some(size)) = (vector(world, part, "Position"), vector(world, part, "Size"))
        else {
            return false;
        };
        let across = (at.x - self.root.x).hypot(at.z - self.root.z);
        across <= 0.5 * (self.root_size + length(size)) + PUSH_REACH
    }

    /// Speeds the assembly at `root` up by `change`, cut to what
    /// `PushForce` gives its mass in `seconds` and to the character's
    /// speed along it. True if it changed.
    fn push(
        &self,
        world: &mut World,
        assets: &Assets,
        root: InstanceId,
        change: Vector3,
        seconds: f32,
    ) -> bool {
        let asked = change.x.hypot(change.z);
        let Some(mass) = Mass::of_assembly(world, assets, root) else {
            return false;
        };
        if !(positive(asked) && positive(mass.mass)) {
            return false;
        }
        let (ux, uz) = (change.x / asked, change.z / asked);
        let now = vector(world, root, "AssemblyLinearVelocity").unwrap_or_default();
        let along = now.x * ux + now.z * uz;
        let gain = asked
            .min(self.force * seconds / mass.mass * SLACK)
            .min(self.speed * SLACK - along);
        if !positive(gain) {
            return false;
        }
        let new = Vector3::new(now.x + ux * gain, now.y, now.z + uz * gain);
        world
            .set_property(root, "AssemblyLinearVelocity", Value::Vector3(new))
            .is_ok()
    }
}

/// A loose part no character is made of: a base part, not anchored, and
/// not inside a Model with a character controller.
fn pushable(world: &World, part: InstanceId) -> bool {
    let Some(instance) = world.get(part) else {
        return false;
    };
    if !instance.class().is_base_part()
        || instance.property("Anchored").and_then(Value::as_bool) != Some(false)
    {
        return false;
    }
    let mut at = instance.parent();
    while let Some(id) = at {
        if controller_of(world, id).is_some() {
            return false;
        }
        at = world.get(id).and_then(|i| i.parent());
    }
    true
}

fn vector(world: &World, id: InstanceId, name: &str) -> Option<Vector3> {
    world
        .get(id)?
        .property(name)
        .and_then(Value::as_vector3)
        .filter(|v| v.x.is_finite() && v.y.is_finite() && v.z.is_finite())
}

fn length(v: Vector3) -> f32 {
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt()
}

/// A finite number above 0.
fn positive(x: f32) -> bool {
    x.is_finite() && x > 0.0
}
