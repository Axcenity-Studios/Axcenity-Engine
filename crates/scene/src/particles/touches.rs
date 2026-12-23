//! Plants pushed aside (vegetation touch, `docs/rendering/wind.md`): what
//! stands or moves among grass and swaying plants, and the trails it
//! leaves, as `render::PlantTouch`es for the shaders, which bend blades
//! and leaves away from them (lighting.wgsl's `plant_touch_at`).
//!
//! A body is a character (the Model holding its Humanoid or controller,
//! as one upright capsule round all its parts) or any other part that has
//! moved, or that's unanchored and so could: a crate dropped in a meadow,
//! a car's wheels, a door swinging through a hedge. Seen from how parts
//! move (`World::revised_since`), as splashes are, and from one look over
//! the Workspace's unanchored parts when a world is first seen. Something
//! anchored that stops moving is let go after [`LET_GO_ANCHORED`]
//! seconds; grass under anchored floors isn't grown at all
//! (`grass.rs`). Cosmetic only: nothing here changes the world.
//!
//! As a body goes it leaves a trail, a stretch every [`TRAIL_STEP`] of its
//! width: plants there stay pressed (lying along the way it went) and
//! spring back over [`SPRING_BACK`] seconds.

use std::collections::{HashMap, HashSet};

use axcenity_core::{ClassName, Instance, InstanceId, Value, World};
use axcenity_procedural::obstacles::Obstacle;
use axcenity_render::PlantTouch;
use axcenity_render::glam::Vec2;

/// Seconds pressed plants take to stand up again once what pressed them
/// has gone.
pub(crate) const SPRING_BACK: f32 = 3.5;
/// A stretch of trail is left each time a body has gone this share of its
/// width (at least [`TRAIL_LEAST`] units).
const TRAIL_STEP: f32 = 0.8;
const TRAIL_LEAST: f32 = 0.5;
/// Further than this between two looks is a teleport: no trail between.
const TELEPORT: f32 = 10.0;
/// Seconds an anchored part that moved (a door, a lift) keeps pressing
/// plants after it stops.
const LET_GO_ANCHORED: f64 = 1.0;
/// Parts wider than this (half their level size, in units) don't press
/// plants as one body: a floor, a building, a whole map moved at once.
const WIDEST: f32 = 12.0;
/// The most bodies followed and stretches of trail kept.
const MOST_BODIES: usize = 1024;
const MOST_TRAIL: usize = 256;
/// The least radius a body presses with, in units.
const THINNEST: f32 = 0.15;

/// One body among the plants: its box from above and its height range,
/// where it last left a stretch of trail, and when it last moved.
#[derive(Clone, Copy, Debug)]
struct Body {
    min: Vec2,
    max: Vec2,
    bottom: f32,
    top: f32,
    /// A character's is round: it turns and swings its arms.
    round: bool,
    anchored: bool,
    mark: Vec2,
    moved_at: f64,
}

impl Body {
    fn middle(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    /// Its capsule: along its longer level side, as wide as its shorter
    /// one (a character's round its middle).
    fn line(&self) -> (Vec2, Vec2, f32) {
        let middle = self.middle();
        let half = (self.max - self.min) * 0.5;
        if self.round {
            let radius = (0.5 * (half.x + half.y)).max(THINNEST);
            return (middle, middle, radius);
        }
        let radius = half.x.min(half.y).max(THINNEST);
        let long = (half.x.max(half.y) - radius).max(0.0);
        let along = if half.x >= half.y {
            Vec2::new(long, 0.0)
        } else {
            Vec2::new(0.0, long)
        };
        (middle - along, middle + along, radius)
    }

    fn radius(&self) -> f32 {
        self.line().2
    }
}

/// A stretch of trail a body left.
#[derive(Clone, Copy, Debug)]
struct Trail {
    from: Vec2,
    to: Vec2,
    bottom: f32,
    top: f32,
    radius: f32,
    born: f64,
}

/// Every body among the plants and the trails they left. See the module
/// docs.
#[derive(Debug, Default)]
pub(crate) struct PlantTouches {
    /// The world (its identity) and its `revision_version` at the last
    /// update.
    read_from: Option<(u64, u64)>,
    /// By the part, or the character's Model.
    bodies: HashMap<InstanceId, Body>,
    trail: Vec<Trail>,
    clock: f64,
}

/// The character `id` is part of: the nearest Model (or other ancestor)
/// holding a Humanoid or a character controller.
fn character_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    let mut at = world.get(id).and_then(Instance::parent);
    while let Some(ancestor) = at {
        let instance = world.get(ancestor)?;
        if ancestor == world.workspace() {
            return None;
        }
        let holds = instance.children().iter().any(|&child| {
            world.get(child).is_some_and(|child| {
                child.class() == ClassName::Humanoid || child.class().is_character_controller()
            })
        });
        if holds {
            return Some(ancestor);
        }
        at = instance.parent();
    }
    None
}

/// Whether `id` is inside the Workspace.
fn in_workspace(world: &World, id: InstanceId) -> bool {
    let workspace = world.workspace();
    let mut at = Some(id);
    while let Some(here) = at {
        if here == workspace {
            return true;
        }
        at = world.get(here).and_then(Instance::parent);
    }
    false
}

/// A part that can press plants, if `instance` is one.
fn pressing_part(instance: &Instance) -> bool {
    let class = instance.class();
    class.is_base_part() && class != ClassName::WaterVolume && class != ClassName::Terrain
}

fn anchored(instance: &Instance) -> bool {
    instance
        .property("Anchored")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// One part's box: (least corner from above, greatest, bottom, top).
fn part_bounds(instance: &Instance) -> Option<(Vec2, Vec2, f32, f32)> {
    let part = Obstacle::part_box(instance)?;
    let reach_y = {
        let r = part.rotation;
        (r * axcenity_render::glam::Vec3::X * part.half.x).y.abs()
            + (r * axcenity_render::glam::Vec3::Y * part.half.y).y.abs()
            + (r * axcenity_render::glam::Vec3::Z * part.half.z).y.abs()
    };
    Some((
        part.min,
        part.max,
        part.center.y - reach_y,
        part.center.y + reach_y,
    ))
}

impl PlantTouches {
    pub(crate) fn clear(&mut self) {
        self.read_from = None;
        self.bodies.clear();
        self.trail.clear();
    }

    /// Whether plants are still springing back somewhere, so hosts keep
    /// drawing frames.
    pub(crate) fn is_active(&self) -> bool {
        !self.trail.is_empty()
    }

    /// The body `id` makes now, if it's one: a character's whole Model, or
    /// one part not too wide.
    fn body_now(world: &World, id: InstanceId, character: bool) -> Option<Body> {
        let instance = world.get(id)?;
        let (min, max, bottom, top, anchored) = if character {
            let mut found: Option<(Vec2, Vec2, f32, f32)> = None;
            for part in world.descendants_iter(id) {
                let Some(part) = world.get(part).filter(|p| pressing_part(p)) else {
                    continue;
                };
                let Some(b) = part_bounds(part) else {
                    continue;
                };
                found = Some(match found {
                    None => b,
                    Some(a) => (a.0.min(b.0), a.1.max(b.1), a.2.min(b.2), a.3.max(b.3)),
                });
            }
            let (min, max, bottom, top) = found?;
            (min, max, bottom, top, false)
        } else {
            if !pressing_part(instance) {
                return None;
            }
            let (min, max, bottom, top) = part_bounds(instance)?;
            (min, max, bottom, top, anchored(instance))
        };
        let half = (max - min) * 0.5;
        if !character && half.x.min(half.y) > WIDEST {
            return None;
        }
        Some(Body {
            min,
            max,
            bottom,
            top,
            round: character,
            anchored,
            mark: (min + max) * 0.5,
            moved_at: 0.0,
        })
    }

    /// Takes in what moved since the last call (or, for a world not seen
    /// before, every unanchored part), leaves trail where bodies went, and
    /// ages the trail by `seconds`.
    pub(crate) fn update(&mut self, world: &World, seconds: f32) {
        self.clock += f64::from(seconds);
        let clock = self.clock;
        self.trail
            .retain(|t| clock - t.born < f64::from(SPRING_BACK));
        let now = (world.identity(), world.revision_version());
        let since = match self.read_from {
            Some((identity, version)) if identity == now.0 => Some(version),
            _ => None,
        };
        self.read_from = Some(now);
        let mut moved: HashSet<(InstanceId, bool)> = HashSet::new();
        let look_at = |world: &World, id: InstanceId, moved: &mut HashSet<_>| {
            let Some(instance) = world.get(id) else {
                return;
            };
            if !pressing_part(instance) {
                return;
            }
            match character_of(world, id) {
                Some(character) => moved.insert((character, true)),
                None => moved.insert((id, false)),
            };
        };
        // Too much moved to list (thousands of parts at once): what's
        // followed stays as it was, and is looked at again next frame.
        if let Some(ids) = since.and_then(|version| world.revised_since(version)) {
            for id in ids {
                look_at(world, id, &mut moved);
            }
        }
        if since.is_none() {
            self.bodies.clear();
            self.trail.clear();
            for id in world.descendants_iter(world.workspace()) {
                let Some(instance) = world.get(id) else {
                    continue;
                };
                if pressing_part(instance) && !anchored(instance) {
                    look_at(world, id, &mut moved);
                }
            }
        }
        for (id, character) in moved {
            if !in_workspace(world, id) {
                self.bodies.remove(&id);
                continue;
            }
            let Some(mut body) = Self::body_now(world, id, character) else {
                self.bodies.remove(&id);
                continue;
            };
            body.moved_at = clock;
            if let Some(was) = self.bodies.get(&id) {
                body.mark = was.mark;
                let middle = body.middle();
                let gone = middle.distance(was.mark);
                if gone > TELEPORT {
                    body.mark = middle;
                } else if gone >= (TRAIL_STEP * 2.0 * body.radius()).max(TRAIL_LEAST) {
                    self.trail.push(Trail {
                        from: was.mark,
                        to: middle,
                        bottom: body.bottom,
                        top: body.top,
                        radius: body.radius(),
                        born: clock,
                    });
                    body.mark = middle;
                }
            }
            self.bodies.insert(id, body);
        }
        // Let go of what's gone, and what's anchored and has stopped.
        self.bodies.retain(|&id, body| {
            world.get(id).is_some() && !(body.anchored && clock - body.moved_at > LET_GO_ANCHORED)
        });
        if self.bodies.len() > MOST_BODIES {
            let mut by_age: Vec<(InstanceId, f64)> = self
                .bodies
                .iter()
                .map(|(&id, b)| (id, b.moved_at))
                .collect();
            by_age.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (id, _) in by_age.into_iter().skip(MOST_BODIES) {
                self.bodies.remove(&id);
            }
        }
        if self.trail.len() > MOST_TRAIL {
            let over = self.trail.len() - MOST_TRAIL;
            self.trail.drain(..over);
        }
    }

    /// The bodies and their trails now, for the shaders: each body where
    /// it is, the stretch from its last trail mark to it, and the trail,
    /// fading as the plants spring back.
    pub(crate) fn touches(&self) -> impl Iterator<Item = PlantTouch> + '_ {
        let bodies = self.bodies.values().flat_map(|body| {
            let (from, to, radius) = body.line();
            let here = PlantTouch {
                from,
                to,
                bottom: body.bottom,
                top: body.top,
                radius,
                strength: 1.0,
                trodden: false,
            };
            let middle = body.middle();
            let fresh = (middle.distance_squared(body.mark) > 1e-4).then_some(PlantTouch {
                from: body.mark,
                to: middle,
                bottom: body.bottom,
                top: body.top,
                radius: body.radius(),
                strength: 1.0,
                trodden: true,
            });
            std::iter::once(here).chain(fresh)
        });
        let trail = self.trail.iter().map(|t| {
            let age = ((self.clock - t.born) as f32 / SPRING_BACK).clamp(0.0, 1.0);
            PlantTouch {
                from: t.from,
                to: t.to,
                bottom: t.bottom,
                top: t.top,
                radius: t.radius,
                strength: 1.0 - age * age * (3.0 - 2.0 * age),
                trodden: true,
            }
        });
        bodies.chain(trail)
    }
}

#[cfg(test)]
#[path = "touches_tests.rs"]
mod tests;
