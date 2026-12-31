//! The rooms lamps' light stays in (2026-12-31): a floor plan's rooms,
//! for `DrawList::lamp_rooms`.
//!
//! A lamp with no shadow map (most of them below Ultra, all of them on Low)
//! used to light everything in its range, so a lamp upstairs or in the next
//! room lit this one through the ceiling or the wall. A floor plan's lamps
//! cast shadows to keep their light in their rooms
//! (`floor_plan::lamps`), but only the few nearest the camera get a map.
//! So each lamp that casts shadows and stands in one of a floor plan's
//! rooms is given that room: the space its walls' middle lines close round,
//! from its floor's top to its ceiling's underside (the level above's
//! floor, or the roof when it has neither). Its light leaves it only
//! through the room's openings: each door as far as it stands open (eased
//! over [`DOOR_SECONDS`] as the door swings), each window and plain
//! opening, the stairwells in its floor and ceiling, and the gap over any
//! wall lower than the ceiling. A lamp in a room built by hand, out of
//! parts, is in no room and lights as it always did.

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_procedural::DOOR_SECONDS;
use axcenity_procedural::floor_plan::{self, Layout, Opening, OpeningKind, Plan, Stair};
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_render::{LampOpening, LampRoom, Light, MAX_ROOM_CORNERS, MAX_ROOMS_KEPT_OUT};
use rustc_hash::FxHashMap;
use std::hash::{Hash, Hasher};
use web_time::Instant;

/// How far a lamp may stand past its room's floor or ceiling and still
/// be in it (units): a ceiling light hangs just under the ceiling, and its
/// light can sit in its fixture a little above it.
const LAMP_EDGE: f32 = 0.6;
/// How far from a room's outline an opening's middle may be and still be
/// one of its ways out (units): both are on the wall's middle line.
const ON_OUTLINE: f32 = 0.1;
/// A wall this much lower than its room's ceiling or more lets light over
/// its top (units).
const LOW_WALL: f32 = 0.25;
/// How high the gap over a wall reaches in a room open to the roof
/// (units): as high as any roof.
const OPEN_ROOF: f32 = 1000.0;

/// A room as found, with the doors among its openings, whose open share
/// changes as they swing.
#[derive(Clone, Debug)]
struct Found {
    room: LampRoom,
    /// Its outline's box (least X, Z, greatest X, Z), to pass by quickly,
    /// and its outline (world X and Z).
    bounds: [f32; 4],
    outline: Vec<Vec2>,
    /// Each door's place in `room.openings`, and the door.
    doors: Vec<(usize, Opening)>,
}

/// The floor plans' rooms, found again when a plan changes.
#[derive(Debug, Default)]
pub struct LampRooms {
    /// The plans' items as the rooms were found from them.
    key: Option<u64>,
    found: Vec<Found>,
    /// How far open each door stands, easing toward its `IsOpen`.
    shown: FxHashMap<InstanceId, f32>,
    last: Option<Instant>,
}

impl LampRooms {
    /// Brings the rooms up to date with `world`'s floor plans, and each
    /// door's open share a step toward its `IsOpen`.
    pub fn refresh(&mut self, world: &World) {
        let key = plans_key(world);
        if self.key != Some(key) {
            self.found = find_rooms(world);
            self.key = Some(key);
        }
        let now = Instant::now();
        let seconds = self
            .last
            .map_or(f32::INFINITY, |last| (now - last).as_secs_f32());
        self.last = Some(now);
        let step = seconds / DOOR_SECONDS as f32;
        let mut stepped: FxHashMap<InstanceId, f32> = FxHashMap::default();
        for found in &mut self.found {
            for (index, door) in &found.doors {
                let shown = *stepped.entry(door.id).or_insert_with(|| {
                    let open = world
                        .get(door.id)
                        .is_some_and(|i| i.property("IsOpen") == Some(&Value::Bool(true)));
                    let target = f32::from(u8::from(open));
                    let was = self.shown.get(&door.id).copied().unwrap_or(target);
                    let now = if target > was {
                        (was + step).min(target)
                    } else {
                        (was - step).max(target)
                    };
                    self.shown.insert(door.id, now);
                    now
                });
                let mut now = door.clone();
                now.opened = shown;
                found.room.openings[*index].open = door_open(&now);
            }
        }
    }

    /// Gives each of `lights` that casts shadows the room it's in, if
    /// any, and the rooms they're in, by [`Light::room`].
    pub fn place(&self, lights: &mut [Light]) -> Vec<LampRoom> {
        let mut rooms = Vec::new();
        if unbounded() {
            return rooms;
        }
        let mut placed: FxHashMap<usize, u32> = FxHashMap::default();
        for light in lights {
            let shadows = light.point_shadows.is_some()
                || light.cone.is_some_and(|cone| cone.shadows.is_some());
            if !shadows || self.found.is_empty() {
                continue;
            }
            let mut place = |index: usize, rooms: &mut Vec<LampRoom>| {
                *placed.entry(index).or_insert_with(|| {
                    rooms.push(self.found[index].room.clone());
                    rooms.len() as u32 - 1
                })
            };
            if let Some(index) = room_of(&self.found, light.position) {
                light.room = Some(place(index, &mut rooms));
                continue;
            }
            // Outdoors: it keeps out of the nearest rooms in its reach.
            let near = rooms_near(&self.found, light.position, light.range);
            if !near.is_empty() {
                let keeps_out_of = near
                    .into_iter()
                    .map(|index| place(index, &mut rooms))
                    .collect();
                rooms.push(LampRoom {
                    keeps_out_of,
                    ..LampRoom::default()
                });
                light.room = Some(rooms.len() as u32 - 1);
            }
        }
        rooms
    }
}

/// Whether lamps light as far as their range whatever room they're in,
/// as before rooms: `AXCENITY_NO_LAMP_ROOMS` asks for it, to compare.
fn unbounded() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var_os("AXCENITY_NO_LAMP_ROOMS").is_some())
}

/// The room of `found` that `at` is in: inside its outline, between its
/// floor and ceiling (within [`LAMP_EDGE`]), the one with the highest floor
/// if more are.
fn room_of(found: &[Found], at: Vec3) -> Option<usize> {
    found
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            let [x0, z0, x1, z1] = f.bounds;
            at.x >= x0 && at.x <= x1 && at.z >= z0 && at.z <= z1
        })
        .filter(|(_, f)| at.y > f.room.floor - LAMP_EDGE && at.y < f.room.ceiling + LAMP_EDGE)
        .filter(|(_, f)| floor_plan::inside(&f.outline, Vec2::new(at.x, at.z)))
        .max_by(|(_, a), (_, b)| a.room.floor.total_cmp(&b.room.floor))
        .map(|(index, _)| index)
}

/// The rooms of `found` within `range` of `at` (from the nearest point of
/// their box), nearest first, as many as [`MAX_ROOMS_KEPT_OUT`].
fn rooms_near(found: &[Found], at: Vec3, range: f32) -> Vec<usize> {
    let mut near: Vec<(f32, usize)> = (found.iter().enumerate())
        .filter_map(|(index, f)| {
            let [x0, z0, x1, z1] = f.bounds;
            let least = Vec3::new(x0, f.room.floor, z0);
            let most = Vec3::new(x1, f.room.ceiling.min(f.room.floor + OPEN_ROOF), z1);
            let distance = at.clamp(least, most).distance(at);
            (distance <= range).then_some((distance, index))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter()
        .take(MAX_ROOMS_KEPT_OUT)
        .map(|(_, index)| index)
        .collect()
}

/// What the rooms are found from: each floor plan's own items, by ID and
/// revision (a door's `IsOpen` too: it changes only when a player opens
/// or shuts it).
fn plans_key(world: &World) -> u64 {
    let mut hasher = rustc_hash::FxHasher::default();
    for class in [
        ClassName::FloorPlan,
        ClassName::PlanWall,
        ClassName::PlanOpening,
        ClassName::PlanRoom,
        ClassName::PlanStair,
    ] {
        for id in world.all_of(class) {
            if let Some(instance) = world.get(id) {
                (id, instance.revision(), instance.parent()).hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

/// Every floor plan's rooms in the Workspace.
fn find_rooms(world: &World) -> Vec<Found> {
    let mut found = Vec::new();
    for id in world.all_of(ClassName::FloorPlan) {
        if !world.is_descendant_of(id, world.workspace()) {
            continue;
        }
        let Some(plan) = Plan::of(world, id) else {
            continue;
        };
        found.extend(plan_rooms(world, id, &plan));
    }
    found
}

/// The rooms of one floor plan.
fn plan_rooms(world: &World, id: InstanceId, plan: &Plan) -> Vec<Found> {
    let layout = Layout::of(plan);
    let spaces = layout.spaces(plan);
    let floor = plan.to_world(Vec2::ZERO, 0.0).y;
    let thickness = plan.settings.floor_thickness;
    // Over a room without a ceiling of its own: the level above's floor,
    // or the roof.
    let level_above = level_above_floor(world, id);
    let stair_wells: Vec<Vec<Vec2>> = plan.stairs.iter().flat_map(Stair::wells).collect();
    spaces
        .iter()
        .filter(|space| space.len() >= 3 && space.len() <= MAX_ROOM_CORNERS)
        .map(|space| {
            let room = plan
                .rooms
                .iter()
                .find(|room| floor_plan::smallest_round(&spaces, room.point) == Some(space));
            // Over its floor's top (the plan's 0), units.
            let ceiling = if room.is_some_and(|room| room.ceiling) {
                Some(plan.settings.wall_height - thickness)
            } else {
                level_above.map(|above| above - thickness)
            };
            let outline: Vec<[f32; 2]> = space
                .iter()
                .map(|&p| {
                    let at = plan.to_world(p, 0.0);
                    [at.x, at.z]
                })
                .collect();
            let (least, most) = (outline.iter())
                .map(|&[x, z]| Vec2::new(x, z))
                .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(least, most), p| {
                    (least.min(p), most.max(p))
                });
            let bounds = [least.x, least.y, most.x, most.y];
            let mut openings = Vec::new();
            let mut doors = Vec::new();
            // Its doors, windows and openings.
            for opening in &plan.openings {
                let Some((corner, along, up)) = hole_of(plan, opening) else {
                    continue;
                };
                let middle = plan.to_plan(corner + along * 0.5);
                if !on_outline(space, middle) {
                    continue;
                }
                let door =
                    opening.kind == OpeningKind::Door && opening.leaves > 0 && !opening.glazed;
                if door {
                    doors.push((openings.len(), opening.clone()));
                }
                openings.push(LampOpening {
                    corner,
                    along,
                    up,
                    open: if door { door_open(opening) } else { 1.0 },
                });
            }
            // The gaps over its walls lower than its ceiling.
            let top = ceiling.unwrap_or(OPEN_ROOF);
            for (k, &a) in space.iter().enumerate() {
                let b = space[(k + 1) % space.len()];
                let Some(wall) = wall_under(plan, a, b) else {
                    continue;
                };
                if wall < top - LOW_WALL {
                    let corner = plan.to_world(a, wall);
                    openings.push(LampOpening {
                        corner,
                        along: plan.to_world(b, wall) - corner,
                        up: Vec3::Y * (top - wall),
                        open: 1.0,
                    });
                }
            }
            // The stairwells in its ceiling (its own stairs' wells) and in
            // its floor (the level below's).
            let wells = (stair_wells.iter().map(|well| (well, top)))
                .chain(plan.wells_below.iter().map(|well| (well, 0.0)));
            for (well, height) in wells {
                let Some((least, most)) = box_of(well) else {
                    continue;
                };
                if !floor_plan::inside(space, (least + most) * 0.5) {
                    continue;
                }
                let corner = plan.to_world(least, height);
                openings.push(LampOpening {
                    corner,
                    along: plan.to_world(Vec2::new(most.x, least.y), height) - corner,
                    up: plan.to_world(Vec2::new(least.x, most.y), height) - corner,
                    open: 1.0,
                });
            }
            Found {
                outline: outline.iter().map(|&[x, z]| Vec2::new(x, z)).collect(),
                room: LampRoom {
                    outline,
                    floor,
                    ceiling: ceiling.map_or(f32::INFINITY, |c| floor + c),
                    openings,
                    keeps_out_of: Vec::new(),
                },
                bounds,
                doors,
            }
        })
        .collect()
}

/// How far over `plan`'s floor the floor of the level standing on it is
/// (the first FloorPlan inside it), if there is one.
fn level_above_floor(world: &World, plan: InstanceId) -> Option<f32> {
    let level = world.get(plan)?.children().iter().copied().find(|&child| {
        world
            .get(child)
            .is_some_and(|i| i.class() == ClassName::FloorPlan)
    })?;
    let at = |id| match world.get(id)?.property("Position") {
        Some(Value::Vector3(v)) => Some(v.y),
        _ => None,
    };
    Some(at(level).unwrap_or(0.0) - at(plan).unwrap_or(0.0))
}

/// `opening`'s hole in its wall: its bottom corner at its wall's `Start`
/// end, along the wall's middle line to its other end, and up to its top.
fn hole_of(plan: &Plan, opening: &Opening) -> Option<(Vec3, Vec3, Vec3)> {
    let wall = &plan.walls[plan.wall_index(opening.wall?)?];
    let hole = plan.hole(opening)?;
    let along = |at: f32| wall.start + wall.direction() * at;
    let corner = plan.to_world(along(hole.from), hole.sill);
    let end = plan.to_world(along(hole.to), hole.sill);
    Some((corner, end - corner, Vec3::Y * (hole.top - hole.sill)))
}

/// How much light a door lets by: as far as it stands open.
fn door_open(door: &Opening) -> f32 {
    floor_plan::aperture(door)
}

/// Whether `point` is on `outline`'s edge (within [`ON_OUTLINE`]).
fn on_outline(outline: &[Vec2], point: Vec2) -> bool {
    (0..outline.len()).any(|k| {
        let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
        let ab = b - a;
        let t = ((point - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        point.distance(a + ab * t) <= ON_OUTLINE
    })
}

/// The top of the wall along the side from `a` to `b` of a room's outline
/// (its lowest, where it slopes), over the floor, if one runs there.
fn wall_under(plan: &Plan, a: Vec2, b: Vec2) -> Option<f32> {
    plan.walls
        .iter()
        .filter(|wall| {
            let (start, d) = (wall.start, wall.direction());
            let off = |p: Vec2| (p - start).perp_dot(d).abs();
            off(a) <= ON_OUTLINE && off(b) <= ON_OUTLINE
        })
        .map(|wall| {
            let along = |p: Vec2| (p - wall.start).dot(wall.direction());
            wall.top_at(along(a)).min(wall.top_at(along(b)))
        })
        .reduce(f32::max)
}

/// The least and greatest corner of `outline`'s box.
fn box_of(outline: &[Vec2]) -> Option<(Vec2, Vec2)> {
    let first = *outline.first()?;
    Some(outline.iter().fold((first, first), |(least, most), &p| {
        (least.min(p), most.max(p))
    }))
}

#[cfg(test)]
#[path = "lamp_rooms_tests.rs"]
mod tests;
