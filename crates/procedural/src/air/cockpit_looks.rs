//! The cockpit's small textures, drawn here: the six screens' pictures
//! (an attitude display, a map, an engine page and a systems page, our
//! own plain drawings, no maker's symbols or names), a panel of switch
//! rows that the overhead, pedestal and side consoles repeat, the glow
//! of its lit buttons, and the seats' sheepskin covers.

use std::sync::{Arc, OnceLock};

use axcenity_assets::Image;

/// A picture being drawn: linear colours, saved as sRGB.
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f64; 3]>,
}

impl Canvas {
    fn new(w: usize, h: usize, fill: [f64; 3]) -> Canvas {
        Canvas {
            w,
            h,
            px: vec![fill; w * h],
        }
    }

    /// Paints `colour` where `inside(u, v)` (fractions of the rectangle
    /// from `x0, y0` to `x1, y1`, in pixels) holds.
    fn paint(
        &mut self,
        (x0, y0, x1, y1): (usize, usize, usize, usize),
        colour: [f64; 3],
        inside: impl Fn(f64, f64) -> bool,
    ) {
        for y in y0..y1.min(self.h) {
            for x in x0..x1.min(self.w) {
                let u = (x - x0) as f64 / (x1 - x0).max(1) as f64;
                let v = (y - y0) as f64 / (y1 - y0).max(1) as f64;
                if inside(u, v) {
                    self.px[y * self.w + x] = colour;
                }
            }
        }
    }

    fn rect(&mut self, r: (usize, usize, usize, usize), colour: [f64; 3]) {
        self.paint(r, colour, |_, _| true);
    }

    fn image(&self) -> Image {
        let byte = |c: f64| {
            let c = c.clamp(0.0, 1.0);
            let s = if c <= 0.003_130_8 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            };
            (s * 255.0).round() as u8
        };
        let mut rgba = Vec::with_capacity(self.w * self.h * 4);
        for p in &self.px {
            rgba.extend(p.map(byte));
            rgba.push(255);
        }
        Image::new(self.w as u32, self.h as u32, rgba)
    }
}

/// A number from 0 to 1 for `k`, the same every time.
fn hash(k: u64) -> f64 {
    let mut x = k.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

const WHITE: [f64; 3] = [0.85, 0.85, 0.85];
const GREEN: [f64; 3] = [0.1, 0.75, 0.2];
const AMBER: [f64; 3] = [0.9, 0.45, 0.05];
const MAGENTA: [f64; 3] = [0.75, 0.1, 0.65];
const CYAN: [f64; 3] = [0.1, 0.6, 0.75];
const YELLOW: [f64; 3] = [0.9, 0.8, 0.05];

/// Which cell of the screens' atlas a screen shows, in (u, v) of its
/// top left corner; each is a quarter of the atlas.
#[derive(Clone, Copy)]
pub(super) enum Screen {
    Attitude,
    Map,
    Engines,
    Systems,
}

impl Screen {
    pub(super) fn corner(self) -> (f32, f32) {
        match self {
            Screen::Attitude => (0.0, 0.0),
            Screen::Map => (0.5, 0.0),
            Screen::Engines => (0.0, 0.5),
            Screen::Systems => (0.5, 0.5),
        }
    }
}

/// The screens' atlas: 512 square, four pictures.
pub(super) fn screens() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        let n = 256;
        let mut c = Canvas::new(2 * n, 2 * n, [0.01, 0.012, 0.015]);
        // Attitude: sky over ground, the horizon, a pitch ladder, speed
        // and height tapes either side and the aircraft's mark.
        let cell = |i: usize, j: usize| (i * n, j * n, i * n + n, j * n + n);
        c.paint(cell(0, 0), [0.12, 0.3, 0.75], |u, v| {
            (0.2..0.8).contains(&u) && (0.12..0.52).contains(&v)
        });
        c.paint(cell(0, 0), [0.42, 0.26, 0.1], |u, v| {
            (0.2..0.8).contains(&u) && (0.52..0.88).contains(&v)
        });
        c.paint(cell(0, 0), WHITE, |u, v| {
            (0.2..0.8).contains(&u) && (v - 0.52).abs() < 0.006
        });
        for k in [-2.0f64, -1.0, 1.0, 2.0] {
            let at = 0.52 + k * 0.07;
            let half: f64 = if k.abs() > 1.5 { 0.1 } else { 0.06 };
            c.paint(cell(0, 0), WHITE, move |u, v| {
                (u - 0.5).abs() < half && (v - at).abs() < 0.004
            });
        }
        c.paint(cell(0, 0), YELLOW, |u, v| {
            let near = |a: f64, b: f64| (u - a).abs() < b;
            (v - 0.52).abs() < 0.012 && (near(0.37, 0.05) || near(0.63, 0.05) || near(0.5, 0.012))
        });
        for (u0, u1) in [(0.04, 0.17), (0.83, 0.96)] {
            c.paint(cell(0, 0), [0.25, 0.27, 0.3], move |u, v| {
                (u0..u1).contains(&u) && (0.12..0.88).contains(&v)
            });
            c.paint(cell(0, 0), WHITE, move |u, v| {
                (u0..u1).contains(&u)
                    && (u - u0) < 0.04
                    && ((v * 20.0).fract() < 0.12)
                    && (0.14..0.86).contains(&v)
            });
        }
        // The map: a compass arc, its ticks, a route line and the
        // aircraft at the foot.
        c.paint(cell(1, 0), WHITE, |u, v| {
            let (x, y) = (u - 0.5, v - 0.85);
            let r = (x * x + y * y).sqrt();
            let a = y.atan2(x);
            ((r - 0.62).abs() < 0.006 && y < 0.0)
                || ((r - 0.62).abs() < 0.03
                    && y < 0.0
                    && (a * 36.0 / std::f64::consts::PI).fract() < 0.08)
                || ((r - 0.31).abs() < 0.004 && y < 0.0 && (a * 18.0).fract() < 0.5)
        });
        c.paint(cell(1, 0), MAGENTA, |u, v| {
            let x = u - 0.5 - (0.85 - v) * 0.35;
            x.abs() < 0.006 && (0.2..0.85).contains(&v)
        });
        c.paint(cell(1, 0), CYAN, |u, v| {
            let (x, y) = (u - 0.72, v - 0.3);
            (x * x + y * y).sqrt() < 0.02
        });
        c.paint(cell(1, 0), YELLOW, |u, v| {
            ((u - 0.5).abs() < 0.006 && (0.8..0.9).contains(&v))
                || ((u - 0.5).abs() < 0.04 && (v - 0.83).abs() < 0.006)
        });
        // Engines: two pairs of round gauges and bars under them.
        for (gx, gy) in [(0.28, 0.25), (0.72, 0.25), (0.28, 0.55), (0.72, 0.55)] {
            c.paint(cell(0, 1), WHITE, move |u, v| {
                let (x, y) = (u - gx, v - gy);
                let r = (x * x + y * y).sqrt();
                (r - 0.13).abs() < 0.007 && !(x > 0.0 && y > 0.0)
            });
            c.paint(cell(0, 1), GREEN, move |u, v| {
                let (x, y) = (u - gx, v - gy);
                let r = (x * x + y * y).sqrt();
                r < 0.11 && (y.atan2(x) + 1.0).abs() < 0.04
            });
        }
        for (k, colour) in [(0, GREEN), (1, GREEN), (2, CYAN), (3, AMBER)] {
            let y = 0.76 + k as f64 * 0.05;
            c.paint(cell(0, 1), colour, move |u, v| {
                (0.12..0.12 + 0.2 + hash(k) * 0.5).contains(&u) && (v - y).abs() < 0.012
            });
        }
        // Systems: a plain outline of tanks and pipes, a few readouts.
        c.paint(cell(1, 1), GREEN, |u, v| {
            let line = |a: f64, w: f64| (a).abs() < w;
            ((0.15..0.85).contains(&u) && line(v - 0.45, 0.005))
                || ((0.25..0.75).contains(&v) && (line(u - 0.3, 0.005) || line(u - 0.7, 0.005)))
                || ((0.4..0.6).contains(&u) && (line(v - 0.25, 0.005) || line(v - 0.65, 0.005)))
        });
        c.paint(cell(1, 1), WHITE, |u, v| {
            let boxed = |x0: f64, y0: f64| {
                let (x, y) = (u - x0, v - y0);
                (0.0..0.12).contains(&x)
                    && (0.0..0.06).contains(&y)
                    && (!(0.006..=0.114).contains(&x) || !(0.006..=0.054).contains(&y))
            };
            boxed(0.1, 0.8) || boxed(0.44, 0.8) || boxed(0.78, 0.8)
        });
        Arc::new(c.image())
    })
    .clone()
}

/// The layout of one module of switch rows, 128 pixels square: its
/// rows, each a kind of switch, the same for the picture and its glow.
fn module(c: &mut Canvas, glow: bool, seed: u64) {
    let n = 128;
    // A module's plate with a thin dark seam round it.
    if !glow {
        c.rect((0, 0, n, n), [0.035, 0.04, 0.045]);
        c.rect((2, 2, n - 2, n - 2), [0.1, 0.11, 0.12]);
    }
    for row in 0..4 {
        let y = 10 + row * 30;
        let kind = (hash(seed * 7 + row as u64) * 3.0) as usize;
        let count = 3 + (hash(seed * 13 + row as u64) * 3.0) as usize;
        for k in 0..count {
            let x = 12 + k * (104 / count);
            match kind {
                // Pushbuttons: a dark square face with a lit bar.
                0 => {
                    if !glow {
                        c.rect((x, y, x + 18, y + 18), [0.02, 0.02, 0.025]);
                    }
                    let lit = hash(seed * 31 + (row * 8 + k) as u64);
                    let colour = if lit < 0.15 {
                        AMBER
                    } else if lit < 0.3 {
                        [0.6, 0.65, 0.7]
                    } else if lit < 0.38 {
                        GREEN
                    } else {
                        [0.0; 3]
                    };
                    if glow || lit < 0.38 {
                        c.rect((x + 3, y + 10, x + 15, y + 14), colour);
                    }
                }
                // Toggle switches: a light bat on a dark collar.
                1 => {
                    if !glow {
                        c.paint(
                            (x + 3, y + 3, x + 15, y + 15),
                            [0.02, 0.02, 0.025],
                            |u, v| (u - 0.5).powi(2) + (v - 0.5).powi(2) < 0.25,
                        );
                        c.rect((x + 7, y + 1, x + 11, y + 10), [0.7, 0.72, 0.74]);
                    }
                }
                // Knobs: a dark round knob, a white mark.
                _ => {
                    if !glow {
                        c.paint((x, y, x + 18, y + 18), [0.03, 0.03, 0.035], |u, v| {
                            (u - 0.5).powi(2) + (v - 0.5).powi(2) < 0.25
                        });
                        c.rect((x + 8, y + 2, x + 10, y + 8), [0.8, 0.8, 0.8]);
                    }
                }
            }
            if !glow {
                // A white caption line under each.
                c.rect((x, y + 21, x + 16, y + 23), [0.55, 0.56, 0.58]);
            }
        }
    }
}

/// A 256 square texture of four modules of switch rows (see
/// [`module`]), and with `glow` only its lit buttons, for its glow map.
fn switch_panel_drawn(glow: bool) -> Image {
    let mut c = Canvas::new(256, 256, [0.0; 3]);
    for (k, (i, j)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
        let mut m = Canvas::new(128, 128, [0.0; 3]);
        module(&mut m, glow, k as u64 + 1);
        for y in 0..128 {
            for x in 0..128 {
                c.px[(j * 128 + y) * 256 + i * 128 + x] = m.px[y * 128 + x];
            }
        }
    }
    c.image()
}

/// Switch rows: the overhead, pedestal and consoles repeat it.
pub(super) fn switch_panel() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(switch_panel_drawn(false)))
        .clone()
}

/// Its lit buttons' glow.
pub(super) fn switch_glow() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(switch_panel_drawn(true)))
        .clone()
}

/// A sheepskin cover's soft tufts, 128 square, repeating.
pub(super) fn sheepskin() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        let n = 128;
        let mut c = Canvas::new(n, n, [0.0; 3]);
        // Tufts: soft round blobs at random spots, wrapping round.
        let mut shade = vec![0.0f64; n * n];
        for t in 0..220u64 {
            let (cx, cy) = (hash(t * 3) * n as f64, hash(t * 3 + 1) * n as f64);
            let r = 3.0 + hash(t * 3 + 2) * 5.0;
            for y in 0..n {
                for x in 0..n {
                    let wrap = |a: f64| (a + n as f64 / 2.0).rem_euclid(n as f64) - n as f64 / 2.0;
                    let (dx, dy) = (wrap(x as f64 - cx), wrap(y as f64 - cy));
                    let d = (dx * dx + dy * dy).sqrt() / r;
                    if d < 1.0 {
                        shade[y * n + x] = f64::max(shade[y * n + x], 1.0 - d * d);
                    }
                }
            }
        }
        for (p, s) in c.px.iter_mut().zip(&shade) {
            let v = 0.22 + 0.2 * s;
            *p = [v, v * 0.97, v * 0.92];
        }
        Arc::new(c.image())
    })
    .clone()
}

/// The glareshield's control strip's size the texture covers (metres):
/// a texel a millimetre, so its knobs stay round on the wide, low strip.
pub(super) const STRIP_LONG: f64 = 0.512;
pub(super) const STRIP_TALL: f64 = 0.08;

/// The glareshield's strip of controls, 512 by 80, repeating along it:
/// small dark readouts with their digits over round knobs, and rows of
/// pushbuttons between; with `glow` only what's lit.
pub(super) fn glareshield_strip(glow: bool) -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    static GLOW: OnceLock<Arc<Image>> = OnceLock::new();
    let made = if glow { &GLOW } else { &MADE };
    made.get_or_init(|| {
        let (w, h) = (512, 80);
        let mut c = Canvas::new(w, h, if glow { [0.0; 3] } else { [0.07, 0.075, 0.08] });
        let round = |c: &mut Canvas, cx: usize, cy: usize, r: usize, colour: [f64; 3]| {
            c.paint((cx - r, cy - r, cx + r, cy + r), colour, |u, v| {
                (u - 0.5).powi(2) + (v - 0.5).powi(2) < 0.25
            });
        };
        let mut x = 8;
        let mut k = 0u64;
        while x + 70 < w {
            if k % 3 == 2 {
                // A pair of rows of pushbuttons.
                for row in 0..2 {
                    for b in 0..3 {
                        let (bx, by) = (x + b * 20, 14 + row * 28);
                        if !glow {
                            c.rect((bx, by, bx + 16, by + 16), [0.02, 0.02, 0.025]);
                        }
                        if hash(k * 17 + (row * 3 + b) as u64) < 0.35 {
                            c.rect((bx + 3, by + 10, bx + 13, by + 13), GREEN);
                        }
                    }
                }
                x += 72;
            } else {
                // A readout with its digits, a knob under it.
                if !glow {
                    c.rect((x, 8, x + 56, 28), [0.01, 0.01, 0.012]);
                }
                let colour = if k.is_multiple_of(2) { AMBER } else { GREEN };
                for d in 0..4 {
                    let dx = x + 6 + d * 12;
                    c.rect((dx, 12, dx + 8, 24), colour);
                }
                if !glow {
                    round(&mut c, x + 28, 54, 15, [0.16, 0.17, 0.18]);
                    round(&mut c, x + 28, 54, 11, [0.03, 0.03, 0.035]);
                    c.rect((x + 27, 42, x + 29, 50), [0.8, 0.8, 0.8]);
                }
                x += 70;
            }
            k += 1;
        }
        Arc::new(c.image())
    })
    .clone()
}
