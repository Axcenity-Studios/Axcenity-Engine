//! Pictures a car's saloon is drawn with: the seats' moquette and the
//! floor's flecked vinyl, each one texture tile (four units, 1.4 m, as
//! [`shapes`](crate::street_kit::shapes) lays its faces' texture), and two
//! small signs. Each is made once and the same every time. The moquette is our own: a deep blue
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

/// Brushed aluminium for a metro car's sides, one tile: fine streaks
/// along the car (each row of pixels its own shade, drifting slowly
/// along it), near white so the part's colour shows through.
pub(super) fn brushed() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(paint(brushed_at))).clone()
}

/// How rough brushed steel is along its streaks, for a roughness map (it
/// scales the material's roughness): the same streaks as [`brushed`], so
/// its shine runs soft and streaky along the car.
pub(super) fn brushed_roughness() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        Arc::new(paint(|i, j| {
            let r = 0.62 + 3.0 * (brushed_at(i, j)[0] - 0.88);
            [r, r, r]
        }))
    })
    .clone()
}

/// The ribs of a metro car's fluted lower side, as a normal map of one
/// rib (it repeats up the side): a rounded rib over half its pitch, flat
/// between. Drawn as a picture rather than as ribs, so far off they blur
/// into the side as its smaller copies are drawn, never into dashes.
pub(super) fn flutes() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(flute_map())).clone()
}

/// Pixels up one rib's pitch, and across (all alike).
const FLUTE: usize = 32;

/// The side's height at `t` (0 to 1) up one rib's pitch, in pitches.
fn flute_height(t: f64) -> f64 {
    let k = (t.rem_euclid(1.0) - 0.1) / 0.5;
    if (0.0..=1.0).contains(&k) {
        0.12 * (std::f64::consts::PI * k).sin().powf(0.6)
    } else {
        0.0
    }
}

fn flute_map() -> Image {
    let mut rgba = Vec::with_capacity(FLUTE * FLUTE * 4);
    let step = 1.0 / FLUTE as f64;
    for j in 0..FLUTE {
        let t = (j as f64 + 0.5) * step;
        let slope = (flute_height(t + step) - flute_height(t - step)) / (2.0 * step);
        let n = glam::DVec3::new(0.0, slope, 1.0).normalize();
        let byte = |v: f64| ((v * 0.5 + 0.5) * 255.0).round() as u8;
        for _ in 0..FLUTE {
            rgba.extend([byte(n.x), byte(n.y), byte(n.z), 255]);
        }
    }
    Image::new(FLUTE as u32, FLUTE as u32, rgba)
}

/// A metro saloon's floor: near-black rubber with small pale and
/// coloured flecks, one tile.
pub(super) fn metro_floor() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(paint(metro_floor_at))).clone()
}

/// The saloon's two small signs side by side, each a square half: no
/// smoking (a cigarette in a red ring with a bar across, on white) on the
/// left, and a priority seat (a person seated, in white on blue) on the
/// right. Plain pictograms, our own.
pub(super) fn signs() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        const W: usize = 256;
        const H: usize = 128;
        let mut rgba = Vec::with_capacity(W * H * 4);
        for j in 0..H {
            for i in 0..W {
                // Where in its sign: -1 to 1 each way, up positive.
                let x = ((i % H) as f64 + 0.5) / H as f64 * 2.0 - 1.0;
                let y = 1.0 - (j as f64 + 0.5) / H as f64 * 2.0;
                let c = if i < H {
                    no_smoking(x, y)
                } else {
                    priority(x, y)
                };
                let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba.extend([byte(c[0]), byte(c[1]), byte(c[2]), 255]);
            }
        }
        Arc::new(Image::new(W as u32, H as u32, rgba))
    })
    .clone()
}

/// The distance from (`x`, `y`) to the line from `a` to `b`.
fn to_line(x: f64, y: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}

fn no_smoking(x: f64, y: f64) -> [f64; 3] {
    const WHITE: [f64; 3] = [0.95, 0.95, 0.93];
    const RED: [f64; 3] = [0.8, 0.1, 0.1];
    const BLACK: [f64; 3] = [0.08, 0.08, 0.08];
    let r = x.hypot(y);
    // The ring and the bar across it, top left to bottom right.
    if (0.68..0.86).contains(&r) || (r < 0.8 && (x + y).abs() / 2f64.sqrt() < 0.09) {
        return RED;
    }
    // The cigarette, its lit end grey.
    if y.abs() < 0.09 && (-0.55..0.4).contains(&x) {
        return if x > 0.25 { [0.55, 0.55, 0.55] } else { BLACK };
    }
    WHITE
}

fn priority(x: f64, y: f64) -> [f64; 3] {
    const BLUE: [f64; 3] = [0.1, 0.3, 0.62];
    const WHITE: [f64; 3] = [0.95, 0.95, 0.93];
    // A white edge round the blue.
    if x.abs().max(y.abs()) > 0.9 {
        return WHITE;
    }
    // The person: a head, a body leaning back, a thigh forward and a shin
    // down; the seat under them.
    let head = (x + 0.05).hypot(y - 0.55) < 0.15;
    let limbs = [
        ((-0.15, 0.32), (-0.25, -0.15), 0.11),
        ((-0.25, -0.15), (0.25, -0.15), 0.1),
        ((0.25, -0.15), (0.3, -0.62), 0.09),
        ((-0.45, 0.1), (-0.5, -0.32), 0.05),
        ((-0.5, -0.32), (0.3, -0.32), 0.04),
    ];
    let limb = limbs.iter().any(|&(a, b, w)| to_line(x, y, a, b) < w);
    if head || limb { WHITE } else { BLUE }
}

/// The wheelchair symbol, white, at (`x`, `y`) in its square (-1 to 1
/// each way, up positive): a head, a body upright, an arm forward, the
/// thigh and shin, and the big wheel open at its front top.
fn wheelchair(x: f64, y: f64) -> bool {
    let head = (x + 0.12).hypot(y - 0.68) < 0.14;
    let limbs = [
        ((-0.2, 0.44), (-0.25, -0.08), 0.09),
        ((-0.22, 0.22), (0.14, 0.22), 0.06),
        ((-0.25, -0.08), (0.3, -0.08), 0.08),
        ((0.3, -0.08), (0.46, -0.58), 0.07),
        ((0.46, -0.58), (0.62, -0.58), 0.05),
    ];
    let limb = limbs.iter().any(|&(a, b, w)| to_line(x, y, a, b) < w);
    let (wx, wy) = (x + 0.14, y + 0.3);
    let r = wx.hypot(wy);
    let angle = wy.atan2(wx).to_degrees();
    let wheel = (0.36..0.45).contains(&r) && !(5.0..80.0).contains(&angle);
    head || limb || wheel
}

/// The access sign on the wall by a wheelchair space: the wheelchair
/// symbol in white on blue, a white edge round it.
pub(super) fn metro_chair_sign() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        const N: usize = 128;
        let mut rgba = Vec::with_capacity(N * N * 4);
        for j in 0..N {
            for i in 0..N {
                let x = (i as f64 + 0.5) / N as f64 * 2.0 - 1.0;
                let y = 1.0 - (j as f64 + 0.5) / N as f64 * 2.0;
                let edge = x.abs().max(y.abs()) > 0.9;
                let c = if edge || wheelchair(x * 1.2, y * 1.2) {
                    [242, 242, 238]
                } else {
                    [26, 77, 158]
                };
                rgba.extend([c[0], c[1], c[2], 255]);
            }
        }
        Arc::new(Image::new(N as u32, N as u32, rgba))
    })
    .clone()
}

/// A wheelchair space's mat, 1.22 by 0.76 m (along by across, `u` along
/// it): dark blue, its corners rounded (cut out by alpha), the symbol in
/// white in its middle.
pub(super) fn metro_chair_mat() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        const W: usize = 488;
        const H: usize = 304;
        let (long, deep, round) = (1.22, 0.76, 0.09);
        let mut rgba = Vec::with_capacity(W * H * 4);
        for j in 0..H {
            for i in 0..W {
                let (x, y) = (
                    ((i as f64 + 0.5) / W as f64 - 0.5) * long,
                    (0.5 - (j as f64 + 0.5) / H as f64) * deep,
                );
                // Inside the rounded rectangle?
                let (qx, qy) = (
                    x.abs() - (long / 2.0 - round),
                    y.abs() - (deep / 2.0 - round),
                );
                let outside = qx.max(0.0).hypot(qy.max(0.0)) > round;
                let fleck = noise(i, j, 31);
                let mut c = [
                    0.11 + 0.03 * fleck,
                    0.19 + 0.03 * fleck,
                    0.38 + 0.04 * fleck,
                ];
                // The symbol, 0.4 m across.
                if wheelchair(x / 0.2, y / 0.2) {
                    c = [0.9, 0.9, 0.88];
                }
                let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba.extend([
                    byte(c[0]),
                    byte(c[1]),
                    byte(c[2]),
                    if outside { 0 } else { 255 },
                ]);
            }
        }
        Arc::new(Image::new(W as u32, H as u32, rgba))
    })
    .clone()
}

/// The emergency notice in its frame by the doors, our own: yellow and
/// black hazard bands at its top and foot, a dark title bar, three
/// pictogram panels (a door with an arrow out, the intercom's grille, a
/// handle pulled down) each with lines of small print beside it, and a
/// red box at its foot.
pub(super) fn metro_notice() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        const W: usize = 256;
        const H: usize = 384;
        let mut rgba = Vec::with_capacity(W * H * 4);
        for j in 0..H {
            for i in 0..W {
                let (u, v) = ((i as f64 + 0.5) / W as f64, (j as f64 + 0.5) / H as f64);
                let mut c = [0.95, 0.95, 0.93];
                let hazard = ((i + j) / 14) % 2 == 0;
                if !(0.05..=0.95).contains(&v) {
                    c = if hazard {
                        [0.95, 0.78, 0.1]
                    } else {
                        [0.08, 0.08, 0.08]
                    };
                } else if (0.07..0.16).contains(&v) && (0.06..0.94).contains(&u) {
                    c = [0.16, 0.18, 0.22];
                    // The title's letters, light blocks on the bar.
                    let k = ((u - 0.1) / 0.06).floor();
                    if (0.1..0.82).contains(&u)
                        && (0.095..0.135).contains(&v)
                        && (u - 0.1 - k * 0.06) < 0.045
                        && noise(k as usize, 3, 33) > 0.15
                    {
                        c = [0.95, 0.95, 0.93];
                    }
                } else if (0.82..0.92).contains(&v) && (0.06..0.94).contains(&u) {
                    c = [0.78, 0.12, 0.12];
                    if (0.1..0.7).contains(&u) && (0.855..0.885).contains(&v) {
                        c = [0.96, 0.92, 0.9];
                    }
                } else {
                    // Three rows: a pictogram panel at the left, print beside.
                    for (k, top) in [0.19, 0.4, 0.61].into_iter().enumerate() {
                        let (pv, pu) = ((v - top) / 0.18, (u - 0.06) / 0.3);
                        if (0.0..1.0).contains(&pv) && (0.0..1.0).contains(&pu) {
                            c = [0.85, 0.87, 0.9];
                            let (x, y) = (pu * 2.0 - 1.0, 1.0 - pv * 2.0);
                            let mark = match k {
                                0 => {
                                    (x.abs() < 0.45
                                        && y.abs() < 0.75
                                        && (x.abs() > 0.33 || y > 0.63))
                                        || to_line(x, y, (-0.2, 0.0), (0.75, 0.0)) < 0.08
                                        || to_line(x, y, (0.75, 0.0), (0.5, 0.25)) < 0.07
                                        || to_line(x, y, (0.75, 0.0), (0.5, -0.25)) < 0.07
                                }
                                1 => {
                                    let r = x.hypot(y);
                                    (0.62..0.72).contains(&r)
                                        || ((x * 4.0).round() - x * 4.0).abs() < 0.2
                                            && ((y * 4.0).round() - y * 4.0).abs() < 0.2
                                            && r < 0.5
                                }
                                _ => {
                                    to_line(x, y, (-0.5, 0.55), (0.5, 0.55)) < 0.1
                                        || to_line(x, y, (0.0, 0.55), (0.0, -0.3)) < 0.07
                                        || to_line(x, y, (0.0, -0.3), (-0.25, -0.05)) < 0.06
                                        || to_line(x, y, (0.0, -0.3), (0.25, -0.05)) < 0.06
                                }
                            };
                            if mark {
                                c = [0.1, 0.12, 0.16];
                            }
                        }
                        let lines = (0.0..1.0).contains(&pv) && (0.42..0.94).contains(&u);
                        let line = ((pv * 6.0).fract() - 0.5).abs() < 0.17;
                        let long = 0.6 + 0.34 * noise(k, (pv * 6.0) as usize, 34);
                        if lines && line && (u - 0.42) / 0.52 < long {
                            c = [0.42, 0.44, 0.48];
                        }
                    }
                }
                let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba.extend([byte(c[0]), byte(c[1]), byte(c[2]), 255]);
            }
        }
        Arc::new(Image::new(W as u32, H as u32, rgba))
    })
    .clone()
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
    // Flecks three pixels across (about 8 mm), the light ones few and
    // only a little lighter than the ground, as a real floor's are.
    let (fi, fj) = (i / 3, j / 3);
    let fleck = noise(fi, fj, 2);
    let mut c = BASE;
    if fleck > 0.95 {
        c = [0.5, 0.5, 0.49];
    } else if fleck < 0.04 {
        c = [0.15, 0.15, 0.16];
    } else if fleck < 0.05 {
        c = [0.26, 0.34, 0.52];
    }
    // A faint mottle so it isn't flat between flecks.
    let mottle = 0.94 + 0.12 * noise(i / 16, j / 16, 3);
    mix(c, c.map(|v| v * mottle), 1.0)
}

fn brushed_at(i: usize, j: usize) -> [f64; 3] {
    // Each row's shade, and a slow drift along it so streaks fade in
    // and out rather than running the whole tile.
    let row = noise(0, j, 4);
    let drift = noise(i / 96, j, 5) * (1.0 - (i % 96) as f64 / 96.0)
        + noise(i / 96 + 1, j, 5) * ((i % 96) as f64 / 96.0);
    let v = 0.88 + 0.06 * row + 0.06 * drift;
    [v, v, v * 1.01]
}

fn metro_floor_at(i: usize, j: usize) -> [f64; 3] {
    // Mid grey, as the floors read under the saloon's lights, with small
    // flecks: most white and light grey, some dark grey, a few red, blue
    // and ochre. (Near black read navy and shone like a mirror down the
    // aisle on the PC.)
    const BASE: [f64; 3] = [0.34, 0.34, 0.335];
    let fleck = noise(i, j, 6);
    let kind = noise(i / 2, j / 2, 8);
    let mut c = BASE;
    if fleck > 0.975 {
        c = if kind < 0.12 {
            [0.55, 0.16, 0.13]
        } else if kind < 0.24 {
            [0.2, 0.3, 0.55]
        } else if kind < 0.32 {
            [0.6, 0.48, 0.24]
        } else {
            [0.82, 0.82, 0.8]
        };
    } else if fleck > 0.958 {
        c = [0.14, 0.14, 0.14];
    }
    let mottle = 0.96 + 0.08 * noise(i / 24, j / 24, 7);
    c.map(|v| v * mottle)
}

/// The metro seats' plain cloth, one tile: a dull slate blue, the weave
/// only just showing in its colour (it shows in [`metro_cloth_normal`]
/// and [`metro_cloth_roughness`]).
pub(super) fn metro_cloth() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(paint(metro_cloth_at))).clone()
}

/// The cloth's weave as a normal map, one tile: threads over and under
/// in a fine twill.
pub(super) fn metro_cloth_normal() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
        let h = |i: usize, j: usize| weave_height(i % SIZE, j % SIZE);
        for j in 0..SIZE {
            for i in 0..SIZE {
                let dx = h(i + 1, j) - h(i + SIZE - 1, j);
                let dy = h(i, j + 1) - h(i, j + SIZE - 1);
                let n = glam::DVec3::new(-dx * 1.2, dy * 1.2, 1.0).normalize();
                let byte = |v: f64| ((v * 0.5 + 0.5) * 255.0).round() as u8;
                rgba.extend([byte(n.x), byte(n.y), byte(n.z), 255]);
            }
        }
        Arc::new(Image::new(SIZE as u32, SIZE as u32, rgba))
    })
    .clone()
}

/// The cloth's roughness (red), one tile: the threads' tops a little
/// smoother than where they cross under.
pub(super) fn metro_cloth_roughness() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        Arc::new(paint(|i, j| {
            let r = 0.99 - 0.25 * weave_height(i, j);
            [r, r, r]
        }))
    })
    .clone()
}

/// A doorway screen's glass, printed: neat rows of small frosted
/// rectangles, none near the top, growing and closing up toward the foot
/// (gaps always between them, a few left out), and across the middle a frosted panel with our own
/// plain mark on it (three bars, the longest on top), never an
/// operator's. Across is from the aisle (left) to the wall; the rest of
/// the glass clear, faintly tinted. Its alpha is how much it hides; its
/// mipmaps blend the rectangles to an even frost far off.
pub(super) fn frosted_screen() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        // About 1.5 mm a texel on a 0.75 by 1.16 m screen: a cell is a
        // couple of centimetres, as the photographs' print.
        const W: usize = 512;
        const H: usize = 1024;
        const CELL: usize = 16;
        let mut rgba = Vec::with_capacity(W * H * 4);
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        // The mark's panel, in the texture's own fractions.
        let (pu0, pu1, pv0, pv1) = (0.42, 0.68, 0.4, 0.55);
        let smooth = |a: f64, b: f64, t: f64| {
            let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        for j in 0..H {
            for i in 0..W {
                let (u, v) = ((i as f64 + 0.5) / W as f64, (j as f64 + 0.5) / H as f64);
                // Each cell's rectangle, sized by how far down its row is,
                // the same across the row: wider than tall, a texel's
                // soft edge so it doesn't shimmer.
                let row = ((j / CELL) as f64 + 0.5) * CELL as f64 / H as f64;
                let dense = smooth(0.18, 0.97, row);
                // Never quite joining: dark gaps stay between them even at
                // the foot, and there some are left out here and there.
                let (wide, tall) = (
                    CELL as f64 * (0.25 + 0.5 * dense),
                    CELL as f64 * (0.18 + 0.46 * dense),
                );
                let dropped = noise(i / CELL, j / CELL, 22) < 0.18 * dense;
                let (fi, fj) = (
                    (i % CELL) as f64 + 0.5 - CELL as f64 / 2.0,
                    (j % CELL) as f64 + 0.5 - CELL as f64 / 2.0,
                );
                let cover = |d: f64, size: f64| (size / 2.0 - d.abs() + 0.5).clamp(0.0, 1.0);
                let print = if dense > 0.02 && !dropped {
                    cover(fi, wide) * cover(fj, tall)
                } else {
                    0.0
                };
                let mut c = [
                    0.6 + 0.32 * print,
                    0.66 + 0.28 * print,
                    0.7 + 0.25 * print,
                    0.06 + 0.72 * print,
                ];
                // The panel and the mark on it.
                let (pu, pv) = ((u - pu0) / (pu1 - pu0), (v - pv0) / (pv1 - pv0));
                let round = 0.12;
                let edge = |t: f64| (t.min(1.0 - t) / round).min(1.0);
                if (0.0..=1.0).contains(&pu) && (0.0..=1.0).contains(&pv) {
                    let (eu, ev) = (1.0 - edge(pu), 1.0 - edge(pv));
                    if eu * eu + ev * ev <= 1.0 {
                        c = [0.93, 0.94, 0.95, 0.88];
                        for (k, length) in [0.7, 0.5, 0.3].into_iter().enumerate() {
                            let middle = 0.32 + 0.18 * k as f64;
                            if (pv - middle).abs() < 0.055 && (pu - 0.5).abs() < length / 2.0 {
                                c = [0.18, 0.2, 0.24, 0.92];
                            }
                        }
                    }
                }
                // The glass's corners rounded as its frame is (about 0.65 m
                // across by 1.1 m, the corners 0.11 m round).
                let (x, y) = (
                    (u.min(1.0 - u) * 0.65 - 0.11).min(0.0),
                    (v.min(1.0 - v) * 1.1 - 0.11).min(0.0),
                );
                if x * x + y * y > 0.11 * 0.11 {
                    c[3] = 0.0;
                }
                rgba.extend([byte(c[0]), byte(c[1]), byte(c[2]), byte(c[3])]);
            }
        }
        Arc::new(Image::new(W as u32, H as u32, rgba))
    })
    .clone()
}

/// A metro car's end display, lit: amber dots on black in one line of
/// made-up letters, standing in for the next stop until the line's own
/// words are shown there.
pub(super) fn metro_end_sign() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        const W: usize = 512;
        const H: usize = 64;
        // A dot every 4 pixels; letters 5 dots by 7 with a dot between.
        const DOT: usize = 4;
        let mut rgba = Vec::with_capacity(W * H * 4);
        let lit = |di: usize, dj: usize| {
            let (letter, col) = (di / 6, di % 6);
            let row = dj.wrapping_sub(4);
            // Words of a few letters, a space between.
            let word = letter % 6 == 5 || !(2..=18).contains(&letter);
            col < 5 && row < 7 && !word && noise(letter * 5 + col, row, 31) > 0.45
        };
        for j in 0..H {
            for i in 0..W {
                let (di, dj) = (i / DOT, j / DOT);
                let (fi, fj) = (
                    (i % DOT) as f64 + 0.5 - DOT as f64 / 2.0,
                    (j % DOT) as f64 + 0.5 - DOT as f64 / 2.0,
                );
                let round = ((1.9 - (fi * fi + fj * fj).sqrt()) / 1.2).clamp(0.0, 1.0);
                let on = if lit(di, dj) { round } else { 0.08 * round };
                let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba.extend([
                    byte(0.02 + 0.98 * on),
                    byte(0.015 + 0.6 * on),
                    byte(0.01 + 0.08 * on),
                    255,
                ]);
            }
        }
        Arc::new(Image::new(W as u32, H as u32, rgba))
    })
    .clone()
}

/// Pixels a thread is wide in the cloth's twill.
const THREAD: usize = 5;

/// How high the cloth stands at a pixel, 0 to 1: each thread a rounded
/// ridge, the warp and the weft crossing over in a twill.
fn weave_height(i: usize, j: usize) -> f64 {
    let (ci, cj) = (i / THREAD, j / THREAD);
    let over = (ci + cj) % 4 < 2;
    let along = if over { j % THREAD } else { i % THREAD };
    let t = (along as f64 + 0.5) / THREAD as f64;
    let ridge = (std::f64::consts::PI * t).sin();
    ridge * (0.85 + 0.15 * noise(ci, cj, 11))
}

fn metro_cloth_at(i: usize, j: usize) -> [f64; 3] {
    // A dull slate blue, as read off the photographs' seats.
    const BASE: [f64; 3] = [0.31, 0.37, 0.5];
    let weave = 0.95 + 0.07 * weave_height(i, j);
    let slub = 0.97 + 0.06 * noise(i / 3, j, 9);
    BASE.map(|v| v * weave * slub)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saloon_pictures_are_patterned_not_flat() {
        for (image, least) in [
            (moquette(), 8),
            (floor(), 8),
            (signs(), 4),
            (metro_floor(), 8),
            (metro_cloth(), 2),
            (metro_chair_sign(), 1),
            (metro_chair_mat(), 2),
            (metro_notice(), 6),
            (metro_cloth_normal(), 4),
            (metro_cloth_roughness(), 2),
            (frosted_screen(), 2),
            (metro_end_sign(), 2),
            (brushed(), 1),
            (flutes(), 2),
        ] {
            let mut seen = std::collections::HashSet::new();
            for px in image.rgba().chunks(4) {
                seen.insert([px[0] / 16, px[1] / 16, px[2] / 16]);
            }
            assert!(seen.len() > least, "{} colours", seen.len());
        }
        // Made once.
        assert!(Arc::ptr_eq(&moquette(), &moquette()));
    }
}
