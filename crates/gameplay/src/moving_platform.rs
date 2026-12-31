//! Moving platforms (the obstacle course walk, 2026-12-31: a platform that
//! goes back and forth took a Spline Follower, a Spline, a list of every
//! path to pick it from, and ended half buried).
//!
//! A `MovingPlatform` inside a part moves the part, and the parts welded
//! to it, in a straight line from where it stands as the game starts to
//! where its `End` part stands, and back, at `Speed`, waiting `Wait`
//! seconds at each end. The `End` is a marker the editor shows
//! see-through: the game hides it. Only the **server** moves the parts
//! (`step`, as Mechanisms do): a device following a server sees them
//! through replication. Each moved part has the `CarriesRiders`
//! attribute, so what stands on it goes with it however far it moved in
//! one step (a slow frame), as a train's cars do. The plain-World stepping
//! is [`Platforms::step`], for hosts and tests with no script runtime.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_script::system::{self, GameSystem};
use axcenity_script::{ScriptRuntime, Side, lent_world_mut as world_mut};
use mlua::Lua;

/// The longest step a platform takes at once, in seconds: a frame later
/// than that (the game was paused in a debugger) doesn't send it round
/// many times.
const LONGEST_STEP: f64 = 5.0;

/// Moves every MovingPlatform on the server: see the module documentation.
/// One per runtime; [`crate::install`] adds it.
#[derive(Default)]
pub struct MovingPlatformSystem {
    state: Rc<RefCell<Clocked>>,
}

#[derive(Default)]
struct Clocked {
    platforms: Platforms,
    /// The game clock at the last step.
    last: Option<f64>,
}

/// Each MovingPlatform's run: where it goes, and where it is now.
#[derive(Default)]
pub struct Platforms {
    runs: HashMap<InstanceId, Run>,
}

struct Run {
    /// The part it moves.
    part: InstanceId,
    /// Where the part's middle starts, and where its End's middle was.
    from: Vector3,
    to: Vector3,
    /// Each part moved, from the platform's middle.
    parts: Vec<(InstanceId, Vector3)>,
    /// Units from `from` along the way.
    along: f32,
    /// 1 on the way to the end, -1 on the way back.
    going: f32,
    /// Seconds left to wait at an end.
    waiting: f32,
}

fn vector(world: &World, id: InstanceId, name: &str) -> Option<Vector3> {
    world.get(id)?.property(name)?.as_vector3()
}

fn number(world: &World, id: InstanceId, name: &str) -> f32 {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())
        .unwrap_or(0.0) as f32
}

/// Every MovingPlatform in the Workspace.
pub fn moving_platforms(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), |class| {
        class == ClassName::MovingPlatform
    })
}

/// The part a MovingPlatform moves: the part it's in.
pub fn platform_of(world: &World, mover: InstanceId) -> Option<InstanceId> {
    let parent = world.get(mover)?.parent()?;
    world.get(parent)?.class().is_base_part().then_some(parent)
}

/// The part marking a MovingPlatform's other end, while it's in the world.
pub fn end_of(world: &World, mover: InstanceId) -> Option<InstanceId> {
    world
        .get(mover)?
        .property("End")?
        .as_instance()
        .filter(|&end| world.get(end).is_some_and(|e| e.class().is_base_part()))
}

/// Hides an End marker in the game: nothing sees, touches or hits it.
fn hide(world: &mut World, end: InstanceId) {
    for (name, value) in [
        ("Transparency", Value::Number(1.0)),
        ("CanCollide", Value::Bool(false)),
        ("CanQuery", Value::Bool(false)),
        ("CanTouch", Value::Bool(false)),
        ("CastShadow", Value::Bool(false)),
    ] {
        if world
            .get(end)
            .and_then(|e| e.property(name))
            .is_some_and(|now| *now != value)
        {
            let _ = world.set_property(end, name, value);
        }
    }
}

fn start(world: &mut World, mover: InstanceId) -> Option<Run> {
    let part = platform_of(world, mover)?;
    let end = end_of(world, mover)?;
    let from = vector(world, part, "Position")?;
    let to = vector(world, end, "Position")?;
    hide(world, end);
    let parts: Vec<(InstanceId, Vector3)> =
        axcenity_physics::assembly::connected_parts(world, part, true)
            .into_iter()
            .chain(std::iter::once(part))
            .filter(|&id| id != end)
            .filter_map(|id| {
                let at = vector(world, id, "Position")?;
                Some((
                    id,
                    Vector3::new(at.x - from.x, at.y - from.y, at.z - from.z),
                ))
            })
            .collect::<HashMap<_, _>>()
            .into_iter()
            .collect();
    for &(id, _) in &parts {
        let _ = world.set_attribute(
            id,
            axcenity_character::CARRIES_RIDERS,
            Some(Value::Bool(true)),
        );
    }
    Some(Run {
        part,
        from,
        to,
        parts,
        along: 0.0,
        going: 1.0,
        waiting: 0.0,
    })
}

impl Run {
    /// Moves on by `dt` seconds at `speed`, waiting `wait` at each end.
    fn advance(&mut self, dt: f32, speed: f32, wait: f32) {
        let way = Vector3::new(
            self.to.x - self.from.x,
            self.to.y - self.from.y,
            self.to.z - self.from.z,
        );
        let length = (way.x * way.x + way.y * way.y + way.z * way.z).sqrt();
        if length < 0.01 || speed <= 0.0 {
            return;
        }
        let mut left = dt;
        // Each turn is one leg or one wait: a long step goes round a few.
        for _ in 0..32 {
            if left <= 0.0 {
                break;
            }
            if self.waiting > 0.0 {
                let waited = self.waiting.min(left);
                self.waiting -= waited;
                left -= waited;
                continue;
            }
            let target = if self.going > 0.0 { length } else { 0.0 };
            let room = (target - self.along).abs();
            if speed * left >= room {
                self.along = target;
                left -= room / speed;
                self.going = -self.going;
                self.waiting = wait.max(0.0);
            } else {
                self.along += self.going * speed * left;
                left = 0.0;
            }
        }
        self.along = self.along.clamp(0.0, length);
    }

    /// The platform's middle now.
    fn middle(&self) -> Vector3 {
        let way = Vector3::new(
            self.to.x - self.from.x,
            self.to.y - self.from.y,
            self.to.z - self.from.z,
        );
        let length = (way.x * way.x + way.y * way.y + way.z * way.z).sqrt();
        let share = if length > 0.0 {
            self.along / length
        } else {
            0.0
        };
        Vector3::new(
            self.from.x + way.x * share,
            self.from.y + way.y * share,
            self.from.z + way.z * share,
        )
    }
}

impl Platforms {
    /// Moves every enabled MovingPlatform in the Workspace on by
    /// `seconds`. Each starts from where its part stands the first time
    /// it's stepped.
    pub fn step(&mut self, world: &mut World, seconds: f64) {
        let dt = if seconds.is_finite() {
            seconds.clamp(0.0, LONGEST_STEP) as f32
        } else {
            0.0
        };
        self.runs.retain(|&id, _| world.contains(id));
        for mover in moving_platforms(world) {
            if world.get(mover).and_then(|m| m.property("Enabled")) != Some(&Value::Bool(true)) {
                continue;
            }
            let moved = platform_of(world, mover);
            let stale = self
                .runs
                .get(&mover)
                .is_some_and(|run| Some(run.part) != moved);
            if stale {
                self.runs.remove(&mover);
            }
            if let std::collections::hash_map::Entry::Vacant(slot) = self.runs.entry(mover) {
                let Some(run) = start(world, mover) else {
                    continue;
                };
                slot.insert(run);
            }
            let (speed, wait) = (number(world, mover, "Speed"), number(world, mover, "Wait"));
            let Some(run) = self.runs.get_mut(&mover) else {
                continue;
            };
            run.advance(dt, speed, wait);
            let middle = run.middle();
            for &(part, offset) in &run.parts {
                let at = Vector3::new(
                    middle.x + offset.x,
                    middle.y + offset.y,
                    middle.z + offset.z,
                );
                if vector(world, part, "Position") != Some(at) {
                    let _ = world.set_property(part, "Position", Value::Vector3(at));
                }
            }
        }
    }

    /// Forgets every run: each starts again from where its part stands.
    pub fn start_over(&mut self) {
        self.runs.clear();
    }
}

impl GameSystem for MovingPlatformSystem {
    /// The server moves the parts; a device following a server leaves
    /// them to replication.
    fn step(&self, lua: &Lua) {
        if system::side(lua) != Side::Server || system::is_following(lua) {
            return;
        }
        let now = system::now(lua);
        let Ok(mut world) = world_mut(lua) else {
            return;
        };
        let mut state = self.state.borrow_mut();
        let seconds = state.last.map_or(0.0, |last| (now - last).max(0.0));
        state.last = Some(now);
        state.platforms.step(&mut world, seconds);
    }

    /// Play again puts the parts back where they started: each run starts
    /// again from there.
    fn start_over(&self, runtime: &ScriptRuntime, _world: &mut World) {
        if runtime.is_client_only() {
            return;
        }
        self.state.borrow_mut().platforms.start_over();
    }
}
