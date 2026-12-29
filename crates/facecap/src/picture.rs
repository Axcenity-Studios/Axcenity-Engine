//! A camera picture, and the turned square crops the face models read.

use glam::Vec2;

/// One camera picture: 8-bit RGB, rows top to bottom, no padding between
/// rows (`rgb.len() == width * height * 3`).
#[derive(Clone, Copy, Debug)]
pub struct Picture<'a> {
    pub width: u32,
    pub height: u32,
    pub rgb: &'a [u8],
}

impl<'a> Picture<'a> {
    /// `None` when `rgb` doesn't hold exactly `width × height` pixels.
    pub fn new(width: u32, height: u32, rgb: &'a [u8]) -> Option<Picture<'a>> {
        (width > 0 && height > 0 && rgb.len() == width as usize * height as usize * 3)
            .then_some(Picture { width, height, rgb })
    }

    pub fn size(&self) -> Vec2 {
        Vec2::new(self.width as f32, self.height as f32)
    }

    /// The colour at `p`, blended from the four nearest pixels. Picture
    /// places in this crate count pixels the way Google's runner does: the
    /// top left pixel's centre is `(0, 0)`. Outside the picture is black.
    fn sample(&self, p: Vec2) -> [f32; 3] {
        let (x, y) = (p.x, p.y);
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let (x0, y0) = (x0 as i64, y0 as i64);
        let mut out = [0.0; 3];
        for (dy, wy) in [(0, 1.0 - fy), (1, fy)] {
            for (dx, wx) in [(0, 1.0 - fx), (1, fx)] {
                let (px, py) = (x0 + dx, y0 + dy);
                if px < 0 || py < 0 || px >= self.width as i64 || py >= self.height as i64 {
                    continue;
                }
                let i = (py as usize * self.width as usize + px as usize) * 3;
                let w = wx * wy;
                for (c, o) in out.iter_mut().enumerate() {
                    *o += w * self.rgb[i + c] as f32;
                }
            }
        }
        out
    }
}

/// A square-or-not box on the picture, turned by `rotation` radians
/// (clockwise on screen, since picture y runs down), in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub center: Vec2,
    pub size: Vec2,
    pub rotation: f32,
}

impl Region {
    /// The point on the picture at `uv` in the region (`(0, 0)` its top
    /// left corner, `(1, 1)` its bottom right, before turning).
    pub fn to_picture(&self, uv: Vec2) -> Vec2 {
        let local = (uv - Vec2::splat(0.5)) * self.size;
        self.center + Vec2::from_angle(self.rotation).rotate(local)
    }

    /// The same region grown by `scale` and made square on its longer
    /// side, as Google's tracker frames a face for the next model.
    pub fn grown_square(&self, scale: f32) -> Region {
        let side = self.size.max_element() * scale;
        Region {
            center: self.center,
            size: Vec2::splat(side),
            rotation: self.rotation,
        }
    }

    /// The square that holds the whole picture, centred on it: the model
    /// sees the picture shrunk with black bars, keeping its shape.
    pub fn whole(picture: &Picture) -> Region {
        let size = picture.size();
        Region {
            center: size * 0.5,
            size: Vec2::splat(size.max_element()),
            rotation: 0.0,
        }
    }

    /// The upright box around `points`, turned so the line from `from` to
    /// `to` (two of the points, such as the eye corners) runs level.
    pub fn around(points: impl Iterator<Item = Vec2>, from: Vec2, to: Vec2) -> Option<Region> {
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = Vec2::splat(f32::NEG_INFINITY);
        for p in points {
            min = min.min(p);
            max = max.max(p);
        }
        if !(min.x < max.x && min.y < max.y) {
            return None;
        }
        Some(Region {
            center: (min + max) * 0.5,
            size: max - min,
            rotation: level_angle(from, to),
        })
    }

    /// Samples the region into a `side × side` RGB grid for a model, each
    /// channel mapped from 0-255 onto `low..high`.
    pub fn crop(&self, picture: &Picture, side: usize, low: f32, high: f32) -> Vec<f32> {
        let mut out = Vec::with_capacity(side * side * 3);
        let scale = (high - low) / 255.0;
        // Google's runner maps the crop's pixel corners, not centres, onto
        // the picture (an OpenCV affine warp over pixel indices); sampling
        // at centres shifts a 1280-pixel picture's face finder ~4 pixels.
        let step = 1.0 / side as f32;
        for row in 0..side {
            for col in 0..side {
                let uv = Vec2::new(col as f32 * step, row as f32 * step);
                let rgb = picture.sample(self.to_picture(uv));
                out.extend(rgb.map(|v| low + v * scale));
            }
        }
        out
    }
}

/// The turn that makes the line from `from` to `to` level, as Google's
/// tracker works it out (zero when `to` is straight right of `from`).
pub fn level_angle(from: Vec2, to: Vec2) -> f32 {
    let d = to - from;
    normalize_angle(-(-d.y).atan2(d.x))
}

/// `angle` brought into `-π..π`.
pub fn normalize_angle(angle: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    angle - tau * ((angle + std::f32::consts::PI) / tau).floor()
}
