//! Resizing a house by its walls (coordinator 2026-12-31, from the
//! beginner house walk): dragging an outside wall moves it on every floor
//! of the house it lines up with, so the floors stay one house, and the
//! doors, windows, fixtures and bays on the walls it stretches or shrinks
//! keep their place along them instead of sliding with the corner that
//! moved. `PlanInput::every_floor` off moves the edited floor's alone.

use axcenity_core::{InstanceId, Value, World};
use axcenity_procedural::floor_plan::{Plan, is_outside_wall};
use axcenity_render::glam::Vec2;

use super::*;
use crate::viewport::floor_plan::WallEnd;

/// How near two points on the plan are taken as one, in units.
const SAME_POINT: f32 = 0.01;

impl EditorApp {
    /// `moves` (wall ends going to new places on the plan they're in), with
    /// the ends that go along on the house's other floors.
    pub(super) fn with_other_floors(&self, moves: Vec<(WallEnd, Vec2)>) -> Vec<(WallEnd, Vec2)> {
        let Some(plan) = moves
            .first()
            .and_then(|((wall, _), _)| self.world.get(*wall)?.parent())
        else {
            return moves;
        };
        if !self.viewport.plan.every_floor {
            return moves;
        }
        let floors = self.floors_of(plan);
        let Some(here) = Plan::of(&self.world, plan).filter(|_| floors.len() > 1) else {
            return moves;
        };
        let to = |wall: InstanceId, start: bool| {
            moves
                .iter()
                .find(|((w, s), _)| *w == wall && *s == start)
                .map(|(_, at)| *at)
        };
        // Each outside wall moved whole, from its ends to theirs, in the
        // world.
        let whole: Vec<_> = here
            .walls
            .iter()
            .filter_map(|wall| {
                let (start, end) = (to(wall.id, true)?, to(wall.id, false)?);
                is_outside_wall(&self.world, wall.id).then(|| {
                    [(wall.start, start), (wall.end, end)]
                        .map(|(from, to)| (here.to_world(from, 0.0), here.to_world(to, 0.0)))
                })
            })
            .collect();
        let mut all = moves.clone();
        for &floor in floors.iter().filter(|&&f| f != plan) {
            let Some(there) = Plan::of(&self.world, floor) else {
                continue;
            };
            let near = |a: Vec2, b: Vec2| a.distance(b) < SAME_POINT;
            let mut points: Vec<(Vec2, Vec2)> = Vec::new();
            for [(a, a_to), (b, b_to)] in &whole {
                let (a, b) = (there.to_plan(*a), there.to_plan(*b));
                let lines_up = there.walls.iter().any(|w| {
                    (near(w.start, a) && near(w.end, b)) || (near(w.start, b) && near(w.end, a))
                });
                if lines_up {
                    points.push((a, there.to_plan(*a_to)));
                    points.push((b, there.to_plan(*b_to)));
                }
            }
            for wall in &there.walls {
                for (start, at) in [(true, wall.start), (false, wall.end)] {
                    if let Some((_, to)) = points.iter().find(|(from, _)| near(*from, at)) {
                        all.push(((wall.id, start), *to));
                    }
                }
            }
        }
        all
    }

    /// Edits keeping each door, window, fixture and bay where it stands
    /// along a wall that only one end of moves in `moves`: its `Offset` is
    /// measured from the wall's Start, so before this they slid with a
    /// moved Start. A wall moved whole keeps its offsets, so what's on it
    /// goes along.
    pub(super) fn kept_in_place(&self, moves: &[(WallEnd, Vec2)]) -> Vec<(InstanceId, Vec<Edit>)> {
        let mut edits = Vec::new();
        let mut walls: Vec<InstanceId> = Vec::new();
        for ((wall, _), _) in moves {
            if !walls.contains(wall) {
                walls.push(*wall);
            }
        }
        for wall in walls {
            let to = |start: bool| {
                moves
                    .iter()
                    .find(|((w, s), _)| *w == wall && *s == start)
                    .map(|(_, at)| *at)
            };
            let (Some((start, end)), Some(plan)) = (
                wall_ends(&self.world, wall),
                self.world.get(wall).and_then(|w| w.parent()),
            ) else {
                continue;
            };
            let (new_start, new_end) = match (to(true), to(false)) {
                (Some(_), Some(_)) | (None, None) => continue,
                (s, e) => (s.unwrap_or(start), e.unwrap_or(end)),
            };
            let (along, new_along) = (
                (end - start).normalize_or_zero(),
                (new_end - new_start).normalize_or_zero(),
            );
            let Some(children) = self.world.get(plan).map(|p| p.children().to_vec()) else {
                continue;
            };
            for child in children {
                let Some(item) = self.world.get(child) else {
                    continue;
                };
                if item.property("Wall") != Some(&Value::Instance(Some(wall))) {
                    continue;
                }
                let Some(Value::Number(offset)) = item.property("Offset") else {
                    continue;
                };
                let at = start + along * *offset as f32;
                let offset = (at - new_start).dot(new_along);
                edits.push((
                    child,
                    vec![Edit::Property(
                        "Offset",
                        Value::Number(f64::from(super::floor_plans::tidy(offset))),
                    )],
                ));
            }
        }
        edits
    }
}

/// The plan points `wall`'s Start and End are at.
fn wall_ends(world: &World, wall: InstanceId) -> Option<(Vec2, Vec2)> {
    let item = world.get(wall)?;
    let point = |name| match item.property(name) {
        Some(Value::Vector2(v)) => Some(Vec2::new(v.x, v.y)),
        _ => None,
    };
    Some((point("Start")?, point("End")?))
}
