//! Stamps: grey shapes a brush's dab takes, for sculpting and painting.
//!
//! A [`Stamp`] is a square of grey values, 0 to 1, laid over a dab's
//! circle: in Sculpt mode white moves the surface by the brush's full
//! amount and black not at all (or, with [`StampSettings::zero`] above 0,
//! darker than it pushes the other way), and in Paint mode it's how much
//! of the paint goes on. The built-in stamps ([`StampKind`]) are made
//! here, the same on every computer; any project image can be one too
//! ([`Stamp::from_image`], its brightness times its alpha).
//!
//! A dab's stamp turns with [`StampTurn`]: fixed on the view, along the
//! stroke, or at random each dab, plus the angle set.

use std::sync::Arc;

use axcenity_assets::Image;
use glam::{Vec2, Vec3};

/// How many values across a built-in stamp is.
const BUILT_IN_SIZE: usize = 128;
/// An image is shrunk to at most this many values across.
const MAX_SIZE: usize = 256;

/// The built-in stamps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StampKind {
    Dots,
    Pores,
    Noise,
    Cracks,
    Stones,
    Scales,
    Weave,
    Lines,
    Rings,
    Square,
}

impl StampKind {
    pub const ALL: [StampKind; 10] = [
        StampKind::Dots,
        StampKind::Pores,
        StampKind::Noise,
        StampKind::Cracks,
        StampKind::Stones,
        StampKind::Scales,
        StampKind::Weave,
        StampKind::Lines,
        StampKind::Rings,
        StampKind::Square,
    ];

    /// Its name, which is also the stamp's [`Stamp::name`].
    pub fn label(self) -> &'static str {
        match self {
            StampKind::Dots => "Dots",
            StampKind::Pores => "Pores",
            StampKind::Noise => "Noise",
            StampKind::Cracks => "Cracks",
            StampKind::Stones => "Stones",
            StampKind::Scales => "Scales",
            StampKind::Weave => "Weave",
            StampKind::Lines => "Lines",
            StampKind::Rings => "Rings",
            StampKind::Square => "Square",
        }
    }
}

/// A grey shape a dab takes: a square of values from 0 to 1.
#[derive(Clone, Debug)]
pub struct Stamp {
    /// Its name to show (the built-in's label, or the image's path).
    pub name: String,
    size: usize,
    values: Arc<[f32]>,
}

impl PartialEq for Stamp {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.size == other.size
            && (Arc::ptr_eq(&self.values, &other.values) || self.values == other.values)
    }
}

impl Stamp {
    /// A stamp from `size` × `size` values (row by row, the top first).
    /// Values are kept between 0 and 1.
    pub fn new(name: impl Into<String>, size: usize, values: Vec<f32>) -> Stamp {
        let size = size.max(1);
        let mut values = values;
        values.resize(size * size, 0.0);
        for v in &mut values {
            *v = if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        Stamp {
            name: name.into(),
            size,
            values: values.into(),
        }
    }

    /// One of the built-in stamps.
    pub fn built_in(kind: StampKind) -> Stamp {
        let n = BUILT_IN_SIZE;
        let mut values = Vec::with_capacity(n * n);
        for row in 0..n {
            for column in 0..n {
                // -1 to 1 across, y up.
                let x = (column as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let y = 1.0 - (row as f32 + 0.5) / n as f32 * 2.0;
                values.push(built_in_value(kind, x, y));
            }
        }
        Stamp::new(kind.label(), n, values)
    }

    /// A stamp from an image: its brightness times its alpha, shrunk to
    /// at most 256 across and set in the middle of a square (a wide
    /// image's top and bottom are empty).
    pub fn from_image(name: impl Into<String>, image: &Image) -> Stamp {
        let (width, height) = (image.width.max(1) as usize, image.height.max(1) as usize);
        let rgba = image.rgba();
        let longest = width.max(height);
        let size = longest.min(MAX_SIZE);
        let scale = longest as f32 / size as f32;
        // Where the image's top-left lands in the square, in its pixels.
        let (left, top) = (
            (longest - width) as f32 / 2.0,
            (longest - height) as f32 / 2.0,
        );
        let grey = |px: usize, py: usize| -> f32 {
            let k = (py * width + px) * 4;
            let Some(p) = rgba.get(k..k + 4) else {
                return 0.0;
            };
            let luminance =
                (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
            luminance * p[3] as f32 / 255.0
        };
        let mut values = vec![0.0; size * size];
        for row in 0..size {
            for column in 0..size {
                // The square's pixels this value covers, averaged.
                let (x0, y0) = (column as f32 * scale - left, row as f32 * scale - top);
                let (x1, y1) = (x0 + scale, y0 + scale);
                let (mut total, mut count) = (0.0, 0usize);
                let ys = (y0.max(0.0).floor() as usize)..(y1.min(height as f32).ceil() as usize);
                for py in ys {
                    let xs = (x0.max(0.0).floor() as usize)..(x1.min(width as f32).ceil() as usize);
                    for px in xs {
                        total += grey(px, py);
                        count += 1;
                    }
                }
                let covered = ((x1.min(width as f32) - x0.max(0.0)).max(0.0)
                    * (y1.min(height as f32) - y0.max(0.0)).max(0.0))
                    / (scale * scale);
                if count > 0 {
                    values[row * size + column] = total / count as f32 * covered.min(1.0);
                }
            }
        }
        Stamp::new(name, size, values)
    }

    /// How many values across it is.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Its value at (`x`, `y`), each -1 to 1 across the dab (y up),
    /// blended between the nearest four; 0 outside.
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        if !(x.is_finite() && y.is_finite()) || x.abs() > 1.0 || y.abs() > 1.0 {
            return 0.0;
        }
        let n = self.size as f32;
        let u = (x + 1.0) * 0.5 * n - 0.5;
        let v = (1.0 - y) * 0.5 * n - 0.5;
        let (c0, r0) = (u.floor(), v.floor());
        let (fu, fv) = (u - c0, v - r0);
        let at = |c: f32, r: f32| -> f32 {
            let (c, r) = (
                c.clamp(0.0, n - 1.0) as usize,
                r.clamp(0.0, n - 1.0) as usize,
            );
            self.values[r * self.size + c]
        };
        let top = at(c0, r0) * (1.0 - fu) + at(c0 + 1.0, r0) * fu;
        let bottom = at(c0, r0 + 1.0) * (1.0 - fu) + at(c0 + 1.0, r0 + 1.0) * fu;
        top * (1.0 - fv) + bottom * fv
    }

    /// A `size` × `size` grey picture of it (row by row, the top first),
    /// for its button.
    pub fn thumbnail(&self, size: usize) -> Vec<u8> {
        let size = size.max(1);
        let mut bytes = Vec::with_capacity(size * size);
        for row in 0..size {
            for column in 0..size {
                let x = (column as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let y = 1.0 - (row as f32 + 0.5) / size as f32 * 2.0;
                bytes.push((self.sample(x, y) * 255.0).round() as u8);
            }
        }
        bytes
    }
}

/// How a dab's stamp is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StampTurn {
    /// Upright on the view (plus the angle).
    #[default]
    Fixed,
    /// Its top points the way the stroke goes.
    Follow,
    /// A new way each dab.
    Random,
}

impl StampTurn {
    pub const ALL: [StampTurn; 3] = [StampTurn::Fixed, StampTurn::Follow, StampTurn::Random];
}

/// A brush's stamp and how it's laid on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StampSettings {
    /// None: the plain round brush.
    pub stamp: Option<Stamp>,
    pub turn: StampTurn,
    /// Degrees, anticlockwise on the view.
    pub angle: f32,
    /// Sculpting only: the grey that leaves the surface as it is (0 to 1).
    /// Lighter moves it the brush's way, darker the other way.
    pub zero: f32,
}

impl StampSettings {
    /// The stamp's turn for a dab, in radians anticlockwise on the view:
    /// `heading` is the way the stroke goes there (anticlockwise from
    /// the view's right) and `spin` a random turn of the dab's own.
    pub fn turn_for(&self, heading: f32, spin: f32) -> f32 {
        let base = match self.turn {
            StampTurn::Fixed => 0.0,
            // The stamp's top along the stroke: upright is a quarter turn
            // anticlockwise from the right.
            StampTurn::Follow => heading - std::f32::consts::FRAC_PI_2,
            StampTurn::Random => spin,
        };
        base + self.angle.to_radians()
    }

    /// How much of the brush goes on at (`x`, `y`) of the stamp (each -1
    /// to 1, y up): 1 without a stamp. Below `zero` it's below 0 (the
    /// other way), down to -1 at black.
    pub fn shape(&self, x: f32, y: f32) -> f32 {
        let Some(stamp) = &self.stamp else {
            return 1.0;
        };
        let value = stamp.sample(x, y);
        let zero = self.zero.clamp(0.0, 1.0);
        if value >= zero {
            if zero >= 1.0 {
                0.0
            } else {
                (value - zero) / (1.0 - zero)
            }
        } else {
            (value - zero) / zero
        }
    }

    /// [`StampSettings::shape`] at `at` on the view, for a dab at
    /// `center`, `radius` points wide, turned `turn` radians.
    pub fn on_view(&self, at: Vec2, center: Vec2, radius: f32, turn: f32) -> f32 {
        if self.stamp.is_none() {
            return 1.0;
        }
        let d = (at - center) / radius.max(1e-6);
        // The view's y runs down; the stamp's runs up.
        let (sin, cos) = turn.sin_cos();
        let up = Vec2::new(-sin, -cos);
        let right = Vec2::new(cos, -sin);
        self.shape(d.dot(right), d.dot(up))
    }

    /// [`StampSettings::shape`] at `local` (a point less the dab's
    /// middle, in the model's units) for a dab `radius` across on a
    /// surface facing `normal` (toward the viewer), its stamp's top
    /// pointing along `up`.
    pub fn on_surface(&self, local: Vec3, normal: Vec3, up: Vec3, radius: f32) -> f32 {
        if self.stamp.is_none() {
            return 1.0;
        }
        let up = (up - normal * up.dot(normal))
            .try_normalize()
            .unwrap_or_else(|| normal.any_orthonormal_vector());
        // With the normal toward the viewer, right is up × toward-viewer.
        let right = up.cross(normal);
        let radius = radius.max(1e-6);
        self.shape(local.dot(right) / radius, local.dot(up) / radius)
    }
}

/// A random value, 0 to 1, for a lattice point.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(0x8da6_b343)
        .wrapping_add((y as u32).wrapping_mul(0xd816_3841))
        .wrapping_add(seed.wrapping_mul(0xcb1a_b31f));
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 0x0100_0000 as f32
}

/// Smooth value noise at (x, y), 0 to 1.
fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (ix, iy) = (x0 as i32, y0 as i32);
    let a = hash(ix, iy, seed);
    let b = hash(ix + 1, iy, seed);
    let c = hash(ix, iy + 1, seed);
    let d = hash(ix + 1, iy + 1, seed);
    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sy
}

/// Four octaves of value noise, 0 to 1.
fn fractal_noise(x: f32, y: f32, seed: u32) -> f32 {
    let (mut total, mut weight, mut scale, mut sum) = (0.0, 1.0, 1.0, 0.0);
    for octave in 0..4 {
        total += value_noise(x * scale, y * scale, seed + octave) * weight;
        sum += weight;
        weight *= 0.5;
        scale *= 2.0;
    }
    total / sum
}

/// The distances to the nearest and second nearest of a jittered grid's
/// points (one per cell, `cells` across the stamp).
fn cell_distances(x: f32, y: f32, cells: f32, seed: u32) -> (f32, f32) {
    let (px, py) = ((x + 1.0) * 0.5 * cells, (y + 1.0) * 0.5 * cells);
    let (cx, cy) = (px.floor() as i32, py.floor() as i32);
    let (mut first, mut second) = (f32::MAX, f32::MAX);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (gx, gy) = (cx + dx, cy + dy);
            let jx = gx as f32 + 0.15 + 0.7 * hash(gx, gy, seed);
            let jy = gy as f32 + 0.15 + 0.7 * hash(gx, gy, seed + 1);
            let d = ((px - jx).powi(2) + (py - jy).powi(2)).sqrt();
            if d < first {
                second = first;
                first = d;
            } else if d < second {
                second = d;
            }
        }
    }
    (first, second)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A built-in stamp's value at (x, y), each -1 to 1 (y up).
fn built_in_value(kind: StampKind, x: f32, y: f32) -> f32 {
    use std::f32::consts::PI;
    match kind {
        StampKind::Dots => {
            // Staggered rows of round dots, 5 across.
            let rows = 5.0;
            let (gx, gy) = ((x + 1.0) * 0.5 * rows, (y + 1.0) * 0.5 * rows);
            let row = gy.floor();
            let shift = if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
            let (fx, fy) = ((gx + shift).fract() - 0.5, gy.fract() - 0.5);
            let d = (fx * fx + fy * fy).sqrt() / 0.35;
            if d < 1.0 { (1.0 - d * d).sqrt() } else { 0.0 }
        }
        StampKind::Pores => {
            // Small bumps where a scattered set of points fall.
            let (first, _) = cell_distances(x, y, 14.0, 7);
            let size = 0.22 + 0.12 * hash((x * 7.0) as i32, (y * 7.0) as i32, 3);
            smoothstep(size, 0.0, first)
        }
        StampKind::Noise => fractal_noise((x + 1.0) * 4.0, (y + 1.0) * 4.0, 11),
        StampKind::Cracks => {
            // Lines where two cells meet, wobbled a little.
            let wobble = (fractal_noise(x * 3.0 + 5.0, y * 3.0 + 5.0, 21) - 0.5) * 0.25;
            let (first, second) = cell_distances(x + wobble, y - wobble, 6.0, 23);
            smoothstep(0.09, 0.0, second - first)
        }
        StampKind::Stones => {
            // Raised, rounded cells with grooves between.
            let (first, second) = cell_distances(x, y, 5.0, 31);
            let edge = second - first;
            smoothstep(0.02, 0.35, edge) * (0.85 + 0.15 * (1.0 - first.min(1.0)))
        }
        StampKind::Scales => {
            // Rows of half-discs, each row over the one below and half a
            // scale along.
            let rows = 5.0;
            let (gx, gy) = ((x + 1.0) * 0.5 * rows, (y + 1.0) * 0.5 * rows);
            let mut best: f32 = 0.0;
            // A scale's round edge hangs down; the row above covers it.
            for lift in [0.0_f32, 1.0] {
                let row = (gy + lift).floor();
                let shift = if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
                let fx = (gx + shift).fract() - 0.5;
                let fy = gy + lift - row - 1.0;
                let d = (fx * fx + fy * fy).sqrt() / 0.62;
                if d < 1.0 {
                    let height = (1.0 - d * d).sqrt() * (0.55 + 0.45 * (fy + 1.0));
                    best = best.max(height);
                }
            }
            best.clamp(0.0, 1.0)
        }
        StampKind::Weave => {
            // Threads along x and y, crossing over and under.
            let threads = 6.0;
            let (gx, gy) = ((x + 1.0) * 0.5 * threads, (y + 1.0) * 0.5 * threads);
            let (cx, cy) = (gx.floor() as i32, gy.floor() as i32);
            let across = (gy.fract() * PI).sin();
            let down = (gx.fract() * PI).sin();
            let over = (cx + cy) % 2 == 0;
            // The thread on top rises along its length.
            let along_x = across * (0.6 + 0.4 * (gx.fract() * PI).sin());
            let along_y = down * (0.6 + 0.4 * (gy.fract() * PI).sin());
            if over {
                along_x.max(along_y * 0.5)
            } else {
                along_y.max(along_x * 0.5)
            }
        }
        StampKind::Lines => {
            let wobble = (fractal_noise(x * 2.0 + 3.0, y * 0.5, 41) - 0.5) * 0.3;
            let ridges = ((x + wobble) * 5.0 * PI).cos();
            0.5 + 0.5 * ridges
        }
        StampKind::Rings => {
            let r = (x * x + y * y).sqrt();
            if r > 1.0 {
                0.0
            } else {
                0.5 + 0.5 * (r * 4.0 * 2.0 * PI).cos()
            }
        }
        StampKind::Square => {
            let edge = x.abs().max(y.abs());
            smoothstep(0.75, 0.7, edge)
        }
    }
}
