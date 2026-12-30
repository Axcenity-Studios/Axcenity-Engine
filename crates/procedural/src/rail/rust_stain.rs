//! The rust stain on the ballast along each rail: the brown the wheels,
//! brakes and rails shed onto the stones under and beside them, darkest
//! under the rail's foot and fading out raggedly over a hand's breadth or
//! two each side. It's a see-through strip a few millimetres over the
//! bed's top, its picture drawn here, so the stones' own photograph shows
//! through it, tinted.

use std::sync::{Arc, OnceLock};

use axcenity_assets::{AlphaMode, Image, ModelMaterial};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::u;

/// Metres across the stain, its middle under the rail, and along one copy
/// of its picture.
pub(super) const WIDE: f64 = 1.0;
const LONG: f64 = 2.4;
/// Metres over the ballast's top it lies, so it never fights it for
/// depth; under the ties' tops, so they cover it where they lie.
pub(super) const OVER_BED: f64 = 0.008;
/// The picture's pixels across and along: about 1.25 cm each.
const ACROSS: usize = 64;
const ALONG: usize = 192;

/// The strip's look: its picture, see-through by its alpha, laid over
/// the ballast as strongly as `rust` (the path's `RailRust`, 0 to 1)
/// says, so a little-used siding's is browner. Some even on a busy line.
pub(super) fn dress(rust: f32, look: &mut ModelMaterial) {
    look.name = "RailRust".to_owned();
    look.base_color = [1.0, 1.0, 1.0, 0.7 + 0.3 * rust.clamp(0.0, 1.0)];
    look.base_color_texture = Some(picture());
    look.alpha_mode = AlphaMode::Blend;
    look.metalness = 0.0;
    look.roughness = 0.95;
}

/// A number from 0 to 1 for the lattice corner (`x`, `y`), the same
/// every time.
fn hash(x: usize, y: usize, salt: u64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ salt.wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 11) as f64 / (1_u64 << 53) as f64
}

/// Smooth value noise over a lattice `cells` corners across and along,
/// wrapping round both ways, at (`s`, `t`), each 0 to 1.
fn wrapped(s: f64, t: f64, cells: (usize, usize), salt: u64) -> f64 {
    let (x, y) = (s * cells.0 as f64, t * cells.1 as f64);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let ease = |f: f64| f * f * (3.0 - 2.0 * f);
    let (ex, ey) = (ease(fx), ease(fy));
    let corner = |dx: usize, dy: usize| {
        let cx = (x0 as usize + dx) % cells.0;
        let cy = (y0 as usize + dy) % cells.1;
        hash(cx, cy, salt)
    };
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * ex;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * ex;
    top + (bottom - top) * ey
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The stain's picture: U across (the rail at its middle), V along, its
/// ends meeting so copies run on without a seam. Rust brown, from dark
/// to orange in patches; its alpha is how stained the stones are: full
/// under the rail's foot and 10 cm beyond it, fading out to nothing by a
/// wandering edge 28 to 48 cm out, with stone-sized flecks more or less stained.
fn picture() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        // Lattice cells across and along for a size in metres, so the
        // noise wraps round the picture's length.
        let cells = |metres: f64| {
            (
                ((WIDE / metres).round() as usize).max(1),
                ((LONG / metres).round() as usize).max(1),
            )
        };
        let byte = |c: f64| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut rgba = Vec::with_capacity(ACROSS * ALONG * 4);
        for row in 0..ALONG {
            let t = (row as f64 + 0.5) / ALONG as f64;
            for column in 0..ACROSS {
                let s = (column as f64 + 0.5) / ACROSS as f64;
                // Metres out from under the rail, each side.
                let out = (s - 0.5).abs() * WIDE;
                let side = if s < 0.5 { 0 } else { 7 };
                // Where it has faded out, wandering along each side.
                let edge = 0.28
                    + 0.12 * wrapped(0.0, t, (1, cells(0.6).1), 21 + side)
                    + 0.08 * wrapped(s, t, cells(0.12), 22 + side);
                let fade = 1.0 - smoothstep(0.1, edge, out);
                // Stone-sized flecks: some stones stained more than others.
                let fleck = 0.6 + 0.4 * wrapped(s, t, cells(0.045), 23);
                let patch = wrapped(s, t, cells(0.3), 24);
                let alpha = 0.85 * fade * fleck * (0.7 + 0.3 * patch);
                // sRGB: dark rust brown to orange-brown, in patches.
                let warm = wrapped(s, t, cells(0.2), 25);
                let colour = [0.3 + 0.12 * warm, 0.16 + 0.05 * warm, 0.08 + 0.01 * warm];
                rgba.extend(colour.map(byte));
                rgba.push(byte(alpha));
            }
        }
        Arc::new(Image::new(ACROSS as u32, ALONG as u32, rgba))
    })
    .clone()
}

/// The strip along one rail: `rows` are, at each point along it, its
/// corners across (left edge, under the rail, right edge), already at
/// the stain's height; `alongs` how far along the line each row is
/// (units). Facing up.
pub(super) fn strip(rows: &[[DVec3; 3]], alongs: &[f64]) -> Body {
    let mut body = Body::default();
    if rows.len() < 2 {
        return body;
    }
    for (row, &along) in rows.iter().zip(alongs) {
        for (k, p) in row.iter().enumerate() {
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals.push([0.0, 1.0, 0.0]);
            body.uvs.push([k as f32 / 2.0, (along / u(LONG)) as f32]);
        }
    }
    for i in 0..rows.len() as u32 - 1 {
        for k in 0..2 {
            let a = i * 3 + k;
            let quad = [a, a + 1, a + 4, a + 3];
            let p = |n: u32| DVec3::from(body.positions[n as usize].map(f64::from));
            let up = (p(quad[1]) - p(quad[0])).cross(p(quad[2]) - p(quad[0])).y >= 0.0;
            let [q0, q1, q2, q3] = quad;
            if up {
                body.indices.extend([q0, q1, q2, q0, q2, q3]);
            } else {
                body.indices.extend([q0, q2, q1, q0, q3, q2]);
            }
        }
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stain_is_strongest_under_the_rail_and_gone_at_its_edges() {
        let image = picture();
        let alpha = |column: usize| {
            (0..ALONG)
                .map(|row| f64::from(image.rgba()[(row * ACROSS + column) * 4 + 3]))
                .sum::<f64>()
                / ALONG as f64
                / 255.0
        };
        let middle = alpha(ACROSS / 2);
        assert!(middle > 0.4, "{middle}");
        for edge in [0, ACROSS - 1] {
            assert!(alpha(edge) < 0.02, "{}", alpha(edge));
        }
        // Copies run on: its first and last rows are alike.
        let row = |r: usize| -> f64 {
            (0..ACROSS)
                .map(|c| f64::from(image.rgba()[(r * ACROSS + c) * 4 + 3]))
                .sum()
        };
        let (first, last) = (row(0), row(ALONG - 1));
        assert!(
            (first - last).abs() < 0.1 * first.max(1.0) + 600.0,
            "{first} {last}"
        );
    }

    #[test]
    fn a_strip_faces_up_whichever_way_its_rows_run() {
        for way in [1.0, -1.0] {
            let rows: Vec<[DVec3; 3]> = (0..3)
                .map(|i| {
                    let x = f64::from(i) * 10.0 * way;
                    [
                        DVec3::new(x, 0.0, -1.0),
                        DVec3::new(x, 0.0, 0.0),
                        DVec3::new(x, 0.0, 1.0),
                    ]
                })
                .collect();
            let body = strip(&rows, &[0.0, 10.0, 20.0]);
            assert_eq!(body.indices.len(), 2 * 2 * 6);
            for tri in body.indices.chunks(3) {
                let p = |n: u32| DVec3::from(body.positions[n as usize].map(f64::from));
                let normal = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
                assert!(normal.y > 0.0);
            }
        }
    }
}
