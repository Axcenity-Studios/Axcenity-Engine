//! Riprap: rough stone laid down an embankment's sides, from the road's
//! edge to where the side meets the ground, as a causeway over wetland or
//! shallow water has.
//!
//! Apply fills an embankment's sides from the road's edge down 1 unit in
//! [`SKIRT_RUN`] to the ground. The stone lies on that slope: its foot is
//! found where the ground stands above the slope, so it's the same
//! before Apply (the slope meets the old ground) and after it (the ground
//! leaves the slope there).
//!
//! Over that bedding lie loose stones grown by the debris generator (a few
//! of its rocks, made once and reused), scattered down the slope and in a
//! row of bigger ones along its foot.

use std::sync::OnceLock;

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::shapes::{Frame, frame_at, loft};
use super::{ground_beside, piece, put};
use crate::debris::{DebrisMesh, DebrisRecipe, Detail, Environment, Kind};
use crate::elevation::{LONGEST_SKIRT, SKIRT_RUN};
use crate::paths::PathSettings;
use crate::roads::Piece;

/// Strips the bedding is laid in down the slope, so it can be rough
/// (the stones over it hide most of it).
const STRIPS: usize = 4;
/// Units the stone stands above the slope and reaches under it.
const ABOVE: f64 = 0.5;
const UNDER: f64 = 0.5;
/// The most units a stone's corner is moved.
const ROUGH: f64 = 0.35;
/// The least slope (units out) worth laying stone on.
const SHORTEST: f64 = 1.0;
/// Units the ground may stand above the slope and still be on it.
const ON_SLOPE: f64 = 0.2;

/// How many different stones there are, and how far apart (units) their
/// places are along the road and out down the slope (each other row
/// shifted half a place along): close enough for neighbours to touch
/// and overlap, so no slope shows between them.
const STONE_LOOKS: u64 = 6;
const ALONG_STEP: f64 = 2.4;
const OUT_STEP: f64 = 1.9;
/// Stones' sizes (their longest side) on the slope and along its foot.
const SLOPE_STONES: (f64, f64) = (2.6, 3.4);
const FOOT_STONES: (f64, f64) = (3.0, 4.0);
/// The share of a stone's height sunk into the slope.
const SUNK: f64 = 0.35;
/// The most stones a road lays (each about a hundred triangles).
const MOST_STONES: usize = 6000;

/// The bedding under the stones, dark as the gaps between them are.
const RIPRAP: Color3 = Color3::new(0.34, 0.33, 0.31);
const STONES: Color3 = Color3::new(0.55, 0.54, 0.51);

/// The debris generator's rocks, each its simplest copy fitted into a unit
/// box round the origin, longest side 1: made once.
fn stone_shapes() -> &'static [DebrisMesh] {
    static SHAPES: OnceLock<Vec<DebrisMesh>> = OnceLock::new();
    SHAPES.get_or_init(|| {
        (0..STONE_LOOKS)
            .map(|seed| {
                let mut recipe = DebrisRecipe::new(Kind::Rock, Environment::Forest);
                recipe.seed = seed + 1;
                recipe.detail = Detail::Low;
                let rock = crate::debris::generate(&recipe);
                let mut mesh = rock.levels.last().cloned().unwrap_or_default();
                let (low, high) = mesh.positions.iter().fold(
                    ([f32::MAX; 3], [f32::MIN; 3]),
                    |(mut low, mut high), p| {
                        for k in 0..3 {
                            low[k] = low[k].min(p[k]);
                            high[k] = high[k].max(p[k]);
                        }
                        (low, high)
                    },
                );
                let longest = (0..3).map(|k| high[k] - low[k]).fold(1e-6, f32::max);
                for p in &mut mesh.positions {
                    for k in 0..3 {
                        p[k] = (p[k] - (low[k] + high[k]) / 2.0) / longest;
                    }
                }
                mesh
            })
            .collect()
    })
}

/// A number from 0 to 1 for the stone place (`side`, `i`, `j`) and what
/// it's for (`k`), the same every time.
fn roll(side: u64, i: i64, j: i64, k: u64) -> f64 {
    let mut h = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (j as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (side * 8 + k).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Adds stone `shape`, `size` across, turned `turn` round the slope's
/// up, to `body`: its middle at `at`, with the slope's `out` (down it),
/// `up` (out of it) and `way` (along the road).
fn add_stone(
    body: &mut Body,
    shape: &DebrisMesh,
    size: f64,
    turn: f64,
    at: DVec3,
    axes: [DVec3; 3],
) {
    let [out, up, way] = axes;
    let (sin, cos) = turn.sin_cos();
    // Turned round its up, then laid on the slope's axes.
    let place = |p: [f32; 3]| {
        let (x, y, z) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        out * (x * cos - z * sin) + up * y + way * (x * sin + z * cos)
    };
    let base = body.positions.len() as u32;
    for (p, n) in shape.positions.iter().zip(&shape.normals) {
        let w = at + place(*p) * size;
        let normal = place(*n).normalize_or_zero();
        body.positions.push([w.x as f32, w.y as f32, w.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([(w.x * 0.25) as f32, (w.z * 0.25) as f32]);
    }
    body.indices.extend(shape.indices.iter().map(|&i| i + base));
}

/// Lays riprap down each side of the fill `run` (frames along the road,
/// in order) into `out`.
pub(super) fn riprap(
    path: &PathSettings,
    run: &[Frame],
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    let span = f64::from(path.span());
    let edge = f64::from(path.ground_offset(path.span()));
    let run_per_up = f64::from(SKIRT_RUN);
    let (mut laid, mut body) = (0, Body::default());
    for sign in [1.0, -1.0] {
        // How far out each frame's slope reaches before meeting the
        // ground.
        let reach: Vec<f64> = run
            .iter()
            .map(|f| {
                let top = f.at.y + edge;
                let mut out_by = 0.0;
                while out_by < f64::from(LONGEST_SKIRT) {
                    let slope = top - out_by / run_per_up;
                    match ground_beside(ground, f, sign * (span + out_by), 0.0) {
                        Some(g) if g > slope + ON_SLOPE => break,
                        None => break,
                        _ => out_by += 1.0,
                    }
                }
                out_by
            })
            .collect();
        // Smoothed along the road so the stone's foot doesn't jump.
        let smooth: Vec<f64> = (0..reach.len())
            .map(|k| {
                let window = &reach[k.saturating_sub(2)..=(k + 2).min(reach.len() - 1)];
                if reach[k] < SHORTEST {
                    0.0
                } else {
                    window.iter().sum::<f64>() / window.len() as f64
                }
            })
            .collect();
        let mut k = 0;
        while k < run.len() {
            if smooth[k] < SHORTEST {
                k += 1;
                continue;
            }
            let start = k;
            while k < run.len() && smooth[k] >= SHORTEST {
                k += 1;
            }
            if k - start < 2 {
                continue;
            }
            let frames = &run[start..k];
            for strip in 0..STRIPS {
                let sections: Vec<Vec<DVec2>> = frames
                    .iter()
                    .zip(&smooth[start..k])
                    .map(|(_, &reach)| {
                        let at = |t: f64| {
                            // From the road's edge (its top kept under
                            // it) to a little past the foot.
                            let out_by = 0.2 + (reach + 0.6) * t;
                            let x = span + out_by;
                            let y = edge
                                - out_by / run_per_up
                                - if t == 0.0 { ABOVE + 0.1 } else { 0.0 };
                            (x * sign, y)
                        };
                        let t0 = strip as f64 / STRIPS as f64;
                        let t1 = (strip + 1) as f64 / STRIPS as f64;
                        let (x0, y0) = at(t0);
                        let (x1, y1) = at(t1);
                        vec![
                            DVec2::new(x0, y0 - UNDER),
                            DVec2::new(x1, y1 - UNDER),
                            DVec2::new(x1, y1 + ABOVE),
                            DVec2::new(x0, y0 + ABOVE),
                        ]
                    })
                    .collect();
                put(
                    out,
                    piece(
                        "Riprap",
                        loft(frames, &sections, ROUGH),
                        Material::Slate,
                        RIPRAP,
                    ),
                );
            }
            stones(
                span,
                edge,
                sign,
                frames,
                &smooth[start..k],
                &mut laid,
                &mut body,
            );
        }
    }
    if !body.positions.is_empty() {
        put(
            out,
            Piece {
                collides: false,
                ..piece("RiprapStones", body, Material::Slate, STONES)
            },
        );
    }
}

/// Scatters loose stones down the slope beside `frames` (`reach` units
/// out at each before the ground; `edge` the road's edge over its line,
/// `span` out from it, on the side `sign`) into `body`, and a row of
/// bigger ones along its foot, while fewer than [`MOST_STONES`] are
/// `laid`.
fn stones(
    span: f64,
    edge: f64,
    sign: f64,
    frames: &[Frame],
    reach: &[f64],
    laid: &mut usize,
    body: &mut Body,
) {
    let shapes = stone_shapes();
    if shapes.is_empty() {
        return;
    }
    let run_per_up = f64::from(SKIRT_RUN);
    let fall = (run_per_up * run_per_up + 1.0).sqrt();
    let side = u64::from(sign < 0.0);
    let (first, last) = (frames[0].along, frames[frames.len() - 1].along);
    let mut i = (first / ALONG_STEP).ceil() as i64;
    while (i as f64) * ALONG_STEP < last && *laid < MOST_STONES {
        let along = i as f64 * ALONG_STEP;
        let f = frame_at(frames, along);
        // The reach here, between the frames either side.
        let k = frames
            .iter()
            .position(|g| g.along >= along)
            .unwrap_or(frames.len() - 1);
        let reach = reach[k];
        let outward = f.right * sign;
        let axes = [
            (outward * run_per_up - DVec3::Y) / fall,
            (outward + DVec3::Y * run_per_up) / fall,
            f.way,
        ];
        let rows = (reach / OUT_STEP).floor() as i64;
        for j in 0..=rows {
            let foot = j == rows;
            let (least, most) = if foot { FOOT_STONES } else { SLOPE_STONES };
            let size = least + (most - least) * roll(side, i, j, 1);
            let out_by = if foot {
                reach - 0.2 * size
            } else {
                (j as f64 + 0.5 + (roll(side, i, j, 2) - 0.5) * 0.4) * OUT_STEP
            };
            let stagger = if j % 2 == 1 { 0.5 } else { 0.0 };
            let shift = (stagger + (roll(side, i, j, 3) - 0.5) * 0.3) * ALONG_STEP;
            let surface = f.moved(shift).point(
                sign * (span + out_by.max(0.6)),
                edge - out_by.max(0.6) / run_per_up,
            );
            let shape =
                &shapes[(roll(side, i, j, 4) * shapes.len() as f64) as usize % shapes.len()];
            // Its middle over the slope by its half height, less what's sunk.
            let half_up = 0.3 * size;
            let at = surface + axes[1] * half_up * (1.0 - 2.0 * SUNK);
            let turn = roll(side, i, j, 5) * std::f64::consts::TAU;
            add_stone(body, shape, size, turn, at, axes);
            *laid += 1;
        }
        i += 1;
    }
}
