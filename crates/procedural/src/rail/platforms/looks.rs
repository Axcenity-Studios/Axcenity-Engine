//! Pictures a station's pieces are drawn with that their material hasn't
//! got: the blister paving's domes, as a normal map of one 400 mm tile.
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
