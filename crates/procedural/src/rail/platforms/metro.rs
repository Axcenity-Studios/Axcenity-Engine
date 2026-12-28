//! A metro station's platforms (a `StationStyle` other than Surface),
//! checked against photos of real metro stations, look and feel only:
//! level with a metro car's floor, 3.8 m deep, a pale granite edge set
//! with round lights, a floor of hexagon tiles in a dark brownish red
//! running up to it, a concrete face under the edge, and no ramps (the
//! platform stops at the station's walls). Tall sign pylons stand along
//! each platform with the station's name near their tops.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::{BURY, Piece, SET_BACK, Side, each_slab, face, fan, put, strip, u};
use crate::paths::PathSettings;
use crate::street_kit::shapes;

/// Metres from its edge to its back.
pub const DEPTH: f64 = 3.8;
/// Metres its top stands over the rails' tops: a metro car's floor.
pub const HEIGHT: f64 = crate::rail::stock::metro::FLOOR;
/// The granite along its edge: how far back, how thick, each slab's length.
const GRANITE: f64 = 0.6;
const GRANITE_THICK: f64 = 0.12;
const GRANITE_SLAB: f64 = 1.2;
/// The round lights set in the granite: their radius, how far back from
/// the edge, and how far apart.
const EDGE_LIGHT: f64 = 0.065;
const EDGE_LIGHT_AT: f64 = 0.3;
/// How far the edge lights stand proud of the granite, metres.
const EDGE_LIGHT_PROUD: f64 = 0.006;
const EDGE_LIGHT_PITCH: f64 = 1.6;
/// How thick the floor tiles are.
const TILE: f64 = 0.03;
/// The sign pylons: how far back from the edge, how far apart, how tall,
/// how wide their faces toward the platform's ends are, and how deep.
const PYLON_AT: f64 = 3.1;
const PYLON_PITCH: f64 = 24.0;
const PYLON_HEIGHT: f64 = 3.6;
const PYLON_WIDE: f64 = 0.64;
const PYLON_DEEP: f64 = 0.4;
/// How long the name down a pylon's face is at most, metres.
const NAME_LONG: f64 = 1.9;

const CONCRETE: Color3 = Color3::new(0.42, 0.41, 0.39);
const GRANITE_GREY: Color3 = Color3::new(0.84, 0.82, 0.77);
pub(super) const EDGE_GLOW: Color3 = Color3::new(1.0, 0.86, 0.62);
pub(super) const PYLON_DARK: Color3 = Color3::new(0.11, 0.09, 0.08);
const PYLON_BAND: Color3 = Color3::new(0.0, 0.5, 0.52);

/// The platform itself: its face, granite edge and its lights, tactile
/// strip and tiled floor, and the solid block that collides.
pub(super) fn deck(p: &Side, pieces: &mut Vec<Piece>) {
    let rows = p.rows(p.from, p.to);
    let top = |s: f64| p.top(s);
    // The concrete face and the block behind it, under the floor.
    let mut walls = Body::default();
    strip(
        &mut walls,
        &rows,
        (p.x(SET_BACK), p.x(DEPTH)),
        |s| top(s) - u(GRANITE_THICK),
        -BURY,
        u(2.0),
    );
    for pair in rows.windows(2) {
        let mut hull = Vec::new();
        for r in pair {
            for x in [p.x(0.0), p.x(DEPTH)] {
                for y in [-BURY, top(r.along)] {
                    let q = r.at + r.right * x + DVec3::Y * y;
                    hull.push([q.x as f32, q.y as f32, q.z as f32]);
                }
            }
        }
        walls.pieces.push(hull);
    }
    put(
        pieces,
        "PlatformWalls",
        walls,
        (Material::Concrete, CONCRETE),
    );
    // The granite edge in slabs, a joint between each.
    let mut granite = Body::default();
    each_slab(p.from, p.to, u(GRANITE_SLAB), |a, b| {
        strip(
            &mut granite,
            &p.rows(a, b),
            (p.x(0.0), p.x(GRANITE)),
            top,
            |s| top(s) - u(GRANITE_THICK),
            u(2.0),
        );
    });
    put(
        pieces,
        "PlatformGranite",
        granite,
        (Material::Granite, GRANITE_GREY),
    );
    put(
        pieces,
        "PlatformEdgeLights",
        edge_lights(p),
        (Material::Neon, EDGE_GLOW),
    );
    let mut tiles = Body::default();
    strip(
        &mut tiles,
        &rows,
        (p.x(GRANITE), p.x(DEPTH)),
        top,
        |s| top(s) - u(TILE),
        u(super::looks::HEX_TILE),
    );
    put(
        pieces,
        "PlatformHexTiles",
        tiles,
        (Material::SmoothPlastic, Color3::new(1.0, 1.0, 1.0)),
    );
}

/// The round lights along the granite, each a low puck just proud of it
/// (a flat disc on a level platform was a piece with no height, and
/// pieces with no depth one way are not drawn).
pub(super) fn edge_lights(p: &Side) -> Body {
    let mut body = Body::default();
    let count = ((p.to - p.from) / u(EDGE_LIGHT_PITCH)).floor() as usize;
    let start = p.from + (p.to - p.from - count as f64 * u(EDGE_LIGHT_PITCH)) / 2.0;
    for k in 0..=count {
        let along = start + u(EDGE_LIGHT_PITCH) * k as f64;
        let (Some(middle), Some((way, out))) = (
            p.point(along, EDGE_LIGHT_AT, EDGE_LIGHT_PROUD),
            p.axes(along),
        ) else {
            continue;
        };
        let corners: Vec<DVec3> = (0..14)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / 14.0;
                middle + (way * a.cos() + out * a.sin()) * u(EDGE_LIGHT)
            })
            .collect();
        fan(&mut body, &corners, DVec3::Y);
        // Its rim, down into the stone.
        let down = DVec3::Y * u(EDGE_LIGHT_PROUD + 0.01);
        for i in 0..corners.len() {
            let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
            let out = ((a + b) / 2.0 - middle).normalize_or_zero();
            face(
                &mut body,
                [a, b, b - down, a - down],
                [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                out,
                1.0,
            );
        }
    }
    body
}

/// How far along the line (units) each of `p`'s pylons stands, evenly
/// about every `PYLON_PITCH` metres.
pub(super) fn pylon_alongs(p: &Side) -> Vec<f64> {
    let long = p.to - p.from;
    let count = (long / u(PYLON_PITCH)).floor().max(1.0) as usize;
    let pitch = long / count as f64;
    (0..count)
        .map(|k| p.from + pitch * (k as f64 + 0.5))
        .collect()
}

/// Whether `along` is outside every stretch of `clear`.
pub(super) fn is_clear(along: f64, clear: &[(f64, f64)]) -> bool {
    clear.iter().all(|&(a, b)| along < a || along > b)
}

/// The sign pylons along a platform, each a tall dark post a little wider
/// along the platform than across, a line-coloured band near its top and
/// the station's name on both faces that look along the platform (none
/// without a name).
pub(super) fn pylons(p: &Side, path: &PathSettings, clear: &[(f64, f64)], pieces: &mut Vec<Piece>) {
    let (mut posts, mut bands, mut names) = (Body::default(), Body::default(), Body::default());
    let name = path.station_name.trim();
    let face = (!name.is_empty()).then(|| crate::signs::faces::station_name(name));
    for along in pylon_alongs(p) {
        if !is_clear(along, clear) {
            continue;
        }
        let (Some(foot), Some((way, out))) = (p.point(along, PYLON_AT, 0.0), p.axes(along)) else {
            continue;
        };
        let axes = [way, DVec3::Y, out];
        // Tapering a little toward its top.
        for (low, high, wide, deep) in [
            (0.0, 0.12, PYLON_WIDE + 0.06, PYLON_DEEP + 0.06),
            (0.12, PYLON_HEIGHT, PYLON_WIDE, PYLON_DEEP),
        ] {
            shapes::add(
                &mut posts,
                shapes::bevel_box(
                    foot + DVec3::Y * u((low + high) / 2.0),
                    axes,
                    [u(deep / 2.0), u((high - low) / 2.0), u(wide / 2.0)],
                    u(0.015),
                    false,
                ),
            );
        }
        shapes::add(
            &mut bands,
            shapes::bevel_box(
                foot + DVec3::Y * u(PYLON_HEIGHT - 0.42),
                axes,
                [
                    u(PYLON_DEEP / 2.0 + 0.004),
                    u(0.09),
                    u(PYLON_WIDE / 2.0 + 0.004),
                ],
                0.0,
                false,
            ),
        );
        let Some(face) = &face else {
            continue;
        };
        let size = DVec2::new(f64::from(face.size.x), f64::from(face.size.y)) * 0.0254;
        // The name down each face but the back's, read from the top as
        // a tall sign is: toward the platform's ends and toward the track.
        for (facing, wide) in [(way, PYLON_WIDE), (-way, PYLON_WIDE), (-out, PYLON_DEEP)] {
            let down = -DVec3::Y;
            let scale = (NAME_LONG / size.x).min((wide - 0.08) / size.y);
            let half = if facing == -out {
                PYLON_WIDE
            } else {
                PYLON_DEEP
            } / 2.0;
            let middle = foot
                + DVec3::Y * u(PYLON_HEIGHT - 0.6 - NAME_LONG / 2.0)
                + facing * u(half + 0.006);
            scaled_picture(
                &mut names,
                middle,
                (down, facing.cross(down), facing),
                face,
                scale,
            );
        }
    }
    put(
        pieces,
        "StationPylons",
        posts,
        (Material::Metal, PYLON_DARK),
    );
    put(
        pieces,
        "StationPylonBands",
        bands,
        (Material::SmoothPlastic, PYLON_BAND),
    );
    put(
        pieces,
        "StationNameBoards",
        names,
        (Material::Plastic, Color3::new(1.0, 1.0, 1.0)),
    );
}

/// A sign `face` drawn `scale` times its own size (inches), its middle at
/// `middle`, read across `across` and up `up`, facing `facing`.
fn scaled_picture(
    body: &mut Body,
    middle: DVec3,
    (across, up, facing): (DVec3, DVec3, DVec3),
    face: &crate::signs::faces::Face,
    scale: f64,
) {
    let start = body.positions.len() as u32;
    let inch = 0.0254 * scale;
    for q in &face.outline {
        let p = middle + across * u(f64::from(q.x) * inch) + up * u(f64::from(q.y) * inch);
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([facing.x as f32, facing.y as f32, facing.z as f32]);
        body.uvs.push(face.uv.at(*q));
    }
    let flip = across.cross(up).dot(facing) < 0.0;
    for k in 1..face.outline.len() as u32 - 1 {
        if flip {
            body.indices.extend([start, start + k + 1, start + k]);
        } else {
            body.indices.extend([start, start + k, start + k + 1]);
        }
    }
}
