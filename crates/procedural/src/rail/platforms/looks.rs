//! Pictures a station's pieces are drawn with that their material hasn't
//! got: the blister paving's domes, as a normal map of one 400 mm tile,
//! and a metro platform's hexagon tile floor.
//! Made once, the same every time.

use axcenity_assets::Image;
use std::sync::{Arc, OnceLock};

/// Pixels across one tile.
const SIZE: usize = 128;
/// Domes across a tile (66.5 mm apart), and each one's radius at its foot
/// and its height, as fractions of a dome's spacing.
const DOMES: usize = 6;
const FOOT: f64 = 0.36;
const RISE: f64 = 0.12;

/// One 400 mm tile of offset blister paving: six by six flat-topped domes.
pub(super) fn blisters() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(blister_map())).clone()
}

/// The height of the tile at (`x`, `y`), in dome spacings, 0 to 1 across.
fn height(x: f64, y: f64) -> f64 {
    let (cx, cy) = (x * DOMES as f64, y * DOMES as f64);
    let (dx, dy) = (cx - cx.floor() - 0.5, cy - cy.floor() - 0.5);
    let r = (dx * dx + dy * dy).sqrt() / FOOT;
    if r >= 1.0 {
        0.0
    } else {
        // A dome with a flattened top.
        RISE * (1.0 - r * r).sqrt().min(0.8) / 0.8
    }
}

fn blister_map() -> Image {
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    let step = 1.0 / SIZE as f64;
    for j in 0..SIZE {
        for i in 0..SIZE {
            let (x, y) = ((i as f64 + 0.5) * step, (j as f64 + 0.5) * step);
            // The slope across and down, in tile widths per dome spacing.
            let sx = (height(x + step, y) - height(x - step, y)) / (2.0 * step * DOMES as f64);
            let sy = (height(x, y + step) - height(x, y - step)) / (2.0 * step * DOMES as f64);
            let n = glam::DVec3::new(-sx, sy, 1.0).normalize();
            let byte = |v: f64| ((v * 0.5 + 0.5) * 255.0).round() as u8;
            rgba.extend([byte(n.x), byte(n.y), byte(n.z), 255]);
        }
    }
    Image::new(SIZE as u32, SIZE as u32, rgba)
}

/// Metres across one copy of the hexagon tile floor's picture.
pub(super) const HEX_TILE: f64 = 1.2;
/// Pixels across it.
const HEX_SIZE: usize = 512;
/// Hexagons across one copy (flat-topped, in columns) and down it.
const HEX_COLUMNS: usize = 8;
const HEX_ROWS: usize = 7;

/// A metro platform's floor: flat-topped hexagon tiles about 200 mm across
/// in a warm brown-red, each a little lighter or darker than the next, in thin
/// grey grout. One copy is [`HEX_TILE`] metres square and repeats.
pub(super) fn hex_tiles() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(hex_tile_picture())).clone()
}

fn hex_tile_picture() -> Image {
    // Columns 1.5 radii apart and rows √3 radii, every other column half a
    // row down: so many to a copy that it repeats.
    let rx = HEX_TILE / (1.5 * HEX_COLUMNS as f64);
    let ry = HEX_TILE / (3f64.sqrt() * HEX_ROWS as f64);
    let (cols, rows) = (HEX_COLUMNS as i64, HEX_ROWS as i64);
    let mut rgba = Vec::with_capacity(HEX_SIZE * HEX_SIZE * 4);
    for j in 0..HEX_SIZE {
        for i in 0..HEX_SIZE {
            let x = (i as f64 + 0.5) / HEX_SIZE as f64 * HEX_TILE;
            let y = (j as f64 + 0.5) / HEX_SIZE as f64 * HEX_TILE;
            // The nearest two tiles' middles (in radii, so the grid is even).
            let (mut near, mut next) = ((f64::MAX, 0i64, 0i64), f64::MAX);
            let c0 = (x / (1.5 * rx)).round() as i64;
            for c in c0 - 1..=c0 + 1 {
                let shift = if c.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
                let r0 = (y / (3f64.sqrt() * ry) - shift).round() as i64;
                for r in r0 - 1..=r0 + 1 {
                    let cx = c as f64 * 1.5;
                    let cy = (r as f64 + shift) * 3f64.sqrt();
                    let d = ((x / rx - cx).powi(2) + (y / ry - cy).powi(2)).sqrt();
                    if d < near.0 {
                        next = near.0;
                        near = (d, c, r);
                    } else if d < next {
                        next = d;
                    }
                }
            }
            let (_, c, r) = near;
            // Joints wide enough to read from standing height (at 0.05 radii
            // they were a pixel and vanished, a red carpet).
            let pixel = if next - near.0 < 0.12 {
                [0.25, 0.23, 0.21]
            } else {
                let seed = (c.rem_euclid(cols) * 31 + r.rem_euclid(rows) * 17) as u64;
                let h =
                    (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f64 / (1u64 << 24) as f64;
                let k = 0.84 + 0.3 * h;
                // A little darker toward each tile's edge, as a glazed tile.
                let edge = 1.0 - 0.06 * (near.0 / 0.95).clamp(0.0, 1.0).powi(3);
                [0.34 * k * edge, 0.21 * k * edge, 0.14 * k * edge]
            };
            let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba.extend([byte(pixel[0]), byte(pixel[1]), byte(pixel[2]), 255]);
        }
    }
    Image::new(HEX_SIZE as u32, HEX_SIZE as u32, rgba)
}
