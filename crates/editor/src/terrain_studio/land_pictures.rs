//! The Land step's pictures: each landscape drawn small, as if seen from a
//! hill at its south edge, so it can be picked by how it looks rather than
//! by its name (Paul 2026-12-29: the presets "do not change", and nothing
//! showed what one would make). They're made here on the CPU from the
//! generator's own heights at a small size, so a project's own world
//! presets get a true picture too, and kept once made.
//!
//! The drawing is a "voxel space" heightfield march: for each column of
//! the picture, a ray steps away from the eye over the heights, and each
//! step paints the column from the height it reaches on screen up to the
//! last one painted, so nearer hills hide farther ones.

use std::collections::HashMap;

use axcenity_render::glam::Vec2;
use axcenity_terrain::generate::{self, GeneratorSettings, Preset, Target};
use axcenity_terrain::job::JobControl;
use eframe::egui;

/// Points across and up a picture.
pub const PICTURE: egui::Vec2 = egui::vec2(120.0, 72.0);

/// Samples along each side of the heights a picture is made from.
const SAMPLES: usize = 129;

/// The world size and height range pictures are made at: the built-in
/// world presets' (`world_presets::BUILT_IN_HEIGHT`).
const WORLD: f32 = 512.0;
const HEIGHT: f32 = 128.0;

/// Pictures made so far, by the settings they show.
#[derive(Default)]
pub struct LandPictures {
    made: HashMap<String, egui::TextureHandle>,
}

impl LandPictures {
    /// The picture of `settings`' landscape, made the first time it's asked
    /// for. The seed is part of it, so a new variation gets a new picture.
    pub fn of(&mut self, ctx: &egui::Context, settings: &GeneratorSettings) -> egui::TextureHandle {
        let key = settings.to_json();
        self.made
            .entry(key)
            .or_insert_with_key(|key| {
                ctx.load_texture(
                    format!("land picture {key}"),
                    picture(settings),
                    egui::TextureOptions::LINEAR,
                )
            })
            .clone()
    }
}

/// How a landscape is coloured: its low and high ground, and whether its
/// peaks are snowy, its low ground sea or its whole ground sand.
struct Look {
    low: [f32; 3],
    high: [f32; 3],
    /// A share of the height range above which the ground is snow.
    snow: Option<f32>,
    /// A share of the height range the sea comes up to.
    sea: Option<f32>,
}

fn look(preset: Preset) -> Look {
    let green = Look {
        low: [88.0, 120.0, 52.0],
        high: [110.0, 138.0, 62.0],
        snow: None,
        sea: None,
    };
    match preset {
        Preset::MountainRange | Preset::AlpineValley => Look {
            high: [120.0, 118.0, 100.0],
            snow: Some(0.72),
            ..green
        },
        Preset::SnowyMountains => Look {
            low: [90.0, 104.0, 70.0],
            high: [130.0, 130.0, 128.0],
            snow: Some(0.5),
            ..green
        },
        Preset::DesertDunes => Look {
            low: [196.0, 160.0, 108.0],
            high: [222.0, 190.0, 136.0],
            ..green
        },
        Preset::RockyHighlands => Look {
            low: [104.0, 112.0, 70.0],
            high: [128.0, 122.0, 104.0],
            ..green
        },
        Preset::Island => Look {
            low: [206.0, 190.0, 140.0],
            high: [80.0, 122.0, 56.0],
            sea: Some(0.3),
            ..green
        },
        Preset::Crater => Look {
            low: [120.0, 110.0, 90.0],
            high: [140.0, 128.0, 104.0],
            ..green
        },
        Preset::RollingHills | Preset::Flatlands | Preset::Custom => green,
    }
}

/// Draws `settings`' landscape, or a plain sky if they can't be used.
pub fn picture(settings: &GeneratorSettings) -> egui::ColorImage {
    let (w, h) = (PICTURE.x as usize, PICTURE.y as usize);
    let target = Target {
        size_x: SAMPLES,
        size_z: SAMPLES,
        world_size: Vec2::splat(WORLD),
    };
    let heights = generate::generate(settings, target, &JobControl::new())
        .ok()
        .flatten()
        .unwrap_or_else(|| vec![0.0; SAMPLES * SAMPLES]);
    draw(&heights, look(settings.preset), w, h)
}

/// Draws heights (0 to 1, `SAMPLES` square) `w` by `h` pixels.
fn draw(heights: &[f32], look: Look, w: usize, h: usize) -> egui::ColorImage {
    let n = SAMPLES;
    // Heights in samples, so slopes and the march share one unit.
    let rise = HEIGHT / WORLD * (n - 1) as f32;
    let (lowest, highest) = heights
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let span = (highest - lowest).max(1e-6);
    let sea = look.sea.map(|share| lowest + span * share);
    let at = |x: usize, z: usize| heights[z.min(n - 1) * n + x.min(n - 1)];
    // The ground's colour at each sample, lit from the north-west.
    let light = [-0.5_f32, 0.75, 0.4];
    let length = (light[0] * light[0] + light[1] * light[1] + light[2] * light[2]).sqrt();
    let mut colour = vec![[0.0_f32; 3]; n * n];
    for z in 0..n {
        for x in 0..n {
            let gx = (at(x + 1, z) - at(x.saturating_sub(1), z)) * rise / 2.0;
            let gz = (at(x, z + 1) - at(x, z.saturating_sub(1))) * rise / 2.0;
            let up = 1.0 / (gx * gx + gz * gz + 1.0).sqrt();
            let normal = [-gx * up, up, -gz * up];
            let lit = (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2]) / length;
            let shade = lit.clamp(0.0, 1.0) * 0.75 + 0.35;
            let t = (at(x, z) - lowest) / span;
            let mut c = mix(look.low, look.high, t);
            let rock = ((1.0 - up - 0.18) * 4.0).clamp(0.0, 1.0);
            c = mix(c, [118.0, 112.0, 104.0], rock);
            if let Some(snow) = look.snow {
                let s = ((t - snow) * 8.0).clamp(0.0, 1.0) * (1.0 - rock);
                c = mix(c, [236.0, 240.0, 246.0], s);
            }
            colour[z * n + x] = c.map(|v| v * shade);
        }
    }
    let fog = FOG;
    let mut pixels = vec![egui::Color32::BLACK; w * h];
    for y in 0..h {
        for x in 0..w {
            pixels[y * w + x] = sky(y, h);
        }
    }
    // The eye: past the south edge, above the highest hill, looking north.
    let size = (n - 1) as f32;
    let eye = [size / 2.0, -size * 0.42];
    let eye_height = highest * rise + size * 0.32;
    let horizon = h as f32 * 0.18;
    let half_fov = 32.0_f32.to_radians();
    let scale = (w as f32 / 2.0) / half_fov.tan();
    let far = size * 1.7;
    for column in 0..w {
        let across = (column as f32 + 0.5) / w as f32 * 2.0 - 1.0;
        let dir = [across * half_fov.tan(), 1.0];
        let mut top = h as f32;
        let mut d = 1.0;
        while d < far && top > 0.0 {
            let px = eye[0] + dir[0] * d;
            let pz = eye[1] + dir[1] * d;
            if (0.0..size).contains(&px) && (0.0..size).contains(&pz) {
                let (x, z) = (px as usize, pz as usize);
                let ground = at(x, z);
                let (height, mut c) = match sea {
                    Some(level) if ground < level => (level, [70.0, 120.0, 160.0]),
                    _ => (ground, colour[z * n + x]),
                };
                let y = horizon + (eye_height - height * rise) / d * scale;
                if y < top {
                    c = mix(c, fog, (d / far).powf(1.5));
                    let from = y.max(0.0) as usize;
                    for row in from..(top as usize).min(h) {
                        pixels[row * w + column] = rgb(c);
                    }
                    top = y;
                }
            }
            // Coarser steps farther off, where a sample is less than a pixel.
            d += 0.25 + d * 0.01;
        }
    }
    egui::ColorImage {
        size: [w, h],
        pixels,
        ..Default::default()
    }
}

/// The far haze the ground fades into, and the sky at the horizon.
const FOG: [f32; 3] = [196.0, 215.0, 235.0];

/// The sky's colour on row `y` of `h`: darker blue at the top.
fn sky(y: usize, h: usize) -> egui::Color32 {
    rgb(mix([150.0, 190.0, 235.0], FOG, y as f32 / h as f32))
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn rgb(c: [f32; 3]) -> egui::Color32 {
    let [r, g, b] = c.map(|v| v.clamp(0.0, 255.0) as u8);
    egui::Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each built-in landscape's picture differs from the others, and
    /// shows ground as well as sky.
    #[test]
    fn every_landscape_has_its_own_picture_with_ground_in_it() {
        let shapes: Vec<Preset> = Preset::ALL
            .into_iter()
            .filter(|p| *p != Preset::Custom)
            .collect();
        let pictures: Vec<egui::ColorImage> =
            shapes.iter().map(|p| picture(&p.settings())).collect();
        let (w, h) = (PICTURE.x as usize, PICTURE.y as usize);
        for (shape, image) in shapes.iter().zip(&pictures) {
            let ground = (0..w * h)
                .filter(|&i| image.pixels[i] != sky(i / w, h))
                .count();
            assert!(
                ground > w * h / 4,
                "{shape:?}: only {ground} pixels of ground"
            );
        }
        for a in 0..pictures.len() {
            for b in a + 1..pictures.len() {
                assert_ne!(
                    pictures[a].pixels, pictures[b].pixels,
                    "{:?} and {:?} look the same",
                    shapes[a], shapes[b]
                );
            }
        }
    }
}
