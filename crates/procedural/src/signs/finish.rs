//! The metal finishes a sign is made of, as small repeating pictures: a
//! plate's brushed mill-finish aluminium back, and hot-dip galvanized
//! steel's spangle (its crystals' facets catching the light each its own
//! way) for posts and hardware, with a punched post's holes cut out.
//! Each is made once, the same every time.

use axcenity_assets::Image;
use std::sync::{Arc, OnceLock};

/// A number from 0 to 1 for the whole numbers `x`, `y` and `seed`, the
/// same every time.
pub(crate) fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// Brushed aluminium, `n` pixels square: streaks along X (a plate's back
/// is brushed across), each row a little lighter or darker than the next,
/// grey in sRGB.
fn brushed(n: usize) -> Image {
    let mut rgba = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            // Streaks: each row's own shade, drifting slowly along it.
            let row = hash(0, y as i32, 3);
            let drift = {
                let cell = (x * 8 / n) as i32;
                let t = (x * 8 % n) as f32 / n as f32;
                let (a, b) = (hash(cell, y as i32, 5), hash((cell + 1) % 8, y as i32, 5));
                a + (b - a) * t
            };
            let grain = hash(x as i32, y as i32, 7);
            let v = 0.72 + row * 0.04 + drift * 0.025 + grain * 0.015;
            let c = (v * 255.0) as u8;
            rgba.extend([c, c, c.saturating_add(3), 255]);
        }
    }
    Image::new(n as u32, n as u32, rgba)
}

/// Galvanized steel's spangle, `n` pixels square holding `cells` crystals
/// across (it repeats seamlessly); with `hole` (a fraction of the square
/// across), a round hole in its middle cut out (alpha 0).
fn spangle(n: usize, cells: i32, hole: Option<f32>) -> Image {
    // Each cell's crystal: where it is in its cell, its shade and which
    // way its facets run.
    let crystal = |cx: i32, cy: i32| {
        let (wx, wy) = (cx.rem_euclid(cells), cy.rem_euclid(cells));
        (
            cx as f32 + 0.15 + hash(wx, wy, 11) * 0.7,
            cy as f32 + 0.15 + hash(wx, wy, 13) * 0.7,
            hash(wx, wy, 17),
            hash(wx, wy, 19) * std::f32::consts::PI,
        )
    };
    let mut rgba = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = (
                (x as f32 + 0.5) / n as f32 * cells as f32,
                (y as f32 + 0.5) / n as f32 * cells as f32,
            );
            let (cu, cv) = (u.floor() as i32, v.floor() as i32);
            // The nearest crystal, and how near the next is (the seam).
            let (mut best, mut second, mut found) = (f32::MAX, f32::MAX, (0.0, 0.0, 0.5, 0.0));
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let c = crystal(cu + dx, cv + dy);
                    let d = (c.0 - u).powi(2) + (c.1 - v).powi(2);
                    if d < best {
                        second = best;
                        best = d;
                        found = c;
                    } else if d < second {
                        second = d;
                    }
                }
            }
            let (_, _, shade, facet) = found;
            // Fine dendrite lines inside each crystal, along its facets.
            let along = (u - found.0) * facet.cos() + (v - found.1) * facet.sin();
            let lines = ((along * 14.0).sin() * 0.5 + 0.5) * 0.04;
            let seam = if second.sqrt() - best.sqrt() < 0.04 {
                -0.08
            } else {
                0.0
            };
            let speck = hash(x as i32, y as i32, 23) * 0.03;
            let value = (0.64 + shade * 0.14 + lines + seam + speck).clamp(0.0, 1.0);
            let alpha = match hole {
                Some(across) => {
                    let (dx, dy) = (
                        (x as f32 + 0.5) / n as f32 - 0.5,
                        (y as f32 + 0.5) / n as f32 - 0.5,
                    );
                    if (dx * dx + dy * dy).sqrt() < across / 2.0 {
                        0
                    } else {
                        255
                    }
                }
                None => 255,
            };
            let c = (value * 255.0) as u8;
            rgba.extend([c, c.saturating_add(2), c.saturating_add(4), alpha]);
        }
    }
    Image::new(n as u32, n as u32, rgba)
}

/// Brushed aluminium, a foot of a plate's back a copy.
pub(crate) fn aluminium_back() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(brushed(256))).clone()
}

/// Galvanized spangle, four inches a copy.
pub(crate) fn galvanized() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(spangle(256, 8, None))).clone()
}

/// Galvanized spangle as bare zinc weathers to on farm gates and rural
/// mailboxes, four inches a copy: the same crystals faded to a faint
/// mottle (a third of their contrast round their mean shade).
pub(crate) fn weathered_galvanized() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        let fresh = galvanized();
        let rgba = fresh.rgba();
        let pixels = rgba.len() / 4;
        let mean = |c: usize| {
            rgba.iter()
                .skip(c)
                .step_by(4)
                .map(|&v| f32::from(v))
                .sum::<f32>()
                / pixels as f32
        };
        let means = [mean(0), mean(1), mean(2)];
        let faded = rgba
            .chunks(4)
            .flat_map(|p| {
                let fade = |c: usize| (means[c] + (f32::from(p[c]) - means[c]) / 3.0) as u8;
                [fade(0), fade(1), fade(2), p[3]]
            })
            .collect();
        Arc::new(Image::new(fresh.width, fresh.height, faded))
    })
    .clone()
}

/// An inch of a punched post's wall: galvanized, a hole 3/8 in across in
/// its middle (7/16 in on a square tube).
pub(crate) fn punched(square: bool) -> Arc<Image> {
    static MADE: OnceLock<[Arc<Image>; 2]> = OnceLock::new();
    MADE.get_or_init(|| [0.375, 0.4375].map(|across| Arc::new(spangle(64, 2, Some(across)))))
        [usize::from(square)]
    .clone()
}
