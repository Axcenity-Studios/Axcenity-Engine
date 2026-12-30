//! How big each body of a terrain's water is, so its waves fit it: a pond
//! is nearly still with fine ripples, a lake rolls gently, and only water
//! as wide as [`OPEN_WATER`] (a big lake, the sea) has a Terrain's full
//! default waves. A painted river's water also slopes, so it flows down it.
//!
//! The renderer (`scene`'s `terrain_water`) and what floats
//! (`core::water`) both read this, so they ride the same waves. A Terrain's
//! own wave settings win: only those left at their defaults follow the
//! water's size ([`Follows`]).

use crate::{Instance, TerrainData, Value, terrain::CHUNK_CELLS};

/// How wide water must be (units, across its widest part) for a Terrain's
/// full default waves: a big lake or the sea. Narrower water's waves are
/// lower and shorter in step with its width.
pub const OPEN_WATER: f32 = 400.0;

/// The smallest share of the default waves the narrowest water keeps: a
/// pond or a stream still shows fine ripples.
const STILLEST: f32 = 0.06;

/// The shortest wave narrow water is given, units: its fine ripples.
const SHORTEST_WAVE: f32 = 1.5;

/// How much of its size's waves flowing water keeps: a river's surface
/// shows the current more than waves.
const RIVER_CALM: f32 = 0.5;

/// How steep painted water's surface must be on average to flow (units of
/// drop a unit along it).
const RIVER_SLOPE: f32 = 0.002;

/// How fast a river flows for its slope, units a second for the square
/// root of its drop a unit along (as a real one's speed is near enough),
/// and the slowest and fastest it's given.
const RIVER_PACE: f32 = 10.0;
const RIVER_SPEEDS: (f32, f32) = (0.3, 1.5);

/// How alike the ways a body's surface slopes must be (the length of their
/// sum over the sum of their lengths) for it to flow one way: a river that
/// bends back on itself, or a pond with steps, doesn't.
const ONE_WAY: f32 = 0.5;

/// The most samples a side of the grid the bodies are found on has: a
/// bigger terrain is read every few samples, so this stays cheap enough
/// to do again while water is painted.
const MOST_ACROSS: usize = 257;

/// One body of water: how wide its widest part is, in units (infinite for
/// water with no shore on the terrain), and how it flows, in units a
/// second along X and Z (zero for still water).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyShape {
    pub width: f32,
    pub flow: [f32; 2],
}

impl BodyShape {
    /// The share of a Terrain's default waves water this wide keeps.
    pub fn share(&self) -> f32 {
        (self.width / OPEN_WATER).clamp(STILLEST, 1.0)
    }

    /// Whether it flows.
    pub fn flows(&self) -> bool {
        self.flow != [0.0, 0.0]
    }

    /// The waves of water this shape, from a Terrain's: those of `follows`
    /// that are its defaults are made to fit it, the rest kept.
    pub fn waves(&self, follows: Follows, waves: SizedWaves) -> SizedWaves {
        let share = self.share();
        let calm = if self.flows() { RIVER_CALM } else { 1.0 };
        let mut out = waves;
        if follows.waves {
            out.height = waves.height * share * calm;
            out.length = (waves.length * share).max(SHORTEST_WAVE.min(waves.length));
        }
        if self.flows() {
            if follows.direction {
                out.direction = self.flow[1].atan2(self.flow[0]);
            }
            if follows.current {
                out.current = self.flow;
            }
        }
        out
    }
}

/// The waves a Terrain's water is drawn with, as [`BodyShape::waves`]
/// fits them: their height and length (units), which way they roll
/// (radians from +X toward +Z) and the current (units a second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizedWaves {
    pub height: f32,
    pub length: f32,
    pub direction: f32,
    pub current: [f32; 2],
}

/// Which of a Terrain's wave settings are still their defaults, and so
/// follow the size of its water: one set by hand is kept as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Follows {
    /// `WaveHeight` and `WaveLength`, together: one changed by hand keeps
    /// both, as tall short waves would read wrong (the shore foam goes
    /// with the height).
    pub waves: bool,
    /// `WaveDirection`: flowing water's waves roll with it.
    pub direction: bool,
    /// `WaterCurrent`: flowing water's ripples drift with it.
    pub current: bool,
}

impl Follows {
    /// Which of `terrain`'s settings follow its water's size.
    pub fn of(terrain: &Instance) -> Follows {
        let number = |name: &str| terrain.property(name).and_then(Value::as_number);
        let is = |name: &str, default: f64| number(name).is_none_or(|n| n == default);
        let still = terrain
            .property("WaterCurrent")
            .and_then(Value::as_vector3)
            .is_none_or(|v| v.x == 0.0 && v.z == 0.0);
        Follows {
            waves: is("WaveHeight", 0.25) && is("WaveLength", 12.0),
            direction: is("WaveDirection", 0.0),
            current: still,
        }
    }

    /// Whether any of them does.
    pub fn any(&self) -> bool {
        self.waves || self.direction || self.current
    }
}

/// The bodies of a terrain's water, chunk by chunk: for each chunk, the
/// widest body of its flood and of its painted water in it, if any.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaterShapes {
    chunks_x: usize,
    flood: Vec<Option<BodyShape>>,
    painted: Vec<Option<BodyShape>>,
}

impl WaterShapes {
    /// The widest body of the flood in chunk (`cx`, `cz`).
    pub fn flood(&self, (cx, cz): (usize, usize)) -> Option<BodyShape> {
        self.flood.get(cz * self.chunks_x + cx).copied().flatten()
    }

    /// The widest body of painted water in chunk (`cx`, `cz`).
    pub fn painted(&self, (cx, cz): (usize, usize)) -> Option<BodyShape> {
        self.painted.get(cz * self.chunks_x + cx).copied().flatten()
    }
}

/// Finds the bodies of `data`'s water: its flood to `flood` (world Y) if
/// on, and its painted water. `world_y` turns a height (0 to 1) into world
/// Y; `cell` is the units between samples.
pub fn shapes(
    data: &TerrainData,
    flood: Option<f32>,
    world_y: impl Fn(f32) -> f32,
    cell: f32,
) -> WaterShapes {
    let (size_x, size_z) = data.size();
    let (chunks_x, chunks_z) = data.chunk_counts();
    let grid = Grid::new(size_x, size_z);
    let ground = |x: usize, z: usize| world_y(data.height(x as isize, z as isize));
    let flooded = flood.map(|level| grid.bodies(|x, z| data.is_hole(x, z) || ground(x, z) < level));
    let painted = data.has_water().then(|| {
        // A sample stands for the cell from it to +X and +Z; the last row
        // and column have none.
        let level = |x: usize, z: usize| {
            data.water_at(x.min(size_x - 2), z.min(size_z - 2))
                .map(&world_y)
        };
        let bodies = grid.bodies(|x, z| level(x, z).is_some());
        let flows = grid.flows(&bodies, |x, z| level(x, z).unwrap_or(0.0), cell);
        (bodies, flows)
    });
    let step = grid.step as f32 * cell;
    let shape = |bodies: &Bodies, flows: Option<&Vec<[f32; 2]>>, body: usize| BodyShape {
        width: 2.0 * bodies.reach[body] * step,
        flow: flows.map_or([0.0, 0.0], |flows| flows[body]),
    };
    let mut out = WaterShapes {
        chunks_x,
        flood: vec![None; chunks_x * chunks_z],
        painted: vec![None; chunks_x * chunks_z],
    };
    for cz in 0..chunks_z {
        for cx in 0..chunks_x {
            let index = cz * chunks_x + cx;
            let rect = (cx * CHUNK_CELLS, cz * CHUNK_CELLS, CHUNK_CELLS);
            if let Some(bodies) = &flooded {
                out.flood[index] = grid
                    .widest_in(bodies, rect)
                    .map(|body| shape(bodies, None, body));
            }
            if let Some((bodies, flows)) = &painted {
                out.painted[index] = grid
                    .widest_in(bodies, rect)
                    .map(|body| shape(bodies, Some(flows), body));
            }
        }
    }
    out
}

/// The grid the bodies are found on: every `step`th sample.
struct Grid {
    step: usize,
    across: usize,
    along: usize,
    size: (usize, usize),
}

/// Which body each point of a [`Grid`] is in (`NONE` for dry), and how far
/// the farthest point of each is from its shore, in grid steps.
struct Bodies {
    body: Vec<u32>,
    reach: Vec<f32>,
}

const NONE: u32 = u32::MAX;

impl Grid {
    fn new(size_x: usize, size_z: usize) -> Grid {
        let longest = size_x.max(size_z).max(2) - 1;
        let step = longest.div_ceil(MOST_ACROSS - 1).max(1);
        Grid {
            step,
            across: (size_x - 1) / step + 1,
            along: (size_z - 1) / step + 1,
            size: (size_x, size_z),
        }
    }

    /// The sample point (`i`, `j`) of the grid stands for.
    fn sample(&self, i: usize, j: usize) -> (usize, usize) {
        (
            (i * self.step).min(self.size.0 - 1),
            (j * self.step).min(self.size.1 - 1),
        )
    }

    /// The bodies of the points `wet` says are water: those joined across
    /// or along. A shore is a dry point; the terrain's edge isn't one, as
    /// the water may go on past it.
    fn bodies(&self, wet: impl Fn(usize, usize) -> bool) -> Bodies {
        let (across, along) = (self.across, self.along);
        let mut is_wet = vec![false; across * along];
        for j in 0..along {
            for i in 0..across {
                let (x, z) = self.sample(i, j);
                is_wet[j * across + i] = wet(x, z);
            }
        }
        let mut body = vec![NONE; across * along];
        let mut count = 0u32;
        let mut stack = Vec::new();
        for start in 0..body.len() {
            if !is_wet[start] || body[start] != NONE {
                continue;
            }
            body[start] = count;
            stack.push(start);
            while let Some(at) = stack.pop() {
                let (i, j) = (at % across, at / across);
                let mut visit = |next: usize| {
                    if is_wet[next] && body[next] == NONE {
                        body[next] = count;
                        stack.push(next);
                    }
                };
                if i > 0 {
                    visit(at - 1);
                }
                if i + 1 < across {
                    visit(at + 1);
                }
                if j > 0 {
                    visit(at - across);
                }
                if j + 1 < along {
                    visit(at + across);
                }
            }
            count += 1;
        }
        // How far each wet point is from the nearest dry one: two sweeps
        // of a 3-4 chamfer (steps across cost 3, corners 4), in thirds.
        let mut far = vec![f32::INFINITY; across * along];
        for (at, wet) in is_wet.iter().enumerate() {
            if !wet {
                far[at] = 0.0;
            }
        }
        let mut sweep = |order: &mut dyn Iterator<Item = usize>, back: bool| {
            for at in order {
                let (i, j) = (at as isize % across as isize, at as isize / across as isize);
                let sign: isize = if back { 1 } else { -1 };
                let mut best = far[at];
                for (di, dj, cost) in [
                    (sign, 0, 3.0),
                    (-1, sign, 4.0),
                    (0, sign, 3.0),
                    (1, sign, 4.0),
                ] {
                    let (ni, nj) = (i + di, j + dj);
                    if ni < 0 || nj < 0 || ni >= across as isize || nj >= along as isize {
                        continue;
                    }
                    best = best.min(far[(nj * across as isize + ni) as usize] + cost);
                }
                far[at] = best;
            }
        };
        sweep(&mut (0..across * along), false);
        sweep(&mut (0..across * along).rev(), true);
        let mut reach = vec![0.0f32; count as usize];
        for (at, &b) in body.iter().enumerate() {
            if b != NONE {
                reach[b as usize] = reach[b as usize].max(far[at] / 3.0);
            }
        }
        Bodies { body, reach }
    }

    /// Which way and how fast each body flows: down its surface's slope
    /// (`level` its world Y at each sample), where that's steep enough and
    /// mostly one way.
    fn flows(
        &self,
        bodies: &Bodies,
        level: impl Fn(usize, usize) -> f32,
        cell: f32,
    ) -> Vec<[f32; 2]> {
        let count = bodies.reach.len();
        // The sum of each body's downhill slopes, the sum of their
        // lengths, and how many.
        let mut downhill = vec![[0.0f32; 2]; count];
        let mut lengths = vec![0.0f32; count];
        let mut points = vec![0u32; count];
        let span = self.step as f32 * cell;
        let (across, along) = (self.across, self.along);
        for j in 0..along.saturating_sub(1) {
            for i in 0..across.saturating_sub(1) {
                let at = j * across + i;
                let b = bodies.body[at];
                if b == NONE || bodies.body[at + 1] != b || bodies.body[at + across] != b {
                    continue;
                }
                let here = level(self.sample(i, j).0, self.sample(i, j).1);
                let (x1, z1) = self.sample(i + 1, j);
                let (x2, z2) = self.sample(i, j + 1);
                let slope = [(here - level(x1, z1)) / span, (here - level(x2, z2)) / span];
                let b = b as usize;
                downhill[b][0] += slope[0];
                downhill[b][1] += slope[1];
                lengths[b] += slope[0].hypot(slope[1]);
                points[b] += 1;
            }
        }
        (0..count)
            .map(|b| {
                let sum = downhill[b][0].hypot(downhill[b][1]);
                if points[b] == 0 || lengths[b] <= 0.0 {
                    return [0.0, 0.0];
                }
                let slope = sum / points[b] as f32;
                let one_way = sum / lengths[b];
                if slope < RIVER_SLOPE || one_way < ONE_WAY {
                    return [0.0, 0.0];
                }
                let speed = (RIVER_PACE * slope.sqrt()).clamp(RIVER_SPEEDS.0, RIVER_SPEEDS.1);
                [downhill[b][0] / sum * speed, downhill[b][1] / sum * speed]
            })
            .collect()
    }

    /// The widest body with a point in the samples from (`x0`, `z0`) to
    /// `cells` past them, if any.
    fn widest_in(&self, bodies: &Bodies, (x0, z0, cells): (usize, usize, usize)) -> Option<usize> {
        let first = |at: usize| at.div_ceil(self.step);
        let last = |at: usize, points: usize| ((at + cells) / self.step).min(points - 1);
        let mut widest: Option<usize> = None;
        for j in first(z0)..=last(z0, self.along) {
            for i in first(x0)..=last(x0, self.across) {
                let b = bodies.body[j * self.across + i];
                if b != NONE && widest.is_none_or(|w| bodies.reach[b as usize] > bodies.reach[w]) {
                    widest = Some(b as usize);
                }
            }
        }
        widest.or_else(|| {
            // A chunk smaller than the grid's step: its nearest point.
            let (i, j) = (
                (x0 / self.step).min(self.across - 1),
                (z0 / self.step).min(self.along - 1),
            );
            let b = bodies.body[j * self.across + i];
            (b != NONE).then_some(b as usize)
        })
    }
}

#[cfg(test)]
#[path = "sizes_tests.rs"]
mod tests;
