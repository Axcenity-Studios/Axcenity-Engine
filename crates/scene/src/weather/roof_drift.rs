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
//!   into a room past its walls. The wind tips where the snow comes from
//!   ([`slants`]): it blows in deep under the side of a porch that faces
//!   the wind and hardly at all under the side in its lee (Paul's showcase
//!   review, 2026-12-14: "Snow should still be showing under the overhangs
//!   but lighter or with varying depths and snow drifts dependent on the
//!   wind"; until then the drift was the same all round, whatever blew).
//!
//! Both ride in the field's channel 3 over the bank, the hollow and the
//! tread, in [`DRIFT_STEP`]s (lighting.wgsl's `weather_cell_drift` and
//! `weather_cell_solid`).

use axcenity_render::glam::Vec3;

use super::SeeThrough;
use super::{OPEN_SKY_Y, SHELTER_LOW};
use crate::particles::{SurfaceHit, Surfaces};
use axcenity_core::Vector3;

/// A field cell's channel 3 carries its shelter code (0 to [`SOLID`]) in
/// these: over the bank (`pack_ground`, under 2^14) and the tread (63 ways
/// in 16384s, under 2^20), and inside an `f32`'s whole numbers (2^24).
pub(super) const DRIFT_STEP: f32 = 1_048_576.0;
/// The code of a solid cell; codes under it are drift in [`DRIFT_LEVELS`]ths.
pub(super) const SOLID: u8 = 15;
pub(super) const DRIFT_LEVELS: f32 = 14.0;
/// How many cells round a cell are searched for the ground it stands over:
/// only a cell whose top stands [`SHELTER_LOW`]'s least over the lowest
/// within this reach is looked under. The middle of a wide roof isn't, and
/// no drift reaches there. As far as the wind blows snow in under a roof 8
/// units up ([`MOST_TIPPED`] and the steepest of [`SLANTS`]).
const DRIFT_REACH: i32 = 14;
/// The most cells looked under in one update (each takes 2 rays, and an
/// overhang `WAYS × SLANTS` more), those nearest the camera first.
const CELLS_AN_UPDATE: usize = 24;
/// The ways round the rays slant, and how far from straight up (degrees).
const WAYS: usize = 8;
const SLANTS: [f32; 4] = [15.0, 30.0, 45.0, 60.0];
/// The sky's light under a roof (2026-12-24, Paul's ablation audit) comes
/// from all round, low near the horizon too, not mostly from straight up as
/// the snow does: the same rays and one more ring, this far from straight
/// up, each ring standing for the band of the sky round it. Each band's
/// share of the light a floor gets from an even sky (cosine weighted:
/// sin² of its edges, at 0, 22.5, 37.5, 52.5, 67.5 and 90 degrees).
const SKY_SLANT: f32 = 75.0;
const SKY_BANDS: [f32; 5] = [0.146, 0.225, 0.258, 0.225, 0.146];
/// A cell's sky share is kept in this many steps, of its square root
/// ([`sky_code`], [`sky_share`]): fine steps where little comes in (a
/// room's back, 0.4% the first), coarse ones nearly in the open. Kept
/// straight, the first step was 7% and a room's back went from that to
/// black (2026-12-25).
pub(super) const SKY_LEVELS: f32 = 15.0;

/// `share` of the sky's light (0 to 1) as a sky code, 0 to [`SKY_LEVELS`].
pub(super) fn sky_code(share: f32) -> u8 {
    (share.clamp(0.0, 1.0).sqrt() * SKY_LEVELS).round() as u8
}

/// The share of the sky's light a sky code stands for.
pub(super) fn sky_share(code: u8) -> f32 {
    (f32::from(code) / SKY_LEVELS).powi(2)
}

/// The daylight that comes in through a room's openings and is carried on
/// round it (2026-12-25, Paul's Overgrown Street house: with ray traced GI
/// off, every preset, a room with two windows and an open door had a
/// black floor and ceiling, since only the sky a floor sees straight
/// through an opening lit it). Each overhang's cell is linked to each of
/// its four neighbours that a level ray between their middles reaches, at
/// any of [`FILL_HEIGHTS`] over its floor, and through a wall's cell to
/// the one beyond it the same way (the wall stops it, a door or a window
/// in it lets it by). Over updates, a cell takes [`FILL_KEEPS`]
/// of the mean of what its four neighbours give: the open ground its whole
/// daylight, another overhang what's reached it (at least its own sky
/// share), a wall none (what the room's walls soak up), so the light
/// spreads in through an opening and fades across the room. A closed
/// room has no link out and stays dark. [`FILL_SHARE`] of what a cell ends
/// with is the least share of the sky's light it takes.
const FILL_HEIGHTS: [f32; 2] = [1.0, 3.5];
const FILL_KEEPS: f32 = 0.99;
const FILL_SHARE: f32 = 0.5;
/// How many times an update spreads the light one cell further.
const FILL_SPREADS: usize = 16;
/// Link bits: to the next cell east (+x), west, south (+z), north; then
/// through it to the one beyond, the same ways; then whether the sky is
/// over each of those ends ([`SKY_OVER`] bits on); and that they're known.
const LINKED: u32 = 1 << 16;
const BEYOND: usize = 4;
const SKY_OVER: usize = 8;
const LINK_WAYS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
/// How closely the falling snow keeps to the way it comes from: a ray's
/// share of it is `exp(GATHERED × the cosine of its angle from that way)`.
/// In still air that's 0.46, 0.31, 0.16 and 0.07 of the snow at the four
/// slants: most falls nearly straight.
const GATHERED: f32 = 4.0;
/// How fast snow falls (units a second, as the flakes drawn do): the wind's
/// speed against it tips the way the snow comes from off straight up, at
/// most [`MOST_TIPPED`] degrees.
const SNOW_FALLS: f32 = 5.0;
const MOST_TIPPED: f32 = 55.0;
/// Under a roof the wind is calmer than in the open (the air in the room
/// under it hardly moves, and a wall behind turns the wind aside): the
/// snow that comes in under it is tipped this share of what it is in the
/// open. And an overhang always keeps some of what would come in off
/// (eddies at its edge carry it up and out): [`UNDER_ROOF_KEEPS`] of it.
/// Until 2026-12-20 neither: a shallow porch under a high awning facing
/// the wind took 70% to 90% of the open ground's snow, its door step
/// looking as snowed on as the yard (the showcase's round 5 shoot).
const UNDER_ROOF_CALM: f32 = 0.5;
const UNDER_ROOF_KEEPS: f32 = 0.2;
/// The wind has changed, for the drift, once the way the snow comes from
/// has turned this far (its cosine): every cell is looked under again.
const TURNED: f32 = 0.985;
/// How far up a drift ray goes (units): past that, it's the sky.
const DRIFT_RAY_LENGTH: f32 = 64.0;
/// What counts as room under a thing's top: the floor at least this far
/// under it (units), else it's solid.
const ROOM_UNDER: f32 = 0.3;

const UNKNOWN: u8 = 0;
const PASSED_BY: u8 = 1;
const LOOKED_UNDER: u8 = 2;

/// Each cell's shelter code round the camera, and whether it's known.
#[derive(Debug)]
pub(super) struct RoofDrift {
    code: Vec<u8>,
    /// How much of the sky's light reaches the floor under each cell's top,
    /// 0 to [`SKY_LEVELS`] (0 for a solid cell, or one not looked under).
    sky: Vec<u8>,
    /// Each overhang's floor (units), for its links; NaN for other cells.
    floor: Vec<f32>,
    /// Which neighbours each overhang reaches (`LINK_WAYS`' bits), and
    /// whether that's known yet ([`LINKED`]).
    links: Vec<u32>,
    /// The daylight carried round to each overhang, 0 to 1.
    fill: Vec<f32>,
    /// What's known of each cell: nothing yet ([`UNKNOWN`]), that it doesn't
    /// stand over the ground round it ([`PASSED_BY`], by the cells the grid
    /// held then), or what its rays found ([`LOOKED_UNDER`]).
    known: Vec<u8>,
    /// The cells, those nearest the grid's middle (the camera) first.
    nearest: Vec<u32>,
    /// The way the snow came from when the cells were last looked under.
    from: Vec3,
}

impl RoofDrift {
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
            code: vec![0; count],
            sky: vec![0; count],
            floor: vec![f32::NAN; count],
            links: vec![0; count],
            fill: vec![0.0; count],
            known: vec![UNKNOWN; count],
            nearest,
            from: Vec3::Y,
        }
    }

    /// Each cell's code, 0 to [`SOLID`].
    pub(super) fn codes(&self) -> &[u8] {
        &self.code
    }

    /// Each cell's sky code, 0 to [`SKY_LEVELS`] (`sky_of`): the sky its
    /// floor sees, or what's carried round to it through the openings
    /// ([`FILL_SHARE`]), whichever is more.
    pub(super) fn sky_codes(&self) -> Vec<u8> {
        self.sky
            .iter()
            .zip(&self.fill)
            .map(|(&sky, &fill)| sky.max(sky_code(fill * FILL_SHARE)))
            .collect()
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
        let mut sky = vec![0; side * side];
        let mut floor = vec![f32::NAN; side * side];
        let mut links = vec![0; side * side];
        let mut fill = vec![0.0; side * side];
        let mut known = vec![UNKNOWN; side * side];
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
                sky[new] = self.sky[old];
                floor[new] = self.floor[old];
                links[new] = self.links[old];
                fill[new] = self.fill[old];
                known[new] = self.known[old];
            }
        }
        // A cell near the old edge was passed by without what's past it:
        // the ground it stands over may be there. What its rays found
        // doesn't change with the grid.
        for z in 0..side as i32 {
            for x in 0..side as i32 {
                let (ox, oz) = (x + dx, z + dz);
                let edge = ox.min(oz).min(side as i32 - 1 - ox.max(oz));
                let index = (z * side as i32 + x) as usize;
                if edge < DRIFT_REACH && known[index] == PASSED_BY {
                    known[index] = UNKNOWN;
                }
            }
        }
        self.code = code;
        self.sky = sky;
        self.floor = floor;
        self.links = links;
        self.fill = fill;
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
                    self.known[(nz * side as i32 + nx) as usize] = UNKNOWN;
                }
            }
        }
    }

    /// Looks under up to [`CELLS_AN_UPDATE`] cells not yet known whose top
    /// stands well over the ground round them (`roof_y`, `side` a side, its
    /// cell `(0, 0)` at world `origin`, from `bottom_y` up), with the snow
    /// blown by `wind` (units a second), and the sky's light going on
    /// through what `see_through` says lets it by (glass). Call once every
    /// cell's top is known.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn update(
        &mut self,
        surfaces: &mut Surfaces,
        roof_y: &[f32],
        side: usize,
        origin: [i32; 2],
        bottom_y: f32,
        wind: Vec3,
        see_through: SeeThrough,
    ) {
        let from = snow_comes_from(wind, UNDER_ROOF_CALM);
        if from.dot(self.from) < TURNED {
            // The old drifts stay until each cell is looked under again.
            self.from = from;
            self.known.fill(UNKNOWN);
        }
        self.spread(surfaces, roof_y, side, origin, see_through);
        if !self.known.contains(&UNKNOWN) {
            return;
        }
        let lowest = lowest_within(roof_y, side, DRIFT_REACH as usize);
        let mut look = Vec::new();
        for at in 0..self.nearest.len() {
            let index = self.nearest[at] as usize;
            if index >= roof_y.len() || self.known[index] != UNKNOWN {
                continue;
            }
            if !(known_top(roof_y[index]) && roof_y[index] - lowest[index] >= SHELTER_LOW.0) {
                self.code[index] = 0;
                self.sky[index] = 0;
                self.floor[index] = f32::NAN;
                self.links[index] = 0;
                self.fill[index] = 0.0;
                self.known[index] = PASSED_BY;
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
            self.sky[index] = 0;
            self.floor[index] = f32::NAN;
            self.links[index] = 0;
            self.known[index] = LOOKED_UNDER;
        }
        let under: Vec<bool> = surfaces(None, &up).iter().map(Option::is_some).collect();
        let mut overhangs = Vec::new();
        for ((index, floor), under) in rooms.into_iter().zip(under) {
            if under {
                self.floor[index] = floor;
                overhangs.push((index, floor));
            } else {
                self.code[index] = SOLID;
            }
        }
        if overhangs.is_empty() {
            return;
        }
        // Slanting up from each overhang's floor to the sky: the snow's
        // ways, and the sky's lowest ring after them.
        let ways = slants(self.from);
        let low = sky_ring();
        let per_cell = ways.len() + low.len();
        let rays: Vec<(Vector3, Vector3)> = overhangs
            .iter()
            .flat_map(|&(index, floor)| {
                let from = middle(index) + RAYS_FROM + Vec3::Y * (floor + 0.1);
                ways.iter()
                    .map(|&(way, _)| way)
                    .chain(low.iter().copied())
                    .map(move |way| {
                        let to = from + way * DRIFT_RAY_LENGTH;
                        (
                            Vector3::new(from.x, from.y, from.z),
                            Vector3::new(to.x, to.y, to.z),
                        )
                    })
            })
            .collect();
        // And back down each from the sky: a ray that starts inside a
        // wall (a cell's middle on the wall's face, or in it) passes out
        // through the wall without meeting it, but the ray back meets the
        // wall's outside. Until 2026-12-24 only the way up was cast, and
        // the cells along a closed room's walls read a third to over half
        // open (the most in its corners), which lit a bright stripe down
        // each corner of the room with ray traced GI off (Paul's closed
        // room test).
        let back: Vec<(Vector3, Vector3)> = rays.iter().map(|&(from, to)| (to, from)).collect();
        let hits = surfaces(None, &rays);
        let hits_back = surfaces(None, &back);
        // Daylight goes on through glass, where snow doesn't.
        let lit = light_passes(surfaces, see_through, &rays, Some(&hits));
        let lit_back = light_passes(surfaces, see_through, &back, Some(&hits_back));
        // Through a plant's crown, snow comes (its canopy thins it).
        let clear = |hit: &Option<SurfaceHit>| hit.as_ref().is_none_or(|hit| hit.plant.is_some());
        for (cell, &(index, _)) in overhangs.iter().enumerate() {
            let rays = cell * per_cell..(cell + 1) * per_cell;
            let open: Vec<bool> = hits[rays.clone()]
                .iter()
                .zip(&hits_back[rays])
                .map(|(up, down)| clear(up) && clear(down))
                .collect();
            let share: f32 = open
                .iter()
                .zip(&ways)
                .filter(|(open, _)| **open)
                .map(|(_, &(_, weight))| weight)
                .sum();
            // The sky's light: each ring by its band, its rays sharing it.
            let rays = cell * per_cell..(cell + 1) * per_cell;
            let sky: f32 = lit[rays.clone()]
                .iter()
                .zip(&lit_back[rays])
                .map(|(up, down)| *up && *down)
                .enumerate()
                .filter(|(_, open)| *open)
                .map(|(ray, _)| SKY_BANDS[ray / WAYS] / WAYS as f32)
                .sum();
            self.sky[index] = sky_code(sky);
            self.code[index] = drift_code(share * (1.0 - UNDER_ROOF_KEEPS));
        }
    }

    /// Links the overhangs not yet linked (a few each update) and spreads
    /// the daylight [`FILL_SPREADS`] cells further round ([`FILL_KEEPS`]).
    fn spread(
        &mut self,
        surfaces: &mut Surfaces,
        roof_y: &[f32],
        side: usize,
        origin: [i32; 2],
        see_through: SeeThrough,
    ) {
        let count = self.links.len().min(roof_y.len());
        // Off the middles, as the rays to the sky are ([`RAYS_FROM`]): a ray
        // along a wall's face (both ways) slipped through where two walls
        // meet, and a closed room's corner was linked to the yard.
        let at = |index: usize, height: f32| {
            Vector3::new(
                (origin[0] + (index % side) as i32) as f32 + 0.5 + RAYS_FROM.x,
                height,
                (origin[1] + (index / side) as i32) as f32 + 0.5 + RAYS_FROM.z,
            )
        };
        let neighbour = |index: usize, (dx, dz): (i32, i32), cells: i32| {
            let (x, z) = (
                (index % side) as i32 + dx * cells,
                (index / side) as i32 + dz * cells,
            );
            (x >= 0 && z >= 0 && x < side as i32 && z < side as i32)
                .then(|| (z * side as i32 + x) as usize)
        };
        // Link up to CELLS_AN_UPDATE overhangs: each way, at each height
        // under its top, and back: a cell's middle is often on a wall's
        // face, and a ray from there through the wall passes out of it
        // without meeting it (a closed room's cells along its walls were
        // linked to the daylit ground outside, 2026-12-25).
        let unlinked: Vec<usize> = (0..count)
            .filter(|&i| !self.floor[i].is_nan() && self.links[i] & LINKED == 0)
            .take(CELLS_AN_UPDATE)
            .collect();
        if !unlinked.is_empty() {
            let mut rays = Vec::new();
            for &index in &unlinked {
                let floor = self.floor[index];
                for cells in [1, 2] {
                    for way in LINK_WAYS {
                        for height in FILL_HEIGHTS {
                            let y = (floor + height).min(roof_y[index] - 0.2);
                            let to = neighbour(index, way, cells).unwrap_or(index);
                            rays.push((at(index, y), at(to, y)));
                        }
                    }
                }
            }
            let back: Vec<(Vector3, Vector3)> = rays.iter().map(|&(a, b)| (b, a)).collect();
            let hits = light_passes(surfaces, see_through, &rays, None);
            let hits_back = light_passes(surfaces, see_through, &back, None);
            let clear = |ray: usize| hits[ray] && hits_back[ray];
            // And down from the sky to each link's end at its lower
            // height: the open ground beside a room gives its daylight
            // only where nothing is over it. A cell's middle on the corner
            // of two walls read as open ground (its top ray slipped down
            // their edges), and a link run inside a wall to it lit a
            // closed room's corner (2026-12-25).
            let per_way = FILL_HEIGHTS.len();
            let skies: Vec<(Vector3, Vector3)> = rays
                .iter()
                .step_by(per_way)
                .map(|&(_, end)| (Vector3::new(end.x, end.y + SKY_CHECK, end.z), end))
                .collect();
            let sky_over = light_passes(surfaces, see_through, &skies, None);
            let per_cell = 2 * LINK_WAYS.len() * per_way;
            for (cell, &index) in unlinked.iter().enumerate() {
                let mut links = LINKED;
                for (far, cells) in [1, 2].into_iter().enumerate() {
                    for (w, way) in LINK_WAYS.iter().enumerate() {
                        let first = cell * per_cell + (far * LINK_WAYS.len() + w) * per_way;
                        if neighbour(index, *way, cells).is_some()
                            && (first..first + per_way).any(clear)
                        {
                            links |= 1 << (far * BEYOND + w);
                            if sky_over[first / per_way] {
                                links |= 1 << (SKY_OVER + far * BEYOND + w);
                            }
                        }
                    }
                }
                self.links[index] = links;
            }
        }
        // Spread: each overhang takes FILL_KEEPS of the mean of its linked
        // neighbours' light, at least its own sky share.
        for _ in 0..FILL_SPREADS {
            for index in 0..count {
                let floor = self.floor[index];
                if floor.is_nan() || self.links[index] & LINKED == 0 {
                    continue;
                }
                // What light a linked cell gives: another overhang what's
                // reached it, the open ground its whole daylight; a wall,
                // or the inside of something not looked under, none.
                let links = self.links[index];
                let light = |n: usize, bit: usize| {
                    if !self.floor[n].is_nan() {
                        Some(self.fill[n].max(sky_share(self.sky[n])))
                    } else if self.known[n] == PASSED_BY
                        && roof_y[n] < floor + FILL_HEIGHTS[0]
                        && links & (1 << (SKY_OVER + bit)) != 0
                    {
                        Some(1.0)
                    } else {
                        None
                    }
                };
                let mut sum = 0.0;
                for (w, way) in LINK_WAYS.iter().enumerate() {
                    let next = neighbour(index, *way, 1).filter(|_| links & (1 << w) != 0);
                    let beyond =
                        neighbour(index, *way, 2).filter(|_| links & (1 << (BEYOND + w)) != 0);
                    // Through the next cell when it's a wall with an
                    // opening the light passes.
                    let given = match next.and_then(|n| light(n, w)) {
                        Some(given) => Some(given),
                        None if next.is_some() => beyond.and_then(|n| light(n, BEYOND + w)),
                        None => None,
                    };
                    // A wall, or what isn't looked under, gives none: the
                    // light it takes in is the room's walls' share of it.
                    sum += given.unwrap_or(0.0);
                }
                let own = sky_share(self.sky[index]);
                self.fill[index] = (FILL_KEEPS * sum / LINK_WAYS.len() as f32).max(own);
            }
        }
    }
}

/// How far over a link's end the sky is looked for from ([`RoofDrift`]'s
/// links).
const SKY_CHECK: f32 = 40.0;

/// How many see-through things ([`SeeThrough`]: panes of glass) a ray of
/// daylight goes on through.
const PANES: usize = 3;

/// Whether daylight reaches each of `rays`' ends: past plants' crowns and
/// up to [`PANES`] of what `see_through` says lets it by, each ray cast on
/// from just past it. `first` is what the rays met, if they've been cast.
fn light_passes(
    surfaces: &mut Surfaces,
    see_through: SeeThrough,
    rays: &[(Vector3, Vector3)],
    first: Option<&[Option<SurfaceHit>]>,
) -> Vec<bool> {
    let mut hits = match first {
        Some(hits) => hits.to_vec(),
        None => surfaces(None, rays),
    };
    let mut from: Vec<Vector3> = rays.iter().map(|&(start, _)| start).collect();
    for _ in 0..PANES {
        let on: Vec<usize> = (0..rays.len())
            .filter(|&ray| {
                hits[ray].as_ref().is_some_and(|hit| {
                    hit.plant.is_none() && hit.part.is_some_and(|part| see_through(part))
                })
            })
            .collect();
        if on.is_empty() {
            break;
        }
        let again: Vec<(Vector3, Vector3)> = on
            .iter()
            .map(|&ray| {
                let (start, end) = rays[ray];
                let at = hits[ray].as_ref().map_or(start, |hit| hit.position);
                let way = Vec3::new(end.x - start.x, end.y - start.y, end.z - start.z)
                    .normalize_or_zero();
                let past = Vec3::new(at.x, at.y, at.z) + way * PAST_PANE;
                (Vector3::new(past.x, past.y, past.z), end)
            })
            .collect();
        for (&ray, hit) in on.iter().zip(surfaces(None, &again)) {
            from[ray] = again[0].0;
            hits[ray] = hit;
        }
    }
    hits.iter()
        .map(|hit| hit.as_ref().is_none_or(|hit| hit.plant.is_some()))
        .collect()
}

/// How far past a pane a ray of daylight is cast on from ([`light_passes`]):
/// through glass up to this thick.
const PAST_PANE: f32 = 0.12;

/// Where in its cell an overhang's rays to the sky start, from its middle:
/// off it, as a wall's face is often there (a floor plan wall a unit thick
/// on a whole unit's line has its faces through the middles of the cells
/// along it). A ray up along a face slipped between the wall and the
/// ceiling over it, and both ways too, so the cells along a closed room's
/// walls read 16 to 36% open to the sky once its field had filled
/// (2026-12-25: a closed room's walls glowed with ray traced GI off). Off
/// the face, a ray starts in the room and meets the wall, or in the wall,
/// and the ray back meets its outside.
const RAYS_FROM: Vec3 = Vec3::new(0.13, 0.0, 0.07);

/// The way the falling snow comes from in `wind` (a unit long, pointing
/// up into it): straight up in still air, tipped toward where the wind blows
/// from by its speed against the snow's fall, `calm` times as far.
pub(super) fn snow_comes_from(wind: Vec3, calm: f32) -> Vec3 {
    let along = Vec3::new(wind.x, 0.0, wind.z);
    let speed = along.length();
    if speed < 1e-3 {
        return Vec3::Y;
    }
    let tipped = (speed / SNOW_FALLS).atan().min(MOST_TIPPED.to_radians()) * calm;
    -along / speed * tipped.sin() + Vec3::Y * tipped.cos()
}

/// The share of the snow that comes from each slant and way round when it
/// comes, on the whole, from `from`: the way (a unit long) and its weight
/// (all sum to 1), more the nearer the way is to `from`.
fn slants(from: Vec3) -> Vec<(Vec3, f32)> {
    let mut out = Vec::with_capacity(WAYS * SLANTS.len());
    for &degrees in &SLANTS {
        let (sin, cos) = degrees.to_radians().sin_cos();
        for way in 0..WAYS {
            let turn = way as f32 / WAYS as f32 * std::f32::consts::TAU;
            let ray = Vec3::new(turn.cos() * sin, cos, turn.sin() * sin);
            out.push((ray, (GATHERED * ray.dot(from)).exp()));
        }
    }
    let whole: f32 = out.iter().map(|&(_, weight)| weight).sum();
    for (_, weight) in &mut out {
        *weight /= whole;
    }
    out
}

/// The sky's lowest ring of rays ([`SKY_SLANT`]), [`WAYS`] ways round, as
/// the snow's are.
fn sky_ring() -> Vec<Vec3> {
    let (sin, cos) = SKY_SLANT.to_radians().sin_cos();
    (0..WAYS)
        .map(|way| {
            let turn = way as f32 / WAYS as f32 * std::f32::consts::TAU;
            Vec3::new(turn.cos() * sin, cos, turn.sin() * sin)
        })
        .collect()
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

/// Whether a cell's top is known (not open sky all the way down).
fn known_top(height: f32) -> bool {
    height > OPEN_SKY_Y * 0.5
}

/// The lowest known top within `reach` cells of each cell, its own counted
/// (a cell with none known near it gets infinity): the ground a roof stands
/// over. Along the rows and then along the columns, so its cost doesn't
/// grow with the square of the reach.
fn lowest_within(roof_y: &[f32], side: usize, reach: usize) -> Vec<f32> {
    let height = |index: usize| {
        if known_top(roof_y[index]) {
            roof_y[index]
        } else {
            f32::INFINITY
        }
    };
    let mut rows = vec![f32::INFINITY; roof_y.len()];
    for z in 0..side {
        for x in 0..side {
            let from = x.saturating_sub(reach);
            let to = (x + reach).min(side - 1);
            rows[z * side + x] = (from..=to)
                .map(|nx| height(z * side + nx))
                .fold(f32::INFINITY, f32::min);
        }
    }
    let mut out = vec![f32::INFINITY; roof_y.len()];
    for z in 0..side {
        let from = z.saturating_sub(reach);
        let to = (z + reach).min(side - 1);
        for x in 0..side {
            out[z * side + x] = (from..=to)
                .map(|nz| rows[nz * side + x])
                .fold(f32::INFINITY, f32::min);
        }
    }
    out
}
