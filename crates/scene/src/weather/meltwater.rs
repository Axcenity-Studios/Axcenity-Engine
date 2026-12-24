//! Meltwater under the eaves (weathering stage 2b): in a thaw, snow on a
//! roof and the icicles along its edge drip, and the drops land in a line
//! under the edge. There the ground darkens, wet, and snow lying there
//! turns to grey slush pitted by the drops: a soft-edged drip line, as
//! under any snowy roof without gutters on a mild day. It dries slowly
//! once the thaw ends.
//!
//! Only generated projected decals: nothing is added to the world, and
//! each device makes its own from the same Weather and Climate. The lines
//! follow the eaves the icicles do ([`super::icicles::Eaves`]), so any
//! roof that collides has them.

use std::sync::{Arc, OnceLock};

use axcenity_render::glam::{Mat4, Vec3};
use axcenity_render::{Decal, TextureSource};

use super::icicles::{DripLine, ICICLE_REACH};

/// Seconds a full thaw takes to wet a drip line all the way.
pub(super) const WETS_IN: f32 = 90.0;
/// Seconds a wholly wet drip line takes to dry once nothing drips.
pub(super) const DRIES_IN: f32 = 900.0;
/// How far out from the edge the drops land, in units: they leave it
/// with a little speed and the roof's slope.
const LANDS_OUT: f32 = 0.12;
/// How long each edge's line is (an edge is a unit; the rest overlaps
/// its neighbours, so a long eave is one line) and how wide.
const LENGTH: f32 = 1.2;
const WIDTH: f32 = 0.7;
/// How tall the box projecting it is, round where the drops land, so it
/// reaches ground a little higher or lower there.
const DEPTH: f32 = 1.6;
/// How far a surface may turn from facing up and still be stained: the
/// ground and steps, not the walls beside them.
const FADE_ANGLE: f32 = 50.0;
/// The wet ground's darkening (sRGB) and the most of it, wholly wet.
const WET_COLOR: [f32; 3] = [0.17, 0.15, 0.13];
const WET_MOST: f32 = 0.5;
/// The slush's color where snow lies, and the most of it.
const SLUSH_COLOR: [f32; 3] = [0.58, 0.6, 0.62];
const SLUSH_MOST: f32 = 0.85;

/// How wet the drip lines are after `seconds` more, from `wet`, while it
/// drips `dripping` (0 to 1: how far it's thawing times how much snow or
/// ice there is to melt): wetter toward it over [`WETS_IN`], drier over
/// [`DRIES_IN`] once it drips less.
pub(super) fn wet_after(wet: f32, dripping: f32, seconds: f32) -> f32 {
    let dripping = dripping.clamp(0.0, 1.0);
    if dripping > wet {
        (wet + seconds / WETS_IN).min(dripping)
    } else {
        (wet - seconds / DRIES_IN).max(dripping).max(0.0)
    }
}

/// The decals of `lines` within reach of `camera`, as wet as `wet`.
pub(super) fn decals(lines: &[DripLine], wet: f32, camera: Vec3) -> Vec<Decal> {
    if wet <= 0.0 {
        return Vec::new();
    }
    let mut decals = Vec::new();
    for line in lines {
        let away = line.middle - camera;
        if Vec3::new(away.x, 0.0, away.z).length() > ICICLE_REACH {
            continue;
        }
        let along = line.along.normalize_or_zero();
        if along == Vec3::ZERO {
            continue;
        }
        // The box's X along the edge, Y across it and Z down, so its
        // picture (facing -Z) faces up and the box isn't mirrored.
        let across = along.cross(Vec3::Y);
        let center = line.middle + line.out * LANDS_OUT;
        let transform = Mat4::from_cols(
            (along * LENGTH).extend(0.0),
            (across * WIDTH).extend(0.0),
            (-Vec3::Y * DEPTH).extend(0.0),
            center.extend(1.0),
        );
        let decal = |color: [f32; 3], opacity: f32, only_on_snow: bool| Decal {
            transform,
            texture: Some(picture()),
            color,
            opacity,
            fade_angle: FADE_ANGLE,
            ignore_characters: true,
            only_on_snow,
            surface: Default::default(),
        };
        decals.push(decal(WET_COLOR, WET_MOST * wet, false));
        decals.push(decal(SLUSH_COLOR, SLUSH_MOST * wet, true));
    }
    decals
}

/// The drip line's picture: white, its alpha a soft band across (none at
/// its edges) broken along it into the overlapping marks of drops, so
/// neither its sides nor its ends are lines.
fn picture() -> Arc<dyn TextureSource> {
    static PICTURE: OnceLock<Arc<DripPicture>> = OnceLock::new();
    PICTURE.get_or_init(|| Arc::new(DripPicture::new())).clone()
}

struct DripPicture {
    rgba: Vec<u8>,
}

impl DripPicture {
    const WIDE: u32 = 128;
    const TALL: u32 = 64;

    fn new() -> Self {
        let mut rgba = Vec::with_capacity((Self::WIDE * Self::TALL * 4) as usize);
        for y in 0..Self::TALL {
            for x in 0..Self::WIDE {
                let u = (x as f32 + 0.5) / Self::WIDE as f32;
                let v = (y as f32 + 0.5) / Self::TALL as f32;
                let alpha = drip_alpha(u, v);
                rgba.extend_from_slice(&[255, 255, 255, (alpha * 255.0).round() as u8]);
            }
        }
        Self { rgba }
    }
}

/// The picture's alpha at `u` along and `v` across (0 to 1 each).
fn drip_alpha(u: f32, v: f32) -> f32 {
    // Across: a soft band, most in the middle, gone at the sides.
    let across = (v - 0.5) / 0.5;
    let band = (1.0 - across * across).max(0.0).powf(1.6);
    // Along: the ends fade into the next edge's line.
    let ends = smooth(0.0, 0.12, u) * smooth(0.0, 0.12, 1.0 - u);
    // Drop marks: soft spots on a jittered row, wetter where they meet.
    let mut drops: f32 = 0.0;
    for i in 0..14 {
        let seed = (i as u32).wrapping_mul(0x9E37_79B9);
        let du = (i as f32 + 0.5 + 0.6 * (hash(seed) - 0.5)) / 14.0;
        let dv = 0.5 + 0.35 * (hash(seed ^ 0x51ED) - 0.5);
        let radius = 0.05 + 0.04 * hash(seed ^ 0xA5A5);
        // The picture is twice as wide as tall on a box 1.7 times as long
        // as wide, so a spot is round on the ground.
        let d = (((u - du) * 1.7).powi(2) + ((v - dv) * 0.5).powi(2)).sqrt();
        drops = drops.max(1.0 - smooth(radius * 0.4, radius, d));
    }
    (band * (0.55 + 0.45 * drops) * ends).clamp(0.0, 1.0)
}

fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(seed: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x85EB_CA6B) ^ 0xC2B2_AE35;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

impl TextureSource for DripPicture {
    fn key(&self) -> u64 {
        u64::MAX - 71
    }
    fn size(&self) -> (u32, u32) {
        (Self::WIDE, Self::TALL)
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

impl std::fmt::Debug for DripPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DripPicture")
    }
}

#[cfg(test)]
#[path = "meltwater_tests.rs"]
mod tests;
