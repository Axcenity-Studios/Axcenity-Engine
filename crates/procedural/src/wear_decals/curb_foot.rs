//! The damp, dirty band up the foot of a curb behind a pile of leaves and
//! silt: a projected decal facing out of the curb's face, darkest at the
//! ground and fading up to a ragged edge 4 to 10 cm up, with a few drips
//! higher. Where water stands against the curb, the concrete stays wet and
//! dirty, so the pile and the curb look weathered together. One picture
//! for every look (a curb's foot is much the same anywhere).

use glam::Vec3;

use super::WearMaps;
use super::canvas::{Canvas, fbm, smooth, srgb};

/// Its maps in a project: colour with how much shows in alpha, normal
/// map, roughness.
pub const CURB_FOOT_COLOR: &str = "assets/decals/CurbFoot_color.png";
pub const CURB_FOOT_NORMAL: &str = "assets/decals/CurbFoot_normal.jpg";
pub const CURB_FOOT_ROUGHNESS: &str = "assets/decals/CurbFoot_roughness.jpg";

/// Metres the picture runs along the curb.
pub(super) const LONG: f32 = 3.0;

/// Metres it reaches up the curb, from [`UNDER`] below the ground.
pub(super) const HIGH: f32 = 0.13;

/// Metres it starts under the ground, so it meets it with no gap.
pub(super) const UNDER: f32 = 0.01;

/// Metres its box reaches into the curb and out of it.
pub(super) const DEEP: f32 = 0.25;

/// The damp band's maps.
pub fn curb_foot_maps() -> WearMaps {
    let mut canvas = Canvas::new(LONG, HIGH, 0.0025, 0xc0_4b_f0_07);
    let seed = canvas.salt();
    let grain = canvas.noise(0.006, 3);
    let w = canvas.width_m();
    for i in 0..canvas.w * canvas.h {
        let p = canvas.at(i);
        // Metres up the curb (the picture's top is the highest).
        let up = HIGH - UNDER - p.y;
        let mut edge =
            0.035 + 0.05 * fbm(p.x / 0.4, 0.0, 3, seed) + 0.015 * fbm(p.x / 0.07, 1.0, 2, seed);
        // A drip here and there, run down from higher up.
        let drip = fbm(p.x / 0.015, 2.0, 2, seed);
        edge += 0.04 * smooth(0.68, 0.8, drip);
        let damp = smooth(edge, edge * 0.35, up);
        let ends = smooth(0.0, 0.25, p.x.min(w - p.x));
        let a = damp * ends;
        if a <= 0.0 {
            continue;
        }
        let low = smooth(0.03, 0.0, up);
        let color = srgb(58, 54, 47).lerp(srgb(30, 28, 24), low) * (0.85 + 0.3 * grain[i]);
        canvas.paint(i, a * 0.9, color, 0.95);
        canvas.raise(i, 0.0003 * grain[i] * a);
    }
    canvas.finish()
}

/// Where its box goes for a decal lying at `centre` on a surface facing
/// `normal`, its width along `width_along`, its top edge (the curb) `out`
/// units from its middle: the box's middle and its front (out of the
/// curb's face), in units.
pub(super) fn placed(centre: Vec3, normal: Vec3, width_along: Vec3, out: f32) -> (Vec3, Vec3) {
    let x = (width_along - normal * width_along.dot(normal))
        .try_normalize()
        .unwrap_or_else(|| normal.any_orthonormal_vector());
    let top = (-normal).cross(x);
    let units = super::UNITS_A_METRE;
    let middle = centre + top * out + normal * ((HIGH / 2.0 - UNDER) * units);
    (middle, -top)
}
