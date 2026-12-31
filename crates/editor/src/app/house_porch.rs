//! A porch and a spawn pad as a beginner meets them (coordinator
//! 2026-12-31, from the beginner house walk):
//!
//! - a Porch drag a little way out from the front wall, along it, is put
//!   on that wall. A porch runs along a wall's outside and reaches its
//!   `Depth` out from the face, but one drawn 1.5 units out found no wall
//!   (it looks within a wall's thickness) and stood on its own, reaching
//!   back towards the house, so it came out a thin strip with a roof and
//!   no posts;
//! - a SpawnLocation a new house is drawn over moves out in front of it,
//!   so the character doesn't start in the house or on its porch, and
//!   the pad isn't taken for the house's front step.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_locale::tr;
use axcenity_procedural::floor_plan::{Layout, Plan, is_outside_wall, smallest_round};
use axcenity_render::glam::{Vec2, Vec3};

use super::*;

/// How far out from a wall's face a porch drawn along it may be and
/// still be put on it, in units: a porch's own depth.
const PORCH_REACH: f32 = 6.0;
/// Units of open ground kept between a house (and its porches) and a
/// spawn pad moved clear of it.
const SPAWN_CLEAR: f32 = 8.0;

/// `start`–`end`, a porch drawn on `plan`, put onto the outside wall it
/// runs along within [`PORCH_REACH`] of the wall's face, on the outside;
/// as it was when there's none.
pub(super) fn porch_onto_wall(
    world: &axcenity_core::World,
    plan: InstanceId,
    (start, end): (Vec2, Vec2),
) -> (Vec2, Vec2) {
    let Some(drawn) = Plan::of(world, plan) else {
        return (start, end);
    };
    let length = start.distance(end);
    if length < 0.5 {
        return (start, end);
    }
    let line = (end - start) / length;
    let middle = (start + end) / 2.0;
    let spaces = Layout::of(&drawn).spaces(&drawn);
    // Drawn inside a room: nothing to put it on.
    if smallest_round(&spaces, middle).is_some() {
        return (start, end);
    }
    let mut best: Option<(f32, Vec2, Vec2)> = None;
    for wall in &drawn.walls {
        let d = wall.direction();
        if d.perp_dot(line).abs() > 0.05 || !is_outside_wall(world, wall.id) {
            continue;
        }
        let off = (middle - wall.start).perp_dot(d).abs();
        let reach = wall.thickness / 2.0 + PORCH_REACH;
        let along = (middle - wall.start).dot(d);
        if off > reach || along < 0.0 || along > wall.length() {
            continue;
        }
        if best.is_none_or(|(o, ..)| off < o) {
            let onto = |p: Vec2| wall.start + d * (p - wall.start).dot(d);
            best = Some((off, onto(start), onto(end)));
        }
    }
    best.map_or((start, end), |(_, a, b)| (a, b))
}

impl EditorApp {
    /// Moves each SpawnLocation standing within the house `plan` is a
    /// floor of (its walls' outline, [`SPAWN_CLEAR`] wider each way) out
    /// in front of it, as its own undo step, and says so.
    pub(super) fn move_spawns_clear_of(&mut self, plan: InstanceId) {
        if self.playing() {
            return;
        }
        // The house's ground floor: its outermost FloorPlan.
        let ground = std::iter::successors(Some(plan), |&id| self.world.get(id)?.parent())
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::FloorPlan)
            })
            .last()
            .unwrap_or(plan);
        let Some(drawn) = Plan::of(&self.world, ground) else {
            return;
        };
        let corners: Vec<Vec3> = drawn
            .walls
            .iter()
            .flat_map(|w| [w.start, w.end])
            .map(|p| drawn.to_world(p, 0.0))
            .collect();
        if corners.is_empty() {
            return;
        }
        let (low, high) = corners.iter().fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(low, high), c| {
                let c = Vec2::new(c.x, c.z);
                (low.min(c), high.max(c))
            },
        );
        let (low, high) = (
            low - Vec2::splat(SPAWN_CLEAR),
            high + Vec2::splat(SPAWN_CLEAR),
        );
        // In front: the way the plan's own Y runs (its doors' side in a
        // new house drawn from above), else +Z.
        let front = {
            let f = drawn.to_world(Vec2::new(0.0, 1.0), 0.0) - drawn.to_world(Vec2::ZERO, 0.0);
            let f = Vec2::new(f.x, f.z).normalize_or_zero();
            if f == Vec2::ZERO { Vec2::Y } else { f }
        };
        let spawns = self.world.all_below(self.world.workspace(), |class| {
            class == ClassName::SpawnLocation
        });
        for spawn in spawns {
            let Some(Value::Vector3(at)) = self
                .world
                .get(spawn)
                .and_then(|i| i.property("Position"))
                .cloned()
            else {
                continue;
            };
            let flat = Vec2::new(at.x, at.z);
            if flat.cmplt(low).any() || flat.cmpgt(high).any() {
                continue;
            }
            // Out past the box along `front`, from the house's middle.
            let middle = (low + high) / 2.0;
            let half = (high - low) / 2.0;
            let out = if front.x.abs() > front.y.abs() {
                Vec2::new(middle.x + front.x.signum() * (half.x + 3.0), flat.y)
            } else {
                Vec2::new(flat.x, middle.y + front.y.signum() * (half.y + 3.0))
            };
            let to = Vector3::new(out.x, at.y, out.y);
            self.change(
                spawn,
                Field::Property("Position"),
                tr("Move Spawn Point Clear of the House").to_owned(),
                vec![Edit::Property("Position", Value::Vector3(to))],
            );
            self.history.seal();
            self.output.info(tr(
                "Moved the spawn point out in front of the house, so players start outside it.",
            ));
        }
    }
}
