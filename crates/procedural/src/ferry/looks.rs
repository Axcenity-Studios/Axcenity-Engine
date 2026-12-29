//! Pictures the ferry's lounge is drawn with: its carpet (one texture
//! tile, four units or 1.4 m, as [`shapes`](crate::street_kit::shapes)
//! lays a face's texture) and one sheet of signs, each sign a cell of it.
//! The pictograms are plain ones of our own. Each picture is made once
//! and is the same every time.

use axcenity_assets::Image;
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;
use std::sync::{Arc, OnceLock};

/// Pixels across the carpet's tile (about 2.7 mm a pixel), and how many
/// times its pattern repeats across one.
const CARPET_SIZE: usize = 512;
const MOTIFS: usize = 8;

/// The lounge's carpet, one tile: a blue-grey loop pile, a small square
/// motif of paler and teal flecks on it, so it still shows its pattern
/// under the lounge's lights.
pub(super) fn carpet() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        let mut rgba = Vec::with_capacity(CARPET_SIZE * CARPET_SIZE * 4);
        for j in 0..CARPET_SIZE {
            for i in 0..CARPET_SIZE {
                rgba.extend(bytes(carpet_at(i, j)));
            }
        }
        Arc::new(Image::new(CARPET_SIZE as u32, CARPET_SIZE as u32, rgba))
    })
    .clone()
}

fn carpet_at(i: usize, j: usize) -> [f64; 3] {
    const BASE: [f64; 3] = [0.3, 0.34, 0.4];
    const PALE: [f64; 3] = [0.52, 0.56, 0.6];
    const TEAL: [f64; 3] = [0.2, 0.42, 0.45];
    let cell = CARPET_SIZE / MOTIFS;
    // Where in its motif (-1 to 1 each way): a square ring, a dot in
    // its middle, its corners joined by a fine line.
    let at = |k: usize| ((k % cell) as f64 + 0.5) / cell as f64 * 2.0 - 1.0;
    let (x, y) = (at(i), at(j));
    let ring = (0.52..0.66).contains(&x.abs().max(y.abs()));
    let dot = x.hypot(y) < 0.16;
    let line = x.abs() > 0.94 || y.abs() > 0.94;
    let mut c = if ring {
        TEAL
    } else if dot || line {
        PALE
    } else {
        BASE
    };
    // The pile: each loop a little lighter or darker.
    let loop_shade = 0.9 + 0.2 * noise(i / 2, j / 2, 3);
    let mottle = 0.95 + 0.1 * noise(i / 32, j / 32, 4);
    c = c.map(|v| v * loop_shade * mottle);
    c
}

/// The cells of the sign sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Sign {
    /// Over a lift's doors: a lift (a car between an up and a down
    /// arrow) and the wheelchair symbol, white on blue.
    Lift,
    /// Over a way out: a person through a doorway and an arrow, white
    /// on green.
    Exit,
    /// Where the life jackets are kept: a life jacket, orange on white.
    LifeJackets,
    /// The kiosk's: a cup with steam rising, white on dark blue.
    Kiosk,
}

/// The sheet's size: two cells across and two down, each twice as wide
/// as high.
const CELL: (usize, usize) = (256, 128);

impl Sign {
    /// Its cell on the sheet: (u0, v0, u1, v1), v down from the top.
    fn cell(self) -> [f32; 4] {
        let (col, row) = match self {
            Sign::Lift => (0, 0),
            Sign::Exit => (1, 0),
            Sign::LifeJackets => (0, 1),
            Sign::Kiosk => (1, 1),
        };
        let (u, v) = (col as f32 * 0.5, row as f32 * 0.5);
        [u, v, u + 0.5, v + 0.5]
    }
}

/// The signs' sheet.
pub(super) fn signs() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        let (w, h) = (CELL.0 * 2, CELL.1 * 2);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for j in 0..h {
            for i in 0..w {
                let sign = match (i / CELL.0, j / CELL.1) {
                    (0, 0) => Sign::Lift,
                    (1, 0) => Sign::Exit,
                    (0, _) => Sign::LifeJackets,
                    _ => Sign::Kiosk,
                };
                // Across the cell -2 to 2, up -1 to 1.
                let x = ((i % CELL.0) as f64 + 0.5) / CELL.1 as f64 * 2.0 - 2.0;
                let y = 1.0 - ((j % CELL.1) as f64 + 0.5) / CELL.1 as f64 * 2.0;
                rgba.extend(bytes(sign_at(sign, x, y)));
            }
        }
        Arc::new(Image::new(w as u32, h as u32, rgba))
    })
    .clone()
}

const WHITE: [f64; 3] = [0.95, 0.95, 0.93];

fn sign_at(sign: Sign, x: f64, y: f64) -> [f64; 3] {
    let edge = x.abs() > 1.93 || y.abs() > 0.86;
    match sign {
        Sign::Lift => {
            const BLUE: [f64; 3] = [0.1, 0.3, 0.62];
            // The lift on the left half, the wheelchair on the right.
            let mark = edge || lift(x + 1.0, y) || wheelchair((x - 1.0) * 1.15, y * 1.15);
            if mark { WHITE } else { BLUE }
        }
        Sign::Exit => {
            const GREEN: [f64; 3] = [0.05, 0.5, 0.28];
            let mark = edge || leaving(x + 0.8, y) || arrow(x - 1.0, y);
            if mark { WHITE } else { GREEN }
        }
        Sign::LifeJackets => {
            const ORANGE: [f64; 3] = [0.95, 0.42, 0.08];
            const DARK: [f64; 3] = [0.12, 0.12, 0.14];
            if edge || jacket(x + 1.0, y) {
                ORANGE
            } else if arrow_down(x - 1.0, y) {
                DARK
            } else {
                WHITE
            }
        }
        Sign::Kiosk => {
            const NAVY: [f64; 3] = [0.08, 0.14, 0.3];
            let mark = edge || cup(x, y);
            if mark { WHITE } else { NAVY }
        }
    }
}

fn to_line(x: f64, y: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - dx * t).hypot(y - a.1 - dy * t)
}

/// A stroke: from, to, and half its width.
type Stroke = ((f64, f64), (f64, f64), f64);

fn strokes(x: f64, y: f64, lines: &[Stroke]) -> bool {
    lines.iter().any(|&(a, b, w)| to_line(x, y, a, b) < w)
}

/// A lift: a car (a square outline with a person in it) between an up
/// arrow over it and a down arrow under it, in a square -1 to 1.
fn lift(x: f64, y: f64) -> bool {
    let car = (0.36..0.44).contains(&x.abs().max((y * 1.3).abs())) && y.abs() < 0.36;
    let person = (x).hypot(y - 0.12) < 0.08
        || strokes(
            x,
            y,
            &[
                ((0.0, 0.02), (0.0, -0.16), 0.05),
                ((0.0, -0.16), (-0.07, -0.28), 0.035),
                ((0.0, -0.16), (0.07, -0.28), 0.035),
            ],
        );
    let tip = |up: f64| {
        let (yy, h) = (y * up - 0.42, 0.28);
        (0.0..h).contains(&yy) && x.abs() < (h - yy) * 0.75
    };
    car || person || tip(1.0) || tip(-1.0)
}

/// The wheelchair symbol, in its square (-1 to 1 each way, up positive):
/// a head, a body upright, an arm forward, the thigh and shin, and the
/// big wheel open at its front top.
fn wheelchair(x: f64, y: f64) -> bool {
    let head = (x + 0.12).hypot(y - 0.68) < 0.14;
    let limb = strokes(
        x,
        y,
        &[
            ((-0.2, 0.44), (-0.25, -0.08), 0.09),
            ((-0.22, 0.22), (0.14, 0.22), 0.06),
            ((-0.25, -0.08), (0.3, -0.08), 0.08),
            ((0.3, -0.08), (0.46, -0.58), 0.07),
            ((0.46, -0.58), (0.62, -0.58), 0.05),
        ],
    );
    let (wx, wy) = (x + 0.14, y + 0.3);
    let r = wx.hypot(wy);
    let angle = wy.atan2(wx).to_degrees();
    let wheel = (0.36..0.45).contains(&r) && !(5.0..80.0).contains(&angle);
    head || limb || wheel
}

/// A person striding out through a doorway (its frame behind them).
fn leaving(x: f64, y: f64) -> bool {
    let door = (x + 0.35).abs() < 0.45 && y.abs() < 0.7 && ((x + 0.35).abs() > 0.37 || y > 0.62);
    let head = (x - 0.05).hypot(y - 0.42) < 0.11;
    let body = strokes(
        x,
        y,
        &[
            ((0.0, 0.28), (-0.06, -0.1), 0.07),
            ((-0.06, -0.1), (0.18, -0.36), 0.055),
            ((0.18, -0.36), (0.26, -0.62), 0.05),
            ((-0.06, -0.1), (-0.22, -0.4), 0.055),
            ((-0.22, -0.4), (-0.42, -0.5), 0.05),
            ((0.0, 0.2), (0.24, 0.02), 0.045),
            ((0.0, 0.2), (-0.22, 0.06), 0.045),
        ],
    );
    door || head || body
}

/// An arrow pointing right.
fn arrow(x: f64, y: f64) -> bool {
    let shaft = (-0.6..0.15).contains(&x) && y.abs() < 0.12;
    let head = (0.1..0.6).contains(&x) && y.abs() < (0.6 - x) * 0.9;
    shaft || head
}

/// An arrow pointing down (to the life jackets kept under the seats).
fn arrow_down(x: f64, y: f64) -> bool {
    arrow(-y, x)
}

/// A life jacket seen from the front: two panels with a collar between
/// them, a strap across.
fn jacket(x: f64, y: f64) -> bool {
    let panel = |cx: f64| {
        let (px, py) = (x - cx, y + 0.05);
        px.abs() < 0.26 && py.abs() < 0.55 && px.hypot((py - 0.4).max(0.0)) < 0.3
    };
    let neck = x.hypot(y - 0.55) < 0.2;
    let strap = y.abs() < 0.06 && x.abs() < 0.6;
    (panel(-0.3) || panel(0.3) || strap) && !neck
}

/// A cup on its saucer, three wisps of steam over it.
fn cup(x: f64, y: f64) -> bool {
    let body = (-0.45..0.05).contains(&y) && x.abs() < 0.32 - (0.05 - y) * 0.15;
    let handle = {
        let r = (x - 0.38).hypot(y + 0.17);
        (0.1..0.16).contains(&r) && x > 0.38
    };
    let saucer = (y + 0.52).abs() < 0.04 && x.abs() < 0.5;
    let steam = (-1..=1).any(|k| {
        let cx = k as f64 * 0.16 + 0.04 * (y * 9.0).sin();
        (0.15..0.6).contains(&y) && (x - cx).abs() < 0.03
    });
    body || handle || saucer || steam
}

/// A sign on a wall: `sign`'s cell drawn on a flat face (metres) centred
/// on `centre`, facing `normal` (level), `wide` by `high`. The sheet is
/// read upright and the right way round from in front.
pub(super) fn sign(
    body: &mut Body,
    sign: Sign,
    centre: DVec3,
    normal: DVec3,
    wide: f64,
    high: f64,
) {
    let right = (-normal).cross(DVec3::Y).normalize();
    let (r, u) = (right * wide / 2.0, DVec3::Y * high / 2.0);
    let corners = [
        centre - r - u,
        centre + r - u,
        centre + r + u,
        centre - r + u,
    ];
    let [u0, v0, u1, v1] = sign.cell();
    let start = body.positions.len() as u32;
    for (p, uv) in corners.iter().zip([[u0, v1], [u1, v1], [u1, v0], [u0, v0]]) {
        let p = *p / 0.35;
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push(uv);
    }
    body.indices
        .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
}

fn bytes([r, g, b]: [f64; 3]) -> [u8; 4] {
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [byte(r), byte(g), byte(b), 255]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_reads_the_right_way_round_from_in_front() {
        let mut body = Body::default();
        sign(&mut body, Sign::Lift, DVec3::ZERO, DVec3::X, 0.6, 0.3);
        // Seen from +X (looking along -X) the viewer's right is -Z: the
        // sheet's right edge (u1) must be there, its top (v0) up.
        let p = |k: usize| body.positions[k];
        let (u0, v0, u1, _) = (0.0, 0.0, 0.5, 0.5);
        for k in 0..4 {
            let uv = body.uvs[k];
            assert_eq!(uv[0] == u1, p(k)[2] < 0.0, "corner {k}");
            assert_eq!(uv[1] == v0, p(k)[1] > 0.0, "corner {k}");
            assert!(uv[0] == u0 || uv[0] == u1);
        }
        // Its face is wound toward its front.
        let q = |k: usize| DVec3::from(body.positions[body.indices[k] as usize].map(f64::from));
        assert!((q(1) - q(0)).cross(q(2) - q(0)).dot(DVec3::X) > 0.0);
    }

    #[test]
    fn the_pictures_are_made_and_the_carpet_is_not_near_black() {
        let carpet = carpet();
        let mean = carpet
            .rgba()
            .chunks(4)
            .map(|p| f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2]))
            .sum::<f64>()
            / (carpet.rgba().len() / 4) as f64
            / 3.0
            / 255.0;
        assert!((0.25..0.5).contains(&mean), "{mean}");
        let signs = signs();
        assert_eq!((signs.width, signs.height), (512, 256));
    }
}
