//! Ferries (transit stages F1 and F2): a ferry slip at the shore, where a
//! hinged ramp meets a ferry's car deck at whatever level the water is,
//! and a double-ended car ferry of our own design, shaped from photos of
//! real ones (no operator's colours, names or marks).
//!
//! Each is built in metres in its own space, Y up: a slip with its origin
//! at the middle of its ramp's hinge on the quay's top and the water out
//! along +X; a ferry with its origin on its keel's middle, its ends at ±X.

mod casings;
mod deck;
pub mod hull;
mod lift;
mod looks;
mod lounge;
mod outside;
pub mod placed;
pub(crate) mod run;
pub mod slip;
mod solid;
pub mod sounds;
mod topside;
mod upper;

pub use hull::{End, car_ferry, docked_ferry, ferry_details, ferry_ramp, ferry_with};
pub use outside::SEAM;
pub use slip::ferry_slip;
pub use topside::{STAY, WHIP};

/// The car ferry's length overall and its beam (its width), metres.
pub const FERRY_LENGTH: f64 = 62.0;
pub const FERRY_BEAM: f64 = 15.0;
/// How deep its hull is from its keel to its car deck, and how deep it
/// floats (its draught): its car deck stands their difference over the
/// water.
pub const FERRY_DEPTH: f64 = 4.0;
pub const FERRY_DRAUGHT: f64 = 2.6;

/// How high the car deck stands over the water, metres.
pub const fn deck_over_water() -> f64 {
    FERRY_DEPTH - FERRY_DRAUGHT
}

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::street_kit::m;

/// A solid with the side outline `outline` (along, up; metres, a convex
/// outline going round anticlockwise as seen from +Z) from `z0` to `z1`
/// across, added to `body` in units: a casing whose ends are raked, a
/// girder that tapers.
pub(crate) fn prism(body: &mut Body, outline: &[(f64, f64)], z0: f64, z1: f64) {
    let n = outline.len();
    let at = |(x, y): (f64, f64), z: f64| DVec3::new(m(x), m(y), m(z));
    let mut face = |corners: &[DVec3], normal: DVec3, uv: &dyn Fn(DVec3) -> [f32; 2]| {
        let start = body.positions.len() as u32;
        for q in corners {
            body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
            body.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
            body.uvs.push(uv(*q));
        }
        for k in 1..corners.len() as u32 - 1 {
            let (a, b, c) = (corners[0], corners[k as usize], corners[k as usize + 1]);
            if (b - a).cross(c - a).dot(normal) >= 0.0 {
                body.indices.extend([start, start + k, start + k + 1]);
            } else {
                body.indices.extend([start, start + k + 1, start + k]);
            }
        }
    };
    let side_uv = |q: DVec3| [(q.x / 4.0) as f32, (q.y / 4.0) as f32];
    let near: Vec<DVec3> = outline.iter().map(|&p| at(p, z0)).collect();
    let far: Vec<DVec3> = outline.iter().map(|&p| at(p, z1)).collect();
    face(&near, -DVec3::Z, &side_uv);
    face(&far, DVec3::Z, &side_uv);
    for k in 0..n {
        let (a, b) = (outline[k], outline[(k + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let normal = DVec3::new(dy, -dx, 0.0).normalize_or_zero();
        let wrap = |q: DVec3| {
            let along = if normal.y.abs() > 0.7 { q.x } else { q.y };
            [(along / 4.0) as f32, (q.z / 4.0) as f32]
        };
        face(&[at(a, z0), at(b, z0), at(b, z1), at(a, z1)], normal, &wrap);
    }
}
