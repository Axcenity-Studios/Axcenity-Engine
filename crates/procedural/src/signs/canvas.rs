//! A road sign's face, drawn as a picture: shapes filled with smooth
//! edges, and words in the sign font, laid out in the sign's own inches.
//!
//! Coordinates are inches from the middle of the sign's face, X to the
//! right and Y up, as the sign is drawn in the MUTCD's sign book. The
//! picture covers the face's box and a little more, so the plate's edge
//! never shows a sliver past it.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use ab_glyph_rasterizer::{Rasterizer, point};
use axcenity_assets::Image;
use glam::Vec2;
use std::sync::OnceLock;

/// A colour, sRGB 0 to 1.
pub(crate) type Rgb = [f32; 3];

/// The sign font, Overpass Bold, after the FHWA's highway letters (SIL
/// Open Font License, `assets/fonts/Overpass-OFL.txt`), and how tall its
/// capital H is for each pixel of its scale. Read once.
fn font() -> Option<&'static (FontRef<'static>, f32)> {
    static FONT: OnceLock<(FontRef<'static>, f32)> = OnceLock::new();
    if let Some(font) = FONT.get() {
        return Some(font);
    }
    // On the web the file arrives after the engine starts: asked again.
    let bytes = axcenity_platform::embedded!("fonts/Overpass-Bold.ttf").bytes()?;
    let font = FontRef::try_from_slice(bytes).ok()?;
    let cap = cap_ratio(&font);
    Some(FONT.get_or_init(|| (font, cap)))
}

/// Whether words can be written yet (on the web, once the font arrives).
pub(crate) fn has_font() -> bool {
    font().is_some()
}

/// How wide `line` is in inches with capitals `cap` inches tall.
pub(crate) fn text_width(line: &str, cap: f32) -> f32 {
    let Some((font, cap_ratio)) = font() else {
        return line.chars().count() as f32 * cap * 0.8;
    };
    let scaled = font.as_scaled(PxScale::from(cap / cap_ratio));
    let mut width = 0.0;
    let mut last = None;
    for c in line.chars() {
        let glyph = scaled.glyph_id(c);
        if let Some(last) = last {
            width += scaled.kern(last, glyph);
        }
        width += scaled.h_advance(glyph);
        last = Some(glyph);
    }
    width
}

/// Inches past the face's box the picture reaches on every side.
const BLEED: f32 = 0.5;

/// A face being drawn.
pub(crate) struct Canvas {
    width: usize,
    height: usize,
    /// Pixels an inch.
    scale: f32,
    /// The face's box, in inches: its half width and half height.
    half: Vec2,
    pixels: Vec<Rgb>,
}

impl Canvas {
    /// A face `inches` across and up, `longest` pixels along its longer
    /// side, all `ground`.
    pub(crate) fn new(inches: Vec2, longest: u32, ground: Rgb) -> Canvas {
        let reach = inches + Vec2::splat(2.0 * BLEED);
        let scale = longest as f32 / reach.x.max(reach.y).max(1.0);
        let width = ((reach.x * scale).ceil() as usize).max(4);
        let height = ((reach.y * scale).ceil() as usize).max(4);
        Canvas {
            width,
            height,
            scale,
            half: inches / 2.0,
            pixels: vec![ground; width * height],
        }
    }

    /// Where `at` (inches on the face) is in the picture, in pixels.
    fn pixel(&self, at: Vec2) -> Vec2 {
        Vec2::new(
            (at.x + self.half.x + BLEED) * self.scale,
            (self.half.y + BLEED - at.y) * self.scale,
        )
    }

    /// Where each point of the face (inches) is on the picture.
    pub(crate) fn uv_map(&self) -> UvMap {
        UvMap {
            offset: self.half + Vec2::splat(BLEED),
            scale: Vec2::new(
                self.scale / self.width as f32,
                self.scale / self.height as f32,
            ),
        }
    }

    /// Paints `color` over everything inside `solids` and outside `holes`
    /// (each a closed outline, either way round), with smooth edges.
    pub(crate) fn fill(&mut self, solids: &[Vec<Vec2>], holes: &[Vec<Vec2>], color: Rgb) {
        let mut raster = Rasterizer::new(self.width, self.height);
        for (outline, solid) in solids
            .iter()
            .map(|o| (o, true))
            .chain(holes.iter().map(|o| (o, false)))
        {
            if outline.len() < 3 {
                continue;
            }
            // Solids one way round and holes the other, so a hole cancels
            // the solid it's in and solids that overlap add up.
            let backward = (signed_area(outline) < 0.0) == solid;
            let n = outline.len();
            for i in 0..n {
                let (a, b) = if backward {
                    (outline[(i + 1) % n], outline[i])
                } else {
                    (outline[i], outline[(i + 1) % n])
                };
                // Held inside across: the rasterizer runs a line past the
                // right edge into the next row.
                let most = self.width as f32 - 0.01;
                let (a, b) = (self.pixel(a), self.pixel(b));
                raster.draw_line(
                    point(a.x.clamp(0.0, most), a.y),
                    point(b.x.clamp(0.0, most), b.y),
                );
            }
        }
        let pixels = &mut self.pixels;
        raster.for_each_pixel(|i, cover| {
            let cover = cover.clamp(0.0, 1.0);
            if cover > 0.0 {
                let p = &mut pixels[i];
                for c in 0..3 {
                    p[c] += (color[c] - p[c]) * cover;
                }
            }
        });
    }

    /// Paints `color` along `points` (an open line), `width` inches wide,
    /// with round joints, its ends round or cut square.
    pub(crate) fn stroke(&mut self, points: &[Vec2], width: f32, round: bool, color: Rgb) {
        let solids = stroke(points, width, round);
        self.fill(&solids, &[], color);
    }

    /// Writes `line` in `color`, its capitals `cap` inches tall, centred
    /// on `middle` (inches; its Y the line's foot), squeezed narrower to
    /// fit within `widest` inches when it's wider.
    pub(crate) fn text(&mut self, line: &str, middle: Vec2, cap: f32, widest: f32, color: Rgb) {
        let Some((font, cap_ratio)) = font() else {
            return;
        };
        let wide = text_width(line, cap);
        let squeeze = if wide > widest && wide > 0.0 {
            widest / wide
        } else {
            1.0
        };
        let size = cap / cap_ratio * self.scale;
        let scale = PxScale {
            x: size * squeeze,
            y: size,
        };
        let scaled = font.as_scaled(scale);
        let start = self.pixel(Vec2::new(middle.x - wide * squeeze / 2.0, middle.y));
        let mut x = start.x;
        let mut last = None;
        let (width, height) = (self.width as i64, self.height as i64);
        for c in line.chars() {
            let id = scaled.glyph_id(c);
            if let Some(last) = last {
                x += scaled.kern(last, id);
            }
            let glyph = id.with_scale_and_position(scale, ab_glyph::point(x, start.y));
            x += scaled.h_advance(id);
            last = Some(id);
            let Some(outlined) = font.outline_glyph(glyph) else {
                continue;
            };
            let bounds = outlined.px_bounds();
            let pixels = &mut self.pixels;
            outlined.draw(|gx, gy, cover| {
                let px = bounds.min.x as i64 + i64::from(gx);
                let py = bounds.min.y as i64 + i64::from(gy);
                if px < 0 || py < 0 || px >= width || py >= height || cover <= 0.0 {
                    return;
                }
                let p = &mut pixels[(py * width + px) as usize];
                let cover = cover.min(1.0);
                for k in 0..3 {
                    p[k] += (color[k] - p[k]) * cover;
                }
            });
        }
    }

    /// Writes `lines` one under another in `color`, centred across at
    /// `x`, capitals `cap` tall and `gap` inches of space between lines,
    /// the block's middle at `y`. Each line is squeezed to `widest`.
    pub(crate) fn lines(
        &mut self,
        lines: &[&str],
        (x, y): (f32, f32),
        cap: f32,
        gap: f32,
        widest: f32,
        color: Rgb,
    ) {
        let count = lines.len() as f32;
        let tall = count * cap + (count - 1.0).max(0.0) * gap;
        let mut foot = y + tall / 2.0 - cap;
        for line in lines {
            self.text(line, Vec2::new(x, foot), cap, widest, color);
            foot -= cap + gap;
        }
    }

    /// The face as an image: sRGB, opaque.
    pub(crate) fn image(&self) -> Image {
        let mut rgba = Vec::with_capacity(self.pixels.len() * 4);
        for p in &self.pixels {
            for c in p {
                rgba.push((c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
            rgba.push(255);
        }
        Image::new(self.width as u32, self.height as u32, rgba)
    }
}

/// Where each point of a face (inches) is on its picture: 0 to 1 across
/// and down, the plate's texture coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UvMap {
    offset: Vec2,
    scale: Vec2,
}

impl UvMap {
    pub(crate) fn at(&self, p: Vec2) -> [f32; 2] {
        [
            (p.x + self.offset.x) * self.scale.x,
            (self.offset.y - p.y) * self.scale.y,
        ]
    }
}

/// How tall the font's capital H is for each pixel of its scale.
fn cap_ratio(font: &FontRef<'static>) -> f32 {
    let glyph = font
        .glyph_id('H')
        .with_scale_and_position(PxScale::from(1000.0), ab_glyph::point(0.0, 0.0));
    font.outline_glyph(glyph)
        .map_or(0.7, |o| (o.px_bounds().height() / 1000.0).max(0.1))
}

/// Twice the area inside `points` (positive anticlockwise, Y up).
pub(crate) fn signed_area(points: &[Vec2]) -> f32 {
    let n = points.len();
    (0..n)
        .map(|i| points[i].perp_dot(points[(i + 1) % n]))
        .sum()
}

/// `points` anticlockwise (Y up).
pub(crate) fn anticlockwise(mut points: Vec<Vec2>) -> Vec<Vec2> {
    if signed_area(&points) < 0.0 {
        points.reverse();
    }
    points
}

/// A circle round `middle`, `radius` inches.
pub(crate) fn circle(middle: Vec2, radius: f32) -> Vec<Vec2> {
    let steps = ((radius * 6.0).ceil() as usize).clamp(24, 96);
    (0..steps)
        .map(|i| {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            middle + Vec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// A box from `min` to `max`.
pub(crate) fn rect(min: Vec2, max: Vec2) -> Vec<Vec2> {
    vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)]
}

/// The outlines a line along `points`, `width` wide, covers: a box along
/// each stretch and a disc at each joint (and at the ends when `round`),
/// all anticlockwise so they add up where they overlap.
pub(crate) fn stroke(points: &[Vec2], width: f32, round: bool) -> Vec<Vec<Vec2>> {
    let half = width / 2.0;
    let mut out = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let along = (b - a).normalize_or_zero();
        if along == Vec2::ZERO {
            continue;
        }
        let side = along.perp() * half;
        out.push(anticlockwise(vec![a - side, b - side, b + side, a + side]));
    }
    let last = points.len().saturating_sub(1);
    for (i, &p) in points.iter().enumerate() {
        if round || (i > 0 && i < last) {
            out.push(circle(p, half));
        }
    }
    out
}

/// The points of a quadratic curve from `a` to `c`, bent toward `b`.
pub(crate) fn curve(a: Vec2, b: Vec2, c: Vec2, steps: usize) -> Vec<Vec2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            a * (1.0 - t) * (1.0 - t) + b * 2.0 * t * (1.0 - t) + c * t * t
        })
        .collect()
}

/// `outline` moved `by` inches inward (outward when negative): each side
/// pushed in along its normal, and the corners where they meet again. For
/// a convex outline.
pub(crate) fn inset(outline: &[Vec2], by: f32) -> Vec<Vec2> {
    let outline = anticlockwise(outline.to_vec());
    let n = outline.len();
    if n < 3 || by == 0.0 {
        return outline;
    }
    // Each side as a point on it and its direction, moved in.
    let sides: Vec<(Vec2, Vec2)> = (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let along = (b - a).normalize_or_zero();
            (a + along.perp() * by, along)
        })
        .collect();
    (0..n)
        .map(|i| {
            let (p, d) = sides[(i + n - 1) % n];
            let (q, e) = sides[i];
            let cross = d.perp_dot(e);
            if cross.abs() < 1e-6 {
                q
            } else {
                p + d * ((q - p).perp_dot(e) / cross)
            }
        })
        .collect()
}

/// `outline` (convex) with each corner rounded to `radius` inches, the
/// round cut into steps a few degrees apart. A corner too short for the
/// radius is rounded as much as its sides allow.
pub(crate) fn rounded(outline: &[Vec2], radius: f32) -> Vec<Vec2> {
    let outline = anticlockwise(outline.to_vec());
    let n = outline.len();
    if n < 3 || radius <= 0.0 {
        return outline;
    }
    let mut out = Vec::with_capacity(n * 8);
    for i in 0..n {
        let (prev, at, next) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
        let (to_prev, to_next) = (prev - at, next - at);
        let (d1, d2) = (to_prev.normalize_or_zero(), to_next.normalize_or_zero());
        let cos = d1.dot(d2).clamp(-1.0, 1.0);
        let half = cos.acos() / 2.0;
        if half <= 1e-3 || half >= std::f32::consts::FRAC_PI_2 - 1e-3 {
            out.push(at);
            continue;
        }
        // How far along each side the round starts, held to half a side.
        let mut reach = radius / half.tan();
        let most = to_prev.length().min(to_next.length()) * 0.5;
        let mut r = radius;
        if reach > most {
            reach = most;
            r = reach * half.tan();
        }
        let middle = at + (d1 + d2).normalize_or_zero() * (r / half.sin());
        let (from, to) = (at + d1 * reach - middle, at + d2 * reach - middle);
        let (a0, mut a1) = (from.y.atan2(from.x), to.y.atan2(to.x));
        // Anticlockwise round the outline means anticlockwise round each
        // corner's middle.
        while a1 < a0 {
            a1 += std::f32::consts::TAU;
        }
        let steps = (((a1 - a0) / 0.12).ceil() as usize).max(2);
        for k in 0..=steps {
            let a = a0 + (a1 - a0) * k as f32 / steps as f32;
            out.push(middle + Vec2::new(a.cos(), a.sin()) * r);
        }
    }
    out
}

/// A regular polygon of `sides` round `middle`, its corners `radius`
/// out, the first `start` radians round from +X.
pub(crate) fn regular(middle: Vec2, sides: usize, radius: f32, start: f32) -> Vec<Vec2> {
    (0..sides)
        .map(|i| {
            let a = start + i as f32 / sides as f32 * std::f32::consts::TAU;
            middle + Vec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// Mirrors `points` across the face's middle, left for right.
pub(crate) fn mirrored(points: &[Vec2]) -> Vec<Vec2> {
    points.iter().map(|p| Vec2::new(-p.x, p.y)).collect()
}

/// The part of `outline` above `y` (`above`) or below it, cut along the
/// line. Any outline, either way round.
pub(crate) fn cut_at(outline: &[Vec2], y: f32, above: bool) -> Vec<Vec2> {
    let inside = |p: Vec2| if above { p.y >= y } else { p.y <= y };
    let n = outline.len();
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if inside(a) {
            out.push(a);
        }
        if inside(a) != inside(b) {
            let t = (y - a.y) / (b.y - a.y);
            out.push(a + (b - a) * t);
        }
    }
    out
}

/// `points` grown `by` times round `middle`.
pub(crate) fn scaled(points: &[Vec2], middle: Vec2, by: f32) -> Vec<Vec2> {
    points.iter().map(|&p| middle + (p - middle) * by).collect()
}

/// `points` moved `by`.
pub(crate) fn moved(points: &[Vec2], by: Vec2) -> Vec<Vec2> {
    points.iter().map(|&p| p + by).collect()
}
