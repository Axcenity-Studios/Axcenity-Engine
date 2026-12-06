//! What's under a roof's edge (Paul's Overgrown Street audit, 2026-12-06:
//! a porch's snow stopped dead in a staircase along the roof's edge, and
//! the ground by a wall stayed bare). The sky-visibility grid says only
//! what's highest over each 1-unit cell, so the field had a cell under a
//! roof wholly sheltered and the next wholly open, and a wall's own cell,
//! sheltered from its top down, was blended into the open ground beside it.
//!
//! Two more things are found for each cell whose top stands well over the
//! ground round it (a roof, a porch's eave, a wall, a post):
//!
//! - **Solid** cells: what's on top stands on the floor, with no room under
//!   it (a wall, a post). The shaders leave a solid cell out when they blend
//!   the cells round a point, so the snow lies right up to a wall's foot.
//! - **Drift** under an overhang: snow doesn't fall straight down. Rays go
//!   up from the floor under the overhang, slanting each of [`WAYS`] ways
//!   round by each of [`SLANTS`]; the share of the snow that comes from
//!   where they reach the sky lies on that floor. A porch's snow thins in
//!   from its roof's edge, further the higher the roof, and nothing reaches
//!   into a room past its walls.
//!
//! Both ride in the field's channel 3 over the bank, the hollow and the
//! tread, in [`SHELTER_STEP`]s (lighting.wgsl's `weather_cell_drift` and
//! `weather_cell_solid`).

use axcenity_render::glam::Vec3;

use super::{OPEN_SKY_Y, SHELTER_LOW};
use crate::particles::Surfaces;
use axcenity_core::Vector3;

/// A field cell's channel 3 carries its shelter code (0 to [`SOLID`]) in
/// these: over the bank (`pack_ground`, under 2^14) and the tread (63 ways
/// in 16384s, under 2^20), and inside an `f32`'s whole numbers (2^24).
pub(super) const SHELTER_STEP: f32 = 1_048_576.0;
/// The code of a solid cell; codes under it are drift in [`DRIFT_LEVELS`]ths.
pub(super) const SOLID: u8 = 15;
pub(super) const DRIFT_LEVELS: f32 = 14.0;
/// How many cells round a cell are searched for the ground it stands over:
/// only a cell whose top stands [`SHELTER_LOW`]'s least over the lowest
/// within this reach is looked under. The middle of a wide roof isn't, and
/// no drift reaches there.
const DRIFT_REACH: i32 = 6;
/// The most cells looked under in one update (each takes 2 rays, and an
/// overhang `WAYS × SLANTS` more).
const CELLS_AN_UPDATE: usize = 12;
/// The ways round the rays slant, and how far from straight up (degrees)
/// with how much of the falling snow comes from there: most falls nearly
/// straight, some slants in the wind.
const WAYS: usize = 8;
const SLANTS: [(f32, f32); 3] = [(15.0, 0.5), (30.0, 0.3), (45.0, 0.2)];
/// How far up a drift ray goes (units): past that, it's the sky.
const DRIFT_RAY_LENGTH: f32 = 64.0;
/// What counts as room under a thing's top: the floor at least this far
/// under it (units), else it's solid.
const ROOM_UNDER: f32 = 0.3;

/// Each cell's shelter code round the camera, and whether it's known.
#[derive(Debug)]
pub(super) struct Shelter {
    code: Vec<u8>,
    known: Vec<bool>,
}

impl Shelter {
    pub(super) fn new(count: usize) -> Self {
        Self {
            code: vec![0; count],
            known: vec![false; count],
        }
    }

    /// Each cell's code, 0 to [`SOLID`].
    pub(super) fn codes(&self) -> &[u8] {
        &self.code
    }

    /// The share of the snow that reaches the floor under cell `index`'s
    /// top, 0 to 1 (0 for a solid cell).
    pub(super) fn drift(&self, index: usize) -> f32 {
        drift_of(self.code[index])
    }

    /// Moved with the grid: cell `(x, z)` of the new one was `(x + dx, z +
    /// dz)` of the old (`side` a side); cells new to the grid are unknown.
    pub(super) fn shift(&mut self, dx: i32, dz: i32, side: usize) {
        let mut code = vec![0; side * side];
        let mut known = vec![false; side * side];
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
                code[new] = self.code[old];
                known[new] = self.known[old];
            }
        }
        // A cell near the old edge was looked at without what's past it.
        for z in 0..side as i32 {
            for x in 0..side as i32 {
                let (ox, oz) = (x + dx, z + dz);
                let edge = ox.min(oz).min(side as i32 - 1 - ox.max(oz));
                if edge < DRIFT_REACH {
                    known[(z * side as i32 + x) as usize] = false;
                }
            }
        }
        self.code = code;
        self.known = known;
    }

    /// Cell `index`'s top changed: it and the cells round it are looked at
    /// again.
    pub(super) fn changed(&mut self, index: usize, side: usize) {
        let (x, z) = ((index % side) as i32, (index / side) as i32);
        for dz in -DRIFT_REACH..=DRIFT_REACH {
            for dx in -DRIFT_REACH..=DRIFT_REACH {
                let (nx, nz) = (x + dx, z + dz);
                if nx >= 0 && nz >= 0 && nx < side as i32 && nz < side as i32 {
                    self.known[(nz * side as i32 + nx) as usize] = false;
                }
            }
        }
    }

    /// Looks under up to [`CELLS_AN_UPDATE`] cells not yet known whose top
    /// stands well over the ground round them (`roof_y`, `side` a side, its
    /// cell `(0, 0)` at world `origin`, from `bottom_y` up). Call once every
    /// cell's top is known.
    pub(super) fn update(
        &mut self,
        surfaces: &mut Surfaces,
        roof_y: &[f32],
        side: usize,
        origin: [i32; 2],
        bottom_y: f32,
    ) {
        let mut look = Vec::new();
        for index in 0..roof_y.len() {
            if self.known[index] {
                continue;
            }
            if !stands_over_ground(roof_y, side, index) {
                self.code[index] = 0;
                self.known[index] = true;
                continue;
            }
            look.push(index);
            if look.len() >= CELLS_AN_UPDATE {
                break;
            }
        }
        if look.is_empty() {
            return;
        }
        let middle = |index: usize| {
            Vec3::new(
                (origin[0] + (index % side) as i32) as f32 + 0.5,
                0.0,
                (origin[1] + (index / side) as i32) as f32 + 0.5,
            )
        };
        // Down from just under the top to the floor under it (a ray that
        // starts inside the top passes out of it).
        let down: Vec<(Vector3, Vector3)> = look
            .iter()
            .map(|&index| {
                let at = middle(index);
                (
                    Vector3::new(at.x, roof_y[index] - 0.05, at.z),
                    Vector3::new(at.x, bottom_y, at.z),
                )
            })
            .collect();
        let floors: Vec<Option<f32>> = surfaces(None, &down)
            .into_iter()
            .map(|hit| hit.map(|hit| hit.position.y))
            .collect();
        // Up from just over the floor: an overhang's underside is met on
        // the way; inside a wall, the ray starts in it and passes out of
        // its top, meeting nothing.
        let mut rooms = Vec::new();
        let mut up = Vec::new();
        for (&index, floor) in look.iter().zip(&floors) {
            match floor {
                Some(floor) if roof_y[index] - floor > ROOM_UNDER => {
                    let at = middle(index);
                    rooms.push((index, *floor));
                    up.push((
                        Vector3::new(at.x, floor + 0.05, at.z),
                        Vector3::new(at.x, roof_y[index] - 0.1, at.z),
                    ));
                }
                Some(_) => self.code[index] = SOLID,
                None => self.code[index] = 0,
            }
            self.known[index] = true;
        }
        let under: Vec<bool> = surfaces(None, &up).iter().map(Option::is_some).collect();
        let mut overhangs = Vec::new();
        for ((index, floor), under) in rooms.into_iter().zip(under) {
            if under {
                overhangs.push((index, floor));
            } else {
                self.code[index] = SOLID;
            }
        }
        if overhangs.is_empty() {
            return;
        }
        // Slanting up from each overhang's floor to the sky.
        let ways = slants();
        let rays: Vec<(Vector3, Vector3)> = overhangs
            .iter()
            .flat_map(|&(index, floor)| {
                let from = middle(index) + Vec3::Y * (floor + 0.1);
                ways.iter().map(move |&(way, _)| {
                    let to = from + way * DRIFT_RAY_LENGTH;
                    (
                        Vector3::new(from.x, from.y, from.z),
                        Vector3::new(to.x, to.y, to.z),
                    )
                })
            })
            .collect();
        let hits = surfaces(None, &rays);
        for (cell, &(index, _)) in overhangs.iter().enumerate() {
            let share: f32 = hits[cell * ways.len()..(cell + 1) * ways.len()]
                .iter()
                .zip(&ways)
                // Through a plant's crown, snow comes (its canopy thins it).
                .filter(|(hit, _)| hit.as_ref().is_none_or(|hit| hit.plant.is_some()))
                .map(|(_, &(_, weight))| weight)
                .sum();
            self.code[index] = drift_code(share);
        }
    }
}

/// The share of the snow coming from the way at each slant and way round:
/// a unit long, and its weight (all sum to 1).
fn slants() -> Vec<(Vec3, f32)> {
    let mut out = Vec::with_capacity(WAYS * SLANTS.len());
    for &(degrees, weight) in &SLANTS {
        let (sin, cos) = degrees.to_radians().sin_cos();
        for way in 0..WAYS {
            let turn = way as f32 / WAYS as f32 * std::f32::consts::TAU;
            out.push((
                Vec3::new(turn.cos() * sin, cos, turn.sin() * sin),
                weight / WAYS as f32,
            ));
        }
    }
    out
}

/// A drift share's code, 0 to [`DRIFT_LEVELS`].
fn drift_code(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * DRIFT_LEVELS).round() as u8
}

/// A code's drift share (0 for [`SOLID`]).
pub(super) fn drift_of(code: u8) -> f32 {
    if code >= SOLID {
        0.0
    } else {
        f32::from(code) / DRIFT_LEVELS
    }
}

/// Whether cell `index`'s top stands at least [`SHELTER_LOW`]'s least over
/// the lowest top within [`DRIFT_REACH`] of it.
fn stands_over_ground(roof_y: &[f32], side: usize, index: usize) -> bool {
    let known = |height: f32| height > OPEN_SKY_Y * 0.5;
    let here = roof_y[index];
    if !known(here) {
        return false;
    }
    let (x, z) = ((index % side) as i32, (index / side) as i32);
    let mut lowest = here;
    for dz in -DRIFT_REACH..=DRIFT_REACH {
        for dx in -DRIFT_REACH..=DRIFT_REACH {
            let (nx, nz) = (x + dx, z + dz);
            if nx < 0 || nz < 0 || nx >= side as i32 || nz >= side as i32 {
                continue;
            }
            let near = roof_y[(nz * side as i32 + nx) as usize];
            if known(near) {
                lowest = lowest.min(near);
            }
        }
    }
    here - lowest >= SHELTER_LOW.0
}
