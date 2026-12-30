//! Edging along a painted path's edges (`PathEdging`): the strip that
//! holds a gravel or earth path's edge crisp against the grass beside it,
//! as park and garden paths have. A thin steel strip, a timber board on
//! edge, or a row of precast concrete edgings, each standing a little
//! proud of the ground and reaching down into it. It's left out where the
//! path meets another ([`Cuts::kerb`], as curbs are) and up a flight of
//! steps (`hill_steps`, whose timbers reach past the path's edges).
//!
//! Sizes are in units (0.35 m) across and up from the path's line.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use crate::junctions::Cuts;
use crate::paths::{Edging, PathSettings, Surface};
use crate::roads::{Piece, add, cut, flat, kept};

/// One kind's section: thick across, deep from its top, and how far its
/// top stands over the path's line.
struct Section {
    thick: f64,
    deep: f64,
    proud: f64,
    /// Units along one unit (a precast edging's length); 0 for one run.
    unit: f64,
    /// Rounded top (a precast edging's bullnose).
    round: bool,
}

/// A 5 mm steel strip 100 mm deep, its top 15 mm up.
const STEEL: Section = Section {
    thick: 0.005 / 0.35,
    deep: 0.1 / 0.35,
    proud: 0.015 / 0.35,
    unit: 0.0,
    round: false,
};
/// A 25 by 150 mm treated board on edge, its top 20 mm up.
const TIMBER: Section = Section {
    thick: 0.025 / 0.35,
    deep: 0.15 / 0.35,
    proud: 0.02 / 0.35,
    unit: 0.0,
    round: false,
};
/// A 50 by 150 mm precast edging, 915 mm long, bullnosed, its top 25 mm
/// up.
const CONCRETE: Section = Section {
    thick: 0.05 / 0.35,
    deep: 0.15 / 0.35,
    proud: 0.025 / 0.35,
    unit: 0.915 / 0.35,
    round: true,
};
/// The joint between two precast edgings.
const JOINT: f64 = 0.005 / 0.35;

/// Weathered treated softwood, as the hill steps' timbers.
const TIMBER_COLOR: Color3 = Color3::new(0.42, 0.35, 0.27);
/// Weathering steel's brown rust.
const STEEL_COLOR: Color3 = Color3::new(0.36, 0.21, 0.12);
const CONCRETE_COLOR: Color3 = Color3::new(0.66, 0.65, 0.62);

/// Units past the path's edge its painted layer fades out over with
/// edging: from under the edging to the grass, a few centimetres out so
/// field grass doesn't hide it (at 0.6, a band of gravel showed outside).
pub const PAINT_PAST: f32 = 0.3;

/// The piece's name.
pub const NAME: &str = "PathEdging";

/// Whether `path` lays edging: a painted path (no surface, curbs or
/// sidewalks, not a two-track) with `PathEdging` set.
pub fn edged(path: &PathSettings) -> bool {
    path.edging != Edging::None
        && path.surface == Surface::None
        && !path.curbs
        && path.sidewalk <= 0.0
        && !path.wheel_tracks
        && path.width > 0.0
}

/// The edging `path` lays along `line` (open, a ring's first point again
/// at its end), as one piece; none for a path that isn't [`edged`].
pub(crate) fn pieces(
    path: &PathSettings,
    line: &[DVec3],
    cuts: &Cuts,
) -> Result<Vec<Piece>, String> {
    if !edged(path) || line.len() < 2 {
        return Ok(Vec::new());
    }
    let section = match path.edging {
        Edging::Steel => STEEL,
        Edging::Timber => TIMBER,
        Edging::Concrete => CONCRETE,
        Edging::None => return Ok(Vec::new()),
    };
    let length: f64 = line.windows(2).map(|w| flat(w[0], w[1])).sum();
    // Up a flight of steps, the step timbers hold the edges.
    let flights: Vec<(f64, f64)> = crate::hill_steps::flights(path, line)
        .iter()
        .map(|f| (f.low.min(f.high), f.low.max(f.high)))
        .collect();
    let half = f64::from(path.width) / 2.0;
    let outline = outline(&section, half);
    let how = Sweep {
        tile: 2.0,
        ..Sweep::default()
    };
    let mut body = Body::default();
    for side in 0..2 {
        for (from, to) in kept(length, &[&cuts.kerb[side], &flights]) {
            for (a, b) in units(from, to, section.unit) {
                let run = cut(line, a, b);
                if run.len() < 2 {
                    continue;
                }
                let part = profile::sweep(
                    &outline,
                    &run,
                    &Sweep {
                        flip: side == 1,
                        ..how
                    },
                )?;
                add(&mut body, part);
            }
        }
    }
    if body.indices.is_empty() {
        return Ok(Vec::new());
    }
    let (material, color) = match path.edging {
        Edging::Steel => (Material::Metal, STEEL_COLOR),
        Edging::Concrete => (Material::Concrete, CONCRETE_COLOR),
        _ => (Material::Wood, TIMBER_COLOR),
    };
    Ok(vec![Piece {
        name: NAME,
        body,
        material,
        color,
        variant: String::new(),
        collides: false,
        shadow: true,
        retroreflection: 0.0,
    }])
}

/// The section across, its inner face at the path's edge (`half` right of
/// the line), its top `proud` over the line.
fn outline(section: &Section, half: f64) -> Vec<DVec2> {
    let (inner, outer) = (half, half + section.thick);
    let (top, foot) = (section.proud, section.proud - section.deep);
    if !section.round {
        return vec![
            DVec2::new(inner, foot),
            DVec2::new(outer, foot),
            DVec2::new(outer, top),
            DVec2::new(inner, top),
        ];
    }
    // A bullnose: a half round over the top.
    let r = section.thick / 2.0;
    let middle = DVec2::new(inner + r, top - r);
    let mut points = vec![DVec2::new(inner, foot), DVec2::new(outer, foot)];
    for k in 0..=6 {
        let angle = std::f64::consts::PI * k as f64 / 6.0;
        points.push(middle + DVec2::new(angle.cos(), angle.sin()) * r);
    }
    points
}

/// `from` to `to` in lengths of `unit` with a joint between each (one run
/// when `unit` is 0).
fn units(from: f64, to: f64, unit: f64) -> Vec<(f64, f64)> {
    if unit <= 0.0 {
        return vec![(from, to)];
    }
    let mut out = Vec::new();
    let mut at = from;
    while to - at > JOINT * 2.0 {
        let end = (at + unit).min(to);
        out.push((at, end));
        at = end + JOINT;
    }
    out
}
