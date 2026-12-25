//! What stands in a buffered bike lane's buffer to keep cars out of it
//! (`BikeLaneSeparator`): flexible posts, armadillos (low rubber humps)
//! or precast curb blocks, down the buffer's middle on each stretch
//! between junctions. They stop short of a junction, where the lane's
//! lines turn dotted, so turning cars can cross to the curb, and a little
//! past where riders come in.

use glam::{DVec2, DVec3};

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};

use super::{APPROACH, Lane, Layout};
use crate::paths::PathSettings;
use crate::road_props::{PRECAST_CONCRETE_MATERIAL, cuboid, flexible_post, flexible_post_cap};
use crate::roads::Piece;
use crate::streetscape::{Seat, add};

/// What separates a buffered bike lane from the travel lanes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Separator {
    /// Paint only.
    #[default]
    None,
    /// White flexible posts on rubber bases (the roadside's edge post)
    /// with three bands of reflective sheeting and a domed cap, every 6 m.
    FlexPosts,
    /// Black rubber humps 600 mm long, 250 mm wide and 100 mm high with
    /// yellow reflective inserts on both sloped ends, every 2.4 m.
    Armadillos,
    /// Precast concrete blocks 1.8 m long, 300 mm wide and 150 mm high,
    /// 900 mm apart so water and riders can get through, each with a
    /// yellow reflector on the end cars come to first.
    CurbBlocks,
}

impl Separator {
    pub const NAMES: [&'static str; 4] = ["None", "FlexPosts", "Armadillos", "CurbBlocks"];

    pub fn from_name(name: &str) -> Separator {
        match name {
            "FlexPosts" => Separator::FlexPosts,
            "Armadillos" => Separator::Armadillos,
            "CurbBlocks" => Separator::CurbBlocks,
            _ => Separator::None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Separator::None => "None",
            Separator::FlexPosts => "FlexPosts",
            Separator::Armadillos => "Armadillos",
            Separator::CurbBlocks => "CurbBlocks",
        }
    }

    /// Units from one to the next, and how long each is along the lane.
    fn spacing(self) -> (f64, f64) {
        match self {
            Separator::None => (0.0, 0.0),
            Separator::FlexPosts => (6.0 / 0.35, 0.23 / 0.35),
            Separator::Armadillos => (2.4 / 0.35, ARMADILLO.0 * 2.0),
            Separator::CurbBlocks => ((BLOCK_LONG + BLOCK_GAP), BLOCK_LONG),
        }
    }
}

/// An armadillo's half length, half width and height (units).
const ARMADILLO: (f64, f64, f64) = (0.3 / 0.35, 0.125 / 0.35, 0.1 / 0.35);
/// A curb block: its length, the gap to the next, its width at the foot
/// and at the top, its height and the chamfer on its top edges (units).
const BLOCK_LONG: f64 = 1.8 / 0.35;
const BLOCK_GAP: f64 = 0.9 / 0.35;
const BLOCK_FOOT: f64 = 0.3 / 0.35;
const BLOCK_TOP: f64 = 0.24 / 0.35;
const BLOCK_HIGH: f64 = 0.15 / 0.35;
const BLOCK_CHAMFER: f64 = 0.03 / 0.35;
/// A curb block's reflector: its width, height, how far it stands off
/// the block's end and how high its middle is (units).
const REFLECTOR: (f64, f64, f64, f64) = (0.16 / 0.35, 0.07 / 0.35, 0.004 / 0.35, 0.08 / 0.35);
/// How far up the precast concrete's picture a block's foot sits: its
/// road grime is darkest at the picture's foot, so this leaves a block
/// a lighter band of it (units).
const GRIME_START: f64 = 0.03 / 0.35;
/// Units one copy of the precast concrete's maps covers.
const CONCRETE_TILE: f64 = 8.0;
/// Where riders come in: how far they ride before the first separator.
const START_CLEAR: f64 = 3.0 / 0.35;

const POST_WHITE: Color3 = Color3::new(0.9, 0.9, 0.88);
const SHEETING: Color3 = Color3::new(0.62, 0.66, 0.72);
const CAP_GREY: Color3 = Color3::new(0.74, 0.74, 0.72);
const RUBBER: Color3 = Color3::new(0.05, 0.05, 0.05);
/// Yellow reflective sheeting (the roadside kit's yellow lens).
const REFLECTOR_YELLOW: Color3 = Color3::new(0.98, 0.76, 0.1);
const BLOCK_CONCRETE: Color3 = Color3::new(0.62, 0.61, 0.58);

/// The separators down one side's buffer along `run` (as
/// [`marks`](super::marks) lays its paint), standing `top` over the line.
pub(crate) fn separators(
    path: &PathSettings,
    lay: Layout,
    run: &[DVec3],
    meets: [bool; 2],
    left: bool,
    top: f64,
) -> Vec<Piece> {
    let kind = path.bike_separator;
    if kind == Separator::None || path.bike_lanes != super::BikeLane::Buffered {
        return Vec::new();
    }
    let lane = Lane::new(run, left, top);
    let length = lane.length;
    let (ends_at_junction, starts_at_junction) = if left {
        (meets[0], meets[1])
    } else {
        (meets[1], meets[0])
    };
    let from = if starts_at_junction { START_CLEAR } else { 0.5 };
    let to = if ends_at_junction {
        (length - APPROACH).max(length / 2.0)
    } else {
        length - 0.5
    };
    let (pitch, long) = kind.spacing();
    if to - from < long {
        return Vec::new();
    }
    // Shared out evenly, so the stretch starts and ends on one.
    let count = ((to - from - long) / pitch).floor() as usize + 1;
    let spare = (to - from - long) - (count - 1) as f64 * pitch;
    let start = from + spare / 2.0;
    let middle = (lay.travel + lay.inner) / 2.0;
    let (mut a, mut b, mut c, mut d) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    for k in 0..count {
        let r = start + k as f64 * pitch;
        match kind {
            Separator::FlexPosts => {
                let foot = lane.seat(r + long / 2.0, middle).top;
                let [post, bands, base] = flexible_post(foot);
                add(&mut a, post);
                add(&mut b, bands);
                add(&mut c, base);
                add(&mut d, flexible_post_cap(foot));
            }
            Separator::Armadillos => {
                let seat = lane.seat(r + long / 2.0, middle);
                add(&mut a, hump(&seat, (0.0, 1.0), None, 0.0));
                // A reflective insert over each sloped end, from near the
                // top most of the way to the foot.
                for end in [0.0, std::f64::consts::PI] {
                    add(
                        &mut b,
                        hump(&seat, (0.3, 0.9), Some((end - 0.75, end + 0.75)), 0.004),
                    );
                }
            }
            Separator::CurbBlocks => {
                let steps = 4;
                let path: Vec<DVec3> = (0..=steps)
                    .map(|s| lane.seat(r + long * s as f64 / steps as f64, middle).top)
                    .collect();
                let (foot, top, c_) = (BLOCK_FOOT / 2.0, BLOCK_TOP / 2.0, BLOCK_CHAMFER);
                let outline = [
                    DVec2::new(-foot, -0.05),
                    DVec2::new(foot, -0.05),
                    DVec2::new(top, BLOCK_HIGH - c_),
                    DVec2::new(top - c_, BLOCK_HIGH),
                    DVec2::new(-top + c_, BLOCK_HIGH),
                    DVec2::new(-top, BLOCK_HIGH - c_),
                ];
                let how = Sweep {
                    tile: 8.0,
                    ..Sweep::default()
                };
                if let Ok(mut block) = profile::sweep(&outline, &path, &how) {
                    concrete_uvs(&mut block, &path);
                    add(&mut a, block);
                }
                // The reflector on the end cars come to first (riders and
                // the cars beside them go the same way).
                let start = lane.seat(r, middle);
                let (w, h, stand, up) = REFLECTOR;
                let back = -start.way;
                add(
                    &mut b,
                    cuboid(
                        start.top + back * (stand / 2.0) + DVec3::Y * up,
                        [start.right, DVec3::Y, back],
                        [w / 2.0, h / 2.0, stand / 2.0],
                    ),
                );
            }
            Separator::None => {}
        }
    }
    let piece = |name, body, material, color, collides| Piece {
        name,
        body,
        material,
        color,
        variant: String::new(),
        collides,
        shadow: true,
        retroreflection: 0.0,
    };
    let mut pieces = match kind {
        // A flexible post bends when it's hit and springs back.
        Separator::FlexPosts => vec![
            piece(
                "BikeSeparatorPosts",
                a,
                Material::Plastic,
                POST_WHITE,
                false,
            ),
            reflective(piece(
                "BikeSeparatorBands",
                b,
                Material::Plastic,
                SHEETING,
                false,
            )),
            piece("BikeSeparatorBases", c, Material::Rubber, RUBBER, false),
            piece("BikeSeparatorCaps", d, Material::Plastic, CAP_GREY, false),
        ],
        Separator::Armadillos => vec![
            piece("Armadillos", a, Material::Rubber, RUBBER, true),
            reflective(piece(
                "ArmadilloStripes",
                b,
                Material::Plastic,
                REFLECTOR_YELLOW,
                false,
            )),
        ],
        Separator::CurbBlocks => vec![
            Piece {
                // Cast in steel forms, with road grime along its foot.
                variant: PRECAST_CONCRETE_MATERIAL.to_owned(),
                ..piece("CurbBlocks", a, Material::Concrete, BLOCK_CONCRETE, true)
            },
            reflective(piece(
                "CurbBlockReflectors",
                b,
                Material::Plastic,
                REFLECTOR_YELLOW,
                false,
            )),
        ],
        Separator::None => Vec::new(),
    };
    for p in &mut pieces {
        p.body.pieces.clear();
    }
    pieces.retain(|p| !p.body.indices.is_empty());
    pieces
}

/// `piece` in reflective sheeting, which shines back at headlights.
fn reflective(piece: Piece) -> Piece {
    Piece {
        retroreflection: 1.0,
        ..piece
    }
}

/// Gives a swept curb block along `path` its precast concrete's
/// coordinates: along it (or across it on its ends) and up from its foot,
/// a copy every [`CONCRETE_TILE`] units, so the maps' road grime lies
/// along its foot.
fn concrete_uvs(block: &mut Body, path: &[DVec3]) {
    let (first, last) = (path[0], path[path.len() - 1]);
    let way = (last - first).normalize_or_zero();
    let right = way.cross(DVec3::Y).normalize_or_zero();
    let foot = block
        .positions
        .iter()
        .map(|p| f64::from(p[1]))
        .fold(f64::MAX, f64::min);
    for ((uv, p), n) in block
        .uvs
        .iter_mut()
        .zip(&block.positions)
        .zip(&block.normals)
    {
        let p = DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        let n = DVec3::new(f64::from(n[0]), f64::from(n[1]), f64::from(n[2]));
        let along = if n.dot(way).abs() > 0.7 {
            (p - first).dot(right)
        } else {
            (p - first).dot(way)
        };
        let up = p.y - foot + GRIME_START;
        *uv = [(along / CONCRETE_TILE) as f32, (-up / CONCRETE_TILE) as f32];
    }
}

/// An armadillo's dome at `seat` (its middle on the ground, Z along the
/// lane), or the part of it from `rings.0` to `rings.1` of the way out
/// from its top to its foot and (with `around`) between those angles
/// round it (0 is its front end), lifted `lift` units off it.
fn hump(seat: &Seat, rings: (f64, f64), around: Option<(f64, f64)>, lift: f64) -> Body {
    let (long, wide, high) = ARMADILLO;
    // A rounded rectangle seen from above (a superellipse), domed.
    let point = |s: f64, t: f64| -> DVec3 {
        let (c, n) = (t.cos(), t.sin());
        let z = long * s * c.signum() * c.abs().sqrt();
        let x = wide * s * n.signum() * n.abs().sqrt();
        let y = high * (1.0 - s * s).max(0.0).powf(0.6);
        seat.at(x, y, z)
    };
    let normal = |s: f64, t: f64| -> DVec3 {
        if s < 1e-3 {
            return DVec3::Y;
        }
        let e = 1e-4;
        let ds = point((s + e).min(1.0), t) - point((s - e).max(0.0), t);
        let dt = point(s, t + e) - point(s, t - e);
        let n = ds.cross(dt).normalize_or_zero();
        if n.y < 0.0 { -n } else { n }
    };
    let (t0, t1, closed) = match around {
        Some((t0, t1)) => (t0, t1, false),
        None => (0.0, std::f64::consts::TAU, true),
    };
    let sides = if closed { 32 } else { 8 };
    let ring_count = 8;
    let mut body = Body::default();
    let at = |i: usize, j: usize| {
        let s = rings.0 + (rings.1 - rings.0) * i as f64 / ring_count as f64;
        let t = t0 + (t1 - t0) * j as f64 / sides as f64;
        // Just short of the very top, so its ring has a size.
        let s = s.max(1e-3);
        let n = normal(s, t);
        (point(s, t) + n * lift, n, [s as f32 * 2.0, t as f32 / 2.0])
    };
    for i in 0..=ring_count {
        for j in 0..=sides {
            let (p, n, uv) = at(i, j);
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            body.uvs.push(uv);
        }
    }
    let index = |i: usize, j: usize| (i * (sides + 1) + j) as u32;
    let position = |k: u32| {
        let p = body.positions[k as usize];
        DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]))
    };
    let mut indices = Vec::new();
    for i in 0..ring_count {
        for j in 0..sides {
            let quad = [
                index(i, j),
                index(i + 1, j),
                index(i + 1, j + 1),
                index(i, j + 1),
            ];
            for tri in [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]] {
                let (p0, p1, p2) = (position(tri[0]), position(tri[1]), position(tri[2]));
                let facing = (p1 - p0).cross(p2 - p0);
                if facing.length_squared() < 1e-14 {
                    continue;
                }
                // Anticlockwise seen from outside (from above).
                if facing.dot(normal(0.5, 0.0) + DVec3::Y) >= 0.0 {
                    indices.extend(tri);
                } else {
                    indices.extend([tri[0], tri[2], tri[1]]);
                }
            }
        }
    }
    body.indices = indices;
    body
}
