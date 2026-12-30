//! The panel line's maps: a colour map and a normal map across a panel
//! gap, drawn on the strip of paint [`shell`](super::shell) lays along
//! each panel's edge ([`Look::PaintLine`](super::Look::PaintLine)). Across
//! the map (U) is across the gap, its middle at U = 0.5 and each edge
//! [`LINE_REACH`] in from it; along (V) it doesn't change. Close up the
//! line is a dark gap with the panels' edges rolling in to it and a soft
//! shadow beside them; far off, the map's smaller copies average that
//! into a faint line that fades with distance by itself, where a gap
//! drawn as geometry, thinner than a pixel, broke into dashes.

use super::shell::{LINE_MIDDLE, LINE_REACH};

/// The maps' files in a vehicle's [`TEXTURES_FOLDER`](super::place::TEXTURES_FOLDER).
pub const COLOR_FILE: &str = "panel_line_color.tga";
pub const NORMAL_FILE: &str = "panel_line_normal.tga";

/// Texels across (a third of a millimetre each) and along.
const WIDE: u32 = 96;
const LONG: u32 = 8;

/// Half the gap between panels, metres, as [`Region::panel`](super::shell::Region::panel)
/// leaves it.
const HALF_GAP: f64 = 0.00175;

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// At `d` metres from the gap's middle: how much of the paint's colour
/// shows (1 = all) and how far, in radians, its normal leans toward the
/// gap.
pub fn profile(d: f64) -> (f64, f64) {
    // The gap itself, dark, and the rolled edges either side of it.
    let gap = 0.07 + 0.93 * smoothstep(HALF_GAP - 0.0002, HALF_GAP + 0.0015, d);
    // The shadow the edges throw, faint and wide.
    let shadow = 0.84 + 0.16 * smoothstep(HALF_GAP, 0.008, d);
    // The edge rolls in over its last few millimetres.
    let lean = 0.55 * (1.0 - smoothstep(HALF_GAP, 0.0055, d));
    (gap * shadow, lean)
}

/// The distance from the gap's middle at texel column `x`, metres, and
/// which way the gap is (+1 toward higher U).
fn across(x: u32) -> (f64, f64) {
    let u = (x as f64 + 0.5) / WIDE as f64;
    let d = (u - LINE_MIDDLE).abs() / LINE_MIDDLE * LINE_REACH;
    (d, if u < LINE_MIDDLE { 1.0 } else { -1.0 })
}

/// `rgba` as an uncompressed TGA file (which needs no encoder): its
/// 18-byte header, then the pixels as BGRA, top row first.
fn tga(rgba: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0u8, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    bytes.extend((WIDE as u16).to_le_bytes());
    bytes.extend((LONG as u16).to_le_bytes());
    bytes.extend([32, 0x28]);
    for p in rgba.chunks(4) {
        bytes.extend([p[2], p[1], p[0], p[3]]);
    }
    bytes
}

/// The maps' pixels, RGBA (width [`WIDE`], height [`LONG`]): the colour
/// map in sRGB, the normal map in glTF's convention (+Y up the texture).
fn pixels(normal: bool) -> Vec<u8> {
    let mut row = Vec::new();
    for x in 0..WIDE {
        let (d, toward) = across(x);
        let (light, lean) = profile(d);
        let texel = if normal {
            let n = [toward * lean.sin(), 0.0, lean.cos()];
            n.map(|c| ((c * 0.5 + 0.5) * 255.0).round() as u8)
        } else {
            // Stored in sRGB, as a colour map is read.
            let srgb = if light <= 0.003_130_8 {
                12.92 * light
            } else {
                1.055 * light.powf(1.0 / 2.4) - 0.055
            };
            [(srgb * 255.0).round() as u8; 3]
        };
        row.extend([texel[0], texel[1], texel[2], 255]);
    }
    row.repeat(LONG as usize)
}

/// The maps' files, by name in [`TEXTURES_FOLDER`](super::place::TEXTURES_FOLDER).
pub fn files() -> [(&'static str, Vec<u8>); 2] {
    [
        (COLOR_FILE, tga(&pixels(false))),
        (NORMAL_FILE, tga(&pixels(true))),
    ]
}

/// The maps as images, by file name: for a vehicle kept only in memory,
/// whose maps can't be read from a folder.
pub fn images() -> [(&'static str, axcenity_assets::Image); 2] {
    [
        (
            COLOR_FILE,
            axcenity_assets::Image::new(WIDE, LONG, pixels(false)),
        ),
        (
            NORMAL_FILE,
            axcenity_assets::Image::new(WIDE, LONG, pixels(true)),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files read back as the maps' pixels.
    #[test]
    fn the_files_decode_to_the_maps() {
        for ((name, bytes), normal) in files().into_iter().zip([false, true]) {
            let image = axcenity_assets::decode_texture(&bytes, name).unwrap();
            assert_eq!((image.width, image.height), (WIDE, LONG));
            assert_eq!(image.rgba(), pixels(normal).as_slice(), "{name}");
        }
    }

    /// A surface with no line (all at U = 0) shows the map's plain edge:
    /// the paint's own colour, its normal unbent, on both edges (the map
    /// repeats, so U = 0 blends the first column with the last).
    #[test]
    fn the_map_s_edges_are_plain_paint() {
        for normal in [false, true] {
            let p = pixels(normal);
            let plain = if normal {
                [128, 128, 255, 255]
            } else {
                [255, 255, 255, 255]
            };
            let last = (WIDE as usize - 1) * 4;
            assert_eq!(p[0..4], plain);
            assert_eq!(p[last..last + 4], plain);
        }
    }

    /// The gap is dark, the paint a gap's width beside it nearly its own
    /// colour again.
    #[test]
    fn the_line_is_dark_in_the_gap_and_fades_beside_it() {
        assert!(profile(0.0).0 < 0.1);
        assert!(profile(0.004).0 > 0.8);
        assert!(profile(LINE_REACH).0 > 0.999);
    }
}
