//! A painted path where there's no terrain to paint. A Gravel Road, Dirt
//! Road, Footpath or Trail lays nothing (`Surface::None`): it's its paint
//! on the terrain, which Apply puts there. Drawn over a part (a baseplate,
//! a floor) or past a terrain's edge there's nothing to paint, so it didn't
//! show at all. There it lays a thin strip of its own ground instead
//! ([`pieces`]): gravel for a Gravel or Path Gravel layer, packed earth or
//! bark mulch for those layers, earth for any other, in the same
//! photographed maps the terrain uses (`GRAVEL_PATH_MATERIAL`,
//! `PATH_GRAVEL_MATERIAL`, ..., written into a project by the editor). Over the
//! terrain it's still only paint, so nothing changes there.

use axcenity_core::{Color3, Material, World};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3, Vec3};

use crate::paths::{PathSettings, Surface};
use crate::roads::Piece;

/// The gravel a Gravel layer's path is laid in where there's no terrain.
pub const GRAVEL_PATH_MATERIAL: &str = "assets/materials/GravelPath.material.json";
/// The earth any other painted path is laid in where there's no terrain.
pub const DIRT_PATH_MATERIAL: &str = "assets/materials/DirtPath.material.json";
/// A Path Gravel layer's path where there's no terrain.
pub const PATH_GRAVEL_MATERIAL: &str = "assets/materials/PathGravel.material.json";
/// A Packed Earth layer's path where there's no terrain.
pub const PACKED_EARTH_MATERIAL: &str = "assets/materials/PackedEarth.material.json";
/// A Bark Mulch layer's path where there's no terrain.
pub const BARK_MULCH_MATERIAL: &str = "assets/materials/BarkMulch.material.json";

/// How far over the ground the path's line must be for the paint to be
/// out of sight (under a part it was drawn on): 0.5 units, about 18 cm.
pub(crate) const OVER_GROUND: f64 = 0.5;
/// The strip's top over the line: 0.03 units (1 cm), so it doesn't flicker
/// with what it lies on.
pub(crate) const STRIP_RISE: f64 = 0.03;
/// How far in from each edge the strip thins to nothing, units.
const EDGE_TAPER: f64 = 0.4;
/// Units one copy of the strip's maps covers along it, as the road's
/// pieces do.
const TILE: f64 = 8.0;

/// The look of a painted path's strip: its material, colour and file.
pub(crate) fn look(path: &PathSettings) -> (Material, Color3, &'static str) {
    let layer = path.layer.trim();
    if layer.eq_ignore_ascii_case("path gravel") {
        (
            Material::Slate,
            Color3::new(0.59, 0.57, 0.53),
            PATH_GRAVEL_MATERIAL,
        )
    } else if layer.eq_ignore_ascii_case("packed earth") {
        (
            Material::Sand,
            Color3::new(0.46, 0.42, 0.37),
            PACKED_EARTH_MATERIAL,
        )
    } else if layer.eq_ignore_ascii_case("bark mulch") {
        (
            Material::Wood,
            Color3::new(0.31, 0.25, 0.2),
            BARK_MULCH_MATERIAL,
        )
    } else if layer.eq_ignore_ascii_case("gravel") {
        (
            Material::Slate,
            Color3::new(0.55, 0.53, 0.5),
            GRAVEL_PATH_MATERIAL,
        )
    } else {
        (
            Material::Sand,
            Color3::new(0.45, 0.34, 0.24),
            DIRT_PATH_MATERIAL,
        )
    }
}

/// Whether `path` is only paint, and so needs a strip where there's
/// nothing to paint.
pub(crate) fn painted_only(path: &PathSettings) -> bool {
    path.surface == Surface::None && !path.builds() && !path.layer.is_empty() && path.width > 0.0
}

/// Whether the TerrainPath `instance` is only paint, so where it lays a
/// strip changes with the terrain under it.
pub(crate) fn reads_ground(instance: &axcenity_core::Instance) -> bool {
    PathSettings::of(instance).is_some_and(|path| painted_only(&path))
}

/// The runs of `line` (world points) with no terrain under them, or the
/// terrain well under them (a part over it): `ground` gives the terrain's
/// height at a spot seen from above, None off every terrain.
pub(crate) fn bare_runs(line: &[Vec3], ground: impl Fn(DVec2) -> Option<f64>) -> Vec<Vec<DVec3>> {
    let points: Vec<DVec3> = line.iter().map(|p| p.as_dvec3()).collect();
    let bare: Vec<bool> = points
        .iter()
        .map(|p| ground(DVec2::new(p.x, p.z)).is_none_or(|y| y < p.y - OVER_GROUND))
        .collect();
    let mut runs = Vec::new();
    let mut at = 0;
    while at < points.len() {
        if !bare[at] {
            at += 1;
            continue;
        }
        let start = at;
        while at < points.len() && bare[at] {
            at += 1;
        }
        // From half way from the point on the ground before to half way to
        // the one after.
        let mut run = Vec::new();
        if start > 0 {
            run.push(points[start - 1].lerp(points[start], 0.5));
        }
        run.extend_from_slice(&points[start..at]);
        if at < points.len() {
            run.push(points[at - 1].lerp(points[at], 0.5));
        }
        if run.len() >= 2 {
            runs.push(run);
        }
    }
    runs
}

/// The strip `path` lays where `line` has no terrain to paint (see
/// [`bare_runs`]), as one piece; nothing for a path that isn't only paint
/// or that's all over the terrain.
pub(crate) fn pieces(
    world: &World,
    path: &PathSettings,
    line: &[Vec3],
) -> Result<Vec<Piece>, String> {
    if !painted_only(path) {
        return Ok(Vec::new());
    }
    let runs = bare_runs(line, crate::road_props::ground_reader(world));
    if runs.is_empty() {
        return Ok(Vec::new());
    }
    let half = f64::from(path.width) / 2.0;
    let taper = EDGE_TAPER.min(half / 2.0);
    // Thin at its edges, so it reads as ground spread on what's under it.
    let outline = [
        DVec2::new(-half, -0.01),
        DVec2::new(half, -0.01),
        DVec2::new(half, 0.005),
        DVec2::new(half - taper, STRIP_RISE),
        DVec2::new(-half + taper, STRIP_RISE),
        DVec2::new(-half, 0.005),
    ];
    let how = Sweep {
        tile: TILE,
        ..Sweep::default()
    };
    let mut body = Body::default();
    for run in &runs {
        let part = profile::sweep(&outline, run, &how)?;
        crate::roads::add(&mut body, part);
    }
    let (material, color, variant) = look(path);
    Ok(vec![Piece {
        name: "Strip",
        body,
        material,
        color,
        variant: variant.to_owned(),
        // What it lies on is walked on.
        collides: false,
        shadow: false,
        retroreflection: 0.0,
    }])
}
