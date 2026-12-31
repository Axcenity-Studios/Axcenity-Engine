//! A road on the ground that runs out past the edge of it: its sidewalk
//! (or its side) hangs over nothing, so it says so (the elevated roads
//! thread's town block walk, 2026-12-30: a street dragged to the
//! terrain's edge laid its sidewalk on out over the void, saying nothing).

use axcenity_core::World;
use glam::{Vec2, Vec3};

use crate::elevation::Held;
use crate::part_tops::{TOP_REACH, Tops};
use crate::paths::PathSettings;

/// Units between the places looked at along a road.
const EVERY: f32 = 2.0;
/// Units of a road's side over nothing before it counts (half a grid cell
/// of noise at the terrain's edge is let go).
const AT_LEAST: f32 = 1.0;

/// What to say about the road `name` (`path`, laid along `line` held as
/// `held`) if its side runs out past the ground's edge where it's on the
/// ground: nothing where the world has no terrain (a road on blocks), or
/// where nothing at all of it is on the ground.
pub(crate) fn past_the_edge(
    world: &World,
    name: &str,
    path: &PathSettings,
    line: &[Vec3],
    held: &[Held],
) -> Option<String> {
    let terrains = crate::paths::ground(world);
    if terrains.is_empty() || line.len() < 2 {
        return None;
    }
    let tops = Tops::of(world);
    let under = |at: Vec2, y: f32| {
        crate::paths::ground_at(&terrains, at).is_some() || tops.at(at, y + TOP_REACH).is_some()
    };
    let span = path.span();
    let reach = span - AT_LEAST;
    if reach <= 0.0 {
        return None;
    }
    let mut over = 0.0_f32;
    let mut walked = 0.0_f32;
    let mut next = 0.0_f32;
    for (i, pair) in line.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let flat = Vec2::new(b.x - a.x, b.z - a.z);
        let long = flat.length();
        if long < 1e-6 {
            continue;
        }
        let right = Vec2::new(-flat.y, flat.x) / long;
        let on_ground = held.get(i).is_none_or(Held::on_ground);
        while next <= walked + long {
            let t = (next - walked) / long;
            let p = a.lerp(b, t);
            let middle = Vec2::new(p.x, p.z);
            if on_ground && under(middle, p.y) {
                let off = [1.0, -1.0]
                    .into_iter()
                    .any(|side| !under(middle + right * reach * side, p.y));
                if off {
                    over += EVERY;
                }
            }
            next += EVERY;
        }
        walked += long;
    }
    (over > 0.0).then(|| {
        let metres = (over * 0.35).round().max(1.0);
        let what = if path.walk_width() > 0.0 {
            format!("The sidewalk of `{name}`")
        } else {
            format!("The side of `{name}`")
        };
        format!(
            "{what} runs past the edge of the ground for about {metres} m: move it in from the edge, or make the ground bigger."
        )
    })
}
