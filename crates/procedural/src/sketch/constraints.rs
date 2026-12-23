//! Constraints on a Path's points (sketch modeling, stage 5): the
//! stretch from a SketchPoint to the next kept Horizontal or Vertical
//! (its `Lock`) and `Length` units long, and `Fixed` points that never
//! move. Each constraint is put right in turn, moving the points at its
//! ends, many times over until they all hold (relaxation, as a cloth
//! solver does), so it needs no equations and always ends: a sketch
//! asked for something impossible settles as near as it can. A point
//! moved by hand (dragged, typed, set by a formula or a script) since
//! the last solve stays where it was put, and the rest move to fit it.

use std::collections::HashMap;

use axcenity_core::{ClassName, InstanceId, Value, Vector2, World};
use glam::DVec2;

/// Rounds of putting every constraint right.
const ROUNDS: usize = 64;
/// Close enough to hold.
const CLOSE: f64 = 1e-7;

/// How a stretch is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    pub horizontal: bool,
    pub vertical: bool,
    /// 0 for any length.
    pub length: f64,
}

impl Hold {
    fn any(&self) -> bool {
        self.horizontal || self.vertical || self.length > 0.0
    }
}

/// Moves `points` (a closed path, each `holds[i]` on the stretch from
/// point `i` to the next) until every hold holds, never moving a point
/// whose `weights` entry is 0. Returns whether they all hold.
pub fn solve(points: &mut [DVec2], holds: &[Hold], weights: &[f64]) -> bool {
    let n = points.len();
    if n < 2 {
        return true;
    }
    for _ in 0..ROUNDS {
        let mut worst: f64 = 0.0;
        for i in 0..n {
            let hold = holds[i];
            if !hold.any() {
                continue;
            }
            let j = (i + 1) % n;
            let total = weights[i] + weights[j];
            if total <= 0.0 {
                continue;
            }
            let (a, b) = (weights[i] / total, weights[j] / total);
            if hold.horizontal {
                let off = points[j].y - points[i].y;
                worst = worst.max(off.abs());
                points[i].y += off * a;
                points[j].y -= off * b;
            }
            if hold.vertical {
                let off = points[j].x - points[i].x;
                worst = worst.max(off.abs());
                points[i].x += off * a;
                points[j].x -= off * b;
            }
            if hold.length > 0.0 {
                let along = points[j] - points[i];
                let long = along.length();
                // Points on top of each other: part them along the way
                // the stretch is held, or the sketch's X.
                let way = if long > CLOSE {
                    along / long
                } else if hold.vertical {
                    DVec2::Y
                } else {
                    DVec2::X
                };
                let off = long - hold.length;
                worst = worst.max(off.abs());
                points[i] += way * off * a;
                points[j] -= way * off * b;
            }
        }
        if worst <= CLOSE {
            return true;
        }
    }
    false
}

/// Keeps every constrained Path's points solved, remembering where it
/// left them to tell a point moved by hand.
#[derive(Default)]
pub struct Constraints {
    left: HashMap<InstanceId, DVec2>,
}

impl Constraints {
    /// Solves each Path profile with a constrained point; returns the
    /// names of those that can't all hold.
    pub fn update(&mut self, world: &mut World) -> Vec<String> {
        let mut problems = Vec::new();
        let mut left = HashMap::new();
        let profiles: Vec<InstanceId> = world.all_of(ClassName::SketchProfile).collect();
        for profile in profiles {
            let Some(instance) = world.get(profile) else {
                continue;
            };
            let ids: Vec<InstanceId> = instance
                .children()
                .iter()
                .copied()
                .filter(|&id| {
                    world
                        .get(id)
                        .is_some_and(|p| p.class() == ClassName::SketchPoint)
                })
                .collect();
            let mut points = Vec::new();
            let mut holds = Vec::new();
            let mut weights = Vec::new();
            for &id in &ids {
                let Some(point) = world.get(id) else {
                    continue;
                };
                let at = match point.property("Position") {
                    Some(Value::Vector2(v)) => DVec2::new(v.x.into(), v.y.into()),
                    _ => DVec2::ZERO,
                };
                let lock = match point.property("Lock") {
                    Some(Value::EnumItem(e)) => e.item.as_str(),
                    _ => "None",
                };
                let length = point
                    .property("Length")
                    .and_then(Value::as_number)
                    .filter(|l| l.is_finite())
                    .unwrap_or(0.0)
                    .max(0.0);
                holds.push(Hold {
                    horizontal: lock == "Horizontal",
                    vertical: lock == "Vertical",
                    length,
                });
                let fixed = point.property("Fixed") == Some(&Value::Bool(true));
                let moved = self
                    .left
                    .get(&id)
                    .is_some_and(|was| was.distance(at) > 1e-5);
                weights.push(if fixed || moved { 0.0 } else { 1.0 });
                points.push(at);
            }
            if !holds.iter().any(Hold::any) {
                continue;
            }
            // Everything moved at once (the whole shape dragged, undone):
            // let them all fit each other again.
            if weights.iter().all(|&w| w == 0.0) {
                for (w, &id) in weights.iter_mut().zip(&ids) {
                    let fixed = world
                        .get(id)
                        .is_some_and(|p| p.property("Fixed") == Some(&Value::Bool(true)));
                    *w = if fixed { 0.0 } else { 1.0 };
                }
            }
            let before = points.clone();
            if !solve(&mut points, &holds, &weights) {
                // Try once more with what was moved by hand let go.
                for (w, &id) in weights.iter_mut().zip(&ids) {
                    let fixed = world
                        .get(id)
                        .is_some_and(|p| p.property("Fixed") == Some(&Value::Bool(true)));
                    *w = if fixed { 0.0 } else { 1.0 };
                }
                if !solve(&mut points, &holds, &weights) {
                    problems.push(instance_name(world, profile));
                }
            }
            for ((&id, at), was) in ids.iter().zip(&points).zip(&before) {
                if was.distance(*at) > 1e-9 {
                    let value = Value::Vector2(Vector2::new(at.x as f32, at.y as f32));
                    let _ = world.set_property(id, "Position", value);
                }
                // What it reads back as (f32), to compare next time.
                let stored = world.get(id).and_then(|p| match p.property("Position") {
                    Some(Value::Vector2(v)) => Some(DVec2::new(v.x.into(), v.y.into())),
                    _ => None,
                });
                left.insert(id, stored.unwrap_or(*at));
            }
        }
        self.left = left;
        problems
    }
}

fn instance_name(world: &World, id: InstanceId) -> String {
    world
        .get(id)
        .map_or_else(String::new, |i| i.name().to_owned())
}
