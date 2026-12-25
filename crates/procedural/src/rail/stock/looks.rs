//! Pictures a car's saloon is drawn with: the seats' moquette and the
//! floor's flecked vinyl. Each is one texture tile (four units, 1.4 m, as
//! [`shapes`](crate::street_kit::shapes) lays its faces' texture), made
//! once and the same every time. The moquette is our own: a deep blue
//! weave with a small diamond lattice and dots, not any operator's.

use axcenity_assets::Image;
use std::sync::{Arc, OnceLock};

/// Pixels across one tile (about 2.7 mm a pixel).
const SIZE: usize = 512;
/// Diamonds across a tile of moquette (each 5 cm).
const DIAMONDS: usize = 28;

/// The seats' moquette, one tile.
pub(super) fn moquette() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(paint(moquette_at))).clone()
}

/// The saloon floor's flecked vinyl, one tile.
pub(super) fn floor() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(paint(floor_at))).clone()
}

/// A tile with each pixel's colour (sRGB, 0 to 1) from `colour(i, j)`.
fn paint(colour: fn(usize, usize) -> [f64; 3]) -> Image {
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for j in 0..SIZE {
        for i in 0..SIZE {
            let [r, g, b] = colour(i, j);
            let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba.extend([byte(r), byte(g), byte(b), 255]);
        }
    }
    Image::new(SIZE as u32, SIZE as u32, rgba)
}

/// A number from 0 to 1 that looks random but is always the same for
/// the same pixel (and `salt`).
fn noise(i: usize, j: usize, salt: u32) -> f64 {
    let mut h = (i as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((j as u32).wrapping_mul(0x85EB_CA77))
        .wrapping_add(salt.wrapping_mul(0xC2B2_AE3D));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    f64::from(h) / f64::from(u32::MAX)
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

fn moquette_at(i: usize, j: usize) -> [f64; 3] {
    const BASE: [f64; 3] = [0.11, 0.15, 0.36];
    const LATTICE: [f64; 3] = [0.18, 0.26, 0.5];
    const DOT: [f64; 3] = [0.78, 0.42, 0.16];
    const CENTRE: [f64; 3] = [0.22, 0.5, 0.52];
    let cell = SIZE as f64 / DIAMONDS as f64;
    // Where in its diamond the pixel is: -1 to 1 each way.
    let (x, y) = (
        ((i as f64 + 0.5) / cell).fract() * 2.0 - 1.0,
        ((j as f64 + 0.5) / cell).fract() * 2.0 - 1.0,
    );
    let diamond = x.abs() + y.abs();
    let mut c = BASE;
    // The lattice: a thin line where diamonds meet.
    if (diamond - 1.0).abs() < 0.18 {
        c = LATTICE;
    }
    // A dot where four diamonds meet, every other one orange.
    let (ci, cj) = (
        ((i as f64 + 0.5) / cell + 0.5).floor() as i64,
        ((j as f64 + 0.5) / cell + 0.5).floor() as i64,
    );
    let corner = (x.abs() - 1.0).hypot(y.abs() - 1.0);
    if corner < 0.3 && (ci + cj).rem_euclid(3) == 0 {
        c = DOT;
    }
    // A small teal square in each diamond's middle.
    if x.abs().max(y.abs()) < 0.2 {
        c = CENTRE;
    }
    // The weave: rows of tufts, a little lighter and darker.
    let weave = if (i / 2 + j / 2).is_multiple_of(2) {
        1.04
    } else {
        0.94
    };
    let tuft = 0.9 + 0.2 * noise(i, j, 1);
    c.map(|v| v * weave * tuft)
}

fn floor_at(i: usize, j: usize) -> [f64; 3] {
    const BASE: [f64; 3] = [0.34, 0.35, 0.37];
    // Flecks two pixels across (about a centimetre).
    let (fi, fj) = (i / 4, j / 4);
    let fleck = noise(fi, fj, 2);
    let mut c = BASE;
    if fleck > 0.93 {
        c = [0.66, 0.66, 0.64];
    } else if fleck < 0.04 {
        c = [0.15, 0.15, 0.16];
    } else if fleck < 0.05 {
        c = [0.26, 0.34, 0.52];
    }
    // A faint mottle so it isn't flat between flecks.
    let mottle = 0.94 + 0.12 * noise(i / 16, j / 16, 3);
    mix(c, c.map(|v| v * mottle), 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_moquette_and_floor_are_patterned_not_flat() {
        for image in [moquette(), floor()] {
            let mut seen = std::collections::HashSet::new();
            for px in image.rgba().chunks(4) {
                seen.insert([px[0] / 16, px[1] / 16, px[2] / 16]);
            }
            assert!(seen.len() > 8, "{} colours", seen.len());
        }
        // Made once.
        assert!(Arc::ptr_eq(&moquette(), &moquette()));
    }
}
