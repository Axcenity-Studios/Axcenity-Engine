//! The stone of the Coast tool's cliff blocks (`cliff_face`): colour,
//! normal and occlusion-roughness maps for one square of rock face,
//! [`cliff_face::TILE`](crate::cliff_face::TILE) units across, repeating
//! both ways. The face is split into thin slabs (a hand to a metre wide)
//! by near-vertical fractures, each slab broken across here and there and
//! standing a little in or out of its neighbours, so a block's flat face
//! reads as fractured rock. The colour keeps a photograph's grain (its
//! fine detail over its own blur) but not its blotches. Behavior:
//! `docs/terrain.md`.

use crate::rng::Rng;

/// The maps' layout version: part of their file names, so a project
/// keeps older blocks' maps and new blocks get these.
pub const STONE_VERSION: u32 = 2;

/// Units of rock face the maps cover, both ways.
const SPAN: f32 = crate::cliff_face::TILE;
/// A fracture's depth, in units.
const CRACK_DEEP: f32 = 0.12;
/// How far a slab stands in or out of its neighbours, in units.
const SLAB_STEP: f32 = 0.05;
/// The mean brightness of the stone before its material's tint.
const BASE: f32 = 0.66;

/// The maps, each `size` × `size` pixels, row by row from the top.
pub struct StoneMaps {
    pub size: usize,
    pub color: Vec<[u8; 3]>,
    /// Tangent space, green up (glTF's).
    pub normal: Vec<[u8; 3]>,
    /// glTF's occlusion, roughness and metalness.
    pub orm: Vec<[u8; 3]>,
}

/// A photograph to take the grain from: `width` × `height` RGB pixels.
pub struct Photo<'a> {
    pub rgb: &'a [u8],
    pub width: usize,
    pub height: usize,
}

/// One slab between two fractures.
struct Slab {
    /// Its left fracture's place across the map (pixels) at the top, and
    /// how it wanders down the map: amount (pixels) and waves a repeat.
    left: f32,
    wander: f32,
    waves: f32,
    phase: f32,
    /// Its left fracture's width, in pixels, and how it swells and
    /// narrows (to nothing in places) down the map.
    crack: f32,
    swell: [f32; 2],
    /// Its left fracture's small jags: phases of three finer waves.
    jags: [f32; 3],
    /// Rows (pixels, at its left edge) where it breaks across, and how
    /// each slants (rows a pixel across).
    breaks: Vec<(f32, f32)>,
    /// Each piece's step out (units) and tilt across (units a unit),
    /// between its breaks (one more than them).
    pieces: Vec<(f32, f32)>,
    /// Its colour's own share, about 1.
    tint: f32,
    /// A hairline fracture down it, part way across (0 to 1), if any.
    hairline: Option<f32>,
}

/// The stone's maps at `size` pixels a side (a power of two, at least
/// 64), with `photo`'s grain when given. The same every time.
pub fn stone_maps(size: usize, photo: Option<&Photo>) -> StoneMaps {
    let n = size as f32;
    let px = SPAN / n;
    let slabs = slabs(n);
    let grain_of = grain(size, photo);
    let mut heights = vec![0.0f32; size * size];
    let mut cavity = vec![0.0f32; size * size];
    let mut tints = vec![1.0f32; size * size];
    for row in 0..size {
        let y = row as f32;
        // Each fracture's place on this row.
        let wave = |count: f32, phase: f32| (std::f32::consts::TAU * (y / n * count + phase)).sin();
        let edges: Vec<f32> = slabs
            .iter()
            .map(|s| {
                s.left
                    + s.wander * wave(s.waves, s.phase)
                    + 1.4 * wave(11.0, s.jags[0])
                    + 0.8 * wave(23.0, s.jags[1])
                    + 0.5 * wave(41.0, s.jags[2])
            })
            .collect();
        // Each fracture's width on this row: swelling, narrowing, gone.
        let cracks: Vec<f32> = slabs
            .iter()
            .map(|s| {
                let swell = 0.55 + 0.45 * wave(5.0, s.swell[0]) + 0.3 * wave(13.0, s.swell[1]);
                s.crack * swell.clamp(0.0, 1.3)
            })
            .collect();
        for col in 0..size {
            let x = col as f32;
            // The slab this pixel is on: the last fracture left of it,
            // round the repeat.
            let (k, from) = (0..slabs.len())
                .map(|k| (k, (x - edges[k]).rem_euclid(n)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap_or((0, 0.0));
            let slab = &slabs[k];
            let next = (k + 1) % slabs.len();
            let width = (edges[next] - edges[k]).rem_euclid(n).max(1.0);
            let to = width - from;
            // Which piece of it, between its breaks across.
            let piece = slab
                .breaks
                .iter()
                .filter(|&&(at, slant)| y >= at + slant * from)
                .count();
            let (step, tilt) = slab.pieces[piece.min(slab.pieces.len() - 1)];
            let mut groove = crack_groove(from, cracks[k]).max(crack_groove(to, cracks[next]));
            for &(at, slant) in &slab.breaks {
                let jag = 1.2 * (std::f32::consts::TAU * (from / n * 17.0 + at / n)).sin();
                let d = (y - (at + slant * from + jag)).abs();
                groove = groove.max(0.7 * crack_groove(d, slab.crack * 0.7));
            }
            if let Some(share) = slab.hairline {
                let d = (from - width * share).abs();
                groove = groove.max(0.45 * crack_groove(d, 1.2));
            }
            let i = row * size + col;
            let grain = grain_of[i];
            // Fine layering down the slab.
            let striae = striae(x, y, size);
            heights[i] =
                step + tilt * from * px - groove * CRACK_DEEP + grain.1 * 0.002 + striae * 0.004;
            cavity[i] = groove;
            tints[i] = slab.tint * (1.0 + 0.05 * striae);
        }
    }
    let mut color = Vec::with_capacity(size * size);
    let mut normal = Vec::with_capacity(size * size);
    let mut orm = Vec::with_capacity(size * size);
    let at = |row: usize, col: usize| heights[(row % size) * size + col % size];
    for row in 0..size {
        for col in 0..size {
            let i = row * size + col;
            // Slopes in units a unit, from the neighbours either side.
            let dx = (at(row, col + 1) - at(row, col + size - 1)) / (2.0 * px);
            let dy = (at(row + 1, col) - at(row + size - 1, col)) / (2.0 * px);
            // Green up: a slope down the rows tilts the normal down.
            let v = glam::Vec3::new(-dx, dy, 1.0).normalize();
            normal.push(v.to_array().map(|c| to_byte(c * 0.5 + 0.5)));
            let (detail, fine) = grain_of[i];
            let shade = BASE * tints[i] * (1.0 - 0.55 * cavity[i]);
            color.push(detail.map(|c| to_byte(shade * c)));
            let occlusion = 1.0 - 0.6 * cavity[i];
            let roughness = 0.88 + 0.08 * fine;
            orm.push([to_byte(occlusion), to_byte(roughness), 0]);
        }
    }
    StoneMaps {
        size,
        color,
        normal,
        orm,
    }
}

/// Fine layering running down the map at (`x`, `y`) pixels of a map
/// `size` wide, -1 to 1: noise stretched forty times down it.
fn striae(x: f32, y: f32, size: usize) -> f32 {
    let (cells_x, cells_y) = ((size / 6).max(4), 4);
    let cx = x / size as f32 * cells_x as f32;
    let cy = y / size as f32 * cells_y as f32;
    let corner = |i: usize, j: usize| {
        Rng::new(0xC11F_5704, ((j % cells_y) * cells_x + i % cells_x) as u64).range(-1.0, 1.0)
    };
    let (i, j) = (cx.floor() as usize, cy.floor() as usize);
    let (fx, fy) = (cx.fract(), cy.fract());
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let top = corner(i, j) + (corner(i + 1, j) - corner(i, j)) * sx;
    let bottom = corner(i, j + 1) + (corner(i + 1, j + 1) - corner(i, j + 1)) * sx;
    top + (bottom - top) * sy
}

/// A fracture's depth share at `d` pixels from its middle, `width` wide.
fn crack_groove(d: f32, width: f32) -> f32 {
    let t = (d / width.max(0.5)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

fn to_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The slabs across a map `n` pixels wide: mostly narrow, a few wide.
fn slabs(n: f32) -> Vec<Slab> {
    let unit = n / SPAN;
    let mut widths = Vec::new();
    let mut rng = Rng::new(0xC11F_5701, 0);
    let mut sum = 0.0;
    while sum < n {
        let r = rng.unit();
        let width = (0.25 + 1.4 * r * r) * unit;
        widths.push(width);
        sum += width;
    }
    // Squeezed to fill the repeat exactly.
    let squeeze = n / sum;
    let mut left = 0.0;
    widths
        .iter()
        .enumerate()
        .map(|(k, &width)| {
            let width = width * squeeze;
            let mut rng = Rng::new(0xC11F_5702, k as u64);
            let count = rng.below(4);
            let mut breaks: Vec<(f32, f32)> = (0..count)
                .map(|_| (rng.range(0.0, n), rng.range(-0.15, 0.15)))
                .collect();
            breaks.sort_by(|a, b| a.0.total_cmp(&b.0));
            let pieces = (0..=count)
                .map(|_| (rng.range(-1.0, 1.0) * SLAB_STEP, rng.range(-0.03, 0.03)))
                .collect();
            let slab = Slab {
                left,
                wander: rng.range(2.0, 0.012 * n),
                waves: 1.0 + rng.below(2) as f32,
                phase: rng.unit(),
                crack: rng.range(0.1, 0.4) * unit * 0.1,
                swell: [rng.unit(), rng.unit()],
                jags: [rng.unit(), rng.unit(), rng.unit()],
                breaks,
                pieces,
                tint: rng.range(0.9, 1.1),
                hairline: (width > unit * 0.6 && rng.unit() < 0.7).then(|| rng.range(0.3, 0.7)),
            };
            left += width;
            slab
        })
        .collect()
}

/// Each pixel's colour detail (about 1 a channel: the photograph's fine
/// detail over its own blur, or 1 without one) and a fine grain (-1 to 1).
fn grain(size: usize, photo: Option<&Photo>) -> Vec<([f32; 3], f32)> {
    let fine = |x: usize, y: usize| {
        let mut rng = Rng::new(0xC11F_5703, (y * size + x) as u64);
        rng.range(-1.0, 1.0)
    };
    let Some(photo) = photo.filter(|p| p.width > 0 && p.height > 0) else {
        return (0..size * size)
            .map(|i| ([1.0; 3], fine(i % size, i / size)))
            .collect();
    };
    // The photograph sampled onto the map (repeating), then its blur over
    // about a fifth of a unit.
    let sample: Vec<[f32; 3]> = (0..size * size)
        .map(|i| {
            let (x, y) = (i % size, i / size);
            let px = x * photo.width / size;
            let py = y * photo.height / size;
            let j = (py * photo.width + px) * 3;
            [0, 1, 2].map(|c| f32::from(photo.rgb.get(j + c).copied().unwrap_or(128)) / 255.0)
        })
        .collect();
    let radius = (size as f32 / SPAN * 0.08).max(2.0) as usize;
    let blurred = box_blur(&sample, size, radius);
    sample
        .iter()
        .zip(&blurred)
        .enumerate()
        .map(|(i, (s, b))| {
            let detail =
                [0, 1, 2].map(|c| 1.0 + ((s[c] / b[c].max(0.02)).clamp(0.75, 1.25) - 1.0) * 0.8);
            let luma = (detail[0] + detail[1] + detail[2]) / 3.0;
            // Mostly its brightness, a little of its hue.
            let detail = detail.map(|c| luma + (c - luma) * 0.4);
            (
                detail,
                ((luma - 1.0) * 3.0).clamp(-1.0, 1.0) * 0.5 + fine(i % size, i / size) * 0.5,
            )
        })
        .collect()
}

/// A box blur `radius` pixels each way, round the repeat (two passes).
fn box_blur(pixels: &[[f32; 3]], size: usize, radius: usize) -> Vec<[f32; 3]> {
    let span = (2 * radius + 1) as f32;
    let pass = |from: &[[f32; 3]], across: bool| -> Vec<[f32; 3]> {
        let mut out = vec![[0.0; 3]; size * size];
        for line in 0..size {
            let index = |t: usize| {
                let t = t % size;
                if across {
                    line * size + t
                } else {
                    t * size + line
                }
            };
            let mut sum = [0.0f32; 3];
            for t in (size - radius)..(size + radius + 1) {
                for c in 0..3 {
                    sum[c] += from[index(t)][c];
                }
            }
            for t in 0..size {
                out[index(t)] = sum.map(|s| s / span);
                let (add, drop) = (index(t + radius + 1), index(t + size - radius));
                for c in 0..3 {
                    sum[c] += from[add][c] - from[drop][c];
                }
            }
        }
        out
    };
    pass(&pass(pixels, true), false)
}

#[cfg(test)]
#[path = "cliff_stone_tests.rs"]
mod tests;
