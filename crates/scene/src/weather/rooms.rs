//! The rooms round the camera, for the daylight that comes in through
//! their windows and doors and the lamplight inside, bounced round them
//! (`Lighting.RoomBounce`). This finds what each room is made of, from the
//! sky grid's overhangs (`roof_drift`): for each overhang's cell its
//! floor and ceiling, which of its sides go on into the same room, and up
//! each side that doesn't, a column of [`PATCH`]-tall patches, each a wall
//! (and the part it is), an opening to the outside (and how open the
//! ground out there is), or an opening into the next room; and where the
//! sun comes in through each opening and what it lands on. How bright and
//! what colour that makes each room is worked out as each frame is drawn
//! (`room_light`), from what its floors, walls and ceilings are drawn as.
//!
//! Until 2026-12-29 nothing carried that light with ray traced GI off: a
//! white room with a window read about 12 of 255 in the sun, where about
//! 60 is right (the light that comes in, bounced round walls of its
//! reflectance, `E = Φρ / (A(1 − ρ))`), so every room with ray traced GI
//! off was nearly black but for the patch of sky its floor saw.

use axcenity_core::{InstanceId, Vector3};
use axcenity_render::glam::Vec3;
use rustc_hash::FxHashMap;

use super::SeeThrough;
use super::roof_drift::{LINK_WAYS, RAYS_FROM, RoofDrift, light_passes};
use crate::particles::{SurfaceHit, Surfaces};

/// The ways round a cell, as its sides are kept (`RoomCell::inside`): +X,
/// -X, +Z, -Z, so a side's opposite is its index with the lowest bit
/// flipped.
pub(crate) const WAYS: [(i32, i32); 4] = LINK_WAYS;

/// How tall each patch up a room's side is (units): the sides are looked
/// across by a level ray through the middle of each.
const PATCH: f32 = 0.8;
/// The most patches up a side: a hall this many [`PATCH`]es tall is
/// looked across as far up as that.
const MOST_PATCHES: usize = 8;
/// How many cells' sides are looked across in an update, those nearest
/// the camera first (each up to 2 rays and 2 a patch on each side that
/// isn't the room's).
const CELLS_AN_UPDATE: usize = 32;
/// How many openings the sun is looked for through in an update (2 rays
/// each).
const SUN_AN_UPDATE: usize = 192;
/// The sun has moved, for where it comes in, once its way has turned this
/// far (the cosine of 1.5°, six minutes of the clock).
const SUN_TURNED: f32 = 0.99966;
/// How far a ray to the sun goes, and how far into the room the sun's
/// light is followed to what it lands on (units).
const SUN_RAY: f32 = 512.0;
const LANDS_WITHIN: f32 = 64.0;
/// How many cells on past a side the ground's openness is looked for.
const OPEN_REACH: i32 = 4;
/// Two overhangs side by side are the same room when their floors are
/// within this of each other (units): a floor plan room's floor stands a
/// unit over the ground, and the cells along its walls, whose middles
/// are past the floor's edge, find the ground under it.
const SAME_FLOOR: f32 = 1.25;
/// A gap across a side opens into the room past it when that room's floor
/// is within this of this one's (units): a step, or what stands in a room
/// (a bath's, a vanity's or a bed's top, which the field takes for a floor
/// of its own, a room of a cell or two) and the room round it. Until
/// 2026-12-30 it was 1.5, and in a furnished house a bath and a vanity
/// were sealed rooms of their own, black beside the sunlit window.
const STEP_INTO: f32 = 4.0;
/// Past an opening that leads to no room, the ground at most this open for
/// a few cells on ([`OPEN_REACH`]) is all under the roof: no way out.
/// Until 2026-12-30 such a gap (over a wardrobe in a furnished house's
/// bathroom, office and laundry) counted as open to the outside, and those
/// rooms, read as more than half open, took no bounce.
const INDOORS: f32 = 0.05;

/// An opening in a room's side to the outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Opening {
    /// The way it faces out ([`LINK_WAYS`] order).
    pub way: u8,
    /// Its middle's height (world Y) and its area.
    pub y: f32,
    pub area: f32,
    /// How much of the sky the ground outside it takes: 1 in the open, a
    /// porch's share under a porch (`RoofDrift::ground_open`).
    pub open: f32,
}

/// Sunlight that comes in through an opening of a room's cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SunIn {
    /// The opening's area times the cosine of the sun's angle off the way
    /// it faces: what it lets in of the sun's light (its irradiance square
    /// to the sun) in units of area.
    pub area: f32,
    /// The cell it lands in (this grid's index) and what it lands on.
    pub lands: Option<usize>,
    pub on: Option<InstanceId>,
}

/// The rooms round the camera as the weather hands them on: each sky
/// grid cell, how many times they've changed, and the grid's cell `(0, 0)`
/// and side.
pub(crate) type RoomCells = (std::sync::Arc<Vec<RoomCell>>, u64, [i32; 2], usize);

/// What a room's cell is made of. A cell that isn't a room's (open
/// ground, a wall, what isn't known yet) has no floor.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RoomCell {
    /// Its floor's and ceiling's heights (world Y) and the parts they are;
    /// NaN for a cell that isn't a room's.
    pub floor: f32,
    pub ceiling: f32,
    pub floor_part: Option<InstanceId>,
    pub ceiling_part: Option<InstanceId>,
    /// Which of its sides go on into the same room ([`LINK_WAYS`] bits).
    pub inside: u8,
    /// Its walls' patches, each the part it is (if known) and its area.
    pub walls: Vec<(Option<InstanceId>, f32)>,
    /// Its openings to the outside.
    pub out: Vec<Opening>,
    /// Its openings into other rooms' cells: each that cell, and the
    /// opening as an [`Opening`] (its `open` how open the ground is a few
    /// cells on past it, for when that other room is no room but a
    /// window's or a door's own cells, open to the outside).
    pub into: Vec<(usize, Opening)>,
    /// The sun that comes in through its openings, and the way the sun
    /// was when it was looked for.
    pub sun: Vec<SunIn>,
    pub sun_from: Vec3,
}

impl Default for RoomCell {
    fn default() -> Self {
        Self {
            floor: f32::NAN,
            ceiling: f32::NAN,
            floor_part: None,
            ceiling_part: None,
            inside: 0,
            walls: Vec::new(),
            out: Vec::new(),
            into: Vec::new(),
            sun: Vec::new(),
            sun_from: Vec3::ZERO,
        }
    }
}

impl RoomCell {
    /// Whether it's a room's cell.
    pub(crate) fn is_room(&self) -> bool {
        !self.floor.is_nan()
    }
}

/// The rooms round the camera, as the sky grid's cells: what's known of
/// each.
#[derive(Debug)]
pub(super) struct Rooms {
    cells: std::sync::Arc<Vec<RoomCell>>,
    /// What each cell was worked out from (`RoofDrift::looks` and whether
    /// its links were known), so it's worked out again once that changes.
    from: Vec<(u32, bool)>,
    /// The cells still to look across.
    stale: Vec<bool>,
    /// The cells, those nearest the grid's middle (the camera) first.
    nearest: Vec<u32>,
    /// The next cell to look for the sun through, round them all.
    sun_turn: usize,
    /// How many times what's known has changed.
    version: u64,
}

impl Rooms {
    pub(super) fn new(count: usize) -> Self {
        let side = count.isqrt().max(1);
        let middle = (side as f32 - 1.0) * 0.5;
        let mut nearest: Vec<u32> = (0..count as u32).collect();
        nearest.sort_by_key(|&index| {
            let (x, z) = (
                (index as usize % side) as f32,
                (index as usize / side) as f32,
            );
            ((x - middle).powi(2) + (z - middle).powi(2)) as u32
        });
        Self {
            cells: std::sync::Arc::new(vec![RoomCell::default(); count]),
            from: vec![(u32::MAX, false); count],
            stale: vec![true; count],
            nearest,
            sun_turn: 0,
            version: 0,
        }
    }

    /// Each cell, and how many times they've changed.
    pub(crate) fn cells(&self) -> (std::sync::Arc<Vec<RoomCell>>, u64) {
        (self.cells.clone(), self.version)
    }

    /// Moved with the grid: cell `(x, z)` of the new one was `(x + dx, z +
    /// dz)` of the old (`side` a side); cells new to the grid are unknown.
    /// The cells an opening leads into or the sun lands in are moved too.
    pub(super) fn shift(&mut self, dx: i32, dz: i32, side: usize) {
        let moved = |index: usize| {
            let (x, z) = ((index % side) as i32 - dx, (index / side) as i32 - dz);
            (x >= 0 && z >= 0 && x < side as i32 && z < side as i32)
                .then(|| (z * side as i32 + x) as usize)
        };
        let mut cells = vec![RoomCell::default(); side * side];
        let mut from = vec![(u32::MAX, false); side * side];
        let mut stale = vec![true; side * side];
        for z in 0..side as i32 {
            for x in 0..side as i32 {
                let (ox, oz) = (x + dx, z + dz);
                if ox < 0 || oz < 0 || ox >= side as i32 || oz >= side as i32 {
                    continue;
                }
                let (new, old) = (
                    (z * side as i32 + x) as usize,
                    (oz * side as i32 + ox) as usize,
                );
                let mut cell = self.cells[old].clone();
                cell.into.retain_mut(|(to, _)| match moved(*to) {
                    Some(at) => {
                        *to = at;
                        true
                    }
                    None => false,
                });
                for sun in &mut cell.sun {
                    sun.lands = sun.lands.and_then(moved);
                }
                cells[new] = cell;
                from[new] = self.from[old];
                stale[new] = self.stale[old];
            }
        }
        // A cell on the old edge had no neighbour past it: looked at again.
        for (index, stale) in stale.iter_mut().enumerate() {
            let (x, z) = ((index % side) as i32 + dx, (index / side) as i32 + dz);
            let edge = x.min(z).min(side as i32 - 1 - x.max(z));
            if edge < 2 {
                *stale = true;
            }
        }
        self.cells = std::sync::Arc::new(cells);
        self.from = from;
        self.stale = stale;
        self.version = self.version.wrapping_add(1);
    }

    /// Looks across the sides of up to [`CELLS_AN_UPDATE`] room cells whose
    /// overhang `drift` has looked under again since (the grid's `roof_y`,
    /// `side` a side, its cell `(0, 0)` at world `origin`), and for the sun
    /// (toward `sun`) through up to [`SUN_AN_UPDATE`] of their openings,
    /// the sky's light going on through what `see_through` lets by.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn update(
        &mut self,
        surfaces: &mut Surfaces,
        drift: &RoofDrift,
        roof_y: &[f32],
        side: usize,
        origin: [i32; 2],
        sun: Vec3,
        see_through: SeeThrough,
    ) {
        let count = self.from.len().min(roof_y.len());
        let neighbour = |index: usize, (dx, dz): (i32, i32), cells: i32| {
            let (x, z) = (
                (index % side) as i32 + dx * cells,
                (index / side) as i32 + dz * cells,
            );
            (x >= 0 && z >= 0 && x < side as i32 && z < side as i32)
                .then(|| (z * side as i32 + x) as usize)
        };
        // What the overhangs were worked out from: a cell looked under
        // again is looked across again, and so are those round it, whose
        // sides it's at the end of.
        for index in 0..count {
            let now = (drift.looks(index), drift.links_known(index));
            if self.from[index] != now {
                self.from[index] = now;
                self.stale[index] = true;
                for way in LINK_WAYS {
                    for cells in [1, 2] {
                        if let Some(next) = neighbour(index, way, cells) {
                            self.stale[next] = true;
                        }
                    }
                }
            }
        }
        let mut look = Vec::new();
        let mut changed = false;
        for at in 0..self.nearest.len() {
            let index = self.nearest[at] as usize;
            if index >= count || !self.stale[index] {
                continue;
            }
            match drift.overhang_floor(index) {
                // Once its links are known: they say which sides are the
                // room's.
                Some(floor) if drift.links_known(index) => {
                    if look.len() < CELLS_AN_UPDATE {
                        look.push((index, floor));
                    }
                }
                Some(_) => {}
                None => {
                    self.stale[index] = false;
                    if self.cells[index].is_room() {
                        std::sync::Arc::make_mut(&mut self.cells)[index] = RoomCell::default();
                        changed = true;
                    }
                }
            }
        }
        let at = |index: usize, height: f32| {
            Vec3::new(
                (origin[0] + (index % side) as i32) as f32 + 0.5 + RAYS_FROM.x,
                height,
                (origin[1] + (index / side) as i32) as f32 + 0.5 + RAYS_FROM.z,
            )
        };
        let ray = |from: Vec3, to: Vec3| {
            (
                Vector3::new(from.x, from.y, from.z),
                Vector3::new(to.x, to.y, to.z),
            )
        };
        if !look.is_empty() {
            // The floor and the ceiling over it, and what they are.
            let mut rays = Vec::with_capacity(2 * look.len());
            for &(index, floor) in &look {
                let middle = at(index, floor);
                rays.push(ray(middle + Vec3::Y * 0.25, middle - Vec3::Y * 0.25));
                rays.push(ray(
                    middle + Vec3::Y * 0.1,
                    Vec3::new(middle.x, roof_y[index] + 0.5, middle.z),
                ));
            }
            let hits = surfaces(None, &rays);
            let mut found: Vec<RoomCell> = look
                .iter()
                .enumerate()
                .map(|(i, &(index, floor))| {
                    let ceiling = hits[2 * i + 1]
                        .as_ref()
                        .map_or(roof_y[index], |hit| hit.position.y);
                    RoomCell {
                        floor,
                        ceiling: ceiling.max(floor + 0.3),
                        floor_part: hits[2 * i].as_ref().and_then(|hit| hit.part),
                        ceiling_part: hits[2 * i + 1].as_ref().and_then(|hit| hit.part),
                        ..RoomCell::default()
                    }
                })
                .collect();
            // Each side: the same room's, or a column of patches across it.
            struct Patch {
                cell: usize,
                way: usize,
                next: Option<usize>,
                far: Option<usize>,
                y: f32,
                area: f32,
            }
            let mut patches = Vec::new();
            let looked: FxHashMap<usize, usize> = look
                .iter()
                .enumerate()
                .map(|(i, &(index, _))| (index, i))
                .collect();
            for (i, &(index, floor)) in look.iter().enumerate() {
                // Its sides are looked across as high as the room's ceiling
                // round it: under a window's sill, a desk or a shelf the
                // cell's own ceiling is what stands there, and the window
                // over it was never looked across.
                let ceiling = (0..9)
                    .filter_map(|k| neighbour(index, (k % 3 - 1, k / 3 - 1), 1))
                    .map(|cell| match looked.get(&cell) {
                        Some(&j) => &found[j],
                        None => &self.cells[cell],
                    })
                    .filter(|cell| (cell.floor - floor).abs() < SAME_FLOOR)
                    .fold(found[i].ceiling, |high, cell| high.max(cell.ceiling));
                for (w, &way) in LINK_WAYS.iter().enumerate() {
                    let next = neighbour(index, way, 1);
                    let same = next.is_some_and(|next| {
                        drift.linked(index, w)
                            && drift
                                .overhang_floor(next)
                                .is_some_and(|other| (other - floor).abs() < SAME_FLOOR)
                    });
                    if same {
                        found[i].inside |= 1 << w;
                        continue;
                    }
                    let far = neighbour(index, way, 2).or(next);
                    for k in 0..MOST_PATCHES {
                        let low = floor + PATCH * k as f32;
                        let high = (low + PATCH).min(ceiling);
                        if high - low < 0.05 {
                            break;
                        }
                        patches.push(Patch {
                            cell: i,
                            way: w,
                            next,
                            far,
                            y: 0.5 * (low + high),
                            area: high - low,
                        });
                    }
                }
            }
            // Across each patch to the cell past the next (through a wall a
            // unit thick to what's beyond), and back: as the links are
            // cast, since a cell's middle can sit on a wall's face.
            let across: Vec<(Vector3, Vector3)> = patches
                .iter()
                .map(|patch| {
                    let index = look[patch.cell].0;
                    let to = patch.far.unwrap_or(index);
                    ray(at(index, patch.y), at(to, patch.y))
                })
                .collect();
            let met = surfaces(None, &across);
            let forth = light_passes(surfaces, see_through, &across, Some(met.as_slice()));
            let back: Vec<(Vector3, Vector3)> = across.iter().map(|&(a, b)| (b, a)).collect();
            let back = light_passes(surfaces, see_through, &back, None);
            for (p, patch) in patches.iter().enumerate() {
                let floor = look[patch.cell].1;
                let room = |cell: usize| {
                    drift
                        .overhang_floor(cell)
                        .is_some_and(|other| (other - floor).abs() < STEP_INTO)
                };
                let clear = patch.far.is_some() && forth[p] && back[p];
                let index = look[patch.cell].0;
                // How open the ground is a few cells on: past a window's
                // or a door's own cells (under its lintel) to what's
                // outside it.
                let open = (1..=OPEN_REACH)
                    .filter_map(|cells| neighbour(index, LINK_WAYS[patch.way], cells))
                    .map(|cell| drift.ground_open(cell))
                    .fold(0.0, f32::max);
                let opening = Opening {
                    way: patch.way as u8,
                    y: patch.y,
                    area: patch.area,
                    open,
                };
                let cell = &mut found[patch.cell];
                let into_room = patch.next.filter(|&next| room(next)).or(patch
                    .far
                    .filter(|&far| room(far) && Some(far) != patch.next));
                if !clear || (into_room.is_none() && open < INDOORS) {
                    // A wall; or a gap over what stands in the room (a
                    // wardrobe's or a shelf's top, which the field takes for
                    // another floor) or into a stairwell, with only roofed
                    // ground past it: no way out, its light kept in.
                    let part = met[p].as_ref().and_then(|hit: &SurfaceHit| hit.part);
                    cell.walls.push((part, patch.area));
                } else if let Some(next) = patch.next.filter(|&next| room(next)) {
                    cell.into.push((next, opening));
                } else if let Some(far) = patch
                    .far
                    .filter(|&far| room(far) && Some(far) != patch.next)
                {
                    cell.into.push((far, opening));
                } else {
                    cell.out.push(opening);
                }
            }
            let cells = std::sync::Arc::make_mut(&mut self.cells);
            for (&(index, _), cell) in look.iter().zip(found) {
                cells[index] = cell;
                self.stale[index] = false;
            }
            changed = true;
        }
        // The sun through the openings, a few an update, round them all;
        // the way it came then is kept with each cell.
        let sun = sun.normalize_or_zero();
        let mut asked = Vec::new();
        let mut budget = SUN_AN_UPDATE;
        for _ in 0..count {
            if budget == 0 {
                break;
            }
            let index = self.sun_turn % count;
            self.sun_turn = (self.sun_turn + 1) % count.max(1);
            let cell = &self.cells[index];
            if !cell.is_room() || cell.sun_from.dot(sun) >= SUN_TURNED {
                continue;
            }
            let facing = cell
                .out
                .iter()
                .chain(cell.into.iter().map(|(_, opening)| opening))
                .filter(|opening| {
                    let (dx, dz) = LINK_WAYS[opening.way as usize];
                    sun.y > 0.0 && Vec3::new(dx as f32, 0.0, dz as f32).dot(sun) > 0.0
                });
            let openings: Vec<Opening> = facing.copied().collect();
            budget = budget.saturating_sub(openings.len().max(1));
            asked.push((index, openings));
        }
        if !asked.is_empty() {
            let mut rays = Vec::new();
            for (index, openings) in &asked {
                for opening in openings {
                    let from = at(*index, opening.y);
                    rays.push(ray(from, from + sun * SUN_RAY));
                }
            }
            let lit = light_passes(surfaces, see_through, &rays, None);
            let lands: Vec<(Vector3, Vector3)> = rays
                .iter()
                .map(|&(from, _)| {
                    let from = Vec3::new(from.x, from.y, from.z);
                    ray(from, from - sun * LANDS_WITHIN)
                })
                .collect();
            let landed = surfaces(None, &lands);
            let cells = std::sync::Arc::make_mut(&mut self.cells);
            let mut r = 0;
            for (index, openings) in asked {
                let mut sunlit = Vec::new();
                for opening in &openings {
                    let (dx, dz) = LINK_WAYS[opening.way as usize];
                    let facing = Vec3::new(dx as f32, 0.0, dz as f32).dot(sun);
                    if lit[r] {
                        let hit = landed[r].as_ref();
                        let lands = hit.and_then(|hit| {
                            let x = hit.position.x.floor() as i32 - origin[0];
                            let z = hit.position.z.floor() as i32 - origin[1];
                            (x >= 0 && z >= 0 && x < side as i32 && z < side as i32)
                                .then(|| (z * side as i32 + x) as usize)
                        });
                        sunlit.push(SunIn {
                            area: opening.area * facing,
                            lands,
                            on: hit.and_then(|hit| hit.part),
                        });
                    }
                    r += 1;
                }
                cells[index].sun = sunlit;
                cells[index].sun_from = sun;
            }
            changed = true;
        }
        if changed {
            self.version = self.version.wrapping_add(1);
        }
    }
}
