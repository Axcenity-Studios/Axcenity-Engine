//! Shelter from the wind (climate stage 4): what stands upwind of a place
//! (a wall, a house, a hill, a hedge) keeps the wind off it for a way
//! downwind, up to about its own height. Each cell of a grid round the
//! camera (the sky grid's, one unit a cell) casts rays upwind at three
//! heights over its ground; the nearest thing they hit says how sheltered
//! the cell is ([`ShelterGrid::at`]): whole right behind it, none
//! [`SHELTER_REACH`] units on, a third behind a plant's crown, and only up
//! to a little over the highest ray that hit. Everything the wind moves
//! asks it: the leaves blown along the ground and falling, rain and snow
//! slanting, spindrift, and (through the weather field, `wind_open` in
//! lighting.wgsl) plants, trees and grass swaying.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_core::Vector3;
use axcenity_render::WindShelter;
use axcenity_render::glam::{Vec2, Vec3};

use super::FIELD_SIZE;
use crate::particles::Surfaces;

/// How far downwind something shelters, in units (about 8 m: a few times
/// a wall's height). Must match physics' `SHELTER_REACH`.
pub(crate) const SHELTER_REACH: f32 = 24.0;
/// The heights over a cell's ground its rays look upwind from: a low
/// wall's, a house's and a tall one's.
const HEIGHTS: [f32; 3] = [0.5, 3.0, 8.0];
/// How much of the wind a plant's crown keeps off (its leaves let some
/// through).
const CROWN_BLOCKS: f32 = 0.35;
/// How far over the highest ray that hit the shelter reaches, in units.
const ABOVE: f32 = 2.0;
/// Rays cast a frame while cells haven't been looked at yet (a cell takes
/// one for each height), and once every cell has, to keep them fresh.
const RAYS_PER_FRAME: usize = 480;
const FRESH_RAYS_PER_FRAME: usize = 144;
/// A surface facing up more than this (its normal's height) is ground or
/// a slope the ray grazes, not something standing in the wind's way.
const GROUND_FACING: f32 = 0.7;
/// Below this wind speed (units a second) nothing is sheltered: there's no
/// wind to keep off.
pub(crate) const CALM: f32 = 0.5;
/// The turn of the wind (its cosine) past which every cell is looked at
/// again.
const TURNED: f32 = 0.966;

/// How sheltered each cell round the camera is from the wind.
#[derive(Debug)]
pub(crate) struct ShelterGrid {
    origin: [i32; 2],
    /// Which way the wind blows (level, unit length) when the cells were
    /// worked out, `None` in calm.
    heading: Option<Vec2>,
    /// How much of the wind each cell is out of, 0 to 1, and the height
    /// up to which it is.
    strength: Vec<f32>,
    top: Vec<f32>,
    sampled: Vec<bool>,
    cursor: usize,
    /// How many times its cells have changed.
    pub(crate) version: u64,
    /// Which grid this is (one per host), so the renderer tells them apart.
    key: u64,
    /// The cells last packed for the weather field, and their version.
    cache: Option<(u64, Arc<Vec<[f32; 4]>>)>,
}

/// Each new grid's key.
static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

impl ShelterGrid {
    pub(crate) fn new(origin: [i32; 2]) -> Self {
        let count = FIELD_SIZE * FIELD_SIZE;
        ShelterGrid {
            origin,
            heading: None,
            strength: vec![0.0; count],
            top: vec![0.0; count],
            sampled: vec![false; count],
            cursor: 0,
            version: 0,
            key: NEXT_KEY.fetch_add(1, Ordering::Relaxed),
            cache: None,
        }
    }

    /// Shifts the grid to `origin`, keeping the cells that still overlap.
    pub(crate) fn recenter(&mut self, origin: [i32; 2]) {
        if origin == self.origin {
            return;
        }
        let count = FIELD_SIZE * FIELD_SIZE;
        let (mut strength, mut top, mut sampled) =
            (vec![0.0; count], vec![0.0; count], vec![false; count]);
        let (dx, dz) = (origin[0] - self.origin[0], origin[1] - self.origin[1]);
        for z in 0..FIELD_SIZE {
            let old_z = z as i32 + dz;
            if !(0..FIELD_SIZE as i32).contains(&old_z) {
                continue;
            }
            for x in 0..FIELD_SIZE {
                let old_x = x as i32 + dx;
                if !(0..FIELD_SIZE as i32).contains(&old_x) {
                    continue;
                }
                let old = old_z as usize * FIELD_SIZE + old_x as usize;
                let new = z * FIELD_SIZE + x;
                strength[new] = self.strength[old];
                top[new] = self.top[old];
                sampled[new] = self.sampled[old];
            }
        }
        self.origin = origin;
        self.strength = strength;
        self.top = top;
        self.sampled = sampled;
        self.version += 1;
    }

    /// Looks upwind from some of the cells (those not looked at yet first,
    /// then the rest in turn), each from `ground` (its ground's height, or
    /// `None` where it isn't known yet), through `surfaces`.
    pub(crate) fn update(
        &mut self,
        surfaces: &mut Surfaces,
        wind: Vec3,
        ground: &dyn Fn(usize) -> Option<f32>,
    ) {
        let level = Vec2::new(wind.x, wind.z);
        if level.length() < CALM {
            if self.heading.take().is_some() {
                self.strength.iter_mut().for_each(|s| *s = 0.0);
                self.sampled.iter_mut().for_each(|s| *s = false);
                self.version += 1;
            }
            return;
        }
        let heading = level.normalize();
        if self.heading.is_none_or(|was| was.dot(heading) < TURNED) {
            self.sampled.iter_mut().for_each(|s| *s = false);
            self.heading = Some(heading);
        }
        let heading = self.heading.unwrap_or(heading);
        let count = FIELD_SIZE * FIELD_SIZE;
        let mut most = RAYS_PER_FRAME / HEIGHTS.len();
        let mut cells: Vec<(usize, f32)> = Vec::with_capacity(most);
        let unsampled = (0..count).filter(|&cell| !self.sampled[cell]);
        for cell in unsampled {
            if cells.len() >= most {
                break;
            }
            if let Some(y) = ground(cell) {
                cells.push((cell, y));
            }
        }
        // Once every cell is looked at, fewer a frame keep them fresh.
        if cells.is_empty() {
            most = FRESH_RAYS_PER_FRAME / HEIGHTS.len();
        }
        for _ in 0..count {
            if cells.len() >= most {
                break;
            }
            let cell = self.cursor % count;
            self.cursor = (self.cursor + 1) % count;
            if self.sampled[cell]
                && let Some(y) = ground(cell)
            {
                cells.push((cell, y));
            }
        }
        if cells.is_empty() {
            return;
        }
        let upwind = -heading * SHELTER_REACH;
        let paths: Vec<(Vector3, Vector3)> = cells
            .iter()
            .flat_map(|&(cell, y)| {
                let x = (self.origin[0] + (cell % FIELD_SIZE) as i32) as f32 + 0.5;
                let z = (self.origin[1] + (cell / FIELD_SIZE) as i32) as f32 + 0.5;
                HEIGHTS.map(|h| {
                    (
                        Vector3::new(x, y + h, z),
                        Vector3::new(x + upwind.x, y + h, z + upwind.y),
                    )
                })
            })
            .collect();
        let hits = surfaces(None, &paths);
        let mut changed = false;
        for (i, &(cell, y)) in cells.iter().enumerate() {
            let (mut strength, mut top) = (0.0f32, y);
            for (k, &h) in HEIGHTS.iter().enumerate() {
                let Some(Some(hit)) = hits.get(i * HEIGHTS.len() + k) else {
                    continue;
                };
                if hit.normal.y.abs() > GROUND_FACING {
                    continue;
                }
                let (from, at) = paths[i * HEIGHTS.len() + k];
                let away = Vec3::new(at.x - from.x, at.y - from.y, at.z - from.z);
                let gone = Vec3::new(
                    hit.position.x - from.x,
                    hit.position.y - from.y,
                    hit.position.z - from.z,
                );
                let distance = gone.length().min(away.length());
                let blocks = if hit.plant.is_some() {
                    CROWN_BLOCKS
                } else {
                    1.0
                };
                let share = blocks * (1.0 - distance / SHELTER_REACH).clamp(0.0, 1.0);
                if share > 0.05 {
                    strength = strength.max(share);
                    top = top.max(y + h + ABOVE);
                }
            }
            if (self.strength[cell] - strength).abs() > 0.01 || (self.top[cell] - top).abs() > 0.1 {
                changed = true;
            }
            self.strength[cell] = strength;
            self.top[cell] = top;
            self.sampled[cell] = true;
        }
        if changed {
            self.version += 1;
        }
    }

    /// How sheltered from the wind world `position` is, 0 (the whole wind)
    /// to 1 (none): the cell's shelter, easing off over the two units above
    /// its height. Outside the grid, in the open.
    pub(crate) fn at(&self, position: Vec3) -> f32 {
        let gx = position.x.floor() as i32 - self.origin[0];
        let gz = position.z.floor() as i32 - self.origin[1];
        if self.heading.is_none()
            || !(0..FIELD_SIZE as i32).contains(&gx)
            || !(0..FIELD_SIZE as i32).contains(&gz)
        {
            return 0.0;
        }
        let cell = gz as usize * FIELD_SIZE + gx as usize;
        let top = self.top[cell];
        let over = ((position.y - (top - 0.5)) / 2.5).clamp(0.0, 1.0);
        self.strength[cell] * (1.0 - over * over * (3.0 - 2.0 * over))
    }

    /// The wind at `position`: `wind` less what shelters it.
    pub(crate) fn wind_at(&self, wind: Vec3, position: Vec3) -> Vec3 {
        wind * (1.0 - self.at(position))
    }

    /// The cells for the weather field (`render::WeatherField::shelter`):
    /// two to an entry, each its shelter and the height it reaches. Empty
    /// in calm.
    pub(crate) fn packed(&self) -> Vec<[f32; 4]> {
        if self.heading.is_none() {
            return Vec::new();
        }
        self.strength
            .chunks(2)
            .zip(self.top.chunks(2))
            .map(|(s, t)| [s[0], t[0], s[1], t[1]])
            .collect()
    }

    /// The shelter for the frame's weather field, packed again only when
    /// its cells changed. `None` in calm.
    pub(crate) fn field(&mut self) -> Option<WindShelter> {
        self.heading?;
        if self
            .cache
            .as_ref()
            .is_none_or(|(version, _)| *version != self.version)
        {
            self.cache = Some((self.version, Arc::new(self.packed())));
        }
        let (version, cells) = self.cache.as_ref()?;
        Some(WindShelter {
            cells: cells.clone(),
            key: self.key,
            version: *version,
        })
    }

    pub(crate) fn origin(&self) -> [i32; 2] {
        self.origin
    }
}

/// A wall 3 units high along x = 0, for tests: rays crossing it below its
/// top stop on it.
#[cfg(test)]
pub(crate) fn wall(
    _: Option<axcenity_core::InstanceId>,
    paths: &[(Vector3, Vector3)],
) -> Vec<Option<crate::particles::SurfaceHit>> {
    paths
        .iter()
        .map(|&(from, to)| {
            let crosses = from.x * to.x < 0.0 && from.y < 3.0;
            crosses.then(|| {
                let t = from.x / (from.x - to.x);
                crate::particles::SurfaceHit {
                    position: Vector3::new(0.0, from.y, from.z + (to.z - from.z) * t),
                    normal: Vector3::new(from.x.signum(), 0.0, 0.0),
                    plant: None,
                    crown: false,
                    part: None,
                }
            })
        })
        .collect()
}

/// A grid round the origin over flat ground at 0 behind [`wall`] in
/// `wind`, for tests.
#[cfg(test)]
pub(crate) fn sheltered_grid(wind: Vec3) -> ShelterGrid {
    let mut grid = ShelterGrid::new([-32, -32]);
    let mut surfaces = wall;
    for _ in 0..40 {
        grid.update(&mut surfaces, wind, &|_| Some(0.0));
    }
    grid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_shelters_what_is_downwind_of_it_and_not_upwind() {
        // Wind blowing toward +x: the wall at x = 0 shelters x > 0.
        let grid = sheltered_grid(Vec3::new(8.0, 0.0, 0.0));
        let behind = grid.at(Vec3::new(1.5, 0.2, 0.5));
        let further = grid.at(Vec3::new(8.5, 0.2, 0.5));
        let past = grid.at(Vec3::new(26.5, 0.2, 0.5));
        let before = grid.at(Vec3::new(-2.5, 0.2, 0.5));
        assert!(behind > 0.8, "right behind it: {behind}");
        assert!(further > 0.1 && further < behind, "further on: {further}");
        assert_eq!(past, 0.0, "past its reach");
        assert_eq!(before, 0.0, "upwind of it");
        // Above the wall (and the rays that hit it) the wind blows.
        assert_eq!(grid.at(Vec3::new(1.5, 8.0, 0.5)), 0.0);
        let wind = grid.wind_at(Vec3::new(8.0, 0.0, 0.0), Vec3::new(1.5, 0.2, 0.5));
        assert!(wind.x < 1.6, "{wind}");
        assert_eq!(grid.packed().len(), FIELD_SIZE * FIELD_SIZE / 2);
    }

    #[test]
    fn the_wind_turning_moves_the_shelter_and_calm_clears_it() {
        // Toward -x: now x < 0 is behind the wall.
        let mut grid = sheltered_grid(Vec3::new(8.0, 0.0, 0.0));
        let mut surfaces = wall;
        for _ in 0..40 {
            grid.update(&mut surfaces, Vec3::new(-8.0, 0.0, 0.0), &|_| Some(0.0));
        }
        assert!(grid.at(Vec3::new(-1.5, 0.2, 0.5)) > 0.8);
        assert_eq!(grid.at(Vec3::new(1.5, 0.2, 0.5)), 0.0);
        grid.update(&mut surfaces, Vec3::ZERO, &|_| Some(0.0));
        assert_eq!(grid.at(Vec3::new(-1.5, 0.2, 0.5)), 0.0);
        assert!(grid.packed().is_empty());
    }
}
