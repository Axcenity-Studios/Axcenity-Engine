//! The drawn water's waves on the CPU (advanced physics AP1c): the same
//! Gerstner waves `render/src/water.wgsl`'s vertex shader moves the
//! surface's corners by (`water_waves` with its eight corner waves), so
//! what floats on water with `WavePhysics` on rides the waves that are
//! drawn. Keep the two matching: a test in `player` (`water_waves_tests`)
//! runs the shader's function on the GPU and compares.
//!
//! Plain `f32` arithmetic in the shader's order, so the two agree to well
//! within a hundredth of a unit (they differ only in how a GPU rounds
//! `sin` and `cos`).

use crate::{Instance, Value};

/// Gravity for how fast waves of a length roll (`WATER_GRAVITY`).
const WATER_GRAVITY: f32 = 35.0;
/// How many waves the drawn surface's corners move by (`CORNER_WAVES`).
pub const CORNER_WAVES: usize = 8;
/// How many waves the corners' pinch is shared among (`PINCH_WAVES`).
const PINCH_WAVES: f32 = 7.0;
/// How many cells across the drawn water grid is (`WATER_GRID`): waves
/// shorter than four cells fade, as the grid can't show them.
pub const WATER_GRID: f32 = 64.0;

/// How many cells across a water tile is at most
/// (`render::water_tile`): a big body of water is drawn as tiles that are
/// finer near the camera (`scene`'s `water_lod`).
pub const TILE_CELLS: u32 = 32;

/// The finest grid spacing big water is drawn with (`scene`'s
/// `water_lod`, near the camera), for waves whose biggest is `length`
/// long: 0.08 of it, down to a whole power of two units from 1/8 to 4, so
/// the shortest wave the corners move by (about a third of the biggest)
/// spans at least four cells and isn't faded.
pub fn tile_cell(length: f32) -> f32 {
    let cell = (length * 0.08).clamp(0.125, 4.0);
    2f32.powf(cell.log2().floor())
}

/// The grid spacing water stretched over a surface `stretched` cells
/// wide (its width over [`WATER_GRID`]) is drawn with where it's finest:
/// stretched, while that's no more than twice [`tile_cell`]; else it's
/// drawn in tiles, finest near the camera.
pub fn drawn_cell(stretched: f32, length: f32) -> f32 {
    let finest = tile_cell(length);
    if stretched > 2.0 * finest {
        finest
    } else {
        stretched
    }
}

/// How a body of water's waves move: its `WaveHeight`, `WaveLength`,
/// `WaveSpeed`, `WaveDirection` and `WaveVariation`, and its swell's
/// `SwellHeight`, `SwellLength` and `SwellDirection`, kept to what the
/// renderer draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveLook {
    /// How high the biggest wave rises, units.
    pub height: f32,
    /// How long the biggest wave is, units (0.5 or more).
    pub length: f32,
    /// How fast they roll, a share of real waves' speed.
    pub speed: f32,
    /// Which way they roll, radians from +X toward +Z.
    pub direction: f32,
    /// 0 to 1: how much they differ from place to place.
    pub variation: f32,
    /// How high the long swell under them rises, units (0 for none).
    pub swell_height: f32,
    /// How long the swell's biggest wave is, units (1 or more).
    pub swell_length: f32,
    /// Which way the swell rolls, radians from +X toward +Z.
    pub swell_direction: f32,
}

impl Default for WaveLook {
    /// A Terrain's or WaterVolume's defaults (`class.rs`,
    /// `water_look_properties`).
    fn default() -> Self {
        WaveLook {
            height: 0.25,
            length: 12.0,
            speed: 1.0,
            direction: 0.0,
            variation: 0.6,
            swell_height: 0.0,
            swell_length: 160.0,
            swell_direction: 0.0,
        }
    }
}

impl WaveLook {
    /// `instance`'s waves, as `scene` reads them to draw (`water_look`).
    pub fn of(instance: &Instance) -> Self {
        let defaults = WaveLook::default();
        let number = |name: &str, otherwise: f32| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(otherwise)
        };
        WaveLook {
            height: number("WaveHeight", defaults.height).max(0.0),
            length: number("WaveLength", defaults.length).max(0.5),
            speed: number("WaveSpeed", defaults.speed).max(0.0),
            direction: number("WaveDirection", 0.0).to_radians(),
            variation: number("WaveVariation", defaults.variation).clamp(0.0, 1.0),
            swell_height: number("SwellHeight", defaults.swell_height).max(0.0),
            swell_length: number("SwellLength", defaults.swell_length).max(1.0),
            swell_direction: number("SwellDirection", 0.0).to_radians(),
        }
    }

    /// The most the waves can raise the surface above its rest, with room
    /// to spare: for bounds, so a point under a crest is looked at.
    pub fn reach(&self) -> f32 {
        // The swell's three heights sum to 1.44 of its biggest.
        let swell = self.swell_height * 1.44;
        if self.height <= 1e-6 {
            return swell;
        }
        // The eight corner waves' heights sum to under 3.3 of the biggest;
        // each swings up to 1 + (1.14 + 0.78) × variation (its patches and
        // its region), times a gust of at most 2 and a coupling of at most
        // 1.22.
        self.height * 3.3 * (1.0 + 1.92 * self.variation) * 2.0 * 1.22 + swell
    }

    /// The wave's height over world (`x`, `z`) at `time` seconds, above
    /// where the surface rests: the corner whose rest point the waves move
    /// to (`x`, `z`) is found by walking back along their sideways push.
    /// `cell` is the drawn grid's spacing there (0 for none), `calm` how
    /// much of the waves' and swell's height is kept.
    pub fn height_over(&self, x: f32, z: f32, time: f32, cell: f32, calm: f32) -> f32 {
        self.height_calmed(x, z, time, cell, [calm, calm])
    }

    /// [`height_over`](Self::height_over) over water `depth` units deep,
    /// which calms the waves ([`shore`](Self::shore)) and the swell
    /// ([`swell_shore`](Self::swell_shore)) each by its own height, as the
    /// vertex shader does.
    pub fn height_over_depth(&self, x: f32, z: f32, time: f32, cell: f32, depth: f32) -> f32 {
        self.height_calmed(
            x,
            z,
            time,
            cell,
            [self.shore(depth), self.swell_shore(depth)],
        )
    }

    fn height_calmed(&self, x: f32, z: f32, time: f32, cell: f32, calm: [f32; 2]) -> f32 {
        if (self.height <= 1e-6 && self.swell_height <= 1e-6) || calm[0].max(calm[1]) <= 0.0 {
            return 0.0;
        }
        let mut rest = [x, z];
        let mut offset = [0.0; 3];
        for _ in 0..6 {
            let at = waves(rest, time, self, CORNER_WAVES, cell);
            offset = std::array::from_fn(|a| {
                (at.offset[a] - at.swell[a]) * calm[0] + at.swell[a] * calm[1]
            });
            rest = [x - offset[0], z - offset[2]];
        }
        offset[1]
    }

    /// How much of the waves' height water `depth` units deep keeps
    /// (`water_shore`): none at the shore, all from about four times the
    /// waves' height down.
    pub fn shore(&self, depth: f32) -> f32 {
        smoothstep(0.0, (self.height * 4.0).max(0.2), depth)
    }

    /// How much of the swell water `depth` units deep keeps
    /// (`water_swell_shore`): none at the shore, all from about four times
    /// its height down. The waves keep their own calm ([`shore`](Self::shore)),
    /// so a swell doesn't flatten the chop over the shallows.
    pub fn swell_shore(&self, depth: f32) -> f32 {
        smoothstep(0.0, (self.swell_height * 4.0).max(0.2), depth)
    }
}

/// Where the waves move a point of the surface resting at `rest` (world X
/// and Z), and the surface's normal there (`Waves` in the shader).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveOffset {
    pub offset: [f32; 3],
    pub normal: [f32; 3],
    /// The swell's share of `offset`: the shore calms it on its own.
    pub swell: [f32; 3],
}

/// The first `count` waves at `rest`, `time` seconds in: `water_waves`
/// without the pixel-only ripples (`count` up to [`CORNER_WAVES`]).
// The shader's own literals (6.2831853, 0.7071), not the exact constants,
// so the two round alike.
#[allow(clippy::approx_constant)]
pub fn waves(rest: [f32; 2], time: f32, look: &WaveLook, count: usize, cell: f32) -> WaveOffset {
    const EVEN_TURNS: [f32; 11] = [
        0.0, 0.58, -0.87, 1.34, -0.29, 0.83, -1.12, 0.21, -1.93, 2.47, 0.94,
    ];
    const EVEN_LENGTHS: [f32; 11] = [
        1.0, 0.618, 0.407, 0.263, 0.527, 0.443, 0.377, 0.318, 0.131, 0.082, 0.051,
    ];
    const EVEN_HEIGHTS: [f32; 11] = [
        1.0, 0.54, 0.31, 0.19, 0.0, 0.0, 0.0, 0.0, 0.085, 0.052, 0.032,
    ];
    const SPREAD_TURNS: [f32; 11] = [
        0.0, 0.47, -0.61, 1.31, -0.29, 0.83, -1.12, 0.21, -1.07, 2.21, -2.63,
    ];
    const SPREAD_LENGTHS: [f32; 11] = [
        1.0, 0.853, 0.719, 0.613, 0.527, 0.443, 0.377, 0.318, 0.229, 0.157, 0.089,
    ];
    const SPREAD_HEIGHTS: [f32; 11] = [
        0.62, 0.55, 0.48, 0.42, 0.36, 0.31, 0.27, 0.23, 0.13, 0.075, 0.042,
    ];
    const MIXES: [f32; 11] = [
        0.0, 2.13, 4.07, 1.17, 5.81, 2.71, 3.67, 1.93, 5.23, 3.11, 0.67,
    ];
    const REGIONS: [f32; 11] = [
        0.0, 2.51, 4.4, 1.26, 5.65, 3.46, 0.63, 2.83, 1.88, 4.08, 5.03,
    ];

    let (swell_offset, swell_slope) = swell(rest, time, look, cell);
    if look.height <= 1e-6 {
        let normal = [-swell_slope[0], 1.0 - swell_slope[1], -swell_slope[2]];
        return WaveOffset {
            offset: swell_offset,
            normal: normalized(normal),
            swell: swell_offset,
        };
    }
    let count = count.min(CORNER_WAVES);
    let variation = look.variation.clamp(0.0, 1.0);
    let turns: [f32; 11] = std::array::from_fn(|i| mix(EVEN_TURNS[i], SPREAD_TURNS[i], variation));
    let lengths: [f32; 11] =
        std::array::from_fn(|i| mix(EVEN_LENGTHS[i], SPREAD_LENGTHS[i], variation));
    let heights: [f32; 11] =
        std::array::from_fn(|i| mix(EVEN_HEIGHTS[i], SPREAD_HEIGHTS[i], variation));

    let scale = 1.0 / (look.length * 3.0);
    let main = [look.direction.cos(), look.direction.sin()];
    let perp = [-main[1], main[0]];
    let t = time * look.speed;
    let drift_a = scale2(add2(scale2(main, 0.021), scale2(perp, 0.013)), t);
    let drift_b = scale2(sub2(scale2(main, 0.014), scale2(perp, 0.017)), t);
    let p_a = add2(scale2(rest, scale), drift_a);
    let p_b = add2(add2(scale2(rest, scale * 1.37), drift_b), [17.3, -9.1]);
    let swell_a = noise(p_a);
    let swell_b = noise(p_b);
    let warp_a = noise(add2(
        add2(scale2(rest, scale * 0.8), scale2(drift_a, 0.85)),
        [-31.7, 5.9],
    ));
    let warp_b = noise(add2(
        add2(scale2(rest, scale * 0.8), scale2(drift_b, 0.9)),
        [11.2, 43.5],
    ));
    let drift_c = scale2(add2(scale2(main, -0.009), scale2(perp, 0.019)), t);
    let meander = noise(add2(
        add2(scale2(rest, scale * 1.93), drift_c),
        [-7.4, 23.1],
    ));
    let gust_env =
        (1.0 + 1.25 * variation * (swell_a[0] * 0.8 + swell_b[0] * 0.2)).clamp(0.08, 2.0);
    // The wide regions and bend, seen from high up (`water_waves`).
    let wide = scale / 9.0;
    let drift_w = scale2(add2(scale2(main, 0.006), scale2(perp, 0.004)), t);
    let region_a = noise(add2(add2(scale2(rest, wide), drift_w), [41.3, -17.6]));
    let region_b = noise(add2(
        sub2(scale2(rest, wide * 1.21), drift_w),
        [-23.8, 37.1],
    ));
    let bend_a = noise(add2(
        add2(scale2(rest, wide * 1.3), scale2(drift_w, 0.5)),
        [8.6, 52.4],
    ));
    let bend_b = noise(add2(
        add2(scale2(rest, wide * 1.3), scale2(drift_w, 0.5)),
        [-47.2, -11.9],
    ));
    let bend_reach = 4.0 * look.length * variation;
    let bend = [bend_a[0] * bend_reach, bend_b[0] * bend_reach];
    let bend_dx = [
        bend_a[1] * (bend_reach * wide * 1.3),
        bend_b[1] * (bend_reach * wide * 1.3),
    ];
    let bend_dz = [
        bend_a[2] * (bend_reach * wide * 1.3),
        bend_b[2] * (bend_reach * wide * 1.3),
    ];
    let regional = 0.55 * variation;
    let swing = 1.6 * variation;
    let lowest = 0.1;
    let highest = (1.0 + swing + 0.78 * variation) * 1.1;
    let push = 0.9 * look.length * variation;
    let meander_push = 0.22 * look.length * variation;

    let mut offset = [0.0f32; 3];
    let mut normal = [0.0f32, 1.0, 0.0];
    let mut swell_lift = 0.0f32;
    for i in 0..count {
        let angle = look.direction + turns[i];
        let direction = [angle.cos(), angle.sin()];
        let wave_length = look.length * lengths[i];
        let base = look.height * heights[i] * fade(wave_length, cell);
        let k = 6.283_185_3 / wave_length;
        let speed = (WATER_GRAVITY * k).sqrt() * look.speed;
        let m = [MIXES[i].cos(), MIXES[i].sin()];
        let swell = [
            swell_a[0] * m[0] + swell_b[0] * m[1],
            swell_a[1] * m[0] + swell_b[1] * (m[1] * 1.37),
            swell_a[2] * m[0] + swell_b[2] * (m[1] * 1.37),
        ];
        let warp: [f32; 3] = std::array::from_fn(|c| {
            (warp_a[c] * m[0] - warp_b[c] * m[1]) * direction[0]
                + (warp_a[c] * m[1] + warp_b[c] * m[0]) * direction[1]
        });
        let m_sign = if i & 1 == 0 { 1.0 } else { -1.0 };
        let pushed = push * warp[0] + meander_push * m_sign * meander[0];
        let pushed_slope = [
            push * scale * 0.8 * warp[1] + meander_push * m_sign * scale * 1.93 * meander[1],
            push * scale * 0.8 * warp[2] + meander_push * m_sign * scale * 1.93 * meander[2],
        ];
        let couple = if i >= 2 {
            0.22 * variation * swell_lift.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let bent = direction[0] * bend[0] + direction[1] * bend[1];
        let bent_slope = [
            direction[0] * bend_dx[0] + direction[1] * bend_dx[1],
            direction[0] * bend_dz[0] + direction[1] * bend_dz[1],
        ];
        let phase = k * (direction[0] * rest[0] + direction[1] * rest[1] + pushed + bent)
            - speed * time
            + i as f32 * 1.7
            + couple * 0.6;
        let along = [
            k * (direction[0] + pushed_slope[0] + bent_slope[0]),
            k * (direction[1] + pushed_slope[1] + bent_slope[1]),
        ];
        let r = [REGIONS[i].cos(), REGIONS[i].sin()];
        let region = regional * (region_a[0] * r[0] + region_b[0] * r[1]);
        let region_slope = [
            regional * (region_a[1] * (wide * r[0]) + region_b[1] * (wide * 1.21 * r[1])),
            regional * (region_a[2] * (wide * r[0]) + region_b[2] * (wide * 1.21 * r[1])),
        ];
        let raw = (1.0 + swing * swell[0] * 0.7071 + region) * gust_env * (1.0 + couple);
        let amount = raw.max(lowest);
        let amount_slope = if raw > lowest {
            let f = gust_env * (1.0 + couple);
            [
                (swing * swell[1] * 0.7071 * scale + region_slope[0]) * f,
                (swing * swell[2] * 0.7071 * scale + region_slope[1]) * f,
            ]
        } else {
            [0.0, 0.0]
        };
        let height = base * amount;
        let kh = k * height;
        let pinch = (0.6 / (k * base * highest * PINCH_WAVES).max(1e-6)).min(1.0);
        let (s, c) = phase.sin_cos();
        offset[0] += direction[0] * pinch * height * c;
        offset[1] += height * s;
        offset[2] += direction[1] * pinch * height * c;
        if i < 2 {
            swell_lift += s * heights[i];
        }
        let slope = [
            height * c * along[0] + base * s * amount_slope[0],
            height * c * along[1] + base * s * amount_slope[1],
        ];
        normal[0] -= slope[0];
        normal[1] -= pinch * kh * s;
        normal[2] -= slope[1];
    }
    for axis in 0..3 {
        offset[axis] += swell_offset[axis];
        normal[axis] -= swell_slope[axis];
    }
    WaveOffset {
        offset,
        normal: normalized(normal),
        swell: swell_offset,
    }
}

/// How much of a wave `wave_length` long the corners of a grid `cell`
/// apart show (`water_fade`, not for pixels): all from four cells, none
/// from two.
fn fade(wave_length: f32, cell: f32) -> f32 {
    ((wave_length / cell.max(1e-6) - 2.0) * 0.5).clamp(0.0, 1.0)
}

/// The long swell under the waves at `rest` (`water_swell`): its offset,
/// and the slopes of its height along x and z with its pinch's (y).
#[allow(clippy::approx_constant)]
fn swell(rest: [f32; 2], time: f32, look: &WaveLook, cell: f32) -> ([f32; 3], [f32; 3]) {
    const LENGTHS: [f32; 3] = [1.0, 0.79, 0.61];
    const HEIGHTS: [f32; 3] = [0.62, 0.48, 0.34];
    const TURNS: [f32; 3] = [0.0, 0.21, -0.33];
    const PHASES: [f32; 3] = [0.0, 2.3, 4.1];
    let mut offset = [0.0f32; 3];
    let mut slope = [0.0f32; 3];
    if look.swell_height <= 1e-6 {
        return (offset, slope);
    }
    for i in 0..3 {
        let angle = look.swell_direction + TURNS[i];
        let direction = [angle.cos(), angle.sin()];
        let wave_length = look.swell_length * LENGTHS[i];
        let height = look.swell_height * HEIGHTS[i] * fade(wave_length, cell);
        let k = 6.283_185_3 / wave_length;
        let speed = (WATER_GRAVITY * k).sqrt() * look.speed;
        let phase =
            k * (direction[0] * rest[0] + direction[1] * rest[1]) - speed * time + PHASES[i];
        let pinch = 0.25 / (k * look.swell_height * 1.44).max(1.0);
        let (s, c) = phase.sin_cos();
        offset[0] += direction[0] * pinch * height * c;
        offset[1] += height * s;
        offset[2] += direction[1] * pinch * height * c;
        slope[0] += height * c * k * direction[0];
        slope[1] += pinch * k * height * s;
        slope[2] += height * c * k * direction[1];
    }
    (offset, slope)
}

fn normalized(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|n| n / length.max(1e-12))
}

/// A number from -1 to 1 for each corner of the noise lattice
/// (`water_hash`).
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    h as f32 * (2.0 / 4_294_967_295.0) - 1.0
}

/// Smooth value noise at `p` (`water_noise`): its value and how fast it
/// changes along x and y.
fn noise(p: [f32; 2]) -> [f32; 3] {
    let cell = [p[0].floor(), p[1].floor()];
    let f = [p[0] - cell[0], p[1] - cell[1]];
    let (cx, cy) = (cell[0] as i32, cell[1] as i32);
    let u = f.map(|f| f * f * f * (f * (f * 6.0 - 15.0) + 10.0));
    let du = f.map(|f| 30.0 * f * f * (f * (f - 2.0) + 1.0));
    let a = hash(cx, cy);
    let b = hash(cx.wrapping_add(1), cy);
    let c = hash(cx, cy.wrapping_add(1));
    let d = hash(cx.wrapping_add(1), cy.wrapping_add(1));
    let k1 = b - a;
    let k2 = c - a;
    let k4 = a - b - c + d;
    [
        a + k1 * u[0] + k2 * u[1] + k4 * u[0] * u[1],
        du[0] * (k1 + k4 * u[1]),
        du[1] * (k2 + k4 * u[0]),
    ]
}

/// WGSL's `mix`.
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

/// WGSL's `smoothstep`.
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn add2(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub2(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn scale2(a: [f32; 2], s: f32) -> [f32; 2] {
    [a[0] * s, a[1] * s]
}

#[cfg(test)]
#[path = "waves_tests.rs"]
mod tests;
