//! The light bounced round the rooms round the camera
//! (`Lighting.RoomBounce`, `DrawList::room_light`), worked out as frames
//! are drawn from what the weather's sky grid found each room is made of
//! (`weather::rooms`) and what its floors, walls and ceilings are drawn as
//! (`ground_bounce::GroundBounce::albedos_of`).
//!
//! Each room is lit as a box whose walls reflect what they're drawn as:
//! the light that comes in (through each opening, the sky's and the
//! ground's outside it; through those facing the sun, the sun's; and each
//! lamp's in the room) lands on what's near where it comes in, which
//! gives back its albedo's share of it (the first bounce, stronger near
//! there, `NEAR`), and what's given back goes on bouncing round the
//! whole room, each bounce its average albedo's share of the last:
//! `E = Φρ / (A(1 − ρ))` all told, an opening's area taking its share of
//! the room and giving none back. The light through an opening into
//! another room is that room's, as bright as the room it comes from is
//! round it. A room open on much of its sides (a porch, a carport) is
//! left out ([`OPEN_SIDES`]), as is one sealed (no light comes in), and
//! one past the grid's edge fades out over [`EDGE_FADE`] cells.
//!
//! The colours are softened as the ground's are (60% kept, the rest the
//! grey of the same brightness): light bounced off real walls and floors
//! is paler than their colour seen straight on. What each cell takes is
//! eased over about [`EASE_SECONDS`], so a door shutting dims the room
//! over a moment, not at once.

use std::sync::Arc;

use axcenity_core::{InstanceId, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{DrawList, RoomLight};
use rustc_hash::FxHashMap;

use crate::ground_bounce::{GroundBounce, GroundCell};
use crate::weather::rooms::{Opening, RoomCell, RoomCells, WAYS};

/// Which [`RoomBounce`] this is: one per host.
static NEXT_KEY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// The light is worked out again one frame in this many; the frames
/// between are given the last.
const EVERY: u32 = 8;
/// How many seconds a cell's light takes to come most of the way (63%)
/// to a new one.
const EASE_SECONDS: f32 = 0.6;
/// How much of a surface's colour its bounced light keeps (as the
/// ground's, `GROUND_COLOR_KEEP` in the renderer).
const COLOR_KEEP: f32 = 0.6;
/// The albedo of what isn't known (a texture still being worked out, a
/// wall past the grid's edge), and the least and most taken.
const UNKNOWN_ALBEDO: f32 = 0.4;
const ALBEDO: [f32; 2] = [0.02, 0.9];
/// The ground outside an opening's albedo, without `Sky::world_ground`.
const GROUND_ALBEDO: f32 = 0.2;
/// How far the first bounce off where light lands mostly reaches (units):
/// it falls off as `1 / (1 + (d / NEAR)²)` round there.
const NEAR: f32 = 2.0;
/// The share of a room's sides open to the outside from which it's no
/// room (a porch, a carport, a shed open at the front), fading out
/// between the two.
const OPEN_SIDES: [f32; 2] = [0.3, 0.5];
/// How many cells from the grid's edge a room's light fades out over.
const EDGE_FADE: f32 = 4.0;
/// How much of the light worked out as bounced round a room it's given,
/// so a room is about as bright with ray traced GI off as on. In full
/// (`E = Φρ / (A(1 − ρ))`, the split-flux daylighting estimate, every
/// bounce kept) the player test's two-window room took 27% more light
/// with GI off than with nothing, where ray traced GI adds 11%; at half
/// it's 3% over GI's, at a third 2% under (2026-12-30): half, within the
/// test's 5%, keeps the more of it.
const STRENGTH: f32 = 0.5;
/// How many times the light through openings between rooms is passed on.
const ROOM_TO_ROOM: usize = 3;
/// A room whose walls are less than this share of its sides, the rest
/// gaps, is the same air as the room it opens into most, and joined to
/// it: a window's own cells between its sill and its lintel, whose floor
/// (the sill) is a unit or more over the room's, or the top of what
/// stands in a room (a desk, a bath, a bed). Until 2026-12-30 such strips
/// were rooms of their own, and the light through a window over a desk
/// was passed on to the room only after bouncing round the desk's top:
/// half of it (player test `a_window_over_a_desk_lights_the_room`).
const JOINS_AT: f32 = 0.5;
/// The top of what stands in a room against its wall (a sideboard, a
/// counter, a wardrobe's top under a shelf) is a strip whose floor stands
/// over the room's (by more than [`RAISED_BY`]) with one long side or more
/// against the wall: it joins the room it opens into most while its walls
/// are under this share of its sides. Until 2026-12-30 only
/// [`JOINS_AT`]'s held, and a sideboard's top along a kitchen wall (its
/// walls half its sides) was a room apart with no light, so the wall over
/// it, which reads that strip's light, drew black (test
/// `the_top_of_what_stands_against_a_wall_joins_the_room_round_it`).
const RAISED_JOINS_AT: f32 = 0.8;
const RAISED_BY: f32 = 1.0;
/// A lamp's light that bounces is taken as coming from points this far
/// round it (units), its range fading it.
const LAMP_REACH_SAMPLES: usize = 16;

/// What's kept between frames.
#[derive(Debug, Default)]
pub(crate) struct RoomBounce {
    colours: GroundBounce,
    frames: u32,
    /// The last light given, its grid's cell `(0, 0)` and each cell's
    /// light (sky, sun and lamps, 3 RGB each), eased.
    kept: Option<Kept>,
    key: u64,
    version: u64,
}

#[derive(Debug)]
struct Kept {
    origin: [i32; 2],
    side: usize,
    light: Vec<[Vec3; 3]>,
    time: f32,
    last: RoomLight,
}

/// One room: its cells and what it's made of.
#[derive(Debug, Default)]
struct Room {
    cells: Vec<usize>,
    /// Its whole area (floor, ceiling, walls and openings) and what its
    /// surfaces reflect of light on them, summed over that area.
    area: f32,
    reflected: Vec3,
    /// Its sides' area open to the outside, and their whole area.
    open: f32,
    sides: f32,
    /// What lands where light comes in, already given back once (the
    /// first bounce): the cell, and the sky's, the sun's and the lamps'.
    landed: Vec<(usize, [Vec3; 3])>,
    /// Its openings into other rooms: its cell, the cell on the other
    /// side, and the opening.
    into: Vec<(usize, usize, Opening)>,
    /// What its walls reflect, summed over their area (in `reflected`
    /// too), and the sky's light through its openings to the outside that
    /// lands on its walls, before they give it back.
    walls_reflected: Vec3,
    walls_area: f32,
    sky_on_walls: f32,
}

impl Room {
    /// How much of a room it is: 1 closed but for its windows and doors,
    /// 0 open on much of its sides ([`OPEN_SIDES`]).
    fn closed(&self) -> f32 {
        let open_share = self.open / self.sides.max(1.0e-3);
        1.0 - smoothstep(OPEN_SIDES[0], OPEN_SIDES[1], open_share)
    }

    /// Its average albedo, openings counted as giving nothing back.
    fn albedo(&self) -> Vec3 {
        (self.reflected / self.area.max(1.0e-3)).min(Vec3::splat(ALBEDO[1]))
    }

    /// Its walls' average albedo (its own average if it has no walls).
    fn walls_albedo(&self) -> Vec3 {
        if self.walls_area <= 1.0e-3 {
            return self.albedo();
        }
        (self.walls_reflected / self.walls_area).min(Vec3::splat(ALBEDO[1]))
    }
}

impl RoomBounce {
    /// With `Lighting.RoomBounce` on (its default), the light bounced
    /// round the rooms round `list`'s camera, from `rooms` (the weather's
    /// cells, how many times they've changed, the grid's cell `(0, 0)` and
    /// side), what `list` draws and the lamps in it.
    pub(crate) fn light(
        &mut self,
        rooms: Option<RoomCells>,
        list: &DrawList,
        world: &World,
    ) -> Option<RoomLight> {
        let on = world
            .get(world.lighting())
            .and_then(|lighting| lighting.property("RoomBounce"))
            .and_then(Value::as_bool)
            .unwrap_or(true)
            && std::env::var_os("AXCENITY_NO_ROOM_BOUNCE").is_none();
        let Some((cells, _, origin, side)) = rooms.filter(|_| on) else {
            self.kept = None;
            return None;
        };
        self.frames = self.frames.wrapping_add(1);
        if let Some(kept) = &self.kept
            && !self.frames.is_multiple_of(EVERY)
            && kept.origin == origin
        {
            return Some(kept.last.clone());
        }
        let target = self.work_out(&cells, origin, side, list, world);
        let time = if list.time.is_finite() {
            list.time
        } else {
            0.0
        };
        let mut light = match self.kept.take() {
            Some(kept) if kept.side == side => {
                let (dx, dz) = (origin[0] - kept.origin[0], origin[1] - kept.origin[1]);
                let ease = 1.0 - (-(time - kept.time).clamp(0.0, 1.0) / EASE_SECONDS).exp();
                (0..side * side)
                    .map(|index| {
                        let (x, z) = ((index % side) as i32 + dx, (index / side) as i32 + dz);
                        let was = (x >= 0 && z >= 0 && x < side as i32 && z < side as i32)
                            .then(|| kept.light[(z * side as i32 + x) as usize]);
                        let now = target[index];
                        match was {
                            Some(was) => [0, 1, 2].map(|k| was[k].lerp(now[k], ease)),
                            None => now,
                        }
                    })
                    .collect()
            }
            _ => target,
        };
        // Nothing left of a light that's gone.
        for cell in &mut light {
            for part in cell.iter_mut() {
                if part.max_element() < 1.0e-5 {
                    *part = Vec3::ZERO;
                }
            }
        }
        let mut packed = Vec::with_capacity(3 * side * side);
        for (index, cell) in light.iter().enumerate() {
            let room = &cells[index];
            let lit = cell.iter().any(|part| part.max_element() > 0.0);
            let (floor, ceiling) = if room.is_room() && lit {
                (room.floor, room.ceiling)
            } else {
                (RoomLight::NO_ROOM, RoomLight::NO_ROOM)
            };
            packed.push(cell[0].extend(floor).to_array());
            packed.push(cell[1].extend(ceiling).to_array());
            packed.push(cell[2].extend(0.0).to_array());
        }
        if self.key == 0 {
            self.key = NEXT_KEY.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        self.version = self.version.wrapping_add(1);
        let version = self.version;
        let last = RoomLight {
            origin: [origin[0] as f32, origin[1] as f32],
            size: side as u32,
            cells: Arc::new(packed),
            key: self.key,
            version,
        };
        self.kept = Some(Kept {
            origin,
            side,
            light,
            time,
            last: last.clone(),
        });
        Some(last)
    }

    /// Each cell's light, not eased: the sky's, the sun's and the lamps'.
    fn work_out(
        &mut self,
        cells: &[RoomCell],
        origin: [i32; 2],
        side: usize,
        list: &DrawList,
        world: &World,
    ) -> Vec<[Vec3; 3]> {
        let count = cells.len().min(side * side);
        let world_cell = |index: usize| {
            [
                origin[0] + (index % side) as i32,
                origin[1] + (index / side) as i32,
            ]
        };
        // What each surface is drawn as, softened.
        let mut wanted = Vec::new();
        let mut want = |part: Option<InstanceId>, index: usize| {
            if let Some(part) = part {
                wanted.push(GroundCell {
                    cell: world_cell(index),
                    top: 0.0,
                    part,
                });
            }
        };
        for (index, cell) in cells.iter().enumerate().take(count) {
            if !cell.is_room() {
                continue;
            }
            want(cell.floor_part, index);
            want(cell.ceiling_part, index);
            for &(part, _) in &cell.walls {
                want(part, index);
            }
            for sun in &cell.sun {
                want(sun.on, sun.lands.unwrap_or(index));
            }
        }
        wanted.sort_by_key(|cell| (cell.part, cell.cell));
        wanted.dedup_by_key(|cell| (cell.part, cell.cell));
        let found = self.colours.albedos_of(&wanted, list, world);
        let albedos: FxHashMap<(InstanceId, [i32; 2]), Vec3> = wanted
            .iter()
            .zip(found)
            .filter_map(|(cell, albedo)| Some(((cell.part, cell.cell), soften(albedo?))))
            .collect();
        let albedo = |part: Option<InstanceId>, index: usize| {
            part.and_then(|part| albedos.get(&(part, world_cell(index))).copied())
                .unwrap_or(Vec3::splat(UNKNOWN_ALBEDO))
        };
        let ground = list
            .sky
            .world_ground
            .map_or(Vec3::splat(GROUND_ALBEDO), |albedo| {
                soften(Vec3::from(albedo))
            });
        let sun = world.get(world.lighting()).map_or(Vec3::Y, |lighting| {
            let [x, y, z] = axcenity_core::sun::lighting_sun(lighting);
            Vec3::new(x as f32, y as f32, z as f32)
        });
        let sun_high = sun.y.max(0.0);

        // The rooms: cells joined through the sides that go on into them.
        let mut room_of = vec![usize::MAX; count];
        let mut rooms: Vec<Room> = Vec::new();
        for start in 0..count {
            if !cells[start].is_room() || room_of[start] != usize::MAX {
                continue;
            }
            let id = rooms.len();
            let mut room = Room::default();
            let mut stack = vec![start];
            room_of[start] = id;
            while let Some(index) = stack.pop() {
                room.cells.push(index);
                for (w, (dx, dz)) in WAYS.iter().enumerate() {
                    let (x, z) = ((index % side) as i32 + dx, (index / side) as i32 + dz);
                    if x < 0 || z < 0 || x >= side as i32 || z >= side as i32 {
                        continue;
                    }
                    let next = (z * side as i32 + x) as usize;
                    let back = w ^ 1;
                    let joined = cells[index].inside & (1 << w) != 0
                        || cells[next].inside & (1 << back) != 0;
                    if joined && cells[next].is_room() && room_of[next] == usize::MAX {
                        room_of[next] = id;
                        stack.push(next);
                    }
                }
            }
            rooms.push(room);
        }
        join_open_rooms(cells, &mut room_of, &mut rooms);
        // What each room is made of, and the light that comes in.
        for room in &mut rooms {
            let room_cells = std::mem::take(&mut room.cells);
            for &index in &room_cells {
                let cell = &cells[index];
                let floor = albedo(cell.floor_part, index);
                let ceiling = albedo(cell.ceiling_part, index);
                room.area += 2.0;
                room.reflected += floor + ceiling;
                for &(part, area) in &cell.walls {
                    room.area += area;
                    room.sides += area;
                    let given = albedo(part, index) * area;
                    room.reflected += given;
                    room.walls_reflected += given;
                    room.walls_area += area;
                }
                for &(to, opening) in &cell.into {
                    if room_of.get(to) == room_of.get(index) {
                        // A gap inside the room, once joined.
                        continue;
                    }
                    room.area += opening.area;
                    room.sides += opening.area;
                    room.into.push((index, to, opening));
                }
                for opening in &cell.out {
                    room.area += opening.area;
                    room.sides += opening.area;
                    let_in(room, index, opening, floor, ceiling, ground, sun_high);
                }
            }
            room.cells = room_cells;
        }
        // An opening into what's no room (a window's or a door's own
        // cells under its lintel, a porch) opens to the outside past it.
        let open_rooms: Vec<bool> = rooms.iter().map(|room| room.closed() < 0.75).collect();
        for (r, room) in rooms.iter_mut().enumerate() {
            if open_rooms[r] {
                continue;
            }
            let into = std::mem::take(&mut room.into);
            for (index, to, opening) in into {
                if to < count && room_of[to] != usize::MAX && open_rooms[room_of[to]] {
                    let cell = &cells[index];
                    let floor = albedo(cell.floor_part, index);
                    let ceiling = albedo(cell.ceiling_part, index);
                    let_in(room, index, &opening, floor, ceiling, ground, sun_high);
                } else {
                    room.into.push((index, to, opening));
                }
            }
        }
        // The sun through the openings, given to the room it lands in. A
        // window is seen from the room's cells by it and from its own cells
        // under the lintel (an open strip of a "room"), so a room that
        // takes the sun through its own cells' openings takes none through
        // those strips' as well, or each beam would count twice.
        let mut own_sun = vec![false; rooms.len()];
        for pass in [false, true] {
            for index in 0..count {
                let r = room_of[index];
                if r == usize::MAX || open_rooms[r] != pass {
                    continue;
                }
                for sun_in in &cells[index].sun {
                    let at = sun_in
                        .lands
                        .filter(|&at| at < count && room_of[at] != usize::MAX)
                        .unwrap_or(index);
                    let to = room_of[at];
                    if open_rooms[to] || (pass && own_sun[to]) {
                        continue;
                    }
                    own_sun[to] |= !pass;
                    let given = albedo(sun_in.on, at) * sun_in.area;
                    rooms[to].landed.push((at, [Vec3::ZERO, given, Vec3::ZERO]));
                }
            }
        }
        if std::env::var_os("AXCENITY_ROOMS_DEBUG").is_some() {
            for room in &rooms {
                eprintln!(
                    "room of {} cells: area {:.0}, sides {:.0}, open {:.1}, into {}, albedo {:?}, closed {:.2}, landed {}",
                    room.cells.len(),
                    room.area,
                    room.sides,
                    room.open,
                    room.into.len(),
                    room.albedo(),
                    room.closed(),
                    room.landed.len()
                );
            }
        }
        // The lamps in each room, their light given back once by the
        // room's average albedo.
        for lamp in &list.lights {
            let x = lamp.position.x.floor() as i32 - origin[0];
            let z = lamp.position.z.floor() as i32 - origin[1];
            if x < 0 || z < 0 || x >= side as i32 || z >= side as i32 {
                continue;
            }
            let index = (z * side as i32 + x) as usize;
            let cell = &cells[index];
            if index >= count
                || !cell.is_room()
                || lamp.position.y < cell.floor - 0.2
                || lamp.position.y > cell.ceiling + LAMP_IN_CEILING
                || !(lamp.brightness > 0.0 && lamp.range > 0.0)
            {
                continue;
            }
            let room = &mut rooms[room_of[index]];
            let power = lamp_power(lamp, room, cells, side, origin);
            let given = room.albedo() * power;
            room.landed.push((index, [Vec3::ZERO, Vec3::ZERO, given]));
        }
        // What lands, bounced round each room, and passed on through the
        // openings between rooms a few times.
        // The sky's light on the walls, given back by them, spread evenly
        // (it lands across the room, mostly on the walls facing its
        // windows).
        let spread: Vec<Vec3> = rooms
            .iter()
            .map(|room| room.walls_albedo() * room.sky_on_walls)
            .collect();
        let base: Vec<[Vec3; 3]> = rooms
            .iter()
            .zip(&spread)
            .map(|(room, &spread)| {
                let landed = room.landed.iter().fold([Vec3::ZERO; 3], |sum, (_, light)| {
                    [0, 1, 2].map(|k| sum[k] + light[k])
                });
                [landed[0] + spread, landed[1], landed[2]]
            })
            .collect();
        let mut passed = vec![[Vec3::ZERO; 3]; rooms.len()];
        let mut passed_at: Vec<Vec<(usize, [Vec3; 3])>> = vec![Vec::new(); rooms.len()];
        for _ in 0..ROOM_TO_ROOM {
            let mean: Vec<[Vec3; 3]> = rooms
                .iter()
                .enumerate()
                .map(|(r, room)| {
                    let rho = room.albedo();
                    let keep = (Vec3::ONE - rho).max(Vec3::splat(0.05)) * room.area.max(1.0);
                    [0, 1, 2].map(|k| (base[r][k] + passed[r][k]) / keep)
                })
                .collect();
            passed = vec![[Vec3::ZERO; 3]; rooms.len()];
            passed_at = vec![Vec::new(); rooms.len()];
            for (r, room) in rooms.iter().enumerate() {
                for &(_, to, opening) in &room.into {
                    if to >= count || room_of[to] == usize::MAX || room_of[to] == r {
                        continue;
                    }
                    let s = room_of[to];
                    let floor = albedo(cells[to].floor_part, to);
                    let light = [0, 1, 2].map(|k| mean[r][k] * opening.area * floor);
                    passed_at[s].push((to, light));
                    for k in 0..3 {
                        passed[s][k] += light[k];
                    }
                }
            }
        }
        // Each cell's light: the first bounce, near where it landed, and the
        // rest even round the room.
        let mut light = vec![[Vec3::ZERO; 3]; side * side];
        for (r, room) in rooms.iter().enumerate() {
            let closed = room.closed();
            if closed <= 0.0 {
                continue;
            }
            let rho = room.albedo();
            let area = room.area.max(1.0);
            let rest = rho / (Vec3::ONE - rho).max(Vec3::splat(0.05));
            let total = [0, 1, 2].map(|k| base[r][k] + passed[r][k]);
            let even = [0, 1, 2].map(|k| total[k] * rest / area);
            // Where light lands, summed by cell.
            let mut by_cell: FxHashMap<usize, [Vec3; 3]> = FxHashMap::default();
            for (at, given) in room.landed.iter().chain(&passed_at[r]) {
                let sum = by_cell.entry(*at).or_insert([Vec3::ZERO; 3]);
                for k in 0..3 {
                    sum[k] += given[k];
                }
            }
            let near = near_shares(&room.cells, &by_cell, side);
            for (c, &index) in room.cells.iter().enumerate() {
                let (x, z) = ((index % side) as f32, (index / side) as f32);
                let edge = x.min(z).min((side - 1) as f32 - x.max(z));
                let fade = closed * smoothstep(0.0, EDGE_FADE, edge);
                let first = [near[c][0] + spread[r], near[c][1], near[c][2]];
                light[index] = [0, 1, 2].map(|k| (first[k] / area + even[k]) * fade * STRENGTH);
            }
        }
        light
    }
}

/// Joins each room that is mostly gaps (its walls under [`JOINS_AT`] of
/// its sides: a window's strip between sill and lintel, the top of a desk
/// or a bath; under [`RAISED_JOINS_AT`] for one whose floor stands over
/// that room's, the top of a sideboard against a wall) to the room it
/// opens into most, when the two together are still a closed room (a
/// porch's strips stay apart), and numbers the rooms again.
fn join_open_rooms(cells: &[RoomCell], room_of: &mut [usize], rooms: &mut Vec<Room>) {
    fn root(parent: &mut [usize], mut r: usize) -> usize {
        while parent[r] != r {
            parent[r] = parent[parent[r]];
            r = parent[r];
        }
        r
    }
    let count = rooms.len();
    let (mut sides, mut out, mut walls) = (
        vec![0.0f32; count],
        vec![0.0f32; count],
        vec![0.0f32; count],
    );
    // Each room's floor, the mean of its cells'.
    let mut floors = vec![(0.0f32, 0u32); count];
    // The area of the gaps from one room into another.
    let mut shared: FxHashMap<(usize, usize), f32> = FxHashMap::default();
    for (index, cell) in cells.iter().enumerate() {
        let r = room_of[index];
        if r == usize::MAX {
            continue;
        }
        if cell.floor.is_finite() {
            floors[r].0 += cell.floor;
            floors[r].1 += 1;
        }
        let wall_area = cell.walls.iter().map(|wall| wall.1).sum::<f32>();
        sides[r] += wall_area;
        walls[r] += wall_area;
        for opening in &cell.out {
            sides[r] += opening.area;
            out[r] += opening.area;
        }
        for &(to, opening) in &cell.into {
            // A gap between two of its own cells isn't one of its sides.
            let s = room_of.get(to).copied().unwrap_or(usize::MAX);
            if s == r {
                continue;
            }
            sides[r] += opening.area;
            if s != usize::MAX {
                *shared.entry((r, s)).or_default() += opening.area;
            }
        }
    }
    let mut most: Vec<Option<(usize, f32)>> = vec![None; count];
    for (&(r, s), &area) in &shared {
        if most[r].is_none_or(|(_, kept)| area > kept) {
            most[r] = Some((s, area));
        }
    }
    let mut parent: Vec<usize> = (0..count).collect();
    let mut joined = false;
    for r in 0..count {
        let Some((s, area)) = most[r] else {
            continue;
        };
        let floor = |r: usize| floors[r].0 / floors[r].1.max(1) as f32;
        let raised = floors[r].1 > 0 && floors[s].1 > 0 && floor(r) > floor(s) + RAISED_BY;
        let joins_at = if raised { RAISED_JOINS_AT } else { JOINS_AT };
        if walls[r] >= joins_at * sides[r] {
            continue;
        }
        let (a, b) = (root(&mut parent, r), root(&mut parent, s));
        if a == b {
            continue;
        }
        let back = shared.get(&(s, r)).copied().unwrap_or(0.0);
        let together = (sides[a] + sides[b] - area - back).max(1.0e-3);
        let open = out[a] + out[b];
        if open / together >= OPEN_SIDES[0] {
            continue;
        }
        parent[a] = b;
        sides[b] = together;
        out[b] = open;
        joined = true;
    }
    if !joined {
        return;
    }
    let mut renumber = vec![usize::MAX; count];
    let mut merged: Vec<Room> = Vec::new();
    for (r, room) in rooms.iter_mut().enumerate() {
        let top = root(&mut parent, r);
        if renumber[top] == usize::MAX {
            renumber[top] = merged.len();
            merged.push(Room::default());
        }
        merged[renumber[top]].cells.append(&mut room.cells);
    }
    for r in room_of.iter_mut().filter(|r| **r != usize::MAX) {
        *r = renumber[root(&mut parent, *r)];
    }
    *rooms = merged;
}

/// How far over a room's ceiling a lamp may stand and still light it: a
/// flush light's bulb sits at the ceiling's face, or a little into it.
const LAMP_IN_CEILING: f32 = 1.0;

/// The share of the sky's light through a window or a door that lands on
/// the floor inside; the rest, from the low sky, crosses the room to its
/// walls. For an even sky, light through an upright opening comes in with
/// its cosine twice over (to the opening and to its band of the sky), and
/// a third of it from under 15° up, which crosses a room 3 times deeper
/// than the opening stands over the floor; the walls to its sides catch
/// more as it spreads.
const SKY_ON_FLOOR: f32 = 0.5;

/// The light that comes into `room` at its cell `index` through `opening`
/// to the outside (`floor` and `ceiling` that cell's albedos, `ground` the
/// ground's outside, `sun_high` the sine of the sun's height): half the
/// sky and half the ground outside it, as open as the ground out there
/// is, the sky's landing on the floor inside and the ground's (going up)
/// on the ceiling. The sun's through it is its cell's `sun`.
fn let_in(
    room: &mut Room,
    index: usize,
    opening: &Opening,
    floor: Vec3,
    ceiling: Vec3,
    ground: Vec3,
    sun_high: f32,
) {
    room.open += opening.area;
    let half = 0.5 * opening.area * opening.open;
    room.landed.push((
        index,
        [floor * (half * SKY_ON_FLOOR), Vec3::ZERO, Vec3::ZERO],
    ));
    room.sky_on_walls += half * (1.0 - SKY_ON_FLOOR);
    room.landed.push((
        index,
        [
            ceiling * ground * half,
            ceiling * ground * (half * sun_high),
            Vec3::ZERO,
        ],
    ));
}

/// For each of `cells` (a room's), what lands round it (`landed`, by
/// cell), each spread as `1 / (1 + (d / NEAR)²)` round where it landed
/// and over the room as a whole as much as landed.
fn near_shares(
    cells: &[usize],
    landed: &FxHashMap<usize, [Vec3; 3]>,
    side: usize,
) -> Vec<[Vec3; 3]> {
    let place = |index: usize| ((index % side) as f32, (index / side) as f32);
    let mut near = vec![[Vec3::ZERO; 3]; cells.len()];
    let count = cells.len() as f32;
    for (&at, given) in landed {
        let (ax, az) = place(at);
        let weights: Vec<f32> = cells
            .iter()
            .map(|&index| {
                let (x, z) = place(index);
                1.0 / (1.0 + ((x - ax).powi(2) + (z - az).powi(2)) / (NEAR * NEAR))
            })
            .collect();
        let sum: f32 = weights.iter().sum();
        if sum <= 0.0 {
            continue;
        }
        for (c, weight) in weights.iter().enumerate() {
            let share = weight * count / sum;
            for k in 0..3 {
                near[c][k] += given[k] * share;
            }
        }
    }
    near
}

/// What `lamp` gives the surfaces of `room` it stands in (its light's
/// power, in the renderer's units: its intensity times the solid angle it
/// shines into, its range fading it as the renderer's `lamp_reach` does,
/// over points round the room).
fn lamp_power(
    lamp: &axcenity_render::Light,
    room: &Room,
    cells: &[RoomCell],
    side: usize,
    origin: [i32; 2],
) -> Vec3 {
    let color = Vec3::from(lamp.color.map(linear)) * lamp.brightness * LIGHT_SCALE;
    let solid = match (lamp.cone, lamp.rect) {
        (Some(cone), _) => {
            let half = (cone.angle_degrees.clamp(1.0, 179.0) * 0.5).to_radians();
            std::f32::consts::TAU * (1.0 - half.cos())
        }
        (None, Some(_)) => std::f32::consts::PI,
        (None, None) => 2.0 * std::f32::consts::TAU,
    };
    // The range's fade, as lit surfaces round the room take it.
    let step = room.cells.len().div_ceil(LAMP_REACH_SAMPLES).max(1);
    let (mut sum, mut taken) = (0.0, 0.0);
    for &index in room.cells.iter().step_by(step) {
        let cell = &cells[index];
        let at = Vec3::new(
            (origin[0] + (index % side) as i32) as f32 + 0.5,
            0.5 * (cell.floor + cell.ceiling),
            (origin[1] + (index / side) as i32) as f32 + 0.5,
        );
        let d = at.distance(lamp.position);
        let edge = (1.0 - (d / lamp.range).powi(4)).clamp(0.0, 1.0);
        sum += edge * edge;
        taken += 1.0;
    }
    color * solid * (sum / f32::max(taken, 1.0))
}

/// Turns a light's brightness into the renderer's units (its
/// `LIGHT_SCALE`: a brightness of 1 is a modest lamp).
const LIGHT_SCALE: f32 = 20.0;

/// `albedo` with [`COLOR_KEEP`] of its colour, the rest the grey of the
/// same brightness, within [`ALBEDO`].
fn soften(albedo: Vec3) -> Vec3 {
    let grey = Vec3::splat(albedo.dot(Vec3::new(0.2126, 0.7152, 0.0722)));
    grey.lerp(albedo, COLOR_KEEP)
        .clamp(Vec3::splat(ALBEDO[0]), Vec3::splat(ALBEDO[1]))
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// An sRGB channel in linear light.
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opening(area: f32) -> Opening {
        Opening {
            way: 0,
            y: 0.0,
            area,
            open: 0.0,
        }
    }

    /// A room of ten cells on `floor` 1 with a window, and a strip of five
    /// cells along its back wall on `strip_floor`: each strip cell's back
    /// against the wall, its front open into the room, and the strip's two
    /// ends against the side walls, so its walls are 60% of its sides.
    /// Whether the strip ends up in the room's room.
    fn strip_joins(strip_floor: f32) -> bool {
        let mut cells = vec![RoomCell::default(); 15];
        for (index, cell) in cells.iter_mut().enumerate().take(10) {
            cell.floor = 1.0;
            cell.walls.push((None, 8.0));
            if index == 0 {
                cell.out.push(opening(4.0));
            }
        }
        for (index, cell) in cells.iter_mut().enumerate().skip(10) {
            cell.floor = strip_floor;
            cell.walls.push((None, 6.0));
            if index == 10 || index == 14 {
                cell.walls.push((None, 6.0));
            }
            cell.into.push((index - 10, opening(4.0)));
        }
        let mut room_of: Vec<usize> = (0..15).map(|i| usize::from(i >= 10)).collect();
        let mut rooms = vec![
            Room {
                cells: (0..10).collect(),
                ..Room::default()
            },
            Room {
                cells: (10..15).collect(),
                ..Room::default()
            },
        ];
        join_open_rooms(&cells, &mut room_of, &mut rooms);
        room_of[12] == room_of[0]
    }

    /// The top of a sideboard along a kitchen wall (furnished house,
    /// 2026-12-30): its floor 2.3 over the room's and its walls just over
    /// half its sides, it was a room apart with no light, and the wall
    /// over it, reading its light, drew black. Raised, it joins the room;
    /// an alcove as walled on the room's own floor stays apart.
    #[test]
    fn the_top_of_what_stands_against_a_wall_joins_the_room_round_it() {
        assert!(strip_joins(3.3), "a sideboard's top stays a room apart");
        assert!(!strip_joins(1.0), "an alcove on the room's floor joined it");
    }
}
